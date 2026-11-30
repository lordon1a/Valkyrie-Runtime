# Build, run, switches

## Requirements (not in this repository)

- Windows 11, Rust stable (MSVC toolchain), a D3D12 GPU (NVIDIA RTX 3070 Ti Laptop 8 GB is the reference).
- The title's files on local disk. The executable path is given by `VICTORY_EXE`, or the default inside
  `araclar/kosu.sh`.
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

- Sets `VICTORY_SITES` to `sites/` and the K1 profile: `VICTORY_SERIES_S=1`, `VICTORY_D3D_DEBUG=0`,
  `VICTORY_LOW_RAM=1`.
- Presses Enter through the key file after the first present (`OTO_ENTER=0` turns this off).
- Runs an outside watchdog: no heartbeat for 25 s, or time + 40 s, means a forced stop.
- Prints `OLAY` (first-cause) lines live.
- Writes `logs/yr-MMDD-HHMM.log`, `.stdout`, and `run_XXXX/` (report.json, report.md, heartbeat.log,
  olaylar.log).

Getting into the world needs more Enter presses than the script sends. Run this loop in the background next to
the run:

```
K=/c/CLLL/.calisma/nr-run/input/keys.txt
( sleep 25; for i in $(seq 1 200); do echo "Enter:200" >> $K; sleep 2.5; done ) &
```

## Tools

| Tool | Use |
|---|---|
| `araclar/perfinfo.ps1` | system commit, limit, unowned commit line |
| `araclar/bolgeler.ps1 <out.tsv>` | dump the process's committed regions (base, alloc base, size, type, protect) |
| `araclar/rontgen.py` | memory x-ray of a run log |
| `araclar/imports_json.py` | import table → JSON |

## Switches

The defaults below are the current ones. Every bridge has an off switch.

| Switch | Default | Meaning |
|---|---|---|
| `VICTORY_SERIES_S` | 1 (in kosu.sh) | Answer the console type as Series S |
| `VICTORY_LOW_RAM` | 1 (in kosu.sh) | Shrink the loader budget word before the streaming pool is made (3,977 → 3,016 MiB on 16 GB) |
| `VICTORY_D3D_DEBUG` | 0 (in kosu.sh) | D3D12 debug layer |
| `VICTORY_COMPOSE` | on | Two-plane compose; `0` shows only the last plane |
| `VICTORY_COMPOSE_STRAIGHT` | off | Straight alpha instead of premultiplied for the UI plane |
| `VICTORY_CB_MIRROR` | on | 256-aligned mirror ring for 0x80-aligned constant buffers; `0` off |
| `VICTORY_SMALL_E2_MB` | 1536 | Series S e2 write-combined pool size |
| `VICTORY_TILE_HEAP_CAP_MB` | 0 (off) | Cap on stream tile heaps; caps starve streaming, keep off |
| `VICTORY_TEK_EV` | on | Streaming pool section as SEC_RESERVE + commit at first map (no peak gain measured) |
| `VICTORY_STILLS` | none | Comma list of present numbers to save as BMP stills |
| `VICTORY_ALLOC_LOG` | off | Log every allocation-info query (first 4,000) |
| `VICTORY_OUTPUT` | none | Output size lines for the display-option site (logger today) |
| `VICTORY_REAL_CONSTANTS` | off | Real CBVs instead of raw views (upstream path) |
| `VICTORY_RT_OFF` | 1 | Ray tracing off |
| `VICTORY_KEYS_FILE` | `input/keys.txt` | Key automation file (`Enter:200` = press Enter for 200 ms) |
| `VICTORY_LOADER_WORD` | off | `follow`: the loader budget word follows the card's budget (run_0102: survived 320 s) |
| `VICTORY_POOL_SPLIT` | off | Streaming pool made as one 64 KiB section per page (release on send, stage B) |
| `VICTORY_MEM_RESIDUE` | 0 | Census of CPU touches on sent pool pages (1 writes, 2 reads too; diagnostic, crashes ~70 s) |
| `VICTORY_STREAM_TASKS` | half the workers | Workers that may run texture conversions (run_0105: 9 was slower) |
| `VICTORY_READABLE_ASK` | off | `1`: stream asks Windows (VirtualQuery) for every readable check instead of mem's views |

The full list of switches is in the code: `grep -rhoE 'VICTORY_[A-Z0-9_]+' crates | sort -u`.
