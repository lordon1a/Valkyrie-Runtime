//! The crash reporter: anything that would end the process leaves a loud named line, the
//! place as module+offset (ours by symbol), the thread, a short stack, then the counters,
//! as a STOP does. The report is written by a thread of ours, so a fault on an exhausted
//! stack still reports.
//!
//! Caught: every exception no handler takes (our top-level filter; the game's own filter is
//! kept but never installed over ours); first-chance faults inside our own program's code,
//! which never expects one; stack overflow anywhere; a Rust panic (its hook).

use crate::pe::*;
use crate::log;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Context([u8; 1232]);
const RSP: usize = 0x98;
const RIP: usize = 0xf8;

#[repr(C)]
struct Pointers {
    record: *const u8,
    context: *const Context,
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn SetUnhandledExceptionFilter(f: Option<unsafe extern "system" fn(*const Pointers) -> i32>) -> usize;
    fn AddVectoredExceptionHandler(first: u32, f: unsafe extern "system" fn(*const Pointers) -> i32) -> usize;
    fn CreateEventW(attr: usize, manual: i32, initial: i32, name: *const u16) -> isize;
    fn SetEvent(h: isize) -> i32;
    fn GetCurrentThreadId() -> u32;
    fn GetModuleHandleExW(flags: u32, addr: usize, out: *mut usize) -> i32;
    fn RtlLookupFunctionEntry(pc: u64, base: *mut u64, history: usize) -> usize;
    fn RtlVirtualUnwind(kind: u32, base: u64, pc: u64, entry: usize, ctx: *mut Context, data: *mut usize, frame: *mut u64, ptrs: usize) -> usize;
    fn Sleep(ms: u32);
    fn RtlCaptureContext(ctx: *mut Context);
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Thread32First(snap: isize, e: *mut ThreadEntry) -> i32;
    fn Thread32Next(snap: isize, e: *mut ThreadEntry) -> i32;
    fn OpenThread(access: u32, inherit: i32, tid: u32) -> isize;
    fn SuspendThread(h: isize) -> u32;
    fn ResumeThread(h: isize) -> u32;
    fn GetThreadContext(h: isize, ctx: *mut Context) -> i32;
    #[link_name = "GetCurrentProcessId"]
    fn current_pid() -> u32;
    #[link_name = "CloseHandle"]
    fn close(h: isize) -> i32;
}

#[repr(C)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    tid: u32,
    pid: u32,
    pri: i32,
    delta: i32,
    flags: u32,
}

/// The stall reporter: once the game has presented, 8, 20 and 30 s with no further present write every
/// thread's stack to the log (the place each one waits), then the counters. The run goes on; a
/// stall that ends and comes back reports again. A run that waits names what it waits on.
unsafe extern "system" fn stall_watch(_: *mut c_void) -> u32 {
    let (mut last, mut still, mut secs) = (0u64, 0u32, 0u32);
    // VICTORY_STACKS_AT=<s>,<s>: the same report at those seconds of the run, stalled or not (where
    // every thread of a game that presents but does not go on is waiting).
    let at: Vec<u32> = std::env::var("VICTORY_STACKS_AT").ok().map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default();
    loop {
        Sleep(1000);
        secs += 1;
        let p = crate::meter::presents();
        let moved = p != last;
        if moved {
            (last, still) = (p, 0);
        } else {
            still += 1;
        }
        // After a present: 30 s without the next. Before the first: 150 s (the start-up and the
        // driver's one-time waits take about two minutes).
        // Three reports of one stall (8, 20 and 30 s): the game's own watchdog ends a run at 30 s,
        // and a single report then raced it and was lost (gate6l, gate6m).
        let stalled = !moved && if p == 0 { still == 150 } else { matches!(still, 8 | 20 | 30) };
        if stalled {
            log!("STALL no present for {still} s after present {p}: every thread's stack follows");
        } else if at.contains(&secs) {
            log!("STACKS at second {secs} (VICTORY_STACKS_AT), present {p}: every thread's stack follows");
        } else {
            continue;
        }
        let (snap, me) = (CreateToolhelp32Snapshot(4, 0), GetCurrentThreadId());
        if snap == 0 || snap == -1 {
            log!("STALL the thread list could not be taken (the system is short of memory?)");
            crate::stop_counts();
            continue;
        }
        let mut e = ThreadEntry { size: 28, usage: 0, tid: 0, pid: 0, pri: 0, delta: 0, flags: 0 };
        let mut more = Thread32First(snap, &mut e);
        while more != 0 {
            if e.pid == current_pid() && e.tid != me {
                // Held suspended for the register read and the walk (its stack must not move under
                // the unwinder: walking a running thread faulted in ntdll); the walk allocates
                // nothing, so a lock the thread holds is never needed while it is held.
                if let Some(s) = thread_stack(e.tid, 28) {
                    log!("  thread {}: {s}", e.tid);
                }
            }
            more = Thread32Next(snap, &mut e);
        }
        close(snap);
        if let Some(f) = STALL_HOOK.get() {
            f();
        }
        crate::stop_counts();
    }
}

/// Another thread's stack, `n` frames at most: the thread is held suspended for the register
/// read and the walk (its stack must not move under the unwinder: walking a running thread
/// faulted in ntdll); the walk allocates nothing, so a lock the thread holds is never needed
/// while it is held. None if it cannot be opened or read.
pub(crate) fn thread_stack(tid: u32, n: usize) -> Option<String> {
    unsafe {
        let h = OpenThread(0x1a, 0, tid); // suspend/resume, get context, query
        if h == 0 {
            return None;
        }
        let mut ctx = Context([0; 1232]);
        wr(ctx.0.as_mut_ptr() as usize + 0x30, 0x10_000bu32); // CONTEXT_FULL
        let mut frames = [0usize; 28];
        let mut k = 0;
        let ok = SuspendThread(h) != u32::MAX && {
            let ok = GetThreadContext(h, &mut ctx) != 0;
            if ok {
                k = walk_into(&mut ctx, &mut frames[..n.min(28)]);
            }
            ResumeThread(h);
            ok
        };
        close(h);
        ok.then(|| frames[..k].iter().map(|&a| place(a)).collect::<Vec<_>>().join(" <- "))
    }
}

/// Called by the stall reporter after the stacks (a crate's own state at the stall: gfx's queues).
pub static STALL_HOOK: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Higher crates' readers of a crash: (the faulting address, the CONTEXT's address). Run by the
/// reporter while the faulting thread waits (the game's memory as it was); quick, lock-free.
static TRAP_HOOKS: std::sync::RwLock<Vec<fn(usize, usize)>> = std::sync::RwLock::new(Vec::new());

pub fn on_trap(f: fn(usize, usize)) {
    TRAP_HOOKS.write().unwrap_or_else(|e| e.into_inner()).push(f);
}

static REQUEST: AtomicUsize = AtomicUsize::new(0);
static CLAIMED: AtomicBool = AtomicBool::new(false);
static WHO: AtomicU32 = AtomicU32::new(0);
static WHY: AtomicU32 = AtomicU32::new(0);
static GAME_FILTER: AtomicUsize = AtomicUsize::new(0);
static OUR_IMAGE: AtomicUsize = AtomicUsize::new(0);
static OUR_SIZE: AtomicUsize = AtomicUsize::new(0);
static mut EVENT: isize = 0;
static mut RECORD: [u8; 152] = [0; 152];
static mut CONTEXT: Context = Context([0; 1232]);

/// Install the filter, the first-chance watch, the panic hook and the reporting thread.
pub(crate) fn install() {
    unsafe {
        EVENT = CreateEventW(0, 0, 0, std::ptr::null());
        let me = GetModuleHandleW(std::ptr::null());
        OUR_IMAGE.store(me, Ordering::Relaxed);
        OUR_SIZE.store(rd::<u32>(me + rd::<u32>(me + 0x3c) as usize + 24 + 56) as usize, Ordering::Relaxed);
        CreateThread(0, 1 << 20, reporter, std::ptr::null_mut(), 0, std::ptr::null_mut());
        CreateThread(0, 1 << 20, stall_watch, std::ptr::null_mut(), 0, std::ptr::null_mut());
        SetUnhandledExceptionFilter(Some(unhandled));
        AddVectoredExceptionHandler(1, first_chance);
    }
    std::panic::set_hook(Box::new(|info| {
        let t = std::thread::current();
        log!("PANIC on thread {} ({}): {info}", unsafe { GetCurrentThreadId() }, t.name().unwrap_or("unnamed"));
        log!("{}", std::backtrace::Backtrace::force_capture());
        crate::stop_counts();
    }));
}

/// The game's SetUnhandledExceptionFilter: kept, never installed over ours. Returns the
/// filter the game set before, as Windows would.
pub(crate) unsafe extern "system" fn set_unhandled_exception_filter(f: usize) -> usize {
    GAME_FILTER.swap(f, Ordering::AcqRel)
}

unsafe extern "system" fn unhandled(p: *const Pointers) -> i32 {
    report(p, 0)
}

/// AMD'ye özgü `CLZERO` (0f 01 fc): rax'in içindeki 64 baytlık önbellek satırını sıfırlar.
/// Xbox'ın işlemcisinde var, Intel'de yok (#UD). Aynı işi yapıp komutun ardından devam ederiz.
/// Koşu 30.11 run_0003: Series S profilinde game_scarlett_master.exe+0x4e8aa70.
/// Aynı aileden `MONITORX` (0f 01 fa) ve `MWAITX` (0f 01 fb): bir adresi izleyip yazılana kadar
/// bekleme. MONITORX'i atlarız; MWAITX'i bir bekleme ipucu sayarız (komut "uyanmış" gibi döner).
/// Bu komutları kullanan kod koşulunu kendisi yeniden denetler (döngü), yani davranış doğru kalır;
/// bedeli istisna başına birkaç mikrosaniyelik dönmedir. Sayılır; sıksa ileride yerinde yamalanır.
/// Koşu 30.11 run_0004: game_scarlett_master.exe+0x4fb0bd7 (MONITORX).
static CLZERO: crate::Counter = crate::Counter::new("host: CLZERO emulated (AMD-only instruction, Intel #UD)");
static MONITORX: crate::Counter = crate::Counter::new("host: MONITORX skipped (AMD-only instruction, Intel #UD)");
static MWAITX: crate::Counter = crate::Counter::new("host: MWAITX answered as a wake-up (AMD-only instruction, Intel #UD)");
static RDPRU: crate::Counter = crate::Counter::new("host: RDPRU answered with the TSC (AMD-only instruction, Intel #UD)");
const RAX: usize = 0x78;
const RDX: usize = 0x88;

/// Teşhis (K1 röntgeni): hangi RIP'ten kaç istisna. Kilitsiz, 128 yuva, doğrusal arama.
const AMD_SLOTS: usize = 128;
static AMD_RIP: [std::sync::atomic::AtomicUsize; AMD_SLOTS] = [const { std::sync::atomic::AtomicUsize::new(0) }; AMD_SLOTS];
static AMD_HITS: [std::sync::atomic::AtomicU64; AMD_SLOTS] = [const { std::sync::atomic::AtomicU64::new(0) }; AMD_SLOTS];
static AMD_LOST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn amd_count(at: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let start = (at >> 2).wrapping_mul(0x9E37_79B9) % AMD_SLOTS;
    for i in 0..AMD_SLOTS {
        let k = (start + i) % AMD_SLOTS;
        let cur = AMD_RIP[k].load(Relaxed);
        if cur == at || (cur == 0 && AMD_RIP[k].compare_exchange(0, at, Relaxed, Relaxed).map_or_else(|v| v == at, |_| true)) {
            AMD_HITS[k].fetch_add(1, Relaxed);
            return;
        }
    }
    AMD_LOST.fetch_add(1, Relaxed);
}

/// Çıkışta: her RIP için komut, yer, sayı (en sıcak önce).
pub(crate) fn amd_dump() {
    use std::sync::atomic::Ordering::Relaxed;
    let mut v: Vec<(u64, usize)> = (0..AMD_SLOTS).filter_map(|k| Some((AMD_HITS[k].load(Relaxed), AMD_RIP[k].load(Relaxed))).filter(|r| r.1 != 0)).collect();
    v.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    crate::write_log(format_args!("amd-rip: {} benzersiz RIP, tabloya sığmayan {}", v.len(), AMD_LOST.load(Relaxed)));
    for (n, at) in v {
        let what = match unsafe { rd::<[u8; 3]>(at) } {
            [0x0f, 0x01, 0xfc] => "CLZERO",
            [0x0f, 0x01, 0xfa] => "MONITORX",
            [0x0f, 0x01, 0xfb] => "MWAITX",
            [0x0f, 0x01, 0xfd] => "RDPRU",
            _ => "?",
        };
        crate::write_log(format_args!("amd-rip {what} {} {n}", place(at)));
    }
}

static SSE4A: crate::Counter = crate::Counter::new("host: SSE4a INSERTQ/EXTRQ emulated (AMD-only instructions, Intel #UD)");
/// CONTEXT.Xmm0 (XSAVE_FORMAT inside the context): 16 registers of 16 bytes.
const XMM0: usize = 0x1a0;

/// SSE4a INSERTQ / EXTRQ (register forms only: they have no memory form). Returns the length.
/// 30.11: the game reached `insertq xmm0, xmm1, 16, 16` at exe+0x2e7ff1 after loading (run_0024).
/// The upper quadword is left as it is (AMD: undefined).
unsafe fn sse4a(at: usize, c: usize) -> Option<usize> {
    let b = rd::<[u8; 7]>(at);
    let pre = b[0];
    if pre != 0x66 && pre != 0xf2 {
        return None;
    }
    let (rex, i) = if (0x40..=0x4f).contains(&b[1]) { (b[1], 2) } else { (0, 1) };
    if b[i] != 0x0f || (b[i + 1] != 0x78 && b[i + 1] != 0x79) {
        return None;
    }
    let imm = b[i + 1] == 0x78;
    let modrm = b[i + 2];
    if modrm >> 6 != 3 {
        return None;
    }
    let reg = (((modrm >> 3) & 7) | ((rex & 4) << 1)) as usize;
    let rm = ((modrm & 7) | ((rex & 1) << 3)) as usize;
    let len = i + 3 + if imm { 2 } else { 0 };
    let x = |n: usize| (c + XMM0 + n * 16) as *mut u64;
    let (dst, src, bits, idx) = match (pre, imm) {
        // EXTRQ xmm, imm8, imm8 (66 0F 78 /0)
        (0x66, true) => {
            if reg & 7 != 0 {
                return None;
            }
            (rm, rm, b[i + 3] as u32 & 63, b[i + 4] as u32 & 63)
        }
        // EXTRQ xmm1, xmm2: length xmm2[5:0], index xmm2[13:8]
        (0x66, false) => {
            let k = *x(rm);
            (reg, reg, (k & 63) as u32, ((k >> 8) & 63) as u32)
        }
        // INSERTQ xmm1, xmm2, imm8, imm8 (F2 0F 78 /r)
        (_, true) => (reg, rm, b[i + 3] as u32 & 63, b[i + 4] as u32 & 63),
        // INSERTQ xmm1, xmm2: length xmm2[69:64], index xmm2[77:72]
        (_, false) => {
            let k = *x(rm).add(1);
            (reg, rm, (k & 63) as u32, ((k >> 8) & 63) as u32)
        }
    };
    let bits = if bits == 0 { 64 } else { bits };
    let mask = if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
    let d = *x(dst);
    *x(dst) = if pre == 0x66 {
        d.checked_shr(idx).unwrap_or(0) & mask
    } else {
        let m = mask.checked_shl(idx).unwrap_or(0);
        (d & !m) | ((*x(src) & mask).checked_shl(idx).unwrap_or(0) & m)
    };
    Some(len)
}

unsafe fn emulate_amd_only(at: usize, ctx: *mut Context) -> bool {
    let c = ctx as usize;
    let (counter, what) = match rd::<[u8; 3]>(at) {
        [0x0f, 0x01, 0xfc] => {
            let line = rd::<u64>(c + RAX) as usize & !63;
            std::ptr::write_bytes(line as *mut u8, 0, 64);
            (&CLZERO, "CLZERO (zeroes the 64-byte line at rax)")
        }
        [0x0f, 0x01, 0xfa] => (&MONITORX, "MONITORX (skipped)"),
        [0x0f, 0x01, 0xfb] => (&MWAITX, "MWAITX (answered as a wake-up)"),
        [0x0f, 0x01, 0xfd] => {
            // RDPRU: ecx 0 = MPERF, 1 = APERF, edx:eax'e. İkisine de TSC: oranları 1 (tam hız).
            let t = std::arch::x86_64::_rdtsc();
            *((c + RAX) as *mut u64) = t & 0xffff_ffff;
            *((c + RDX) as *mut u64) = t >> 32;
            (&RDPRU, "RDPRU (MPERF/APERF answered with the TSC)")
        }
        _ => {
            let Some(len) = sse4a(at, c) else { return false };
            *((c + RIP) as *mut u64) = (at + len) as u64;
            amd_count(at);
            if SSE4A.hit() == 1 {
                log!("host: SSE4a INSERTQ/EXTRQ at {}; emulated and counted", place(at));
            }
            return true;
        }
    };
    *((c + RIP) as *mut u64) = (at + 3) as u64;
    amd_count(at);
    if counter.hit() == 1 {
        log!("host: {what} at {}; emulated and counted", place(at));
    }
    true
}

unsafe extern "system" fn first_chance(p: *const Pointers) -> i32 {
    let code: u32 = rd((*p).record as usize);
    let at: usize = rd((*p).record as usize + 0x10);
    if code == 0xc000_001d && emulate_amd_only(at, (*p).context as *mut Context) {
        return -1; // EXCEPTION_CONTINUE_EXECUTION
    }
    if let Some(r) = crate::listen::on_exception(code, at, (*p).context as usize) {
        return r;
    }
    let ours = at.wrapping_sub(OUR_IMAGE.load(Ordering::Relaxed)) < OUR_SIZE.load(Ordering::Relaxed);
    let fault = matches!(code, 0xc000_0005 | 0xc000_001d | 0xc000_0094 | 0xc000_0096 | 0xc000_0006);
    if code == 0xc000_00fd || (ours && fault) {
        return report(p, 1);
    }
    0 // EXCEPTION_CONTINUE_SEARCH
}

/// Hand the fault to the reporting thread and wait for it to end the process.
unsafe fn report(p: *const Pointers, first: u32) -> i32 {
    if CLAIMED.swap(true, Ordering::AcqRel) {
        loop {
            Sleep(u32::MAX);
        }
    }
    std::ptr::copy_nonoverlapping((*p).record, std::ptr::addr_of_mut!(RECORD) as *mut u8, 152);
    CONTEXT = *(*p).context;
    WHO.store(GetCurrentThreadId(), Ordering::Relaxed);
    WHY.store(first, Ordering::Relaxed);
    REQUEST.store(1, Ordering::Release);
    SetEvent(EVENT);
    loop {
        Sleep(u32::MAX);
    }
}

fn code_name(c: u32) -> &'static str {
    match c {
        0xc000_0005 => "access violation",
        0xc000_00fd => "stack overflow",
        0xc000_001d => "illegal instruction",
        0xc000_0094 => "integer divide by zero",
        0xc000_0096 => "privileged instruction",
        0xc000_0006 => "in-page error",
        0x8000_0003 => "breakpoint (int3: a trap the code asked for)",
        0xc000_0409 => "stack buffer overrun / fail fast",
        0xe06d_7363 => "C++ exception nobody caught",
        0xc000_0374 => "heap corruption",
        _ => "exception",
    }
}

/// `module+offset`, by symbol for our own program.
pub fn place(addr: usize) -> String {
    if let Some(s) = crate::bind::mapped_place(addr) {
        return s;
    }
    let mut m = 0;
    if addr != 0 && unsafe { GetModuleHandleExW(6, addr, &mut m) } != 0 {
        let mut buf = [0u16; 260];
        let n = unsafe { GetModuleFileNameW(m, buf.as_mut_ptr(), 260) } as usize;
        let path = String::from_utf16_lossy(&buf[..n]);
        let name = path.rsplit('\\').next().unwrap_or(&path).to_string();
        let sym = if m == OUR_IMAGE.load(Ordering::Relaxed) { symbol(addr).map(|s| format!(" {s}")).unwrap_or_default() } else { String::new() };
        return format!("{name}+{:#x}{sym}", addr - m);
    }
    format!("{addr:#x}")
}

fn symbol(addr: usize) -> Option<String> {
    type Init = unsafe extern "system" fn(isize, *const u16, i32) -> i32;
    type FromAddr = unsafe extern "system" fn(isize, u64, *mut u64, *mut u8) -> i32;
    static READY: AtomicUsize = AtomicUsize::new(0);
    // The symbol library is single-threaded: one lookup (and its one-time set-up) at a time.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut h = READY.load(Ordering::Relaxed);
        if h == 0 {
            let w: Vec<u16> = "dbghelp.dll\0".encode_utf16().collect();
            h = LoadLibraryExW(w.as_ptr(), 0, 0x800);
            if h == 0 {
                return None;
            }
            let (init, opts, load) = (GetProcAddress(h, b"SymInitializeW\0".as_ptr()), GetProcAddress(h, b"SymSetOptions\0".as_ptr()), GetProcAddress(h, b"SymLoadModuleExW\0".as_ptr()));
            if init == 0 || opts == 0 || load == 0 {
                return None;
            }
            // Our image by its own path (the program's .pdb sits beside it): the module walk at
            // initialisation did not hand it to dbghelp, so every lookup in it failed (error 487).
            let me = OUR_IMAGE.load(Ordering::Relaxed);
            let mut path = [0u16; 261];
            let n = GetModuleFileNameW(me, path.as_mut_ptr(), 260) as usize;
            let dir = path[..n].iter().rposition(|&c| c == b'\\' as u16).unwrap_or(0);
            let mut search: Vec<u16> = path[..dir].to_vec();
            search.push(0);
            std::mem::transmute::<usize, unsafe extern "system" fn(u32) -> u32>(opts)(0x2 | 0x4 | 0x200); // undecorated, deferred, no dialogs
            std::mem::transmute::<usize, Init>(init)(GetCurrentProcess(), search.as_ptr(), 0);
            type Load = unsafe extern "system" fn(isize, isize, *const u16, *const u16, u64, u32, usize, u32) -> u64;
            std::mem::transmute::<usize, Load>(load)(GetCurrentProcess(), 0, path.as_ptr(), std::ptr::null(), me as u64, OUR_SIZE.load(Ordering::Relaxed) as u32, 0, 0);
            READY.store(h, Ordering::Relaxed);
        }
        let f = GetProcAddress(h, b"SymFromAddrW\0".as_ptr());
        if f == 0 {
            return None;
        }
        let mut info = [0u64; 80];
        let b = info.as_mut_ptr() as *mut u8;
        wr(b as usize, 88u32); // SizeOfStruct
        wr(b as usize + 80, 256u32); // MaxNameLen
        let mut disp = 0u64;
        if std::mem::transmute::<usize, FromAddr>(f)(GetCurrentProcess(), addr as u64, &mut disp, b) == 0 {
            return None;
        }
        let len = rd::<u32>(b as usize + 76) as usize;
        let name = String::from_utf16_lossy(std::slice::from_raw_parts((b as usize + 84) as *const u16, len.min(256)));
        Some(format!("({name}+{disp:#x})"))
    }
}

unsafe extern "system" fn reporter(_: *mut c_void) -> u32 {
    while REQUEST.load(Ordering::Acquire) == 0 {
        WaitForSingleObject(EVENT, u32::MAX);
    }
    let rec = std::ptr::addr_of!(RECORD) as usize;
    let (code, at, n) = (rd::<u32>(rec), rd::<usize>(rec + 0x10), rd::<u32>(rec + 0x18));
    let mut ctx = CONTEXT;
    let how = if WHY.load(Ordering::Relaxed) == 1 { "first chance" } else { "nobody handled it" };
    let why = format!("CRASH {} ({code:#010x}) at {}", code_name(code), place(at));
    gozlem::alarm::event("ÇÖKME", &why);
    crate::set_exit_reason(&why);
    log!("CRASH {} ({code:#010x}) at {} on thread {} ({how})", code_name(code), place(at), WHO.load(Ordering::Relaxed));
    if let Some(l) = crate::listen::label_at(at) {
        log!("  the game rejected our answer: {l}");
    }
    if code == 0xc000_0005 && n >= 2 {
        let kind = match rd::<usize>(rec + 0x20) { 0 => "read", 1 => "write", 8 => "execute", _ => "touch" };
        log!("  {kind} of {:#x}", rd::<usize>(rec + 0x28));
    }
    if code == 0xe06d_7363 && n >= 3 {
        log!("  C++ object {:#x}, type information at {}", rd::<usize>(rec + 0x28), place(rd::<usize>(rec + 0x30)));
    }
    let c = ctx.0.as_ptr() as usize;
    crate::listen::trap_probe(at, c);
    if let Ok(hooks) = TRAP_HOOKS.try_read() {
        for f in hooks.iter() {
            f(at, c);
        }
    }
    log!("  rcx {:#x} rdx {:#x} r8 {:#x} r9 {:#x} rax {:#x} rsp {:#x}", rd::<u64>(c + 0x80), rd::<u64>(c + 0x88), rd::<u64>(c + 0xb8), rd::<u64>(c + 0xc0), rd::<u64>(c + 0x78), rd::<u64>(c + RSP));
    for (i, f) in walk(&mut ctx, 24).into_iter().enumerate() {
        log!("  {i:>2} {}", place(f));
    }
    crate::stop_counts();
    crate::exit(code)
}

/// A short stack from a CONTEXT at `ctx` (left unchanged), as places.
pub(crate) fn stack_at(ctx: usize, n: usize) -> String {
    let mut c = unsafe { *(ctx as *const Context) };
    walk(&mut c, n).into_iter().map(place).collect::<Vec<_>>().join(" <- ")
}

/// Up to `n` frames, unwound through every registered table from `ctx`.
fn walk(ctx: &mut Context, n: usize) -> Vec<usize> {
    let mut out = [0usize; 32];
    let k = walk_into(ctx, &mut out[..n.min(32)]);
    out[..k].to_vec()
}

/// The stack region `rsp` is in: (its allocation, readable and committed).
fn stack_of(rsp: u64) -> Option<usize> {
    let mut m: MemInfo = unsafe { std::mem::zeroed() };
    if unsafe { VirtualQuery(rsp as usize, &mut m, std::mem::size_of::<MemInfo>()) } == 0 {
        return None;
    }
    (m.state == 0x1000 && m.protect & 0x66 != 0 && m.protect & 0x100 == 0).then_some(m.alloc_base)
}

/// [`walk`] into `out` with no allocation (a thread held suspended may own the heap's lock),
/// stopping where the stack pointer leaves the first frame's stack.
fn walk_into(ctx: &mut Context, out: &mut [usize]) -> usize {
    let c = ctx.0.as_mut_ptr() as usize;
    let home = stack_of(rd::<u64>(c + RSP));
    let mut k = 0;
    while k < out.len() {
        let rip = rd::<u64>(c + RIP);
        if rip == 0 {
            break;
        }
        out[k] = rip as usize;
        k += 1;
        let rsp = rd::<u64>(c + RSP);
        if home.is_none() || rsp % 8 != 0 || stack_of(rsp) != home || stack_of(rsp + 64) != home {
            break;
        }
        let mut base = 0u64;
        let f = unsafe { RtlLookupFunctionEntry(rip, &mut base, 0) };
        if f == 0 {
            let rsp = rd::<u64>(c + RSP);
            wr(c + RIP, rd::<u64>(rsp as usize));
            wr(c + RSP, rsp + 8);
        } else {
            let (mut data, mut frame) = (0usize, 0u64);
            unsafe { RtlVirtualUnwind(0, base, rip, f, ctx, &mut data, &mut frame, 0) };
        }
    }
    k
}

/// This thread's callers outside our own program, unwound through every registered table:
/// the frames of ours at the top (the reporter itself, a thunk) are left out.
pub fn callers(n: usize) -> String {
    let mut ctx = Context([0; 1232]);
    unsafe { RtlCaptureContext(&mut ctx) };
    let (me, size) = (OUR_IMAGE.load(Ordering::Relaxed), OUR_SIZE.load(Ordering::Relaxed));
    walk(&mut ctx, n + 16).into_iter().skip_while(|a| a.wrapping_sub(me) < size).take(n).map(place).collect::<Vec<_>>().join(" <- ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn places_name_our_own_code_by_module() {
        let me = unsafe { super::GetModuleHandleW(std::ptr::null()) };
        super::OUR_IMAGE.store(me, std::sync::atomic::Ordering::Relaxed);
        super::OUR_SIZE.store(super::rd::<u32>(me + super::rd::<u32>(me + 0x3c) as usize + 24 + 56) as usize, std::sync::atomic::Ordering::Relaxed);
        let p = super::place(super::place as *const () as usize);
        assert!(p.contains(".exe+0x"), "{p}");
        assert!(p.contains("place"), "our own code is named by symbol: {p}");
    }

    #[test]
    fn a_suspended_threads_stack_is_walked_to_its_start() {
        use super::*;
        let t = std::thread::spawn(|| std::thread::sleep(std::time::Duration::from_secs(2)));
        std::thread::sleep(std::time::Duration::from_millis(200));
        let tid = unsafe { windows_tid(&t) };
        let h = unsafe { OpenThread(0x1a, 0, tid) };
        let mut ctx = Context([0; 1232]);
        wr(ctx.0.as_mut_ptr() as usize + 0x30, 0x10_000bu32);
        let mut frames = [0usize; 28];
        let k = unsafe {
            SuspendThread(h);
            GetThreadContext(h, &mut ctx);
            let k = walk_into(&mut ctx, &mut frames);
            ResumeThread(h);
            close(h);
            k
        };
        let names: Vec<String> = frames[..k].iter().map(|&a| place(a)).collect();
        assert!(k >= 4 && names.iter().any(|n| n.contains("KERNEL32")), "{names:?}");
        t.join().unwrap();
    }

    unsafe fn windows_tid(t: &std::thread::JoinHandle<()>) -> u32 {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32", kind = "raw-dylib")]
        extern "system" {
            fn GetThreadId(h: isize) -> u32;
        }
        unsafe { GetThreadId(t.as_raw_handle() as isize) }
    }
}

#[cfg(test)]
mod sse4a_tests {
    fn run(code: &[u8], x0: u64, x1: u64) -> (u64, usize) {
        let mut ctx = vec![0u8; 1232];
        let c = ctx.as_mut_ptr() as usize;
        unsafe {
            *((c + super::XMM0) as *mut u64) = x0;
            *((c + super::XMM0 + 16) as *mut u64) = x1;
            let mut b = code.to_vec();
            b.resize(16, 0x90);
            let len = super::sse4a(b.as_ptr() as usize, c).expect("decoded");
            (*((c + super::XMM0) as *const u64), len)
        }
    }
    #[test]
    fn insertq_imm_as_the_game_uses_it() {
        // insertq xmm0, xmm1, 16, 16 (exe+0x2e7ff1)
        assert_eq!(run(&[0xf2, 0x0f, 0x78, 0xc1, 0x10, 0x10], 0x1111_2222_3333_4444, 0xaaaa_bbbb_cccc_dddd), (0x1111_2222_dddd_4444, 6));
    }
    #[test]
    fn extrq_imm() {
        // extrq xmm0, 16, 16
        assert_eq!(run(&[0x66, 0x0f, 0x78, 0xc0, 0x10, 0x10], 0x1111_2222_3333_4444, 0), (0x3333, 6));
    }
}
