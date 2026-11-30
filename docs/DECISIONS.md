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
  - The title's own budgets are smaller on S: the streaming pool is 3,977 MiB against 6,236 MiB on X.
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
  - VRAM pressure must be handled by the title's loader budget and by recycling, not by refusals.
- **Evidence.** run_0077, run_0093. Commit 10ec4cb.

## D6 · 2026-11-30 · Series S boot budgets set by measurement
- **Decision.** Target budget 336 MiB, e2 1,536 MiB. These are the smallest round values above the measured trap
  boundaries (target 312 traps / 320 passes; e2 1,277 traps / 1,350 passes).
- **Why.** The earlier X-sized values (710 / 2,199) wasted about 1 GB of section commit.
- **Evidence.** STATUS 30.11; run_0094. Commit 10ec4cb.

## D7 · 2026-11-30 · Streaming pool: release on send (designed, not built)
- **Decision.** Close the streaming-pool double copy by:
  - per-page sections;
  - closing a page's section after the card has the page;
  - fetching on touch from the card copy.
- **Rejected.**
  - Discard / Offer / MEM_RESET: they do not return commit.
  - Decommit on section views: not allowed.
  - SEC_RESERVE + commit at map: measured, no peak gain, because the title maps every page at boot.
- **Evidence.** STATUS 30.11 10:10 (`VICTORY_TEK_EV` run); README §5.4.

## D8 · 2026-11-30 · PC guard is growth-aware
- **Decision.** The commit rule ignores low free commit while Windows is growing the pagefile (limit grew in the
  last 10 s).
- **Evidence.** The run at 101 s was cut during pagefile growth; run_0094 reached 240 s after the change.
  Commit 10ec4cb.
