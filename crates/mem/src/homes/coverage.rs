//! Observed GPU ranges in an opened PC heap. The page counts describe declared
//! ranges and lookup addresses, independently of DXGI residency and shader fetches.

use super::Access;
use crate::PAGE;
use std::sync::{Mutex, OnceLock};

pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("VICTORY_MEM_NONLOCAL_CENSUS").as_deref() == Ok("1"))
}

#[derive(Debug)]
pub(crate) struct Coverage {
    size: u64,
    what: &'static str,
    pages: Mutex<Pages>,
}

#[derive(Debug, Default)]
struct Pages {
    flags: Vec<u8>,
    outside: bool,
    reported: Option<([usize; 5], bool)>,
}

const UNSIZED: u8 = 1 << 3;

impl Coverage {
    pub(super) fn new(size: u64, what: &'static str) -> Self {
        let flags = vec![0; size.div_ceil(PAGE as u64) as usize];
        Self { size, what, pages: Mutex::new(Pages { flags, ..Pages::default() }) }
    }

    pub(super) fn observe(&self, offset: u64, bytes: u64, contiguous: u64, access: Access) {
        let mut p = self.pages.lock().unwrap();
        let requested = bytes.max(1);
        if requested > self.size.saturating_sub(offset) || requested > contiguous {
            p.outside = true;
        }
        let observed = requested.min(contiguous).min(self.size.saturating_sub(offset));
        if observed == 0 {
            return;
        }
        let first = (offset / PAGE as u64) as usize;
        let last = (offset + observed).div_ceil(PAGE as u64) as usize;
        let bit = if bytes == 0 { UNSIZED } else { 1 << access as u8 };
        for page in &mut p.flags[first..last] {
            *page |= bit;
        }
    }

    pub(super) fn report(&self, key: usize, backing: &str) -> Option<String> {
        let mut p = self.pages.lock().unwrap();
        let counts = p.counts();
        let snapshot = (counts, p.outside);
        if p.reported == Some(snapshot) {
            return None;
        }
        p.reported = Some(snapshot);
        let [read, write, unknown, starts, observed] = counts;
        Some(format!(
            "mem: low ram: non-local census {backing} {key:#x} {}, opened bytes {}, 64 KiB pages read {read}, write {write}, unknown access {unknown}, unsized starts {starts}, observed union {observed}, unobserved {}, range exceeds home {}",
            self.what, self.size, p.flags.len() - observed, p.outside,
        ))
    }
}

impl Pages {
    fn counts(&self) -> [usize; 5] {
        let mut counts = [0; 5];
        for &page in &self.flags {
            for (bit, count) in counts[..4].iter_mut().enumerate() {
                *count += usize::from(page & (1 << bit) != 0);
            }
            counts[4] += usize::from(page != 0);
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_and_unsized_ranges_count_distinct_pages() {
        let page = PAGE as u64;
        let coverage = Coverage::new(4 * page, "test");
        coverage.observe(page - 1, 2, 3 * page, Access::Read);
        coverage.observe(page - 1, 2, 3 * page, Access::Read);
        coverage.observe(page, page, page, Access::Write);
        coverage.observe(3 * page, 0, page, Access::Unknown);
        assert_eq!(coverage.pages.lock().unwrap().counts(), [2, 1, 0, 1, 3]);

        coverage.observe(2 * page - 1, 2, 1, Access::Unknown);
        let p = coverage.pages.lock().unwrap();
        assert_eq!(p.counts(), [2, 1, 1, 1, 3]);
        assert!(p.outside);
    }
}
