# K0 kapanış (30.11.2026)

Rota v2.0 §K0 (satır 341–350) geçiş kanıtları:

1. **imports.json içinde UNKNOWN = 0 — GEÇTİ.**
   `k0_harita/imports.json`, `yeni-runtime/araclar/imports_json.py` ile exe'nin PE import tablosundan
   (pefile) ve `02_import_matrix.csv`'den üretildi. 68 DLL, 587 import; 587'si eşleşti, PE'de olup CSV'de
   olmayan 0, CSV'de olup PE'de olmayan 0. `contract: UNKNOWN` = 0.
   Sınıflar: WindowsSDK/CRT 477, GDK 76, UNDOC_XBOX 34 (05_CLAUDE_HANDOFF.md ile aynı).
   Ordinal ile alınan importlar (WS2_32, 25 satır) `#<ordinal>` anahtarıyla eşleşir.
   Not: `status` alanı bizim runtime'ımızın durumu; şu an hepsi UNKNOWN, çünkü henüz hiçbir import
   uygulanmadı. K1 bağlayıcısı yazdıkça IMPLEMENTED / STUB_SAFE olur. K0 ölçütü `contract` alanıdır.

2. **6 bellek sınıfı GDK bayrakları ve boyutlarıyla eşleşmiş — GEÇTİ (açık kalemlerle).**
   `03_memory_classes.md`. Açık kalan `[DOĞRULANMADI]` kalemler: placeholder alanının kesin bayt değeri,
   CPU nesne havuzu rezervasyonunun toplam boyutu, Rota §5.4 VRAM bütçe varsayımları. Bunlar K1/K7
   ölçümüyle kapanır, K0'ı bloklamaz.

3. **Gözlem araçlarının iskeleti derleniyor — GEÇTİ.**
   `C:\CLLL\.calisma\yeni-runtime\crates\gozlem` (Rust 2021, bağımlılık: serde, serde_json, windows-sys 0.61).
   - `cargo build --offline` temiz, `cargo clippy --all-targets` uyarısız.
   - `cargo test --lib`: 7/7, art arda 5 koşuda geçti.
   - Uçtan uca deneme: `gozlem-deneme` gerçek imports.json (587 satır) ve watch_addrs.json ile
     `yeni-runtime/kosular/run_0001/` üretti: `heartbeat.log` (saniyede bir + son satır), `report.json`,
     `report.md`. Sayılar tutarlı: 30 kare, 33 çağrı (30 CreateThread + 3 WS2_32 #115), UNKNOWN çağrılan 1.

## İskeletin kapsamı
- Import izleyici: çağrı sayısı + son dönüş (atomik, sıcak yolda G/Ç yok), STUB_SAFE/UNKNOWN çağrı tablosu.
- Kare bölünmesi: duvar / bizim katman / GPU (raporlanırsa) / upload byte / çift kopya byte / VRAM (gfx besler) / RAM.
  `t_game_cpu_ms` türetilmiş (duvar − bizim − bizim beklememiz); raporda öyle yazılı.
- Oyun değişkeni okuyucu: ReadProcessMemory ile güvenli okuma; haritasız adres çökme değil "okunamadı".
- Koşu: numaralı `run_XXXX`, rota §2.2 şablonunda report.md.

## Henüz yok (bilerek; sonraki kapılar)
- `watch_addrs.json`: dört değişkenin adresi LEDGER'da yok → `va: null`, `[DOĞRULANMADI]`.
- VRAM okuması: DXGI `QueryVideoMemoryInfo` gfx katmanında bağlanacak; şu an `set_vram` ile beslenir, beslenmezse "yok".
- Kare yakalama + replay (§2.1.5): K6 öncesi.
- Import trampolin bağlaması: K1 (loader).

## K1'e başlarken
- Gözlem crate'i K1 loader'ının ilk bağımlılığı. Her import trampolini `Table::record(id, ret)` çağırır.
- Taşınacak kaynak listesi: 05_CLAUDE_HANDOFF.md ve 04_reuse_audit.md.
- Uyarı: yerel `native-runtime` checkout'u `ext/yigit/chunked-open` dalında (HEAD d77c17f). Handoff'taki
  taban `d0d9f15` (orch). Dosyalar taşınırken `git show d0d9f15:<yol>` ile o commit'ten alınmalı.
