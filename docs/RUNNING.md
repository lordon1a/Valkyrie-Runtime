# Build, run, switches

## Requirements (not in this repository)

- Windows 11, Rust stable (MSVC toolchain), a D3D12 GPU (NVIDIA RTX 3070 Ti Laptop 8 GB is the reference).
- The title's files on local disk. The executable path is given by `VICTORY_GAME` inside `araclar/kosu.sh`.
- A translated shader cache under `C:\CLLL\.calisma\nr-run\native-cache-x\`, produced by `victory-prebuild.exe`.
- The run folder `C:\CLLL\.calisma\nr-run\`: `logs/`, `input/`, `storage/`, `cache/`, `run_XXXX/`.
- Machine settings the reference PC uses (set by the owner, 2026-11-30):
  - pagefile fixed at 40,960 MB (commit limit ~57 GB). With the default, run_0095 hit real commit
    exhaustion at 155 s (35.5 / 35.8 GB).
  - `TdrDelay=60` and `TdrDdiDelay=60` under `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers`.
    run_0100 lost the device (0x887A0006) at 188 s with the default 2 s.

## Build

```
cargo build --offline --profile diag -p app
```

- Output: `target\diag\yeni-runtime.exe` (and `victory-prebuild.exe`).
- The `diag` profile is release + debug info + debug assertions. Runs always use it.
- After a build, check the exe timestamp before a run. A stale exe makes the run meaningless.

## Run

```
bash araclar/kosu.sh <seconds> "<the one variable this run changes>" [ENV=value ...]
```

What the script does:

- Sets `VICTORY_SITES` to `sites/` and the active 8 GB Series S profile: `VICTORY_SERIES_S=1`,
  `VICTORY_D3D_DEBUG=0`, `VICTORY_LOW_RAM=1`, `VICTORY_MEM_POOL_IN_PC=1`, `VICTORY_RT_OFF=1`.
- Presses Enter through the key file every 2.5 s throughout the run after the first present (`OTO_ENTER=0` turns
  this off; `OTO_ENTER_SANIYE` limits duration).
- Runs an outside watchdog: no heartbeat for 25 s, or time + 40 s, means a forced stop.
- Prints `OLAY` (first-cause) lines live.
- Runs `araclar/olcer.py` (Windows RAM/paging/GPU counters per second → `logs/yr-*.olcer.tsv`) and
  `araclar/defter.py` (per-owner memory ledger → `logs/yr-*.defter.txt`).
- Writes `logs/yr-MMDD-HHMM.log`, `.stdout`, and `run_XXXX/` (report.json, report.md, heartbeat.log,
  olaylar.log).

Example full-stack 8 GB world-load run:

```
bash araclar/kosu.sh 240 "describe one variable" \
  RT_TAKILMA_BITIR=0 VICTORY_LOADER_WORD=follow \
  VICTORY_MEM_CHUNKED_OPEN=1 VICTORY_MEM_CHUNK_MB=4 \
  VICTORY_POOL_SPLIT=1 VICTORY_RELEASE_ON_SEND=1 \
  VICTORY_TILE_CHUNK_MB=8 VICTORY_DROP_MIP0=1
```

## Tools

| Tool | Use |
|---|---|
| `araclar/olcer.py` / `ozet.py` | per-second Windows RAM, paging, GPU local/shared & engine timeline and comparison |
| `araclar/defter.py` | per-owner RAM / Rust heap / D3D PC memory ledger snapshots |
| `araclar/bekleyen.py` | dump pending frame job root and stalled tasks |
| `araclar/perfinfo.ps1` | system commit, limit, unowned commit line |
| `araclar/bolgeler.ps1 <out.tsv>` | dump the process's committed regions (base, alloc base, size, type, protect) |
| `araclar/rontgen.py` | memory x-ray of a run log |
| `araclar/imports_json.py` | import table → JSON |

## Switches

The defaults below are the current ones. Every bridge has an off switch.

| Switch | Default | Meaning |
|---|---|---|
| `VICTORY_SERIES_S` | 1 (in kosu.sh) | Answer the console type as Series S |
| `VICTORY_LOW_RAM` | 1 (in kosu.sh) | Shrink the loader budget word before the streaming pool is made (3,977 → 3,016 MiB on 16 GB) and default-enable chunked open |
| `VICTORY_MEM_POOL_IN_PC` | 1 (in kosu.sh) | Keep graphics heap, e2 write-only pool, and placeholder buffers in cached PC RAM (opened for GPU via `OpenExistingHeapFromAddress`); `0` enables fenced `GPU_UPLOAD` card placement |
| `VICTORY_MEM_GRAPHICS_HEAP_ON_CARD` | on (when `IN_PC=0`) | When `IN_PC=0`, move the upper 174 MiB of the 185 MiB graphics heap onto a `GPU_UPLOAD` heap while leaving the lower 11 MiB CPU-read descriptor parts in PC RAM (`0` keeps all in PC RAM) |
| `VICTORY_MEM_CHUNKED_OPEN` | on under `LOW_RAM=1` | Open large PC commits for the GPU in chunks on demand instead of pinning the whole commit |
| `VICTORY_MEM_CHUNK_MB` | 64 | Chunk stride in MiB for chunked GPU opening (`4` used in recent 8 GB runs) |
| `VICTORY_POOL_SPLIT` | off | Streaming pool made as one 64 KiB section per page lazily (release on send, Stage B) |
| `VICTORY_RELEASE_ON_SEND` | off | Release sent streaming-pool pages after `VICTORY_RELEASE_AFTER_MS` to a sparse file and return RAM + commit to Windows (Stage C; requires `VICTORY_POOL_SPLIT=1`) |
| `VICTORY_RELEASE_AFTER_MS` | 5000 | Delay in ms after send before a streaming-pool page is released |
| `VICTORY_IO_MATERIALIZE` | on | Materialize and mark `ReadFile`/`WriteFile` buffers so kernel I/O never fails with `ERROR_NOACCESS (998)` on released placeholders (`0` off) |
| `VICTORY_D3D_DEBUG` | 0 (in kosu.sh) | D3D12 debug layer |
| `VICTORY_FRAME_PACE` | on | Pace frame-event waits to the title's requested console frame interval (e.g. 30 fps); `0` disables pacing |
| `VICTORY_COMPOSE` | on | Two-plane compose; `0` shows only the last plane |
| `VICTORY_COMPOSE_STRAIGHT` | off | Straight alpha instead of premultiplied for the UI plane |
| `VICTORY_CB_MIRROR` | on | 256-aligned mirror ring for 0x80-aligned constant buffers; `0` off |
| `VICTORY_SMALL_E2_MB` | 1536 | Series S e2 write-combined pool size |
| `VICTORY_TILE_HEAP_CAP_MB` | 0 (off) | Cap on stream tile heaps; caps starve streaming, keep off |
| `VICTORY_TILE_CHUNK_MB` | 8 | Size of each stream card tile/window/small heap in MiB (`64` restores the old 64 MiB chunks) |
| `VICTORY_DROP_MIP0` | 1 | Drop Mip0 on large (>=512 px, >=4 mips) reserved streamed 2D textures and clamp SRV LOD floor to 1.0 (`0` off) |
| `VICTORY_TEK_EV` | on | Streaming pool section as SEC_RESERVE + commit at first map (no peak gain measured) |
| `VICTORY_STILLS` | none | Comma list of present numbers to save as BMP stills |
| `VICTORY_ALLOC_LOG` | off | Log every allocation-info query (first 4,000) |
| `VICTORY_OUTPUT` | none | Output size lines for the display-option site (logger today) |
| `VICTORY_REAL_CONSTANTS` | off | Real CBVs instead of raw views (upstream path) |
| `VICTORY_RT_OFF` | 1 | Ray tracing off |
| `VICTORY_KEYS_FILE` | `input/keys.txt` | Key automation file (`Enter:200` = press Enter for 200 ms) |
| `VICTORY_LOADER_WORD` | off | `follow`: the loader budget word follows the card's budget (run_0102: survived 320 s) |
| `VICTORY_MEM_RESIDUE` | 0 | Census of CPU touches on sent pool pages (1 writes, 2 reads too; diagnostic, crashes ~70 s) |
| `VICTORY_STREAM_TASKS` | half the workers | Workers that may run texture conversions (run_0105: 9 was slower) |
| `VICTORY_READABLE_ASK` | off | `1`: stream asks Windows (VirtualQuery) for every readable check instead of mem's views |

The full list of switches is in the code: `grep -rhoE 'VICTORY_[A-Z0-9_]+' crates | sort -u`.
