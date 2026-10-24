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

## What is not in it

Any change to how the body is built; any behaviour on gorymatter.com; the trainer on any
server's path; a policy driving anything but the lab until it beats the baseline on the ladder.
