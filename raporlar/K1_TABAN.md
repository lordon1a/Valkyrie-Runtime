# K1 kapanış ve taban ölçümü (30.11)

Koşular: `C:\CLLL\.calisma\nr-run\run_0006` (commit f89acd0, kod değişikliği yok) ve `run_0007` (aynı kod + gozlem olay/tepe ölçümü). İkisi de Series X profili, eski yol (d0d9f15), RTX 3070 Ti Laptop.

## Sonuç: 600 s geçmedi
| | run_0006 | run_0007 |
|---|---|---|
| Süre | 34,5 s | 44,6 s |
| Kare | 448 | 933 |
| Ortalama / en uzun kare | 55,5 ms / — | 42,1 ms / 3.305 ms |
| İlk olay → son | GPU kaybı ~25-27 s, oyun tuzağı 34,5 s | boş RAM 468 MB (5,3 s) → commit sınırı (13,0 s) → D3D 834 "Kernel memory failure" (42,7 s) → GPU kaybı 0x887A0007 (43,2 s) → oyunun int3 tuzağı exe+0x2474606 (44,4 s) |

Kök neden: eski bellek katmanı. Süreç özel belleği 30 s'de ~15 GB'a çıkıyor (15,7 GB RAM'li makine), sistem commit'i sınıra dayanıyor (disk belleği sonuna kadar büyüyor), sürücü çekirdek belleği alamıyor ve kart düşüyor. Oyunun int3'ü sonuçtur: slot 12 çiti "tüm birler" okununca oyun kendi GPU-kaybı yoluna girer (notlar `exe/answers/C-devlost.md`, kapı B). K7 (Tek Ev) bu duvarı hedefler; eski yola yama yapılmadı.

## Importlar
- Bilinmeyen import çağrısı: **0** (iki koşuda da).
- Sahte cevap (STUB_SAFE) çağrılan: 3. D3D12ConfigureVirtualMemoryX 1 kez, RegisterAppStateChangeNotification 2 kez, RegisterAppConstrainedChangeNotification 1 kez.
- Toplam import çağrısı: 13,37 M (0006), 14,12 M (0007).

## AMD komut emülasyonu (Intel'de #UD → VEH)
| komut | run_0006 toplam | /s | run_0007 toplam | /s |
|---|---:|---:|---:|---:|
| CLZERO | 834.736 | 24.218 | 1.734.896 | 38.940 |
| MONITORX | 67.881 | 1.969 | 359.875 | 8.077 |
| MWAITX | 67.619 | 1.962 | 359.224 | 8.063 |
| RDPRU | 0 | 0 | 0 | 0 |

Her biri bir istisna gidiş-dönüşü. Saniyede ~55.000 kez tetiklenmesi K1 sonrası bir maliyet kalemi; bunun yerine yerinde yamayı düşünmek gerekir (kanıtlanmadı, ölçülmedi).

## Eski yolun taban tüketimi
| | run_0006 (dış örnekleyici, 5 s) | run_0007 (gozlem, 1 s) |
|---|---|---|
| Süreç özel (commit) tepe | 14.946 MB | 15.127 MB |
| Sistem commit tepe / sınır | 58.537 / 58.538 MB | 55.515 / 56.479 MB |
| En az boş fiziksel RAM | 248 MB | 21 MB |
| VRAM tepe | 6.152 / 8.192 MB (nvidia-smi, tüm kart) | 5.487 / 7.249 MB (DXGI, bizim süreç / bütçe) |
| Çalışma kümesi (eski gozlem "ram_mb") | ~1.050 MB | ~975 MB |
| Çift kopya ölçümü | 0 B (henüz beslenmiyor) | 0 B (henüz beslenmiyor) |

Not: eski gozlem yalnız çalışma kümesini okuyordu (1 GB); gerçek yük olan 15 GB'lık özel bellek ona görünmüyordu. run_0007 bunu düzeltti.

## gozlem sayaç dökümü (run_0007 son kalp atışı)
`t=44.5s frames=933 calls=14063219 unknown_called=0 stub_called=3 threads=125 ram_mb=973 private_mb=15127 commit_mb=55515/56479 ram_free_mb=114 vram_mb=5487/7249 load_percent=adres-yok player_pos=adres-yok game_clock=adres-yok hang_trap_timer=adres-yok son`

Oyun değişkenlerinin adresi hâlâ bilinmiyor (watch_addrs.json `[DOĞRULANMADI]`).

## Tespitte değişen (run_0007'den itibaren)
- Her saniye: süreç özel bellek, sistem commit/sınır, boş RAM, VRAM; tepeleri raporda.
- Olaylar anında `OLAY` satırı + `run_XXXX/olaylar.log`: boş RAM < 512 MB, commit boşluğu < 1 GB, VRAM > bütçe, Windows'un bölüm/rezervasyon reddi, her D3D hata kimliğinin ilki, GPU kaybı, çökme.
- Çıkış nedeni artık ilk sebebi yazar ("GPU KAYBI 0x887a0007"), sonucu değil (int3).
- `kosu.sh` olayları koşu sırasında konsola basar.

## K1 kararı
K1'in "600 s yaşasın" şartı eski yolla bu makinede **KALDI**. Gözlem ve import şartları geçti. Duvar bellek; K7 işi.
