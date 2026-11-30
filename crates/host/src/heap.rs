//! Bellek defteri, Rust tarafı: runtime'ın kendi yığını (Vec, Box, HashMap...) ne kadar tutuyor.
//! 01.12 defteri (yr-1201-0138): mem'in tanımadığı özel bellek 34 s'de 7.7 GB, 82 s'de 10.6 GB,
//! 9 bin parça; bunun ne kadarının bizim tamponlarımız, ne kadarının sürücü olduğunu ayırmak için.
//! `app` bunu `#[global_allocator]` yapar; mem'in saniyelik döngüsü göstergeleri yazar.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Bytes live now, of them in blocks of 1 MiB or more, and the peak of live bytes.
pub static LIVE: AtomicU64 = AtomicU64::new(0);
pub static BIG_LIVE: AtomicU64 = AtomicU64::new(0);
pub static PEAK: AtomicU64 = AtomicU64::new(0);
const BIG: usize = 1 << 20;

pub struct Counting;

#[inline]
fn add(size: usize) {
    let now = LIVE.fetch_add(size as u64, Relaxed) + size as u64;
    if size >= BIG {
        BIG_LIVE.fetch_add(size as u64, Relaxed);
        PEAK.fetch_max(now, Relaxed);
    }
}

#[inline]
fn sub(size: usize) {
    LIVE.fetch_sub(size as u64, Relaxed);
    if size >= BIG {
        BIG_LIVE.fetch_sub(size as u64, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            add(l.size());
        }
        p
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = System.alloc_zeroed(l);
        if !p.is_null() {
            add(l.size());
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l);
        sub(l.size());
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = System.realloc(p, l, new);
        if !q.is_null() {
            sub(l.size());
            add(new);
        }
        q
    }
}

/// (live MiB, of it in blocks of 1 MiB or more, peak live MiB seen at a big allocation).
pub fn figures() -> (u64, u64, u64) {
    (LIVE.load(Relaxed) >> 20, BIG_LIVE.load(Relaxed) >> 20, PEAK.load(Relaxed) >> 20)
}
