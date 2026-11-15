# Gory Matter: the technology, November 2026

For Shane. Measured on master `4d41102` (2026-11-15, 11:50). This was read-only research: no code changed.

**Where the numbers come from.** "git" or "count" means a command I ran on that commit today. "D-nnn" means the decision that measured it (`decisions.md`). Anything marked *estimate* is my own arithmetic and was not measured.

## Summary

- **What it is.** One Rust workspace of four crates (232,684 lines of our own Rust in 244 files), one browser page (10,942 lines, Three.js), a Python trainer, and the Jolt physics engine (C++), kept in the repo with a patch of our own. Everything that moves runs on the server; the page only draws and sends keys. (count)
- **How the pieces talk.** The server steps the world 60 times a second. Each page has one WebSocket: it sends its keys as JSON 30 times a second, and the server sends back a binary snapshot of what moved 30 times a second, plus events as JSON. A small router in front does the blue-green releases, the invite gate and the owner-only stamp.
- **Speed so far.** Four big measured wins:
  - instancing on the page: 31.5 → 7.9 ms a frame at the highway view (D-67);
  - the page skips things lying still: median 16.5 → 8.2 ms a frame (D-166);
  - joins cost a sixth: the welcome went from 8.4 MB to 1.4 MB (D-159);
  - sleep on the server: an idle town's step went from about 12.5 to about 5.5 ms, and awake bodies from 1,365–1,861 to about 92 (D-168).
- **Next for speed.** Nobody has measured the kids' iMacs. A stand-in, Chrome with its CPU slowed 4 times, ran at 14–22 fps at every resolution (D-166). Measure the real machines, then cut the page's CPU work per frame, then shrink the snapshot (30 bytes a pose, against 14 in our replay format).
- **Churn.** 982 commits in 24 days; all but 104 came in the last two weeks. Nearly every feature touches `main.rs` (19,665 lines) and the page: 223 and 198 commits in two weeks. (git)
- **Refactors.** No big file split yet. The big structural changes were: the move from gmgof to Jolt with a draw-only page, our own job pool (D-68), Jolt carried in the repo with a determinism patch (D-160), props as text files (D-127), the network hardening (D-159), and sleep (D-168).
- **Dark magic.** No LLM code exists yet (key 6 now casts spawn and despawn: D-177, merged after this was measured), but half the pieces do: data files with a checker, 90 settings with ranges, an undoable layer over the settings (the court house), and rate-limited commands applied at the next tick. The proposal: a spell is a small, range-checked change to a data file or a setting. The model proposes it outside the fixed step, using a small read-only tool set scoped to what you point at. The game applies it at the next tick as a recorded command and keeps it as a curse that the daily rebuild applies again until someone lifts it.

## 1. What it is made of

### Languages

Our own files, vendor folder left out (count of `git ls-files`, then `wc -l`):

| Kind | Files | Lines |
|---|---|---|
| Rust | 244 | 232,684 |
| HTML (game page, wiki, player) | 4 | 13,560 |
| JavaScript (Node tools) | 25 | 4,646 |
| Python (training, cutting models) | 12 | 4,107 |
| Shell | 38 | 1,949 |
| TOML (data and Cargo) | 123 | 17,280 |
| Markdown (decisions, AGENTS, docs) | 12 | 23,271 |
| Wiki pages | 16 | 846 |

The TOML data is 36 vehicles, 37 things, 9 kits, 31 scenarios and 5 brains. Our own formats: 10 bodies (`.gmbd`, 5.8 MB), 69 motion clips (`.gmcl`, 7.8 MB) and 99 policies (`.gmpl`, binary, 15 MB).

Vendored (`vendor/`, 967 files, 13.6 MB):

| Piece | Language | Lines |
|---|---|---|
| Jolt 5.6, the engine | C++ | 114,110 |
| joltc, its C layer | C/C++ | 15,253 |
| Generated bindings | Rust | 94,295 |
| oxijolt, the binding | Rust | 47,504 (+58,459 tests) |

1,662 files are tracked in all. (count)

### The crates

| Crate | Rust lines | What it does |
|---|---|---|
| `play` | 194,184 (61,386 are tests) | The game server: the city and everything in it, the network, the lab routes. 192 files. |
| `gmat` | 20,486 | The kit: vehicles, things, kits, brains, beam cars, ropes; `gmat check` and `gmat run`. |
| `lab` | 16,224 | The humanoid, its controllers and policies, replays, the job pool, the training environment, the wiki builder. |
| `router` | 1,790 | The blue-green front door, the invite gate, the owner stamp. No dependencies. |

Inside `play`, 93 module files add methods to one big `Game` struct of about 210 fields. `main.rs` holds the struct, the loop, the network and 8,982 lines of tests. (count)

### The page

`crates/play/web/index.html` is one file: 10,942 lines and 762 KB, served as it sits on disk. It loads Three.js r149 from the jsDelivr CDN and fonts from Google. Everything else is inline: the socket client and snapshot decoder, instanced drawing, the dashboards' atlas, and every sound (synthesised with Web Audio; there are no sound files). It has no build step and no npm. (count)

### Jolt, carried in the repo

Cargo's build script compiles Jolt 5.6 from source with CMake and a C++17 compiler: minutes the first time, then cached. Our D-160 change sits at 8 marked places in 5 Jolt files. The Rust binding carries our own additions of +648 and −25 lines over 19 commits: gears by hand, hinge iterations for the spider, tyres and suspension changed while driving, and reading a body's friction and bounds. (git)

### Libraries

Rust: the lock file lists 68 crates, our four included.

| Library | Why |
|---|---|
| oxijolt 1.2 (vendored) | Jolt |
| glam 0.32 | vectors, rotations |
| serde, serde_json | JSON |
| toml 0.9 | the data files (gmat) |
| tungstenite 0.29 | WebSockets (play) |
| flate2 | gzip for the world file (play) |

No async runtime, no web framework, no HTTP client: the page's HTTP is a few lines in `main.rs`.

- **The page:** Three.js r149, nothing else.
- **Training:** PyTorch 2.14 with CUDA, NumPy 2.5 and Pillow, in `train/.venv`.
- **Node tools:** Node 22's built-in WebSocket for the multiplayer check. Playwright and headless Chromium for page checks and films, borrowed from another project's install.
- **Toolchain:** Rust 1.98, edition 2024.

### Platforms

- **The server** is one Linux machine with 12 cores and an RTX 3090. The GPU trains policies and runs the headless page checks; physics never uses it. Each release is a systemd user service.
- **Ways in:** the tailnet (Tailscale) for you and for dev. The public site reaches the router's invite gate through a Cloudflare tunnel (D-114).
- **Clients** are desktop browsers with WebGL2, keyboard and mouse. Your iMac held 60 fps until early November, then dipped to 50 (your words, D-67); later you saw 40–50 fps "even on my fast machine" (D-166). The kids' iMacs have never been measured.
- **There is no native client.** D-01 put native first, but D-16 chose the browser for the first playable, and nothing native has been built since.

## 2. How the pieces talk

```
 pages (game, lab)
    |  WebSocket /ws, HTTP
    v
 router
  - public: invite gate, limits
  - tailnet: stamps your devices
  - hands each connection to the
    current release
    |
    v
 play server (one per release)
  socket threads -> latest input,
                    commands
  loop, 60 a second:
   commands (4 ms at most)
   -> Game::step (~120 calls)
   -> Jolt step (4 threads)
  every 2nd tick: snapshot out
  reads vehicles/ things/ kits/
        policies/ bodies/ clips/
  writes the state folder

 train/ppo.py (GPU)
   <-> lab env server (stdin/out)
   -> .gmpl policy files

 gmat check / run: same library
```

### The fixed step

- **The loop.** One tick is 1/60 s. Each tick takes waiting commands for at most 4 ms, reads each page's latest input, runs `Game::step`, sends snapshots every second tick, then sleeps until the next tick.
- **The step.** `Game::step` makes about 120 calls in a fixed order on one thread, 39 of them hooks for filmed scenes that do nothing in a normal game. Then Jolt steps on our own pool of 4 threads (D-68), with 20 velocity and 4 position iterations and room for 20,000 bodies. The town holds about 8,300–8,700 (D-166).
- **How systems share.** They share the one `Game` struct; nothing is passed as messages. The exception is the event list: `Game::event` has about 100 kinds, feeds the zombies' hearing, and goes to the pages as JSON.
- **Determinism.** No wall clock, outside randomness or unordered iteration in the step (AGENTS.md rule 4). If a step never finishes, the server stops itself and systemd restarts it.

### The socket

**In, page to server.** The input goes 30 times a second as JSON (keys, look, lean, clicks, the wand's charge), along with small messages: a name, orders at terminals, court house changes, a cab pick, reports.
- Each kind of message has its own token bucket; all of them together get 240 at once, then 120 a second.
- Only the latest input is kept and read once a tick; input is never queued (D-159).

**Out, server to page:**

- **The welcome** (JSON), on join. The town and its meshes come separately from `/world/<hash>.json`, gzipped once per world and kept by the browser (D-159).
- **The snapshot** (binary), every second tick: only what moved (2 mm, or 0.004 rad of turn), plus a rolling refresh of each object once in 60 snapshots (D-25).

```
u32 tick
u16 n, then n of:
  u16 object
  f32 x y z, f32 qx qy qz qw
  (30 bytes a pose)
u8 players, each: mode, vehicle,
  eye, feet, yaw, speed, held,
  bite, rpm, gear, steer,
  battery, hands
sun timer
sheets of metal (points in mm)
sections read back from the end:
  wand lines, line shapes,
  blades, wands, engines,
  lasers, robots, flats, wears
```

- **`objs`** (JSON) whenever objects come or go; it carries the events. About 20 other small JSON messages travel the same way.
- **Sizes.** One snapshot was 10.2 kB with 324 poses, and the page decoded it in 0.4 ms (D-166). With one player in the town, a page takes 225–307 kB of snapshots a second (net.rs, measured for D-159).

### Releases, dev and stable

`scripts/deploy.sh` builds `play`, `router` and the wiki, copies the binary, page and data into a release folder, and starts the release as its own service on a free port. Once the new release answers, its port goes into the state folder's `current` file.
- The router sends every new connection to the current release; a game in progress stays on its own build.
- The old build tells its players that a new one is up, and stops a minute after it empties. A build two behind is stopped at once (D-33).
- Dev and stable each have their own folder, ports and router. `--stable` comes only after your playtest (D-122).

### The lab and the settings

The server also answers HTTP: the page, the world file, the lab wiki at `/lab/` (rebuilt at each deploy, D-73), the replay player, and the `/lab/` settings, stats, restart, feedback and reports routes.
- **Settings.** 90 typed rows, each with a default, a range, a unit, its decision, and when it takes hold (at once, for new things, or after a restart).
- **Who changes them.** Anyone can read them; only your tailnet devices can change them, through the router's stamp (D-75).
- **The court house.** Its kiosks let anyone standing at one change some settings live, within their own ranges. The changes sit in an in-memory layer you can undo (D-146).

### Replays and tests

- **Replays.** A replay is a recorded state stream (D-04): 14 bytes per rigid body per frame as 16-bit numbers, meshes once. The lab scenes, `gmat run` and the films all write them, and the lab page plays them with no physics.
- **Tests.** 1,180 Rust tests, 1,052 of them in `play`; 343 are skipped on purpose (measures and films, run by name). The full `play` suite took 3,150 s for 675 tests at D-168. (count)
- **Scenarios.** 31 scenario files, each ending pass, fail or review.
- **The multiplayer check.** `node train/runs/mp/mp.js` runs browsers and a raw socket against a fresh server before each stable deploy (D-161).
- **Something weird.** That button sends the last 30 s of what the pages were sent: a flight recorder (D-76).

### Training

`train/ppo.py` (PyTorch, on the GPU) starts `lab`'s environment server and talks to it in binary over stdin and stdout. The server runs many headless worlds side by side, one per thread. A finished policy is a small `.gmpl` network that the game runs as plain `f32` loops, so every machine gets the same answer (lab/policy.rs). `train/body.py` cuts the bodies from open models; `train/retarget.py` retargets the clips from CMU motion capture.

### gmat, the kit

`gmat check FILE` lists every problem in a vehicle, thing or scenario file. It refuses unknown keys and names the key in each problem. A thing is also built, dropped from 2 m and timed. `gmat run` runs scenarios headless and records them. The game reads the same files through the same library: vehicles at each spawn, things when they spawn (read again if the file changed), and kits when a terminal opens. A thing file, shortened (D-127):

```toml
name = "booth"
material = "metal"
mass = 300

[[part]]
id = "box"
size = [0.9, 2.15, 0.9]
at = [0, 1.075, 0]

[[joint]]
kind = "weld"
part = "box"
to = "world"
breaks = 25000

[[behaviour]]
kind = "lamp"
```

## 3. Performance so far

Server numbers are CPU time per step unless marked "wall". The machine is shared (its load ran 14–79 on 12 cores during these runs), so wall time is unreliable. Page numbers are main-thread CPU per frame, measured in headless Chrome on the 3090.

| When | Problem | Fix | Before → after |
|---|---|---|---|
| Oct 23 (D-02) | Picking the engine | Jolt spike | 100 humanoids (1,400 bodies) in 0.43 ms a step |
| Nov 1 (D-25) | Every pose sent | Only what moved | 885 → 120 kB/s a player |
| Nov 3 (D-67) | One draw call per moving part | Instancing | Highway view: 2,875 → 292 draws, 31.5 → 7.9 ms |
| Nov 3 (D-68) | Step hung about once in 2 days | Our own job pool | No hangs, no cost (wall 5.39 vs 5.37–5.65 ms) |
| Nov 4 (D-89) | Smart zombies' planning | Work capped per tick | 0.1 ms on average, about 4 ms at most |
| Nov 7 (D-127) | Props moved to files | Read at spawn only | Wall step 4.54 → 4.60 ms; town built 9.5 → 14.4 ms, once |
| Nov 12 (D-159) | 8.4 MB welcome built on the game thread | Cached, gzipped world file | 1.40 MB plus a 1.17 MB file; join 335 → 126 ms |
| Nov 12 (D-159) | 3,000 orders stalled the step 10.6 s | Buckets, bounded queue | 1 car built, connection closed |
| Nov 12 (D-160) | Body ids decided contact order | Order by creation | No cost: 10.3–11.7 vs 10.4–10.7 ms |
| Nov 12 (D-166) | Page re-posed ~3,950 still things every frame | Still things skipped | 16.5 → 8.2 ms median |
| Nov 14 (D-166) | Buffers sent whole every frame | Changed stretches only | 786–1,110 → 55–232 kB a frame |
| Nov 14 (D-166) | Cabs at their ranks never slept | Let them sleep | 10.74 → 9.74 ms |
| Nov 14 (D-168) | ~1,000 awake bodies were parked cars | Parked cars, idle trucks sleep | Idle step 12.3–13.7 → 8.5–11.4 ms |
| Nov 15 (D-168) | Zombies, cabs, jeeps, pieces awake in an empty town | Sleep when nobody is near | 8.6–9.3 → 5.4–6.4 ms; awake 273–514 → 92–149 |

What the table doesn't show:
- **Players are cheap.** One to six simulated players kept the step at 6.8–8.3 ms (D-67).
- **The page has its own clock.** A slow server shows up as things stopping and jumping, not as a lower frame rate (D-166).
- **The kids' iMacs are still open.** With Chrome's CPU slowed 4 times, the page ran 14–22 fps at every resolution, at 40–61 ms a frame (D-166). A lower resolution can't help a slow CPU.
- **The 5.5 ms is an empty town.** A step with players among the zombies hasn't been measured since D-168.

## 4. Where to look next

Ranked by what each buys for the effort.

1. **Measure the kids' iMacs.** Every page decision so far was measured on the 3090. Add a small frame report (frame time, the page's own loops, draw calls, GPU time) that rides the existing feedback path, so any player's machine can report itself. It's cheap, and it settles whether item 2 or item 3 matters more.
2. **The page's CPU on slow machines.** What's left of the frame is Three.js's render (about 4 ms on the fast machine), the batches (about 1.5 ms) and the page's own loops (D-166). Options:
   - skip what's out of view or far away (D-166's option 4, never built);
   - simpler models for far vehicles (LOD);
   - a newer Three.js (r149 is more than twenty releases old; newer ones can upload several changed stretches of a buffer each frame, the change D-166 had to take back out).
3. **The snapshot's size.** A pose is 30 bytes as `f32`; the replay format stores one in 14 (D-04). At 225–307 kB a second each, 24 players would need roughly 5–7 MB/s out of the home line, and quantising would about halve it (both *estimates*). It matters for the public site and for the kids at home.
4. **The step with players in it.** Measure it, and log each system's time every 30 seconds (gmgof showed these on F2). The budget is 16.7 ms. If the step climbs back up, the next lever is running independent creatures side by side (step 4 of gmgof's D-214).
5. **The development loop.** The full suite takes about 50 minutes (D-168), the machine is shared with building agents and the live game, and chaotic scenes like the plow street pass or fail on the last decimal. Run a fast set on every change, the full suite before merges and at night, and timing runs in a quiet window.
6. **The two hot files.** Almost every branch touches `main.rs` (39 film hooks in the step) and the one-file page: 223 and 198 commits in two weeks, 408 merges in all. Splitting the page into modules (it still needs no build step), moving `main.rs`'s 8,982 lines of tests into their own files, and putting the film hooks behind one list would all cut merge and review time.
7. **Finish "things as data".** Guns, creatures' numbers and buildings are still Rust (the leftovers plan). Dark magic, the daily city and the wiki's spec pages all need them as files.
8. **Small upkeep.**
   - Serve Three.js and the fonts from the game, so the public site depends on no third party.
   - Give the repo its own Playwright instead of borrowing another project's.
   - Finish D-160's last id sort (`roadkill.rs`).

## 5. Where the code changes

### Commits

982 commits on master from 2026-10-23 to 2026-11-15: 574 changes and 408 merges. Each feature gets its own branch and worktree, and 135 worktrees exist. Every commit carries your name; agents write them. (git)

| Week | Commits |
|---|---|
| Oct 23–25 | 21 |
| Oct 26 – Nov 1 | 123 |
| Nov 2–8 | 478 |
| Nov 9–15 (to noon) | 360 |

The busiest day was Nov 12, with 183; Nov 9 had none. 878 of the 982 commits came in the last two weeks, so "all history" and "the last two weeks" look nearly the same below. The same 24 days produced 175 decisions.

Our Rust in `crates/`, at the end of each day (git):

| Date | Lines | play files | main.rs |
|---|---|---|---|
| Oct 31 | 19,192 | 2 | 2,204 |
| Nov 2 | 46,333 | 9 | 14,713 |
| Nov 4 | 95,644 | 54 | 16,728 |
| Nov 8 | 159,421 | 125 | 18,338 |
| Nov 12 | 205,126 | 170 | 19,303 |
| Nov 15 | 232,684 | 192 | 19,665 |

### Churn by directory

Lines added plus lines deleted (`git log --numstat`, merges left out):

| Directory | All history | Last 2 weeks |
|---|---|---|
| crates/play (modules, main.rs) | 152,682 | 146,697 |
| crates/play/src/tests | 63,956 | 63,956 |
| decisions.md | 20,815 | 20,314 |
| crates/gmat | 20,808 | 17,665 |
| crates/play/src/city | 18,866 | 18,866 |
| crates/lab | 18,418 | 5,819 |
| vehicles/ | 16,521 | 15,922 |
| crates/play/web (page) | 16,122 | 14,442 |
| bodies/ (data) | 437,072 | 3,384 |
| vendor/ | 365,097 | 365,097 |

The bodies figure is October's model cutting; the vendor figure is the two vendorings.

### Churn by file

Commits touching each file:

| File | All | 2 weeks |
|---|---|---|
| decisions.md | 375 | 350 |
| play/src/main.rs | 237 | 223 |
| play/web/index.html | 211 | 198 |
| AGENTS.md | 130 | 100 |
| wiki/pages/vehicles.wiki | 82 | 82 |
| play/src/city.rs | 64 | 58 |
| vehicles/README.md | 56 | 53 |
| gmat/src/vehicle.rs | 53 | 49 |
| play/src/settings.rs | 40 | 40 |
| play/src/seats.rs | 37 | 37 |
| play/src/guns.rs | 35 | 35 |

The pattern: each feature adds a module of its own, then touches the same four shared files. AGENTS.md, which every agent reads first, is now 903 lines.

### The biggest files

| File | Lines |
|---|---|
| decisions.md | 20,096 |
| play/src/main.rs | 19,665 |
| play/web/index.html | 10,942 |
| gmat/src/vehicle.rs | 5,225 |
| play/src/city.rs | 5,109 |
| play/src/tests/sleep.rs | 3,528 |
| gmat/src/beam.rs | 3,516 |
| play/src/grapple.rs | 3,088 |
| play/src/guns.rs | 2,929 |
| play/src/smart.rs | 2,675 |

## 6. Big refactors

1. **gmgof to gorymatter** (Oct 23; gmgof's D-215, then D-01 and D-02).
   - *Before:* gmgof ran from Aug 25 to Oct 23 (303 commits, 63,640 lines of Rust). It used rapier physics on an axum/tokio server, a Rust client compiled to WebAssembly that drew with WebGPU and also stepped physics for whatever it mirrored, and creature minds written as QuickJS scripts. Its last refactors were a performance programme (D-214: instancing, no mirrored stepping, creatures in parallel) and splitting `world.rs` into twelve modules.
   - *After:* gorymatter started over with Jolt, a page that never runs physics, and creatures that are ragdolls driven by learned policies.
   - *Cost:* a restart. 8 of gmgof's 39 features came over unchanged (D-17).
   - *Bought:* 1,400 bodies in 0.43 ms with the same result on any number of threads, ragdolls on motors, real vehicles, and a simpler client.
2. **Our own job pool** (Nov 3, D-68). Jolt's thread pool could end a step early while a soft body was awake, and the live server once sat stuck for seven hours. Replacing the pool cost nothing measurable, and no step has hung since.
3. **Carrying oxijolt** (from Nov 1). The game needed gears by hand, hinge iterations, tyres and suspension from the Rust binding. That means 273 files to carry; in return the game has features the upstream binding doesn't.
4. **Patching Jolt itself** (Nov 12, D-160). Jolt sorted contacts by body id, a slot number that every earlier body shifts, so adding a box anywhere could flip a test. Now contacts are ordered by when each body was made.
   - *Cost:* building Jolt from source, 694 more files, four tests whose last digits moved with the compiler, and future Jolt upgrades to merge ourselves.
   - *Bought:* the flaky tests' root cause is gone, proven bit for bit with 0, 41, 42, 43 and 50 extra bodies, at no measurable cost to the step.
5. **Props as text files** (Nov 7, D-127). Constants became files in `things/`, and seven towns were checked prop by prop against prints taken before the change. It costs 5 ms once at start. It bought the base for dark magic, wiki pages made from the files, and a checker.
6. **The network hardened** (Nov 12, D-159). A thread per socket, a bucket per message kind, a bounded command queue, an outbox per player that drops snapshots for a page that falls behind, and the world sent once as a cached file. Floods can no longer stop the step, and joins cost a sixth.
7. **Rest and sleep** (Nov 12–15, D-166 and D-168). The page and the server both stop working on what isn't moving.
   - *Cost:* anything that acts without a force must now wake what it touches (AGENTS.md's bold rule), and three tests had to follow cut-off pieces into the solid bodies they now become.
   - *Bought:* half the page's frame, and less than half the idle step.

**Splitting big files:** none in gorymatter yet. The habit since the start is a new module per feature (`play` went from 2 files to 192), but `main.rs` still grew to 19,665 lines. The largest deletions in the history are data, not code: 78,826 lines when the bodies were cut back to three (D-13).

## 7. Dark magic and LLM/MCP at run time

### What you have decided

- **D-14** (Oct 28): "everything is a text file an LLM can write and a command can check and try". The LLM is never inside the fixed step; its intents become commands applied at the next tick and recorded like player input.
- **D-19 and D-23:** dark magic is a spell everyone has. Key 6: "point at something (a zombie), tell the agent what to do with it, and the spell comes out of the wand and makes it happen."
- **D-124** (Nov 7): "you can use the local qwen ... for some initial and routine testing, i have claude api credits too. it'll be just me." Cast with number keys, plus a proof of concept of drawing wand shapes.
- **D-127:** "dark magic (an LLM pointed at a thing) edits files, not code."
- **Nov 14:**
  - no restrictions beyond the public site's invite code;
  - a change is a curse that survives the daily rebuild until someone lifts it, and a complete regen wipes everything;
  - spells cover spawning, despawning, dark-magic editing and fire;
  - one wand carries every power (D-169).

Nov 14 widens D-124's "it'll be just me" to everyone with the invite. That changes the cost, not the design; it's question 1 below.

### What exists today

There's no LLM or MCP code in gorymatter (`dark.rs` is the light map), and the MCP tools in your Claude setup belong to gmgof. Many of the pieces are there, though:

| Piece | State |
|---|---|
| Data files: vehicles, things, kits, brains | Exists (D-14, D-127, D-158) |
| 90 settings with ranges and "takes hold when" | Exists (D-75) |
| A live layer over the settings, with undo | Exists: the court house (D-146) |
| `gmat check`, with a drop test for things | Exists; misses kits and brains |
| A changed file read again at the next spawn | Exists |
| Commands applied at the next tick, bounded | Exists (D-159) |
| Rate buckets per player; caps of 120 bodies each, 300 in all | Exists (D-159) |
| Key 6, one wand, spawn and despawn spells | Built since (D-177, below) |
| Sensible ranges per field in vehicle and thing files | Missing: the checks only say "positive" |
| Commands recorded like input (D-14) | Missing (D-127, "Not yet") |
| A curse layer that persists | Missing |
| Respawning a placed thing from its file | Missing (noted in D-127) |
| Guns, creatures' numbers, buildings as data | Missing |
| The daily city rebuild | In progress (D-176, named in D-177) |
| An LLM client, tools, an MCP server | Missing |

**Since this was measured.** Master gained D-177 after `4d41102`. Key 6 is now the spell wand: a list of spells on screen, spawn (13 things and the vehicles, read from the data files) and despawn, ten of each per player, and at most one cast every half second. Dark magic and fire sit in the list, greyed out as "later". D-177 also names a daily change (D-176, not on master yet) whose pinned things are meant as the hook for curses. So the wand, the aiming and the caps this proposal leans on now exist; the rest of the table stands.

### The proposed shape

**The idea:** a spell is a small, checked change to data, never to code: one field in the target's file, or one setting. The model can only *propose* the change. Ordinary, deterministic Rust decides whether it happens.

**What the model sees.** Only a bundle the game packs when you cast, scoped to what you point at:
- your spell's words;
- the target: its kind, its file name, a few live facts (mass, speed, state), and any curses already on it;
- its file, and the fields it may change, each with a range, a unit and when it takes hold;
- the settings in the target's group (for a spider, the Spider group);
- the rules: what a curse is, the caps, and the answer format.

**What it can call.** Four read tools and one write tool, all answered from the bundle, so nothing reaches into the step:

| Tool | What it does |
|---|---|
| `look` | the target's facts and curses |
| `read_file` | its file, as TOML |
| `fields` | what may change, with ranges |
| `settings` | its group's settings |
| `propose` | a list of {field, value} plus one line of words; answers "ok" or lists the problems (3 tries) |

Spawn and despawn already exist as spells (D-177); the model could call them later under the same caps, along with `lift`. The same tools can also run as a real MCP server (`gmat mcp`) during development, so you or an agent in Claude Code can try spells against the files. gmgof's MCP room is the precedent.

**A cast, step by step:**

```
1 wand on key 6; aim; type
2 page -> {cast: words, aimed}
  through its own bucket
3 game, inside its tick: find
  the target, pack the bundle,
  hand it to the caster; the
  wand glows. Nothing waits.
4 caster (own process, outside
  the step): model + tools,
  about 20 s at most
5 checks: scope, ranges, caps,
  gmat check on the changed
  file, a drop test for a thing
6 caster -> game: curse command
7 game checks again, applies it
  at the next tick, records it,
  writes the curse file; the
  spell flies, one line said
```

- **The caster** is its own small service beside the release, holding the API key in its own environment, never in the page or the game. Python fits: Anthropic's official SDK for Claude, and darkoak's existing endpoint for Qwen. The game needs no new dependency.
- **The game never trusts the caster.** It repeats the scope and range checks before applying anything.
- **Determinism holds.** The answer is recorded as a command; a replay applies the record again and never asks the model.

**Curses**

- A curse is a record in the state folder: who, when, the words, the model, the scope, the change, and whether it has been lifted.
- There are three scopes:
  1. *A kind* ("every booth is twice as heavy"): a layer over its file, which survives any daily rebuild by nature.
  2. *A setting* ("zombies hear twice as far"): the court house's layer, made to persist, within the row's range.
  3. *One thing* ("this zombie"): lasts as long as that thing. Since blocks may move each day, only named places (the hospital, the court house, the track) could carry one through a rebuild. Your call.
- Wherever the game reads a file today, it would read the file with active curses on top. The next spawn, the next daily rebuild and the next restart all see the curse.
- **Lifting:** a counter-spell at the cursed thing, the court house's list, or your settings page. A complete regen archives the curse file and starts with none.

**Safe**

- **No code:** no Lua, no shell, no network, no file writes. Only proposals, and only to the validator.
- **Scope:** a spell cast at a booth can't touch the police car's file.
- **Caps:**
  - a range for each field, written into the file formats like the settings rows;
  - a few fields per spell, and a limit on how far a value may move;
  - a cap on active curses;
  - D-159's limits on bodies players make.
- **Prompt injection:** your spell's words are the only instructions. Everything else the model reads, such as a player's name or the words of another player's curse, is marked as data. The model's reply to players is shown as plain text, never markup.
- **Rate:** a casting bucket per player: one spell every few seconds, and a number per day.

**Cheap**

- The fixed part (rules, tools, format) goes first in every request and is cached; only the bundle and the words change.
- *Estimate, not measured:* about 8,000 tokens in and 1,500 out per spell. At Claude Opus 5.5's list prices ($4 per million in, $20 per million out), that's about 4–6 cents a spell, or $4–6 for 100 spells a day. Claude Haiku 5.5 ($0.10 in, $0.50 out) would be roughly 40 times cheaper. The model is your choice.
- **Guards:** a daily budget at which the caster stops, a time limit per spell (a late spell fizzles), Qwen for trials and scenario tests, and recorded answers replayed in tests, so the test suite spends nothing.
- **Qwen's cost:** it's free in money but needs a GPU. If it shares the 3090 with overnight training, spells and training will compete.

### A staged plan

1. **Curses without an LLM** (medium). The curse layer and file, {field, value} changes, field ranges and their checks in `gmat`, a recorded command applied at the next tick, lifting, and a list at the court house, all driven by spells typed on the lab page. D-14's recording starts here.
2. **The tools and `gmat mcp`** (small to medium). Try spells from Claude Code at development time, and tune the prompts and ranges on real attempts.
3. **The caster on dev, Qwen, you alone** (medium). Dark magic's row in D-177's spell list, a text box, the wand's glow: D-124's routine testing.
4. **Claude for real spells, then the invite** (small). Turn on the budget, buckets and logs. After your playtest, open it on stable to everyone with the invite.
5. **More things to curse** (large). Guns, creatures' numbers and joints as files; respawning placed things; the wand-shape trial (question 4 of D-124).
6. **The daily city, and spells that make things** (large). The daily rebuild (D-176) applies curses again; fire, and spells where the model uses spawn and despawn, all under caps.

### Questions for you

1. Who casts: everyone with the invite (Nov 14), or you alone first (D-124)? And should there be a daily spending cap?
2. Does a restart or a deploy count as a "complete regen" that wipes curses, or only a full rebuild of the city?
3. Can a curse sit on one thing ("this zombie"), or only on kinds and settings?
4. Who may lift a curse: anyone, its caster, or only you?
5. Which model for real spells: Opus (the best), Sonnet, or Haiku (the cheapest)?

## 8. Glossary

- **Blue-green release:** start the new build beside the old one, send new players to the new one, and retire the old one once it's empty.
- **CharacterVirtual:** Jolt's player character: a capsule moved by setting its speed and sweeping it through the world, not a body pushed by forces. Your walking body is one; since D-170 they collide with each other.
- **Crate:** a Rust package. Ours are play, gmat, lab and router.
- **Determinism:** the same inputs give the same result, to the last bit.
- **Draw call, instancing:** a draw call is one request to the GPU; instancing draws many copies of a shape in a single call.
- **Fixed step:** the simulation advances in equal slices of 1/60 s whatever the clock says, so the same inputs give the same world.
- **Jolt:** the open-source C++ physics engine used by Horizon Forbidden West and Death Stranding 2. oxijolt is its Rust binding.
- **MCP:** Model Context Protocol, a standard way to offer an LLM a set of tools.
- **Policy (`.gmpl`):** the small neural network a learned body runs to set its muscles' targets, trained with PPO.
- **Prompt injection:** text the model reads that tries to give it orders.
- **Sleeping:** Jolt skips bodies at rest until something touches them.
- **Snapshot:** the server's message telling a page where things are now. Ours sends only what moved.
- **Tailnet:** your private Tailscale network.
- **Token:** the unit an LLM reads and bills in, roughly three quarters of a word.
- **Worktree:** a second checkout of the repo on its own branch, so agents can work side by side.
