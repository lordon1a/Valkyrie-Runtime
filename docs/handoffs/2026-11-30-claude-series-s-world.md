# 2026-11-30 · Claude (Opus) · Series S picture, budgets, world load

## Asked
Make the Series S profile show a picture. Write the two-plane compose. Find why the S budgets overflow. Get into
the world without the PC guard cutting the run. Never hide temporary patches.

## Done
- Constant-buffer mirror ring for 0x80-aligned CBVs; the S black screen is gone → 1c9288c
- Two-plane compose (`crates/gfx/src/compose.rs`, `present.rs`) → e18a6fa
- Temporary patches register `GECICI_YAMALAR.md` → 1a3161a
- S budgets narrowed by measurement (target 336, e2 1,536) → 10ec4cb
- Tile-heap cap turned off by default → 10ec4cb
- PC guard ignores pagefile growth → 10ec4cb
- Display-option site (logger) and allocation-info log → 10ec4cb
- Repository docs: README, AGENTS, HANDOFF, docs/ (this commit)

## Measured
- run_0079: compose correct over 1,700 presents (menu, loading screen).
- Target budget: traps at 297, 305 and 312 MiB; passes from 320 MiB.
- e2: traps at 1,277 MiB; passes from 1,350 MiB.
- run_0093 (tile cap 2,816):
  - 12,054 refusals;
  - private memory reached 15 GB;
  - GPU lost with a page fault at address 0.
- run_0094 (240 s):
  - no crash;
  - peak private 13.8 GB, VRAM 4.75 GB, minimum free RAM 209 MB;
  - still loading at frame 3600.

## Failed / ruled out
- `VICTORY_OUTPUT` as the cause of the 4K target set: the display option is already 1920x1080.
- `VICTORY_WINDOW_BUFFER=0`: stalls the game (837 frames in 200 s).
- Blind tile-heap caps (1,024 and 2,816 MiB): they starve streaming.
- Shrinking the pool to 2,048 through an environment variable: the peak did not drop.

## Not proven
- Why S asks for a full 4K target set.
- Why private memory is already 11.2 GB at 27 s.
- Whether e2 at 1,536 holds in the world.

## Next
See `HANDOFF.md`: a 600 s world run with late stills. Then release on send (README §5.4).
