# HANDOFF — live state

> Rewrite this whole file at the end of every session (rules: `AGENTS.md` §2). Keep it under one screen.

**Updated:** 2026-11-30 · **by:** Claude (Opus) · **branch:** `main` · **last code commit:** `868244d`

## Goal right now

Get past the world load and capture the **first 3D world frame** through compose. Then close K1 (600 s without a
crash). In parallel, design work on **release on send** for the streaming pool (README §5.4).

## State (proven)

- run_0094 (Series S, 240 s):
  - no crash, no GPU loss, no PC-guard stop;
  - the world load had not finished at 240 s (frame 3600 = loading art).
- Peak process private 13.8 GB, VRAM 4.75 GB, minimum free RAM 209 MB.
- Unowned system commit at 100 s: 9.4 GB (baseline 5.1).
- Streaming pool opens at 3,016 MiB. The loader word is 3,977 → 3,016 with `VICTORY_LOW_RAM=1`.
- Series S budgets: target 336 MiB, e2 1,536 MiB. Both boot without traps.
- `SEC_RESERVE` + commit on first map (`VICTORY_TEK_EV`) was measured: the title maps all 99,776 pages at once,
  so the peak is unchanged. Do not retry it as a memory fix.

## State (not proven)

- Private memory is 11.2 GB already at 27 s in run_0094, higher than earlier runs. Cause unknown. A candidate is
  the pipeline warm-up (758 pipelines rebuilt) growing driver memory.
- e2 at 1,536 MiB may not hold deeper in the world.

## Next step (exactly)

Build **release on send** for the streaming pool (README §5.4, DECISIONS D7).

Evidence that it pays (run_0097, `VICTORY_MEM_RESIDUE=2`):
- 87% of pool pages sent to the card are never touched by the CPU again.
- 11.7% are read and 1.6% are written. Those are CPU metadata mixed into pool pages ('PSIN' headers, object
  fields, vtable stores).
- Our own code read 0 sent pages in that window.

Plan:
1. `mem/src/pages.rs`: per-page sections for the pool (flags 0x380), created lazily.
2. On `graphics_page_sent`: unmap the CPU views, leave a no-access placeholder, close the section.
3. Fault handler: on touch, create a section, read the page back from the card copy, map it, and mark it
   "CPU page" (never released again).
4. Switch `VICTORY_POOL_DROP` (default off until proven), with counters for released, faulted back and
   readback MB.

Also: run_0095 showed that 240 s in run_0094 was luck. The guard cut at 155 s on real commit exhaustion
(35.5 / 35.8 GB).

## Verify

- `run_XXXX/report.md`: duration, first-cause event.
- Still images in `logs/yr-*-stills/`: a non-loading-art frame is the milestone.
- Counter `gfx: presents composed from two planes` keeps rising.

## Open risks

- `cb_mirror` stale copies may show up only in the 3D world (`GECICI_YAMALAR.md` §2).
- The streaming-pool RAM copy (~3 GB) is the main commit cost until release on send exists.

## History

Previous sessions: `docs/handoffs/`.
