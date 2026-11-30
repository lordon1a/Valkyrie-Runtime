# Claude · K0 devir notu

**Import sınıflandırması tamamlandı.** Rota v2.0 §K0 (satır 341–350) için kalan kanıt yeni report.json/report.md, sayaç ve memory watcher iskeletinin derlenmesidir. Mevcut sayaç ve watcher, C:/CLLL/.calisma/native-runtime/crates/host/src/meter.rs:200,307 ve loadwatch.rs:410 @orch içinde yeniden kullanım girdileridir. K0 kapısı bu derleme kanıtına kadar açık.

| Alan | Doğrulanan sonuç |
|---|---|
| CSV toplam veri satırı | 587 |
| PE import DLL sayısı | 68 ayrı statik PE tanımlayıcısı. X-708’deki VCRUNTIME ailesi gruplamasıyla 67 grup. |
| BİLİNMEYEN import | 0. Önceki 155 satırın 121’i WindowsSDK/CRT ve 34’ü UNDOC_XBOX olarak sınıflandırıldı. Yeni GDK eşleşmesi 0. Toplam 477 WindowsSDK/CRT, 76 GDK ve 34 UNDOC_XBOX. |
| Bağlama yolları | native-runtime 576 yazıldı / 11 sahte / 0 eksik. vw-runtime 583 yazıldı / 4 sahte / 0 eksik. “Yazıldı” kaynakta bağlanan uygulama, Windows veya oyun DLL export’u demek. Davranış testi yapılmadı. “Sahte” yalnız sabit veya eksik console davranışı kaynakta görülen satırlar için kullanıldı. |
| GDK / araç zinciri | C:/CLLL/gdk_headers/Microsoft GDK/261000, 374 başlık. 01_gdk_index.md içinde kalıcı yollar. Seçim Rust 2021 + Cargo / x86_64-pc-windows-msvc, yerel rustc/Cargo 1.100.0. C:/CLLL/.calisma/native-runtime/Cargo.toml:1–21 @orch. |

[KANIT] C:/CLLL/.calisma/native-runtime-notes/exe/LEDGER.md:5. PE dosyası C:/Users/lordo/Downloads/GTA6.Xbox.v1.0.2.1/game_scarlett_master.exe. Yayımlanmış BOUNDARY.md:3’te anılan pe/imports.tsv ve BOUNDARY TSV dosyaları verilen iki klasörde bulunmadı. Tam PE (DLL, ad/ordinal) sırası pefile ile dumpbin /imports arasında birebir eşleşti. BOUNDARY.md:15–69 ve X-101 konsol altkümesini, C:/CLLL/.calisma/nr-run/logs/yigit22-bcpack-window.log:14 ise önceki 587 bağlamayı doğruluyor. PE IAT dışındaki dinamik XGameRuntime adları X-92 ve arayüzler X-194–X-207 ve C:/CLLL/.calisma/native-runtime-notes/exe/SYSTEM-SLOTS.md:1 kapsamındadır. QueryApiImpl, InitializeApiImpl, InitializeApiImplEx, InitializeApiImplEx2, XErrorReport ve UninitializeApiImpl için C:/CLLL/.calisma/native-runtime/crates/sys/src/lib.rs:29–35 @orch.

**68/67 farkı.** Ham IMAGE_IMPORT_DESCRIPTOR tablosu RVA 0x6791ab4, boyutu 0x564. 68 dolu 20 baytlık kayıt ve sonlandırıcı var. Bound ve delay import veri dizinleri sıfır. VCRUNTIME140_1.dll 58. kayıt (DLL adının RVA’sı 0x6798cb7) ve tek sembolü __CxxFrameHandler4 (IAT VA 0x146794398). X-182 hem VCRUNTIME140 (23) hem VCRUNTIME140_1 (1) adını veriyor. X-708 onları vcruntime 24 olarak tek ailede sayıyor. Aynı gruplama 587 importu koruyarak 68 DLL adını 67 gruba indiriyor. X-4/X-100’ün özgün pe/imports.tsv ve sayaç kodu yerelde bulunmadı. Ledger yalnız 13 tam DLL adını içeriyor, dolayısıyla tarihsel sayımdan çıkarılmış tek bir DLL [DOĞRULANMADI].

**İlk uygulama sırası, K0 kapandıktan sonra.** Önce K1 loader/telemetry iskeleti ve baseline, sonra TLS/unwind/çekirdek importlar → boot D3D12ConfigureVirtualMemoryX → iki placeholder pencere → XGameRuntime başlangıcı → 600 s tick ve 0 çağrılan UNKNOWN. X-6, X-74, X-77, X-190, X-191, X-330. Erken VM çağrısının mevcut gfx gövdesi cihaz oluşturuyor, devralınacak bir K1 VM uygulaması değil (gfx/src/lib.rs:606 @orch). K1 ABI kaynağı d3d12_xs.h:13133–13175. xmem.h:100–145 ve 03_memory_classes.md bağımsız kanıtı verir. Eski K1 logunu yeni koşu olarak sayma.

**K1 aktarım listesi.** Kaynak C:/CLLL/.calisma/native-runtime, orch d0d9f15b7259057d1512f1ee425798244b7be6f5. Checkout ayrı dalda. Tam yollar ve tüm sonraki kapı dosyaları [04_reuse_audit.md](04_reuse_audit.md) içinde. Aşağıdaki tabanları köke ekle.

- workspace · Cargo.lock, Cargo.toml
- crates/host/ · Cargo.toml, src/archlog.rs, src/bind.rs, src/contract.rs, src/crash.rs, src/frames.rs, src/inflate.rs, src/lib.rs, src/listen.rs, src/loadwatch.rs, src/meter.rs, src/paths.rs, src/pe.rs, src/timer.rs, src/verdict.rs, src/waits.rs, build.rs, examples/testdll.rs, src/bin/probe.rs, src/bin/testee.rs, tests/map.rs
- crates/sys/ · Cargo.toml, src/asyncs.rs, src/census.rs, src/cpu.rs, src/first_minute.rs, src/lib.rs, src/net.rs, src/package.rs, src/runtime.rs, src/saves.rs, src/store.rs, src/tasks.rs, src/user.rs
- host görsel, sys ses/giriş modülleri için mevcut çağrı ve modül kayıtlarını K1 taşımasında ayır. Kanıt 04_reuse_audit.md ve C:/CLLL/.calisma/native-runtime/crates/host/src/meter.rs:190,311,350,360 @orch.


**UNDOC_XBOX kapsamı.** XboxBvhBuilder 7, Bink2Scarlett 23 ve AMD FidelityFX Xbox loader 4. Her satırın vendor export’u ve runtime bağlama yolu kanıtlıdır. Tam konsol prototipi doğrulanamayan yerler CSV notunda işaretlendi. Set64BitMortonCodes orch içinde yalnız sayaç artırır (C:/CLLL/.calisma/native-runtime/crates/rt/src/lib.rs:222 @orch) ve bu nedenle sahte olarak etiketlendi.
