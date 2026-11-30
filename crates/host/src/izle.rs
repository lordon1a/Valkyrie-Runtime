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
    fn LoadLibraryA(name: *const u8) -> usize;
    fn VirtualQuery(addr: usize, info: *mut [usize; 6], len: usize) -> usize;
    fn K32GetProcessMemoryInfo(p: isize, c: *mut [usize; 10], size: u32) -> i32;
    fn GetTickCount64() -> u64;
}

const STUB: usize = 24;
const STUB_BYTES: [u8; 4] = [0x4c, 0x8b, 0xd1, 0xb8];

static TRAMP: [AtomicUsize; 7] = [const { AtomicUsize::new(0) }; 7];

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// (işlem, koruma, çağıran 1, 2, 3) → (sayı, byte)
type Key = (&'static str, u32, [usize; 60]);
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
        let mut k = [0usize; 60];
        unsafe { RtlCaptureStackBackTrace(2, 60, k.as_mut_ptr(), std::ptr::null_mut()) };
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
    ["ntdll", "kernelbase", "kernel32", "win32u", "gdi32", "d3d12core", "nvwgf2umx", "d3d12sdklayers", "ucrtbase", "d3d12.dll"].iter().any(|m| low.starts_with(m))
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

type OneFn = unsafe extern "system" fn(*mut u8) -> i32;

/// Sürücünün çekirdekte ayırıp kullanıcı adresine eşlediği bellek (Direct3D'nin PC belleği) ntdll'den
/// geçmez; işlemcinin adresi D3DKMTLock2 ile alınır. Her ayrı bölge bir kez sayılır (VirtualQuery boyu).
static LOCKED: Mutex<Option<std::collections::HashSet<usize>>> = Mutex::new(None);
unsafe extern "system" fn lock2(a: *mut u8) -> i32 {
    let f: OneFn = std::mem::transmute(TRAMP[4].load(Ordering::Relaxed));
    let r = f(a);
    if r >= 0 && !a.is_null() {
        let p = *(a.add(16) as *const usize);
        let mut mbi = [0usize; 6];
        if p != 0 && VirtualQuery(p, &mut mbi, 48) != 0 {
            let (base, size) = (mbi[1], mbi[3]);
            let fresh = LOCKED.try_lock().ok().map(|mut g| g.get_or_insert_with(Default::default).insert(base));
            if fresh == Some(true) {
                record("D3DKMTLock2 (sürücü belleği, işlemciye eşlenen)", size, 0);
            }
        }
    }
    r
}
/// Eski kilit yolu (D3DKMT_LOCK: işlemcinin adresi 24. baytta); Lock2 ile aynı sayım.
unsafe extern "system" fn lock1(a: *mut u8) -> i32 {
    let f: OneFn = std::mem::transmute(TRAMP[6].load(Ordering::Relaxed));
    let r = f(a);
    if r >= 0 && !a.is_null() {
        let p = *(a.add(24) as *const usize);
        let mut mbi = [0usize; 6];
        if p != 0 && VirtualQuery(p, &mut mbi, 48) != 0 {
            let (base, size) = (mbi[1], mbi[3]);
            let fresh = LOCKED.try_lock().ok().map(|mut g| g.get_or_insert_with(Default::default).insert(base));
            if fresh == Some(true) {
                record("D3DKMTLock (sürücü belleği, işlemciye eşlenen)", size, 0);
            }
        }
    }
    r
}
#[allow(dead_code)] // 01.12: genel D3DKMT kancası CreateAllocation'ı da sayıyor
unsafe extern "system" fn create_alloc(a: *mut u8) -> i32 {
    let f: OneFn = std::mem::transmute(TRAMP[5].load(Ordering::Relaxed));
    let r = f(a);
    if r >= 0 {
        // Boyu yapıdan okunmaz (sürücüye özel); sayı için 1 MiB yazılır: satırdaki "Nx" çağrı sayısıdır.
        record("D3DKMTCreateAllocation (sayı)", 1 << 20, 0);
    }
    r
}

// --- 01.12 Bellek defteri: hangi D3DKMT çağrısı süreç commit'ini büyütüyor -----------------------
// Yazma-birleşik bölgeleri çekirdek sürücü çağrısı içinde eşliyor (ntdll'den geçmez). win32u'daki
// her NtGdiDdDDI* saplaması (bekleyenler hariç) aynı biçimde kancalanır; çağrıdan önce ve sonra
// sürecin özel commit'i okunur, 4 MiB+ artış çağıran yığınla sayılır. Eşzamanlı başka thread'lerin
// commit'i de farka girebilir: küçük ve dağınık olur; büyük bloklar çağrıya bağlanır.

const GEN: usize = 160;
static GEN_TRAMP: [AtomicUsize; GEN] = [const { AtomicUsize::new(0) }; GEN];
static GEN_CALLS: [AtomicUsize; GEN] = [const { AtomicUsize::new(0) }; GEN];
static GEN_NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
static GEN_LABEL: [AtomicUsize; GEN] = [const { AtomicUsize::new(0) }; GEN];

static T0: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static TIMES_AT: AtomicUsize = AtomicUsize::new(0);
static TIMES: [std::sync::atomic::AtomicU64; 8192] = [const { std::sync::atomic::AtomicU64::new(0) }; 8192];

fn private_now() -> usize {
    let mut c = [0usize; 10];
    c[0] = 80;
    if unsafe { K32GetProcessMemoryInfo(-1, &mut c, 80) } == 0 {
        return 0;
    }
    c[9]
}

type FourFn = unsafe extern "system" fn(usize, usize, usize, usize) -> i32;
unsafe extern "system" fn gen<const I: usize>(a: usize, b: usize, c: usize, d: usize) -> i32 {
    let f: FourFn = std::mem::transmute(GEN_TRAMP[I].load(Ordering::Relaxed));
    GEN_CALLS[I].fetch_add(1, Ordering::Relaxed);
    let before = private_now();
    let r = f(a, b, c, d);
    let after = private_now();
    if after > before + (4 << 20) {
        // Zaman çizelgesi: (ms, MiB, çağrı) tek kelimede; kilitsiz halka.
        let ms = GetTickCount64().saturating_sub(T0.load(Ordering::Relaxed)) as u64;
        let mib = (((after - before) >> 20) as u64).min(0xffff);
        let i = TIMES_AT.fetch_add(1, Ordering::Relaxed);
        if i < TIMES.len() {
            TIMES[i].store((ms << 32) | (mib << 16) | I as u64, Ordering::Relaxed);
        }
        let label = GEN_LABEL[I].load(Ordering::Relaxed);
        if label != 0 {
            let op: &'static str = *(label as *const &'static str);
            record(op, after - before, 0); // koruma bilinmiyor: yalnız commit farkı
        }
    }
    r
}

macro_rules! gens { ($($i:literal)*) => { [$(gen::<$i> as usize),*] } }
fn gen_fns() -> [usize; GEN] {
    gens!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64 65 66 67 68 69 70 71 72 73 74 75 76 77 78 79 80 81 82 83 84 85 86 87 88 89 90 91 92 93 94 95 96 97 98 99 100 101 102 103 104 105 106 107 108 109 110 111 112 113 114 115 116 117 118 119 120 121 122 123 124 125 126 127 128 129 130 131 132 133 134 135 136 137 138 139 140 141 142 143 144 145 146 147 148 149 150 151 152 153 154 155 156 157 158 159)
}

fn hook_all_d3dkmt(w: usize) {
    if w == 0 {
        return;
    }
    let page = unsafe { VirtualAlloc(0, GEN * 32, 0x3000, 0x40) };
    if page == 0 {
        return;
    }
    // Export adları: PE dışa aktarım tablosu.
    let names: Vec<(String, usize)> = unsafe {
        let pe = w + *((w + 0x3c) as *const u32) as usize;
        let dir = w + *((pe + 0x88) as *const u32) as usize;
        let n = *((dir + 24) as *const u32) as usize;
        let name_rvas = w + *((dir + 32) as *const u32) as usize;
        (0..n)
            .filter_map(|i| {
                let p = (w + *((name_rvas + 4 * i) as *const u32) as usize) as *const std::ffi::c_char;
                let s = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
                s.starts_with("NtGdiDdDDI").then(|| (s, p as usize))
            })
            .collect()
    };
    // 01.12 yr-1201-0221: bütün NtGdiDdDDI* kancalanınca oyun 30 s'de takıldı (ilk kareden önce).
    // Yalnız bellek yapan/eşleyen çağrılar.
    let only = ["CreateAllocation", "DestroyAllocation2", "MakeResident", "Evict", "MapGpuVirtualAddress", "ReserveGpuVirtualAddress",
        "UpdateGpuVirtualAddress", "FreeGpuVirtualAddress", "OfferAllocations", "ReclaimAllocations2", "SetAllocationPriority",
        "ChangeVideoMemoryReservation", "TrimProcessCommitment", "CreatePagingQueue", "OpenResource", "OpenResourceFromNtHandle"];
    let fns = gen_fns();
    let mut done = 0usize;
    let mut list = GEN_NAMES.lock().unwrap();
    for (name, p) in names {
        let short = &name[10..];
        if !only.contains(&short) {
            continue;
        }
        if done >= GEN {
            break;
        }
        let at = unsafe { GetProcAddress(w, p as *const u8) };
        if at == 0 || unsafe { std::slice::from_raw_parts(at as *const u8, 4) } != STUB_BYTES {
            continue;
        }
        let label: &'static str = Box::leak(format!("D3DKMT {short} (commit artışı)").into_boxed_str());
        let slot: &'static &'static str = Box::leak(Box::new(label));
        GEN_LABEL[done].store(slot as *const &'static str as usize, Ordering::Relaxed);
        let tramp = page + done * 32;
        unsafe {
            std::ptr::copy_nonoverlapping(at as *const u8, tramp as *mut u8, STUB);
        }
        GEN_TRAMP[done].store(tramp, Ordering::Release);
        unsafe { write_jump(at, fns[done]) };
        list.push(Box::leak(short.to_string().into_boxed_str()));
        done += 1;
    }
    crate::write_log(format_args!("izle: {done} D3DKMT çağrısı commit farkıyla kancalandı"));
}

fn gen_dump() {
    let names = GEN_NAMES.lock().map(|g| g.clone()).unwrap_or_default();
    let mut v: Vec<(usize, &str)> = names.iter().enumerate().map(|(i, n)| (GEN_CALLS[i].load(Ordering::Relaxed), *n)).filter(|x| x.0 > 0).collect();
    v.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let line: Vec<String> = v.iter().take(30).map(|(c, n)| format!("{n} {c}")).collect();
    crate::write_log(format_args!("izle: D3DKMT çağrı sayıları: {}", line.join(", ")));
    // Saniye başına sürücü çağrılarının commit artışı (MiB) ve sayısı: kart gecikmesiyle yan yana konmak için.
    let n = TIMES_AT.load(Ordering::Relaxed).min(TIMES.len());
    let mut per: std::collections::BTreeMap<u64, (u64, u64, u64)> = Default::default();
    for t in &TIMES[..n] {
        let w = t.load(Ordering::Relaxed);
        let (sec, mib) = ((w >> 32) / 1000, (w >> 16) & 0xffff);
        let e = per.entry(sec).or_default();
        e.0 += mib;
        e.1 += 1;
        e.2 = e.2.max(mib);
    }
    for (sec, (mib, k, big)) in per {
        crate::write_log(format_args!("izle zaman: {sec} s +{mib} MiB {k} çağrı (en büyük {big} MiB)"));
    }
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
        unsafe { patch(at, *hook, page + i * 32, i) };
    }
    let w = unsafe { LoadLibraryA(c"win32u.dll".as_ptr().cast()) };
    for (i, name, hook) in [(4usize, c"NtGdiDdDDILock2", lock2 as usize), (6, c"NtGdiDdDDILock", lock1 as usize)] {
        let at = if w == 0 { 0 } else { unsafe { GetProcAddress(w, name.as_ptr().cast()) } };
        if at == 0 || unsafe { std::slice::from_raw_parts(at as *const u8, 4) } != STUB_BYTES {
            crate::write_log(format_args!("izle: {} beklenen saplama değil, kancalanmadı", name.to_string_lossy()));
            continue;
        }
        unsafe { patch(at, hook, page + i * 32, i) };
    }
    T0.store(unsafe { GetTickCount64() }, Ordering::Relaxed);
    hook_all_d3dkmt(w);
    crate::write_log(format_args!("izle: ntdll + win32u bellek kancaları kuruldu"));
}

unsafe fn patch(at: usize, hook: usize, tramp: usize, i: usize) {
    std::ptr::copy_nonoverlapping(at as *const u8, tramp as *mut u8, STUB);
    TRAMP[i].store(tramp, Ordering::Release);
    write_jump(at, hook);
}

unsafe fn write_jump(at: usize, hook: usize) {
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

/// Çıkışta: çağıran yere göre, byte'a göre sıralı (serbest bırakılanlar düşülmez).
pub(crate) fn dump() {
    gen_dump();
    // Kopyala ve kilidi bırak; ad çözme (dbghelp) ayırma yapar ve kancaya geri düşer.
    INSIDE.with(|g| g.set(true));
    let snapshot: Vec<(Key, (u64, u64))> = match SEEN.lock() {
        Ok(g) => g.as_ref().map(|m| m.iter().map(|(k, v)| (*k, *v)).collect()).unwrap_or_default(),
        Err(e) => e.into_inner().as_ref().map(|m| m.iter().map(|(k, v)| (*k, *v)).collect()).unwrap_or_default(),
    };
    if snapshot.is_empty() {
        return;
    }
    // İkinci çağrıda (çıkış yolunun iki ucu) tekrar yazma.
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ONCE.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut v = snapshot;
    v.sort_unstable_by(|a, b| b.1 .1.cmp(&a.1 .1));
    let total: u64 = v.iter().map(|x| x.1 .1).sum();
    crate::write_log(format_args!("izle: {} yer, toplam {} MiB (1 MiB üstü, serbest bırakılan düşülmedi)", v.len(), total >> 20));
    for ((op, protect, k), (n, bytes)) in v.into_iter().take(60) {
        let mut who: Vec<String> = k.iter().filter(|&&a| a != 0 && !system_frame(a)).take(4).map(|&a| crate::crash::place(a)).collect();
        // 01.12: yığında bizim/oyunun kodu yoksa (sürücünün kendi thread'i): ham çerçeveler, sistem dahil.
        if who.is_empty() {
            who = k.iter().filter(|&&a| a != 0).take(60).map(|&a| crate::crash::place(a)).collect();
            who.insert(0, "[yalnız sistem çerçeveleri]".into());
        }
        crate::write_log(format_args!("izle {} MiB {n}x {op} protect {protect:#x} <- {}", bytes >> 20, who.join(" <- ")));
    }
}
