# yeni-runtime — STATUS

## Hedef + sıradaki adımlar
- K0 KAPANDI (30.11). Kanıt: `C:\CLLL\k0_harita\06_K0_KAPANIS.md`.
- K1 sürüyor (exe 600 s yaşasın, bilinmeyen import çağrısı 0, kalp atışı).
- Sıradaki: 1) commit boşken (≥ ~16 GB boş) 600 s koşu: `araclar/kosu.sh 600 "<değişken>" [VICTORY_SERIES_S=1]`
  2) havuzu tümden commit etmeyen bellek (SEC_COMMIT → isteğe bağlı commit) — K7 işi ama düşük sistemin ilk duvarı burası.

## Kanıtlanmış gerçekler
- Çalışma alanı: gozlem + eski yol (Native-Runtime orch d0d9f15: host, sys, mem, gfx, shader, rt, stream, app, xlate). Binary `target/diag/yeni-runtime.exe`.
- gozlem host'a bağlı: exe'nin her kod importu 28 baytlık sayaç thunk'ından geçer; durum bağlamada yazılır
  (570 IMPLEMENTED, 11 STUB_SAFE, 6 UNKNOWN). Çıkışların hepsi (stop, çökme, süre, quit-now) raporu yazar.
- Koşular (nr-run/run_0001..0005, 30.11):
  - run_0001: Intel Iris Xe seçildi → enhanced barriers yok → STOP. Düzeltme: gfx en yüksek performanslı kartı seçer (`RT_ADAPTER=default` eski yol).
  - run_0002: RTX 3070 Ti; 15 s; Series X havuzu 6.236 MiB "disk belleği dosyası küçük" ile reddedildi → oyunun int3 tuzağı (exe+0x19f5291).
  - run_0003: Series S; havuz geçti; CLZERO (AMD'ye özgü, 0f 01 fc) Intel'de #UD (exe+0x4e8aa70).
  - run_0004: CLZERO emüle; ilk present 16,3 s; MONITORX (0f 01 fa) #UD (exe+0x4fb0bd7).
  - run_0005: CLZERO/MONITORX/MWAITX/RDPRU emüle; Series S havuzu 3.977 MiB da reddedildi (commit boş 9,3 GB; AION2 açık, ~11,8 GB).
- Bütün koşularda bilinmeyen import çağrısı 0 (stub çağrılan 3: D3D12ConfigureVirtualMemoryX, iki appnotify).
- Exe .text'te bayt kalıbı sayısı (üst sınır, yanlış pozitif olabilir): CLZERO 11, MONITORX 2, MWAITX 2, RDPRU 1.
- Makine: i7-12700H, 15,7 GB RAM, RTX 3070 Ti Laptop 8 GB, Iris Xe; commit sınırı 55,6 GB (pagefile 40 GB).

## Kanıtlanmamış tahminler
- MWAITX/RDPRU emülasyonu henüz bir koşuda tetiklenmedi (sayaç görülmedi).
- Commit boşken Series X/S'in 600 s yaşayıp yaşamadığı bilinmiyor.
- native-runtime "yazıldı" importlar: davranış testi yok.

## Park
- watch_addrs.json'daki dört değişkenin adresi bilinmiyor (oyun tick'i şimdilik present sayısı).
- 2×24 GiB erken rezervasyon, loader_stub.exe ayrımı: eski yol hâlâ isteğe bağlı rezervasyon yapıyor.
- K0 çıktıları repo içinde: `k0_harita/` (kosu.sh bunu okur).
