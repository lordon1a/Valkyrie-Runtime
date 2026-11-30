# K1 röntgeni (30.11) — YARIM: tam döküm koşusu bekliyor

Teşhis koşusu run_0008 (32 s planlıydı) **7. saniyede** düştü: Windows 6.236 MiB'lık akış havuzu bölümünü reddetti (0x800705AA). Sebep: koşu sırasında sistem commit'i zaten dolu, AION2 açık (8,2 GB özel bellek). Bu yüzden 15 GB'lık tepe anı ölçülemedi ve AMD RIP sayacı hiç tetiklenmedi (0 RIP). Aşağıda ölçülebilenler var.

## 1. Bellek

### 1a. Sistem commit'i: kimin?
| ölçüm | değer | kaynak |
|---|---|---|
| Oyunsuz sistem commit'i (AION2 kapalıyken, run_0006 öncesi) | 35.634 / 50.288 MB | k1-600.sampler.csv t=0 |
| Oyunsuz sistem commit'i (şimdi, AION2 açık) | 40.683-43.232 MB | GetPerformanceInfo |
| Tüm süreçlerin özel toplamı (şimdi) | 21.548-23.887 MB, 338 süreç | Get-Process |
| run_0007 tepesi | 55.515 / 56.479 MB | gozlem |
| run_0007 süreç özel tepesi | 15.127 MB | gozlem |
| run_0007 çalışma kümesi (RAM'de duran) | ~975 MB | gozlem |

Sonuç (kanıtlı): 55,5 GB commit'in **~35 GB'ı oyun açılmadan önce doluydu**: diğer süreçler ~21 GB, kalanı çekirdek, sürücü ve disk belleği bölümleri. Bizim payımız ~20 GB: 15,1 GB özel + ~7 GB SEC_COMMIT bölümü (özel bellekte görünmez, commit'e yazılır). "15,1 GB RAM" aslında RAM değil, commit: süreçte RAM'de duran yalnız ~1 GB, gerisi disk belleğinde.

### 1b. Eski yolun ayırmaları (run_0007 logu, büyükten küçüğe)
| sınıf | boyut | biçim | commit'e yazılır mı | çağıran (exe) |
|---|---:|---|---|---|
| işlemci penceresi (kind 4) | 24.576 MiB | placeholder rezerve | hayır | 0x141e1d00f |
| akış GPU penceresi (kind 1) | 24.576 MiB | placeholder rezerve | hayır | 0x141e1d03e |
| **akış havuzu fiziksel sayfaları** | **6.236 MiB** | **SEC_COMMIT bölümü (tümü baştan)** | **evet, hepsi** | 0x141e6c232 |
| akış havuzu görünümü | 6.236 MiB | placeholder + görünüm | (bölümün) | 0x141e6c278 |
| write-only placeholder alanı | 3.537 MiB | placeholder rezerve | hayır | 0x145eb1fc2 |
| **write-only havuz** | **2.199 MiB** | **düz commit (PC belleği, karta açılır)** | **evet** | 0x141e1d4db |
| **coherent havuzlar** | **1.172 + 596 + 563 MiB** | **düz commit** | **evet** | 0x141e1d186 / 28d / 36e |
| fiziksel sayfalar (flags 0x280) | 710 MiB | SEC_COMMIT bölümü | evet | 0x145eb27ac |
| grafik yığını + fiziksel sayfaları | 185 MiB | placeholder + bölüm | evet | 0x141e8649f / 6e9 |
| grafik read-write | 30 + 32 MiB | düz commit | evet | 0x14193e225 |
| işlemci commit | 20 + 13 MiB | düz commit | evet | 0x145ba6c35 / 0x141d6e654 |

İki 24 GiB pencere **commit etmiyor** (dış röntgen: PRIVATE RESERVE 55,1 GB, commit 0). Baştan commit edenler: akış havuzu bölümü (6,2 GB), write-only (2,2 GB), coherent (2,3 GB), 0,7 GB bölüm. Toplam ~11,4 GB, ilk saniyelerde.

### 1c. Dış röntgen (run_0008, t=6 s, süreç özel 6.523 MB)
| tür / koruma | commit | grup |
|---|---:|---:|
| PRIVATE RW (havuzlar + yığınlar) | 5.351 MB | 42 |
| PRIVATE RW+WRITECOMBINE (32 MB bloklar) | 669 MB | 21 |
| MAPPED RW (bölüm görünümleri) | 371 MB | 7 |
| IMAGE (exe + DLL, nvgpucomp64 106 MB, nvwgf2umx 86 MB) | 273 MB | 29 |
| PRIVATE exe görüntüsü (0x140000000) | 176 MB | 1 |

**Ölçülemeyen:** 6,5 GB'tan 15,1 GB'a çıkan ~8,6 GB'ın kaynağı. Adaylar (kanıtlanmadı): karta bağlanan PC belleği (yavaş biçim, 20.206 bağlama), D3D12 sistem belleği yığınları, akış havuzuna yazılan veri. Tam döküm koşusu bunu ayıracak.

### 1d. Sahte cevap verilen 3 import
| import | çağrı |
|---|---:|
| api-ms-win-core-psm-appnotify-l1-1-0.dll!RegisterAppStateChangeNotification | 2 |
| d3d12_xs.dll!D3D12ConfigureVirtualMemoryX | 1 |
| api-ms-win-core-psm-appnotify-l1-1-1.dll!RegisterAppConstrainedChangeNotification | 1 |

## 2. AMD istisnaları

### 2a. Statik: gerçek komut yerleri (dumpbin, exe .text)
Bayt kalıbı 16 yer buldu; 14'ü gerçek komut, 2'si (CLZERO 0x144c81c97, RDPRU 0x144761a33) başka komutun ortasındaki bayt (yanlış pozitif). **En fazla 14 benzersiz RIP.**

| RIP | komut | fonksiyon / iş |
|---|---|---|
| 0x144e8aa70, aa90, aab0, aad0, aaf0 | CLZERO | sıfırlama fonksiyonu, hizalı hızlı yol: 5 döngü, toplam ~0x1B80+0xCC0+0xEC0+0x380+… bayt; çağrı başına ~250 satır |
| 0x144e8ab2d, ab53, ab72, ab91, abb4 | CLZERO | aynı fonksiyonun sınır kontrollü yolu (aynı 5 bölge) |
| 0x144fb0bd7 / 0x144fb0d21 | MONITORX | oyunun çit bekleme döngüsü (FUN_144fb0ad0, notlar C-devlost kapı B) |
| 0x144fb0c00 / 0x144fb0d52 | MWAITX | aynı döngü; uyanınca çit değeri okunur |

Örnek (sıcak yol):
```
144E8AA70: clzero
144E8AA73: add  rax,40h
144E8AA77: cmp  rax,r10
144E8AA7A: jb   144E8AA70        ; 64 baytlık satır başına bir #UD
...
144FB0BD7: monitorx rax,rcx,rdx
144FB0BDA: mov  rdx,[rdi]        ; çit değeri
144FB0BDD: cmp  rdx,-1           ; tüm birler = GPU kaybı → oyun tuzağı
...
144FB0C00: mwaitx rax,rcx,rbx
```
Tam döküm: `nr-run/rontgen-k1/amd_disasm.txt`.

Çıkarım: CLZERO 38.940/s ≈ saniyede ~155 sıfırlama çağrısı × ~250 satır. Her satır bir istisna. MONITORX/MWAITX çifti ise çit beklerken her turda iki istisna.

### 2b. Sıcaklık (RIP başına sayı)
**Ölçülemedi:** run_0008 bu koda varmadan düştü. Sayaç hazır (`host/crash.rs` amd_rip tablosu, çıkışta `amd-rip` satırları).

## Tam döküm için gereken
Bir koşu ~35-45 s yaşamalı. Bunun için sistem commit'inde başlangıçta ~20 GB boş yer gerekli (run_0006 öncesi 14,7 GB boşla 34 s yaşadı). Komut: `araclar/kosu.sh 32 "K1 röntgen"` + `python -I araclar/rontgen.py <klasör> 3 120`.
