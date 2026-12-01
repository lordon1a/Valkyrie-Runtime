# Geçici yamalar — halının altına süpürülmeyecekler (30.11, Yiğit'in kuralı)

"Menüde çalıştı, tamamdır" denmez. Aşağıdakilerin her biri geçici köprüdür. Sırası gelince açık dünya yüküne göre kalıcı hale getirilir. Bir madde kapanınca kanıtıyla (koşu no, commit) buraya yazılır, satır silinmez.

## 1. Tile heap tavanı kör bir fren
- Şu an: `VICTORY_TILE_HEAP_CAP_MB` var ama varsayılanı KAPALI (0). 2816 ile dünya yüklemesi tavana vurdu: 12.054 heap reddi, reddedilen dokular "bütün" yapıldı (süreç 15 GB), ardından GPU kaybı (run_0093). Kör tavan ters tepiyor.
- Risk: agresif doku akışında sert bir alt sınır (1024 MB denemesi, run_0077) oyunu karo beklerken dondurur ya da boş doku gösterir.
- Kalıcı yol:
  - boşalan karoların gerçek geri dönüşümü;
  - pencere karolarının (window tiles: 12.544 verildi, 1.381 döndü) havuzla çift kopya tutulmaması;
  - sürücünün gizli komut belleğinin kısılması;
  - gerekirse Mip0 kırpma gibi motorun doğasına uygun bütçe daraltma.

## 2. `cb_mirror` geçici köprü
- Şu an: 256 bayt hizasız sabit tamponlar, görünüm yapıldığı anda 256 hizalı 32 MB halkaya kopyalanıyor (commit 1c9288c, `VICTORY_CB_MIRROR=0` kapatır).
- Risk: kopya görünüm anının baytları. Tampon sonradan her karede yeniden yazılırsa (kamera, ışık, animasyon) kopya bayat kalır ve görüntü bozulur. Menüde sorun yok, dünyada çıkabilir.
- Kalıcı yol: Series S'in hizalamayı kaçırdığı noktayı (…ff80, 0x80 hizalı ayırıcı) kökünden bulup oyunun ayırıcısını 256'ya hizalamak.

## 3. Series S bütçe yamaları Series X boyuna çekildi
- 30.11 DARALTILDI (ölçümle):
  - Hedef/derinlik bütçesi: 297'de açılışta tuzak (0x2473e88), 305/312 tuzak, 320/330/380/500 geçti. Şimdi 336 MiB (eskisi 710). Neden: oyun S'te tam bir 4K hedef seti istiyor (3840x2160 D32S8 64 MB, BGRA8/R11G11B10/R10G10B10A2/RGBA8). PC D3D12 her birine konsoldan biraz büyük boyut veriyor (ör. 65.280 KiB / 64.800 ham), toplamda ~16-23 MiB taşıyor. Bütçeyi bir kez açılışta dolduruyor (0x142473e20).
  - e2 WC havuzu: 1277'de açılışta tuzak (0x2219650), 1350/1450/1600 geçti. Şimdi 1536 MiB (eskisi 2199). Kare başı havuz olduğu için dünyada daha fazlası gerekebilir; `VICTORY_SMALL_E2_MB` ile ayarlanır.
  - Kazanç ≈ 1 GB section. Dünya koşusu 240 s'yi tuzaksız geçti (run_0094).
- Açık soru: S'in neden 4K hedef seti seçtiği (ekran seçeneği 1920x1080; arayüz düzlemi 4K). Gerçek S'te de böyle mi, yoksa bizim verdiğimiz bir cevaptan mı?
- Risk: 16 GB RAM + 8 GB VRAM hedefinde fazladan her 1 GB kritik. Ölçüm: koşu sırasında oyunun pagefile destekli section'ları sahipsiz commit'i +4,7 GB artırıyor (run_0078).
- Kalıcı yol: PC boyut farkını hedef setinde konsol boyutuyla cevaplamak (size_desc gibi) → 297'ye dönmek; e2'nin dünyadaki gerçek tepesini ölçüp kırpmak.

## 3b. PC KORUMA eşiği
- 30.11: commit kuralı (boş commit < 400 MB, 3 örnek) Windows sayfa dosyasını büyütürken de kesiyordu. Şimdi sınır son 10 s'de büyüdüyse sayaç sıfırlanıyor; büyüyemezse eski kural geçerli. Boş RAM kuralı (< 50 MB, 5 örnek) aynen duruyor.

## 4. Asıl performans savaşı dünyada
Bunlar olmadan açık dünya 10 FPS'in üstüne çıkmaz:
- 1080p oyun + 4K arayüz birleştirme (`compose`): yazıldı (compose.rs, run_0079 menüde doğru). Önceden çarpılmış alfa varsayımı ve 3D dünya karesi henüz doğrulanmadı.
- 7 sıcak AMD RIP yaması (şimdilik dokunulmuyor).
- Komut listesi bölünmesinin engellenmesi.
- Descriptor önbelleği.
- DXR / ışın izleme yapıları (şu an `VICTORY_RT_OFF=1`).

## Bağlam (30.11 ölçümleri)
- Koşu sırasındaki toplam ayak izi ≈ 15 GB: 10,3 GB süreç özel (kart belleği dahil: Windows her 64 MiB kart heap'ini commit'e sayıyor) + 4,7 GB section.
- Koşu öncesinde diğer programlar ≈ 11 GB, sistem ≈ 5 GB tutuyor. Sınır 32,7 GB.
- Dünya yüklemesi 86–148 s arasında PC KORUMA ile kapanıyor (run_0072, 0073, 0077).

## 01.12 teşhis kancası: oyunun iş tamamlama çağrıları (sys/jobs.rs, sites/sys.patches.txt)
- Ne: game+0x5009b3e ve game+0x500b899'daki `call 0x145009bc0` call-hook ile sayılıyor (davranış aynı). Kaldırmak: sites/sys.patches.txt'yi sil.

## IO işareti kalıcı (01.12, VICTORY_IO_MATERIALIZE)
- Şu an: oyunun ReadFile/WriteFile'ına verilen her havuz sayfası "io" işaretleniyor ve bir daha hiç bırakılmıyor (yr-1201-1209: 6.249 sayfa ≈ 390 MB RAM'de kalıcı).
- Risk: uzun oyunda okuyucu tamponları dolaştıkça işaretli sayfa sayısı büyür, Tek Ev C'nin kazancını yer.
- Kalıcı yol: overlapped okumanın bitişini izleyip (OVERLAPPED olayı / GetOverlappedResult) işareti o zaman kaldırmak; ya da yalnız Bink'in sabit tamponlarını tanıyıp onları ayrı tutmak.
