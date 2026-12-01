//! yeni-runtime: gözlemi kurar, eski tabanın katmanlarını host'a verir.
//!
//! Ortam: RT_IMPORTS (imports.json), RT_WATCH (watch_addrs.json), RT_RUNS (koşu kökü),
//! RT_GATE (hedef kapı, varsayılan K1), RT_VARIABLE (bu koşunun tek değişkeni),
//! RT_RUN_SECONDS (bu kadar saniye sonra koşu temiz biter; yoksa oyun kendi bitene kadar),
//! RT_COUNT_CALLS=0 (import sayaç thunk'ları kapalı). Eski tabanın VICTORY_* düğmeleri aynen geçerli.

// Bellek defteri: Rust yığınının canlı baytları (host::heap), mem'in saniyelik göstergelerinde.
#[global_allocator]
static HEAP: host::heap::Counting = host::heap::Counting;

fn main() {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let flags: Vec<String> = std::env::vars().filter(|(k, _)| k.starts_with("RT_") || k.starts_with("VICTORY_")).map(|(k, v)| format!("{k}={v}")).collect();
    let meta = gozlem::run::Meta {
        gate: if env("RT_GATE").is_empty() { "K1".into() } else { env("RT_GATE") },
        variable: env("RT_VARIABLE"),
        flags,
        commit: option_env!("RT_COMMIT").unwrap_or("d0d9f15 tabanı + yeni-runtime").into(),
    };
    if let Err(e) = gozlem::global::install_from_env(meta) {
        eprintln!("yeni-runtime: gözlem kurulamadı: {e}");
        std::process::exit(2);
    }
    if let Some(dir) = gozlem::global::run_dir() {
        host::log!("gozlem: koşu klasörü {}", dir.display());
    }
    if let Ok(s) = env("RT_RUN_SECONDS").parse::<u64>() {
        std::thread::Builder::new()
            .name("rt-sure".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(s));
                host::end_run(&format!("süre doldu ({s} s)"));
            })
            .expect("süre thread'i");
    }
    // Takılma (15 s yeni kare yok) ya da PC koruması (bellek tükendi): koşu raporla biter. Kalp atışı thread'i kendini beklemesin diye ayrı thread.
    let _ = host::ON_EXIT.set(|| {
        gfx::shutdown();
        let (r, s) = mem::release_opened();
        host::log!("mem: kapanış: açılan heap'ler bırakıldı: {r} adres, {s} bölüm");
    });
    // RT_TAKILMA_BITIR=0 (01.12): takılma yalnız kaydedilir, koşu bitmez. Dünyaya geçişin ilk
    // kareleri 15 s'den uzun sürebiliyor (NR gate6j: ikinci dünya karesi 31.6 s); 0352/0403 kapıda kesildi.
    let _ = gozlem::alarm::ON_STUCK.set(|t| {
        if std::env::var("RT_TAKILMA_BITIR").as_deref() == Ok("0") {
            host::log!("gozlem: {t} (RT_TAKILMA_BITIR=0: koşu sürüyor)");
            return;
        }
        let r = t.to_string();
        let _ = std::thread::Builder::new().name("rt-takilma".into()).spawn(move || host::end_run(&r));
    });
    // Teşhis kancası; 30.11 koşusunda takıldı (siyah ekran), kilit düzeltildi ama varsayılan kapalı.
    if std::env::var("RT_ALLOC_STACKS").as_deref() == Ok("1") {
        host::izle::install();
    }
    host::run(&[sys::exports(), mem::exports(), gfx::exports(), shader::exports(), rt::exports(), stream::exports()])
}
