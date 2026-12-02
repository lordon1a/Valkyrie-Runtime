# HANDOFF — live state

> Rewrite this whole file at the end of every session (rules: `AGENTS.md` §2). Keep it under one screen.

**Updated:** 2026-12-02 08:00 · **by:** Antigravity · **branch:** `main` · **last code commit:** `c1ee851` (plus uncommitted `VICTORY_TILE_CHUNK_MB=8` / `VICTORY_DROP_MIP0=1` / `SWP_SHOWWINDOW` + doc sync)

## Goal right now

Clear the **8 GB VRAM wall (7,249 MB D3D budget)** and capture the **first visible 3D world frame**. Then close K1 (600 s without a crash).

## State (proven)

- **RAM wall solved (Tek Ev Stage B + C + `VICTORY_IO_MATERIALIZE`, commit `c1ee851`):**
  - `VICTORY_POOL_SPLIT=1` + `VICTORY_RELEASE_ON_SEND=1` releases `~37,584` pages (`~2.35 GiB`) to a sparse `DELETE_ON_CLOSE` file and returns RAM + Windows commit.
  - `VICTORY_IO_MATERIALIZE` eliminated the Bink2 `ReadFile` `ERROR_NOACCESS (998)` / Task 63 deadlock (`run_0156`: 0 retries, 0 error 998s, 5,436 IO pages kept).
  - `VICTORY_MEM_CHUNKED_OPEN=1` (`VICTORY_MEM_CHUNK_MB=4`) keeps unused spans of the 1,536 MiB e2 pool and 1,614 MiB coherent pools out of GPU shared memory.
- **3D rendering has started inside world load (`run_0156`, sec 166):** `200` draws, `470` mesh dispatches, `3,905` dispatches, `5,667` indirect executes; 3D engine near 100%.
- **8 GB VRAM wall measured (`run_0156` / `run_0157`):**
  - `run_0156`: VRAM hit `7,763 / 7,249 MB` at `193.5 s / frame 2076` (`stream: tile heaps` 3,840 MiB), then WDDM paging → 53.5 s card frames → 30 s watchdog crash (`game+0x23cf683`) at 210 s.
  - `run_0157` (`VICTORY_TILE_CHUNK_MB=8`): shifted VRAM budget overrun to **`215.0 s / frame 2173`** (+21.5 s, +97 frames), min free RAM 156 MB, but tile heaps still reached `4,296 MiB / 537 heaps` — proving live streamed texture volume (~2.22 GB tiles), not 64 MiB chunk fragmentation, is the wall.

## State (built, not yet run-verified)

- `VICTORY_DROP_MIP0=1` (default `1`) implemented in `crates/stream/src/card.rs` + `crates/gfx/src/viewcache.rs` (`cargo test --offline --profile diag -p stream`: 70 passed; built `target/diag/yeni-runtime.exe` at `2026-12-01 12:53:09`). Drops Mip0 on `>=512 px, >=4 mips` reserved streamed 2D textures and clamps SRV LOD floor to `1.0` (expected ~1.5–1.65 GB VRAM savings).
- `crates/host/src/overlay.rs`: added `SWP_SHOWWINDOW` (`0x4054`) so the game window opens visible on the right half of the screen.
- `README.md`, `docs/diagrams/architecture.svg/.png`, `docs/DECISIONS.md`, and `docs/RUNNING.md` audited and synced against live code (fixed stale 185 MiB graphics heap `"VRAM (DEFAULT)"` label, e2/placeholder/coherent placement, 33 vs 47 CPU patches, frame pacing, release-on-send mechanism).

## Next step (exactly)

1. Run single-variable 240 s verification of `VICTORY_DROP_MIP0=1` (same flags as `run_0157` + `VICTORY_DROP_MIP0=1`):
   ```bash
   bash araclar/kosu.sh 240 "buyuk dokularda Mip0 kirpma + SRV LOD floor (VICTORY_DROP_MIP0=1)" \
     RT_TAKILMA_BITIR=0 VICTORY_LOADER_WORD=follow VICTORY_MEM_CHUNKED_OPEN=1 VICTORY_MEM_CHUNK_MB=4 \
     VICTORY_POOL_SPLIT=1 VICTORY_RELEASE_ON_SEND=1 VICTORY_TILE_CHUNK_MB=8 VICTORY_DROP_MIP0=1
   ```
2. Compare against `run_0157`: peak VRAM vs `7,249 MB` budget, `stream: tile heaps` MiB, `MIP0_TEXTURES` / `MIP0_SKIPPED` / `MIP0_BYTES_SAVED`, `gfx` SRV clamps, `card ms median`, and visually inspect stills (`logs/yr-*-stills/`) if 3D frames present.
3. If VRAM still exceeds `7,249 MB`, lower Mip0 threshold (e.g. `>=256 px`) or add LRU tile eviction.

## Open risks

- **`VICTORY_MEM_POOL_IN_PC=1` ("slow form" PCIe compromise, `GECICI_YAMALAR.md` §5):** currently keeps `e2`, graphics heap, and placeholder CPU buffers (~1.78 GiB opened in `run_0157`) in PC RAM read by the GPU over PCIe rather than local VRAM. Temporary bridge for 8 GB VRAM headroom + `gate5e` 18 s watchdog; must be profiled (`mem: bytes the card reads from PC memory`) and replaced with selective hot-slice VRAM `GPU_UPLOAD` placement (or `IN_PC=0` on 12+ GB) once 3D world renders.
- `VICTORY_IO_MATERIALIZE` permanently marks `~6,249` pages (`~390 MB`) today instead of unpinning after overlapped I/O (`GECICI_YAMALAR.md`).
- `cb_mirror` stale copies may show up only in the 3D world (`GECICI_YAMALAR.md` §2).
- `mem::views_cover` trusts no view protection changes except residue census (`VICTORY_READABLE_ASK=1` disables fast path).

## History

Previous sessions: `docs/handoffs/`.
