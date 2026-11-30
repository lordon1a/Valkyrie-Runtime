//! Kare bölünmesi (rota §2.1.3).
//!
//! Katmanlar besler: `runtime()` bekçisi bizim fonksiyonlarımızda geçen süreyi, `waited()` bizim
//! oluşturduğumuz beklemeyi, `gpu_ms()` zaman damgası sorgusundan gelen kart süresini,
//! `uploaded()` CPU→GPU taşınan geçici byte'ı, `present()` kareyi kapatır.
//!
//! `t_game_ms` doğrudan ölçülmez: kare duvar süresi − bizim süremiz − bizim beklememiz.
//! Raporda bu yüzden "türetilmiş" diye işaretlidir. Hiç rapor gelmeyen alan `null` yazılır,
//! sıfır değil.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

pub struct Frames {
    runtime_ns: AtomicU64,
    waited_ns: AtomicU64,
    gpu_us: AtomicU64,
    gpu_seen: AtomicBool,
    upload: AtomicU64,
    double_copy: AtomicU64,
    vram_used: AtomicU64,
    vram_budget: AtomicU64,
    vram_seen: AtomicBool,
    acc: Mutex<Acc>,
}

#[derive(Default)]
struct Acc {
    last: Option<Instant>,
    frames: u64,
    wall_ns: u64,
    runtime_ns: u64,
    game_ns: u64,
    gpu_us: u64,
    gpu_frames: u64,
    upload: u64,
    upload_max: u64,
    wall_max_ns: u64,
}

pub static FRAMES: Frames = Frames::new();

impl Default for Frames {
    fn default() -> Frames {
        Frames::new()
    }
}

/// Bizim fonksiyonlarımızda geçen süre; düşerken sayılır.
pub struct Runtime(Instant);
pub fn runtime() -> Runtime {
    Runtime(Instant::now())
}
impl Drop for Runtime {
    fn drop(&mut self) {
        FRAMES.runtime_ns.fetch_add(self.0.elapsed().as_nanos() as u64, Relaxed);
    }
}

/// Bizim oluşturduğumuz bekleme (konsolun yapmayacağı): oyunun süresinden düşülür.
pub struct Waited(Instant);
pub fn waited() -> Waited {
    Waited(Instant::now())
}
impl Drop for Waited {
    fn drop(&mut self) {
        FRAMES.waited_ns.fetch_add(self.0.elapsed().as_nanos() as u64, Relaxed);
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Report {
    pub frames: u64,
    pub avg_frame_ms: Option<f64>,
    pub max_frame_ms: Option<f64>,
    /// Türetilmiş: duvar − bizim − bizim beklememiz.
    pub t_game_cpu_ms: Option<f64>,
    pub t_runtime_cpu_ms: Option<f64>,
    pub t_gpu_ms: Option<f64>,
    pub bytes_uploaded_per_frame: Option<f64>,
    pub bytes_uploaded_max_frame: u64,
    pub double_copy_bytes: u64,
    pub vram_used_mb: Option<f64>,
    pub vram_budget_mb: Option<f64>,
    pub ram_used_mb: Option<f64>,
}

const MB: f64 = 1024.0 * 1024.0;

impl Frames {
    pub const fn new() -> Frames {
        Frames {
            runtime_ns: AtomicU64::new(0),
            waited_ns: AtomicU64::new(0),
            gpu_us: AtomicU64::new(0),
            gpu_seen: AtomicBool::new(false),
            upload: AtomicU64::new(0),
            double_copy: AtomicU64::new(0),
            vram_used: AtomicU64::new(0),
            vram_budget: AtomicU64::new(0),
            vram_seen: AtomicBool::new(false),
            acc: Mutex::new(Acc {
                last: None,
                frames: 0,
                wall_ns: 0,
                runtime_ns: 0,
                game_ns: 0,
                gpu_us: 0,
                gpu_frames: 0,
                upload: 0,
                upload_max: 0,
                wall_max_ns: 0,
            }),
        }
    }

    pub fn gpu_ms(&self, ms: f64) {
        self.gpu_us.fetch_add((ms * 1000.0) as u64, Relaxed);
        self.gpu_seen.store(true, Relaxed);
    }

    #[inline]
    pub fn uploaded(&self, bytes: u64) {
        self.upload.fetch_add(bytes, Relaxed);
    }

    /// Aynı verinin iki fiziksel havuzda tutulan toplam byte'ı (anlık değer; K7 hedefi 0).
    pub fn set_double_copy(&self, bytes: u64) {
        self.double_copy.store(bytes, Relaxed);
    }

    /// `IDXGIAdapter3::QueryVideoMemoryInfo` sonucu (gfx katmanı besler).
    pub fn set_vram(&self, used: u64, budget: u64) {
        self.vram_used.store(used, Relaxed);
        self.vram_budget.store(budget, Relaxed);
        self.vram_seen.store(true, Relaxed);
        crate::alarm::set_vram(used, budget);
    }

    /// Kareyi kapatır. İlk çağrı yalnız saati başlatır (öncesi bir kare değildir).
    pub fn present(&self) {
        let now = Instant::now();
        let runtime = self.runtime_ns.swap(0, Relaxed);
        let waited = self.waited_ns.swap(0, Relaxed);
        let gpu = self.gpu_us.swap(0, Relaxed);
        let gpu_seen = self.gpu_seen.swap(false, Relaxed);
        let upload = self.upload.swap(0, Relaxed);
        let mut a = self.acc.lock().unwrap();
        let Some(last) = a.last.replace(now) else { return };
        let wall = now.duration_since(last).as_nanos() as u64;
        a.frames += 1;
        a.wall_ns += wall;
        a.wall_max_ns = a.wall_max_ns.max(wall);
        a.runtime_ns += runtime;
        a.game_ns += wall.saturating_sub(runtime + waited);
        if gpu_seen {
            a.gpu_us += gpu;
            a.gpu_frames += 1;
        }
        a.upload += upload;
        a.upload_max = a.upload_max.max(upload);
    }

    pub fn report(&self) -> Report {
        let a = self.acc.lock().unwrap();
        let per = |total: u64, n: u64, scale: f64| (n > 0).then(|| total as f64 / n as f64 / scale);
        let vram = self.vram_seen.load(Relaxed);
        Report {
            frames: a.frames,
            avg_frame_ms: per(a.wall_ns, a.frames, 1e6),
            max_frame_ms: (a.frames > 0).then(|| a.wall_max_ns as f64 / 1e6),
            t_game_cpu_ms: per(a.game_ns, a.frames, 1e6),
            t_runtime_cpu_ms: per(a.runtime_ns, a.frames, 1e6),
            t_gpu_ms: per(a.gpu_us, a.gpu_frames, 1e3),
            bytes_uploaded_per_frame: per(a.upload, a.frames, 1.0),
            bytes_uploaded_max_frame: a.upload_max,
            double_copy_bytes: self.double_copy.load(Relaxed),
            vram_used_mb: vram.then(|| self.vram_used.load(Relaxed) as f64 / MB),
            vram_budget_mb: vram.then(|| self.vram_budget.load(Relaxed) as f64 / MB),
            ram_used_mb: crate::sys::ram_used_bytes().map(|b| b as f64 / MB),
        }
    }

    /// Yalnız testler ve yeni koşu başı için.
    pub fn reset(&self) {
        self.runtime_ns.store(0, Relaxed);
        self.waited_ns.store(0, Relaxed);
        self.gpu_us.store(0, Relaxed);
        self.gpu_seen.store(false, Relaxed);
        self.upload.store(0, Relaxed);
        self.double_copy.store(0, Relaxed);
        self.vram_seen.store(false, Relaxed);
        *self.acc.lock().unwrap() = Acc::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn split_and_nulls() {
        let f = Frames::new();
        f.present(); // saat başlar, kare yok
        assert_eq!(f.report().frames, 0);
        assert_eq!(f.report().avg_frame_ms, None);
        f.uploaded(1000);
        f.runtime_ns.fetch_add(2_000_000, Relaxed);
        std::thread::sleep(Duration::from_millis(10));
        f.present();
        f.uploaded(3000);
        f.gpu_ms(4.0);
        std::thread::sleep(Duration::from_millis(10));
        f.present();
        let r = f.report();
        assert_eq!(r.frames, 2);
        assert_eq!(r.bytes_uploaded_per_frame, Some(2000.0));
        assert_eq!(r.bytes_uploaded_max_frame, 3000);
        assert_eq!(r.t_gpu_ms, Some(4.0)); // yalnız raporlanan karenin ortalaması
        assert_eq!(r.t_runtime_cpu_ms, Some(1.0));
        assert!(r.avg_frame_ms.unwrap() >= 10.0);
        assert!(r.t_game_cpu_ms.unwrap() < r.avg_frame_ms.unwrap());
        assert_eq!(r.vram_used_mb, None);
    }
}
