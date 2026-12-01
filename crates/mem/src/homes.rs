//! Where the card reads a game GPU address: the Direct3D 12 buffer and offset holding its bytes.
//!
//! A game GPU address is the processor address of the same bytes. Each region's home is found at
//! the first lookup and kept:
//! - homes registered by a higher crate (`set_home`: e.g. `stream`'s card copy at arrival, or a
//!   `gfx` resource made over the placeholder area) come first, the innermost first;
//! - then enclosing homes (`set_outer_home`): the write-only pool's GPU upload heaps, or one
//!   buffer over a whole window, which the homes inside it do not erase and are not erased by;
//! - the slow form, every bind counted (`home_for`): a commit's PC memory opened as a heap
//!   (`OpenExistingHeapFromAddress`), or a placeholder page's section opened as a heap
//!   (`OpenExistingHeapFromFileMapping`), each with one buffer over it (a section's home runs
//!   only as far as the view, `contiguous`); a commit over 64 MiB is opened per chunk when
//!   `VICTORY_MEM_CHUNKED_OPEN=1` (`chunks`). By kind: the coherent pools are read-back memory
//!   (the card writes, the processor reads); anything else here is a gap, named by its count.

//!
//! A lookup takes one read lock and does arithmetic: each home's card address is worked out once,
//! when it is set (no driver call per bind).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, RwLock};
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D12::*;

use crate::Home;

mod chunks;
mod coverage;
use coverage::Coverage;
pub(crate) use coverage::enabled as nonlocal_census_enabled;

/// The home of a game GPU address.
#[derive(Clone, Debug)]
pub struct GpuHome {
    /// A buffer over the home.
    pub resource: ID3D12Resource,
    /// The byte offset of the address in `resource`.
    pub offset: u64,
    /// The real GPU address the card reads it at (`resource`'s address + `offset`); 0 for a texture.
    pub gpu: u64,
    /// Bytes from the address that stay contiguous in this home.
    pub contiguous: u64,
    /// 0: card memory. Else PC memory the card reads over the bus: 1 + the class of the region
    /// it lies in (`card_reads` counts the bytes bound there).
    pub pc: u8,
    pub(crate) coverage: Option<(Arc<Coverage>, Access)>,
}

impl GpuHome {
    /// A buffer's home (a texture's has no GPU address).
    pub fn is_buffer(&self) -> bool {
        self.gpu != 0
    }
}

#[derive(Clone)]
struct Res(ID3D12Resource);

/// Where a registration's resource goes when the registration is dropped (a home replaced or
/// cleared, an opened heap let go): gfx holds it until every list recorded so far has run
/// (`gfx::release_after_recorded`), so card memory a queued list may still read is never given
/// back under it. Unset (tests, before the device): released at once.
static RELEASE_LATER: std::sync::OnceLock<fn(ID3D12Resource)> = std::sync::OnceLock::new();

/// gfx's deferred release, for every registration's resource (set once, at device creation).
pub fn set_release_later(f: fn(ID3D12Resource)) {
    let _ = RELEASE_LATER.set(f);
}

impl Drop for Res {
    fn drop(&mut self) {
        if let Some(f) = RELEASE_LATER.get() {
            f(self.0.clone());
        }
    }
}
unsafe impl Send for Res {}
unsafe impl Sync for Res {}

/// A registered home: `len` bytes from its address live in `res` from `offset`; `gpu` is the
/// card address of `res` (0 for a texture), read once when the home is set.
#[derive(Clone)]
struct Entry {
    len: usize,
    res: Res,
    offset: u64,
    gpu: u64,
    /// An enclosing home's "are this address's bytes there yet" (stream's tiles), asked at
    /// every lookup that lands in it.
    filled: Option<fn(u64) -> bool>,
    /// `GpuHome::pc`, read once when the home is set.
    pc: u8,
}

impl Entry {
    fn new(va: usize, len: usize, r: &ID3D12Resource, offset: u64) -> Entry {
        // A texture has no GPU address (asking makes the debug layer warn).
        let buffer = unsafe { r.GetDesc() }.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER;
        // A placed resource answers with its heap's properties; a reserved one fails (tiles on the card).
        let mut p = D3D12_HEAP_PROPERTIES::default();
        // Buffers only: a texture's home is on the card, and asking a reserved texture raises
        // Direct3D error 901 at every home set (boot1: 15,531 of them, the start screen at 4 fps).
        let pc = buffer && unsafe { r.GetHeapProperties(Some(&mut p), None) }.is_ok() && !crate::ledger::local(&p);
        Entry { pc: if pc { pc_class(va) } else { 0 }, ..Entry::on_card(len, r, offset) }
    }

    /// A home over tiles (stream's window parts: reserved buffers, on the card): its heap is not
    /// asked (a reserved resource has none; asking raises Direct3D error 901).
    fn on_card(len: usize, r: &ID3D12Resource, offset: u64) -> Entry {
        let buffer = unsafe { r.GetDesc() }.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER;
        Entry { len, res: Res(r.clone()), offset, gpu: if buffer { unsafe { r.GetGPUVirtualAddress() } } else { 0 }, filled: None, pc: 0 }
    }

    fn gpu_at(&self, base: usize, va: usize, bytes: u64) -> (u64, u64) {
        let offset = self.offset + (va - base) as u64;
        reads(self.pc, bytes, Use::Bind);
        (if self.gpu != 0 { self.gpu + offset } else { 0 }, (base + self.len - va) as u64)
    }
    fn at(&self, base: usize, va: usize) -> GpuHome {
        let offset = self.offset + (va - base) as u64;
        GpuHome { resource: self.res.0.clone(), offset, gpu: if self.gpu != 0 { self.gpu + offset } else { 0 }, contiguous: (base + self.len - va) as u64, pc: self.pc, coverage: None }
    }
}

/// Registered by higher crates (`set_home`): va -> home. They do not overlap one another.
static INNER: RwLock<BTreeMap<usize, Entry>> = RwLock::new(BTreeMap::new());
/// Enclosing homes (`set_outer_home`), few: (va, home).
static OUTER: RwLock<Vec<(usize, Entry)>> = RwLock::new(Vec::new());

#[derive(Default)]
struct Opened {
    /// Commits opened as heaps for the card (slow form), by region base.
    regions: HashMap<usize, Arc<OpenedBuffer>>,
    /// Sections opened as heaps, by section id.
    sections: HashMap<usize, Arc<OpenedBuffer>>,
    /// Chunks of commits opened as heaps (`chunks`), by (region base, first chunk, last chunk).
    chunks: HashMap<(usize, usize, usize), Arc<OpenedBuffer>>,
}

struct OpenedBuffer {
    resource: Res,
    coverage: Option<Arc<Coverage>>,
}

static OPENED_HEAPS: Mutex<Option<Opened>> = Mutex::new(None);
static UNFILLED: host::Counter = host::Counter::new("mem: binds into the streaming window over tiles with no bytes yet (they read zeros)");
static NO_HOME: host::Counter = host::Counter::new("mem: GPU addresses with no home");
static BEFORE_CARD: host::Counter = host::Counter::new("mem: card-only commit looked up before its card resource was made (answered none)");
static NO_DEVICE: host::Counter = host::Counter::new("mem: GPU homes asked before the device");
static OPENED: host::Counter = host::Counter::new("mem: PC memory opened as a Direct3D 12 heap for the card (slow form)");
static SLOW_BINDS: host::Counter = host::Counter::new("mem: card bound PC memory (slow form), every bind");

/// How the card uses a bind, for the slow-form count (`home_for`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    /// Shader reads, vertex and index buffers, copy sources.
    Read,
    /// Unordered access, copy destinations, render targets.
    Write,
    /// The caller did not say (`home`).
    Unknown,
}

/// Binds the card made into PC memory, by region class and access (read, write, unknown).
static SLOW: [[std::sync::atomic::AtomicU64; 3]; 32] = [const { [const { std::sync::atomic::AtomicU64::new(0) }; 3] }; 32];

fn slow_bind(what: &'static str, a: Access) {
    SLOW_BINDS.hit();
    let k = crate::class_index(what);
    SLOW[k.min(31)][a as usize].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// The slow-form binds so far, by class, and the bytes bound in PC memory the card reads over
/// the bus (`card_reads`): "class reads r, writes w, unknown u, bound b MB, views v MB; ..."
/// (empty: none).
pub fn slow_line() -> String {
    let mut out = Vec::new();
    for (k, c) in SLOW.iter().enumerate() {
        let n: Vec<u64> = c.iter().map(|x| x.load(std::sync::atomic::Ordering::Relaxed)).collect();
        let b: Vec<u64> = READ_BYTES[k].iter().map(|x| x.load(std::sync::atomic::Ordering::Relaxed)).collect();
        if n.iter().chain(&b).any(|&x| x > 0) {
            out.push(format!("{} reads {}, writes {}, unknown {}, bound {} MB, views {} MB", crate::class_name(k), n[0], n[1], n[2], b[0] >> 20, b[1] >> 20));
        }
    }
    out.join("; ")
}

/// What a sized use of a home is, for the bytes the card reads over the bus (`card_reads`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    /// Bound for the card's work as it is recorded (vertex and index buffers, root views, copies):
    /// counted at every bind.
    Bind,
    /// A view the game writes into its tables (buffer and constant views): counted at each write;
    /// a table the game writes once and reads every frame counts once.
    View,
}

/// Bytes bound in PC memory by class and use (bind, view).
static READ_BYTES: [[std::sync::atomic::AtomicU64; 2]; 32] = [const { [const { std::sync::atomic::AtomicU64::new(0) }; 2] }; 32];
static UNSIZED: host::Counter = host::Counter::new("mem: card binds of PC memory with no size given (root views: bytes not counted)");

/// Bytes counted so far for class `k`: (bound, in views written).
#[cfg(test)]
pub(crate) fn read_bytes(k: usize) -> (u64, u64) {
    (READ_BYTES[k][0].load(std::sync::atomic::Ordering::Relaxed), READ_BYTES[k][1].load(std::sync::atomic::Ordering::Relaxed))
}

/// The class of PC memory at `va`, as `GpuHome::pc` holds it (1 + the region's class).
fn pc_class(va: usize) -> u8 {
    let k = crate::region_at(va).map_or(31, |r| crate::class_index(r.what).min(31));
    k as u8 + 1
}

/// The card reads `bytes` of home `h` for `use_` (the bind's declared size, never the home's
/// width: windows reach to an arena's end). Counted only when `h` is PC memory, by class, on the
/// meter (per second) and in `slow_line` (the run). An upper bound per bind, not bytes fetched;
/// reads with no bind (raw addresses in ray walks, mesh programs' buffer reads) are not here.
pub fn card_reads(h: &GpuHome, bytes: u64, use_: Use) {
    if bytes != 0 {
        observe(h, bytes);
    }
    reads(h.pc, bytes, use_);
}

fn observe(h: &GpuHome, bytes: u64) {
    if let Some((coverage, access)) = &h.coverage {
        coverage.observe(h.offset, bytes, h.contiguous, *access);
    }
}

pub(crate) fn report_nonlocal_coverage() {
    let reports = {
        let opened = OPENED_HEAPS.lock().unwrap();
        let Some(opened) = opened.as_ref() else { return };
        let mut v: Vec<String> = [("region", &opened.regions), ("section", &opened.sections)]
            .into_iter()
            .flat_map(|(backing, buffers)| {
                buffers.iter().filter_map(move |(&key, b)| b.coverage.as_ref()?.report(key, backing))
            })
            .collect();
        v.extend(opened.chunks.iter().filter_map(|(&(base, first, _), b)| b.coverage.as_ref()?.report(base + first * chunks::chunk(), "chunk")));
        v
    };
    for report in reports {
        host::log!("{report}");
    }
}

fn reads(pc: u8, bytes: u64, use_: Use) {
    if pc == 0 {
        return;
    }
    if bytes == 0 {
        UNSIZED.hit();
        return;
    }
    let k = (pc - 1) as usize;
    READ_BYTES[k][use_ as usize].fetch_add(bytes, std::sync::atomic::Ordering::Relaxed);
    static NAMES: [[std::sync::OnceLock<&'static str>; 2]; 32] = [const { [const { std::sync::OnceLock::new() }; 2] }; 32];
    let name = NAMES[k][use_ as usize].get_or_init(|| {
        let what = if use_ == Use::Bind { "bound" } else { "in views written" };
        Box::leak(format!("mem: bytes the card reads from PC memory, {what}: {}", crate::class_name(k)).into_boxed_str())
    });
    host::meter::count(name, bytes, false);
}
static OPEN_FAILED: host::Counter = host::Counter::new("mem: PC memory refused as a Direct3D 12 heap");

// lane H: who hears that homes changed (gfx's title-memory directory names pages from them).
static CHANGED: RwLock<Vec<fn(usize, usize)>> = RwLock::new(Vec::new());

/// Call `f(va, len)` after every change to the registered or enclosing homes over `[va, va+len)`
/// (set, replaced, cleared, given back), outside mem's locks.
pub fn on_homes_changed(f: fn(usize, usize)) {
    CHANGED.write().unwrap().push(f);
}

fn changed(ranges: &[(usize, usize)]) {
    let l = CHANGED.read().unwrap().clone();
    for f in l {
        for &(va, len) in ranges {
            f(va, len);
        }
    }
}

/// The ranges of every registered and enclosing home that is a buffer (textures have no address
/// a program reads through), for naming them ahead.
pub fn buffer_homes() -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = INNER.read().unwrap().iter().filter(|(_, e)| e.gpu != 0).map(|(&b, e)| (b, e.len)).collect();
    v.extend(OUTER.read().unwrap().iter().filter(|(_, e)| e.gpu != 0).map(|(b, e)| (*b, e.len)));
    v
}

/// Register `[va, va+len)` as living in `resource` from `offset`. Replaces the homes registered
/// with `set_home` that overlap it; enclosing homes (`set_outer_home`) stay.
pub fn set_home(va: usize, len: usize, resource: &ID3D12Resource, offset: u64) {
    let e = Entry::new(va, len, resource, offset);
    let mut gone = Vec::new();
    {
        let mut g = INNER.write().unwrap();
        let over: Vec<usize> = g.range(..va + len).rev().take_while(|(&b, x)| b + x.len > va || b >= va).filter(|(&b, x)| b + x.len > va).map(|(&b, _)| b).collect();
        gone.extend(over.into_iter().filter_map(|b| g.remove(&b).map(|x| (b, x))));
        gone.extend(g.insert(va, e).map(|x| (va, x)));
    }
    // (the replaced homes' ranges too: their pages past this one's lose their home)
    let mut ranges: Vec<(usize, usize)> = gone.iter().map(|(b, x)| (*b, x.len)).collect();
    drop(gone); // outside the lock: a dropped home's resource goes to gfx's deferred release
    ranges.push((va, len));
    changed(&ranges);
}

/// Register an enclosing home: `[va, va+len)` lives in `resource` from `offset` wherever no home
/// of `set_home` covers the address (one buffer over a whole window, the pool's heaps). Replaces
/// enclosing homes it overlaps; homes inside it stay and win.
pub fn set_outer_home(va: usize, len: usize, resource: &ID3D12Resource, offset: u64) {
    set_outer(va, Entry::new(va, len, resource, offset));
}

/// `set_outer_home`, with `filled(address)` saying whether that address's bytes are there
/// yet: every lookup into it that finds them missing is counted (it reads zeros).
pub fn set_outer_home_filled(va: usize, len: usize, resource: &ID3D12Resource, offset: u64, filled: fn(u64) -> bool) {
    set_outer(va, Entry { filled: Some(filled), ..Entry::on_card(len, resource, offset) });
}

/// Enclosing homes that overlap one another, set together (stream's window parts, lane E: each
/// part also maps the next part's first bytes, so a buffer across a part boundary still has one
/// home covering it, `home_covering`). Earlier homes they overlap are dropped; these keep each
/// other. A lookup at an address in two takes the first listed.
pub fn set_outer_homes_filled(parts: &[(usize, usize, ID3D12Resource)], filled: fn(u64) -> bool) {
    let gone: Vec<(usize, Entry)> = {
        let mut g = OUTER.write().unwrap();
        let (keep, gone) = std::mem::take(&mut *g).into_iter().partition(|(b, x)| parts.iter().all(|(va, len, _)| b + x.len <= *va || *b >= va + len));
        *g = keep;
        g.extend(parts.iter().map(|(va, len, r)| (*va, Entry { filled: Some(filled), ..Entry::on_card(*len, r, 0) })));
        gone
    };
    let mut ranges: Vec<(usize, usize)> = gone.iter().map(|(b, e)| (*b, e.len)).collect();
    drop(gone);
    ranges.extend(parts.iter().map(|(va, len, _)| (*va, *len)));
    changed(&ranges);
}

fn set_outer(va: usize, e: Entry) {
    let len = e.len;
    let gone: Vec<(usize, Entry)> = {
        let mut g = OUTER.write().unwrap();
        let (keep, gone) = std::mem::take(&mut *g).into_iter().partition(|(b, x)| b + x.len <= va || *b >= va + len);
        *g = keep;
        g.push((va, e));
        gone
    };
    let mut ranges: Vec<(usize, usize)> = gone.iter().map(|(b, e)| (*b, e.len)).collect();
    drop(gone);
    ranges.push((va, len));
    changed(&ranges);
}

/// Forget the homes of `set_home` starting inside `[va, va+len)` (an unmap, a release).
/// Enclosing homes stay: a resource released at a window's first page must not take the
/// window's home with it (`clear_outer_home` removes one).
pub fn clear_home(va: usize, len: usize) {
    let gone: Vec<(usize, Entry)> = {
        let mut g = INNER.write().unwrap();
        let keys: Vec<usize> = g.range(va..va.saturating_add(len)).map(|(&b, _)| b).collect();
        keys.into_iter().filter_map(|b| g.remove(&b).map(|e| (b, e))).collect()
    };
    let ranges: Vec<(usize, usize)> = gone.iter().map(|(b, e)| (*b, e.len)).collect();
    drop(gone);
    changed(&ranges);
}

/// Forget the enclosing home that starts at `va`.
pub fn clear_outer_home(va: usize) {
    let gone: Vec<(usize, Entry)> = {
        let mut g = OUTER.write().unwrap();
        let (keep, gone) = std::mem::take(&mut *g).into_iter().partition(|(b, _)| *b != va);
        *g = keep;
        gone
    };
    let ranges: Vec<(usize, usize)> = gone.iter().map(|(b, e)| (*b, e.len)).collect();
    drop(gone);
    changed(&ranges);
}

/// The game gave `[va, va+len)` back to Windows: every home over it goes (registered homes that
/// overlap it, enclosing homes that start in it), and the heaps opened over commits that start in
/// it (their card buffers go to gfx's deferred release, outside the locks).
pub(crate) fn forget_range(va: usize, len: usize) -> usize {
    let end = va.saturating_add(len);
    let inner: Vec<(usize, Entry)> = {
        let mut g = INNER.write().unwrap();
        let keys: Vec<usize> = g.range(..end).filter(|(&b, e)| b + e.len > va).map(|(&b, _)| b).collect();
        keys.into_iter().filter_map(|b| g.remove(&b).map(|e| (b, e))).collect()
    };
    let outer: Vec<(usize, Entry)> = {
        let mut g = OUTER.write().unwrap();
        let (gone, keep) = std::mem::take(&mut *g).into_iter().partition(|(b, _)| *b >= va && *b < end);
        *g = keep;
        gone
    };
    let opened: Vec<Arc<OpenedBuffer>> = {
        let mut g = OPENED_HEAPS.lock().unwrap();
        match g.as_mut() {
            Some(h) => {
                let keys: Vec<usize> = h.regions.keys().copied().filter(|&b| b >= va && b < end).collect();
                let mut v: Vec<Arc<OpenedBuffer>> = keys.into_iter().filter_map(|b| h.regions.remove(&b)).collect();
                let keys: Vec<(usize, usize, usize)> = h.chunks.keys().copied().filter(|&(b, ..)| b >= va && b < end).collect();
                v.extend(keys.into_iter().filter_map(|k| h.chunks.remove(&k)));
                v
            }
            None => Vec::new(),
        }
    };
    let n = inner.len() + outer.len() + opened.len();
    let ranges: Vec<(usize, usize)> = inner.iter().chain(outer.iter()).map(|(b, e)| (*b, e.len)).collect();
    drop((inner, outer, opened));
    changed(&ranges);
    n
}

/// Whether any home lies over `[va, va+len)`.
pub(crate) fn any_over(va: usize, len: usize) -> bool {
    let end = va.saturating_add(len);
    INNER.read().unwrap().range(..end).any(|(&b, e)| b + e.len > va) || OUTER.read().unwrap().iter().any(|(b, e)| *b < end && b + e.len > va)
}

/// Forget the registered home that starts exactly at `va`.
pub(crate) fn clear_home_at(va: usize) {
    let gone = INNER.write().unwrap().remove(&va);
    let range = gone.as_ref().map(|e| (va, e.len));
    drop(gone);
    changed(range.as_slice());
}

/// The home of game GPU address `game`, or `None` (counted).
pub fn home(game: u64) -> Option<GpuHome> {
    home_for(game, Access::Unknown)
}

/// The home of game GPU address `game` for a bind of the given access. A home in PC memory is the
/// slow form: every such bind is counted by class and access (`slow_line`), so a run proves zero.
pub fn home_for(game: u64, access: Access) -> Option<GpuHome> {
    lookup(game, access, 0)
}

fn lookup(game: u64, access: Access, bytes: u64) -> Option<GpuHome> {
    let va = game as usize;
    let found = find(va, access, bytes);
    if let Some(h) = &found {
        observe(h, bytes);
    } else {
        if crate::region_at(va).is_some_and(|r| crate::resources::card_only(r.what)) {
            BEFORE_CARD.hit();
        } else {
            NO_HOME.hit();
        }
    }
    found
}

/// The draw path's lookup (vertex and index buffers, root views): the card address of game
/// address `game` and the bytes contiguous from it, with no resource taken and no call into
/// Direct3D 12 for a registered home (its address is kept at registration). 0 for a texture's
/// home. The slow form (PC memory opened for the card) goes through `home_for`, counted there.
pub fn gpu_at(game: u64, access: Access, bytes: u64) -> Option<(u64, u64)> {
    let va = game as usize;
    if let Some((&b, e)) = INNER.read().unwrap().range(..=va).next_back() {
        if va < b + e.len {
            return Some(e.gpu_at(b, va, bytes));
        }
    }
    if let Some(h) = OUTER.read().unwrap().iter().find(|(b, e)| va >= *b && va < b + e.len).map(|(b, e)| {
        if e.filled.is_some_and(|f| !f(va as u64)) {
            UNFILLED.hit();
        }
        e.gpu_at(*b, va, bytes)
    }) {
        return Some(h);
    }
    lookup(game, access, bytes).map(|h| {
        reads(h.pc, bytes, Use::Bind);
        (h.gpu, h.contiguous)
    })
}

/// The real GPU address the card reads game GPU address `game` at (the shape `rt` asks for).
pub fn gpu_address(game: u64) -> Option<u64> {
    home(game).map(|h| h.gpu)
}

fn at(buffer: Arc<OpenedBuffer>, offset: u64, contiguous: u64, pc: u8, access: Access) -> GpuHome {
    // No Entry here: dropping one hands its resource to the deferred release (a lookup lets go of nothing).
    let r = &buffer.resource.0;
    let gpu = unsafe { r.GetGPUVirtualAddress() };
    GpuHome { resource: r.clone(), offset, gpu: if gpu != 0 { gpu + offset } else { 0 }, contiguous, pc, coverage: buffer.coverage.clone().map(|c| (c, access)) }
}

fn find(va: usize, access: Access, need: u64) -> Option<GpuHome> {
    if let Some((&b, e)) = INNER.read().unwrap().range(..=va).next_back() {
        if va < b + e.len {
            return Some(e.at(b, va));
        }
    }
    if let Some((b, e)) = OUTER.read().unwrap().iter().find(|(b, e)| va >= *b && va < b + e.len) {
        if e.filled.is_some_and(|f| !f(va as u64)) {
            UNFILLED.hit();
        }
        return Some(e.at(*b, va));
    }
    region_home(va, access, need)
}

/// The slow form's home of `va`, for a bind of `need` bytes (0: unsized): its region's PC memory
/// opened as a heap (a commit over 64 MiB: the chunks the bind touches, `chunks`).
fn region_home(va: usize, access: Access, need: u64) -> Option<GpuHome> {
    let region = crate::region_at(va)?;
    // A commit only the card uses: its home is the card resource made over it, none before.
    if crate::resources::card_only(region.what) {
        return None;
    }
    let Some(dev) = crate::card::device() else {
        NO_DEVICE.hit();
        return None;
    };
    slow_bind(region.what, access);
    match region.home {
        Home::Plain | Home::WriteOnlyPool => {
            if let Some(h) = chunk_home(&region, va, access, need, &dev) {
                return Some(h);
            }
            let r = opened(|h| &mut h.regions, region.base, || unsafe { dev.OpenExistingHeapFromAddress::<ID3D12Heap>(region.base as _) }, region.size as u64, region.what, &dev)?.0;
            Some(at(r, (va - region.base) as u64, (region.base + region.size - va) as u64, pc_class(va), access))
        }
        Home::Placeholder | Home::Part => {
            // TEŞHİS (30.11, sızıntı A/B): VICTORY_SECTION_HEAPS=0 bölümleri kart için açmaz.
            if std::env::var("VICTORY_SECTION_HEAPS").as_deref() == Ok("0") {
                return None;
            }
            let (sec, off, left) = crate::state().pages.view_at(va)?;
            let (handle, pages, own, info) = {
                let mut s = crate::state();
                // Tek Ev: a reserved section is committed whole before the card opens it.
                if !s.pages.commit_all(sec) {
                    return None;
                }
                // Sızıntı düzeltmesi (30.11): OpenExistingHeapFromFileMapping ile açılan bölüm süreç
                // bitince kernelde kalıyordu (~0,9 GB/koşu). Varsayılan: aynı bölümün sayfaları mem'in
                // kendi tam görünümü üzerinden adresle açılır (kopya yok, sayfa izleme yok).
                // VICTORY_SECTION_OPEN=mapping eski yol.
                let own = if section_by_address() { s.pages.own_view(sec) } else { None };
                (s.pages.section_handle(sec)?, s.pages.section_pages(sec)?, own, s.pages.section_info(sec))
            };
            let known = OPENED_HEAPS.lock().unwrap().as_ref().is_some_and(|h| h.sections.contains_key(&sec));
            if let Some((flags, live, views, mapped)) = info.filter(|_| !known) {
                if SECTION_INFO.hit() <= 8 {
                    host::log!("mem: kart için açılan bölüm {sec}: {} MiB, bayraklar {flags:#x}, canlı sayfa {live}, oyun görünümü {views}, eşlendi {mapped}, yol {}", (pages * crate::PAGE as u64) >> 20, if own.is_some() { "adres (kendi görünüm)" } else { "dosya eşlemesi" });
                }
            }
            let r = match own {
                Some(base) => opened(|h| &mut h.sections, sec, || unsafe { dev.OpenExistingHeapFromAddress::<ID3D12Heap>(base as _) }, pages * crate::PAGE as u64, "bölüm (placeholder/parça), adresle", &dev)?.0,
                None => opened(|h| &mut h.sections, sec, || unsafe { dev.OpenExistingHeapFromFileMapping::<ID3D12Heap>(handle) }, pages * crate::PAGE as u64, "bölüm (placeholder/parça)", &dev)?.0,
            };
            Some(at(r, off, left as u64, pc_class(va), access))
        }
    }
}

static SECTION_INFO: host::Counter = host::Counter::new("mem: sections opened for the card (named in the log, first 8)");

fn section_by_address() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_SECTION_OPEN").as_deref() != Ok("mapping"))
}

static TEXTURE_UNDER_BUFFER: host::Counter = host::Counter::new("mem: buffers asked at an address inside a texture's home (answered with the memory under it, not the texture)");
static COVERING_OVER_INNER: host::Counter = host::Counter::new("mem: homes covering a whole range past the inner home at its start (the region's or an enclosing one; console practice: a small resource inside a bigger buffer)");

/// The home holding all of `[game, game+len)` as one buffer: the innermost home at `game` when its
/// contiguous run covers `len`, else an enclosing home covering the range, else the region's own
/// heap when it does. A buffer the game places over a range with a smaller resource's home at its
/// start (one allocation on the console) is one real resource this way, not parts. One lock at a
/// time (INNER, then OUTER, then the state's in `region_home`).
pub fn home_covering(game: u64, len: u64, access: Access) -> Option<GpuHome> {
    covering(game, len, Some(access))
}

/// `home_covering` among the registered and enclosing homes only: no PC memory is opened for the
/// card (the slow form), nothing counted as a bind (lane H: naming pages ahead).
pub fn registered_covering(game: u64, len: u64) -> Option<GpuHome> {
    covering(game, len, None)
}

fn covering(game: u64, len: u64, access: Option<Access>) -> Option<GpuHome> {
    let va = game as usize;
    let inner = INNER.read().unwrap().range(..=va).next_back().filter(|(b, e)| va < *b + e.len).map(|(&b, e)| e.at(b, va));
    if let Some(h) = &inner {
        // A texture's home is no buffer's: a buffer the game places in the rest of a texture's
        // allocation (gate4g: 0xd600 into a 128x72 R32 texture's home) is the memory under it.
        if !h.is_buffer() {
            if access.is_some() {
                TEXTURE_UNDER_BUFFER.hit();
            }
        } else if h.contiguous >= len {
            return inner;
        }
    }
    let outer = OUTER.read().unwrap().iter().find(|(b, e)| va >= *b && va as u64 + len <= (b + e.len) as u64).map(|(b, e)| e.at(*b, va)).filter(GpuHome::is_buffer);
    let found = outer.or_else(|| {
        let h = region_home(va, access?, len)?;
        observe(&h, len);
        (h.contiguous >= len).then_some(h)
    });
    if found.is_some() && inner.is_some() && access.is_some() {
        COVERING_OVER_INNER.hit();
    }
    found
}

/// Homes made over `[va, va+len)`: registered ones overlapping it, and sections opened for the
/// card that show there. A move onto the card checks this is 0 (they would go stale).
pub(crate) fn homes_over(va: usize, len: usize) -> usize {
    let set = INNER.read().unwrap().iter().filter(|(&b, e)| b < va + len && b + e.len > va).count() + OUTER.read().unwrap().iter().filter(|(b, e)| *b < va + len && b + e.len > va).count();
    let opened: Vec<usize> = OPENED_HEAPS.lock().unwrap().as_ref().map(|h| h.sections.keys().copied().collect()).unwrap_or_default();
    let s = crate::state();
    let secs = s.pages.views_in(va, va + len).iter().filter(|(v, _)| s.pages.view_at(*v).is_some_and(|(sec, ..)| opened.contains(&sec))).count();
    set + secs
}

/// Temiz kapanış (host::ON_EXIT): kart için açılan PC bellek heap'leri (adres ve dosya eşlemesi)
/// süreç sonlanmadan bırakılır. Teşhis 30.11: koşu başına ~0,9 GB sahipsiz commit = dosya
/// eşlemesinden açılan bölüm heap'leri (895 MiB) boyunda.
pub fn release_opened() -> (usize, usize) {
    let taken = OPENED_HEAPS.try_lock().ok().and_then(|mut g| g.take());
    match taken {
        Some(o) => {
            let n = (o.regions.len(), o.sections.len());
            drop(o);
            n
        }
        None => (0, 0),
    }
}

/// The buffer over an opened heap, opening it at the first ask (true: opened now).
fn opened<K: std::hash::Hash + Eq>(
    map: fn(&mut Opened) -> &mut HashMap<K, Arc<OpenedBuffer>>,
    key: K,
    open: impl FnOnce() -> windows::core::Result<ID3D12Heap>,
    size: u64,
    what: &'static str,
    dev: &ID3D12Device3,
) -> Option<(Arc<OpenedBuffer>, bool)> {
    let mut g = OPENED_HEAPS.lock().unwrap();
    let h = g.get_or_insert_with(Default::default);
    if let Some(r) = map(h).get(&key) {
        return Some((r.clone(), false));
    }
    let made = open().and_then(|heap| buffer_over(dev, &heap, size));
    match made {
        Ok(r) => {
            OPENED.hit();
            // Teşhis (K1): zaten commit edilmiş PC belleği heap olarak açıldı; yeni commit değil, DXGI NON_LOCAL'da sayılır.
            crate::ledger::opened_existing(what, size);
            let b = Arc::new(OpenedBuffer { resource: Res(r), coverage: coverage::enabled().then(|| Arc::new(Coverage::new(size, what))) });
            map(h).insert(key, b.clone());
            Some((b, true))
        }
        Err(e) => {
            if OPEN_FAILED.hit() <= 16 {
                host::log!("mem: {} MiB of PC memory refused as a Direct3D 12 heap: {e}", size >> 20);
            }
            None
        }
    }
}

static CHUNKS_OPENED: host::Counter = host::Counter::new("mem: chunks of PC memory opened as Direct3D 12 heaps for the card (VICTORY_MEM_CHUNKED_OPEN=1)");
static CHUNKS_JOINED: host::Counter = host::Counter::new("mem: heaps opened over several chunks for one bind across a chunk boundary (VICTORY_MEM_CHUNKED_OPEN=1)");
static NO_DEVICE13: host::Counter = host::Counter::new("mem: chunked open asked with no ID3D12Device13 (OpenExistingHeapFromAddress1): commits opened whole");

/// The chunked form of `region_home` for a commit (`chunks`): the heap over the chunks a bind of
/// `need` bytes at `va` touches, opened at the first such bind. None when chunking is off, the
/// commit is one chunk or less, or the device has no `OpenExistingHeapFromAddress1` (the caller
/// then opens the whole commit, as before).
fn chunk_home(region: &crate::Region, va: usize, access: Access, need: u64, dev: &ID3D12Device3) -> Option<GpuHome> {
    if !chunks::enabled() {
        return None;
    }
    let (first, last, lo, hi) = chunks::span(region.size, va - region.base, need)?;
    let Ok(d13) = dev.cast::<ID3D12Device13>() else {
        if NO_DEVICE13.hit() == 1 {
            host::log!("mem: chunked open: no ID3D12Device13 (OpenExistingHeapFromAddress1): {} opened whole", region.what);
        }
        return None;
    };
    let (lo, hi) = (region.base + lo, region.base + hi);
    let (r, new) = opened(|h| &mut h.chunks, (region.base, first, last), || unsafe { d13.OpenExistingHeapFromAddress1::<ID3D12Heap>(lo as _, hi - lo) }, (hi - lo) as u64, region.what, dev)?;
    if new {
        if first == last {
            CHUNKS_OPENED.hit();
        } else {
            CHUNKS_JOINED.hit();
        }
        let (n, mib) = chunks_opened(region.base);
        let m = chunks::count(region.size);
        if first == last {
            host::log!("mem: chunked open: {} chunk {first} opened ({} MiB), opened chunks {n} of {m} ({mib} MiB open)", region.what, chunks::chunk() >> 20);
        } else {
            host::log!("mem: chunked open: {} chunks {first}..={last} opened as one heap ({} MiB: a bind of {need} bytes at +{:#x} across a chunk boundary), opened chunks {n} of {m} ({mib} MiB open)", region.what, (hi - lo) >> 20, va - region.base);
        }
    }
    Some(at(r, (va - lo) as u64, (hi - va) as u64, pc_class(va), access))
}

/// The distinct chunks of the commit at `base` covered by heaps opened over it, and the MiB those
/// heaps hold (overlaps counted in each: what the card's budget is charged).
fn chunks_opened(base: usize) -> (usize, u64) {
    let g = OPENED_HEAPS.lock().unwrap();
    let Some(h) = g.as_ref() else { return (0, 0) };
    let mut seen = std::collections::BTreeSet::new();
    let mut bytes = 0;
    for (&(b, first, last), o) in &h.chunks {
        if b == base {
            seen.extend(first..=last);
            bytes += unsafe { o.resource.0.GetDesc() }.Width;
        }
    }
    (seen.len(), bytes >> 20)
}

fn buffer_over(dev: &ID3D12Device3, heap: &ID3D12Heap, size: u64) -> windows::core::Result<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        // A heap opened over PC memory is a cross-adapter heap; the card also writes some of it.
        Flags: D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut r: Option<ID3D12Resource> = None;
    unsafe { dev.cast::<ID3D12Device>()?.CreatePlacedResource(heap, 0, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut r)? };
    Ok(r.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(dev: &ID3D12Device, len: u64) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: len,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut r: Option<ID3D12Resource> = None;
        unsafe { dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut r) }.unwrap();
        r.unwrap()
    }

    /// An enclosing home and a home inside it: the inner one wins where it lies and erases
    /// nothing; the card address is the resource's plus the offset; clearing the inner one leaves
    /// the outer one answering.
    #[test]
    fn homes_nest_and_resolve_by_arithmetic() {
        let _serial = crate::serial();
        let dev = crate::card::probe::device(true);
        let (outer, inner) = (buffer(&dev, 1 << 20), buffer(&dev, 1 << 16));
        let a = 0x7ff0_0000_0000usize; // an address no other test uses
        set_outer_home(a, 1 << 20, &outer, 0);
        set_home(a + 0x1000, 1 << 16, &inner, 0x10);
        let at = |va: usize| home(va as u64).map(|h| (h.resource == inner, h.offset, h.gpu, h.contiguous));
        let (og, ig) = unsafe { (outer.GetGPUVirtualAddress(), inner.GetGPUVirtualAddress()) };
        assert_eq!(at(a + 0x1008), Some((true, 0x18, ig + 0x18, (1 << 16) - 8)));
        assert_eq!(at(a + 0x20000), Some((false, 0x20000, og + 0x20000, (1 << 20) - 0x20000)));
        // A second inner home overlapping the first replaces it; the outer one stays.
        set_home(a + 0x8000, 1 << 16, &inner, 0);
        assert_eq!(at(a + 0x1008).map(|x| x.0), Some(false), "the first inner home went; the outer one answers");
        clear_home(a + 0x8000, 1);
        assert_eq!(at(a + 0x8000).map(|x| x.0), Some(false));
        clear_home(a, 1);
        assert_eq!(at(a + 0x8000).map(|x| x.0), Some(false), "clearing at the window's first page leaves its home");
        // A window that says which bytes are there: lookups over missing ones are counted.
        fn filled(addr: u64) -> bool {
            addr < 0x7ff0_0000_0000 + 0x10000
        }
        set_outer_home_filled(a, 1 << 20, &outer, 0, filled);
        let before = UNFILLED.get();
        at(a + 0x100);
        assert_eq!(UNFILLED.get(), before, "filled bytes are not counted");
        at(a + 0x20000);
        assert_eq!(UNFILLED.get(), before + 1);
        clear_outer_home(a);
        assert!(OUTER.read().unwrap().iter().all(|(b, _)| *b != a));
    }

    /// Copies `ranges` (heap offset, bytes) of each home's resource into one read-back buffer on
    /// the card and returns what the card read.
    fn card_read(dev: &ID3D12Device, ranges: &[(&GpuHome, u64)]) -> Vec<u8> {
        use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
        let total: u64 = ranges.iter().map(|r| r.1).sum();
        unsafe {
            let q: ID3D12CommandQueue = dev.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }).unwrap();
            let al: ID3D12CommandAllocator = dev.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let l: ID3D12GraphicsCommandList = dev.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &al, None).unwrap();
            let desc = D3D12_RESOURCE_DESC { Width: total, ..buffer(dev, 1).GetDesc() };
            let mut rb: Option<ID3D12Resource> = None;
            dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut rb).unwrap();
            let rb = rb.unwrap();
            let mut at = 0;
            for (h, n) in ranges {
                l.CopyBufferRegion(&rb, at, &h.resource, h.offset, *n);
                at += n;
            }
            l.Close().unwrap();
            q.ExecuteCommandLists(&[Some(l.cast().unwrap())]);
            let f: ID3D12Fence = dev.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            q.Signal(&f, 1).unwrap();
            let e = CreateEventW(None, false, false, None).unwrap();
            f.SetEventOnCompletion(1, e).unwrap();
            WaitForSingleObject(e, INFINITE);
            let mut out = std::ptr::null_mut();
            rb.Map(0, None, Some(&mut out)).unwrap();
            std::slice::from_raw_parts(out as *const u8, total as usize).to_vec()
        }
    }

    fn width(h: &GpuHome) -> u64 {
        unsafe { h.resource.GetDesc() }.Width
    }

    /// VICTORY_MEM_CHUNKED_OPEN=1 on the software renderer: a 200 MiB coherent pool stays one
    /// allocation at the game's address (nothing re-made or copied); a bind opens only the chunk
    /// it lies in (64 MiB + the 2 MiB tail); a bind into the tail stays in that chunk's heap; a
    /// sized bind across a chunk boundary past the tail gets one heap over both chunks; the card
    /// reads the game's bytes at every one of those homes; the game's release forgets them.
    #[test]
    fn chunked_open_opens_only_the_chunks_bound() {
        use windows::Win32::System::Memory::*;
        let _serial = crate::serial();
        let m = 1usize << 20;
        let dev = crate::card::probe::device(true);
        crate::card::attach_device(&dev);
        chunks::set_enabled(true);
        let size = 200 * m;
        let c = crate::virtual_alloc(0, size, 0x20003000, 0x183, 0x22004);
        assert_ne!(c, 0);
        let r = crate::region_at(c).unwrap();
        assert_eq!((r.base, r.size, r.what), (c, size, "coherent pool"));
        // The game's bytes: a pattern over the whole pool, written by the processor.
        let pat = |o: usize| (o as u32).wrapping_mul(0x9e37_79b9) ^ 0x5a5a_0000;
        for o in (0..size).step_by(4) {
            unsafe { *((c + o) as *mut u32) = pat(o) };
        }
        let bytes = |o: usize, n: usize| (o..o + n).step_by(4).flat_map(|o| pat(o).to_le_bytes()).collect::<Vec<u8>>();
        let one_allocation = || {
            (0..size).step_by(16 * m).all(|o| {
                let mut mbi = MEMORY_BASIC_INFORMATION::default();
                unsafe { VirtualQuery(Some((c + o) as _), &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) };
                mbi.AllocationBase as usize == c && mbi.State == MEM_COMMIT
            })
        };
        assert!(one_allocation());

        let h1 = home((c + 64 * m + 0x40) as u64).expect("chunk 1 opened");
        assert_eq!((width(&h1), h1.offset, h1.contiguous), ((66 * m) as u64, 0x40, (66 * m - 0x40) as u64));
        assert_eq!(chunks_opened(c), (1, 66), "a bind opens only its chunk");
        let h0 = home((c + 0x1230) as u64).expect("chunk 0 opened");
        assert_eq!((width(&h0), h0.offset), ((66 * m) as u64, 0x1230));
        assert_eq!(chunks_opened(c), (2, 132));
        assert_eq!(home((c + 0x8000) as u64).map(|h| h.resource == h0.resource), Some(true), "a chunk is opened once");
        // Into the tail: the chunk's own heap holds the next chunk's first 2 MiB.
        let t = home_covering((c + 64 * m - 0x1000) as u64, m as u64, Access::Read).unwrap();
        assert!(t.resource == h0.resource && t.contiguous >= m as u64);
        assert_eq!(chunks_opened(c), (2, 132));
        // Across the boundary of chunks 1 and 2, past the tail: one heap over both.
        let x = 128 * m - 0x1000;
        let j = home_covering((c + x) as u64, (4 * m) as u64, Access::Read).expect("one home across the chunk boundary");
        assert_eq!((width(&j), j.offset), ((130 * m) as u64, (x - 64 * m) as u64));
        assert!(j.contiguous >= (4 * m) as u64);
        assert_eq!(chunks_opened(c), (3, 262), "chunk 3 never bound: not opened");
        // Unsized there: the chunk's own heap, contiguous to its tail's end.
        let u = home((c + x) as u64).unwrap();
        assert!(u.resource == h1.resource && u.contiguous == (0x1000 + 2 * m) as u64);

        // What the card reads at those homes is the game's bytes, unmoved.
        let got = card_read(&dev, &[(&h0, 4096), (&h1, 4096), (&t, m as u64), (&j, (4 * m) as u64)]);
        let want: Vec<u8> = [bytes(0x1230, 4096), bytes(64 * m + 0x40, 4096), bytes(64 * m - 0x1000, m), bytes(x, 4 * m)].concat();
        assert!(got == want, "the card reads the game's bytes at every chunk's home");
        assert!(one_allocation(), "the pool is still one allocation at the game's address");

        // The game's release forgets the chunks' heaps.
        crate::freed(c, 0, 0x8000);
        assert_eq!(chunks_opened(c), (0, 0));
        drop((h0, h1, t, j, u)); // the last holders of the heaps opened over the pool
        unsafe { VirtualFree(c as _, 0, MEM_RELEASE).unwrap() };
        chunks::set_enabled(false);
    }

    /// Chunking off (the default without VICTORY_LOW_RAM=1): the whole commit is opened at its
    /// first bind, as before.
    #[test]
    fn chunked_open_off_opens_the_whole_commit() {
        use windows::Win32::System::Memory::*;
        let _serial = crate::serial();
        let m = 1usize << 20;
        let dev = crate::card::probe::device(true);
        crate::card::attach_device(&dev);
        chunks::set_enabled(false);
        let c = crate::virtual_alloc(0, 200 * m, 0x20003000, 0x183, 0x22004);
        let h = home((c + 64 * m + 0x40) as u64).unwrap();
        assert_eq!((width(&h), h.offset, h.contiguous), ((200 * m) as u64, (64 * m + 0x40) as u64, (136 * m - 0x40) as u64));
        assert_eq!(chunks_opened(c), (0, 0));
        crate::freed(c, 0, 0x8000);
        drop(h);
        unsafe { VirtualFree(c as _, 0, MEM_RELEASE).unwrap() };
    }
}
