# K1 kapanış koşusu — 30.11 12:16 (run_0072, log yr-1130-1216)

Etiket: "K1 kapanis: Series S goruntu + Tek Ev" · commit 1c9288c · profil: Series S, debug kapalı, low-RAM, CB ayna açık

**Sonuç: K1 KAPANMADI.** 600 s hedeflendi, 138 s'de PC KORUMA kapattı (boş commit 396 MB).
Yiğit menüden oyunu ilerletip dünya yüklemesine geçti; kapanış yükleme sırasında.

- Tamamlanma / çıkış: 138 / 600 s · "PC KORUMA: bellek tükendi (boş commit 396 MB, boş RAM 1113 MB)"
- Tepe süreç belleği: 12069 MB (hedef ≤ 11 GB, AŞILDI). Menüde 9,7–10,1 GB düz; yükleme başlayınca (t≈70 s) +1,9 GB.
- Tepe VRAM: 4587 / 7249 MB (menüde 3317; yüklemede +1,3 GB). Kartın PC segmenti 5503 MB.
- Sistem commit'i: koşu başlamadan 16,4 GB doluydu (sınır 32,7 GB); tepe 32,36 GB.
- Koşu sonrası sahipsiz commit farkı: 5088 → 5105 MB (+17 MB, ≈0; sızıntı yok).
- Bilinmeyen import: 0 (sahte cevap çağrılan 4).
- Piksel: kare 300 ort. [167,97,134] (logo), kare 450 [169,144,126], kare 1800 [32,32,44] (koyu yükleme/menü ekranı, sıfır değil). Son kare (3075) yakalanmadı: koşu 6000. kareden önce bitti.
- Kare süresi: ortalama 43,6 ms (~23 fps); yüklemede median 68 ms, en kötü 1,8 s.
- AMD istisna sayaçları: CLZERO öykünme 5.714.160 · MONITORX atlandı 1.507.838 · MWAITX uyanış 1.505.786 · SSE4a INSERTQ/EXTRQ 2.733 (AMD 7 RIP yamasına dokunulmadı).
- CB ayna: 54.443 hizasız sabit tampon kopyalandı.

Sıradaki: dünya yüklemesinde büyüyen belleği ölç (stream "pool penceresi dışında gelen bayt" 811 MB ilk aday) ve süreç belleğini ≤ 11 GB'ta tut; sonra 600 s tekrar.
