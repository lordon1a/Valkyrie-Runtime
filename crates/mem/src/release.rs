//! Tek Ev, release on send stage C (01.12, `VICTORY_RELEASE_ON_SEND=1`, needs `VICTORY_POOL_SPLIT=1`).
//!
//! Why: the streaming pool's graphics pages lived twice, in PC RAM and as the card's copy
//! (yr-1201-0248: the card's 7.25 GB fills at ~115 s, RAM cannot take the overflow, the run
//! freezes). Once a page is on the card, the card reads only its copy (`stream`,
//! `graphics_page_sent`); measured 30.11 (run_0097, yr-1130-1705): ~87 % of sent pages are never
//! touched by the processor again, and the touches that come are almost all within 1 s.
//!
//! What: a sent page left untouched for `AFTER` is released. Its 64 KiB is written to our own
//! page file (sparse, deleted on close), every view of it (the game's, and mem's own) is unmapped
//! to a placeholder and its page section closed: the commit and the RAM go back to Windows.
//! The card copy is not used to bring it back: a texture's card copy is converted to the PC
//! layout (`stream::card`), so raw bytes exist only for window pages.
//!
//! Back: a processor touch of a released view faults; the handler maps a new page section at
//! every view and fills it from the file. mem's own paths (map, unmap, its own reads) bring a
//! released page back first (`Pages::split_page`), so mem's book of views never changes while a
//! page is released. Lock order: mem's state, then `REL`; the fault handler takes only `REL`.
//!
//! Known gap: a kernel write into a released page (a `ReadFile` straight into the pool) fails
//! instead of faulting. Counted by the game's own failure if it happens; not seen yet.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::File;
use std::os::windows::fs::FileExt;
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, EXCEPTION_ACCESS_VIOLATION, HANDLE, INVALID_HANDLE_VALUE, NTSTATUS};
use windows::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::GetCurrentProcess;

use crate::PAGE;

/// How long a sent page stays before it is released (30.11: first touches after 5 s were 16 of
/// 22,544 sent). `VICTORY_RELEASE_AFTER_MS` changes it.
fn after() -> Duration {
    static MS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    Duration::from_millis(*MS.get_or_init(|| std::env::var("VICTORY_RELEASE_AFTER_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(5000)))
}

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("VICTORY_RELEASE_ON_SEND").as_deref() == Ok("1");
        if on && !crate::pages::pool_split() {
            host::log!("mem: release on send asked without VICTORY_POOL_SPLIT=1: off (a page needs its own section)");
            return false;
        }
        on
    })
}

/// The handle value of a released page in `Section::split` (no section behind it now).
pub(crate) const RELEASED: usize = usize::MAX;

static RELEASED_PAGES: host::Counter = host::Counter::new("mem: release on send: pages released (RAM and commit back to Windows)");
static BACK_BY_TOUCH: host::Counter = host::Counter::new("mem: release on send: released pages brought back by a processor touch");
static BACK_BY_MEM: host::Counter = host::Counter::new("mem: release on send: released pages brought back by mem's own use (map, unmap, read)");
static SKIPPED: host::Counter = host::Counter::new("mem: release on send: sent pages not released (gone, or not page-by-page)");
static VIEW_MOVES: host::Counter = host::Counter::new("mem: release on send: views of released pages mapped or unmapped without bringing them back");
static FAILED: host::Counter = host::Counter::new("mem: release on send: releases or returns Windows refused");

pub(crate) struct Released {
    own: usize,
    views: Vec<usize>,
    at: Instant,
}

#[derive(Default)]
pub(crate) struct Rel {
    /// (section, page in it) -> what to map again.
    released: HashMap<(usize, usize), Released>,
    /// Every view address of a released page -> (section, page).
    by_va: BTreeMap<usize, (usize, usize)>,
    /// Pages brought back by the fault handler, whose new section mem has not taken yet.
    back: HashMap<(usize, usize), usize>,
    file: Option<File>,
}

pub(crate) static REL: Mutex<Option<Rel>> = Mutex::new(None);
/// Sent pages waiting their time: (pool page index, sent at). Kept as the pool's index so
/// `sent` takes no lock of mem's: it is called under stream's wire lock for every sent page,
/// and the wire lock waited for mem's state while this worker held it (yr-1201-0339: the wire
/// lock's report step held it 27 s of 150).
static PENDING: Mutex<VecDeque<(u32, Instant)>> = Mutex::new(VecDeque::new());
/// Pages released per hold of mem's state: the game's map and unmap wait for it meanwhile.
const PER_HOLD: usize = 16;
static HOLD_US: host::Counter = host::Counter::new("mem: release on send: microseconds the release worker held mem's state");
static LONGEST_HOLD_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn file() -> Option<File> {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = std::env::var("VICTORY_CACHE").unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned());
    let path = std::path::Path::new(&dir).join(format!("release_pages_{}.bin", std::process::id()));
    // FILE_FLAG_DELETE_ON_CLOSE: nothing is left behind, even after a crash's handle close.
    let f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).custom_flags(0x0400_0000).open(&path);
    let f = match f {
        Ok(f) => f,
        Err(e) => {
            host::log!("mem: release on send: page file {} refused: {e}", path.display());
            return None;
        }
    };
    // Sparse: pages land at their own offsets without Windows filling the gaps with zeros.
    use std::os::windows::io::AsRawHandle;
    let mut ret = 0u32;
    #[link(name = "kernel32", kind = "raw-dylib")]
    extern "system" {
        fn DeviceIoControl(h: isize, code: u32, i: *const u8, il: u32, o: *mut u8, ol: u32, ret: *mut u32, ov: *mut u8) -> i32;
    }
    // FSCTL_SET_SPARSE
    let _ = unsafe { DeviceIoControl(f.as_raw_handle() as isize, 0x000900c4, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut ret, std::ptr::null_mut()) };
    host::log!("mem: release on send: page file {} (released after {} ms untouched)", path.display(), after().as_millis());
    Some(f)
}

fn offset(sec: usize, k: usize) -> u64 {
    ((sec as u64) << 36) + (k * PAGE) as u64
}

/// `stream` sent pool page `index`: released after `after()` if still there. No lock of mem's.
pub(crate) fn sent(index: u32) {
    static START: Once = Once::new();
    START.call_once(|| {
        let _ = std::thread::Builder::new().name("mem-release".into()).spawn(worker);
    });
    PENDING.lock().unwrap().push_back((index, Instant::now()));
}

/// The longest hold of mem's state by the release worker, in microseconds (for the minute report).
pub(crate) fn longest_hold_us() -> u64 {
    LONGEST_HOLD_US.swap(0, std::sync::atomic::Ordering::Relaxed)
}

fn worker() {
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let due: Vec<u32> = {
            let mut p = PENDING.lock().unwrap();
            let mut v = Vec::new();
            while p.front().is_some_and(|e| e.1.elapsed() >= after()) && v.len() < 1024 {
                v.push(p.pop_front().unwrap().0);
            }
            v
        };
        let Some(w) = crate::pool_windows() else { continue };
        // In small holds: between them the game's threads take mem's state.
        for chunk in due.chunks(PER_HOLD) {
            let t = Instant::now();
            {
                let mut s = crate::state();
                let mut g = REL.lock().unwrap();
                let rel = g.get_or_insert_with(Default::default);
                if rel.file.is_none() {
                    rel.file = file();
                    if rel.file.is_none() {
                        return;
                    }
                    static HANDLER: Once = Once::new();
                    HANDLER.call_once(|| unsafe {
                        AddVectoredExceptionHandler(1, Some(touched));
                    });
                }
                for &index in chunk {
                    let at = s.pages.page_number(w.section, index as u64).and_then(|p| s.pages.lookup(p));
                    match at {
                        Some((sec, off)) if s.pages.release_page(sec, off as usize / PAGE, rel) => {}
                        _ => {
                            SKIPPED.hit();
                        }
                    }
                }
            }
            let us = t.elapsed().as_micros() as u64;
            HOLD_US.add(us);
            LONGEST_HOLD_US.fetch_max(us, std::sync::atomic::Ordering::Relaxed);
            std::thread::yield_now();
        }
    }
}

/// Pages: release page `k` of page-by-page section `sec` whose section is `h`, seen at `own`
/// (mem's view) and `views` (the game's). Under mem's state and `REL`.
pub(crate) fn release(sec: usize, k: usize, h: usize, own: usize, views: Vec<usize>, rel: &mut Rel) -> bool {
    let Some(f) = rel.file.as_ref() else { return false };
    let mut old = PAGE_PROTECTION_FLAGS(0);
    // No writer between the copy and the unmap: a touch now faults and waits for `REL`.
    for &v in &views {
        let _ = unsafe { VirtualProtect(v as _, PAGE, PAGE_NOACCESS, &mut old) };
    }
    let bytes = unsafe { std::slice::from_raw_parts(own as *const u8, PAGE) };
    if let Err(e) = f.seek_write(bytes, offset(sec, k)) {
        if FAILED.hit() <= 4 {
            host::log!("mem: release on send: page file write refused: {e}");
        }
        for &v in &views {
            let _ = unsafe { VirtualProtect(v as _, PAGE, PAGE_READWRITE, &mut old) };
        }
        return false;
    }
    unsafe {
        for &v in views.iter().chain(std::iter::once(&own)) {
            let _ = UnmapViewOfFile2(GetCurrentProcess(), MEMORY_MAPPED_VIEW_ADDRESS { Value: v as _ }, MEM_PRESERVE_PLACEHOLDER);
        }
        let _ = CloseHandle(HANDLE(h as _));
    }
    for &v in &views {
        rel.by_va.insert(v, (sec, k));
    }
    rel.by_va.insert(own, (sec, k));
    rel.released.insert((sec, k), Released { own, views, at: Instant::now() });
    RELEASED_PAGES.hit();
    true
}

/// Bring page (`sec`, `k`) back: a new page section at every view, filled from the file. Its
/// section handle, kept in `back` for mem to take.
fn bring_back(sec: usize, k: usize, rel: &mut Rel) -> Option<usize> {
    let r = rel.released.remove(&(sec, k))?;
    for v in r.views.iter().chain(std::iter::once(&r.own)) {
        rel.by_va.remove(v);
    }
    let h = match unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE | SEC_COMMIT, 0, PAGE as u32, None) } {
        Ok(h) => h,
        Err(e) => {
            FAILED.hit();
            host::log!("mem: release on send: a page section to bring a page back refused: {e}");
            return None;
        }
    };
    let try_map = |at: usize| unsafe { MapViewOfFile3(h, Some(GetCurrentProcess()), Some(at as _), 0, PAGE, MEM_REPLACE_PLACEHOLDER, PAGE_READWRITE.0, None).Value as usize == at };
    // A view added while released may sit in a larger placeholder: cut it to the page first.
    let map = |at: usize| try_map(at) || (crate::pages::split(at, PAGE) && try_map(at));
    if !map(r.own) {
        FAILED.hit();
        host::log!("mem: release on send: mem's view at {:#x} could not be mapped back", r.own);
        return None;
    }
    let buf = unsafe { std::slice::from_raw_parts_mut(r.own as *mut u8, PAGE) };
    if let Some(f) = rel.file.as_ref() {
        if let Err(e) = f.seek_read(buf, offset(sec, k)) {
            FAILED.hit();
            host::log!("mem: release on send: page file read refused: {e}");
        }
    }
    for &v in &r.views {
        if !map(v) {
            FAILED.hit();
            host::log!("mem: release on send: the game's view at {v:#x} could not be mapped back");
        }
    }
    static LOGGED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if LOGGED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 16 {
        host::log!("mem: release on send: page {k} back {} ms after its release", r.at.elapsed().as_millis());
    }
    rel.back.insert((sec, k), h.0 as usize);
    Some(h.0 as usize)
}

/// mem (under its state): page (`sec`, `k`) is released or was brought back by a touch; its
/// section handle now, the page present at every view.
pub(crate) fn take_back(sec: usize, k: usize) -> Option<usize> {
    let mut g = REL.lock().unwrap();
    let rel = g.as_mut()?;
    if let Some(h) = rel.back.remove(&(sec, k)) {
        return Some(h);
    }
    bring_back(sec, k, rel)?;
    BACK_BY_MEM.hit();
    rel.back.remove(&(sec, k))
}

/// mem unmapping view `va` of page (`sec`, `k`): if the page is released, the view is only
/// struck from its list (the address is a placeholder already, as an unmap would leave it).
pub(crate) fn drop_view(sec: usize, k: usize, va: usize) -> bool {
    let mut g = REL.lock().unwrap();
    let Some(rel) = g.as_mut() else { return false };
    let Some(r) = rel.released.get_mut(&(sec, k)) else { return false };
    r.views.retain(|&v| v != va);
    rel.by_va.remove(&va);
    VIEW_MOVES.hit();
    true
}

/// mem mapping page (`sec`, `k`) at `va` (a placeholder there): if the page is released, the
/// view only joins its list; it is mapped when the page comes back.
pub(crate) fn add_view(sec: usize, k: usize, va: usize) -> bool {
    let mut g = REL.lock().unwrap();
    let Some(rel) = g.as_mut() else { return false };
    let Some(r) = rel.released.get_mut(&(sec, k)) else { return false };
    r.views.push(va);
    rel.by_va.insert(va, (sec, k));
    VIEW_MOVES.hit();
    true
}

/// mem closing a section: a page brought back by a touch hands its handle over to be closed;
/// a page still released has nothing to close.
pub(crate) fn forget(sec: usize, k: usize) -> Option<usize> {
    let mut g = REL.lock().unwrap();
    let rel = g.as_mut()?;
    if let Some(r) = rel.released.remove(&(sec, k)) {
        for v in r.views.iter().chain(std::iter::once(&r.own)) {
            rel.by_va.remove(v);
        }
    }
    rel.back.remove(&(sec, k))
}

unsafe extern "system" fn touched(p: *mut EXCEPTION_POINTERS) -> i32 {
    let r = unsafe { &*(*p).ExceptionRecord };
    if r.ExceptionCode != NTSTATUS(EXCEPTION_ACCESS_VIOLATION.0) || r.NumberParameters < 2 {
        return 0; // EXCEPTION_CONTINUE_SEARCH
    }
    let page = r.ExceptionInformation[1] & !(PAGE - 1);
    let Ok(mut g) = REL.lock() else { return 0 };
    let Some(rel) = g.as_mut() else { return 0 };
    let Some(&(sec, k)) = rel.by_va.get(&page) else {
        // Brought back by another thread while this one waited (the address is a committed view
        // again, and not one of ours that was no-access for another reason): run the access again.
        let mut m = MEMORY_BASIC_INFORMATION::default();
        let mapped = unsafe { VirtualQuery(Some(page as _), &mut m, size_of_val(&m)) } != 0
            && m.State == MEM_COMMIT
            && m.Type == MEM_MAPPED
            && m.Protect == PAGE_READWRITE;
        return if mapped && RELEASED_PAGES.get() > 0 { -1 } else { 0 };
    };
    if bring_back(sec, k, rel).is_none() {
        return 0;
    }
    BACK_BY_TOUCH.hit();
    -1 // EXCEPTION_CONTINUE_EXECUTION
}
