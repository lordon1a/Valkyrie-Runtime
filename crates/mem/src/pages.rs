//! Physical pages as pages of sections, mapped as section views into real Windows placeholders,
//! exactly where and when the game maps them.
//!
//! One `XMemAllocatePhysicalPages` call is one pagefile-backed section, committed whole (SEC_COMMIT,
//! so a Direct3D 12 heap can later be opened over it). A page's number is its index in one
//! process-wide index space, shifted left by 4: the game stores `page >> 4` in 21-bit fields
//! and uses 0 for "no page" (exe: X-73, X-76), so indices start at 1 and stay below 2^21.

use std::collections::BTreeMap;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::GetCurrentProcess;

pub const PAGE: usize = 0x10000;
/// The game packs `page >> 4` into 21 bits: a real limit of the game's own encoding.
const INDEX_LIMIT: u64 = 1 << 21;

pub(crate) const SPLIT: VIRTUAL_FREE_TYPE = VIRTUAL_FREE_TYPE(0x8000 | 0x2); // MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER
const COALESCE: VIRTUAL_FREE_TYPE = VIRTUAL_FREE_TYPE(0x8000 | 0x1); // MEM_RELEASE | MEM_COALESCE_PLACEHOLDERS

static SECTIONS_MADE: host::Counter = host::Counter::new("mem: physical-page sections made");
static PAGES_MAPPED: host::Counter = host::Counter::new("mem: pages mapped");
static PAGES_UNMAPPED: host::Counter = host::Counter::new("mem: pages unmapped");
static VIEWS_SPLIT: host::Counter = host::Counter::new("mem: views split by a partial unmap");
static INDICES_REUSED: host::Counter = host::Counter::new("mem: page-number ranges reused after a free");

/// A map or unmap, as lane E (`stream`) and anyone else listening sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapEvent {
    /// `len` bytes at `va` now show `section`'s bytes from `offset`.
    Mapped { va: usize, len: usize, section: usize, offset: u64 },
    /// `len` bytes at `va` show no page any more.
    Unmapped { va: usize, len: usize },
}

struct Section {
    handle: usize,
    first: u64,
    pages: u64,
    /// Pages not yet freed by the game.
    live: u64,
    /// Views still showing it (Windows keeps the section alive for them; we keep the handle to remap).
    views: u64,
    flags: u64,
    /// mem's own view of the whole section (0 until first asked), for `page_bytes`.
    own: usize,
    /// Where each page sits in the section when not at its own index (`lay_out`): page i at slot
    /// `slot[i]` (`NO_SLOT`: not placed yet, at its own index).
    slot: Option<Vec<u32>>,
    /// Mapped at least once (a section is laid out only before its first map).
    mapped: bool,
    /// Tek Ev (K1): a reserved section (SEC_RESERVE) commits a 64 KiB page at its first map or
    /// read; one bit per page in the section. None: committed whole (SEC_COMMIT).
    committed: Option<Vec<u64>>,
    /// Release on send, stage B (30.11, `VICTORY_POOL_SPLIT=1`): a large reserved section made as
    /// one 64 KiB section per page, each created at its first use; 0 = not made yet. `handle` is
    /// then 0 and `own` is a placeholder reservation of the whole size holding each page's own
    /// view at its offset, so pointers into it stay contiguous as before. Lets a page's commit be
    /// given back alone (stage C) by closing its section.
    split: Option<Vec<usize>>,
}

/// Tek Ev (K1, 30.11): the streaming pool's 6236 MiB section was committed whole at boot, the
/// largest single charge on the PC's commit (K1_RONTGEN.md). A section of 1 GiB or more is now
/// reserved, and each page committed when the game first maps it or mem first reads it; a
/// section opened as a Direct3D 12 heap is committed whole first. `VICTORY_TEK_EV=0`: the old way.
pub(crate) fn tek_ev() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_TEK_EV").as_deref() != Ok("0"))
}
const RESERVE_FROM: u64 = 1 << 30;

/// Release on send, stage B: see `Section::split`. Off by default until measured.
pub(crate) fn pool_split() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_POOL_SPLIT").as_deref() == Ok("1"))
}
static SPLIT_SECTIONS: host::Counter = host::Counter::new("mem: large sections made page by page (VICTORY_POOL_SPLIT)");
static SPLIT_PAGES_MADE: host::Counter = host::Counter::new("mem: page sections made at first use (VICTORY_POOL_SPLIT)");
static SPLIT_REFUSED: host::Counter = host::Counter::new("mem: page sections Windows refused (VICTORY_POOL_SPLIT)");
static SPLIT_NOT_HEAP: host::Counter = host::Counter::new("mem: a page-by-page section asked to open as one heap (refused)");
static RESERVED_SECTIONS: host::Counter = host::Counter::new("mem: sections reserved, committed page by page at first use (Tek Ev)");
pub(crate) static PAGES_COMMITTED: host::Counter = host::Counter::new("mem: reserved sections' 64 KiB pages committed at first use (Tek Ev)");
static COMMIT_REFUSED: host::Counter = host::Counter::new("mem: reserved section pages Windows refused to commit");

const NO_SLOT: u32 = u32::MAX;
static LAID_OUT: host::Counter = host::Counter::new("mem: pages laid out in their section by the address they are mapped at (the graphics heap)");
pub(crate) static NOT_LAID_OUT: host::Counter = host::Counter::new("mem: pages that could not be laid out by address (mapped before, or a slot taken)");

#[derive(Clone, Copy)]
struct View {
    len: usize,
    section: usize,
    offset: u64,
}

pub(crate) struct Pages {
    sections: Vec<Option<Section>>,
    by_first: BTreeMap<u64, usize>,
    free: BTreeMap<u64, u64>,
    next: u64,
    views: BTreeMap<usize, View>,
}

fn process() -> HANDLE {
    unsafe { GetCurrentProcess() }
}

/// Cut `[va, va+len)` out of the placeholder holding it, as a placeholder of its own.
/// Fails harmlessly when the range already is one.
pub(crate) fn split(va: usize, len: usize) -> bool {
    unsafe { VirtualFree(va as _, len, SPLIT).is_ok() }
}

impl Pages {
    pub(crate) const fn new() -> Self {
        Self { sections: Vec::new(), by_first: BTreeMap::new(), free: BTreeMap::new(), next: 1, views: BTreeMap::new() }
    }

    /// Make `count` pages: one section. Returns their numbers.
    /// Pages handed out and not freed (XMEM_WORKING_SET_STATISTICS' physical page count).
    pub(crate) fn allocated(&self) -> u64 {
        self.next - 1 - self.free.values().sum::<u64>()
    }

    pub(crate) fn alloc(&mut self, flags: u64, count: u64) -> Option<Vec<u64>> {
        if count == 0 {
            return Some(Vec::new());
        }
        // ponytail: first fit over unmerged freed ranges; merge neighbours if the game churns page allocations.
        let reuse = self.free.iter().find(|(_, &n)| n >= count).map(|(&f, &n)| (f, n));
        let first = match reuse {
            Some((f, n)) => {
                self.free.remove(&f);
                if n > count {
                    self.free.insert(f + count, n - count);
                }
                INDICES_REUSED.hit();
                f
            }
            None => {
                if self.next + count > INDEX_LIMIT {
                    host::log!("mem: XMemAllocatePhysicalPages: {count} pages past the game's 21-bit page numbers ({} in use)", self.next - 1);
                    gap!("mem: physical pages past the game's 21-bit page-number field");
                    return None; // the console's failure: no pages
                }
                let f = self.next;
                self.next += count;
                f
            }
        };
        let bytes = count * PAGE as u64;
        let reserve = tek_ev() && bytes >= RESERVE_FROM;
        if reserve && pool_split() {
            let own = unsafe { VirtualAlloc2(None, None, bytes as usize, MEM_RESERVE | MEM_RESERVE_PLACEHOLDER, PAGE_NOACCESS.0, None) } as usize;
            if own == 0 {
                host::log!("mem: XMemAllocatePhysicalPages: no address room of {} MiB for a page-by-page section: {:?}", bytes >> 20, unsafe { GetLastError() });
                self.free.insert(first, count);
                return None;
            }
            SECTIONS_MADE.hit();
            SPLIT_SECTIONS.hit();
            host::log!("mem: section of {} MiB made page by page (VICTORY_POOL_SPLIT): each 64 KiB page its own section at first use", bytes >> 20);
            let id = self.sections.len();
            self.sections.push(Some(Section { handle: 0, first, pages: count, live: count, views: 0, flags, own, slot: None, mapped: false, committed: None, split: Some(vec![0; count as usize]) }));
            self.by_first.insert(first, id);
            return Some((first..first + count).map(|i| i << 4).collect());
        }
        let kind = if reserve { SEC_RESERVE } else { SEC_COMMIT };
        let h = unsafe {
            CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE | kind, (bytes >> 32) as u32, bytes as u32, None)
        };
        let h = match h {
            Ok(h) => h,
            Err(e) => {
                host::log!("mem: XMemAllocatePhysicalPages: a section of {} MiB refused by Windows: {e}", bytes >> 20);
                gozlem::alarm::event("BELLEK", &format!("Windows {} MiB bölümü reddetti: {e}", bytes >> 20));
                self.free.insert(first, count);
                return None;
            }
        };
        SECTIONS_MADE.hit();
        let id = self.sections.len();
        if self.sections.len() == self.sections.capacity() {
            crate::GROWTH.hit();
        }
        if reserve {
            RESERVED_SECTIONS.hit();
            host::log!("mem: section of {} MiB reserved (Tek Ev): pages committed at first map or read", bytes >> 20);
        }
        let committed = reserve.then(|| vec![0u64; (count as usize).div_ceil(64)]);
        self.sections.push(Some(Section { handle: h.0 as usize, first, pages: count, live: count, views: 0, flags, own: 0, slot: None, mapped: false, committed, split: None }));
        self.by_first.insert(first, id);
        Some((first..first + count).map(|i| i << 4).collect())
    }

    /// A page number back to (section, byte offset).
    pub(crate) fn lookup(&self, page: u64) -> Option<(usize, u64)> {
        if page == 0 || page & 0xf != 0 {
            return None;
        }
        let i = page >> 4;
        let (_, &id) = self.by_first.range(..=i).next_back()?;
        let s = self.sections[id].as_ref()?;
        let k = i.checked_sub(s.first).filter(|&k| k < s.pages)?;
        let at = s.slot.as_ref().map_or(k, |v| if v[k as usize] == NO_SLOT { k } else { v[k as usize] as u64 });
        Some((id, at * PAGE as u64))
    }

    /// Before `pages` are mapped at `va`: place each in its section at `va`'s offset from `base`,
    /// so a section the size of the reservation `[base, base+size)` holds its pages in the
    /// reservation's address order (the graphics heap: the game maps its one page set into five
    /// parts in an order of its own and reads three parts as one buffer, exe: X-75, X-416).
    /// Only a section never mapped before and exactly the reservation's size.
    pub(crate) fn lay_out(&mut self, va: usize, pages: &[u64], base: usize, size: usize) {
        for (n, &p) in pages.iter().enumerate() {
            let Some((id, _)) = self.lookup(p) else { continue };
            let s = self.sections[id].as_mut().unwrap();
            if s.pages as usize * PAGE != size {
                continue;
            }
            if s.slot.is_none() {
                if s.mapped || s.own != 0 {
                    NOT_LAID_OUT.hit();
                    continue;
                }
                s.slot = Some(vec![NO_SLOT; s.pages as usize]);
            }
            let k = ((p >> 4) - s.first) as usize;
            let want = ((va + n * PAGE - base) / PAGE) as u32;
            let v = s.slot.as_mut().unwrap();
            if v[k] == NO_SLOT {
                if v.contains(&want) {
                    NOT_LAID_OUT.hit();
                    continue;
                }
                v[k] = want;
                LAID_OUT.hit();
            }
        }
    }

    /// The game frees pages (any subset, any order). A section goes when its last page goes.
    pub(crate) fn free(&mut self, pages: &[u64]) -> usize {
        let mut unknown = 0;
        for &p in pages {
            let Some((id, _)) = self.lookup(p) else {
                unknown += 1;
                continue;
            };
            let s = self.sections[id].as_mut().unwrap();
            s.live -= 1;
            if s.live == 0 {
                self.by_first.remove(&s.first);
                self.free.insert(s.first, s.pages);
                if s.views == 0 {
                    self.close(id);
                }
            }
        }
        unknown
    }

    fn close(&mut self, id: usize) {
        if let Some(s) = self.sections[id].take() {
            if let Some(handles) = &s.split {
                unsafe {
                    for (k, &h) in handles.iter().enumerate() {
                        // Tek Ev C: released (nothing behind it), or brought back by a touch.
                        let h = if h == crate::release::RELEASED { crate::release::forget(id, k).unwrap_or(0) } else { h };
                        if h != 0 {
                            let _ = UnmapViewOfFile2(process(), MEMORY_MAPPED_VIEW_ADDRESS { Value: (s.own + k * PAGE) as _ }, MEM_PRESERVE_PLACEHOLDER);
                            let _ = CloseHandle(HANDLE(h as _));
                        }
                    }
                    let _ = VirtualFree(s.own as _, s.pages as usize * PAGE, COALESCE);
                    let _ = VirtualFree(s.own as _, 0, MEM_RELEASE);
                }
                return;
            }
            unsafe {
                if s.own != 0 {
                    let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: s.own as _ });
                }
                let _ = CloseHandle(HANDLE(s.handle as _));
            }
        }
    }

    pub(crate) fn section_handle(&self, id: usize) -> Option<HANDLE> {
        let s = self.sections.get(id)?.as_ref()?;
        if s.split.is_some() {
            SPLIT_NOT_HEAP.hit();
            return None;
        }
        Some(HANDLE(s.handle as _))
    }

    /// Stage B: page `k` of a page-by-page section, made now if needed (its section, and mem's own
    /// view of it at `own + k * PAGE`). The page's section handle.
    fn split_page(&mut self, id: usize, k: usize) -> Option<HANDLE> {
        let s = self.sections.get_mut(id)?.as_mut()?;
        let own = s.own;
        let handles = s.split.as_mut()?;
        if handles[k] == crate::release::RELEASED {
            // Tek Ev C: released; back at every view before mem uses it.
            let h = crate::release::take_back(id, k)?;
            handles[k] = h;
            return Some(HANDLE(h as _));
        }
        if handles[k] != 0 {
            return Some(HANDLE(handles[k] as _));
        }
        let h = match unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE | SEC_COMMIT, 0, PAGE as u32, None) } {
            Ok(h) => h,
            Err(e) => {
                if SPLIT_REFUSED.hit() <= 4 {
                    host::log!("mem: a 64 KiB page section refused by Windows: {e}");
                    gozlem::alarm::event("BELLEK", &format!("64 KiB sayfa bölümü reddedildi: {e}"));
                }
                return None;
            }
        };
        let at = own + k * PAGE;
        let try_map = || unsafe { MapViewOfFile3(h, Some(process()), Some(at as _), 0, PAGE, MEM_REPLACE_PLACEHOLDER, PAGE_READWRITE.0, None).Value as usize == at };
        if !(try_map() || (split(at, PAGE) && try_map())) {
            host::log!("mem: our own view of a page section at {at:#x} refused: {:?}", unsafe { GetLastError() });
            unsafe {
                let _ = CloseHandle(h);
            }
            return None;
        }
        handles[k] = h.0 as usize;
        SPLIT_PAGES_MADE.hit();
        Some(h)
    }

    /// Tek Ev C: release page `k` of page-by-page section `id` (sent to the card, untouched since).
    pub(crate) fn release_page(&mut self, id: usize, k: usize, rel: &mut crate::release::Rel) -> bool {
        let Some(s) = self.sections.get_mut(id).and_then(|s| s.as_mut()) else { return false };
        let own = s.own + k * PAGE;
        let Some(handles) = s.split.as_mut() else { return false };
        if k >= handles.len() || handles[k] == 0 || handles[k] == crate::release::RELEASED {
            return false;
        }
        let h = handles[k];
        let views = self.views_of(id, (k * PAGE) as u64);
        if !crate::release::release(id, k, h, own, views, rel) {
            return false;
        }
        self.sections[id].as_mut().unwrap().split.as_mut().unwrap()[k] = crate::release::RELEASED;
        true
    }

    pub(crate) fn section_flags(&self, id: usize) -> Option<u64> {
        self.sections.get(id)?.as_ref().map(|s| s.flags)
    }

    /// What backs `va`: (section, byte offset), if a page is mapped there.
    pub(crate) fn page_at(&self, va: usize) -> Option<(usize, u64)> {
        let (&b, v) = self.views.range(..=va).next_back()?;
        (va < b + v.len).then(|| (v.section, v.offset + (va - b) as u64))
    }

    /// The end of the view holding `va`, if one does.
    pub(crate) fn view_end(&self, va: usize) -> Option<usize> {
        let (&b, v) = self.views.range(..=va).next_back()?;
        (va < b + v.len).then_some(b + v.len)
    }

    /// Like `page_at`, with the bytes from `va` that stay contiguous in both the address space
    /// and the section, across adjacent views.
    pub(crate) fn view_at(&self, va: usize) -> Option<(usize, u64, usize)> {
        let (&b, v) = self.views.range(..=va).next_back()?;
        if va >= b + v.len {
            return None;
        }
        let (sec, off) = (v.section, v.offset + (va - b) as u64);
        let mut end = b + v.len;
        while let Some(n) = self.views.get(&end).filter(|n| n.section == sec && n.offset == off + (end - va) as u64) {
            end += n.len;
        }
        Some((sec, off, end - va))
    }

    /// A processor pointer to a page's bytes, through mem's own view of its whole section
    /// (made at the first ask; it is no mapping of the game's).
    pub(crate) fn page_bytes(&mut self, page: u64) -> Option<*mut u8> {
        let (id, off) = self.lookup(page)?;
        if self.sections[id].as_ref()?.split.is_some() {
            self.split_page(id, off as usize / PAGE)?;
            return Some((self.sections[id].as_ref()?.own + off as usize) as *mut u8);
        }
        let s = self.sections[id].as_mut()?;
        if s.own == 0 {
            let v = unsafe { MapViewOfFile3(HANDLE(s.handle as _), Some(process()), None, 0, 0, VIRTUAL_ALLOCATION_TYPE(0), PAGE_READWRITE.0, None) };
            if v.Value.is_null() {
                host::log!("mem: our own view of a section of {} MiB refused: {:?}", (s.pages as usize * PAGE) >> 20, unsafe { GetLastError() });
                return None;
            }
            s.own = v.Value as usize;
        }
        let own = s.own;
        if !self.commit(id, off, PAGE, own + off as usize) {
            return None;
        }
        Some((own + off as usize) as *mut u8)
    }

    /// Tek Ev: commit the pages of section `id` from byte `off` for `len` bytes, seen at `va` (a
    /// view of them), that are not committed yet. True when they are (or the section is whole).
    fn commit(&mut self, id: usize, off: u64, len: usize, va: usize) -> bool {
        let Some(bits) = self.sections.get_mut(id).and_then(|s| s.as_mut()).and_then(|s| s.committed.as_mut()) else {
            return true;
        };
        let first = (off / PAGE as u64) as usize;
        let n = len.div_ceil(PAGE);
        let mut k = 0;
        while k < n {
            let i = first + k;
            if bits[i / 64] >> (i % 64) & 1 == 1 {
                k += 1;
                continue;
            }
            // A run of uncommitted pages: one call.
            let mut m = 1;
            while k + m < n && bits[(i + m) / 64] >> ((i + m) % 64) & 1 == 0 {
                m += 1;
            }
            if unsafe { VirtualAlloc(Some((va + k * PAGE) as _), m * PAGE, MEM_COMMIT, PAGE_READWRITE) }.is_null() {
                if COMMIT_REFUSED.hit() <= 4 {
                    host::log!("mem: {} MiB of a reserved section refused at commit: {:?}", (m * PAGE) >> 20, unsafe { GetLastError() });
                    gozlem::alarm::event("BELLEK", &format!("ayrılmış bölümün {} MiB'ı commit edilemedi", (m * PAGE) >> 20));
                }
                return false;
            }
            for j in i..i + m {
                bits[j / 64] |= 1 << (j % 64);
            }
            PAGES_COMMITTED.add(m as u64);
            k += m;
        }
        true
    }

    /// Tek Ev: the whole section committed (before it is opened as a Direct3D 12 heap).
    pub(crate) fn commit_all(&mut self, id: usize) -> bool {
        let Some(s) = self.sections.get(id).and_then(|s| s.as_ref()) else { return false };
        if s.split.is_some() {
            SPLIT_NOT_HEAP.hit();
            return false;
        }
        if s.committed.is_none() {
            return true;
        }
        let pages = s.pages;
        if self.page_bytes(((s.first) << 4) as u64).is_none() {
            return false;
        }
        let own = self.sections[id].as_ref().unwrap().own;
        self.commit(id, 0, pages as usize * PAGE, own)
    }

    /// mem's own view of the whole section (made if needed): its base, for opening the section's
    /// pages as a heap by address (sızıntı düzeltmesi, 30.11).
    pub(crate) fn own_view(&mut self, id: usize) -> Option<usize> {
        let s = self.sections.get(id)?.as_ref()?;
        if s.split.is_some() {
            SPLIT_NOT_HEAP.hit();
            return None;
        }
        let first = s.first;
        self.page_bytes(first << 4)?;
        self.sections[id].as_ref().map(|s| s.own)
    }

    /// Teşhis: (bayraklar, canlı sayfa, görünüm sayısı, oyunun eşlediği mi).
    pub(crate) fn section_info(&self, id: usize) -> Option<(u64, u64, u64, bool)> {
        self.sections.get(id)?.as_ref().map(|s| (s.flags, s.live, s.views, s.mapped))
    }

    pub(crate) fn section_pages(&self, id: usize) -> Option<u64> {
        self.sections.get(id)?.as_ref().map(|s| s.pages)
    }

    /// Live page bytes by the kind of the region each section shows in (`kind_at(va)`, 1..=4),
    /// and the live bytes of sections shown nowhere.
    pub(crate) fn bytes_by_kind(&self, kind_at: impl Fn(usize) -> Option<usize>) -> ([usize; 4], usize) {
        let mut kind = vec![0usize; self.sections.len()];
        for (&va, v) in &self.views {
            if kind[v.section] == 0 {
                kind[v.section] = kind_at(va).unwrap_or(0);
            }
        }
        let (mut by, mut nowhere) = ([0usize; 4], 0);
        for (id, s) in self.sections.iter().enumerate() {
            let Some(s) = s else { continue };
            let b = s.live as usize * PAGE;
            match kind[id] {
                k @ 1..=4 => by[k - 1] += b,
                _ => nowhere += b,
            }
        }
        (by, nowhere)
    }

    /// The views in `[lo, hi)`: (address, length).
    pub(crate) fn views_in(&self, lo: usize, hi: usize) -> Vec<(usize, usize)> {
        if hi <= lo {
            return Vec::new();
        }
        self.views.range(lo..hi).map(|(&va, v)| (va, v.len)).collect()
    }

    /// Every address at which byte `offset` of section `id` shows now.
    pub(crate) fn views_of(&self, id: usize, offset: u64) -> Vec<usize> {
        self.views.iter().filter(|(_, v)| v.section == id && offset >= v.offset && offset < v.offset + v.len as u64).map(|(&va, v)| va + (offset - v.offset) as usize).collect()
    }

    /// The game page number of page `i` of section `id`.
    pub(crate) fn page_number(&self, id: usize, i: u64) -> Option<u64> {
        let s = self.sections.get(id)?.as_ref()?;
        (i < s.pages).then(|| (s.first + i) << 4)
    }

    pub(crate) fn mapped_bytes_in(&self, base: usize, size: usize) -> usize {
        self.views.range(base..base + size).map(|(_, v)| v.len).sum()
    }

    /// Map `pages` at `va`, one 64 KiB page each, replacing whatever was there.
    pub(crate) fn map(&mut self, va: usize, pages: &[u64], ev: &mut Vec<MapEvent>) -> bool {
        self.unmap(va, pages.len() * PAGE, ev);
        let mut i = 0;
        while i < pages.len() {
            let Some((sec, off)) = self.lookup(pages[i]) else {
                host::log!("mem: map at {:#x}: page {:#x} is not one of ours", va + i * PAGE, pages[i]);
                return false;
            };
            if let Some(s) = self.sections[sec].as_mut() {
                s.mapped = true;
            }
            // One view for a run of consecutive pages of one section.
            let mut n = 1;
            while i + n < pages.len() && self.lookup(pages[i + n]) == Some((sec, off + (n * PAGE) as u64)) {
                n += 1;
            }
            if !self.map_run(va + i * PAGE, n * PAGE, sec, off, ev) {
                return false;
            }
            i += n;
        }
        if !pages.is_empty() {
            PAGES_MAPPED.add(pages.len() as u64);
        }
        true
    }

    pub(crate) fn map_run(&mut self, va: usize, len: usize, sec: usize, off: u64, ev: &mut Vec<MapEvent>) -> bool {
        if self.sections[sec].as_ref().is_some_and(|s| s.split.is_some()) {
            // Stage B: one view per page, each of its own page section.
            for k in 0..len / PAGE {
                let (at, o) = (va + k * PAGE, off + (k * PAGE) as u64);
                // Tek Ev C: a released page shown at one more address stays released.
                let released = self.sections[sec].as_ref().and_then(|s| s.split.as_ref()).is_some_and(|h| h[o as usize / PAGE] == crate::release::RELEASED);
                if released && crate::release::add_view(sec, o as usize / PAGE, at) {
                    self.views.insert(at, View { len: PAGE, section: sec, offset: o });
                    self.sections[sec].as_mut().unwrap().views += 1;
                    continue;
                }
                let Some(h) = self.split_page(sec, o as usize / PAGE) else { return false };
                let try_map = || unsafe { MapViewOfFile3(h, Some(process()), Some(at as _), 0, PAGE, MEM_REPLACE_PLACEHOLDER, PAGE_READWRITE.0, None).Value as usize == at };
                if !(try_map() || (split(at, PAGE) && try_map())) {
                    host::log!("mem: MapViewOfFile3 of a page section at {at:#x} refused: {:?}", unsafe { GetLastError() });
                    return false;
                }
                self.views.insert(at, View { len: PAGE, section: sec, offset: o });
                self.sections[sec].as_mut().unwrap().views += 1;
            }
            ev.push(MapEvent::Mapped { va, len, section: sec, offset: off });
            return true;
        }
        let h = self.section_handle(sec).unwrap();
        let try_map = || unsafe {
            MapViewOfFile3(h, Some(process()), Some(va as _), off, len, MEM_REPLACE_PLACEHOLDER, PAGE_READWRITE.0, None).Value as usize == va
        };
        let ok = try_map() || (split(va, len) && try_map());
        if !ok {
            if len > PAGE {
                // The range spans placeholders cut earlier: page by page always fits.
                return (0..len / PAGE).all(|k| self.map_run(va + k * PAGE, PAGE, sec, off + (k * PAGE) as u64, ev));
            }
            host::log!("mem: MapViewOfFile3 at {va:#x} refused: {:?}", unsafe { GetLastError() });
            return false;
        }
        if !self.commit(sec, off, len, va) {
            return false;
        }
        self.views.insert(va, View { len, section: sec, offset: off });
        self.sections[sec].as_mut().unwrap().views += 1;
        ev.push(MapEvent::Mapped { va, len, section: sec, offset: off });
        true
    }

    /// Unmap `[va, va+len)`. Views reaching outside it are cut: the parts outside are mapped again.
    pub(crate) fn unmap(&mut self, va: usize, len: usize, ev: &mut Vec<MapEvent>) {
        let end = va + len;
        let hit: Vec<(usize, View)> = self
            .views
            .range(..end)
            .rev()
            .take_while(|(&b, v)| b + v.len > va)
            .map(|(&b, &v)| (b, v))
            .collect();
        for (b, v) in hit {
            // Tek Ev C: a view of a released page is a placeholder already; it only leaves the list.
            let released = self.sections[v.section].as_ref().and_then(|s| s.split.as_ref()).is_some_and(|h| h[v.offset as usize / PAGE] == crate::release::RELEASED)
                && crate::release::drop_view(v.section, v.offset as usize / PAGE, b);
            self.views.remove(&b);
            if !released {
                unsafe {
                    if let Err(e) = UnmapViewOfFile2(process(), MEMORY_MAPPED_VIEW_ADDRESS { Value: b as _ }, MEM_PRESERVE_PLACEHOLDER) {
                        host::log!("mem: UnmapViewOfFile2 at {b:#x}: {e}");
                    }
                }
            }
            let (lo, hi) = (b.max(va), (b + v.len).min(end));
            PAGES_UNMAPPED.add(((hi - lo) / PAGE) as u64);
            ev.push(MapEvent::Unmapped { va: lo, len: hi - lo });
            let s = self.sections[v.section].as_mut().unwrap();
            s.views -= 1;
            // Keep the section open while we re-map the kept parts.
            if b < va || b + v.len > end {
                VIEWS_SPLIT.hit();
                if b < va {
                    self.map_run(b, va - b, v.section, v.offset, ev);
                }
                if b + v.len > end {
                    self.map_run(end, b + v.len - end, v.section, v.offset + (end - b) as u64, ev);
                }
            }
            let s = self.sections[v.section].as_ref().unwrap();
            if s.live == 0 && s.views == 0 {
                self.close(v.section);
            }
        }
    }

    /// Put the placeholder pieces of `[base, base+size)` back together once nothing is mapped in it,
    /// so the game's own `VirtualFree(base, 0, MEM_RELEASE)` frees the whole region.
    pub(crate) fn coalesce(&self, base: usize, size: usize) {
        if self.views.range(base..base + size).next().is_none() {
            unsafe {
                let _ = VirtualFree(base as _, size, COALESCE);
            }
        }
    }
}
