//! Süreç başına tek gözlem durumu: runtime'ın katmanları (host, gfx, ...) buradan erişir.
//!
//! `install` bir kez, oyun kodu çalışmadan önce çağrılır. `finish` her çıkış yolundan (normal,
//! stop, çökme, süre doldu) çağrılır; ikinci çağrı hiçbir şey yapmaz.

use crate::imports::Table;
use crate::run::{Meta, Run};
use crate::watch::Watcher;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

static TABLE: OnceLock<Arc<Table>> = OnceLock::new();
static RUN: Mutex<Option<Run>> = Mutex::new(None);

/// Tabloyu ve koşuyu kurar. `RT_IMPORTS` / `RT_WATCH` / `RT_RUNS` ortam değişkenleri yolları verir.
/// Bir şey eksikse koşu yine de başlar; eksik olan raporda görünür (sessizce gizlenmez).
pub fn install_from_env(meta: Meta) -> Result<(), String> {
    let imports = std::env::var_os("RT_IMPORTS").ok_or("RT_IMPORTS verilmedi (k0_harita/imports.json)")?;
    let table = Arc::new(Table::load(Path::new(&imports))?);
    let watcher = match std::env::var_os("RT_WATCH") {
        Some(p) => Watcher::load(Path::new(&p))?,
        None => Watcher::from_json(r#"{"watch":[]}"#)?,
    };
    let root = std::env::var_os("RT_RUNS").ok_or("RT_RUNS verilmedi (koşu kökü)")?;
    install(table, Arc::new(watcher), Path::new(&root), meta, Duration::from_secs(1))
}

pub fn install(table: Arc<Table>, watcher: Arc<Watcher>, root: &Path, meta: Meta, every: Duration) -> Result<(), String> {
    TABLE.set(table.clone()).map_err(|_| "gozlem zaten kurulu".to_string())?;
    let run = Run::start(root, meta, table, watcher, every).map_err(|e| format!("koşu klasörü: {e}"))?;
    *RUN.lock().unwrap() = Some(run);
    Ok(())
}

pub fn table() -> Option<&'static Table> {
    TABLE.get().map(|t| &**t)
}

/// Koşu klasörü (kurulduysa).
pub fn run_dir() -> Option<std::path::PathBuf> {
    RUN.lock().ok()?.as_ref().map(|r| r.dir.clone())
}

/// Raporu yazar. Çökme yolundan da çağrıldığı için kilit zehirlenmişse yine de dener.
pub fn finish(exit_reason: &str, decision: &str) -> Option<std::path::PathBuf> {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    run.finish(exit_reason, decision).ok()
}
