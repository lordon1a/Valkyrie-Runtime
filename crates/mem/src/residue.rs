//! The residue census of gate 5, a diagnostic switch (`VICTORY_MEM_RESIDUE=1`): once a graphics
//! page of the streaming pool has arrived and been sent to the card (`stream` says so with
//! `graphics_page_sent`), a processor write to it is residue: the card reads its copy, never
//! those bytes again. Each processor view of the page is made read-only; the first write to a
//! page is counted, its writer logged by instruction address (the first sixteen), and the view
//! made writable again, so the game runs on. Reads pass untouched. A write from our own image
//! (stream filling a re-used page at the game's address, lane E) is counted apart, not as
//! residue. Off, the call is a no-op. `VICTORY_MEM_RESIDUE=2` (30.11, release-on-send step 0):
//! views are made no-access instead, so the first read is counted too (reads and writes apart).

use std::collections::BTreeMap;
use std::time::Instant;
use std::sync::{Mutex, Once};
use windows::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, NTSTATUS};
use windows::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};
use windows::Win32::System::Memory::{VirtualProtect, PAGE_NOACCESS, PAGE_PROTECTION_FLAGS, PAGE_READONLY, PAGE_READWRITE};

use crate::PAGE;

/// The views made read-only, by address (each one page long).
static ARMED: Mutex<BTreeMap<usize, Instant>> = Mutex::new(BTreeMap::new());
/// Release-on-send step 0: how long after its send a page is first touched (reads and writes).
static AFTER: [host::Counter; 5] = [
    host::Counter::new("mem: residue: first touch under 1 s after the send"),
    host::Counter::new("mem: residue: first touch 1-5 s after the send"),
    host::Counter::new("mem: residue: first touch 5-30 s after the send"),
    host::Counter::new("mem: residue: first touch 30-120 s after the send"),
    host::Counter::new("mem: residue: first touch over 120 s after the send"),
];
static SENT: host::Counter = host::Counter::new("mem: residue: graphics pages sent and watched");
static RESIDUE: host::Counter = host::Counter::new("mem: residue: processor writes to a page after it was sent (pages)");
static READS: host::Counter = host::Counter::new("mem: residue: processor reads of a page after it was sent (pages, VICTORY_MEM_RESIDUE=2)");
static OURS_READ: host::Counter = host::Counter::new("mem: residue: our own reads of a sent page (re-sends, conversions: must read the card copy instead)");
static OURS: host::Counter = host::Counter::new("mem: residue: our own writes to a sent page (stream's requests to the game's address: not residue)");

/// Our own program's image: (base, size). A write from there is ours (stream's DirectStorage
/// worker filling a re-used page at the game's address), not the game's residue.
pub(crate) fn our_image() -> (usize, usize) {
    static IMAGE: std::sync::OnceLock<(usize, usize)> = std::sync::OnceLock::new();
    *IMAGE.get_or_init(|| {
        let mut m = windows::Win32::System::Memory::MEMORY_BASIC_INFORMATION::default();
        unsafe { windows::Win32::System::Memory::VirtualQuery(Some(our_image as fn() -> (usize, usize) as *const std::ffi::c_void), &mut m, size_of_val(&m)) };
        let base = m.AllocationBase as usize;
        let size = unsafe { *((base + *((base + 0x3c) as *const u32) as usize + 0x50) as *const u32) } as usize;
        (base, size)
    })
}

fn on() -> bool {
    mode() != 0
}

/// 0 off, 1 writes only (read-only views), 2 reads and writes (no-access views).
pub(crate) fn mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("VICTORY_MEM_RESIDUE").as_deref() {
        Ok("1") => 1,
        Ok("2") => 2,
        _ => 0,
    })
}

/// `stream`: the streaming pool's page `index` (`mem::pool_page`) has arrived and its bytes are
/// on the card; from now a processor write to it is residue.
pub fn graphics_page_sent(index: u32) {
    if crate::release::on() {
        // Tek Ev C: released once untouched for a while (release.rs).
        if let Some((sec, off)) = crate::pool_page_number(index).and_then(crate::page_of) {
            crate::release::sent(sec, off);
        }
    }
    if !on() {
        return;
    }
    let Some(page) = crate::pool_page_number(index) else { return };
    let Some((sec, off)) = crate::page_of(page) else { return };
    let views = crate::state().pages.views_of(sec, off);
    SENT.hit();
    arm(&views);
}

pub(crate) fn arm(views: &[usize]) {
    static HANDLER: Once = Once::new();
    HANDLER.call_once(|| unsafe {
        our_image();
        AddVectoredExceptionHandler(1, Some(write_hit));
    });
    let mut a = ARMED.lock().unwrap();
    let now = Instant::now();
    for &va in views {
        let mut old = PAGE_PROTECTION_FLAGS(0);
        let guard = if mode() == 2 { PAGE_NOACCESS } else { PAGE_READONLY };
        if unsafe { VirtualProtect(va as _, PAGE, guard, &mut old) }.is_ok() {
            a.insert(va, now);
        }
    }
}

unsafe extern "system" fn write_hit(p: *mut EXCEPTION_POINTERS) -> i32 {
    let r = unsafe { &*(*p).ExceptionRecord };
    let kind = if r.NumberParameters >= 2 { r.ExceptionInformation[0] } else { 9 };
    if r.ExceptionCode != NTSTATUS(EXCEPTION_ACCESS_VIOLATION.0) || !(kind == 1 || (kind == 0 && mode() == 2)) {
        return 0; // EXCEPTION_CONTINUE_SEARCH
    }
    let at = r.ExceptionInformation[1];
    let view = at & !(PAGE - 1);
    // ponytail: one lock over every armed view; per-view state if the census itself shows as slow.
    let Ok(mut a) = ARMED.lock() else { return 0 };
    let Some(sent) = a.remove(&view) else { return 0 };
    drop(a);
    let ms = sent.elapsed().as_millis();
    AFTER[match ms { 0..1000 => 0, 1000..5000 => 1, 5000..30000 => 2, 30000..120000 => 3, _ => 4 }].hit();
    let mut old = PAGE_PROTECTION_FLAGS(0);
    let _ = unsafe { VirtualProtect(view as _, PAGE, PAGE_READWRITE, &mut old) };
    let from = r.ExceptionAddress as u64;
    let (base, size) = our_image();
    if (from as usize).wrapping_sub(base) < size {
        if kind == 0 { OURS_READ.hit() } else { OURS.hit() };
        return -1;
    }
    if kind == 0 {
        if READS.hit() <= 16 {
            host::log!("mem: residue: processor read at {at:#x} from {from:#x}");
        }
        return -1;
    }
    if RESIDUE.hit() <= 16 {
        host::log!("mem: residue: processor write at {at:#x} from {from:#x}");
    }
    -1 // EXCEPTION_CONTINUE_EXECUTION: the view is writable again; the write runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Memory::{VirtualAlloc, MEM_COMMIT, MEM_RESERVE};

    /// The census can fire: a watched page takes reads silently, counts its first write once, and
    /// tells our own writes from the game's.
    #[test]
    fn a_write_after_sending_is_residue() {
    let _serial = crate::serial();
        let va = unsafe { VirtualAlloc(None, 2 * PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) } as usize;
        assert_ne!(va, 0);
        arm(&[va]);
        let before = RESIDUE.get();
        assert_eq!(unsafe { std::ptr::read_volatile(va as *const u64) }, 0);
        assert_eq!(RESIDUE.get(), before, "a read is not residue");
        // The test's own write is from our image: ours, not residue, and the page is writable again.
        let ours = OURS.get();
        unsafe { std::ptr::write_volatile((va + 64) as *mut u64, 7) };
        unsafe { std::ptr::write_volatile((va + 128) as *mut u64, 8) };
        assert_eq!((OURS.get(), RESIDUE.get()), (ours + 1, before), "counted once per page, as ours");
        assert_eq!(unsafe { *((va + 64) as *const u64) }, 7);
        // A writer outside our image (Windows' own code filling a buffer) is residue.
        arm(&[va + PAGE]);
        unsafe { windows::Win32::System::SystemInformation::GetSystemInfo((va + PAGE) as *mut _) };
        assert_eq!(RESIDUE.get(), before + 1, "a write from outside our image is residue");
        assert_ne!(unsafe { *((va + PAGE + 4) as *const u32) }, 0, "and it went through");
    }
}
