//! Koşu: `run_XXXX/` klasörü, saniyede bir `heartbeat.log` satırı, çıkışta `report.json` ve
//! `report.md` (rota §2.2 şablonu). Diske yalnız buradaki thread ve `finish` yazar.

use crate::frame::FRAMES;
use crate::imports::Table;
use crate::watch::Watcher;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Serialize, Clone, Debug, Default)]
pub struct Meta {
    pub gate: String,
    /// Bu koşuda değiştirilen tek değişken.
    pub variable: String,
    pub flags: Vec<String>,
    pub commit: String,
}

pub struct Run {
    pub dir: PathBuf,
    pub number: u32,
    meta: Meta,
    started: Instant,
    started_unix: u64,
    imports: Arc<Table>,
    watcher: Arc<Watcher>,
    stop: Arc<AtomicBool>,
    beat: Option<std::thread::JoinHandle<u64>>,
}

#[derive(Serialize)]
struct ReportJson<'a> {
    run: u32,
    started_unix: u64,
    duration_s: f64,
    exit_reason: &'a str,
    decision: &'a str,
    meta: &'a Meta,
    heartbeats: u64,
    threads: Option<u32>,
    imports: crate::imports::Summary,
    called_not_implemented: Vec<crate::imports::Called>,
    game_vars: Vec<(String, crate::watch::Reading)>,
    frame: crate::frame::Report,
    alarm: crate::alarm::Report,
    dumps: Vec<(String, Vec<String>)>,
}

fn next_number(root: &Path) -> u32 {
    let max = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix("run_")?.parse::<u32>().ok())
        .max();
    max.map_or(1, |m| m + 1)
}

fn beat_line(t: f64, imports: &Table, watcher: &Watcher) -> String {
    let s = imports.summary();
    let f = FRAMES.report();
    let mut line = format!(
        "t={t:.1}s frames={} calls={} unknown_called={} stub_called={} threads={} ram_mb={}",
        f.frames,
        s.calls_total,
        s.unknown_called,
        s.stub_called,
        crate::sys::thread_count().map_or("?".into(), |n| n.to_string()),
        f.ram_used_mb.map_or("?".into(), |m| format!("{m:.0}")),
    );
    line.push_str(&crate::alarm::sample());
    for (name, r) in watcher.read_all() {
        line.push_str(&format!(" {name}={r}"));
    }
    line
}

impl Run {
    pub fn start(root: &Path, meta: Meta, imports: Arc<Table>, watcher: Arc<Watcher>, every: Duration) -> std::io::Result<Run> {
        std::fs::create_dir_all(root)?;
        let number = next_number(root);
        let dir = root.join(format!("run_{number:04}"));
        std::fs::create_dir(&dir)?;
        let started = Instant::now();
        crate::alarm::start(dir.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let mut log = std::fs::File::create(dir.join("heartbeat.log"))?;
        let (imp, w, st) = (imports.clone(), watcher.clone(), stop.clone());
        let beat = std::thread::Builder::new().name("gozlem-kalp".into()).spawn(move || {
            let mut n = 0u64;
            loop {
                let _ = writeln!(log, "{}", beat_line(started.elapsed().as_secs_f64(), &imp, &w));
                let _ = log.flush();
                n += 1;
                // Durdurmaya hızlı cevap vermek için aralığı küçük adımlarla bekle.
                let until = Instant::now() + every;
                while Instant::now() < until {
                    if st.load(Relaxed) {
                        // Son durum her zaman logda olsun: durdurulurken bir satır daha.
                        let _ = writeln!(log, "{} son", beat_line(started.elapsed().as_secs_f64(), &imp, &w));
                        let _ = log.flush();
                        return n + 1;
                    }
                    std::thread::sleep(Duration::from_millis(20).min(every));
                }
            }
        })?;
        let started_unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        Ok(Run { dir, number, meta, started, started_unix, imports, watcher, stop, beat: Some(beat) })
    }

    /// Kalp atışını durdurur, `report.json` ve `report.md` yazar. `decision`: GEÇTİ / KALDI / GERİ ALINDI / BELİRLENMEDİ.
    pub fn finish(mut self, exit_reason: &str, decision: &str) -> std::io::Result<PathBuf> {
        self.stop.store(true, Relaxed);
        let heartbeats = self.beat.take().map_or(0, |h| h.join().unwrap_or(0));
        let r = ReportJson {
            run: self.number,
            started_unix: self.started_unix,
            duration_s: self.started.elapsed().as_secs_f64(),
            exit_reason,
            decision,
            meta: &self.meta,
            heartbeats,
            threads: crate::sys::thread_count(),
            imports: self.imports.summary(),
            called_not_implemented: self.imports.called_not_implemented(),
            game_vars: self.watcher.read_all(),
            frame: FRAMES.report(),
            alarm: crate::alarm::report(),
            dumps: crate::alarm::dumps(),
        };
        let json = serde_json::to_string_pretty(&r).map_err(std::io::Error::other)?;
        std::fs::write(self.dir.join("report.json"), json)?;
        std::fs::write(self.dir.join("report.md"), markdown(&r))?;
        Ok(self.dir.clone())
    }
}

fn opt(v: Option<f64>, unit: &str) -> String {
    v.map_or("yok".into(), |v| format!("{v:.2}{unit}"))
}

fn markdown(r: &ReportJson) -> String {
    let f = &r.frame;
    let vars: Vec<String> = r.game_vars.iter().map(|(n, v)| format!("{n}={v}")).collect();
    let mut s = format!(
        "# Run #{:04}\n\
         - Tarih (unix) / Commit: {} / {}\n\
         - Hedef Kapı: {}\n\
         - Değiştirilen Tek Değişken: {}\n\
         - Aktif Bayraklar: {}\n\
         - Süre / Çıkış Nedeni: {:.0}s / {}\n\
         - Bilinmeyen Import Çağrısı: {} (sahte cevap çağrılan: {})\n\
         - Oyun Değişkenleri: {}\n\
         - Bellek: VRAM={} / {}, RAM={}, Çift Kopya={} B\n\
         - Kare Bölünmesi: Game={} (türetilmiş) | Runtime={} | GPU={} | Upload={}/kare (kare={})\n\
         - Karar: {}\n",
        r.run,
        r.started_unix,
        r.meta.commit,
        r.meta.gate,
        r.meta.variable,
        if r.meta.flags.is_empty() { "yok".into() } else { r.meta.flags.join(", ") },
        r.duration_s,
        r.exit_reason,
        r.imports.unknown_called,
        r.imports.stub_called,
        if vars.is_empty() { "yok".into() } else { vars.join(", ") },
        opt(f.vram_used_mb, " MB"),
        opt(f.vram_budget_mb, " MB"),
        opt(f.ram_used_mb, " MB"),
        f.double_copy_bytes,
        opt(f.t_game_cpu_ms, " ms"),
        opt(f.t_runtime_cpu_ms, " ms"),
        opt(f.t_gpu_ms, " ms"),
        opt(f.bytes_uploaded_per_frame, " B"),
        f.frames,
        r.decision,
    );
    let p = &r.alarm.peaks;
    s.push_str(&format!(
        "- Tepe Bellek (dış ölçü): süreç özel={}, sistem commit={} / {}, en az boş RAM={}, kart={} / {}, kartın PC segmenti={}\n",
        opt(p.private_mb, " MB"),
        opt(p.commit_used_mb, " MB"),
        opt(p.commit_limit_mb, " MB"),
        opt(p.ram_free_min_mb, " MB"),
        opt(p.vram_used_mb, " MB"),
        opt(p.vram_budget_mb, " MB"),
        opt(p.shared_mb, " MB"),
    ));
    match r.alarm.events.first() {
        Some(e) => s.push_str(&format!("- İlk Olay (kök neden adayı): t={:.1}s kare={} [{}] {}\n", e.t_s, e.frames, e.kind, e.text)),
        None => s.push_str("- İlk Olay: yok\n"),
    }
    if !r.alarm.events.is_empty() {
        s.push_str("\n## Olaylar (sırayla)\n");
        for e in &r.alarm.events {
            s.push_str(&format!("- t={:.1}s kare={} [{}] {}\n", e.t_s, e.frames, e.kind, e.text));
        }
    }
    for (name, lines) in &r.dumps {
        s.push_str(&format!("\n## {name}\n"));
        for l in lines {
            s.push_str(&format!("- {l}\n"));
        }
    }
    s.push_str(&format!(
        "\n## Importlar\n- Toplam {} · IMPLEMENTED {} · STUB_SAFE {} · UNKNOWN {} · sözleşmesi bilinmeyen {} · toplam çağrı {}\n",
        r.imports.total, r.imports.implemented, r.imports.stub_safe, r.imports.unknown, r.imports.contract_unknown, r.imports.calls_total
    ));
    if !r.called_not_implemented.is_empty() {
        s.push_str("\n| Çağrı | Durum | DLL | Fonksiyon | Son dönüş |\n|---:|---|---|---|---|\n");
        for c in &r.called_not_implemented {
            let ret = c.last_ret.map_or("görülmedi".into(), |v| format!("0x{v:x}"));
            let dll = if c.unlisted { format!("{} (exe dışı)", c.dll) } else { c.dll.clone() };
            s.push_str(&format!("| {} | {:?} | {dll} | {} | {ret} |\n", c.calls, c.status, c.name));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_runs_and_reports() {
        let root = std::env::temp_dir().join(format!("gozlem-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let imports = Arc::new(
            Table::from_json(r#"{"imports":[{"dll":"a.dll","name":"F","ordinal":null,"iat_va":"0x10","class":"GDK","layer":"K1","contract":"KNOWN","status":"UNKNOWN"}]}"#)
                .unwrap(),
        );
        let watcher = Arc::new(Watcher::from_json(r#"{"watch":[]}"#).unwrap());
        let meta = Meta { gate: "K0".into(), variable: "test".into(), ..Default::default() };
        let a = Run::start(&root, meta.clone(), imports.clone(), watcher.clone(), Duration::from_millis(30)).unwrap();
        imports.record(0, 5);
        // Zamanlamaya değil gözleme bağlı: logda iki satır görünene kadar bekle (en çok 10 s).
        let log_path = a.dir.join("heartbeat.log");
        let deadline = Instant::now() + Duration::from_secs(10);
        while std::fs::read_to_string(&log_path).map_or(0, |s| s.lines().count()) < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let dir = a.finish("test", "BELİRLENMEDİ").unwrap();
        assert!(dir.ends_with("run_0001"));
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("report.json")).unwrap()).unwrap();
        assert_eq!(j["imports"]["unknown_called"], 1);
        let log = std::fs::read_to_string(dir.join("heartbeat.log")).unwrap();
        assert!(j["heartbeats"].as_u64().unwrap() >= 3, "iki aralık satırı + son satır");
        assert_eq!(j["heartbeats"].as_u64().unwrap() as usize, log.lines().count());
        assert!(log.lines().last().unwrap().ends_with(" son") && log.contains("unknown_called=1"));
        assert!(std::fs::read_to_string(dir.join("report.md")).unwrap().contains("| 1 | Unknown | a.dll | F | 0x5 |"));
        let md = std::fs::read_to_string(dir.join("report.md")).unwrap();
        assert!(md.contains("- Tepe Bellek (dış ölçü): süreç özel=") && md.contains("- İlk Olay"), "{md}");
        let b = Run::start(&root, meta, imports, watcher, Duration::from_millis(30)).unwrap();
        assert_eq!(b.number, 2);
        b.finish("test", "BELİRLENMEDİ").unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }
}
