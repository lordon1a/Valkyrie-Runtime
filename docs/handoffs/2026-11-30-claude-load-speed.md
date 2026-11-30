# 2026-11-30 · Claude (Opus) · load speed and the stall after it

## What was tried

1. **AMD instructions in place** (106461d). `sites/host.cpu.patches.txt` kinds `cpu-clzero-loop`,
   `cpu-monitorx` and `cpu-mwaitx` had no implementation in `host/src/bind.rs`, so every site was skipped
   ("replacement is not N hex bytes"). Implemented:
   - CLZERO loops (two shapes) → a 5-byte call to a stub that does the same loop with 8-byte zero stores, keeps
     every register the loop does not change, and ends with the original `cmp` (same flags);
   - MONITORX → 3-byte NOP; MWAITX → PAUSE + NOP.

   `cpu-insertq` stays on the #UD path on purpose (about 5k hits in 498 s).
2. **Texture conversion workers** (`VICTORY_STREAM_TASKS`, c7b3c10). More workers made it slower.
3. **Readable checks off VirtualQuery** (e817072, b42f3ef). `stream/src/card.rs::readable` now asks
   `mem::views_cover` first: ranges inside the write-only pool, or covered by mem's own views, are readable
   without asking Windows. Off with `VICTORY_READABLE_ASK=1`. The fast path is disabled while either
   protection-changing diagnostic is on (`VICTORY_MEM_RESIDUE`, `VICTORY_MEM_WATCH`).
4. Diagnostic runs: tile heap cap (run_0109), smaller pool (run_0110), converter on (see STATUS.md).

## Numbers (150 s runs unless noted)

| run | change | result |
|---|---|---|
| 0103 | follow, 600 s target | 498 s, stall; loader starts ~395 s; AMD #UD ~28 M |
| 0104 | AMD in place | AMD #UD 3; frames at 145 s 2768 → 3342 |
| 0105 | 9 task workers | slower (2720 frames), queue unchanged |
| 0106 | mem views only | 30% of checks fast; no gain |
| 0108 | + write-only pool | readable 0 s, lock held 95 → 40 s, waits 744 → 203 s, requests +60%, loader ~115 s; stall at 128 s |
| 0109 | tile heap cap 1536 | stall ~130 s at 5.6 GB VRAM (under budget) |
| 0110 | pool 2048 MB | stall 177 s; private 17.4 GB, local VRAM 7.9/7.25 GB, shared segment 4.5 GB |

## What failed and why

- Converting on more workers: the tasks are not CPU bound (2.7 ms each, workers mostly idle); the wire lock
  was the bottleneck.
- Neither the tile heap cap nor the smaller pool removes the stall. When the loader starts, card time per
  frame climbs to seconds on all queues at once (paging pattern). Both RAM (free 90-270 MB) and local VRAM are
  at their limits.

## What I would do next

1. Break the shared segment (4.5 GB of system RAM the card uses) down. `kosu.sh` runs with
   `VICTORY_MEM_POOL_IN_PC=1`, so the 1.5 GiB write-only pool, the graphics heap and 128 placeholder-area
   resources live in PC memory opened for the card.
2. Release on send, stage C, for ~2-3 GB of RAM.
3. Keep local VRAM under the budget (a real budget for stream's tile heaps with eviction, not a hard cap).
