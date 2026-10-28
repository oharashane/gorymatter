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

Trials worth retargeting next, from the same index: `13_35`..`13_38` and `14_21`..`14_23`
(climb 3 steps), `83_27`..`83_32` (walk forward stepping up stairs), `83_03` (large step to a
short ledge), `83_01` (large sidestep to the right), `91_59` (360 small stumble), `104_13`
(stumble walk), `111_06`..`08`, `139_16`..`18` and `140_01`..`09` (get up from the floor,
face down, on the side, on the back).

## Clips from the models' own animations

`train/anim.py` retargets an animation that came with a model the same way, from the
rig's rotation of each bone against its rest pose (an FBX's curves, or a glTF exported by
`train/blend2glb.py --anim`); the speed is read from the feet, so a walk animated in place
reads the same as one that travels.

| file | source | one cycle | speed |
|---|---|---|---|
| `walk-city-zombie.gmcl` | `Walking.fbx` in the Male City Zombie pack (Rikindle3D, OpenGameArt, CC0): a Mixamo zombie walk on the model's rig, `--loop` | 46 frames at 30 a second, 1.53 s | 0.41 m/s |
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
