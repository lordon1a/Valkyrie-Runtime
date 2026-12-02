# Valkyrie-Runtime

**A native PC runtime for one Xbox Series title, built around a single idea: every byte has one home.**

![Valkyrie-Runtime architecture](docs/diagrams/architecture.png)

> Private research project. Not playable yet. No game files, no SDK material and no console firmware live in
> this repository. The runtime needs a legally obtained copy of the title on the user's own disk.

---

## Table of contents

1. [What this is](#1-what-this-is)
2. [Why another runtime: the memory problem](#2-why-another-runtime-the-memory-problem)
3. [Where it stands today](#3-where-it-stands-today)
4. [Architecture](#4-architecture)
5. [The memory model in detail (One Home)](#5-the-memory-model-in-detail-one-home)
6. [Frame life](#6-frame-life)
7. [Series S profile](#7-series-s-profile)
8. [Intel CPUs and AMD-only instructions](#8-intel-cpus-and-amd-only-instructions)
9. [Observability and the PC guard](#9-observability-and-the-pc-guard)
10. [Repository layout](#10-repository-layout)
11. [Build and run](#11-build-and-run)
12. [Working on this repo: agents, handoffs, commits](#12-working-on-this-repo-agents-handoffs-commits)
13. [Temporary patches](#13-temporary-patches)
14. [Roadmap](#14-roadmap)
15. [Lineage and licences](#15-lineage-and-licences)

---

## 1. What this is

Valkyrie-Runtime loads an Xbox Series executable (native x64 code, unchanged) into a Windows process and answers
everything the executable expects from the console: system services, files and DirectStorage, the console's
D3D12.X graphics API, its memory API, its shaders and its display hardware.

It is not an emulator. The CPU code runs natively. What gets replaced is the **platform underneath the title**.

**Target machine** (the machine the project is measured on):

| Part | Value |
|---|---|
| CPU | Intel Core i7-12700H (hybrid: P-cores + E-cores) |
| RAM | 16 GB |
| GPU | NVIDIA RTX 3070 Ti Laptop, 8 GB VRAM |
| OS | Windows 11, D3D12 (enhanced barriers where available) |
| Console profile | Xbox Series S (1080p game plane + 4K UI plane) |

The goal is to fit that machine. Machines with 64 GB RAM and 24 GB cards are not the target.

## 2. Why another runtime: the memory problem

An Xbox Series console has **one memory pool** that the CPU and GPU share. A buffer exists once, and both
processors read and write it at the same address.

A PC with a discrete GPU has **two pools** (system RAM and VRAM) joined by PCIe. Something has to decide where
each byte lives.

### The copy-and-sync answer

The existing public runtimes for this title family (the VIctory line and its forks) take the straightforward
route:

1. Keep a **host shadow copy** of every game buffer on the GPU side.
2. Mark the game's pages read-only in 64 KiB units and catch every write (**write watching**).
3. Before each GPU submission, **re-upload** the pages that changed.
4. After each submission, **copy back** what shaders wrote.

It works and it shows the world. The cost is structural:

- **Memory is doubled.** Their own README asks for about **33 GB of commit and 10 GB of VRAM** in the world.
- **Copies are paid every frame.** One measured fork (RTX 3080, 1440p, world, median over 36 frames):
  - frame time 206.8 ms;
  - CPU preparation 33.6 ms, of which 15.2 ms was the upload of 78 MB;
  - GPU time 146.1 ms;
  - copy-back 23.7 ms (23 MB).

  That is roughly **39 ms a frame spent only moving bytes**. A 30 fps frame is 33 ms. Even with an infinitely
  fast GPU, the copy layer alone misses 30 fps.

  Source: measurements recorded in the upstream Native-Runtime notes (`COMPARISON-ALFRED-2026-11-28.md`). They
  were not re-measured on this project's machine.

On a 16 GB / 8 GB PC the first cost is fatal before the second one matters. The commit limit of such a machine
is about the size of the copy model's appetite.

### The One Home answer

Valkyrie-Runtime follows the design of Native-Runtime, on which it is based:

- **Every byte has one home**, chosen by who reads/writes it and our 8 GB VRAM budget.
- Render targets, depth/UAV textures and streamed texture tiles live in **VRAM**.
- In our **temporary 8 GB bridge mode** (`VICTORY_MEM_POOL_IN_PC=1`, tracked as a compromise in
  `GECICI_YAMALAR.md` §5), CPU-read/written pools (the 185 MiB graphics heap, the 1,536 MiB write-only "e2"
  pool and placeholder CPU buffers) currently stay in **cached PC system RAM** and are exposed to the GPU
  lazily via `OpenExistingHeapFromAddress` (chunked on demand — the code's `"slow form"`). This is **not**
  how a true native PC game places hot GPU-read buffers (a native PC game keeps hot GPU data in local VRAM,
  not across PCIe); it is a deliberate temporary trade-off to survive our 8 GB VRAM wall and avoid the 15–30 s
  fenced-heap boot stall (`gate5e`) until we can selectively place hot GPU-read spans in VRAM (`GPU_UPLOAD` /
  `IN_PC=0`).
- No write watching. No per-submit shadow refresh. No routine copy-back.

The layer's own time was measured at **0.9 to 2.6 ms a frame at the start screen only** (all threads, waits
excluded). That is **not** an open-world measurement — steady-state open-world layer overhead has not been
measured yet, and during heavy world-load VRAM paging it climbs much higher; see §3.

## 3. Where it stands today

Honest status, 2026-12-02. Evidence for every line is in `STATUS.md`, `GECICI_YAMALAR.md`, and run reports.

**Works (measured)**
- Boot to the first present in about 5 s. 587 imports mapped (`570` implemented, `11` stub-safe, `6` unknown in
  table); **unknown import calls executed: 0** (`run_0156`, `run_0157`).
- Series S profile:
  - logo, language menu and the 4K loading screen render correctly;
  - the black screen came from 0x80-aligned constant buffers and is fixed with a bridge (§7).
- Two-plane compose: 1080p game plane scaled under the 4K UI plane, verified over 1,700 presents (`run_0079`).
- Series S boot budgets narrowed by measurement (`run_0094`):
  - target set 710 → 336 MiB;
  - e2 pool 2,199 → 1,536 MiB;
  - about 1 GB saved.
- Kernel section leak across runs: found and closed (section heaps opened by address through `mem`'s own view
  rather than `OpenExistingHeapFromFileMapping`; unowned commit growth between runs at noise level).
- **Streaming-pool release on send (Stage B + C, `VICTORY_POOL_SPLIT=1` + `VICTORY_RELEASE_ON_SEND=1`)**: built
  and verified (`yr-1201-0323`, `run_0156`, `run_0157`). Releases `~37,500` sent pages (`~2.35 GiB`) back to
  Windows, solving the RAM / disk-paging wall during world load.
- **Kernel I/O deadlock fix (`VICTORY_IO_MATERIALIZE`, commit `c1ee851`)**: resolved the Bink2 `ReadFile`
  `ERROR_NOACCESS (998)` infinite retry over released pool pages (`run_0156`: 0 retries, 0 error 998s).
- **Chunked on-demand GPU heap opening (`VICTORY_MEM_CHUNKED_OPEN=1`, `VICTORY_MEM_CHUNK_MB=4`)**: avoids
  pinning unused spans of the 1,536 MiB e2 pool and 1,614 MiB coherent pools in GPU shared memory.
- **3D rendering work has begun inside world load** (`run_0156` sec 166: `200` draws, `470` mesh dispatches,
  `3,905` compute dispatches, `5,667` indirect executes; 3D engine near 100%).
- **Smaller tile-heap chunks (`VICTORY_TILE_CHUNK_MB=8`)**: measured in `run_0157`, pushing VRAM budget
  exceedance from `193.5 s / frame 2076` (`run_0156`) to `215.0 s / frame 2173` (+21.5 s, +97 frames).

**Not yet / Current wall**
- **8 GB VRAM wall (7,249 MB D3D budget).** In `run_0156` / `run_0157`, live VRAM climbs to **7.76–8.26 GB**
  during world load (`stream: tile heaps` 3.84–4.30 GB + `game's resources` 2.27 GB + `in-place textures`
  0.50–0.53 GB + `stream: textures` 0.44 GB + `depth twins` 0.19 GB), triggering WDDM paging, 50+ s GPU frames,
  and the title's 30 s watchdog crash (`game+0x23cf683` in `run_0156`) or stall (`run_0157`).
- **First visible 3D world frame.** Not yet captured and visually verified on screen.
- **The 600 s K1 gate.** Open.
- **`VICTORY_DROP_MIP0=1`** (drop Mip0 on `>=512 px, >=4 mips` reserved streamed 2D textures and clamp SRV LOD
  floor to 1.0): implemented and unit-tested (`70 passed` in `stream`), **awaiting run verification**.
- **Permanent kernel I/O pin (`VICTORY_IO_MATERIALIZE`).** Currently marks `~6,249` pages (`~390 MB`)
  permanently instead of unpinning after overlapped I/O completes; tracked in `GECICI_YAMALAR.md`.

## 4. Architecture

```
            Xbox Series title (x64, unchanged)
                         │ imports, D3D12.X calls, XMem calls
   ┌──────────────┬──────┴───────┬──────────────────┬───────────────┐
   │ host         │ sys          │ mem + stream     │ gfx           │
   │ PE loader    │ HLE services │ One Home memory  │ D3D12.X→D3D12 │
   │ binder       │ files, DS    │ home table       │ lists, views  │
   │ byte patches │ input, audio │ tile heaps       │ pipelines     │
   │ CPU patches  │ saves        │ release on send  │ present+compose
   └──────────────┴──────────────┴────────┬─────────┴───────┬───────┘
                                          │                 │
                                 shader / xlate        rt (DXR BLAS/TLAS)
                                 RDNA2 → DXIL, cached
                         gozlem: counters, events, PC guard (watches all of it)
```

| Crate | Lines (approx.) | Responsibility |
|---|---:|---|
| `app` | 90 | Entry point (`yeni-runtime.exe`) and the shader prebuild tool (`victory-prebuild.exe`) |
| `host` | 7,700 | PE loader, import binding, byte patches by RVA + FNV-1a hash, CPU patches, crash and stall reports, logging |
| `sys` | 6,600 | System services, input (keyboard/pad, key-file automation), audio, save files, CPU topology and affinity |
| `mem` | 7,700 | Console memory API (XMem), home table, physical-page sections, chunked L0 opening, release on send, Series S budgets |
| `stream` | 11,400 | DirectStorage, streaming-pool windows, card copies, tile heaps and recycling, Mip0 trimming, BCPack decode, swizzle |
| `gfx` | 20,900 | D3D12.X objects → PC D3D12: lists, queues, fences, descriptors, view cache, pipeline library, frame pacing, compose |
| `shader` | 29,300 | Shader store, HLSL lifter, disk cache, CPU reference executor |
| `xlate` | 66,700 | Offline translator: console GPU code (RDNA 2 / GFX10) → DXIL |
| `rt` | 3,000 | Ray-tracing builder functions on hardware DXR (BLAS/TLAS); off by default today (`VICTORY_RT_OFF=1`) |
| `gozlem` | 1,270 | Observability: import counters, frame split, memory sampling, first-cause events, PC guard, run report |

The diagram source is `docs/diagrams/architecture.svg`. Render it with Edge:

```
msedge --headless=new --screenshot=architecture.png --window-size=1600,1090 architecture.svg
```

## 5. The memory model in detail (One Home)

### 5.1 The home table

`mem::homes` maps every console GPU virtual address to **exactly one backing**: a D3D12 resource plus an
offset, at 64 KiB page granularity.

When the title binds an address (a view, a vertex buffer, a copy source), `gfx` asks the home table. It never
creates a second shadow copy to hand to the GPU.

### 5.2 Placement by memory class

The title allocates memory in a handful of classes at boot. Exact placement reflects our active 8 GB VRAM
profile (`VICTORY_MEM_POOL_IN_PC=1`, default in `araclar/kosu.sh`), with optional `GPU_UPLOAD` card placement
available when `VICTORY_MEM_POOL_IN_PC=0` on higher-VRAM cards:

| Console class | Size (Series S run) | Active 8 GB bridge (`VICTORY_MEM_POOL_IN_PC=1`) | Target / card mode (`IN_PC=0`) | Status |
|---|---:|---|---|---|
| CPU-only memory | varies | System RAM, at the title's own addresses | same | working |
| Graphics heap | 185 MiB (`10+1+27+47+100`) | **Cached PC RAM**, opened as an L0 shared heap via `OpenExistingHeapFromAddress` (CPU reads of bookkeeping nodes / `hot3` flags stay at RAM speed, but GPU reads cross PCIe) | Lower 11 MiB descriptor parts stay in PC RAM; upper 174 MiB (tables/constants onward) moves to a `GPU_UPLOAD` heap | **bridge (`IN_PC=1` slow form)** |
| Write-only (WC) pool, "e2" | 1,536 MiB | **PC RAM**, lazily opened in chunks (`VICTORY_MEM_CHUNKED_OPEN=1`, 4 MiB chunks) via `OpenExistingHeapFromAddress` (~1,058 MiB opened in `run_0157` — GPU reads cross PCIe); GPU-written targets/UAV textures placed over it go to **VRAM (`DEFAULT`)** | `GPU_UPLOAD` heaps (`<=2 GiB` each) mapped at the title's address (or selective hot slices on 8 GB) | **bridge (`IN_PC=1` slow form)** |
| Coherent pools | 1,614 MiB (`1,162+194+258`) | **PC RAM**, lazily opened in chunks via `OpenExistingHeapFromAddress` (~204 MiB opened in `run_0157`) | same (read-back memory) | working |
| Write-only placeholder area | 1,880 MiB (+ 336 MiB target section, 7 MiB RW commit) | Render targets, depth & UAV textures → **VRAM (`DEFAULT`)**; CPU-written buffers → **PC RAM** opened for GPU (crosses PCIe) | Targets/UAV → **VRAM (`DEFAULT`)**; CPU-written → **32 MiB `GPU_UPLOAD` pieces** | **bridge (`IN_PC=1` for buffers)** |
| Streaming pool | 3,016 MiB | Per-page 64 KiB sections in RAM during transit → converted & copied to **VRAM tile heaps**, then **released back to Windows** after 5 s untouched (sparse file fallback) | same (with transient IO unpin) | **active** (`~390 MB` kernel I/O buffers currently pinned) |

*(Notes: (1) An earlier version of this table and diagram mislabeled the 185 MiB graphics heap as `"VRAM, DEFAULT heap"`. It has never been a `DEFAULT` VRAM heap; CPU-read regions in it stay in cached PC RAM. (2) Keeping `e2`, the upper graphics heap, and placeholder CPU buffers in PC RAM via `VICTORY_MEM_POOL_IN_PC=1` is a **temporary 8 GB / watchdog compromise**, not a native-PC-like final placement — tracked in `GECICI_YAMALAR.md` §5.)*

### 5.3 Tile heaps and recycling

Streamed textures go into **tile heaps** (configurable via `VICTORY_TILE_CHUNK_MB`, default **8 MiB** D3D12
heaps, previously 64 MiB; 64 KiB tiles):

- Tiles are retired when the title unmaps the page.
- A retired tile is reused only after the GPU fence passes for every list that could read it.
- Heaps that become wholly empty are handed back to the driver.

A blind cap on tile-heap size was tried at 1,024 MiB and at 2,816 MiB. Both starved streaming: textures fell
back to whole allocations and the GPU was lost (`run_0093`). Caps are off by default (`VICTORY_TILE_HEAP_CAP_MB`).
Dropping heap chunk size from 64 MiB to 8 MiB (`run_0157`) pushed VRAM budget exceedance back by 21.5 s / 97
frames, confirming that live streamed texture volume (`~4.3 GB` of tile heaps) — not chunk fragmentation — is
the 8 GB VRAM wall. `VICTORY_DROP_MIP0=1` (skipping Mip0 on `>=512 px, >=4 mips` reserved 2D textures and
clamping SRV LOD floor to 1.0) is implemented next and awaiting run verification.

### 5.4 Streaming pool: release on send (Stage B + C)

The title asks for its 3,016 MiB streaming pool once at boot with `XMemAllocatePhysicalPages`. Originally that
was one large committed pagefile section whose RAM copy stayed alive even after textures were copied to VRAM.

Things that did **not** fix it (tried or ruled out):

- `DiscardVirtualMemory`, `OfferVirtualMemory`, `MEM_RESET`: they free physical pages, not commit charge.
- `VirtualFree(MEM_DECOMMIT)` on a mapped section view: not allowed.
- `SEC_RESERVE` + commit on first map (`VICTORY_TEK_EV`): implemented and measured, no peak gain because the
  title maps all pages at boot.

What **did** solve it — **release on send** (`crates/mem/src/release.rs`, commits `87db4a3`, `75edc3a`,
`c1ee851`):

1. **Split the pool (Stage B, `VICTORY_POOL_SPLIT=1`).** Each 64 KiB page gets its own Windows section lazily
   on first use.
2. **Release after send (Stage C, `VICTORY_RELEASE_ON_SEND=1`).** Once a page has been sent to the card and
   stays untouched for `5 s` (`VICTORY_RELEASE_AFTER_MS=5000`; measured in `run_0097` that ~87% of sent pages
   are never touched again and almost all touches occur within 1 s):
   - its raw 64 KiB bytes are written to our own **sparse `FILE_FLAG_DELETE_ON_CLOSE` file**;
   - every CPU view (both the title's and `mem`'s own) is unmapped preserving a placeholder;
   - the page's section handle is closed, returning both **RAM and Windows commit** (`37,584` pages ≈ `2.35 GiB`
     released in `run_0156`).
3. **Why a sparse file instead of GPU VRAM readback?** `stream::card` converts streamed textures from the
   console's swizzled layout (`4KB_S`) into PC D3D12 layout on upload, so raw console-layout bytes do not exist
   in the card texture. Restoring from the sparse file gives the CPU exact original bytes on rare touches via
   the vectored exception handler (`9,576` touches in `run_0156`).
4. **Kernel I/O safety (`VICTORY_IO_MATERIALIZE`, commit `c1ee851`).** Kernel `ReadFile`/`WriteFile` calls
   straight into a released placeholder cannot trigger a user-mode VEH fault — Windows fails the call with
   `ERROR_NOACCESS (998)`, which caused the title's Bink2 reader (`game+0x314200`) to retry every 1 ms forever
   holding its lock and deadlocking the worker queue. `host`'s `ReadFile`/`WriteFile` hooks now materialize and
   mark target buffer pages before entering Windows. (Those marks are currently permanent — `~6,249` pages /
   `~390 MB` in `run_0156` — and will be converted to transient overlapped-I/O unpinning; see `GECICI_YAMALAR.md`.)

Unlike copy-and-sync, there is no permanent RAM shadow copy, no write watching, and no per-frame reconcile: RAM
holds streamed pages only while in transit.

## 6. Frame life

1. **Record.** Game threads record D3D12.X command lists. `gfx` translates each call into a PC D3D12 list.
   - Lists are cut only where the title waits on a fence value.
   - Views come from a cache keyed by `(type, resource, description)` instead of being created every frame.
   - Pipelines come from a pipeline library. Pipelines bound in an earlier run are built ahead of time on
     worker threads, so the title's create call returns at once.
2. **Shaders.** Console shader containers are translated offline by `xlate` into DXIL and cached on disk.
   At run time only lookups happen.
3. **Memory.** Every address resolves through the home table to its single backing.
4. **Submit & pacing.** Lists go to the direct queue; transfers go to the copy queue. Frame-event waits pace to
   the title's requested console frame interval (e.g. 33.3 ms / 30 fps) via a high-resolution waitable timer;
   `VICTORY_FRAME_PACE=0` disables pacing.
5. **Present.** The console presents two planes:
   - plane 0, the game at 1920x1080;
   - plane 1, the UI at 3840x2160.

   The compose pass draws plane 0 scaled to the 4K back buffer, blends plane 1 over it with premultiplied alpha,
   and flips. This is the console display hardware's job, done in one full-screen triangle.

## 7. Series S profile

`VICTORY_SERIES_S=1` (the default in `araclar/kosu.sh`) answers the title's console-type query as Series S. The
title then uses its smaller budgets, which are what a 16 GB / 8 GB PC needs.

Three things had to be solved for it.

**1. Constant buffers at 0x80 alignment.**
- The problem: on Series S the title places about 22 UI constant buffers a frame at 128-byte alignment. PC
  D3D12 requires 256-byte alignment for CBVs, so those views came back null and the shaders read zeros. That was
  the black screen.
- Today: `cb_mirror` copies the bytes into a 256-aligned 32 MiB upload ring when the view is made.
- Known risk: the copy is taken when the view is made. A buffer rewritten after that would be stale.
- Planned fix: fill at submit time, or bind as raw SRVs, or fix the title's allocator alignment at its root.
  Tracked in `GECICI_YAMALAR.md` §2.

**2. Boot budgets.**
- The title checks two budgets at boot:
  - render targets/depth: a full 4K set;
  - the e2 write-combined pool.
- PC D3D12 sizes each target slightly larger than the console does (e.g. 65,280 KiB against 64,800 KiB for 4K
  D32S8), so the console's 297 MiB target budget overflows by 16–23 MiB.
- Measured boundaries:
  - target budget: 312 MiB traps, 320 passes; set to 336 MiB;
  - e2: 1,277 MiB traps, 1,350 passes; set to 1,536 MiB.
- Planned fix: answer the console's own sizes for that target set and return to 297 MiB.

**3. Two-plane compose.** See §6.

## 8. Intel CPUs and AMD-only instructions

The console CPU is AMD Zen 2. The title uses instructions Intel CPUs do not have: `CLZERO`, `MONITORX`/`MWAITX`
and SSE4a `INSERTQ`/`EXTRQ`.

Handling them with an exception handler worked, but at about **55,000–57,000 exceptions a second** in hot loops.

The hot sites are now patched in place:

- **33 entries** in `sites/host.cpu.patches.txt` (`10` `CLZERO` loops, `2` `MONITORX`, `2` `MWAITX`, and `19`
  immediate SSE4a `INSERTQ`). Each is guarded by RVA, length and FNV-1a hash of the original bytes.
- Each replacement does the equivalent work in ordinary x64.
- The VEH exception handler stays as the fallback for cold sites (including register forms and `EXTRQ`).

For CPU affinity, `sys/src/cpu.rs` reads physical core topology via `GetLogicalProcessorInformation`, presents
each physical core as a single-threaded core in Windows topology order (on i7-12700H the 6 P-cores come first),
and maps each pinned game thread to the first logical processor of its core so two pinned engine threads never
share an SMT sibling.

## 9. Observability and the PC guard

There is no picture for long stretches of this work, so progress is measured from observation, not the screen.
`gozlem` provides:

- Per-second samples of system commit, process private bytes, free RAM, VRAM budget and usage.
- Counters for every interesting event (imports, mirrors, refusals, tiles given and freed, composes, release on send...).
- **First-cause events** (`OLAY` lines): the first memory threshold, D3D error, GPU loss or crash is written the
  moment it happens.
- **PC guard.** The project's own machine froze once when a run filled the whole pagefile. The guard now stops
  a run when either of these holds:
  - free commit stays under 400 MB for 3 samples while the commit limit is **not** growing (a recent
    pagefile growth within 10 s resets the count);
  - free RAM stays under 50 MB for 5 samples.
- A run report (`report.json`, `report.md`, `heartbeat.log`) per run, plus external Windows performance counters
  (`araclar/olcer.py` → `*.olcer.tsv`) and per-owner memory ledgers (`araclar/defter.py`).

## 10. Repository layout

```
Valkyrie-Runtime/
├── README.md            this file
├── AGENTS.md            rules for any agent or human working here (read first)
├── HANDOFF.md           live handoff: current state, next step, how to resume
├── STATUS.md            dated log of proven facts, guesses, parked ideas (Turkish)
├── GECICI_YAMALAR.md    temporary patches register: never swept under the rug (Turkish)
├── ROTA.md              original route and layer plan (Turkish)
├── K1_KAPANIS.md        K1 gate notes
├── Cargo.toml           workspace
├── crates/              the runtime (see §4)
├── sites/               byte-patch and site tables (RVA, length, FNV-1a, kind)
├── araclar/             run script, memory probes, x-ray, olcer, defter, bekleyen
├── raporlar/            measured reports (baseline, x-ray, AMD disassembly)
├── k0_harita/           K0: static map of the executable (imports, memory classes)
└── docs/
    ├── diagrams/        architecture.svg / .png
    ├── DECISIONS.md     architecture decision log
    ├── RUNNING.md       build, run, switches
    └── handoffs/        one file per agent session that changed something
```

## 11. Build and run

The full details are in `docs/RUNNING.md`. Short version:

```
cargo build --offline --profile diag -p app          # → target\diag\yeni-runtime.exe
bash araclar/kosu.sh 240 "one-variable description" [ENV=value ...]
```

- `kosu.sh` sets the Series S 8 GB profile (`VICTORY_SERIES_S=1`, `VICTORY_LOW_RAM=1`, `VICTORY_MEM_POOL_IN_PC=1`,
  `VICTORY_D3D_DEBUG=0`, `VICTORY_RT_OFF=1`) and presses Enter automatically throughout the run.
- It runs inside/outside watchdogs and writes `run_XXXX/` reports and `logs/yr-*.log` / `.olcer.tsv`.
- The binary is still called `yeni-runtime.exe` (the project's working name). Run scripts depend on that name.

**One heavy job at a time.** Never build while a game run is going, and never run two games.

## 12. Working on this repo: agents, handoffs, commits

This repository is built to be picked up by **any agent or person at any point**. If one model hits its limit
mid-task, another continues from the files alone, with no chat history needed.

- `AGENTS.md`: the binding rules. Read it before touching anything.
- `HANDOFF.md`: always describes the current state, the exact next step and how to verify it. Updated in
  the same commit as the work.
- `docs/handoffs/YYYY-MM-DD-<agent>-<topic>.md`: one file per working session that changed code. It says what was
  tried, what was measured, what failed and why.
- `docs/DECISIONS.md`: every architectural decision with its date and evidence.
- `GECICI_YAMALAR.md`: every temporary patch, with its risk and permanent fix. Items are closed with evidence,
  never deleted.

Commit messages: `<area>: <what changed> (<evidence: run id / counter>)`. Example:

```
mem: Series S budgets narrowed by measurement (target 336, e2 1536) (run_0094 240 s no trap)
```

No co-author or tool attribution lines in commits.

## 13. Temporary patches

The rule: "it worked in the menu" never closes anything. Every bridge is written down and made permanent against
open-world load. The full register is `GECICI_YAMALAR.md`. Summary:

| # | Bridge | Risk | Permanent fix |
|---|---|---|---|
| 1 | Tile-heap cap (off) | blind caps starve streaming | real recycling, smaller chunks (8 MiB), Mip0 trimming |
| 2 | `cb_mirror` | stale copy if a buffer is rewritten after its view | fill at submit / raw SRV / fix allocator alignment |
| 3 | Series S budgets 336 / 1,536 MiB | above the console's own 297 / 1,277 | console sizes for the target set; measure e2's real world peak |
| 3b | PC guard threshold | could stop runs during pagefile growth | done: growth-aware |
| 4 | World performance | open world will be slow | compose (done), AMD patches (done), fewer list cuts, descriptor cache, DXR |
| 5 | Permanent IO mark (`VICTORY_IO_MATERIALIZE`) | marks ~390 MB of `ReadFile`/`WriteFile` buffers forever, eroding release-on-send savings over long sessions | track overlapped I/O completion (`OVERLAPPED` / `GetOverlappedResult`) and unpin after completion |
| 6 | `VICTORY_MEM_POOL_IN_PC=1` ("slow form" PCIe bridge) | keeps `e2`, graphics heap, and placeholder CPU buffers in PC RAM (~1.78 GiB opened in `run_0157`) so GPU reads cross PCIe instead of local VRAM — not native-PC-like; risks PCIe bandwidth bottleneck in open world | fix `gate5e` boot fence watchdog; measure hot GPU-read spans (`mem: bytes the card reads from PC memory`) and move hot spans to VRAM `GPU_UPLOAD` (selective on 8 GB, full `IN_PC=0` on 12+ GB) |

## 14. Roadmap

| Gate | Goal | State |
|---|---|---|
| K0 | Static map of the executable: imports, threads, memory classes | closed |
| K7 | One Home for the streaming pool (release on send, Stage B + C) | **built & verified** (`run_0156`, `c1ee851`); transient IO unpin remaining |
| — | Clear 8 GB VRAM wall (`VICTORY_DROP_MIP0=1` run verification) | **next** |
| — | First visible 3D world frame through compose | next (3D draws started in `run_0156`) |
| K1 | 600 s run without a crash, through the world load | open (currently hitting 8 GB VRAM wall around 193–215 s) |
| — | Budgets back to console size; `cb_mirror` replaced | planned |
| — | World performance: list cuts, descriptor reuse, ray query RT | planned |

## 15. Lineage and licences

- Based on **D33T0X/Native-Runtime** (`orch` at d0d9f15; upstream frozen at f1b20cb on 2026-11-29). That
  project designed the One Home memory model, the home table, the view cache and the pipeline library.
  Valkyrie-Runtime is a private continuation aimed at Series S on a 16 GB / 8 GB machine.
- `crates/xlate` comes from the VIctory shader translator (`victory-shader`, GPL-3.0-or-later) and keeps that
  licence.
- Original code here: `gozlem`, the Series S work (compose, `cb_mirror`, budgets, display-option site), the PC
  guard, AMD→Intel CPU patches, the kernel section leak fix, release on send (Stage B + C + `VICTORY_IO_MATERIALIZE`),
  chunked GPU heap opening tuning, tile-heap sizing & Mip0 trimming, and the run/measurement tooling.
- No game assets, no executable, no SDK headers or documentation are part of this repository.
