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
