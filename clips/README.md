# Reference clips

GMCL files: a header line (`gmcl 1 name N frames F rate R speed S cyclic C`) and one line per
frame of 31 radians, one per action axis in `learn::joint_angles`' order. The lab turns them
into the action's units with the body's own joint bounds when it loads them
(`motion::DataClip`), so a pose the body cannot reach is clamped there.

`walk.gmcl` is the walk the demo shows and `policies/walk-human.gmpl` tracks; the others are
the trials compared. All were retargeted by `train/retarget.py` from the CMU Graphics Lab
Motion Capture Database (http://mocap.cs.cmu.edu), subject_trial in the name. The data used
in this project was obtained from mocap.cs.cmu.edu. The database was created with funding
from NSF EIA-0196217. It is free for any use, including commercial, with that acknowledgement.

| file | trial | subject's description | one stride | speed |
|---|---|---|---|---|
| `walk-07_01.gmcl` (= `walk.gmcl`) | 07_01 | walk | 129 frames, 1.07 s, 0.93 Hz | 1.35 m/s |
| `walk-08_01.gmcl` | 08_01 | walk | 120 frames, 1.00 s | 1.57 m/s |
| `walk-35_01.gmcl` | 35_01 | walk | 135 frames, 1.12 s | 1.29 m/s |
| `walk-104_02.gmcl` | 104_02 | neutral male walk, exact footfalls | 152 frames, 1.27 s | 0.88 m/s |
| `walk-02_01.gmcl` | 02_01 | walk | 133 frames, 1.11 s | 1.14 m/s |
| `walk-05_01.gmcl` | 05_01 | walk | 146 frames, 1.22 s | 1.00 m/s |
| `walk-06_01.gmcl` | 06_01 | walk | 146 frames, 1.22 s | 1.06 m/s |
| `walk-12_01.gmcl` | 12_01 | walk | 155 frames, 1.29 s | 0.91 m/s |
| `walk-16_15.gmcl` | 16_15 | walk | 141 frames, 1.18 s | 1.11 m/s |
| `walk-16_21.gmcl` | 16_21 | walk | 115 frames, 0.96 s | 1.69 m/s |
| `walk-38_01.gmcl` | 38_01 | walk | 135 frames, 1.12 s | 0.96 m/s |
| `walk-39_01.gmcl` | 39_01 | walk | 124 frames, 1.03 s | 1.51 m/s |

The stride's autocorrelation (how cleanly the trial repeats) was 0.98 or better for all but
05_01 (0.94), 38_01 (0.96) and 104_02 (0.84); 69_01 (0.30) and 82_11 (0.70, a start from
standing) were dropped.

## Getting up from the floor

Three of the index's get-ups, retargeted whole (2026-10-28): the clip plays once and holds
its last frame, a stand. A clip that starts on the floor carries how the pelvis lies at its
first frame (`lie qx qy qz qw` in the header, the root's world rotation as a quaternion,
written by `retarget.py` when the root's up points less than halfway up), and the get-up
task starts its episodes with the body laid down in that first frame, so the rise tracked
is the capture's from the position the capture started in.

Each frame also carries the capture's pelvis (`root 2`: its height as a share of the last
frame's, its up vector's Y, and its world rotation as a quaternion). The reward pays for the
height and the up; the rotation lets training start an episode anywhere in the rise
(`LAB_RSI`, the share of episodes that do), posed and turned as the capture was then.

| file | trial | starts | frames, length |
|---|---|---|---|
| `getup-111_06.gmcl` | 111_06 | face down | 1524 frames, 12.7 s |
| `getup-140_01.gmcl` | 140_01 | face down | 830 frames, 6.9 s |
| `getup-140_08.gmcl` | 140_08 | on its back | 898 frames, 7.5 s |
| `getup-139_16.gmcl` | 139_16 | face down | 653 frames, 5.4 s |
| `getup-139_17.gmcl` | 139_17 | face down | 719 frames, 6.0 s |
| `getup-140_02.gmcl` | 140_02 | face down | 937 frames, 7.8 s |
| `getup-139_18.gmcl` | 139_18 | on its side | 854 frames, 7.1 s |
| `getup-140_04.gmcl` | 140_04 | on its side | 1103 frames, 9.2 s |
| `getup-140_03.gmcl` | 140_03 | on its other side | 1023 frames, 8.5 s |

Which way each starts is read from the lie's turned axes (2026-10-29): the pelvis's
forward points 0.96 down for 140_01, 140_02, 139_16 and 139_17 (CMU: get up face down), 0.97
up for 140_08 (on its back: the brain's get-up rises from the back, never from the front),
111_06 starts with its pelvis's up pointing nearly straight down, and the pelvis's
sideways axis points 1.00 down for 139_18 and 140_04 and 0.98 up for 140_03 (on one side,
then the other).

Trials worth retargeting next, from the same index: `13_35`..`13_38` and `14_21`..`14_23`
(climb 3 steps), `83_27`..`83_32` (walk forward stepping up stairs), `83_03` (large step to a
short ledge), `83_01` (large sidestep to the right), `91_59` (360 small stumble), `104_13`
(stumble walk), the rest of `111_06`..`08`, `139_16`..`18` and `140_01`..`09` (get up from
the floor, face down, on the side, on the back).

## Stepping up (D-108)

`stepup-88_02.gmcl` is CMU 88_02 ("backflips, jump onto platform, handstands, vertical
pushups") from 23.3 to 25.5 s (frames 2796 to 3060): from a stand, three quick steps, the right
foot up onto a platform, a push, the left up beside it, standing on top. Its top is 0.63 m
where the feet stand on it. Retarget with `--nowarm` (`warm 0` in the header: tracked at full
amplitude from its first frame, for the step itself is under a second in) and `--add
rfoot=-180,-180`: this capture's right foot reads rx −181, rz 182 standing, its sole turned up
about its own length (the foot's ends lie where they should; the rotation is the markers'),
and retargeted as it is the foot sat at ±180°. `stepup-88_02-warm.gmcl` is the same frames
scaled in over the first second as every other clip is, the comparison.

The other trials surveyed for a single step of 0.4 to 0.6 m (the lower foot's height through
each, from the capture's own skeleton) had none: 83_03 ("large step to a short ledge") and
83_25 and 83_26 rise 0.15 to 0.16 m; 83_27 climbs stairs to 0.37 m; 13_35 and 14_21 ("climb 3
steps") go up by about 0.21 m a step to 0.65 m; 15_02, 40_06, 40_07, 41_07 (a stepstool) and
143_17 go up a tier of about 0.2 m and then one of about 0.4 m, never straight to the top.
88_02's subject is an acrobat and comes at it quickly (1.11 m of the pelvis in the 0.7 s
before the foot lands on top).

## Clips from the models' own animations

`train/anim.py` retargets an animation that came with a model the same way, from the
rig's rotation of each bone against its rest pose (an FBX's curves, or a glTF exported by
`train/blend2glb.py --anim`); the speed is read from the feet, so a walk animated in place
reads the same as one that travels.

| file | source | one cycle | speed |
|---|---|---|---|
| `walk-city-zombie.gmcl` | `Walking.fbx` in the Male City Zombie pack (Rikindle3D, OpenGameArt, CC0): a Mixamo zombie walk on the model's rig, `--loop` | 46 frames at 30 a second, 1.53 s | 0.41 m/s |
| `walk-city-zombie-b.gmcl`, `idle-city-zombie.gmcl` | the same pack's second walk and `Zombie Idle.fbx` | 119 and 131 frames at 30 a second | 0.23 m/s and 0 |
| `run-city-zombie.gmcl` | the pack's `Zombie Running.fbx`, `--start 0 --end 24 --loop`: the file holds one stride and then a hold of three seconds (the first cut, `--loop` over all 122 frames, was a 4 s shuffle at 0.38 m/s; found 2026-10-27, "i want to see the city zombie run also") | 24 frames at 30 a second, 0.80 s | 1.93 m/s |
| `run-city-zombie-s06.gmcl`, `run-city-zombie-s08.gmcl` | the run with its rate at 0.6 and 0.8 (18 and 24 frames a second), the speed scaled with it: the speed ladder a run policy climbs, each stage resumed from the last (2026-10-28, the run trained outright stood still) | 24 frames, 1.33 s and 1.0 s | 1.16 and 1.54 m/s |
| `run-city-zombie-s125.gmcl`, `run-city-zombie-s150.gmcl` | the run with its rate at 1.25 and 1.5 (37.5 and 45 frames a second), the speed scaled with it: the ladder taken on past the clip's own rate (2026-11-04, D-92) | 24 frames, 0.64 s and 0.53 s | 2.41 and 2.89 m/s |
| `run-city-zombie-s175.gmcl` | the run with its rate at 1.75 (52.5 frames a second), the ladder's next rung (2026-11-04, D-92 addition) | 24 frames, 0.46 s | 3.37 m/s |
| `sleep-city-zombie.gmcl` | the idle through `train/clipedit.py`: `--arms 0.4 --trunk 0.6 --hip 0.6 --knee 0.6 --stoop 0.45`, the rate set to 12 (the sway at two fifths speed): asleep on its feet | 131 frames at 12 a second, 10.9 s | 0 |
| `walk-07_01-servo.gmcl`, `walk-16_15-servo.gmcl`, `walk-12_01-servo.gmcl`, `walk-104_02-servo.gmcl` | the captures through `clipedit.py`: `--arms 0.1 --trunk 0.4 --hold 0.1 --stoop 0.15` (`07_01`: `--arms 0.15 --trunk 0.3 --hold 0.12`), the stepper look | as the captures | as the captures |
| `walk-07_01-march.gmcl` | `clipedit.py --arms 0 --trunk 0.2 --knee 0.6 --feet 0.4`: too short a stride, its walker stands | as 07_01 | as 07_01 |
| `walk-16_15-robot.gmcl`, `walk-07_01-robot.gmcl` | `clipedit.py --arms 0 --trunk 0.1 --hold 0.2 --stoop 0.1`, then the rate and speed at three quarters: the cyborg's heavy gait, every pose held a fifth of a second (2026-10-27: "heavier and slower, more controlled, zero flailing, just perfect swivels") | 1.57 and 1.43 s | 0.83 and 1.02 m/s |
| `walk-lq-zombie.gmcl`, `run-lq-zombie.gmcl` | LibreQuake's zombie (`lq-zombie.blend`, exported with `--anim`): Quake's `walk1..19` and `run1..18`, frames 16..35 and 35..53 of the one action | 19 and 18 frames at 10 a second, 1.9 s and 1.8 s | 0.31 and 0.66 m/s |
| `walk-quake-zombie.gmcl`, `run-quake-zombie.gmcl` | Quake's own zombie (`progs/zombie.mdl`, lab and demo only, `bodies/README.md`): `walk1..19` and `run1..18`, frames 15..34 and 34..52, fitted part by part from the vertex frames by `train/idpo.py` (`--rest-frame 0`) | 19 and 18 frames at 10 a second, 1.9 s and 1.8 s | 0.32 and 0.24 m/s from the feet (the game slides the running zombie faster than its feet carry it) |
| `run-lq-player.gmcl` | LibreQuake's player: `axrun1..6`, frames 1..7 (the player has no walk) | 6 frames at 10 a second, 0.6 s | 1.61 m/s |
| `walk-lq-enforcer.gmcl`, `run-lq-enforcer.gmcl` | LibreQuake's enforcer: `walk1..16` (frames 8..24), `run1..8` (24..32) | 16 and 8 frames, 1.6 s and 0.8 s | 0.76 and 1.53 m/s |
| `walk-lq-ogre.gmcl`, `run-lq-ogre.gmcl` | LibreQuake's ogre: `walk1..16` (frames 10..26), `run1..8` (26..34) | 16 and 8 frames, 1.6 s and 0.8 s | 0.54 and 0.63 m/s |
| `walk-lq-soldier.gmcl`, `run-lq-soldier.gmcl` | LibreQuake's grunt: `prowl1..24` (frames 91..115, a crouched creep, hips flexed 18 to 87 degrees), `run1..8` (74..82) | 24 and 8 frames, 2.4 s and 0.8 s | 0.71 and 2.19 m/s |
| `walk-lq-knight.gmcl`, `run-lq-knight.gmcl` | LibreQuake's knight: `walk1..14` (frames 54..68), `runb1..8` (10..18) | 14 and 8 frames, 1.4 s and 0.8 s | 0.92 and 1.95 m/s |
| `walk-lq-hknight.gmcl`, `run-lq-hknight.gmcl` | LibreQuake's hell knight (2.1 m tall): `walk1..20` (frames 10..30), `run1..8` (30..38) | 20 and 8 frames, 2.0 s and 0.8 s | 0.61 and 2.27 m/s |

The LibreQuake clips (GPL, as the models in `bodies/README.md`) are read at Quake's ten
frames a second (`--rate 10`, whatever rate the `.blend` was saved at), with the cut's
`--map`, `--drop` and `--forward`, except the grunt, whose animation faces `+x` where his
rest export faced `-x` (with `-x` his knees bend backward and his feet walk him in reverse).
The sequences were placed by Quake's frame order and checked on the hips' flexion: a walk
alternates the two hips, a stand holds them. Each clip is the one cycle, `--loop`.

## Candidates (`candidates/`)

Captures retargeted for the owner to pick from before anything is trained on them
(2026-10-29). Previews of them posed with no physics were on the lab page for a day; the
owner took them off (the demo shows only physics-driven policies). All are CMU trials, retargeted with `--root` (the pelvis's
lie, turn and travel, `root 3`); subjects 79 and 80 with `--rate 60`.

| file | trial | what |
|---|---|---|
| `fours-54_02` | 54_02, 5.0–17.5 s | "bear": on hands and feet, knees up, in two stretches |
| `fours-54_14` | 54_14 | "monkey": a lope, a hand down now and then |
| `crawl-111_03` | 111_03 | crawling on hands and knees, slow |
| `crawl-133_01` | 133_01 | walk, crawl on hands and knees, walk |
| `drag-91_25` | 91_25 | dragging a bad leg (on the spot) |
| `wounded-139_19` | 139_19 | walking on a wounded leg |
| `carry-111_36` | 111_36 | walking, carrying something in both hands |
| `carry-70_05` | 70_05 | walking with a suitcase |
| `chop-80_71` | 80_71 | chopping wood, overhead two-handed swings |
| `dig-80_05` | 80_05 | digging a hole, two-handed |
| `swing-124_07` | 124_07 | a baseball swing |
| `aim-80_03` | 80_03 | raising a gun two-handed and shooting |
| `aim-79_96` | 79_96 | raising a gun and shooting |

No open capture has an all-fours run (CMU's animal pantomimes are acted upright), nor
anyone dragging themselves by the arms; ACCAD's military crawl (CC BY 3.0, BVH) is the
nearest to the last.
