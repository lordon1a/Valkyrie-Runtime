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

- **Every byte has one home**, on the side that uses it.
- The GPU reads the title's data where it lives: VRAM for GPU-only classes, a GPU upload heap for memory the CPU
  writes and the GPU reads.
- No write watching. No per-submit refresh. No copy-back unless the CPU really reads GPU-written bytes.

The layer's own time was measured at **0.9 to 2.6 ms a frame** at the start screen (all threads, waits
excluded). The open world is not proven yet; see §3.

## 3. Where it stands today

Honest status, 2026-11-30. Evidence for every line is in `STATUS.md` and `GECICI_YAMALAR.md`.

**Works**
- Boot to the first present in about 5 s. All imports bound; unknown import calls: 0.
- Series S profile:
  - logo, language menu and the 4K loading screen render correctly;
  - the black screen came from 0x80-aligned constant buffers and is fixed with a bridge (§7).
- Two-plane compose: 1080p game plane scaled under the 4K UI plane, verified over 1,700 presents.
- World load survives a full 240 s run: no crash, no GPU loss, no PC-guard stop (run_0094).
- Series S budgets narrowed by measurement:
  - target set 710 → 336 MiB;
  - e2 pool 2,199 → 1,536 MiB;
  - about 1 GB saved.
- Kernel section leak across runs: found and closed (unowned commit growth between runs at noise level).

**Not yet**
- **First 3D world frame.** At 240 s the world load has not finished; frame 3600 is still loading art.
- **The 600 s K1 gate.**
- **The streaming-pool double copy** (about 3 GB). This is the main remaining memory cost; see §5.4.
- Process private memory peaks at 13.8 GB. Of that, about 4.6–5 GB is VRAM tile heaps that WDDM charges to
  process commit.

## 4. Architecture

```
            Xbox Series title (x64, unchanged)
                         │ imports, D3D12.X calls, XMem calls
   ┌──────────────┬──────┴───────┬──────────────────┬───────────────┐
   │ host         │ sys          │ mem + stream     │ gfx           │
   │ PE loader    │ HLE services │ One Home memory  │ D3D12.X→D3D12 │
   │ binder       │ files, DS    │ home table       │ lists, views  │
   │ byte patches │ input, audio │ tile heaps       │ pipelines     │
   │ CPU patches  │ saves        │ budgets          │ present+compose
   └──────────────┴──────────────┴────────┬─────────┴───────┬───────┘
                                          │                 │
                                 shader / xlate        rt (DXR BLAS/TLAS)
                                 RDNA2 → DXIL, cached
                         gozlem: counters, events, PC guard (watches all of it)
```

| Crate | Lines (approx.) | Responsibility |
|---|---:|---|
| `app` | 80 | Entry point (`yeni-runtime.exe`) and the shader prebuild tool (`victory-prebuild.exe`) |
| `host` | 7,900 | PE loader, import binding, byte patches by RVA + FNV-1a hash, CPU patches, crash and stall reports, logging |
| `sys` | 7,050 | System services, input (keyboard/pad, key-file automation), audio, save files, CPU topology and affinity |
| `mem` | 7,130 | The console memory API (XMem), the home table, physical-page sections, Series S budgets, residency |
| `stream` | 11,600 | DirectStorage, streaming-pool windows, card copies, tile heaps and recycling, BCPack decode, swizzle |
| `gfx` | 22,000 | D3D12.X objects → PC D3D12: lists, queues, fences, descriptors, view cache, pipeline library, present, compose |
| `shader` | 30,500 | Shader store, HLSL lifter, disk cache, CPU reference executor |
| `xlate` | 69,000 | Offline translator: console GPU code (RDNA 2 / GFX10) → DXIL |
| `rt` | 3,180 | Ray-tracing builder functions on hardware DXR (BLAS/TLAS); off by default today |
| `gozlem` | 1,380 | Observability: import counters, frame split, memory sampling, first-cause events, PC guard, run report |

The diagram source is `docs/diagrams/architecture.svg`. Render it with any browser:

```
msedge --headless=new --screenshot=architecture.png --window-size=1600,1090 architecture.svg
```

## 5. The memory model in detail (One Home)

### 5.1 The home table

`mem::homes` maps every console GPU virtual address to **exactly one backing**: a D3D12 resource plus an
offset, at 64 KiB page granularity.

When the title binds an address (a view, a vertex buffer, a copy source), gfx asks the home table. It never
creates a second copy to hand to the GPU.

### 5.2 Placement by memory class

The title allocates memory in a handful of classes at boot. Each class gets one home chosen by who uses it.

| Console class | Size (Series S run) | Home on the PC | Status |
|---|---:|---|---|
| CPU-only memory | varies | System RAM, at the title's own addresses | working |
| Graphics heap | 185 MiB | VRAM, DEFAULT heap | working |
| Write-only (WC) pool, "e2" | 1,536 MiB | GPU upload heap; the CPU writes straight in | working |
| Coherent pool | ~1.2 GB | System RAM, opened as a D3D heap where the GPU needs it | working |
| Placeholder space | up to ~3.4 GB | VRAM, mapped in 64 MiB parts | working |
| Streaming pool | 3,016 MiB | Pagefile section in RAM, copied into VRAM tile heaps | **partial: RAM copy kept** |

### 5.3 Tile heaps and recycling

Streamed textures go into **tile heaps** (64 MiB D3D12 heaps, 64 KiB tiles):

- Tiles are retired when the title unmaps the page.
- A retired tile is reused only after the GPU fence passes for every list that could read it.
- Heaps that become wholly empty are handed back to the driver.

A blind cap on tile-heap size was tried at 1,024 MiB and at 2,816 MiB. Both starved streaming: textures fell
back to whole allocations and the GPU was lost. Caps are off by default (`VICTORY_TILE_HEAP_CAP_MB`). VRAM
pressure has to be handled by the title's own loader budget, not by refusing allocations.

### 5.4 The remaining double copy and the plan to close it

The title asks for its streaming pool once at boot with `XMemAllocatePhysicalPages`. Today that becomes one
large pagefile-backed section, fully committed. Data arrives from disk into those RAM pages and is then copied
into VRAM tile heaps. **The RAM copy stays.** About 3 GB of commit therefore stands in RAM for data the GPU
already has.

Things that do **not** fix it (all tried or ruled out):

- `DiscardVirtualMemory`, `OfferVirtualMemory`, `MEM_RESET`: they free physical pages, not commit charge.
- `VirtualFree(MEM_DECOMMIT)` on a mapped section view: not allowed.
- Reserving the section with `SEC_RESERVE` and committing on first map (`VICTORY_TEK_EV`): implemented and
  measured. The title maps all 99,776 pages right away, so the peak does not move.

The fix that does work, **release on send**, has five parts:

1. **Split the pool.** Give it per-page (64 KiB) sections instead of one section, created lazily.
2. **Release a page once the card has it.** When a page has fully arrived, has been sent to the card and has no
   conversion pending:
   - unmap its CPU view;
   - leave a no-access placeholder in its place;
   - close the section, which returns the commit to Windows.
3. **Fetch on touch.** If the title ever touches a released page:
   - an exception handler creates a fresh section;
   - fills it from the card copy (readback);
   - maps it back and resumes.

   If the title is refilling the page with new data from DirectStorage, no readback is needed.
4. **Read from the card in the runtime's own code.** Every place in the runtime that re-reads pool bytes after
   sending must read the card copy instead, or copy card to card: re-conversion at unmap, re-sends after a GPU
   remap, and copies whose source is a streamed texture.
5. **Never open a pool section as a D3D12 heap**, so that closing it really frees it.

The RAM copy then lives only for the moments a page is in transit, the same way any PC game stages uploads.
That is the difference from copy-and-sync. Copy-and-sync keeps two live copies for the whole session and
reconciles them every frame. Release on send keeps one copy, and the RAM side is transient.

Expected result: process commit drops by roughly the amount of graphics pages sent to the card. The window-tile
twin (about 784 MB measured) closes with it.

## 6. Frame life

1. **Record.** Game threads record D3D12.X command lists. gfx translates each call into a PC D3D12 list.
   - Lists are cut only where the title waits on a fence value.
   - Views come from a cache keyed by (type, resource, description) instead of being created every frame.
   - Pipelines come from a pipeline library. Pipelines bound in an earlier run are built ahead of time on
     worker threads, so the title's create call returns at once.
2. **Shaders.** Console shader containers are translated offline by `xlate` into DXIL and cached on disk.
   At run time only lookups happen.
3. **Memory.** Every address resolves through the home table to its single backing. Uploads happen only for
   bytes the CPU wrote that live on the other side.
4. **Submit.** Lists go to the direct queue; transfers go to the copy queue. There is no frame cap.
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

Handling them with an exception handler worked, but at about **55,000 exceptions a second** in hot loops.

The hot sites are now patched in place:

- 47 entries in `sites/host.cpu.patches.txt`. Each is guarded by RVA, length and FNV-1a hash of the original
  bytes.
- Each replacement does the equivalent work in ordinary x64.
- The exception handler stays as the fallback for anything cold.

On hybrid Intel CPUs, the title's pinned threads should land on P-cores. Affinity is read from Windows topology,
not assumed.

## 9. Observability and the PC guard

There is no picture for long stretches of this work, so progress is measured from observation, not the screen.
`gozlem` provides:

- Per-second samples of system commit, process private bytes, free RAM, VRAM budget and usage.
- Counters for every interesting event (imports, mirrors, refusals, tiles given and freed, composes...).
- **First-cause events** (`OLAY` lines): the first memory threshold, D3D error, GPU loss or crash is written the
  moment it happens.
- **PC guard.** The project's own machine froze once when a run filled the whole pagefile. The guard now stops
  a run when either of these holds:
  - free commit stays under 400 MB for 3 samples while the commit limit is **not** growing (a recent
    pagefile growth resets the count);
  - free RAM stays under 50 MB for 5 samples.
- A run report (`report.json`, `report.md`, `heartbeat.log`) per run.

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
├── araclar/             run script, memory probes, x-ray tools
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

- `kosu.sh` sets the Series S profile, turns off the D3D debug layer and presses Enter automatically past the
  first screens.
- It runs inside/outside watchdogs and writes `run_XXXX/` reports and `logs/yr-*.log`.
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
| 1 | Tile-heap cap (off) | blind caps starve streaming | real recycling, release on send, mip-0 trimming |
| 2 | `cb_mirror` | stale copy if a buffer is rewritten after its view | fill at submit / raw SRV / fix allocator alignment |
| 3 | Series S budgets 336 / 1,536 MiB | above the console's own 297 / 1,277 | console sizes for the target set; measure e2's real world peak |
| 3b | PC guard threshold | could stop runs during pagefile growth | done: growth-aware |
| 4 | World performance | open world will be slow | compose (done), AMD patches (done), fewer list cuts, descriptor cache, DXR |

## 14. Roadmap

| Gate | Goal | State |
|---|---|---|
| K0 | Static map of the executable: imports, threads, memory classes | closed |
| K1 | 600 s run without a crash, through the world load | open: 240 s reached |
| — | First 3D world frame through compose | next |
| K7 | One Home for the streaming pool (release on send) | designed, not built |
| — | Budgets back to console size; `cb_mirror` replaced | planned |
| — | World performance: list cuts, descriptor reuse, ray query RT | planned |

## 15. Lineage and licences

- Based on **D33T0X/Native-Runtime** (`orch` at d0d9f15; upstream frozen at f1b20cb on 2026-11-29). That
  project designed the One Home memory model, the home table, the view cache and the pipeline library.
  Valkyrie-Runtime is a private continuation aimed at Series S on a 16 GB / 8 GB machine.
- `crates/xlate` comes from the VIctory shader translator (`victory-shader`, GPL-3.0-or-later) and keeps that
  licence.
- Original code here: `gozlem`, the Series S work (compose, `cb_mirror`, budgets, display-option site), the PC
  guard, CPU patches, the kernel section leak fix, tile-heap cap experiments and the run tooling.
- No game assets, no executable, no SDK headers or documentation are part of this repository.
