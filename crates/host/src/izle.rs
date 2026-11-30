//! Teşhis (K1 röntgeni): sürecin bütün sanal bellek ayırmaları ve bölüm görünümleri, çağıran
//! yığınla. ntdll'deki dört sistem çağrısı saplaması (NtAllocateVirtualMemory[Ex],
//! NtMapViewOfSection[Ex]) bir trambolene kopyalanır, başına bizim işlevimize atlama yazılır.
//! Davranış aynıdır: argümanlar olduğu gibi asıl saplamaya gider; yalnız 1 MiB ve üstü başarılı
//! işlemler sayılır. Çekirdeğin kendisi eşlediği ayırmalar (Direct3D'nin sistem belleği) bu
//! yoldan geçmez: röntgende görünüp burada görünmeyen bellek odur.
//!
//! `RT_ALLOC_STACKS=1` ile, oyun kodu çalışmadan önce bir kez kurulur.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleHandleA(name: *const u8) -> usize;
    fn GetProcAddress(m: usize, name: *const u8) -> usize;
    fn VirtualAlloc(addr: usize, size: usize, kind: u32, protect: u32) -> usize;
    fn VirtualProtect(addr: usize, size: usize, new: u32, old: *mut u32) -> i32;
    fn FlushInstructionCache(p: isize, addr: usize, size: usize) -> i32;
    fn RtlCaptureStackBackTrace(skip: u32, n: u32, out: *mut usize, hash: *mut u32) -> u16;
}

const STUB: usize = 24;
const STUB_BYTES: [u8; 4] = [0x4c, 0x8b, 0xd1, 0xb8];

static TRAMP: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// (işlem, koruma, çağıran 1, 2, 3) → (sayı, byte)
type Key = (&'static str, u32, [usize; 8]);
static SEEN: Mutex<Option<HashMap<Key, (u64, u64)>>> = Mutex::new(None);

fn record(op: &'static str, size: usize, protect: u32) {
    if size < 1 << 20 {
        return;
    }
    INSIDE.with(|g| {
        if g.replace(true) {
            return;
        }
        // Ham adresler; adlar çıkışta çözülür (kancada kilit almamak için).
        let mut k = [0usize; 8];
        unsafe { RtlCaptureStackBackTrace(2, 8, k.as_mut_ptr(), std::ptr::null_mut()) };
        // Asla bekleme: kilit doluysa bu ayırma sayılmaz (döküm sırasında kendi kendini kilitlemesin).
        if let Ok(mut s) = SEEN.try_lock() {
            let e = s.get_or_insert_with(HashMap::new).entry((op, protect, k)).or_insert((0, 0));
            e.0 += 1;
            e.1 += size as u64;
        }
        g.set(false);
    });
}

fn system_frame(a: usize) -> bool {
    let p = crate::crash::place(a);
    let low = p.to_ascii_lowercase();
    low.starts_with("ntdll") || low.starts_with("kernelbase") || low.starts_with("kernel32")
}

unsafe fn rd_usize(p: *const usize) -> usize {
    if p.is_null() { 0 } else { *p }
}

type AllocFn = unsafe extern "system" fn(isize, *mut usize, usize, *mut usize, u32, u32) -> i32;
type AllocExFn = unsafe extern "system" fn(isize, *mut usize, *mut usize, u32, u32, usize, u32) -> i32;
type MapFn = unsafe extern "system" fn(isize, isize, *mut usize, usize, usize, usize, *mut usize, u32, u32, u32) -> i32;
type MapExFn = unsafe extern "system" fn(isize, isize, *mut usize, usize, *mut usize, u32, u32, usize, u32) -> i32;

unsafe extern "system" fn alloc(p: isize, base: *mut usize, zero: usize, size: *mut usize, kind: u32, protect: u32) -> i32 {
    let f: AllocFn = std::mem::transmute(TRAMP[0].load(Ordering::Relaxed));
    let r = f(p, base, zero, size, kind, protect);
    if r >= 0 && p == -1 && kind & 0x1000 != 0 {
        record("NtAllocateVirtualMemory commit", rd_usize(size), protect);
    }
    r
}
unsafe extern "system" fn alloc_ex(p: isize, base: *mut usize, size: *mut usize, kind: u32, protect: u32, ext: usize, n: u32) -> i32 {
    let f: AllocExFn = std::mem::transmute(TRAMP[1].load(Ordering::Relaxed));
    let r = f(p, base, size, kind, protect, ext, n);
    if r >= 0 && p == -1 && kind & 0x1000 != 0 {
        record("NtAllocateVirtualMemoryEx commit", rd_usize(size), protect);
    }
    r
}
unsafe extern "system" fn map(s: isize, p: isize, base: *mut usize, zero: usize, commit: usize, off: usize, view: *mut usize, inherit: u32, kind: u32, protect: u32) -> i32 {
    let f: MapFn = std::mem::transmute(TRAMP[2].load(Ordering::Relaxed));
    let r = f(s, p, base, zero, commit, off, view, inherit, kind, protect);
    if r >= 0 && p == -1 {
        record("NtMapViewOfSection", rd_usize(view), protect);
    }
    r
}
unsafe extern "system" fn map_ex(s: isize, p: isize, base: *mut usize, off: usize, view: *mut usize, kind: u32, protect: u32, ext: usize, n: u32) -> i32 {
    let f: MapExFn = std::mem::transmute(TRAMP[3].load(Ordering::Relaxed));
    let r = f(s, p, base, off, view, kind, protect, ext, n);
    if r >= 0 && p == -1 {
        record("NtMapViewOfSectionEx", rd_usize(view), protect);
    }
    r
}

/// Kancaları kurar. Saplama beklenen biçimde değilse o çağrıyı kancalamaz ve söyler.
pub fn install() {
    let ntdll = unsafe { GetModuleHandleA(c"ntdll.dll".as_ptr().cast()) };
    let page = unsafe { VirtualAlloc(0, 4096, 0x3000, 0x40) };
    if ntdll == 0 || page == 0 {
        crate::write_log(format_args!("izle: kurulamadı (ntdll {ntdll:#x}, sayfa {page:#x})"));
        return;
    }
    let hooks: [(&std::ffi::CStr, usize); 4] = [
        (c"NtAllocateVirtualMemory", alloc as usize),
        (c"NtAllocateVirtualMemoryEx", alloc_ex as usize),
        (c"NtMapViewOfSection", map as usize),
        (c"NtMapViewOfSectionEx", map_ex as usize),
    ];
    for (i, (name, hook)) in hooks.iter().enumerate() {
        let at = unsafe { GetProcAddress(ntdll, name.as_ptr().cast()) };
        if at == 0 || unsafe { std::slice::from_raw_parts(at as *const u8, 4) } != STUB_BYTES {
            crate::write_log(format_args!("izle: {} beklenen saplama değil, kancalanmadı", name.to_string_lossy()));
            continue;
        }
        let tramp = page + i * 32;
        unsafe {
            std::ptr::copy_nonoverlapping(at as *const u8, tramp as *mut u8, STUB);
            TRAMP[i].store(tramp, Ordering::Release);
            let mut old = 0u32;
            VirtualProtect(at, 16, 0x40, &mut old);
            // mov rax, hook ; jmp rax  (rax argüman değil; saplama onu sonra kendisi yazar)
            let mut code = [0u8; 12];
            code[0] = 0x48;
            code[1] = 0xb8;
            code[2..10].copy_from_slice(&hook.to_le_bytes());
            code[10] = 0xff;
            code[11] = 0xe0;
            std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, 12);
            VirtualProtect(at, 16, old, &mut old);
            FlushInstructionCache(-1, at, 16);
        }
    }
    crate::write_log(format_args!("izle: ntdll bellek kancaları kuruldu"));
}

/// Çıkışta: çağıran yere göre, byte'a göre sıralı (serbest bırakılanlar düşülmez).
pub(crate) fn dump() {
    // Kopyala ve kilidi bırak; ad çözme (dbghelp) ayırma yapar ve kancaya geri düşer.
    INSIDE.with(|g| g.set(true));
    let snapshot: Vec<(Key, (u64, u64))> = match SEEN.lock() {
        Ok(g) => g.as_ref().map(|m| m.iter().map(|(k, v)| (*k, *v)).collect()).unwrap_or_default(),
        Err(e) => e.into_inner().as_ref().map(|m| m.iter().map(|(k, v)| (*k, *v)).collect()).unwrap_or_default(),
    };
    if snapshot.is_empty() {
        return;
    }
    let mut v = snapshot;
    v.sort_unstable_by(|a, b| b.1 .1.cmp(&a.1 .1));
    let total: u64 = v.iter().map(|x| x.1 .1).sum();
    crate::write_log(format_args!("izle: {} yer, toplam {} MiB (1 MiB üstü, serbest bırakılan düşülmedi)", v.len(), total >> 20));
    for ((op, protect, k), (n, bytes)) in v.into_iter().take(60) {
        let who: Vec<String> = k.iter().filter(|&&a| a != 0 && !system_frame(a)).take(3).map(|&a| crate::crash::place(a)).collect();
        crate::write_log(format_args!("izle {} MiB {n}x {op} protect {protect:#x} <- {}", bytes >> 20, who.join(" <- ")));
    }
}
