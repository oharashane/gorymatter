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
LAB_BODY=bodies/ps2-man.gmbd cargo run --release -p lab -- track walk   # on a body cut from a model instead of the capsule man
cargo run --release -p lab -- demo legacy  # the earlier demos (capsule man, horde, wall, beams) instead of the bodies
```

`demo/player/index.html` plays the replays; serve `demo/player` and `demo/replays` from one
directory (the player fetches `manifest.json` and the `.txt` copies beside it).
On the game server `/lab/` is the lab's wiki (`demo/wiki`, D-73), made from the repo by
`cargo run --release -p lab --bin wiki`; the player is its Replays page.

## Training (docs/learned-motion.md)

```
cargo build --release -p lab --bins                         # the lab and the env server
cargo run --release -p lab --bin env -- --bench 5           # environments a second across the cores
python3 -m venv train/.venv && train/.venv/bin/pip install torch numpy pillow
train/.venv/bin/python train/ppo.py --task stand --minutes 60   # writes train/runs/<task>-<stamp>/latest.gmpl
train/.venv/bin/python train/ppo.py --task walk --mode track --log-std -1.2   # a clip with a learned correction (D-10)
train/.venv/bin/python train/select.py train/runs/<run> [stand|climb|walk]    # every snapshot on its task's tests
train/.venv/bin/python train/retarget.py 07.asf 07_01.amc --cycle --out clips/walk-07_01.gmcl   # CMU motion capture onto the body
train/.venv/bin/python train/ppo.py --task walk --mode track --log-std -1.2 --motion clips/walk-07_01.gmcl --share 0.5   # track a recording
train/.venv/bin/python -I train/body.py model.fbx --out bodies/name.gmbd --height 1.8 --preview name.png   # a rigged model into fourteen physical parts; also .glb and GoldSrc .mdl, and bodies/cuts.sh has every cut
train/.venv/bin/python train/ppo.py --task walk --mode track --log-std -1.2 --motion clips/walk-16_15.gmcl --body bodies/name.gmbd   # train that body
```

`bodies/` holds the bodies cut from models (`bodies/README.md`: the models, the authors,
the licences); the capsule man is built in. `policies/<body>/walk*.gmpl` are the walkers
trained on each body, and the demo records every body dropped, walking to a clip alone, and
under each of its walkers; `policies/capsule/` keeps the capsule man's walkers for reference
(`lab demo legacy`), `stand.gmpl` and `climb.gmpl` are his too. `clips/` holds the recorded
clips (`clips/README.md`: the source, the licence, the trials).

`docs/jolt-spike.md` is the engine decision's evidence; `docs/climb.md` is where the step
climb stands by hand; `docs/learned-motion.md` is the learned controller.

## Licence

The code is licensed under MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`). The owner's
own art, levels, bodies, models and sounds are all rights reserved unless a notice says
otherwise; third-party code and assets keep their own licences. See `LICENSE.md` and
`THIRD_PARTY_NOTICES.md`.
