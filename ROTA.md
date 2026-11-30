# Kendi runtime'ım — rota (30.11.2026)

Hedef: tek oyunun tek exe sürümünü PC'de, çift kopya olmadan, 8 GB VRAM'li sistemde de oynanır çalıştırmak.
Kişisel proje, paylaşılmayacak. GDK başlıkları ve belgeleri serbestçe kullanılır.

## Temel gerçek
Uzun süre görüntü olmayacak. Bu yüzden ilerleme ekrandan değil, **gözlemden** ölçülür. Her katmanın
görüntüsüz bir "kalp atışı" olmalı: log, sayaç, oyunun kendi değişkenleri, PIX yakalaması.
Görüntü en son gelen kanıttır, ilk değil.

## Katmanlar (alttan üste; her biri bir öncekine yaslanır)
1. Exe haritası (statik analiz): importlar, threadler, bellek sınıfları, sga katmanı. Ghidra/REA + GDK.
2. Yükleyici ve CPU ortamı: exe'yi belleğe yerleştirme, importları bağlama, TLS (slot 0, 18.742 yer), thread'ler,
   istisna/çökme yakalama.
3. Sistem servisleri: 19 arayüz çifti (kullanıcı, kayıt, ağ kapalı, zaman, güç, dil...). Küçük sabit cevaplar.
4. Dosya ve akış: DirectStorage, sıkıştırma çözme, oyunun iki 24 GiB penceresi, yükleme bütçesi.
5. Bellek: sınıflar (CPU-only, write-only 2,2 GB, coherent 2,3 GB, grafik yığını 185 MB, placeholder 3,4 GB,
   akış havuzu 6,2 GB). Her sınıfa tek ev.
6. Shader çevirmeni: RDNA 2 → DXIL, ~28.000 pipeline, wave64→wave32, kontrol akışı, kesin kayan nokta.
7. Doku dönüşümü: konsol yerleşimi (tiling) → PC yerleşimi.
8. Grafik komutları: Direct3D 12 Xbox nesneleri → PC Direct3D 12 (liste, kuyruk, fence, descriptor,
   sayfa eşlemeleri, pipeline, present).
9. Ses ve giriş: ses arayüzü, kumanda/klavye.
10. Motor ek yeri (sga, 138 fonksiyon) — en son, katman 8 doğru çalışınca.
11. Ray tracing donanımda, kalite ve ölçek (FSR, bütçe).

## Paralel izler (oyunu çalıştırmadan ilerleyebilenler)
Takılmamanın ana yolu: oyun çalışmıyorken bile ilerleyebilen işler ayrı iz olur.
- İz A — Harita: exe'yi okumak hiçbir şeye bağlı değil. Her zaman ilerler.
- İz S — Shader: 28.000 programın hepsi çevrimdışı çevrilir, derlenir, sayılır. Oyun gerekmez.
  Doğrulama: aynı programı WARP (yazılım renderer) ile çalıştırıp bilinen girdilerle sonuç karşılaştırma.
- İz T — Doku: diskten okunan dokular çevrimdışı dönüştürülür, PNG olarak gözle bakılır.
  Oyundan önce "görüntü" gördüğün ilk yer burasıdır.
- İz R — Çalışma (runtime): katman 2-5, 8, 9. Oyunu gerçekten çalıştıran iz. Ağır iş: aynı anda tek koşu.

## Kapılar (her biri gözlenebilir; geçmeden sonrakine geçilmez)

K0 — Harita tam
- Kanıt: import tablosu, her import için durum (yazıldı / sahte cevap / bilinmiyor). "bilinmiyor" = 0.
- Kanıt: bellek sınıfları ve boyutları GDK bayraklarıyla eşleşmiş.

K1 — Exe yaşıyor
- Kanıt: giriş noktasından ana döngüye ulaşıyor; 10 dakika çökmeden dönüyor.
- Gözlem: thread sayısı, her saniye "kalp atışı" logu, bilinmeyen import çağrısı = 0.
- Görüntü yok. Normal.

K2 — Dosyalar akıyor
- Kanıt: yükleme bitiyor. Okunan byte, istenen byte ile eşleşiyor. Sıkıştırma hatası = 0.
- Gözlem: oyunun yükleme yüzdesi değişkeni (bellekten okunur) 100'e çıkıyor.

K3 — Kalp atışı: ilk Present
- Kanıt: oyun ekrana basma çağrısını düzenli yapıyor (saniyede N kez). Görüntü siyah olabilir.
- Gözlem: kare başına komut listesi, çizim ve dispatch sayısı; Direct3D debug katmanı hataları sayılıyor.

K4 — İlk piksel: menü
- Kanıt: 2D menü ve yazılar doğru. (BBC ve Native-Runtime buraya ulaştı.)
- Kanıt: PIX yakalamasında menü çizimleri tek tek doğru.

K5 — Oyun dünyada (görüntü bozuk olabilir)
- Kanıt: oyunun kendi değişkenleri: oyuncu konumu değişiyor, oyun saati ilerliyor, girişle karakter yürüyor.
- Bu kapı görüntüden bağımsızdır. "Görüntü yok ama oyun oynanıyor" burada kanıtlanır.

K6 — Doğru dünya karesi (hız umursanmaz, RT kapalı)
- Yöntem: tek kareyi yakala → çevrimdışı tekrar oynat (replay) → referansla (VIctory/ALFRED) çizim çizim karşılaştır.
- Kanıt: yanlış cevap tablosu 0; atlanan çizim 0; debug katmanı hatası 0.

K7 — Tek ev bellek
- Kanıt: kare başına taşınan byte ≈ 1 MB; aynı veri iki yerde = 0; K6 karesi hâlâ birebir aynı.

K8 — 8 GB'a sığma
- Kanıt: 8 GB VRAM'li makinede dünya açılıyor; VRAM bütçe içinde; doku bütçe sayısı karta göre ayarlanıyor.
- Kanıt: FSR açık, RT kapalı, fps ölçülüyor (hedef 30).

K9 — Motor ek yeri (fonksiyon fonksiyon)
- Sıra: kaynak/doku oluşturma → sabitler/buffer verisi → pipeline → çizim → present.
- Her fonksiyon: düğmeli; API yolu ile motor yolu aynı kareyi veriyor; iş azalıyor.
- Not: render state 447 fonksiyonda satır içi yazılıyor → bağlam yapısının alan düzeni de çözülmeli.

K10 — Konsolu geçmek: RT donanımda, kalite ayarları, ultrawide, 60 fps.

## Gözlem araçları (K1'den önce kurulur; bunlar olmadan kör kalınır)
- Çağrı izleyici: oyunun yaptığı her import çağrısı, sayısı ve ilk N argümanı.
- Bilinmeyen/sahte cevap sayacı: her koşu sonunda tablo.
- Kare bölünmesi: oyunun süresi / bizim katman / ekran kartı / taşınan byte.
- Oyun değişkeni okuyucu: yükleme yüzdesi, oyuncu konumu, oyun saati (adresler haritadan).
- Kare yakalama + replay: tek kareyi dosyaya yaz, oyunsuz tekrar oynat.
- Koşu raporu: her koşu numaralı, ne değişti, hangi kapı, sonuç. (Native-Runtime'daki "run N" düzeni.)

## Takılma protokolü
1. Bir sorunla 2 gün ilerleme yoksa dur.
2. Küçült: tüm oyun → tek kare → tek çizim → tek shader → tek fonksiyon çağrısı.
3. Referansa bak: VIctory/ALFRED aynı çağrıya ne cevap veriyor?
4. GDK'ya bak: fonksiyonun belgede yazan davranışı ne?
5. Deftere yaz: gerçek mi, tahmin mi. Tahmini gerçek gibi yazma.
6. Yine olmuyorsa: o sorunu "park" et, paralel izlerden birine geç. Hiçbir zaman tamamen durma.

## Kurallar
- Ölçmeden değiştirme. Her değişiklik düğmeli, eski yol yedekte.
- Bir koşuda tek değişken.
- Aynı anda tek ağır koşu (oyun çalıştırma / büyük build).
- Her koşu sonunda defter güncellenir.

## Proje öldürebilecek riskler (erken sınanmalı)
- wave64 programları (179 compute programı yarı yarıya bölünmeli) — İz S'de erken sına.
- Işık yalnızca ray tracing'le geliyorsa: RT kapalı iç mekânlar karanlık kalır (Native-Runtime'da görüldü).
- Oyunun "takılma tuzağı" (hang trap): uzun pipeline derlemesi oyunu kapatabilir → tüm pipeline'lar önceden derlenir.
- 10 GB'lık kartta bile 1,1 GB taşma ölçüldü → K8 sanıldığından zor olabilir; doku bütçesi kesin çözüm mü, erken ölç.

## Başlangıç malzemesi (yerelde var)
- `C:\CLLL\.calisma\native-runtime` — kod (orch dalı, derlenmiş target var)
- `C:\CLLL\.calisma\native-runtime-notes` — notlar: exe/LEDGER.md (X-1..X-731), PLAN.md, sga-layer
- `C:\CLLL\.calisma\nr-run` — koşu klasörü, cache'ler, loglar
- `C:\CLLL\.calisma\vw-runtime` — VIctory hattı (referans / cevap anahtarı)
- GDK dosyaları — yeri belirlenecek

## İlk iş (K0)
1. GDK dosyalarının yerini bul, başlıkları dizinle.
2. Native-Runtime ledger'ından import tablosunu ve bellek sınıflarını çıkar.
3. Her importu GDK başlığıyla eşleştir: durum tablosu (yazıldı / sahte / bilinmiyor).
4. Native-Runtime kodunun hangi katmanlarının alınacağına karar ver (host, sys, xlate büyük ihtimalle evet; gfx/mem yeniden).
