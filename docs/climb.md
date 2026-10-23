# Climbing a step: the closed-loop controller, 2026-10-23

The spike's scripted climb (fixed poses on a fixed clock) put a foot on the step and then sat
back off it. This is the next attempt: a controller that places a foot where it is aimed,
carries the pelvis over it, and shapes each leg by inverse kinematics every tick from where
the body actually is. The body still moves only by the torque its motors may use and the
contact its feet make; nothing sets a position. `cargo run --release -p lab -- climb` runs
the default plan with a trace; `-- climb sweep` runs variants; `-- climb key=value ...`
overrides any field of `climb::Plan`.

## What it does

Six phases, each ending on a condition with a timeout:

1. **Settle** on both feet, two seconds (the body bounces for a second after a spawn).
2. **Shift** the weight over the right foot: both legs are shaped to put the pelvis 2 cm
   short of the right foot's centre line, along a smooth one-second path.
3. **Swing** the left foot along an arc (lift first, then forward) to a point on the step,
   0.14 m past its front edge, from where the hip actually is. It lands within a centimetre
   of where it was aimed, every run.
4. **Push-off**: both legs push the pelvis forward in a crouch to a point 0.2 m behind the
   step foot, the trailing foot pivoting onto its toe, the trunk pitched 0.4 rad forward.
5. **Trail**: the step leg carries the pelvis on up and over its foot while the trailing foot
   swings up beside it. The trailing foot lands on the step.
6. **Rise**: both legs straighten together, then the standing controller takes over.

A frontal hip strategy (trunk roll against the centre of mass drifting sideways) runs in
every one-footed phase, because the feet are too narrow for the ankles to do it.

## What happened

With the default plan the body gets both feet onto the step with the pelvis 0.22 m above
where it started, upright, and then falls to the right during the rise. No variant of the
plan has stood up on the step yet. The run of a few hundred variants found:

- **Jolt frequency-mode springs aside, the motors are stiff enough to jump.** Any step
  change in a leg target from a crouch to straight launches the body: the first rise phase
  (straight legs at once) hopped the body 0.26 m off the step. Leg targets must move along
  paths.
- **An unloaded leg cannot push, it kicks.** Once the mass is over the right foot, the left
  leg has no normal force to push the pelvis with, and its hip torque swings the leg (the
  foot slides inward) and jolts the pelvis instead. The shift has to end the moment the mass
  arrives, with the left foot lifting at once; waiting for stillness only makes it fall.
- **Lateral balance on one foot is the limit.** The foot is 9 cm wide, so the ankle can hold
  at most about 35 N·m of roll; a centre of mass 2 cm outside the foot's edge is gone within
  half a second. The hip strategy helps but has not been enough: the body is already drifting
  sideways at 0.3 to 0.5 m/s when the trailing foot lands, and the two-footed rise cannot
  stop it.
- **A leg pushing against a foot ahead of the hip pushes the body back.** The step leg can
  only pull the body forward over its foot when the foot carries weight and friction, which is
  why the push-off is the trailing leg's job and the trunk leans forward: the lunge to a
  point behind the step foot at crouch height, then the rise, was the first path that got the
  pelvis over the step at all.
- **The trailing hip's extension limit (0.3 rad) tethers the pelvis** to the back foot.
  Releasing that leg after a fixed push time (0.5 s) rather than at the end of the path was
  what let the pelvis move forward.
- **The swing leg inherits the pelvis's tilt** when motors are aimed at relative rotations.
  Pre-turning the swing leg's targets by the pelvis's actual tilt is what makes foot placement
  exact.

## What this means

The engine does what it is asked at every step; the misses are the controller's. A hand-written
plan with twenty parameters places a foot exactly, shifts weight, lunges, and lands both feet
on a 25 cm step; what it lacks is balance under the dynamics it creates, and every parameter
change moves the whole sequence. That is the problem the learned-motion track exists for (gmgof
D-214 step 6): a policy trained in this physics on this body, with standing and then this climb
as its tasks. The lab keeps the hand-written climb as a scenario, both as the demo of what the
body can do and as the baseline a policy has to beat.

A body change worth measuring when that work starts: wider or longer feet, or a stronger ankle
cone (`humanoid::ANKLE_CONE`, 0.6 rad; the climb's `Plan::ankle_cone` sets it per run) change
the lateral margin directly.
