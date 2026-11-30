//! Olaylar ve bellek tepeleri: çöküşün ilk sebebini anında yakalamak için.
//!
//! - Kalp atışı her saniye [`sample`] çağırır: süreç özel belleği (commit), sistem commit'i ve
//!   sınırı, boş RAM, kart belleği (gfx/mem besler) okunur, tepeler tutulur, eşik aşılınca bir olay.
//! - [`event`] nadir olaylar içindir (GPU kaybı, çökme, eşik). Olay hemen `olaylar.log`'a ve
//!   stderr'e "OLAY" satırı olarak yazılır; koşu sonu raporu ilk olayı kök neden adayı gösterir.

use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

/// Sistem commit'inde bu kadar boş yer kalınca olay (MB).
pub const COMMIT_FREE_ALARM_MB: u64 = 1024;
/// Boş fiziksel RAM bunun altına inince olay (MB).
pub const RAM_FREE_ALARM_MB: u64 = 512;

#[derive(Serialize, Clone, Debug)]
pub struct Event {
    pub t_s: f64,
    pub frames: u64,
    pub kind: String,
    pub text: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Peaks {
    pub private_mb: Option<f64>,
    pub commit_used_mb: Option<f64>,
    pub commit_limit_mb: Option<f64>,
    pub ram_free_min_mb: Option<f64>,
    pub vram_used_mb: Option<f64>,
    pub vram_budget_mb: Option<f64>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Report {
    pub peaks: Peaks,
    pub events: Vec<Event>,
}

struct State {
    started: Option<Instant>,
    file: Option<PathBuf>,
    events: Vec<Event>,
}

static STATE: Mutex<State> = Mutex::new(State { started: None, file: None, events: Vec::new() });
const NONE: u64 = u64::MAX;
static PRIVATE: AtomicU64 = AtomicU64::new(0);
static COMMIT: AtomicU64 = AtomicU64::new(0);
static COMMIT_LIMIT: AtomicU64 = AtomicU64::new(0);
static RAM_FREE_MIN: AtomicU64 = AtomicU64::new(NONE);
static VRAM: AtomicU64 = AtomicU64::new(0);
static VRAM_BUDGET: AtomicU64 = AtomicU64::new(0);
static VRAM_NOW: AtomicU64 = AtomicU64::new(NONE);
static VRAM_BUDGET_NOW: AtomicU64 = AtomicU64::new(0);
static COMMIT_ALARMED: AtomicBool = AtomicBool::new(false);
static RAM_ALARMED: AtomicBool = AtomicBool::new(false);
static VRAM_ALARMED: AtomicBool = AtomicBool::new(false);

/// Koşu başında: olay dosyası `dir/olaylar.log`, saat sıfırlanır.
pub fn start(dir: PathBuf) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.started = Some(Instant::now());
    s.file = Some(dir.join("olaylar.log"));
}

/// Kart belleği (IDXGIAdapter3::QueryVideoMemoryInfo, yerel segment), byte.
pub fn set_vram(used: u64, budget: u64) {
    VRAM_NOW.store(used, Relaxed);
    VRAM_BUDGET_NOW.store(budget, Relaxed);
    if used >= VRAM.load(Relaxed) {
        VRAM.store(used, Relaxed);
        VRAM_BUDGET.store(budget, Relaxed);
    }
}

/// Bir olay: anında dosyaya ve stderr'e yazılır. Nadir yollar içindir (sıcak yolda çağırma).
pub fn event(kind: &str, text: &str) {
    let frames = crate::frame::FRAMES.report().frames;
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let t_s = s.started.map_or(0.0, |t| t.elapsed().as_secs_f64());
    let line = format!("OLAY t={t_s:.1}s kare={frames} [{kind}] {text}");
    eprintln!("{line}");
    if let Some(p) = &s.file {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "{line}");
        }
    }
    s.events.push(Event { t_s, frames, kind: kind.into(), text: text.into() });
}

fn mb(b: u64) -> f64 {
    b as f64 / (1024.0 * 1024.0)
}

/// Kalp atışından, saniyede bir: tepeleri günceller, eşikleri dener, satıra eklenecek metni döner.
pub fn sample() -> String {
    let private = crate::sys::private_bytes();
    let sys = crate::sys::system_memory();
    if let Some(p) = private {
        PRIVATE.fetch_max(p, Relaxed);
    }
    if let Some(m) = sys {
        if m.commit_used >= COMMIT.load(Relaxed) {
            COMMIT.store(m.commit_used, Relaxed);
            COMMIT_LIMIT.store(m.commit_limit, Relaxed);
        }
        RAM_FREE_MIN.fetch_min(m.ram_free, Relaxed);
        let free = m.commit_limit.saturating_sub(m.commit_used);
        if mb(free) < COMMIT_FREE_ALARM_MB as f64 && !COMMIT_ALARMED.swap(true, Relaxed) {
            event(
                "BELLEK",
                &format!(
                    "sistem commit'i sınıra dayandı: {:.0}/{:.0} MB (boş {:.0} MB), süreç özel {:.0} MB",
                    mb(m.commit_used),
                    mb(m.commit_limit),
                    mb(free),
                    private.map_or(0.0, mb)
                ),
            );
        }
        if mb(m.ram_free) < RAM_FREE_ALARM_MB as f64 && !RAM_ALARMED.swap(true, Relaxed) {
            event("BELLEK", &format!("boş fiziksel RAM {:.0} MB", mb(m.ram_free)));
        }
    }
    let (v, vb) = (VRAM_NOW.load(Relaxed), VRAM_BUDGET_NOW.load(Relaxed));
    if v != NONE && vb != 0 && v > vb && !VRAM_ALARMED.swap(true, Relaxed) {
        event("VRAM", &format!("kart belleği bütçeyi aştı: {:.0}/{:.0} MB", mb(v), mb(vb)));
    }
    let o = |v: Option<u64>| v.map_or("?".into(), |b| format!("{:.0}", mb(b)));
    format!(
        " private_mb={} commit_mb={}/{} ram_free_mb={} vram_mb={}/{}",
        o(private),
        o(sys.map(|m| m.commit_used)),
        o(sys.map(|m| m.commit_limit)),
        o(sys.map(|m| m.ram_free)),
        o((v != NONE).then_some(v)),
        o((v != NONE).then_some(vb)),
    )
}

pub fn report() -> Report {
    let o = |a: &AtomicU64| Some(a.load(Relaxed)).filter(|&v| v != 0 && v != NONE).map(mb);
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    Report {
        peaks: Peaks {
            private_mb: o(&PRIVATE),
            commit_used_mb: o(&COMMIT),
            commit_limit_mb: o(&COMMIT_LIMIT),
            ram_free_min_mb: o(&RAM_FREE_MIN),
            vram_used_mb: o(&VRAM),
            vram_budget_mb: o(&VRAM_BUDGET),
        },
        events: s.events.clone(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sample_reads_and_events_are_kept() {
        let line = super::sample();
        assert!(line.contains("private_mb=") && !line.contains("private_mb=?"), "{line}");
        super::set_vram(3 << 20, 8 << 20);
        super::event("DENEME", "bir");
        let r = super::report();
        assert!(r.peaks.private_mb.unwrap() > 0.0);
        assert!(r.peaks.commit_limit_mb.unwrap() > 0.0);
        assert_eq!(r.peaks.vram_used_mb, Some(3.0));
        assert!(r.events.iter().any(|e| e.kind == "DENEME"));
    }
}
