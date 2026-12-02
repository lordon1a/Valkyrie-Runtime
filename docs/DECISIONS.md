# Architecture decisions

Newest at the bottom. Each entry: date, decision, why, evidence. Superseded decisions stay, marked.

## D1 · 2026-11-30 · Base on Native-Runtime, not on a VIctory fork
- **Decision.** Start from D33T0X/Native-Runtime (`orch` d0d9f15) as the "old path". Replace layers one at a time,
  each behind a switch.
- **Why.** Its memory model (one home per byte, home table, no write watching) is the only one that can fit
  16 GB RAM / 8 GB VRAM.
  - The VIctory family keeps shadow copies with write watching and copy-back.
  - Their README asks for about 33 GB of commit and 10 GB of VRAM in the world.
  - One fork measured about 39 ms a frame of copies (RTX 3080, 1440p).
- **Evidence.** Upstream notes `COMPARISON-ALFRED-2026-11-28.md`, `PLAN.md`; VIctory README.

## D2 · 2026-11-30 · Series S profile for this machine
- **Decision.** Run as Series S (`VICTORY_SERIES_S=1`).
- **Why.**
  - The title's own budgets are smaller on S: the streaming pool is 3,977 MiB (lowered to 3,016 MiB under
    `VICTORY_LOW_RAM=1`) against 6,236 MiB on X.
  - The game plane is 1080p.
  - Both fit an 8 GB card better.
- **Evidence.** STATUS 30.11 10:45; run_0033 onward.

## D3 · 2026-11-30 · Constant buffers: mirror ring as a bridge
- **Decision.** On S, 0x80-aligned constant buffers are copied into a 256-aligned upload ring when the view is
  made (`cb_mirror`).
- **Why.** Null CBVs gave a black screen. The mirror is the smallest change that proves the cause.
- **Status.** Bridge, `GECICI_YAMALAR.md` §2. Commit 1c9288c.

## D4 · 2026-11-30 · Two-plane compose in the presenter
- **Decision.** Compose plane 0 (1080p game) scaled under plane 1 (4K UI) with premultiplied alpha in one pass
  before the flip.
- **Evidence.** run_0079: menu and loading screen correct over 1,700 presents. Commit e18a6fa.

## D5 · 2026-11-30 · No blind tile-heap caps
- **Decision.** `VICTORY_TILE_HEAP_CAP_MB` defaults to off.
- **Why.**
  - A cap at 2,816 MiB gave 12,054 refusals.
  - Textures fell back to whole allocations, process memory rose to 15 GB, and the GPU was lost (run_0093).
  - VRAM pressure must be handled by the title's loader budget, recycling, and mip-level trimming, not by refusals.
- **Evidence.** run_0077, run_0093. Commit 10ec4cb.

## D6 · 2026-11-30 · Series S boot budgets set by measurement
- **Decision.** Target budget 336 MiB, e2 1,536 MiB. These are the smallest round values above the measured trap
  boundaries (target 312 traps / 320 passes; e2 1,277 traps / 1,350 passes).
- **Why.** The earlier X-sized values (710 / 2,199) wasted about 1 GB of section commit.
- **Evidence.** STATUS 30.11; run_0094. Commit 10ec4cb.

## D7 · 2026-11-30 (implemented 2026-12-01) · Streaming pool: release on send
- **Decision.** Close the streaming-pool double copy by:
  - per-page 64 KiB sections created lazily (`VICTORY_POOL_SPLIT=1`, Stage B);
  - 5 s after a page is sent to the card (`VICTORY_RELEASE_ON_SEND=1`, Stage C), spill its raw 64 KiB bytes to
    a sparse `DELETE_ON_CLOSE` file, unmap every view to a placeholder, and close the section handle to return
    both RAM and commit to Windows;
  - on a rare CPU touch, restore the raw bytes from the sparse file via a VEH fault handler.
- **Note on design revision.** Early notes envisioned restoring from GPU VRAM readback. In implementation,
  `stream::card` converts streamed textures from console `4KB_S` swizzle into PC layout on upload, so raw
  console bytes do not exist in VRAM textures; the sparse backing file is both exact and avoids GPU stalls.
- **Rejected.**
  - Discard / Offer / MEM_RESET: they do not return commit.
  - Decommit on section views: not allowed.
  - SEC_RESERVE + commit at map: measured, no peak gain, because the title maps every page at boot.
- **Evidence.** `yr-1201-0323` (peak private 16.6 → 13.7 GB), `run_0156` (37,584 pages / ~2.35 GiB released).
  Commits `87db4a3`, `75edc3a`, `c1ee851`.

## D8 · 2026-11-30 · PC guard is growth-aware
- **Decision.** The commit rule ignores low free commit while Windows is growing the pagefile (limit grew in the
  last 10 s).
- **Evidence.** The run at 101 s was cut during pagefile growth; run_0094 reached 240 s after the change.
  Commit 10ec4cb.

## D9 · 2026-12-01 (flagged as temporary bridge 2026-12-02) · 8 GB VRAM bridge keeps pools in PC RAM (chunked L0 open)
- **Decision.** Default `kosu.sh` runs with `VICTORY_MEM_POOL_IN_PC=1` and `VICTORY_MEM_CHUNKED_OPEN=1`
  (`VICTORY_MEM_CHUNK_MB=4` in recent runs).
- **Status.** **Temporary architectural compromise / bridge (`GECICI_YAMALAR.md` §5 — NOT final native-PC-like placement).**
- **Why (short-term necessity).**
  - Keeping the 185 MiB graphics heap, 1,536 MiB e2 write-only pool, and placeholder CPU buffers in cached PC
    RAM (opened lazily via `OpenExistingHeapFromAddress`, `"slow form"`) leaves ~1.5+ GB of VRAM free while we
    are still over the 7,249 MB VRAM budget, avoids the 15–30 s fenced-heap driver wait that trips the title's
    18 s boot watchdog (`gate5e`), and keeps CPU reads (e.g. graphics heap bookkeeping nodes and `hot3` flags)
    at full RAM speed.
  - GPU-written render targets / depth / UAV textures placed over e2 or the placeholder area still go to VRAM
    (`DEFAULT` card heaps).
  - Smaller 4 MiB chunked opens reduced GPU shared-memory pinning from 3.6 → 2.9 GB and cut disk paging.
- **Compromise & risk.** A true native PC game keeps hot GPU-read buffers in local VRAM (~384 GB/s), not in
  system RAM read across PCIe (~15–24 GB/s). In `run_0157`, ~1.78 GiB of PC RAM is opened for GPU reads
  (`1,058 MiB` e2 + `521 MiB` graphics/placeholder + `204 MiB` coherent). In open-world rendering, heavy GPU
  reads across PCIe can bottleneck FPS.
- **Permanent exit path.** Fix the `gate5e` boot fence/watchdog stall, measure actual per-frame PCIe traffic
  (`mem: bytes the card reads from PC memory`) once 3D world frames render, and move hot GPU-read spans to
  VRAM `GPU_UPLOAD` (selective hot slices on 8 GB cards; full `IN_PC=0` on 12–16+ GB cards).
- **Evidence.** `crates/mem/src/card.rs`, `crates/mem/src/homes/chunks.rs`, `yr-1201-0352`, `run_0156`, `run_0157`.
  Commit `75edc3a`.

## D10 · 2026-12-01 · Kernel I/O materialization over released pool pages
- **Decision.** `host`'s `ReadFile` and `WriteFile` hooks call `mem::io_prepare` before entering Windows
  (`VICTORY_IO_MATERIALIZE`, on by default when release on send is active), restoring any released page and
  marking it non-releasable.
- **Why.** Kernel `ReadFile` into an unmapped placeholder does not invoke the user-mode VEH handler; Windows
  returns `ERROR_NOACCESS (998)`. The title's Bink2 reader (`game+0x314200`) retries error 998 every 1 ms
  forever while holding lock `game+0x78f5e00`, starving Queue 1 workers and deadlocking Task 63.
- **Status.** Working, with permanent mark (~390 MB in `run_0156`) tracked as a temporary bridge in
  `GECICI_YAMALAR.md` until replaced with overlapped-I/O completion unpinning.
- **Evidence.** `run_0156` (`yr-1201-1209`: 0 error 998s, 0 `0x3142b2` loops, 5,436 pages kept). Commit `c1ee851`.

## D11 · 2026-12-01 · Configurable tile-heap chunks (8 MiB) & Mip0 drop for 8 GB VRAM
- **Decision.** Reduce default tile-heap chunk size from 64 MiB to 8 MiB (`VICTORY_TILE_CHUNK_MB=8`) and add
  `VICTORY_DROP_MIP0=1` (drop Mip0 on `>=512 px, >=4 mips` reserved 2D textures and clamp SRV LOD floor to 1.0).
- **Why.** In `run_0156`, live VRAM hit 7.76 / 7.25 GB (`stream: tile heaps` 3.84 GB). Reducing chunk size to
  8 MiB (`run_0157`) delayed budget exceedance from 193.5 s to 215.0 s (+21.5 s, +97 frames) but tile heaps
  still reached 4.30 GB, proving live streamed texture volume (~2.22 GB of tiles) is the wall. Dropping Mip0
  targets ~75% of large tiled texture bytes (~1.5–1.65 GB expected VRAM savings).
- **Status.** `VICTORY_TILE_CHUNK_MB=8` measured (`run_0157`); `VICTORY_DROP_MIP0=1` implemented and
  unit-tested (`70 passed` in `stream`), awaiting run verification.
