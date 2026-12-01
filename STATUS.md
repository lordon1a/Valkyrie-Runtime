# yeni-runtime — STATUS

## Hedef + sıradaki adımlar
- K0 KAPANDI (30.11). Kanıt: `k0_harita/06_K0_KAPANIS.md`.
- K1 taban ölçüldü (30.11): 600 s şartı eski yolla KALDI (34,5 s / 44,6 s; kök neden bellek). Rapor: `raporlar/K1_TABAN.md`.
- Sıradaki (Yiğit'in kararı): 1) K1'i "taban ölçüldü, duvar bellek" diye kapatıp K7 Tek Ev'e geçmek mi, yoksa K2-K6'yı Series S/kısa koşularla sürdürmek mi.
  2) AMD komut emülasyonu saniyede ~55.000 istisna: yerinde yama adayı (ölçülmedi).

## Kanıtlanmış gerçekler
- Git: `main`, f89acd0 (K0 + K1 iskeleti), ardından gozlem olay/tepe ölçümü commit'i.
- Çalışma alanı: gozlem + eski yol (Native-Runtime d0d9f15: host, sys, mem, gfx, shader, rt, stream, app, xlate). Binary `target/diag/yeni-runtime.exe`.
- Importlar: 570 IMPLEMENTED, 11 STUB_SAFE, 6 UNKNOWN; bütün koşularda bilinmeyen import çağrısı 0, stub çağrılan 3.
- run_0006/0007 (Series X, RTX 3070 Ti): süreç özel bellek ~15 GB, sistem commit sınıra dayanıyor, D3D 834 "Kernel memory failure" → GPU kaybı 0x887A0007 → oyunun int3'ü (exe+0x2474606, kapı B).
- VRAM tepe 5.487 / 7.249 MB (DXGI bütçe); ortalama kare 42-55 ms (yükleme).
- AMD komutları: CLZERO ~24-39 bin/s, MONITORX ve MWAITX ~2-8 bin/s, RDPRU 0.
- gozlem artık commit/özel bellek/boş RAM/VRAM'i her saniye ölçüyor; ilk sebebi anında `OLAY` olarak yazıyor (`run_XXXX/olaylar.log`).
- Önceki koşular: run_0001 Iris Xe → STOP (düzeltildi: yüksek performanslı kart); run_0002/0005 havuz reddi (AION2 açıktı); run_0003/0004 AMD komutları (emüle edildi).
- Makine: i7-12700H, 15,7 GB RAM, RTX 3070 Ti Laptop 8 GB, Iris Xe; commit sınırı 50-58 GB (disk belleği büyüyor).

## Kanıtlanmamış tahminler
- Series S profili commit'i daha geç doldurur ama aynı duvara çarpar (ölçülmedi).
- RDPRU koddaki tek kalıbı bu yolda hiç çalışmıyor olabilir.
- native-runtime "yazıldı" importlar: davranış testi yok.

## Park
- watch_addrs.json'daki dört değişkenin adresi bilinmiyor.
- Çift kopya byte sayacı henüz beslenmiyor (0 B).
- 2×24 GiB erken rezervasyon, loader_stub.exe ayrımı.


## 30.11 10:00 — Faz 1 adım 1 (ölçüm) sonucu
Kanıtlı:
- PC 09:39'da donması: oyun sistem commit'ini 65.240/65.240 MB'a (disk belleği tavanı) doldurdu. Artık PC KORUMA var: boş commit <400 MB ya da boş RAM <150 MB 3 s sürerse koşu kendini kapatır (run_0021-0023'te 16-18 s'de çalıştı, PC ayakta).
- İlk kareden önceki 4,27 GB NON_LOCAL = aynı belleğin D3D heap olarak açılması (write-only 2199 + coherent 1172 + bölüm 895 MiB). Yeni commit DEĞİL (Şart 1 kanıtlandı).
- Oyun havuzları açılışta tek büyük blok MEM_COMMIT ile istiyor (coherent/write-only type 0x20003000); akış havuzu tek XMemAllocatePhysicalPages (6236 MiB), sonra 25.956 eşleme olayı.
- Write-combine özel bellek 15 s'de 2,9 GB'a çıkıyor (32/15/30 MB'lık sürücü parçaları); D3D nesne ledger'ında yok, sürücünün kendi içinde.
- Oyun 17 s'de 450 komut ayırıcı açıp 15 kez sıfırlıyor. Kendi ayırıcılarımız (VICTORY_OWN_ALLOC=1) doğru çalıştı ama WC büyümesini değiştirmedi: varsayılan kapalı.
- Oyun kapalıyken sistem commit'i 43,2 GB, süreçlerin özel toplamı 15,4 GB: ~28 GB'ın sahibi bilinmiyor. PC 29.11 07:33'ten beri açık.
Tahmin (kanıtsız): o 28 GB dünkü çökmüş koşulardan sürücüde kalan bölümler olabilir; yeniden başlatma testi gösterir.
Sıradaki: yeniden başlatma sonrası boş commit ölçümü; sonra mem::ev (akış bölümü SEC_RESERVE + eşlemede commit).


## 30.11 10:10 — yeniden başlatma + Faz 1 Tek Ev ilk deneme
Kanıtlı:
- Yeniden başlatma: oyun kapalıyken commit 43,2 → 10,3 GB. 33 GB önceki gün çöken koşulardan kalmış. Koşu sonrası commit 10,8 GB'a dönüyor (bugün sızıntı yok).
- Yeni AMD komutu: SSE4a INSERTQ (exe+0x2e7ff1, f2 0f 78 c1 10 10). INSERTQ/EXTRQ emülasyonu eklendi, birim testli; oyunda bir kez vuruldu ve geçildi.
- Şimdiki duvar: 19-25 s'de oyunun kendi tuzağı exe+0x72ac, rax=0x8007000E (E_OUTOFMEMORY). Süreç özel 15,7 GB (16 GB RAM'li PC), commit tepede sınırın 1 GB altında, disk belleği büyümesi geç kalıyor.
- Tek Ev (VICTORY_TEK_EV, varsayılan açık): 6236 MiB akış bölümü SEC_RESERVE + ilk eşlemede commit. Oyun 99.776 sayfanın hepsini hemen eşliyor: tepe değişmedi. Tek etki ilk commit uyarısının 3,2 s → 10,6 s'ye kayması. Geri dönüş (TEK_EV=0) de aynı yerde düşüyor (run_0027 / run_0028).
- PC KORUMA RAM eşiği 50 MB / 5 s'ye çekildi (150 MB açılışta gereksiz tetikliyordu).
Tahmin (kanıtsız): E_OUTOFMEMORY sabit büyük disk belleğiyle (min = max) gider; RAM yine dolar ama commit sınırı baştan yüksek olur.
Sıradaki: Yiğit'in kararı: sabit disk belleği denemesi; yoksa havuzları karta taşıma (VICTORY_MEM_POOL_IN_PC=0, gate5e bekçi riski).

## 30.11 10:45 — Faz 1b adım 1 (Series S) ve 3 (debug kapalı)
Kanıtlı:
- Series S'in iki tuzağı oyunun kendi bütçeleriydi, site yamasıyla X boyuna çekildi (`native-runtime-notes/sites/host.series-s.patches.txt`):
  e2 yazma-birleşik havuz 1277→2199 MiB (run_0031, int3 +0x2219650); derinlik/hedef görünüm bütçesi 297→710 MiB (run_0032, int3 +0x2473e88). FSR kapalı (X-719).
- run_0033 (Series S, yamalarla): 20 sn, ölüm +0x72ac (E_OUTOFMEMORY), tepe süreç özel 12,4 GB; 12,8 sn'de sistem commit sınırı (34,5 GB) doldu, süreç o an 10,35 GB.
- Oyunun kendi commit'leri S'te ~8,9 GB (per-frame 3094 + kart sonuçları 1621 + işlemci 4230 MB); süreçte kalan ~3,5 GB sürücü/bizim.
- kosu.sh K1 varsayılanı: VICTORY_SERIES_S=1 VICTORY_D3D_DEBUG=0 (ek argümanla geri alınır).
- Sızıntı: oyun kapalıyken commit 19,7 GB, süreçlerin toplamı 11,2 GB → ~8,5 GB sahipsiz (çekirdek havuzları 1,2 GB; açıklanmayan kısım koşu başına ~0,9 GB birikiyor). Yeniden başlatma sonrası 10,3 GB idi.
Tahmin (kanıtsız): sahipsiz commit sürücünün/DWM'nin bıraktığı paylaşımlı yüzeyler ya da bölümler.
Sıradaki: yeniden başlatma sonrası temiz 60 sn S ölçümü; WC kaynağı ve çift açılışın gerçek RAM'i.

## 30.11 10:55 — Faz 1b: UPLOAD halkası, gerçek kazanç
Kanıtlı:
- Temiz PC'de (commit 8,6 GB) Series S: run_0034 22 sn, tepe 12,0 GB; ölüm oyun listesinin Close'u E_OUTOFMEMORY (exe+0x72ac, vtable +0x48), boş RAM 15 MB.
- Havuz 3977→2048 MiB (VICTORY_LOW_RAM, nr-chunk-verify'dan taşındı): run_0035 tepe değişmedi (12,0 GB, 20 sn'de havuz daha dolmamış).
- RT_ALLOC_STACKS (run_0036): sürücü WC belleğinin en büyüğü akışın UPLOAD tamponları, 31×64 MiB = 1984 MiB (begin_wrote yolu).
  Sebep: tampon geri dönüşü kopya çitinin yanında oyunun tüm listelerinin bitmesini de (card_mark) bekliyordu.
- Düzeltme (stream/card.rs): staging yalnız kopya kuyruğu okur, kendi gönderiminin çitinde geri döner (retire_up);
  256 MiB tavan (VICTORY_UPLOAD_RING_MB), dolunca çit beklemesi sayılır (stream: upload ring full ...).
- run_0037: tepe süreç özel 9,7 GB (12,0'dan), kartın PC segmenti 5,2 GB (7,4'ten); tek 64 MiB tampon yetti.
  Koşu 19 sn'de PC KORUMA ile kapandı: sistem commit 33,0/33,3 GB (koşular arası sızıntı, oyun kapalıyken 18,4 GB).
- kosu.sh K1: VICTORY_SERIES_S=1 VICTORY_D3D_DEBUG=0 VICTORY_LOW_RAM=1 (havuz 3016 MiB).
Tahmin: ayna görünüm aynı bölümün ikinci görünümü, ek RAM değil (yalnız sayfa tabloları); çift açılış DXGI'de iki kez sayılıyor, ek fiziksel sayfa yok (ölçülmedi).
Sıradaki: yeniden başlatma, ardından 600 sn K1.

## 30.11 11:02 — K1 uzun koşu (run_0038), 205 sn'de elle durduruldu
Kanıtlı: Series S + UPLOAD halkası + düşük RAM ile 205 sn çökmesiz, 30 fps tempo; süreç özel 21 sn'de 9,7 GB'a çıkıp
205 sn'ye kadar 9,8-10,0 GB'ta düz kaldı, kart PC segmenti 5,2-5,4 GB düz. Ekran siyah (çizim yolu; Faz 1b kapsamı dışı).
Yiğit "ekran siyah, 600 sn'ye gerek var mı" dedi; bellek düzlüğü görüldüğü için durduruldu.
Sıradaki: siyah ekran (çizim/compose yolu) ve koşular arası commit sızıntısı.

## 30.11 11:30 — Sızıntı kökü ve siyah ekran ayrıştırması
Kanıtlı (sızıntı):
- perfinfo.ps1 (GetPerformanceInfo): koşu başına sahipsiz commit +842..+896 MB; KernelPaged/NonPaged ve tutamaç sayısı düz, geride süreç yok.
- Temiz kapanış (kuyruk boşalt 17-22 ms, swap chain bırak, açılan heap'leri bırak) sızıntıyı DEĞİŞTİRMEDİ (+889, +881).
- A/B VICTORY_SECTION_HEAPS=0 (bölümler kart için OpenExistingHeapFromFileMapping ile açılmaz): sızıntı +32 MB.
  Kök: dosya eşlemesinden açılan bölüm heap'leri (ledger: "bölüm (placeholder/parça) 895 MiB, 2 nesne") süreç bitince kernelde kalıyor.
  O düğme kapalıyken oyun 30 sn çalıştı ama 864 GPU adresi evsiz kaldı: düzeltme değil, yalnız kanıt.
Kanıtlı (siyah ekran):
- Series S her koşuda siyah (stills max pixel 0, 1500. kareye kadar); 09:35'teki eski kod da Series S'te siyah (bisect ceaac92) → gerileme değil, S'e özgü.
- Series X 09:29/09:35'te 300. karede görüntü vardı (tek düzlem 3840x2160). S'te sunum 2 düzlem: 0 = 1920x1080, 1 = 3840x2160; ikisi de siyah (VICTORY_PRESENT_PLANE=1 denendi).
- TEK_EV=0: siyah (etkisiz). D3D_DEBUG=1: siyah (etkisiz). X şu an sızıntı yüzünden açılışta havuzu alamıyor (yeniden başlatma gerek).
Tahmin: S'te oyunun kendi ölçekleyicisi (FSR kapalı → tür 6) ya da sahne yüzeyine yazan geçiş bizde yazılmıyor; düzlem yüzeylerini kimin yazdığı ölçülmeli.
Sıradaki: düzlem 0 yüzeyine yazan liste/geçiş sayacı; sızıntı için bölüm heap'ini dosya eşlemesi yerine başka evle açmak.

## 30.11 11:40 — Sızıntı kapandı: bölüm heap'i adresle açılıyor
Kanıtlı:
- Kart için açılan iki bölüm (XMemAllocatePhysicalPages, bayrak 0x280): bölüm 1 = 710 MiB (11360 sayfa, 1 oyun görünümü; Series S'te X boyuna çektiğimiz hedef/derinlik bütçesi), bölüm 2 = 185 MiB (2960 sayfa, 5 oyun görünümü: takma ad var). İkisi de oyunun işlemci adres alanına eşli.
- Süreç kapanınca tüm tutamaçları Windows kapatıyor; sızıntı tutamaç/görünüm değil, OpenExistingHeapFromFileMapping'in kernel referansı.
- Düzeltme (homes.rs, düğmeli): aynı bölüm, mem'in bölümün tamamını gören kendi görünümü üzerinden OpenExistingHeapFromAddress ile açılır. Aynı fiziksel sayfalar; kopya ve sayfa izleme yok. VICTORY_SECTION_OPEN=mapping eski yol.
- İki 30 sn Series S koşusu: sahipsiz commit −39 MB ve −20 MB (önce +842..+896). Evsiz GPU adresi 86 = normal koşularla aynı (düğme kapalıyken 864). Tepe süreç belleği 9,85 / 9,75 GB.
- İkinci koşu 20 sn'de PC KORUMA ile kapandı: önceki koşulardan kalan 13,6 GB sahipsiz commit (yeniden başlatmayla gider).
Sıradaki: yeniden başlatma; Series S siyah ekran ve Series X karşılaştırması.

## 30.11 11:55 — Siyah ekran: X'teki sebep bulundu ve kaldırıldı; S hâlâ siyah
Kanıtlı (temiz PC, sızıntı yok: koşudan sonra sahipsiz commit −51 MB):
- X'te de siyahtı; eski kod ceaac92 de siyah → kod değil ortam. Series S yama dosyası kaldırılınca X'te görüntü geri geldi (300/450. kare, max pixel 249).
- Tek tek: yalnız `small_pool_e2` (.rdata 0x146186268, küçük satırın e2'si) açıkken X siyah. Satır X'te okunmuyor ama bu sabit bölgesi başka kodlarca da okunuyor olmalı.
- Düzeltme: e2 yaması .rdata'dan kaldırıldı (yorumlandı); yerine mem ilk XMemVirtualAlloc'ta oyunun kopyaladığı tabloda (0x1471bf9c0, mem.sites.txt boot_pool_e2) 1277→2199 MiB yazar, yalnız VICTORY_SERIES_S=1 (VICTORY_SMALL_E2=0 kapatır).
- X (fsr + hedef yaması açık): görüntü var. S: 30 sn çökmesiz, 9,84 GB, ama düzlem 0 ve düzlem 1 hâlâ siyah. Hedef yaması S'te gerekli (yoksa int3 0x142473e88).
Tahmin: S siyahlığının kalan şüphelisi FSR yaması (oyunun kendi ölçekleyicisi, tür 6) ya da S'in iki düzlemli bileşim yolu.
Sıradaki: upstream (D33T0X/Native-Runtime, 183 yeni commit) PIX yakalaması / yazma izleme araçlarıyla S'te düzlem 0'a kimin yazdığını bulmak.

## 30.11 12:20 — Series S siyah ekran ÇÖZÜLDÜ, K1 600 s dünya yüklemesinde bellekten kapandı
- Kanıtlı: S siyahının kökü 256 bayt hizasız sabit tamponlar (…ff80, kare başına ~22) → null CBV → UI sıfır okuyordu. Düzeltme: 32 MB upload ayna halkasına kopya (VICTORY_CB_MIRROR=0 kapatır), varsayılan düzlem = son (4K UI). S'te logo, dil menüsü görünür (commit 1c9288c). 9069c28 uygulanmadı (VICTORY_OUTPUT'a bağlı, bize uymuyor).
- Kanıtlı: sites/ artık yeni-runtime git'inde; kosu.sh oradan okur; native-runtime-notes temiz.
- Kanıtlı: K1 koşusu run_0072: 138 s, PC KORUMA (commit). Tepe süreç 12,07 GB, VRAM 4,59 GB, sahipsiz commit +17 MB, bilinmeyen import 0. Ayrıntı K1_KAPANIS.md.
- Tahmin: yükleme sırasındaki +1,9 GB'ın büyük kısmı stream tarafı (pool penceresi dışında 811 MB gelen bayt).
- Park: oyun düzlemi 0 (1080p) + UI düzlemi 1 birleştirmesi yazılmadı; dünyada oyun görüntüsü için gerekecek.
- Sıradaki: dünya yüklemesi bellek ölçümü → ≤11 GB → 600 s tekrar.

## 30.11 12:35 — dünya yüklemesinde bellek: büyüyen kalem bulundu
- Kanıtlı: yükleme sırasında süreç özelinin büyümesi (+1,5 GB / 70 s) yazma-birleştirmeli 64 MB bölgeler (12 → 30). Her stream tile heap'i (DEFAULT, 64 MiB) yapılırken süreç özel commit'i tam +64 MiB artıyor (21/21 ölçüm, run_0075). Windows kart belleğini de süreç commit'ine sayıyor: süreç özel ≈ PC belleği (~7 GB) + kart (~5 GB).
- Kanıtlı: akış havuzunu 3016 → 2048 MB indirmek (VICTORY_LOW_RAM_POOL_MB=2048) PC tarafını 968 MB düşürdü ama tepe değişmedi (12,8 GB, run_0073): kart tarafı büyümeye devam etti.
- Kanıtlı: koşu öncesi sistem commit'i 16,1 GB dolu (diğer programlar 11 GB özel + 5 GB sahipsiz); sınır 32,7 GB. Kapanış nedeni sistem commit sınırı.
- Tahmin: stream'in kart kopyaları (tile heaps) üst sınırsız; doku hem havuzda (PC) hem kartta. Kart kopyalarına tavan / boş heap'leri daha erken bırakmak ana kaldıraç.
- Araç: araclar/bolgeler.ps1 (sürecin commit bölgeleri, tür/koruma ile).

## 30.11 12:58 — tile heap tavanı + compose
- Kanıtlı: stream'de geri dönüşüm zaten var (karolar çitten sonra listeye döner, boş heap bırakılır). Büyüyen kalem pencere karoları: 12.544 verildi, 1.381 döndü (havuz baytlarının kart kopyası).
- Kanıtlı: VICTORY_WINDOW_BUFFER=0 oyunu durdurur (200 s'de 837 kare, run_0076); kullanılamaz.
- Kanıtlı: VICTORY_TILE_HEAP_CAP_MB eklendi (varsayılan 2816, commit 4568cfc). 1024 ile denendi: 19 heap reddedildi, koşu yine 86 s'de commit'ten kapandı (run_0077). Tavan VRAM koruması, kapanışı çözmüyor.
- Kanıtlı: koşu sırasında sahipsiz commit 5,2 → 9,9 GB (+4,7 GB, oyunun pagefile section'ları; run_0078). Toplam ayak izi ≈ 15 GB.
- Kanıtlı: compose yazıldı (compose.rs; düzlem 0 ölçekli alta, düzlem 1 önceden çarpılmış alfa ile üste; VICTORY_COMPOSE=0 kapatır). Menü/yükleme ekranı 4K doğru (run_0079, 1700 sunum birleşti).
- Kanıtlanmadı: 3D dünya karesi; dünya yüklemesi hâlâ 101 s'de PC KORUMA ile kapanıyor. Windows sayfa dosyasını kendiliğinden büyütüyor (sınır 32,7 → 33,8 GB) ama boş RAM 150 MB'a düşüyor.
- Geçici yamalar listesi: GECICI_YAMALAR.md (Yiğit'in kuralı: hiçbiri unutulmaz).

## 30.11 13:40 — S bütçeleri ölçüldü ve daraltıldı; dünya yüklemesi 240 s ayakta
- Kanıtlı: ekran seçeneği başlangıçta zaten 1920x1080 (yeni site gfx_output_option, VICTORY_OUTPUT ile 1080'e indirme gereksiz çıktı). 4K olan arayüz düzlemi ve 4K hedef seti.
- Kanıtlı: hedef bütçesi en az 313-320 MiB (297 tuzak) → 336; e2 açılışta en az 1278-1350 → 1536. Ayrıntı GECICI_YAMALAR.md §3.
- Kanıtlı: tile heap tavanı 2816 dünyada aç bıraktı → GPU kaybı (run_0093); varsayılan kapatıldı.
- Kanıtlı: PC KORUMA 101. saniyede commit kuralıyla tetiklenmişti (boş commit 274 MB); artık sayfa dosyası büyürken sayaç sıfırlanıyor.
- Kanıtlı: run_0094: 242 s, süre doldu (çökme/koruma yok). Tepe süreç 13,8 GB, kart 4,75 GB, en az boş RAM 209 MB; t=100 s sahipsiz commit 9,4 GB (baz 5,1).
- Kanıtlanmadı: 3D dünya karesi. 240 s'de yükleme döngüsü sürüyor; kare 3600 hâlâ yükleme görseli.
- Yapılmadı: pencere çift kopyası (Adım 2).

## 30.11 17:05 — run_0095: 600 s dünya denemesi
Kanıtlı:
- 155,6 s'de PC KORUMA kesti; bu sefer gerçek: sistem commit 35.498 / 35.843 MB (sınır büyüdü ve yine doldu), en az boş RAM 28 MB. Kare 2830.
- Süreç özel tepe 12,9 GB, kart 4,72 GB. Kare 1800 hâlâ yükleme görseli. 3D kare yok.
- Oyun kapalıyken sistem commit 17,7 GB (sahipsiz 5,4 GB); oyun koşu içinde ~18 GB commit tutuyor (süreç 12,9 + section).
- run_0094'ün 240 s'yi geçmesi şanstı: aynı ayarla duvar 155 s'de geldi. Kalıcı çözüm bellek: akış havuzu çift kopyası (~3 GB) kapanmalı.
Sıradaki: VICTORY_MEM_RESIDUE=1 ile karta gönderilen sayfalara işlemci yazması ölçümü (release on send'in 0. adımı).

## 30.11 17:15 — release on send, adım 0: karta gönderilen sayfaya işlemci dokunuyor mu?
Kanıtlı:
- run_0096 (VICTORY_MEM_RESIDUE=1, yazma): 22.421 sayfa gönderildi, 589'una (%2,6) sonradan yazıldı. İlk 16 yazanın hepsi exe+0x325079 (`mov [rsi], rax`, vtable yazımı: nesne kurucu/yıkıcı; havuz sayfasında işlemci nesneleri var). 67 s'de exe+0x546a59d erişim ihlali: sayımın kendi korumasından (normal koşuda görülmedi).
- run_0097 (VICTORY_MEM_RESIDUE=2, okuma+yazma, yeni mod): 20.557 gönderildi; 2.407 okundu (%11,7), 337 yazıldı (%1,6). Dokunulmayan ≈ %87. Bizim kodumuzun gönderilmiş sayfayı okuması 0.
  Okuyanlar: exe+0x9df92c ('PSIN' başlık sihri), exe+0x4ec5366 ve +0x51e435d (0xa0 adımlı nesne alanları). Yani bazı sayfalar işlemci üst verisi + grafik verisi karışık.
- PC KORUMA 64,9 s'de kesti (boş commit 301 MB): makine yükü koşudan koşuya değişiyor.
Sonuç: release on send uygulanabilir. Gönderilen sayfaların ~%87'si bırakılabilir; dokunulanlar karttan geri getirilip "işlemci sayfası" diye işaretlenir. Tahmini kazanç 155 s'de ~2-2,5 GB commit (ölçülmedi).
Sıradaki: release on send kodu (README §5.4): havuzu sayfa başına section'a bölmek, gönderileni kapatmak, dokununca karttan geri getirmek.

## 30.11 17:30 — release on send, adım 0b: dokunma ne kadar sonra?
Kanıtlı (yr-1130-1705, VICTORY_MEM_RESIDUE=2, 69 s): 22.544 sayfa gönderildi; ilk dokunuşların 2.876'sı < 1 s, 22'si 1-5 s, 16'sı 5-30 s, sonrası 0.
Yani gönderimden sonra birkaç saniye bekleyip o sürede dokunulmayanı bırakmak sayfaların ~%87'sini kurtarır; geç dokunuş nadir ama karttan geri getirme yolu şart.
Sayım koşuları 67-69 s'de çöküyor (exe+0x546a59d yazma, exe+0x3e549ef okuma); normal koşularda yok. Şüphe (kanıtsız): çekirdek yolları (oyunun ReadFile'ı) korunan sayfaya yazınca istisna değil hata dönüyor. Release on send'de bu yol önceden gerçekleştirilecek (bind.rs read_file sarmalayıcısı, dstorage page_bytes).
Hazır arama: yerel klonlarda (victory*, vw-*, trustno1, alfred) gönderileni bırakan çözüm yok; trustno1 xmem.rs'de "lazy view + materialize" (dokununca gerçek görünüm) var, geri getirme adımında örnek alınacak.

## 30.11 17:35 — run_0100: sayfa dosyası 40 GB (sınır 57 GB)
Kanıtlı:
- Commit duvarı kalktı: tepe 30,5 / 57 GB. Koşu 188 s sürdü; kare 1800 kararan yükleme görseli (geçiş başlıyor).
- 188 s'de GPU KAYBI 0x887A0006 (DEVICE_HUNG, TDR): present 2420'de birkaç saniye takıldı, kart 7.114 / 7.249 MB dolu, süreç özel 15,7 GB.
- TDR ayarları varsayılan (2 s). foxhound tdr.rs: yavaş dünya karesi için TdrDelay yükseltilir.
Tahmin: ilk dünya kareleri 2 s'yi aşıyor ve/veya VRAM taşması yavaşlatıyor.
Sıradaki: Yiğit TdrDelay=60 yapar (sistem ayarı, yeniden başlatma), sonra aynı koşu.

## 30.11 17:45 — TdrDelay 60 + LOADER_WORD=follow
Kanıtlı:
- run_0101 (TdrDelay 60): kare 2400'de yükleme görseli tamamen karardı; 160 s'de kart 7.351 / 7.249 MB (bütçe aşıldı), kare 2689'da 15 s takılma, 195 s çökme.
- run_0102 (VICTORY_LOADER_WORD=follow, tek değişken): 320 s'nin tamamı ayakta. Kare 2700-3600 siyah ekran + sağ altta yükleme simgesi (ikinci yükleme evresi). Yükleyici ilerliyor (gerekli nesne sayıları değişiyor), kelime 89 kez "sığmıyor" diye tutuldu. Kart tepe 7.653 MB, 248 s'de bütçe aşımı olayı ama çökme yok.
- Son saniyelerde kare medyanı 66 ms, kart 1,9 ms; bizim gfx katmanı kare başına 175 ms (yükleme sırasında darboğaz bizim CPU tarafı).
Sıradaki: aynı ayarla 600 s.

## 30.11 17:55 — run_0103 (follow, 600 s hedef)
Kanıtlı:
- 498 s yaşadı, çökme yok; TAKILMA ile kesildi: kare 5874'te durdu, oyun thread'leri semaforda bekliyor (exe+0x166245a semaforları), GPU kaybı yok.
- Kare 3600/4500/5400: yükleme görseli geri geldi (ikinci yükleme ekranı), 3D dünya yok.
- Yükleyici 395 s'de gerçekten çalışmaya başladı (asked_new 0→238, steps 13), 480 s civarında ilerleme durdu ("paused 1").
- Tepe: süreç özel 18.4 GB, commit 33.1/57 GB, en az boş RAM 92 MB, kart 7488/7249 MB.
Kanıtsız: takılmanın sebebi RAM/VRAM baskısı mı, yükleyicinin beklediği bir iş mi.

## 30.11 18:05 — AMD yamaları yerinde (run_0104)
Kanıtlı:
- bind.rs: cpu-clzero-loop (stub'a call), cpu-monitorx (NOP), cpu-mwaitx (PAUSE+NOP) yazıldı; cpu-insertq bilerek #UD yolunda. Açılışta "26 patch sites applied" (önce 12).
- run_0104 150 s temiz. AMD istisnası: 3 (INSERTQ); önce ~57k/s (run_0103 amd-rip ~28 M / 498 s).
- 145 s'de kare 3342 (run_0103: 2768) → +%21 kare.
- Yükleyici hâlâ 115 s'de başlamamış (required 0/13/0) — giriş gecikmesinin ana sebebi AMD değil.

## 30.11 18:15 — dönüştürme kuyruğu (run_0104 / run_0105)
Kanıtlı:
- Okuma+zlib darboğaz değil: 10 worker, decode 27.8 s CPU / 145 s (~%2 meşgul); akış ~25-40 MB/s.
- Doku dönüştürme görevleri yığılıyor: çıkışta kuyruk run_0103 55,072, run_0104 9,288.
- run_0105 (VICTORY_STREAM_TASKS=9, tek değişken): daha kötü. 145 s'de kare 2720 (run_0104: 3342), istek 51k (74k), kuyruk yine 10,362.
- Görev başına ortalama 2.7 ms (160 s / 59,821); 9 worker ortalama ~1.2'si dolu iken kuyruk büyüyor → görevler CPU değil kilit/bekleme bağlı (tahmin, ölçülecek).
Sıradaki: dönüştürme görevinin içinde kilit bekleme süresini ölç (pool kilidi, kopya kuyruğu).

## 30.11 18:30 — readable kontrolü kilidin altından çıktı (run_0106..0108)
Kanıtlı:
- run_0104'te wire lock 150 s'de 95 s tutuldu, bunun 77 s'i card.rs `readable` (VirtualQuery); diğer thread'ler 744 s bekledi.
- Yavaş kontrollerin hepsi write-only pool'da: 1.5 GiB eşlemede VirtualQuery çağrı başı 14-19 ms (yr-1130-1818 örnek logu).
- Düzeltme: `mem::views_cover` — aralık write-only pool içindeyse ya da mem'in kendi görünümleriyle kaplıysa Windows'a sorulmaz (`VICTORY_READABLE_ASK=1` eskiye döner).
- run_0108: readable 0 s (25,949 kontrolün hepsi hızlı yol), kilit tutma 95→40 s, bekleme 744→203 s, istek 145 s'de 112k (önce ~70k), yükleyici ~115 s'de başladı (önce 395 s).
- run_0108 128 s'de TAKILMA: kart 6777/7249 MB, son karelerde kart süresi 0.6→1.6→41.8 s. run_0103'ün 450+ s'deki tablosunun aynısı (kart kare başı 2-6 s, VRAM 7488 MB). Yani aynı duvara artık 4 kat erken varıyoruz.
Kanıtsız: kart süresinin patlaması VRAM taşmasından (WDDM sayfalama) mı, başka bir GPU beklemesinden mi.
Sıradaki: VRAM bütçesi — stream doku/tile heap'lerini kartın bütçesine göre sınırlamak (foxhound: VRAM limiti + talep üzerine doku detayı).

## 30.11 18:40 — donmanın kökü VRAM değil, RAM (run_0109)
Kanıtlı:
- run_0109 (VICTORY_TILE_HEAP_CAP_MB=1536, tek değişken): yine ~130 s'de TAKILMA, kart 5635/7249 MB (bütçenin altında). Kart süresi 98-106 s arası 0.3→8.5 s. Yani VRAM taşması tek başına sebep değil.
- Aynı aralıkta kart PC belleğinden okuyor: 7 s'de 2,280 MB "graphics heap part (cached)" (PC belleği kart için açılmış heap). Boş RAM 176 MB.
Kanıtsız (en güçlü aday): RAM dolu → Windows bu PC heap'inin sayfalarını diske atıyor → kart her gönderimde onları geri yüklüyor → kare saniyeler sürüyor.
Sınama: VICTORY_LOW_RAM_POOL_MB=2048 (~1 GB RAM geri) ile koşu.

## 30.11 18:45 — havuz 2 GB denemesi (run_0110)
Kanıtlı:
- run_0110 (VICTORY_LOW_RAM_POOL_MB=2048, tek değişken): yükleyici ~140 s'de başladı, 177 s'de yine TAKILMA.
- Süreç özel 17.4 GB (havuz küçüldü ama toplam büyüdü), en az boş RAM 124 MB; kart yerel 7934/7249 MB, kartın paylaşımlı (PC) segmenti 4556 MB.
- Donma anında 5 ayrı kuyrukta tek listelik gönderimler aynı anda 1.2-1.4 s, en kötü 10.3 s: tek bir yavaş shader değil, kartın tamamı bekliyor (sayfalama imzası).
- Kare: 1745 dispatch, 5116 indirect execute, 3195 pipeline — gerçek dünya çizimi başlamış.
Kanıtsız: hem yerel VRAM bütçeyi aşıyor hem RAM dolu; WDDM ikisi arasında sayfalıyor. Havuzu küçültmek tek başına yetmiyor.
Sıradaki: paylaşımlı segmentin 4.5 GB'ının dökümü (hangi heap/kaynak PC segmentinde) ve yerel VRAM'in bütçe altında tutulması.

## 30.11 18:50 — converter açık (run_0111)
Kanıtlı:
- run_0111 (VICTORY_STREAM_CONVERTER=1, tek değişken; kosu.sh varsayılanı 0): 155 s'de TAKILMA, 145 s'de kare 2185 (run_0108: 1952), istek 112k (aynı), kart tepe 8311/7249 MB.
- Belirgin fark yok; varsayılan 0 kaldı. Donmayı değiştirmiyor.

## 30.11 18:55 — follow kapalı (run_0112)
Kanıtlı:
- run_0112 (VICTORY_LOADER_WORD varsayılan, yeni düzeltmelerle): 147 s'de aynı TAKILMA, en az boş RAM 33 MB, kart 6995/7249 MB, PC segmenti 4494 MB.
- Donma follow'dan bağımsız. Yükleyici yine ~115 s'de başlıyor.

## 01.12 01:35 — ölçüm araçları (olcer.py + ozet.py) ve ilk doğrudan teşhis
Yeni: `araclar/olcer.py` (kosu.sh her koşuda başlatır; Windows sayaçları saniyede bir: RAM, working set, sayfa giriş/çıkış, kartın yerel/PC belleği, motorlar, disk) ve `araclar/ozet.py <AD> [AD2...]` (zaman çizelgesi, donma penceresi, kural tabanlı tanı, koşu karşılaştırması).
Kanıtlı (yr-1201-0131, run_0108 ayarları):
- Daha 10-30 s'de: süreç özel 7-11 GB, working set 3.9 GB, boş RAM 124-845 MB, sayfa girişi 10-79k/s. Oyun en baştan diskle sayfalıyor.
- Kartın PC belleği (shared) 20. saniyede 4.4 GB ve sabit (açılışta ayrılıyor).
- Yükleyici 120 s'de başlıyor; 121-128 s sayfa girişi 68-151k/s (disk 270-590 MB/s), kart>1 s ilk 128 s, son kare 144 s.
- Bizim katman kare süresi 70-120 s'de 79→547 ms, kilit beklemesi 10 s'de 28-53 s: sayfalamanın CPU tarafı.
Sonuç: donmanın kökü fiziksel RAM yetersizliği → disk sayfalaması. VRAM ve havuz denemeleri bu yüzden sonuç vermedi.

## 01.12 02:05 — Bellek defteri (defter.py + Rust yığın sayacı + D3D PC sahipleri)
Kanıtlı (yr-1201-0146, yr-1201-0151, 150 s, follow):
- 132 s: süreç özel 12.5 GB, RAM'de yalnız ~2.3 GB. mem'in tanımadığı özel 9.3 GB:
  yazma-birleşik (0x404) 4.9 GB (1-64 MB'lık 146 + 64-256 MB'lık 18 ayırma, 63 s'de 4.0 GB, büyüyor),
  RW >=256 MB 1.45 GB (2 blok: 1 GB + büyüyen ~0.45 GB), 0x1+RW yığın segmentleri 1.36 GB, küçük RW ~0.7 GB.
- Rust yığınımız (host::heap): 121 s'de 1.34 GB canlı, yalnız 349 MB'ı 1 MB+ blok -> küçük RW/yığın segmentleriyle örtüşüyor.
- Bizim yaptığımız D3D UPLOAD/READBACK toplam ~0.45 GB (present readback 316 MB, stream buffers 64, tablolar). Yani 4.9 GB yazma-birleşiğin sahibi bizim D3D kaynaklarımız DEĞİL; sürücü (komut tamponları/iç halkalar) ya da oyunun kaydedilmeyen kaynakları.
- mapped 3,016 MB (bilinmeyen) = mem'in havuz bölüm görünümü olmalı (aynı boy); RAM'de 0.1-0.4 GB.
Tahmin: yazma-birleşik büyüme sürücünün komut ayırıcı/kopya kuyruğu belleği. Sıradaki ölçüm: VirtualAlloc/MapViewOfFile çağıranını (modül) 0x400 bayrağıyla sayan kanca.

## 01.12 02:20 — Ayırma kancası (izle.rs, RT_ALLOC_STACKS=1) + otomatik Enter düzeltmesi
Kanıtlı:
- kosu.sh Enter'ı yalnız ilk 15 s basıyordu; başlık ekranı daha geç geliyor. 0146/0151/0204 az ilerledi (istek 57k/19k, 0138 91k). Düzeltildi: koşu boyunca 2.5 s'de bir; 0209/0212 95k istek.
- yr-1201-0204 (kanca): 150 s'de sürücü 5,342 D3DKMTCreateAllocation; çağıranlar: oyunun liste sıfırlaması (gfx::list_reset -> gerçek Reset) 1,363, oyunun CreateCommandList'i 620, bizim sched::recording Reset ~700, yığınsız (sürücü thread'leri) ~1,800, stamps 256 (kuruluşta). D3DKMTLock2 ile eşlenen bellek yok denecek kadar az: yazma-birleşik bölgeleri çekirdek CreateAllocation'da eşliyor.
- A/B (Enter düzgün, 130 s): taban 0209 yazma-birleşik 6.07 GB, VICTORY_OWN_ALLOC=1 0212 5.84 GB (10,559 ayırıcı tekrar kullanıldı). Kendi ayırıcı havuzu bu belleği küçültmüyor -> ayırıcı başına tutulan komut belleği ana sahip DEĞİL.
- 64-256 MB'lık yazma-birleşik ayırmalar 64 s'de 640 MB, 130 s'de ~2.1 GB (33 ayırma): büyüyen kısım bu.
Tahmin: büyüyen 64-256 MB yazma-birleşik bloklar sürücünün kendi kopyalama/yerleşim (residency, sayfa tablosu güncelleme, UpdateTileMappings) halkaları; doğrulanmadı.

## 01.12 02:35 — Kanca: commit'i büyüten sürücü çağrıları (izle.rs genel D3DKMT kancası)
Kanıtlı:
- Bütün NtGdiDdDDI* kancalanınca oyun ilk kareden önce takıldı (yr-1201-0221). Yalnız bellek çağrılarına daraltıldı, takılmadı (0226, 0231).
- yr-1201-0226/0231 (150 s): commit artışının ~5.2 GB'ı D3DKMTCreateAllocation içinde, yığında ne bizim ne oyunun kodu var:
  D3D12Core+0x12a21 <- D3D12Core+0x47869 <- nvwgf2umx (10+ çerçeve). 47-50 çağrı x ~63 MB = 2.9-3.1 GB, 223-227 çağrı x ~9 MB = 2.0 GB.
  Yani NVIDIA sürücüsü kendi thread'inde, D3D12 ayırma geri çağrısıyla büyük bloklar açıyor (yazma-birleşik büyümesiyle aynı boylar).
- Bizim yolumuzdan gelen commit artışı küçük: OpenExistingHeapFromAddress (mem::homes) ~120 MB, gfx::sched::run -> ExecuteCommandLists 193 MB, stream pencere UpdateGpuVirtualAddress ~220 MB.
- Donma sürüyor: 0231'de 143. saniyede kare süresi 4.7 s.
Tahmin (doğrulanmadı): sürücünün gönderim (pushbuffer/DMA) belleği; kart sayfalamadan dolayı geride kalınca biten iş geri dönmüyor, sürücü yeni blok açıyor -> büyüme donmanın SONUCU olabilir, sebebi değil. Ayırt etmek için büyük ayırmaların zamanı kart gecikmesiyle yan yana konmalı.

## 01.12 03:00 — Zaman çizelgesi + derin yığın: büyüyen belleğin sahibi kart belleği ayırmaları
Kanıtlı (yr-1201-0248 zaman, yr-1201-0253 60 çerçeve yığın):
- Sürücüdeki büyük commit artışları bizim/oyunun kart belleği ayırmalarından: stream::card::make_heap (wire::flusher) 41 x 64 MB = 2.6 GB (+ doku yolu 384 MB), oyunun gfx::dev_create_at kaynakları 172 çağrı 1.7 GB, gfx::sched::run 180 MB. 24 çerçevede yığın sürücü içinde kesiliyordu, bu yüzden "sürücü thread'i" sanıldı.
- Windows her DEFAULT (kart) heap'i için aynı boyda commit yazıyor (log: "tile heap 64 MiB made: process private +64 MiB"); defterde yazma-birleşik özel bellek olarak görünüyor ama RAM'de değil (3 GB'ın 17 MB'ı). Yani RAM'i yiyen bu değil; commit sınırını yiyen bu.
- Zaman: 2-15 s açılışta ~3.1 GB; sonra kart rahatken (kart ms ~1) bile 1-2 s'de bir 64 MB. Büyüme donmanın sonucu DEĞİL, öncesinden geliyor.
- Kartın yerel belleği 30 s'den itibaren ~42 MB/s büyüyor; bütçe 7,249 MB. Donma 115. s'de, yerel 7.08 GB'a gelince başlıyor (kart ms 896, sonra 1904, 7730). Paylaşılan bölüm (PC RAM) açılıştan beri ~4.4-4.6 GB dolu, boş RAM <1 GB -> kartın taşırdığı her şey diske gidiyor.
- stream tile heap'leri 150 s'de 2.88 GB / 45 heap, hiç geri verilmiyor.
Sıradaki karar: (a) akış tile heap'lerini kart bütçesine göre sınırla/geri ver (0109'da 1536 sınırı donmayı 5.6 GB'a çekmişti: tek başına yetmez), (b) açılıştan dolu 4.4 GB paylaşılan bölümü küçült (write-only 1.5 + coherent 1.16 + placeholder 0.52 GB havuzları karta açık).

## 01.12 03:10 — KARAR (Yiğit): Tek Ev şimdi
Çift kopyayla sığmıyoruz (kart 7.25 GB bütçe 115 s'de doluyor, RAM taşmayı alamıyor). Ayar/A-B koşuları durdu.
Hedef: D7 release on send, C aşaması — karta geçmiş ve birkaç saniye dokunulmamış sayfanın RAM'deki aslını bırak (sayfa section'ını kapat), işlemci dokunursa karttaki kopyadan geri getir.
Kanıt ölçütü: aynı 150 s koşuda süreç özel belleği ve boş RAM (olcer/defter), donmanın kalkması (ozet), kare doğruluğu korunur.
Adımlar: 1) B aşamasını (VICTORY_POOL_SPLIT=1) tek başına koştur, çalışıyor mu. 2) C: bırakma. 3) C: dokununca karttan geri getirme. 4) ölçüm.

## 01.12 03:55 — yükleme yavaşlığı ölçümü (hedef: 1 saatte sıkıntının yerini bul)
- Kanıtlı (yr-1201-0323/0335/0339): yüklemede stream'in wire kilidi saniyenin ~%90'ı tutuluyor; B-only (0308) koşusunda da aynı. Takılmanın sebebi bu kilit, Tek Ev değil.
- Kanıtlı (0339, kilit içi süre ölçümü): doku tanımı kilit içinde: kart dokusu yapımı 6.6 s, havuza bildirme 12.2 s, rapor 15.9 s; varış (arrival) raporu 11.0 s. En büyük pay "rapor" adımı.
- Kanıtlı (kod): rapor adımı her gönderilen sayfa için mem'in state kilidini 2 kez alıyordu (pool_page_number, page_of); Tek Ev bırakma işçisi state'i tek seferde 1024 sayfaya kadar (dosya yazımı dahil) tutuyordu.
- Yapıldı: NR cbc3478 (kopya kuyruğu tek gönderici, kilit dışında) port edildi — kilit doluluğunu değiştirmedi (0335). NR 0157462+d77c17f (census + chunked open) port edildi, varsayılan kapalı, henüz ölçülmedi.
- Yapıldı: release::sent artık yalnız havuz indeksini kuyruğa atar (mem kilidi yok); işçi 16 sayfalık tutuşlarla bırakır, tutuş süresi ölçülür. Ölçüm koşusu çalışıyor.
- Karelerde (0323): yükleme ekranı resmi doğru çiziliyor.

## 01.12 04:27 — 1 saatlik ölçüm hedefinin sonucu
- Kanıtlı (0344/0352 olcer): yüklemede asıl yavaşlık RAM taşması: saniyede 17-52 bin sayfa diskten geri okunuyor, boş RAM 113-414 MB. Bütün koşularda var (B-only dahil). wire kilidi doluluğu bunun belirtisi (kilit tutan iş sayfa beklerken herkes bekliyor).
- Kanıtlı (0347 census): kartın paylaşılan bölümü (sabitlenmiş RAM) açılıştan 20 s içinde 3.4 GB; çoğu oyunun belleğinin karta açılan parçaları. 64 MB'lık parçada kart yalnız 1-14 sayfa (1056'dan) okuyor.
- Yapıldı ve ölçüldü (0352): VICTORY_MEM_CHUNK_MB=4 ile paylaşılan bölüm 3.6→2.9 GB, coherent pool açılanı 528→120 MB, diskten sayfa/s 24k→17k. Tek Ev'e uygun (veri tek yerde; yalnız karta açılan pencere küçüldü).
- Kanıtlı (0344/0352): ~140 s'de kart yereli 7.08 GB'a (bütçe 7.25) ulaşıyor ve 15 s donma geliyor. İkinci duvar: kartta stream tile heap 2.5 GB + oyunun kaynakları 2.27 GB + yerinde dokular 0.56 GB.
- Kareler (0323, 0352): yükleme ekranı resimleri doğru ve sırayla değişiyor.
- Sıradaki: (1) kart yereli bütçe sınırında stream kopyalarını geri bırakma (kartta da tek ev: havuz kadar), (2) write-only pool hâlâ 1 GB açık — kartın okuduğu aralığa göre aç, (3) present readback 316 MB paylaşılan — küçült.
- Park: wire kilidi içindeki "pool told" 10 s, "card texture made" 6 s.

## 01.12 04:10 — DÜZELTME: 128-134 s'deki "donma" kapı karesi (dünyaya geçiş)
- Kanıtlı (0352, 0403): o saniyedeki tek kare 380 draw + 330 mesh + 3478 dispatch (yükleme karesi ~9 draw). NR notlarındaki "kapı" (first world frame); NR kapıya 186-293 s'de varıyordu, biz 128-134 s.
- Kanıtlı: kapıdan sonra kart boşta (bütün kuyruklar bitmiş, kopya kuyruğu boş, yükleme istekleri 111k/111k bitmiş); oyun yeni iş göndermiyor. NR'deki "kart %100 meşgul" değil.
- Kanıtlı: koşuları kendi gözlemcimiz bitiriyordu (15 s kare yok → end_run). RT_TAKILMA_BITIR=0 eklendi (takılma yalnız kaydedilir).
- Kanıtlı (0359, kapıya varmadan): kart yereli 8.05 GB'a çıkıp bütçeyi aştı, oyun 30 fps sürdü (Windows taşırdı); 2800. karede yükleme ekranı kararıyor.

## 01.12 04:22 — kapıdan sonra: oyunun bekçisi
- Kanıtlı (0407, 0416): kapı karesi 134-149 s'de geliyor (370-380 draw, 330-341 mesh); sonra 30 s kare yok ve oyunun kendi bekçisi (game+0x2215c35, thread girişi +0x2215eca) 0 adresine yazıp çöküyor. NR gate6'daki durumun aynısı.
- Kanıtlı (0407 takılma): kart boşta, akış istekleri hepsi bitmiş; kopya sayacı takılmada da ilerliyor (13308→19263). Kareler (0407 2010-2150): hâlâ yükleme ekranı resmi.
- Kanıtlı (0416 örnekleyici, araclar/ornekle.py): takılmada 122 iş parçacığının hepsi %85+ beklemede; oyunda sıcak döngü yok. Oyun bizden bir şey bekliyor (ne olduğu bulunmadı).
- Kanıtlı (0412): başka bir kilitlenme: kart kuyruğu işlemci hücresi 38'i bekliyor, bellek 38 okuyor ama çit 37 (kapı kancası bu yapıda kurulu değil; hücre yalnız oyunun bir sonraki gönderiminde kontrol ediliyordu). Yapıldı: gfx hücre yoklayıcı (1 ms, VICTORY_CELL_POLL=0 kapatır). 0416'da bu kilitlenme olmadı; yoklayıcının düzelttiği henüz görülmedi.
- Sıradaki: kapıdan sonraki 30 s'de oyunun beklediği şeyi bul: oyun iş parçacıklarının beklediği nesneleri (game+0x166245a semaforları, +0x1ad0e0f olayları) kimin sinyallediğini izle; ornekle.py'ye çağıran yığını ekle.

## 01.12 04:25 — kapıdan sonra ana iş parçacığı neyi bekliyor (byte düzeyi)
- Kanıtlı (0416 wait satırları): ana iş parçacığı 5160, 134.6 s'den beri game+0x258ae06'da yaratılmış bir olayı SÜRESİZ bekliyor; çağıran game+0x509898d.
- Kanıtlı (söküm, araç scratch dis.py): game+0x5098940 = "bekleyen işler bitsin" beklemesi: sayaç [obj+0x48] 0 değilse `lock xadd 0x80000000`, sonra [obj+0x50]'deki olayı bekler, sonra sayacı sıfırlar. Aynı kalıp game+0x1a3ac64 ve +0x509b6e9'da (üç bekleme yeri).
- Tahmin: [obj+0x48] sayacını düşürüp olayı tetikleyecek iş hiç bitmiyor. İşçiler boşta (olay +0x1ad0e0f), yükleme istekleri bitmiş; kart kopyaları sürüyor. Bitmeyen işin kart tamamlaması (çit/sorgu) ya da bizim cevaplamadığımız zaman uyumsuz bir çağrı olması muhtemel.
- Sıradaki: sayacı azaltan yeri bul (obj+0x48'e lock dec/xadd -1 ve +0x50 SetEvent); kapıdan sonra obj'nin adresini wait satırındaki rcx'ten al, donanım izleme noktası (DR0) ile o sayaca kimin yazdığını yakala.
- Kanıtlı (söküm): bekleyen nesnenin sanal tablosu .rdata +0x6186300 (yuva +0x40 = game+0x50989b0: önce +0x98a70, sonra [obj+0x44c] adet alt nesne [obj+0x450] üzerinde +0x98a20). Alt nesne listesi olan büyük bir sınıf (alanlar +0x480'e kadar).
- Araçlar (scratch, gerekirse araclar/'a alınır): dis.py (adres çevresi söküm), ara.py (bayt kalıbı arama), vt.py (sanal tablo ve komşuları).
- Kanıtlı (0422 kontrol, Tek Ev C kapalı): kart yereli 8.0 GB, özel 18.3 GB; kart tek kareyi 4.7/10/45 s'de bitiriyor, kapıya düzgün varılmıyor, sonra oyunun bekçisi. Tek Ev C şart; kapı sonrası beklemenin sebebi C değil (C açıkken kart boşta, ana iş parçacığı iş sayacını bekliyor).
- Kanıtlı (söküm, 04:30): bekleyen sayacı [obj+0x48] azaltan TEK yer game+0x500a237 (`lock xadd -1`; önceki değer 0x80000001 ise = son iş + bekleyen var → [obj+0x50] olayını game+0x5930 ile kurar). Bu kod game+0x5009bc0 işlevinin içinde, iki çağıran var: game+0x5009b3e (r9b=1, önce game+0x4f2e340 araması) ve game+0x500b899 (iş dizisi temizliği, r8/r9=0). Sayaca yalnız 0x500a103 (jle) / 0x500a14e (jge) dallarından varılıyor.
- Sıradaki: bu iki çağıran yere (ve 0x500a237'ye) donanım kesme noktası / sayaç koy; kapıdan sonra hiç çağrılmıyorsa işi bitirecek iş parçacığı çalışmıyor, çağrılıyor ama dallar atlıyorsa koşul (r8+0xe0 durum baytı) bizim taklidimize bağlı.
- Kanıtlı (yr-1201-0432, kancalı koşu): game+0x5009bc0'ın iki çağrısı yalnız açılışın ilk 10 s'sinde çalışıyor (a 3589, b 291; son sayım aynı). Kapıda ve sonrasında hiç çağrılmıyor. Yani 0x500a237 bu iki yoldan değil; bekleyen sayacı kapı sonrası azaltacak kod ya başka (dolaylı) yoldan giriyor ya da desenim (0x80000000 yakınında lock xadd/dec [r+0x48]) onu kaçırıyor. Kapı 140 s, STALL 2018. kare.
- Sıradaki: bekleyen nesnenin adresini al (bekleme çağrısında rcx) ve o adresin +0x48'ine donanım izleme (yazma) koy: kimin yazdığı kesin çıkar. Desen aramasını genişlet (lock dec/sub, farklı yazmaç düzenleri).
- Kanıtlı (04:40-04:53, araclar/bekleyen.py, koşular 0441/0446/0450): ana iş parçacığının beklediği nesne bir iş GRUBU (sanal tablo game+0x6546c60, yuva +0x48 = game+0x4e89130). Sayaç [+0x48] = 0x80000001 (bir bağımlılık + bekleyen var). Grup kendi sayacına bağlı ([+0x98] = grup+0x48, [+0xa8] = 1). Grubun kendi kalan sayısı [+0xb0] = 42, üç koşuda da birebir aynı. Görev dizisi [+0x88], [+0x90] = 46 görev: 4 bitmiş, 42 bitmemiş. Grubun yanındaki metinler arayüz/giriş eylemleri ("ContextSimpleAction", "P_MENU_OPTION", "MessageToggleExtraInfo").
- Kanıtlı (söküm): sayacı azaltan gerçek kod game+0x4e53a50. Bir görev bitince grubun [+0xb0]'ı `lock dec`; sıfıra inince bağlı sayaçlar `lock xadd -1`; önceki 0x80000001 ise SetEvent([sayaç+8]). Görevi çalıştıran game+0x4e53a10 → game+0x4e53c30: durum [+0xe0] == 3 ise işlev çağrılmıyor. Ardıllar [+0x78+8i] ([+0x72] adet), ardılın önündeki iş sayısı [+8] (word). Hazır ardıl [+0xb] türündeki kuyruğa konuyor (0x210 baytlık kuyruklar).
- Kanıtlı: takılmada işçiler boşta (park olayları game+0x1ad0e0f INFINITE, semaforlar game+0x166245a 2 s). Bitmemiş 42 iş hiçbir işçide değil.
- Kanıtlı (05:00-05:07): takılma her koşuda olmuyor (0453 kapıdan geçti, 236 s'ye kadar saniyede 5-8 kare). Takılan koşularda ana iş parçacığı hep aynı çağrı zincirinde: game+0x23cf786 → game+0x3d97321 → game+0x3d97370/78. Ya iş grubunu bekliyor (game+0x509898d; 0441/0446/0450) ya da game+0x1e2af59'da yapılan bir olayı (game+0x258dba6; 0502). Yani kare başındaki "bu karenin işleri bitsin" noktası, bazen bitmeyen işle kalıyor: bir yarış.
- Kanıtlı (görseller, 0459): 2400/2600/2800. kareler hâlâ yükleme ekranı (resim doğru, 2600'de solma). Ağır "kapı" karesi dünyaya geçiş değil, yükleme sürerken gelen bir kare.
- Tahmin: 42 görev önündeki bir işin bitmesini bekliyor ve o iş dış bir tamamlanmayı (dosya/kart/async) bekliyor; ya da kayıp bir uyandırma var. Kanıt için görev dökümü (araclar/bekleyen.py, görev başına [+8] önündeki, [+0xb] kuyruk, [+0xe0] durum) takılan bir koşuda alınmalı.
- Not: 0502'de süreç kapanışta takılı kaldı ve bir sonraki koşu üstüne başladı; ikisi de durduruldu.
- Kanıtlı (05:10-05:18, 0507/0511/0514): iki takılma biçiminde de kare akışı küresel game+0x93f3628'deki "kare iş kökü"nü bekliyor (game+0x3d9731c → game+0x3d97350). Kök = aynı grup sınıfı (vt game+0x6546c60), kalan [+0xb0] = 42 (her koşuda). Görev dizisi büyük ihtimalle [kök+0x40], 141 kayıt ([+0x28] = 0x8d; game+0x4f4b630 bu diziyi okuyor).
- Kanıtlanmadı: 141 kaydın alan düzeni. [+0xe0]/[+0xf0] okumaları tutarsız; düzen tahminim yanlış olabilir. Sıradaki: game+0x4f4b630 ve çağıranlarını söküp görev yapısını kesinleştir, sonra bitmeyen 42'yi say.
- Kanıtlı (0514 dökümü, sayım): kare iş kökünün 141 görevinden [+0xf0] = 2 olan 41 + [+0xf0] = 8 olan 1 = 42 = kökün kalan sayısı [+0xb0]. Bitmeyen 42 iş bunlar. [+0xf0] = 2'yi game+0x500a191 yazıyor (sıraya alındı), 1'i game+0x500a21d; game+0x4f4b630 durum-3 görevi 0→1 yapıp kökün [+0xb0]'ını artırıyor (çağıranlar game+0x6981a0.., 0xc695f6, 0xda0912; kök/indeks küresel değişkenlerden).
- Tahmin (sıradaki kanıt): 42 görev sıraya alınmış ama onları çekecek işçi yok; işçiler boşta. Ya kuyruk belirli bir iş parçacığına ait (ana iş parçacığının kendisi olabilir: kendi işini beklerken kilitlenir), ya da sıraya koyan uyandırma kayboluyor. Sıradaki: game+0x500a0e0..0x500a232 ile görev → kuyruk eşlemesini sök, 42 görevin kuyruğunu ve o kuyruğu çeken iş parçacığını bul.
- Kanıtlı (söküm game+0x500a0f0, kare başı sıfırlama): kök [+0xb0] = [+0x3c] (görev sayısı); görev i = [[kök+0x40]+8i]. Görevin öncül sayısı [+0xc9] ≠ 0 ise [+0xf0] = 2 (öncülleri bekliyor), = 0 ise 1 (hazır). Durum [+0xe0] = 3 olan görevler elle tetiklenir (game+0x4f4b630). Yani 0514'te 41 görev ÖNCÜLLERİNİ bekliyor; zinciri tıkayan büyük ihtimalle [+0xf0] = 8 olan tek görev (0514'te indeks 63). 8'i yazan kod henüz bulunmadı (düz mov/lock cmpxchg/or desenlerinde yok).
- Sıradaki: takılmada [+0xf0] ∉ {0,1,2} olan görev(ler)i ham döküm (0x100 bayt + [+0xc9..0xcd]) ve işlev işaretçisi; o görev neyi bekliyor (dış tamamlanma mı, bizim cevapladığımız bir çağrı mı).
- Kanıtlı (0521 + 0514, iki koşuda aynı): tıkayan görev kökün 63. görevi, [+0xf0] = 8, öncül [+0xc9] = 2, [+0xf6] = 1. Görevin işlev kaydı: game+0x3d96230 (kare kodu bölgesi, game+0x548c0'ı bir iş tanımıyla çağırıyor: iç içe iş/bekleme adayı), game+0x5955790, game+0x4eaa040 (game+0x63cd0'a [+0xb],[+0xc] ile gidiyor). Gerçek görev sayısı [+0x2c] = 133; dizinin 133 sonrası çöp. Kalan [+0xb0] bu koşuda 46.
- Sıradaki: game+0x548c0 ve game+0x63cd0 sök; [+0xf0] = 8'in anlamını (askıda/iç bekleme) ve 63. görevin öncül 2 işini bul.
- Elendi (0521/0527): Bink iş parçacığının ReadFile yeniden deneme döngüsü (game+0x314240..0x3142b2: ReadFile başarısızsa hata 6/38/87 dışında 1 ms uyu, tekrar) 0521'de takılma anında uykudaydı. Ama 0527'de takılma aynı 63. görevle oldu ve Bink o döngüde değildi; hiçbir iş parçacığında sıfır olmayan son hata yok. Neden bu değil.
- Kanıtlı: tıkayan görev her takılmada kökün 63. görevi ([+0xf0] = 8, öncül 2). Sıradaki: 63. görevin iki öncülünü bul (ardıl listelerinde 63'ü tutan görevler) ve bayrak 8'i yazan kodu bul (lock or/bts desenleri).

## 01.12 12:15 — Takılmanın kökü bulundu ve düzeltildi: Tek Ev C + oyunun ReadFile'ı
- Kök (Sol'un tespiti, kodda ve 0527 logunda doğrulandı): Tek Ev C bırakılmış havuz sayfasını placeholder yapıyor; işlemci dokununca VEH geri getiriyor ama çekirdek (ReadFile) placeholder'a yazınca hata vermiyor, ERROR_NOACCESS (998) dönüyor. Oyunun dosya okuyucusu game+0x314200 (Bink2 akışları) 6/38/87 dışındaki her hatada game+0x78f5e00 kilidini bırakmadan 1 ms uyuyup tekrar deniyor → Kuyruk 1'in 5 işçisi bu kilidin arkasında → 63. görevin 5 alt işi bitmiyor → kare iş kökü bekliyor. Dünkü "Bink elendi" notu yanlıştı: Sleep(1) LastError'ı sıfırladığı için bekleyen.py göremedi.
- Düzeltme (VICTORY_IO_MATERIALIZE, varsayılan açık, =0 kapatır): host ReadFile/WriteFile tamponu Windows'a vermeden önce mem::release::io_prepare'e söylüyor; aralıktaki her sayfa "io" işaretlenir, bırakılmışsa geri getirilir, bir daha bırakılmaz (geçici pin değil: okumalar overlapped, çekirdek ReadFile döndükten sonra yazıyor). Ayrıca oyunun ilk 16 başarısız ReadFile/WriteFile'ı hata koduyla loglanıyor.
- Birim testi (release::tests): bırakılmış sayfaya ReadFile → FALSE/998 (hatanın kendisi); io_prepare sonrası okuma tam, sayfanın geri kalanı dosyadan geri geldi, io sayfası tekrar bırakılmıyor. mem+host testleri yeşil (boot testi önceden de kırık: site dosyası ister).
- Koşu yr-1201-1209 (0527'nin aynı bayrakları + düzeltme, run_0156): game+0x3142b2 döngüsü 0 kez (önce saniyede ~650), 998 hatası yok (tek başarısız okuma: hata 87, havuz dışı tampon). 6.249 sayfa io işaretli, 5.436 gönderilmiş sayfa bu yüzden bırakılmadı. Kare akışı 1.929'da değil 2.077'de durdu (ilk kareden 123 s yerine ~170 s).
- Yeni duvar (bilinen ikinci duvar): ~190 s'de kart yereli 7.315/7.249 MB, kart kare süresi 585 → 738 → 53.542 ms, kart işi bitmiyor (STALL gfx: not finished by the card), sonra oyunun bekçisi game+0x23cf683'te çöküyor. Yani Bink kilitlenmesi gitti; şimdi VRAM taşması.
Tahmin: io işaretli sayfalar (6.249 × 64 KiB ≈ 390 MB) RAM'de kalıcı; uzun koşuda büyürse yeni bir maliyet (ölçülmedi).
Sıradaki: kartta tek ev (04:27 listesindeki 1: kart yereli bütçe sınırında stream kopyalarını geri bırakma).
