# AGENTS.md — rules for anyone working in Valkyrie-Runtime

Binding for every agent (Claude, Codex, Gemini, others) and every human. Read this file first, then `HANDOFF.md`.

## 1. Start of a session (always, in this order)

1. Read `HANDOFF.md`: current state, the exact next step, how to verify it.
2. Read `GECICI_YAMALAR.md`: the temporary patches. Do not report anything as "working" without checking that
   it does not rest on one of them silently.
3. Skim the newest file in `docs/handoffs/` and the last 10 commits (`git log --oneline -10`).
4. If you will build or run: read `docs/RUNNING.md`.
5. **Search for prior art before building anything.** This is not a solo project: many runtimes for this title
   family exist and hold most answers. Check the local clones (read only) under `C:\CLLL\.calisma\`:
   - `victory*`, `vw-runtime`, `vw-*`
   - `alfred-source-audit`, `trustno1-src`, `leonida*`
   - `native-runtime`, `native-runtime-notes`
   - **`foxhound`** (readmet3xt-lab/foxhound, important): a VIctory fork that plays the world on RTX. It has a
     Series S profile with a VRAM limit and on-demand texture detail.
   - **`kelvaroq`** (stellarr-studio/kelvaroq, important, 01.12): VIctory/victory-fork + public patch set
     (`native/patches/0001-0064`), prologue ~10 fps at 4K on RTX 5080. Its new memory layer ("the game's
     memory moves to the GPU, only CPU-touched pages move") is not public yet; `0063-uma.patch` holds the
     in-place pool path. Notes that matter to us: opening a section as a GPU heap charges the whole section to
     shared GPU memory (they bound it with 64 MiB slabs); a GPU heap keeps a section's commit alive after
     every CPU view and handle are gone; one PC command list per game list cut driver command memory from GB to MB.
     Read via `gh api`, read-only.
   - **`vktory`** (vktory6/VKtory, important): a VIctory fork on Linux + AMD with a direct Vulkan backend. Its
     `umem` makes all title memory GPU memory at the title's addresses (full One Home). Not portable to Windows,
     but read its `docs/learnings/` and `docs/ROADMAP.md` for principles and measured fixes.

   Then check GitHub forks. Reuse and adapt (licence-compatible), and name the source in the commit.

## 2. End of a session (or when your limit is near)

Do these **before** you run out. A half-finished change with a good handoff is worth more than a finished change
nobody can continue.

1. Commit what compiles, even if unfinished, on the current branch. Put `WIP:` in the message if it is not done.
2. Rewrite `HANDOFF.md` (template inside it): state, next step, verification command, open risks.
3. Add `docs/handoffs/YYYY-MM-DD-<agent>-<topic>.md` covering:
   - what you tried;
   - numbers you measured, with run ids;
   - what failed and why;
   - what you would do next.
4. If you added or changed a temporary bridge: update `GECICI_YAMALAR.md` in the same commit.
5. If you made an architectural decision: add it to `docs/DECISIONS.md`.

## 3. Evidence rules

- Never write "works", "fixed" or "done" for something you did not see. Name the run id, counter or log line.
- Keep proven facts and guesses apart in `STATUS.md` and handoffs (sections "Proven" and "Not proven").
- One variable per run. A run that changes two things proves nothing.
- Look at the frame (still image) before believing any number about rendering.
- A temporary patch is closed only with evidence (run id + commit), and its row is never deleted.

## 4. Safety and machine rules

- **One heavy job at a time**: one build or one game run. Never both.
- The owner uses the PC during runs. Expect noise; never ask them to stop using it.
- Do not change system settings (pagefile, drivers, power plans). Propose them to the owner.
- No downloads without the owner's explicit permission.
- Never read or print passwords, tokens or webhook URLs. Never commit secrets.
- Do not touch AMD CPU patch entries (`sites/host.cpu.patches.txt`) unless the task is about them.

## 5. Repository rules

- **No game files, executables, SDK headers or SDK documentation** in this repository, ever. `sites/` holds RVAs,
  hashes and small constant tables only.
- Commit message format: `<area>: <what changed> (<evidence>)`. Areas: `mem`, `stream`, `gfx`, `shader`,
  `xlate`, `rt`, `host`, `sys`, `gozlem`, `tools`, `docs`.
- **No co-author or tool attribution lines** in commits or PRs.
- No force-push to `main`. Larger experiments go on a branch named `exp/<topic>`.
- Every new runtime switch is an environment variable `VICTORY_<NAME>`:
  - its default goes in `docs/RUNNING.md`;
  - every bridge must be reversible by a switch.
- Rust: `cargo build --offline --profile diag -p app` must pass before a commit. Python tools: `python -m py_compile`.

## 6. Style of code

- Follow the surrounding code: counters (`host::Counter`), `host::log!`, `host::stop!` for unwritten paths.
- Comments say *why*. Measured numbers go in comments with their run id.
- Turkish or English comments are both fine. Documentation meant for outside readers (README, docs/) is English.

## 7. Where things are

| Need | File |
|---|---|
| Current state and next step | `HANDOFF.md` |
| Dated proven facts | `STATUS.md` |
| Temporary bridges | `GECICI_YAMALAR.md` |
| Why something is built the way it is | `docs/DECISIONS.md` |
| Build, run, switches | `docs/RUNNING.md` |
| Architecture | `README.md` §4–§6, `docs/diagrams/architecture.svg` |
| Session history | `docs/handoffs/` |
