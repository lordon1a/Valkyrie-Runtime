//! Gözlem iskeletinin uçtan uca denemesi (oyun yok): gerçek imports.json ve watch_addrs.json'ı
//! yükler, birkaç sahte kare ve import çağrısı üretir, bir koşu klasörü ve rapor yazar.
//!
//! gozlem-deneme <imports.json> <watch_addrs.json> <koşu kökü>

use gozlem::{frame::FRAMES, imports::Table, run::{Meta, Run}, watch::Watcher};
use std::sync::Arc;
use std::time::Duration;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 4 {
        eprintln!("kullanım: gozlem-deneme <imports.json> <watch_addrs.json> <koşu kökü>");
        std::process::exit(2);
    }
    let imports = Arc::new(Table::load(a[1].as_ref()).unwrap_or_else(|e| fail(&e)));
    let watcher = Arc::new(Watcher::load(a[2].as_ref()).unwrap_or_else(|e| fail(&e)));
    let meta = Meta {
        gate: "K0".into(),
        variable: "yok (iskelet denemesi, oyun çalıştırılmadı)".into(),
        flags: vec![],
        commit: "-".into(),
    };
    let run = Run::start(a[3].as_ref(), meta, imports.clone(), watcher, Duration::from_millis(500)).unwrap_or_else(|e| fail(&e.to_string()));

    // Sahte trafik: bir import IMPLEMENTED sayılır, iki UNKNOWN çağrılır; 30 kare.
    let ct = imports.id("api-ms-win-core-processthreads-l1-1-0.dll", "CreateThread").unwrap_or_else(|| fail("CreateThread yok"));
    imports.set_status(ct, gozlem::imports::Status::Implemented);
    let unknown = imports.id("WS2_32.dll", "#115").unwrap_or_else(|| fail("WS2_32!#115 yok"));
    FRAMES.present();
    for i in 0..30u64 {
        {
            let _t = gozlem::frame::runtime();
            imports.record(ct, 0);
            if i % 10 == 0 {
                imports.record(unknown, 0x8000_4001);
            }
            FRAMES.uploaded(1 << 20);
        }
        std::thread::sleep(Duration::from_millis(33));
        FRAMES.present();
    }
    let dir = run.finish("deneme bitti", "BELİRLENMEDİ").unwrap_or_else(|e| fail(&e.to_string()));
    println!("{}", dir.display());
}

fn fail(e: &str) -> ! {
    eprintln!("hata: {e}");
    std::process::exit(1)
}
