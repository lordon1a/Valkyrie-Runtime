# Geçici yamalar — halının altına süpürülmeyecekler (30.11, Yiğit'in kuralı)

"Menüde çalıştı, tamamdır" denmez. Aşağıdakilerin her biri geçici köprüdür. Sırası gelince açık dünya yüküne göre kalıcı hale getirilir. Bir madde kapanınca kanıtıyla (koşu no, commit) buraya yazılır, satır silinmez.

## 1. Tile heap tavanı kör bir fren
- Şu an: `VICTORY_TILE_HEAP_CAP_MB` (varsayılan 2816, commit 4568cfc). Tavana gelince yeni heap açılmıyor, karo karşılıksız kalıp sıfır okuyor.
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
- `e2` WC havuzu 1277 → 2199 MiB (kopyalanan tabloda, `boot_pool_e2`).
- Hedef/derinlik sayfa bütçesi 297 → 710 MiB (`small_target_pages`, sites/host.series-s.patches.txt).
- Risk: 16 GB RAM + 8 GB VRAM hedefinde fazladan her 1 GB kritik. Ölçüm: koşu sırasında oyunun pagefile destekli section'ları sahipsiz commit'i +4,7 GB artırıyor (run_0078).
- Kalıcı yol: dünyaya oturunca bu alanların S'te neden taştığını bulup S boyuna geri sıkıştırmak.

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
