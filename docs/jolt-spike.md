# The Jolt spike: findings

2026-10-23. Three days were budgeted; this took one. The question was whether Jolt Physics,
reached from Rust through the `oxijolt` crate, carries what the new game needs before a repo is
committed to it. The short answer is yes, with two things to design around and one thing the
engine cannot do for us.

Everything here ran headless on the game's machine (12 logical cores, release build), 60 Hz steps. The
code is in this repository; `cargo run --release -- all` reproduces it.

## The verdict

**Go.** The binding builds on the first try, covers ragdolls, motors, soft bodies, constraint
force readouts and save/restore, is deterministic across thread counts, and a hundred driven
humanoids cost under half a millisecond a tick. The controller work, not the engine, is where
the climbing problem lives, and that is what the learned-motion track exists for.

## What was built

A 14-part humanoid: oxijolt's 12-capsule test body (pelvis, abdomen, chest, head, two-part arms
and legs, 80 kg) plus two box feet on swing-twist ankles. Every joint has a position motor with
a torque limit, roughly human: hips 300 N·m, knees 250, ankles 140, trunk 200, shoulders 60,
elbows 40, neck 25. Nothing holds the body up except those motors, joint limits and ground
contact. A small controller aims the motors at a standing pose in the body's heading frame and
leans the legs against the feet when the centre of mass drifts: the ankle strategy.

Five scenes:

1. **stand**: the humanoid stands, then takes chest shoves of 30 to 240 N·s.
2. **step**: it tries to climb a 25 cm step by lifting a foot onto it and pushing.
3. **soft**: a 1 m node-and-beam cube (125 nodes, 1,036 beams) as a Jolt soft body.
4. **glue**: a wall of 24 concrete slabs on 44 welds that break when the solver reports more
   force than they hold, hit by a cannonball.
5. **horde**: 50, 100 and 200 driven humanoids, shoved so they fall and pile, timed; and the
   same scene twice on different thread counts, compared bit for bit.

## Results

### Standing and shoves

The humanoid stands on its own indefinitely. It survives a 30 N·s forward shove and falls to
60 N·s backward. The heel is 7 cm behind the ankle, so backward is the weak direction for an
ankle-only strategy, and anything past that needs a step, which this controller does not take.
That is the expected limit of a hand-written balance loop, not of the solver.

Two things had to be found on the way, both worth knowing for the real build:

- **Jolt's frequency-mode motor springs are too soft to stand on.** The stiffness Jolt derives
  from a frequency scales with the part's own inertia, not the body the part carries, so a 5 Hz
  knee drooped 12 degrees under a 2 kg arm and the whole body folded in two seconds. Giving every
  motor an explicit stiffness (2,000 to 3,000 N·m/rad on the legs and trunk) fixed it. The
  torque limit then does the muscle's job: the spring is stiff within a few degrees and the limit
  caps what it can pull.
- **Aim each joint at the relative rotation between its two parts' desired orientations.** An
  earlier controller aimed each joint from where the parent actually was, so every part chased
  the world on its own. That never rights the pelvis, which no joint owns, and the body toppled
  every time. Targets expressed in the heading frame also stop the hips and ankles fighting
  their twist limits as the body turns.

### Climbing the step

Not achieved. The body does everything the script asks: it shifts weight to the right foot,
lifts the left foot 31 cm, reaches it 50 cm forward and holds it 2 cm above the step. Then
the plant sends it backward: straightening a leg whose foot is ahead of the body pushes the
body away from that foot, the foot slides back off the step edge, and it sits down. Starting
with the foot already planted on the step and straightening the leg does the same.

The reason is the controller, not the physics. Climbing needs the centre of mass brought over
the step foot before that leg pushes, and a foot that is placed where it is aimed and kept
there, which means closed-loop foot placement and a mass plan, not a fixed sequence of poses.
That is the learned-motion track's job, and this spike says the body it would train on is sound:
stiff enough to hold a pose under load, torque-limited like a muscle, and cheap.

### Soft bodies

A node-and-beam cube of the kind a BeamNG-style car body is made of, with beams along the axes
and both diagonals, as one Jolt soft body:

| | result |
|---|---|
| step cost, one cube | 0.09 ms |
| 40 cubes, 4 workers | 0.55 ms p50 |
| dropped on a slab edge from 2.5 m | tumbles off, no penetration, recovers its shape |
| squash under a 40 kg block, rubbery (1e-4 m/N) | 6 cm, carries the block |

**The thing to design around:** Jolt soft bodies collide through their vertices only. A 40 kg
block dropped from 2 m fell straight through a stiff cube (1e-5 m/N), and through the stiffest
(1e-6) even from 20 cm. The nodes are 25 cm apart; a rigid thing lands between them and nothing
stops it. The soft body's own nodes do collide with the world, so a node-and-beam car hits walls
and the ground correctly; what passes through is other rigid things hitting the car's panels.

Design consequence for vehicles: a rigid chassis for collision (Jolt's wheeled vehicle on a
compound hull) with the node-and-beam frame driving deformation, panel detachment and the
visible crumple. Jolt soft bodies are also purely elastic; permanent crumple is ours to write
(a beam whose rest length moves when it is over-stretched), which is a few lines in our own
solver and not possible inside Jolt's. So the honest plan is our own small beam solver on top of
Jolt's rigid bodies for cars, and Jolt soft bodies for cloth, ropes and squishy things.

### Slab walls with breakable welds

The building model the design wants, slabs that crack where hit with physics deciding what
falls, works out of the box. 24 slabs of 230 kg on 44 welds; every tick the welds' force and
torque are read from the solver and any over 30 kN or 8 kN·m is switched off. The readout loop
over 44 welds costs 1 µs. A 300 kg ball at 30 m/s (a small car's worth of momentum) broke 25
welds and brought 23 slabs down; the first break reported 23 kN and 9.9 kN·m. At rest the most
loaded weld carried 9 kN, so there is a clear band to tune in. A 50 kg ball at 25 m/s broke
nothing, which is also right.

### A hundred ragdolls

100 driven humanoids are 1,400 bodies and 1,300 motorised joints, piling up after a shove:

| scene | 1 worker | 4 workers | 11 workers |
|---|---|---|---|
| 50 driven (700 bodies) | 0.60 ms | 0.29 ms | 0.25 ms |
| 100 driven (1,400 bodies) | 1.20 ms | 0.57 ms | 0.43 ms |
| 200 driven (2,800 bodies) | 2.41 ms | 1.08 ms | 0.70 ms |
| 100 passive (1,400 bodies) | 0.27 ms | 0.18 ms | 0.21 ms |

Those are p50 step times; p95 is within 15 % of p50 throughout and no step dropped work. The
controller adds 3.3 µs per humanoid per tick. For scale: gmgof's tick with a horde of capsule
zombies on rapier is 5.6 ms p95 after the parallel-minds work. A horde of full 14-part ragdolls
on Jolt costs less than a tenth of that.

### Determinism

60 driven humanoids for 600 ticks, hashed bit for bit: identical on two runs with one worker,
identical between 1 and 11 workers, and a different seed gives a different hash. That is the
same-machine guarantee gmgof relies on (D-04), kept while using every core, which rapier's
parallel feature could not give us without one pool per world.

## About the binding

`oxijolt` 1.2.0 wraps Jolt 5.6.0 through a C layer. It is two weeks old, one author, 15 stars,
and far better than those numbers suggest: 45,000 lines of safe API with validation of every
input against Jolt's limits, a determinism test suite, a benchmark against rapier and avian, and
guides for every area. It builds Jolt from source with CMake and g++ in a few minutes, or uses a
prebuilt archive. No WASM target, which matches the plan: the client never links physics.

What it does not bind that we may want later: Jolt's skinned soft bodies (irrelevant), and the
constraint-force readouts for ragdoll joints are read through the ragdoll, not as constraint
ids. The risk of a young crate is real; the mitigation is that the C layer and Jolt itself are
mature, and that we could carry the crate ourselves if its author stops.

## What this changes in the design

- **Characters** are ragdolls on torque-limited stiffness motors, with the controller the
  learned policy. The learned-motion plan from gmgof (D-214 step 6) transfers: observation in the
  heading frame, targets per joint, training in the game's own physics. The environment server
  would wrap this spike's humanoid instead of the rapier body.
- **Vehicles** are a rigid Jolt chassis and wheels for collision, with our own node-and-beam
  frame for deformation and permanent crumple; Jolt soft bodies for cloth and rope only.
- **Buildings** are slabs on welds with solver-read breaking, as the glue scene does. The
  fracture at the contact point (one slab becoming several) is our own code on top, as planned.
- **Determinism** holds across thread counts, so one world runs on all cores and the harness
  can still compare runs by hash.

## Next

1. Name the new repo and bring over from gmgof what carries: net, harness, script, render,
   the capture tooling, the MCP room, the spider and zombie definitions.
2. The humanoid, controller and scenes from this spike become the first harness scenarios.
3. The learned-motion environment on this body, then the trainer, once the PyTorch decision
   (homework #125) is in. The step climb is its first task after standing.
