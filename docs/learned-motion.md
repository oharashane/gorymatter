# Learned motion on the lab humanoid, 2026-10-23

The step climb was not reached by hand: the closed-loop controller (`docs/climb.md`) places a
foot exactly, shifts weight, lunges and lands both feet on the step, and falls sideways in the
rise, because balance under the dynamics it creates is the part no plan of twenty parameters
gets right. This is the track gmgof's plan (D-214 step 6, `learned-motion.md` there) laid out,
on the new body and the new engine: the controller is learned, the body is not. Every joint
stays on its torque-limited motor (`humanoid::muscle`); what the network says is a target per
joint axis, and a bad policy is a bad stander, never a launch.

The owner's yes to the trainer's install is homework #125 (2026-10-23: "yes pytorch, and
training plan looks good").

## The pieces

- **The learned body** (`crates/lab/src/learn.rs`). Observation, 98 numbers, everything in the
  pelvis's heading frame and nothing a world position: the pelvis's up vector, linear and
  angular velocity and height over the ground; per joint (13) the child's rotation against its
  parent as a scaled axis, zero in the bind pose, and their relative spin; per foot whether the
  sole touches the ground (Jolt's contact cache) and its height over it (a ray to the static
  layer); the ground's height under four points 0.25 to 1.0 m ahead, so a step is seen coming;
  the task's wish. Action, 31 numbers in [-1, 1]: three per free joint, one per hinge, zero the
  bind pose and each sign running to that side's bound (`humanoid::joint_kind`, the same limits
  the constraints carry). The targets become relative rotations chained from the pelvis and go
  through the same `control::drive` as the hand-written controllers.
- **The environment** (`env.rs`): one body in a small single-threaded world, a floor, and for
  the climb the lab's step. A decision is held for `repeat` ticks (2: 30 Hz decisions on the
  60 Hz simulation). Episodes last ten seconds or until the pelvis is below half its standing
  height over the ground or the chest leans past 0.3. Every episode begins with half a second
  under the hand-written standing controller (the spawn's bounce is the body's, not the task's)
  and a 5 to 20 N·s nudge so no two start alike. *Stand*: 0.6 × upright + 0.4 × tall − effort
  per tick, a 20 to 120 N·s shove at the chest every two seconds from the first. *Climb*: a step
  0.30 m ahead, its height drawn per episode between 0.05 and 0.25 m in training and the lab's
  0.25 m whenever measured; before the body is up, little for being up (0.05 a tick) and the
  pay in progress, forward speed up to 0.5 m/s and the pelvis's rise toward the step's height;
  a bonus of twenty when both feet stand on it upright, and the standing reward plus stillness
  after. The first climb run (`climb-a`, 29 million decisions) had the standing reward before
  the climb too, and learned to stand still at the foot of the step for the whole ten
  seconds: 16 of 20 episodes stood, none climbed. Deterministic by seed; the test says so.
- **The server** (`src/bin/env.rs`): N environments dealt over the cores, one thread each,
  spoken to over stdin and stdout in binary (the protocol is its header comment). `--bench`
  prints the rate.
- **The trainer** (`train/ppo.py`, PyTorch 2.14 with CUDA 13 in `train/.venv`, nothing
  system-wide): PPO with the usual furniture, actor and critic of two 128-tanh layers. It writes
  `latest.gmpl` every iteration and, every ten, puts it through the lab's shove ladder.
- **The policy** (`policy.rs`): plain `f32` loops, `GMPL` version 1 with the widths and the
  repeat in the header, the observation normalisation folded into the first layer by the
  trainer. `lab policy <file>` runs one on the ladder.

## The comparison

Rule 1 and D-03: nothing replaces a physics controller without a measured comparison. The
test is `stand::survive`'s ladder — settle three seconds, then 30, 60, 90, 120, 160, 200,
240 N·s at the chest, forward, backward, sideways in turn, three seconds to recover after each
— run by the same code for both (`learn::ladder`). The hand-written stander's number on it is in
`lab stand`'s sweep; the demo's standing scene records the same body catching 30 N·s from the
front and going down to 30 N·s from the side.

## Measured, 2026-10-23

| what | number |
|---|---|
| one environment on one thread, random targets | 6,600 decisions/s (13,200 physics ticks/s) |
| 24 environments on 12 threads, random targets | 34,700 decisions/s (69,300 ticks/s) |
| the trainer's rollout, 24 environments, GPU policy | 15,900 samples/s |
| a 98→128→128→31 policy forward in the lab | well under the tick |

The trainer, not the physics, bounds the rate at present: the Python loop crosses to the GPU
twice per decision. Two environments a core more, or the policy forward on the CPU in the
server, are the next steps if the samples run short.

## The first policy: standing, 2026-10-23

Run `stand-a`, 90 minutes on the 3090 and twelve cores, 86 million decisions (14,024 PPO
iterations of 6,144), then `stand-b`, 25 minutes more from its checkpoint with a snapshot every
40 iterations. Mean episode length under training shoves and exploration noise went from 1.4 s
to about 7.5 s of the 10 s cap. The ladder by itself picked a lucky policy: the one that
survived 200 N·s on it stood only 8 of 20 fresh ten-second episodes of random shoves, while
the run's last policy stood 16 of 20 and fell at 60 N·s from behind on the ladder. So a policy
is selected on both (`train/select.py`): the shipped one, `policies/stand.gmpl` (snapshot
16,800), on the same lab build:

| test | learned | by hand (`stand::survive`, kp 3, kd 1.2) |
|---|---|---|
| the shove ladder, largest survived | 160 N·s (falls at 200 from the side) | 30 N·s (falls at 60 from behind) |
| 20 fresh episodes, shoves of 20 to 120 N·s every 2 s | 18 of 20 stood the full 10 s | not measured on this test |

The demo's "Standing, learned" scene is that ladder, recorded, with the hand-written controller
run on the same ladder in the same run for the caption. The policy is the first learned
controller to beat a hand-written one here; what it does not do yet is step to recover, and
backward remains the weak direction for both.

## The wiggle, 2026-10-23

The owner, on the first learned stander: "we need to tackle that wiggle while standing, maybe
a threshold, maybe a stabilizer/balancer assistant." Measured first (`learn::stillness`, five
seconds unshoved, the middle three averaged): the shipped policy's joints moved at 4.7 rad/s
and its targets jumped 3.9 per decision (root of the sum of squares over 31 axes, close to
bang-bang); the hand-written stander's joints at 0.6 rad/s. Three ways were tried, the same
three tests for each:

| stander | joints, unshoved | ladder | fresh episodes stood |
|---|---|---|---|
| hand-written (kp 3, kd 1.2) | 0.62 rad/s, falls sideways on its own after 5 s | 30 N·s | 0 of 20 |
| first policy (stand-b 16,800) | 4.66 rad/s | 160 N·s | 18 of 20 |
| the same, targets low-passed half-way each decision | 4.61 | 30 N·s | 7 of 20 |
| the same, a quarter of the way | 1.52, falls | fell on its own | 0 of 20 |
| stillness penalties, 60 min more (stand-c 24,080) | 1.55 rad/s | 160 N·s | 20 of 20 |
| the penalties doubled, 40 min more (stand-d 30,040; shipped until 10-24) | 0.31 rad/s | 160 N·s | 20 of 20 |
| human joints, 20/4 solver, limit charge, 70 min more (stand-e 37,400; **ships**) | **0.34 rad/s** | **160 N·s** | **20 of 20** |
| residual on the hand-written balancer, 60 min (stand-residual-a) | 1.06 to 1.35, falls | 0 | 0 of 20 |

- **A threshold or filter at runtime** is out: the policy learned to act through its own
  instantaneous response, and lag of any size costs it the balance.
- **The penalties** work: the standing reward now charges per tick for the mean squared change
  of the targets since the last decision, for the joints' mean speed and for the pelvis's speed
  (`env.rs`, `RATE`, `SPEED`, `DRIFT`). Sized at 0.3, 0.05 and 0.2 they cut the joint speed to
  a third with nothing lost on the other two tests; doubled (0.6, 0.1, 0.4, the values in the
  code) and forty minutes more, the joints move at 0.31 rad/s, half the hand-written stander's,
  with the ladder and the fresh episodes still held. That policy shipped as `policies/stand.gmpl`
  (187 million decisions in all, about four hours of training across the four runs) until the
  human-jointed body below replaced it.
- **The stabilizer** (`Mode::Residual` in `policy.rs` and `learn.rs`: the hand-written
  balancer's targets as the base, the policy turning each joint further by up to half its
  range) is built and checked (an all-zero residual policy measures as the hand-written
  stander does), but an hour's training from scratch did not stand: the base itself falls over
  within five seconds, so the policy has to fight it before it can help, and the run's
  exploration collapsed (std 0.16) in a local optimum. Parked, not ruled out: a base that
  stands on its own, or a larger share, are the two things to try if the penalties stop
  paying.

## Human joints, 2026-10-24

The owner's second look (homework #136): still a wiggle, and "it shouldn't be able to bend
joints backwards". `lab wiggle` measures both on the demo's ladder: joint speed by second and
by region (arms, legs, trunk), and each joint's extremes against its bounds. It found the
recovery flails (legs at 2 to 6 rad/s for a second or two after each shove, where the
hand-written stander never passes 1.2) and joints 10 to 20 degrees past their stops. D-09 has
the answer: 20 velocity and 4 position solver iterations (overshoot within a few degrees, a
quarter more per step), human ranges on every joint with asymmetric pyramids for the ankles,
hips and shoulders, and a charge in the reward for every radian past a limit. Both policies
were retrained on that body from their checkpoints, 70 minutes each side by side (`stand-e`,
231 million decisions in all; `climb-c`, 69 million), and selected as before. The stander that
ships is snapshot 37,400; `lab wiggle` on the demo's ladder, the old body beside the new:

| `lab wiggle`, the ladder | old body (stand-d) | human joints (stand-e, **ships**) |
|---|---|---|
| legs in the second after a survived shove | 2 to 6 rad/s | 1.4 to 3.4 rad/s |
| legs in the quiet seconds between | 0.4 to 1.2 rad/s | 0.4 to 0.8 rad/s |
| joints past their stops | 10 to 20 degrees (ankle roll 53 against 34) | within 4 degrees on the legs and arms; head and ankle roll up to 10 in the fall at 200 N·s |
| unshoved stillness | 0.31 rad/s | 0.34 rad/s |
| ladder, fresh episodes | 160 N·s, 20 of 20 | 160 N·s, 20 of 20 |

So the limits hold, the recovery flail is about half what it was, and nothing was lost on the
other tests. The hand-written stander on the new body still survives 30 N·s and keeps every
joint inside its range (the ankles touch their 20-degree pitch stop). What remains is the
recovery itself: the policy still catches a shove with the legs rather than a step, and the
owner's eye is the test that matters.

## The climb, 2026-10-23

`policies/climb.gmpl` (run `climb-c`, snapshot 9,200, 56 million decisions, on the
human-jointed body; its predecessor `climb-b` 4,100 did 20 and 17 on the old body): on the
lab's 25 cm step, 20 of 20 fresh episodes climbed (both feet on the step, upright) and 18 stood
the full ten seconds afterwards; the hand-written closed-loop climb (`docs/climb.md`) got both feet
up and fell in the rise. The reward that got there is described above; the standing reward
before the climb, in `climb-a`, taught standing still at the foot of the step.

## Reference motion, 2026-10-24

The owner's third look (homework #136 and the next): "the flail is still ridiculous", "the
learned standing and stepping is so absurd". D-10 is the answer: the reward never asked for
human motion, so standing and walking now track a clip, and the policy learns the correction.

**The clips** (`motion.rs`) are procedural poses in action units, so a clip is a point in the
same space the policy writes to and `0` is still the bind pose. `Clip::Stand` is the bind pose
with the elbows bent a little and the arms hanging. `Clip::Walk` is a 0.9 Hz, 1 m/s gait: hip
swing ±0.35 of the range about a slight flex, the knee bending to a peak mid-swing and resting
nearly straight in stance, a push-off at the end of stance, toes lifted in swing, arms
swinging opposite the legs, a forward lean; the right leg half a cycle behind the left. The
gait's amplitude scales in over the first second (`WARMUP`), so every episode starts from a
stand, and a walk starts at a random phase of the cycle (DeepMimic's reference state
initialisation). `Tracker::combine` is the whole mechanism: `targets = clip + SHARE ×
correction`, `SHARE` 0.5, clamped to the range; `Tracker::advance` moves the phase.

**`Mode::Track`** (`policy.rs`, mode code 2 in the GMPL header): the observation is the base
98 plus `sin φ, cos φ`, the amplitude and the last correction (132 in all); the action is the
correction. `Env::set_mode(Mode::Track)` builds the tracker for the task's clip; `Env` owns
it, advances it after each decision's `repeat` ticks, and `learn::act` drives the combined
targets exactly as it drives a `Targets` policy's. Standalone (`Pilot::new`,
`Pilot::for_task`) a pilot owns a tracker of its own; a pilot driving an `Env` must not
(`Pilot::for_env`), or the clip is applied twice and out of phase. That bug made the first
walker measure 0 of 20 while training reported ten-second episodes; `episodes_under` and the
demo's recorder use `for_env`.

**The reward**: `POSE_SHARE` 0.5 of each tick is `exp(-k × mean squared radians off the
clip)` over the 31 axes (`learn::pose_error`), k = 20 for the walk and 8 for the stand (the
first tracking stander, at 20, fell on its own: the pose cost more than the catch was worth);
the other half is the task. `Task::Walk`: `0.8 × exp(-4 × (v - 1.0)²)` on the forward speed
of the centre of mass, `0.2 × up`, a charge for sideways speed, effort, limits and the rate
penalty, no shoves. `Task::Stand`: as before, with the pose term inside the standing term. Every task charges `FALL` 20 when a fall ends the episode (since round four of the
stander; the walker and the climber that ship were trained without it).

**Measures**: `lab policy FILE walk` reports episodes on their feet, mean seconds, metres and
speed, and the pose error; `lab track [stand|walk]` is the clip alone, nobody correcting;
`train/select.py DIR walk` ranks by episodes on their feet, then pose error, then distance
nearest the clip's own. `LAB_STIFF` scales every motor's stiffness (damping by its root) for
measuring a softer body; `LAB_SHOVE_RAMP=N` makes the training shoves grow to full size over
N episodes per environment (measuring never sets it).

| | on their feet, 20 fresh | mean | forward in 10 s | pose error, rms |
|---|---|---|---|---|
| walk clip alone | 0 of 20 | 1.3 s | | 0.051 rad |
| walk clip alone, springs at a quarter | 0 of 20 | 1.5 s | | 0.075 rad |
| `walk-track-a` 6,160, 37 M decisions, **ships** | 20 of 20 | 10.0 s | 9.27 m (0.93 m/s) | 0.139 rad |
| `walk-track-b` 12,560, 78 M, a second hour | 20 of 20 | 10.0 s | 9.83 m (0.98 m/s) | 0.178 rad |

The first learned walk is fully physical: a body on torque-limited motors chasing a clip it
could not hold on its own, the correction keeping it up. Trained with exploration at 0.30 in
action units (`--log-std -1.2`; the default 0.61 wrecks a gait); the second hour drifted from
the clip to go faster, which the task's speed term does not ask for, so the first ships.

| standing | ladder | fresh, 20 | unshoved stillness | pose error |
|---|---|---|---|---|
| hand-written stander | 30 N·s | | 0.03 rad/s | |
| stand clip alone | | 0 of 20, 2.0 s | | 0.015 rad |
| `stand-e` 37,400 (D-09, Targets, **ships**) | 160 N·s | 20 of 20 | 0.34 rad/s | |
| `stand-track-a`, k 20, fresh | 0 N·s | 0 of 20, 2.7 s | | |
| `stand-track-b` 11,800, k 8, from the walker's weights | 0 N·s | 0 of 20, 2.8 s | 0.03 rad/s | 0.158 rad |

The tracking stander stands as quietly as the hand-written one, ten times stiller than
`stand-e`, and falls to the first training shove every time: those start at 20 N·s two
seconds in, the episodes end at 2.8 s, and with the exploration that the walk needed (0.30,
trained down to 0.125) it never once survived a shove to learn the catch from. The third
round runs two variants from `stand-track-b`'s weights, 75 minutes each, to separate the
causes: `stand-track-c` with the exploration back at 0.61, and `stand-track-d` with that and
`LAB_SHOVE_RAMP=4000`, training shoves growing from nothing to full over the first 4,000
episodes of each environment (about twenty minutes).

Round three: neither learned the catch. `stand-track-c` (exploration 0.61, trained down to
0.16) never left episodes of 85 ticks and its last snapshot falls unshoved; `stand-track-d`
(the ramp as well) stood through the small shoves early on, episodes of 267 of 300 ticks at
three minutes, and lost them as the shoves grew, back to 85 ticks by minute twenty and 0 N·s
at the end (0.23 rad/s unshoved). Both runs held the pose and died, which says the reward,
not the exploration: the only cost of a fall was the ticks not lived, and with half the tick
paid for the pose, every catch looked worse than the fall. The reward now charges `FALL` 20
when a fall ends the episode (the climb's bonus mirrored); round four, `stand-track-e`, is
`stand-track-d` with that.

Round four did not learn it either: `stand-track-e`, 75 minutes and 133 million decisions in
all, ended at 0 N·s on the ladder, 2 of 20 fresh episodes, 0.29 rad/s unshoved, its episodes
at 85 ticks from minute twenty to the end. Four tracking standers, four ways, and none catches
a shove the hand-written stander catches with no controller at all (30 N·s): the correction
these policies learn makes a shove worse, not better, and the pose term is where the four
runs agree. So the tracking stander is **parked**: `policies/stand.gmpl` stays the D-09
stander (`stand-e`, 160 N·s, 20 of 20, 0.34 rad/s), the quiet one is kept in
`train/runs/stand-track-b` for the day the recovery is its own clip, and the track moves to
the step with the walk's recipe, which worked first time. What the stander needs, when it is
picked up again, is most likely a recovery clip to track (a step out and back) rather than a
stand pose to hold while being shoved, because the walker showed that the policy learns the
balance when the clip has already decided what the legs do.

**The clip against gait data.** The owner asked for human motion data to aim at. Checked
against the normative gait curves (Winter's and the Fukuchi 2018 public dataset, in degrees
over the stride): the clip's hip runs from 26° flexion to 14° extension (published: about 25°
to 10°), the knee rests at 5° and bends to 62° at mid-swing (published: 5° at contact, 60° to
65° peak), the ankle pushes off at 20° plantar and clears at 9° dorsi (published: 15° to 20°
and about 10°), the arms swing 20°, the trunk leans 6°. The one thing the clip lacks is the
knee's loading-response bend early in stance (about 15°). Cadence 0.9 Hz at 1.0 m/s is a slow
walk's (about 0.8 to 0.9 Hz at that speed). Motion capture clips are the next source: the
CMU Motion Capture Database is free for any use, BVH, with walks, stairs, falls and getting
up; retargeting a BVH to the body's 13 joints is `unspan` of each joint's parent-frame angles.

## Human motion capture, 2026-10-26

The owner on the first learned walk (homework #141): "looks about the same as before. not
awful, quirky but ok. but the human learning sounds worth trying, let's try a few things and
see what works! proceed". So the reference is now a real person's walk.

**The data** is the CMU Graphics Lab Motion Capture Database (`clips/README.md` has the
acknowledgement and the licence: free for any use). Its index was read for every walk,
stairs, step, stumble and get-up trial; four plain walks were retargeted first (07_01, 08_01,
35_01, 104_02) and the rest of the list is in that README.

**The retargeter** (`train/retarget.py`) reads the ASF skeleton and AMC frames, runs forward
kinematics (each bone's rotation is `C M C⁻¹` in its parent's frame, C the bone's axis frame,
M the frame's angles), and hands each bone's world rotation from its rest pose to the matching
part as its rotation from the bind pose, which works because both skeletons rest upright in
a T-pose facing +Z with the left side at +X. Two corrections: the CMU rest pose splays the
legs 20 degrees, so the thighs, shins and feet are first turned from our vertical to that rest
direction, or an adduction in the data would cross our legs; and the feet take the shin's
correction because their bone frames carry the same rest roll (without it every foot rolled
a constant 20 degrees). The 31 radians per frame are in `learn::joint_angles`' convention;
the lab converts them to the action's units with its own bounds on loading (`DataClip`), so
the hip's 28 degrees of extension in 07_01 is clamped to the body's 15. `--cycle` finds one
stride by autocorrelation of the left hip's flexion (0.99 for 07_01) and cuts it at peak
flexion, so the clip loops; the speed is the root's mean speed along its own heading over
that stride. The retargeted ranges are a person's: hip 41 degrees of flexion, knee 0 to 68,
ankle 16 up and 11 down, elbows 4 to 42, trunk within 9 (07_01).

**In the lab**: `Clip::Data` plays a GMCL file behind the same `Clip::pose` (frames
interpolated, amplitude scaling in from the stand over `WARMUP`); `LAB_CLIP=path` makes it
the walk's reference for a process (the trainer, `lab track walk`, `lab policy FILE walk`),
`Env::set_clip` sets one outright (the demo). The walk reward's wanted speed is the clip's.

| clip alone, 20 fresh episodes | mean up | pose error, rms |
|---|---|---|
| procedural walk, 1.0 m/s | 1.3 s | 0.051 rad |
| 07_01, 1.35 m/s | 1.3 s | 0.070 rad |
| 08_01, 1.57 m/s | 1.2 s | 0.082 rad |
| 35_01, 1.29 m/s | 1.3 s | 0.058 rad |
| 104_02, 0.88 m/s | 1.6 s | 0.060 rad |

Every clip alone falls in a second and a half: a recording is as much animation as the
procedural walk was, and the body still needs the learned correction.

**Variations** (the owner, 2026-10-26: "please be sure to include many/more variations, we
don't know what will work so let's broaden things up and add to the demos so i can see what
works"). A policy file now carries the clip it tracks and its correction share (GMPL version
3; `train/ppo.py --motion clips/walk-07_01.gmcl --share 0.25`; `train/stamp.py` for older
files), the lab measures each through its own, and the demo records every
`policies/walk*.gmpl` as its own scene beside the clips they track. Fourteen CMU walks are
retargeted (`clips/README.md`); the walkers, each 60 minutes from scratch with the walk's
recipe unless said:

| run | clip | share | note |
|---|---|---|---|
| `walk-human-a` | 07_01, 1.35 m/s | 0.5 | a brisk natural walk, the cleanest stride |
| `walk-human-b` | 104_02, 0.88 m/s | 0.5 | a slow "neutral male walk" |
| `walk-human-c` | 07_01 | 0.25 | the correction held closer to the recording |
| `walk-human-d` | 07_01 | 1.0 | the correction free to reach anywhere |
| `walk-human-e` | 16_15, 1.11 m/s | 0.5 | another subject, a medium walk |
| `walk-human-f` | 12_01, 0.91 m/s | 0.5 | another subject, a slow walk |
| `walk-human-g` | 39_01, 1.51 m/s | 0.5 | another subject, a fast walk |
| `walk-human-h` | 07_01 | 0.5 | warm-started from the procedural walker's weights |

All eight walk. Selected as before (on their feet, then pose error, then distance nearest
the clip's own) and shipped as `policies/walk-<clip>[-<variant>].gmpl`, each its own scene
in the demo:

| ships as | run, snapshot | fresh, 20 | speed (clip's) | pose error, rms |
|---|---|---|---|---|
| `walk.gmpl` (procedural, for comparison) | `walk-track-a` 6,160 | 20 of 20 | 0.93 (1.00) | 0.139 rad |
| `walk-07_01.gmpl` | a 3,760 | 20 of 20 | 1.16 (1.35) | 0.162 rad |
| `walk-07_01-r025.gmpl`, reach a quarter | c 3,800 | 19 of 20 | 1.00 (1.35) | 0.126 rad |
| `walk-07_01-r100.gmpl`, reach full | d 3,480 | 20 of 20 | 1.26 (1.35) | 0.223 rad |
| `walk-07_01-warm.gmpl`, from the procedural walker | h 10,480 | 20 of 20 | 1.15 (1.35) | 0.159 rad |
| `walk-104_02.gmpl` | b latest 4,196 | 20 of 20 | 0.77 (0.88) | 0.161 rad |
| `walk-16_15.gmpl` | e 3,720 | 20 of 20 | 0.92 (1.11) | 0.149 rad |
| `walk-12_01.gmpl` | f 3,520 | 20 of 20 | 0.71 (0.91) | 0.162 rad |
| `walk-39_01.gmpl` | g 4,000 | 20 of 20 | 1.26 (1.51) | 0.152 rad |

What the numbers say: every recording is walkable with the same recipe and an hour; the
walkers run a tenth to a quarter slower than their recordings (the procedural one did too);
the reach is the one knob that trades the look for the catch, a quarter staying closest to
the person and falling once in twenty, full staying up always and drifting furthest; the
warm start neither helped nor hurt. Which looks most like a person is the owner's call
(the demo, scenes "Walk, learned: ...").

## Bodies from models, 2026-10-27

The owner on the eight walkers: "i'm actually very impressed! some are decent human gait,
some are excellent zombie gait!" and "i'm realizing that i don't care for the human model so
much. i like the lowpoly roundedness, but the proportions are all wrong, torso too long, legs
too short". He asked for open models in the look of Half-Life, Counter-Strike and the old
Grand Theft Autos for humans, Half-Life and Quake for zombies, the Terminator for robots,
"each with its own learning", the viewer cleared and the old demos archived, and the
parameters of the walkers he liked as zombies kept for reference. The walkers he called
zombies were the last three or so in the viewer: `walk-12_01`, `walk-16_15`, `walk-39_01`
(and the hand-made clip's) at reach 0.5; the recipe is the one above (track mode, log-std
-1.2, an hour, snapshot every 40), and the clip is the whole difference between them. They
live in `policies/capsule/`.

**The body became data** (`humanoid::Spec`, `bodies/*.gmbd`): the fourteen parts' shapes,
places, masses and joint anchors, and a flat-shaded mesh per part; the roles, joints, ranges
and muscles stay the one humanoid, and muscle stiffness and torque scale with the body's
mass against the capsule man's 80 kg. Every body stands in the same bind pose, so every clip
plays on every body unchanged and a policy is trained per body with `--body`; the policy file
carries it (GMPL version 4). The replay carries each rigid mesh once (format v3, kind 4) and
the player draws it with its vertex colours, or planed to about 3,000 faces a body when the
page's "low poly" toggle is on (`h::Mesh::simplified`, 2026-10-28: the city zombie's 24,046
faces come to 2,518, the cyborg's 2,062 to 1,318; the Quake monsters are under the budget
and drawn as they are). Only the drawing changes: the capsules, the joints and the policy
are the body's, so the learning is the same under either look.

**The cut** (`train/body.py`): a rigged model (glTF, or FBX through the script's own reader,
binary 7.x and ASCII 6.1, since there is no Blender here) is read in its bind pose; every
vertex goes with the bone that weighs most on it, every bone with a role by its name (or
`--map`), every face with its corners' majority. Each limb is turned from where the rig
rests to the lab's axis (legs straight down, arms out along X, feet along Z) with the
model's forward kept forward, so an A-pose rig lands in the T; the torso stays as modelled.
A capsule is fitted to each piece (radius the 85th percentile of the distance from the
axis; a box to a foot, with the sole at the lowest vertex), masses are the capsule man's
fractions of 80 kg scaled by the cube of the height, and each face takes one colour sampled
over its area from the texture. Rigs vary: the Evil Cyborg weights each whole leg to one
bone and puts both thigh bones on the midline, so a knee or elbow that sits on its parent
joint is set halfway along the limb and the faces split there, and hips on the midline are
set apart to their pieces' centres. The PS2 pack holds two figures in one file (`--mesh`),
the Quaternius human faces +X (`--forward +x`) and keeps its textures beside the `.blend`
(`--texture`), Kenney's figure takes its skin from a separate PNG, the city zombie has one
material for skin and clothes so the skin texture covers it (flayed, which suits).

**The set** (`bodies/README.md` has every source and licence, `bodies/cuts.sh` every
cut). From OpenGameArt, CC0: humans `ps2-man`, `ps2-woman` (PS2 Styled Characters, the
GTA look), `ww2-soldier`, `quat-human`, `xcvg-person`; the zombie `city-zombie`
(realistic, 24,000 faces); the robot `evil-cyborg`. From LibreQuake, BSD-3, exported from
their `.blend` sources by the owner (Blender cannot run from here) with
`train/blend2glb.py`: `lq-zombie`, and the humans and monsters `lq-player`, `lq-soldier`,
`lq-enforcer`, `lq-knight`, `lq-hknight` (2.1 m), `lq-ogre`. From GameBanana, GoldSrc
`.mdl` files read directly (bones, palette textures, 3ds Max Biped names): `hl-eric` (a
Half-Life deathmatch model from 2000, the y2k look), `cs-mercenary` (Counter-Strike 1.6),
`psx-alien`, `hl-bunnygirl`; each under its author's terms, none shippable without asking,
and the ones rebuilt from Valve's meshes or ripped from GTA were left out. Dropped on the
owner's word: Kenney's two figures. Not cut: the chibi packs (the proportions he objected
to), the Demon Merc (its mesh reaches far past its body), Dr. Doe and the water-cooler
robot (off the brief). The demo (from version 10) shows each body dropped with its motors
off and walking to a clip with nobody balancing (all fall in about 1.5 s, as the capsule
man does).

The cutter grew with the rigs: a model facing ±X is turned to +Z before anything else (its
sides were mirrored otherwise); `--drop` leaves out IK targets, guts, a held gun or a
chainsaw and hands their faces to the nearest placed bone; a face on no placed bone goes
with the nearest bone instead of the pelvis; a forearm reaches no further than 1.6 upper
arms (the knight's sword is not his arm); a rig with no hips bone lists its bones by height
so the `--map` list can be written (the grunt's bones are all `Bone.N`).

**Training per body**, the same recipe: humans and robots on `07_01` (the brisk walk he
called decent human gait), zombies on `16_15` (the one he called excellent zombie gait),
reach 0.5, an hour each, four at a time (6,600 steps a second each).

**The first nine**, an hour each (about 3,850 iterations and 23.7 M decisions four at a
time, 2,660 and 16.4 M five at a time), every snapshot ranked by `train/select.py` (on
their feet, then pose error, then distance nearest the clip's) and the pick shipped as
`policies/<body>/walk-<clip>.gmpl`:

| body, clip | pick | on their feet, 20 fresh | forward in 10 s (clip's) | pose error, rms | the run's last snapshot |
|---|---|---|---|---|---|
| `ps2-man`, 07_01 | 1,120 | 20 of 20 | 3.4 m (13.5 m) | 0.131 rad | 20 of 20, 1.4 m, 0.143 rad |
| `quat-human`, 07_01 | 1,760 | 20 of 20 | 7.0 m (13.5 m) | 0.140 rad | 20 of 20, 12.3 m, 0.164 rad |
| `city-zombie`, 16_15 | 1,960 | 20 of 20 | 8.4 m (11.1 m) | 0.146 rad | 20 of 20, 9.3 m, 0.167 rad |
| `kenney-zombie`, 16_15 (since dropped) | 1,720 | 20 of 20 | 9.5 m (11.1 m) | 0.141 rad | 18 of 20, 8.5 m, 0.165 rad |
| `ps2-woman`, 07_01 | last (2,660) | 20 of 20 | 11.7 m (13.5 m) | 0.135 rad | the pick |
| `ww2-soldier`, 07_01 | 1,720 | 20 of 20 | 10.5 m (13.5 m) | 0.141 rad | 17 of 20, 9.9 m, 0.157 rad |
| `xcvg-person`, 07_01 | 1,280 | 20 of 20 | −0.5 m (13.5 m) | 0.128 rad | 20 of 20, −0.1 m, 0.131 rad |
| `evil-cyborg`, 07_01 | 2,280 | 20 of 20 | 10.5 m (13.5 m) | 0.142 rad | 19 of 20, 10.1 m, 0.150 rad |
| `kenney-cyborg` | stopped on the owner's word | | | | |

Every body learned to stay up on its own clip within the hour, at pose errors the capsule
man's walkers reached (0.139 to 0.178 rad). The zombie, the PS2 woman, the WW2 soldier and
the cyborg walk near their clip's speed. The PS2 man and the XCVG person do not: no snapshot
of either run walks, they stand surely and shuffle or sway in place at their best pose error
(a longer horizon, or the clip slowed, is the thing to try; both have short legs for their
height). The Quaternius human's pick is the slow, cleaner one by the rule; his snapshots
from 2,000 on walk at the clip's speed (10.5 m) at 0.147 rad. The demo (version 12) shows
each pick under its body, with all eighteen bodies dropped and walking to a clip alone.

**Styles for the city zombie**, since he called it great: besides `16_15` at reach 0.5, the
slow `12_01` and the fast `39_01` (the other two he called excellent zombie gait), the slow
`104_02`, and `16_15` at reach 0.25 and 1.0; all queued with the LibreQuake bodies (the
humans on `07_01`, the monsters on `16_15`) and the bunnygirl, five at a time. Results
follow when they land.

**Batch two**, the afternoon, five at a time (about 3,240 iterations an hour), ranked and
shipped by the same rule; a pick that never walked is not shipped (its body floats in the
demo until one does), and the bunnygirl went on the owner's word:

| body, clip | pick | on their feet, 20 fresh | forward in 10 s (clip's) | pose error, rms | the run's last snapshot |
|---|---|---|---|---|---|
| `hl-eric`, 07_01 | 1,600 | 20 of 20 | 11.8 m (13.5 m) | 0.134 rad | 20 of 20, 12.0 m, 0.140 rad |
| `lq-zombie`, 16_15 | 1,200 | 20 of 20 | 7.2 m (11.1 m) | 0.127 rad | 20 of 20, 10.0 m, 0.142 rad |
| `psx-alien`, 07_01 | 1,480 | 20 of 20 | 7.7 m (13.5 m) | 0.134 rad | 20 of 20, 11.5 m, 0.157 rad |
| `cs-mercenary`, 07_01 | 1,440 | 20 of 20 | 4.2 m (13.5 m) | 0.135 rad | 20 of 20, 0.1 m, 0.143 rad |
| `city-zombie`, 12_01 | 2,960 | 20 of 20 | 7.4 m (9.1 m) | 0.136 rad | 19 of 20, 7.3 m, 0.145 rad |
| `city-zombie`, 104_02 | 1,680 | 20 of 20 | 6.7 m (8.8 m) | 0.136 rad | 20 of 20, 7.6 m, 0.143 rad |
| `city-zombie`, 16_15, reach 1.0 | 1,520 | 20 of 20 | 9.6 m (11.1 m) | 0.229 rad | 20 of 20, 9.3 m, 0.257 rad |
| `city-zombie`, 16_15, reach 0.25 | not shipped (best 2,600) | 20 of 20 | −1.2 m (11.1 m) | 0.107 rad | 19 of 20, −1.0 m, 0.117 rad |
| `city-zombie`, 39_01 | not shipped (best 2,160) | 20 of 20 | 0.6 m (15.1 m) | 0.147 rad | 20 of 20, 0.7 m, 0.153 rad |
| `lq-player`, 07_01 | not shipped (best 920) | 20 of 20 | 0.3 m (13.5 m) | 0.129 rad | 20 of 20, −0.5 m, 0.135 rad |
| `lq-soldier`, 07_01 | 2,880 | 20 of 20 | 11.7 m (13.5 m) | 0.123 rad | 20 of 20, 12.5 m, pose rad |
| `lq-knight`, 16_15 | 1,680 | 20 of 20 | 8.8 m (11.1 m) | 0.132 rad | 20 of 20, 9.5 m, 0.154 rad |
| `lq-hknight`, 16_15 | 680 | 20 of 20 | 10.0 m (11.1 m) | 0.110 rad | 20 of 20, 9.7 m, 0.136 rad |
| `lq-ogre`, 16_15 | 1,600 (by the gate below) | 20 of 20 | 7.5 m (11.1 m) | 0.139 rad | 20 of 20, 11.2 m, 0.162 rad |
| `lq-enforcer`, 07_01 | not shipped (best 2,160) | 20 of 20 | −0.8 m (13.5 m) | 0.118 rad | 20 of 20, −2.1 m, 0.130 rad |

Eric, the alien, the LibreQuake zombie and the LibreQuake grunt walk on their first hour; the mercenary walks at
a third of the pace by the rule (his last snapshot stands still). The city zombie now has
four styles that walk: the medium `16_15` at reach 0.5 and at reach 1.0 (fast and loose, the
largest pose error of any walker), the slow `12_01` and `104_02`. At reach 0.25 on `16_15`
he drifts backward with the lowest pose error of all, as the capsule man did at that reach,
and on the fast `39_01` he stands: the two fastest clips are the two that fail, on this body
as on the capsule man. The XCVG person's walker was withdrawn (it never walked); he and the
LibreQuake player float until one does. Queued next, a few variations each: the zombie's own
walk (below) at reach 0.5 and 0.25; Eric, the alien, the PS2 woman, the WW2 soldier, the
cyborg, the Quaternius human and the mercenary on `104_02`, `16_15` or `39_01`; the PS2
man, the XCVG person and the LibreQuake player on the slow `104_02`.

**The selection rule gained a gate** on the ogre's hour: by on-their-feet then pose error,
his pick was the 720th iteration, 0.95 m in ten seconds with the lowest pose error of the
run, while his last snapshot walked the clip's full 11 m. The lowest pose error on its feet
is often a snapshot that stands still. `train/select.py` now ranks a snapshot that covers at
least half the clip's distance above every one that does not, then by pose error, then by
the distance nearest the clip's. Under the gate the ogre's pick is iteration 1,600 (7.5 m);
no earlier pick changes except that the mercenary's (4.2 m of 13.5) has no snapshot that
passes it, so he keeps the pick he had.

**Batch three**, the evening (the second queue, twenty runs, and the LibreQuake monsters'
own walks and runs after them):

| body, clip | pick | on their feet, 20 fresh | forward in 10 s (clip's) | pose error, rms | the run's last snapshot |
|---|---|---|---|---|---|
| `city-zombie`, its own walk | 1,560 | 20 of 20 | 2.6 m (4.1 m) | 0.131 rad | 18 of 20, 2.3 m, 0.148 rad |
| `city-zombie`, its own walk, reach 0.25 | 960 | 20 of 20 | 2.5 m (4.1 m) | 0.097 rad | 20 of 20, 2.4 m, 0.102 rad |
| `hl-eric`, 104_02 | 2,160 | 20 of 20 | 6.7 m (8.8 m) | 0.131 rad | 20 of 20, 7.7 m, 0.155 rad |
| `lq-zombie`, 12_01 | 1,560 | 20 of 20 | 7.0 m (9.1 m) | 0.126 rad | 20 of 20, 8.4 m, 0.140 rad |
| `psx-alien`, 16_15 | 2,120 | 20 of 20 | 9.9 m (11.1 m) | 0.137 rad | 19 of 20, 8.8 m, 0.150 rad |

**The models' own animations** (D-12): the city zombie's pack carries `Walking.fbx`, a
Mixamo zombie walk on the model's own rig, and `train/anim.py` retargets it the way
`train/retarget.py` retargets motion capture: each bone's rotation against the rig's rest
pose becomes the matching part's rotation from the bind pose, the rest limb directions
turned to the lab's axes as the cutter turned the mesh. The rest pose of a Mixamo file is
its `PreRotation`s with the `Lcl Rotation`s zeroed (the file's own values are the clip's
first frame), and the speed is read from the feet (the hips' speed less the stance foot's),
since the clip is animated in place. `clips/walk-city-zombie.gmcl`: 46 frames at 30 a
second, 1.53 s a cycle, 0.41 m/s, arms out in front, knees bent 30 to 75 degrees, hips
flexed 20 to 58: the lurch. Trained at reach 0.5 and 0.25, the zombie lurches at
two thirds of its pace, the reach-0.25 walker with the lowest pose error of any walker that
walks (0.097 rad). The LibreQuake models keep their Quake sequences (stand, walk, run,
attack, pain) in one action each; the owner exported the seven with his Blender
(`train/blend2glb.py --anim`, homework #146), and `--start/--end --loop` cut each monster's
walk and run by Quake's frame order, checked on the hips (`clips/README.md` has the frames):
thirteen clips, from the zombie's 0.31 m/s walk to the hell knight's 2.27 m/s run, at Quake's
ten frames a second. Two things the exports taught `train/anim.py`: a glTF's rate is its
finest sampler's, since Blender writes a bone that never moves with two keys (the first
read gave every monster two frames), and the grunt's animation faces the other way from his
rest export (with the cut's `-x` his knees bent backward and his feet walked him in
reverse; `+x` reads a crouched prowl, hips flexed 18 to 87 degrees). Training on the seven
walks follows the second queue, the runs after them.

**Batch four** (D-13, the night of 2026-10-27): the three kept bodies on their own
animations, the capture walks they had not tried, and the cyborg's mechanical gaits
(`train/clipedit.py`: `servo`, the arms' swing cut to a tenth and the trunk's to 0.3 or
0.4, a slight stoop, and every pose held a tenth of a second, the stepper look; `march`,
the arms still, the trunk's swing at 0.2, the knees' at 0.6 and the feet's at 0.4, not
held). Shipped when the pick stayed up in 18 of 20 fresh episodes and went at least half
the clip's distance:

| body, clip | pick | on their feet, 20 fresh | forward in 10 s (half the clip's) | shipped |
|---|---|---|---|---|
| `lq-zombie`, its own walk | 3,000 | 20 of 20 | 1.7 m (1.5 m) | yes |
| `lq-zombie`, its own run | 3,080 | 19 of 20 | 5.1 m (3.3 m) | yes |
| `lq-zombie`, its own walk, reach 0.25 | 3,080 | 18 of 20 | 1.8 m (1.5 m) | yes |
| `lq-zombie`, 39_01 | 1,040 | 20 of 20 | 0.9 m (7.5 m) | no: stands |
| `city-zombie`, its own walk, reach 1.0 | 2,200 | 20 of 20 | 3.3 m (2.1 m) | yes |
| `city-zombie`, its second walk (`-b`) | 2,800 | 20 of 20 | 1.7 m (1.1 m) | yes |
| `city-zombie`, its own run | 2,840 | 20 of 20 | 3.0 m (1.9 m) | yes |
| `city-zombie`, 07_01 | 2,360 | 20 of 20 | 9.0 m (6.8 m) | yes |
| `evil-cyborg`, 16_15 | 2,400 | 20 of 20 | 9.8 m (5.5 m) | yes |
| `evil-cyborg`, 12_01 | 2,440 | 19 of 20 | 7.3 m (4.6 m) | yes |
| `evil-cyborg`, 07_01, reach 1.0 | 3,000 | 19 of 20 | 11.9 m (6.8 m) | yes |
| `evil-cyborg`, 07_01, reach 0.25 | 2,160 | 20 of 20 | 1.7 m (6.8 m) | no: shuffles |
| `evil-cyborg`, 07_01 servo | 2,720 | 20 of 20 | 9.3 m (6.8 m) | yes |
| `evil-cyborg`, 16_15 servo | 3,280 | 20 of 20 | 9.7 m (5.5 m) | yes |
| `evil-cyborg`, 07_01 march | 2,600 | 20 of 20 | 0.5 m (6.8 m) | no: stands |

The march stands in place: with the knees' swing at 0.6 and the feet's at 0.4 the
reference's stride is too short to carry the body, and the policy learned to stay up
rather than step. The servo gaits, held pose by pose, walk at the capture's pace with the
stiffer look. The lab page carries all
twelve shipped walkers under their bodies, with each body's own animation fed to the
motors alone beside them (the comparison the owner asked for: the clip falls within two
seconds every time, the walker on it stays up).

**The real Quake zombie** (for comparison only, never shipped): the owner unpacked id's
1996 shareware (homework #151), and `train/idpo.py` reads `progs/zombie.mdl` out of
`pak0.pak`, a model with no skeleton and 177 vertices. Sorting its vertices by position
alone failed (hands and thighs at one reach, the thighs with one vertex between the hip
ring and the knee ring, the hip reading 124 degrees); the fix was to let the animation
settle the doubtful vertices and to fit each part from the rings at its joints, which left
the LibreQuake check unchanged and reads id's walk as hips −34..−6 and 30..1 degrees with
one knee nearly straight (the drag), and its run with the hips swinging 19 to −48 and the
knees to −68. The walk's speed from the feet is 0.32 m/s and the run's 0.24: the game
slides the running zombie faster than its feet carry it. The body and the two clips are in
the demo (its own walk and run alone, and the body floating) and its walkers train tonight
after the steer runs. Its skin was inside out on the page: Quake and GoldSrc wind their
faces clockwise and the page takes counter-clockwise as outward, so both loaders now
reverse the corners (which was the dropped Half-Life bodies' fault as well).

**The steer runs** (D-13's first new scenario): all four stayed up 20 of 20 (the cyborg 19).
The city zombie on its own walk and the LibreQuake zombie on its follow the command best
(0.64 off: speed error plus half the facing error), the city zombie on `16_15` 1.06 and the
cyborg on `07_01` 1.21; each is on the page following the one script (ahead, left, stop,
right at half speed, ahead).

**The second night** (2026-10-27 to 28, the owner: "let's focus on that city zombie for a
while: more scenarios, stepping, falling, getting up, dying, idle, sleeping while
standing"; "i want to see the city zombie run also"; the cyborg "needs to feel heavier and
slower, more controlled, zero flailing, just perfect swivels"), queued in order:

- His "more like this" verdicts on the city zombie's four capture walks: each at reach
  0.25 and 1.0 (eight runs), and the cyborg's servo gait on `12_01` and `104_02`.
- Idle and asleep on its feet: the standing task (shoves and all) tracking the pack's
  idle, and tracking the idle stooped and slowed to two fifths (`sleep-city-zombie`).
- Getting up: a new task (`Task::GetUp`), the episode starting toppled with the motors
  off and a shove, the policy taking over from wherever it lies; rising pays by height
  and uprightness, the feet pay a bonus and then standing's reward. Two runs, at reach
  1.0 and 0.5, tracking the idle as the pose to end in. A one-minute smoke run on the
  CPU trained (returns rising), the sixty-minute ones are the test.
- The run: the pack's running file is one 0.8 s stride and then a three-second hold,
  and the first cut had looped the whole file into a 4 s shuffle at 0.38 m/s (the "run"
  walker on the page tonight is that). Recut to the stride, 1.93 m/s, and retrained.
- The cyborg's heavy gaits: `16_15` and `07_01` with the arms still, the trunk's swing at
  a tenth, every pose held a fifth of a second and the whole at three quarters speed, at
  reach 0.25 and 0.5, with the rate penalty tripled (`LAB_RATE=3`), so the correction
  moves a joint deliberately or leaves it. "One joint at a time" is not a walk, as he
  said; the held poses are the nearest a gait gets to it.

Falling and dying need no training: a fall is the shove past what the stander can take,
and dying is the motors cut (`stop_motors`, as the get-up's start); both become demo
scenes next, on the walkers he keeps. Stepping (the climb task with a body and a clip)
after that.

**The demo's new shape** (version 13, D-12): the dropped bodies and the clips fed to the
motors alone are off the page (still recordable, `lab demo bodies` and `lab demo clips`).
The page opens on a crowd of everyone that walks, two per walker; then each body's walkers
and a crowd of sixteen of it; then the bodies with no walker yet, floating in zero gravity
and turned once around with their motors holding the standing pose. A crowd
(`crowd::scene`) spawns the walkers on a grid 2.2 m apart, each on one of its body's
policies drawn at random, its clip started at a random phase, facing a random way (the
spawn's yaw; the walk's wish is its own facing, which the policy sees as straight ahead, as
in training), settled thirty ticks under the standing controller as the environment does,
then left to the policies for twelve seconds. Nothing trained them for each other: they
bump, block and trip, and the caption counts who is up at the end and the mean speed along
each one's own way.

### The morning after, 2026-10-28

Nineteen runs, five at a time, 22:17 to 03:44. The page carries every pick that stayed up
in 18 of 20 fresh episodes and made half its clip's distance; the speed column is metres
over the twenty ten-second episodes, the clip's from its feet.

| run | clip m/s | made m/s | fresh | pose | verdict |
|---|---|---|---|---|---|
| quake-zombie, its walk, reach 0.5 | 0.32 | 0.23 | 20 | 0.111 | ships (comparison only) |
| quake-zombie, its run, reach 0.5 | 0.24 | 0.15 | 20 | 0.155 | ships (comparison only) |
| city-zombie 104_02, reach 0.25 / 1.0 | 0.88 | 0.67 / 0.74 | 20 / 20 | 0.108 / 0.222 | both ship |
| city-zombie 07_01, reach 0.25 / 1.0 | 1.35 | −0.19 / 1.18 | 20 / 20 | 0.119 / 0.222 | 1.0 ships; 0.25 stood still, left |
| city-zombie 12_01, reach 0.25 / 1.0 | 0.91 | 0.64 / 0.72 | 20 / 20 | 0.128 / 0.212 | both ship |
| city-zombie 16_15, reach 0.25 / 1.0 | 1.11 | −0.12 / 0.96 | 20 / 20 | 0.107 / 0.229 | 1.0 ships; 0.25 stood still, left |
| city-zombie, its run (1.93 m/s), reach 0.5 | 1.93 | 0.11 | 20 | 0.143 | stood still, left |
| evil-cyborg 12_01 servo / 104_02 servo | 0.91 / 0.88 | 0.87 / 0.66 | 20 / 20 | 0.151 / 0.16 | both ship |
| evil-cyborg 16_15 robot, reach 0.25 / 0.5, `LAB_RATE=3` | 0.83 | 0.70 / 0.68 | 20 / 20 | 0.11 / 0.139 | both ship |
| evil-cyborg 07_01 robot, reach 0.25 / 0.5, `LAB_RATE=3` | 1.02 | fell / 0.88 | 0 / 20 | | 0.5 ships |
| city-zombie idle and sleep, stand task | 0 | | 0 / 0 | | fell before the first shove |
| city-zombie get-up, reach 0.5 / 1.0 | 0 | | 0 of 20 got up | | left |

What the night says:

- **A reach of 0.25 on a fast clip stands still.** Both failures at 0.25 (07_01 at 1.35
  m/s, 16_15 at 1.11) stayed up 20 of 20 and went nowhere, the lowest pose error of their
  families; the same clips at 1.0 made 1.18 and 0.96 m/s at twice the pose error. The
  correction a quarter of the range allows is not enough to make a fast stride on this
  body, and standing in the pose pays better than falling in it.
- **The run stood still the same way.** 1.93 m/s wanted, the speed term `exp(-4 (v -
  1.93)²)` is worth nothing below about 1.2 m/s, so from a standing start the policy had
  no gradient toward going faster, only toward the pose. Standing in a running pose at
  0.143 rad paid half the tick. (Measured on the page: the walkers make 65 to 90 per cent
  of their clip's speed; the fastest anything made is 1.19 m/s, the cyborg on 07_01 at
  reach 1.0. The Quake monsters' "runs" are 0.24 and 0.66 m/s from the feet, the game
  slid them; their walkers run no faster than that.)
- **The idle and the sleep were the same run twice** (identical returns to three decimals
  at every iteration): `Task::clip` gave the stand, climb and get-up tasks `Clip::Stand`
  whatever `LAB_CLIP` said, so neither clip was ever tracked, and what trained was the
  tracking stander this document parked after four rounds (above): it fell before the
  first shove, 0 of 20, again. The get-up runs tracked the stand too, and had to invent
  the rise around a standing pose at reach 0.5 or 1.0; neither got up once in an hour.
  Fixed today: a clip given to the process is the reference for every task
  (`motion::given_clip`).

Today, on the CPU (darkoak's chat model held 18 GB of the card in the morning; a CPU
trainer measured 10.9k samples a second against the GPU's 5 to 16k, the physics being the
cost either way), three at a time (`scratchpad/queue10.sh`):

- The run by a **speed ladder**: the stride at 0.6 of its rate (`run-city-zombie-s06`,
  1.16 m/s, a brisk walk this body is known to make), then 0.8 (1.54 m/s) resumed from
  that, then the full 1.93 m/s resumed from that, an hour each. The clip's rate is the
  curriculum, so each stage's policy is self-describing (it carries its clip).
- The full run **warm-started** from the 07_01 walker at reach 1.0 (the fastest on the
  page), 90 minutes.
- **Idle and sleep as the walk task** on a clip that goes nowhere: the walk's recipe
  works first time on this body; the stand's never has.

The lab's titles now carry the measured speed ("…, reach 1.00, 1.18 m/s") and the manifest
`speed` and `clip_speed`; the page's picker shows both.

**The card, measured** (09:26 to 09:36): the chat model was unplugged (darkoak
`deploy/chat/unplug.sh`) and three trainers put on the 3090. Each made 8.8k samples a
second with the card 80 per cent busy, against 15k each on the CPU with two torch threads
apiece: 26k a second in all against 45k. The policy is a tiny network and the simulation
runs on the CPU either way; three processes queue for the card. The runs went back to the
CPU, resumed from their checkpoints, and the chat model back onto the card.

**First results** (`train/select.py`, 20 fresh 10 s episodes a snapshot):

| run | pick | fresh | metres in 10 s | pose | ships as |
|---|---|---|---|---|---|
| run, warm-started from the 07_01 walker, 90 min | it 7560 | 20/20 | 16.34 (1.63 m/s of 1.93; snapshots up to 19.31) | 0.268 | `run-city-zombie-warm` |
| run ladder, stage 0.6 (1.16 m/s), 60 min | it 3440 | 20/20 | 10.08 (1.01 m/s) | 0.157 | `run-city-zombie-s06` |
| idle, the walk task on the idle clip, 60 min | it 960 | 20/20 | 0.17 | 0.098 | `idle-city-zombie` |
| run ladder, stage 0.8 (1.54 m/s), 60 min resumed | it 7840 | 20/20 | 14.01 (1.40 m/s) | 0.163 | `run-city-zombie-s08` |
| run ladder, stage 1.0 (1.93 m/s), 60 min resumed | it 17200 | 20/20 | 16.50 (1.65 m/s) | 0.183 | `run-city-zombie-ladder` |
| run at 0.8, warm-started from the 07_01 walker, 60 min | it 5320 | 20/20 | 14.95 (1.49 m/s) | 0.291 | `run-city-zombie-warm-s08` |
| sleep, the walk task on the sleep clip, 60 min | it 1080 | 20/20 | 0.22 | 0.098 | `sleep-city-zombie` |

All seven shipped and were published at 11:33 (55 scenes). Two ways to a run, both
work: a walker that already moves has the gradient the run reward lacks from standing
(the warm starts, 1.63 and 1.49 m/s, pose 0.27 to 0.29), and the ladder gets the same
speed with a third less pose error (1.65 m/s at 0.183), because each rung starts inside
the previous rung's gradient and the stride is the run's from the first. The ladder is
the recipe for the next body's run. Idle and sleep as the walk task worked first time,
as the walk always has on this body.

## The run past its clip, 2026-11-04 (D-92)

The city zombie's run (`run-city-zombie-kerb`, the ladder's run given the hand-over and kerb
rounds) ran 1.77 to 1.84 m/s charging in the town, and a quicker clip given to it at play
bought little (D-87). So the ladder was taken on past the clip's own rate: the clip at 1.25 of
its rate (`run-city-zombie-s125`, 2.41 m/s), an hour on two cores resumed from the run's end;
at 1.5 (`run-city-zombie-s150`, 2.89 m/s), an hour from that; then the kerb and hand-over
round at 1.5, two hours. The speed stages kept the hand-overs (from the floor and from the
idle's or a town walk's stride), so each could be measured in the town as the brain uses it.
On two pinned cores at nice 19 beside the live game, an hour was 1,600 to 1,900 iterations
(6.7 to 7.8 million samples).

The lab's 20 fresh 10 s episodes (`lab policy`; handed over with `LAB_FROM` set to the town's
two walks, from the floor with `LAB_FROM_FLOOR` set to the two get-ups, across a kerb with
`LAB_KERBS` at 1; each at share 1):

| policy | fresh: up, m | from the walks | from the floor | across a kerb | pose |
|---|---|---|---|---|---|
| `run-city-zombie-kerb` (before) | 20, 17.71 | 17, 17.64 | 18, 15.26 | 20, 17.68 | 0.177 |
| stage 1, 1.25, snapshot 49,500 | 20, 22.10 | 20, 24.74 | 19, 19.53 | 19, 21.04 | 0.181 |
| stage 2, 1.5, snapshot 50,900 | 20, 26.93 | 20, 29.50 | 19, 24.30 | 15, 20.40 | 0.193 |
| stage 3, the kerb round, snapshot 52,400 (`run-city-zombie-s150-kerb`) | 20, 26.62 | 20, 29.23 | 19, 24.19 | 20, 26.36 | 0.192 |
| the next rung, 1.75, snapshot 55,800 | 20, 30.45 | 20, 33.15 | 19, 27.30 | 15, 23.45 | 0.192 |
| its kerb round, snapshot 58,200 (`run-city-zombie-s175-kerb`) | 20, 29.87 | 19, 30.91 | 19, 27.45 | 18, 27.07 | 0.197 |

Each stage made most of its speed in its first quarter hour (stage 1's snapshot 48,100 already
21.02 m fresh) and held it; the kerb round won back the kerb (15 of 20 after stage 2) for no
speed, and its later snapshots were no better than its first half's. The town's numbers for
each stage are in D-92.

The next rung the same night (D-92's addition): the clip at 1.75 of its rate
(`run-city-zombie-s175`, 3.37 m/s), an hour from the kerb round's end (2,621 iterations, 10.7
million samples), then its kerb round, stopped at 41 minutes once its snapshot 58,200 had
passed in the town. About a tenth faster again in the lab and in the town's charges.

## What is not in it

Any change to how the body is built; any behaviour on gorymatter.com; the trainer on any
server's path; a policy driving anything but the lab until it beats the baseline on the ladder.
