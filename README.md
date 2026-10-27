# gorymatter

An LLM-first creation kit for physics sandbox games and mini games. Native first, Jolt
physics, everything that moves is driven by force and contact. Read `AGENTS.md` first and
`decisions.md` before design work.

## The lab

Headless scenes that measure what the engine does and record what they did:

```
cargo run --release -p lab -- stand        # a motor-driven humanoid stands and is shoved
cargo run --release -p lab -- step         # the spike's scripted climb attempt
cargo run --release -p lab -- climb        # the closed-loop climb (docs/climb.md); `climb sweep`, `climb key=value`
cargo run --release -p lab -- soft         # node-and-beam cubes as soft bodies
cargo run --release -p lab -- glue         # a slab wall on breakable welds, hit by a ball
cargo run --release -p lab -- determinism  # the same horde on different thread counts
cargo run --release -p lab -- horde        # a hundred driven ragdolls, timed
cargo run --release -p lab -- all
cargo run --release -p lab -- demo         # records demo/replays for the player
cargo run --release -p lab -- learn        # the learned body: widths, determinism, rate on one thread
cargo run --release -p lab -- policy FILE [stand|climb|walk]  # a trained policy on its task's tests
cargo run --release -p lab -- track [stand|walk]  # a reference clip alone, nobody correcting it
LAB_CLIP=clips/walk.gmcl cargo run --release -p lab -- track walk   # a recorded clip instead of the procedural one
```

`demo/player/index.html` plays the replays; serve `demo/player` and `demo/replays` from one
directory (the player fetches `manifest.json` and the `.txt` copies beside it).

## Training (docs/learned-motion.md)

```
cargo build --release -p lab --bins                         # the lab and the env server
cargo run --release -p lab --bin env -- --bench 5           # environments a second across the cores
python3 -m venv train/.venv && train/.venv/bin/pip install torch numpy
train/.venv/bin/python train/ppo.py --task stand --minutes 60   # writes train/runs/<task>-<stamp>/latest.gmpl
train/.venv/bin/python train/ppo.py --task walk --mode track --log-std -1.2   # a clip with a learned correction (D-10)
train/.venv/bin/python train/select.py train/runs/<run> [stand|climb|walk]    # every snapshot on its task's tests
train/.venv/bin/python train/retarget.py 07.asf 07_01.amc --cycle --out clips/walk-07_01.gmcl   # CMU motion capture onto the body
train/.venv/bin/python train/ppo.py --task walk --mode track --log-std -1.2 --motion clips/walk-07_01.gmcl --share 0.5   # track a recording
```

`policies/` holds the shipped policies; the demo records `stand.gmpl` on the shove ladder,
`climb.gmpl` on the step, `walk.gmpl` beside the procedural walk it tracks and
`walk-human.gmpl` beside the recorded one. `clips/` holds the recorded clips (`clips/README.md`:
the source, the licence, the trials).

`docs/jolt-spike.md` is the engine decision's evidence; `docs/climb.md` is where the step
climb stands by hand; `docs/learned-motion.md` is the learned controller.
