//! Chunked opening of a big commit for the card (`VICTORY_MEM_CHUNKED_OPEN=1`, on by default with
//! `VICTORY_LOW_RAM=1`): the slow form's heap over a commit is opened per 64 MiB chunk at that
//! chunk's first bind, not over the whole commit at the first bind anywhere in it.
//!
//! The commit is not touched: the game's addresses, its one contiguous range and its bytes stay
//! as they are (nothing moved, nothing copied). Only what is opened for the card changes: each
//! chunk is its own `OpenExistingHeapFromAddress1` heap over `[chunk, chunk + 64 MiB + TAIL)`,
//! so only the chunks the card is given addresses in are pinned and counted against the card's
//! non-local budget (yigit11: 2,199 MB of the write-only pool and 1,172 MB of the coherent pool
//! opened whole, 173 MB and 10 MB of 64 KiB pages ever given to the card).
//!
//! A chunk's heap also holds the next chunk's first `TAIL` bytes (heaps opened from addresses
//! may overlap: the same pages pinned twice), so an unsized bind near a chunk's end (a root
//! view) still reads its bytes. A sized lookup reaching past that (`home_covering`, an index
//! buffer, a copy) gets one heap over every chunk it touches, opened once and kept: a buffer
//! across a chunk boundary is one buffer, as it was over the whole commit (X-703: the game's
//! views reach past their buffers' ends; X-416: views of an arena by offset).

use std::sync::atomic::{AtomicU8, Ordering};

/// A chunk's stride: 64 MiB, or `VICTORY_MEM_CHUNK_MB` (01.12, yr-1201-0347 census: the card
/// read 1-14 of a 64 MiB chunk's 1,056 pages, so 2.4 GB opened held ~3.4 GB of the card's shared
/// segment, pinned RAM, while the run paged 20-50 thousand pages a second from disk).
pub(crate) fn chunk() -> usize {
    static C: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *C.get_or_init(|| {
        let mb = std::env::var("VICTORY_MEM_CHUNK_MB").ok().and_then(|v| v.parse::<usize>().ok()).filter(|&m| m >= 1 && m <= 1024).unwrap_or(64);
        mb << 20
    })
}
/// What a chunk's heap holds past its stride (the next chunk's first bytes).
pub(crate) const TAIL: usize = 2 << 20;

/// 0: not read yet; 1: off; 2: on.
static ON: AtomicU8 = AtomicU8::new(0);

pub(crate) fn enabled() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => {
            let v = |k| std::env::var(k).ok();
            let on = match v("VICTORY_MEM_CHUNKED_OPEN").as_deref() {
                Some("1") => true,
                Some(_) => false,
                None => v("VICTORY_LOW_RAM").as_deref() == Some("1"),
            };
            ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
        x => x == 2,
    }
}

#[cfg(test)]
pub(crate) fn set_enabled(on: bool) {
    ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
}

/// The chunks of a commit of `size` bytes.
pub(crate) fn count(size: usize) -> usize {
    size.div_ceil(chunk())
}

/// The heap opened for a bind of `need` bytes (0: unsized) at `off` in a commit of `size` bytes,
/// as `(first chunk, last chunk, heap start, heap end)` in offsets from the commit's base; `None`
/// when the commit is not chunked (one chunk or less: the whole commit, as before).
pub(crate) fn span(size: usize, off: usize, need: u64) -> Option<(usize, usize, usize, usize)> {
    if size <= chunk() || off >= size {
        return None;
    }
    let first = off / chunk();
    let last_byte = off.saturating_add((need.max(1) - 1) as usize).min(size - 1);
    let mut last = first;
    while (last + 1) * chunk() + TAIL <= last_byte {
        last += 1;
    }
    Some((first, last, first * chunk(), ((last + 1) * chunk() + TAIL).min(size)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_cover_the_bind_and_stop_at_the_commit() {
        let m = 1usize << 20;
        let size = 200 * m; // chunks 0..3, the last of 8 MiB
        assert_eq!(count(size), 4);
        assert_eq!(span(64 * m, 0, 0), None, "one chunk: the whole commit, as before");
        assert_eq!(span(size, 100, 0), Some((0, 0, 0, 66 * m)));
        assert_eq!(span(size, 64 * m + 5, 8), Some((1, 1, 64 * m, 130 * m)));
        // Into the tail: still the one chunk's heap.
        assert_eq!(span(size, 64 * m - 4096, (2 * m + 4096) as u64), Some((0, 0, 0, 66 * m)));
        // Past the tail: one heap over both chunks (and the second's tail).
        assert_eq!(span(size, 64 * m - 4096, (2 * m + 4097) as u64), Some((0, 1, 0, 130 * m)));
        // The last chunk ends at the commit; a range past the commit stops there.
        assert_eq!(span(size, 199 * m, 0), Some((3, 3, 192 * m, size)));
        assert_eq!(span(size, 190 * m, (100 * m) as u64), Some((2, 3, 128 * m, size)));
        assert_eq!(span(size, size, 0), None);
    }
}
