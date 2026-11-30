# K1 Röntgeni — 55 GB commit, 15 GB RAM ve AMD istisna fırtınası

Tarih 30.11.2026. Kaynak koşular: run_0009, 0013, 0014, 0016 (40 s, temiz bitiş), yr-1130-0900 (izle kancası, yığınlı).
Ölçüm araçları: `araclar/rontgen.py` (dış VirtualQueryEx), `host::izle` (ntdll kancası, `RT_ALLOC_STACKS=1`),
`mem::ledger` PC dökümü, DXGI LOCAL/NON_LOCAL, `gozlem::alarm` (saniyede bir tepe + olay).
Bu rapor yalnız ölçümdür; hiçbir bellek kodu değiştirilmedi.

## 0. Tek cümle
Oyun açılmadan sistem commit'i zaten 35-43 GB (diğer süreçler 16-24 GB). Bizim payımız ~20 GB ve
bunun ~11 GB'ı **ilk kareden önce baştan commit edilen havuzlar**. Yükleme sırasında ~5,4 GB daha
**Direct3D sistem belleği** (write-combine, NON_LOCAL) eklenir. İki 24 GiB pencere suçlu değil: yalnız RESERVE.

## 1. Röntgen 1 — büyük ayırmalar (boyut sırasına göre)

| # | Boyut | Sınıf | Çağıran (izle yığını) | Reserve/Commit | Commit'i şişirir mi |
|---|------:|-------|------------------------|----------------|---------------------|
| 1 | 2 × 24 GiB | MEM_PRIVATE | `mem` oyun pencereleri | **yalnız MEM_RESERVE** | **Hayır** (commit 0) |
| 2 | 6236 MiB | MEM_MAPPED, SEC_COMMIT | `mem::pages::Pages::map_run` (oyun görünümü) | baştan commit | **EVET — 1 numaralı suçlu** |
| 2b | (aynı 6236) | MEM_MAPPED, ayna görünüm | `mem::pages::Pages::page_bytes` ← `stream::wire::report` | aynı bölüm | Commit'e ikinci kez yazılmaz; RAM'de dokunulan sayfayı artırır |
| 3 | ~5,4 GB (NON_LOCAL tepe 6,9 GB) | MEM_PRIVATE 0x404 (RW+WC), çekirdek eşlemeli | Direct3D/WDDM (ntdll kancasında görünmez) | yüklemede artar: 2,75 GB @15 s → 6,36 @18 s → 6,79 @30 s | **EVET — 2 numaralı suçlu** |
| 3a | 1408 MiB (22 × 64 MiB) | D3D12 UPLOAD heap | `stream` yükleme parçaları (ledger) | parça parça, geri verilmiyor | Evet (3'ün adı bilinen kısmı) |
| 3b | ~4 GB | D3D sistem belleği, adı yok | 38 D3D oluşturma yerinden yalnız bir kısmı ledger'da | — | Evet (adlandırılmadı) |
| 4 | 2200 MiB | MEM_PRIVATE | `mem::card::write_only_pool` ← oyun +0x1e1d4db | baştan commit | **EVET** |
| 5 | 1172 / 596 / 563 MiB | MEM_PRIVATE | `mem::virtual_alloc+0xc94` ← oyun +0x1e1d186 / 28d / 36e (tutarlı havuzlar) | baştan commit | **EVET** |
| 6 | 403 MiB | MEM_PRIVATE | `sys::audio::alloc` ← oyun +0x43a612b | baştan commit | Az (oyunun kendi isteği) |
| 7 | 337 MiB (18×) | MapViewOfSection, protect 0x80, yığın yok | sürücü/sistem | — | Az |
| 8 | 299 MiB | MEM_PRIVATE | D3D12SDKLayers (debug katmanı) | — | Evet, gereksiz |
| 9 | 176 + 114 MiB | özel | `host::pe::map_file` + `fs::read` (exe yükleme) | — | Az |
| 10 | 121 MiB | Rust Vec | çeşitli | — | Az |
| 11 | 63 + 63 MiB | özel | stills / present | — | Az |
| 12 | 62 / 20 / 13 MiB | özel | grafik RW (+0x193e225), işlemci havuzları | — | Az |
| 13 | 35 MiB | özel | nvwgf2umx (NVIDIA sürücüsü) | — | Az |

izle toplamı: 88 yer, 19.518 MiB (1 MiB üstü; serbest bırakılanlar düşülmedi).

**Zaman çizgisi (süreç özel bellek, run_0014):** 6,5 GB @3 s → 8,1 @9,6 s → 11,8 @15,9 s → 13,8 @19 s → 14,8 GB @22 s.
İlk sahne / Enter 7-10 s civarı; yükleme ondan sonra başlar. run_0016'da sistem commit'i **3,2 s'de, ilk kareden
önce** sınıra dayandı (55.023 / 55.032 MB, boş 9 MB): baştan commit tek başına sınırı dolduruyor.

**Diğer süreçler:** commit'in 16-24 GB'ı bizim değil. Oyun açılırken ~20 GB boş commit gerekiyor; pagefile
büyümesi yetişmezse bölüm oluşturma reddediliyor (run_0012, 3 s'de ölüm).

### Sahte cevap verilen 3 import (stub)
1. `RegisterAppStateChangeNotification` (×2)
2. `D3D12ConfigureVirtualMemoryX` (×1)
3. `RegisterAppConstrainedChangeNotification` (×1)

Bilinmeyen import çağrısı: her koşuda 0.

## 2. Röntgen 2 — AMD istisna fırtınası (run_0016, 40 s)

Toplam 1.951.801 istisna / 40 s ≈ **48.800/s**. Benzersiz sıcak RIP: **7** (tabloya sığmayan 0).
Statik taramada 16 yer var: 14'ü gerçek, 2'si yanlış pozitif (0x144c81c97 CLZERO, 0x144761a33 RDPRU; hiç vurulmadı).

| # | Komut | RIP (exe+ofset) | Vuruş | /s |
|---|-------|-----------------|------:|---:|
| 1 | CLZERO | +0x4e8aa70 | 648.140 | 16.200 |
| 2 | MONITORX | +0x4fb0bd7 | 322.349 | 8.060 |
| 3 | MWAITX | +0x4fb0c00 | 321.900 | 8.050 |
| 4 | CLZERO | +0x4e8aa90 | 309.980 | 7.750 |
| 5 | CLZERO | +0x4e8aad0 | 166.262 | 4.160 |
| 6 | CLZERO | +0x4e8aab0 | 143.718 | 3.590 |
| 7 | CLZERO | +0x4e8aaf0 | 39.452 | 990 |
| 8-14 | CLZERO +0x4e8ab2d / ab53 / ab72 / ab91 / abb4, MONITORX +0x4fb0d21, MWAITX +0x4fb0d52 | 0 | 0 |

"İlk 15" istendi; vurulan yalnız 7 RIP var, geri kalan 7 gerçek yer bu koşuda hiç vurulmadı.

**Çevre (tam döküm `raporlar/amd_disasm.txt`):**
- CLZERO'ların hepsi tek bir sıfırlama işlevinde (0x144e8aa50..abd0). Hızlı yol 5 döngü; her tur 64 byte siler:
  ```
  144E8AA70: clzero            ; [rax] 64 byte sıfır
  144E8AA73: add rax,40h
  144E8AA77: cmp rax,r10
  144E8AA7A: jb  144E8AA70     ; her 64 byte bir istisna
  144E8AA7F: add r10,1B80h     ; sonraki dilim
  ```
  ab2d..abb4 sınır kontrollü yavaş yol; hiç vurulmadı.
- MONITORX/MWAITX: oyunun çit (fence) bekleme işlevi FUN_144fb0ad0 (bd7/c00 sıcak, d21/d52 soğuk).
- Ölçüldü, dokunulmadı. İleride doğal çare: döngünün tamamını tek `memset`'e, çit beklemesini `pause`/`WaitOnAddress`'e
  çevirmek (istisna döngü başına 1'e iner). **K1'in 600 s engeli bu değil**: koşular bellekten ölüyor.

## 3. (a) Asıl sorumlular
1. **Akış havuzu bölümü, 6,2 GB, SEC_COMMIT, baştan.** Commit'in en büyük tek kalemi; ayna görünümle RAM'de iki yoldan dokunuluyor.
2. **Direct3D sistem belleği, ~5,4 GB (NON_LOCAL tepe 6,9 GB), yüklemede büyüyen.** 15 GB RAM tepesinin artışını bu sürüyor.
   Adı bilinen kısmı 22 × 64 MiB UPLOAD parçası (1,4 GB, hiç geri verilmiyor); kalan ~4 GB adlandırılmadı.
   `VICTORY_MEM_POOL_IN_PC=1` ile havuzların D3D heap olarak açılması (ilk kareden önce 4,55 GB NON_LOCAL) büyük
   ihtimalle aynı belleğin ikinci sayımı: **tahmin, kanıtlanmadı**.
3. **Kart havuzları, 4,5 GB, baştan commit:** write_only 2,2 GB + tutarlı 1,17 / 0,60 / 0,56 GB.
4. Küçükler: D3D debug katmanı 0,3 GB (gereksiz), ses 0,4 GB (oyunun kendi isteği).
5. **Suçsuz:** 2 × 24 GiB pencereler (yalnız reserve), AMD istisnaları (CPU yükü, bellek değil), bilinmeyen importlar (0).

## 4. (b) En dar Faz 1 planı — Tek Ev (ONAY BEKLİYOR, kod yazılmadı)
İlke: eski `mem::pages` / `mem::card` / `virtual_alloc` yollarına yama yok. Yeni `mem::ev` modülü yazılır; akış
bölümü ve kart havuzları ona taşınır. Eski yol `VICTORY_TEK_EV=0` ile geri dönüş olarak kalır.

1. **Tek ev, tek görünüm:** her havuz için tek MEM_RESERVE bölgesi (oyunun gördüğü adresler aynı). Bizim okuyucularımız
   (`stream::wire::report` dahil) aynı görünümü okur; ayna görünüm yok.
2. **İsteğe bağlı commit:** bölüm SEC_COMMIT yerine SEC_RESERVE (ya da özel reserve + 64 KiB'lık commit). Oyunun
   XMemAlloc/VirtualAlloc commit isteği gelince yalnız o aralık commit edilir. Baştan 6,2 + 4,5 GB → yalnız dokunulan.
3. **UPLOAD halkası sabit tavan:** 22 × 64 MiB büyüyen liste yerine 4 × 64 MiB halka, çit ile geri kullanım (tavan 256 MiB).
4. **K1 koşularında D3D debug katmanı kapalı** (−0,3 GB).
5. **Ölçüm kalır:** 38 D3D oluşturma yerinin hepsi ledger'a; kalan ~4 GB'ın adı Faz 1 sonunda belli olur.
   Havuzların D3D heap açılışı (madde 3.2'deki tahmin) bu ölçümle doğrulanır; doğruysa Faz 1'e eklenir.

Kabul ölçütü:
- `bash araclar/kosu.sh 600 "Faz 1: Tek Ev"` 600 s'ye ulaşır; Çıkış Nedeni "süre doldu (600 s)".
- İlk kareden önce süreç özel ≤ 3 GB (şu an 6,5 GB); tepe süreç özel ≤ 9 GB (şu an 14,9 GB).
- `olaylar.log`'da BELLEK ve TAKILMA olayı yok; unknown_called=0.
- Eski yolla (`VICTORY_TEK_EV=0`) 40 s koşu da aynen çalışır (geri dönüş kanıtı).

Dokunulmayacaklar: AMD emülasyonu, shader/gfx çizim yolu, 24 GiB pencerelerin düzeni, ses ayırması.

## 5. Diğer ajana devir notu
- Repo: `C:\CLLL\.calisma\yeni-runtime` (kendi git deposu, dal main). Durum: `STATUS.md`. Taban raporu: `raporlar/K1_TABAN.md`.
- Derleme: `cargo build --offline --profile diag -p app` → `target\diag\yeni-runtime.exe`.
- Koşu: `bash araclar/kosu.sh <saniye> "<tek değişken>" [ENV=değer ...]`. Oto Enter ve takılma bekçileri açık
  (15 s kare yoksa raporlu bitiş; çıkış 20 s'de bitmezse zorla; heartbeat 25 s durursa ya da süre + 40 s geçerse dış kapatma).
  Rapor: `C:\CLLL\.calisma\nr-run\run_XXXX\report.md`, olaylar `olaylar.log`.
- Yığınlı ayırma dökümü: `RT_ALLOC_STACKS=1` (yalnız teşhis; bir kez siyah ekranda takıldı, kilit düzeltildi, yine de varsayılan kapalı).
- Dış röntgen: `python -I araclar/rontgen.py <çıktı klasörü> 3 40` (koşuyla aynı anda).
- İlgili kod: `crates/mem/src/pages.rs` (map_run, page_bytes), `crates/mem/src/card.rs` (write_only_pool),
  `crates/mem/src/lib.rs` (virtual_alloc, XMemVirtualAlloc), `crates/stream/` (UPLOAD parçaları), `crates/mem/src/ledger.rs`.
- Kurallar: aynı anda tek oyun koşusu; Yiğit koşu sırasında PC'yi kullanır; açılışta ~20 GB boş commit gerekir;
  GDK malzemesi hiçbir yere yayınlanmaz; commit'lerde ajan imzası yok.
