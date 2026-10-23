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
  per tick, a 20 to 120 N·s shove at the chest every two seconds from the first. *Climb*: that,
  plus forward speed and the pelvis's rise toward the step's height until both feet stand on
  it, a bonus of five then, and stillness after. Deterministic by seed; the test says so.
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

## What is not in it

Any change to how the body is built; any behaviour on gorymatter.com; the trainer on any
server's path; a policy driving anything but the lab until it beats the baseline on the ladder.
