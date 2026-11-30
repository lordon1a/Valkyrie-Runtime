//! Gözlem iskeleti (rota §2.1, K0'ın son şartı).
//!
//! Dört parça, hepsi aynı kural altında: sıcak yolda yalnız atomik sayaç, dosya G/Ç yok.
//! Diske yalnız kalp atışı thread'i (saniyede bir satır) ve koşu sonu raporu yazar.
//!
//! - [`imports`]: her import için çağrı sayısı, son dönüş değeri, durum (IMPLEMENTED / STUB_SAFE / UNKNOWN).
//! - [`frame`]: kare bölünmesi (oyun / bizim katman / GPU), kare başına taşınan byte, çift kopya byte'ı, bellek.
//! - [`watch`]: oyunun kendi değişkenlerini (yükleme yüzdesi, oyuncu konumu, oyun saati) güvenli okuma.
//! - [`run`]: `run_XXXX/` klasörü, `heartbeat.log`, çıkışta `report.json` ve `report.md`.

pub mod alarm;
pub mod frame;
pub mod global;
pub mod imports;
pub mod run;
pub mod sys;
pub mod watch;
