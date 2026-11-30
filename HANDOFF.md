# HANDOFF — live state

> Rewrite this whole file at the end of every session (rules: `AGENTS.md` §2). Keep it under one screen.

**Updated:** 2026-11-30 18:40 · **by:** Claude (Opus) · **branch:** `main` · **last code commit:** `e817072`

## Goal right now

Get past the world load and capture the **first 3D world frame**. Then close K1 (600 s without a crash).

## State (proven)

- Machine: pagefile fixed 40 GB (commit limit ~57 GB), `TdrDelay=60` (docs/RUNNING.md). Both were needed:
  run_0095 hit commit exhaustion, run_0100 lost the device at 188 s.
- AMD instructions are patched in place (106461d): CLZERO loops call a stub, MONITORX/MWAITX are inline.
  run_0104: AMD exceptions ~57k/s → 3 total, +21% frames.
- Stream's readable checks no longer call VirtualQuery under the wire lock (e817072). It took 77 s of 95 s of
  lock hold in 150 s (the write-only pool's 1.5 GiB mapping: 14-19 ms a call). run_0108: lock hold 95 → 40 s,
  requests +60%, the loader starts at ~115 s instead of ~395 s.
- `VICTORY_LOADER_WORD=follow` (word follows the card budget) kept run_0102 alive 320 s; used in all runs since.

## State (not proven)

- The wall now: when the loader runs, VRAM fills (6.8-7.5 GB of 7.25 budget) and card time per frame goes to
  seconds (run_0108: 41.8 s at 113 s; run_0103: 2-6 s from 450 s), then the game stalls. Likely WDDM paging,
  because system RAM is full too (free RAM 90-270 MB).
- VRAM at the stall (run_0108): stream tile heaps 2.6 GB, game resources 2.3 GB, static asset card copies
  1.2 GB, rest ~1.3 GB.

## Next step (exactly)

1. Read the run with `VICTORY_TILE_HEAP_CAP_MB=1536` (STATUS.md 18:40). If the stall goes away, VRAM is the
   cause and a real budget is next. If streaming starves instead, the cap is not the answer.
2. Memory is short on both sides. The structural fix is still **release on send** (README §5.4, stage C):
   ~3 GB of RAM back from the streaming pool. Stage B (per-page sections) is in, behind `VICTORY_POOL_SPLIT=1`.
3. Texture conversion tasks pile up (9k-55k queued at exit) but are not CPU bound (run_0105).

## Verify

- `run_XXXX/report.md`: duration, first-cause event. `^load:` lines: when `steps` starts rising.
- `^sec N:` lines: `card ms median` above ~100 is the paging sign.
- Stills in `logs/yr-*-stills/`.

## Open risks

- `cb_mirror` stale copies may show up only in the 3D world (`GECICI_YAMALAR.md` §2).
- `mem::views_cover` trusts that no view's protection changes except the residue census. If the game ever
  protects a mapped title page itself, stream could read a protected page (`VICTORY_READABLE_ASK=1` turns the
  fast path off).

## History

Previous sessions: `docs/handoffs/`.
