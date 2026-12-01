//! Teşhis (01.12 kapı sonrası takılma): oyunun iş tamamlama işlevi game+0x5009bc0. İçinde bekleyen
//! sayacı [x+0x48] azaltan tek yer var (game+0x500a237: `lock xadd -1`, önceki 0x80000001 ise
//! [x+0x50] olayını kurar; bekleyen game+0x5098940). İşlevin iki çağrısı yama yerlerinde
//! (`sites/sys.patches.txt`, call-hook): kaç kez çağrıldığını ve dönüşte ilk argümanın +0x48
//! sözcüğünü sayar. Davranış değişmez: asıl işlev aynı argümanlarla önce çağrılır.

use std::sync::atomic::{AtomicU64, Ordering};

static DONE_A: host::Counter = host::Counter::new("sys: game job completion calls, site a (game+0x5009b3e)");
static DONE_B: host::Counter = host::Counter::new("sys: game job completion calls, site b (game+0x500b899)");
static LAST_A: AtomicU64 = AtomicU64::new(0);
static LAST_B: AtomicU64 = AtomicU64::new(0);

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(p: isize, at: usize, out: *mut u32, len: usize, read: *mut usize) -> i32;
}

/// The word at `at`, or None when the address cannot be read (never faults).
fn word(at: usize) -> Option<u32> {
    let mut v = 0u32;
    let mut n = 0usize;
    (unsafe { ReadProcessMemory(GetCurrentProcess(), at, &mut v, 4, &mut n) } != 0 && n == 4).then_some(v)
}

fn seen(c: &'static host::Counter, last: &AtomicU64, rcx: usize) {
    let n = c.hit();
    let w = if rcx != 0 { word(rcx + 0x48) } else { None };
    // Upper half: the first argument's low 32 bits; lower half: the word (or ffffffff unreadable).
    last.store(((rcx as u64 & 0xffff_ffff) << 32) | w.unwrap_or(u32::MAX) as u64, Ordering::Relaxed);
    if n.is_power_of_two() || n % 5000 == 0 {
        host::meter::gauge(if std::ptr::eq(c, &DONE_A) { "sys: job site a last word +0x48" } else { "sys: job site b last word +0x48" },
            w.map_or(-1.0, |w| w as f64));
    }
}

pub(crate) unsafe extern "system" fn done_a(_ret: usize, rcx: usize, _rdx: usize, _r8: usize, _r9: usize) {
    seen(&DONE_A, &LAST_A, rcx);
}

pub(crate) unsafe extern "system" fn done_b(_ret: usize, rcx: usize, _rdx: usize, _r8: usize, _r9: usize) {
    seen(&DONE_B, &LAST_B, rcx);
}

/// For the stall dump: the last call of each site, as `low32(arg) : word`.
pub fn last() -> String {
    let f = |v: u64| format!("{:08x}:{:08x}", v >> 32, v & 0xffff_ffff);
    format!("a {} ({}) b {} ({})", DONE_A.get(), f(LAST_A.load(Ordering::Relaxed)), DONE_B.get(), f(LAST_B.load(Ordering::Relaxed)))
}
