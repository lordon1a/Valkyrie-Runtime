# K0 · Dosya bazında yeniden kullanım

- [KANIT] Kaynak anlık görüntü orch d0d9f15b7259057d1512f1ee425798244b7be6f5, C:/CLLL/.calisma/native-runtime/.git ve AGENTS.md:6–12. Checkout HEAD ext/yigit/chunked-open d77c17f6da7668e5f73406b302bdcb04d4254fae. Satırlar orch Git blob’larına aittir. Okuma git archive ile yapıldı.
- [KANIT] Kararlar Rota §K1–K10 ve Katman 2–9’a göre gelecek uygulama içindir. ALINACAK işlevi koruyarak aktarım, TEMİZLENİP ALINACAK bağlı eski yolun uyarlanması, SIFIRDAN YAZILACAK ise dosyanın kaynak kanıtı olarak kalması anlamına gelir.
- [KANIT] C:/CLLL/.calisma/native-runtime/Cargo.toml:1–21 @orch, C:/CLLL/.calisma/native-runtime/AGENTS.md:38 @orch. xlate bağımsız crate olarak ele alınır, mevcut lisans kayıtları dosya bazında korunur.

## Kırmızı bayraklar

| Risk | Kanıt ve bağlam | Karar |
|---|---|---|
| Ayna / GPU renk-depth ikizi | C:/CLLL/.calisma/native-runtime/crates/gfx/src/twin.rs:98 @orch. Depth kaynakla renk ikizini birlikte yaşatır ve bariyerlerde ileri/geri kopyalar. CopyResource/CopyTextureRegion satır 240–264. RAM+VRAM havuz aynasından ayrı bir çift kopya. | Yeni gfx’te ayrı karar ve muhasebe. |
| Ayna / descriptor | C:/CLLL/.calisma/native-runtime/crates/gfx/src/views.rs:117 @orch. CPU-only mirror descriptor heap ve shader-visible hedef. Yazı/kopya 306–316, SRV/UAV 471–496. | Bellek sınıfı aynasıyla karıştırmadan descriptor sözleşmesini yeniden tasarla. |
| Konuk descriptor shadow alanı | C:/CLLL/.calisma/native-runtime/crates/gfx/src/lib.rs:1680 @orch. Oyun free-list için ayrı CPU handle belleği kullanıyor. 1692 bunu shadow alanına kaydediyor, 4974 CPU handle olarak seçiyor. | Bu metadata alanını veri havuzu aynasından ayrı muhasebele. |
| Çift backing / sabit tampon | C:/CLLL/.calisma/native-runtime/crates/mem/src/ring.rs:182 @orch. Geçici oynanış chunk’ı aynı baytları GPU’ya açık ring’e CPU kopyasıyla gönderir. | Geçici aktarımı kalıcı ayna olarak sayma. K7 ölçümü ayrı. |
| Sayfa izleme | C:/CLLL/.calisma/native-runtime/crates/mem/src/watch.rs:71 @orch. VEH, VirtualProtect 105–107, 154. Erişim başına koruma dönüşü ve izleme. | Yeni runtime yolunu taşıma. |
| Sayfa izleme | C:/CLLL/.calisma/native-runtime/crates/mem/src/residue.rs:59 @orch. VEH ile yazma sayfasını kapatır ve ilk yazıda açar. VirtualProtect 64 ve 84. | Yeni runtime yolunu taşıma. |
| Sayfa izleme | C:/CLLL/.calisma/native-runtime/crates/mem/src/census.rs:185 @orch. VEH + VirtualProtect 192, Watch::Range 199. GetWriteWatch 147 yorumdaki karşılaştırma, orch çağrısı değil. | Yalnız geçmiş teşhis kanıtı. |
| VirtualProtect ayrımı | C:/CLLL/.calisma/native-runtime/crates/host/src/pe.rs:147 @orch. PE section header ve koruma ataması 147–156. Yazma takibi yapmıyor. | PE yükleyici için ALINACAK. |
| VirtualProtect ayrımı | C:/CLLL/.calisma/native-runtime/crates/host/src/bind.rs:335 @orch. Import/TLS bağlama sayfa izinleri. TLS index yazısı 386–388. | Yükleyici kapsamında yeniden doğrula. |
| VirtualProtect ayrımı | C:/CLLL/.calisma/native-runtime/crates/host/src/listen.rs:479 @orch. Debug listener kod koruması açar, ikinci yol 655. Sayfa dirty takibi ile farklı. | K1 telemetrisinde runtime kod yamasını zorunlu kılma. |
| Senkron fence — Present | C:/CLLL/.calisma/native-runtime/crates/gfx/src/present.rs:228 @orch. Back-buffer yeniden kullanımında çağıran CPU thread’i WaitForSingleObject ile 230’da bloklanır. 375–376 ikinci fence beklemesi. | Yeni gfx’te açık fence yaşam döngüsü. |
| Senkron fence — readback | C:/CLLL/.calisma/native-runtime/crates/stream/src/readback.rs:288 @orch. Copy sonucu için çağıran CPU thread’i 290–291’de 10 saniyeye kadar bekler. | Yeni stream yolunu yeniden yaz. |
| Senkron fence — worker | C:/CLLL/.calisma/native-runtime/crates/gfx/src/sched.rs:361 @orch. Fence olayı worker döngüsünde beklenir (365). Olay köprüsü 474–477 de ayrı thread kullanır. | CPU sıcak yolundan ayrı raporla, worker davranışını ölçmeden taşımak yok. |
| Senkron fence — worker | C:/CLLL/.calisma/native-runtime/crates/gfx/src/frames.rs:39 @orch. Fence bekleyen GPU frame zamanlayıcı worker, satır 40. | Worker yolunu sıcak Present beklemesinden ayrı değerlendir. |
| Senkron fence — completion worker | C:/CLLL/.calisma/native-runtime/crates/gfx/src/lib.rs:4944 @orch. Fence ilerlemesini event ile izleyen yolda 100 ms WaitForSingleObject 4945. | Yeni gfx’te görev sınırlarını yeniden kur. |
| CPU detiling — canlı | C:/CLLL/.calisma/native-runtime/crates/stream/src/card.rs:489 @orch. fill_levels CPU’da kaynak bloklarını UPLOAD footprint’ine detile eder. Canlı worker sınırı 376. | Rota Katman 7 GPU dönüşümü. |
| CPU detiling — canlı | C:/CLLL/.calisma/native-runtime/crates/stream/src/xg.rs:349 @orch. XG yolunda detile_level CPU kopyası. | API sözleşmesini koru, CPU yolunu canlı akışa taşıma. |
| CPU detiling — algoritma | C:/CLLL/.calisma/native-runtime/crates/stream/src/layout.rs:700 @orch. CPU detile_level. Ayrı CPU detile 254, ters/yeniden paketleme 979. | Çevrimdışı oracle olarak tut. |
| Shader dirty-mark — bayrak/UAV | C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/shader.rs:252 @orch. VICTORY_PAGE_MARKS/ROOT, root UAV 250, güven yok işareti ve test/check modu. Satır 263–299. | Çevirmen ayrıştırılırken bu enstrümantasyonu ve ABI/cache bağını ayır. |
| Shader dirty-mark — atomik enjeksiyon | C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/lower.rs:4970 @orch. mark_view_write 4858, mark_root_write 4902 ve mark_pages 4927. UAV bitine DXIL atomicBinOp.i32 OR ekler; store/atomic çağrı noktaları 14589, 14647, 14770. Ayrı read-mark enstrümantasyonu takip eden mark_view_read işlevinde. | Konuk shader’ın kendi atomik işlemleri korunur. Enjekte edilen gözlem kaldırılır. |
| Shader dirty-mark — metaveri/test | C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/mod.rs:141 @orch. Re-export edilen PAGE_MARKS sembolleri. Lower metadata 3982–3989 ve intersect_tests.rs:1746 test kapsamı. | Cache fingerprint/metadata ve testler birlikte uyarlanır. |

[KANIT] Yalnız test fence beklemeleri ayrıca: C:/CLLL/.calisma/native-runtime/crates/gfx/src/indirect.rs:304 @orch, C:/CLLL/.calisma/native-runtime/crates/gfx/src/tests.rs:658 @orch, C:/CLLL/.calisma/native-runtime/crates/mem/src/tests.rs:369 @orch, C:/CLLL/.calisma/native-runtime/crates/rt/tests/images.rs:54 @orch, C:/CLLL/.calisma/native-runtime/crates/rt/tests/warp.rs:95 @orch, C:/CLLL/.calisma/native-runtime/crates/shader/tests/reference.rs:412 @orch.

Referans karşılaştırması: C:/CLLL/.calisma/vw-runtime/crates/victory-gpu/src/shadow.rs:1,1769,1894 ve host.rs:2989,3328 gölge/snapshot/kopya yolunu gösteriyor. C:/CLLL/.calisma/vw-runtime/crates/victory-gpu/src/watch.rs:260,329,583 GetWriteWatch ve VirtualProtect çağrılarını, inplace.rs:511–512 senkron fence beklemesini gösteriyor. Bu ref karşılaştırma kanıtıdır.

## Gelecek aktarım için tam dosya listesi

[KANIT] Yollar C:/CLLL/.calisma/native-runtime altında ve orch ref’indedir. Bu liste K0 karar kaydıdır. Aynı dosyanın kendi modül bağımlılıkları topluca listelenmiştir. Yol/satır doğrulaması için dal değiştirmeden git show orch:<yol> kullanılabilir. host/src/lib.rs:30 ve host/src/meter.rs:190,311,350,360 mevcut görsel modüllere bağlı. Görsel dosyalar K4+ tutulduğunda K1’de bu çağrılar da ayrılmalıdır.

### K1 workspace girdileri

- C:/CLLL/.calisma/native-runtime/Cargo.lock
- C:/CLLL/.calisma/native-runtime/Cargo.toml

### K1 host

- C:/CLLL/.calisma/native-runtime/crates/host/Cargo.toml
- C:/CLLL/.calisma/native-runtime/crates/host/src/archlog.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/bind.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/contract.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/crash.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/frames.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/inflate.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/lib.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/listen.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/loadwatch.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/meter.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/paths.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/pe.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/timer.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/verdict.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/waits.rs

### K1 host doğrulama

- C:/CLLL/.calisma/native-runtime/crates/host/build.rs
- C:/CLLL/.calisma/native-runtime/crates/host/examples/testdll.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/bin/probe.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/bin/testee.rs
- C:/CLLL/.calisma/native-runtime/crates/host/tests/map.rs

### K4+ host görseller

- C:/CLLL/.calisma/native-runtime/crates/host/src/overlay.rs
- C:/CLLL/.calisma/native-runtime/crates/host/src/stills.rs

### Sonraki kapılar rt

- C:/CLLL/.calisma/native-runtime/crates/rt/Cargo.toml
- C:/CLLL/.calisma/native-runtime/crates/rt/src/builder.rs
- C:/CLLL/.calisma/native-runtime/crates/rt/src/image.hlsl
- C:/CLLL/.calisma/native-runtime/crates/rt/src/lib.rs
- C:/CLLL/.calisma/native-runtime/crates/rt/src/patch.hlsl
- C:/CLLL/.calisma/native-runtime/crates/rt/src/valid.rs
- C:/CLLL/.calisma/native-runtime/crates/rt/tests/go_on.rs
- C:/CLLL/.calisma/native-runtime/crates/rt/tests/images.rs
- C:/CLLL/.calisma/native-runtime/crates/rt/tests/probe.rs
- C:/CLLL/.calisma/native-runtime/crates/rt/tests/warp.rs

### Sonraki kapılar shader

- C:/CLLL/.calisma/native-runtime/crates/shader/Cargo.toml
- C:/CLLL/.calisma/native-runtime/crates/shader/build.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/bin/shader-tool.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/cache.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/census.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/compute.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/container.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/dxc.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/fssm.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/isa.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/isa_ops.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/layout.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lib.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/image.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/memory.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/prelude.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/rt.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/salu.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/stage.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/tree.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/valu.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/views.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/link.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/mask.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/census.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/corpus.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/emit.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/glift.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/group.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/mesh.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/mod.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/overrides.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/pack.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/psin.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/rectgs.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/group.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/group_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/mod.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/scene.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/tests.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/rootsig.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/show.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/sig.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/sin.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/store.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/check.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/corpus.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/mod.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/ops.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/region.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/regs.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/sim.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/tests.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/thread.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/tree.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/walks/emit.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/walks/lds.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/src/walks/mod.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/tests/compute_reference.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/tests/compute_warp.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/tests/dynamic.zlib
- C:/CLLL/.calisma/native-runtime/crates/shader/tests/kit_idioms.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/tests/kit_roundtrip.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/tests/mesh_cost.rs
- C:/CLLL/.calisma/native-runtime/crates/shader/tests/reference.rs

### Sonraki kapılar stream

- C:/CLLL/.calisma/native-runtime/crates/stream/Cargo.toml
- C:/CLLL/.calisma/native-runtime/crates/stream/src/bcpack.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/bink.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/dstorage.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/layout.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/ledger.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/lib.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/pool.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/runs.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/swizzle.rs
- C:/CLLL/.calisma/native-runtime/crates/stream/src/watchdog.rs

### K1 sys

- C:/CLLL/.calisma/native-runtime/crates/sys/Cargo.toml
- C:/CLLL/.calisma/native-runtime/crates/sys/src/asyncs.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/census.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/cpu.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/first_minute.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/lib.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/net.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/package.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/runtime.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/saves.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/store.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/tasks.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/user.rs

### K5 sys ses ve giriş

- C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/dsp.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/meter.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/mod.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/opus.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/gameinput.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/input.rs
- C:/CLLL/.calisma/native-runtime/crates/sys/src/speech.rs

### Sonraki kapılar xlate

- C:/CLLL/.calisma/native-runtime/crates/xlate/Cargo.toml
- C:/CLLL/.calisma/native-runtime/crates/xlate/build.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/bin/xlate.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/bvh.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/cache.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/cachepack.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/card.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/census.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/dxbc.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/dxil.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/afterhit.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/afterhit_lower.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/bitcode.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/bitcode/census.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/bitcode/opt.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/container.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/cube_lod_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/diff_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/group_lanes.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/group_lanes_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/host.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/intersect.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/intersect_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/leaks.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/lower.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/mesh_risk_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/mod.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/own_bits.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/packed_mask.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/permlane_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/probe_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/rayquery.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/rayquery_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/rect.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/sampler.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/shader.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/size_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/threading.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/validator.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/valu_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/waterfall_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/wave.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/wave64_tests.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/fields.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/mod.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/opcodes.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/sp3.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/io.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/ir.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/legacy_gs.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/lib.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/meshfit.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/native.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/nativert.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/resource.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/rtcommit.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/rtsites.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/rtverify.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/spill.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/structure.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/src/win32.rs
- C:/CLLL/.calisma/native-runtime/crates/xlate/tests/lane_f_sites.rs

## sga sınırı

[KANIT] Ledger X-605–X-610 ve C:/CLLL/.calisma/native-runtime-notes/exe/answers/sga-layer.md:14,46,68. 138 fonksiyonluk seam ile 447 dış inline render-state yazıcısı ayrı sözleşmelerdir. Bu kanıt K9 içindir ve K1 taşıma setine dahil edilmedi.

## Her dosya için karar

### Çalışma alanı

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/.gitignore:1 @orch | /target | ALINACAK | Repo üst düzey kılavuzu veya kural dosyası, runtime taşıma listesinde yer almaz. |
| C:/CLLL/.calisma/native-runtime/AGENTS.md:3 @orch | A private port: this Rust workspace runs a console game's own x86-64 executable on Windows by answering the | TEMİZLENİP ALINACAK | Repo üst düzey kılavuzu veya kural dosyası, runtime taşıma listesinde yer almaz. |
| C:/CLLL/.calisma/native-runtime/Cargo.lock:3 @orch | version = 4 | TEMİZLENİP ALINACAK | Yeni çalışma alanı için referans, bağımlılık/üyelik kapsamı uyarlanır. |
| C:/CLLL/.calisma/native-runtime/Cargo.toml:1 @orch | [workspace] | TEMİZLENİP ALINACAK | Yeni çalışma alanı için referans, bağımlılık/üyelik kapsamı uyarlanır. |
| C:/CLLL/.calisma/native-runtime/LANES.md:3 @orch | The plan is `C:\Claude\Victory 30FPS Playable\scratch\port\PLAN.md`. It is final. Read it in full, word for word, before anything else, | TEMİZLENİP ALINACAK | Repo üst düzey kılavuzu veya kural dosyası, runtime taşıma listesinde yer almaz. |

### app

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/app/Cargo.toml:1 @orch | [package] | SIFIRDAN YAZILACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/app/build.rs:1 @orch | fn main() { | SIFIRDAN YAZILACAK | Eski davranış için karşılaştırma kanıtı. Yeni yolun test sözleşmesi yeniden yazılır. |
| C:/CLLL/.calisma/native-runtime/crates/app/src/main.rs:1 @orch | The program. Nothing lives here: it hands every crate's import table to `host`. | SIFIRDAN YAZILACAK | Yeni loader/composition root, ORCH app bütün eski arka uçları yükler. |
| C:/CLLL/.calisma/native-runtime/crates/app/src/prebuild.rs:1 @orch | The pipeline prebuild: every pipeline description the runs recorded (`<run>.pipelines.tsv`, | SIFIRDAN YAZILACAK | Yeni loader/composition root, ORCH app bütün eski arka uçları yükler. |

### host

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/host/Cargo.toml:1 @orch | [package] | TEMİZLENİP ALINACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/host/build.rs:1 @orch | fn main() { | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/host/examples/testdll.rs:1 @orch | A DLL of ours standing in for the game's own DLLs in host's tests: the testee asks for it | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/archlog.rs:1 @orch | VICTORY_ARCHIVE_LOG=1: one log line per archive (`.rpf`) open, read, completion, seek, size | TEMİZLENİP ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/bin/probe.rs:1 @orch | The child process of host's tests: maps `VICTORY_EXE` with a test table and runs it. | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/bin/testee.rs:1 @orch | A small exe of ours that stands in for the game in host's tests: it is mapped by the | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/bind.rs:1 @orch | The binder and the start: every import of every image we map goes to one of four places, | TEMİZLENİP ALINACAK | PE bağlama, TLS, thread notification. Sabit profil ve ilk açılış side effect’lerini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/contract.rs:1 @orch | Contract checks at the calls (CONTRACTS.md): what the game passes and what we answer, | TEMİZLENİP ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/crash.rs:1 @orch | The crash reporter: anything that would end the process leaves a loud named line, the | TEMİZLENİP ALINACAK | VEH ve çökme çıktısı. Dosya yazımı ve handler kapsamını Rota’ya göre daralt. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/frames.rs:1 @orch | The call-to-screen meter: for every frame, keyed by the game's present number, six moments on | ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/inflate.rs:1 @orch | zlib (RFC 1950) and DEFLATE (RFC 1951) decoding, written from the two documents (lane E's | ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/lib.rs:1 @orch | host: maps the game's exe, binds its imports, applies the hash-checked patches and runs | TEMİZLENİP ALINACAK | Tek işlem kabuğu, kayıt, işaretler. Yeni telemetri sözleşmesine bağla. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/listen.rs:1 @orch | The listener (`VICTORY_LISTEN=1`): every method table and export of ours handed to the game | TEMİZLENİP ALINACAK | Import izleme ile executable code patch/PAGE_EXECUTE_READWRITE yolunu ayır. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/loadwatch.rs:1 @orch | The load watch (`VICTORY_LOAD_WATCH`, on unless `0`): what the game requires before it draws | TEMİZLENİP ALINACAK | Bellek gözlemcisi adayı. Rota alanlarını ve kaynaklı adres sözleşmesini bağla. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/meter.rs:1 @orch | The measuring instruments of PLAN 17.2: what the crates report, a line a second in the log, | TEMİZLENİP ALINACAK | Sayaçlar ve periyodik durum. Rota report.json ve report.md seri hale getirme sözleşmesi eksik. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/overlay.rs:1 @orch | An always-on-top panel (60 by 9 letter heights) with the meter's per-second line, for the owner watching a run. | TEMİZLENİP ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/paths.rs:1 @orch | Where things outside the tree live. Nothing game-derived is ever in this repository | TEMİZLENİP ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/pe.rs:1 @orch | The mapper: a PE32+ image placed in our own process the way Windows' loader places it. | ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/stills.rs:1 @orch | Stills for the picture check (PLAN 17.3): the game's window at fixed frame numbers, into | TEMİZLENİP ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/timer.rs:1 @orch | Timer resolution. The console's short sleeps and timed waits end in about a millisecond; | ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/verdict.rs:1 @orch | The verdict table (PLAN-NEXT section 3): every counter that means "we gave the game a wrong or | TEMİZLENİP ALINACAK | K1 loader, bağlayıcı ve telemetri adayı. |
| C:/CLLL/.calisma/native-runtime/crates/host/src/waits.rs:1 @orch | The wait watcher (think tank 2, a1): every wait the game makes through the Windows calls it | TEMİZLENİP ALINACAK | Konuk CPU beklemesini izler. GPU fence bekleyicisi yerine kullanılamaz. |
| C:/CLLL/.calisma/native-runtime/crates/host/tests/map.rs:1 @orch | The mapper and binder, end to end on a small exe of our own, and up to (not including) | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |

### sys

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/sys/Cargo.toml:1 @orch | [package] | TEMİZLENİP ALINACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/asyncs.rs:1 @orch | XAsync, written new from the GDK's public documentation: a call is an async block the | ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/dsp.rs:1 @orch | Sound: the effect calls the game makes (its chad.dll imports) answered as a round trip, | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/meter.rs:1 @orch | Proof that sound reaches the speakers, independent of our own counters: Windows' peak meter | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/mod.rs:1 @orch | Audio on the PC. The game's own mixer and its WASAPI Spatial Audio output (Windows' own, | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/audio/opus.rs:1 @orch | Sound: the game's Opus voices decoded by Windows' in-box Opus decoder (Media Foundation), | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/census.rs:1 @orch | The static census gate (TOP10 item 7, x1): every call the exe can make to a console DLL or a | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/cpu.rs:1 @orch | The processor, as the game is told it (PLAN section 6): the physical cores, each a single | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/first_minute.rs:1 @orch | The calls the old layer's run saw the game make in its first in-game minute that no native | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/gameinput.rs:1 @orch | Brought over from the old layer on the owner's word (2026-11-28: "you can even bring Victory's | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/input.rs:1 @orch | Recorded input for the scripted walk (PLAN 17.3). The game polls the PC's GameInput (v0, | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/lib.rs:1 @orch | sys: answers for the console-only system functions: system services, lifecycle, input, | TEMİZLENİP ALINACAK | Export satırları ve lifecycle cevapları. Sabit akış K1’de sınıflandırılmalı. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/net.rs:1 @orch | The rest of the small system answers the game calls, by forwarder shape (exe: read by lane B, | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/package.rs:1 @orch | XPackage, written new from the GDK's public documentation, in its PC form: the game folder | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/runtime.rs:1 @orch | xgameruntime.dll, the console's system services (PLAN section 9). The game loads it at | TEMİZLENİP ALINACAK | XGameRuntime arayüz tabloları. QueryApiImpl ve 19 çiftin sözleşme kaynağı. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/saves.rs:1 @orch | XGameSave, written new from the GDK's public documentation, in its PC form: a container is | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/speech.rs:1 @orch | XSpeechSynthesizer, written new from the GDK's public documentation, in its PC form: | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/store.rs:1 @orch | XStore, written new from the GDK's public documentation, in its PC form: an offline store. | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/tasks.rs:1 @orch | The GDK task queue (XTaskQueue), written new from its public documentation: a queue has a | ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |
| C:/CLLL/.calisma/native-runtime/crates/sys/src/user.rs:1 @orch | XUser, written new from the GDK's public documentation: one local user, signed in, not a | TEMİZLENİP ALINACAK | K1 GDK ABI başlangıç noktası, forwarding ve sabit cevapları yeniden doğrula. |

### mem

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/mem/Cargo.toml:1 @orch | [package] | SIFIRDAN YAZILACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/budget.rs:1 @orch | The loader's budget word kept live against the card's real budget (PLAN section 5, last bullet). | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/card.rs:1 @orch | The write-only pool's home (PLAN section 5, first bullet). | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/census.rs:1 @orch | Gathering-run censuses (diag builds only; nothing is concluded from such a run's timing): | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/contract.rs:1 @orch | First-use contract checks (scratch\port\CONTRACTS.md; the rows of scratch\port\contracts\b.md): | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/homes.rs:1 @orch | Where the card reads a game GPU address: the Direct3D 12 buffer and offset holding its bytes. | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/honest.rs:1 @orch | Plan 17.1's card-memory row: "0 MB silently moved to PC memory". A heap's type does not | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/ledger.rs:1 @orch | Card memory by owner: each crate names what it puts in the card's own memory (a heap, a | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/lib.rs:1 @orch | mem: the 12 console memory functions and the four kinds of memory (PLAN section 5). | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/pages.rs:1 @orch | Physical pages as pages of sections, mapped as section views into real Windows placeholders, | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/residency.rs:1 @orch | Card memory kept under Windows' budget, the PC way (TOP10 item 2, mem's half): | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/residue.rs:1 @orch | The residue census of gate 5, a diagnostic switch (`VICTORY_MEM_RESIDUE=1`): once a graphics | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/resources.rs:1 @orch | Resources the game makes over the write-only placeholder area (PLAN section 5, second | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/ring.rs:1 @orch | Off by default (`VICTORY_MEM_RING=1`) and to be deleted: with the graphics heap on the card | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/streaming.rs:1 @orch | The streaming pool's two windows, as lane E's `stream` sees them: map and unmap events per | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/tests.rs:1 @orch | The mechanics on this processor: placeholders, section views, aliasing, partial unmaps. | SIFIRDAN YAZILACAK | Eski davranış için karşılaştırma kanıtı. Yeni yolun test sözleşmesi yeniden yazılır. |
| C:/CLLL/.calisma/native-runtime/crates/mem/src/watch.rs:1 @orch | A measuring switch (`VICTORY_MEM_WATCH=1`): how much the processor reads and writes the | SIFIRDAN YAZILACAK | Rota §5 tek ev ve düz GPUVA tablosuna göre yeni uygulama, orch sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/mem/tests/boot.rs:1 @orch | The game's boot sequence of memory calls, replayed through `mem::exports()` as the game's | SIFIRDAN YAZILACAK | Eski davranış için karşılaştırma kanıtı. Yeni yolun test sözleşmesi yeniden yazılır. |
| C:/CLLL/.calisma/native-runtime/crates/mem/tests/gaps.rs:1 @orch | mem's gaps answered, not stopped (a run that is not strict): an allocation of a class mem | SIFIRDAN YAZILACAK | Eski davranış için karşılaştırma kanıtı. Yeni yolun test sözleşmesi yeniden yazılır. |

### gfx

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/gfx/Cargo.toml:1 @orch | [package] | SIFIRDAN YAZILACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/argcensus.rs:1 @orch | Diag (`VICTORY_INDIRECT_LOG=1`): the indirect-argument census. Never on in release builds; off, | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/card.rs:1 @orch | The card contract (diag and test builds; `VICTORY_CONTRACTS=0` off): at device creation, what | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/cbwatch.rs:2 @orch | time each named compute program (its container hash, or a prefix of it) dispatches, the dword | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/draw.rs:1 @orch | What converted vertex programs read per draw (agreed with lane D; X-418, X-419): the console | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/engine.rs:1 @orch | The xlate engine's programs (Decision 9): every game container translated offline into | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/engine/contract.rs:1 @orch | The contract check (diag and test builds; `VICTORY_CONTRACTS=0`, every crate's switch, or `VICTORY_CONTRACT=0` off): at an engine draw, | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/frames.rs:1 @orch | gfx's side of the call-to-screen meter (host::frames): when the card finished each frame | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/indirect.rs:1 @orch | Indirect draws and dispatches (plan section 6; lane B, lent to lane C). | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/later.rs:1 @orch | Pipelines made on workers: the game's pipeline calls are answered at once with their object | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/lib.rs:1 @orch | gfx: the graphics objects: device, lists, queues, fences, heaps, descriptors, pipelines, present. | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/memdir.rs:1 @orch | Title memory by address (lane H's contract, scratch\port\TITLE-MEMORY.md): engine programs | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/passes.rs:1 @orch | Diag: the card's time per pass (`VICTORY_PASS_TIMES=1`), and the list records the | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/pcrange.rs:1 @orch | Values from a fixed set (enums) that the game hands gfx and gfx passes on to Direct3D 12. | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/pipelib.rs:1 @orch | The pipeline library and the warm-up at load (lane C's design, `scratch\port\C-pipeline-library.md`; | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/pipelib/tests.rs:1 @orch | The pipeline library on the software renderer: one pipeline for a repeated stream, the key | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/present.rs:1 @orch | The present (PLAN section 6): a flip-model swap chain on the game's own window, made at the | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/programs.rs:1 @orch | Pipelines (device slot 86, X-160) and the converted programs they need (lane D's cache). | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/roots.rs:1 @orch | Root signatures (agreed with lane D). Every constant buffer is a raw buffer view (views.rs), so | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/sched.rs:1 @orch | The console's waits on memory and its bottom-of-pipe values as PC fences (lane W). | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/stamps.rs:1 @orch | Card time per submission, for lane A's meter (PLAN 17.2): each of the game's executes on a | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/states.rs:1 @orch | One state model for buffers (lane S): the state Direct3D 12's debug layer holds for each | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/tests.rs:1 @orch | The game's start, called the way the game calls it: through our tables by the console's slot | SIFIRDAN YAZILACAK | Eski davranış için karşılaştırma kanıtı. Yeni yolun test sözleşmesi yeniden yazılır. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/textures.rs:1 @orch | Textures in `gfx` (lane E's file, lent to lane C): the formats a texture may be viewed in, | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/trace.rs:1 @orch | The per-list call trace (diag and test builds; nothing in release): the last [`KEEP`] binding | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/twin.rs:1 @orch | The depth twin. The console lets shaders write some depth textures (the game makes them with | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/uses.rs:1 @orch | Draws, dispatches and mesh dispatches per pipeline (lane H), on the game's list calls, direct | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/viewcache.rs:1 @orch | Views made once, as a PC renderer makes them: each distinct (kind, resource, description) is | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |
| C:/CLLL/.calisma/native-runtime/crates/gfx/src/views.rs:1 @orch | The game's view table and the game-slot to host-slot remap (PLAN section 6). | SIFIRDAN YAZILACAK | Rota Katman 8 için yeni uygulama, slot ve descriptor sözleşmesi kanıt olarak okunur. |

### stream

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/stream/Cargo.toml:1 @orch | [package] | TEMİZLENİP ALINACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/bcpack.rs:1 @orch | BCPack: the console's lossless packing of BC1 and BC3-BC7 block streams, decoded on the | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/bink.rs:1 @orch | Bink's decode points (Bink2Scarlett.dll, the game's own DLL): the frame buffers the game | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/card.rs:1 @orch | The card side of the pool: a range's bytes copied once into a card buffer, which then is | SIFIRDAN YAZILACAK | Canlı CPU detiling ve staging yolu yeniden yazılacak. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/dstorage.rs:1 @orch | DirectStorage's objects as the game calls them: the factory, files, status arrays and | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/layout.rs:1 @orch | The console texture layout and its conversion to the PC's (row-major) layout. | TEMİZLENİP ALINACAK | Çevrimdışı doğrulama için detile referansı, canlı yol için GPU tasarımı. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/ledger.rs:1 @orch | The texture ledger (the owner's "did every texture get its bytes?"): one row per texture | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/lib.rs:1 @orch | stream: DirectStorage's objects, the streaming pool's two windows, arrival to the card, texture layout. | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/pool.rs:1 @orch | The streaming pool's bookkeeping (plan section 5): which page backs each 64 KiB tile of | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/readback.rs:1 @orch | Read-backs: a texture the card writes (a target, depth or unordered flag) that the processor | SIFIRDAN YAZILACAK | Bloklayan fence ve CPU dönüşüm yolu yeniden yazılacak. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/runs.rs:1 @orch | Runs of units (card tiles, upload bytes) taken from chunks that are made as they are needed: | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/swizzle.rs:1 @orch | The console's XOR swizzle modes (addrlib's _X and _T GFX10 modes: 17 64KB_S_T, 18 64KB_D_T, | TEMİZLENİP ALINACAK | Çevrimdışı doku yerleşimi formülleri ve doğrulama girdisi. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/watchdog.rs:1 @orch | At the game's load-stalled watchdog trap (lane X, X-695, X-697): each streaming entry id the | TEMİZLENİP ALINACAK | K2 API ve dosya okuma sözleşmesini taşı, senkron dönüşüm/aktarımı yeniden yaz. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/wire.rs:1 @orch | The pool live: `mem`'s map events and `gfx`'s uses of GPU-window addresses drive one | SIFIRDAN YAZILACAK | Orch mem harita bildirimini yeni K2→K7 aktarım sözleşmesinden ayır. |
| C:/CLLL/.calisma/native-runtime/crates/stream/src/xg.rs:1 @orch | The console's texture-layout library (xg_xs.dll), answered from the same GFX10 rules | SIFIRDAN YAZILACAK | Canlı CPU dönüşüm yolunu yeniden yaz, vtable sözleşmesini kanıt olarak koru. |

### shader

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/shader/Cargo.toml:1 @orch | [package] | TEMİZLENİP ALINACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/shader/build.rs:3 @orch | fn main() { | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/bin/shader-tool.rs:1 @orch | shader-tool: offline steps of the converter. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/cache.rs:1 @orch | Converted programs for the runtime: given the container the game hands to pipeline | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/census.rs:1 @orch | Gate 0 census of the program containers: every instruction form used, programs by stage, | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/compute.rs:1 @orch | Lane H: the compute stage's pieces of the lifter (a child module of `lift`, so it works on | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/container.rs:1 @orch | The game's shader containers: DXBC files (SFI0, ISG1, OSG1, PSV0, HASH, DXIL, PRIV) kept | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/dxc.rs:1 @orch | Microsoft's DXC, loaded in-process from a chosen folder (dxcompiler.dll and dxil.dll, so | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/fssm.rs:1 @orch | The console compiler's per-program record, the FSSM blob in the container's DXIL part | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/isa.rs:1 @orch | Decoder for the console GPU family's machine code (RDNA 2), from AMD's published reference | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/isa_ops.rs:1 @orch | Opcode names of the console GPU family's instruction set, from AMD's published | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/layout.rs:1 @orch | A program's layout blob: what its user registers point at. Data-fitted over the corpus | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lib.rs:1 @orch | shader: the converter from console GPU machine code to HLSL and DXC, and its disk cache. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift.rs:1 @orch | The lifter: console machine code to HLSL for pixel, vertex and compute programs (straight | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/image.rs:1 @orch | Image operations: MIMG loads, stores and samples, their addresses and samplers. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/memory.rs:1 @orch | Buffer loads, stores and descriptor sources: scalar memory, MUBUF, MTBUF, the views they read. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/prelude.rs:1 @orch | The HLSL helper prelude every converted program starts with. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/rt.rs:1 @orch | Lane F: a walk region as one hardware ray query (to run behind `VICTORY_RAY_QUERY=1` once | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/salu.rs:1 @orch | The SALU table: scalar ALU instructions. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/stage.rs:1 @orch | Each stage's entry registers (pixel, vertex, compute prologues), interpolation and exports. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/tree.rs:1 @orch | Tree mode: the structurer's tree as HLSL control flow, execution masks, votes, refusal caches. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/valu.rs:1 @orch | The VALU table: vector ALU instructions, compares, DPP and SDWA, lane reads. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/lift/views.rs:1 @orch | Lane G: descriptor forms the programs build in scalar registers (audit group G13), on the | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/link.rs:1 @orch | The PC's own check of a converted vertex/pixel pair: create the graphics pipeline on WARP | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/mask.rs:1 @orch | Does a 64-lane program survive being run as two 32-lane waves, each answering its own masks | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/census.rs:1 @orch | What each NGG program does with primitives, found by tracing back (reaching writes over the | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/corpus.rs:1 @orch | Corpus runs for the NGG stage (ignored tests; they need the extracted programs). | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/emit.rs:1 @orch | The NGG stage's skeleton as a Direct3D 12 mesh shader (lane B). The lifter (lane D) walks the | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/glift.rs:1 @orch | Lane G: corpus lift of the mesh stage (ignored test; needs the extracted programs). Refusals | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/group.rs:1 @orch | Group-level pieces of the NGG stage (lane G): what one 128-thread group of the console's | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/mesh.rs:1 @orch | Lane G: the mesh stage's pieces of the lifter (a child module of `lift`, on the lifter's own | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/ngg/mod.rs:1 @orch | The console's combined vertex-and-primitive stage ("NGG", slot 2 of a graphics record): one | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/overrides.rs:1 @orch | The owner's shader changes for PC: a program in the override folder replaces the converted | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/pack.rs:1 @orch | Reading the game's RPF9 packs offline: the table of contents, which the game encrypts, | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/psin.rs:1 @orch | Pixel program inputs. On RDNA 2 a pixel program receives its per-pixel inputs in the first | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/rectgs.rs:1 @orch | The console's rectangle lists (topology 17) on the PC: a generated geometry program takes | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/group.rs:1 @orch | The reference executor's thread group (lane E): several waves of one group run on the | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/group_tests.rs:1 @orch | The group runner against the guide's meanings, on hand-made programs. Every encoding is | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/mod.rs:1 @orch | The reference executor (lane F): a console program run on the processor, lane by lane, as | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/scene.rs:1 @orch | The processor ray answer for walk regions (lane F). A walk region is never executed as | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/reference/tests.rs:4 @orch | fn op(e: Enc, n: &str) -> u32 { | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/rootsig.rs:1 @orch | The game's compact root signatures (each container's PRIV chunk), decoded into the fields | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/show.rs:2 @orch | read and change. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/sig.rs:1 @orch | Input and output signatures of a game container, from its ISG1/OSG1 chunks (names, | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/sin.rs:1 @orch | Scalar registers a program reads before writing them: its scalar inputs (user data set by | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/store.rs:1 @orch | The program store inside shaders.rpf (its one chunked entry, inflated): pipeline records, | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/check.rs:1 @orch | The comparison: each lane run on its own through the per-thread form must record what it | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/corpus.rs:1 @orch | Runs over the real extracted programs (`programs_dir()`), skipped when the cache is absent. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/mod.rs:1 @orch | The control-flow structurer (lane A, for lane D's lifter and lane F's walks): a decoded | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/ops.rs:1 @orch | What the structurer needs to know of an instruction: which scalar registers it reads and | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/region.rs:1 @orch | A region of a structured program for lane F's walks: a run of sibling nodes covering | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/regs.rs:1 @orch | Every register an instruction reads and writes, for liveness (lane F's regions, the | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/sim.rs:1 @orch | The oracle: run a program on synthetic lanes and record, per lane, the vector instructions | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/tests.rs:1 @orch | Small programs assembled by hand from the RDNA 2 microcode formats (no game code). | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/thread.rs:1 @orch | One thread's view of the program. The console runs a wave on one scalar path with exec | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/structure/tree.rs:1 @orch | The per-thread graph as a tree of blocks, loops and ifs (Ramsey, "Beyond Relooper", 2022: | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/walks/emit.rs:1 @orch | The emitter: one walk region as HLSL text that runs a hardware `RayQuery` in its place. | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/walks/lds.rs:1 @orch | The walk programs' LDS stack operations (lane F). Before the decoder fix (lane D 7613089, | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/src/walks/mod.rs:1 @orch | Ray walks recognised in the console programs and emitted as hardware ray queries (lane F). | TEMİZLENİP ALINACAK | Çevrimdışı shader doğrulaması ve işleme. Yeni cache kimliği ve arka uçla bağları gözden geçir. |
| C:/CLLL/.calisma/native-runtime/crates/shader/tests/compute_reference.rs:1 @orch | The compute check (lane E): the game's compute programs through the reference executor's | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/shader/tests/compute_warp.rs:1 @orch | Lane H: lifted compute programs dispatched on WARP (the software renderer) with known answers. | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/shader/tests/dynamic.zlib:1 @orch | ikili test fikstürü | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/shader/tests/kit_idioms.rs:1 @orch | Lane H: compute idioms from known source. Each `*.hlsl` in the work folder (outside the tree: | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/shader/tests/kit_roundtrip.rs:1 @orch | Lane A: the kit round-trip proof. For a shader we write (known source), the platform's own | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/shader/tests/mesh_cost.rs:2 @orch | folder, its DXIL disassembled and every instruction put in one class of construct, against the | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/shader/tests/reference.rs:1 @orch | Plan 7's check: each lifted program against the reference executor. The console program | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |

### xlate

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/xlate/Cargo.toml:1 @orch | [package] | TEMİZLENİP ALINACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/build.rs:1 @orch | Fingerprint of the translator's own source, for the shader cache key | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/bin/xlate.rs:2 @orch | conversion engine (PLAN Decision 9). Every distinct container the game can hand to pipeline | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/bvh.rs:1 @orch | The console GPU's ray-tracing node test, `image_bvh_intersect_ray` and | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/cache.rs:1 @orch | The engine cache's files for one container: what `xlate build` writes for it into | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/cachepack.rs:1 @orch | The engine cache's programs as one file, `<cache>\shader\shader.pack`, in place of a file per | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/card.rs:1 @orch | The host's graphics card, by opt-in and for one process at a time. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/census.rs:3 @orch | global memory read, in the form proposed for the bind file: | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/dxbc.rs:1 @orch | The DXBC container: a header, then a table of FourCC-tagged parts. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/dxil.rs:1 @orch | The DXIL program inside a container's `DXIL` (or `STAT`) part. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/afterhit.rs:2 @orch | walkers' reads of the hit's instance record and triangle node, made after a walk, answered | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/afterhit_lower.rs:2 @orch | after a walk, answered from the lane's ray query. Translator lane. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/bitcode.rs:1 @orch | A DXIL module and its LLVM 3.7 bitcode, written with unabbreviated | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/bitcode/census.rs:1 @orch | Counts of a module's instructions by kind (a diagnostic): what a | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/bitcode/opt.rs:1 @orch | Clean-up of a finished module before it is written: the lowering emits | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/container.rs:1 @orch | The PC container around emitted DXIL: feature flags (`SFI0`), the | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/cube_lod_tests.rs:1 @orch | Cube samples with gradients select their level by the footprint (after | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/diff_tests.rs:1 @orch | Differential tests: HLSL compiled by the console's shader compiler and | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/group_lanes.rs:1 @orch | Lane H (wave width, Decision 9): the host's wave operations emulated over the console's wave | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/group_lanes_tests.rs:1 @orch | Lane H: the group form ([`super::group_lanes`]) proved on WARP, whose waves are 4 lanes: the | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/host.rs:1 @orch | Host D3D12 checks for emitted shaders: pipeline creation and, for | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/intersect.rs:1 @orch | The console's ray-tracing node test, `image_bvh_intersect_ray` and | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/intersect_tests.rs:1 @orch | The ray-tracing node test end to end: a synthetic compute program that | TEMİZLENİP ALINACAK | Dirty-mark testi K0/K1 listesinden ve yeni arka uca taşınan test setinden ayrılır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/leaks.rs:2 @orch | lowered, one tab-separated line of where its memory accesses take their addresses from, so | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/lower.rs:1 @orch | IR to DXIL, one machine instruction at a time (decision 0003). | TEMİZLENİP ALINACAK | Dirty-mark atomik enjeksiyonu çıkarıldıktan sonra çekirdek ISA lowering adaydır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/mesh_risk_tests.rs:10 @orch | Each draws one triangle whose corners come from what the program computed; the triangle is | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/mod.rs:1 @orch | DXIL emission (decision 0003, step 3): a console vertex, pixel, compute | TEMİZLENİP ALINACAK | PAGE_MARKS re-export ve cache işaretlerini temizle. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/own_bits.rs:1 @orch | Wave ORs that only steer a loop over each lane's own bits. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/packed_mask.rs:1 @orch | A scalar bitwise instruction can pack a number drawn from a join of masks | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/permlane_tests.rs:1 @orch | Synthetic row permutations on hosts supporting waves of at least 32 lanes. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/probe_tests.rs:1 @orch | Not a test of the translator: what the host's compiler makes of DXIL. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/rayquery.rs:1 @orch | Ported from our own night base (batch-night 35337113 and later, its final state). | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/rayquery_tests.rs:1 @orch | Native ray tracing on the card (`rayquery.rs`): a host TLAS over a few triangles built | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/rect.rs:1 @orch | The geometry shader that completes the console's rectangle lists (list | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/sampler.rs:1 @orch | Immediate samplers: the console's four sampler words (the GPU's public | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/shader.rs:1 @orch | A DXIL vertex, pixel, compute or mesh shader under construction: the module, | TEMİZLENİP ALINACAK | PAGE_MARKS/root/read-marks konfigurasyonu ve cache etkisi temizlenecek. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/size_tests.rs:1 @orch | End-to-end tests of what a program tells about a view by how it uses it: | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/threading.rs:1 @orch | Jump threading for uniform diamonds. One arm can set a flag that fixes | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/validator.rs:1 @orch | The DXIL validator in `dxil.dll` (`IDxcValidator`), for tests and the | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/valu_tests.rs:1 @orch | End-to-end tests of synthetic GFX10 VALU shaders lowered to DXIL, validated | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/waterfall_tests.rs:1 @orch | End-to-end tests of waterfall loops over per-lane descriptors: the | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/wave.rs:1 @orch | Whole-wave sections (decision 0003): code between `s_or_saveexec -1` | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/emit/wave64_tests.rs:1 @orch | A console wave64 compute program on a host of 32-lane waves: a wave reduction inside a | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/fields.rs:1 @orch | Operand fields of GFX10 instructions, by encoding. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/mod.rs:1 @orch | GFX10 machine code: instruction boundaries, encodings and opcodes. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/opcodes.rs:28 @orch | pub(super) const SOP2: &[(u16, &str)] = &[ | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/gfx10/sp3.rs:1 @orch | Instruction text in AMD's SP3 assembly syntax. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/io.rs:1 @orch | I/O raising (decision 0003): what a program's input registers, its | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/ir.rs:1 @orch | One-to-one SSA form of a native program (decision 0003, step 1). | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/legacy_gs.rs:3 @orch | the on-chip ESGS and GSVS layouts in LDS) and X-665 (global-table dword 46, +0xb8: the GSVS | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/lib.rs:1 @orch | xlate: the conversion engine (PLAN Decision 9). Brought over from the old layer's | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/meshfit.rs:2 @orch | attributes into one parameter (`fp16_pack2`); the title's own signature names each half as a | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/native.rs:1 @orch | Native GFX10 programs that the console compiler stores in a `DXIL` part. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/nativert.rs:1 @orch | Ported from our own night base (batch-night 35337113 and later, its final state). | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/resource.rs:1 @orch | Resource tracking (decision 0003): where each descriptor a program uses | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/rtcommit.rs:1 @orch | Option 2, stage 1 (`scratch\port\L4-shaders.md` E3; translator lane): which traversals may | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/rtsites.rs:1 @orch | Ported from our own night base (batch-night 35337113 and later, its final state). | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/rtverify.rs:1 @orch | Ported from our own night base (batch-night 35337113 and later, its final state). | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/spill.rs:1 @orch | The spilled user-data table of a compute program. | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/structure.rs:1 @orch | Control-flow structurisation (decision 0003): the program as one lane | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/src/win32.rs:1 @orch | xlate: the six kernel32 functions the old crate took from windows-sys, declared with the | TEMİZLENİP ALINACAK | Çevrimdışı ISA→DXIL, dirty-mark enstrümantasyonunu ve cache/metadata etkisini ayır. |
| C:/CLLL/.calisma/native-runtime/crates/xlate/tests/lane_f_sites.rs:1 @orch | Lane F: XLATE_SITES=<container path>: the site finder's sites of its program, each with the | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |

### rt

| Kaynak ve satır | İçerik işareti | Karar | Neden |
|---|---|---|---|
| C:/CLLL/.calisma/native-runtime/crates/rt/Cargo.toml:1 @orch | [package] | TEMİZLENİP ALINACAK | Crate manifesti. Seçilen bağımlılık ve özelliklerin kaynak kaydı. |
| C:/CLLL/.calisma/native-runtime/crates/rt/src/builder.rs:1 @orch | The core: the game's build requests done as Direct3D 12 builds on the real device and list. | TEMİZLENİP ALINACAK | Sonraki kapılar için RT sözleşmesi ve doğrulama araçları, mevcut gfx/mem bağına göre uyarla. |
| C:/CLLL/.calisma/native-runtime/crates/rt/src/image.hlsl:1 @orch | // Native ray tracing's images (VICTORY_NATIVE_RT=1): the console-form structures the host writes | TEMİZLENİP ALINACAK | Sonraki kapılar için RT sözleşmesi ve doğrulama araçları, mevcut gfx/mem bağına göre uyarla. |
| C:/CLLL/.calisma/native-runtime/crates/rt/src/lib.rs:1 @orch | rt: the ray-tracing builder's 7 functions answered with hardware ray tracing. | TEMİZLENİP ALINACAK | Sonraki kapılar için RT sözleşmesi ve doğrulama araçları, mevcut gfx/mem bağına göre uyarla. |
| C:/CLLL/.calisma/native-runtime/crates/rt/src/patch.hlsl:1 @orch | // Top-level build inputs: the game's instance descriptions name each bottom-level structure by | TEMİZLENİP ALINACAK | Sonraki kapılar için RT sözleşmesi ve doğrulama araçları, mevcut gfx/mem bağına göre uyarla. |
| C:/CLLL/.calisma/native-runtime/crates/rt/src/valid.rs:1 @orch | Direct3D 12's rules for what reaches the card (R11): the console's formats in a geometry | TEMİZLENİP ALINACAK | Sonraki kapılar için RT sözleşmesi ve doğrulama araçları, mevcut gfx/mem bağına göre uyarla. |
| C:/CLLL/.calisma/native-runtime/crates/rt/tests/go_on.rs:1 @orch | Nothing of ours ends a run: with no builder (one never made, or a device that refused it), | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/rt/tests/images.rs:1 @orch | Native ray tracing's images (`VICTORY_NATIVE_RT=1`) proven on the software renderer: builds | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/rt/tests/probe.rs:4 @orch | fn warp_ray_tracing_tier() { | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |
| C:/CLLL/.calisma/native-runtime/crates/rt/tests/warp.rs:1 @orch | The 7 answers proven on the software renderer (WARP) against a processor reference: builds, | TEMİZLENİP ALINACAK | Mevcut davranış/fixture kanıtı. Yeni crate ve kapı koşuluna göre test olarak kullan. |

