//! yeni-runtime: gözlemi kurar, eski tabanın katmanlarını host'a verir.
//!
//! Ortam: RT_IMPORTS (imports.json), RT_WATCH (watch_addrs.json), RT_RUNS (koşu kökü),
//! RT_GATE (hedef kapı, varsayılan K1), RT_VARIABLE (bu koşunun tek değişkeni),
//! RT_RUN_SECONDS (bu kadar saniye sonra koşu temiz biter; yoksa oyun kendi bitene kadar),
//! RT_COUNT_CALLS=0 (import sayaç thunk'ları kapalı). Eski tabanın VICTORY_* düğmeleri aynen geçerli.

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
    host::run(&[sys::exports(), mem::exports(), gfx::exports(), shader::exports(), rt::exports(), stream::exports()])
}
