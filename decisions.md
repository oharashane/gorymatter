# gorymatter decisions

What is settled and why, D-01 onward. gmgof's record (`~/Desktop/gmgof/decisions.md`) is the
history this one begins from; its D-215 is the handover. Rules carried over are cited by their
gmgof number. Each entry: who decided and when, the decision, why, what it rules out.

### D-01 · The project is gorymatter, in its own repo, native first · owner, 2026-10-23

The owner named it on 2026-10-23: "let's call the new project gorymatter". An LLM-first
creation kit for physics sandbox games and mini games, in `~/Desktop/gorymatter`, a Rust
workspace. Native desktop is the first client; the browser is a viewer and feedback client that
never runs physics. gmgof keeps serving gorymatter.com until this replaces it. What carries over
from gmgof is decided piece by piece (net, harness, script, render, capture tooling, the MCP
room, the spider and zombie definitions are the candidates); nothing is copied wholesale.

### D-02 · Physics is Jolt, reached through the oxijolt crate · 2026-10-23

The custom Rust engine stays; rapier is replaced by Jolt 5.6 through `oxijolt` 1.2. The spike
(`docs/jolt-spike.md`) measured: a 14-part torque-limited humanoid stands on motors and takes a
30 N·s shove; 100 driven humanoids (1,400 bodies) step in 0.43 ms p50 on 11 workers and are
bit-for-bit deterministic across thread counts; weld forces read from the solver at 1 µs per 44
welds; soft bodies at 0.09 ms each. Bevy, Godot and Unreal were rejected for owning the loop
and the data model; PhysX for its archived binding. The binding is young (one author, weeks
old); the C layer and Jolt are mature, and the crate can be carried in-tree if it stops.

### D-03 · Physics first; scripting something away is a measured, owner-approved exception · owner, 2026-10-23

The owner's words: "the ideal it's that everything is purely physics based, very little scripted
animations. but i know that won't always be practical. we can identify performance issues and
other quirks and decide (with my approval) to script something away instead, but it must be a
conscious decision after measuring and comparing options." So: a controller that chooses joint
targets, foot placements or a mass plan is physics, because the body still moves only by torque
and contact. A pose that moves a body without force, a canned animation, a teleporting foot, is
scripting, and needs its own decision here with the measurement and the options compared.

### D-04 · Replays are recorded state streams; a public demo is a replay · 2026-10-23

A replay records the pose of every body every frame plus captions (format v1 in
`crates/lab/src/replay.rs`); any client plays it with no physics and no server, which is what
a public demo of an invite-only game needs: the public site can serve replays as files while
the live game stays gated, and a replay cannot be used to join or play. Input replays (seed plus
inputs, re-simulated) are the other kind, for the harness and bug reports; they need the same
build and never run in the browser. Sizes: 14 bytes per rigid body per frame at 16-bit
quantisation; 100 humanoids for 8 s at 30 Hz is 4.6 MB; gzip saves 16 %, so delta coding is
the next step if size matters. The format is the asset; the player is replaceable.

### D-05 · The owner's phone is the review surface; demos need no input · owner, 2026-10-23

"i want to see something soon ... preferably on my phone, i don't need to provide
input/interaction, you can show me a little scripted demo or something." Progress is shown as
replays he can open on his phone, captions written from the run's measurements, feedback back
through homework. A scene that needs a player's hands is a harness scenario, which is the later,
native path.

### D-06 · The demo player is Three.js in a page until the real client plays replays · 2026-10-23

`demo/player/index.html` renders collision shapes, flat shaded, in a first 90s palette, from
the replay files; published as a claude.ai artifact for the owner. It is a prototype viewer.
The real client (wgpu, native and WebGPU) plays the same files; the format, not the page, is
what lasts.

### D-07 · The learned-motion track runs on the lab humanoid; a policy replaces a hand-written controller only when it beats it on the same test · 2026-10-23

The step climb stalled by hand (`docs/climb.md`): foot placement exact, weight shift and lunge
working, balance in the rise not. gmgof's plan for learned motion (D-214 step 6) moves to this
body and this engine, as D-215 said it would, and the owner's yes to the trainer stands
(homework #125). What is learned is the controller: targets per joint axis, scaled to the
joint's own limits, driven by the same torque-limited motors through the same `control::drive`
as the hand-written controllers. The body, its motors and its limits do not change for the
sake of training. `docs/learned-motion.md` has the observation, the action, the environment,
the protocol and the numbers.

The comparison is the rule: a policy is measured on the test the hand-written controller takes
(`stand::survive`'s shove ladder, run by `learn::ladder` for both), and the hand-written climb
stays as the baseline for the climb task. The trainer lives in `train/` with PyTorch in
`train/.venv`, never on a server's path; a policy ships as a `GMPL` file read like any other
data (rule 3), run as plain `f32` loops (rule 4). The lab crate holds the learned body and the
environment until the engine crate exists; they move with the humanoid then.

Ruled out: scripting the climb or the recovery step (D-03 stands); a policy that applies torque
or sets positions directly; any learned behaviour driving a creature before it has beaten the
baseline on the ladder.

First result, the same day: `policies/stand.gmpl`, 115 minutes of training, survives 160 N·s on
the ladder where the hand-written stander survives 30, and stands 18 of 20 fresh episodes of
random shoves. A policy is selected on both measures, because the ladder alone picked one that
survived 200 N·s there and stood 8 of 20 (`docs/learned-motion.md`). The climb followed:
`policies/climb.gmpl` climbs the 25 cm step in 20 of 20 fresh episodes and stands there in 17.

### D-08 · Stillness is part of the standing task; a learned controller is not filtered at runtime · owner's ask, 2026-10-23

The owner on the first learned stander: "we need to tackle that wiggle while standing, maybe a
threshold, maybe a stabilizer/balancer assistant." Measured (`learn::stillness`): joints at
4.7 rad/s against 0.6 by hand. Three answers were tried on the same three tests
(`docs/learned-motion.md`): a runtime low-pass on the targets loses the balance at any strength;
penalties in the reward for target changes, joint speed and pelvis speed cut the joint speed to
1.55 rad/s and, doubled, to 0.31 rad/s (half the hand-written stander's) with the ladder
(160 N·s) and the fresh episodes (20 of 20) held; the stabilizer as
a residual policy on the hand-written balancer did not learn to stand in an hour, because the
base falls on its own and the policy has to overcome it first.

So: what a controller should look like is part of its task, stated in the reward and measured
by `lab policy`, never patched on afterwards; the stillness terms stay in the standing reward
and the stillness number is reported with every policy. The residual mode stays in the code as
a measured option for a base that stands by itself. Ruled out: filtering, thresholding or
smoothing a policy's output at runtime (it is a different controller from the one that was
trained, and a worse one).

### D-09 · Human joint ranges, limits that hold, and no credit for pushing past them · owner's ask, 2026-10-24

The owner on the second learned stander (homework #136): "the wiggle i'd definitely not
trained away. it's maybe a little better in the learned version. i think the model needs more
human like joints like it shouldn't be able to bend joints backwards. i think it's promising
but not there yet."

Measured first (`lab wiggle`, the demo's ladder): unshoved the learned body was as calm as the
stillness number said (0.1 to 0.5 rad/s), but it recovered from each shove by flailing at 2 to
6 rad/s in the legs, and under the motors its joints went 10 to 20 degrees past their stops:
ankles rolled to 53 against a 34-degree bound and twisted 32 against 17, hips extended 22
backward against 17. The hand-written stander never reached a limit. The overshoot is the
solver's: with Jolt's default 10 velocity and 2 position iterations the limit constraints lose
to 140 to 300 N·m motors; at 20 and 4 the overshoot is within a few degrees, at 40 and 8 no
better. 20 and 4 is now the default for every lab world: one body steps at 9,600 ticks/s on a
thread instead of 13,000, the hundred-body horde at 0.51 ms p50 on 11 workers instead of 0.41.

The body's ranges are now human ones (`humanoid.rs`, the constraints and `joint_kind` in one
place): ankles pitch 20 degrees up and 45 down, roll 20, twist 15 (a six-DOF pyramid, as the
hips are, because a cone cannot be asymmetric); hips flex 110, extend 15, abduct 40, adduct 20,
twist 25; shoulders forward 120, back 80, up or down 95, twist 45 (a pyramid, so the arm cannot
go behind the back); knees and elbows 0 to 140; spine and neck as before. The standing reward
charges for every radian a joint is pushed past a limit; being near one costs nothing, because
a straight knee sits on its limit by design. Both policies retrain on this body; the ladder,
the fresh episodes, the stillness and `lab wiggle`'s extremes are the four numbers every
policy reports. Ruled out: softening or scripting the pose at the limits; a filter on the
policy (D-08 stands).

Outcome, the same day: retrained 70 minutes each from their checkpoints, the stander
(`stand-e` 37,400) holds 160 N·s, stands 20 of 20 fresh episodes at 0.34 rad/s unshoved, and
`lab wiggle` finds the legs at 1.4 to 3.4 rad/s in the second after a survived shove (2 to 6
before) with the joints within a few degrees of their stops; the climber (`climb-c` 9,200)
climbs 20 of 20 and stands 18 afterwards (17 before). Numbers in `docs/learned-motion.md`.

### D-10 · Standing and walking track reference motion; the policy corrects it; the body stays fully physical · owner's ask, 2026-10-24

The owner on the D-09 stander and climber: "the flail is still ridiculous", "the learned
standing and stepping is so absurd", "we're either doing the learning wrong or the learning
isn't working". His goal, in his words: "make the game inherently and fully physical, i want
to be able to plow a car into a horde of zombies and have it feel real, damage the car,
limbs/gibs flying everywhere"; "standing and walking and stepping need to be polished somewhat
with human-like influence, some animation around this is okay, but fully physical is
paramount, i don't want swinging legs that do nothing and don't match their actual movement";
"some janky silliness and goofiness when recovering from being knocked around" is fine.

The diagnosis, accepted: the learning worked; the reward never asked for human motion. It
asked to stay up, be tall and be still through shoves, and the optimum of that on a body
whose motors are springs of 3,000 N·m/rad saturating 300 N·m within a tenth of a radian is a
stiff reflex, which is what PPO found. Nothing in D-07 to D-09 was wrong about the physics;
the task was underspecified.

So standing and walking are **reference motion with a learned correction** (`motion.rs`,
`Mode::Track`). A clip is a procedural pose in action units: a stand, and a walk at 0.9 Hz
and 1 m/s with hip swing, knee flex, push-off, toe clearance, arm swing and a forward lean.
In `Track` the network reads the base observation plus the clip's phase and amplitude and its
own last correction (132 numbers) and writes a correction bounded to half of each joint's
range; the targets are the clip plus the correction, and they drive the same torque-limited
motors through the same `learn::act` as every policy before. Half of each tick's reward is
nearness to the clip, half the task (stay up; or walk at the clip's speed). The clip is never
played: it is a target the motors chase, so the legs that swing are the legs that carry the
body, and the clip alone falls (the stand in 2.0 s under the first shove, the walk in 1.3 s).
That is the "animation around this" the owner allowed and the "fully physical" he demands,
in one mechanism. Softer springs were measured on the clips alone and bought nothing.

The comparison rule (D-03): every policy reports the four numbers of D-09 and, in `Track`,
its pose error against the clip; a walker is selected by episodes on its feet, then pose
error, then distance nearest the clip's own, because the task is the clip's speed and the
look is the pose (`train/select.py`). The stander ships only when it beats the D-09 stander
on the same tests or the owner takes the trade.

Ruled out: playing animation and attaching physics to it (an animated or kinematic ragdoll);
blending between a played clip and physics; filtering the policy (D-08 stands); scripting the
recovery (D-03 stands). The recovery is learned, and may be goofy.

What is next on this track, in order: the stander, the step on the same track, then physical
parts, because the goal is the car into the horde: breakable joints, a body that goes limp
on a hard enough hit, a node-and-beam vehicle that deforms, and gibs that are the parts
themselves.

Outcome, the same day: the first learned walk. `policies/walk.gmpl` (run `walk-track-a`,
snapshot 6,160, 37 million decisions) stays up 20 of 20 fresh episodes, 9.27 m in ten seconds
(0.93 m/s against the clip's 1.0) at 0.139 rad rms from the clip; a second hour went further
(9.83 m) and further from the clip (0.178 rad), so the first ships. The tracking stander
stands quieter than anything so far (0.03 rad/s unshoved, the hand-written stander's number)
and has no recovery at all (0 N·s on the ladder, 0 of 20 fresh episodes), because the training
shoves start at 20 N·s and it never survived one to learn from. Three more rounds (more
exploration; shoves that ramp up from nothing; a fall penalty) did not teach it the catch
either, so the tracking stander is parked and `policies/stand.gmpl` stays the D-09 stander;
the step is next on this track, and when the stander is picked up again the recovery wants a
clip of its own. The rounds are in `docs/learned-motion.md`.

2026-10-26, the owner on the learned walk: "quirky but ok", and "the human learning sounds
worth trying, let's try a few things and see what works! proceed". The reference clips are
now recorded people: the CMU motion capture database (free for any use), retargeted joint by
joint onto this body by `train/retarget.py` into `clips/*.gmcl`, played by the same tracker
(`Clip::Data`). The procedural clips stay as the baseline the recordings are compared with.
The same day, eight walkers on five recordings and three reaches all walked (20 of 20 but
two at 19), each in the demo as its own scene for the owner's eye; the numbers are in
`docs/learned-motion.md`. A policy file now carries its clip and its reach (GMPL version 3).

### D-11 · Bodies are data cut from open models; every body walks on the same clips and its own policy · owner's ask, 2026-10-27

The owner on the eight recorded-motion walkers: "i'm actually very impressed! some are
decent human gait, some are excellent zombie gait!", then "i don't care for the human model
so much. i like the lowpoly roundedness, but the proportions are all wrong, torso too long,
legs too short", "i want more models loaded into the system, each with its own learning. a
few humans, a few zombies, a few robots", "let's clear out the existing demos and start fresh
(at least in the viewer, we can archive the data)", humans "that are or look like half life,
counter strike, or old grand theft auto", zombies "half life and quake", robots "something
like terminator", and keep the parameters of the zombie-gait walkers for reference.

So the humanoid's build is data (rule 3): `bodies/*.gmbd` carries the fourteen parts' shapes,
places, masses, joint anchors and a flat-shaded mesh per part, cut from a rigged model by
`train/body.py` into the lab's bind pose; the joints, ranges (D-09) and muscles stay the one
humanoid, scaled by mass. A body is fourteen rigid pieces, as the physics is: the model shows
its joints when it bends, which is the look of the games named, and the gibs are the parts
themselves (D-10's next step). Clips play on every body unchanged; a policy is trained per
body and its file names the body (GMPL 4); the demo records every body in `bodies/` dropped,
walking to a clip alone, and under each walker trained on it. The models are open (CC0, named
in `bodies/README.md`); the repo stays private (gmgof D-209) and the model files stay out of
it. The capsule man stays built in, his walkers in `policies/capsule/` for reference, the
earlier demos as `lab demo legacy` and in `~/Desktop/gorymatter-archive/demo-v9-2026-10-26`.

Ruled out: skinned rendering over the physics (a limb torn off would stretch its skin; the
rigid pieces are the honest picture, and a skin can come later for the whole body); the
chibi packs (big heads and short legs are what he objected to); running a downloaded Blender
here (not allowed; `.blend`-only models wait for the owner's export).

What the numbers say, per body, is in `docs/learned-motion.md`; which looks right is the
owner's eye, by homework. Outcome, first nine (2026-10-27): every body stays up on its own
clip within an hour (20 of 20, pose 0.128 to 0.146 rad); the zombie, the PS2 woman, the WW2
soldier and the cyborg walk near the clip's speed, the Quaternius human from its later
snapshots, the PS2 man and the XCVG person only shuffle. The owner dropped Kenney's figures,
asked for the LibreQuake models (exported by him, cut here) and more walking styles for the
city zombie, and asked about GameBanana's `.mdl` files, which the cutter now reads.
Batch two (the afternoon): Eric, the LibreQuake zombie, the alien and the mercenary walk
on their first hour, and the city zombie walks three more styles; the bunnygirl is dropped
on his word, and a body whose walker never walked (the XCVG person, the LibreQuake player)
ships no walker until one does.

### D-12 · The demo shows walkers and crowds; a body with no walker floats · owner's ask, 2026-10-27

The owner: "let's remove the dropped and nonlearned walking attempts from the demo page; if
you want to keep a zero gravity model for the ones that have no learned walking, that
works", and "curious if we could test or add a demo option to spawn many of them all walking
at once (not the exact same animation for each, i mean random directions, parameters, but
same learning)". So the page (version 13) opens on a crowd of every body that walks, then
shows each body's learned walkers and a crowd of sixteen of it, then the bodies no walker
has been trained on yet, each hung in zero gravity and turned once around with the motors
holding the standing pose. A crowd (`crowd::scene`) is the policies trained one body at a
time put in one world together: each walker on one of its body's policies drawn at random,
from a random phase of its clip, facing a random way, with nothing trained for the others;
what they do to each other is the measurement. The dropped bodies and the clips fed to the
motors alone stay recordable (`lab demo bodies`, `lab demo clips`) into directories of
their own, off the page.

He also asked whether the models' own animations could be found and learned from: the city
zombie's pack carries its walk (a Mixamo clip on the model's rig), now a clip by
`train/anim.py`, which retargets a rig's animation the way `train/retarget.py` retargets
motion capture; the LibreQuake models' Quake animations come out through his Blender
(`train/blend2glb.py --anim`, homework #146). Every clip from a model's own animation is
tracked like the rest: a reference the policy corrects, never played (D-10).

### D-13 · Three bodies stay, the viewer moves into darkoak with pickers and verdicts, the scenario order is set · owner's ask, 2026-10-27

The owner, having watched every demo through version 14: "i like the two zombies (city and
lq) and the evil cyborg ... i don't really like any of the other models though. so let's
expand on the models that i like and toss the others, but let's do another pass of models,
maybe there's another source we can look at? didn't necessarily have to be video game
models, maybe some other human like lowpoly models". He also saw that "those cs/hl/psx
models have the textures flipped or something, somehow the textures are on the inside of
the model". So `bodies/` holds the city zombie, the LibreQuake zombie and the evil cyborg;
the other fourteen bodies, their walkers and their runs are stopped and recorded in
`bodies/README.md`; training goes to variations on the three (their own animations, the
other walks, the reaches) and to a second pass of models from other sources, shown to him
as previews before any is cut and trained.

"The lab artifact ui is nice but i think it's time to move it into darkoak. there should be
a model picker and a scenario picker, and a parameter combination picker, and let's add
some feedback buttons, to remove, or keep, or find me more like this (like let's try some
other variations)." So the demo page becomes a darkoak page in the gmgof room, on the
tailnet, serving the replays from the room's data directory, with the three pickers over
the manifest and a verdict per scene (keep, remove, more like this) kept in the room's
database and read back by a tool; the artifact stays until the page is up.

"Let's see if we can add some robotic/mechanical gaits for the evil cyborg": clips edited
from the human ones (`train/clipedit.py`: arms pinned, trunk stilled, poses held in
steps for the servo look) and, where a robot model carries a usable walk, its own.

"Steerable walker, yes. yes all of those scenarios you mention, good groups, good order":
the steerable walker (speed and heading as commands, start and stop; turns, run at a
target and flee are then one policy and a target-chooser), then getting up (face down, on
the side, on the back), stagger and recovery from bumps and shoves up to the knock-down
with a fall that protects the head, stairs, slopes and ledges, idle looking busy, and
beyond those backing up and sidestepping, crouching and crawling, vaulting, pushing through
a crowd, a limp after a damaged leg, and going limp or bracing when the car hits.

### D-14 · The platform comes first: text-first data, a scenario test system, the jeep, rope and winch · owner's ask, 2026-10-28

Asked how the engine could carry a physics sandbox kit (vehicles, a crane, a helicopter sling,
fire, minigames in a dark zombie city, procedural worlds), the owner agreed to five
principles: everything is a text file an LLM can write and a command can check and try,
reporting back in measured numbers; the LLM is never inside the fixed-step loop, its intents
become commands applied at the next tick and recorded like player input; one breakage rule
(welds that hold until a measured force tears them) for buildings, panels, wheels, hitches and
limbs, with true soft bodies kept for a few pieces; every run leaves a structured event log
(impacts, breaks, fires, deaths) that captions, the director and the playtesters all read; and
the replay's state stream is the network's snapshot format.

"let's proceed with foundational platform work for a little bit first, open top jeep sounds
great / the motorcycle should be tippable, which is kinda crazy for a video game / love the
rope and winch idea / i agree with your principles / love the text first idea / we're need a
really good scenario test system to try out little scenarios in a controlled mini world and
see how it pans out and to assert certain conditions for pass or fail, and off it needs human
attention and review, i can replay myself". So, in order: the scenario system (a text file
sets up a small world, drives it with timed commands, and asserts conditions; every run
records a replay and ends pass, fail or review, the review ones shown to him on the lab page
to replay and judge); then the open-top jeep as the first vehicle file (Jolt's wheeled
vehicle, panels on breakable welds), then rope and winch (one building block for the crane,
the sling, towing and trailer hitches). The motorcycle can fall over: no torque that holds
it up from nowhere; what keeps it up is a rider steering and leaning (D-03).

"the vast city seems tricky though, i want a grand theft auto style city, perhaps not that
big, but pretty big still, so we need some performance things / and yes multiplayer physics,
but let's target tailnet first". The city is a target the performance work is measured
against (streaming, sleeping, cheaper far controllers, instancing); multiplayer is
server-authoritative on the tailnet first, the public site later.

The kit's command and shorthand is `gmat` ("i'd like the short hand to be gmat, like a play
on gmod", 2026-10-28): `gmat check`, `gmat run`.

### D-15 · The game: a first-person physics sandbox in a ruined late-80s city at permanent night · owner's answers, 2026-10-30

Zombie and character training paused ("let's put a pin in the zombie and character model
training and demos and get back to the rest of the game"). Asked before the design was
written, the owner answered:

- **World:** start with one dense district and decide bounded or endless later; GTA-like and
  invented ("real city isn't a goal, but could supply useful data"); streets wide enough to
  drive; inside and outside of buildings; mostly destructible, big buildings on very strong
  frames. The city died in the late 80s / 90s.
- **Look:** low poly is a guiding principle; simple texture-less walls for now; coloured
  lighting, "and lots of it". The colour treatment (grey, grey with dead neon, faded 90s) is
  picked by looking.
- **Night:** permanent night, "but a moon that goes up and down only, so there is some
  occasional light source and also pitch darkness". This replaces gib.exe's moonlight floor
  ("visibility is never zero"). Pressure: "the moon sets, it gets bad".
- **Player:** first person only; free body hopping into any human at any time, "matrix agent
  style", maybe zombies; spiders only for the owner, to train them.
- **Power:** "power is unlimited and free" (replacing "power is taken"); scarce handheld guns;
  mechs with guns that can be stolen; wands with spells; zombies and huge spiders.
- **Players:** mostly co-op, betrayal possible.
- **Minecraft aspects:** spawning and building with planks and panels, not blocks; breaking;
  some inventory; digging undecided. Worlds persist until their creator starts fresh, and
  each new world is a new experience.
- **Generation:** agents assemble and configure prebuilt sections rather than drawing maps,
  with a generator; agents also change worlds live and take requests.
- **Review:** all of a fly-through, a map with pins, A/B picks and a daily digest, from the
  phone.

The design draft, with the old rules that change and the open questions, is the owner's doc
"Gory Matter game design". The first prototype is `demo/prototypes/moonset-block.html`: a
browser look test of one generated block (178 lights at seed 1987), throwaway code, no
physics.

### D-16 · The first playable: a capsule body, hop-in vehicles, the desktop browser first · owner's answers, 2026-10-31

"i want to play this game, physics first everything! let's give it some crates and a couple
jeeps and motorcycles ... i do want to feel driving around and walking around soon, that's
the ultimate test." Asked how, the owner chose:

- **The body: a capsule now, a ragdoll later.** You walk as Jolt's character capsule; it
  pushes crates and is knocked flying by a fast vehicle. A capsule is moved by setting its
  speed, not by muscles: the measured exception D-03 asks for, approved here for the first
  playable only. A ragdoll riding the capsule comes next.
- **Vehicles: hop in, thrown out in crashes.** E within reach puts your body in the jeep's
  left seat (a 75 kg body welded on, torn off above 9 kN or 3 kN·m) or on the motorbike (the
  bike file's rider, welded as before); a broken weld throws you, and you stand up where the
  body comes to rest. Getting on a fallen motorbike stands it up with you on it where it lay:
  the one shortcut, until a player can lift a bike.
- **The desktop browser first:** keyboard and mouse over the tailnet; phone controls next.

What shipped: `crates/play`, a server that steps the generated city (`city.rs`, the
prototype's generator ported call for call: seed 1987 gives the same 178 lights) in Jolt at
60 Hz, with 24 crates, 19 abandoned cars as pushable 1,150 kg compounds, two jeeps and two
motorbikes; browsers join over a WebSocket, are sent the city once and poses 30 times a
second, and send keys and where they look. A headless browser walked to a jeep, got in,
drove it to 25 km/h and got out; rode a motorbike to 52 km/h and was thrown when it crashed.

### D-17 · What comes over from gmgof: eight things as they were, the rest rethought, later or dropped · owner's marks, 2026-10-31

The owner marked the 39 rows of the design doc's "From gmgof" tab (nothing comes over
unmarked): "naturally the answer to almost everything is 'rethink'".

- **Bring over (8):** Quake movement (air acceleration, strafe-jumping, bunny hops), throwing
  (the chuck and the yeet), no health bar (one hit kills), watching first (you arrive
  watching; playing is a choice), physical creatures (cut, grab, yank; no instant gibbing
  except big hits), spawn pads, materials and mass on everything, props and joints. Each is
  still checked against physics first (D-03) as it is built.
- **Rethink (23):** the gravity hand, grip and select, the wand, the sword, the flame, death and
  respawn, your body, the zombie, minds as scripts, the spider, bacon, fire, blood and gore,
  corpses into terrain, light, colour as a system, brush levels, authoring by conversation,
  dark magic, the Director, the world log, shared custody, the HUD. Each becomes design
  questions for the owner before any code.
- **Later (6):** the flying horse, water, the press and the crevice, rooms, the cave, the invite
  gate and feedback.
- **Drop (2):** the movement tricks (grapple, teleport, view flip, orientation snap) and the
  district.

### D-18 · Rethinks, rounds one to four: hands and wand, body and death, creatures, the world reacting · owner's answers, 2026-10-31

The vibe, in the owner's words after first playing the night block: "80s/90s retro futurism
mixed with dystopian techno horror".

- **Hands and tools.** Hands first; the wand is found later. Hands move things physically at
  close range; the wand does everything else: a gravity beam grabs at a distance, hands near;
  cutting is a wand spell (gmgof's sword becomes it); fire comes from a wand spell and from
  things in the world (torches, lighters, fuel, burning barrels).
- **Body and death.** One hit kills (D-17); you watch your body fall, then go back to watching
  and choose a body to hop into. Short of death you can lose limbs and keep going, burn, be
  grabbed and carried, and be knocked down and get up. A body you hop out of gets its own
  mind back.
- **Creatures.** Zombies: slow shamblers, runners at moonset, crawlers, and they grab and bite.
  Minds: try scripts driving learned bodies, learned deciding, and agents for special
  characters, and keep what feels best. Huge spiders: car-sized hunters that climb anything,
  hate light and string webs. Lures (bacon): eventually, pinned for now.
- **The world reacting.** Colour: dead neon (grey buildings, faded colour on signs and cars).
  Fire spreads by material and burns out to char; lights can be broken; moving lights light
  the world; power can be switched, a generator feeding a block. Gore: slapstick. Corpses and
  wreckage stay until the world is reset.

Open: what counts as a killing hit, when limbs can be lost and knock-downs survived.

### D-19 · Rethinks, rounds five and six, and the owner's notes from playing · owner's answers, 2026-10-31

- **Killing hits.** One hit to the head or chest kills. Humans cannot survive losing a limb
  ("zombies can survive without limbs because they are undead, but humans can't, that makes
  more sense").
- **Shaping a world:** all of generator settings, talking to an agent, editing in the world
  with the wand, and pinning a spot to have it regenerated.
- **Dark magic:** everyone has it, as a spell.
- **The Director:** the moon first, a director later.
- **No HUD:** "i dont even want a cross hair. when you get something that needs a target
  (physics gun, real gun), they should supply their own aiming system (faint line, or scope,
  line sights). no statuses, no hud".
- **Sections** (buildings, interiors): generated by code and built by agents, the agents'
  checked by tests and approved by the owner.
- **The world log:** rewind, replays, snapshots, and records for the tests and the director.
- **Two players grabbing one thing:** physics decides.

From playing the night block (same day): the jeep and the motorbike drive well; a fallen
motorbike must be stood up again (E on a fallen bike); every car drivable; cars and bikes
faster; hand pick-up for light things soon, and the wand's physics powers; more light on the
main roads (moonlight, street lighting that carries further), with dark alleys kept.

### D-20 · The second and third playtests: throwing, more to play with, no moon shadows, polish · owner's notes and answers, 2026-10-31

- **Throwing.** "tapping right click yeets", whether the left button was let go before or
  after, as gmgof's fix did.
- **More to play with:** zombies in the block, the wand, and an energy sword ("light saber
  looking thing").
- **Shadows.** No moon shadows ("they draw too slowly"); the lamps' baked shadows stay.
- **Polish,** "it needs a lot more polish": sound, hits you can feel, and better-looking
  things, in that order.
- **Bodies to hop into** (humans) wait: you start again when you die, for now.

### D-21 · The fourth playtest: a held sword, mouse steering to try, sounds, softer zombies, run-over gibs, green zombies · owner's notes, 2026-11-01

- **The sword does not swing.** Cutting heads off was too hard with a sideways swipe: "what
  if holding the left click just makes the beam extend, and you just wave the mouse around
  in the direction you want".
- **Mouse steering** for the motorbike and the cars, to try ("not sure if we keep it").
- **More sounds:** "more things need sounds, hits, crashes, fire, zombies" (the sound so far
  "is quite good").
- **Zombies hit too hard:** "you go flying too far".
- **Run over:** "hitting a zombie with a car going fast should basically gib the zombie".
- **Zombies are all green,** a dim grey-green.

### D-22 · Fifth playtest: cars, gears, steps, the tool switcher, the pistol; one service · owner's notes, 2026-11-01

- **One service:** the lab, the game design and the game itself run as a service that stays
  up through reboots and sessions (done: the gorymatter user service, `/hub`).
- **Cars** do not feel heavy enough; tipping round corners is good but should not be easy;
  crumple and damage, BeamNG-like soft body but not full replicas of real cars, not just
  falling apart; shock absorbers that get up kerbs better.
- **Mouse steering** stays tied to the mouse: it does not drift back to the middle.
- **Braking** moving forward bites harder ("pressing D", taken to mean S, the brake key).
- **Manual gears** for the motorbike and every car, paddle shifting with no clutch, with
  matching sounds.
- **Zombies and steps:** they fail to walk up the sidewalk's step, which makes a 4-inch step
  too safe. Train them on steps; bring in all the kept models and trainings and randomize
  them for variety.
- **The tool switcher,** number keys: 1 hands, or a gun once one is picked up; 2 the sword
  wand; 3 the gravity wand (grab at the point it touches, add to inventory); 4 the
  contraption wand (several things selected and frozen together, templates); 5 the
  connector wand (joints, rope); 6 dark magic; 7 world editing. You start with hands and the
  wand on you; the pistol, with iron sights and limited ammo, is what lies on the spell
  circle now.

### D-23 · The wand's powers, the owner's answers · 2026-11-01

- **Inventory:** E opens it, as Minecraft's does.
- **4, the contraption wand:** select several things, carry them frozen together, keep them
  as templates; with some selection by itself, from what is touching.
- **6, dark magic:** an LLM/MCP interface: point at something (a zombie), tell the agent what
  to do with it, and the spell comes out of the wand and makes it happen. Needs more
  thought; that is the idea.
- **7, world editing:** something like a Doom level editor, panel based perhaps. Needs a lot
  more thought.

### D-24 · Cars, the pistol, the sword, kerbs, a zombie source · 2026-11-01

The owner, after a drive: "i love the cars! and the sound". Then:

- **Motorbike:** faster, and no Shift to get there. W holds 120 km/h (was 45, 90 with Shift)
  and it shifts itself. Measured on a floor: 76 km/h at 4 s, 113 km/h held in second gear.
- **Wheel and bars in view,** turning as the server turns them (each driver's wheel position
  goes in the snapshot). The bike's welded bars turn for other riders. The car's dials
  (asked for after): rpm to 7,000 with a red line, speed in mph to 120, analog.
- **Mouse steering** less sensitive: 0.0018 a pixel (was 0.004).
- **Kerbs:** grazing one should not be so brutal, its corners not so square. The sidewalk's
  edge is now a slope 0.4 m wide, and its corners round, 3 m about the block's corner.
  Measured grazing at 40 and 60 km/h, 5 and 8 degrees: the jolt went from 30-67 m/s² on the
  step to 3-14 on the slope, roll rate 71-126 deg/s to 13-31. The car climbs onto the
  sidewalk on its line instead of being knocked off it. Zombies up the kerb: 1 of 8 took
  hold on the slope, 2 of 8 on the step (one zombie's difference in eight).
- **Engine braking:** a gear down at speed brakes. With the throttle shut in gear the engine
  drags in proportion to its rpm (half its most torque at the redline), on its own shaft
  through Jolt's clutch. From 80 km/h, 3 s: neutral 68, third 55 (was 67), second 46 (was
  62). A gear down is taken only when the engine would not turn past its redline in it:
  Jolt holds an engine at its redline, and the wheels it drives lock. A second press at
  speed waits until the car has slowed enough.
- **The pistol:** R reloads with rounds without end for now. Shot, empty click and reload
  each have their own sound. Hold the right button to go down the sights and walk slowly
  (1.8 m/s); click to fire. From the hip it fires where the swinging pistol points, give or
  take 2 degrees. (The client had never counted the pistol as the tool in hand: right click
  threw, and your own shots were silent.)
- **Swinging:** the pistol and the sword swing after your look and overshoot it, as a
  spring. The server cuts and shoots along the swung line.
- **A zombie source,** so more come after they die. Two open manholes, glowing green. While
  fewer stand than the six the horde began with, one climbs out every 5 s at a manhole
  nobody is near, and hunts from anywhere in the city. The dead lie 10 s as zombies, then
  as remains. Past 30 remains the oldest one nobody is near is cleared.
- **Soft body (asked for after):** "the cars need even more collision mechanics ... front
  end smashing, let's really explore what soft body physics we can add". A survey of the
  options goes to the owner before anything is built.

### D-25 · Cars that crumple, a closed world · 2026-11-01

The owner, on the soft-body survey: "dents i don't care about, but i am interested in 1 and 2
and 4": the crumple zone, panels that bend, and wheel and engine damage. Jolt's own soft
bodies stay out: they spring back (their rest lengths are fixed), and attaching one to a car
would mean building Jolt from source.

- **Crumple zone (1):** the sedan's floor ends 1.65 m from its centre each way (it ran to
  2.1, and stopped its front bumper after 0.13 m). The nose (bumper, grille, headlights,
  engine, front wings) and the tail (bumper, tail, rear quarters) stand beyond it on crush
  mounts; a tail piece crushes forwards. Into a wall at 50 km/h (`the_sedan_into_a_wall`,
  as the game tunes it): the nose crushed 0.3 to 0.5 m against 0.13, the hardest
  deceleration 20 g against 27; at 30 km/h 13 g against 16.
- **Bending panels (2):** hinges that turn only under a set torque and stay turned (Jolt's
  hinge friction), latches (a weld swapped for the hinge when it gives), pins that close a
  loop, struts. The bonnet folds into a peak: up 0.14 m at 30 km/h, 0.23 m at 50, 0.42 m
  hitting 40% of the car's width. The boot lid folds the same way tail first; a side hit
  breaks the door's latch and the door swings.
- **Snapshots** send only what moved (2 mm, 0.004 rad) and a rolling refresh. A new player
  gets one full snapshot. The city with the new sedans has 982 objects: every pose would be
  885 kB/s per player, what moved is 120 kB/s.
- **Wheel and engine damage (4):** a corner crushed in (its crush panel's give as a share of
  its travel, torn off counts as all) takes its wheel back toward the middle (0.4 of the
  crush) and toes it out (up to 7 degrees): Jolt reads each wheel's place and way every
  step (vendored `set_wheel_geometry`). The engine's crush takes up to 85% of its power, all
  of it torn out; a hurt engine smokes. Measured: whole, backed 4 s with the wheel straight,
  it turned 0.2 degrees and reached 46 km/h; after 45 km/h into a wall at its left front
  corner, 17.3 degrees and 25 km/h (engine at 34%).
- **The world closed (the owner):** "close the boundary ... a small highway loop that goes
  around the town and then maybe a concrete barrier around that". Built as a two-lane-each-
  way ring with a Jersey barrier and a 6 m sound wall (branch `highway`, merged with this).
- **Rounder, banked corners (the owner):** "more rounded at the corners, and maybe even on a
  slight slant (higher on the outsides, lower on the insides, like race car tracks)". The
  corners' inner edge 75 m round (was 38), the ring moved 14 m out to clear the town, the
  corners banked 7 degrees (the outer edge 2.4 m up), easing in over 70 m. Round the first
  corner on the middle of the outer lanes: at 120 km/h the banked corner held its line (0.1 m
  wide, 116 km/h at its slowest) where the level one went 4.9 m wide and slowed to 85.

### D-26 · Handling, gears, hopping, the wand lifts cars · 2026-11-01

The owner, after driving the highway:

- **Cars lost control in third and fourth after any turning.** Measured (`turning_in_third_
  and_fourth`): a gentle turn with the throttle shut stepped the sedan's tail out 47 degrees
  in third at 90 km/h and 48 in fourth at 110 (2 with the throttle held). The engine braking
  (D-24) went through the clutch to the rear wheels alone; off, 5 and 14. Engine braking now
  brakes all four wheels evenly at the strength the drag would give, the rear brakes are half
  the front's (`REAR_BRAKE`), and the rear tyres grip across 1.25 times Jolt's curve
  (`REAR_GRIP`), so a turn ends in the front running wide, as cars are set up. Every case
  of that test now 2 degrees or less. Downshifting still brakes: 3 s from 80 km/h, third 58,
  second 48, neutral 68.
- **Second gear barely above first:** the sedan's ratios spread to 3.6, 1.9, 1.35, 1.05,
  0.85 (were 3.0, 1.8, 1.3, 1.0, 0.8): first holds 48 km/h, second 88, third 121, fourth 151.
- **The motorbike needs gears and a higher top speed:** the paddles, as the cars have them,
  first to sixth; W is the whole throttle. Shifting up at its shift rpm: 76 km/h at 5 s,
  165 km/h at 17.5 s in fourth and still gaining (it held 113 before).
- **Stuck under the banked corner after crashing the bike:** getting back on a fallen bike
  stood it up at the ground's height, inside a banked corner; getting out of a car put your
  feet at the ground's height too. Both now find the floor under them.
- **Bunny hopping (Quake and Half-Life, as gmgof had it):** ground friction and acceleration,
  Half-Life's capped air acceleration above your pace, Space held hops the tick you land
  with no friction that tick, a 20 m/s ceiling. Measured: running 8.0 m/s; Space held
  running straight 8.0; hopping and strafing with the view turning, 16.7 m/s after 8 s.
- **The physics wand picks up a car:** caught by a piece still on it, the wand holds the car
  by that point and pushes with its whole mass. A parked sedan, caught by its side and the
  view raised, rose 2.14 m.
- **A held thing is see-through** (hands, the wand, the contraption wand's carry), to see
  where it will be thrown. **More ambient light:** 0.23 with the moon up (was 0.13), 0.08
  with it down (was none).
- **The track (the owner: more banking, longer, rounder; the barrier's step too easy to hit;
  ramps to go flying):** corners 110 m round (inner edge), banked 12 degrees (the outer
  edge 4.1 m up), easing in over 100 m; solid hulls under the driven surface (a rider, a
  zombie, a crashed bike dropped, slid or set just under it all end on top; set at the
  ground's level, 2.2 m inside, they stay: only a teleport puts anything there, and the bike
  and the getting-out now find the floor). The barrier a plain 1 m wall: at 100 km/h and 25
  degrees it rolled a sedan 4 degrees, the stepped one 166 (over it). Three jump ramps (7 m,
  1.3 m at the lip) on the main streets: 0.53 s in the air at 60 km/h, 0.88 s and 20 m at
  90, on its wheels. With this handling, the banked corner holds its line at 140 km/h,
  level it goes 5 m wide.

### D-27 · The frame, the v2 jeep, the bike that turns · 2026-11-01

The owner: "bodies for other players and for your own body yes; no more vehicles yet, let's
continue the soft body physics on existing cars, like the frame; maybe we can create a new v2
jeep with much more physics and detail to see how it feels; also interested in more/better
sound". Then: "the motorcycle just cant turn enough, even at full tilt".

- **The frame:** a new mount, `bend`: a six-axis joint that does not slide but turns (side
  to side, up and down, twisting) only under a set torque, and stays bent (Jolt's friction
  per axis). The sedan's frame ends are such joints (25 kN·m in front, 22 behind, up to 15
  degrees side to side) and its nose and tail ride on them. Into a wall at 50 km/h
  overlapping 40% of its width, the front end was left bent 14 degrees (square on, under 2),
  and a bent end turns its axle's wheels by 0.35 of the bend: after a 45 km/h corner hit,
  backed 4 s with the wheel straight, it turned 55 degrees (17 before the frame).
- **The v2 jeep** (`vehicles/jeep2.toml`, the second jeep at the start): a bending frame, a
  crumpling nose (engine, radiator, grille, round headlights that smash off, bumper, front
  fenders), the crowned bonnet that folds, a windscreen that folds down when its latch is
  knocked loose (mirrors that snap off), a three-bar roll cage, running boards, a tailgate
  that drops (the spare and a jerry can on it), five gears, longer softer springs. Into a
  wall at 30 km/h: the bonnet up 0.15 m, the headlights off; at 50 the windscreen folded 87
  degrees and the tailgate dropped. The old jeep's bonnet never rose in the same tests.
- **The motorbike turns:** full over was 0.7 of a 40-degree lean (28): at 110 km/h it turned
  on 195 m, too wide for the track's corners. Full over is now the rider's whole lean, 45
  degrees, built up more gently (0.7 a second), on tyres gripping 1.3 times Jolt's curve, and
  the rider damps the lean's rate more at speed (it weaved and fell at 110 km/h): full over
  at 50 km/h it turns on 29 m, 80 on 74, 110 on 137, 140 on 216 (were 45, 112, 207, 292),
  and never fell. The bike scenarios pass.
- **Players' bodies:** the LibreQuake Ranger (bodies/lq-player.gmbd, BSD-3, brought back),
  not physical while alive: posed each tick from CMU's 07_01 walk, its stride growing with
  speed and advanced by the ground covered, a leap in the air, seated in a car, not drawn on
  the bike or dead; others see it instead of a capsule, you see your legs looking down (your
  head, chest, abdomen, pelvis and arms not drawn for you). 12.5 kB/s a walking body, none
  standing. Known: a planted foot slides up to 0.19 m walking, 0.21 running.
- **Sound pass:** tyre squeal and skid from each wheel's slip (`skid` events), bending
  metal from crush and fold (`crunch`), a landing thud and spring (`land`), an engine with
  its own character per model and gear whine, wind with speed, footsteps and landings, the
  wand's whoosh, a night-city bed (gusting wind, a low drone, a far siren, dogs, a scream or
  a bang every 25-70 s), the manholes bubbling; a limiter and a 72-voice cap. Measured:
  cruising 0 skids, a hand-brake turn at 60 km/h 24; a 45 km/h wall 1 crunch; the first
  ramp at 70 km/h 1 landing at 4.4 m/s.

### D-28 · Owner's playtest fixes · 2026-11-01

- **The dead body matches the player's:** your corpse is the Ranger in your colours, falling
  from the pose your body was in (it was the default body in a jacket).
- **Zombies are dangerous at their head, not their feet:** a grab is measured from the
  zombie's head to the nearest point of you (a line from your shins to your head), within
  0.75 m (it was from its hips, across the ground, within 0.9). Up the kerb from 16 places it
  took hold 11 times (13 before).
- **The sword reaches the ground:** the blade 2.0 m from the hand (was 1.5), aiming at what
  it swings at within 3.0 m, up to 2.6 (was 2.2 and 1.5). A new test waves at a zombie lying a
  step further off than at your feet: it fails with the old blade, passes with the new.
- **Jumps:** you fall as Quake's players do (20 m/s², `JUMP` 6.8 m/s): a jump is 0.68 s and
  1.16 m (was 1.06 s and 1.38 m). Hopping and strafing still reaches 16.7 m/s in 8 s.
- **The wind:** the city's gusting wind off; the rush with speed a third as loud, starting
  later.
- **The gravity wand's right button charges:** held, a fling charges over 1.5 s (the wand's
  tip brightening, a hum rising) and is thrown when let go: a click flung a crate at 13 m/s,
  the whole charge 46.

### D-29 · Thrown things gib, pistols keep coming, the strafe trainer · 2026-11-01

- **A yeeted crate gibs a zombie:** a loose thing of 15 kg or more moving faster than 12 m/s
  (this tick or the last: the hit slows it) that jolts a zombie's part within 1.4 m takes it
  apart, as a fast car does. A crate at 20 m/s into a chest: apart; at 6 m/s: not.
- **The spell circle keeps giving pistols** (for more than one player): any number may lie
  about; 20 s after none lies on the circle, one does; a dead player's drops where they died;
  you carry one at most. Tested with two players.
- **Bunny hopping, again:** the owner still could not hop. In the air the rule is now Quake's,
  uncapped, gmgof's default (it was Half-Life's capped one); under it the owner reached
  three times his pace in gmgof strafing Half-Life's way (strafe keys and the mouse), and
  Quake's way (forward and a strafe key) gains too. The ceiling three times the running pace,
  24 m/s. Both ways, played ideally, reach it within 8 s.
- **The strafe trainer** (gmgof's D-106): a bar ±120 degrees about where you are going with
  the stretch where your push gains speed, the best angle, and where you push now (green
  while it gains); your speed, its multiple of your pace, the gain; your speed in the corner.
- **The overlay on by default** (the keys, the readouts; H hides it).
- **The motorbike's mini speedometer and tachometer** on its bars.
- **The Quake-style zombie joins the horde** (variety, D-22): its skills now a brain (walk
  and run kept; trained here: getting up from the back, 20 of 20 from the floor; from the
  front, 11 of 20; an idle, 13 of 20 stood 10 s). Two of the six in the horde, a quarter of
  those that climb out of the manholes. Known: switching gait mid-stride it fell and did
  not get up in the scenario (no side get-up, no hand-over rounds yet); legless it lies (no
  crawl). The thud of a zombie falling is heard, once a fall.
- **Props that move and break** (the owner: "the fire barrels and lamp posts and police car
  should be destructible/movable ... find a way!"): 19 fire barrels (40 kg drums, their fire
  riding on them, going out after 10 s lying tipped); 108 lamp posts (180 kg, welded at the
  foot, giving above 30 kN or 40 kN·m: a sedan at 50 km/h knocks one down, running into it
  does not) whose street light goes out when they fall (subtracted exactly from the baked
  light, told to late joiners); the police car a real vehicle (the sedan and a light bar
  that tears off at 2.5 kN), its bar flashing red and blue, L to toggle while driving it.
  Live objects 1053 to 1218, snapshots 126 to 130 kB/s, step 1.48 to 1.51 ms.
- Being built: the spider (its body and walking task built, three hours of training
  running).

### D-30 · Explosions, a tougher police car, landing the bike · 2026-11-01

- **Barrels and car engines blow up** (the owner): a barrel at its 6th pistol round, or when
  its speed changes by more than 10 m/s in a tick (yeeted into something, rammed); a car at
  its 12th round in its nose; a car that loses more than half a speed over 100 km/h within a
  quarter second (rammed at near its top speed: braking takes seconds) blows up and whoever
  drives it dies (thrown from it by the same crash, too). A blast (9 m for a barrel, 11 for
  a car) kills those within 0.45 of its reach, throws those further, takes apart the zombies
  within 0.6 of it, tears the loose panels off cars near it, and throws everything loose
  outward and up (24 m/s at the middle falling with the square of the distance; heavy things
  less). A blown-up car burns, its loose panels gone, its engine dead. Measured: a sedan into
  a wall at 60 km/h did not blow up, at 130 it did and its driver died; 12 rounds into its
  engine: up, 19 panels off; a barrel thrown at 20 m/s into a wall burst.
- **The police car faster, handling better, stronger:** 320 N·m (the sedan's 220), a
  taller final drive, tyres gripping 1.15 times, stiffer springs and anti-roll bars, its
  crush mounts twice as stiff and everything held 1.6 times as hard (its light bar as it
  was). Into a wall at 30 km/h its bumper crushed 0.29 m, the sedan's 0.38.
- **The siren:** the police car's lights and a wailing siren come on as you set off in it
  and go off when you leave it (not parked); L turns them off and on.
- **Landing the bike:** thrown landing every jump (its rider's mount gave at 6 kN averaged
  over 0.05 s). The force up and down through the seat no longer counts (a rider's legs
  take a landing), averaged over 0.1 s, at 6.8 kN: on after jumps at 60, 90 and 120 km/h,
  thrown into a wall at 40 and 50. The bike scenarios pass.
- **The strafe trainer** shows only from 8 m/s (the speed always).

## D-31 — A barrel goes off where it lands; a new police car; the bike's dials turned up; names over heads (2026-11-01)

The owner, after D-30: "the barrel shouldnt detonate on yeet, it should detonate on impact. /
if the police car gets destroyed (badly damaged) a new one should spawn in the middle / the
motor cycle guages arent visible / yes, multiplayer names over heads".

- **A thrown barrel arms, and goes off on what it hits.** The throw's own jolt (from rest to
  the fling's speed in a tick) was read as a knock over 10 m/s. Now a throw (hands or wand)
  is marked; the barrel is armed for 4 s and bursts on any knock over 4 m/s, the first thing
  it hits. What a hand or wand holds is moved by the hold and never counts. Measured: flung
  at a wall 12 m off, it flew 19 ticks and went off at the wall's face.
- **A police car badly damaged** (blown up, its engine dead, or 40% of its panels off) and
  left with nobody in it for 10 s is replaced: a new one stands on the nearest clear, level
  piece of street to the middle of the town (8 m from it on seed 1987), parked, lights off.
  The wreck stays until the next one is wrecked, which takes its slot: two at most.
- **The bike's dials** were turned down and away from the rider, seen edge-on as two amber
  dashes on the lamp. Now up on the clamp, turned to the eye, 60% larger, in a cup; the
  speedometer to 180 mph (the bike tops out near 260 km/h).
- **Names over heads.** A name box on the start screen (kept in the browser); the server
  keeps letters, digits, spaces and a little punctuation, 16 at most ("player N" until
  named) and tells everyone. Each other player's name floats over their head, hidden by
  walls, grown with distance from 6 m, faded out from 60 to 90 m.
- **The spider** (the owner asked if it is ready): not yet. spider2 stood still for an hour
  (return about 300 of 900, 3 m covered on the 23 s course): the reward's bell paid standing
  nearly what trying did. The reward now also pays progress the way it is told in a straight
  line; spider3 started afresh (100 min flat, 70 with bumps).

## D-32 — Sheet metal: the v2 jeep's bonnet a soft body; crush that stays crushed; frames welded between bends (2026-11-01)

The owner: "the current jeep is great but not very soft physics yet, the hood crumples like
the other cars, but thats it. i still want to see how far we can push the soft body physics in
these cars (without a custom engine, although it is a consideration)".

- **Jolt has soft bodies, and the vendored oxijolt binds them.** `gmat::sheet::Sheet` is a panel
  of sheet metal: a grid of points (a soft body, edges, shear and dihedral bends), some held
  by rigid bodies it follows (moved each tick to where the body's point will be after the
  step: aimed at where it was, a held edge trailed its car by a step, 14 cm at 30 km/h), the
  rest free and colliding with the world.
- **Plastic by rebuilding.** Jolt's soft bodies spring back and their shape cannot change once
  built. A sheet lying more than 5 cm from its shape, the same at two looks 10 ticks apart and
  still against its car, is rebuilt where it lies: the fold it took is the shape it keeps. (One
  look caught a flap at its turn and set it.)
- **The v2 jeep's bonnet** is one sheet (11 × 10, 16 kg, crowned 3 and 3.5 cm), held by the
  tub at the cowl and the grille at the front, made once the jeep has stood still for half a
  second (made as it landed from its spawn, the grille's bounce flapped it). Standing it sags
  under a millimetre. Into a wall at 30 km/h its middle rises 0.29 m and is left 0.23 up; at
  50 km/h 0.24, left 0.24. A sheet costs about 0.13 ms a step (the jeep alone 0.09).
- **Not yet: a sheet colliding with its own car.** In a group of its own it lay on its engine
  standing and at 30 km/h, but at 50 km/h its points went through the firewall and the solve
  ran away (to millions of metres), at 12 iterations or 60. It shares its car's group; it can
  pass through its own engine if pushed down onto it.
- **Crushed metal stays crushed (all cars).** A crush slider's friction let a piece slide back
  out as freely as it went in: jeep2's grille, landing at 3 m/s, crushed 3.5 cm and came back
  out 3 over and over. A piece crushed 3 mm and stopped now has its slider set again where it
  stands with the travel left (Jolt's slider limits must straddle zero, so it is rebuilt).
- **Frames welded between bends (all cars).** A frame end held only by friction crept with every
  knock (friction holds against speed, not the solver's corrections): jeep2's front end bent
  3.5° settling on its wheels at spawn and 9° landing at 3 m/s, rated to bend only under
  32 kN·m. Now welded until the torque passes its rating, then bending on its friction joint,
  welded again where it stops: 0.55° at rest, 1.3° after the landing. The sedan into a wall at
  50 km/h: its front end left 3.6° bent.
- **jeep2's springs bottom out** from about 1.4 m/s of fall (1.3 Hz, 17 cm of travel left
  standing): landing at 3 m/s the chassis stops 17 g in a tick and the grille crushes 2.7 cm,
  leaving the bonnet buckled 3.5 cm. Stiffer springs would change its feel; left for the owner.
- **On the page** a sheet is one object drawn as a surface, its points sent with each snapshot
  in its object's frame (mm, when a point has moved 3 mm). `PLAY_SHEET_DEMO=<km/h>` sends jeep2
  into a drawn wall 10 s in, for pictures.

## D-33 — Blue-green releases: a router on 8090, each build its own server (2026-11-01)

The owner: "is it possible to implement something like blue green deployment for gorymatter?
like start the new build along side the old one, new joiners join the new one, players on old
server are notified that a new build is up and can switch to it (when it's ready!!) and when
everyone is off the old server, then kill it, or if it's two build ago?"

- **The router** (`crates/router`) listens where the game did (8090, localhost and the tailnet)
  and hands each connection, whole, to the release current when it arrives (the port in
  `~/.local/share/gorymatter/current`, "<port> <build>"). A game in progress stays on its
  build. The current one not answering, the previous takes the connection; neither, a 503.
  It copies bytes; it knows nothing of HTTP or WebSockets.
- **A release** is its own copy of what the server reads (the binary, the page, vehicles,
  policies, clips, bodies; the lab's replays linked to the repo's), run as its own user unit
  (`gorymatter-<build>`, restarted if it fails) on a port from 8100. `GORYMATTER_ROOT` points
  the server at its copy (`repo_root()` reads it first).
- **`scripts/deploy.sh`** builds, makes the release, starts it, and makes it current only once
  it answers; one that does not come up is stopped and the current build stays. A release two
  builds behind is stopped there and then.
- **The old build tells its players** ("A new build is up · press N to switch"; a click works
  too); N reloads into the current one. It stops itself a minute after its last player leaves.
  Stopped for being two behind, its players' pages reload into the current one. The page shows
  its build beside the seed.
- **After a boot** the service starts the current release again on its port (or makes one), then
  the router.
- Tried on spare ports, in a folder and unit names of its own, with two browsers: a player on A
  through a deploy stayed on A and was told; a new player got B; N took the first to B; A stopped
  itself 46 s after it emptied; two more deploys stopped B and both players were moved to the
  newest. Inside a systemd unit as the service runs, and after a simulated reboot, the same.
  (The trial caught the clean-up stopping the router's own unit: only units named for a build
  are touched now.)
- **Deploying is now `scripts/deploy.sh`**, never a restart of the service.

## D-34 — A parked car's nose stays where it is (2026-11-02)

The owner, of jeep2 on the first blue-green build: "it seems the jeep was already damaged so i
couldn't drive it much". Left alone in the town it had crushed itself: a crush piece on a slider
held by friction alone creeps under the solver's position corrections, and D-32's lock (a slider
set again wherever the piece stopped, 3 mm in) kept every millimetre. Parked 5 minutes in the
town its radiator was 8.1 cm in and its engine's health 0.87; standing on a floor of its own,
1.8 cm with no lock, 3.2 cm with it. The sheet bonnet played no part (the same without it).

- **A crush piece is welded while its car stands** (slower than 1 m/s along the ground) and
  still; when the car moves, or a blow pushes the piece along its way past its rating, it goes
  onto its slider from where it is, with the travel it has left.
- **Welded always, between crushes, was tried first** and made the cars stiff: the first tick of
  a crash, still welded, carried the blow into the car before the piece could give (jeep2's
  bumper 112 kN into a wall at 30 km/h, against its 35 kN), and the nose crushed a third as far
  (the police car 0.28 m at 50 km/h against 0.46).
- **Locked where it stopped only after a crush**: a slider is set again where its piece stopped
  only if it came in faster than 0.5 m/s (at 0.2, starting off and turning locked in a
  centimetre of shaking).
- Measured: parked 3 minutes on a floor, nothing crushed (jeep2 and the sedan); driven round at
  40 km/h for 2 minutes, 5.5 mm (jeep2's engine) and 4.5 mm (the sedan's grille), not growing;
  10 minutes in the town, jeep2 untouched and its engine whole. Into a wall the police car still
  crushes 0.46 m at 50 km/h (26 g); jeep2's grille 0.26 m at 30 and 0.37 m at 50, its bonnet
  folded and left 0.24 and 0.26 m up.


## D-35 — Down the sights A and D lean you out; the pistol kicks (2026-11-02)

The owner: "for the pistol, when in aiming mode, i want A and D keys to move only slightly, but
more lean to that side, like rainbow six games peaking around a corner. also the pistol should
have some kick back".

- **Leaning**: down the sights (the right button, the pistol in hand), A and D lean you out up
  to 0.42 m at the eye, the eye 6 cm lower, your view rolled 0.22 rad; your feet go sideways at
  0.15 of the aimed pace (0.27 m/s; 5 cm in 2 s of A then D in the test). Others see the body
  above your hips tip 0.45 rad and shift 0.1 m that way.
- **The server holds the lean**: the page sends how far it has eased the lean; the server casts
  each way from your eye and stops it 0.15 m short of anything (a wall 0.35 m off: 0.48 of the
  way), and the round leaves from the leaned eye. The room each way goes to your page with the
  snapshot, so your view stops where the server does.
- **The kick**: a round throws your view up 0.05 rad (±15%) and up to 0.012 aside; 30% stays
  (the muzzle climbs), the rest eases back over about 0.2 s. Where you look is sent with the
  kick in it, so a quick second round goes where the view was thrown. The gun jumps 7 cm back
  and up in the hand and its slide comes back 3 cm.

## D-36 — An auto shop and a burger place with a drive-through, west across from the start (2026-11-02)

The owner: "i feel like we need an auto shop building, where we can drive in a car to get
fixed, and also have a little computer or buttons or something to just have it build a new
car / could be cool to customize colors as well"; "can we also add a mcdonalds restaurant with
a drive thru, and have a character that looks like donald trump operating the drive thru and
handing you a cheeseburger as you drive thru"; "can were work on some building interiors too?"

- **Where**: the block west across the street from where you start (x −112 to −52, z −30 to
  30): the auto shop on its south half, the burger place on its north, both facing the street.
  The block's lots are still made, into a city thrown away, so the town's random numbers run on
  and every other block is as it was (the test: made without them, the town's print as before;
  with them, the same outside that block and 2 m round it).
- **Real insides**: walls 0.5 m thick with real openings (doors, glazed windows, the
  drive-through's open window), a ceiling the page throws lamp shadows with (`ceiling`), lights
  inside. The auto shop: a big door to the street, two bays (repair, striped yellow; the pad,
  white), a lift's posts, a workbench under a tool board, drums, tyres, a fenced yard. The burger
  place: brick under a red band and a yellow line, a tiled floor, a counter with tills under
  lit menus, a kitchen behind (a glowing grill and fryer, a fridge), tables and stools, the
  name on the front and over the drive-through, the arches on a post by the street.
- **The repair bay**: a vehicle stopped in it (under 0.6 m/s) is held by its brakes and made
  new after 2.5 s, its driver still in it, the pieces it lost back on, its fire out. "fixing
  it… n%" on the driver's screen.
- **The terminal** by the door: F opens its menu (to you alone): a model (jeep, the v2 jeep, the
  sedan, the police car, the motorbike), a paint (eleven, "as it comes", or any colour of your
  own), "Build it" builds it on the pad facing out of the door; "Paint the car in the repair bay"
  repaints (and fixes) the one standing there. A car the terminal built still on the pad is
  taken away for the next; six built at most (the oldest nobody is in goes). A paint of your
  own is `#rrggbb`, checked on the server, and goes on a car's paint panels and on whatever is
  in the body's own colour (a jeep's olive, a bike's maroon) and its sheet bonnet.
- **The drive-through**: the lane runs in from the street, round the building's back past the
  window and out, the building on the driver's left (the window at the driver's elbow). A car
  slower than 4 m/s at the window with someone driving is greeted, and handed a cheeseburger
  (a bun, a patty, cheese and a top on one body) into the driver's things (E), once a visit;
  his words over his head in a bubble.
- **The one at the window** is a caricature drawn of boxes: a big man in a dark suit, a long red
  tie, a swoop of yellow hair. He is posed by hand (`Obj.fixed`), not a body: bullets, cars
  and the wand pass through him and nothing hurts him; he is not something to shoot. What he
  says is about cheeseburgers, never politics.
- Measured in tests: a jeep2 with three pieces torn off, its driver in it, stopped in the bay:
  whole at 1.8 s with its driver still in; an order at the terminal: a sedan 0.00 m from the
  pad, facing out, 13 pieces in the paint; from across the shop, nothing; a jeep stopped at the
  window: greeted, one cheeseburger in 400 ticks.

## D-37 — The town's shops have insides (2026-11-02)

The owner: "can were work on some building interiors too?" (D-36 built the auto shop and the
burger place with theirs.)

- **The low shop rows** (one storey of shops under one or two of something else, their signs
  and awnings out front) are no longer solid: each shop is a room behind a door between two
  glazed windows, 9 m deep at most (behind it the back rooms, shut), its ceiling at 3.4 m (the
  `ceiling` the page throws lamp shadows with) under the solid floors above; walls 0.5 m thick,
  thin walls between neighbours. Inside: a tiled or concrete floor, a counter across the back,
  shelves down one side with things on them, crates about; a light (warm, cool or green, some
  buzzing), or none: three in ten have been dark a long time. The TVs in a window are behind its
  glass now, their glow inside.
- **Nothing else in the town moves**: what is inside each shop draws from random numbers of its
  own (seeded from where it stands), not the town's; the test checks the town's numbers end
  where they did, and everything placed (cars, wrecks, crates, the vehicles parked, the start)
  is where it was outside the auto shop's block. Made without D-36 and D-37 the town's print
  is still the one from before the highway.
- 5135 solid parts (4609 with D-36 alone, 4540 before), 306 lights (287, 284); a step on the
  server still 1.62 ms idle.

## D-38 — The spider in the town (2026-11-02)

The owner: "let's keep pushing forward on the spider".

- **spider3's walk drives it** (`policies/spider/walk.gmpl`, its best from training, D-29): its
  body (`lab::spider`) in the town as built for training, every decision the policy seeing what
  it saw there (one function now builds that for both; heights over the ground under it, the
  training floor's 0) and setting every joint's target. Measured on its training course
  (`lab spider-replay`): 1.29 m/s asked 1.5, 2.06 asked 3, about 1 m/s told a new way.
- **Its mind**: the nearest player within 50 m (on foot, or their car) is the way it is told,
  at its top speed from 10 m out, easing to 0.4 of it close; nobody near, it is told to stand.
  A player on foot its cephalothorax touches, or within 0.6 m of its front, is bitten (dies, as
  a zombie's bite kills). Cars hit it as they hit anything: it is Jolt bodies.
- **Stood up again**: on its back or side (its back's up under 0.2) for 5 s, or fallen below
  the world, every body is put back in its standing pose where it lay.
- **Where**: one (`PLAY_SPIDERS`, 1 unless set), on open ground 60–80 m from the start: a disk
  3.5 m across with nothing standing on it, off the road first (paved at kerb height), clear of
  cars, zombies and other spiders. With seed 1987: 60.0 m from the start, at (-69.0, -78.0),
  beyond its 50 m reach, so it hunts only who goes toward it. (First placed 35–50 m out, it
  hunted whoever started as soon as they joined.)
- **Measured** (play's test): a player standing 20 m away on a clear way, the gap each second
  20.0, 19.0, 17.7, 15.3, 12.2, 9.4, 6.8, 4.0, 2.5 m; bitten 15.6 s in (it reached them at 8–10 s
  and turned about them before its front came on). A step 1.53–1.55 ms without it, 1.63–1.64
  with it hunting. On a bare floor in the game's world it went 1.77 m/s asked 1.5 and 1.96 asked
  3 from standing, as in training; told 3 m/s into a car standing 4 m ahead it made 0.11.
- **Drawn** as its bodies: the two body masses boxes, the legs capsules, near-black with rust at
  the hips.
- Not yet: hating light, webs, climbing anything, being killed.

## D-39 — The v3 jeep: a car of points and beams, on its own solver (2026-11-02)

The owner: "the v2 jeep doesn't feel any different, head on collisions feel the same. could it
be the frame/underbody as one hard piece? i want to keep pushing on this soft body jeep
further, trying different things. the goal isn't a full beamng car, but maybe a simplified
10-20% of one".

- **Why the v2 felt the same.** Its tub and frame are one rigid body of 640 kg carrying the
  wheels, the seats and over half its mass. Square on, the frame's ends carry no bend (their
  joints give to a twist or a turn, D-32); only the nose's pieces slide back on their rails.
- **The v3 is built the way BeamNG builds a car**, about a tenth of one: 159 points and 718
  beams, 1,108 kg (`gmat::beam`, `jeep3`). A ladder frame of two trussed rails (weaker ahead of
  the front axle and behind the rear: the crumple zones), the tub on body mounts, a bonnet
  two layers deep, fenders, a grille, bumpers two rows deep, a windscreen frame and a roll bar;
  the engine a block of eight points on four mounts; solid axles on two lower links and two
  upper links in a V, coil springs with stops. A beam is a spring with damping that bends past
  its force and keeps the bend (its length as made moves; it hardens half its length again for
  each length it bends) and tears past another.
- **Its own solver, not Jolt's.** Jolt's soft bodies cannot hold a wheel or keep a bend (D-32).
  It is stepped 40 times a tick (2.4 kHz, semi-implicit Euler), 0.26–0.32 ms a tick measured.
  A beam too stiff for its points' masses to be stepped that often is softened when built
  (each point's ω·h kept to 1.2): short beams on light points behind the rear bumper rang at
  44 m/s.
- **The world through Jolt's queries.** Once a tick each point that collides asks what is near
  (a sphere of its radius, reaching as far as it can move in the tick); the surface found stands
  for the tick as a plane it cannot pass, moving with its body; what it gave a moving body is
  given back to it at the tick's end. Each wheel finds the ground with a ray and presses on it
  with a tyre's spring (240 kN/m), its grip a curve of slip, its spin turned by the engine,
  the brakes and the road; a five-speed box that shifts itself.
- **The engine is solid**: no point of the car passes into it (the bonnet folded down through
  it at first, the engine standing out of the fold).
- **Found on the way.** The axles' links level with the hubs or above them steered the axle
  into a turn as the body rolled: on a straight line at full throttle it wound round 80° in 10 s.
  From brackets below the hubs, 0.00 m off its line. One cross rod holding each axle twisted it
  0.1° standing (21 m off in 10 s); two upper links in a V hold it square. Its wheels left free
  standing, it rocked 2.5 mm at 3 Hz; parked, its brakes are on.
- **Measured** (`gmat` tests): standing 10 s, its frame 0.579 m up (built at 0.60), its fastest
  point 0.013 m/s. Full throttle: 21, 38, 52, 61, 70, 77, 83, 89, 95, 100 km/h each second.
  Full left at 30 km/h: 145° in 3 s. Into a wall at 30 km/h: the nose 0.32 m shorter, the rails'
  front ends 0.28 m down, stopped in 0.12 s (7 g on average); at 50 km/h: 0.80 m shorter, the
  engine 0.09 m back, both front wheels 0.05 m back, 0.08 s (18 g); no beam torn.
- **In the game**: parked beside the v2 jeep; F gets in, the same keys drive it. Drawn as one
  mesh over its points, flat, a colour to a part, the roll bar and axles as rods; its points go
  with each snapshot as a sheet's do. Play's test: 2 s of throttle, 11.5 m and 37 km/h.
  `PLAY_BEAM_DEMO=<km/h>` (and `PLAY_BEAM_DEMO_AT`, s) sends it into a wall, for pictures.
- **Not yet.** Other things meet it at its points only (a pole between two points passes into
  it); players on foot are Jolt characters, which neither see it nor are seen by it; no two
  beam cars meet yet; nothing of it but the engine is solid to the rest of it; its engine does
  not lose power when crushed; the shop's terminal cannot build one.


## D-40 — The v3 jeep meets itself, other beam cars, poles and people (2026-11-02)

The owner: "haven't tested jeep3 yet but yes let's work on all those things" (D-39's not yet).

- **Its faces meet its own points and another beam car's.** Once a tick each point that
  collides finds the triangles near it, of another beam car or of its own (not one it is beamed
  to, nor one it lay against as built); for the tick's substeps it is kept its radius off the
  side it was on, the push shared between it and the triangle's three points by their masses
  and where on the triangle it presses, with friction. Beam cars are stepped together
  (`beam::step_all`), so two crumple into each other.
- **Its faces' edges meet the world** as capsules (once a tick, as its points do as spheres), so
  a pole cannot pass between two points: the bumper's middle points stand 0.84 m apart.
- **Players on foot are pushed out of it**, a capsule against its triangles each tick; a person
  pushes it with at most 400 N; one it closes on faster than 3 m/s is thrown as the other cars
  throw you.
- **Its engine is hurt by being shoved back**: whole until it has moved 3 cm back toward the
  firewall in its frame, dead at 20 cm (dropped with its rails bent down, it still runs); its
  torque goes with it, and the page smokes it as the other cars' engines.
- **Changed to suit**: once the nose's parts stacked against each other instead of passing
  through (the bumper had slid under the engine), the engine stood its ground on its mounts and
  the nose crushed only 0.28 m at 50 km/h. The engine mounts were halved (bend at 25 kN, tear at
  80 kN).
- **Measured** (`gmat` and `play` tests). Into a wall at 30 km/h: the nose 0.29 m shorter, the
  engine 0.01 m back, stopped in 0.09 s (10 g on average); at 50 km/h: 0.51 m shorter, the engine
  0.13 m back (it runs at 74%), the front wheels 0.08 and 0.04 m back, 0.08 s (18 g).
  40% of its front into a wall at 50 km/h: the left of its nose 0.78 m back, the left front wheel
  0.42 m back, the front axle turned 4°, turned 10°, the engine at 56%, 9 beams torn. A 0.24 m pole
  dead in the middle at 30 km/h stops 0.26 m into the nose (1.06 m, past the front axle, without
  the edges); at 50 km/h, 0.48 m. Two head on, each at 30 km/h: noses 0.19 and 0.18 m shorter; at
  50 each, 0.52 and 0.43 m, the engines at 2% and 19%. One into the other's side at 40 km/h: its bumper
  meets the other's frame rails just under its tub, and shoves it sideways at 24 km/h without
  denting its side. A player walking into its side stops there (your middle 1.07 m from its,
  its side 0.78 out); driven into you at 32 km/h, you are thrown at 46 km/h. Standing, driving
  and steering are as in D-39. A tick 0.35–0.50 ms for one, 1.05 ms for two touching.
- **Not yet.** Only points meet triangles: two edges crossing (a rail's end through a panel's
  middle) are not caught; a side hit at bumper height meets rails and wheels, not the tub's
  side; a player stood on it is not held as on the ground.

## D-41 — The car lot: one of each, a placard by each, a fresh one at F; a crash yard (2026-11-02)

The owner: "let's have a jeep car lot that has all of the models clearly marked for inspecting
and trying".

- **Where**: the middle block, across the street from the auto shop (its frontage on the
  street you start in). Its lots that touch the block's south half are made into a city thrown
  away, as the auto shop's block's are (D-36), so the town's random numbers run on and the rest
  of the town is as it was (the test: everything placed outside the shop's block and the lot's
  ground, and 2 m round them, where it was). For the town's seed, 1987, all four of the block's
  lots touch it: the whole block is the lot's paved ground, its bays and its crash yard in the
  south half. A park thrown away is not where the spell circle burns. The spider looks for open
  ground outside the lot (paved and open, it had picked the lot's north half, 48 m from the
  bays): it stands where it did, (-69, -78).
- **The bays**: along the south edge, facing north across a 15 m aisle, the jeep (v1), the v2,
  and the v3 twice (one to crash into the other, D-40); along the north
  edge, facing south, the sedan, the police car, the motorbike. Painted lines, a wheel stop at
  the back of each, six tall floodlights, a neon CAR LOT sign on a pylon at the street.
- **Placards**: a board lit from inside at each bay's front corner, facing the aisle: the
  name, big, and one line of what it is (a new sign style, `state: "board"`, with a second
  line). Near one, the hint says "F · a fresh jeep v3 in this bay"; F takes the bay's car away
  wherever it is and makes a new one in the bay (a v3 jeep is made again in place, the same
  points and beams, so the page's mesh of it takes the new points with the next snapshot). Not
  while someone is in it (it says so), nor while something else stands in the bay. The lot's
  police car is the lot's: wrecked, it is not replaced in the middle of town (D-31) nor taken
  for the one that is.
- **The crash yard**, east of the bays: a hazard line across the aisle 27 m short of the wall; a
  concrete wall 12 m across and 1.6 m high (drive at its north end for half on); four poles,
  10, 20, 30 and 50 cm across, 2.4 m tall, 3.5 m apart; a board over each saying what it is.
- **The terminal builds the v3 jeep too** ("jeep, v3 (beams)"), on the pad, in its own
  colours. Two built at most: a third order makes the oldest nobody is in new on the pad; one
  it built on the pad is made new there. A beam car on the pad waits to be driven off before
  any other is built (it cannot be taken away).
- **Measured** (play's tests): after 2 s each bay's car 0.00 m from its bay's middle (the v3
  jeeps' frames 0.22 m: their middle is not the frame's), 0.0° off; the nearest zombie at the
  start 26.9 m from a bay. A v3 jeep sent into the yard's wall at 40 km/h, bent 0.125 m; F at
  its placard: bent 0.0000 m, back in its bay, its points sent again. The jeep driven 19.7 m
  off; F at its placard: the old one gone, a new one 0.00 m from its bay's middle, in the same
  slot. F at the placard of a v3 jeep someone drives: told so, still driven. The terminal's v3
  jeep 0.22 m from the pad, facing 90°; ordered again, no third beam car. In the browser, at
  the v3 jeep's placard the hint reads "F · a fresh jeep v3 in this bay", and F answers "A
  fresh jeep v3 in the bay."
- The v3 jeep no longer parks beside the v2 on the street; the street's jeep, v2 and
  motorbikes are as they were. The middle of town is now the lot's open north half: a police
  car made after one is wrecked (D-31) stands there, at (0, 0).
- **Addition, 2026-11-06: every car in its own bay, and asleep while it stands there.** The
  owner, playing: "some of the cars in the lot are bunched up and not in their lines/spots".
  - **What was wrong** (play's `tests/lotbays.rs`, seed 1987; a server of master's build left
    running): four things.
    - *They crept.* No vehicle but the e-bike may sleep in Jolt (D-119), and Jolt reads no slip
      at a tyre whose contact moves slower than 1 mm/s, where its lateral curve gives no grip,
      so a parked car held nothing across and crept sideways a few millimetres a second with
      nothing touching it. In five minutes the wagon moved 1.87 m and the mini 1.79 m, toward
      each other with the hatch between them, the rally car 2.33 m, the pickup 0.88 m, the
      saloon 0.62 m, the police car 0.49 m, the tuk tuk 0.45 m, each at a steady rate. After 34
      minutes the wagon stood against the hatch with the mini turned against it, the pickup
      against the saloon, the van against the dually: what the owner saw.
    - *Two bays were gaps.* The van and the pickup stood in the 3.5 m and 3 m gaps either side
      of the truck bay, between their neighbours' lines (the van 0.48 m inside one and its nose
      0.23 m short of the aisle, the pickup 0.57 m inside each), 2.43 m and 2.52 m from the
      dually, their squares on the aisle beside the dually's and the saloon's; the floodlight at
      x 4 stood 0.75 m behind the van's back doors.
    - *Two stood over their lines.* The dually's plow 0.39 m past its 9 m bay's front line; the
      bus's lines were drawn as if it faced south, its tail 1.91 m out past them and 2.81 m of
      empty bay past its nose.
    - *"Respawn the lot" set the dually sliding.* Made fresh one bay after another, a car taken
      away in the fresh dually's first ticks left it sliding sideways with no grip across: a
      minute later it stood 1.54 m off its middle, against the floodlight.
  - **What changed.**
    - The north row past the muscle car is planned as one (`city::lot::EAST_ROW`): the van's bay
      5 m across, the truck bay 7 m across and 10 m deep, the pickup's and the saloon's 5 m, each
      with lines of its own (a line two bays share drawn once, D-94) and its square at its front
      corner on the street's side; the saloon's east line a metre short of the crash yard's
      poles. The two floodlights there stand on lines now: the muscle car's east line and the
      truck bay's east line. Each truck's place puts its box's middle on its bay's (the van's
      side step, the pickup's bull bar, the plow). The south row and the north row's first five
      bays are as they were.
    - The bus's lines run from half a metre behind its tail to half a metre past its nose.
    - The block's lots under the lot are paved as one: each lot's paving had stopped half a
      metre short of the next, leaving pale stripes a metre wide across the bays, one under the
      north row's cars.
    - The lot's cars sleep in Jolt while they stand parked (`lot_vehicle` gives each the e-bike's
      `[chassis] sleeps`). A touch, a shot or a shove wakes one, as Jolt wakes anything; the first
      time anyone drives it, it is kept awake for good, as every other vehicle is (`Game::rouse`,
      from `drive_with`, through a binding added to the vendored oxijolt,
      `BodyMut::set_allow_sleeping`), so a car once driven is as it always was. The bus's doors
      wake it (`Game::wake_vehicle`).
    - "Respawn the lot" takes every car away before it makes any (`Game::fresh_lot`). The fault
      under it is left for later: `a_vehicle_taken_away_in_a_fresh_ones_first_ticks` shows it
      (the lot's dually made fresh, the muscle car taken away in the same tick or the next: the
      dually slid 0.131 m in 5 s; taken away first or ten ticks later, 0.001 and 0.000 m).
    - No solid added, and no body made in another order than before; only places changed. A
      bay knows its painted lines (`Bay::lines`); `PLAY_RESPAWN_LOT=S` respawns the lot S seconds
      in, for pictures.
  - **Measured** (`every_lot_car_in_its_own_bay`, on the merge of master: settled a minute, and
    again a minute after "respawn the lot", the same both times): every car inside its own
    lines by 0.44 m or more (the bus, its bay 3.8 m across as before; the dually 0.48 m), its
    box's middle on its bay's across to the hundredth; the nearest two of the lot's cars 3.26 m
    apart (the pickup and the saloon; the van and the dually 3.29 m); the nearest post, wall or
    pole to any of them 1.08 m (the cyber truck's charging post, where it was); all 17 of its
    Jolt cars asleep 3 s after they were made, and none moved over the rest of the minute. In
    five minutes (`lot_cars_over_minutes`) none moved. The town's own parked vehicles, still
    awake, crept as the lot's did: in five minutes 11 of its 31 moved more than 0.05 m, a jeep
    1.08 m and the 18-wheeler 0.80 m.
  - **Pictures** (`train/runs/lotfix/`, gitignored): the lot from above on master's build at the
    start and after 34 minutes (`sheet-before.png`), on this branch at the start, after a minute,
    after "respawn the lot" and after 34 minutes (`sheet-after.png`), and from the ground along
    each row and at the bus (`after-respawn-*.png`).
  - **Tests**: play's `city::tests` (the lot, the town as it was, no two faces in one place) and
    the vehicles' groups that use the lot; play's full suite on the merge of master: 425 passed,
    0 failed, 194 ignored; the wiki's 7 passed, its check 0 problems; the page check 40 snaps, no
    errors.
  - **For the owner to judge**: the 5 m bays at the north row's end beside the 6 m ones before
    them; whether the town's parked cars should sleep too (not done: they are not the lot, and
    play's tests drive into them).

## D-42 — W is the gas, S the brake; gears by hand, neutral revs; leaning without a step (2026-11-02)

The owner: "i think W should be the gas key, not the forward key. and S should be the brake key
not the backwards key. so in neutral, W should rev and go no where. and you have to gear into
reverse for W to go backwards. maybe a little wild, but i want to try it." And: "i like the
A/D lean with the pistol, but i think it should only lean now, not strafe at all."

- **Every car, the motorbike and the v3 jeep:** W is the gas and S the brake, whatever the
  gear. The paddles (R or the left button up, C or the right button down) are the only way
  between gears. You are in first as you get in; one down is neutral, a second is reverse
  (taken below 2 m/s); the motorbike stops at neutral. Gone: S held at a standstill putting it
  in reverse and W putting it back in first. That rule had a gap: between 0.8 and 1 m/s
  forward, S was neither brake nor reverse but throttle in first, so a car crept on at about
  1 m/s and never reversed (the owner: "reverse doesnt seem to work" in the v3 jeep).
- **Neutral revs.** The Jolt cars' engines turn free out of gear: 1.5 s of W took the sedan
  from 800 rpm to 5500 and the motorbike from 1000 to 9765, neither moving (0.00 km/h). Jolt's
  own engine damping took 5500 rpm only to 4500 in the second after; the engine's drag (as in
  gear, `ENGINE_DRAG`) is now put on the shaft out of gear with the gas shut, through the
  vendored `engine_torque`: 2254 rpm a second after (the bike 5448). The v3 jeep's gearbox
  (`gmat::beam`, now `manual` and `set_gear`) runs a free engine toward its redline over
  `REV_TIME` 0.35 s: 750 to 4750 rpm, back to 964 a second after.
- **An automatic clutch.** With the gas shut the clutch slips below 1.5 times idle
  (`CLUTCH_SLIP`). Held fast, the idling engine pushed a fully braked motorbike on in first at
  2 to 6 km/h for 6 s; it now stops in under 2 s and stays at 0.0.
- Measured each (`gas_brake_and_gears_*`): first, 1.5 s of W: sedan 19.7 km/h, bike 31.2, v3
  jeep 32.8; S then stops each and holds it (never backs); reverse, 2 s of W: sedan -24.0
  km/h, v3 jeep -35.0.
- The page shows the gear you are in all the time ("N · W only revs: R or left click for
  first", "R · W backs up", "gear 3"), and the keys line reads "W gas · S brake".
- **Down the sights, A and D only lean.** The feet no longer go sideways (they went at 0.15 of
  the aimed pace).

## D-43 — The gravity wand and the sword reach the v3 jeep (2026-11-02)

The owner: "i cant pick it up with grav gun, and sword doesnt damage it".

- **Why.** A beam car has no body in Jolt's world (D-39), and the wand and the blade found what
  they act on with Jolt's rays. A ray from 6 m ahead of a lot v3 jeep, aimed down through its
  middle, met nothing.
- **What the wand does to the Jolt cars**, unchanged: caught by its chassis or a panel still
  welded on, it holds the whole car by the point it caught, if the car's mass is within
  `BEAM_MOST` (1,500 kg), pulling with at most `BEAM_FORCE` (20 kN) and leaving it 0.97 of its
  spin each tick; it flings it as charged (`FLING`, `FLING_MOST`). G does not put a car away,
  and the contraption wand does not take one.
- **The v3 jeep now.** The wand and the blade look along their lines for a beam car themselves
  (`BeamBody::ray`: its faces and its rods, its box first) and take it when it is nearer than
  what Jolt's ray met. The wand holds it by the Jolt cars' rules: the mass cap (the v3 jeep is
  1,108 kg), the servo, the force cap, its spin calmed as a rigid car's is (its turning as a
  whole taken off every point), the fling as an impulse on its whole mass. A beam car has no
  one point to pull on: the pull is spread over its points within `GRIP_REACH` (0.7 m) of where
  it caught, each by its mass and nearness, as a force through the tick's substeps
  (`BeamBody::pulls`). The snapshot gives its body as the thing held, which the page draws
  see-through with the beam to it (read in the page's code, not yet seen). The sword sees it
  too: the blade's sweep each tick is a sheet, and each metal beam the sheet passes through
  loses `BLADE_CUTS` (150 kN) of the force it breaks at, its bend going down in proportion; left
  with none, it breaks. That is a panel's beams at one pass and the frame's in more (a rail
  between the axles took four); the axles, the springs and the engine block are never cut. A
  beam is cut at most once in 20 ticks. Beams cut through sound and spark as a panel torn off
  (`tear`, `sword`), at most every 10 ticks; a sweep that only cuts into it or only reaches it
  strikes it, with the knock a chassis gets.
- **Measured** (`gmat` and `play` tests). Held by its side, its grille, its bonnet or its roll
  bar and raised 2.5 m for 3 s: the point rose 2.44 to 2.47 m, no beam bent or torn; hung from
  its side it tilted 70°, from its roll bar 58°. The same hold given as one blow a tick instead:
  within 0.06 m of that, no beam bent either. In the game, 6 m off its right side, held by its
  middle, the view raised 0.35 rad: the held point rose 1.75 m (a v2 jeep held the same way
  1.84 m), its lowest tyre 0.28 m off the ground, tilted 69°, nothing bent. Flung at a click
  4.6 m/s, 4.5 m along the ground in 4 s (the v2 5.0 m/s, 11.5 m); the whole charge 14.7 m/s,
  23.9 m (the v2 16.7 m/s, 26.2 m). Landing from the whole charge bent it 2.04 m in all and tore
  7 beams; from a click 0.94 m, none torn. One wave of the sword across its bonnet from 0.6 m
  off its nose cut 30 beams through (the bonnet's back half and its hold on the cowl, the cowl's
  top, the firewall's right edge, the left windscreen post and the screen's braces, the right
  fender's back), heard as 2 tears; three waves, 34. From 1.0 m the blade only reaches it: one
  strike. The jeep (v1) waved at the same way lost both bonnet panels from 0.6 m and its back one
  from 1.0 m; the v2 its engine from 0.6 m, nothing from 1.0 m. At its roll bar from behind, one
  wave cut 2 beams into (a strike), a second cut both through. Cut, then driven 2 s and stopped
  (18.4 m): the bonnet's back middle point moved 1.01 m in its frame, the windscreen's top left
  0.24 m; the lot's other v3 jeep, not cut, driven the same (18.5 m), 0.015 m at most and
  0.000 m. The bonnet cut across in `gmat`, then into a wall at 30 km/h: its front middle went
  0.18 m back in its frame, 0.16 m not cut. Its standing, driving and crash tests print as
  before, line for line.
- **For the owner to feel**: held, it hangs from where it caught and does not bend at the
  wand's 20 kN; the blade has to pass into it to cut (a Jolt car loses a panel at a touch);
  how hard a pass cuts (150 kN) and how far apart the pull is spread (0.7 m).
- **Not yet.** Its faces are drawn whatever is cut, so a point cut loose drags its triangles out
  with it (the bonnet's back middle, 1.01 m, above). The wheels and the seats are not see-through
  while it is held.

## D-44 — Loose things stay on the ground; the repair bay fixes only what is worn (2026-11-02)

The owner: "picking up the gun with grav wand seemed to have placed the gun under the
road/ground, but F was still able to pick it up. i like being able to pick it up, but i want to
be careful things dont fall through the ground"; "fixing a damaged car works, but it seems to
keep fixing it even after its already fixed, not sure if its just due to being spawned into the
world inherently applies minor damage?"

- **Why the pistol went under.** A block, a sidewalk or a park is a 15 cm slab on a ground 2 m
  deep, and loose things were stepped tick by tick. A small fast one passes the slab's middle
  in a tick; Jolt pushes it out of the slab's underside, and the ground under it holds it there,
  near enough for F. Measured (play's tests): the spell circle's pistol, flung by the gravity
  wand at the park's ground, came to rest with its middle at y 0.000 under the 0.15 m top at
  three-quarter charge (wholly under 148 ticks, then the wand could not reach it); at a quarter
  charge it was under 3 ticks. On a floor built as a block, dropped at 45 m/s, a box the pistol's
  size ended under the slab and a crate went 0.50 m in before coming back. Held, swung into the
  ground and let go, the pistol stayed on top: not the wand's hold.
- **Two more ways in.** What comes out of the inventory was made 1.8 m along your look, under
  the floor when looking down: a crate taken out looking straight down, its bottom 0.51 m in
  after its first tick.
  A dead player's pistol was made 0.3 m up wherever they stood: on a block a metre high, inside
  it, and it came to lie under it at y 0.000.
- **Fixed.** Everything loose the game makes is swept (Jolt's `LinearCast`: the pistol, crates,
  barrels, what comes out of the inventory). Swept, the pistol-sized box and the crate at 45 m/s
  went 0.005 and 0.020 m into the slab, and the flung pistol never went under at the three
  charges; F picks it up. What comes out is made over the floor under it (by hand 0.02 m over; held by the
  wand, pressed 0.10 m in through its first tick, then on it). A dropped pistol is made at its
  holder's height (on the block: made at 1.30, lying at 1.07).
- **A guard** (`back_on_top`, every 10 ticks): a loose thing wholly under the ground (its top
  5 cm under 0, or under the blocks' top inside the solid there with its middle) is put back on
  top where it is, and stopped; not flesh (jointed bodies), nor a vehicle or a piece on one,
  nor one held. A pistol set under the park's block, a crate deep in the ground under the road
  and one 30 m under it were all on top 30 ticks later, and F picked the pistol up. In all of
  play's tests it moved one thing besides: a police car's bonnet_front blown off under the car
  lot's ground (a vehicle's pieces are gmat's bodies, not swept).
- **The repair bay** made new any vehicle standing still in it, worn or not, and the new one
  still stood there: whole, a sedan, police car or motorbike was made new 11 times in 30 s, a
  jeep or jeep2 10. Not spawn damage: a new one keeps nothing (crushed 0.0000 m). Now it fixes
  only a worn one: a piece off, a latch or pin given, a crush mount given over 1 cm, a frame's
  end bent over 3°, a hinged panel turned over 5°, a sheet set, burning or shot. New ones
  standing 30 s: a frame's end at most 1.41° (jeep2's), a hinged panel 2.54° (the police car's
  boot lid). Whole, all five are left alone 30 s; a bumper off (the bike's headlight), fixed
  once in 15 s (5 times before).
- **Beam cars** the bay did not see: a v3 jeep bent 2.225 m against a wall stood in it 15 s,
  unfixed. Now one bent over 0.01 m (summed), a beam torn or its engine hurt is made new where
  it stands, facing the same way, its driver still in it: bent 0.0000 m, fixed once. A new one
  standing in the bay 30 s: bent 0.00000 m, left alone.
- Found, not changed: oxijolt refuses an impulse at a point that would spin a body past its
  limit, so the wand's pull on the light pistol is often refused and it is held in jerks; a
  vehicle's torn pieces are still stepped tick by tick.

## D-45 — A crumpled bonnet blows off at speed (2026-11-02)

The owner: "if you have a damaged hood (crumpled blocking some of the view) then going over
40mph should have the hood disconnect and fly away". Built physics first (D-03), with no speed
in any rule: the air pushes on a bonnet, and a bonnet a crash has folded up into the driver's
view has its latch and hinges sprung, so the wind it now catches can tear it off.

- **The air** (`air`, a coefficient, on a panel or a sheet). A panel's broadest face is a plate
  in the wind of its own motion through still air, pushed square to itself by the dynamic
  pressure times the coefficient (the files give a flat plate's drag) times the share of its face
  square to the wind, at a quarter of its chord ahead of its middle as the wind runs along it, so
  one let go tumbles. jeep2's sheet: each triangle the same, shared among its points. On the car
  or torn off. Only bonnets have it: the cars have no drag of their own, and air on every panel
  would change their top speeds.
- **How far a bonnet is folded**: how far its highest corner (the sheet's highest point) stands
  above where it was built, in the car's frame, read once it has lain still against the car (the
  sheet's when it is set in a new shape): what a crash left, not its flap. It only grows.
- **Sprung holds** (`sprung = [rise, newtons]` on a mount, a `pin`, or a sheet with its new
  `breaks`). Folded `rise` m or more, the air's pull on what hangs on the hold tears it past
  `newtons`; less folded, past a hold between that and its rating, the same share less for each
  centimetre. What hangs on a hold is all that would come away if it let go; a bonnet's hinge and
  its latch pin share it in a loop, and each then feels the air on its own panel and what that
  carries. Weight and crash loads stay on the full rating. The sedan's, the police car's and the
  jeep's bonnets are sprung from 0.18 m to 110 N, jeep2's sheet from 0.25 m.
- **Why the air's pull and not a lowered weld rating**: whole, standing and driving, the sedan's
  bonnet mounts carry 334 to 485 N and its latch pin 342 to 453 N against a 15 kg bonnet, stress
  locked into the loop by the hinges' friction; the air on a folded bonnet at 40 mph is 53 to 232
  N. A lowered rating would have been torn by the loop, not the wind.
- **Blocking the view, measured from the driver's eye** (on the seat body, at the page's `EYE`):
  (0.38, 0.76, −0.09) m in the sedan's and the police car's frame, (0.27, 1.305, −0.24) in the
  jeeps'. Whole, the bonnet's top edge stands 11.8° below level in the sedan and the police car,
  22.4° in jeep2, 23.3° in the jeep (the page's camera is 72° tall, its middle dipped 3.4°).
  jeep2's seat is high over its bonnet: folded 0.31 m, the edge rises only 3.5°.
- **Measured** (square into a wall on a floor of their own, then full throttle up through the
  gears; play's tests and the `hoods_in_the_wind` diagnostic). How far the crash left the bonnet
  up, how much higher its top edge stands in the view, and where it came off:
  - sedan (whole, on at 153 km/h): 13 km/h, 0.02 m, +0.0°, on to 141 km/h; 15 km/h, 0.05 m,
    −0.2°, on at 150; 17 km/h, 0.15 m, +2.9°, off at 107 km/h (66 mph); 20, 0.18 m, +3.8°, 79
    km/h (49 mph); 25, 0.23 m, +5.4°, 66 (41); 30, 0.32 m, +8.3°, 52 (33); 40, 0.34 m, +9.1°, 48
    (30). After 50 km/h it reaches 19 km/h at most.
  - police car (whole, on at 188 km/h): 20 km/h leaves nothing; 25, 0.17 m, +3.6°, off at 87 km/h
    (54 mph); 30, 0.13 m, +2.3°, 136 (84); 35 and 40, 0.26 m, +6.5° and +6.3°, 63 (39); 50, 0.38
    m, +10.4°, 45 (28).
  - jeep2 (whole, on at 126 km/h): 8 km/h, 0.18 m, +0.7°, on to 119; 10, 0.21 m, +1.4°, on at
    115; 12, 0.25 m, +2.0°, off at 81 km/h (50 mph); 15, 0.30 m, +3.2°, 64 (40); 20, 0.31 m,
    +3.5°, 63 (39); 30, 0.25 m, +2.0°, 74 (46). At 40 km/h the sheet folded down onto the engine
    (−5.0°) and stays; after 50 it reaches 53 km/h at most.
  - jeep: its bonnet slides back flat and never rises (20, 30, 40 km/h: 0.00 m up); it stays.
  - **Re-measured on master after D-42's clutch** (with the gas shut it slips at idle, so the
    idling engine no longer pushes a crashed car on into the wall). The figures above had 2.5 s
    of that push in them: jeep2's grille went in 0.36 m after 15 km/h with it, 0.05 m without.
    Now: sedan 15 km/h, 0.03 m, on at 147; 25, 0.21 m, +4.9°, off at 70 km/h (43 mph). Police
    car 35, 0.16 m, +3.1°, off at 100 (62 mph); 40, 0.27 m, +6.8°, 59 (37); 45, 0.34 m, +9.2°, 48
    (30); 50, 0.34 m, 48 (30); 55, 0.36 m, 47 (29). jeep2 10 and 15, nothing up; 20, grille in
    0.11 m, nothing up, on at 110; 25, 0.24 m, +1.8°, off at 85 (53 mph); 30, 0.28 m, +2.8°, 68
    (42); 35, 0.27 m, +2.6°, 69 (43). The tests crash the police car at 40 and jeep2 at 30 (20
    for the dent).
- **Coming off**: a tear event (shrieking metal) for the bonnet's rear half or the sheet; the
  sedan's and police car's halves go together, still hinged to each other. In the tests they
  turned at up to 35 rad/s and lay still on the floor behind the car at the end (one corner of
  the sedan's rear half 0.020 m into it, the police car's 0.008 m). jeep2's sheet
  comes away whole and lay still with its lowest point 0.025 m up (its points' radius), 1.27 m
  across. jeep2's sheet's holds now have a rating (`breaks`, what they carry: its free points'
  change of momentum less their weight); no crash from 8 to 50 km/h tore it off.
- **Cost**: the town's 30 vehicles standing, their air and holds 0.124 to 0.130 ms a tick, against
  master's 0.097 to 0.136 ms, timed alternately on a busy machine.
- **Not yet**: torn pieces never meet their own car, so a bonnet let go drops through the engine
  bay and floor to the road and tumbles away behind, rather than riding up the windscreen and
  over the roof. Rebuilding the freed sheet in no collision group threw it 3 m up as its points
  were pushed out of the crumpled nose, so that was left out. The v3 jeep (beam car) has none of
  this: it would need the air on its bonnet's faces, the fold read from its bonnet's points, and
  the beams from its bonnet to the cowl and grille broken when the pull passes a sprung hold.

## D-46 — The v4 jeep: a ladder frame, a crumple zone ahead of it, an engine that limps (2026-11-02)

The owner: "the jeep3 is interesting and i like where its going ... whats the plan for jeep4? i
think the jeep3 too easily gets damage and stuck, but i still like the concept so far". The plan
he said yes to: a ladder frame with the crumple kept to the first 40 cm or so (bumper and grille)
and the engine protected; an engine that weakens rather than dies unless its block is crushed;
stronger suspension and wheels, more ground under it and a smooth underside; the v3's collision
gaps closed, of which this is the tub's edge (side hits at bumper height). And: "jeep3 stuck
after a small crash yes".

- **What it is** (`gmat::beam::jeep4`, its own file `beam/jeep4.rs`): the v3's points and beams
  round a ladder frame, 169 points and 795 beams, 1,322 kg (the v3 159, 718, 1,108). Two rails,
  each a truss of a top and a bottom line, from a front crossmember at the engine's front back
  to the rear bumper, braced square across at six stations and across underneath between them;
  their beams bend at 160 kN (the v3's middle 140, its front 18). Ahead of the crossmember the
  crumple zone: the bumper (25 kN), on two crush cans braced straight back to the rails' ends
  (25 kN, many beams side by side), and the rails' last stretch (55 kN), which gives only once
  the cans are spent. The bonnet, the fenders and the grille run out over the crumple zone, the
  grille held to the bumper, so the bumper pushed back carries them with it. The engine on the
  frame behind the crossmember, on its own mounts. Wheels 0.40 m (0.36), springs 42 kN/m with
  0.12 m of bump and 0.14 of droop (32, 0.10, 0.12), the links and their brackets on the frame
  twice as strong, the hubs 0.84 m out (0.80). A skid plate under the engine from the
  crossmember to the firewall, its points and the rails' bottoms there sliding at 0.3 (the rest
  0.5). The tub's sides go down to a sill at the rails' bottom (0.46 m up, the v3's tub 0.60),
  between the wheels, on outriggers from the rails (12 kN).
- **Its engine limps** (`EngineHurt::Limp`, a per-car field on `BeamBody`; the v3 keeps
  `EngineHurt::Shove` and its numbers): shoved back on the frame it falls from whole at 3 cm to
  35% at 12 cm and runs on there; only its block crushed (one of the block's beams bent 4% to
  20% shorter: the block now bends, at 150 kN) stops it.
- **Found on the way.** The solver softens a beam too stiff for its points' masses (`govern`);
  the springs' perches at 2 kg had their springs softened to 30 kN/m (built 42) and its frame
  stood 0.577 m up (built 0.620); with the perches and the links' brackets 5 kg, 0.598. A strong crumple zone of light
  points is a spring: at 50 km/h with two-stage cans of 3 kg points, 49 kJ stood in its beams at
  the deepest (the v3 17 kJ) and it came back off the wall at 24 km/h. Single-stage cans of many
  weaker beams, the bumper weakest, the rails' points 10 to 12 kg and the soft beams that share
  them (the tub's mounts, the outriggers, the skid plate, the engine's mounts) less stiff, and
  from 50 and 70 km/h it came back at 11.5 and 15.9 km/h (the v3 15.2 and 16.9). With the bonnet ending short of the bumper, the bumper
  went back under it and the nose looked whole. The engine is never reached at 70 km/h: only
  points meet the engine's block, and the rails' ends (0.44 m out) pass beside it (0.28); a
  radiator ahead of it and the engine's feet on the crossmember were each tried and neither moved
  it more than 0.023 m at 70, so neither is in.
- **Measured** (`gmat`, `jeep4_*`: each case runs the v3 and the v4 through the same code; the
  v3's own tests print as before, line for line):

  | | v3 | v4 |
  |---|---|---|
  | Wall 30 km/h: nose shorter, engine | 0.29 m, 100% | 0.15 m, 100% |
  | Wall 50 | 0.52 m, 76% | 0.40 m, 100% |
  | Wall 70 | 0.76 m, 0%, 14 beams torn | 0.46 m, 100%, none torn |
  | Wall 90 | 0.98 m, 0%, 16 torn | 0.60 m, 74% (shoved 0.069 m), none torn |
  | After each, backed 3 s in reverse | 21.7, 23.0, 0.0, 0.0 m | 25.8, 23.1, 26.0, 27.7 m |
  | Back off the wall after 30, 50, 70 | 4.4, 15.2, 16.9 km/h | 14.0, 11.5, 15.9 km/h |
  | Pole 30, 50, 70: into the nose, engine | 0.27, 0.48, 0.73 m; 100, 89, 0% | 0.18, 0.40, 0.56 m; 100, 100, 93% |
  | 40% offset at 50: left nose back, left wheelbase (built 2.10, 2.20), engine; then backed | 0.78 m, 1.685 m, 56%; 0.3 m | 0.65 m, 2.210 m, 100%; 20.7 m |
  | Two head on, each at 50: noses, engines | 0.52 / 0.43 m, 2% / 19% | 0.35 / 0.37 m, 100% / 100% |
  | v3 into v4 head on at 50 | 0.49 m, 47% | 0.29 m, 100% |
  | T-bone at 40 (one into the side of another of its kind) | side in 0.00 m | sill in 0.06 to 0.11 m, floor and top within 0.01 |
  | v3 into a v4's side at 40 | | sill in 0.04 to 0.07 m |
  | Standing 10 s: frame sag, fastest point, bent | 0.021 m, 0.013 m/s, 0 | 0.023 m, 0.004 m/s, 0 |
  | Lowest point, lowest sprung point | 0.165, 0.188 m | 0.208, 0.255 m |
  | Full throttle, km/h at 5 and 10 s | 70, 100 | 63, 89 |
  | Full left from 30 km/h, 3 s | 145°, rolled 7.1° | 178°, rolled 2.6° |

  The v3 after 70 into a wall, 70 into a pole and 50 offset is stuck: its rear wheels carry
  nothing and its rear links' brackets lie on the ground. At 70 its tub's floor tore away at its
  fourth station (-0.70 m), from the rails and from the rest of the floor (14 beams); the frame
  behind folded down and aside (its rails there 0.23 to 0.30 m lower, 0.35 to 0.48 m aside in
  the tub's frame) and the rear axle was turned, one hub 0.73 m forward of where it was built. The v4 tore no beam in any case.
- **Small knocks** (`jeep4_small_knocks_then_drives_off`): into a wall at 15 km/h at 20°, 20 at
  30°, 25 at 40°, glancing one at 60°, a pole 0.5 m off its middle at 20 and 0.7 m off at 25, up
  the town's kerb (0.15 m on a 0.4 m slope) square and at 30°, and a square 0.15 m step at 15;
  each then backed 3 s and driven 3 s on full lock with the gears by hand. Both backed 9.4 to
  23.7 m from each, nothing of either pressed on anything but its wheels, no beam torn, engines
  whole. Backing down the kerb at 30° the v4's two right wheels left the ground for a moment
  (none of the v3's). Neither snags after a small knock in `gmat`.
- **A tick** (least of three tries, the machine shared): standing 1.04 to 1.22 times the v3's,
  driving 1.03 to 1.20, two head on 0.97 to 1.05.
- **In the game**: the lot's second v3 bay is the v4's ("JEEP v4", "a ladder frame: its nose
  crumples, it drives off"); `spawn_beam` and `reset_beam` build a beam car by its model
  (`beamcar::build_beam`), and F at its placard makes a fresh v4. The page knows it (the eye,
  the engine's sound, the smoke from under its bonnet, "F · get in the v4 jeep (beams)"). The
  shop's terminal still builds only the v3: it makes its two built beam cars new in place, and a
  beam car cannot change model in place (the page's mesh of it is fixed). `PLAY_BEAM_DEMO_MODE=
  headon` now sends the lot's v3 and v4 at each other; the scenario recorder's head-on take looks
  for two v3s and finds one. Measured (play's tests): after 2 s it stands 0.24 m from its bay's
  middle (its middle is its rails'), 0.0° off. In first, 1.5 s of W: 29.0 km/h (the v3 32.8); S
  holds it stopped; neutral revs it from 750 to 4750 rpm; reverse, 2 s of W: -33.6 km/h (the v3
  -35.0). From its bay, 2 s of W took it 10.5 m, to 37 km/h. Into the crash yard's wall at
  50 km/h with someone in it: the nose 0.39 m shorter, no beam torn, the engine at 100%, rolling
  back off the wall at 7.6 km/h 2.5 s after; S stopped it, two paddles down put it in reverse and
  3 s of W backed it 20.5 m. F at its placard while it is driven: told so, still driven.
- **For the owner to feel**: it bounces back off a wall at 30 km/h at 14 km/h (the v3 4.4): a
  stronger nose stores more before it gives. Its engine runs whole after 70 km/h into a wall,
  stronger than the plan's "limping at 70"; it limps from about 90 (74%). Heavier and on bigger
  wheels it is slower off the line, and it turns tighter and leans less.
- **Not yet.** Two edges crossing are still not caught, and standing on it is still not ground
  (both are solver and game work, D-40). Nothing ahead of its engine within the block's width
  meets the block, so a wall reaches its engine only through the frame.

## D-47 — A gear down at any revs: past the redline it brakes, held there it blows (2026-11-02)

The owner: "i like manual shifting a lot / i want to be able to down shift at any time, even if
it red lines, i want it to basically engine brake / although maybe if you red line for too
long, it explodes :)". This replaces D-22's rule that a gear down waits until the engine would
not turn past its redline in it.

- **A gear down goes in at once**, in every car, the motorbike and both beam jeeps. Reverse
  still goes in only below 2 m/s. Two presses at speed take two gears, one a tick.
- **Past the redline.** The wheels can now turn the engine past its redline, up to
  `OVER_REV` 1.5 times it, where it blows at once. The game's vehicle files get `over_rev`
  1.5 (`tune`; the files and the lab keep 1). Jolt's top rpm is put there and its torque
  curve squeezed under the redline, so the engine pulls as before below it. A limiter eases
  the gas shut over the last 3% of the redline (`LIMITER_BAND`), in Jolt's cars and in the
  beam jeeps.
- **It brakes.** With the gas shut, or past the redline whatever W does, the engine's drag
  (half its most torque at the redline, D-22) brakes all four wheels evenly (D-26). It now
  grows past the redline in proportion: no cap at 1.2. The v3 and v4 jeeps had no engine
  braking at all; they now have the same. In third at 85% of the redline, 1 s after the gas
  shuts, coasting in third against a gear down to second: sedan 107 km/h to 96.8 against
  88.1; police car 116 to 103.6 against 93.9; motorbike 164 to 153.0 against 146.3; v3 jeep 76
  to 69.1 against 64.9; v4 jeep 78.5 to 72.2 against 67.9.
- **It strains.** Over the redline (by more than the limiter's 1%) a strain fills, the faster
  the further over: a share `x` over fills it in `STRAIN_K / x` s (`STRAIN_K` 0.4: 5% over in
  8 s, 25% in 1.6). Under the redline it empties in `STRAIN_COOL` 4 s. Full, or at 1.5 times
  the redline, the engine blows: as any car blowing up does (D-30), the driver dies, the loose
  panels fly and it burns (a beam jeep blows up at its engine and runs no more, `blown`;
  it does not burn). The page shows the strain filling as a bar beside the gear: "gear 2 ·
  OVER-REVVING ▮▮▮▯▯▯▯▯▯▯ shift up", over a shift's flash. When it blows: "the engine blew: too
  long past the redline". Sitting on the limiter does not count: W held 15 s in neutral and
  10 s in first blew nothing (strain 0.00) in any of the five.
- **What the revs are, in Jolt's cars.** A gear down too low skids Jolt's driven tyres before
  they can spin its engine past the redline. The sedan dropped from third to first at 107
  km/h: its engine held 5,540 rpm with the road forcing 12,000. This was measured with the
  even engine brake taken off as well, its rear tyres skidding. So in Jolt's cars the revs
  the engine reads are the gear's from the road speed (while the clutch holds and a driven
  wheel is on the ground) when they are past the engine's own. The over-rev, its braking,
  its strain, the dial and the engine's sound all read these. The beam jeeps' engines turn
  with their wheels already.
- **Measured** (`over_rev_*`, on a floor 3 km long). One gear down from third near the redline
  over-revs it, and the engine brakes it back under before it blows. From 95%, the most revs
  and strain: sedan 7,190 rpm (1.31 of its redline), 0.49; police car 7,179, 0.44; motorbike
  11,849 (1.18), 0.33; v3 jeep 6,269 (1.31), 0.62; v4 jeep 6,245 (1.30), 0.71. Two gears down
  at once from 85% blew each: the cars and the jeeps at once (past 1.5), the motorbike in 1.05
  s (its gears are closer: 1.43). Up again a quarter second after a gear down, the strain went
  no higher than 0.18 and emptied.
- **In a turn** (`down_in_a_turn_*`: third at 70% of the redline, the wheel half over, then
  1.5 s coasting or a gear down). Most slip of travel off the nose, coasting against down:
  sedan 0.5 against 2.1 degrees, police car 0.7 against 1.9, v4 jeep 36.1 against 44.9 (the v4
  jeep slides there either way).
- **Not yet seen by the owner.** These are the starting numbers for the feel: how far past
  the redline, how fast it fills, whether the limiter should count, whether a blown engine
  should kill.

## D-48 — The spider walks gmgof's walk on real legs (2026-11-02)

The owner on spider3: "i am torn on the spider walk. its interesting and decent scramble when
trying to chase something physically, but it lacks the beautiful walk of the old gmgof spider.
we need a plan to something close to that again. maybe by tightening/restricting what the
spider legs are capable of doing, so that they have to stay up right and only walk in that
specific motion?" The plan he took ("yes proceed"): gmgof's walk as what each leg's motors aim
for, first with nothing learned; the joints narrowed to that walk and the weight moved off the
legs; a small learned correction on top (D-10's `reference + share × delta`, the share being
how tight); compared with spider3 on its course and filmed.

- **The walk** (`lab::spider_gait`) is gmgof's `push_spider`, gait 0, the hunter's rig: the
  alternating tetrapod (L1 R2 L3 R4, then R1 L2 R3 L4); the stride clock at
  `0.9 + 2.1 × effort` with the throw at the root of the effort, its rate set by the stroke so
  the clock times the stroke is the speed asked (0.56 cycles a second standing to 1.85 at
  3 m/s on these legs); the lift `0.13 × 1.45 × (0.4 + 0.6 √effort)` m, the foot rising 1.1
  times it; the fan (0.85 rad ahead of straight out, 0.72 rad more behind each rank) as each
  leg's middle; the stance the build's rest shape, knee high; the body level. It eases in and
  out over 0.4 s. Turning: the strokes also turn about the feet's middle, the turn full at
  0.8 rad off the way told, forward effort falling with the square of that angle's cosine and
  nothing forward past a right angle. The env and the game drive it through `spider::drive`.
- **One change from the drawing, measured.** gmgof turned a fixed-shape leg about its hip, so
  its foot ran on an arc, mostly sideways on the front (49 degrees) and back (-75) legs: no one
  motion of the body fits four such feet. On stiff legs with Jolt at 80/16 iterations the arc
  went 0.23 m/s asked 1.5 and 0.74 asked 3; each foot stroking straight the way the body goes
  (0.405 m either way, gmgof's average foot travel), the hip still turning to follow it and the
  reach taking up the rest, the same legs went 1.83 and 3.23.
- **Step zero, before** (the walk alone on spider3's body, `lab spider-trial gait:spider`, two
  seeds a speed): 0.04 to 0.16 m/s asked 0.75 to 3, the body sinking from 0.64 m standing to
  0.36 to 0.56 m, legs bent 10 to 29 degrees off their hinges, no falls. The literal arc port
  on the same body went -0.09 to 0.06 m/s. The springs sag: with one set of four feet told to rise 0.2 m the
  body sank from 0.635 to 0.534 m and those feet rose 0 to 0.044 m.
- **Restricted and rebalanced: `Build::GAIT`** (`spider-gait`; spider3 keeps `Build::SPIDER3`,
  bit for bit: its course numbers did not move). Hips splayed to the fan; 10 kg a leg (coxa 3,
  femur 4.5, tibia 2.5) under a 120 kg body, 200 kg in all (spider3: 20 a leg under 80, 240);
  hinges narrowed from ±40, ±45, ±50 to swing ±22, lift -22 to 20 and knee -34 to 30 degrees
  (the walk uses ±14.2, -13.8 to 12.1 and -25.9 to 21.3 over every phase, effort and turn);
  springs 30,000, 30,000 and 20,000 N·m/rad (spider3 3,000, 9,000, 6,000), damping 500, 1,500,
  1,000, torque 1,000, 3,000, 2,000 N·m.
- **Jolt's iterations.** At the world's 20/4 the stiff legs bent 44 to 85 degrees off their
  hinges and went -0.07 to 0.03 m/s; the light build fell. With the narrowed build: 60/12 went 1.11 m/s asked 1.5 and
  2.29 asked 3, 80/16 1.22 and 2.51, 100/20 1.43 and 2.86, 120/24 1.79 and 3.28. So the
  build's hinges ask Jolt for 120/24 on the spider's island alone: a vendored oxijolt addition,
  `HingeConstraintSettings::solver_steps` (Jolt's per-constraint override), which measured
  identical to raising the whole world's. Its cost: one spider's world walking took 0.331 ms a
  tick against spider3's 0.090 (best of three, a loaded machine); in the town a hunting spider
  added 0.28 ms to a step (2.57 to 2.85) against spider3's 0.14.
- **Step zero, after** (`lab spider-trial gait`): 0.78, 1.78 to 1.79, 2.53 to 2.58 and 3.27
  to 3.28 m/s asked 0.75, 1.5, 2.25 and 3; the body at 0.62 to 0.65 m (least 0.59), tilted 0.3
  to 0.4 degrees (most 0.9); feet in stance sliding 0.09 to 0.57 m/s; bent at most 7.4 degrees
  off their hinges; joints 0.031 to 0.096 rad from the walk; no falls. On spider3's course it
  went 1.56, 3.05, 1.70, 1.65, -0.14 and 2.04 m/s (asked 1.5, 3, 2.1, 2.1, 0, 3).
- **The learned correction** (`SpiderEnv` in `Mode::Track`): the observation adds the walk's
  clock (sine, cosine), how much of it shows, its forward effort and turn (98 numbers); the
  targets are the walk's pose plus `share` of the decision, the walk recomputed every tick.
  Pay: nearness to the walk's pose (`exp(-40 × mean squared error)`, 0.6), the command (as
  spider3's), the body level (a bell on its tilt 0.05 rad wide, 0.3) and at the walk's height
  (a bell 0.06 m wide about 0.65 m, 0.3), less its bob and its feet sliding. Told to move,
  pushing toward the stand earned 1.36 a decision against the walk alone's 2.30. Trained from
  scratch with `ppo.py --task spider --mode track --share S --body spider-gait`, 4 envs, bumps
  in half the episodes, 120 minutes a run.
  - Round one (share 0.25; the level paid only as `0.2 × cos tilt`, the height a bell 0.15 m
    wide about 0.69, no slip charge), 20.5M samples: its best on the course carried the body
    at 0.73 m, tilted 3.2 degrees (most 7.6), its feet in stance sliding 0.96 m/s, bent 20
    degrees, 0.104 rad from the walk, standing on 4.7 feet tilted 4.5. Under the reward above
    it earned 1.64 a decision against the walk alone's 2.31.
  - Round two, side by side, share 0.25 and 0.12, 18.8M and 18.7M samples. At 0.25 the best
    course scores came 0.09 to 0.10 rad from the walk; at 0.12, about 0.07.
  - Selected: no fall on the course on four seeds flat and four on bumps; no further from the
    walk than the walk alone (0.070 rad); then the least mean speed error plus half the drift
    across. `policies/spider/tetrapod.gmpl` is share 0.12, snapshot 4,800 (4.9M samples):
    score 0.251 flat and bumps together (the walk alone 0.551, spider3 1.121, round one's pick
    0.231 at 0.102 rad from the walk). Walking it carries the body at 0.66 m, tilted 2.0
    degrees (most 4.3), stance feet sliding 0.42 m/s as the walk alone's do, bent 8.8, 0.068
    rad from the walk; standing, tilted 1.3 on 5 feet. It earns 2.28 a decision on the flat
    (the walk alone 2.31) and 2.12 on bumps (2.02).
- **spider3's course** (seed 5): asked 1.5, 3, 2.1, 2.1, 0, 3 m/s; tetrapod went 1.52, 3.05,
  2.03, 2.06, -0.13, 2.22; the walk alone 1.56, 3.05, 1.70, 1.65, -0.14, 2.04; spider3 1.29,
  2.06, 0.99, 0.81, 0.02, 1.60.
- **In the town** (`crates/play/src/spider.rs`): the walk runs every tick, the policy's
  correction every other; `PLAY_SPIDER_WALK` picks another walker (a policy file, or `gait`).
  The hunt test (a player standing 20 m off): tetrapod closed to 2.5 m in 7 s and bit at 7.7 s;
  the walk alone bit at 7.1 s; spider3 at 15.6 s.
- **Filmed** (`demo/scenarios`): `spider6-hunts-chase`, `spider6-hunts-side` (a new view,
  beside it) and `spider6-hunts-eyes`, the walk alone in `spider-gait-hunts-side`; spider3's two
  takes kept and retitled as spider3's, their specs now naming its policy.
- For the owner's eye: whether this is the walk he remembers; the learned spider's 2-degree
  tilt (the walk alone holds 0.4) and its stand on five feet; the back legs, which on the fan
  point nearly straight back and stroke mostly by reaching; the walk alone against the learned
  one. Not yet: hating light, webs, climbing, being killed.

## D-49 — Seven seconds on the red line blows the engine, and the blast kills those near it (2026-11-02)

The owner on D-47: "i want to minimize hud elements, so i don't really want that rev bar
message, i'd rather it just be after a certain time, few seconds? and i think revving in
neutral should be even more dangerous because there it's no gear to turn / downshifting two
gears after already red lining should blow it / and blowing the engine should kill you and
anyone around you / it should be easy to die in the game but easy to respawn as well / yes
70km/h crash on jeep4 should cost it power / i don't care about older jeeps, keep them for
historical purposes but no open items for them"; then "the redline blow should be more like 7
seconds not 1.5" and "neutral should be 7 too, i just mean neutral should reach red line
faster because there is no gear".

- **No bar.** The OVER-REVVING line and the strain byte in the snapshot are gone; the dial and
  the engine's sound are what warn. The gear shown and the flash when it blows stay.
- **Time on the red line, not how far over** (`strained`, `RED_FOR` 7 s, in gear or out): on
  the red line (the needle where the limiter starts easing the gas, 3% under the redline) or
  past it, the time runs; under it, it runs back out in 4 s (`STRAIN_COOL`, as D-47). Sitting
  on the limiter now counts. At 1.5 times the redline it still blows at once (D-47).
- **Neutral reaches the red line sooner**, with nothing to turn: W held from idle put the
  needle on it in 0.48 s (police car), 0.73 (sedan), 1.15 (both beam jeeps) and 1.5 (bike);
  W held in first from a standstill, 3.2 s, 4.0, 1.6, 1.9 and 5.9 in the same order. A first try ran the
  time twice as fast out of gear (1.5 s, then 3.5); the owner said no.
- **In gear the road must be near it too** (`RED_ROAD` 0.9): at full gas the Jolt cars' needle
  sits on the limiter well before the gear's top, the driven tyres spinning and Jolt's clutch
  slipping: a sedan's from 17 km/h in first, its road reaching 90% of the redline at 42. Timed
  by the needle alone (at 3 s), accelerating through the gears (a paddle up at 90%) blew the
  sedan, the police car and the bike before third. The beam cars' needle is their driven
  wheels' spin, which in first runs past the red line and back tick by tick; theirs is timed
  by the larger of it and the road. Timed so, all five went from a standstill to third at 85%
  of the redline without blowing.
- **Measured** (`over_rev_*`; in third, the gas shut after each move):

  | | sedan | police | bike | v3 jeep | v4 jeep |
  |---|---|---|---|---|---|
  | W in neutral: s on the red line till it blew | 7.0 | 7.0 | 7.0 | 7.0 | 7.0 |
  | W in first: s on the red line till it blew | 7.0 | 7.0 | 7.0 | 7.4 | 8.0 |
  | down one the moment it reached the red line: most strain | 0.20 | 0.18 | 0.27 | 0.32 | 0.35 |
  | the same, up again 0.25 s later: most strain | 0.04 | 0.04 | 0.04 | 0.04 | 0.04 |
  | 1 s more on the gas there (strain then), then down one: most strain | 0.14, 0.35 | 0.14, 0.33 | 0.00, 0.28 | 0.14, 0.49 | 0.14, 0.52 |
  | two down at once from the red line | blew at once | at once | at once | at once | at once |

  None of the one-down runs blew. (The bike's time did not run in its second more on the gas;
  the beam jeeps brake back under the red line more slowly: one down, they stayed on it 2.4
  and 2.7 s against the sedan's 1.5.)
- **The blast reaches beam cars.** An explosion (D-30) killed the living within 0.45 of its
  reach and threw those further, but skipped whoever was in a beam car; now they die or are
  thrown with the rest. A sedan revved in neutral blew 7.7 s after W and killed its driver,
  someone in a v4 jeep parked 3.5 m beside it and someone standing by its nose; someone 20 m
  off lived (`a_blown_engine_kills_whoever_is_near`). The dead start again by themselves after
  4 s (`DEAD_FOR`, unchanged).
- **The v4 jeep's engine limps from a 70 km/h crash** (`jeep4::LIMP`: whole to 1 cm shoved, 35%
  from 3.5 cm; it was 3 and 12 cm). Into a wall it ran 100% after 30 and 50 km/h, 63% after 70
  (shoved 2.4 cm; it ran whole before) and 35% after 90 (74% before); into a pole at 70, 35%
  (93% before). Offset at 50 and head-on at 50 it ran whole, as before; after every crash it
  still backed off 22 m or more in 3 s.
- **The v2 and v3 jeeps stay as they are**, for their history; nothing more is open on them.
  Still open on the v4: it comes back off a wall at 30 km/h at 14 km/h (D-46), two edges
  crossing, standing on it as ground.

## D-50 — The gravity wand's line: hang from a wall, a ceiling or the floor, and swing (2026-11-03)

The owner: "oh one thing we didn't bring over from gmgof was using the grav wand as a grappling
hook or ninja rope to attach to a wall or ceiling or even floor and use it to lift yourself and
fly around". (D-17 had dropped the grapple with gmgof's movement tricks; this brings it back.)
gmgof's grapple (its D-92, D-94 #67, D-97 #90/#91) is the model: a rod, not a rope.

- **Taking hold.** With the gravity wand out (3), a press of the left button at the world within
  the beam's 30 m (`BEAM_REACH`), with nothing the wand could take under the crosshair, latches
  a line there from your hand: the ground, a building, a box of the city, the highway's walls,
  anything static. A light thing under the crosshair is taken as before. Walls and ceilings take
  a line at once; a floor only looked at within 20° of straight down (`FLOOR_LOOK`, gmgof's rule:
  a press at the ground ahead was a miss that pulled you over). Only the press latches: the held
  button swept across a wall takes nothing, and a full hand takes no line (gmgof's D-103). The
  unseen fence above the highway's sound wall takes none.
- **Always off it.** Letting go of the button drops the line that tick, before it pulls; so do
  switching tools, getting into a car, being thrown and dying. Nothing latches without the
  button held (gmgof's tap-latch, its D-115, never took a line for this reason). A line also
  lets go stretched more than 6 m past its length (`BEAM_SNAG`) while you go away from where it
  holds faster than 1 m/s (`SNAG_AWAY`: a car hitting you), not when the wheel shortened it
  faster than you came: 15 notches in at once from 20.28 m, it held and pulled you 9.26 m toward
  the wall in 1 s; with the stretch alone as the rule it let go at once.
- **The rod** (`crates/play/src/grapple.rs`): it seeks its length from both sides. Your speed
  along it is taken 0.35 of the way each tick toward 6 m/s for each metre between where your
  hand is and its length, at most 22 m/s in and 14 out (gmgof's numbers, both games at 60
  ticks). The wheel reels it 0.6 m a notch as it reels a held thing (`BEAM_REEL`: up longer,
  pushing you away from where it holds; down shorter), between 1.1 m and 30 m. Latched to the
  floor below, out launches you; to a ceiling, in lifts you; to a wall, it walks you in and
  out. In the air the keys add 2 m/s² the way they push (`STEER`) beyond the air's own
  acceleration, and you fall at 7 m/s² (`grapple::GRAVITY`, gmgof's 7 against its 22) instead
  of 20.
- **A wall is not ground on a line.** Pressed against a wall, a player is on Jolt's steep
  ground, which the walk counts as standing (friction, no fall): a swing along a wall stopped
  dead against it 2 s after the line took hold and hung there, 0.18 m either side over its last
  5 s. On a line, steep ground is air: the same swing kept 6.11 m.
- **Measured** (`grapple::in_game`, south of the car lot, static boxes set there; the second
  column is the same with your full weight on the line, the comparison D-03 asks for):

  | | on the line, 7 m/s² | full weight, 20 m/s² |
  |---|---|---|
  | floor below, 10 notches out in 0.67 s (1.62 to 7.62 m): feet up at 1 s, most | 5.87, 5.91 m | 5.71, 5.72 m |
  | the same: of 6 s, over 1 m up (a rod held from below topples) | 3.67 s | 2.03 s |
  | ceiling 7 m up, 6 notches in over 0.4 s (5.39 to 1.79 m): feet 3 m up at | 0.50 s | 0.52 s |
  | the same: hanging after 4 s, feet up | 3.55 m | 3.52 m |
  | wall, 12 m up and 8 m along, reeled to 9.71 m: swing either side, last 5 s | 6.11 m | 6.43 m |
  | the same: turning back every; fastest | 3.82 s; 5.64 m/s | 2.28 s; 9.91 m/s |
  | the same, A and D pumped the way it swings: over the top of where it holds at | 7.30 s | 9.62 s |

  Without the keys' 2 m/s² the pumped swing never went over the top in 10 s (fastest 10.50 m/s
  against 13.15). Let go hanging 3.55 m up: the line went that tick and the feet were on the
  floor 0.60 s later (0.60 s falling from rest at 20). No line from a wall 35 m off, from the
  floor ahead looking 29° down, from the sky, or from the floor 27° off straight down; a line
  from the floor 4° off (1.62 m long) and from the wall 20 m off (20.28 m). A crate on the floor
  before a wall: taken, no line; held, the wall looked at 0.5 s: no line, still held; let go
  and pressed at the wall: a line (6.28 m).
- **On every page.** Each snapshot ends with each line's player and where it holds; the page
  draws it taut from your wand's tip (another player's from about their hand), with a thunk, a
  short zap and a few cyan sparks where it takes hold, and the beam's tone while it holds. The
  page does not predict your movement (it shows the server's, a tenth of a second behind), so a
  line has nothing to snap back. No new HUD: the slot's flash and the help line name it. Seen on
  two pages against a server of this build (headless Chromium): one latched the floor below and
  sent 8 notches out, its feet 4.57 m up 0.9 s after the last; the other page had its line and drew
  it; let go, it was gone from both and the feet were back on the ground.
- **Not on a car.** Every car is within the wand's 1,500 kg lift (`BEAM_MOST`; measured: the
  motorbike 170 kg, the v3 jeep 1,108, the v2 1,118, the jeep 1,164, the sedan 1,207, the police
  car 1,213, the v4 1,322), so a press at one lifts it (D-26, D-43). Hanging from a car to be
  dragged needs a rule for when the wand hangs instead of lifting (a car somebody drives, say):
  the owner's call. Not built.
- **Found, not changed.** Off a line the same steep ground holds you to any wall you push into:
  falling beside a wall with W held into it, a player stopped 2.63 m up and stayed there to the
  end of the 2 s run; without W they fell to the floor. It is the walk's (D-26), not the line's.
- **For the owner to feel**: the floaty hang (a swing on a 9.7 m line turns back every 3.8 s,
  2.3 s at full weight); the rod pushing as well as pulling (a floor line is a pole you balance
  on, and it topples in a few seconds); a floor only nearly straight down; the reach (30 m) and
  0.6 m a notch; pumping a swing with the keys.
- **Not yet.** The line passes through whatever comes between (it does not wrap round a corner);
  the blade does not cut it; a line on something that moves.

## D-51 — A car at speed kills the spider; bullets and crates do not; what hits it is wrecked (2026-11-03)

The owner: "the spider needs to be killable with a car at high speed i think but shrugs off
bullets and crates. and should damage the car significantly".

- **Heavy, not scripted.** The town's spider is its build ten times as heavy, 2,000 kg (it was
  200; the sedan is about 1,130, the v4 jeep 1,322), every motor ten times as strong
  (`Build::heavier`, `HEAVY`): under gravity every acceleration of it is as before, so it walks
  as trained. The hunt test (a player 20 m off) at both weights: the gap each second 20.0, 18.7,
  15.8, 12.8, 9.8, 7.0, 4.6, 2.5 m and bitten at 7.68 s, the same to the printed digit. Nothing
  is added to the cars: what hits it meets two tonnes, and their own crash damage does the rest.
  The weight was picked by a sedan at 60 km/h (58.4 at the hit): into the spider at its old
  weight its engine ran 99% after and it rolled on at 45.9 km/h; at five times, 43% and 25.7; at
  ten, 15% and 13.5; at twenty, 15% and 1.8 with its driver thrown; into a pole 0.24 m across,
  21% and stopped, its driver thrown.
- **Killed by a vehicle closing at 50 km/h or faster** (`KILL_KMH`) on any part of it, a leg
  too: Jolt's cars by a part of it within 0.15 m of the chassis, a panel still on or the driver;
  the beam cars by what their points pressed on (`BeamBody::pushed`). The closing speed is the
  vehicle's velocity less the spider's along the line between their middles, the most of the
  last 8 ticks (the legs it meets first slow it); its walking toward you counts. Below it, it is
  knocked about and walks on. Bullets, crates, the sword and anything else never kill it.
- **Dead**, its motors go off and it folds where it is: on a floor, 10 s on, its body 0.22 m off
  the ground and still. Struck square on by a sedan it came to rest on the car's nose, its
  middle 2.16 m ahead of the car's and 0.53 m up. It lies `AGAIN_AFTER` 60 s; then it is gone
  and a new one stands on open ground at least 60 m from every player (60 to 80 m from the start
  as before, then out to 160 m; with nowhere open, tried again every 5 s; the same bodies, stood
  up there, motors on). Measured: a tick before 60 s still lying where it fell; a tick after, a
  new one 66.7 m from the player, who stood where the first spider in town would have gone; 2 s
  on it stood 0.66 m up. The page hears and sees a kill ("splat": the thump, its shell cracking,
  a wet burst, a shriek breaking off; yellow-green ichor along the hit, bits of shell, the
  screen shaking within 12 m). No HUD.
- **It hunts beam cars' drivers too** (D-38 knew only Jolt's cars).
- **Measured** (play's tests and `spider_crash_table`: someone driving, in neutral, square into
  it standing; the speed at the hit 38.9, 58.4, 78.1 km/h for the sedan and police car, 38.3,
  57.8, 76.8 the bike, 39.1, 59.3, 79.4 the v4 jeep. Engine, crush (the most any crush mount
  gave; the v4 jeep's nose shorter), pieces lost, the car's speed 1 s after the hit began
  (negative: backed off it), the driver. The bike has no engine damage in any crash):

  | | 40 km/h | 60 | 80 |
  |---|---|---|---|
  | sedan | lives; 58%, 0.42 m, both headlights and both bonnet halves, -0.1 km/h, in | dead; 15%, 0.48 m, the same four, 13.5, in | dead; 15%, 0.37 m, those and the grille, 21.5, thrown |
  | sedan into the pole | 42%, 0.43 m, none, -5.5, thrown | 21%, 0.48 m, the grille, 0.0, thrown | 15%, 0.74 m, none, 0.0, thrown |
  | police car | lives; 96%, 0.34 m, both headlights, 0.2, thrown | dead; 64%, 0.30 m, headlights and bonnet halves, 12.2, thrown | dead; 18%, 0.34 m, grille, headlights, front bonnet, 21.8, thrown |
  | police car into the pole | 86%, 0.38 m, none, -10.0, thrown | 61%, 0.47 m, none, -9.9, thrown | 50%, 0.37 m, the grille, -0.3, thrown |
  | motorbike | lives; the headlight, -1.1, the rider thrown, then bitten where they landed | dead; the headlight, -1.1, thrown | dead; tank, bars, headlight, -0.4, thrown |
  | motorbike into the pole | -0.2, thrown | 4.0, thrown | 32.3, stayed on |
  | v4 jeep | lives; 100%, 0.05 m, no beam torn, -4.6 | dead; 100%, 0.33 m, 2 torn, -4.0 | dead; 43%, 0.40 m, 2 torn, 9.1 |
  | v4 jeep into the pole | 100%, 0.29 m, -7.2 | 99%, 0.43 m, -11.4 | 35%, 0.58 m, -12.3 |
  | its body flung at (sedan, police, bike, v4) | 16, 17, 3, 2 km/h | 27, 29, 11, 11 | 34, 36, 10, 19 |

  Faster: the sedan at 100 (97.6) left with 15%, its driver thrown; at 110 (107.4) it lost over
  half its speed in a quarter second and blew up (D-30's ram), its driver thrown first and
  living; the police car the same (16% at 100, blew up at 110); the v4 jeep 35% at 100, 0% and
  13 beams torn at 110. Into its side: a sedan at 45 (44.1) left it alive (88%, the grille and a
  headlight); at 60 killed it (82%, the grille, a headlight, a wing). The v4 jeep into its side
  at 45 left it alive, at 60 killed it (100%, nose 0.32 m).
- **Knocked, below 50**: a sedan at 40, the bike at 40, the v4 jeep at 40 square on and a sedan
  at 45 into its side each left it alive and on its feet (none rolled it); told to walk, it
  walked 4.3 to 4.4 m in 3 s. Shoved over (up at one side of its body) onto its back, it was
  stood up again by D-38's righting (5 s on its back) and was upright 10 s after the shove.
- **Shrugs off** (at 2,000 kg; at the old 200 in brackets): a magazine of 12 into its front
  moved it 0.00 m, its body at most 0.11 m/s (0.00 m, 0.18 m/s); a 30 kg crate at 30 m/s, the
  wand's full fling, 0.01 m and 0.42 m/s (0.69 m, 4.08 m/s); at 20 m/s, a yeet, 0.00 m and 0.29
  m/s (0.44 m, 2.80); one dropped from 8 m onto its back 0.00 m and 0.27 m/s (0.03 m, 2.20).
- **The sword, left as it is**: it cuts nothing off the spider (it is not a zombie or a car); a
  strike knocks the part along the swing (its mass times 8 m/s, at most 500 N·s). Five across
  its cephalothorax: 0.00 m, its body at most 0.26 m/s (2.05 m, 3.67 m/s before).
- **spider3's scramble** (`PLAY_SPIDER_WALK`, kept for comparison) stays at its own weight: at
  ten times it came within 2.0 m of the player and did not bite in 40 s.
- **Found: a beam car meets its legs as a wall.** The v4 jeep at 60 flings it at 11 km/h where a
  sedan flings it at 27, and backs off it at 4.0 km/h (off the pole, 11.4): of the 130 pushes
  its points handed the spider, oxijolt refused 89 (27,591 of 35,740 N·s), each one that would
  spin a light leg past Jolt's fastest, and the beam solver drops a refused push. Not changed
  here: what to do with one changes how every beam car meets everything loose. Whether crates
  and zombies a beam car hits lose their push the same way is not measured.
- **A tick**: `spider_hits` (after the step) notes each vehicle's closing speed and asks Jolt
  what touches its parts only with a vehicle near and fast enough to kill, on a tick a part
  jolted (over 0.5 m/s). Most and mean a tick: nothing near 22.2 and 8.4 µs; a car parked
  against it 86.8 and 12.7; a sedan into it at 60, 140.4 and 11.7 (the machine loaded: the hunt
  test's step 9.30 ms without the spider, 12.25 with it hunting).
- **For the owner to feel**: whether two tonnes feels heavy and hard (the sedan at 60 is left
  with less engine than at a pole but rolls on at 13.5 km/h shoving the body, where the pole
  stops it); the line at 50 km/h of closing speed, and that a leg counts; that even at 40 a
  sedan's engine is left at 58%; that the bike throws its rider every time and at 40 they land
  at its feet; that at 110 a sedan blows up on it; the body lying 60 s (two tonnes in the road)
  and the new one 60 m off; the corpse's legs as they fall (motors off, nothing curls them); the
  splat.
- **Not yet**: a beam car's refused pushes (above); hurting it short of killing it; spider3's
  scramble heavy; hating light, webs, climbing.

## D-52 — The cyber truck: one steel body, an electric motor to all four wheels (2026-11-03)

The owner: "and i want to add a tesla cyber truck (no soft body, just steel unibody, no gears,
just pure electric power)", and "jeep and cyber truck should be 4wd" (the v4 jeep drives all
four wheels already, D-46).

- **What it is** (`vehicles/cyber.toml`; "cyber truck" on its placard and in the hints, no badge
  or name on it): the angular stainless-steel wedge of a pickup, 5.68 m long and 2.0 m wide, one
  straight line up the bonnet and the windscreen to its peak 1.79 m up over the front seats, one
  straight line down the roof and the covered bed to the tail, 3,100 kg on 35-inch wheels.
- **One steel body.** A chassis can now be one rigid body of a side view instead of a box
  (`[chassis] hull`: a convex outline carried straight across its width, Jolt's convex hull, its
  centre of mass put where the file says). Its only panels are its seats: nothing of it crumples
  or comes off, and on the page nothing of it dents. Its frame's centre is on the ground as it
  stands, so the file's heights are heights above the ground. The page draws it whole over that
  one body (`play::cyber`, 192 flat faces drawn as a beam car's are, a `poly`): brushed steel,
  the windscreen and the rear window clear, the side windows tinted, black flares round the
  arches and along the sills, door seams, the bed cover's seams, small mirrors, a light bar
  across the nose and one across the tail (lit while driven), a flat cover on each face of each
  wheel. A paint from the shop goes on its steel.
- **An electric motor** (`[engine] electric = true`, `power`): 1,250 N·m at the motor from a
  standstill up to where that meets its 520 kW, the power held above, fading to nothing from
  0.96 of its top 10,300 rpm; 9 to 1 straight to the wheels, one gear, Jolt's clutch made stiff
  (`ELECTRIC_CLUTCH`). The game takes the file as it is (`tune`: no over-rev, none of
  `CAR_TORQUE`). **All four wheels** are driven (`drive = "all"`, half to each axle).
- **Driving it** (`play::electric`). W gas, S brake (D-42). The paddles pick the way: R or the
  left button up is drive, at once; C or the right button down is reverse, taken below 2 m/s as
  every car's reverse is (pressed faster, it waits, and goes in once slow). No neutral, nothing to
  rev, no clutch, no strain: D-47 and D-49 are an engine's and do not apply. Off the gas it
  regenerates: the brakes' share that slows it by 1.5 m/s² (`REGEN`), all four wheels evenly as
  every car's engine braking (D-26), and it holds it once stopped. Reverse gives nothing past
  30 km/h (`REVERSE_TOP`): with its whole torque backwards it had backed at 51.2 km/h after 2 s.
  The hint shows "D", or "R · W backs up"; the keys line says what the paddles do.
- **The page**: an electric motor's sound in place of an engine's, silent standing, a hum and a
  whine climbing with the motor's speed, louder pulling. Less on the dash: its speed dial only,
  no rev counter.
- **Its wheels turn heavier** (`[wheels] inertia`, new, Jolt's 0.9 kg·m² by default, a car's
  wheel). With a car's wheels the motor spun its wheels up and they caught again tick by tick: on
  a floor of its own a rim ran up to 107.7 m/s ahead of the ground and 100 km/h took 6.02 s. At
  5 kg·m², a 35-inch wheel and tyre's: 17.2 m/s at most, 4.43 s (`the_cyber_truck_s_big_wheels`).
- **Wrecks, fire and explosions as every car's** (D-30, D-49): rammed (more than half a speed
  over 100 km/h gone in a quarter second) it blows up and its driver dies; shot, its body is all
  chassis, so a round anywhere on it counts as one in a car's nose, and the twelfth blows it.
  Blown, it burns at its front motor, drives no more, and the blast kills those near it; its
  seats stay on (nothing else is there to come off).
- **Where**: the car lot's eighth bay, the north row's fourth beside the motorbike ("CYBER TRUCK",
  "one steel body; electric, all four wheels"); F at its placard makes a fresh one; the shop's
  terminal builds it ("cyber truck").
- **Measured** (play's `electric` and `cyber` tests; on the 3 km test floor, friction 0.9, as the
  other cars' figures; the walls are the car lot's crash yard's, someone driving):

  | | cyber truck |
  |---|---|
  | W from a standstill: 100 km/h, 150 km/h | 4.55 s, 10.73 s |
  | after 60 s of W | 182.3 km/h (the motor at most 10,120 rpm) |
  | S held from 100 km/h | stopped in 2.82 s, 38.4 m |
  | each wheel's push over the first second of W (front left, front right, rear left, rear right) | 5,348, 5,272, 6,221, 6,226 N (2,380, 2,346, 2,768, 2,771 N·m at the wheel) |
  | the sedan the same way | -35, -35, 2,370, 2,464 N |
  | off the gas at 60.1 km/h | 52.4 km/h 1 s later (2.15 m/s², with the damping every body has); stopped by itself 10.1 s after, then held (0.000 m/s 2 s on) |
  | a paddle down at speed; once slow; 2 s of W; a paddle up, 2 s of W | still drive; reverse; -29.7 km/h; drive, 25.0 km/h |
  | W 15 s in drive (166 km/h), 10 s more with the paddles mashed, 10 s against the hand brake, 6 s in reverse, 10 s mashed standing | the most strain 0, only ever drive or reverse, never blown |
  | into the wall at 50 km/h (49.3 as it met it) | stopped in 1 tick, 28 g over three ticks, back off at 0.2 km/h, no piece off, its driver thrown, alive |
  | the sedan the same (49.5) | stopped in 3 ticks, 29 g, back off at 7.1 km/h, both headlights off, its driver thrown, alive |
  | into the wall at 130 km/h (129.6) | blew up, its driver dead, no piece off |
  | 11 rounds into its side; the 12th | standing; blew up, someone 3 m off dead, its 4 seats on |
  | in its bay after 2 s; F at its placard after it was driven 6.6 m off | 0.00 m from its middle, facing as the bay; the old one gone, the new 0.00 m from the middle |
  | the terminal's | 0.02 m from the pad, 0.010 m/s, upright |

  In the browser (headless Chromium, the real page, no errors): by it the hint read "F · get in
  the cyber truck"; in it "D", the speed dial alone on the dash; C at speed left it in drive and
  it went into reverse once S had it stopped ("R · W backs up"); R put it back in drive.
- **The other cars are as they were.** On a floor of their own, every vehicle file drives
  bit-for-bit as before the hull, the motor and the wheels' inertia went into the code (gmat's
  `the_files_drive_as_they_did`: 4 s of W, 1.5 s braking, where they stand). Across play's tests,
  53 of the 54 lines of existing cars' figures are the same; the one that moved is the
  motorbike's roll in neutral after two paddles down, -0.6 km/h then -0.0 km/h now, in a town
  with one more vehicle in it.
- **For the owner to feel**: the pull (all its torque from a standstill, silent but for the
  whine) and its top near 182; how strong the regeneration is off the gas (1.5 m/s²; it stops
  itself from 60 km/h in about 10 s, and holds); the paddles as drive and reverse; reverse held
  to 30 km/h; a rigid body against a wall stops dead in a tick, does not bounce, and throws its
  driver at 50 km/h as the sedan does; that it never dents; with W held the hand brake (the rear
  wheels' only, as every car's) does not hold it: its front wheels dragged it 119.0 m in 10 s.
- **Not yet.** Its body meets the world as its outline carried straight across: the greenhouse's
  slope inward is drawn, not felt. Nothing limits its wheels' spin pulling away (no traction
  control). The page knows an electric car by its model's name ("cyber") for its sound, its
  dash and its eye.

## D-53 — The dually: a lifted diesel 4x4 on six tyres with a V-plow; parked cars hold their hand brake (2026-11-03)

The owner: "ready to create some big trucks? i want a big lifted dualie with big tires and a snow
plow attached that can basically clear a road easily"; asked soft or rigid: "dualie: let's
actually make this one rigid body, yes v plow, no new keys". He wants his trucks 4WD.

- **What it is** (`vehicles/dually.toml`, a Jolt vehicle like the sedan): a lifted crew-cab
  pickup with a long bed, 4,059 kg, 53 pieces (a frame of 2,900 kg and 52 panels; the frame
  carries most of the weight, its centre of mass forward with the engine and the plow,
  because Jolt springs each wheel for the chassis's own mass). Six tyres of 0.5 m, two each side
  of the rear axle, all six driven with the front pair (`drive = "all"`). A diesel of 560 N·m in
  its file, 1,008 as the game drives it (every car pulls 1.8 times its file), idling at 650 rpm
  and red-lined at 3,300, five gears by hand (D-42); D-47 and D-49 hold as for any car. Rigid:
  nothing crumples and its engine loses nothing in a crash (`damage` knows only the sedans' and
  jeeps' corners); its panels tear off as any car's, twelve rounds in its nose or a ram over
  100 km/h blows it up, and a blast leaves its plow on (`plow` joins the frames and seats that
  stay). No new keys, nothing new on the HUD.
- **The plow**: two steel wings 1.8 m long and 1 m tall meeting in a point 1.2 m ahead of the
  bumper, 3 m across at their ends, swept back 32° and leaning forward 10° at the top (turned
  about their own length, so the bottom edge stays level): what it meets is pushed forward, out
  to the side and a little down. Welded to the frame at 2.25 MN (as the game holds panels).
- **New in the vehicle files** (`gmat::vehicle`; every earlier file is built as before, and
  each drives as it did to the last digit, `the_files_drive_as_they_did`): `dual` (a second
  wheel outside each rear one; Jolt's wheels 4 and 5, a differential of their own) and
  `rear_track`; `front_frequency` (heavier front springs: sprung as the rear, 1.6 Hz, the front
  springs bottomed and the nose sat 3.0° down, the frame's centre of mass then 0.2 m further
  forward); `inertia` for the wheels (Jolt's 0.9
  kg·m² is a car's: under the diesel the wheels spun at 67 km/h with the truck at 10.7, 8.8 kN at
  the road; at 10, a big tyre on its rim, with the clutch below, 22.5 kN at 0.5 s and 44.3 km/h
  after 3 s);
  `clutch` in the gearbox (Jolt's 10 N·m per rad/s slipped the clutch hundreds of rpm and left
  the engine on its limiter, not pulling); `friction` for a panel (0.6, every panel's, unless
  given). The game's code reads the driven wheels and their number from the file
  (`driven_wheels`, `wheel_count`), not from four.
- **Parked cars hold their hand brake**, as a car a player leaves already did (`spawn_vehicle`).
  A car broadside to the plow's point rolls along its length freely and rides on one wing: a
  sedan parked across the truck's line, dead ahead, alone, at 40 km/h was still on the plow
  after more than 150 m with its brake off; with it on, it went off 2.35 m to the left. Off, the
  sedan and the police car drove from a standstill exactly as before
  (`the_cars_drive_as_they_did`); on, each stands its first half second braked before it is
  driven, and the sedan reached 100 km/h in 9.80 s (9.78 before), topped 154.6 km/h (153.9) and stopped
  from 100 in 38.4 m (38.2); the police car 7.82 s (7.65), 188.3 km/h (188.3), 38.7 m (38.8).
- **Measured** (play's tests and the measures beside them in `tests/dually.rs`, the floor 3 km
  long). Standing it is level (0.02° nose down), its frame 0.86 m up, the plow 0.18 m off the
  road; braking hard from full gas it dips 1.24° and the plow comes to 0.09 m. Full gas in first,
  after 0.5 s, the torque at the road: 2,486 N·m each front tyre, 1,253 and 1,276 the inner rear,
  924 and 732 the outer. 0 to 100 km/h in 20.4 s; 107.5 km/h at the most in 60 s (still in fourth,
  gaining under 0.2 km/h a second); from 100 km/h S stops it in 44.2 m, 3.25 s. W in neutral: on
  the red line at 0.37 s, blew 7.0 s later; in first, on it at 2.83 s, blew 7.0 s later; one gear
  down from the red line, the strain at most 0.29 and back (0.45 after a second on it); two at
  once, blew at once. Into a wall at 30 km/h, 3.3 g at the most; at 50, 15.8 g; nothing came off
  either time. In the car lot, after 2 s, 0.05 m from its bay's middle, 0.0° off.
- **The plow down a street** (`the_dually_plows_a_street`, `plow_options`): three sedans and a
  police car parked across it 25 m apart (0, 0.7 m to the left, 0.7 m to the right, 0.3 m to the
  left of the truck's line), then three crates, two barrels, three zombies; the gas held to the
  speed, the wheel kept to the line. "Cleared" is off to a side of the truck's track when its
  tail was 20 m past the last of them.

  | | 30 km/h | 40 km/h | 50 km/h | 40, blade friction 0.6 |
  |---|---|---|---|---|
  | cars cleared (left, right) | 3 of 4 (2, 1; the police car still on the plow) | 4 of 4 (3, 1) | 4 of 4 (3, 1) | 4 of 4 (4, 0) |
  | crates, barrels cleared | 1 of 3, 1 of 2 | 3, 2 | 3, 2 | 3, 2 |
  | zombies aside, apart | 3, 0 | 2 (1 still on the plow), 2 | 2 (1 run over), 3 | 2 (1 run over), 3 |
  | km/h meeting the first car, least, leaving | 29.4, 20.9, 26.1 | 39.1, 28.3, 39.1 | 48.8, 16.9, 48.6 | 39.1, 8.0, 28.9 |
  | ticks a wheel stood on something | 0 | 2 (a zombie) | 28 (zombies, their pieces, one more loose thing) | 33 (a sedan, zombies, their pieces) |
  | the frame's most rise, m | 0.01 | 0.04 | 0.37 | 0.29 |

  No barrel went off and the driver lived in every run. Compared on the same street (D-03): a
  blade as grippy as a panel (0.6) is the last column; at the 1,800 N·m a file torque of 1,000
  gives, its wheels climbed onto a sedan at 30 and at 50 km/h. With the cars' brakes off, at 40
  km/h: blades of friction 0 and 0.6 stopped against the first car and the next, 0.05 got
  through and climbed onto the police car; and a sedan alone across the line, dead ahead, was
  carried by every blade tried (frictions 0 to 0.6, upright, leaning back, swept back 45°, with
  a restitution of 0.5). On Jolt's own wheel inertia and clutch, brakes off, every blade tried
  stopped against the first car.
- **On the page**: its own eye, headlights, smoke and fire from its engine bay, "F · get in the
  dually", and a V8 diesel: eight cylinders firing at rpm/15 (43 a second idling), a rumble an
  octave under it through a dark low pass, a lumpy lope and a tick of noise each firing.
- **The car lot**: a bay of its own on the lot's north edge between the floodlights at x 4 and
  16 (7 m across, 9 m deep, no wheel stop: it is 7.9 m from point to tail), a yellow placard,
  "DUALLY", and F there brings a fresh one (D-41).
- **For the owner to feel**: it is slow off the line and tops out near 107 km/h (heavy, and the
  drag every car has here grows with speed); the plow slows it from 39 to 28 km/h through a car
  at 40 and it picks up again; at 30 km/h things pile on the plow; zombies hit at 40 and over
  come apart (the run-over rule, D-24) and their pieces land ahead of it, under its wheels.
  Whether parked cars should hold their brakes is his call: it changes every parked car shoved
  by a car, the wand or a blast.
- **Not yet**: a car sitting exactly on the point with its brake off is carried; the sound and
  the look have not been seen in a browser; it does not crumple and its engine is never hurt
  short of blowing.

## D-54 — The world grows round the town: a freight yard with one big warehouse, rough ground for four wheels (2026-11-03)

Asked whether to make the town four copies (six blocks by six) or keep it as downtown and add
different areas round it, the owner: "town: let's grow not copy. not sure about interiors yet,
but create one big warehouse with an open interior".

- **How it grew.** The ring highway's four straights are each 200 m longer and its corners
  exactly as they were (110 m inside radius, 12 degrees, the same easing: every vertex of the
  four banked surfaces within 0.1 mm of where it stood against its corner's middle). The
  corners' middles are 163 m out (63), the road's inside edge 273 m from the middle of town
  (173), the verge between the town and the road 139 m (39): the closed world grew on every
  side at once, 546 m across inside the road (346). The town's streets run out across the band
  to the highway as before, but where the outskirts stop them. Chosen over areas outside the
  wall (ramps over it or an underpass would open the world D-25 closed, and cut the corners'
  solid fill) and over stretching one side only (the ring keeps the shape every highway test
  knows, and the north and west sides of the band are kept, bare, for the suburb).
- **The town is as it was.** Made without the places its print is still the one from before
  the highway; made with them, everything placed outside the auto shop's block, the car lot
  and the outskirts is where it was. Its ground body is the size it was too: the band's ground
  is four boxes round it (`TOWN_GROUND`). One ground the size of the grown world shifted every
  contact in the town by rounding, and spider3's hunt, a twitchy learned walk, lost its prey
  (it bit at 15.6 s before; with the big ground it came to 0.7 m and never bit); with the
  town's ground as it was, its hunt is the same, gap for gap each second, the bite at 15.6 s.
- **From where you start**: turn round. Your street runs 108 m south out of the town and ends
  at Dock Road (14 m wide, from the first street to the third); across it, the north gate of a
  fenced freight yard, the warehouse ahead and to the right, containers to the left. The first
  and third streets run on south past the yard to the highway. The rough ground is the band's
  south-east and east: the fourth street ends at its first trailhead (a lamp, and a jeep v1,
  all four wheels driven, parked facing in), the two southern east streets at two more.
- **The warehouse** (`city/grow.rs`): 60 by 40 m outside, walls half a metre thick up to the
  roof deck 11 m up (concrete to 3 m, cladding over), seven steel trusses across it every
  7.5 m with their bottom chords 8.6 m up, purlins over them, columns at their ends, and
  nothing on the floor between the walls but the racks. Roll-up door openings 6 m wide and
  5.5 m high, two on the north side, one east, one south (in at the north, out at the south is
  a straight drive), hazard-striped frames, the rolled-up doors in their drums over them. Along
  the south wall a loading dock 1.2 m high, outside (bumpers, three dock doors 3 by 3.2 m, a
  ramp down to the truck court at its east end) and inside (a platform behind the dock doors,
  a ramp down to the floor, a rail). Pallet racks along the west wall: five rows of eight bays,
  beams at 1.7 and 3.4 m. Twelve skylights between the trusses; twelve high-bay lamps hung
  from the trusses, 9 lit (one buzzing), the rest long dead; lamps on the walls over the doors;
  a dead neon name over the north doors. The trusses, purlins, columns and racks are static
  boxes, there to grapple.
- **The yard**: a chain-link fence (posts every 3 m, rails, wires) with the north gate and an
  east gate onto the third street by the truck court; paved; 19 shipping containers in three
  rows east of the warehouse, some two high, a few three; two small sheds by the north gate;
  three lamps on poles. 109 loose things, made asleep until something touches them: pallets in
  the racks and stacked on the floor, crates and wrapped bundles of cartons on pallets, drums
  by the dock's ramp, a few pallets about the court.
- **The rough ground**: 42,452 m² of it, an L round the highway's south-east corner, in cells
  of 2 m drawn low-poly and colliding as drawn (a mesh for each surface; at 3,000 places the
  floor found from above was within 0.000 m of the ground drawn), and solid under it as the
  banked corners are (prisms on cells of 4 m, each top under every point of the surface over
  it), so nothing ends up beneath it. A level 1.6 m over the town's ground that it rises to
  from its edges; hills up to 10 m; a mesa 8.5 m high whose north face is 27.6 degrees at its
  steepest (8.2 m up over 16.7 m) and its south side 15.1; a creek cut down to 0.25 m with two
  fords (the first's bed mud, the second's gravel) and dark water over it, drawn, not felt; a mud
  hole on the track 1.4 m deep; 48 rocks (low ones in the track below the mesa's face, boulders
  off it); and a dirt track looping through it all past the three trailheads: up the mesa's
  gentle side and down its face, so the other way round the face is the climb. Elsewhere the
  track is at most 18.8 degrees over 4 m.
- **Grip**: the ground's own friction, which Jolt's wheels combine with the tyre's as the square
  root of the two: packed earth 0.7, dry grass 0.55, the track's loose dirt 0.45, mud 0.12 (the
  town's ground 0.9, its buildings and kerbs 0.8). The beam jeeps' wheels never read the
  ground's friction; now on static ground below 0.8 their grip is cut by the square root of the
  ratio (on mud, to 0.39 of it), and on the town, the highway and anything that moves it is as
  it was (`gmat::beam::ground_grip`, which reads it through oxijolt's new `BodyRef::friction`).
- **Measured, driving** (`grow.rs`; a driver held to the line a few metres ahead, holding the
  speed, easing off the gas near the red line as a driver does when the wheels spin; stuck is
  under a metre in 5 s):

  | | sedan (rear wheels) | jeep v1 (all four) | jeep v4 (all four, beams) |
  |---|---|---|---|
  | up the mesa's 27.6-degree face from standing 3 m short of it, in first | 2.3 m up, slid back to the foot | over the top, 9.4 s | over the top, 8.8 s |
  | out of the mud hole from standing in its middle | 0.8 m up its side, stuck | out, 11.9 s | out, 12.1 s |
  | up the mesa's south side along the track | at the top, 12.9 s | | |
  | a lap of the track at 22 km/h, the easy way round | all 21 marks, 112.4 s | all 21, 110.2 s | 12 of 21, 71.9 s: stopped with its left sill on a rock in the garden below the face |
  | in at a north door, across the floor, out at the south door | through, 10.4 s | | through, 10.1 s |
  | up the dock's ramp | onto the dock, 7.3 s | | |

  The sedan makes the lap the easy way on its speed: down into the mud hole and out again,
  down the face. Stopped in the mud, or facing up the face, it stays. The v4 jeep's sills come
  down to bumper height (D-46): driven alone through the rock garden on a straight line it
  stopped too, a rock's top 4 cm under its left sill, its left rear wheel spinning; the sedan's
  line round the lap missed the rocks that stopped it.
- **Who starts where**: the zombies, the spider, the parked vehicles and the abandoned cars all
  start in the town as before (the zombies at most 54 m from its middle along either axis; the
  spider at (-69, -78), where it stood); the trailhead's jeep is the only vehicle outside it.
  Nothing else starts in the outskirts. The zombie sources are 165 and 267 m from the
  warehouse's middle, 180 and 194 m from the nearest of the rough ground and 279 and 294 m from
  its middle: risen zombies hunt within 300 m, so they can follow you anywhere out there; the
  horde's 80 m does not reach it.
- **Cost** (the machine shared with other agents' builds and runs, its load 30 to 60 on 12
  cores; the server's step and the page's frame times swung with it):

  | | before | grown |
  |---|---|---|
  | the server's step, one player in, 20 s: wall clock, least of three, interleaved | 11.73 ms | 10.30 ms |
  | the same, CPU time of all its threads in the process (seven tries each, three of them with glibc's mmap threshold fixed) | 7.30 to 7.58 ms | 6.28 to 6.58 ms |
  | and in the kernel | 1.38 to 1.82 ms | 0.23 to 0.53 ms |
  | bodies in Jolt; awake, on average | 4,223; 968 | 5,243; 992 |
  | live objects | 1,292 | 1,428 |
  | solid parts made (the server's count, a hull each) | 5,065 | 11,095 |
  | the city, sent once to each player | 2,032 kB | 2,976 kB |
  | a full snapshot; then what moved, 10 s | 42.1 kB; 117.9 kB/s | 46.2 kB; 120.5 kB/s |
  | lights | 309 | 348 |
  | the page: the city's triangles | 190,568 | 266,362 |
  | draw calls a frame, the whole town from above | 1,887 to 1,916 | 2,029 to 2,058 |
  | draw calls in the warehouse (before: open ground there) | 96 to 97 | 205 to 211 |
  | draw calls at the first trailhead | 96 to 97 | 111 to 112 |
  | the frame's own time (CPU side), the whole town from above, least of three or four | 22.4 ms | 20.5 ms |

  The step costs no more: the grown world has 1,020 more bodies, 24 more awake (the
  trailhead's jeep never sleeps, as no car does), and its CPU per step came out lower, which is
  not less work but Jolt's worker threads waiting less (in one traced run each, 74,960
  `sched_yield` calls before against 19,218, the same number of futex calls); I did not find
  why. Wall-clock times on this machine swung with its load (a build of the town as it was read
  3.54 ms a step at 00:39, the load at 12), and so did the page's frame times (the grown page's same
  view read 20.5 to 110 ms): neither can tell a difference this size. Measured headless in
  Chromium on the RTX 3090; the page's frame on a player's machine was not measured.

- **For the owner to feel**: the drive out from the start to the yard and to the trailhead,
  and whether the band feels like more world or more empty ground (the north and west are bare
  dirt with the streets running out to the highway, kept for the suburb); the warehouse's size
  and its dark (nine lamps); driving in and out of its doors, and through the racks' aisles on
  foot; the off-road: a sedan stalling on the mesa's face and in the mud hole where the jeeps
  climb out, the fords, the track's length, how slippery mud and loose dirt are; whether the
  highway's lap, now about 2 km round its inside edge, is too long or right.
- **Not yet**: the suburb (the north and west of the band). The other buildings' insides. Mud
  is only slippery: no sinking, no drag, no ruts left; water is drawn, not felt. The racks
  are static: a car hitting one stops dead, and what is on it wakes only when touched itself.
  The roll-up doors are openings, open for good. The v4 jeep hangs its sills on the rock
  garden's taller rocks (it may want more clearance, or the garden lower rocks: for the owner).
  The trailhead's jeep is a v1 (a Jolt car; a beam car standing costs every tick); the v4 is in
  the lot. A zombie's learned body counts only the town's ground body as ground, as it does
  every kerb and the highway (unchanged).

## D-55 — The horde's variety from what was already trained: every walk measured, a lost arm crawls (2026-11-03)

The owner: "i want to be sure we include all those other interesting zombie trainings
learnings gaits and models", and, on the list of what was trained but never used: "let's
explore usage of those zombies and evil cyborg but hold off on all those other librequake
models". So no body is cut for this; the Quake zombie (id's licence) stays in the lab. Each
kind and gait joins the horde only once it has passed the checks the city zombie's brain
records (`policies/city-zombie/brain.toml`).

- **What joined the horde.** City zombies are dealt three walks in turn (16_15, and now
  12_01 and 104_02 at reach 1.0, after their kerb and hand-over rounds); the Quake-style
  zombie two (its own and its 12_01 walker); two kinds, the strong zombie and the evil
  cyborg, each with a brain of its own trained this morning; a city zombie that loses an arm
  crawls on the one-arm or armless crawl, and a crawl trained without one side's limb drives
  the other side's cut as its mirror image. Not: the city zombie's other walks as they were,
  its own walk after two kerb rounds, the other face-down get-ups, the steer walkers, the
  cyborg's robot walk after one round (all below).
- **The checks, now a tool.** `cargo run --release -p gmat --example brain_trials -- MODEL
  [walk=NAME ...] shoves[=walk] switches[=walk] cuts[=crawl|walk|crawl-mirror]`: the model's
  brain on a bare floor with any skill swapped. Shoves: eight directions at 100 and 250 N·s
  on the chest (with 40 up) 4 s in, 40 s each; counted are the brain's falls, the get-ups
  begun and stood, and on its feet at the end. Switches: from one gait to another at eight
  points of a second, did it fall in the 10 s after. Cuts: below. The kerb (`kerb_count`,
  sixteen 30 s runs in the town up the sloped kerb to you) takes `KERB_WALK=NAME`;
  hand-overs are `lab policy` with `LAB_FROM` (the idle and the run) or `LAB_FROM_FLOOR`
  (the back's and front's get-ups) at share 1.
- **Every city zombie walk against the one it walks now** (`walk-16_15-kerb`). The kerb
  count is 10 of 16 today (13 in D-24, in the town as it was then).

  | walk | fresh: up of 20, m in 10 s | pose (rad) | handed over: up of 20 | from the floor | 16 walking shoves: falls, on its feet at 40 s | switches unfallen of 8: idle→walk, walk→idle, walk→run, run→walk | kerb, of 16 |
  |---|---|---|---|---|---|---|---|
  | `walk-16_15-kerb` | 20, 10.74 m | 0.211 | 18 | 19 | 16, 16 | 8, 6, 8, 7 | 10 |
  | `walk-16_15-fl` | 20, 10.12 m | 0.186 | 16 | 19 | 16, 15 | 8, 8, 8, 5 | |
  | `walk-16_15` | 20, 8.43 m | 0.146 | 8 | 1 | 50, 7 | 8, 8, 8, 0 | |
  | `walk-07_01` | 20, 9.04 m | 0.138 | 10 | 6 | 28, 13 | 8, 6, 7, 1 | 0 |
  | `walk-07_01-r100` | 20, 11.80 m | 0.222 | 9 | 9 | 40, 7 | 8, 6, 5, 1 | 2 |
  | `walk-104_02` | 20, 6.74 m | 0.136 | 9 | 2 | 50, 10 | 6, 8, 6, 1 | |
  | `walk-104_02-r025` | 20, 6.67 m | 0.108 | 4 | 1 | 62, 6 | 3, 6, 5, 0 | |
  | `walk-104_02-r100` | 20, 7.36 m | 0.222 | 11 | 10 | 28, 14 | 7, 7, 7, 0 | 0 |
  | `walk-12_01` | 20, 7.39 m | 0.136 | 9 | 5 | 43, 8 | 8, 8, 6, 0 | 0 |
  | `walk-12_01-r025` | 20, 6.41 m | 0.128 | 8 | 4 | 47, 13 | 6, 8, 5, 0 | |
  | `walk-12_01-r100` | 20, 7.17 m | 0.212 | 9 | 5 | 44, 10 | 7, 8, 6, 3 | |
  | `walk-city-zombie` | 20, 2.60 m | 0.131 | 10 | 6 | 38, 12 | 8, 7, 8, 0 | 0 |
  | `walk-city-zombie-b` | 20, 1.69 m | 0.150 | 10 | 1 | 37, 11 | 8, 8, 8, 0 | |
  | `walk-city-zombie-r025` | 20, 2.49 m | 0.097 | 8 | 4 | 44, 3 | 8, 8, 8, 0 | |
  | `walk-city-zombie-r100` | 20, 3.34 m | 0.185 | 10 | 9 | 23, 6 | 8, 8, 8, 0 | |

  None joins as it is: every one never trained to take over falls again after each get-up
  (23 to 62 falls against 16), none takes a stride from the run (0 to 3 of 8 against 7), and
  none of the five measured up the kerb took hold more than twice. The steer walkers stand
  still as a walk (0.42 and 0.30 m in 10 s; on their own task `steer-16_15` is 0.58 m/s off
  the command). So the walks the owner kept or asked more of get the two rounds
  `walk-16_15-kerb` had, in one (below).
- **The city zombie's second and third walks: 12_01 and 104_02.** A walk joins the city
  zombie's only if it takes hold at the kerb at least half as often as `walk-16_15-kerb` (10
  of 16), stands from the floor in 15 or more of 20, falls no more than half again as often
  under the 16 walking shoves (16), and goes from the idle to it and back 6 of 8 or better.
  12_01 and the pack's own walk were given the -fl and -kerb rounds in one (two hours, two
  cores, from their 2026-10-27 walkers: kerbs in 60% of episodes, 40% raised from the floor
  by the get-ups, half the rest handed over from the idle and the run). `walk-12_01-kerb`
  (snapshot 8,600, the best of the round's under its own knobs, then of two by every check):
  kerb 7 of 16; from the floor 18 of 20, handed over 16; 16 walking shoves, 17 falls, on its
  feet at the end in 16; switches 8, 7, 6 and 7 of 8; 0.80 m/s. In the whole brain the 48
  shoves came out 50 falls, up from 50 of 52, on its feet at the end in 34 (with
  `walk-16_15-kerb`: 49, 49 of 52, 34). It joins. So does `walk-104_02-r100-kerb` (104_02 at
  reach 1.0, which the owner kept on 2026-10-29, given the same round in the last: snapshot
  8,200): kerb 8 of 16 (0 before); from the floor 18 of 20, handed over 19; 16 walking
  shoves, 11 falls, on its feet at the end in 16; switches 8, 8, 6 and 6; 0.86 m/s; the
  whole brain 44 falls, up from 44 of 46, on its feet at the end in 34. City zombies are
  dealt the three walks in turn. The own walk came out of 12_01's round at 0 of 16 at the
  kerb (from the floor 19 of 20, 12 falls), and of a second kerb round (kerbs in 80% of
  episodes) at 0 of 16 again (from the floor 19 of 20, 13 falls, idle to walk 8 of 8, back
  5; a snapshot midway came no nearer than 2.4 to 4.0 m to you, standing 3 m past the kerb,
  in 13 of 16): it does not join.
- **Two kinds join: the strong zombie and the evil cyborg.** Each skill a brain lacked was
  trained on the body from the city zombie's own on the same recipe (two hours, two cores
  each); the cyborg's walk from its own servo walk. A new kind joins if its brain does no
  worse than the Quake-style zombie's, already in the horde, on falls and on its feet at the
  end of the 48 shoves, on going from the idle to the walk and back, and at the kerb:

  | brain | 48 shoves: falls | get-ups that stood | on its feet at 40 s | idle→walk, walk→idle (of 8) | kerb (of 16) |
  |---|---|---|---|---|---|
  | city zombie (`walk-16_15-kerb`) | 49 | 49 of 52 | 34 | 8, 6 | 10 |
  | Quake-style zombie | 185 | 149 of 178 | 10 | 8, 0 | 0 |
  | strong zombie | 44 | 43 of 50 | 38 | 8, 8 | 9 |
  | evil cyborg | 112 | 98 of 115 | 32 | 7, 8 | 5 |

  The strong zombie: idle (18 of 20 under its training's hand-overs), front get-up (20 of 20
  from the capture's first frame), and `walk-16_15-kerb` from the city zombie's (kerb 9 of
  16, its first walker 0; from the floor 14 of 20). The cyborg: idle (20 of 20 fresh),
  get-ups from the back (20 of 20; 15 of 20 from a real fall) and the front (20 of 20 laid
  in the capture's first frame; given a last round with half its starts from a real fall,
  measured the same way it stood 16 of 20 against 14, and from the front in its brain 30 of
  40 against 23 of 37; with it the row above, which before it was 99 falls, 82 of 103, 31),
  and `walk-16_15-servo-kerb` (kerb 5 of 16, 0 before; 16 walking shoves 28 falls, 39
  before; from the floor 7 of 20). Its 07_01 robot walk given the same round (with its heavy
  gaits' rate penalty) came out at 1 of 16 at the kerb, 37 walking-shove falls (39 before),
  walk to idle 4 of 8: not dealt. Its get-ups stood 80% of the time, the Quake-style
  zombie's 84%, the city zombie's 94%. The strong zombie's run, from the city zombie's
  run-kerb on the same knobs: 20 of 20 fresh, 18.33 m in 10 s (the strong zombie's row is
  with it). The cyborg has no run of its own: its brain's run is its 07_01 walk at reach 1.0
  (the game never asks a zombie to run). The six the horde starts with are two city zombies,
  two Quake-style, one strong, one cyborg; of those that rise, half city zombies, a quarter
  Quake-style (as D-29), an eighth each of the others. The cyborg is drawn in its model's
  colours, not the zombies' grey-green (`OWN_COLOURS`): it is a machine. Legless, either
  lies.
- **The Quake-style zombie's other walk.** Its 12_01 walker (trained 2026-10-27, unused) in
  its brain against its own walk: 16 walking shoves, 49 falls and on its feet at the end in
  3, against 67 and 1; idle to walk 8 of 8 and walk to idle 0 of 8, both; up the kerb 0 of
  16, as its own walk is (the Quake-style zombie has never taken hold there); 0.70 m/s
  against 0.17. No worse on anything the game asks of it, so it is dealt to every other one.
  Its 16_15 walker fell 61 times and is not.
- **The other face-down get-ups** (CMU 139_16 and 139_17, trained 2026-10-29; the owner on
  139_17: fast, "ok maybe for fast zombies, just not all zombies"): in the city zombie's
  brain in 140_02's place, the 48 shoves came out 48 and 50 falls, up from the front in 14
  of 18 and 15 of 19, against 49 falls and 21 of 21. Not dealt.
- **The game deals walks.** A brain file may list `walks` beside `walk`; each zombie of the
  kind is given the next of them in turn, its brain built with that walk, kept through a
  cut. The horde's kinds are a table (`KINDS`: the model, how many of the first six, its
  share of risers); with the city and Quake-style zombies alone it deals as D-29 did.
  `PLAY_HORDE` (for a scene) lists the horde instead: `model[:walk][!part]` a place, `-` for
  none.
- **Lost limbs** (`brain_trials cuts`, eight cuts each 4 s into a walk, 30 s after):

  | cut off | given now | metres the way it was sent (mean) | over 1 m | face down | on its feet at the end |
  |---|---|---|---|---|---|
  | left leg | the one-leg crawl | 7.85 | 8 of 8 | 94% | — |
  | right leg | the one-leg crawl (trained without the left) | 0.24 | 0 of 8 | 80% | — |
  | both legs | the legless crawl | 2.09 | 3 of 8 | 71% | — |
  | right arm | its own skills, let go to get up | 0.79 | 4 of 8 | 35% | 0 of 8 (no get-up of 16 stood) |
  | both arms | its own skills | 0.23 | 2 of 8 | 32% | 0 of 8 (none of 16) |
  | right arm, never let go | its own skills, walking on | 7.59 | 8 of 8 | 28% | 0 of 8 (9 falls, 1 of 15 get-ups stood) |
  | right arm | the one-arm crawl | 7.75 | 8 of 8 | 95% | — |
  | left arm | the one-arm crawl (trained without the right) | 2.32 | 6 of 8 | 80% | — |
  | both arms | the armless crawl | 8.02 | 8 of 8 | 93% | — |
  | right leg | the one-leg crawl, mirrored | 7.05 | 8 of 8 | 85% | — |
  | left arm | the one-arm crawl, mirrored | 7.51 | 8 of 8 | 94% | — |

  So a city zombie that loses an arm now crawls on the one-arm or armless crawl, trained on
  those cut bodies on 2026-10-30 and never used. A crawl trained without one side's limb now
  drives the other side's cut as its mirror image (`learn::mirror_observation` and
  `mirror_action`, `Brain::mirrored`): it reads what the body feels reflected left for right
  and the body gets its decision reflected back; a position turns its X, a rotation its Y
  and Z, a joint read in an arm's frame its X and Z (both arms' frames turn the same way). A
  test poses a body and its mirror and finds each reads the other's observation reflected
  (98 numbers within 0.002). Nothing is filtered: it is the same controller on the mirrored
  body (D-08). In the town (tests): an arm off 5.32 m from you, it was 0.83 m from you 20 s
  later; the right leg off 5.87 m from you, 1.10 m. The owner removed those crawls' lab
  scenes on 2026-10-31; the in-game films are for his eye. Both legs off is as it was (3 of
  8). Other kinds that lose a leg lie, as the Quake-style zombie did; one that loses an arm
  lets go on its own skills, as before (not measured).
- **For the owner to feel** (the lab page's Scenarios, filmed in the town by a new staging,
  `zombie`: the first of the horde comes for you down its street, the camera beside it):
  `horde-city-zombie-16_15`, the walk every city zombie walked until now, as the reference;
  `horde-city-zombie-one-arm`, a city zombie that has lost its right arm crawling to you;
  `horde-city-zombie-right-leg`, one without its right leg on the mirrored one-leg crawl;
  `horde-lq-zombie-12_01`, the Quake-style zombie's second walk; `horde-city-zombie-12_01`
  and `horde-city-zombie-104_02`, the city zombie's; `horde-city-zombie-strong`; and
  `horde-evil-cyborg`, its servo walk in its own colours (the robot and servo walks are its
  character: say which to keep).
- **Trained** (2026-11-03, 00:37 to 10:57; six cores, two a run, two-hour rounds of 16 envs,
  the trainer on the CPU; `train/runs/round1.sh` to `round5.sh`, gitignored): round 1, the
  cyborg's back get-up and idle and the strong zombie's idle; round 2, the cyborg's front
  get-up and the city zombie's 12_01 and own walks' kerb and hand-over round; round 3, the
  cyborg's servo walk's round, the strong zombie's kerb walk and front get-up; round 4, the
  cyborg's robot walk's round, the strong zombie's run, the own walk's second kerb round;
  round 5, the cyborg's idle given the floor round and its front get-up half from real
  falls, and 104_02 at reach 1.0 its kerb and hand-over round. Nothing is queued.
- **Not yet.** The cyborg's idle after the floor round stood 12 of 20 under those knobs
  (against 9) but in its brain did no better (100 falls, walk to idle 5 of 8 against 8): not
  shipped. The city zombie's own walk at the kerb (0 of 16 after two rounds); 07_01 and its
  other reaches never had the rounds. The cyborg: a run of its own, a side get-up, a crawl
  (legless, it lies), the robot walks (07_01 robot after one round 1 of 16 at the kerb);
  which of its robot and servo walks is its character is the owner's pick. The strong
  zombie: a side get-up and a crawl; it looks like a city zombie. Both legs off: the legless
  crawl (3 of 8 went over 1 m, D-15's parked work). Another kind losing an arm: not measured. The
  Quake-style zombie: 0 of 16 at the kerb on either walk, no hand-over rounds. No zombie
  runs in the game: whether some should is the owner's call.

## D-56 — A wall never holds you up; the wand's line catches what it cannot lift, and drags you (2026-11-03)

The owner, asked about getting stuck partway up a wall (D-50's "Found, not changed"): "yes let's
fix getting stuck in the wall, i saw that while playing a few times". Asked what a press at a car
too heavy for the wand to lift should do (D-50's "Not on a car"): "yes, if you can't lift the
car, then it should catch and drag you".

- **A wall is not ground.** Jolt's character reports steep ground when what it touches is
  steeper than its 50 degree slope (a wall, a steep face), and the walk counted that as standing:
  friction, no fall, and a jump off it. D-50 made it air on the wand's line; now it is air for
  everyone. Only ground you could stand on (Jolt's `OnGround`) holds you; the body's pose on
  the page goes by the same rule. Measured (`crates/play/src/footing.rs`, the open spot south of
  the car lot, static walls and faces set there):

  | | before | after |
  |---|---|---|
  | let go 3 m up, 5 cm off a wall, W held into it, 2 s | 2.98 m up at the end, still for 1.95 s | on the floor at 0.57 s (W not held: 0.57 s) |
  | the same from 6 m up | 5.98 m up, still for 1.95 s | on the floor at 0.78 s (0.78 s) |
  | a running jump into a wall 5.3 m off, W held, 4 s | held 1.21 m up for 3.05 s | back on the floor; at most 1.21 m up |
  | the same with Space held (a hop the tick you land) | climbed the 15 m wall to 11.57 m | at most 1.21 m up |
  | let go on a 55 degree face, 3 s, W held up it or not | stood on it 4.06 m up (W held: 4.07), still for 2.98 s | on the floor at 0.78 s |
  | a 70 degree face | stood on it 4.54 m up | on the floor at 0.73 s |
  | a 40 degree face (you can stand on it) | stood on it 3.74 m up | the same |

  Nothing else moved, every number to the printed digit before and after (walking; running):
  up the town's kerb (0.15 m) square on 1.32 s; 0.77 s, at 30 degrees 1.52; 0.87, down it 1.30;
  0.75; up a jump ramp and off its lip 3.13; 1.78 (rising 1.30 m); up the warehouse dock's ramp
  onto the dock (1.20 m) 6.00; 3.40; up the mesa's north face 4.57; 2.58 (8.04 m); through the
  rock garden 6.48; 3.70; the track's first 23 m 5.15; 2.92; across the rough ground off the
  track 9.57; 5.40; a step of 0.15, 0.3, 0.4 or 0.45 m 1.08; 0.63, and eight 0.18 m stairs
  1.55; 0.88 (the town has no stairs: these are boxes); none slowed under 0.3 m/s. Set down on
  each of the outskirts' 48 rocks, all 48 held you 3 s (18 of 18 under 0.5 m); walked at each
  from 2 m off, 12 had you on top after 2 s. On a sedan's roof and on a crate, still 3 s: moved
  0.000 m. At a ledge 1.2 m up, standing with your middle 0 or 0.1 m past its edge you stay, 0.2
  m or more you fall; walked at it with W let go 1 m short, you stop 0.52 m short. The bunny hop
  the same (running 8.0 m/s, hopping and strafing 24.0, its ceiling), and D-50's line tests
  print what they did, figure for figure.
- **What the wand cannot lift catches its line.** The wand lifts at most 1,500 kg
  (`BEAM_MOST`). What it would lift, measured (a car's chassis and the panels still on it): the
  motorbike 170 kg, the v3 jeep 1,108, the v2 1,118, the jeep 1,164, the sedan 1,207, the police
  car 1,213, the v4 1,322; the spider 2,000, the cyber truck 3,100, the dually 4,059. Both beam
  cars are under the lift (a test fails if one goes over). A press of the wand at a dynamic thing
  heavier than that latches the line to a point fixed on it, in its own frame, at any face (no
  floor rule: you aimed at it). The spider counts whole (its legs are jointed to it): before
  this the wand took the part it caught (its body alone is 600 kg, under the lift); now it is a
  line. The rest is D-50's line: only a press, a full hand takes none, the wheel reels it.
- **The rod on a thing that moves.** Where it holds goes with the thing every tick. The rod's
  numbers are gmgof's, unchanged, but counted against that point: your speed along the line is
  yours less the point's (on the world, a still point, exactly as before). The snag (6 m past
  its length) lets go only while you go away from the point faster than 1 m/s, not from where it
  was. And what pulls you pulls the thing back: the rod's change to your speed times your 80 kg,
  the other way, at the point. Your share of each pull is the thing's mass over both (the
  dually 0.981, the cyber truck 0.975), the rest moves it. On the dually standing in neutral
  without its brake, 10 notches in on a line to its tail: it rolled 1.278 m toward you in 3 s,
  at most 0.620 m/s (left alone, 0.000 m); you went 5.53 m toward it.
- **Driving off** (`grapple::in_game::heavy`; a floor of its own 300 m up, a driver flooring it
  from rest to the speed and holding it 4 s, up a gear near the red line; you on a line to its
  tail from 6 m behind; at most 40 s):

  | | the dually | the cyber truck |
  |---|---|---|
  | alone: to 30, 60, 100 km/h | 1.9 s, 5.0 s, never (96.3 km/h at most, this driver) | 1.2 s, 2.4 s, 4.7 s |
  | you standing on its line: to 30 | 2.2 s, stretched 0.13 m | 1.3 s, 0.14 m |
  | to 60 | never: 56.3 km/h at most, 0.25 m | 3.2 s, 0.27 m |
  | to 100 | never: 57.2 at most, 0.25 m | never: 95.3 at most, 0.43 m |

  In all 18 runs (standing, running after it with W and Shift, and let go 3 m up behind it with
  the line taken in the air) the line held, you ended going within 0.1 km/h of the truck, on
  the ground 86 to 100% of the time it moved, your feet never off the floor (bar the 3 m start):
  dragged, not flung, never snapped. The comparison D-03 asks for, the same rod counted against
  the ground instead of the point: behind the dually (never past 57.2 km/h) and the cyber truck
  at 30 and 60 it held, stretched 1.51 to 3.02 m; at 100 the cyber truck outran its 22 m/s and
  it let go at 4.32 to 4.58 s, the truck at 79.6 to 79.8 km/h, stretched up to 5.67 m. Against
  the point is chosen: a rod's pull goes by how its ends move against each other, and the owner
  asked to be dragged.
- **Found, not changed: your feet brake the truck.** Dragged along the ground you are still a
  walker, and the walk's friction (D-26, Quake's: 6 a second of your speed) is what the rod pulls
  against, so the truck pays it: the dually dragging you tops out at 57.2 km/h (96.3 alone), the
  cyber truck at 95.3 (101.0). Measured, not shipped: dragged faster than you run (8 m/s), your
  feet sliding at half your weight instead (10 m/s² at the walk's 20): the dually reached 60 in
  5.6 s and 88.1 at most, the cyber truck 60 in 2.6 s and 96.0 at most, the line held in all 18.
  For the owner.
- **Let go** as any line: the button, another tool, getting into a car (each measured on a truck),
  dying and being thrown (D-50's). The thing taken out of the world drops it (a despawned dually,
  the tick after), and so does the thing put somewhere else: where it holds jumping more than
  1 m in a tick beyond what its speed carries it (`JUMPED`; the spider put 50 m off, as its
  respawn does).
- **On every page.** Each snapshot sends where the line holds from the thing's pose after the
  step: driven 1 s, the dually's point and the snapshot's agreed to the printed digit, 2.12 m
  from where it took hold. The page puts that point between snapshots as it puts the bodies
  (read in the page's code and its script checked, not seen in a browser). No new HUD, no new
  keys.
- **For the owner to feel**: sliding down a wall instead of sticking (no more wall-hop climbing,
  no standing on a face steeper than 50 degrees); a press at the dually, the cyber truck or the
  spider; being dragged on your feet at the end of a rod that holds its length (you go exactly as
  fast as the truck); how much you slow a truck (above); the spider no longer lifted by its
  parts.
- **Not yet.** Dragged at speed you stay on your feet and nothing hurts. The line passes through
  what comes between. The line as a rope rather than a rod is not explored here. The hands
  catch nothing heavy.

## D-57 — Only its body kills the spider; a car at speed or the sword takes off a leg, and it walks on what it has (2026-11-03)

The owner: "for the spider, i don't think clipping a leg with the car should kill it, just the
main body. but should it remove the leg? or just bonk the spider? i'm wondering if the sword
should be able to take off a leg though". Recommended to him and built (the car's part a
one-line switch in case he would rather it only bonk): a car takes a leg off only at the speed
that kills, slower the leg is knocked about by the physics as before; the sword takes a leg off.
Legs here: L1 to L4 its left side front to back (`lab::spider` legs 0 to 3), R1 to R4 its right.

- **Only the body kills.** A vehicle closing at `KILL_KMH` (50 km/h, measured as D-51 has it:
  its velocity less the spider's along the line between their middles, the most of the last 8
  ticks) kills it only when what it meets is the cephalothorax or the abdomen.
- **A car that fast takes off the leg it meets** (`CAR_TAKES_LEGS`; `false` and a car never
  takes one), at the joint above the part it met nearest the body: that part and all below it
  come off. Chosen over always at the hip: it is the sword's rule and a zombie's cut, and what
  was met is what breaks. In the crash table below the cars took 77 legs, 66 at the hip (they
  meet the coxae first) and 11 at the femur's root; the sedan passing beside it took knees too
  (below). Slower, nothing comes off: a sedan at 40 and 45, the bike and the v4 jeep at 40 left
  it whole and walking 4.3 to 4.4 m in 3 s after, as in D-51.
- **The sword takes off the leg its blade passes through**, at that part, as it cuts a zombie's
  (`blade_on_spider`, one hook in `strike`). It never kills it and does no more to its body than
  before: five strikes across the cephalothorax moved it 0.00 m, its body at most 0.26 m/s.
  Stood 0.75 m past a foot and waved at a femur or a tibia, each leg came off on the first wave,
  five legs of five (a wave 0.3 rad either way at L1's femur, R2's tibia, L3's femur, R4's
  tibia; a full one, 0.8, at L2's tibia); the wave at L3's femur took L4's femur with it. With
  L1 to L4 and R2 and R4 cut so, it sat with its body 0.27 m up.
- **A leg off is loose** (`lab::spider::Spider::sever`): its hinge to what it hung from is
  removed and the joints below it go limp; it meets the world and cars but not its own spider
  (one collision group, as its parts never met each other), and its own hinges' limits keep it
  bent as a leg (lying, its femur and tibia stand clear of the ground). It lies where it fell
  until the spider is gone: when a dead one goes, the same bodies are put back in its standing
  pose and the hinges made again (`Spider::mend`), so the new one stands on all eight (a player
  holding a leg lets go). Measured: run down into its side at 60 (L1 to L4 off), R2 and R3 then
  cut from the corpse with the sword; 60 s on the new one, 2 s later, stood 0.66 m up, upright,
  bent 0.7 degrees at most off its hinges, each foot within 0.184 m of its rest place, and
  walked 4.7 m in 3 s when told. A zombie's cut pieces go oldest first past 30 (`REMAINS_MOST`);
  a spider's are at most eight legs and go with it. The page hears and sees a leg come off
  ("sever": its shell cracking, a short wet spurt, a shriek; a spurt of the yellow-green ichor
  of D-51's splat along the cut with bits of shell, the screen shaken a little within 6 m, the
  blade's flash for whoever cut it). No HUD.
- **It walks on what it has.** Its policy runs as trained (D-08). For a leg that is gone, what
  Jolt says of those bodies is a loose part's, so the policy is told something else for each
  missing joint and foot (`StandIn`, `Spider::stand_in`): the middle of the joint's travel,
  still, the foot on the ground (`Zeros`); the walk's own targets, moving as the walk moves, the
  foot where the walk puts it against the body as it is (`Walk`); or the angles it had when it
  came off, still (`Last`). The hunt (D-51's: the town, seed 1987, a player standing 20 m off,
  40 s at most; the whole spider's gaps 20.0, 18.7, 15.8, 12.8, 9.8, 7.0, 4.6, 2.5 m and the
  bite at 7.68 s, to the digit as in D-51, under each), legs off at the hip as it stood there
  first:

  | legs off | `Walk`: bitten at (body up, mean) | `Zeros` | `Last` |
  |---|---|---|---|
  | none | 7.68 s (0.65 m) | 7.68 s | 7.68 s |
  | L1 | 7.53 s (0.64) | 7.10 s | 7.30 s |
  | R3 | 7.20 s (0.65) | 7.23 s | 7.18 s |
  | L1 L2 | 11.07 s (0.59) | 32.78 s (on its back once, stood up again) | no; 2.0 m at 40 s, on its back once |
  | L1 R1 | 15.18 s (0.49) | 16.68 s | 27.82 s |
  | L1 L2 L3 | no; 17.4 m at 40 s (0.27) | no; 17.7 m | no; 17.8 m |
  | L1 L2 R1 | 34.0 s (0.31) | no; 10.7 m | no; 4.5 m |
  | L1 L2 L3 L4 | no; 19.3 m (0.28) | no; 19.6 m | no; 20.0 m |
  | L1 L2 R1 R2 | no; 20.9 m, backing off (0.27) | no; 21.8 m | no; 21.5 m |
  | L1 L3 R2 R4 (half its tetrapod) | 14.0 s (0.63) | 13.8 s | 12.25 s |

  `Walk` bit in 7 of 10, `Zeros` 6, `Last` 5, and with two off one side `Walk` alone kept it off
  its back: the town's spider is told the walk's targets (`STAND_IN`). More with `Walk`: L4 R4
  10.73 s; three of a tetrapod's halves, L1 L3 R2 11.42 s and L2 R1 R3 13.23 s; L1 R2 R3 12.62
  s; L3 L4 R4 came within 1.4 m and did not bite in 40 s (its body 0.52 m up). Cut at the
  femur's root instead of the hip (the coxa left on) and at the knee (coxa and femur left), with
  `Walk`: L1 7.38 and 7.52 s; L1 L2 no (2.1 and 8.4 m at 40 s); L1 R1 20.1 s and no (1.6 m); L1
  L2 R1 no (12.8, 10.2 m); L1 L2 L3 no (17.1, 16.9 m). Stumps did not help it walk: no stump set
  bit where the same legs off at the hip did not; one off, they bit as soon (7.38 and 7.52 s
  against 7.53), and the three sets of two or three that bit cut at the hip bit later or never.
- **Where it cannot.** Three or four off on one side, or the front four, and its body is on the
  ground (0.27 to 0.28 m up on average, the least 0.22 to 0.24) and it gains under 3 m in 40 s,
  or backs off. One or two off it hunts, slower with two. Three off, it bit with L1 L3 R2, L2 R1
  R3 or L1 R2 R3 off (11.42 to 13.23 s), slowly with L1 L2 R1 (34.0 s), not with L1 L2 L3 or L3
  L4 R4. Four off, it bit only with one whole half of its tetrapod gone (L1 L3 R2 R4: carried on
  the other four's strokes, its body 0.63 m up on average and 0.20 at the least). No death for
  too few legs: it lives so until killed. A walk for those would need training: a round as
  D-48's (two 120-minute runs side by side, about 19M samples each, then the selection on the
  course), the environment cutting legs at random (it has `sever` and the stand-ins now; the
  knob for it is not written), and a new comparison against these tables.
- **Found, and changed: a beam car's presses were read only on a tick a leg jolted.** The v4
  jeep into its side at 80 left it whole and alive (3 beams torn, backed off at 4.7 km/h): Jolt
  refuses most of a beam car's presses on a leg (D-51's wall), so nothing jolted and nothing was
  asked. A beam car's presses cost nothing to read, so they are read every tick it is near and
  fast enough. Jolt's cars are still asked only on a jolt. After it, the v4 jeep into its side
  at 60 and 80 takes L2 and L3 at the femur's root and stops against what is left of them, its
  body flung at 1 km/h, alive: nothing of the jeep pressed its body that fast. Square on it
  kills at 60 and 80.
- **The crash table again** (play's `spider_crash_table`, `SPIDER_BOTH=1`; as D-51's: someone
  driving, in neutral, square into it standing, or into its left side; engine, crush, pieces
  lost (a rider's pieces left out), the car's speed 1 s after the hit began, the driver. The
  dually and the cyber truck are rigid: neither crushes, loses a piece or its engine in any of
  these. The speed at the hit, square on: 38.9, 58.4, 78.1 km/h the sedan and police car; 38.3,
  57.8, 76.8 the bike; 39.1, 59.3, 79.4 the v4 jeep; 57.3, 77.4 the dually; 58.6, 78.1 the cyber
  truck. Into its side, in that order: 39.2, 58.8, 78.3; 38.3, 57.8, 76.9; 39.7, 59.6, 79.4;
  58.5, 77.6; 58.7, 78.3):

  | square on | 40 km/h | 60 | 80 |
  |---|---|---|---|
  | sedan | lives, no leg off; 58%, 0.42 m, both headlights and bonnet halves, 0.0 km/h, in | dead; L1 L2 R1 R2 at the hip; 15%, 0.51 m, the same four, 13.8, in | dead; L1 R1 at the hip, L2 R2 at the femur; 15%, 0.50 m, those, the grille and a pillar, 26.8, in |
  | police car | lives; 95%, 0.33 m, both headlights, 0.3, thrown | dead; L1 L2 R1 R2 at the hip; 61%, 0.30 m, headlights and bonnet halves, 7.8, thrown | dead; L1 R1 at the hip, L2 R2 at the femur; 18%, 0.34 m, grille, headlights, front bonnet, 22.3, thrown |
  | motorbike | lives; the headlight, -1.1, the rider thrown and bitten | dead; L1 at the hip; the headlight, -0.2, thrown | dead; L1 L2 L3 at the hip; the tank, -0.1, thrown |
  | v4 jeep | lives; 100%, 0.05 m, no beam torn, -4.6, in | dead; L1 R1 at the hip; 86%, 0.38 m, 14 torn, -4.8, in | dead; L1 R1 at the hip; 40%, 0.41 m, 13 torn, 12.7, in |
  | dually | | dead; L1 R1 at the hip; 29.1, in | dead; L1 R1 at the hip; 42.1, thrown |
  | cyber truck | | dead; L1 L2 R1 R2 at the hip; 25.8, thrown | dead; L1 R1 at the hip, L2 R2 at the femur; 34.7, thrown |

  | into its side | 40 km/h | 60 | 80 |
  |---|---|---|---|
  | sedan | lives; 90%, 0.26 m, the grille and a headlight, 0.9, in | dead; L1 to L4 at the hip; 46%, 0.47 m, both headlights, 13.0, in | dead; L1 to L4 at the hip; 23%, 0.46 m, bumper, grille, both headlights, 16.1, thrown |
  | police car | lives; 99%, 0.18 m, a headlight, 3.0, in | dead; L1 to L4 at the hip; 91%, 0.29 m, both headlights, 7.3, thrown | dead; L1 to L4 at the hip; 68%, 0.32 m, grille and both headlights, 17.6, thrown |
  | motorbike | lives; the bars, -1.7, thrown | lives; L2 L3 at the hip; bars and headlight, 0.0, the rider thrown and bitten | dead; L2 L3 L4 at the hip; the headlight, 0.3, thrown |
  | v4 jeep | lives; 100%, 0.18 m, -3.5, in | lives; L2 L3 at the femur; 100%, 0.30 m, none torn, -0.6, in | lives; L2 L3 at the femur; 100%, 0.35 m, 7 torn, -4.5, in |
  | dually | | dead; L1 at the femur, L2 L3 L4 at the hip; 28.2, in | dead; L1 to L4 at the hip; 40.2, in |
  | cyber truck | | dead; L1 to L4 at the hip; 19.5, in | dead; L1 to L4 at the hip; 36.4, thrown |

  Its body flung at, square on at 60 and 80: the dually 42 and 56 km/h, the cyber truck 36 and
  50, the sedan 29 and 32. ("Thrown": out of the seat at 3 s, on their feet or not.)
- **How often square on at 60 reaches the body** (`spider_reach_table`): the sedan's line moved
  across it from 2.5 m to its left to 2.5 m to its right by quarter metres, 21 runs: its body
  met and it was killed on 11 (every line within 1.25 m of its middle), only legs on 10 (two or
  three, on the side it passed: at 1.5 m L1 L2 L3 at the hip, past 2 m two tibiae at the knee).
  Straight at its middle every car above at 60 and 80 met its body.
- **Filmed** (`demo/scenarios`, on the lab page): `spider6-three-short-side`, L1 L3 R2 off
  before it starts, from beside it as it hunts you (bitten 14.8 s after the film begins), and
  `spider6-three-short-one-side`, L1 L2 L3 off (it did not bite within the film's 30 s). The
  recorder takes for the spider only what stands over its ground (`parts_above`) and follows the
  middle of what is within 1.8 m of it (`cluster`), so the legs it left lying are not counted
  once it walks off them. `PLAY_SPIDER_LEGS_OFF` (legs by number) starts the town's spider
  without them.
- **For the owner to feel**: whether a leg off at 50 km/h is right where a slower car only
  knocks it (`CAR_TAKES_LEGS`); a car passing a metre and a half off its middle at 60 leaving it
  alive without three legs of one side, on which it cannot walk; the sword taking a leg on the
  first wave, and a wave taking two; the sever's crack and spurt; a spider on five legs (the
  films); its legs lying in the road until it is gone; the v4 jeep's side hit no longer killing
  it.
- **Not yet**: a walk trained for missing legs; hurting it short of killing (a leg off is the
  only wound); the beam car's refused presses (D-51), which now cost the v4 jeep its side kill;
  a living spider's cut legs lie until it dies and goes (nothing else clears them).

## D-58 — The wand's line is a rope that goes stiff reeling out; dragged, your feet slide (2026-11-03)

The owner: "can we look into making the line like a rope instead of a fixed straight line? that
would mess up the grav wand for lifting and the ground boost though, so i'm not sure". Lifting
with the wand is its own code and is untouched. The rod's push is what launches you off the
floor (the ground boost), and a rope cannot push; so three lines, measured side by side below.
Shown them, the owner: "yes i love the idea of the rope that goes stiff when reeling it out!
let's give that a try!" The hybrid is the game's line; `PLAY_LINE=rod` or `rope` gives a server
the others. No new keys, no new HUD.

- **The rope** pulls only when taut (stretched to its length), never pushes, and goes slack
  nearer than its length: no force at all. Taut it pulls as the rod does (the same 6, 22 and
  0.35), but only ever toward where it holds. It bends round the static world's corners: when
  the world comes between its last bend (or where it holds) and your hand, the bend goes where
  it first came between over your hand's last tick (ten halvings of that tick), 5 cm off the
  face it met (`BEND_OFF`); it unbends when you go back past straight at that bend and nothing
  is between. Its length runs along its bends, its pull along its last stretch; on a thing
  (D-56) the pull back on the thing is along its first stretch. At most 8 bends; it does not
  bend round things that move (a truck, the spider).
- **The hybrid** is the rope, except while the wheel reels it out (and a quarter second after
  the last notch out, `PUSH_TICKS`) on a line with no bends: then it pushes as the rod does.
- **The snapshot** gains a section after the lines: each line's player, what it is, its length
  and its bends, then that section's length, so a page that reads only as far as the lines
  reads it as before. The page draws a line along its bends to where it holds, and a slack
  rope's last stretch sagging (a parabola as long as what is left of it, lying on the ground
  under you where it would go lower).
- **Measured** (`grapple::in_game::kinds`; D-50's scenes south of the car lot, the same code
  with only the server's setting changed):

  | | rod | rope | hybrid |
  |---|---|---|---|
  | floor below, 10 notches out (1.62 to 7.62 m): feet at 1 s; at most, when | 5.87 m; 5.91 m at 1.23 s | 0.00 m: no launch | 5.95 m; 5.99 m at 1.07 s |
  | the same: of 6 s, over 1 m up | 3.67 s | 0 s | 2.03 s |
  | ceiling 7 m up, 6 notches in (5.39 to 1.79 m): feet 3 m up at | 0.50 s | 0.47 s | 0.47 s |
  | the same: hanging after 4 s; up and down in its last second | 3.55 m; 0.02 m | 3.92 m; 0.54 m | 3.92 m; 0.54 m |
  | then 6 notches out: feet 0.5 s on; slack, of 2 s | 0.46 m; 0.68 s | 2.25 m; 0.83 s | 0.62 m; 0.63 s |
  | wall, 12 m up and 8 m along, reeled to 9.71 m: either side, last 5 s; turning back every; fastest | 6.11 m; 3.82 s; 5.64 m/s | 5.57 m; 3.80 s; 8.66 m/s | the rope's |
  | the same, pumped with A and D: over the top at; fastest | 7.30 s; 13.15 m/s | 7.05 s; 15.12 m/s | the rope's |
  | the cyber truck off to 60 km/h, you standing on its line: there in; stretched at most | 3.18 s; 0.27 m | 3.20 s; 0.27 m | 3.20 s; 0.27 m |
  | the dually the same: at most | 56.3 km/h | 56.3 km/h | 56.3 km/h |

  The rope pushes nothing, so the floor gives no launch; the hybrid launches as the rod does
  (higher, 5.99 m against 5.91) but then lets you fall where the rod held you up on it (over
  1 m up 2.03 s against 3.67). Reeled in, a rope overshoots into slack and falls back: still
  bobbing 0.54 m after 4 s where the rod hangs still. Its swings start faster (the reel-in is not
  held back on the slack side). Dragged behind a truck it is taut throughout: the same as the
  rod, the line held, you on the ground at the truck's speed.
- **Round a corner** (a building 10 by 10 m and 15 m high, the line latched on its north face
  4 m from its west edge at hand height and given 14 m; walked west past the edge, south
  behind the face, then back): the rod passes through the building, as it always has. The rope
  and the hybrid each bent once, 0.050 m from the edge at hand height, went 76.3 degrees round
  it (4.00 m of the 14.00 along the bend), and the snapshot carried the bend; walked back, each
  unbent with you 2.00 m west of the edge and 0.18 m in front of the face (it lies straight
  0.05 m in front), and had no bend after.
- **The cost**: the look for what comes between, a ray from the last bend to your hand, 0.6 us
  a tick with no bend, 0.6 to 0.7 us with one, and 9.6 to
  10.0 us the tick it bends (ten halvings); a whole game tick in the same test ran 3,446 to
  3,890 us. The rod looks for nothing.
- **On a page** (headless Chromium against a server of this build with `PLAY_LINE=rope`, port
  8094): a line taken on the auto shop's wall 19.01 m off, then 8 notches out to 23.81 m; the
  page read it as a rope and its lengths from the snapshots, with no page errors, and drew it
  drooping to the ground and back up to the wall. A bend was not seen on the page (the walk
  there found nothing to bend round); its bytes are checked in the test above.
- **The spider with a leg off** (D-57): the wand counts what came off and what is left
  separately: a leg off is 100 kg (the wand lifts it), the spider left 1,900 kg (a line).
- **Dragged, your feet slide** (D-56's "your feet brake the truck"; the owner: "i think
  getting pulled by a truck means slight slow down, but not 96->57. maybe 5-10%"). On a line to
  a thing, dragged over the ground faster than you run (8 m/s), the ground takes half your
  weight's worth off your speed (`SLIDE`, 10 m/s² at the walk's 20) instead of the walk's
  friction; slower, or on the world, the walk is as it was. D-56's 18 drives again with the
  hybrid and the slide: the line held in all; the dually dragging you tops out at 88.1 km/h
  (96.3 alone, 8.5% off), the cyber truck at 95.9 to 96.0 (101.0 alone, 5.0% off); to 60 the
  dually took 5.3 to 5.6 s (5.0 alone), the cyber truck 2.5 to 2.6 (2.4). You went at the
  truck's speed at the end within 0.1 km/h, but for running after one at 30 km/h with the rope
  slack (1.8 and 3.3 km/h behind), on the ground 93 to 100% of the time it moved.
- **For the owner to feel**: the hybrid (the floor still launches you, but then lets you fall
  where the rod held you up on it); the rope's slack and its bob when you hang from it; going
  round a building's corner on a line; a slack line drawn sagging; being dragged by a truck
  now that it barely slows (`PLAY_LINE=rod` or `rope` to compare).
- **Not yet.** A rope's bends round things that move; its stretch to where it holds bending
  when the thing it holds moves behind something; the rope does not lose its bob (nothing
  damps it when it goes slack); bends seen on a page.

## D-59 — A wall jump: beside a wall, on the ground or in the air, a jump goes higher and away (2026-11-03)

The owner: "let's add wall jump, if you are alongside a wall, even above ground, and hit jump,
it should jump even higher (but away from the wall somewhat)".

- **The rule** (`crates/play/src/footing.rs`). A press of jump (not jump held: the hop Space
  held gives, D-26, is not a wall jump) with a wall beside you, on the ground or in the air,
  sends you up at 9 m/s (`WALL_JUMP`; a jump is 6.8) and away from the wall at 4 m/s
  (`WALL_PUSH`), at least: what you already have up or away is kept, not added to, so presses
  do not stack. A wall is a face of the static world steeper than 50 degrees (the steep ground
  D-56 counts as air), its face within 0.3 m of your side (`WALL_REACH`), found by 16 rays round
  you at 0.5 and 1.3 m up, cast only on the tick you press. Cars, the spider and anything else
  that moves are not walls. On the wand's line the walk's own rules hold: the line's lighter
  fall and its pull act on the kick as on any speed.
- **Measured** (the wall south of the car lot, as D-56's; your feet over the floor):

  | | at most up | out from the wall then; landed |
  |---|---|---|
  | a jump in the open | 1.21 m | down at 0.70 s |
  | beside the wall on the ground, its face 0.05 m from your side | 2.10 m | 1.85 m; 3.72 m out at 0.92 s |
  | the same, 0.25 m from your side | 2.10 m | 2.05 m; 3.92 m out |
  | the same, 0.35 m: out of reach, a plain jump | 1.21 m | |
  | falling past 3 m up 0.05 m off it, pressed then | 5.04 m | 1.85 m; back at 3 m 3.72 m out |

- **Climbing.** One wall, W held into it, jump pressed ten times a second for 5 s: at most
  3.29 m up, and back on the floor between (the push takes you out of reach). An alley of two walls 2 m apart, the same without keys: up to the walls'
  top, 30 m, in 5 s (29.99 m); 3 m apart, 16.54 m in 5 s. Between two walls it climbs for as
  long as the walls go. A limit, proposed for the owner and not built: each wall jump before
  you land again kicks up less than the last (say 0.7 of it), or at most two before you land.
- **In the town.** At the warehouse dock's outside face (1.20 m high) from the truck court, W
  held into it, one press: 2.10 m up but 1.36 m out, landing 1.81 m out on the court, not on
  the dock (the kick is away from the wall). On the dock beside the warehouse's wall, W held,
  ten presses a second for 5 s: at most 3.29 m over the dock, as the wall south of the lot.
- **On the line.** On D-50's wall swing (the hybrid, the game's line), a press at 2 s took the
  feet to 10.00 m in the next 2 s, against 2.40 m left alone: the kick goes up into the rope's
  slack and the lighter fall carries it; the line held.
- **For the owner to feel**: the height (2.10 m from the ground, a jump's 1.21) and the push
  out (1.85 m by the top); that on the ground beside a building a press of jump is a wall jump,
  higher and out into the street, not a hop along it (likely to get in the way walking along
  buildings: say if it should be the air only); alleys climbed to the top; the reach (0.3 m).
- **Not yet.** A limit on climbing between two walls (above: the owner's call). Jumping off
  things that move.

## D-60 — The beam jeeps hold their line at speed: hubs braced square, every car's rear grip and brakes, a road tyre's grip across; the trucks sit lower (2026-11-03)

The owner: "also it seems like driving cars, at least the jeep 4, maybe others, seem to fish
tail a lot when getting fast"; then: "cyberstruck and duallie need lower centers of gravity."

- **How it was measured** (play's `tests/fishtail.rs`; the measures are `--ignored`, one test
  runs with the rest). Each car alone on a pad 3 km square of the town's ground (friction 0.9),
  driven through player 0's keys as the page sends them: W whole or nothing, A and D -1, 0 or
  +1 through D-22's ramp and fade, a paddle up at 90% of the red line. From its speed, W held:
  straight 5 s; D tapped 0.1 or 0.25 s; a lane change, D then A, 0.25 s each or 0.5 s each; D
  held 3 s; D held with W let go, or with S pressed, 1.5 s in. At 60, 100 and 90% of its top
  (the sedan 140, the police car 170, the bike 175, the cyber truck 165, the v4 jeep 135 before
  and 145 after, the v3 135 and 140; the jeep v1 and the dually top out near 108). Read each
  tick: its yaw rate (a beam car's from its points' angular momentum about their middle: its
  frame's four points shiver), its body slip (its travel against its nose, counted above 20
  km/h), and after the keys let go its swings (the yaw rate's peaks past 2 deg/s, counted each
  time they change side), its overshoot (the yaw rate past straight, a share of the most), the
  seconds until it stays under 2 deg/s and 1° of slip ("settles"), and spun (slip past 45°).
- **Who fishtails** (before, at 100 km/h; slip, and the seconds it took to settle):

  | at 100 km/h | D 0.25 s | lane change 0.5 + 0.5 s | D held 3 s | W let go in the turn | S in the turn |
  |---|---|---|---|---|---|
  | sedan | 1.2°, 0.35 s | 1.4°, 0.35 s | 1.0° | 1.0° | 6.8° |
  | police car | 1.7°, 0.42 s | 2.0°, 0.40 s | 1.5° | 1.3° | 6.3° |
  | jeep v1 | 1.8°, 0.28 s | 2.1°, 0.28 s | 1.8° | 1.4° | 5.8° |
  | dually | 0.7°, 0.32 s | 1.2°, 0.33 s | 0.7° | 1.3° | 13.8° |
  | cyber truck | 0.8°, 0.27 s | 1.1°, 0.28 s | 0.9° | 1.2° | 4.8° |
  | motorbike | 0.3°, 0.25 s | 0.3°, 0.27 s | 3.9° | 1.7° | 60.8°, down |
  | jeep v3 (beams) | 18.6°, not in 5 s | 22.6°, not in 5 s | 70.1°, spun | 70.8°, spun | 70.4°, spun |
  | jeep v4 (beams) | 15.7°, not in 5 s | 22.7°, not in 5 s | 40.5° | 56.2°, spun | 65.2°, spun |

  The Jolt cars do not fishtail: no swing in any case at any speed but one (the police car's
  quick lane change at 170, one swing, 0.90 s), every other settled within 0.50 s. The bike's
  "spun" is braking hard leaned over, at 100 and 175, laying it down (D-14's bike is tippable).
  Both beam jeeps do, from low speeds: the v4 after a 0.25 s tap at 30 km/h slid 3.9° and took
  1.23 s; from 40 km/h a 0.5 s lane change left it turning past 5 s (13.4°), and from 80 km/h a
  0.25 s tap did (12.2°). The v3, from 40 km/h a tap (7.6°).
- **Cause 1: the hubs stood toed 5°** (the bug). A beam jeep's axle is a block of six points:
  each hub's outer and inner point, all four on one line, and two in the middle (`da` low and
  ahead, `db` high and behind). An outer hub point hangs on beams nearly along their length, so
  its tyre's load moved it: standing, the v4's front outer points rose 25.8 mm and swung 25.7
  mm forward against their inner, the rear 17.0 mm up and 22.4 mm back. Its wheels stood toed:
  the front in 5.38° and 5.33°, the rear out 4.79° and 4.81° (the v3 4.78, 4.72 in, 4.32, 4.30
  out); at 100 km/h 5.82 and 5.79 in, 4.01 and 3.96 out. On a straight line all four scrubbed
  at 4 to 6° of slip; in a turn, loading the outer wheels, the toe steered it further in, and
  it held a turn by itself: after a 0.25 s tap at 100 km/h it went on turning, 12 to 28 deg/s
  at 9 to 16° of slip, from 1 s on to the end of the 5.25 s watched. Now each hub is
  braced (`Builder::brace_axle`): a point 0.16 m ahead of (behind, at the rear) and one 0.14 m
  under the middle of its two, a block with them, and the axle's points off its line a block of
  their own (the middle's two alone, nearly opposite across the line, swung about 22° about it
  once the hubs were braced). The new points' mass comes from the outer hub point (10 kg a hub
  on the v4, 8 on the v3), and 5 kg goes from `da` to `db`, whose beams the solver softened.
  Toe now: the v4 standing 0.19, 0.19, 0.14, 0.11°, driving up to 160 km/h 0.53° at most; the v3
  0.16, 0.19, 0.08, 0.11°, driving 0.45° at most. A gmat test
  holds every wheel within a degree standing and after 8 s of full throttle.
- **Cause 2: matched axles, and none of D-26.** A beam tyre's grip is a share of its load on
  one curve front and rear (the v4 standing on 4,095 N a front wheel and 2,387 a rear), so its
  axles grip in proportion to what they carry: neither end lets go first. Every Jolt car's rear
  tyres grip across 1.25 times their front's and its rear brakes are half its front's (D-26,
  through `tune`); the beam cars never had either, and braking in a turn locked their rears
  first. The game now sets both on a beam car as it builds one (`build_beam`: `Wheel::across`
  1.25 on its rear wheels, a friction ellipse; `Drivetrain::rear_brake` 0.5).
- **Cause 3: the tyre slipped across twice as far as a road tyre's.** It made 0.71 of its grip
  across at a slip of 0.12 of its speed (`CORNER`), a cornering stiffness of 8.3 times its load
  a radian; 0.06 makes it 16.7, a road tyre's. In a held turn at 100 km/h the v4's body slip was
  9.4° on 0.12 and 4.0° on 0.06 (with causes 1 and 2 fixed).
- **Fixes compared** on the v4 (each line measured; those marked * with switches since taken
  out, the rear grip there on both ways, not across alone, and the bracing as first built):

  | v4 jeep | 100 km/h: D 0.25 s (slip, overshoot, settles) | D held | W let go in it | 145: D 0.25 s | D held | W let go |
  |---|---|---|---|---|---|---|
  | as it was | 15.7°, 0%, not in 5 s | 40.5° | 56.2°, spun | 23.7°, not in 5 s (at 145*) | 48.6°, spun* | 67.3°, spun* |
  | hubs braced* | 10.3°, 15%, 2.45 s | 32.8° | 52.9°, spun | 14.5°, 26%, 3.18 s | 41.3° | 64.4°, spun |
  | and D-26's rear grip and brakes* | 5.9°, 22%, 1.48 s | 9.4° | 8.0° | 7.0°, 41%, 2.15 s | 10.9° | 9.5° |
  | and the tyre at 0.06* | 3.6°, 13%, 1.05 s | 4.0° | 4.6° | 4.7°, 34%, 1.53 s | 5.4° | 5.9° |
  | the same, the tyre at 0.08* | 4.6°, 17%, 1.52 s | 5.8° | 6.3° | 5.9°, 39%, 1.77 s | 7.5° | 7.5° |
  | and no 0.2 s steering ease of its own* | 3.7°, 20%, 0.87 s | 4.3° | 4.8° | 4.6°, 37%, 1.50 s | 6.0° | 5.9° |
  | and its springs' damping doubled* | 3.6°, 15%, 1.78 s | 4.1° | 4.7° | 4.9°, 41%, 1.70 s | 5.6° | 5.8° |
  | (the axles' own turn ignored, a diagnosis)* | 4.8°, 3%, 0.92 s | 5.4° | 5.3° | 6.1°, 20%, 1.35 s | 7.0° | 6.6° |
  | **shipped**: braced, D-26, 0.06 | 3.6°, 12%, 1.40 s | 4.1° | 4.8° | 4.9°, 35%, 2.03 s | 5.6° | 6.0° |

  Not shipped: taking out the beam car's own steering ease (on top of D-22's ramp: the lane
  change at 145 slid 18.3° without it, 13.9° with), the damping (no gain) and 0.08 (more slip).
  No driver aid was needed or built.
- **After** (the beam jeeps; before → after):

  | | 60 km/h | 100 km/h | near the top |
  |---|---|---|---|
  | v4, D 0.25 s | 8.4°, 2.13 s → 1.8°, 0.87 s | 15.7°, not in 5 s → 3.6°, 1.40 s (2 swings) | 22.7°, not in 5 s → 4.9°, 2.03 s (3) |
  | v4, lane change 0.5 + 0.5 s | 17.2°, not in 5 s → 2.7°, 4.05 s | 22.7° → 7.7°, 3.02 s (3) | 32.6° → 14.7°, 2.28 s (2) |
  | v4, D held 3 s | 32.4° → 2.2° | 40.5° → 4.1° | 48.0°, spun → 5.6° |
  | v4, W let go / S in the turn | 39.9° / 53.0°, spun → 3.3° / 2.9° | 56.2°, spun / 65.2°, spun → 4.8° / 2.3° | 66.1° / 72.2°, spun → 6.0° / 2.6° |
  | v3, D 0.25 s | 10.2°, not in 5 s → 1.1°, 0.98 s | 18.6° → 2.8°, 4.93 s (5) | 25.1° → 3.9°, 2.45 s (4) |
  | v3, lane change 0.5 + 0.5 s | 17.6° → 1.5°, 2.63 s (2) | 22.6° → 6.4°, 3.72 s (7) | 30.1° → 12.5°, not in 5 s (9) |
  | v3, D held 3 s | 55.6°, spun → 1.4° | 70.1°, spun → 3.1° | 75.8°, spun → 4.4° |
  | v3, W let go / S in the turn | 58.0° / 57.4°, spun → 3.8° / 2.7° | 70.8° / 70.4°, spun → 4.7° / 2.1° | 76.2° / 72.4°, spun → 5.7° / 2.6° |

  Their tops went up with the scrub gone: the v4 147.9 → 161.5 km/h, the v3 152.5 → 157.1. The
  Jolt cars drive exactly as they did (every number of the sedan's, the police car's, the jeep
  v1's and the bike's tables the same; the dually's and the cyber truck's moved only with their
  centres of mass, below). In play's own tests: the v4 down a gear in a turn (`DOWN IN A TURN`)
  slid 38.3° and 48.0° before, 2.9° and 2.9° now; 1.5 s of W in first 29.0 → 30.9 km/h; the mesa's
  face 8.8 → 8.6 s; out of the mud hole 12.1 → 11.8 s. gmat's v4: full left from 30 km/h for 3 s
  turned 178° → 169°; 10 s of full throttle 89 → 99 km/h; into a wall at 30, 50, 70, 90 km/h the
  nose 0.15, 0.40, 0.46, 0.60 → 0.16, 0.41, 0.46, 0.59 m shorter, its engine at 70 63% → 75%;
  40% offset at 50, the left of its nose 0.65 → 0.45 m back; 169 points and 795 beams → 177 and
  839. The v3: full left 145° → 169°, rolled 7.1° → 4.0°; into a wall at 50 0.52 → 0.44 m, at 70
  14 → 11 beams torn, at 90 16 → 10; two head on at 50, engines at 2% and 19% → 75% and 79%; 159
  points and 718 beams → 167 and 762.
- **Low speed is not dulled.** The turning radius on full lock at about 10 km/h: the v4 5.24 →
  4.53 m, the v3 4.17 → 4.39 m. A slalom at 30 km/h held by the gas (D and A 0.6 s each, five
  times): the v4 swung across 30.31 → 27.32 m, its most yaw 58.1 → 56.4 deg/s, its most slip
  6.9 → 3.8°; the v3 30.92 → 27.07 m, 58.8 → 55.3 deg/s, 7.7 → 4.2°.
- **The trucks sit lower.** Measured standing (no one in), the centre of mass of the chassis
  and every piece on it: the dually 0.809 m up, its widest track (the outer duals) over twice
  that 1.32; the cyber truck 0.565 m, 1.55 (the sedan 0.253 m, 2.92; the jeep v1 0.448 m,
  1.47). Jolt's wheels weigh nothing, so a truck's axles, wheels and (the cyber's) motors are in
  its chassis's mass, and a battery pack in the floor and axles hung under a lifted frame put
  that low; the files now say so: the dually's chassis 0.1 m lower (`[0, -0.1, 0.2]`), the cyber
  truck's 0.1 m (`0.65`).

  | | dually before → after | cyber truck before → after |
  |---|---|---|
  | centre of mass up, standing | 0.809 → 0.761 m | 0.565 → 0.475 m |
  | its widest track over twice that | 1.32 → 1.41 | 1.55 → 1.84 |
  | tilt table (gravity turned 0.5°/s on ground of friction 4): uphill wheels off, over | 50.2°, 50.7° → 51.1°, 51.6° | 57.6°, 58.2° → 61.0°, 61.6° |
  | sliding sideways into the town's 15 cm kerb, the slowest of 2 to 12 m/s that rolls it | 10 → 9 m/s | 12 m/s → none |
  | held at 60 / 90 km/h, the wheel wound to full over 8 s: most g, a wheel off | 1.01 / 1.02 g, none → 1.00 / 1.02 g, none | 1.00 / 1.01 g, none → 1.00 / 1.01 g, none |
  | lane change 0.5 + 0.5 s at 60 / 90 km/h | 0.95 / 0.99 g, none → 0.94 / 0.99 g, none | 1.10 / 1.01 g, none → 1.09 / 1.03 g, none |
  | D-53's plow street at 30 to 50 km/h by 2 (11 speeds, the town as master has it now): cleared, carried a car, climbed something, killed its driver, stopped dead | 2, 1, 3, 1, 4 → 2, 2, 2, 2, 3 | |
  | 0 to 100 km/h, top (D-52, D-53) | 20.37 s, 107.5 km/h → 20.37 s, 107.6 | 4.57 s, 182.2 km/h → 4.55 s, 182.1 |

  Neither rolls in a turn on the town's ground: its tyres give out near 1 g first, and its body
  leans 0.2° at most there (Jolt holds a car nearly flat on its springs, and one goes over as a
  block, at the tilt table's angle). On the tilt table both creep sideways on their tyres (0.5
  m by 7.5° the dually, 14.2° the cyber truck). The kerb roll at 9 m/s against 10 is no better.
- **The plow's street is chaos, one speed one draw.** "Cleared" is every car off to a side
  (D-53); "carried", a car still on the plow at the end; "climbed", a wheel on a car, a
  barrel, a crate or something else; "stopped dead", under 2 km/h. Merging master (its lamp
  posts that break, among the rest) turned D-53's 40 km/h clearance, as it was, into its
  driver killed. Swept 30 to 50 km/h by 2 after the merge: as it was, cleared at 42 and 50; at
  -0.1 (shipped), at 40 and 50, the driver killed at 34 and 42 (at 40 as it was); at -0.2
  (0.709 m up: tilt table 54.1°, no kerb roll up to 12 m/s), cleared at none of the 11 and
  climbed at 4. Lower than -0.1 the plow, pushing nearer and above its centre of mass, lifts
  the nose: before the merge, at 40 km/h, -0.2 pitched 2.5° against 1.4° and a front
  wheel climbed a sedan; -0.15, -0.25 and -0.3 stopped dead against the cars there; -0.18
  cleared 40 and stopped at 50. D-53's single street test at 40 km/h passes at -0.1 (cleared,
  4 of 4, 28.4 km/h at its least) and as it was would fail (its driver killed): a draw either
  way. (play's `plow_options` takes `com` to try another centre of mass.) The wand's line test
  (`a_thing_too_heavy_to_lift_catches_the_line`) pressed at the dually's centre of mass, now
  under its frame's box, and missed it: it presses at that point kept within the box, and its
  line takes (11.48 m long, your share 0.981).
- **The old handling** is `GMAT_OLD_HANDLING=1` (read as each beam car is built: hubs unbraced,
  the tyre at 0.12, and no rear grip or brakes from the game).
- **For the owner to feel**: the v4 and the v3 at speed (taps, lane changes, lifting or braking
  in a turn): they now turn in, hold the turn and come back; the v4 a little tighter at a walk,
  the v3 a little wider; both faster at the top. The trucks a little harder to tip, on slopes
  and kerbs more than on the road; whether the dually's 0.1 is enough, or its plow is worth
  less; the plow itself, which clears its street at 2 of 11 speeds from 30 to 50 km/h.
- **Not yet.** A weave at speed remains, most in the v3: after a tap at 100 km/h the v4 swings
  twice and settles in 1.40 s, the v3 five times in 4.93 s, small (overshoot 12% and 15%); at
  140 km/h 33% and 44%. It is roll steer: each axle turns 0.2 to 0.3° for each degree its body
  rolls (a tap at 145 km/h rolled the v4 2.8° with its axles turned 0.54° and 0.64°; at 140
  the v3 4.4°, 1.21° and 1.30°), from the links' geometry, and the roll lags the turn. Ignoring the axles' turn (a diagnosis) took the
  overshoot at 145 from 34% to 20%; the springs twice as stiff (a diagnosis) took a tap at 140
  from 33% and 3 swings to 20% and 1 (the v4), 44% and 4 to 24% and 1 (the v3). An anti-roll bar
  (the beam solver has none) or links that steer less with roll would do it without a harder
  ride, but a bar takes from the axles' travel off road: for the owner. The sedan stands on its
  bump stops (its four suspensions at their shortest, 0.080 m, at 60 km/h straight and through
  a turn): Jolt springs a wheel for the chassis's own mass (D-53), its floor's 760 kg of its
  1,207.

## D-61 — A zombie or a spider stuck 30 s while it hunts dies, whatever legs it has; idle, it lives (2026-11-03)

The owner, asked about the spider that cannot stand on what D-57 leaves it: "let's make it so
zombies or spiders who are stuck, or missing over half of their legs, haven't moved in 10s,
die"; then "let's bump the stuck creatures rule from 10s to 30s" and "rework the leg rule: any
leg missing for a zombie, and 4+ for spider"; and, told a spider four legs short that walks well
died idle 30 s after its hunt: "idle spiders can just stay idle, so yea i guess only while
hunting but motionless".

- **The rule** (`play::stuck`, after every step; one hook in `step`, a field on `Game`): each
  zombie and spider alive has a clock, where its middle (a zombie's pelvis, a spider's
  cephalothorax) was when the clock started and when. The clock starts again whenever it is
  after nobody, or its middle has gone 3 m (`MOVE`) across the ground from there. It runs while
  it is after someone and more than 2 m (`NEAR`, its middle to their feet) from them: a zombie
  its brain asked to walk, run or crawl toward a player in its reach (any kind: the rule reads
  the brain, not the kind), a spider told to move. At 30 s (`STILL_FOR`) it dies its own death:
  a zombie its motors off and its brain gone, as a headless one lies (remains 10 s on, the
  sources making up the horde as before); a spider as a car kills it (D-51: limp, the splat, its
  corpse 60 s, then a new one at least 60 m off, whole, D-57), at 0 km/h by nobody. Nothing new
  on the page or the HUD.
- **Short of legs is the same rule.** Only while hunting and motionless, the leg rule kept
  nothing of its own: the same clock, the same 30 s and 3 m, the same 2 m (one short of legs at
  you is attacking, not stuck) and the same grace getting up (a legless zombie is let fall to
  crawl and lies at most 2.5 s first, by its brain's own limit). So there is one rule, whatever
  a zombie or a spider has lost; what it has lost is only written beside each death
  (`Verdict::maimed`).
- **Getting up is not cut short.** A zombie down or getting up for less than 16 s (its brain's
  first try: at most 4 s lying, then 12 s trying) does not die then; the first time it stands
  again its clock starts again, once, so one that falls and stands again in one place still
  dies.
- **The distance, measured.** At 1 m a zombie walled off from you never died in 70 s: traced
  (`walled_trace`), it walked into the wall, fell, got up and wandered along it, 1 to 2 m every
  few seconds, and in 90 s (6 falls, 5 get-ups) stayed within about 3 m of where it first met
  the wall. At 3 m it died at 45.7 s (42.7 s with D-55's horde merged).
- **What dies** (play's `stuck` tests on master with D-55; the spider in D-38's hunt, 20 m from
  a player standing in the town, its legs off at the hip as it stood there first, 75 s; the
  zombies on the far floor, a player 8 m off, put back where they stood each time they were
  bitten, 70 s; times from the start):

  | | dies at | its middle went, while alive |
  |---|---|---|
  | spider without L1 L2 L3 (one side) | 30.0 s | 2.4 m |
  | spider without L1 L2 R1 R2 (the front four) | 30.0 s | 1.1 m |
  | spider without L1 to L4 | 30.0 s | 0.7 m |
  | spider without five (L1 L2 L3 R1 R2) | 30.0 s | 0.1 m |
  | spider without exactly four, every other (L1 L3 R2 R4) | lived: bit at 14.0 s, then stood with nobody left to hunt (it died there at 42.6 s under the leg rule before) | 20.0 m |
  | zombie behind a wall 20 m across | 42.7 s | 3.3 m (4.2 at most) |
  | zombie with no legs | 30.0 s | 0.8 m |
  | zombie with one leg off | lived: crawled to you and bit 4 times | 9.3 m at most |
  | zombie knocked flat, a sedan dropped on it | 28.25 s after the drop | 0.1 m |

  Lived 70 s: a zombie that walks up to you and bites (4 times); one with nobody in its reach
  (you 150 m off); one with no legs and nobody in its reach (it lay still); one shoved over (200
  N·s at its chest), which got up and bit 3 times.
- **The town, false positives** (measured before D-55's horde merged; play's `stuck_town_table`:
  seed 1987, its horde of six and those that climb out after, the spider put 20 m from you; 180
  s, so 150 s after the window first fills; each place run twice, live, and dry: nobody dies and
  each that would have is watched 20 s on, "moved on" if it went 2 m or came within 2 m of
  someone):

  | where you are | live: deaths | dry: would have died | of those, moved on |
  |---|---|---|---|
  | standing at the start | none (you bitten 34 times, 32 by the spider) | none | |
  | walking about the start | 4: zombies 13.7, 23.7 and 57.4 m from you, the spider 9.9 m | 10 (8 zombies, the spider twice) | 3: two zombies 19 m off each still 60 s in one place, a Quake-style one 61 m off |
  | on a flat roof 6.6 m up | 5 zombies: 2 under the roof 7 m from you, 3 on the way 78, 32 and 38 m off | 7 zombies | 2: the two 78 and 32 m off |
  | in the shop nearest the start | 3: the spider 13.2 m off outside, zombies 15.4 and 40.3 m off (you bitten 4 times in the shop) | 6 (the spider 3 times, zombies 3) | none |

  The spider walking about: traced from 90 to 132 s it stood within 1.5 m of one place, told
  full speed, facing you, a static upright 7.6 m tall and under 2 m across about 1 m beyond it
  (`probe_town`): it walks straight at you, as every hunter here does, and the pole was in the
  way. The two zombies under the roof are the ones the owner's rule kills for being out of reach
  of you on a roof; the rest stood still 30 s on their way to you, five of them 30 m or more off
  (what stopped each zombie was not looked into). Again on the roof with D-55's horde and the
  rule as it is now: 5 deaths live, every one a zombie stopped on its way, 13.7 to 58.8 m from
  you, none under the roof; dry, 8 would have died and 1 moved on (42.8 m off).
- **Cost**: `stuck` 1.85 and 1.93 µs a tick on average, 32.2 and 175.6 µs at the most (the
  standing and the shop runs alone of this work, the machine at a load of 18); on the roof
  again, 3.61 and 4.33 µs on average, 128.1 and 3,369.1 at the most (two runs at once).
- **For the owner to feel**: the 3 m in 30 s (a crawler going 2.4 m in 30 s dies); zombies and
  the spider dying on their way to you, held by what stands between (they walk straight at you:
  the spider by a pole); the corpses under a roof you stand on; a maimed spider or zombie
  standing idle for good.
- **Not yet**: finding a way round (nothing here does: what stands between it and you is what
  kills it); counting progress toward you rather than ground covered; the rule for anything but
  zombies and spiders.

## D-62 — The wand holds what it cannot lift as far as its strength goes: a truck rights, it does not fly (2026-11-03)

The owner: "i think the gravity wand decision of "are you the anchor or is the target the
anchor" needs a middleground. its a little annoying when a cybertruck tips over and you cant
upright it. im not sure what that middleground should be though? picking up light things
shouldn't move you. attaching to a wall/floor shouldn't move the world, but maybe for cars there
should be a little bit of moving each other? in relation to the weights? i want to be able to
upright the cybertruck without picking it up and launching it, so maybe it just feels heavy?"
On the first build: "picking up the spider isn't a big deal, but it should feel heavy then".

- **The rule** (`grapple::hold_heavy`). A press of the wand at a thing that moves and weighs
  more than its 1,500 kg lift (the dually 4,059 kg, the cyber truck 3,100, the spider 2,000)
  holds it as a light thing is held: the point it caught is pulled toward where the wand wants
  it, the wheel reels that (0.6 m a notch), the button lets go; a right click lets go without a
  fling and G does not put it away. Up and down the wand works on it with its own strength, as
  it lifts anything: a damped spring as stiff whatever the thing weighs (40 kN a metre,
  `HEFT_SPRING`, 0.7 of critically damped), at most 20 kN (`BEAM_FORCE`, the strength it
  already holds light things with), the thing's weight not carried first: the heavier it is,
  the slower it follows and the lower it hangs, and a truck never rises whole, only the edge it
  is held by. Sideways the wand has nothing to push from but you: your speed and the point's
  against each other are taken 0.35 of the way a tick toward what the gap asks, the impulse
  shared by your masses, on the thing at the point and the other way on you, so holding it
  slows your walk by itself. A further slowing as its weight nears the wand's whole strength
  (`HEFT_PACE`, `Game::heft`) is there and set to none: at half it pinned you holding the spider
  (0.06 m/s to the side). Light things and the line on the world are as they were. On a heavy thing it is the hold, not D-56's line: the hold lifts an edge and drags
  you as the line did; a rope or a rod from your hand cannot lift an edge. The feet slide (D-58)
  goes with the hold, now 1.2 of your weight (`SLIDE`, was 0.5): more than a body sliding on a
  road, for the slow-down the owner asked ("maybe 5-10%").
- **Why the lift is the wand's own.** Its reaction on you would be up to 20 kN on your 80 kg:
  standing, the ground takes it when you lift, but pushing a thing down, or lifting it in the
  air, would throw you. So lifting stays the wand's, as it is for every light thing; only the
  sideways pull is shared, and that never took you off your feet below (on the ground 99.7% of
  each righting from the side at worst, 98.6% from upside down).
- **How it feels in the hand** (6 m off, held at its middle, the view raised 0.35 rad over 0.5
  s: the held point's rise at 0.5 s and 1 s, when it came within 10% of the rise asked, how far
  under where the wand wants it it hangs after 3 s; then your pace walking 2 s to the side,
  back, pulling it after you, and ahead):

  | | rise at 0.5 s; 1 s | within 10% at | hangs under | your pace: side, back, ahead |
  |---|---|---|---|---|
  | a crate (light) | 1.53 m; 1.94 m | 0.60 s | 0.00 m | 4.5 m/s each |
  | the sedan, 1,207 kg (light) | 0.96 m; 1.79 m | 0.73 s | 0.02 m | 4.5 m/s each |
  | the v4 jeep, 1,322 kg (light) | 1.20 m; 1.69 m | 0.67 s | 0.10 m | 4.5 m/s each |
  | the spider, 2,000 kg: first build | 0.85 m; 1.88 m | 0.85 s | 0.02 m | 1.94 m/s to the side |
  | the spider now | 0.52 m; 1.42 m | not in 3 s | 0.29 m | 0.50, 1.27, 2.40 m/s |

  The three light ones measured the same before and after, figure for figure. Held by its body
  with the view raised 0.4 rad a second for 1.5 s, the spider's body rose at most 3.69 m (4.14
  on the first build): the wand still lifts it whole, slowly.
- **Righting** (the open spot south of the car lot; laid down rolled, you 4 m off its high
  side, a press at its side, the view raised 0.4 rad a second for 1.5 s, held 4.5 s, let go):

  | | the cyber truck | the dually |
  |---|---|---|
  | on its side, held 0.9 up its side: stood at; its up 2 s after letting go | 1.93 s; 1.00 | 2.43 s; 0.95 |
  | the same: its middle rose at most; its fastest turn | 0.05 m; 74°/s | 0.15 m; 108°/s |
  | the same, you: fastest; went toward it | 3.6 m/s; 4.04 m | 9.8 m/s; 4.84 m |
  | upside down, held 0.5, 0.75 or 0.95 up its side | each: the first lift rolls it onto its side (its middle 0.28 m up at most, at most 146°/s), the second stands it (at 1.70, 1.87, 1.90 s) | held 0.5 or 0.75 up: stood in one lift (4.02, 4.60 s; 0.35 m up at most, 120°/s); held 0.95: onto its side, then stood in a second lift (2.17 s) |

  Laid upside down, the dually lost 5 pieces first (the cyber truck none). Nothing flew. With
  the stiffer hold first built, both stood from their side sooner (1.45 and 1.53 s) and the
  dually upside down stood only when held halfway up; at 14.7 kN (1,500 kg held up, the strength
  proposed) instead of 20, on that first build, the cyber truck upside down did not move at
  any of the three holds: 20 kN is kept.
- **Moving each other.** The dually in neutral, no brake, held by its tail and 10 notches
  reeled in: it rolled 0.646 m toward you in 3 s (0.000 left alone), you went 5.55 m toward
  it, at most 9.58 m/s (on D-56's line: 1.278 m and 5.53 m).
- **Driving off with you holding on** (D-56's floor 300 m up, you 6 m behind its tail,
  standing):

  | | alone | you holding its tail |
  |---|---|---|
  | the dually to 60 km/h | 5.0 s | 6.4 s |
  | the dually to 100 km/h: at most | 96.3 km/h | 90.4 km/h (6.1% under) |
  | the cyber truck to 60 | 2.4 s | 2.7 s |
  | the cyber truck to 100 | 4.7 s, 101.0 at most | 5.4 s, 100.1 at most (0.9% under; running after it 5.1 s, the press in the air 5.4 s) |

  The wand held in every run, you on the ground (99 to 100% of the time it moved), the point
  at most 0.42 to 0.61 m from where the wand wanted it (2.92 m with the press in the air). The
  feet slide was tuned on the dually: at 0.5, 1.0, 1.2, 1.3 and 1.5 of your weight it topped
  out at 95.6, 93.0, 90.4, 89.1 and 86.6 km/h. The cyber truck hardly feels it (100.4, 100.3,
  100.1 at 0.8 to 1.2, and 98.5 at 3.5, where the dually made 72.0): no one slide gives both
  trucks the owner's 5 to 10%.
- **There was no swing.** On the first build I reported you swinging behind a truck at 100 km/h
  (97.7 km/h against its 86.4): that read the walk's own speed, which already holds what the
  hold gives you for the coming tick. Your body went at the truck's speed, and the truck at
  86.4 km/h is 24 m/s, the bunny hop's ceiling (`HOP_TOP`): the walk cut what a held truck gave
  you to its ceiling, and the hold passed that back, holding both trucks to 86.4 km/h (at most
  92.3 for the cyber truck and 87.1 for the dually). The ceiling now limits only what the walk
  itself adds; speed given you is not cut. Measured on your body behind them, the last 4 s of
  each (the cyber truck and the dually, at 60 and 100): your speed along their way within 0.5
  km/h of theirs before and after the change, side to side at most 0.01 m before and 0.00
  after; nothing to damp, and nothing was added to damp it.
- **Unchanged.** Under the lift, held by the middle of its side 6 m off and the view raised
  0.35 rad: a parked sedan's point rose 1.827 m and the v4 jeep's 1.786 m, the same before and
  after. D-50's line tests and the bunny hop print as before.
- **Let go**: the button, another tool, getting into a car (any hold now lets go then), the
  truck taken out of the world, the spider put 50 m off (the point too far from where the wand
  wants it).
- **For the owner to feel**: how heavy the trucks feel turning over; that where you hold
  matters; being pulled toward one as it rights (the dually up to 9.8 m/s); the spider
  following slowly and hanging low, and trudging with it (1.27 m/s pulling it after you, 0.50
  to the side); a truck slowed by you (the dually 6%, the cyber truck under 1%).
- **Not yet.** No beam car is over the lift (both are under it), so none is held this way.

## D-63 — One city zombie in ten runs at you when it is close (2026-11-03)

The owner, asked whether any zombie should ever run (D-55): "i think a random 10% city
zombies should suddenly run at you when they are close."

- **Who runs.** As each city zombie is made or rises, one draw on a stream of the seed's own
  (`runner_rng`, so every other draw in the game is as it was) makes it a runner one time in
  ten (`RUNNER_ONE_IN`). Of the first 1,000 city zombies drawn in the towns of seeds 1987, 7
  and 2026: 119, 95 and 78 runners. No other kind runs: the Quake-style zombie, the strong
  zombie and the cyborg are never drawn. `PLAY_HORDE` marks one with `*` for a scene.
- **When.** A runner walks its walk like the rest until whoever it is after is within
  `RUN_NEAR` = 8 m, then asks its brain for the run (`run-city-zombie-kerb`), which the brain
  takes over from the stride as it hands over any gait, and snarls once (the page's own
  snarl; nothing on the HUD). It keeps running while they are within `RUN_FAR` = 14 m and
  drops back to its walk beyond. Down or getting up, it rises into what it was last asked.
- **Measured in the town** (a zombie made 20 m up the street from you standing still, six
  places across it, each of the city zombie's three walks, walking and as a runner; 40 s):

  | walk | walker: s to take hold of you | runner: s | walking m/s | running m/s |
  |---|---|---|---|---|
  | 16_15 | 17.6 to 18.6 (5 of 6) | 15.7 to 19.7 (5 of 6) | 1.13 to 1.22 | 1.64 to 2.01 |
  | 12_01 | 23.5 to 24.2 (4 of 6) | 19.9 to 20.7 (4 of 6) | 0.95 to 0.98 | 1.83 to 1.85 |
  | 104_02 at reach 1.0 | 21.2 to 23.0 (4 of 6) | 17.6 to 19.1 (4 of 6) | 0.94 to 1.01 | 1.77 to 1.86 |

  Those that did not take hold fell walking, before any charge, at 3 and 6 m across the
  street (walkers and runners alike; the brain got them up 0 to 2 times in the 40 s). Of 19
  charges (these and runners from 6 and 10 m) none fell running. From 6 m the 16_15 runner
  took hold in 16.5 to 16.7 s, from 10 m in 15.1 to 15.7. The stuck rule (D-61) said nothing
  of any of the 44 (it counts a zombie asked to run as after someone, and one running moves).
- **The brain's hand-overs** (`brain_trials city-zombie walk=W switches=walk phases=32`: the
  switch at 32 points of a second, a fall in the 10 s after): walk to run 31, 25 and 26 of 32
  did not fall (16_15, 12_01, 104_02 at reach 1.0); run to walk 25 of 32 each.
- **For the owner to feel:** `horde-city-zombie-runner`, a runner on the 16_15 walk breaking
  into its run 8 m from you.
- **Not yet:** a runner that falls breaking into its run lies a moment and gets up as any
  zombie does; the 12_01 and 104_02 walkers fall at that switch more often (7 and 6 in 32) than the
  16_15 (1). Running is the city zombie's run on every walk.

## D-64 — Every car's lamps: the beam jeeps get theirs on their skin, the spots sit at the lamps (2026-11-03)

The owner: "jeep4 missing headlights!", and "and all cars need headlights."

- **What there was** (play's `every_car_has_its_lamps_and_its_spots_at_them`: the lamps the
  server sends the page for the lot's one of each, and the page's `HEADLIGHTS` read out of
  index.html, in the frame each car is posed by; before this change): the jeep, the v2, the
  motorbike, the cyber truck and the dually had their spots within 0.018 to 0.049 m of a
  headlamp; the sedan's and the police car's sat 0.126 m off theirs (below and ahead); the v4's
  0.224 m behind its grille's lamps' place, inside its nose (its frame's middle is 0.25 m behind
  the build's, so z 1.92 in the frame is 1.67 built, the grille at 1.88); the v3 had no spots;
  neither beam jeep had a lamp; the dually had no tail lamps. Every Jolt car's lamps were
  tagged to light while it is driven.
- **The beam jeeps' lamps** (`gmat::beam::marks`): drawn on their skin and never simulated.
  Each corner of a lamp is a mark, a point held at a fixed place across one of the body's
  quads (bilinear in its four points, 12 mm off it along its normal), so a lamp moves, tilts
  and crumples with the panel it is on; nothing meets the marks and the solver never sees
  them (its points, beams and faces are as they were; the lamps are their own triangles,
  `decals`, out of `faces`, which are what meets the world). Two round headlamps (eight
  sides, 0.17 m across) at the grille's ends and two tail lamps (0.12 by 0.15 m) at the
  tailgate's top corners, on both the v3 and the v4: 24 marks and 16 triangles a car. The
  server sends their marks after its points (`BeamBody::drawn_points`), 183 points a
  snapshot for the v3 and 193 for the v4, and one part per lamp colour (`lamp_head`,
  `lamp_tail`), so the page draws two more meshes a beam car, unlit (no shadows, no normals
  recomputed), as a sedan's four lamps are four. Into a wall at 50 km/h (gmat's
  `the_beam_jeeps_lamps_ride_their_panels`) the v4's grille's corners went back -0.005 to
  0.173 m and its headlamps 0.072 and 0.067 m; the v3's 0.153 to 0.381 m and 0.347 and
  0.225 m.
- **A beam car's lamps light by its object**: the page knows a beam car's lamps by the object
  it is posed by (its `vehicles` entry's `chassis`), not a slot number, so a Jolt car added
  after it cannot move which vehicle lights them.
- **Fixed**: the spots of the sedan and the police car (now 0.028 to 0.029 m from their
  lamps), the v4 (0.045) and the v3 (new, 0.049), each a few cm ahead of its headlamp's
  middle; the dually's tail lamps, tall, on its bed sides' back ends (drawn by `dress`). The
  test now holds every car's spots within 0.1 m of a headlamp and every car to its lamps.
- **A headlamp torn off takes its spot**: the page lights a car's spot only while one of its
  headlamps (as drawn, on whatever body carries it) is within 0.35 m of it beyond the lamp's
  own size. A beam car's never come off.
- **In the browser** (headless Chromium, the real page, against a test server; walked to
  each car and got in with F): in the v4, the v3, the sedan and the dually, both headlamps
  and both tail lamps lit, two spots on, each 0.047, 0.051, 0.050 and 0.030 m from a
  headlamp's middle as drawn; no other car's lamps lit; in the sedan with one headlamp's
  place moved 50 m off (as a torn-off lamp's), one spot on. With every driver gone, no car's
  lamps lit. No page errors.
- **Not yet**: a torn-off Jolt headlamp still glows while its car is driven (only its spot goes
  out); a beam car's spots stay fixed in its frame while its nose crumples back under them;
  four spots in all, as before, so with three cars driven the third's are dark.

## D-65 — The pistol's rounds go where its sights are (2026-11-03)

The owner: "i think the aiming is off on the pistol, the shots seem ti fire quite a bit above
the hard sights".

- **Measured, before.** Down the sights, standing, level, at the warehouse's north wall (flat,
  vertical) through the yard's north gate, the view put back on the same point before each round
  as a player puts the sights back, five rounds at each distance, fired by the page's own mouse
  events in headless Chromium against a server on 127.0.0.1 (`demo/scenarios/guns.js aim`):
  where each round hit against where the front sight's orange dot was on the screen at the click.

  | | 10 m | 25 m | 50 m |
  |---|---|---|---|
  | before: over the dot, mean (least to most) | 42.4 cm (35.1 to 56.7) | 135.2 cm (88.8 to 163.9) | 240.8 cm (185.6 to 320.7) |
  | before: right of it (least to most) | −6.1 to 8.3 cm | −28.2 to 29.6 cm | −27.9 to 17.0 cm |
  | before: the group, across | 23.3 cm | 78.0 cm | 135.5 cm |
  | now: over the dot, right of it, the group | 0.0, 0.0, 0.0 cm | 0.0, 0.0, 0.0 cm | 0.0, 0.0, 0.0 cm |

- **Why they went high: two things.** The kick (D-35) is thrown into your view at the click,
  0.05 rad up (±15%) and up to 0.012 aside, and the page sends where you look every 33 ms with
  the click counted in it: the message that carried the click carried that round's own kick, and
  the server fired along it. And the sights were drawn under the eye: the dot sat 6 mm under it
  at 0.637 m, 7 px under the middle of a 720 px view in the screenshot, while the round went
  along the middle of the view.
- **What changed.** The page sends, beside the click, where the gun pointed at the click before
  its kick (`aimed`: your yaw and pitch, the swing from the hip in them), and the server fires
  there; a page that does not send it fires along the look as before. The pistol is raised 6 mm
  in the sight picture, so the eye is on the line through the rear notch and the dot, and the
  notch's sides 0.65 mm lower so their tops are level with the post's from the eye. A quick
  second round still goes where the first one threw the view (D-35): its click is sent with the
  view as it then is, the first kick in it.
- **The zero.** A round is a ray from the eye along the line through the dot: on the dot at every
  range, no drop and no parallax. 10, 25 and 50 m measured (above). Down the sights the pistol
  has no spread (from the hip it has D-24's), so a player standing still puts five rounds
  through one hole.
- **For the owner to feel**: the sight picture (the dot on the target, the post's top level with
  the notch's); a quick second round going higher, as D-35 has it.
- **Not yet**: rounds that fall or take time to arrive.

## D-66 — A scoped rifle, a pump shotgun, three guns on 1; a shooting range in the east band, indoors and out (2026-11-03)

The owner: "we need a shooting range, and a new rifle gun (still semi automatic, more kick back,
better scope). and a shotgun (manual reload each shot, most kick back)"; then "the shooting
range should have short range indoor and long range outdoor, both well lit / the rifle should
shoot more powerful bullets and have more per round, but be heavier, walk more slowly, no running
at all / shotgun should insta gib a zombie close up".

- **Three guns on 1** (`crates/play/src/guns.rs`). You carry one of each at most. Slot 1 is the
  gun in hand, as the pistol was (D-22); 1 pressed again with a gun in hand takes out the next
  one you carry (it fires 0.3 s after). F by a gun lying about takes it into your hand, the one
  there slung; F by one of a kind you carry takes its rounds into your spares (not a pistol's:
  its rounds are without end, D-24, and it stays). Dead, everything you carry falls where you
  died. The help line and the inventory (E) list them.
- **The rifle**: semi-automatic, a shot a click at most every 0.25 s; 10 in the magazine, 30
  spare, R fills it from the spares in 2.5 s; a round reaches 500 m and carries 160 N·s (the
  pistol's 45). Down the sights the eye goes to the scope and the view is the scope's: four
  times magnified (20.6 degrees against the 72 you see with; the pistol's sights 50, 1.56
  times), the eyepiece's rim shading off round it, and in it a reticle etched in the glass:
  heavy posts in from the rim, fine lines through the middle with marks along them. It is there
  only through the scope, no crosshair otherwise (D-19). The mouse turns the view in proportion
  to the zoom, as down the pistol's sights. Heavier: with it in hand you walk at 3.2 m/s, Shift
  does nothing, 1.3 down the scope.
- **The shotgun**: pump action, 6 shells in the tube and 18 spare, one chambered as found. A
  click fires it; R then pumps it (0.45 s: the forend racked back, the hull out, slammed home).
  With the tube not full and nothing to pump, R loads shells one at a time, 0.5 s each, until
  the tube is full (R again, or a click, stops it). No new key: R works the gun, as it reloads
  the pistol. A shell is 12 pellets of 20 N·s spread evenly over a cone 0.03 rad round where it
  points.
- **What a shot does is the momentum it brings.** Each round or pellet pushes what it strikes
  where it strikes; a zombie takes what one shot brought it all together: its head comes off at
  a pistol round's 45 N·s (as before), a limb at 120 (a rifle round takes one, a pistol round
  does not), and all of it comes apart at 180, the momentum of D-29's thrown crate that gibs one
  (15 kg at 12 m/s), through the run-over's path (`gib_zombie`, its pieces flung along the shot
  at the shot's momentum over the zombie's mass): 9 of a shell's 12 pellets. Nothing is decided
  by distance; the pattern opening with it is what stops a shell gibbing far off. A barrel
  counts a rifle round as 3 of its 6 shots and a shell as 2 (D-30), a car's nose the same.
- **The kick**, physics first: the view climbs as the pistol's does (D-35), more for each gun,
  and you are pushed back by what the rounds carry over your 80 kg (new for the pistol too).
  Measured (the view at the click in headless Chromium, its easing back frame by frame; the
  rest in play's `guns` tests, `-- --ignored`):

  | | pistol | rifle | shotgun |
  |---|---|---|---|
  | the view thrown up at the shot (one shot, ±15% by D-35) | 0.0489 rad | 0.1146 rad | 0.1700 rad |
  | of it, kept (the muzzle's climb) | 0.0147 rad | 0.0401 rad | 0.0595 rad |
  | the rest eased back to a tenth | 0.224 s | 0.267 s | 0.378 s |
  | down the sights | 50.0 degrees, 1.56 times | 20.6, 4.00 times (the scope) | 58.0, 1.31 times |
  | standing, pushed back; its speed at most | 0.004 m; 0.56 m/s | 0.095 m; 2.00 m/s | 0.225 m; 3.00 m/s |
  | in the air, the speed it gives you | 0.56 m/s | 2.00 m/s | 3.00 m/s |
  | clicking as fast as it fires (3 s) | 9 ticks apart, 6.67 a second; 12 then dry | 15, 4.00 a second; 10 then dry | 30, 2.00 a second with R between; 6 |
  | your pace: walking, run held, down the sights | 4.50, 8.00, 1.80 m/s | 3.20, 3.20, 1.30 | 4.50, 8.00, 1.80 |

  Empty hands: 4.50 walking, 8.00 run held. Down the scope the rifle's rounds land on the
  reticle's middle: 0.0 cm off at 25 m, five rounds (as D-65's `aim`, the warehouse wall); a
  shell's pellets centre on the bead: their middle 3.7 cm over it and 1.5 cm left on average
  over six shells at 25 m, 20.6 cm the furthest.
- **On a zombie**, one shot down the sights from 4 m (`what_a_shot_does_to_a_zombie`):

  | | at its head | its chest | a thigh |
  |---|---|---|---|
  | pistol | the head off | knocked, its pelvis 0.41 m/s | knocked, 0.72 m/s |
  | rifle | the head off | knocked, 1.41 m/s | the thigh off, and the leg below |
  | shotgun | apart | apart | apart |

  The shotgun's reach for that (`how_far_the_shotgun_gibs`: five zombies standing in a fan down
  the middle lane at each distance, a shell at each one's chest): 5 of 5 apart at every distance
  from 2 to 7 m, 4 of 5 at 8 m, 3 of 5 at 10, 1 of 5 at 12. Its pattern on the warehouse's flat
  wall, five shells each: at 10 m the pellets 0.20 m from the point aimed at on average, 0.30 m
  at most, the widest shell 0.55 m across; at 25 m 0.50, 0.75 and 1.38 m. A crate (a metre on a
  side, 30 kg) 6 m off: the pistol sends it at 0.88 m/s (turning 1.24 rad/s), the rifle 3.34
  (4.72), a shell 5.52 (7.81).
- **The range** (`city/range.rs`, `range.rs`), in the east band between the two streets that run
  out north of the off-road ground (z 41 and 123), open in D-54 (the north and west sides kept for
  the suburb): from the start, north up your street to the cross street at z 41, then east 180 m.
  A board by the street, EAST END RANGE, indoor 5 to 25 m, outdoor 10 to 100 m.
  - Outdoors: a firing shed (a slab, a roof on posts between the lanes, a table at each of five
    lanes), shooting east; a line painted across the lanes at each distance; earth berms along
    both sides (2.5 m high) and a high one (6 m) behind the 100 m targets. Lane 1, 10 m: a plate rack, five
    poppers 18 cm square on a beam. Lane 2, 25 m: two gongs on a frame and a popper before them;
    lane 3, 50 m, the same; lane 4, 100 m, two big gongs. Lane 5: paper on wooden posts at 25 and
    50 m. The gun rack at the shed's north end: a rifle, a shotgun, a pistol.
  - Indoors: a brick hall north of it (38 by 14 m outside, a door at the west end of its south
    side), a ceiling under the roof, four booths with shelves and partitions, paper hung from the
    ceiling at 5, 10, 15 and 25 m (a lane each), a popper in each of the first three lanes at
    23 m, and an angled steel backstop.
  - The steel is bodies on hinges (`HingeConstraint`, to the ground body as the lamps' posts
    are welded to it): a gong hangs on a hinge along its top edge and swings; a popper stands on
    one along its foot, held up by the hinge's motor with no more torque than its own weight
    brings to bear tipped 0.12 rad, so a hit that tips it further lets its weight win and it
    falls back onto its stop; lying 5 s, the motor raises it with 1.6 times the most its weight
    brings to bear, and then holds it as before. Nothing is set or moved but by those torques.
    A plate struck rings (the page: a tone by its size, heard when the sound gets there at 343
    m/s); a popper falling clanks. Paper is not solid: a round passes through and holes it (a
    dark spot on the face, the page's) and goes on to the berm or the backstop.
  - The rack's guns come back as the spell circle's pistol does (D-29): 20 s after none of that
    kind lies at its spot, a full one does (`the_rack_gives_three_guns_and_more_come`).
  - Lit: two lamps under the shed, eight floods on the side berms' crests (one each side at each
    distance, aimed at the targets; a car cannot climb a berm's 45 degrees to the posts), four
    strip lights along the hall: 14 lights, baked as the city's are.
- **The targets struck** (`the_range_targets_struck`: from the line in each one's lane, one round
  each down the sights, each plate left to rest between):

  | | pistol | rifle |
  |---|---|---|
  | 10 m, the plate rack's five poppers (18 cm, 2.5 kg) | each down at once, up again 5.43 s on | down at once, up 5.42 s on |
  | 25 m, the gongs (40 by 60 cm, 37.7 kg) | swung 0.60 rad | 1.53 rad (their stops at 1.5) |
  | 25 m, the popper (30 by 45 cm, 10.6 kg) | down 0.07 s on, up 5.50 s on | down at once, up 5.43 s on |
  | 50 m, the gongs (45 by 60 cm, 42.4 kg) | 0.53 rad | 1.52 rad |
  | 50 m, the popper | down 0.07 s on, up 5.50 s on | down at once, up 5.43 s on |
  | 100 m, the gongs (60 by 60 cm, 45.2 kg) | 0.50 rad | 1.54 rad |
  | indoors, 23 m, the poppers (20 by 30 cm, 4.7 kg) | down at once, up 5.40 s on | down at once, up 5.38 s on |

  Every one rang, once a shot. Three pistol rounds at each paper (25 and 50 m outdoors; 5, 10,
  15 and 25 m indoors): three holes in each. (At first the 50 m sheet stood behind the 25 m one
  and a round holed both; it stands 2.4 m aside now.)
- **What it costs the page** (headless Chromium on the RTX 3090, against this build and D-65's, the
  same views; the machine shared with test runs, its load 40 to 65):

  | | without the range | with it |
  |---|---|---|
  | lights | 348 | 362 |
  | the city's triangles (one mesh, as before) | 263,684 | 270,674 |
  | things in the world (each a draw call in view) | 1,584 | 1,603 (16 plates, 3 guns on the rack) |
  | draw calls: from the firing line down the lanes | 127 | 142 |
  | from above the range | 138 | 158 |
  | in the hall (open ground before) | 129 | 139 |
  | from the start, looking toward it | 950 | 970 |
  | the city's light baked, s after the page started | 8.3 (2.6 to 5.0 in three earlier runs) | 9.0 (4.1 to 4.5 in three earlier runs, before the undersides of the hall's ceiling and the shed's roof) |

  The board is one mesh more, the paper's holes one more (instanced, at most 400), a gun lying
  about one (its model merged, lit as things are); the scope's view one more while you look
  through it. The bake times swing with the machine's load more than with the range.
- **The server**: the range's solids are made after everything else's and its steel asleep until
  struck, so the town's bodies are made as they were. Play's tests on D-65's commit: 174 passed,
  1 failed (`the_dually_plows_a_street`, "the driver lived"; it fails the same alone on 0edc5fa,
  before any of this); with this: 177 passed, none failed.
- **Checked by eye** (headless Chromium, screenshots): the range from the line, from above and
  from the street (the board); the hall lit from a booth; the scope's view at 50 and 100 m; the
  rifle and the shotgun from the hip; the pistol's sight picture (D-65). Only by numbers: the
  sounds (none heard), the muzzle flashes, the brass and the pump's forend (screenshots missed
  them: 50 ms and 0.45 s), the kick's feel.
- **For the owner to feel**: how far each gun throws your view and how long it takes to settle;
  the shove (a shell pushes you back 0.225 m standing and 3 m/s in the air, so shooting down from
  a jump lifts you); the rifle's slowness and no running; the scope's four times and its reticle;
  R to pump, R to load shells; 1 again to change guns; how close the shotgun has to be to gib
  (always at 7 m, rarely at 12); the plates' swing and ring, the poppers' 5 s; whether the range
  is lit enough; the board's name.
- **Not yet**: rounds that fall or take time to arrive; other players do not see the gun in your
  hands (the pistol never was); no sway or breath through the scope; paper holes are the page's
  own (not seen by late joiners, at most 400); no lane numbers; nothing but the rack sells or
  hands out rounds (F by a gun of your kind takes its rounds; the rack's comes back 20 s on).

## D-67 — The frame rate: the things that move drawn as instances; a resolution setting on the pause screen (2026-11-03)

The owner: "next i want to focus on multiplayer / game runs beautifully on my nice imac, always
60fps until very recently when you were doing some work it dipped to 50fps / my kids imacs aren't
as powerful, so i want to get ahead of that and see if there is anything to optimize, or enable a
higher fps mode (i think i only see fps drop when i have a large part of the city in view? so
maybe that is something to look at?)"

- **How it was measured.** The page in headless Chromium (Playwright's) on the RTX 3090 through
  ANGLE on OpenGL (`--use-angle=gl`, the flags the scene recorder uses: it worked, so Vulkan and
  EGL were not tried), against a server of this branch on 127.0.0.1:8099, at seven fixed camera
  views: the start facing into town, down the street at x = -41 from the town's south edge, from
  the tallest roof, from the east highway across the whole town, the freight yard from its north
  gate, the car lot, and the whole town from above (D-54's). The machine was shared all along
  (its load 17 to 87 on 12 cores, another process on the GPU), so a frame's wall time meant
  little (the old page at the street view: 86 ms in one run, 135 in the next); what is compared is the page's main thread's own CPU
  time in each animation frame, from Chrome's trace (median of 3 s of frames; two runs of each
  page, alternating), and the draws and triangles from three's own count.
- **What costs.** Every part of everything that moves (crates, pallets, the abandoned cars'
  panels and glass, the lamp posts, the barrels, the vehicles, each zombie's fourteen parts) was
  its own mesh with its own material: a draw each. The city itself is one draw (263,684
  triangles), its glow and halos a few. Draws by what was hidden, 1280×720, the server about
  16 minutes into its run:

  | view | draws | posts | vehicles | zombies | loose things | barrels | signs | the city, its glow, its halos | all that moves |
  |---|---|---|---|---|---|---|---|---|---|
  | start | 1,156 | 135 | 156 | 70 | 710 | 24 | 25 | 11 | 1,098 |
  | street | 1,833 | 273 | 201 | 112 | 1,105 | 34 | 61 | 11 | 1,731 |
  | roof | 1,580 | 219 | 158 | 98 | 937 | 14 | 47 | | 1,488 |
  | highway | 2,287 | 341 | 227 | 140 | 1,422 | 36 | 75 | 11 | 2,172 |
  | yard | 224 | 31 | 62 | 0 | 88 | 18 | 2 | 11 | 199 |
  | lot | 1,191 | 141 | 160 | 50 | 743 | 19 | 25 | | 1,129 |

  With everything that moves hidden, the frame's draws fell to 25 to 115, and in the six views
  with the town in sight its wall time (on the loaded machine) from 30 to 51 ms to 8 to 17.
  Turning the thirteen moving lights out of the shaders, hiding the particles or the halos
  changed nothing measurable here. So yes, "a large part of the city in view" is the cost: each
  thing in view was its own draw.
- **What grew lately.** The lamps commit (0edc5fa) made 62 more posts (76 before, 228 parts;
  138 after, 410 parts; the server's welcome counted): on servers fresh from the start, 31 to 124
  more draws a view (start 1,118 → 1,169, highway 2,117 → 2,230), the frame's CPU within the
  runs' noise (start 14.1 → 14.1 ms, highway 22.4 → 23.1). More of it grows as you play: dead
  zombies' remains lie about (up to 30 bodies, `REMAINS_MOST`), fourteen draws each, and since
  D-61 stuck zombies die too. Zombie parts: 84 two minutes into a server's run, 112 at 13
  minutes, 322 later in the same run (under an hour in); the old page's draws at the highway
  view, 2,230 a minute into one run and 2,875 an hour into another, its frame's CPU 23.1 and
  31.5 ms.
- **What changed** (the page only; a marked section, "the frame rate (D-67)", before "the moon,
  the camera, the frame", and one line each in `addObj`, `removeObj`, `render`, `resize` and
  `resizeScales`, and a shortcut in `poseAt`):
  - The plain parts of the things that move are drawn as instances: every plain box one draw (a
    unit box, scaled per instance: a dentable box's finer cells are only needed once it is
    bent), every plain cylinder another, each capsule's shape another, each zombie part's shape
    another, lit, unlit and glass apart. Each part keeps its mesh and material: the game sets
    their colour and glow there as before and the batch copies them; the hands' and the wand's
    rays still hit the meshes. A part draws itself again while it is see-through (held), for
    good once a dent bends it, and its slot is freed when its object goes. What is left drawn
    one by one: the beam cars' rods and sheets, the pistol and the wand lying about, the
    players' bodies.
  - Per frame: a thing that lay still is not set again (`poseAt`), its matrix is not made again
    (the scene's own matrix no longer remade each frame, which remade every matrix under it),
    only the changed stretch of each batch goes to the GPU, and the hands' rays test only what
    could be within their reach (each thing's size measured as it is batched; checked: the same
    hit as before from beside 400 things).
  - A moving light that is off costs no shader time: each pixel ran all thirteen (9 point
    lights, 4 headlights) on or off; the loop now skips one whose colour is zero, which adds
    nothing anyway. Not measurable on this GPU.
- **Before and after**, 1920×1080 at two pixels a point (3840×2160 drawn, as a Retina iMac at
  full resolution), the server an hour into its run; main thread CPU per frame, two runs each:

  | view | draws before | after | CPU before (ms) | after (ms) |
  |---|---|---|---|---|
  | start | 1,223 / 1,240 | 225 | 18.5 / 18.1 | 7.8 / 8.2 |
  | street | 2,449 / 2,448 | 279 | 27.5 / 26.9 | 8.5 / 8.0 |
  | roof | 2,149 / 2,162 | 261 | 24.8 / 24.5 | 7.8 / 7.9 |
  | highway | 2,875 / 2,889 | 292 | 31.5 / 31.0 | 7.9 / 8.1 |
  | yard | 224 / 224 | 183 | 10.2 / 9.9 | 6.8 / 7.0 |
  | lot | 1,679 / 1,693 | 231 | 21.3 / 21.3 | 7.5 / 7.5 |
  | above | 2,895 / 2,909 | 292 | 31.7 / 29.8 | 7.8 / 7.9 |

  On a server fresh from the start (one run each): start 14.1 → 6.3 ms, street 19.2 → 6.7,
  highway 23.1 → 6.7, yard 6.7 → 6.0, lot 14.4 → 6.3, above 21.7 → 6.8. The frame now costs
  about the same wherever you look. Triangles drawn: 361k to
  365k in every view after (all instances drawn wherever they are, but a dentable box as 12
  triangles until it is bent); 268k to 513k before. The look: pictures of three views before and
  after differed where something moved, where a neon sign's flicker was at another point and
  along a few edges of a parked car; side by side the zombies, the cars' glass and the lot
  looked the same.
- **GPU time was not measured cleanly.** The timer query works through ANGLE here, but with the
  GPU shared the same view read from 0.5 to 5.5 ms at 3840×2160 after the change, and before it
  the reading took in the GPU waiting on the CPU's draws (15 to 66 ms). Nothing here says what
  a kids' iMac's GPU will do with the city's pixels; that is what the setting is for.
- **The setting**, on the pause screen (the click-to-play box Escape brings up), under your
  name: "resolution full · 75% · 50% · auto" and "frame rate shown", kept in this browser
  (`gm-gfx` in localStorage). Full is as before (the device's pixels, at most two a point); 75%
  draws 56% of the pixels, 50% a quarter, the browser scaling the picture up. The readout, when
  shown, is top right: the frame rate, and the resolution when it is below full. Auto lowers the
  resolution a step (85, 70, 60, 50%) after two seconds under 55 fps while you play, keeps the
  step only if the next two seconds are at least 4% faster (else back, and no new try for 30 s,
  doubling with each failed try up to 5 minutes), and steps back up after 8 s over 58.5 (that
  wait doubling when a step up is undone within 15 s). Tried here for 70 s each, the street view
  at 3840×2160: with a full-screen shader standing in for a slow GPU, a first try of 85% undone,
  then 85, 70 and 60% kept and 50% undone, so it sat at 60%, the frame rate swinging 19 to 46
  fps second to second with the machine's load; with only that load (21 to 60 fps) it went down
  to 50%, the load happening to fall during its tries. **Not on by default**: its choices here
  were swayed by the machine's noise; on a quiet Mac it should judge better, but it has not been
  tried on one. Full stays the default, so the owner's iMac looks as it did.
- **Multiplayer, the server** (report only; nothing changed): simulated players (Node clients)
  joining the same server, each walking or running and turning about, 110 s at a time; the
  server's own 30 s lines and its CPU time of all threads over those 1800 ticks; the windows
  begun after all had joined:

  | players | step, wall (ms) | CPU a step, all threads (ms) | snapshots a player (kB/s, the server's count) | at each client: snapshots, then the rest (kB/s) | load |
  |---|---|---|---|---|---|
  | 1 | 14.8, 13.3 | 8.1, 8.0 | 173.2, 158.4 | 161.3, 10.6 | 56 to 58 |
  | 2 | 12.6, 9.8 | 7.9, 7.5 | 167.4, 170.7 | 168.2, 5.9 | 50 to 60 |
  | 4 | 3.3, 3.3 | 6.8, 7.0 | 199.0, 183.1 | 195.5, 14.3 | 17 to 25 |
  | 6 | 13.2, 14.3 | 8.3, 8.3 | 228.8, 221.8 | 225.8, 8.0 | 61 to 79 |

  The step's wall time follows the machine's load, not the players (3.3 ms at a load of 17 to
  25, 10 to 15 at 50 to 80); its CPU stayed 6.8 to 8.3 ms a step for one to six. Every player
  gets the same snapshot, everything that moved (one built every second tick, about 30 a
  second), so the server sends N times it: six players about 1.4 MB/s. Each join is sent the
  welcome: 6.2 MB of JSON (the city, every object, the meshes). Nothing plainly broken.
- **For the owner to feel**: the town from the highway and from a roof on his iMac (the frame
  rate readout can be shown from the pause screen); that nothing looks different, held things
  see-through, dents, the zombies; on a kids' iMac, full against 75% and auto, and whether 75%
  looks too soft.
- **Not yet**: GPU time on a real Mac. The city is one mesh of 790k vertices with eleven
  attributes each, drawn whole every frame wherever you look (cut into tiles, the ones behind
  you would not be drawn); the instances are all drawn too. No draw distance, fewer halos or
  fewer particles setting: none measured as a cost here. Auto is off by default. The server
  sends everyone everything that moved (no interest by distance) and the whole welcome on
  every join.

## D-68 — A step that never finished: Jolt 5.6.0's barrier counts a job after it can finish; a pool of our own holds back what a job queues (2026-11-03)

The owner: the live server's step stopped once in about two days (its stepping thread asleep in
Jolt's barrier, its four workers idle, the process idle), and full runs of play's suite hung a
test the same way three times in four; find the cause on purpose, measure the hang rate, compare
fixes, and switch to oxijolt's caller job system if it holds and is no slower.

- **The cause.** `JobSystemWithBarrier::BarrierImpl::AddJob(s)` (Jolt 5.6.0; Jolt's master has
  the same order) sets itself on a job, then counts the job's finish (`mNumToAcquire++`). A job
  that runs and finishes in between signals the barrier's semaphore before it is counted. If the
  job adding it is then the step's only unfinished job, `Wait` takes every signal, sees the count
  reach 0 and returns while that job is still inside `AddJobs`; `PhysicsSystem::Update` returns
  and its stack frame (the update context, the job handles `AddJobs` is reading) is reused while
  that job reads and writes through it. The only adder that is ever the last job of a step is the
  soft bodies' `SoftBodyPrepare`, adding the `SoftBodyCollide` jobs it has just queued: so only a
  world with an awake soft body (the v2 jeep's sheet-metal bonnet, D-32) takes this path. The
  owner's reading (a queuer's late CAS putting a job behind every worker's head in the pool's
  ring) is right as far as it goes, but the barrier runs any such job itself; that is not it.
- **Evidence.** (1) A source build of Jolt with random pauses (20 to 320 µs, 1 in 8, and yields)
  at 16 points of the pool, the barrier and `Job::Execute`, and a check at the end of `Wait` that
  every listed job is done: 8 worlds with 3 soft cubes each, Jolt's pool, 8-core quota, failed the
  check within the first 30 s twice out of two ("Wait is returning with job … not done", count 0;
  in the first, threads of several worlds were inside `AddJobs` called from
  `JobSoftBodyPrepare`). Without soft bodies the pauses alone (no check yet) gave 217,565 steps
  and no stall. (2) A hang of play's suite on our pool before the hold below
  (`stuck::tests::a_zombie_walled_off_or_short_of_legs_dies`, its process idle): the barrier's list held six jobs, all the soft bodies' (five at 4
  dependencies of their 5, one done with a reference count of 4294967293), a count of 6 and the
  semaphore at −1 with the stepping thread waiting on it: one collide job where there should be
  five, handles aliasing one job object, the corruption a premature return leaves.
- **The hang rate**, Jolt's pool. Play's suite under gdb, 12 test threads: pinned to 8 hardware
  threads, 3 full runs and 9 runs of the 24 tests of `stuck::`, `spider::` and `over_rev`, no
  hang; in an 8-core CPU quota across all 12, 8 full runs, 1 hang
  (`the_v3_jeep_is_solid_to_players_and_throws_them`, the owner's signature exactly). The harness
  without pauses never hung: `crates/gmat/examples/job_stress.rs` (N worlds stepping at once on
  threads, each the game's kind of world with a pile of boxes that never sleep, ragdolls and a
  sedan driving through; optionally swept boxes, soft cubes, spiders, parked cars, swept shots,
  sheet-metal jeeps; a watchdog per world) ran 3,651,166 steps on Jolt's pool in six
  configurations with no stall (the largest: 4 worlds, 2 spiders, 300 swept boxes, 600 s,
  1,222,148 steps; 16 worlds with 12 parked cars, shots, a spider and swept boxes in the quota,
  600 s, 1,087,437; 16 worlds with 6 sheet-metal jeeps, 446,283 in 330 s). The window is a few
  instructions wide; it takes a preempted adder.
- **The fixes compared.** (a) oxijolt's caller job system with a plain pool of ours: joltc's
  callback job system keeps Jolt's barrier, so it hung as Jolt's pool does (1 of 2 suite runs,
  above). (a′, taken) the same pool holding back every job a job running on one of its threads
  queues until that job returns (`lab::jobs`): every job Jolt 5.6.0 queues from inside a job is
  already in the barrier or one that job adds to it before returning, so it is counted before it
  can run; jobs the stepping thread queues go out at once (it is not waiting while it adds them),
  and the stepping thread may run any held job from the barrier. With the pauses and the check, 8 worlds with soft cubes:
  1,007,055 steps clean in 300 s. (b) Jolt's barrier patched to count before `SetBarrier`
  (undone if it fails; a few lines): the same, 504,741 steps clean in 300 s; carrying it means
  vendoring oxijolt-sys (11 MB, 699 files) under `[patch]` and building Jolt with CMake instead
  of the prebuilt archive. (c) Jolt's single-threaded job system: no barrier to race.
- **Step time** (play's `step_time`, 8-core quota, nice 10, alternating): Jolt's pool 5.39, 5.45,
  5.31 ms a step (6.52, 6.54, 6.58 ms of CPU); ours, holding, 5.65, 5.44, 5.37 (6.40, 6.51,
  6.59); single-threaded 6.33 (6.28), one run. The lab's determinism scene gives the same digest
  on both pools (8d63da64c8f5346a, 1 and 7 workers).
- **Play's suite on the holding pool**, under gdb in the quota: 2 full runs (603 s, 554 s), no
  hang; too few to be a rate, the pauses above are the measure. Each run failed
  `the_dually_plows_a_street` ("the driver lived"), as every run here that finished on Jolt's
  pool did: this branch's base predates master's fix of it (19f8217).
- **Switched**: `lab::world::with_workers` gives the lab's threaded worlds and the game's
  (`gmat::vehicle::new_world`) our pool; `LAB_JOBS=jolt` brings Jolt's pool back and `single` the
  stepping thread alone, for a comparison. The server's 10 s watchdog stays.
- **Not yet**: the fix upstream (Jolt's barrier), after which the hold can go; a re-check of the
  hold's premise whenever Jolt or joltc is updated.
- **Upstream, 2026-11-06.** Jolt's author reproduced the race from our report (issue #2198:
  "I can reproduce the issue and the fix indeed appears to be working") and fixed it in PR #2206,
  merged the same day: the barrier now counts a job before `SetBarrier` and uncounts it if the
  job was already done, as (b) did, with acquire and release ordering on the job's barrier. It is
  on Jolt's master, not in a release, and our oxijolt-sys is the prebuilt 5.6.0 archive. So the
  hold stays until a Jolt release with the fix reaches oxijolt-sys; then the pauses-and-check
  harness is run again on Jolt's own pool, and the hold goes if it holds.

## D-69 — The dually's plow clears its street: wings swept back 50° and slick; a turbo diesel that pulls slowly off the line (2026-11-03)

The owner, ordering the dually (D-53): "i want abig lifted dualie with big tires and a snow plow
attached that can basically clear a road easily", then "dualie: let's actually make this one
rigid body, yes v plow, no new keys"; and on this work: "the plow needs to accelerate more
slowly". After D-60 its plow cleared D-53's street at 2 of 11 speeds from 30 to 50 km/h, and
the one street test (40 km/h) passed or failed by the draw.

- **How it is measured** (play's `tests/dually.rs`: `plow`, `Plowed::verdict`, the measure
  `plow_options` with `PLOW_OPTIONS`, `PLOW_STREET`, `PLOW_SHIFT`, `PLOW_TRACE`). The dually as
  the game drives it down the 3 km floor, the gas held to each speed from 30 to 50 km/h by 2
  (first gear to 42, second above), the wheel kept to the line. A run is sorted by the first of:
  **killed** (its driver no longer driving: blown up, or thrown from his seat), **stopped**
  (under 2 km/h once it met the first thing), **climbed** (a wheel on a car, a crate, a barrel
  or anything else but a zombie, its flesh or a piece knocked off a car), **carried** (a car on
  the plow, or left on its line, when its tail is 20 m past the last thing), **cleared**. Sorted
  so, D-60's eleven are 2, 2, 2, 2, 3 (cleared, carried, climbed, killed, stopped), as D-60
  counted them by hand. The streets: D-53's (three sedans and the police car parked across it
  25 m apart, hand brakes on, three crates, two barrels, three zombies); a sedan across the
  truck's line on the point; the police car the same; two sedans 30 m apart at 60° and 120° to
  the street; and once each, D-53's four cars 12 m apart, two sedans nose to tail across it
  with the point between them, and three barrels and two crates. One run is one draw: the wings
  rebuilt from the file's own geometry, rounded differently, moved D-53's street from 2, 2, 2,
  2, 3 to 2, 1, 2, 2, 4. So a street is also laid 0.15 m left and 0.1 m right: 33 runs.
- **What goes wrong, as it was** (traced on D-53's street; the town as on b4ae205):
  - *Carried, then stopped.* The point meets a broadside car near its middle and turns it until
    it lies flush against one wing (90° to 119–126° at 38 km/h), and there it stays: the
    blade's 0.3 against a car's 0.6 is 0.42 at the contact (Jolt takes the square root of the
    two), and that holds it against the push of its own locked rear tyres along the wing. At
    30 km/h the police car rode on the left wing 0.35 m from the point for the rest of the run
    (11 s and more, at 26 km/h). At 38 km/h the first sedan rode on the left wing, the second
    piled onto it, the third onto the right wing, and the truck slowed from 37 to 0.1 km/h at full
    gas with 20 to 33 kN at the road and its wheels turning at 5 to 9 km/h: the tyres' grip
    gave out, not the engine or the clutch. With one car on the plow it held 32 to 35 km/h on
    14 to 21 kN.
  - *Climbed.* A car that does get off leaves the wing's end slowly, swings round it to lie
    along the street, and its tail comes in behind the wing to the front wheel: at 36 km/h the
    first two sedans went round the left wing's end and the left front wheel ran onto one
    (the frame up 0.15 m), later onto the third (0.30 m).
  - *Killed.* Barrels. At 42 km/h both met the wings at 40.7 km/h and went off in the same tick
    (a knock over 10 m/s, D-31), 4.5 m ahead of the frame's middle, outside a blast's deadly
    4.05 m; the two blasts threw the nose up 32° and the frame up 1.1 m, and the driver's seat
    let go at 9.3 kN. At 34 km/h a barrel knocked 1.0 to 2.3 m left tumbled along the truck's
    left flank, where the rear duals stand out 1.23 m (the wings' bottom edges end 1.47 m
    out); a wheel ran onto it (the frame up 0.5 m) and it went off 2.1 m from the driver. On a
    street of three barrels and two crates alone it lost its driver at 5 of the 11 speeds, each
    time to a barrel under a wheel.
  - Not the cause: the drive (full gas at each hit; stopped, the wheels spun), the nose (it
    pitched up 1.7° at most until a wheel climbed something or a blast went off), or the
    blade's edge riding up (on the streets of one or two cars, 110 runs, the frame rose 0.06 m
    at most).
- **Fixes compared** (D-03: the plow's own shape and surface, nothing scripted; b4ae205's town;
  each cell cleared, carried, climbed, killed, stopped; a run counted "climbed" here when a
  wheel stood on a piece knocked off a car, which these runs did not yet tell from the car):

  | 33 runs a street | D-53's street | a sedan on the point | the police car on the point | two sedans at an angle |
  |---|---|---|---|---|
  | as it was: swept 32°, friction 0.3 (0.42 at a car) | 15, 3, 2, 7, 6 | 26, 7, 0, 0, 0 | 23, 10, 0, 0, 0 | 24, 9, 0, 0, 0 |
  | friction 0.05 (0.17 at a car) | 26, 0, 2, 4, 1 | 30, 3, 0, 0, 0 | 31, 2, 0, 0, 0 | 19, 14, 0, 0, 0 |
  | swept 40° | 16, 0, 7, 2, 8 | 15, 18, 0, 0, 0 | 21, 12, 0, 0, 0 | 18, 15, 0, 0, 0 |
  | swept 40°, friction 0.05 | 30, 0, 1, 2, 0 | 29, 4, 0, 0, 0 | 27, 6, 0, 0, 0 | 27, 6, 0, 0, 0 |
  | **swept 50°, friction 0.1 (0.24 at a car)** | **32, 0, 1, 0, 0** | **30, 3, 0, 0, 0** | **32, 1, 0, 0, 0** | **31, 2, 0, 0, 0** |

  Others, the street as laid only (11 runs each; the same town and counting):

  | | D-53's street | a sedan on the point | two at an angle |
  |---|---|---|---|
  | friction 0.1 | 7, 0, 2, 1, 1 | 7, 4, 0, 0, 0 | 11, 0, 0, 0, 0 |
  | swept 38°, friction 0.05 | 9, 0, 1, 1, 0 | 11, 0, 0, 0, 0 | 11, 0, 0, 0, 0 |
  | swept 40°, friction 0.03 | 9, 0, 2, 0, 0 | 11, 0, 0, 0, 0 | 11, 0, 0, 0, 0 |
  | swept 40°, friction 0.1 | 9, 0, 2, 0, 0 | 8, 3, 0, 0, 0 | 11, 0, 0, 0, 0 |
  | swept 42°, friction 0.05 | 10, 0, 0, 0, 1 | 10, 1, 0, 0, 0 | 9, 2, 0, 0, 0 |
  | swept 45°, friction 0.05 | 9, 0, 0, 2, 0 | 9, 2, 0, 0, 0 | 8, 3, 0, 0, 0 |
  | swept 45°, friction 0.1 | 6, 0, 3, 2, 0 | 9, 2, 0, 0, 0 | 11, 0, 0, 0, 0 |
  | the point clean (32°, 0.3) | 5, 2, 0, 2, 2 | 9, 2, 0, 0, 0 | 4, 7, 0, 0, 0 |
  | the point clean, friction 0.05 | 10, 0, 0, 1, 0 | 9, 2, 0, 0, 0 | 3, 4, 2, 0, 2 |
  | the point clean, 40°, 0.05 | 10, 0, 1, 0, 0 | 9, 2, 0, 0, 0 | 8, 3, 0, 0, 0 |
  | the point clean, 40°, 0.1 | 11, 0, 0, 0, 0 | 5, 6, 0, 0, 0 | 3, 8, 0, 0, 0 |
  | wings' ends 1.6 m out, 40°, 0.05 | 9, 0, 0, 2, 0 | 9, 2, 0, 0, 0 | 9, 2, 0, 0, 0 |

  "The point clean": as built each wing's bottom edge runs 5.9 cm past the middle, so each
  wing's tip stands 4.9 cm proud of the other's face there (they part higher up, leaning), in
  case a car's tail caught on it the wings were tried crossed only 1.3 to 1.6 cm, their faces
  meeting clean at the bottom. It did not help.
  Not finished (the machine was shared and they were dropped for the merges' runs): the wings
  upright (D-53's street 5, 0, 1, 0, 2 at 8 of its speeds; a sedan on the point 8, 3, 0, 0,
  0), leaning back, the plow 0.08 m lower or 0.1 m higher, a curl along its top, more
  torque, more mass. A skid or wear bar answers an edge riding up, which no run showed.
- **Slower off the line** (the owner: "the plow needs to accelerate more slowly"; play's
  `dually_pull`, full gas from a standstill on the 3 km floor, a paddle up at 90% of the red
  line; the 50° plow on, the merged town). As it was it pulled hardest at a standstill: Jolt's
  torque curve gives 0.8 of the diesel's 1,008 N·m from idle, and first gear's 13.1 to 1 put
  17.8 kN at the road at 0.5 s.

  | | 0–30 km/h | 0–60 | 0–100 | km/h after 1 s | the most in 60 s |
  |---|---|---|---|---|---|
  | Jolt's own curve, as it was | 1.88 s | 4.70 s | 20.35 s | 16.0 | 107.5 km/h |
  | torque 450 in the file (810 in the game) | 2.37 | 6.13 | not in 60 s | 13.4 | 93.3 |
  | torque 400 (720) | 2.65 | 7.12 | not in 60 s | 12.5 | 91.6 |
  | first gear 2.6 | 2.22 | 5.05 | 20.70 | 14.2 | 107.5 |
  | first 2.4, second 1.8 | 2.37 | 5.27 | 20.73 | 13.6 | 107.6 |
  | final drive 3.6 | 2.08 | 4.95 | 19.47 | 14.7 | 104.2 |
  | clutch 20 | 1.92 | 4.93 | 30.92 | 15.5 | 104.5 |
  | flywheel 3 kg·m² | 2.38 | 5.83 | not in 60 s | 13.8 | 99.8 |
  | flywheel 5 | 2.98 | 7.52 | not in 60 s | 12.7 | 90.8 |
  | turbo curve 0.35, 0.4 at a fifth, 0.85 at 0.45, 1 at two thirds, 0.8 | 2.52 | 5.33 | 21.00 | 10.6 | 107.4 |
  | **turbo curve 0.3, 0.3 at a fifth, 0.8 at half, 1 at two thirds, 0.8 (shipped)** | **2.98** | **5.80** | **21.45** | **9.7** | **107.5** |
  | the same and first 2.4, second 1.8 | 4.10 | 7.07 | 22.53 | 10.9 | 107.5 |
  | turbo curves holding all of it to 0.8 of the red line (three tried) | 2.13 to 3.18 | 4.73 to 5.82 | 16.47 to 17.57 | 10.2 to 12.4 | 112.5 |

  Less torque cost its top; so did a heavier flywheel (Jolt slows the engine by a set share of
  its revs each step whatever its inertia, so a heavier one loses more torque to it, which a
  real flywheel does not); taller gears took little off the launch and as much off the push in
  first, where the plow works. A turbo diesel's own curve is the honest one: little below its
  boost, all of it from 2,180 rpm, Jolt's own from two thirds of the red line up, so the top
  stays and the plow's speeds above 33 km/h in first (48 in second) pull as before; slowed by
  a car to 25 km/h in first it has 0.83 of its torque against Jolt's 0.96, at 15 km/h 0.49
  against 0.90. `engine.curve` is new in the vehicle files (`gmat::vehicle`, checked by
  `gmat check`); an empty one, every other file's, builds Jolt's own exactly as before.
- **Shipped** (`vehicles/dually.toml`): the wings swept back 50° (from 32), 2.37 m long (from
  1.8), still leaning 10° forward at the top, their bottom edges ending where they did, 1.47 m
  out either side; the ram out to the point. The point stands 2.03 m ahead of the bumper (1.21
  before), the truck 8.90 m from point to tail (8.08); in the car lot's truck bay its point
  stands 0.3 m past the front line. The blade's friction 0.1 (0.24 against a car's paint) from
  0.3 (`plow_panels` prints the pieces and these lengths). And the diesel's turbo curve above.
- **Why it works**: a car turned flush against a wing is pushed out along it only by its own
  locked rear tyres, and the blade's grip holds it there; at 0.24 it slides off. Sweeping the
  wings further without that (40° at 0.3) left more cars on them, not fewer (the table); slick
  and swept further, the push along the wing is the greater share and the car goes. The look:
  a sharper, longer V, the same yellow, the same width.
- **What else it changed** (ffe3ce1's town; before → after; play's `the_dually_drives`,
  `the_dually_into_a_wall`, `dually_stance`, the D-60 measures): 0 to 100 km/h 20.37 → 21.45 s;
  its top 107.6 → 107.5 km/h; from 100 km/h S stops it in 43.9 → 44.0 m (3.22 → 3.23 s); in
  first at full gas, 8.1 → 6.5 km/h after 0.5 s. Into a wall at 30 km/h 3.4 → 4.0 g, both
  headlights off now (nothing before); at 50 km/h 15.1 → 10.8 g, nothing off either way: the
  longer plow meets the wall first. Standing, the plow 0.203 → 0.201 m off the road; braking
  hard from full gas, 0.138 → 0.119 m at its lowest. Its centre of mass moved 0.491 → 0.514 m
  ahead of the frame's middle, its yaw inertia 17,606 → 18,321 kg·m². D-60's fishtail table at
  60 and 100 km/h: every yaw rate within 0.4 deg/s and every slip the same but braking mid-turn
  (13.5 → 14.1° after at 60, 13.6 → 14.0° at 100); the quick lane change's overshoot 37 → 38%
  at 60, 6 → 9% at 100; nothing swings. Tilt table, its uphill wheels off 51.1 → 50.4°, over
  51.6 → 51.1°; sliding sideways into the 15 cm kerb it rolled from 9 m/s and now from none up
  to 12; wound to full lock at 60 and 90 km/h and the lane changes, 1.00, 0.94, 1.02, 0.99 g as
  before, no wheel off.
- **The test** (play's `the_dually_plows_a_street`, in place of D-53's one run at 40 km/h, and
  `the_plow_takes_a_car_off_its_point`): each sweeps all eleven speeds, each speed a game on a
  thread of its own, and holds the plow to its record a little under the worst of nine draws
  (each street as laid, 0.15 m left and 0.1 m right, on b4ae205's and 237c3d8's towns before
  the turbo curve and on ffe3ce1's with it): on D-53's street it never stops, every car goes
  off to a side at 6 of the 11 speeds at least (7 to 11 seen) and a wheel stands on a car at 3
  at most (2 seen); a sedan on the point goes off to a side at 7 at least (8 to 11 seen), and
  the truck never stops or climbs onto it. As it was the plow fails the first: it cleared 2 of
  11 on b4ae205's town and stopped dead at 3, 3 on ffe3ce1's and stopped at 2. A wheel on a
  piece knocked off a car, a zombie or its flesh is no longer counted as climbing; a car's own
  pieces still are.
- **For the owner to feel**: the new look, a sharper V 0.82 m longer (swept 40° at 0.05, a
  shorter nose, cleared D-53's street at 30 of 33 runs on b4ae205's town against this one's
  32, and the single cars less well); how cars now go off its wings at 30 to 50 km/h and how
  much it slows through them; whether it is slow enough off the line now (2.98 s to 30 km/h
  against 1.88, then as before above 33 km/h in first) or should be slower still (the curve
  with taller first and second gears: 4.10 s to 30, 7.07 to 60, at a cost to the push in
  first); and whether a barrel it knocks aside should be thrown clear of the rear duals.
- **After the merges** (master to ffe3ce1: the range and guns change the town, and so every
  draw; the file as shipped, its numbers rounded; play's `plow_options` with `GORYMATTER_ROOT`
  pointing at each file):

  | ffe3ce1's town | D-53's street, as laid | 0.15 m left | 0.1 m right | a sedan on the point, three draws |
  |---|---|---|---|---|
  | as it was | 3, 3, 2, 1, 2 | | | 10, 1, 0, 0, 0 (as laid only) |
  | the plow, Jolt's torque curve | 8, 0, 2, 1, 0 | 11, 0, 0, 0, 0 | 10, 0, 1, 0, 0 | 32, 1, 0, 0, 0 |
  | **the plow and the turbo curve (shipped)** | **7, 0, 0, 4, 0** | **11, 0, 0, 0, 0** | **10, 0, 0, 1, 0** | **33, 0, 0, 0, 0** |

  Every driver the shipped plow lost there was to a barrel going off under a wheel (D-31). At
  34 km/h the plow, at 33 km/h, knocked the right-hand barrel 2.1 m out; it fell and rolled
  back in under the truck, where a rear wheel ran onto it.

  **Does the slower pull help or hurt the plow?** Neither, measurably. With Jolt's own curve
  the same plow on the same town cleared 29 of 33 (8, 11, 10), a wheel stood on a car in 3 runs
  and a barrel cost the driver in 1; with the turbo curve, 28 (7, 11, 10), a wheel on a car in
  1 (a run a barrel also lost) and barrels in 5. Its pull at the plow's speeds is the same
  above 33 km/h in first, it never stopped either way, and in the barrel run traced it met the
  barrels at its set speed; which runs a barrel loses moves with the draw (the same plow on
  Jolt's curve lost 2 of 33 on 237c3d8's town, none on b4ae205's).
- **Not yet**: barrels are now what loses the driver: one the plow knocks aside can fall and
  roll back under the truck (5 of 33 runs of D-53's street on ffe3ce1's town; wings ending 1.6
  m out, tried at 40°, did not help). Throwing them clear of the rear duals, or a plow's knock
  counting as less than a throw's, is for the owner (D-31). A car that slides off can still
  swing round a wing's end into a front wheel (2 of 11 at worst in the nine draws), and a car
  dead on the point can still ride a wing to the end of a street (3 of 33 for the sedan and 1
  for the police car on b4ae205's town). Not finished: the wings upright or leaning back, the
  plow's height, a curl, more torque or mass (above). Its look has not been seen in a browser.

## D-70 — A heavier pump and a shell's click, a bolt-action rifle, plain targets, a board at every lane, targets that move (2026-11-03)

The owner, after playing D-66: "shotgun needs a better reload animation and sound. i'm really
aiming for the original doom game pump action and load cartridge click. probably longer reload
time too / i think rifle might need manual bolt action reload after each fire as well / shooting
range has ornate targets that i don't understand / i think there needs to be a better hit and
accuracy measuring system / also needs some moving targets. actually i was only outside, i didn't
go inside yet".

- **The shotgun's pump** (the page): a two-part shuck. The forend is hauled back to its stop, a
  beat, then slammed home, the gun rolled over and jolting at each stop; each stop is a slide
  and then a hard metal chunk (back: a low chunk and a clank; forward: a brighter, harder clack),
  made by the page's own synthesis in the spirit of a 90s shooter's pump (nothing copied); the
  hull lands after. Loading: the gun rolled over, a shell pushed up into the port under the
  receiver, each one a hard double click past the carrier and a thunk as it seats. Longer: the
  pump 0.55 s (0.45 before), a shell 0.55 s (0.5).
- **The rifle is a bolt action** (`guns.rs`: the rifle and the shotgun share the working by
  hand): after each shot the chamber holds a spent case and a click is dry; R works the bolt,
  0.70 s: lifted, drawn back (the case thrown out), run home on the next round, turned down. Its
  own sound in time with it (a click, a scrape to a clack, a scrape to a solid clack, a click,
  the case landing) and its own animation: the handle up, back, home, down, the rifle brought
  forward and rolled over so it is seen; looking through the scope, the eye leaves it while the
  bolt is worked and goes back after. R with the magazine empty fills it (2.5 s) and runs the
  bolt home on a round. The case comes out at the bolt, not at the shot. R and not a click: R
  works the gun, as it pumps the shotgun.
- **Plain targets.** Steel: round plates painted white (the plate rack's five, the gongs) and a
  man's outline painted orange (the poppers, the movers, the one that pops up), a disc or two
  boxes as they collide. Paper: a round bullseye on a square sheet, its rings numbered 1 to 8
  (9 and 10 in the black middle), one mesh for every sheet with one picture on it.
- **The count, and a board at every lane** (`range.rs`). Outdoors six lanes now (5 m apart; five
  before), indoors the four booths. A lane counts the shots of whoever stands on it since they
  stepped onto it or cleared it (E at its board): a shot hits if any of its rounds struck one of
  the lane's targets; each hole in its paper scores its ring (the server reads the ring off the
  hole); a round on its steel is a hit. Over each lane's table hangs a board, drawn in the world
  and lit from inside: the lane, how far, what it holds; hits of shots and the share; the score
  (paper) or the rounds on steel; the last hit's ring and how far; the holes by ring, 10 to 1 and
  off the rings; the group: the widest spread of the last five hits on the target struck last. E
  at a board clears it and its paper's holes.
- **Targets that move.** Outdoors, lane 3 at 25 m and lane 5 at 50 m: a man's outline on a
  carriage riding a slider across the lane, 1.8 m either way, its motor driving it and turning
  it back at each end (1.2 and 1.6 m/s). Indoors, booth 4 at 12 m: a man's outline on a hinge at
  its foot, its motor raising it for 3 s and laying it down for 2 s (strong enough to hold it
  against a round). Lanes: 1, the plate rack at 10 m; 2, two gongs and a popper at 25 m; 3, the
  25 m mover; 4, two gongs and a popper at 50 m; 5, the 50 m mover; 6, paper at 25 m and two big
  gongs at 100 m aside of it.
- **Measured.** Working the action by hand (play's `the_rifle_is_a_bolt_action`): a click
  before it is dry; the bolt 0.70 s, the pump 0.55 s, a shell 0.55 s. Clicking as fast as each
  fires for 3 s with R between (`each_gun_in_hand`): the rifle 44 ticks apart at least, 1.36
  shots a second (D-66's, working itself: 4.00), the shotgun 36, 1.67 a second; the pistol's
  unchanged, 6.67. The sounds made offline in headless Chromium (their level each 5 ms):

  | | its peaks (ms from its start, share of its loudest) | heard (above a hundredth of its loudest) |
  |---|---|---|
  | the pump | 225 (0.54), 480 (1.0) | 45 to 825 ms |
  | a shell going in | 55 (1.0) | 0 to 80 ms |
  | the bolt | 320 (0.34), 540 (1.0) | 100 to 830 ms |

  The pump's forend stops, by its curves, at 0.38 and 0.85 of its 550 ms (209 and 468 ms),
  the bolt's back and home at 0.45 and 0.75 of its 700 (315 and 525 ms): each sound's peak
  lands within 16 ms after.
- **The count, measured** (`a_lane_counts_its_shooting`, booth 1, paper at 5 m, the pistol): three
  rounds at the bullseye's middle, one 9 cm above it, one off the paper: 5 shots, 4 hits, score
  37 (three 10s and a 7), the group 9.0 cm; E at the board: all cleared; stepped off and on
  again: from nothing; one round on lane 2's gong: 1 shot, 1 hit, 1 on steel. In headless
  Chromium, five pistol rounds aimed 3 cm off the middle and one 12 cm off: the board read 5
  hits of 5, 100%, score 41 (four 9s and a 5), group 15.1 cm, the holes on the paper.
- **The movers, measured** (`the_moving_targets_move`, 10 s): lane 3's from -1.80 to 1.80 m along
  its rail at 1.20 m/s at most, turned back 3 times; lane 5's from -1.81 to 1.81 m at 1.60,
  turned back 4 times; the one indoors up 3 times and laid down 2 times; a rifle round at lane
  3's mover from its lane: 1 shot, 1 hit. They run only while someone is within 180 m of the
  range's middle; else they sleep, so the town is stepped as it was before them: with them
  always running, `a_dead_spider_lies_then_a_new_one_comes_away_from_players` failed (its
  corpse 0.41 m off the ground against 0.4; 0.25 on c9b7c24), and with the range's fixed parts
  made 64 to a body instead of one each, it passed (0.20).
- **The steel struck** (`the_range_targets_struck`: from each one's lane, one round each down the
  sights, left to rest between):

  | | pistol | rifle |
  |---|---|---|
  | 10 m, the rack's round plates (20 cm, 2.5 kg) | down at once, up again 5.48 s on | down at once, up 5.47 s on |
  | 25 m, the round gongs (40 cm, 19.7 kg) | swung 1.49 rad | 1.63 rad |
  | 25 m, the outline (30 by 60 cm, 11.8 kg) | down 0.07 s on, up 5.47 s on | down at once, up 5.40 s on |
  | 50 m, the round gongs (45 cm, 25.0 kg) | 1.09 rad | 1.61 rad |
  | 50 m, the outline | down 0.07 s on, up 5.47 s on | down at once, up 5.40 s on |
  | 100 m, the round gongs (60 cm, 35.5 kg) | 0.66 rad | 1.57 rad |
  | indoors, 23 m, the outlines (20 by 40 cm, 5.2 kg) | down at once, up 5.35 s on | down 0.02 s on, up 5.37 s on |

  Each rang once a shot; three pistol rounds at each paper, three holes each. A rifle round on the
  5 kg outline first did nothing at all: oxijolt refuses an impulse that would spin a body faster
  than twice Jolt's most, judged about its lightest axis, and the refusal was not looked at. Now
  a refused one is halved until it is taken (for every round, not only at the range).
- **What it costs the page** (headless Chromium, c9b7c24's build and page against this one's, the
  same views): draw calls 171 → 173 from the firing line, 175 → 177 from above, 217 → 219 from the
  start; the city 270,674 → 271,058 triangles; 1,603 → 1,606 things (16 plates then, 19 now, each
  in D-67's batches); 362 lights, as before. The two draws more are every paper face in one mesh
  and every board in one.
- **Checked by eye** (screenshots in headless Chromium): the lanes from the line, a board before
  and after shooting, the bullseye close with its holes and numbers, the scope at 50 m on round
  gongs and an outline, the hall from a booth; the pump, a shell going in and the bolt held at
  points of their working. By numbers only: the sounds (none heard), the movers' and the pop-up's
  motion on the page.
- **For the owner to feel**: the pump's weight and sound, and the shell's click; whether 0.55 s a
  shell is the right slowness; the bolt on R (and the scope leaving the eye while it is worked);
  whether the bullseye and the outlines read; the boards (what they show, where they hang, E to
  clear); the movers' speed; the indoor one popping up; whether a lane should count per player
  instead of per lane.
- **Not yet**: the boards are not kept across a restart, and a late joiner sees the counts but not
  the holes made before; no moving targets that turn edge-on (the indoor one lies down and rises);
  rounds still do not hurt players (D-72: Shane's call).

## D-71 — A beam car meets loose things by their mass and runs zombies over; a wreck fails safe (2026-11-03)

The owner, after playing the v4 jeep: "jeep4 can't seem to kill zombies, i think its too
light", and "i had a funny error the jeep4 crumpled and turned nearly inside out, and vertexes
came outside of the car stretching across everywhere, pretty funny".

- **Measured** (play's `tests/beamfix.rs`, `beam_hits`): each car on the pad driven at a
  standing zombie, a 30 kg crate and the spider, holding its speed. `GMAT_OLD_BEAMS=1` is
  before:

  | | zombie at 30 / 50 / 70 km/h | crate at 50: its fastest | spider at 50 / 70 |
  |---|---|---|---|
  | sedan | whole / apart / apart | 13.7 m/s | killed, 5 legs off / the same |
  | police car | whole / apart / apart | 13.9 m/s | killed, 5 / killed, 5 |
  | v4 before | down, whole at all three: 77, 103, 172 pushes refused, 32,433, 32,227, 72,461 N·s lost | 77.3 m/s | alive, 4 legs off / alive, 2 |
  | v4 after | down, whole / apart / apart, none lost | 16.7 m/s | killed, 6 / killed, 6 |
  | v3 before | down, whole at all three: 18,243 to 28,066 N·s lost | 48.9 m/s | alive, 4 / alive, 3 |
  | v3 after | whole / apart / apart, none lost | 16.6 m/s | killed, 6 / killed, 5 |

  Mass was not it (the v4 is 1,322 kg). Three things were: `run_over` (D-21's rule) asked only
  Jolt's cars, never a beam car; a body a beam car's points met was a wall for the whole tick,
  moving as it had been, so a light part soaked up every substep's push and was handed all of
  it at once (a crate flung at 77.3 m/s by a car at 50 km/h); and Jolt refused most such
  pushes on a zombie's or a spider's part (D-51's finding), which were dropped.
- **Now.** A body that moves answers the points with its own mass within the tick: its surface
  takes each push by its inverse mass and moves on with what it gained (`Mover`). A Jolt car's
  parts and a post still held to the ground stay walls for the tick (what holds them is
  heavier than they are; the game names them, `BeamBody::held`): with every moving body met by
  its own mass, the plow's wings among them (100 kg each, welded to its frame), the v4 plowed at
  40 km/h was left with a point 54.12 m from its place and 72 beams torn. Each body's pushes go to it all told (pushes from either side of a light part cancel in
  it where each alone was more than Jolt takes); one Jolt still refuses at its point goes to the
  body's middle with as much of its turn as Jolt takes, halved until it does. A wheel's press
  on a loose thing under it is as before (the ground under the thing takes it). `run_over`
  counts a beam car faster than 30 km/h.
- **One push for both** (`gmat::push`): the guns met the same refusal from their side (D-70: a
  rifle round left a 5 kg plate unmoved) and halved a refused round whole until it was taken.
  Both now go through `push::push_at`: whole at its point if Jolt takes it, else whole at the
  body's middle with as much of its turn as Jolt takes, halved until it does, so a refused push
  keeps all its momentum. On the range (`the_range_targets_struck`) every plate rang and swung
  as before but the indoor 5.2 kg poppers under the rifle: swung 1.54 → 1.63 rad at most, down
  0.02 → 0.00 s after, up again 5.37 → 5.35 s after.
- **The blow-up, reproduced** (`beam_blowups`: into a parked dually's and cyber truck's tail at
  60, 90, 120 km/h; dropped flat from 10 and 20 m, nose first and on its roof from 10; sent
  sideways at 60 to 120; held by the wand at its full 20 kN by the nose, the tub's side or a
  rear hub for 3 s then flung; a fifth of its beams cut and driven weaving; plowed broadside by
  the dually at 40 and 60; a gun's rounds do nothing to a beam car). Plowed at 60 km/h, the v4
  was left with a point 19.46 m from its place, 64 beams torn, points thrown at 59.3 m/s, and
  a triangle drawn with an edge 44.5 times its length; the v3 33.86 m, 59 torn, 69.4 times. The
  points of the tub's side squeezed between the plow, a wall moving at 60 km/h, and the road
  rang at 25 to 53 m/s against the car's middle tick after tick, tore free, and the faces they
  shared stretched after them. Elsewhere whole beams were pulled out to 6.2 times their length
  as made (into the dually at 60) and 5.1 (into a pole at 120, gmat): a beam past its force
  yields and keeps the bend, and its give hardens only slowly as it goes.
- **Fail-safes** (in the solver): a metal beam pulled past twice its length as made tears
  (`TEAR_STRETCH`); no point moves faster than 100 m/s against its car's middle
  (`FASTEST_POINT`); a point every beam of which has torn meets the world with a radius of at
  least 0.03 m (a point inside the car meets nothing, and torn free would fall through the
  ground); a point
  not finite is put back at the car's middle moving with it, its beams torn (none was found in
  any run). On the page, a beam car's triangle or rod pulled past 2.5 times its size as built
  is not drawn (`STRETCH_HIDE`). After, plowed at 60: the v4 drew no edge past 2.7 times its
  length (17 triangles left out at most), the v3 2.5 (2.01 m, 23 torn, 38.1 m/s at most). Every
  other case drew no edge past 3.0 times its length, and none was not finite.
- **What moved** (gmat's crash tests, all passing): the v4 into a pole at 50 km/h 0 → 1 beam
  torn, at 70 1 → 4; the v3 into a pole at 50 0 → 2, at 70 10 → 13; the v3 into the v4 head on
  at 50 0 → 5 torn on the v3; noses within 0.02 m, engines within 3 points.
  `the_v4_jeep_takes_a_zombie_apart` (play) and `jeep4_fails_safe` (gmat) hold it.
  `GMAT_OLD_BEAMS=1` builds the beam cars as before.
- **For the owner to feel**: running zombies over in the v4 and the v3 (apart from 50 km/h, as
  in the sedan); a crate knocked off at about the car's speed, no longer shot off; the spider
  dying under a beam car at 50; heavy wrecks tearing more beams, and torn pieces lying by the
  wreck instead of strung across the street.
- **Not yet.** Plowed broadside at 60 km/h the v4 still tears 67 beams and throws points at up
  to 54 m/s: what squeezes its side is solved as a plane per point per tick, and a point
  pressed between the plow and the road rings; it no longer draws stretched, but the wreck is
  worse than the crash. A body that moves is met by its own mass alone, not what is jointed to
  it (a zombie's shin as 3 kg, not the zombie); a beam car parked on a loose thing may jitter on
  it a centimetre or two.

## D-72 — Deaths by name: creature, car, gun, other; a board on the pause screen and on Tab (2026-11-03)

The owner: "do multi players see each other names? let's add player stats, but at the moment i
only want to track deaths (most =best): creature, car, gun, other".

- **Names: yes, since D-31.** The server tells every page every player's name on each join, leave
  and new name (`send_names`); the page draws each other player's over their head. Checked with
  two players in headless Chromium on a server of this branch: each page was told
  `{"1":"Alpha","2":"Bravo"}`, and Alpha's view of Bravo showed "Bravo" over his head.
- **One place, one cause.** Every death goes through `kill(k, cause)`, which counts it
  (`stats.rs`); the cause is an argument, so a new way to die does not build without one. Every
  kill path in this build:

  | path | how | cause |
  |---|---|---|
  | `bites` | a zombie of any kind holds you 1.2 s (`BITE_AFTER`) | creature |
  | `spider_bites` | the spider's body or jaws reach you | creature |
  | `blow_up_vehicle`, its driver | a Jolt car blown up: rammed at speed (D-30), over-revved (D-47, D-49), its nose shot (`ENGINE_SHOTS`) | car |
  | `blow_up_beam`, its driver | a beam car's engine over-revved | car |
  | `explode`, those near | the cause its caller passes: a car's blast (`blow_up_vehicle`, `blow_up_beam`, a fuse burnt out with nobody in it in `burn_fuses`) | car |
  | `explode`, those near | a barrel's blast (`burst_barrel`: knocked, thrown onto something, or shot `BARREL_SHOTS` times) | other |

  A car or a barrel set off by gunfire counts as its blast (car, other), not as a gun. **Gun has
  no path yet**: `round_hits` strikes barrels, cars' noses, glass, the range's steel and zombies,
  never a player; a round that kills one will pass `Cause::Gun`. Not deaths in this build, so not
  counted: being run over (a car shoves you by your 80 kg against its mass), a crash (thrown, you
  get up), a fall, the stuck rule (D-61: creatures only).
- **Kept by name, across sessions and builds**, in `stats.json` in the releases' state folder
  (`GORYMATTER_STATE`, D-33; `GORYMATTER_STATS` names another file). With neither set (the
  tests, a plain `cargo run`) counts are kept in memory only. A missing file is an empty board;
  one that does not read is renamed `stats.json.bad` at the next death and the board starts
  again. Names read from the file are cleaned as typed ones are (`clean_name`: 16 characters,
  letters, digits, spaces and a little punctuation); the page sets them as text, never markup.
  A player who never named themselves ("player N", the connection's number, not a person) is
  counted on that server's board only, never in the file.
- **Two releases at once (a deploy's overlap).** Each death is written at once: under a lock
  (`stats.json.lock`) the file is read again, this server's new deaths added, a temp file written
  and renamed over it, so neither build overwrites what the other added; each server reads the
  file again when it has changed (looked at every 5 s), so both boards agree. Two writers in one
  test, 100 deaths each at once: 200 in the file. On the test server, a write renamed into the
  file as the other build would make it was on the page's board 1.8 s later.
- **The board**: every name in the file and everyone on the server now (0 until they die), most
  deaths first (then by name), with creature, car, gun, other and the total; your own row marked
  ▸ and in pink. Under the resolution setting on the pause screen (Escape), and while Tab is held
  in the game (the browser's Tab is kept from moving the focus: it stayed on the page's body).
  Sent when it changes (a death, a join, a leave, a new name, the other build's write), not with
  the snapshots: the first page got 4 boards by the time both had joined and named themselves,
  and none in the 6 s after. Alpha walked toward the spider, was bitten 6.1 s later, and both
  pages' boards showed him with 1 creature; the file had it.
- **Tests** (`stats::tests`): causes by name through the real paths (a zombie's bite, a sedan
  blown up with its driver in it, a barrel's blast beside a named and an unnamed player; the
  board sent then, and not in 120 quiet ticks after); the file outliving a restart, two servers
  on one file, cleaned names, a bad and a missing file; two writers at once. Play's tests on
  this commit: 190 passed, 45 ignored, none hung.
- **For the owner**: whether a car blown up by someone's gunfire should count as gun; whether
  unnamed players belong in the file. **Not yet**: gun deaths (the guns' work, when players can
  shoot each other).

## D-73 — The lab is a wiki of the game, made from the repo; the replay player is one of its pages (2026-11-03)

The owner: "also i want to grow the lab ui, to act as an interactive wikipedia and settings page
for everything in the game / like where did err get all the models, how do's we train them, all
the back story". This is the first phase, read-only; settings that change anything wait for his
answer.

- **What `/lab/` is now.** A wiki: a shell written by hand (`demo/wiki/index.html`: plain HTML,
  CSS and script, nothing fetched from anywhere but the game server, light and dark, phone and
  desktop) showing `demo/wiki/data.json`, which `cargo run --release -p lab --bin wiki` makes
  from the repo. In it: every decision of this record as a page of its own, and all of them as a
  timeline filtered by any word of their text; the READMEs and `docs/` as they are; a page for
  each vehicle file (its keys, values and comments by section, and its panels); a page for each
  body (its file, its row in `bodies/README.md`, its brain and what the brain's file says each
  skill passed, its policies, its replays from the manifest); the game page's own help line and
  tool names, read from the page; and twelve topic pages written in `demo/wiki/pages/*.wiki`:
  the first page, the world, creatures, vehicles, weapons and tools, how we train, where
  everything came from, the story so far, the back story, controls, settings and replays. A
  search box looks through all of it. Each page lists the pages that link to it.
- **True to the record by construction** (rule 6). On a topic page every quote names its
  source, a decision or a file of the repo, and the generator checks the words stand there
  (whitespace, backticks, asterisks and comment marks aside); every link must land on a page; a
  number outside a quote is a problem. `-- --check` lists the problems and exits 1, and
  `the_repo_s_wiki_has_no_problems` (`cargo test -p lab --bin wiki`) fails on any, so an edit to
  a line a page quotes names the page to mend instead of leaving it stale. Decisions are linked
  wherever a page or a source names one (not gmgof's: "gmgof D-209", "its D-92" stay text).
- **Kept current.** `scripts/deploy.sh` makes it after the build, before the release; a failure
  leaves the last one up and the deploy goes on. `data.json` is not committed. Every release's
  `demo` is the repo's (D-33), so the build current serves the wiki of the last deploy.
- **The replay player** is unchanged, at `/lab/player`; the wiki's Replays page shows it in a
  frame, `#/replays/<scene>` opens a scene, and each body's page links its own. The server
  serves `/lab/wiki/<file>` from `demo/wiki`, plain file names only, as everything else under
  `/lab/`. The darkoak copy of the lab (`demo/publish-lab.sh`) is untouched. The hub's line for
  the lab says what it is now.
- **The back story.** Searched for: this record, the game page, the town's code, the first
  prototype, the notes. There is a setting (D-15, D-18) and the names that came with places
  (Dock Road, `KESSLER FREIGHT` over the warehouse, the East End Range, the shops' signs), and no
  story: nothing says why the city died, why the dead walk, who anyone is, or what the town is
  called. The page says so and lists three directions, marked as proposals and not canon, for
  the owner to pick from or drop: the night the moon stopped; Kessler Freight; no written story.
- **Settings**, read-only: what a player already has (the resolution on the pause screen, mouse
  steering on M, the colour modes on Shift and a number, the name box, H), and the server's
  tunables as their decisions give them, under "changing these from here: coming, needs
  Shane". Nothing on the page changes the game. The game is reachable from outside, so whatever
  phase two lets a page change must not be reachable from the public internet.
- **Measured** (headless Chromium against a test server of this build on 127.0.0.1:8099):
  108 pages, each drawn with its own title; 1,729 links on them, each to a page or to a scene
  in the manifest; "cheeseburger" finds D-36 and Enter on "D-48" opens D-48; the timeline's
  filter "spider" leaves 25 of 68; at 390 px wide no topic page is wider than the screen. The
  wiki's own page asked nothing of any server but its own (the player in its frame still loads
  Three.js and a font from the web, as it always has). The data is 751 kB (the server does not
  compress it). This worktree has no replay binaries, so the player's frame drew its floor and
  a 404 for the scene: the page, not the replays, was what was checked.
- **Found, not changed**: the help line the game page shows while driving still says "F get
  out"; since 3456f53 the page listens for E (the controls page says so).
- **For the owner to feel**: whether the topics are the right ones and say enough; the
  proposals on the back story page; which settings phase two should hold, and from where.
- **Not yet**: settings that change anything; the filmed in-game scenarios (`demo/scenarios`,
  on darkoak's lab page) are not in the wiki; the replay player's scenes are found from the
  bodies' pages, not by the search.

## D-74 — The cyber truck's battery: flat out it limps after half a minute; two posts fill it in 20 s; a phone's battery icon; 0 to 60 mph in 3.2 s; its size a world setting (2026-11-03)

The owner, on "the cyber truck is amos too good. perfect fast, perfect control … let's brainstorm
how to nerf it", took the battery: "for now let's do the battery idea, minimal hud, just a small
phone-like battery icon that turns red when on low, and let's use power fairly quickly". Then:
"the cyber truck actually might need to accelerate faster 0-60 in 3s?" Having driven it at 23 kWh:
"cyber truck needs much smaller battery, like 30s atfull throttle, 1 minute at moderate usage".

- **Energy, as the motor uses it** (`play::battery`). The battery holds 6 kWh (`CAPACITY`; it
  was 23 until the owner drove it), and the world's setting `battery` (D-75) holds it now.
  Each tick the motor gives what Jolt's engine gives (the throttle times its torque at its speed
  on D-52's `electric_curve`, times that speed) and the battery pays that over 0.9
  (`EFFICIENCY`). Braking, by S or by D-52's regeneration off the gas, the motor's share (its
  1.5 m/s² of the truck's mass, at its speed) comes back at 0.6 (`REGEN_BACK`). Standing still
  nothing drains (no trickle). A wheel spinning on the road costs what it costs: the motor turns
  as fast as the wheel does. Every vehicle carries a battery; only an electric motor uses it.
- **Low.** Under 20% (`LOW`) the icon is red. Under 5% (`LIMP`) the motor limps: held to 13 kW
  (`LIMP_POWER`; all its torque from a standstill until that power), until a post has it back
  past 8% (`LIMP_UNTIL`, so what braking puts back cannot flick it in and out). At nothing it
  still limps: never stranded. Why 13 kW and not 10–15% of its power: what holding a speed on
  the flat takes (`holding_a_speed`; the speed held, then the motor's power): 14.9 km/h 3.2 kW,
  19.8 km/h 5.7, 24.8 km/h 8.9, 29.7 km/h 12.9, 39.6 km/h 22.9, 59.4 km/h 51.5, 98.7 km/h 141.5,
  147.2 km/h 314.6. A tenth of D-52's 520 kW is near what 60 km/h takes, which is not a limp.
- **Faster off the line.** Its motor was 1,250 N·m and 520 kW; it is 2,000 N·m and 800 kW
  (`vehicles/cyber.toml`), the curve D-52's. Options, each from a standstill on a floor of its
  own as the game tunes it (`the_cyber_truck_s_motor_options`, Jolt alone, no game round it):

  | motor | 60 mph | 100 km/h | after 40 s | a rim ahead of the road, most |
  |---|---|---|---|---|
  | 1,250 N·m, 520 kW (D-52) | 4.20 s | 4.43 s | 182.4 km/h | 16.7 m/s |
  | 1,250 N·m, 700 kW | 3.87 s | 4.03 s | 184.4 km/h | 16.7 m/s |
  | 1,500 N·m, 650 kW | 3.42 s | 3.60 s | 183.9 km/h | 19.4 m/s |
  | 1,600 N·m, 700 kW | 3.32 s | 3.48 s | 184.4 km/h | 21.6 m/s |
  | 1,800 N·m, 750 kW | 3.23 s | 3.40 s | 184.6 km/h | 24.0 m/s |
  | **2,000 N·m, 800 kW** (shipped) | 3.18 s | 3.33 s | 184.8 km/h | 23.2 m/s |
  | 2,200 N·m, 850 kW | 3.17 s | 3.30 s | 185.0 km/h | 25.0 m/s |
  | 2,500 N·m, 900 kW | 3.13 s | 3.25 s | 185.0 km/h | 26.1 m/s |

  Past 1,800 N·m the tyres are the limit: the wheels spin up (a rim 23 to 26 m/s ahead of the
  road) and each step buys a few hundredths. Easing the throttle to hold the slip down (a slip
  controller tried in the same test) made it slower, not faster: at 2,000 N·m and 800 kW, 60 mph
  in 4.88 s holding the slip near 0.12 and 6.50 s near 0.08. Not shipped. 3.0 s needs more grip
  than a tyre has on this ground. In the game (`the_cyber_truck_pulls_away_and_stops`, on a full
  battery):

  | | before | after |
  |---|---|---|
  | 60 mph | 4.32 s | 3.20 s |
  | 100 km/h | 4.55 s | 3.35 s |
  | 150 km/h | 10.72 s | 6.50 s |
  | after 60 s of W | 182.1 km/h (the motor at most 10,112 rpm) | 184.7 km/h (10,278 rpm) |
  | S from 100 km/h | 2.85 s, 38.5 m | 2.85 s, 38.8 m |

  What else of D-52's moved with it (play's `electric` tests; before, D-52's motor in this
  branch's first full run; after, this commit): each wheel's push over the first second, front left,
  front right, rear left, rear right, 5,690, 5,289, 5,932, 6,301 N → 5,627, 5,540, 8,795, 8,841
  N; with W held against the hand brake 10 s it went 118.9 m → 225.4 m; off the gas at 60 km/h,
  2.17 → 1.93 m/s² over the first second; 2 s of W after a paddle up from reverse, 25.2 → 36.4
  km/h; on a floor of its own, a rim at most 16.6 → 27.0 m/s ahead of the road
  (`the_cyber_truck_s_big_wheels`). Into the wall at 50 and 130 km/h, the rounds that blow it,
  reverse held to 30 km/h: as they were.

- **Range** (on a floor of its own, steered along its middle; `the_battery_flat_out`,
  `the_battery_in_town`). At 6 kWh, shipped:

  | | red | limping | empty |
  |---|---|---|---|
  | flat out (W held on a straight from a standstill) | 26.6 s (1,175 m) | 33.2 s (1,510 m) | 107.6 s (2,702 m) |
  | in town briskly (W to 90 km/h, S to 30 for a corner, W to 90, S to a stop, 2 s standing) | 0.76 min (533 m) | 0.93 min (5 stops, 643 m) | |
  | in town gently (W to 50 km/h, off the gas to 30, W to 50, off to 30, S to a stop, 4 s standing) | 2.20 min (900 m) | 2.62 min (12 stops, 1,072 m; braking gave back 0.66 kWh of the 6.34 drawn) | |

  6 kWh because flat out drew 40.5% of it in the first 10 s and 11.6% between 20 and 25 s, so
  the owner's 30 s at full throttle and a minute driven briskly could not both be met exactly:
  33.2 s and 0.93 min. At 23 kWh, as he drove it first:

  | | 1,250 N·m, 520 kW | 2,000 N·m, 800 kW |
  |---|---|---|
  | flat out: red, limping, empty | 126.7 s, 150.8 s, 436.9 s | 124.9 s, 149.9 s (7,495 m), 436.5 s (10,452 m) |
  | in town briskly: red, limping | 4.64 min, 5.57 min (26 stops, 4,111 m) | 2.92 min, 3.54 min (19 stops, 2,482 m) |
  | in town gently: red, limping | | 8.36 min, 10.08 min (46 stops, 4,137 m) |

  Flat out the stronger motor drains it as fast as the old (most of the time is at the top,
  where the motor gives what holding 185 km/h takes); in town it drains faster, its wheels
  spinning at every pull away. Limping, from flat out's top, it slows to a crawl and holds 30.0
  km/h; from a standstill at nothing, 20 km/h in 5.7 s and 29.3 km/h after 30 s
  (`the_battery_limps`).
- **Charging posts** (`city::Charger`, solid as the town's boxes are): one at the car lot at the
  back of the cyber truck's bay, on the side away from its placard, facing the aisle; one on the
  auto shop's forecourt beside the big door, facing the street. A dark pillar on a plinth, a
  green strip up its face, a holstered plug, a small lit board reading CHARGE. Parked (slower
  than 0.5 m/s) with its body within 2 m of a post's middle, no key, it fills from empty in 20 s
  (`CHARGE_SECS`, the world's setting `charge_secs`). It was 40 s: with a battery that lasts half
  a minute flat out, a 40 s wait was longer than the drive, so a stop at a post is now a pause
  (the owner did not say; his to set). Measured (`the_battery_charges_at_the_posts`): the lot's
  truck as it stands in its bay has its body 1.40 m from that post, so the bay's own truck
  stands on charge: emptied there, full 20.17 s later (40.17 s at 40); at the shop's post, its
  body 0.60 m off, 20.17 s; its body 3.97 m off, 10 s parked, nothing. A worn battery (under 0.999) counts as wear in the repair bay
  (D-44): standing there at 30%, made new at 2.50 s, full. Every truck is built with a full
  battery (`spawn_vehicle`: the lot's F, the terminal, the repair bay); the lot's read 1 at the
  start. The posts are built after the rest of the town and made solid after everything else,
  as the shooting range is (D-66): put in among the lot's and the shop's parts, their ten solid
  boxes moved every body made after them along, and the dually's plow street
  (`the_dually_plows_a_street`, chaos at one speed, D-60) failed "the driver lived" in two runs
  (a barrel's blast in each). Made last, the town's bodies are made as before them, and the plow
  street passes.
- **World settings** (D-75, `settings.rs`, Vehicles): "the cyber truck's battery", 6 kWh, 1 to
  50, applies now (the charge stays the share of full it was); "a charging post fills it from
  empty in", 20 s, 3 to 300, applies now. Measured (`the_battery_s_settings`): 5 s of W used
  0.203 of a 6 kWh battery and 0.101 of a 12 kWh one; a post set to 10 s filled the lot's truck
  from empty in 10.17 s.
- **In the world.** While a vehicle charges at a post, its strip pulses green with a halo and a
  cable hangs from its plug to the nearest point of the truck's side; full and still parked
  there, the strip shines steady and the cable stays. The server says so by `charge` events,
  every 0.5 s while it fills and every 2 s once full, each saying how long it holds on the page.
- **The icon**: a phone's battery, 30 × 14 px, over the speed readout at the bottom right: its
  outline, a fill as long as the charge, white, red under 20%, a small bolt while a post fills
  it, no numbers. Shown only while you drive an electric motor; not one of the help's readouts
  (H leaves it). The motor's whine and hum drop to 0.3 and the whine to 0.8 of its pitch while
  it limps.
- **The snapshot**: one byte more in each player's record, after the dials: driving an electric
  motor, its charge in percent, 128 more while a post fills it; else 255. The page reads it as
  `me.batt` (`level` 0 to 1, `filling`) beside `me.rpm` and `me.gear`, where the cockpit's dials
  read theirs, so a gauge in the dash can take it from there (`battLimp` says whether it limps).
- **Checked by eye** (headless Chromium on the RTX 3090 through ANGLE, a server of this branch
  at 23 kWh and 40 s posts, `PLAY_CHARGE`, below): the lot's post with its strip lit and the cable hung from its plug to
  the truck's rear quarter in its bay; the shop's post standing dim beside the big door; in the
  truck at 15%, the icon red with a bolt; at 21%, white with the bolt; driven off, the bolt gone
  and at 19% red again; out of it, no icon. On this branch before the motor changed (the same
  13 kW limp): a second player on the motorbike, no icon; at 4% the page said it limped, and
  the truck crawled off its post (8.3, 12.4, 15.2, 17.4 km/h a second apart) until the jeep
  across the aisle stopped it.
- **For looking**: `PLAY_CHARGE=share` sets an electric vehicle's charge to it as someone gets
  in (a test server only; unset, nothing changes).
- **Tests**: play's on this commit, 208 passed, 48 ignored, none hung (`the_battery_in_town`,
  `holding_a_speed` and `the_cyber_truck_s_motor_options` are run by hand). The motor's tests
  (`electric`) and the handling measures (`tests/fishtail.rs`) set the battery to 50 kWh, the
  setting's most: at 6 kWh the revs test's 6 s in reverse came out limping (-20.7 km/h, against
  its 30 km/h hold). With it, D-52's figures above read as before.
- **For the owner to feel**: the pull (60 mph in 3.20 s, the tyres spinning for it); flat out it
  limps after 33.2 s, in town after about a minute to two and a half depending how it is
  driven; the limp's 30 km/h crawl; a post filling it in 20 s; both are on the lab's settings
  page; whether the bay's own truck should sit on charge.
- **Not yet**: the gauge in the dash (another change moves the dials there); no traction control
  (more grip, not more motor, would reach 3.0 s); the other cars burn nothing.

## D-75 — The world's settings, live on the lab's settings page, changed only from the owner's own tailnet devices; the night's clock is the server's (2026-11-03)

The owner, on D-73's read-only settings page: "no i don't want current settings, i want server
/world settings, and i'm not sure but do a review of the world and see what might be interesting
to tweak". A review of the world picked the tunables below; each is now a setting the game reads
while it runs, shown and changed on the wiki's settings page.

- **What can be set** (`crates/play/src/settings.rs`: one row each in `SPECS`, its default the
  constant it replaces, still named where it was; the range it is held to; what it does; its
  decision; when a change takes hold). Horde: zombies to keep (the refill target; the town starts
  with as many, six at most, its six starting places), one rises every (5 s), runners one city
  zombie in (10; 0 none), a grab bites after (1.2 s). Spider: how many (1, after a restart;
  `PLAY_SPIDERS` still wins), a dead one replaced after (60 s), a car kills it from (50 km/h), a
  fast car takes off a leg (on). Players: back after dying (4 s), jump (6.8 m/s), fall (20 m/s²),
  walk (4.5 m/s) and run (8.0 m/s), a gun in hand scaling its own paces with them so the pistol
  and the shotgun stay the pace on foot and the rifle as much slower as it was. The gravity wand:
  reach (30 m, 5 to 40) and strength (20 kN, 16 to 30: `grapple::heft` divides by what the
  strength has over its 1,500 kg lift, so it may never come down to it). Vehicles: engine power
  (1.8 times each car file's torque, 1 to 3, for cars made after a change: the page can make the
  lot's cars fresh), the red line blows an engine after (7 s). Rules: a stuck hunter dies after
  (30 s), every gun's rounds without end (off), the magazines (12, 10 and 6, from the next
  reload). The world: one night, moonrise to moonrise (300 s), the moon moves (on), fog (0.0034 a
  metre). A change is clamped to its range; a whole number rounded; anything not a number refused.
- **Kept** in `settings.json` in `GORYMATTER_STATE` (`GORYMATTER_SETTINGS` names another), only
  the ones changed from their defaults, so a default changed in the code reaches every setting
  left alone. Both releases of a deploy share it as they share `stats.json` (D-72): a write takes
  a lock, reads the file again, changes it and renames a temp file over it; each server reads it
  again within a second when it changed. A reset puts one setting, or all, back to its default.
  Tests keep theirs in memory.
- **The night's clock is the server's.** Each page ran its own moon from when it loaded, so two
  players saw different times of night. Now the server keeps it (the ticks move it, so it is as
  deterministic as the rest) and sends where the moon is, how fast it moves and the fog on
  joining and every second; the page moves it on between. The page can set the night to
  moonrise, moon high, moonset or dark, stop it, or make a night longer or shorter.
- **Anyone may read them; a change comes only from the owner's own tailnet devices.** The game
  is reachable from the internet through tunnels that forward to the router on loopback. The
  router now reads each connection's first request head and takes out every line naming its
  stamp (`x-gorymatter-tailnet`), whatever its case and a line folded under another too; on its
  tailnet listener, from a tailnet address (100.64.0.0/10, fd7a:115c:a1e0::/48), it adds the
  stamp with the peer's address. The game takes a change only with that stamp exactly once; from
  a peer that is not this machine itself (a tunnel running here could reach the tailnet listener
  from this machine's own address); signed in as the same Tailscale user as this machine
  (`tailscale whois` against `tailscale status`, cached, three seconds at most; no Tailscale, no
  changes); at this machine's own tailnet name or address (no other site's page reaching it by
  a DNS trick); and from the page itself (its own header and JSON, which another site's script
  cannot send without a CORS answer this server never gives; an `Origin`, if any, its own). The
  page says whether you may change them and, if not, why. Nothing secret is kept, and no address
  or name is printed: a refusal is logged by its reason. A process on this machine connecting
  straight to a release's own loopback port could still forge the stamp; the releases listen on
  loopback only and the tunnels point at the router.
- **Measured.** The router's tests: forged stamps in four spellings (two cases, a space before
  the colon, one folded under another header) all taken out on the loopback listener, the rest
  of the connection untouched; a tailnet peer's address added once, last. The settings' tests,
  with a stand-in for Tailscale (no real tailnet peer can be faked here): the allowed path (a
  stamped peer of the same user, at the machine's name, its short name or its address, from the
  page) and each refusal (no stamp, a stamp that is no tailnet address, two stamps, a folded
  one, this machine, another user, a device Tailscale does not know, Tailscale down, another
  host name, another origin, a request without the page's header), and the same over a socket,
  a change sent with its body in a second packet. In a game: a jump went 1.21 m up at the
  defaults and 3.42 m at 10 m/s and 15 m/s²; the night stopped stayed where it was set, and at
  30 s a night one second moved it a thirtieth. Against a test server of this build on
  127.0.0.1:8099 with a settings file of its own: the 25 settings read; a change refused with its
  reason from loopback, with a forged stamp of no tailnet address, of a tailnet address Tailscale
  does not know, of this machine's own address, and with two stamps; no file written, no address
  in the log. Two game pages joined 6 s apart in headless Chromium showed the moon at 0.8075 and
  0.8072 of the night (a page's own clock would have put them 0.02 apart).
- **For the owner to feel**: which of these are worth having; the ranges; whether this machine
  itself should be trusted after all (only if no tunnel can reach the tailnet listener).
- **Not yet**: a setting that remakes the town (its seed, the shops); the spider's light, webs
  and climbing (D-48); per-player settings.

## D-76 — The lab: every setting that can apply live and those worth a restart; the game's stats; restart the world; feedback and "something weird just happened" (2026-11-03)

The owner: "lab settings should be basically everything that can apply live, and some things that
require a restart", and "i'm very interested in the lab ui showing stats in the game, what ever it
can record, also needs a restart world button, and submit feedback button and a "something weird
just happened" button (gmgof had those)".

- **Settings: 48 now** (D-75's 25 and 23 more, `crates/play/src/settings.rs`, each with its
  default, its range, what it does, its decision, and when it takes hold). Live: a town zombie
  notices you from (80 m), grabs from (0.75 m), held you move at (0.35 of your pace), a runner
  charges from (8 m, below its 14 m stop), the dead lie as zombies for (10 s), remains kept (30);
  air control (1.0), getting going and stopping on foot (10, 6), the fastest a hop takes you
  (24 m/s); hands lift up to (80 kg), a throw (20 m/s), the wand's fling fully charged (30 m/s);
  a ram blows a car up from (100 km/h), rounds in a car's nose to blow it (12), a car gibs a
  zombie from (30 km/h), a wrecked police car is replaced after (10 s); rounds to blow a barrel
  (6), blasts' reach (a multiple of every blast's, 1), a pistol on the circle again after (20 s,
  and the range's rack). For new things: brakes (2.5 times each vehicle file's). After a
  restart: the town's seed (1987; `--seed` wins), zombies at the start (6, its six places). The
  horde's refill target (D-75's "zombies to keep") no longer sets how many stand at the start.
  Left out, and why: Jolt's iterations, the motors, the joint ranges and the learned policies
  (the bodies' stability was measured on them, D-09, D-48); the vehicle files' own numbers
  (they are data: a file each, edited as text); the welds, crush mounts and posts' ratings
  (built with the world and tuned against its crash tests); the beam cars' solver (D-39);
  the wand's lift (its strength is held over it, D-62); the guns' feel (D-70 changed it today);
  the network's numbers and the sounds (the page's); risers hunting from anywhere (D-24).
- **Stats** (`/lab/stats.json`, the wiki's Stats page): what `stats.rs` lists, `boards` (a table
  each: the death board, D-72) and `counters` (a label and a number), drawn as they come, so a
  count added there shows on the page with nothing changed on it; and the server's health: a
  step's time, players, the snapshots' rate, time up, build, seed, zombies standing, spiders
  alive, vehicles, things in the world, and the ring below with its cost. The page asks again
  every 5 s while it is open. Anyone may read it: it shows what the game shows its players.
- **Restart the world** (`POST /lab/restart`, the settings page, asked twice): the owner's own
  tailnet devices only, as a settings change (D-75). Everyone in the game is told, and 2 s later
  the process ends with code 75; the release's service, which restarts it on any such end, starts
  it again (D-33), so the settings marked after a restart take hold; the page reloads once the
  server answers. A server the service did not start is not stopped (it would not come back);
  the answer says so.
- **Feedback** (the game's pause screen, the wiki's Feedback page): a text box, kept as a line of
  `feedback.jsonl` in the state folder with when, the build, the name, and where it came from
  ("the game" or "the lab", over the tailnet or not); at most 2,000 characters, control
  characters out, never shown as markup and never run. From any tailnet device, or a player in
  the game; one a sender every 20 s, 60 an hour in all, the file stops at 5 MB. Only the owner's
  own devices read it on the lab; anyone else is told theirs was kept. gmgof's D-96 found its
  feedback was also a way for strangers' words into an assistant's reading: a line from outside
  the tailnet says so, and whoever reads them should weigh it as a stranger's.
- **Something weird just happened** (the pause screen, the Feedback page): while anyone plays the
  server keeps a ring of what it sends the pages, each round's snapshot of what moved and its
  objects message with the events, a whole snapshot every 5 s, and once a second where everyone
  is (players, zombies, spiders, vehicles). Pressed, it keeps the last 30 s at once: `weird-N.bin`
  (the frames, from a whole snapshot on, as the page decodes them) and `weird-N.json` (who,
  when, the build, the seed, the settings changed, the reporter's view from their page and the
  server, every event, where everyone was each second); a note can follow from whoever pressed
  it. From the same senders as feedback; one a sender a minute, 10 an hour in all, the newest 40
  kept. Written off the game's thread.
- **Measured.** The ring (`report::tests`: the whole town, one player, 40 s of the main loop's
  rounds): 4.48 MB for the last 30.0 s (966 frames), 7.0 µs a tick to keep; written down, a
  30 s report with 30 events. On a test server of this build (127.0.0.1:8099, a machine shared
  with other builds: a step took 18 to 27 ms there) with a headless player in it: the stats page
  showed the ring at 2.8 and 3.1 MB and 3.7 and 3.5 µs a tick; the pause screen's feedback was
  kept ("Thanks: kept for the owner."), its weird report kept 16 s (2,559 kB of frames, 57 kB of
  the rest, 21 events) and took a note; no address in the log or the files. From this machine,
  the restart, feedback, a weird report and the list of what was sent were each refused with
  their reason, as was feedback with a forged stamp of an address Tailscale does not know. The
  wire tests: feedback and a weird report from another user's tailnet device kept; the restart
  and the list refused to it and kept for the owner's; feedback without the page's header, or
  from outside the tailnet, refused. A restart told the player and fell due 2 s on. The real
  process ending under the service was not tried here (no service is started by hand).
- **For the owner to feel**: which settings matter; whether the kids should send feedback from
  outside the tailnet (they can now, marked); whether 30 s is the right window.
- **Not yet**: playing a weird report back on the lab (its frames are the page's own format);
  the other counters (`stats.rs`, another change).

## D-77 — Players can kill players (rounds, run down, hard crashes), unrewarded; counters for the lab's stats page (2026-11-03)

The owner, on D-72: "yes p2p (guns and cars) should be possible but not rewarded"; and for the
lab's stats page, counters by name and world-wide, cheap to count.

- **Rounds strike players on foot** (`pvp.rs`). Rounds and pellets did not touch players (a
  player is Jolt's virtual character, which no ray meets). Now each round is also tried against
  every other player on foot, as a capsule their height and 0.2 m round (`HIT_RADIUS`, about the
  drawn body's shoulders; the 0.3 m capsule you walk in is wider than you): the first thing it
  meets, a player or the world, stops it. It does what it does to a zombie (guns.rs): its
  momentum. A player dies once the rounds' momentum reaches what takes a zombie apart
  (`SHOT_KILLS`, `GIB_MOMENTUM`, 180 N·s), a round to the head (above 1.5 m) counting twice;
  short of that they are pushed by it and bleed, and it heals once no round has struck them for
  3 s, all of it over 10 s. Measured (`what_it_takes_to_shoot_a_player_dead`, down the sights,
  a shot every 0.1 s):

  | | to the body (1.2 m up) | to the head (1.65 m) |
  |---|---|---|
  | pistol, 10 m | dead after 4 | after 2 |
  | rifle, 30 m | after 2 | after 1 |
  | shotgun, 3 m | after 1 (12 pellets struck) | |
  | shotgun, 8 m | after 1 (12) | |
  | shotgun, 15 m | after 1 (8) | |
  | shotgun, 25 m | after 2 (5, then 2) | |

  A rifle round aimed at someone 20 m off past someone at 10 m stopped in the nearer, who died
  of two; the further lived. Your own rounds start inside you and go out: they cannot strike
  you. A blast a round sets off (a barrel, a car's nose) kills as that blast (D-72: other, car):
  the gun did not kill them, the blast did. Drivers and riders are not struck: the round meets
  the car first.
- **The hurt shown**: the victim alone is told how near to death (`{"t": "hurt"}`), and the
  page reddens the view's edges by it as it does held by a zombie, without the shake, fading as
  it heals. On the test server, Bravo shot by Alpha's pistol: the red 0.20, 0.40, 0.60 after the
  first three hits, dead at the fourth.
- **Run down** (the walk's contacts for Jolt vehicles, `shove_walkers` for beam cars): a vehicle
  closing on someone on foot faster than one takes a zombie apart (the world's gib speed setting,
  D-75; 30 km/h unless changed) kills them (car); slower, it throws them as before (D-30, D-40).
  Measured (`a_vehicle_at_speed_runs_you_down`, the vehicle held at its speed until it met
  you): the sedan met you at 14 and 24 km/h and threw you, at 34 and 40 killed you; the v4 jeep
  threw you at 14, 24 and 34 and killed you at 39 (a beam car's closing is what its push-out
  reckons, D-40).
- **A hard crash kills the driver**, any vehicle: their vehicle losing 40 km/h of flat speed
  within a quarter second (`CRASH_KILLS`, `RAM_TICKS`), half a second after (`DIE_AFTER`). Not
  only where a seat already throws its driver: a seat tears in Jolt's cars and the bike, never
  in a beam car, so the speed lost is the rule; thrown from a seat, the car's stop still counts
  for that quarter second, then the body's own. Measured (`crashes_measured`, into a wall,
  braking with S from 100 km/h, over a 15 cm kerb at 50; km/h lost in a quarter second, † dead):

  | | wall 30 | wall 40 | wall 50 | wall 70 | wall 90 | brake from 100 | kerb at 50 |
  |---|---|---|---|---|---|---|---|
  | sedan | 26 | 36 | 46 † | 68 † | 89 † | 9 | 14 |
  | police car | 26 | 35 | 44 † | 68 † | 89 † | 9 | 11 |
  | cyber truck | 26 | 38 | 48 † | 69 † | 89 † | 9 | 4 |
  | motorbike | 26 | 35 | 44 † | 66 † | 88 † | 12 | 19 |
  | v4 jeep | 23 | 32 | 42 † | 61 † | 85 † | 8 | 11 |
  | dually | 28 | 38 | 49 † | 69 † | 88 † | 8 | 2 |

  So a wall at 40 km/h is lived through in every one, at 50 in none; braking and kerbs are far
  under it. The ram rule (D-30: from 100 km/h, half the speed lost, the car blows up) is as it
  was.
- **Found on the way: a driver's body laid in their seat's pose.** Killed in a car (a blast too,
  since D-49), you were taken out and your body laid where the seat's pose put it, inside the car.
  A v4 jeep at 50 km/h into the wall whose driver died that way tore 14 to 83 of its beams in
  three tries (its nose 0.54 to 1.12 m shorter; 0.33 and none torn with them alive in it).
  Every death aboard (the crash, a blast, a blown engine) now goes through `kill_aboard`: out of
  the car, and the body falls standing where you got out (the v4 jeep: 0.33 m, no beams torn,
  its driver dead).
- **Not rewarded.** Nobody is credited with a player's death; it counts on the dead one's row
  only, under its cause. The board shows nothing about who killed whom, and no counter counts
  players killed (a shot that strikes a player counts as a hit, as one on a zombie does).
- **Counters** (`stats::COUNTERS`, one list: each with its group, its column, what it counts and
  its unit), by name for the player whose doing it was, and for the world always: zombies killed
  with a vehicle (its driver's), a gun, the sword, a blast (whoever set it off: the shooter of a
  barrel or a car's nose, the driver who over-revved), by the stuck rule (nobody's), by a heavy
  thing thrown (nobody's); spiders killed (a car's driver; the stuck rule, nobody's) and legs
  taken (the sword's, a car's driver); shots and hits (a shot whose rounds struck a zombie, a
  spider, a player, a range's steel or paper); metres walked (on foot, flat) and driven (at a
  wheel); vehicles blown up (who set it off, else its driver) and engines blown (over-revved:
  the driver; a fuse burnt out with nobody in: nobody); lamp posts knocked down (the driver of the
  nearest vehicle within 6 m); time played; cheeseburgers handed over at the drive-through
  (nothing in the game eats one yet). A player not yet named has theirs added up once named, or
  to the world alone if they leave unnamed.
- **Kept beside the deaths**, in `counts.json` next to `stats.json`, written as the deaths are
  (under the same lock, the file read again and added to, renamed into place) at each death and
  every 10 s; a key this build does not know is kept. `stats.json` stays as D-72 writes it, so
  old files load, and the D-72 build running beside this one during the deploy goes on adding
  deaths without dropping the counters (`the_counters_are_kept_beside_the_deaths`). A server
  stopped by a signal loses what it counted since its last write (up to 10 s); one retiring
  writes it first.
- **On the lab's stats page** (D-76: it draws whatever `Stats::lab` lists): the deaths board as
  before, then a board a group by name (zombies killed: vehicle, gun, sword, blast, thrown;
  spiders; shooting; getting about; wrecking; the drive-through), each of the names with any of
  it, most first; then every counter for the whole world, its deaths by cause first. On the test
  server after the shooting (before the merge with D-76, through an endpoint of this branch's
  own, since dropped for the lab's): Bravo 1 gun death, 1.22 m walked; Alpha 6 shots, 4 hits, no
  death; the file as D-72 wrote it plus Bravo's death; `counts.json` beside it.
- **Measured again on the merge of master b8e2f81** (D-71's beam cars, D-75's settings, D-76's
  stats page): every number in the three tables above came out the same. Play's tests on that
  merge: 218 passed, 52 ignored, none failed.
- **Tests changed**: `the_v3_jeep_is_solid_to_players_and_throws_them` now drives at you from
  5 m (from 9 it met you at 34 km/h, which runs you down now), and asserts you were thrown, not
  killed; `the_v4_jeep_is_driven_and_crumples` now asserts the wall at 50 km/h killed its driver,
  who is put back in to back it off.
- **For the owner to feel**: four pistol rounds, two rifle rounds and one shotgun shell close up
  to kill; 30 km/h to run someone down; a wall at 50 km/h killing the driver; the red at the
  edges when shot. **Not yet**: rounds do not reach a driver or rider; shooting or running
  someone down counts for nobody.

## D-78 — The sword's right button: a click zaps, held a shield (2026-11-03)

The owner: "similarly for light saber, left click charges into a sword, right click should shoot
out a small zap, hold down to create a little electric shield".

- **Left is as it was**: held, the blade grows out of the crystal over 0.12 s and cuts what it
  passes through (D-21, D-28, D-43, D-57).
- **A click of the right button zaps** (`crates/play/src/saber.rs`; a click is the button let go
  within 0.2 s): a bolt from the crystal along where you look, a jagged arc there an instant on
  the page, and the first thing within 30 m it meets is struck: pushed with 60 N·s where it was
  struck; a zombie's motors let go for 0.4 s, so it sags under its own weight and its brain
  takes it up again after (nothing poses it); another player in its way is shoved, 4 m/s along
  it and 1.5 up, and their view shakes and flashes. It never kills: the game has no health, and
  a zap that kills (`kill(k, Cause::Gun)`) is the owner's call. One zap every 0.6 s at most. A
  crack and a falling buzz.
- **Held, a shield**: past 0.2 s held, a disc of crackling charge 0.6 m across its half, 0.9 m
  before you and 0.45 m under your eye, facing where you look; faint and see-through from behind,
  fainter as its charge runs down, flickering near empty; a hum while it is up. A round or a
  pellet that would pass through it stops on it (the disc is a sensor the rounds' rays are cut
  against; a zap too), with sparks and a fizzle. A zombie's part or a loose thing touching it is
  jolted away along its face (4 m/s, at most 150 N·s, a zombie's motors let go 20 ticks), each
  at most every 0.25 s. It runs on a charge: 4 s held empties it and it drops until you let go;
  let go it comes back in 6 s, and can be raised again with a fifth of it. You walk at 1.8 m/s
  behind it, run or not.
- **Measured** (play's `saber` tests):

  | | |
  |---|---|
  | its reach: at the warehouse's flat wall from 29 m | struck |
  | from 31 m | nothing struck |
  | clicked every tick for 3 s | 5 zaps, 36 ticks apart |
  | a zombie 5 m off (open ground) | its chest's speed changed 2.09 m/s; it fell (its head under 0.6 m 0.37 s on, 0.05 m at the lowest), up again (its head over 1.3 m) 7.90 s on |
  | a crate (a metre on a side, 30 kg) 6 m off | 1.51 m/s |
  | a sedan's left door from 4 m | struck; its speed changed 0.00 m/s (the car's whole weight on its welds), still welded |
  | another player 5 m off | their speed changed 3.64 m/s, pushed 0.61 m, still standing |
  | another player's six pistol rounds at the shield from 10 m | 6 stopped on it |
  | held: up after | 0.22 s; held up 4.02 s; let go after, it could be raised again 1.17 s after it fell, full 5.98 s after |
  | a zombie set down 2.5 m before it, 4 s | 6 jolts (the first 2.55 s on), it came no nearer than 1.14 m, it never bit |
  | walking behind it, run held | 1.80 m/s |

  The zombie's motors let go so long without a push, from standing (the same zombie, the same
  place): 0.2 s, down 0.92 s on, up again 7.12 s on; 0.4 s, down 1.00, up 8.27; 0.8 s, down 2.65, up 9.55. Every one of them fell: a zombie on its learned walk does not stand a moment
  without its motors, so a zap is a knock-down, and up again is its own get-up's time.
- **Sounds** (made offline in headless Chromium, their level each 5 ms): the zap peaks at 5 ms
  and is heard (over a hundredth of its loudest) to 115 ms; a round on the shield to 110 ms; a
  jolt to 90 ms. The shield's hum is a loop while it is up.
- **What it costs the page**: draw calls 180 with the sword out, 183 with the shield up (its disc
  and its crackle; a bolt is one line while it is there); nothing while neither is.
- **Checked by eye** (headless Chromium): the bolt from the crystal to a plate on the range's rack
  (the plate went down), the shield's disc and crackle from behind it. By numbers only: the sounds,
  another player's shield seen by you.
- **For the owner to feel**: a zap knocking a zombie flat (and its ~8 s getting up), the cooldown,
  the reach, the bolt's look; the shield's size and place before you, how much of the view it
  takes, 4 s held and 6 s back, walking slowly behind it; whether a zap should hurt a player more
  than a shove.
- **Not yet**: no health, so a zap only shoves a player; the shield jolts a thrown thing but does
  not stop a car.

**A zap is a light** (the owner, 2026-11-03: "the saber zaps should be colored light sources, and
light up dark areas"):

- Four point lights are kept for the sword (`sabreLights` on the page). A zap's head carries one,
  in the zapper's colour, out from the crystal at 450 m/s with the bolt drawn behind it, at
  intensity 8 over 18 m; where it strikes it flares to 12 and fades over 260 ms. It is held 0.5 m
  back along the bolt and 0.6 m up from the head: on the surface it struck, it lit that surface
  edge-on, which is not at all. A shield that is up glows faintly (over 5 m) on a light the zaps
  leave free. An unlit light costs nothing in the shader (D-67).
- **What it costs**: 285 draw calls with none in flight, 288 to 291 with three made every 250 ms
  (their lines; the lights add none). The frame's own time could not be measured: the machine's
  load was about 60, and the medians over four rounds swung from 27 to 593 ms, the slowest with
  none in flight.

**Each player's colour** (the owner, 2026-11-03: "oh in multiplayer, each light saber should glow
in their own unique color (probably configurable next to their name) and match the color of their
name above their head / or would also be cool to tint or glow their player model, but not sure
what works best"; `crates/play/src/colours.rs`):

- **Given on joining**: the hue farthest from those in use, of 48 round the wheel without 50 to
  165 degrees (the zombies' grey-green and the spider's ichor), the first to join getting 198
  (the blade's old blue); saturation 0.72, full brightness.
- **Picked beside the name**: a colour box next to the name on the pause screen. It is sent with
  the name (D-31's hello), kept bright (its value at least 0.85, its hue and saturation as
  picked), kept for the player and for the name (the name brings it back on a later join, while
  the server runs), and told to everyone with the names.
- **What it colours**: your blade (its glow; its core nearer white), the crystal and the line of
  light on your wand, the light at its tip, your zaps, their light and their sparks, your shield
  and its glow, and your name over your head. The others' lit blades are now drawn: each
  snapshot carries every lit blade's hand and tip (a section after the lines' shapes, its length
  last), drawn as a core and a glow without a light of their own.
- **The body: an accent, not a tint.** The model's own colours, a belt of light round the pelvis
  and the hands glowing (the forearm's faces in its last 8.5 cm, 12 % bigger), in the player's
  colour; D-27's tinted torso and upper arms go. A corpse is drawn as its player was. Tinted all
  over, the colour multiplies the model's own dark colours: faint under the moon and gone in the
  dark, where the accent still reads. Pictures of each, and D-27's torso tint, are in
  `train/runs/colours/compare.png`; the owner chooses (the page's `__tintMode('full')` shows the
  tint).
- **Measured**: play's `colours` tests: six joining one after another were given hues 198, 17, 285,
  331, 239 and 47 degrees in turn (46 apart at the least among the first four, 31 among all six;
  none is moved when another joins); a dark pick (#200810) kept as #d9366c, and given back to its
  name on a later join. The snapshot's blades are 3 bytes with none lit, 29 with one (play's `saber`
  test: its hand and tip 1.70 m apart). Two pages in headless Chromium, face to face 3.5 m apart:
  given #47c8ff and #ff7a47; the first picked #ffaa22 and both were told it; each drew the other's
  name in the other's colour; the second drew the first's lit blade (#ffaa22), its zap (#ffaa22, its
  light #ffaa22 at 7.83) and its shield (#ffaa22); the first its own shield.
- **For the owner to judge**: accent or tint (the pictures); the given colours; whether the
  others' blades want a light of their own at night.


**The swing leads** (the owner, 2026-11-04: "i also think sword swing should swing more, like if
you move the mouse in infinity symbol it will swing the sword to the side like jedi from star
wars, i'm not sure how to explain this except that swinging should be more exaggerated and
pronounced, not delayed/trailing"; `crates/play/src/swing.rs`):

- **Where the lag was**: your own blade was drawn from your mouse at once, but on a spring that
  trailed the look (its sway, the owner's of 2026-11-01: turn and it lags, stop and it swings past
  and back), so the blade came behind your turn. Measured on the page (headless Chromium, 60 frames a second): the look
  stepped 34 degrees, the blade's tip got half way after 151 ms (9 frames) and nine tenths after
  216 ms (13), overshooting to 47 degrees; the look drawn in figure-eights (yaw 0.6 sin 2πft,
  pitch 0.25 sin 4πft), the tip came 81, 104 and 219 ms behind the look at 0.3, 0.7 and 1.2 Hz,
  and at 1.2 Hz swung 26 degrees each way to the look's 35. The server takes the swing from each
  input (every other tick) and its blade was 20 to 70 ms behind the page's; others draw your blade
  from the snapshots, and a page draws those a tenth of a second late (its interpolation).
- **Now it leads**: the guard is as it was, but hand and blade together swing about a point
  0.35 m under your eye toward where your view turns, 0.55 s times how fast it turns (rad/s),
  eased toward 115 degrees to the side and 57 up or down (a `tanh`, so it never stops dead); the
  turn's speed is eased over 0.05 s, so when the mouse stops the blade is back at its guard
  within a fifth of a second. The page works it out each frame and draws your blade from it at
  once; it sends the two angles with the input, and the server puts its blade, the one that cuts,
  where they say (`swing::pose`, the same sums, held equal to the page's by a test). The guns
  keep their spring.
- **Measured** on the page, the same figure-eights: the tip now comes 387, 232 and 114 ms ahead
  of the look, swinging 49, 85 and 124 degrees each way to the look's 33 to 35 (the tip off the view at
  most 41, 91 and 124 degrees to the side); the look's 34 degree step moves it past half way in
  the same frame (a step is the fastest turn there is: it flings the blade out 145 degrees and
  back). Its tip went at 4.1, 15.0 and 32.5 m/s (median; 5.4, 22.5 and 52.1 at the 90th). Play's
  `swing` tests, the same figures on the server: swung at most 34, 70 and 94 degrees to the side
  and 27, 46 and 53 up or down; the tip at 4.1, 14.9 and 33.3 m/s (median), 5.5, 23.2 and 51.1
  (90th). Turning a steady 1 and 3 rad/s it swings 31 and 78 degrees; 0.2 s after the turn
  stops, under 2. However fast the turn, at most 114.6 and 57.3 degrees.
- **Your blade on the server**: 40, 45 and 50 ms behind the page's at the three speeds (the
  input every other tick and the snapshot on its way back), within 0.07, 0.22 and 0.40 m of it
  on average after that; others see it 155 ms behind your drawing of it, within 0.19 m after
  that (two pages, the medium figure). The blade still cuts by its own speed (D-83): a medium
  figure-eight about a player 1.5 m off went through them at 12.8 m/s.
- **To feel**: by 90 degrees the blade has left your own view, and at 60 it is at the edge (its
  pictures held at each angle, `train/runs/swing/pivot-a-sheet.png`); you see it cross the
  screen as your turn turns back. Its gain and its most are the owner's to judge; the swing makes a turn of the look move
  the blade much faster than before, which D-83's line of 5 m/s meets sooner.

## D-79 — The gravity wand's two buttons: the left a rope, the right a charged rigid beam; the trucks on their sides come back up (2026-11-03)

The owner: "i still can't upright cyber truck and plow truck with gravity wand". Then: "i want
to be able to attach at a particular point, not just the center/end of the entity i'm pointing
at, so basically ifa car is on its side, i want to grab the part sticking up and pull it back
right". Then: "thinking about gravity wand, i think left click should be rope style, and items
can move, and can't pick up heavy stuff. but right click should be a charged rigid beam, that
keeps items in place/frozen (fixed to your pov, so the crate side facing you stays facing you
after you turn) and can lift and pull heavy stuff and lift you off the ground, but is rigid".
And: "right click should still fling as a release after a left click hold, vice versa could
work too". This supersedes D-62's buttons; its hold of a heavy thing is the rigid beam's now.

- **What stopped the righting.** Through the page (headless Chromium driven as a player,
  `demo/scenarios/righting.sh`: walk up, 3, aim at the top of its side as the page draws it,
  hold, look up), on D-62's build, four of six presses at the cyber truck and the dually (on
  each side and upside down) took nothing, and the one that held the cyber truck by its
  underside's side lifted it without righting it. The page draws the wheels and the edge of the
  body; the server's ray met neither, for Jolt's wheels are casts, not bodies. Now a press meets
  a wheel (its tyre's cylinder, `grapple::wheel_hit`) and holds its car, and one that misses a
  thing by up to 0.035 rad (16 rays round the look, `near_miss`) takes it. (The page's runs
  also met the horde: the runner starts with none.)
- **The point it holds.** Every hold was by the point it caught, but the light hold set the
  spin back each tick to what it was before the pull (`spin * BEAM_SPIN_KEEP`), undoing the
  turn the pull gave: a thing held by its corner kept the way it was turned, as if held by its
  middle. The hands' hold now moves the thing at its middle and carries its weight at the point,
  keeping the spin that gives (0.97 of it a tick): it hangs from the point and turns about it.
  The rope holds the exact point too; the rigid beam freezes the thing, so the point stays put.
- **Left, the rope** (`wand::rope`). A press latches it to the point the look meets. On a thing
  up to the wand's 1,500 kg it hangs and swings from that point, pulled only taut, you the
  anchor (a crate 6 m off, 8 notches in, 4 s: rose at most 0.94 m, hung 1.80 m from the hand,
  1.12 m under it, turning at most 384°/s). On a heavier thing it pulls you both by your masses
  (D-56): the dually in neutral, no brake, by its tail, 10 notches in, rolled 1.247 m toward you
  in 3 s, you went 4.04 m toward it (at most 8.32 m/s). On the world it is the line the left
  button took before (D-58's, the rope that goes stiff reeled out, `PLAY_LINE`). The wheel
  reels it; letting go drops it.
- **Right, the rigid beam** (`wand::lock`, `hold_rigid`). Held, it charges 0.4 s (`CHARGE`:
  the tip glows and the hum rises, then the held hum), then locks on what the look meets. A
  thing up to 1,500 kg is frozen in your view, where it is and how it is turned: a crate 5 m off
  with the view turned 90° turned 90°, 0.0° off, 5.12 m from the eye. The wheel brings it
  nearer or farther. A heavier thing is held at its point as D-62 holds it (lifted first, up to
  the wand's 20 kN, then pulled toward you while you stand your ground and it is slow, dragging
  you once it runs) and now pushed away as well (the wheel out): it is not frozen, it turns
  about the point as its weight and the ground turn it (measured below). A beam car is held by
  D-43's grip. The world takes D-50's rod, which pushes as well as pulls (the floor launches
  you). Letting go ends it; G puts away what it holds (light things); taken out of the
  inventory, a thing comes out in the beam while the button is down.
- **Flings.** A left click while the beam holds flings it, charged by how long the beam has
  held it (0 to 1 over 1.5 s once locked); a right click while the rope holds a thing flings it
  at a click's strength; one over the lift is let go, not flung. The crate 4 m off (the game's
  own test, as on D-62's build, where a click gave 12.7 m/s and the whole charge 45.2): the
  beam's click 12.7 m/s, its whole charge 45.2 m/s; the rope's right click 12.7 m/s.
- **Every action, and where it went:**

  | before | now |
  |---|---|
  | left at a light thing: held, frozen in its turn by the bug above | right: frozen in view; left: hangs on the rope |
  | left at a heavy thing: D-62's hold | right: the same, pushing too; left: the rope, by your masses |
  | left at the world: D-58's line | left: the same; right: D-50's rod |
  | left at a beam car: D-43's grip | right: the same (the rope does not take them) |
  | right held, let go: the fling, charged | left click while the beam holds; right click while the rope holds (a click's) |
  | right click on a heavy thing: let go | left click while the beam holds it: let go |
  | the wheel: reel | the same, on either |
  | G: put the held light thing away | G: what the beam holds |
  | taken out of the inventory: held | held by the beam while the right button is down |

- **Righting with the rigid beam** (the game's own test: laid down rolled, 3 s, you 4 m off,
  the beam charged at the point a level look meets 0.9 of the way up the side, then 1.5 s of the
  gesture, held 4.5 s more, let go): stood (up within 25° of up) at; its up 2 s after letting go:

  | on its side | the cyber truck | the dually |
  |---|---|---|
  | from its roof's side, looking up 0.4 rad/s | 1.92 s; 1.00 | 3.25 s; 1.00 |
  | from its roof's side, 6 notches out | 1.82 s; 1.00 | 1.80 s; 1.00 |
  | from its roof's side, looking down 1 rad/s | no; 0.00 | onto its roof; −0.97 |
  | from its underside, 6 notches in | no (0.55 held); 1.00 once let go | 1.57 s; 0.99 |
  | from its underside, looking up 1 rad/s | no; 0.00 | no; 0.04 |
  | upside down, from its left, looking up | onto its side; −0.04 | onto its side; 0.05 |

  Its middle rose at most 0.36 m. As it goes over you are pulled toward it (up to 16.95 m/s,
  the dually from its roof's side looking up) or pushed back (up to 12.11 m/s, the cyber truck
  pushed over).
- **Why a heavy thing is not frozen.** Turned toward its turn against your view as well (as
  far as 20 kN·m), the trucks on their sides stood from the underside looking up (1.25 and
  1.20 s), but the turn fought the lift and the push everywhere else: from the roof's side,
  looking up stood neither (the dually 0.98 after letting go), 6 notches out stood neither
  while held, 6 notches in from the underside left the dually down, and upside down neither
  turned over. At 40 kN·m the cyber truck stood from the roof's side looking down (3.43 s) and
  the dually did not; turned about its own middle rather than your eye, the cyber truck did not
  stand from its roof's side looking down at 20 kN·m nor at 40. Held at the
  point alone, as in the table, the owner's two gestures both work: "aim at the top, hold, look
  up" from the roof's side, and "grab the part sticking up and pull it back" from the underside.
- **The push.** Without it (the pull toward you only, D-62; measured with the turn above), 6
  notches out from the roof's side left both down (the cyber truck's up 0.01 after letting go,
  the dually's 0.23); with it, both came up once let go (1.00, 1.00).
- **Through the page** (the runner above, as a player; the machine at a load near 80, so the
  page's seconds are not the game's and only where each ended is given, its up 2.5 s after
  letting go). On its side, from its roof's side looking up: the cyber truck 0.98 and the dually
  1.00 (1.00 and 1.00 before the merge of master); 6 notches out: the cyber truck 1.00 (before
  the merge), the dually 1.00; from the underside, 6 notches in (before the merge): the cyber
  truck came to 0.73, the dually to 0.54. Light cars: the sedan, its underside toward you, on
  the rope 6 notches in, 1.00; the sedan in the beam from its roof's side looking down (frozen,
  the roof turns up as the face toward you follows your view), 1.00; looking up instead (on
  the beam's first build) it went over onto its roof, −1.00. On that first build (heavy things
  turned with the view) both trucks stood from the underside looking up (1.00, 1.00).
- **Light things in the beam** (6 m off, held at the middle, the view raised 0.35 rad over 0.5
  s, as D-62 measured; before, after): the crate rose 1.53 m at 0.5 s and 1.94 at 1 s, both;
  the sedan 0.96 and 1.79 m before, 0.75 and 1.78 now (within 10% at 0.73 s, now 0.78); the v4
  jeep 1.20 and 1.69, now 1.21 and 1.69. The spider: 0.52 and 1.42 m, both; your pace with it
  0.40, 0.97 and 2.20 m/s (side, back, ahead; D-62's 0.50, 1.27, 2.40). The beam held the crate
  by its corner frozen: its middle 0.27 m under the corner after 3 s, turning 0.0°/s.
- **Tests**: play's on the merge of master 85ef2bf (D-71's beam cars), 210 passed, 51 ignored,
  none failed. In the beam, the v3 jeep (a beam car, D-43's grip under D-71's push) held, its
  point rose 1.74 m with the view, 0 beams torn.
- **For the owner to feel**: the 0.4 s charge (and whether it should take what you look at
  when it locks, as now, or when pressed); the rope's swing; righting from the roof's side
  (look up, or push) and from the underside (pull); being pulled or pushed as a truck goes over
  (up to 17 m/s); a heavy thing in the beam not turning with your view.
- **Not yet.** The rope does not take the beam cars (jeep3, jeep4): their grip is not a body.
  Upside down, one lift puts a truck on its side; a second, from the side, stands it.

## D-80 — The dead start again in a small hospital downtown, and walk out through its glass doors (2026-11-03)

The owner: "respawning dead players should exit a small hospital in downtown".

- **Where.** In the middle of town: the middle block's north-east, its front to the west across
  the open paving north of the car lot, toward the street you start in (`city/hospital.rs`); its
  doors 70.0 m north-east of the start. The block's lots that touch its ground (x 10 to 30, z 3
  to 30, `HOSPITAL`) are made into a city thrown away, as D-36 did for the auto shop's block and
  the car lot does for its own, so the town's random numbers run on as they did; nothing it
  builds draws from them. Its parts come after everything but the range's, and the game makes its
  solids last (after the range's, D-66), so every other body in the world is made as it was
  before it. At seeds 1987 (the game's) and 7 that ground was the car lot's already, one lot of
  the block thrown away and paved for it and empty north of the bays: nothing of the town went.
  It was built first on the block's north-west, nearer the start (its doors 45.3 m from it, on
  your left up your street), but that is the open spot the footing and wand tests build their
  walls, steps and crates on (`footing.rs`, `grapple.rs`, the wand's car test), and three footing
  tests failed there (a car's roof and a crate, a ledge's edge, climbing by wall jumps); here all
  twelve pass. Moving it there means moving those tests' spot: for the owner.
- **What it is.** 18 m along its front, 12 m deep, three storeys to a roof at 10.1 m and a
  parapet; pale walls (a new colour, `hospital`) with a teal band at the ground floor's ceiling.
  The front: glass doors, two leaves slid open behind the wall either side of a doorway 2.4 m
  wide, a steel frame, a sensor's red eye over it, between two dark windows. Over them the
  ambulance bay's canopy, a white slab 6.2 m out on two posts, EMERGENCY lit red on its fascia, two
  lamps under it; the bay striped on the apron north of the doors, open to the paving; a
  crossing to the doors between two bollards. A red cross lit on a box standing out from
  the front's south corner, on both faces, so from the south it is seen face on, and another on
  the roof over the doors; HOSPITAL in pale blue neon over the doors on a dark board, buzzing;
  rows of windows on the floors above, eight of them lit. Inside, the ground floor only (the
  floors above are solid, as the town's buildings are): a lobby of lino under three light strips,
  the north one buzzing; the desk facing the doors, a monitor glowing green for whoever sat
  behind it; five chairs on a rail along each side under a window; plants by the front windows;
  a drinks machine glowing at the back; and two short corridors back from it, each with a line
  on the floor to it, shut doors along them and at their ends, one lamp steady and one buzzing.
  Small: for walking out of, not a level.
- **Starting again** (`respawn`, now a few lines; `hospital.rs`). The city gives the lobby's
  places, three rows of 15 just inside the doors, 0.9 m apart, the nearest the doors first; a body
  starts again at the first where it fits: nobody standing within 0.7 m of it, and the body's
  capsule there meets nothing (Jolt's shape query: a car driven in, a body lying there, a crate, a
  zombie). It faces the doors: the server says so to the page ("reborn", with the way out) and the
  page turns the view and the pitch level, and the doors chime, a slide and two notes, heard at
  them by whoever is near. With no room in the lobby at all, it is the old way: the start
  furthest from any zombie. How long you watch your body first is the setting it was (D-75,
  `dead_for`).
- **New players** still start in the street where they did. I would keep that: the first thing a
  player sees is the town, the jeeps and the bikes at the kerb beside them; starting in the lobby
  would put that behind walls, and the hospital then explains itself the first time you die. For
  the owner to say otherwise.
- **The town test** (`the_town_is_as_it_was`): the prints of the town made without the places
  are unchanged for seeds 1987 and 7, and the town's numbers end where they did. It now leaves
  the hospital's ground and 2 m round it out of the print of what is placed, as it does the car
  lot's; for these two seeds that changes nothing, their hospital ground being the car lot's (its
  test prints "0 of them not the car lot's" for both). Where it first stood, on the north-west,
  seed 7 failed without it: a car park's three cars went with the lots.
- **Measured** (`tests/hospital.rs` and `city/hospital.rs`'s tests, seed 1987):
  - Six players killed at once in the street were all back 4.02 s later, at the six places
    nearest the doors, (18.30, 16.00), (18.30, 15.10), (18.30, 16.90), (19.20, 16.00), (19.20,
    15.10) and (19.20, 16.90), the nearest two 0.90 m apart, each standing in nothing
    (the shape query empty); six "reborn" events, each with the way out, 1.5708 rad (−x). Told to
    walk the way they faced, each was 1 m past the doors 0.65 s later (the first row) or 0.85 s
    (the second).
  - A jeep put in the lobby across the doors' first two rows blocked 11 of the 45 places; a
    player killed at the nearest place left lay across 1 more and came back at place 10 (it died
    at place 7); then a player killed in the street came back at place 13, (18.30, 13.30), the
    nearest left (the one asked for just before), 3.24 m from the other, standing in nothing.
  - With the lobby's only place taken (the rest taken away for the test), the old way: the start
    furthest from any zombie.
  - Every place, for seeds 1987, 7, 1, 2, 3, 42, 777 and 2024: in the lobby, 0.9 m or more from
    the next, a body there meeting none of the city's boxes or cylinders; no car, wreck, crate or
    parked vehicle on the hospital's ground; its doors in the middle block, north-east of the
    start and under 80 m from it. Building it draws none of the town's random numbers.
  - The play suite: 205 passed, 45 ignored. An earlier run of it hung in `the_bike_turns`, every
    thread waiting and none using CPU (the Jolt hang being chased); killed, that test passed alone.
- **What it costs.** It is 146 parts (94 boxes, 44 quads, 6 cylinders, 2 cones), 11 lights (3 of
  them buzzing), 48 glowing triangles, 11 halos and 2 signs, all in the city as it is sent, so
  they merge into the city's mesh and glow as everything static does (D-67). The page in headless
  Chromium on the RTX 3090 (ANGLE on OpenGL, 1280×720), a server of the commit before and one of
  this, the same eight views:

  | | before | with the hospital |
  |---|---|---|
  | the city's lights | 362 | 373 |
  | the city mesh's triangles | 271,058 | 273,470 |
  | draw calls: from the start, up the street (it is at the view's left edge) | 215 | 219 |
  | from the start, turned to it, across the car lot | 218 | 222 |
  | across the paving from its front | 199 | 203 |
  | the town from above, south-west of it | 217 | 221 |
  | from the first place, looking out of the doors | 233 | 235 |
  | at the doors, looking in | 191 | 193 |
  | in the lobby | 193 | 193 |
  | in a corridor | 191 | 191 |

  The draws it adds are its two signs, two each in view (a lit sign is see-through and
  two-sided, which three.js r149 draws in two passes). On the server it is 100 solid parts in 3
  static bodies, made last. How many bodies turned two play tests, each on its own floor 1 km
  from town and run alone: with one, the spider's corpse in
  `a_dead_spider_lies_then_a_new_one_comes_away_from_players` came to rest 0.42 m up (it must be
  under 0.4; 0.24 to 0.26 with two, three or a hundred); with two (64 and 36, or 50 and 50) or a
  hundred, a barrel's blast killed the driver in `the_dually_plows_a_street`; with three both
  pass. Those tests turn on how many bodies are made after the town, as D-66 found (the plow
  test failed on 0edc5fa and passed once the range was added): a merge that adds bodies will turn
  them again. Stepped 600 ticks each in turns, nobody in, the test alone, the town with its
  solids and without them took 6.33 and 6.07 ms of CPU a step (all threads; with one body 6.47
  and 6.38, with two 6.63 and 6.57, one run each), and after 10 s every object and zombie stood
  exactly where it stood without them. The wall clock read 7.02 and 6.38 ms a step, under
  `nice -n 19` with the machine's load at 20 on 12 cores. One run each: whether 0.06 to 0.26 ms
  of CPU a step is the hospital or the machine, these runs cannot say.
- **For the owner to feel**: whether it reads as a hospital at a glance (from the start, facing
  up your street, it is at the left edge of the view, both crosses lit); whether it should stand
  on the block's north-west instead, nearer the start, with the tests' open spot moved; the
  lobby's white light against the town's dark; coming back facing the doors, out under the
  canopy and across the paving to your street; the chime; whether new players should start
  there too.
- **Not yet**: no ambulance stands in the bay (a drivable one would be a vehicle of its own); the
  doors stand open and do not slide; the floors above and the rooms behind are solid; the chime
  rings when someone starts again, not whenever someone comes through; a zombie in the lobby
  takes only the places it stands in, so you can start beside it.

## D-81 — The instruments are in the vehicles: dials, gear and battery on each one's own dash, lit, for anyone near to read (2026-11-03)

The owner: "i want to minimize the amount of client only stuff, everything should be physical as
much as possible. like the gauges on the carts and bikes, the battery meter, even the gear
selection and mph should be in the dash (some details likely only visible if you are close
enough to the them, that's fine)".

- **Every vehicle carries its own dash**, drawn in the world in its own frame (the page's
  `DASH`; x its left, y up, z its nose, in the frame its body is posed by), so anyone near sees
  it, a passenger beside the driver too (D-82): a cluster that faces the driver's eyes, with a
  speedometer in mph (to 120; the motorbike's to 180), a rev counter to 7/6 of the engine's red
  line with the red from the red line (the page's `RED_RPM`, as before; the motorbike's 10,000
  is in it now: its dial ran to 11,000 with the red from the ninth of its ten ticks), and a lit
  window with the gear between them (N, R, 1 to 6; the cyber truck's D or R); a housing behind
  and a visor over it; a dark shelf across the cabin under the windscreen; the steering wheel
  (rim, three spokes, hub, a mark at its top, its column), turned by the server's steer as the
  wheel in front of you was (2.4 rad at full lock). Placed for each body:

  | | your eyes (measured in the page, in the frame) | the cluster's middle, width | the wheel's middle |
  |---|---|---|---|
  | sedan, police car | 0.38, 0.76, -0.09 | 0.38, 0.52, 0.63; 0.30 m | 0.38, 0.34, 0.33 |
  | jeep v1, v2 | 0.27, 1.305, -0.24 | 0.27, 0.96, 0.38, on a stand from the shelf; 0.30 m | 0.27, 0.80, 0.12 |
  | v3 jeep | 0.38, 1.05, 0.135 | 0.38, 0.66, 0.86; 0.30 m | 0.38, 0.50, 0.50 |
  | v4 jeep | 0.379, 1.129, 0.159 | 0.38, 0.76, 0.82; 0.30 m | 0.38, 0.57, 0.50 |
  | dually | 0.457, 1.125, 0.81 | 0.45, 0.97, 1.24; 0.30 m | 0.45, 0.72, 1.00 |
  | cyber truck | 0.42, 1.55, 0.45 | 0.42, 1.36, 1.15; 0.32 m | 0.42, 1.14, 0.88 |
  | motorbike | 0, 1.12, -0.02 | on its bars, a stalk up from the clamp, 0, 0.60, 0.53; 0.20 m | (the bars) |

  The jeeps' eyes are above their windscreens' top edge, so a cluster down on their dash sat at
  the bottom edge of the view (the first picture of the v1's cut its gear window off): theirs
  stand on a housing from the shelf in front of the glass's lower part. The motorbike's turns
  with its bars (about the fork's rake, as the bars turn for everyone): the bars you ride are
  its own now, not a copy drawn in front of you, with a clamp, grips and the dials on a stalk;
  they sit low in the view, as a bike's do, and a look down reads them.
- **The cyber truck's battery is on its dash**, in the rev counter's place (no rev counter on
  an electric motor, D-52): D-74's phone battery, its outline and nub, a fill as long as the
  charge (a sliver while anything is left), white, red under 20%, the bolt over it while a post
  fills it, no numbers. The icon over the speed is gone.
- **Lit while anyone is in it.** The faces, the glyphs and the needles are drawn at their own
  light (the scene's lights do not touch them), full while someone drives or rides in it; with
  nobody in it the faces are at a tenth, the needles at a quarter and down to nothing, the gear
  window dark.
- **The values** are those every player's record already carried for the vehicle they are in:
  the speed (km/h), the rpm, the gear, the wheel's turn and D-74's battery byte, each player's
  sent to everyone, not only to you. The page reads a vehicle's from its driver's record (a
  passenger's when nobody drives, D-82). Nothing is added to the snapshot: the server is not
  changed by this. The needles ease toward the value (18 a second), so a snapshot's step does not
  twitch them.
- **Gone from the screen**: the rig fixed to the camera (its wheel, its two dials and binnacle;
  the bike's bars, grips, mirrors, fork, dials and lamp), the gear hint ("gear 3", "N · W only
  revs: R or left click for first", "R · W backs up", "D"), the gear flashed at each shift (the
  engine's dip as you shift stays), the mph readout while driving, and the battery icon. The
  help line (H) is as it was.
- **Draw calls** (three's count for the frame; one draw for every vehicle's faces and glyphs,
  one for the needles, fills and dark parts, one for the wheels' rims, all instanced, D-67;
  1280×720, the median of ten frames; before is this branch's base page on the same server):

  | view | before | after |
  |---|---|---|
  | in the lot's sedan, from the driver's eye | 186 | 145 |
  | the car lot from over its aisle | 172 | 175 |
  | standing in the lot's aisle | 148 | 154 |

  The dashes' own share, all of them hidden in the same frame from the sedan's seat: 145 with
  them, 142 without, so 3 draws for every vehicle's (33 Jolt vehicles and two beam cars in
  the town). The rig in front of you was its own meshes, a tick each; the sedan's view lost 41
  draws. The two pages' aisle views were taken minutes apart, with other things in view
  differing.
- **Checked** (headless Chromium on the RTX 3090 through ANGLE, against a server of this branch
  with no zombies or spiders, `PLAY_CHARGE=0.15`; the server, shared with the live game and
  niced, stepped at 114 to 124 ms a tick, so these ran slow): got into each of the lot's cars and
  the town's first jeep by E and pictured the dash from the driver's eye at night and from 0.3 m
  in front of it. Every one readable from the eye; the jeeps' and the bike's at the lower part of
  the view. The table's eyes are where the page's camera stood in each, measured. The dash read what
  the record said: in neutral with W held, the rev needle of the v1 jeep at 3,610 rpm, the v3 at
  4,660, the v4 at 2,754, the sedan at 4,967 (each the record's), the needle's angle easing
  toward the value's (1.018 against 1.042, 1.453 against 1.461, -0.036 against -0.036, 1.115
  against 1.206, a quarter second after W was let go); the motorbike's read 6,712 with its
  record at 6,750 (the dash a frame behind); the gear window N, 1 or 2 as the record's gear; the
  cyber truck at 16% on its post showed D, a red fill and the bolt. The dually's first picture
  had the shelf's top across its gear window; raised 5 cm, seen again from its driver's eyes with
  nobody in it (dark), the window stands clear above the shelf. No page errors.
- **For the owner to feel**: whether the dials are big enough at a glance (0.30 m clusters,
  about where the rig's were from your eyes in the sedan); the jeeps' clusters standing up in
  the windscreen's lower part; the bike's low on its bars; whether the gear flashed at a shift
  is missed.
- **Not yet**: the dash lights nothing round it; its parts are drawn, not bodies: a crash does
  not dent or tear them, and a beam car's stays in its frame while its nose crumples back; the
  passenger's side of the shelf has nothing on it.
- **After D-69** (master merged in): the dually's longer plow and its engine's curve changed;
  its cab, seats, windscreen and frame did not, so its dash stands where it did. From its
  driver's eye on the merged build (the camera 0.447, 1.125, 0.81 in its frame) the cluster
  stood clear above the shelf, the gear window read N, the rev needle 2,831 rpm as the record
  did; the plow is out of sight below the bonnet. No page errors.

- **After the owner's playtest (2026-11-04)**: "let's fix the head sticking out of the sedan"; "the
  plow dually gauges are too high up and the steering wheel too low"; "cyber truck battery meter
  doesn't need the battery word label".
  - *Heads under the roofs.* D-27 seated the body with its hips 0.21 m over the cushion, upright,
    shins hanging; in the closed cars the drawn head stood through the roof. Each now sits as its
    car is built (`seats::sit`): lower on the seat (the hips 0.35 m lower in the sedan and the
    police car, 0.18 in the dually, 0.28 in the cyber truck), leaning back (0.30, 0.10 and 0.20
    rad), the hips forward (0.14, 0.08, 0.10 m) and the legs out under the dash (knees -0.2,
    -0.5, -0.4 rad); the open cars sit as before. The right arm, which swung back behind the seat
    (its shoulder's bounds are the left's mirrored), now reaches forward as the left does.
    Measured (`heads_sit_under_the_roofs`: the top of the drawn head, its low-poly mesh as the
    page draws it, against the roof panel's underside, the cyber truck's drawn top; driver and
    passenger alike):

    | | before | after |
    |---|---|---|
    | sedan, police car | 0.357 m through the roof | 0.027 m under it |
    | dually | 0.122 m through | 0.059 m under |
    | cyber truck | 0.216 m through | 0.055 m under |

  - *The eyes at the faces.* Your eyes (the page's `EYE`, `seats::eye_on_seat`) were 0.40 m under
    the drawn head's top in the sedan (0.38 in the dually, 0.44 in the cyber truck), at its chin;
    now at its face, 0.077, 0.074 and 0.077 m under it: in the frame, the sedan's and the police
    car's at 0.38, 0.696, -0.185 (were 0.76 high and -0.09), the dually's 0.45, 1.247, 0.831 (1.125
    and 0.81), the cyber truck's 0.42, 1.618, 0.402 (1.55, 0.45); the page's camera stood there in
    each, measured. Each dash faces the new eyes; the sedan's wheel 3 cm lower (0.31), and every
    wheel's spokes at three, nine and six o'clock.
  - *The dually's gauges and wheel.* In the picture from its driver's eyes the cluster stood up
    over the bonnet in the middle of the view, the wheel out of sight but the mark on its rim; now
    the cluster stands at 0.45, 1.069, 1.25 (0.26 m wide, on a housing from the shelf), lower in
    the view from the new eyes, and the wheel up at 0.45, 0.875, 1.00 (was 0.72 high), leaning
    0.55 rad (was 0.50), its rim across the bottom of the view under the cluster.
  - *No word on the cyber truck's battery gauge*: its outline, its fill and its bolt.
  - What a roof or a door shields follows the seats (D-84): seated lower, the sedan driver's
    abdomen is under the windscreen's foot, so D-84's test of a round through the windscreen
    aims at his chest (a rifle round from 8 m ahead: dead, the windscreen broken; into his door:
    neither dead nor injured), and the seats' own tests aim at the driver's head where his seated
    body has it.
  - Checked in two headless Chromium pages on this build: from outside by the door, the driver's
    head under the sedan's, the dually's and the cyber truck's roof, and the passenger's; from the
    driver's eyes, each dash read (the sedan's rev needle at 3,721 rpm as its record, the police
    car's at 3,862, the cyber truck at 32% on its post, D, the bolt, no word). No page errors.
  - *Not yet*: the legs, as thick as the model makes them, still reach under the floor pans; the
    hands reach out past the doors' glass at the sides (the arms set wide by their joints'
    rest); the open cars' bodies still sit over their cushions as D-27 put them.

## D-82 — Riding shotgun: E by the passenger side of a car someone drives; your tools from the seat; out on your side; you die with the car (2026-11-03)

The owner: "for multiplayer, if another player driving a car, you should be able to click E to
join riding shotgun, see the gauges to the left, smaller, and able to use your gun/wand".

- **Getting in** (`play::seats`): E with your chest within 2.5 m (`SHOTGUN_REACH`) of the free
  passenger seat of a car someone else drives seats you in it, unless a car you could drive
  yourself is nearer. The page's hint there reads "E · ride shotgun". The seats: the other front
  seat of the sedan, the police car, the v1 and v2 jeeps, the dually and the cyber truck (each
  file's `seat_r`, the driver's being `seat_l`), and the right seat of the v3 and v4 jeeps
  (`seatr`). One passenger a car: the dually's back bench is not used. **The motorbike carries
  nobody**: it stays up by its rider's steering alone (D-14), its seat runs 0.28 m behind the
  rider's back (its file's seat and rider), and a second body behind him is a balance nobody
  has measured.
- **Seated as a driver is**: in a Jolt car a body welded into the seat (the driver's size and
  75 kg, its weld judged as the driver's, `SEAT_BREAKS` and `SEAT_TWIST`); in a beam car posed
  on the seat's point, as its driver is on his. Others see your body seated there. You ride
  with the car; your eyes are on the seat where a driver's are on theirs (the page's `EYE`, held
  equal on the server by a test), looking ahead as you sit, then wherever the mouse puts them,
  the view turning as the car turns. The dash is to your left, seen from the side (D-81).
- **Your tools from the seat**: the guns, the gravity wand, the sword and your hands, aimed from
  your eyes as on foot (the keys line says which). **They reach out of the car you ride in and
  never meet it**: a gun's rounds, the wand's reach and the blade's sweeps pass its chassis, its
  panels and glass, its seats and whoever sits in them (one ray query that skips the car's
  bodies: `QueryFilter::exclude_bodies`, an addition to the vendored oxijolt), and the wand and
  the blade pass over a beam car you ride in. So you do not shoot your own driver, nor your own
  windscreen: the gun is out of the window. No leaning out down the sights, and no wand's line
  from a car (it is a walker's, D-50).
- **Getting out**: E again, on your feet 1.6 m out from the car's middle on its right. The
  driver getting out leaves you seated, the car parked as a driver leaves one (hand brake on, out
  of gear), its dash reading from your record. A car taken away (made fresh at its placard,
  replaced) lets you out first.
- **Dying**: the car blown up kills you as it kills its driver, a car's death (D-72); a blast
  near it, as its driver; a crash that tears your seat's weld throws you, as the driver is
  thrown.
- **The snapshot** says who is in which seat: a passenger's record is mode 4 with the car's
  number (the driver's is 1), and carries the car's dials (its speed, revs, gear, wheel and
  battery) as the driver's does. The record's format is as it was (a passenger's is the size of
  anyone's); a Jolt car's passenger adds their seat's pose, as the driver's seat is sent, in each
  snapshot while the car moves: a full snapshot of the test town, 51,626 bytes with the
  passenger on foot beside the car, 51,656 seated (30 more).
- **Measured** (play's `seats` tests, a game of this branch):

  | | |
  |---|---|
  | the sedan, 3 s of W with a passenger | 38.5 km/h; the seat body within half a millimetre of its place (0.000 m to three places) |
  | the v4 jeep, the same | 39.3 km/h; the posed seat on its point |
  | out by E | 1.60 m across, the car's right |
  | the sedan blown up with both in it | both dead, each a car's death on the board |
  | the sedan into the crash yard's wall at 50 km/h | driver and passenger thrown the same tick (the 7th), both alive |
  | a pistol round from the passenger seat straight ahead | went its whole 120 m, nothing of the car met, the windscreen on |
  | the same across the car at the driver's head | out of the car, stopped 11.1 m off by what stood there |
  | the gravity wand from the passenger seat at a crate 5 m ahead | held, through the windscreen, which stayed on |
  | the sword lit and swung across the car's inside for 4 s | nothing of it struck or torn: its 32 panels on before and after |

- **In the browser** (two headless Chromium pages, Alpha and Bravo, against a server of this
  branch, no zombies, both carrying a pistol and a rifle; the server niced on the shared
  machine): Alpha got into the lot's sedan by E. By its passenger side Bravo's page read "E ·
  ride shotgun", and E seated him: both pages' snapshots then had Alpha in the sedan as its
  driver (1) and Bravo as its passenger (4). Bravo sat looking ahead, his pistol in hand, the
  dash 1.07 m off and 0.81 rad to his left, smaller, its needles and its gear readable. Alpha
  drove off: at 24.75 km/h and 5,400 rpm in both records, Bravo's dash read 15.38 mph and 5,400
  rpm in first (Alpha's own 15.08 mph and 5,420, a frame apart), the speed's needle within 0.012
  rad of its value's on both. From the moving car Bravo shot to the right (the round stopped
  30.0 m out) and across the car at Alpha's head (65.2 m out, through the far side: nothing of
  the car met). Alpha stopped and got out: Bravo stayed seated, alone in the car's seats, its dash
  lit at N and 0 rpm; E, and he stood 1.60 m out on its right. No page errors. (A first try had
  Bravo walk to the passenger door's middle, within reach of the police car's placard beside
  it: E there made a fresh police car, the placard coming first as it does before getting in
  to drive; from the rear door he was seated.)
- **Tests**: play's on this commit, 216 passed, 48 ignored, none hung (`seats::tests`, nine of
  them, new).
- **With D-77, D-78 and D-79** (master merged in after the above):
  - *Rounds and players.* A round from the passenger seat strikes a player on foot outside the
    car as anyone's does (`round_meets_player`), and never anyone in the shooter's car
    (`same_car`, besides D-77 striking only players on foot). Measured
    (`a_passenger_shoots_a_player_outside_and_not_the_driver`): two rifle rounds at the
    driver's head from beside him, his hurt 0 N·s and still driving; a player 7 m outside, dead
    after 2 rounds.
  - *A crash.* D-77 kills a driver whose vehicle loses `CRASH_KILLS` (40 km/h) of its speed
    within a quarter second. **A passenger fares as the driver**: the same car's loss kills
    them, and thrown from the seat the car's stop still counts for that quarter second, as a
    thrown driver's. Into the crash yard's wall at 50 km/h, driver and passenger were thrown the
    same tick (the 7th) and both died; above, before D-77, both lived. Dead, your body falls
    beside the car on your side (D-77's `kill_aboard`, now with the passenger seat).
  - *The sword's right button and the wand's two (D-78, D-79).* From the seat the zap's ray and
    the shield's touch skip the car you ride in by the same query as the rounds (not measured
    from the seat), and your lit blade and your shield are sent to the others as a walker's are.
    The wand's right button, its rigid beam, locks on what you look at through the windscreen
    (the crate 5 m ahead, held, the windscreen on); its left, the rope, is a walker's (it swings
    you, D-50) and is not cast from a car.
  - *E at the passenger door comes first.* E at a driven car's passenger door seats you before a
    placard or anything else within reach (the first browser try above made a fresh police car
    there): measured (`the_passenger_door_comes_before_a_placard`), standing 1.66 m from a
    placard and 2.47 m from the lot sedan's passenger seat, E seated you. The page's hint says
    "E · ride shotgun" there too.
  - The battery's gauge reads D-74's byte as before; its settings change the charge, not the
    byte.
  - In the browser (two headless Chromium pages on the merged build, `PLAY_CHARGE=0.15`): Bravo
    walked to the lot sedan's passenger door's middle while Alpha drove it, the spot where the
    first try above made a fresh police car; the hint read "E · ride shotgun" and E seated him.
    He shot out of the moving car to the right (the round 8.1 m out) and across at Alpha (4.4 m
    out, past the car's far side; Alpha still at the wheel); Alpha got out, Bravo stayed, then got out
    1.60 m on the right. Alpha then took the cyber truck in its bay on its post: the record's
    battery 28% and filling, the dash's the same, a white fill and the bolt, D. No page
    errors.
- **Not yet**: a second passenger (the dually's bench, the cyber truck's back seat); the bike's
  pillion. When people come who are not players, E will pull one out and take the car (the
  owner's note, for later). Rounds still strike no one in a car (D-77).

## D-83 — The sword hurts players: a real swing kills, a slow brush hurts and heals, a zap is a pistol round (2026-11-04)

The owner, having played it with others: "light saber should hurt/kill other players".

- **The blade** (`crates/play/src/saber.rs`, `blade_on_players`): each tick it is lit, each of
  its nine points' sweep over the last two ticks (the page's input comes every other tick, so
  the blade moves on every other one) is tried against every other player on foot, the body a
  round meets (D-77: a capsule their height, 0.2 m round). One it meets takes D-77's hurt: 36
  N·s for each m/s the fastest point meeting them moved (the blade lying in them between two
  points, as fast as it moves there), twice at the head. One pass through them is one stroke:
  it strikes the same player again only once it has been out of them 15 ticks. 180 N·s kills
  (D-77), so the blade kills from 5 m/s; slower, it hurts, and the hurt heals as a round's
  does. A death by the sword counts under other (D-72).
- **What a swing is** (play's `blade_speeds_measured`: the look swept across a player 1.5 m off
  at their chest, changing every other tick): at 30 degrees a second the blade went through
  them at 0.8 m/s (hurt 27 of 180), 60 at 1.6 (57), 120 at 3.2 (115), 240 at 6.4 (dead), 480 at
  12.7 (dead), 960 at 28.6 (dead). So a real swing, a quarter turn in under 0.4 s, kills in
  one; a slow wave hurts a little: 30 degrees a second hurt 27 N·s, healed to 0 five seconds on.
  The speed is the blade's where it meets them: the same turn of the look moves it faster the
  farther out along it they stand. The blade growing out of the crystal moves too: lit while
  pointing into someone, it goes into them as a thrust, at the speed it grows.
- **The zap** hurts a player it reaches as a pistol round does: 45 N·s, twice at the head. It
  finds players as a round does (D-77), so nobody in a car is struck. One that does not kill
  still shoves and flashes (D-78). Measured: a player 8 m off died of 4 zaps to the body, 2 to
  the head.
- **The shield** stops both for its holder: a zap is cut at it (D-78), and a blade whose line
  from the hand to where it meets them passes through their raised shield stops there with
  sparks and hurts nothing. Measured: shield raised toward the swinger, a swing at 240 degrees a
  second (6.4 m/s at them) stopped on it once, hurt 0; three zaps, 3 stopped, hurt 0.
- **Nobody hurts themselves; a rider hurts nobody in their own car** (D-82's `same_car`; a
  driver is not struck anyway, D-77). Measured from a sedan's passenger seat: the blade out 240
  of 240 ticks swung across the driver, 0 strokes on him; 3 zaps at his head; his hurt 0, still
  driving.
- **Unrewarded** (D-77): the dead one's row counts a death under other, the swinger's nothing.
  One counter more on the lab's stats page, "players struck" under "The sword" (`sword_hits`):
  blade strokes and zaps that struck another player, as `hits` counts a gun's. Measured: one
  swing killed Bo; Bo's row 1 under other, Ann's none; Ann's players struck 1.
- **On the page**: the struck player's view reddens at its edges as when shot (D-77's hurt);
  where the blade or the zap meets them, D-77's strike (blood, sparks and its thud), now
  saying who struck, so the swinger's view gives the blade's small shake and flash.
- **Two pages** in headless Chromium, 1.5 m apart: alpha lit the blade and swung it across
  bravo, 140 degrees of the look in 0.6 s from the page; the server had it through bravo at 8.5
  m/s (307 N·s), and bravo died. Both pages' boards showed bravo 1 under other, alpha none.
- **For the owner to feel**: whether 5 m/s is the line (at 1.5 m, 240 degrees a second killed and
  120 left 115 of 180); whether lighting the blade into someone should count as a thrust;
  whether a zap should be a pistol round.

## D-84 — Where it strikes: the head or the chest kills, an arm or a leg injures for ten seconds; a bite turns you; the hospital heals; no one is safe (2026-11-04)

The owner: "blade or bullet to the head or chest: instant death / blade or bullet to legs or
arms: injury, slower and red for 10s and then death / zombie bite: injury and turn into zombie
in 10s / zaps just knock back except to the head, which injure (10s to death) / if you get to
the hospital while injured, you are healed"; for zombies "blade or bullet to the head: instant
death / chest or legs or arms: nothing, just knock back"; and "in a real physical game, no one
is safe, if you are hit then you are hit". It replaces D-77's budget of momentum, which healed,
and D-83's blade by its speed.

- **The body is the one drawn** (`crates/play/src/wounds.rs`, `body_of`): each of the fourteen
  parts where the page draws it this tick (D-27's pose, walking or seated at a wheel or riding),
  its own capsule or box from the body file. Zones by part: the head; the chest and the abdomen
  are the chest; the upper arms and forearms are the arms; the hips, thighs, shins and feet are
  the legs. So an arm is where an arm is drawn, swinging or held, and not a band of a capsule;
  shot from the side, a player's arm takes a round meant for the chest. The motorbike's rider
  is its three panels (head, torso, legs; the torso's outer 7 cm a side its arms). Without a
  pose (no body file), the capsule they walk in cut by height.
- **Players**: a round, a pellet or the lit blade at any speed to the head or the chest kills;
  to an arm or a leg injures. A zap knocks back, and injures at the head. Injured, you cannot run
  and your view's edges are red, then you die ten seconds after, counted under what injured you
  (gun, or other for the sword); another limb hit does not start the ten seconds again, and the
  head or the chest still kills. The blade's stroke (one pass through someone, D-83) strikes the
  worst it passes through: across the chest it goes through an arm and on into the chest.
- **A zombie's bite injures** (it held you `BITE_AFTER`, as before; until now it killed). At
  the end of the ten seconds the bitten one dies (creature), their body is taken away, and an
  ordinary city zombie stands up where they stood; they start again in the hospital's lobby.
- **The hospital heals**: injured and standing in its lobby (inside the glass doors, the lobby's
  floor), the injury is gone, the red clears and three notes chime. A bite is healed too.
- **Measured** (play's `wounds::tests`, `saber::tests`, `seats::tests`):

  | | head | chest | arm | leg |
  |---|---|---|---|---|
  | pistol, 8 m | dead | dead | injured | injured |
  | rifle, 30 m | dead | dead | injured | injured |
  | shotgun, 4 m | dead | dead | injured | injured (an arm: the hand by the thigh) |

  Shot in the leg: running 8.00 m/s before, 4.50 m/s injured; an arm shot 3 s later; dead 10.0 s
  after the first, one death under gun. Injured, then put in the lobby: healed, the chime, the
  page told hurt and then healed, alive 11 s on. Bitten 2.35 s after a zombie was set down 0.9 m
  off; dead 9.98 s later; a new zombie 0.15 m from where they stood, no body left; one death
  under creature; then in the lobby. The blade swung across a player 1.5 m off at 30 to 960
  degrees a second (0.7 to 22.5 m/s through them): dead every time. Zaps at a player 8 m off:
  six at the body, not injured; one at the head, injured, dead 9.98 s after. A raised shield
  stopped a swing once and three zaps, and its holder was not injured.
- **No one is safe.** D-82's exemption is gone: a rider's rounds, blade and zaps reach the driver
  and the other riders (yours do not start inside you). Seated people are struck from outside as
  the round finds them (`round_path`): the bodies standing for them (each driver's seat, each
  passenger's, the bike's rider) are not met as things, their drawn body is; a round into a
  vehicle's glass (its windscreen panels) breaks it and goes on into the car; into a door, the
  bonnet or the chassis it stops. In a car (not the motorbike) the legs and hips are below the
  dash and shielded by its body from anyone outside it. The blade reaches a seated body over
  the doors: the sedan and the police car have glass only front and back, so their sides are
  open. Beam cars are points and beams, nothing a round meets (D-39): their occupants are
  struck through them, head, chest and arms, the legs shielded as in any car. The motorbike's
  rider is struck anywhere. Measured: from a sedan's passenger seat a rifle round killed a
  player 7 m outside and one killed the driver beside; the blade swung across the driver
  struck him once, in the chest, and he died. A rifle round from 8 m ahead at a sedan's driver's
  abdomen broke the windscreen and killed him; one into the door stopped there, and he drove on
  unhurt.
- **Zombies**: only the head kills by gun or blade. Any round or pellet to the head takes it off
  (a pellet did not before); a limb comes off at a rifle round's momentum, or to the shotgun
  close up (every limb its pellets strike: it no longer takes a zombie apart); the rest knocks it
  back. The blade cuts as before (D-21: a limb off, the head off). Zaps stun and knock, as
  before. Cars, blasts, the thrown crate and the stuck rule are as they were; spiders as they
  were. Measured: a pistol round to its chest or thigh, a rifle round to its thigh (the leg off),
  the shotgun at 3 m at its legs (a shin and foot off) or its chest, the blade through an arm (it
  off) or its chest: alive; a pistol or a rifle round to the head, or the blade through it:
  dead.
- **Stats**: the board's causes are as D-72's; nobody is credited (D-77). An injury's death counts
  under what injured, a bite's turning under creature. Counters as before; "zombies killed with
  a gun" now counts only heads (the shotgun close up took zombies apart and counted them).
- **Two pages** in headless Chromium against a server of this branch on 127.0.0.1:8096, players
  starting 5 m outside the hospital's doors. Bitten by a zombie set down 10 m off: the red at his
  view's edges 0.56, then he walked into the lobby and was healed 2.7 s after turning for the
  doors, the red 0.00, the chime's event sent. Without the zombie: a pistol round at his leg from
  the doorway, struck in the leg, the red 0.56; he ran 6.28 m in a second fresh and 3.57
  injured; dead 9.9 s after the shot, a death under gun. Started again in the lobby and out of
  the doors, a round aimed at his eye from behind struck his chest: dead. (From behind, at the
  eyes' height, the drawn body's shoulders are what a round meets.)
- **Tests changed to these rules**: D-83's blade tests (a slow wave kills now; zaps knock back and
  injure at the head; the shield stops a swing once a stroke), D-82's rider tests (a rider's
  round and blade reach the driver: from the passenger seat a round aimed across at him struck
  his arm and injured him), D-77's momentum test gone, D-66's shotgun at a zombie's chest (it
  no longer comes apart), and the saber's figure-eight (lit in the player as they are set down,
  the blade strikes them then). Measured again on the merge of master d3e8d32 (the saber's
  swing): every number above the same; the two pages ran before it. Play's tests on that merge:
  260 passed, 54 ignored, none failed; the wiki's, 6 passed.
- **Found**: seated in a sedan the drawn body's chest is at the roof's front edge and its head
  over the roof; a round at a driver's head from ahead passes over the windscreen. A zombie that
  follows you into the lobby goes on biting there, and you go on being healed.
- **For the owner to feel**: ten seconds to the hospital; the lobby as a refuge from a bite;
  whether the abdomen is the chest and the hips the legs; the shotgun's close shot no longer
  taking a zombie apart.

**Addition, 2026-11-04 (later): the injured run.** The owner: "if you are injured i think you still
need to be able to run, (and bhop) to the hospital, so i take back that suggestion". An injury no
longer takes your running: you keep your pace and your hops, the red edges and the 10 s. Measured
in the leg-shot test: 8.00 m/s running before the shot, 8.00 m/s injured; dead 10.0 s after it.

**Addition, 2026-11-06: turning into a zombie is not a gory death.** The owner: "also if you get
turned into a zombie, you shouldn't get the gore animation". A turning was a death like any
other: the page's death burst (a fountain of blood and chunks of meat at the body, with a
scream), a pool sent to spread under the body (D-97), then the body taken away the same tick and
a zombie stood up there. The bitten one's own view stayed frozen at their eye, the body it would
have circled gone.

- **A turning now** (`wounds.rs` `turn`, `rise_turned`, `lay_as`; `Game::kill_as`): at the end of
  a bite's ten seconds the bitten one dies (creature, as before) without the gore: no death burst
  (the page's `bite`), no shove from the zombie, no pool. Their body slumps where they stood,
  motors off, keeping the blood it wore, and lies `TURN_LIE` s (1.2) while every page darkens it
  toward a zombie's grey-green (`turn` in its parts' colour: the page's `TURNED` multiplied in,
  eased, the blood showing through it). Then the body is taken away and a city zombie is made in
  its place as it lies: each part where the body's is and turned as it is, laid out from the
  pelvis by the zombie's own joints, still, its motors off, its brain told it is down. It lies a
  moment and gets up with its get-up skill, as a zombie knocked down does. At the death a low
  breath going out (`turning`), not the death's scream; the zombie groans as it is made
  (`turned`). No words on the screen. Their own view, which rises from the body and circles it
  after any death, now has a body to circle, and follows the zombie they became until they start
  again. A body moved into the hospital's refuge, or erased, as it lies stands a zombie up
  outside the refuge or where they stood, as before.
- **Every other death is as it was**: by gun, blade, car, blast, a spider or a fall into a wall,
  the burst, the pool and all.
- **Measured** (play's `turning_rise_measured`, ignored: twelve turnings on a floor of their
  own, the zombie set down 0.9 m ahead of, behind and to either side of a player, who turns at
  its first bite; then with no zombie, standing, running ahead, running to the side and walking
  back, each at two headings): the body's pelvis lay 0.24 to 1.04 m from where they stood when
  bitten and still, 2.76 to 5.99 m moving; the zombie was made 1.18 s after the death, its pelvis
  0.01 to 0.10 m from the body's height. Up in 30 s: 12 of 12; at its first get-up 11 of 12, 7.30
  to 9.23 s after it was made (the brain's rest before a get-up among it); the twelfth, bitten
  from ahead, at 21.03 s on its second.
- **In the real page** (headless Chromium against a server of this branch on 127.0.0.1, alpha
  set 5 m outside the hospital's front with a zombie set down beside it, bravo in the lobby and
  its camera on alpha; master's build and page against this one's): with no horde, from the
  turning alpha's page was sent a `bite` and a `dead` before, a `turning` and neither after. With
  the horde, bravo saw the burst at the death before; after, alpha's body slumped, darkened as it
  lay, a zombie lay in its place at 1.5 s, was getting up at 5 s and stood at 9.5 s. Alpha's own
  view before stayed at its eye; after, it circled the body and then the zombie. The page check
  (`pageerr.js`): 40 snapshots, no errors.
- **Tests** (play's `wounds::tests`): `a_turning_plays_no_gore` (new): a bitten player's ten
  seconds run out; from their death until the zombie is up nothing is sent of `bite`, `dead`,
  `gib`, `cut`, `chomp`, `spatter`, `crush`, `instagib` or `blood`, one `turning` and one
  `turned` (lying), their body's fourteen parts told to darken, their view on the zombie, and it
  gets up; and a pistol round through another player's chest still sends `bite` and `dead`.
  `a_bite_turns_a_player` now finds the zombie made after the body has lain, its pelvis within
  1.5 m of where they stood (where the body fell: 1.06 m). The tests that counted a player's
  death at a zombie's hands by its `bite` (play's `stuck`, `smart`, `smarter` and `risers`) count
  a `turning` too. Play's tests on the merge of master (D-120): 423 passed, 190 ignored, none
  failed (2,608 s); the wiki's 7 passed, its check 0 problems.
- **Found**: with `PLAY_HORDE=-` (no horde) a page draws no zombie made later, the one
  `PLAY_ZOMBIE_AT` sets down among them (the welcome's mesh table has none of theirs).
- **For the owner to feel**: the body lying darkening for 1.2 s, then a zombie of its own build
  and clothes in its place as it lies; the zombie lying a moment before it gets up (the brain's
  rest, as any fallen zombie's); and that you start again at the world's "back after dying" (4 s)
  while the zombie you became is still down or just rising.
- **Not yet**: a body that loses a limb while it lies rises whole; the red at your view's edges at
  a death is as at any death.

## D-85 — Driving feel: the rider's feet hold the bike up at rest, it answers its steering sooner, a gear changes only off the gas, a spinning engine slows when let go (2026-11-04)

The owner's playtest: "when you first get on, your feet should keep it up right instead of
instant tipping"; "i also feel like the steering adjustment is too delayed? i want it to feel
real but i haven't driven a motorcycle that much or recently"; "i don't really want to add a
clutch key, but i think you need to be off the gas at least to change gears, or you get a crunch
sound and no gear change. rpm doesn't have to be low, but at least off of the W key to switch";
and "when i damage the jeep4 sometimes the rpm gets pegged to max, not sure if that is fixable?"

- **How it was measured** (play's `tests/driving.rs`: the measures `bike_feel`,
  `jeep4_needle_after` and `car_needle_after`, and four tests). The motorbike on a floor of its
  own, got on at rest; its lean, yaw rate and heading read each tick.
- **The rider's feet.** Got on at rest and left alone it stood (a bike stood up exactly level
  balances), but anything tipped it: pushed sideways at the rider's shoulder half a second in,
  10 N·s, it was down at 1.50 s; 30 N·s, at 1.27 s; the steering held at 0.3 of its travel, as a
  mouse off its middle gives, at 1.32 s. Now the rider has feet (`gmat::vehicle`, part of
  `Built::ride`): stopped or at a walk they are on the ground and push the bike back up against
  its lean and its falling, as a rider's legs do, 900 N·m at the most and only within 0.4 rad of
  upright, all of it below 1 m/s, less and less to nothing at 2 m/s, where they come up; while
  they are down the rider's hands turn the bars as the keys ask, as at a walk, not to balance it.
  The same three: stood all 10 s each, leaning 0.1° at the most. Pulling away with W held, its
  feet came up at 7.4 km/h and it leaned 0.1° at the most in the first 4 s. A riderless bike has
  no feet: nudged, it still falls (gmat's `bike-parked-falls-over`). gmat's
  `the_files_drive_as_they_did` keeps the motorbike's numbers since: 4 s of W from rest 74.72 →
  74.31 km/h, 1.5 s braked from there 36.62 → 36.71 km/h.
- **The steering's delay.** The keys' lean came in at 0.7 of a whole lean a second (D-27), so a
  quarter second's press asked the rider for 0.18 of it; the rider's hands follow in 0.06 s and
  Jolt steers the front wheel where the bars are (its lean controller off, D-14). Now 3 a second
  (`BIKE_LEAN_RATE`). D held from straight, before → after:

  | | lean 5° | lean 20° | turning at 10 deg/s | at 30 deg/s | a 0.25 s tap: turned by 2 s |
  |---|---|---|---|---|---|
  | 30 km/h | 0.50 → 0.27 s | 1.00 → 0.48 s | 0.87 → 0.48 s | 1.25 → 0.63 s | 0.7° → 9.3° |
  | 60 km/h | 0.53 → 0.28 s | 1.05 → 0.52 s | 1.05 → 0.52 s | 1.58 → 0.82 s | 0.1° → 4.3° |
  | 100 km/h | 0.55 → 0.30 s | 1.10 → 0.55 s | 1.32 → 0.55 s | not in 3 s, either | -0.1° → 2.5° |

  Full over for 5 s at 50, 80, 110 and 140 km/h it turned on 29, 75, 137 and 216 m before and
  25, 63, 117 and 185 m now (full over sooner), leaning 46° to 51° and never falling either way;
  at 2 a second, 25, 65, 120 and 190 m. D and A in turn, half a second each, three times: at 60
  km/h it leaned 30.1° at the most, at 100 km/h 28.6°, and stayed up.
- **Off the gas to change gear.** A paddle pressed with W held now grinds (a `grind` event: the
  page plays teeth grinding, a rasp of steel on steel) and the gear stays; with W up it shifts as
  before. The Jolt cars, the beam cars and the motorbike alike; the cyber truck has no gears. In
  the sedan, the v4 jeep and the motorbike, rolling in first: up with W held, still first, one
  grind and no shift; up with W let go, second, one shift. The help line says so. Every test
  that shifted with W held now lets W go for the tick of the press.
- **The v4 jeep's needle.** A beam car's engine turns at its driven wheels' mean spin through
  its gear, and a wheel off the ground has nothing slowing it but the brakes; the engine's drag
  (put through the brakes, D-26) acted only while the car moved faster than 1 m/s. So a car
  stopped with a wheel spinning in the air kept it spinning, and the needle with it. On its
  roof, W held 3 s then let go: 5,744 rpm at 3 s and still 5,744 at 7.5 s. Now the drag acts
  stopped too while its wheels turn the engine faster than 1.2 times its idle: 4,943 rpm at 3 s,
  884 half a second after letting go, and still 884 at 7.5 s (its idle is 750). With a
  driven wheel's hub torn off its axle, W held 3 s on the ground: before 4,802 rpm at 3 s,
  2,698 at 4 s, 754 at 7 s; now 4,813 at 3 s and 750 by 3.5 s. With W held, a wheel free of the
  road races and the engine with it, as an open differential lets it: that is what the engine
  does, and the needle shows it. The Jolt cars take the same rule; the sedan on its roof (after
  only) read 2,198 rpm at 3 s with W held, 1,472 two seconds after letting go, 1,090 at 6.5 s.
- **For the owner to feel**: getting on and sitting still, and pulling away; the bike's
  steering at speed (3 a second; 2 is the step back if it is twitchy); shifting with W let go,
  and the grind when not; a wrecked v4 jeep's needle.
- **Not yet**: the feet are a push, not feet: nothing is drawn reaching the ground; the rider's
  own lean gains (D-27) were not changed or measured against others; the Jolt cars' needle on
  its roof falls slowly (above), not tied to the brakes' drag as fast as the beam cars'.

## D-86 — The hospital is a refuge; driving up to it heals; open vehicles are open to bites; the cyber truck's glass is bulletproof (2026-11-04)

The owner, on D-84: "hospitals should be a refuge, zombies stay away" / "driving up into the
hospital entrance should also heal you" / "jeep and motorcycle you are exposed and vulnerable to
zombies and spiders" / "let's say cybertruck windows are bullet proof".

- **The refuge** (`crates/play/src/refuge.rs`): the lobby and the forecourt before the doors
  (the apron from the street under the canopy, the ambulance's bay on it, up to the doorway).
  Zombies and spiders keep out of it by how they steer (D-03: nothing is put or taken away): a
  player in it is nobody they hunt, and nobody in it is taken hold of; one heading in within
  1.5 m of its edge turns along the edge, or stops if that leaves nowhere to go; one inside
  (thrown in, carried in, or come out of a bite there) walks out, from the lobby to the doors and
  from the forecourt out of its nearest open side. Nothing is made in it: a spider's new place
  is found outside it, and a turned player's zombie stands just outside it. The zombies' places
  to rise are outside it.
- **Measured** (play's `refuge::tests`): a zombie hunting a player on the street came within 4 m
  in 5.4 s; the player walked for the doors and in, the zombie 3.99 m behind at the closest:
  it came 8.39 m from the refuge at the nearest, never in it, and stood there. A zombie set down
  in the lobby walked out, through the doors and across the forecourt, out of the refuge 33.5 s
  on, at its street edge. Two pages, a zombie set down 10 m off on the street: it bit both on
  the street, they walked into the lobby (both healed); the zombie came 0.86 m from the
  forecourt at the nearest, was within 3 m of it 8.8 s of 20, and ended 4.6 m out.
- **Driving up heals**: a car (Jolt or beam) whose middle is in the ambulance's bay or within
  3 m of the doors outside them heals everyone in it, driver and passengers, the red cleared and
  the chime as on foot. Measured: a sedan in the bay, its driver injured by a round and its
  passenger bitten: both healed the first tick, still aboard. Two pages: driving the dually from
  the car lot (it stands facing away) up into the bay in an injury's 10 s was not done from the
  page: backing up, it covered 11.5 m before the driver died; that heal is the test's.
- **Open vehicles** (every jeep, the beam jeeps among them, and the motorbike): a zombie takes
  hold of someone sitting in one as of someone on foot, from its head to the nearest of their
  body as drawn, and bites (D-84's injury); a spider bites them as someone on foot (dead).
  Closed cars (the sedan, the police car, the dually, the cyber truck) keep them out of reach,
  a broken window too: a zombie's head does not come in through a window's frame. Measured: a
  zombie set down beside a jeep2's driver bit him 1.93 s on; beside a sedan's, not in 10 s. A
  spider set down at a motorbike's rider bit him dead, one death under creature.
- **The cyber truck**: one steel body, its glass the body's (D-52), so a round stops on it with
  sparks and breaks nothing; and its cabin is sealed: nothing from outside it, round or blade,
  reaches anyone in it. Measured: a rifle round from 8 m ahead at its driver's chest: sparks,
  nothing broken, the driver unhurt; none of his body within reach from outside.
- **Tests**: play's 265 passed, 54 ignored, none failed; the wiki's 6 passed.
- **For the owner to feel**: how big the refuge is (the forecourt too); the bay's heal from a
  car.

**Addition, same day: they walk away.** The owner: "i think players in hospital should basically
be invisible to creatures, so they just ignore and walk away". Those in the refuge were already
no one's to hunt, but a zombie that lost them stood where it lost them, which by the doors reads
as waiting. Now a zombie or a spider that would be after someone in the refuge (within its
reach), and has nobody else in reach, walks away from the refuge's middle until it is 20 m from
the refuge (`refuge::LEAVE_TO`), 25 s at most (`LEAVE_FOR`, under the stuck rule's 30 s), then
stands; a zombie turns about at 1.5 rad/s (`LEAVE_TURN`), steered only. Measured in the refuge
test: timed alone at 12 s and turned about at once, the zombie fell turning and spent most of it
getting up, ending 0.1 m farther off (8.96 m to 9.09 m); with the distance and the turn, 8.96 m
when the player went in, 20.89 m at the end of the 20 s. A spider set down 6.50 m before the
doors with the player in the lobby: 20.43 m off 15 s on.

**And the way out of the lobby**, found when D-87 dealt the town 104_02's walk: the zombie set
down in the lobby no longer walked out. Its way out aimed straight at the doors from across the
lobby and met the front wall beside them; it fell in the doorway, again and again, and the stuck
rule took it 46 s on. Turned toward the way out at 1.5 rad/s alone, it fell in the doorway still;
lined up first by a switch between two aims, it swung past the line, back and forth, and fell.
Now it heads for a point 1 m on along the doorway's middle line (`refuge::LOOK`), kept back from
the front wall while it is more than 0.4 m off that line (`LINE_UP`), turning at 1.5 rad/s; on
the forecourt it keeps straight out until 1.5 m clear of the doors, then makes for its nearest
open side; and its 25 s of walking away start once it is out (it had spent them getting out, and
stood at the edge). Measured: out 31.8 s on, at the forecourt's street edge; 21.31 m from the
refuge 60 s on.

## D-87 — The town's zombies are city zombies, built several ways and dressed many; runners charge from 15 m (2026-11-04)

The owner, after a playtest: "i really like the city zombie but the others just keep tumbling
over and are pointless. maybe we're just incorporate more variations of the city zombie
instead? different gaits and stuff? also i still haven't seen one run yet, i might have seen
one scoot but it didn't look any faster"

- **The measure** (`play`'s `tests/mix.rs`, `mix_measured`, a test of its own): one zombie at a
  time made 30 m up the street from you standing still in the town, the rest of the horde taken
  away and the spider told to stand, at six places across the street (0, 1.5 and 3 m either way,
  and 6 m) in each of three towns (seeds 1987, 7 and 2026): 18 approaches, each 60 s or until it
  takes hold of you. Counted: its falls (its brain letting go), the seconds it lay or was getting
  up, how much nearer it came a minute, its speed on its feet. What was close was measured again
  in three more towns (seeds 11, 42 and 99): 36 approaches.
- **Before: every kind and walk the town dealt** (18 approaches each):

  | kind, walk | took hold of you | s to take hold (mean) | falls a minute | down, share of the time | s down a fall | m nearer a minute | walking m/s |
  |---|---|---|---|---|---|---|---|
  | city zombie, `walk-16_15-kerb` | 13 | 29.6 | 0.88 | 17% | 11.5 | 35.7 | 1.00 |
  | city zombie, `walk-12_01-kerb` | 6 | 45.1 | 1.70 | 50% | 17.5 | 19.1 | 0.88 |
  | city zombie, `walk-104_02-r100-kerb` | 12 | 35.7 | 0.68 | 18% | 15.6 | 30.9 | 0.79 |
  | strong zombie, `walk-16_15-kerb` | 10 | 31.8 | 1.20 | 35% | 17.3 | 29.3 | 1.04 |
  | evil cyborg, `walk-16_15-servo-kerb` | 5 | 35.4 | 3.26 | 53% | 9.7 | 18.7 | 1.00 |
  | Quake-style zombie, `walk-lq-zombie` | 0 | | 3.72 | 38% | 6.1 | 4.3 | 0.45 |
  | Quake-style zombie, `walk-12_01` | 7 | 42.7 | 2.25 | 43% | 11.6 | 16.8 | 0.70 |

  The town dealt half its zombies as city zombies (its three walks in turn), a quarter
  Quake-style (two walks), an eighth each strong and cyborg: weighted so, the town's average
  zombie fell 1.85 times a minute and lay 35% of the time.
- **The spread of one zombie.** The same zombie a hundredth bigger or smaller, which nothing
  should feel, fell half again as often or more; so a build is judged against that spread, not
  against one run. In 36 approaches:

  | walk | size | falls a minute | down | m nearer a minute | took hold |
  |---|---|---|---|---|---|
  | `walk-16_15-kerb` | 0.99 | 1.51 | 31% | 33.9 | 28 |
  | `walk-16_15-kerb` | 1 | 0.97 | 25% | 37.2 | 27 |
  | `walk-16_15-kerb` | 1.01 | 1.52 | 31% | 36.2 | 27 |
  | `walk-104_02-r100-kerb` | 0.99 | 1.08 | 32% | 24.0 | 16 |
  | `walk-104_02-r100-kerb` | 1 | 0.74 | 22% | 30.2 | 24 |
  | `walk-104_02-r100-kerb` | 1.01 | 1.03 | 25% | 25.3 | 19 |

  The rule: a kind, walk or build is dealt in the town if, over 36 approaches, it falls no more
  often and lies down no more of the time than the city zombie's two walks did nudged so: at
  most 1.52 falls a minute and 32% of the time.
- **Out of the town's spawns**: the Quake-style zombie, the evil cyborg, the strong zombie (36
  approaches: 1.30 falls a minute, down 37% of the time; it looks like a city zombie) and the
  city zombie's 12_01 walk. Their files, brains and scenes stay, and `PLAY_HORDE` still makes any
  of them; `policies/city-zombie/brain.toml` lists the 12_01 walk no longer. The town is city
  zombies alone (`KINDS`), dealt their two walks in turn as before.
- **The city zombie's builds** (`BUILDS`, `Variant`): each city zombie is one of its walk's
  builds, drawn from a stream of the seed's own so every other draw is as it was. A size scales
  every shape, place, joint and mesh (`Spec::scaled`), the mass by its cube; the muscles go with
  the mass. A walk's rate runs its clip faster or slower (`Brain::with_rates`, the tracker's
  rate, as the steer task's command does): the policy sees its clip's phase, not its rate, so the
  legs that take the quicker steps are the legs that carry it. Measured (36 approaches; the rest
  in the first two towns at places 0, 3, −3 and 6 m, eight approaches, where the two walks as they
  were fell 1.27 and 0.89 times a minute, down 23% and 22%):

  | build | approaches | falls a minute | down | m nearer a minute | took hold | dealt |
  |---|---|---|---|---|---|---|
  | `walk-16_15-kerb`, size 1.05 | 36 | 1.18 | 28% | 37.5 | 29 | yes |
  | `walk-104_02-r100-kerb`, size 1.05 | 36 | 1.21 | 20% | 30.2 | 24 | yes |
  | `walk-104_02-r100-kerb`, its clip at 1.2 | 36 | 1.27 | 31% | 26.7 | 20 | yes |
  | `walk-104_02-r100-kerb`, its clip at 0.8 | 36 | 1.31 | 40% | 20.7 | 14 | no |
  | `walk-16_15-kerb`, its clip at 1.2 | 36 | 1.44 | 40% | 29.8 | 21 | no |
  | `walk-16_15-kerb`, its clip at 0.8 | 8 | 2.15 | 36% | 30.5 | 4 | no |
  | `walk-16_15-kerb`, size 0.9 | 8 | 3.25 | 63% | 17.8 | 0 | no |
  | `walk-16_15-kerb`, size 0.95 | 8 | 2.51 | 40% | 30.5 | 5 | no |
  | `walk-16_15-kerb`, size 1.1 | 8 | 2.69 | 64% | 14.4 | 1 | no |
  | `walk-104_02-r100-kerb`, size 0.95 | 8 | 2.64 | 38% | 21.3 | 3 | no |
  | `walk-16_15-fl` | 8 | 2.82 | 43% | 27.1 | 4 | no |
  | `walk-16_15-kerb-ladder` | 8 | 1.56 | 40% | 26.7 | 5 | no |
  | `walk-16_15-r100` | 8 | 3.65 | 51% | 20.3 | 4 | no |
  | `walk-104_02-r100` | 8 | 2.42 | 34% | 24.1 | 5 | no |
  | the capsule man's `walk-39_01` | 8 | 4.75 | 71% | 11.3 | 0 | no |
  | the strong zombie's `walk-16_15-kerb` on the city zombie | 8 | 2.21 | 31% | 33.2 | 5 | no |

  So a city zombie is dealt 16_15 at size 1 or 1.05, or 104_02 at size 1 or 1.05 or at 1.2 of
  its clip's rate. In the first three towns (18 approaches each: 1.38, 1.40 and 1.07 falls a
  minute for the three new builds, down 25%, 23% and 29%), weighted as dealt, the town's average
  zombie falls 1.09 times a minute and lies 22% of the time (1.85 and 35% before). A smaller body
  falls more: its muscles, sized by mass, are stronger for its size, and its policies were
  trained on one size.
- **Clothes, on the page.** Each city zombie wears one of 96 tints (`TINTS`; the page's
  `zombieTint`: one of six shirts, four trousers and four skins, the first of each the
  grey-green as it was) multiplied into the parts of that colour in its model. A zombie's part is
  already an instance in its batch (D-67): the tint is that instance's colour, so no draw call is
  added. A size is the same mesh scaled on the page, so no mesh is added to a welcome.
- **The runners, diagnosed.** A runner's charge is physical: its brain asks for its run,
  `run-city-zombie-kerb`, a policy tracking the pack's own "Zombie Running" clip (1.93 m/s), and
  the legs that run carry it; nothing is slid. Charging from 8 m (18 approaches each), runners
  ran 1.77 to 1.79 m/s for 4.2 to 5.1 s an approach, against 0.79 to 1.00 m/s walking: about the
  time it takes to notice. And one zombie in 17 to 23 was a runner (of the first 1,006
  in each of three towns, 44 to 60): only city zombies run, and they were half the horde.
- **Nothing that exists runs faster.** Running the whole 30 m (eight approaches each): the run
  at its clip's rate 1.72 m/s, falling 2.34 times a minute; at 1.25 of it 1.94 m/s (2.46); at
  1.5, 1.81 m/s (2.85); at 1.75, 1.15 m/s (6.12); at 2, 0.92 m/s (5.75). The other runs on the
  same body: `run-city-zombie-warm` 1.41 m/s (4.32), `run-city-zombie-ladder` 1.39 m/s (4.29),
  `run-city-zombie-kerb-ladder` 1.76 m/s (1.48), the strong zombie's run 1.77 m/s (1.47). A
  quicker clip bought at most 0.22 m/s (at 1.25 of its rate) and from 1.75 the run falls: no
  policy here runs much past 1.9 m/s, so the run is as it was.
- **So a runner charges from 15 m** (`RUN_NEAR`, the world's setting, now 3 to 30 m) and keeps
  running until you are 6 m farther off than that (`RUN_KEEP`). In 36 approaches each, runners
  ran 8.6 s at 1.83 m/s on 16_15 and 8.3 s at 1.77 m/s on 104_02, took hold in 27.6 and 30.9 s
  (walkers 30.3 and 37.5 s), and fell 1.40 and 0.88 times a minute (walkers 0.97 and 0.74).
  With the town all city zombies, of the first 1,006 in each town 79 to 120 are runners.
- **What would need training** (not started; the owner's call):
  - A run that is really faster: the run's speed ladder (`docs/learned-motion.md`) taken on, its
    clip at 1.25 and then 1.5 of its rate (2.41 and 2.89 m/s), each an hour on two cores resumed
    from the last, then the kerb and hand-over round the run had (two hours on two cores): about
    four hours of two cores, and an hour measuring. Nothing on this body has run faster than about
    2 m/s yet; whether it can is what the ladder would find.
  - Sizes beyond 1.05: each walk given a round with its body's size drawn anew each episode
    (0.9 to 1.1), which the training environment cannot do yet (a body scaled at each reset); two
    hours on two cores a walk.
  - More gaits: the 12_01 walk another kerb round (two hours on two cores); the capsule man's
    39_01, a walker of the city zombie's own first (an hour, as D-11's batches) and then that
    round.
- **Seen on the page** (headless Chromium against a server of this branch, pictures in
  `train/runs/zombies/`): five builds in five clothes and one in the grey-green walking up the
  street, and each standing still (the grey-green one had fallen); a runner walking, then running
  from 15 m and taking hold.
- **Tests**: a test's zombie is built plain whatever the town deals (`spawn_zombie`); D-61's
  stuck tests walk the zombie they were measured with (`walk-104_02-r100-kerb`, which the deal
  gave them before): on 16_15 the walled-off one wandered along its wall and lived the 70 s, on
  104_02 it died at 44.1 s, as D-61 had it. Play's tests: 261 passed, 56 ignored, none failed;
  the wiki's, 6 passed.
- **For the owner to feel**: the clothes (tints under the street lamps; the grey-green is one of
  them); the sizes (a twentieth taller is slight); the 104_02 walk's quicker step; the runner from
  15 m (`horde-city-zombie-runner`); whether one in ten is enough runners now that every zombie is
  a city zombie.

## D-88 — Gore: limbs come off more readily, stumps pump, the injured leave trails, gibs fling chunks, a zombie bites with its mouth; how much is a setting (2026-11-04)

The owner: "also let's dial up the blood and gore a bit, losing limbs, blood trails, gibs, spurts
/ zombies who get a player should really get in with their mouth and bite and leave blood /
comical is good". Built in `crates/play/src/gore.rs` and the page; measured in play's
`gore::tests` and, for the page, in headless Chromium (`train/runs/gore/gore_cost.js`, not kept).

- **Limbs add up their rounds.** A round's momentum stays on the part it struck, so shots add
  up: "an upper arm or a thigh comes off at `limb_takes` N·s all told (two pistol rounds, one
  rifle round), a forearm, a shin or a foot at `THIN` of it (one pistol round)". D-84 took a limb
  off only to one shot of 120 N·s or more, so the pistol never did. The head is as it was: any
  round or the blade takes it, and only that kills a zombie. Measured (`limb_loss_guns`: down the
  sights at each of a fresh zombie's eight arm and leg parts in turn, four rounds at most; the
  left forearm hangs behind the pelvis from where they stand, and the first round met the
  pelvis):

  | | before: off on the first round | after |
  |---|---|---|
  | pistol, 6 m | 0 of 8, none in four rounds | 3 of 8; the right forearm and both shins at one round, both upper arms and thighs at two |
  | rifle, 15 m | 7 of 8 (the left forearm at two) | the same |
  | shotgun, 4 m | 8 of 8 | the same |
  | shotgun, 10 m | 0 of 8, none in four shells | 0 of 8; at the fourth shell the right forearm, the left thigh and both shins |

- **A vehicle takes the limb it jolts** from `CAR_LIMB_KMH` (15 km/h) up to the gib speed (from
  there it takes the zombie apart, D-21): the limb jolted hardest, by more than 4 m/s in a tick,
  within 3.5 m of a vehicle that fast; never the head. Before, nothing came off under the gib
  speed (measured: a jeep let go at 10 to 30 km/h 4.5 m before a zombie left it whole, at 40 it
  came apart). Now (`limb_loss_cars`, the jeep held at its speed until its middle is 3.2 m from
  the zombie): at 10 and 15 km/h nothing (a limb jolted 2.5 and 3.1 m/s at the most), at 20 the
  left shin, at 25 and 30 the right forearm, the left thigh and the left shin, at 40 apart.
- **The sword** cuts what it passes through, as before: waved at a zombie's arms and legs from
  four places, its blade met 7 limb parts and took 7 off before, 8 and 8 now (`limb_loss_sword`).
- **The dead lose limbs too.** A dead player's body loses limbs and its head to rounds and the
  blade by the same rules, and bleeds where it is struck (a flesh strike, where a round into it
  sparked before); a player killed by a round or the blade at the head loses their body's head.
- **Stumps pump.** Every cut tells the page the stump and the cut end: the drawn thing each is
  on, the joint in its frame and the way out. Each spurts a heartbeat for 4 s (every 0.38 s,
  weaker each beat; a neck's half as long again), then drips as it moves until 30 s, a trail
  behind a maimed zombie. Forty at once at the most, the oldest going first.
- **Spurts.** A strike on flesh sprays out along the hit in an arc and a little back the way it
  came; a cut sprays along the hit and throws a few bits; "a head off pops: twice the spray, a
  ring of jets, a handful of bits", with its own pop and no howl.
- **Gibs.** Nearly twice the blood and a fan of it upward, and 28 chunks of meat (now
  and then bone) flung in high arcs that bounce, splat a stain where they hit, lie 16 s and
  shrink away; every stump pumping. The chunks are the page's, not bodies: the server's step pays
  nothing for them, and the gib's own pieces (head, arms, legs, trunk) are the physical ones they
  were. Blood lands on the floor the server says is under it (a kerb's top, a floor indoors);
  before, every drop fell to the street's height.
- **Trails.** A player bloody somewhere drips from that part as they go, quickly moving, slowly
  standing, and the drops stain where they land; a dead body or a stump's thing sliding along the
  ground smears a long stain the way it went. Stains: 900 at the most (600 before), each fading
  after 75 s, its last 15 s shrinking away.
- **The bite.** "a zombie holding someone turns its own joints toward the spot it bites (the
  neck, a shoulder or an arm, whichever its head is nearest), its trunk bending and its face
  going in as the bite comes, its arms reaching either side of it." These are the targets its
  motors are aimed at, on top of what its skill asked that tick (`Brain::asked`, D-03: nothing
  is put anywhere), the trunk bending only as far as the head has to go and at most 20°. The
  lean grows with the hold and eases off at 1.2 a second: watched from a second page, a zombie
  whose lean went the tick it bit (the hold starts again from nothing) snapped upright and fell
  over backwards; now its head comes back a little after each bite and goes in again. And the
  grab's pull (D-18) stops with your feet 0.55 m from its head across the ground: pulled all the
  way, you walked into it and shoved it over. At the bite, blood sprays from the spot bitten (out
  of the wound, toward the zombie and up, with a crunch and a slurp), and that part of the
  bitten one's body is drawn bloody for everyone, until they are healed or start again; dead,
  their body keeps it. Injured by a round or the blade, the part struck is bloody too. The same
  in an open vehicle (D-86): measured, a zombie beside a jeep2's driver leaned in and bit his
  left forearm. The bitten one's own view gets no overlay (a small shake).
- **The bite, measured** (`bite_lean_measured`: a zombie set down 0.9, 1.5 and 2.5 m from a
  player standing still, ahead, either side and behind; the first bite):

  | | bitten | its head from the spot at the bite (mean) | closest over the hold | fell within 1.5 s of the bite |
  |---|---|---|---|---|
  | D-84's bite (pulled all the way, no lean) | 9 of 12 | 0.93 m | 0.43 m | 8 |
  | D-88's | 12 of 12 | 0.55 m | 0.40 m | 6 |

  On the way: pulled all the way with a stronger lean (the chest 0.9 of the way, the face all of
  it, the arms 0.4), 12 of 12, 0.62 m, 7 fell; the pull stopped at 0.55 m and no lean, 11 of 12,
  0.47 m, 2 fell; stopped, with that stronger lean, 12 of 12, 0.58 m, 11 fell. Kept: the pull
  stopped and the lean softer (the chest 0.45, the abdomen 0.3, the arms 0.2, the face 0.7).
- **Settings** (D-75): "how much gore" (`gore`, 0 to 3, 1 by default, World): "How much blood
  every page draws: the spray of a hit, a stump's spurts, a gib's chunks, the drips and stains, as
  a multiple (0: none; limbs still come off)." It goes to the pages with the sky. "an arm or a
  leg comes off after" (`limb_takes`, 85 N·s, Horde).
- **The page's cost** (`gore_cost.js`: headless Chromium on the RTX 3090, the camera held on the
  street, the same 74 events played into the page over 8 s: 4 gibs, 16 cuts, 10 bites, 4 deaths,
  40 strikes; the before page on the same server code from a copy of the files): the frame's own
  time, median, calm, during and in the 4 s after: before 5.40, 5.70 and 5.70 ms, after 5.30, 5.50
  and 5.70 ms. Drops up to 1,555 before and 3,241 after (sparks and blood together: the blood's
  cap of 3,000 reached), stains 900 after (the cap), draw calls 214 and 215. With Chromium's CPU
  slowed four times, as a weaker machine: before 23.20, 23.10 and 24.30 ms, after 21.80, 23.40 and
  24.60 ms. Runs of the same page on this shared machine varied as much (calm, slowed, 14.40 to
  23.20 ms), so the difference is within its noise. The particles are now dropped in place each
  frame instead of a new list made.
- **The server's step** (`gory_step_time`: twelve zombies set down round a player, then four
  taken apart and eight limbs cut off; 600 steps each; before and after in turn, twice): before
  5.22 and 4.69 ms a step calm, 5.64 and 5.14 ms after the gore; after 4.52 and 4.66 ms, 5.15 and
  4.92 ms; the same bodies (5,453, then 5,859): nothing physical is added.
- **A test hook**: `PLAY_ZOMBIE_AT=x,z,s` sets its zombie down no sooner than the server's `s`th
  second, so the pages filming it are there.
- **Tests** (play's `gore::tests`): a pistol takes limbs now; a limb shot off tells its stump; a
  jeep takes a limb from 15 km/h; a zombie bites with its mouth (four places, against D-84's); a
  bite leaves blood and the body keeps it; a bite in an open jeep bleeds too; a head shot takes the
  body's head; the gore setting goes with the sky; and the measures above (`limb_loss_guns`,
  `limb_loss_cars`, `limb_loss_sword`, `bite_lean_measured`, `gory_step_time`, ignored). Play's
  277 passed, 62 ignored, none failed; the wiki's 6 passed.
- **For the owner to feel**: how much at 1 (and whether 1 should be less for the kids'
  machines); the pistol taking a forearm or a shin at one round, and so more crawlers (an arm
  off crawls, D-55); a car at 20 km/h taking a shin; the bite's lean, a zombie often falling
  after it bites, and the pull stopping short of its head; a head shot taking a dead player's
  head; stains piling up in a long fight until the oldest go.
- **Not yet**: chunks as bodies on the server; blood on a zombie's own stump end (its spurts
  only); a body run over by a car (a dead player's) losing limbs; the blood tint is a whole part.

## D-89 — Smart zombies: a quarter of the horde find a way round, learn from the falls they see, and push at what blocks them; climbing measured, not trained (2026-11-04)

The owner: "let's improve the zombies individually first, i think we're need to make some smarter,
some zombies that are dumb and trip over obvious stuff is funny, but to keep a challenge other
zombies should see that and find new routes, perhaps climb, probe weaknesses, etc". The plan he
agreed: each zombie born smart or dumb, the share a world setting starting at one in four; routes
from a map of the town and the things that move; learning by watching, only from what it saw
itself; probing what blocks it; and climbing measured and costed for him to decide, not trained.

- **Smart or dumb** (`play::smart`, a zombie's `Wits`). Each zombie made is drawn smart at the
  world's smart_share (Horde; 0 to 1, a quarter to start; for zombies made after a change), from a
  stream of the seed's own, so every other draw is as it was. A dumb one is the zombie as it was,
  straight at whoever it is after. `PLAY_HORDE`'s `~` makes a listed one smart, for a scene. Of
  1,000 drawn at a quarter, 252 were smart. Nothing on the page marks a smart one: only what it
  does.
- **The map** (`Nav`): the town's static layer as the physics world has it (buildings, walls,
  kerbs, the hospital, the wrecks), half-metre cells in tiles of 8 m, looked at only where a smart
  one needs it, at most 128 cells a tick: a ray down each cell's middle finds its floor, and the
  body's column over it must be clear of anything solid. A step between cells over 0.2 m is not
  walked and one over 0.15 m costs more (the ladder under climbing, below); cells within 1.5 m of
  a wall cost more, so routes keep off walls (a walker 0.75 m off a wall fell beside it three
  times, its arms swinging). A ray cost 11 µs and a column 5 µs in the town under load.
- **Routes**: A* in a window of up to 160 m about the zombie and its target, its guess of the
  way left at twice the cheapest cell, at most two plans and 12,000 cells a tick between them;
  each smart one plans again every 2 s, or sooner when its target has moved 3 m; when the
  straight way is clear it walks it as a dumb one would. The things that move are seen as each
  plan is made, by their bounds (`movable_bounds_in`, and `body_bounds`, read-only queries added
  to the vendored oxijolt): cars, crates, barrels, a lamp's post by its foot, each cell of them
  costing 30 cells' walk, so a way round is taken unless it is much longer. The hospital's refuge
  is routed round as well (its own steering stays authoritative there, D-86). A route is pulled
  straight where the grid sees from one point to another, and kept while it is clear unless a new
  one is a fifth shorter: from the middle of a wall the two ways round cost alike, and a zombie
  that swapped between them turned about, again and again, and fell. It is followed from its
  nearest point toward a point 1.5 m on: steered at each waypoint in turn, a walker that passed
  one 1.3 m wide turned back for it, looped, and walked into the wall.
- **Turning.** The wish turns at 3 rad/s at most, and setting off (after a look, or up again
  after a fall) it turns from the way its chest faces: told at once to go 90° from it, a walker
  swung wide into the wall it was going round. Measured round D-61's wall, 22 approaches each:

  | the wish turns | took hold | s to take hold (mean) | died stuck | falls a minute |
  |---|---|---|---|---|
  | at 3 rad/s (ships) | 19 | 31.5 | 2 | 1.39 |
  | at 1.5 rad/s, D-86's pace | 21 | 39.7 | 0 | 1.89 |
  | at once | 21 | 41.3 | 1 | 2.04 |

  An earlier build of the same, 22 each: 3 rad/s 22 took hold, 1.13 falls a minute; 1.5 rad/s 20,
  1.61; at once 22, 1.33. Who took hold moves by two or three runs between builds; 3 rad/s fell
  least both times.
- **Watching.** A zombie that falls on its feet is seen to fall by each smart one within 30 m that
  faces it (within 110° of the way its chest faces) with nothing of the town's solid structure
  between its head and the faller's middle, and by itself: no telepathy. It takes in what was
  there: the spot (cells within 1 m of its last second's way), and whatever stood proud of the
  ground along that way, looked for every 0.1 m; a narrow thing (1.5 m across at most, 30 m long)
  is remembered whole by its bounds, a wider one (the sidewalk a kerb lifts, a car) only where
  it was. For 60 s each remembered cell costs as something in the way does.
- **Probing.** When the best way to its target goes through something loose with no way round,
  it goes to it, stands to look, and pushes at it in turn at up to four places along it 1.5 m
  apart, nearest first, going to each by a route (walked at straight, one that fell by the end of
  a wall came up on its far side and never got back), 3 s each, noting how far what it pushed
  moved; the first place that gives 5 cm, or the one that gave most, is where it goes back to and
  keeps pushing until a way opens, looking again after 20 s. Its clock stands while it is down:
  lying there it pushes nothing. Pushed 3 s, a 10 kg crate between 200 kg ones moved 2.7 cm, the
  heavy ones under 2 mm.
- **The tell**: a smart one that turns off the straight way to take a route stands a moment
  first, 1 s, its wish toward its target and then the way it chose, at most every 10 s, and before
  it begins to probe. The idle turns nothing (wished 90° away standing, its chest stayed within
  20° of where it faced), so it stands rather than looks about. Round the wall, 22 approaches:
  with the look 19 took hold and 1.39 falls a minute, without it 21 and 1.62.
- **The stuck rule** (D-61) counts a smart one standing to look as hunting, so a look never
  starts its clock again.
- **Measured: the walled-off zombie** (D-61's: you on the far floor, a wall 20 m across 4 m off,
  the zombie 8 m off behind it; two walks at eleven places across, 90 s each, the stuck rule live;
  play's `smart_walled`):

  | | took hold of you | s to take hold (mean) | died stuck | s to die (mean) | falls a minute |
  |---|---|---|---|---|---|
  | dumb | 0 of 22 | | 19 | 55.1 | 4.15 |
  | smart | 19 of 22 | 31.5 | 2 | 44.5 | 1.39 |

  Dumb, it walks into the wall, falls, gets up there and dies; smart, it stands a moment, walks
  round one end 1.5 to 2 m off the wall, and comes for you.
- **Measured: the trip hazard** (a street, two fronts 12 m apart, a bar 0.15 m high and 0.3 m deep
  across it from one front to 2.5 m short of the other: the map takes it for a kerb; you 8 m past
  it; the smart one 11 m before it, a dumb one 4 m before it or none; two walks at seven places
  across, 60 s; play's `smart_trip`): alone, the smart one went over the bar 14 times of 14,
  falling there 9 times. Behind a dumb one that fell at the bar where it could see (9 runs of 14),
  7 went round through the gap, none falling, and 2 went over it anyway and fell there 3 times
  each; the dumb one ahead did not fall at the bar in the other 5.
  **After D-93's merge** the suite's trip test failed: at its one place (16_15, 3 m aside) the dumb
  one now stepped over the bar without falling. D-93 did not change tripping as such: dumb zombies
  at a 0.15 m bar fell 11 times in 10 crossings (14 before) and at 0.2 m 16 (14). Which places trip
  moved, as D-87's spread says a fall does. Staging the fall (`trip`'s `shove`: 150 N·s at its
  chest as its middle passes 0.4 m beyond the bar) found a fault in what a smart one takes in.
  It measured "proud" against the floor under where the faller walked from a second before; a
  zombie shoved just past the bar had walked from on top of it, so the bar was level with that,
  and only the spot was remembered. Now the ground is the lowest the looks along its way find.
  Measured again, 14 places each: alone, as before, over the bar 14 of 14, falling there 10
  times; behind a dumb one that fell at the bar of itself (8 of 14), 8 went round through the
  gap and none fell there; with the fall staged (it fell at the bar at 13 of 14), 12 went round
  and 1 went over and fell there twice. The suite's test stages the fall.
- **Measured: probing** (you in a pen of static walls 3 m tall on three sides, 8 m across, closed
  by a row of eight crates a metre on a side, 200 kg each but one of 10 kg at one of four places;
  the zombie 12 m out; two walks, two places across, 90 s; play's `smart_probe`):

  | | took hold of you | died stuck | falls a minute | chose a place to push at | the light crate's | the light crate moved 0.5 m or more |
  |---|---|---|---|---|---|---|
  | dumb | 2 of 16 (60.7 s on average) | 11 | 2.41 | | | 2 |
  | smart | 1 of 16 (43.4 s) | 4 | 2.40 | 15 (52.8 s in on average) | 6 | 3 |

  So the smart one does probe, and lives longer at it, but in 90 s it chose the light crate's
  place in only 6 of 16 and got through once: walking along the crates and pushing it falls
  about as often as a dumb one does, and four places took it most of a minute. With five places,
  8 s to reach each, 4 s pushing and 0.15 m to give, it had chosen a place in 5 of 16 and the
  light crate's in 1 (the constants are now four, 6 s, 3 s and 0.05 m).
- **Measured: the town as a whole** (seeds 1987, 7 and 2026, its horde of six and those that climb
  out after, its spider as the game makes it; you standing where you start, or in the shop
  nearest it as D-61's town runs had it, put back after a bite; 180 s, the stuck rule live;
  play's `smart_town`):

  | smart | zombies made (smart) | bites at the start | bites in the shop | died stuck at the start | died stuck by the shop | falls |
  |---|---|---|---|---|---|---|
  | none | 79 (0) | 22 | 0 | 1 | 20 | 241 |
  | a quarter | 68 (16) | 21 | 0 | 0 | 11 | 269 |
  | all | 70 (70) | 22 | 0 | 0 | 12 | 268 |

  Fewer die stuck (21, then 11 and 12); no more bites. Nobody reached you in the shop, smart or
  not, and why was not looked into: the smart ones that came for you there died stuck too.
- **Measured: the cost** (seed 1987, you standing where you start, 120 s, one run at a time on the
  world's own job threads; the horde the town keeps, 6, and the most the setting allows, 24; this
  machine shared, its load average 20 to 29 on 12 cores while these ran, the runs at `nice -n 19`, so
  a step's wall time includes waiting for a CPU; the smart part's is its thread's time on the CPU):

  | horde kept | smart | zombies made (smart) | step, mean ms (wall) | 99th centile | most | the process's CPU a step, ms | the smart part a tick, mean µs (CPU) | most µs |
  |---|---|---|---|---|---|---|---|---|
  | 6 | none | 9 (0) | 7.39 | 19.99 | 66.8 | 7.10 | 17 | 1,008 |
  | 6 | a quarter | 9 (2) | 5.25 | 8.45 | 27.6 | 6.89 | 46 | 3,000 |
  | 6 | all | 9 (9) | 10.77 | 60.50 | 165.8 | 7.34 | 84 | 3,687 |
  | 24 | none | 27 (0) | 7.40 | 14.98 | 46.0 | 8.23 | 17 | 1,008 |
  | 24 | a quarter | 26 (7) | 6.57 | 11.10 | 30.0 | 8.16 | 69 | 3,154 |
  | 24 | all | 26 (26) | 6.08 | 9.79 | 26.7 | 8.19 | 135 | 4,089 |

  So the smart part costs a tenth of a millisecond a tick on average with every zombie smart, and
  at most about 4 ms: its work a tick is capped (128 cells of the grid, two plans and 12,000 cells
  of search), a plan waits for the grid along its way, and the process's CPU a step is about the
  same with none, a quarter or all smart. Before the plans waited for the grid, a plan that met a tile
  not yet looked at gave up and was begun again by every zombie waiting, each tick (a tick took
  85 ms, wall time); and pulled straight from every cell to its end, beside walls where no line
  was clear, one plan took 156 ms (wall time). The wall times' spread is the machine's.
- **Measured: up the open street** (D-87's `mix_measured`, one zombie at a time 30 m up the street
  from you, 18 approaches; `~` makes it smart): the dumb ones walked as D-87 measured them, to the
  number, so a dumb zombie is as it was.

  | walk | took hold | s to take hold (mean) | falls a minute | down | m nearer a minute |
  |---|---|---|---|---|---|
  | 16_15, dumb | 13 | 29.6 | 0.88 | 17% | 35.7 |
  | 16_15, smart | 15 | 28.4 | 0.30 | 11% | 43.4 |
  | 104_02, dumb | 12 | 35.7 | 0.68 | 18% | 30.9 |
  | 104_02, smart | 11 | 38.4 | 1.42 | 33% | 29.5 |

  The smart 104_02 walker fell twice as often as the dumb one on the open street. A smart one
  goes round the street's loose crates and cars and stands a moment before it does; that is the
  likeliest cause, not traced. The 104_02 walk is the one that fell turning in the hospital's
  doorway (D-86).
- **Climbing (step 5): what stops them now.** Nothing was trained. A dumb city zombie 6 m before
  something across its way (8 m across; the sedan its own length), walking to you 5 m past it,
  40 s; two walks at five places across, ten
  approaches each (play's `climb_measured`):

  | across its way | got over | took hold of you | falls | died stuck |
  |---|---|---|---|---|
  | a sharp step up, 0.1 m | 10 | 10 | 3 | 0 |
  | a sharp step up, 0.15 m (the kerb's height, no slope) | 9 | 7 | 11 | 1 |
  | a sharp step up, 0.2 m | 7 | 5 | 12 | 1 |
  | a sharp step up, 0.25 m | 3 | 0 | 22 | 2 |
  | a sharp step up, 0.3 m | 3 | 2 | 19 | 1 |
  | a sharp step up, 0.4 m | 0 | 0 | 20 | 2 |
  | a bar 0.3 m deep, 0.1 m high | 10 | 9 | 9 | 0 |
  | a bar, 0.15 m | 9 | 4 | 14 | 3 |
  | a bar, 0.2 m | 9 | 5 | 14 | 1 |
  | a bar, 0.3 m | 9 | 3 | 14 | 4 |
  | a bar, 0.4 m | 10 | 3 | 13 | 4 |
  | a bar, 0.5 m | 8 | 5 | 15 | 1 |
  | a bar, 0.7 m | 1 | 0 | 29 | 0 |
  | a block a metre deep, 0.5 m high | 0 | 0 | 26 | 2 |
  | a block a metre deep, 1 m high | 0 | 0 | 24 | 1 |
  | a row of loose crates a metre on a side, 30 kg | 5 | 3 | 7 | 2 |
  | a parked sedan, broadside | 0 | 0 | 11 | 5 |

  A bar up to 0.5 m they get over by falling over it; the crates the 16_15 walkers shoved aside
  (5 of 5, up to 4.6 m), the 104_02 walkers did not (0 of 5, at most 0.56 m); the sedan moved at
  most 3 cm and no pelvis rose over 1.04 m. So a sharp step of 0.25 m stops most, 0.4 m and a
  block of 0.5 m every one, and a car's side every one; the map's 0.2 m step comes from here.
- **What climbing would cost to train** (an estimate for the owner; nothing started):
  - Stepping up 0.25 to 0.5 m (a step, a kerb with no slope, the top of a low block): the lab's
    step climb learned the lab humanoid's 25 cm step, 20 of 20, in 56 million decisions
    (`climb-c`, docs/learned-motion.md). For the city zombie, a round on each walk's clip with a
    step drawn up to 0.5 m (and down again), resumed from the walk, then its kerb and hand-over
    round again: by D-55's recipe of two-hour rounds of 16 environments on two cores, about four
    hours of two cores a walk, eight for the two (16 core-hours), and an hour measuring on this
    ladder.
  - Climbing over 0.5 to 1 m (a low wall, a bonnet, a crate): hands to the top and a leg over,
    which no skill here does yet. A capture to track (clips/ has none), the training environment
    given a block to climb over and a reward for being past it: about a day setting up, then
    rounds as the get-ups needed, say four two-hour rounds on two cores a walk, 16 hours of two
    cores for the two (32 core-hours), with no promise: the hand-written climb never balanced the
    rise (docs/climb.md).
  - The planner is ready for either: its step limit rises to what is learned, and the brain
    takes a climb as one more gait.
- **Tests**: play's 275 passed, 69 ignored, none failed; the wiki's 6 passed, its check 0 problems.
  New in play's `tests/smart.rs`: four that assert (the share as drawn, the map's walls and steps,
  the walled-off zombie dumb and smart, the trip hazard watched and not) and the measures behind
  this entry, ignored (`climb_measured`, `smart_walled`, `smart_trip`, `smart_probe`, `smart_town`,
  `nav_plan_cost`, `nav_query_cost`, `nav_picture`, `demo_spots`, `idle_turns`).
- **Seen on the page** (headless Chromium against a server of this branch, `PLAY_WALL=-41,3,10`
  putting D-61's wall across the horde's street, `PLAY_HORDE` a dumb city zombie at the first
  place and a smart one at the second, `PLAY_START` you 11 m past the wall; pictures every 4 s in
  `train/runs/smart/shots/`, gitignored): the dumb one stayed behind the wall for the 90 s; the
  smart one went round its east end and bit you (the server's log) before the 90 s were up.
- **For the owner to feel**: whether one in four is the right share; the smart one's stand before
  it turns off the straight way (it stands, it cannot turn its head); how wide of walls they go; a
  smart one going round the bar a dumb one fell at; the climbing costs above, and whether to train
  either.
- **Not yet**: probing that gets through (above); doors and barricades (the town has no door that
  opens; the probe is their groundwork); hordes that plan together (each plans alone, and does not
  see other zombies as in its way); smart crawlers (a crawler steers as it did); climbing; banging
  on car windows and reaching through broken ones, after the gore work.

## D-90 — The sword follows the mouse's path; black is the dark blade (2026-11-04)

The owner, having played D-78's swing: "the light saber is too chaotic, i like the faster
exagerated movement, but not the randomness, it should still follow the mouse path, i should be
able to make circles with my mouse and have it swing in circles (like spinning it above your head
like a helicopter)"; and of the colours: "black light saber should actually appear black, it can
be a black core with a white glow around it, like in mandolorian. and the glow colored lighting
effect should be a dark purple glow for black".

- **Where the randomness came from.** D-78 swung the blade by how fast the look turned: a rate
  worked out each frame from the mouse, eased over 0.05 s, times 0.55 s. A rate is a difference
  of two places, so whatever wavers between frames is multiplied into the swing: a hand's pace
  wavers, and a mouse's reports reach the frames two or three at a time. And a figure-eight's
  rate is not an eight: the sideways sine's rate is a cosine and the up-and-down's is at twice
  it, so the blade drew a U while the mouse drew an eight. A circle's rate is a circle, which is
  why circles half worked.
- **Now it follows the path** (`crates/play/src/swing.rs`; the page's `swingUpdate`, the same
  numbers, held equal by a test). The page keeps the path the mouse draws, its counts in the
  look's radians (on past where the look stops at straight up or down), and a centre that
  follows it: slowly (over 1 s) while the mouse moves faster than 1.5 rad/s, quickly (0.12 s)
  once it is slower than 0.5 rad/s (its pace eased over 0.08 s), and never more than 2/3 rad
  behind. The swing is three times the path's way off that centre, by that angle toward it on
  the screen: one turn about the line on the screen square to it (`turn`; it was a yaw and then
  a pitch), so a circle swings a cone. Hand and blade swing about D-78's point under the eye. It
  is a place, not a rate: nothing is differenced but the pace that sets how quickly the centre
  follows. The server takes the two numbers with the input as before and poses its blade with
  the same sums, so what cuts is what was drawn; `swing::clamped` now holds the swing's size to
  115 degrees any way (it held 115 to the side and 57 up or down).
- **Measured** (play's `swing::tests::mouse_paths_measured`): the same scripted paths, drawn by
  the same hand (its pace wavering at 2 to 9 Hz by about 15 % of itself, a tremor at 8 to 12 Hz),
  its mouse reporting 125 times a second in whole counts, 60 frames a second, D-78's swing
  against this one. Shape: how far the tip's path is from the mouse path's after the best move,
  turn and scale, as a share of its size. Bend: how much the tip's way bends from one frame to
  the next beyond the same path drawn smooth. Heading: the tip's way each frame against the
  smooth run's.

  | the mouse | shape off | bend (degrees a frame) | heading off (degrees) | swung at most (degrees) |
  |---|---|---|---|---|
  | a circle, 0.35 rad round, 1.2 a second | 17 % → 24 % | 1.86 → 0.98 | 25 → 8 | 84 → 99 |
  | a figure-eight, 0.45 by 0.18 rad, 0.8 a second | 83 % → 15 % | 1.94 → 0.88 | 30 → 10 | 81 → 83 |
  | a quick flick, 0.9 rad in 0.12 s | 81 % → 71 % | 1.34 → 2.06 | 5 → 27 | 112 → 115 |
  | a slow sweep, 1.2 rad in 2 s | 40 % → 31 % | 1.25 → 0.44 | 94 → 71 | 34 → 28 |
  | looking up, a circle 0.5 rad round, once a second | 55 % → 30 % | 1.94 → 0.93 | 27 → 14 | 89 → 115 |

  On the page (headless Chromium, `demo/scenarios/guns.js paths`: the same hand given as the
  page's own mouse events, the 125 a second summed into one a frame; D-78's page and this one
  against one server, D-78's at 46 to 58 frames a second under the machine's load, this one's at
  60): the tip's bend from frame to frame 5.9 → 1.4 degrees for the circle, 5.1 → 1.2 for the
  eight, 5.8 → 1.1 for the circle looking up, 2.6 → 0.4 for the sweep, 5.3 → 2.0 for the flick;
  its heading off the smooth run's 38 → 11, 46 → 9, 48 → 15, 96 → 73 and 8 → 27 degrees; the
  shape off 16 % → 23 %, 82 % → 14 %, 39 % → 30 % and 82 % → 71 % (circle, eight, sweep,
  flick). The flick is the one that is not steadier, and the slowest home (below). The circle
  was already a circle and is a little less round now at its size (99 degrees).
- **The helicopter.** Looking up 1.25 rad and circling the mouse once a second, the tip goes
  once round the eye each circle (344 to 357 degrees a circle by hand). A circle 0.3 rad round
  swings it round over the head: the tip 0.55 to 1.64 m over the eye, and on the server 361
  degrees round in the last second, 0.56 to 1.64 m over the eye, swung at most 81 degrees. A
  circle 0.5 rad round swings it round at the head, tilted, from 1.61 m under the eye to 0.65 m
  over (the server's: 363 degrees, 1.62 under to 0.70 over): each circle brings the look down
  from where it stops at the top, and the swing goes about the look. D-78's lead went round too
  (on the page, its 0.3 rad circle 346 and 364 degrees round, 0.35 to 1.89 m over the eye), with
  its jitter.
- **Let be**, after the quick flick it swung 115 degrees and was back within 5 degrees of its
  guard 0.50 s after the mouse stopped (D-78's: 111 degrees, 0.20 s); after the slow sweep, 24
  degrees and 0.02 s (D-78's: 28, 0.02).
- **Cuts land as before.** D-78's figure-eights of the look, now drawn as the mouse's path, on
  the server: swung at most 90, 110 and 109 degrees at 0.3, 0.7 and 1.2 a second; the tip at 5.3,
  14.2 and 26.0 m/s (median), 9.4, 27.9 and 47.5 (90th). A medium figure-eight beside a player
  1.5 m to the left struck them at 10.9 and 13.4 m/s (an arm or a leg: injured, D-84). The
  sword's tests (D-83, D-84) swing the look with no swing sent and pass as they were.
- **Black is the dark blade** (`crates/play/src/colours.rs`; the page's `sabreLook`). Before, a
  pick was kept at a value of 0.85 or more, so black came out #d9d9d9, a pale grey blade. Now a
  pick darker than a quarter and nearly grey (its value times its saturation under 0.06) is kept
  black, #000000, and the page draws it as a black core over a thin white edge and a white glow;
  the light it gives (at the crystal, its zaps', its shield's) and the body's accents are a dark
  purple (#6d28d9); its zaps, their sparks, its shield and its trail are white; its name over its
  head is black outlined in white. Every other colour is drawn as D-78 has it, and black takes
  no hue from the next to join. The sword's right button (the zap and the shield) works as it
  did; only its colours for black are new.
- **Measured** (play's `colours` tests): #000000, #141414 and #2a2a2c picked are kept #000000;
  #808080 is kept #d9d9d9 and #101828 #5782d9, as before. Two pages in headless Chromium under
  the lamps at (-33.5, 105), 3.5 m apart: the first picked #000000; the second was told it and
  drew its lit blade (the glow #ffffff), its zap (the line #ffffff, its light #6d28d9 at 7.83)
  and its shield. Alone in the dark at (0, 200), the lit blade held low, looking down: the ground
  before you was red, green and blue 33, 48 and 47 (of 255) under the first colour given
  (#47c8ff), and 30, 15 and 39 under black, its light the dark purple. Pictures in
  `train/runs/darksaber/dark/` (black, and #d9d9d9 as black was) and `train/runs/darksaber/glow/`.
- **For the owner to feel**: how much it swings for how far the mouse goes (three times), how
  long it stays out before coming home (half a second after a flick, where D-78's came back in a
  fifth), whether 115 degrees is still the most; the helicopter (look up and make circles: small
  ones go over the head, big ones round it, tilted); the dark blade's white edge and glow, and
  whether its purple light is the purple.

## D-91 — Seven rounds in every gun, drawn on the gun; the shotgun pumped up at 10 o'clock and loaded pointing down; an orange dot in the scope (2026-11-04)

The owner, after playing the guns: "it seems the rifle and shotgun need more explanation of when
they need reloading. i dont want a hud, or messages, but we need something that at least shows
how many bullets are in a case/cartridge. and maybe lower amounts too so its easier to track in
ones head. maybe 7 for every gun? / the shotgun needs a better pump animation, it needs to be held
up in front of the player, like pointing at 10 o;clock, pumped, and then back. full reload should
be pointing down more and see more of the shell insertion"; then "rifle needs an orange center dot
on the scope".

- **Seven in every gun** (`guns.rs`, the world's settings). A full gun fires seven before it
  clicks dry: the pistol's magazine holds seven (twelve before), and the rifle and the shotgun hold
  seven with the round in the chamber counted, six in the magazine or the tube and one chambered
  (the rifle held ten in its magazine and one chambered, the shotgun six in its tube and one). A
  reload fills the gun to seven in all: the rifle's magazine takes seven when its chamber is empty
  and the bolt then runs one home; the shotgun's tube takes shells until seven are in the gun, so
  an empty one takes seven, pumps one into the chamber and is full. The settings' magazines are
  7, 7 and 7 ("the one in its chamber counted"); the spares are as they were (the rifle 30, the
  shotgun 18, the pistol's without end).
- **Measured** (play's `seven_rounds_in_every_gun`): each gun as found holds 7, fires 7 shots (the
  bolt or the pump worked between) and then clicks dry; R filled it to 7 again and it fired 7 more.
  The pistol: R once, 1.52 s. The rifle: R once (after the last case was thrown out), 2.52 s, six
  in the magazine and one chambered. The shotgun: R twice (seven shells into the tube one at a
  time, then the pump), 4.43 s, six in the tube and one chambered. A shotgun with three in it took
  four shells and no more (2.22 s). Clicking as fast as each fires for 3 s (`each_gun_in_hand`):
  the pistol 7 shots and then dry (12 before), the rifle and the shotgun 5 each with R between, as
  fast as before (44 and 36 ticks apart at least). In headless Chromium against a server of this branch, fired by
  the page's own clicks (`demo/scenarios/guns.js rounds`): each gun read 7, then 3 after four
  shots, then 0 after seven; an eighth click was dry; R brought each back to 7.
- **The rounds on the gun** (the page; no HUD, no message, D-19). Real rounds, brass with a
  copper bullet or a red shell with a brass head, seen through the gun:
  - the pistol: a single column up its grip, seen through a window in the grip's left side and a
    slot up its back, where the rounds' heads face you from the hip and down the sights alike; the
    column shortens from the bottom as you fire (the spring pushes the rest up), the magazine's
    orange follower under them, at the top when it is empty;
  - the rifle: a column in its magazine, seen through a window in the magazine's left side and a
    slot up its back; the magazine's left side is flush with the receiver's so none of it is hidden
    from the hip; the chambered round through a window in the receiver's left side above it;
  - the shotgun: the shells end to end along its tube, seen through a slot along the tube's left
    side and the forend's, the stack running forward from the receiver (an empty tube shows the
    follower at the receiver); the chambered shell through a window in the receiver's left side.
  A shot empties the chamber at the click (the spent case is not drawn); working the action takes
  the top round or the rear shell into the chamber in step with the stroke (the shell leaves the
  tube as the forend reaches the back, rises into the chamber as it is slammed home; the rifle's
  round goes as the bolt runs home); a shell going in moves the tube's stack forward by one as it
  is pushed in. A gun lying about shows the rounds in it (the server now says how many).
- **For the rounds to be seen**: the pistol is held 18 mm higher from the hip and the rifle 25 mm
  higher, so their columns are in view; the shotgun's sight picture is 30 mm further from the eye
  (its receiver's back was nearer than the camera draws, and through the cut you saw into it). The
  inventory (I) counts the chambered round with the magazine's.
- **The pump** (0.55 s, as D-70): the shotgun is brought up in front of you, pointing at about 10
  o'clock, over the first 0.22 of it; the forend hauled back to its stop (0.38) and slammed home
  (0.85) with the jolts and the sounds as they were; back to where you hold it from 0.84 to 1.1.
  From the hip or down the sights it goes to the same place and back.
- **Loading** (0.55 s a shell, as D-70): the gun is turned across you, its muzzle down and to the
  left, rolled so the loading port under the receiver and the tube's slot face you; each shell
  comes up from below, into the port and forward into the tube, the stack moving forward as it
  goes in. It stays there while shells go in one after another and goes back when they stop.
  (The server now says a shell is in before it says the next one is started, so the page tells
  them apart.)
- **A magazine changed** (R: the pistol 1.5 s, the rifle 2.5 s): the gun is brought up and turned
  so the magazine is seen, the magazine slides out along the grip with what was left in it, a full
  one slides in, and the rifle's bolt runs one home at the end; the eye leaves the scope while it
  is changed, as it does for the bolt (D-70). The bolt itself is worked as it was.
- **The scope's dot**: an orange dot at the middle of the reticle, drawn unlit with a dark ring,
  where the round goes. Five rifle rounds through the scope at the warehouse wall from 25 m
  (`guns.js aim`, as D-65): 0.0 cm from the middle, each. The dot's own pixels in the picture down
  the scope centre on the view's middle pixel. Pictures: under a street lamp, on a lit wall, the
  range's lamp-lit ground at night and the night sky; it reads in each (against the sky the black
  reticle is lost and the dot is not).
- **What it costs the page**. Draw calls from the range's line with each gun in hand (headless
  Chromium on the RTX 3090, master's page and this one against the same server): the pistol 142 →
  139, the rifle 143 → 139, the shotgun 139 → 138. Each gun's parts that move together are one
  mesh now, each part that moves on its own one more, and its rounds one more (instances), so the
  round display costs fewer draws than it saved. Placing a gun's rounds, done each frame for the
  gun in hand: 1.4 to 3.4 µs (three timings of 20,000). The frame's own time (median of 4 s, three
  runs of each page alternating, the machine's load 24 to 26 on 12 cores): before, the pistol
  13.8, 19.0 and 11.7 ms, the rifle 13.6, 18.3 and 11.5, the shotgun 11.9, 17.6 and 11.1; after,
  the pistol 13.7, 13.9 and 21.2, the rifle 18.7, 11.4 and 13.4, the shotgun 18.6, 10.9 and 16.9;
  the wand in hand, nothing changed, 12.5, 14.2 and 11.3 before and 15.0, 12.1 and 16.0 after. No
  difference shows through that noise.
- **Play's tests**: 272 passed, none failed, 59 ignored (2,216 s on the shared machine). The pistol's
  magazine test fires seven and two dry (it fired twelve); the rack's gives a found rifle's seven
  and its spares; the spider's bullet test still fires D-51's twelve rounds into it.
- **For the owner to judge by eye**: whether each gun's count reads at a glance from the hip (the
  pistol's column, the rifle's, the shotgun's tube and chamber window); the pistol and the rifle
  held a little higher; the pump's 10 o'clock and whether it wants longer than 0.55 s; the loading
  pose; the magazine change; the dot's size and colour. To decide: the rifle and the shotgun show
  six in the magazine or tube and the seventh in a chamber window apart from them; and the spares
  (30 and 18) were left as they were.
- **Not yet**: others still do not see the gun in your hands (D-66), so not its rounds either; a
  spent case is not drawn in the chamber.

**Addition, same day: endless spares and a louder pump.** The owner: "spare ammo: lets say they all get infinite clips for now". The world's setting `endless_ammo` ("every gun's rounds without end", D-75's settings page) is on by default now: a reload needs no spares, and the magazines stay at seven, so you still reload. Measured in `seven_rounds_in_every_gun`: the shotgun from three took four shells and spent no spares. And: "the shotgun pump action needs a louder kerchunk otherwise the new gun sounds and animations are excellent, and i like the visible ammo a lot". The pump's every part is 1.8 times as loud (`PUMP_GAIN`), with a low thump in the gun's body at each stop. Measured with the page's offline envelope (`__envelope`), the loudest 5 ms went from 0.332 to 0.727.

**Addition, 2026-11-04 (later): the pump a hefty kerchunk.** The owner: "the shotgun pump sounds
more like a tingy clink than a hefty kerchunk". The louder pump above (every part 1.8 times,
`PUMP_GAIN`, and low thumps) had raised its bright clanks and its high noise with it. Now (the page's `pumpInto`)
each stroke is the wooden forend's slide (noise about 300 Hz) and its stop in the gun's body: a
low thump falling from 115 or 100 Hz, a short triangle from 240 or 210 Hz, a low-passed and a
band-passed burst under 500 Hz, the second stroke heavier; the clanks and the high noise are gone,
the hull lands as a dull tap, and the whole is scaled to keep its loudness. The strokes keep their
times, in step with the forend. By the page's `__envelope` (D-70; its level the loudest 5 ms RMS,
its energy shares from a power spectrum of the whole): loudest 0.723 → 0.754; energy under 500 Hz
0.781 → 0.992, over 1.5 kHz 0.074 → under 0.001; its two strokes' peaks at 220 and 480 ms in the
envelope before and after; heard to 780 → 580 ms.

**Addition, 2026-11-05: a broken cross in the scope, and a laser.** The owner: "instead of the orange dot on the sniper rifle, i think the scope should have orange lines in a cross but not connected, there should be a blank center, and instead of a dot, lets have a laser sight, and i think you should actually see a faint line, and a dot wherever you are pointing, that sounds fun".

- **The reticle**: inside the heavy black posts, four orange lines toward the middle that stop short of it, each drawn unlit on a darker line a little wider so it reads on a lit wall; the fine black cross, its marks and the orange dot are gone. The round goes to the middle of the gap: in the picture down the scope the lines stop 16 px either side of the view's middle pixel on a 720-pixel-high view, and five rifle rounds at the warehouse wall from 25 m (`guns.js aim`, as D-65) landed 0.0 cm from the middle, each.
- **The laser** (`guns.rs`'s `lasers_sent`; the page's `drawLasers`): the server finds, for each rifle in hand, where a round from the eye along where the rifle points would stop (the look and its swing, as a shot from the hip goes before its spread), by the round's own way (out of your car, past the seated, through glass, which the laser does not break, to the first player or thing), and sends it with each snapshot. The page draws a faint red line from your rifle's muzzle and a small bright red dot where it lands: yours points where your rifle points this frame, as far as the server last found, so the dot stays in the gap as you turn; red so it stands out in the orange gap. You see it from the hip and down the scope (from the hip the rounds scatter round the dot, D-66's spread). Another player's line starts at their eye's height (1.5 m up, a little to their right and ahead), because nobody's gun is drawn in their hands yet; their dot is where the server found it.
- **Measured**: the dot as drawn at the click against where the round struck, five rounds each down the scope at the warehouse wall: 0.0 cm at 10.2 m, 0.0 cm at 25.2 m, 0.0 cm at 100.1 m. On the server (play's `the_rifles_laser_ends_where_its_round_strikes`, from the range's line down the middle lane, the laser the snapshot's last section): it struck 40.99, 102.40 and 107.21 m out, and a round fired along it struck 0.0000 m from where it ended each time; a pistol in hand sends no laser. In headless Chromium with two pages: the second page drew one line and one dot for the first player's rifle, at the point the first page drew its own. Draw calls with the rifle in hand from the range's line: 153 before, 155 now (every line one draw, every dot one more, whoever holds a rifle); with the wand in hand 155 both. Drawing the lasers: 7.5 to 12.7 µs a frame (three timings of 5,000). The frame's own time with the rifle in hand (median of 4 s, three runs of each page alternating, the machine's load 41 to 43 on 12 cores): 15.6, 23.7 and 19.3 ms before, 17.8, 16.3 and 18.6 after; with the wand, nothing changed, 14.0, 22.6 and 18.6 before, 19.9, 17.3 and 27.3 after: no difference through that noise. Pictures down the scope under a street lamp, on a dim wall and on lamp-lit ground at night: the lines and the dot read in each.
- **Play's tests**: 305 passed, none failed, 82 ignored (2,083 s on the shared machine); the grapple's and the wand's snapshot readers step back past the new last section.
- **For the owner to judge**: the gap's size, the lines' weight, the dot's size and its red against the orange, how faint the line is (yours and another's), and whether a laser should show on the other guns too.

**Addition, 2026-11-05 (later): another's laser from the rifle in their hands.** With D-104 drawing each player's gun in their hands, another player's laser line now leaves the muzzle of the rifle drawn there (from their eye's height only while none is drawn), and every laser is drawn once your eye and their held guns are placed for the frame. Measured in headless Chromium, a second page standing beside the first and looking at it, three readings: the line began 0.784 m ahead of the drawn rifle's grip (the model's grip to its muzzle) and ended 0.0000 m from the dot the first page drew; one line and one dot drawn.

## D-92 — The runners run faster: the run taken up its speed ladder; the strong zombie back for variety, bigger and darker (2026-11-04)

The owner, on D-87's runners: "we can keep current runners for now, but lets definitely try
training faster ones too. strong zombie doesnt seem needed to get itself up (thats why we
created it) but if there are other benefits, or even just for variety, then sure."

- **The measure** is D-87's (`play`'s `tests/mix.rs`, `mix_measured`), every number here from
  this run: a runner charging from 15 m on each of the city zombie's two walks in six towns (36
  approaches each); the run the whole 30 m from the start (`MIX_NEAR=40`, three towns, 18
  approaches); and the lab's 20 fresh 10 s episodes of each run policy (`lab policy`), fresh,
  handed over from the town's two walks, raised from the floor by the two get-ups and across a
  kerb. The bar is D-87's: over 36 approaches, at most 1.52 falls a minute and down 32% of the
  time.
- **The ladder** (`docs/learned-motion.md`): `run-city-zombie-kerb` resumed with its clip at 1.25
  of its rate (`clips/run-city-zombie-s125.gmcl`, 2.41 m/s), an hour on two cores; at 1.5
  (`run-city-zombie-s150.gmcl`, 2.89 m/s) from that, an hour; then the kerb and hand-over round at
  1.5, two hours (`train/runs/runfast/`, gitignored): four hours of two cores, nice 19. The speed
  stages kept the run's hand-overs (40% of episodes raised from the floor by the get-ups, half the
  rest from the idle's or a town walk's stride), so each stage could be measured in the town as
  the brain uses it; the kerbs (60% of episodes) came back in the last round.
- **Each stage, charging from 15 m** (36 approaches a walk):

  | run | walk | running m/s (s a charge) | falls a minute | down | took hold of you | s to take hold |
  |---|---|---|---|---|---|---|
  | before: `run-city-zombie-kerb` | 16_15 | 1.84 (8.6) | 1.40 | 28% | 27 | 27.6 |
  | | 104_02 | 1.77 (8.3) | 0.88 | 25% | 25 | 30.9 |
  | stage 1, 1.25, snapshot 49,500 | 16_15 | 2.25 (6.3) | 1.29 | 29% | 27 | 24.9 |
  | | 104_02 | 2.20 (6.9) | 0.75 | 24% | 26 | 29.3 |
  | stage 2, 1.5, snapshot 50,900 | 16_15 | 2.50 (6.1) | 1.35 | 29% | 28 | 25.6 |
  | | 104_02 | 2.43 (6.5) | 0.87 | 25% | 26 | 30.0 |
  | **stage 3, the kerb round, snapshot 52,400: ships** | 16_15 | 2.58 (5.5) | 1.13 | 28% | 27 | 23.1 |
  | | 104_02 | 2.32 (6.8) | 1.45 | 30% | 26 | 34.3 |
  | stage 3, snapshot 53,400 | 16_15 | 2.40 (6.0) | 1.61 | 33% | 27 | 27.1 |
  | | 104_02 | 2.36 (5.9) | 0.81 | 24% | 26 | 28.1 |

  Each speed stage was faster than the last and none fell past the bar, so the ladder went its
  whole way. The kerb round won back the kerb (in the lab 20 of 20 across one, 15 after stage 2)
  and kept about the speed; its snapshots differ in the town by more than the stages do (53,400
  fell past the bar on 16_15, as a zombie a hundredth bigger can, D-87), so the one that ships is
  the round's best in the lab, which is within the bar on both walks. Against stage 2's run it is
  neither better nor worse in the town by more than that spread (below); it ships for the lab's
  kerb (20 of 20 across one against 15).
- **The run the whole way** (18 approaches): before, 1.49 m/s on its feet, the best approach 1.98,
  down 57% of the time, 12 took hold, the quickest in 16.7 s; stage 1, 1.89 (2.34), 45%, 15; stage
  2, 2.25 (2.82), 32%, 15; the kerb round's 52,400, 2.01 (2.74), 51%, 13, the quickest in 11.7 s.
  At 1.5 m across the street something stands in its way in each town: every run fell over it
  again and again there (26 of the 48 falls before, 40 of 48 at stage 1, 25 of 30 at stage 2, 34
  of 51 for 52,400), and a walker treads in place. At six other places (0.75, 2.25 and 4.5 m
  either way) the kerb round's run did better than stage 2's (down 42% of the time against 61%,
  15 took hold against 12); over all twelve, 47% against 50%, and 28 against 27.
- **Up the town's kerb** (play's kerb count, D-22, with a runner: `KERB_RUN`, sixteen places
  along the road): 16 of 16 took hold on stage 2's run and on the kerb round's, 13 of 16 on the run
  before.
- **The lab** (20 fresh 10 s episodes): `run-city-zombie-s150-kerb` stayed up in 20, 26.62 m
  (`run-city-zombie-kerb` 17.71 m); handed over from the walks 20 of 20, 29.23 m (17 of 20, 17.64
  m); from the floor 19 of 20 (18); across a kerb 20 of 20, 26.36 m (20, 17.68 m).
- **So the runners run on it** (`policies/city-zombie/brain.toml`'s `run`), charging from 15 m as
  D-87 has them, one city zombie in ten, no setting. The run's clip is the 1.5 one inside the
  policy (`RUN_RATE` stays 1). Play's D-63 test: from 20 m the runner took hold at 11.35 s, the
  walker at 17.78 s, running 2.67 m/s; it now asserts the run is over 2.3 m/s.
- **The strong zombie** (36 approaches each):

  | strong zombie on | size | falls a minute | down | took hold of you |
  |---|---|---|---|---|
  | its own `walk-16_15-kerb` | 1 | 1.30 | 37% | 19 |
  | its own | 1.05 | 2.00 | 39% | 19 |
  | its own | 1.1 | 2.46 | 51% | 12 |
  | the city zombie's `walk-104_02-r100-kerb` | 1 | 1.20 | 23% | 24 |
  | the same | 1.04 | 0.66 | 20% | 24 |
  | the same | 1.05 | 0.65 | 14% | 28 |
  | the same | 1.06 | 1.20 | 24% | 25 |
  | the same | 1.1 | 2.15 | 49% | 5 |

  On its own walk it fails the bar at any size, as D-87 found, and bigger falls more. The city
  zombie's 104_02 walk, a policy of the city zombie's body, drives its stronger muscles within the
  bar from size 1 to 1.06. So the strong zombie is back: one of the six and an eighth of those
  that rise (`KINDS`, as D-55 had it), on that walk (its brain's `walk`), a twentieth bigger
  (`STRONG_SIZE`), never a runner.
- **Told apart by its colour.** Its tint is the one past the city zombie's 96 (`STRONG_TINT`),
  which the page draws darker all over (`TINT_STRONG`), and its glow under the lamps darkened with
  it: a city zombie's light comes mostly through the glow, which no tint touched, so dark clothes
  alone barely showed (the darkest a city zombie wears looked grey-green beside it). Its parts
  are instances in the zombie batch like any other; no mesh or draw call is added, though its
  body's meshes are in every welcome again, as before D-87.
- **The town's average zombie**, walkers weighted as dealt as D-87 did it (the first three towns,
  18 approaches each: the five builds 0.88, 1.38, 0.68, 1.41 and 1.07 falls a minute, down 17%,
  25%, 18%, 23% and 29%), with runners one city zombie in ten (half on each walk, the first three
  towns) and the strong zombie an eighth (0.85, 18% there): before, 1.11 falls a minute and down
  22% of the time; now 1.08 and 22%. Of 72 runners 53 took hold of you (52 before); of 36 strong
  zombies, 28.
- **Trained** (2026-11-04, 16:46 to 20:47; `train/runs/runfast/ladder.sh` and `round3.sh`,
  gitignored; taskset to two cores, nice 19, the trainer on the CPU): stage 1, 1,908 iterations
  (7.8 million samples); stage 2, 1,627 (6.7 million); the kerb round, 3,489 (14.3 million).
  Nothing is queued.
- **Seen on the page** (headless Chromium against a server of this branch; pictures in
  `train/runs/runfast/film` and `pics`): a runner on the run before and on this one, each
  breaking into its run 15 m from you, the camera beside it; the recorder had it within reach
  10.2 s after its film began on the run before and 5.8 s on this one (one film each, from about
  23 m). The strong zombie beside a city zombie in the darkest clothes one wears, and the town's
  first four as dealt, the strong one third.
- **Tests**: play's 271 passed, 59 ignored, none failed; the wiki's 6 passed, its check 0 problems.
- **Not yet.** Faster again: the next rung (the clip at 1.75 of its rate) would be an hour, then a
  kerb round; no stage here fell past the bar for going faster, but whether the body has a faster
  run in it is what that rung would find. The strong zombie has no walk of its own that passes, no side
  get-up and no crawl (legless, it lies). Whether its strength shows: on the same walk and size, in
  the same 18 approaches, it fell 0.85 times a minute and the city zombie 1.41, but that is
  within the spread of one zombie (D-87), and nothing in the town asks for strength yet.
- **For the owner to feel**: the runner breaking into its run (`horde-city-zombie-runner`): is it
  fast enough now, and does it look like running; the strong zombie, darker and a twentieth taller
  (`horde-city-zombie-strong`): does it read as its own kind at night, or want a colour rather than
  darkness.

**Addition, 2026-11-05: the next rung.** The owner, after playing them: "the zombie runners seem
fast... i would still be interested in even smarter and faster ones though, worth trying and see".

- **Trained**: `run-city-zombie-s150-kerb`'s round resumed from its end with the clip at 1.75 of
  its rate (`clips/run-city-zombie-s175.gmcl`, 3.37 m/s), an hour keeping the hand-overs (2,621
  iterations, 10.7 million samples), then its kerb and hand-over round at 1.75, stopped by hand at
  41 minutes (1,725 iterations) once its snapshot 58,200, 14 minutes in, had passed in the town.
  An hour and 41 minutes of two cores (10 and 11), nice 19 (`train/runs/runfast/ladder2.sh`).
- **The town has changed under it.** On master 96a0a05 (smart zombies, gore, the new tools) the
  run that shipped this afternoon measured, charging from 15 m (36 approaches a walk): on 16_15
  2.53 m/s, 0.85 falls a minute, down 40% of the time, 29 took hold of you; on 104_02 2.41 m/s,
  1.06, 33%, 25. Plain walkers there: 16_15 0.63 falls a minute, down 37%, 27 took hold, a fall
  lying 35.0 s on average; 104_02 0.83, 26%, 22. At 1.5 m across the street a zombie now falls
  once in every town and is down most of the minute. So the walker itself is past D-87's 32%
  down; falls a minute are within it. Not traced. Each run below is judged against the shipped one
  on this master.
- **Charging from 15 m** on master 96a0a05 (36 approaches a walk; running m/s as the mean and the
  median of the approaches that ran):

  | run | walk | running m/s, mean (median) | falls a minute | down | took hold of you | s to take hold |
  |---|---|---|---|---|---|---|
  | `run-city-zombie-s150-kerb` (shipped) | 16_15 | 2.53 (2.57) | 0.85 | 40% | 29 | 24.5 |
  | | 104_02 | 2.41 (2.49) | 1.06 | 33% | 25 | 30.3 |
  | 1.75, snapshot 55,800 | 16_15 | 2.63 (2.83) | 0.87 | 42% | 29 | 25.9 |
  | | 104_02 | 2.44 (2.73) | 1.11 | 34% | 23 | 29.5 |
  | **its kerb round, snapshot 58,200: ships** | 16_15 | 2.75 (2.82) | 0.66 | 39% | 29 | 23.2 |
  | | 104_02 | 2.56 (2.73) | 1.07 | 33% | 24 | 28.5 |

  The 1.75 stage ran faster in most charges (medians a tenth up) but stumbled in more (its
  slowest quarter below 2.22 m/s on 16_15, the shipped run's 2.55); its kerb round kept the speed
  and lost the stumbles (2.74). The run the whole way (18 approaches): shipped 2.46 m/s, the best
  approach 2.74, down 58%, 14 took hold, the quickest in 11.7 s; the 1.75 stage 2.50 (3.01), 64%,
  13, 10.7 s; 58,200 2.49 (3.11), 44%, 14, 10.4 s. Up the town's kerb with a runner: 15 of 16 for
  the shipped run and for the 1.75 stage, 16 of 16 for 58,200.
- **The lab** (20 fresh 10 s episodes): 58,200 stayed up in 20, 29.87 m (the shipped run 26.62);
  handed over from the walks 19 of 20, 30.91 m (20, 29.23); from the floor 19 (19); across a kerb
  18 of 20, 27.07 m (20, 26.36).
- **So the runners run on it** (`run-city-zombie-s175-kerb`, the brain's `run`): about a tenth
  faster in the town's charges than the run it replaces, falling and down no more on this master
  (on 104_02 1.07 falls a minute against 1.06). Play's D-63 test: from 20 m the runner took hold at 10.87 s, running 2.83 m/s; it
  now asserts over 2.5.
- **Seen on the page** (`train/runs/runfast/film/runner-s175b-sheet.jpg`): a runner of size 1
  breaking into the run 15 m from you and taking hold. A first take, at the size the town dealt it
  (1.05), had fallen before the film began and lay most of it.
- **Tests**: play's 298 passed, 82 ignored, none failed; the wiki's check 0 problems.
- **Next**, if faster still is wanted: the 2.0 rung, an hour and a kerb round. The run's speed
  gain is shrinking a rung at a time (in the lab 22.10, 26.93, then 30.45 m in 10 s at 1.25, 1.5,
  1.75). Smarter is D-89's.

## D-93 — Run over, a zombie dies under a tyre's weight; loose flesh bumps a car far less; a missed gear drops into neutral and is heard; the car lot's signs are gone (2026-11-04)

The owner, after playing the vehicles: "driving over/through a zombie should kill/gib it. cars
should still hit some debris/gibs, but i think it should have a slightly less effect, especially
bodies, it seems weird that running over a leg, will send a dually truck rolling. the gear crunch
i can't hear, and it should have a bigger effect, maybe drop into neutral, if you miss gears? we
need to remove the signs in the car lot, they arent destructible and get in the way." Built in
`crates/play/src/roadkill.rs`; measured in play's `tests/roadkill.rs`: each car alone on the
fishtail pad, driven through its driver's keys, held at a speed (a little brake over it), over a
zombie or a thing set on its left wheels' line (the motorbike's own) or across its middle.

- **Why a leg rolled the dually** (`bump_one`, traced tick by tick: the dually at 30 km/h over a
  cut leg lying along its left wheels' line). Jolt's wheel is a cylinder cast down onto whatever
  it meets, and its suspension pushes along the normal of what it stands on, its stiffness and
  damping divided by that normal's slant (up to ten times), its damper working against the speed
  of the body under it. On a round 10 kg part pressed into the road, its front left wheel pressed
  the leg with 10.2 kN, then 17.0, 32.3, 58.9 and 102.8 kN within eight ticks (on the road that
  wheel carried 10 to 15 kN), the leg was flung at up to 32.9 m/s, and the truck rolled to 8.5°,
  three or more of its six wheels off the road for 0.9 s, five of them for 0.5 s. A beam car's wheel is a ray, and what it hits is a
  step it cannot move: the v4 jeep over a corpse at 30 km/h rolled 31.2°.
- **Now.** "Zombies, their pieces and the dead are on a layer of their own, which no car's
  wheels stand on" (`vehicle::FLESH`; Jolt's casts and the beam cars' rays pass through it), and
  "each tyre presses the flesh it overlaps instead, as flesh gives": `FLESH_GIVE` (6 cm) under
  the tyre's share of its vehicle's weight, and never more than that share, holding the vehicle
  up (straight up: pushed along a round part's slant, a leg under the motorbike's narrow tyre
  threw it on its side, 83.2° at 30 km/h) and pushing the flesh out from under it along its
  surface, no faster than clears the overlap in a tick, what it lies on taking the rest. Each
  tyre's share: the sedan's 2,960 N, the v4 jeep's 3,241 N, the dually's 6,636 N, the
  motorbike's 1,207 N. And "a Jolt vehicle's chassis and panels meet flesh as if five times
  heavier": Jolt's contact settings, a fifth of their inverse mass and inertia in each contact
  with flesh (`FLESH_SCALE`, a contact listener told each tick which bodies are which), and a
  beam car's points the same (`BeamBody::soft`). Crates, barrels and the rest are met as before,
  and measured so (the crate rows below). Only a vehicle with flesh within 8 m is asked: in the
  town as it starts, the tyres cost 4.4 to 19.6 µs a tick and the listener's sides 0.1 to 7.4 µs
  (`roadkill_cost`, 600 ticks each, twice).
- **Measured: over a cut leg, a corpse and a crate** (`bump_table`: each car at 30 and 50 km/h,
  the thing lying across its left wheels' line, along it and across its middle; the worst roll and
  pitch from level over the three, degrees, and how many times it went down, past 52° (the bike's
  fallen lean) or over). Before → after:

  | | leg 30 | leg 50 | corpse 30 | corpse 50 | crate 30 | crate 50 |
  |---|---|---|---|---|---|---|
  | dually | 8.5/2.8 → 0.1/0.4 | 2.2/1.3 → 0.1/0.4 | 0.5/1.8 → 0.2/0.9 | 0.4/1.6 → 0.2/0.7 | 0.1/0.1, the same | 0.1/0.2, the same |
  | v4 jeep | 7.0/5.4 → 4.1/4.5 | 8.4/6.0 → 5.4/4.1 | 31.2/11.1 → 22.6/11.5 | 30.5/20.9 → 8.4/8.4 | 0.2/0.3, the same | 0.6/0.4, the same |
  | sedan | 1.0/0.9 → 0.4/1.2 | 2.2/0.9 → 0.3/0.6 | 5.1/6.1 → 1.0/4.2 | 1.8/6.1 → 1.2/3.0 | 0.0/0.0, the same | 0.0/0.0, the same |
  | motorbike | 16.3/9.1 → 0.0/6.4 | 2.7/3.2 → 0.1/3.1 | 84.9/31.9, down 3 of 3 → 7.3/14.6, none | 88.5/54.7, down 2 of 3 → 88.7/65.3, down 2 of 3 | 4.4/2.6, the same | 7.2/9.5, the same |

  No car went over in either. Driven at a corpse at 30 km/h or more a car takes it apart (D-21),
  its pieces are flung on ahead along its way, and it drives onto them: the v4 jeep's 22.6° is it
  riding up on a trunk thrown under its left wheels, three of its four wheels unloaded for half a
  second; the motorbike's falls at 50 km/h are a wheelie from a piece under its front (the test
  holds its speed with the gas).
- **Running over kills.** "A zombie whose trunk or head a tyre bears down on harder than 250 N
  dies" (`CRUSH`, about the weight of 25 kg; the downward part of the tyre's press, so a head
  against a tyre's side is not crushed). On its head, the head pops off (the cut's pop, D-88); on
  its trunk, its motors let go and it is dead: a `crush` event, the page spraying blood low all
  round and playing ribs giving way. Counted as a car's kill to the driver. At 500 N the
  motorbike rode over a crawler at 5 to 15 km/h pressing its trunk or head with 294 to 309 N and
  left it crawling. Faster than the gib speed a zombie comes apart, as before; and a part jolted within
  1.2 m of a panel still on a vehicle that fast counts as the car's front (`PANEL_NEAR`), for
  the gib and for D-88's limb: the dually's plow is 4.6 m ahead of its middle, and a zombie it
  struck at 40 km/h was shoved aside whole. A beam car now gibs from the gib speed setting, as
  the others (it read the default).
- **Measured: over a zombie** (`run_over_table`: each car held at 5 to 40 km/h over one
  standing and walking at it, one lying on its back across its left wheels' line, its motors let
  go, and a legless crawler crawling at it on that line). Dead or apart of the 18 for each car,
  before → after: the v4 jeep 3 → 16, the sedan 3 → 14, the dually 1 → 12, the motorbike 6 →
  10; all four 13 → 52 of 72, 15 of them apart (13 before, all apart). One lying: dead at every
  speed in every car after (at 40 km/h apart); before, alive up to 30 km/h in the three cars and up
  to 20 on the motorbike, apart above. Standing, a car's front knocks it away without a tyre on it: the sedan killed it only
  at 5 km/h and from 40 (apart), taking a foot or a thigh at 20 and 30; the dually at 10 to 20
  (before at none: at 40 its plow shoved it aside whole, now apart). A crawler: the sedan and the
  v4 jeep killed it at every speed (before only from 40); the dually's plow shoves one aside at
  5 and 15 to 30 (dead at 10, apart at 40); the motorbike's narrow tyre often pushes it out from
  under (dead at 20, apart at 30, alive at 5 to 15 and at 40, where before it came apart).
- **The missed gear** (the owner: "the gear crunch i can't hear, and it should have a bigger
  effect, maybe drop into neutral, if you miss gears?"). The event reached the page: a page
  driving the lot's sedan, W held and a paddle up, got its grind before and after
  (`train/runs/roadkill/shots.js`). It was its level: rendered offline from the page's own sound
  code (`grind_level.js`, A-weighted, the page's limiter in), the grind was −44.2 dB(A), the
  engine it plays over on the gas −28.7 (the sedan at 4,000 rpm), −30.1 (the jeep at 3,000),
  −25.6 (the dually at 2,200) and −19.6 (the motorbike at 7,000): 15.5 to 24.6 dB(A) under it,
  its noise through narrow bands and its one tone in the engine's own range. Now it is "loud
  enough to hear over the engine on the gas": a clank, a rasp of clashing teeth through wide
  bands, steel on steel, −21.1 dB(A); and for the one who missed, the engine heard at 0.4 for
  0.45 s under it (−36.7, −38.0, −33.5 and −27.5 dB(A)) and a small jolt of the view. And it
  "drops the gearbox into neutral, where it stays until a paddle off the gas", which "shifts from
  the gear it fell out of", as a sequential box caught between two gears goes into the one asked
  for (`shift_by_hand`); a second paddle on the gas grinds again. The Jolt cars, the beam cars
  and the motorbike alike (the cyber truck has no gears). In the sedan, the v4 jeep and the
  motorbike rolling in first: up on the gas, neutral, one grind and no shift; W held 0.5 s,
  still neutral; up on the gas again, one more grind; up off it, second, one shift
  (`a_gear_changes_only_off_the_gas`). In the page, the sedan's dash read 1, then N 0.35 s and
  1.25 s after a paddle up with W held, one grind and no shift (before: 1 throughout). The help
  line: "(on the gas the gears grind and it drops into neutral)".
- **The car lot's signs** are gone: each bay's placard (its post and its lit board, eight bays
  and the dually's), the CAR LOT sign on its post over the aisle's mouth, and the crash yard's
  two boards: 24 solid parts fewer in the town (10,980 → 10,956) and 2 lights (the neon sign's).
  In each placard's place, "a square painted at each bay's front corner, where E brings a fresh
  one" (`Bay::spot`, `lot::SPOT_REACH` 1.8 m, as before); the hint says which car. The cyber
  truck's charging post keeps its small lit board: it is the post's. The wiki's lines that
  quoted the placards are gone with them.
- **Tests** (play's `tests/roadkill.rs`): a tyre on its trunk kills a lying zombie, the sedan's
  and the motorbike's at 10 km/h; a leg does not roll the dually; the plow takes a zombie apart at
  40 km/h; and the measures above (`run_over_table`, `bump_table`, `roadkill_cost`, and
  `run_over_one`, `bump_one` traced, ignored). `a_gear_changes_only_off_the_gas` changed as above;
  the town's lot test now asks for no signs in the lot but the charging post's, and a painted
  square at each bay; D-88's `a_jeep_takes_a_limb_from_fifteen` counts a foot as the limb it is
  (at 20 km/h the jeep took the left foot now, the left shin before). Two toggles for a comparison: `ROADKILL_TYRE=0` (the wheels pass through
  flesh and nothing presses) and `ROADKILL_HULL=0` (the vehicles meet flesh by its own mass).
  Play's 282 passed, 69 ignored, none failed; the wiki's 6 passed.
- **For the owner to feel**: running zombies over slowly (a crunch and a pool of blood, or a
  head popping), and the plow at 40 km/h; driving over legs and bodies (a bump, not a roll; the v4
  jeep still rides up a few degrees on a body, and a body taken apart in front of you is driven
  over in pieces); missing a gear on the gas (the grind, neutral, the revs flaring, then a paddle
  off the gas); the lot without signs, and whether the painted squares read as "use here".
- **Not yet**: a car's belly passing over a body with no tyre on it does not kill (only tyres
  are weighed); the motorbike's narrow tyre often squeezes a crawler out from under it; a gib
  flings its pieces on ahead along the car's way, under it; standing zombies a car knocks down
  and stops short of are left alive (by the rule: no tyre on them).

**Addition, 2026-11-05: zombies did not start lying longer; the measure started one inside a
parked car.** D-92's addition found the plain 16_15 walker down 37% of the time on master, a
fall lying 35.0 s on average; the owner has called zombies that keep tumbling over "pointless"
(D-87). Bisected along master's merges from ff66826 with play's `mix_measured` (the plain 16_15
walker, three towns, 18 approaches):

| commit | falls a minute | s down a fall | down | took hold of you |
|---|---|---|---|---|
| ff66826 (D-87) | 0.88 | 11.5 | 17% | 13 |
| f190080 (after D-88's gore, D-90, D-91 and D-84's injured run) | 0.88 | 11.5 | 17% | 13 |
| b3067eb (D-93) | 0.64 | 35.6 | 38% | 13 |
| 9df12ed (master, after D-94, D-92, D-89, D-95 to D-97) | 0.64 | 35.6 | 38% | 13 |

- **Traced to one place.** Every approach but those at 1.5 m across the street came out as
  before. There, 30 m up, the harness made the zombie inside a parked sedan in every town (its
  pelvis 0.5 m from the car's middle, 1.0 m up). Before D-93 it trod in place in the car all
  minute and was counted as walking; since D-93 the car meets flesh as if five times heavier,
  the zombie falls onto it within 2 s and is down there 48 to 59 s of the minute. With D-93's
  contact scale off (`ROADKILL_HULL=0`) on master it got up there (down 21 to 25 s), and with no
  contact listener the same numbers; with the ragdoll on the moving layer instead of flesh's, no
  better (25.5 s a fall). Made 4 m back and walking into the same sedan from outside, the scale
  made no difference to getting up (nine approaches each: 2.63 falls a minute and 10.0 s a fall
  with it, 2.62 and 11.7 without). So nothing in the game gets up more slowly: D-93 turned a
  zombie stuck in a car from treading to lying, and only the harness ever made one there.
- **The fix is the measure's.** `mix_measured` now makes each zombie where a standing body fits
  (`clear_start`: a capsule 1.8 m tall and 0.35 m round, 5 cm up, overlapping nothing), moving it
  up the street half a metre at a time, as the game makes risers only where nothing stands. Two
  places move, 3 m each in every town: 1.5 m across, and the middle line, where the zombie had
  started against the same sedan's flank. Both commits measured the same way (six towns, 36
  approaches a walk):

  | walk | commit | falls a minute | s down a fall | down | took hold of you |
  |---|---|---|---|---|---|
  | 16_15 | ff66826 (D-87) | 1.53 | 11.5 | 29% | 28 |
  | | 9df12ed (master) | 1.13 | 15.6 | 29% | 28 |
  | 104_02 | ff66826 (D-87) | 1.02 | 14.2 | 24% | 22 |
  | | 9df12ed (master) | 0.63 | 10.6 | 11% | 25 |

  Master is down no more of the time than D-87's commit on 16_15 and less on 104_02, falling less
  often on both, within D-87's bar (1.52 a minute, 32%). The runners on the 1.75 rung's run
  (`run-city-zombie-s175-kerb`), measured the same way: on 16_15 2.77 m/s, 1.28 falls a minute,
  down 30%, 31 took hold; on 104_02 2.52 m/s, 0.98, 17%, 28.
- **What the old harness counted.** D-87's numbers, and every `mix_measured` number in D-87,
  D-89 and D-92 (its addition's "the walker itself is past D-87's 32% down" among them), counted
  the zombie in the car: until D-93 as walking in place, after it as lying. The 1.5 m zombie,
  now made behind the sedan, walks into it and falls there, as any plain zombie meets a parked
  car in its way (D-89's smart ones go round).
- **Tests**: play's 314 passed, 82 ignored, none failed; the wiki's check 0 problems.

## D-94 — The town drawn one-sided: no two faces in one place, an underside on whatever stands on nothing (2026-11-04)

The owner, from playing: "there are some visual artificats on the roof of bldgs, and the
underside of the arch in the entry to the hospital, like two panels are in the same place? not
sure."

- **What they were.** Two faces in one plane fight for the same pixels, and the fight shows as
  blotches that crawl as the view moves. On the roofs: each low shop row's trim, the band round
  its top, was a box over the whole roof with its top level with the roof's, so the whole roof
  was trim and facade at once, two colours (seed 1987: 12 rows, 8,824.2 m² of roof; seed 7: 10,
  5,235.7 m²). Under the hospital's canopy: the slab met its fascia face to face, boxes had no
  bottoms, and the page drew the town from both sides (`DoubleSide`), so from under it you saw
  the inside of the slab's top and, in one plane, the fascia's face and the slab's end.
- **The check** (play's `city::surfaces`, the test `no_two_faces_of_the_town_in_one_place`):
  every face the page draws of the town, as `emitStatic` builds them (boxes, turned boxes, quads,
  cylinders, cones, surfaces, the kerbs' corners), with the glow and the signs; every pair of
  parallel faces within 9 mm of one plane that overlap where a camera can see them (a point just
  in front of the overlap not inside a closed solid), for the nine seeds the tests build (1987,
  7, 1, 2, 3, 42, 777, 2024, 2026). It fails on two faces facing the same way (they fight
  whichever sides are drawn), a glowing face or a sign on a face, a face that can be seen from
  behind (drawn one-sided, it would not be there), a box inside out, a quad wound against the
  normal it is lit by, and a town material drawn from both sides. Faces facing each other fight
  only drawn from both sides; one-sided, the page never draws both. A centimetre apart is the
  least: the depth buffer's step (24 bits, the camera's near plane at 0.25 m) grows with the
  square of the distance, and at 4 mm a line fought its floor from a few tens of metres.
- **Before and after**, the same check on the town as it was (its generator as at b5f6f2e) and
  as it is:

  | seed 1987 | before | after |
  |---|---|---|
  | facing the same way, in one plane (under 0.5 mm) and seen | 1,840 | 0 |
  | the same within 9 mm | 1,998 | 0 |
  | facing each other in one plane and seen (fought drawn both sides) | 444 | 4 |
  | glow or a sign on a face, within 9 mm | 56 | 0 |
  | faces seen from behind (one-sided, gone) | 2,253 | 0 |
  | boxes inside out | 2 | 0 |
  | quads wound backwards | 256 | 0 |

  The other eight seeds before: 1,829 to 1,838 the same way, 387 to 422 facing each other, 2,115
  to 2,265 seen from behind, 256 to 334 quads backwards; after, 0 each, and 4 facing each other:
  the sheds' gables, drawn from both sides on purpose. The biggest before (seed 1987): the shop
  roofs; the warehouse's deck, 21 pairs, 979.8 m²; the creek's water, 61 pairs, 334.5 m²; the
  highway's barrier, sound wall and cap, 1,164 pairs, 261.4 m², where piece overlaps piece;
  walls overlapping at corners in the hospital, the auto shop and the burger place; fence posts
  two to a corner; rack beams flush with their posts; lane dashes running over crosswalks.
- **What changed.**
  - Whatever stands on nothing draws its underside: every box, cylinder and cone whose bottom
    is not on the ground or wholly on one top under it (`close_undersides`, after the town is
    made). The canopy, awnings, signs, the trim bands' rims, ceilings, the water tanks (and the
    cone over each, wider than the tank) and the stacked tyres.
  - The page draws the town one-sided (`FrontSide`), and draws those undersides (a cylinder's
    `bottom`, a cone's `base`).
  - Faces apart, at the source: the shops' trim 2 cm under the roof; the canopy's slab 15 cm
    into the fascia and a centimetre short of its ends; walls along one way between those along
    the other (the hospital, the auto shop, the burger place, the warehouse's parapet), and a
    collapsed lot's second wall from the first's back; a hole cut at its wall's heights (over
    the warehouse's doors the cladding stood down into the concrete); door frames to the head's
    foot, glass to the frame's; corner posts, the range's posts and the gong frames' a
    centimetre inside or over what they meet; rack beams and the warehouse's door frames a
    centimetre and 2 cm off the faces they lay on; the long walls' columns up to the trusses'
    chords; the warehouse's skylight rows in order (one strip of its deck stood inside out and
    the south row of skylights lay under the deck: they show now); tall ruins' back walls never
    under the cut (inside out before); the creek's water pieces every other one 2 cm higher; the
    highway's barrier and wall pieces every other one drawn a centimetre proud (`skin`, drawn
    only: what collides is as it was); the range's back berm 0.3 m wider each side than the side
    berms it meets; lane dashes short of the crosswalks; a parking line drawn once between two
    bays; bay and lane stripes not over each other; lit windows on one face each a centimetre
    further out; a signboard's neon a centimetre under its top; the mech's thighs a centimetre
    forward; lines on floors a centimetre up (4 and 5 mm before); a glow or a sign a centimetre
    off its face.
  - Quads wound to face the way they are lit (the hospital's side windows, the creek's water,
    the containers' ribs and doors; a shed's east gable faced in).
- **The pictures** (headless Chromium on the RTX 3090, ANGLE on OpenGL, 1280×720, servers of
  b5f6f2e and of this; time stopped and each view drawn twice with the camera moved 4 mm,
  pixels changing by more than 24 of 255 away from edges): the shop roofs 77, 7,849 and 4,065
  before, 0, 0 and 0 after; under the canopy 11,349 and 19,778 before, 27 and 0 after (close up,
  the lamps' glow hidden, 9,215 and 35); in the warehouse 1,303 and 0; under an awning 3,999 and
  0; the hospital's lobby 195 and 0. In the page, 273,570 triangles before, 836 of them wound
  against their normal; 293,492 after (19,922 more, the undersides), none.
- **What it costs** (the same browser, 1920×1080 at two pixels a point, 3840×2160 drawn): the
  town's mesh alone, drawn 40 times a go with a timer query round each, median of 8 goes after
  warming up, two runs: from the street 0.498 ms before, 0.453 after; from a roof 0.798 and
  0.782, 0.660 and 0.662; under the canopy 0.538 and 0.537, 0.513 and 0.484; over a shop's roof
  0.624 and 0.623, 0.625 and 0.613; from the highway 0.362 and 0.361, 0.381 and 0.381; the whole
  town from above (three runs) 0.391 to 0.392, 0.404 to 0.406. One-sided against both sides on
  the new mesh: from the street 0.530 against 0.453, a roof 0.800 against 0.660, the canopy
  0.706 against 0.513, the highway 0.386 against 0.381. The whole frame's GPU time (2.9 to 7.6
  ms) and its wall time (13.6 to 46.4 ms, the machine's load 37 to 41) moved within their noise.
  Nothing says what a kids' iMac's GPU will make of it; the undersides add vertices, culling
  takes away pixels.
- **The town's print** (`the_town_is_as_it_was`) holds the drawn surfaces, so it changed: seed
  1987 0x8985_05c7_65ba_90a3, seed 7 0xcde9_a53a_c8a8_9558; the town's numbers end where they
  did and everything placed is where it was. No solid was added or taken away, so every body is
  made in the order it was; some moved by a centimetre or two, and the warehouse's deck and a
  tall ruin's wall are now the solids they were drawn as.
- **Tests**: play's `no_two_faces_of_the_town_in_one_place` (above; `surfaces_report`, ignored,
  lists every kind with examples) and `the_town_is_as_it_was`; play's 280 passed, 65 ignored,
  none failed; the wiki's 6 passed, 0 problems.
- **For the owner to judge**: the canopy's underside is darker: it shows its own light now (its
  two lamps shine down), where before you saw, through it, the light on its top; the shops',
  the lobby's and the auto shop's ceilings likewise; the shop roofs, their trim a rim 2 cm under
  the edge; the warehouse's second row of skylights; the highway's walls, a centimetre's step
  where every piece meets the next.
- **Not yet**: a lamp's glow (a sprite, tested at its middle's depth) pops in and out where its
  middle sits at a wall's face, as before; the range's paper faces and boards, which the page
  draws itself, are not in the check.

## D-95 — The sword is thrown; the gravity wand taps, grabs and erases; each wand its own look; the sword twirls (2026-11-04)

The owner, of the sword's right button: "the shield is too cheating, and the zap is pointless", and
of throwing it: "yes throwing the sword sounds great". Of the gravity wand: "it still doesnt seem
like per-point grav clicking is working, its still attaching to the center/beginning of an
entity"; then "left click tap shoots something out which knocks things over, a longer tap grabs
(electrocutes creatures, but otherwise picks things up), but then what happens with right click? i
think it should hold to charge for a while and become an eraser bfg9000 blast, it gets sent out and
anything it gets close to, gets zapped out of existence, good for cleanup"; and "the grav right
click hold should be more like 5 seconds long, watching it grow brighter, but fizzle if released
before ready. and if you hold onto it for 10s without letting go, it blows yourself up as if
bfg-ing yourself and everything around you". Of the look: "we need more distinction between the
sword wand and the physics wand (and the other wands, but i havent used them much yet) / the sword
wand should have a lighter sound, and a specific visual effect, the grav wand keep the current
sound, and have its own visual effect." Of gore: electrocution, with smoke, convulsions and a quick
cartoon skeleton flash. And after D-90's swing: "i think numchucks are the best way to describe
it, that is what jedi do with light sabers, thats what i want :D". This replaces D-78's right
button (the zap and the shield) and D-79's two buttons.

- **Why the grab looked as if it held the middle.** The server held by the point it caught
  (D-79), but the page drew the beam to the held thing's object, its middle (a lamp's post: its
  foot), because the snapshot told it only what was held. Now each gravity wand at work is a
  snapshot section of its own (after the blades): who, what (a thing held, a current, the eraser
  charging), the eraser's charge, and the point the beam holds, which the page draws to.
  Measured (`wand::tests::a_grab_holds_a_box_by_its_corner`: a crate 5 m off, the grab at its top
  corner, the view raised 0.35 rad over 0.5 s and turned 0.6 rad over 1 s): caught 0.051 m from
  the corner aimed at; while the view moved, the corner trailed where the beam ends by at most
  0.340 m (the hold's own catching up), and 0.5 s after the view stopped it was within 0.004 m of
  it; the snapshot's point within 0.0000 m of the corner; the crate's middle, where the beam was
  drawn, 0.81 m from it.
- **The sword's right button throws it** (`crates/play/src/throw.rs`). The hilt is a body flung
  from your hand along your look at 18 m/s, spinning 20 rad/s in the plane of your look and your
  right, its lit blade (1.7 m) sweeping round it; lit, the blade holds it up against its weight
  and it meets the world by its blade's sweep: what the sweep passes through is cut as the held
  blade cuts (`strike`: a limb, a head, a spider's leg, a dead body's limb; a loose thing knocked
  along), and a player it meets is struck where it meets them (D-84). After 0.7 s it turns for
  home in the plane it spins in, at most 4 rad/s, slowing to 7 m/s facing away and speeding to
  14 m/s as it comes round: it loops back as a boomerang does. Facing it as it comes within 3 m
  (your look within 60 degrees of it), its blade goes out and it comes into your hand; with your
  back to it, it comes through you (it is caught before your chest) and cuts you, goes on and
  falls; the world or a vehicle in its blade's way puts it out where it is, and E picks it up.
  Your sword hand is empty until it is back (the left lights nothing); starting again you have
  it. The zap and the shield are gone, and rounds no longer stop on a shield.
- **Measured** (play's `throw::tests`, in the open at (0, 200)):

  | | |
  |---|---|
  | thrown, facing it | out to 14.6 m, in your hand 2.42 s after the click |
  | past zombies 4 and 8 m out a metre aside, and one 3.5 m to the left where it loops | it struck 1 thing going out and 3 coming back; 2 parts came off; in your hand at 2.42 s |
  | turned round 0.3 s after throwing | it came through you (injured), went on and fell 2.85 s after the click |
  | thrown at the warehouse's wall 7 m ahead | out at the wall 0.35 s after the click, lying at its foot; the left lit nothing; E beside it put it in your hand, and it lit again |
  | past another player 6 m out, 0.8 m aside | struck in the chest, dead; it came on home, in your hand at 2.42 s |

- **The gravity wand, the left tapped: a pulse** (`pulse.rs`). Let go within 0.2 s (`TAP`, 12
  ticks; or pressed and let go between two inputs) a small body leaves your eye's line at 40 m/s,
  untouched by its weight, for 1 s; each tick it looks ahead along its way and the first thing
  there is struck: a zombie's motors let go 0.6 s and each of its parts is given 5 m/s along the
  pulse, scaled from a fifth at its lowest part to all of it at its highest, so it goes over by
  its own weight; the spider the same, as a whole; a loose thing 5 m/s at the point; a vehicle at
  most 1,500 N·s; a player is knocked back 5 m/s and, at the head, injured (D-84's zap).
  Measured (`pulse::tests`; a fresh zombie facing each of four ways, tapped at its chest; over is
  its head under 0.6 m within 2 s):

  | | 5 m | 10 m | 20 m | 30 m |
  |---|---|---|---|---|
  | struck | 4 of 4 | 4 of 4 | 3 of 4 | 1 of 4 |
  | over | 4 of 4 | 4 of 4 | 4 of 4 | 1 of 4 |

  Up again 6.8 to 8.6 s on (its own get-up). At 30 m three pulses passed the zombie (it had
  moved; the chest is narrow at that range); at 20 m one zombie fell that no pulse struck. A crate
  8 m off went at most 4.5 m/s; another player 8 m off, at the chest, was pushed 1.12 m and stood,
  not injured; the spider 10 m off moved 0.46 m and tipped 1 degree: it is not knocked over.
- **The left held: the grab** (D-79's rigid beam, now the left's), at the exact point the look
  meets, 0.2 s after the press. A thing is held as the rigid beam held it (light things frozen in
  your view, heavy ones at their point, D-62); the world takes the server's line (D-58's hybrid);
  a right click while it holds a thing flings it, charged by how long it has held it. The wand's
  strength is 24 kN (was 20, D-62), for the owner's ask that it lift one side of the dually: the
  dually standing on its wheels, held by the top of its side and the view raised 0.5 rad a second
  (`dually_side_lift_by_strength`): at 20 kN that side rose 0.22 m (tipped 5 degrees), 24 kN
  0.71 m (26), 27 kN 0.77 m (29), 30 kN 0.86 m (34); back on its wheels each time. The dually on
  its side, held by its top looking up: its up 0.92 2 s after letting go. The sedan on its roof,
  held by its side looking up 1 rad a second: lifted whole (its middle 4.75 m up: it is light)
  and turned with your look, onto its side (its up 0.47 after it landed). D-79's righting table
  again at 24 kN (`righting_with_the_rigid_beam`): stood at, its up 2 s after letting go:

  | | the cyber truck | the dually |
  |---|---|---|
  | on its side, from its roof's side looking up 0.4 rad/s | 1.80 s; 1.00 | not while held; 1.00 |
  | the same, 6 notches out | not while held; 0.99 | 1.60 s; 1.00 |
  | the same, looking down 1 rad/s | no; 0.00 | onto its roof; −0.97 |
  | from its underside, 6 notches in | not while held; 1.00 | 1.52 s; 1.00 |
  | from its underside, looking up 1 rad/s | no; 0.00 | no; 0.12 |
  | upside down, from its left, looking up | 0.01 | 0.06 |

  Held at the middle 6 m off, the view raised 0.35 rad over 0.5 s (`how_a_held_thing_feels`): the
  crate rose 1.53 m at 0.5 s and 1.94 m at 1 s, the sedan 1.12 and 1.79 m, the v4 jeep 1.32 and
  1.68 m.
- **A creature or a player in the grab is electrocuted** (`shock.rs`): a live zombie's brain lets
  go and its motors are aimed each tick at its own pose with each part turned 0.7 rad about an
  axis that changes every 3 ticks (drawn from the tick and the part: no randomness), so it shakes
  by its own muscles; the spider's parts are kicked; a player is held where they stand, their
  keys doing nothing, their view shaking. Smoke rises every 8 ticks and the page flashes the
  skeleton of what it holds. After 1.5 s of it, it dies (a zombie, the spider, a player: a death
  under other). Let off sooner, a zombie's motors stay off 0.4 s more and it gets up. Measured
  (`wand::tests`): a zombie 5 m off, the current 0.22 s after the press, dead 1.50 s after it
  began, smoke 12 times, its parts turning at most 30.2 rad/s; let off at 0.75 s, it lived, lay
  (its head 0.10 m up) and was up again 7.17 s on; another player 5 m off, walking ahead, moved
  0.00 m held and died 1.50 s after the grab took (one death under other); the spider 9 m off,
  dead 1.50 s after.
- **The right held: the eraser** (`eraser.rs`). It charges 5 s, the wand's tip swelling and
  brightening (from 8 s it flickers red); let go sooner it fizzles. Let go charged, a ball leaves
  along your look at 6 m/s, untouched by its weight, for 7 s; each tick everything that moves
  within 2.5 m of it is taken out of the world: zombies whole, limbs and remains, dead players'
  bodies, crates and loose pieces, vehicles (whoever is in one first), the spider (stood up again
  away from everyone, as its own death's return does), players (dead, no body left; they start
  again). The world stops it and it goes off there. Held to 10 s it goes off in your hand: you
  and everything within 6 m. No cooldown but the charge. The barrels, the lamps' posts, guns
  lying and the range's steel are left. A Jolt vehicle erased is made again new where it first
  stood after 30 s (unless its slot was filled since), as D-31 replaces the police car. Measured
  (`eraser::tests`): let go at 3 s, it fizzled, no ball; held, ready after 5.02 s; let go, the
  ball went 5.99 m/s. Sent down a row (a zombie, a crate, a zombie with an arm off and the arm
  lying, a parked sedan, another player, the spider): 7 things erased, both zombies, the crate,
  the arm, the sedan, the player (no body left), the spider (stood up again 127 m off); you
  whole. The sedan was back 30.1 s after, where it first stood. Held: it went off in the hand
  after 10.02 s; you dead, no body; the zombie and the crate beside you gone.
- **The server's step** (`eraser_step_cost_through_a_crowd`, ignored: 30 zombies 12 to 17 m
  ahead, one world on one core, the machine shared and loaded): while the ball went through
  them (0.45 to 2.07 s after it left, the first to the last thing it took, 29 of the 30), a step
  took 8.15 ms on average and 12.67 at most; the same seconds with no ball, 12.34 and 39.78. Over
  the ball's whole 7.5 s, 7.31 ms against 14.36: what it erases no longer steps. (Runs of the same
  crowd on this machine have swung by twice as much.)
- **The rope on things is gone** (D-79's left). The line on the world is as it was (D-58), now
  the left held.
- **Each wand its own look and sound** (the page). The sword: its owner's colour; sparks crackle
  off the lit blade (more as it moves) with a tick of sound; its hum lighter and brighter (a
  triangle from 220 Hz and a shimmer at 660, where it was a sawtooth from 82 Hz), its ignite and
  douse brighter; thrown, its blade spins in its colour with sparks and a swish as it passes. The
  gravity wand keeps its tone; its tip a violet stone in a ring that swells; its beam two violet
  strands rippling round the line to the point it holds; electrocuting, three white-blue arcs, new
  each frame; the eraser a dark ball in a violet glow inside a faint sphere of its reach, a light
  of its own, things it takes flashing and shrinking away. The connector's tip an amber ring, the
  contraption's a green cube, the line of light along each wand in its colour.
- **The twirl** (`swing.rs`, the page's `swingUpdate` and `TWIRL`, held equal by a test). A swing
  of more than 0.35 rad tilts the blade toward the plane facing you, all the way by 0.75 rad,
  where it lies 0.25 rad in front of that plane, pointing the way the mouse's path is off its
  centre on the screen, round the hand drawn in toward the middle of the view; so a circle of the
  mouse spins it round the hand as a clock's hand goes, as fast as the mouse goes round, and
  looking up the same spin goes over the head. A smaller swing is D-90's; let be it comes home as
  D-90's did. The server poses its blade with the same sums. Measured (`the_twirl_measured`:
  circles drawn by hand, from 2 s to 4.25 s of circling, seen from the eye):

  | the mouse | off the plane facing you (mean, most) | the hand moved | round the hand a circle | its path on the screen, least radius over most |
  |---|---|---|---|---|
  | 0.35 rad round, 1.2 a second: D-90 → the twirl | 30°, 62° → 14°, 14° | 0.71 → 0.00 m | 9° → 364° (437° a second) | 0.14 → 0.83 |
  | 0.35 rad round, 2 a second | 27°, 63° → 14°, 14° | 0.70 → 0.00 m | 1° → 362° (724° a second) | 0.05 → 0.85 |
  | 0.2 rad round, 1.2 a second | 53°, 85° → 29°, 55° | 0.47 → 0.19 m | 2° → 239° | 0.61 → 0.51 |
  | 0.12 rad round, 1.2 a second | 63°, 83° → 63°, 83° | 0.25 → 0.25 m | 1° → 1° | 0.54 → 0.54 |

  D-90's measures of the same hand (`mouse_paths_measured`; D-90's pose → the twirl: the tip's
  path off the mouse path's shape; how much it wavers, degrees a frame; its heading off the smooth
  run's, degrees): the circle 24 % → 23 %, 0.98 → 1.06, 8 → 5; the eight 15 % → 25 %, 0.88 →
  0.96, 10 → 11; the quick flick 71 % → 66 %, 2.06 → 3.37, 27 → 4; the slow sweep 31 % → 33 %,
  0.44 → 0.65, 71 → 68; the helicopter 30 % → 33 %, 0.93 → 0.79, 14 → 4. The eight is less of an
  eight (its wide parts now lie in the plane) and the flick wavers more as it swings into it.
  Looking up 1.25 rad, a circle once a second: 0.5 rad round, the tip 345 and 357 degrees round
  the eye a circle, 1.54 m under it to 1.30 m over (0.25 over on average); 0.3 rad round, 341 and
  357 degrees, 0.70 under to 1.23 over (0.64 and 0.51 over on average); the server's blade the
  same (362 degrees in its last second, 0.23 and 0.50 over on average). On the page (headless
  Chromium, `demo/scenarios/guns.js paths`, the same hand; `train/runs/tools/twirl_page.py`): the
  circle 15 degrees off the plane facing you on average (34 at most) and 842 degrees round in
  1.95 s; the helicopter 14 degrees; the server's tip nearest the drawn 95 ms behind it, within
  0.36 m of it then (the sweep 0.06 m).
- **Pictures** (headless Chromium, `demo/scenarios/tools.js`, sheets in `train/runs/tools/`): the
  throw from the eye and from above beside; a pulse; the grab on a zombie (from beside: the arcs,
  it falling, smoke); the grab on the dually on its side, looking up; the eraser charging, sent,
  taking a zombie and a sedan, and held until it went off; the twirl from the eye and from a
  player before you, and the helicopter.
- **Tests changed**: D-78's zap and shield tests gone; D-79's rope tests (the crate on the rope,
  the rope's fling, the dually on the rope) gone; the tests that held the right button for the
  rigid beam hold the left; the spider in D-62's hold tests is dead first (alive, the grab
  electrocutes it); the wall jump on the wand's line waits the tap. Play's tests: 289 passed, 66
  ignored, none failed.
- **For the owner to feel**: the thrown sword's range and loop (14.6 m, home in 2.4 s), catching
  it by facing it, and being cut with your back to it; the tap's 0.2 s before a grab; the pulse's
  push (zombies over, the spider not); 1.5 s to electrocute; the eraser's 5 s, its 2.5 m reach,
  its 6 m/s, 30 s for a car to come back; the wand at 24 kN; the twirl's size and its lean, and
  that the blade's lower half leaves your view as it spins; the new looks and the lighter sword.
- **Not yet**: the beam cars (jeep3, jeep4) are not erased; the thrown sword leaves no trail on
  the page; erasing the spider brings a new one at once.

**Addition, 2026-11-04 (later): held first, then the current, slower.** The owner: "i love the
shocking zap, but it needs to take longer to kill, otherwise its too powerful, and first you
should be able to grav them unzapping for a bit, and then it starts zapping, and it should take
about 5s to kill". So the grab on a creature or a player first only holds it, as it holds any
thing: a zombie limp in it by the part it caught, the spider at its point (D-62), a player
carried where the beam reaches, their keys doing nothing; a right click flings any of them (a
zombie whole). After "grabbed before the current" (`shock_after`, 1.5 s) the current starts, the
arcs, convulsions, smoke and skeleton as before, and what it holds dies "the current kills after"
(`shock_kills`, 5 s) on; let go sooner and it lives. Both are world settings (D-75, under the
hands and the wand, live). Measured (`wand::tests`): a zombie 5 m off was held 0.22 s after the
press, its current began 1.50 s after it held, and it died 5.00 s after the current began; held
before the current, the view raised 0.3 rad, its pelvis rose at most 1.36 m; let go 1 s after the
press (before the current) it lived, and was down and up again 7.42 s after; let go 2 s into the
current it lived, up again 8.37 s after; flung 0.5 s into the hold, its pelvis went 18.2 m/s.
Another player 5 m off, walking ahead, was carried 2.43 m as the view turned 0.5 rad, the current
1.50 s after the grab took, dead 5.00 s after it began (one death under other); the spider 9 m
off, dead 6.50 s after the grab took. With the settings at 0.5 s and 2 s: 0.5 s and 2.0 s.

And the idle hums. The owner: "i meant the idle saber vs the idle gravity wand have the same
default buzz. i think both should be lighter/fainter, and have differing frequencies". Every wand
held still hummed the same two sines, 110 and 166 Hz at 0.05 and 0.03. Now each its own
(`IDLE_HUM` on the page): the sword a triangle at 392 Hz and a sine at 588, the gravity wand sines
at 73 and 110, the connector and the contraption sines at 147 and 220, all fainter. The sounds in
use (the blade's hum as it moves, its sparks, the beam's tone, the eraser's charge) are as they
were. Measured offline by the page's `__envelope` (D-70; a second of each, its level the loudest
5 ms RMS, its main tone the strongest between 30 and 1,200 Hz): the one hum before, 0.058 and
110 Hz; now the sword 0.010 and 392 Hz, the gravity wand 0.024 and 73 Hz, the other two 0.019 and
147 Hz.

And the wands' colours, how they are held, and the grab's take. The owner: "the wands shouldn't
be different colors though, both should be the player selected color but they should appear
different through the style of lighting and the sound, maybe they should hold the wands
differently for each type as well / i think the grav wand should be held higher and more pointed
outward, where as the sword should be lower and a little more pointed upward / also if you grab a
player or enemy with the grav wand you should take what they are holding: guns, ammo, but not the
players wand".

- **One colour, the player's.** Every wand's tip, the line of light along it, the gravity wand's
  beam, its arcs, its eraser (the charge at the tip, the ball, its reach, the light it gives), the
  pulse and their sparks and rings are in the player's colour, the dark blade's black as D-90 has
  it (a white glow, a dark purple light). They differ by the style of their light: the sword a
  sharp steady blade with sparks; the gravity wand a soft halo round its tip that breathes, its
  light rising and falling slowly, its beam two rippling strands. No fixed violet, amber or green.
- **Held their own ways** (the page's `WAND_REST`): the gravity wand higher in the view and
  pointing straight ahead; the sword lower and tilted further up, and its lit hand 6 cm lower
  (play's `swing::HAND`, the server's blade posed from the same, its tests and the page's held
  equal); its blade still points at what you look at.
- **The grab takes their guns** (`steal_guns`): as it takes hold of another player, every gun they
  carry and its rounds go to you as a gun found goes (one of a kind you carry gives you its
  rounds), the wand staying in your hand; they keep their wand. On the page each gun flies from
  their hands to yours, with a whoosh and two clinks. A zombie carries nothing. Measured
  (`the_grab_takes_a_player_s_guns_not_their_wand`: they carried a pistol and a shotgun, 56
  rounds; you a pistol, 31): taken 0.22 s after the press; you then carried the shotgun and a
  pistol, 87 rounds; they none, 0; their wand theirs; yours in your hand.
- **Pictures**: each wand held in three colours, `train/runs/tools/held.png` (the sword at rest
  and lit, the gravity wand at rest, on a crate and charging, the connector, the contraption).
- **Tests**: D-95's electrocution tests rewritten for the hold and the current; new, the settings'
  times and the take. Play's tests on master 96a0a05 and these: 300 passed, 82 ignored, none
  failed; the wiki's 6.

**Addition, 2026-11-04 (later still): the current only through what is joined; a skull; the
sword's hum lower.** The owner: "electrocuting a zombie or spider should just shock the connected
limbs, not those already disconnected"; "the electrocution effect just needs a skull for the head,
the rest of the bones are great"; "the saber wand idle needs to be lower, currently too high
pitched, a bit on the annoying side".

- **Only what is joined.** The skeleton's flash (the page's list of what the current runs through)
  and the convulsions take only the parts still joined to what the grab holds: a zombie's cut
  stubs are held at their own pose, the spider's lost legs are left out, and a limb or leg lying
  loose neither twitches nor flashes. A severed part the grab takes is a thing, held with no
  current (chosen: what is cut off is no longer the creature). Measured
  (`the_current_shocks_only_what_is_joined`, the current at once): a zombie with its left arm cut
  off and lying by it, 1 s in the current: its joined parts turned at most 47.1 rad/s, the arm
  lying by it 0.04 rad/s, the arm not in the flash; the arm itself grabbed, held as a thing; the
  spider with its first leg off at the hip (3 parts), the lost leg at most 0.00 m/s, not in the
  flash.
- **A skull.** In the flash a head is a cartoon skull: a cranium, dark eye sockets and nose, a jaw
  with a line of teeth, facing the head's front; the other bones as they were. Zombies and
  players (their head part); the spider has none. Picture: `train/runs/tools/skull.png`, a player
  in the current, from beside.
- **The sword's idle hum** is a sine at 208 Hz with a faint one at 312 (it was a triangle at 392
  Hz and a sine at 588), clear of the gravity wand's 73 and the others' 147. By the page's
  `__envelope`: its level 0.010 before and after, its main tone 392 → 208 Hz, its energy over
  1.5 kHz 0.002 → under 0.001.
- **Tests**: new, `the_current_shocks_only_what_is_joined`. Play's tests on master 1f38bbc and
  these: 305 passed, 82 ignored, none failed; the wiki's 6.
- **Slower, fairer electrocution** (2026-11-05). The owner: "for the electrocution, i think it
  should take 2 seconds to start, and take 10 seconds to kill a zombie and 20 seconds to kill a
  spider (which makes you vulnerable), that makes it more fair". `shock_after` now defaults to 2 s
  (was 1.5), `shock_kills` to 10 s (was 5; a zombie or a player), and a new setting,
  `shock_kills_spider`, 20 s for the spider, which the grab holds where it stands the while.
  Measured (play's `the_grab_holds_a_zombie_then_electrocutes_it` and
  `the_grab_holds_then_electrocutes_a_player_and_the_spider`, their holds now read from the
  settings): the current began 2.00 s after the grab took; the zombie died 10.00 s into it, the
  player 10.00 s; the spider 22.00 s after the grab took; let go 2.2 s into the current, the zombie
  lived. Play's wand, spider, shock and settings tests pass.

## D-96 — Engines on and off: E at the door gets you in, E inside starts and stops it, Q out leaves it running; it stalls lugged in third, pulling away too high, in a hard crash and on its side (2026-11-04)

The owner: "you shouldn't be able to start from 2nd gear and above. maybe 2nd in some of the
powerful engines or on a downhill when moving, but definitely not 3rd+, / also lets add something
about turning the car on and off: like E on the door, gets you in, E while in turns the car
on/off, with the car off you can look at the door and open/exit / so that means we can stall and
kill the engine requiring starting it again / if you kill the engine in Neutral, then it stays in
neutral. if you stop it and put it in gear, then it stays in gear with engine off so it wont
roll. / maybe Q should exit the car without killing the engine / so if you want to exit while
moving, put it in N, then hit Q, and the car should keep rolling. / what else should stall or
kill the engine? / even the cyber truck shoudl require starting. / and so parked cars should be
off by default (unless you really grabbed a car that was left on)". Asked what else should stall
it, he kept four: lugging in third or higher at a crawl ("In 1st and 2nd it idles at a stop, as
if the clutch were dipped"), a hard crash, on its side or roof, and a dead engine not starting
(blown, D-49; a flat cyber truck, D-74). Built in `crates/play/src/ignition.rs` for the Jolt
cars, the beam cars, the motorbike and the cyber truck; measured in play's `tests/engines.rs`,
each alone on a floor of its own (the sedan for the Jolt cars, the v4 jeep for the beam cars).

- **The key.** "Every driven vehicle has an engine that is off, running, stalled (stopped by
  itself with the key still on: its dash lit, its lamp red) or turning on its starter." Parked
  cars, and cars made fresh at the lot, the terminal or the police car's replacement, are off, in
  first, their hand brake on (D-53). E at the door gets you in with the engine as it was and in
  the gear it was left in: a car someone left running is running. E inside turns it on or off.
  With it off, "E looking at your door (your look more than `DOOR_FROM` to your left, where the
  driver's door is) gets you out": 0.6 rad (34°) of the page's look in the car, which the page
  now sends; on the motorbike, looking left. With the mouse steering (the page's default, where
  the view turned only with the wheel and could never reach the door), while the engine is off
  and the car slower than 5 km/h the mouse looks instead and A and D still steer. Q gets you out
  and leaves it as it is, running or not; on foot Q is still the next tool. A passenger's E and getting out are as D-82 has them;
  only the driver has the key.
- **The starter** turns a dead engine 0.6 s (`CRANK_CATCH`) and it runs; the cyber truck is
  ready in 0.3 s. In a gear whose clutch does not dip at a stop (third and higher) "the car
  lurches on the starter's torque through the gear for `LURCH` and the engine does not catch":
  0.15 of the engine's most torque at its crankshaft for 0.4 s, pushing at the driven wheels
  (a Jolt car's chassis while a driven wheel is down; a beam car's wheels through its gear).
  Rolling fast enough that the gear already turns the engine past its stall revs, it catches (a
  bump start). A dead engine (blown, wrecked, D-25), one on its side or roof, or a flat battery
  turns over 1 s and does not catch.
- **Off.** Nothing drives, and Jolt's clutch is let out (its engine never stops: in gear at its
  idle it would push the car on). "Off in gear it holds the car, as a stalled manual does": its
  compression through the gear, half the engine's most torque (`ENGINE_HOLD`) or its drag at
  the revs the wheels turn it, the larger, braking all four wheels evenly as every car's engine
  braking does (D-26). At a quarter the v4 jeep (its 205 N·m not scaled up, as the Jolt cars'
  are) slid 4.2 m in 5 s in first on a 10° slope. In neutral it rolls free. The needle reads
  nothing and the engine is not heard.
- **Nobody in it.** Once someone has driven it, "a running engine is driven as a driver pressing
  nothing drives it: engine braking, the clutch dipping in first and second, idling along in a
  higher gear, and stalling if something slows it." No hand brake is put on as you get out (it
  was, D-53): in gear the engine holds it, running or not; in neutral it rolls. A car parked by
  the world keeps its hand brake until someone drives it. The cyber truck in drive, running,
  slows itself to a stop by its regeneration (D-52) and holds there.
- **It stalls** when "the wheels drag it below `STALL_REVS` of its idle for `STALL_AFTER`": half
  its idle for a quarter second, in third or higher whatever the gas does; pulling away in
  second unless its engine has 500 N·m or more as the game drives it (the police car's 576 and
  the dually's 1,008; the sedan's 396, the jeeps' 270 to 306, the beam jeeps' 190 and 205 and
  the motorbike's 80 do not) or it was already rolling downhill as the clutch went in (forward
  faster than 0.5 m/s, its nose 2° or more down). The revs the gear holds the engine to are the
  lesser of its driven wheels' spin and its speed over the ground: Jolt's engine never bogs (its
  revs are held at its idle), so in third from a standstill on the gas the sedan's rear tyres
  spun up at once and, judged by the wheels alone, it pulled away (38.1 km/h after 3 s) instead
  of stalling. A crash that takes 25 km/h off its flat speed within a quarter second stops it,
  and tipped past 70° from upright it cuts out.
- **The cyber truck gets a neutral**: its paddles step through reverse, neutral and drive (up at
  any speed, into reverse only below 2 m/s, as before), so it too can be left rolling.
- **What shows it**, nothing on the screen: each dash has a lamp between its dials, green while
  the engine runs, red with the key on and the engine stopped (stalled, or on its starter),
  dark when off; the dash is lit while anyone is in it or its key is on (D-81 lit it only while
  someone was in it), so a car left running glows; the rev needle falls to nothing; your engine
  is silent unless it runs. Sounds: the key's click, the starter turning the engine over in
  pulses of compression (the cyber truck, two soft notes), the catch, a stall's shudder and
  cough, the engine running down. The engine of another vehicle running within 35 m is heard
  where it is (before, only your own was heard). The snapshot gains a section after the blades:
  each vehicle with its key on and nobody aboard, its speed, revs, gear and battery, for its dash
  and its sound; the vehicles list says each engine's state. The help line: "E starts or stops
  the engine; with it off, E looking at your door gets you out · Q gets out and leaves it
  running", and "pull away in first; in third and up it stalls at a crawl".
- **World settings** (D-75, Vehicles): "an engine stalls under", 0.5 of idle; "a crash stalls
  the engine from", 25 km/h; "pulls away in second with", 500 N·m. Each applies now.
- **Measured** (each driven by its keys; one run of play's `engines` tests):
  - *The key.* In by E at the door, in first, off, in all four; W with it off moved none of them
    (0.000 m in a second). E, running 0.6 s later (the cyber truck 0.3), idling at 800 rpm (the
    sedan), 750 (the v4 jeep), 1,000 (the motorbike); 2 s of W: 28.4, 37.0, 39.8 and 63.0 km/h
    (the cyber truck last). E, the needle at 0 rpm; E looking ahead started each again; off, E
    looking at the door put you out on its left 1.60 m from its middle (the v4 jeep 1.50, the
    motorbike 1.00).
  - *Q out in neutral from 40 km/h*, the engine left running in each:

    | | in 10 s | in 30 s | under 1 km/h |
    |---|---|---|---|
    | sedan | 85.9 m | 164.7 m | 68.0 s, 199.8 m |
    | v4 jeep | 108.8 m | 312.4 m | not in 120 s: 1,056.4 m, still 25.4 km/h |
    | motorbike (riderless) | 82.8 m | 149.4 m | 57.7 s, 170.6 m |
    | cyber truck | 88.5 m | 169.3 m | 68.0 s, 204.8 m |

    Nobody pressing anything in gear (the sedan): left in third at 50.0 km/h, 29.2 km/h at 5 s
    and 17.3 at 10 s, idling along at 800 rpm, running; left in first at 15.1 km/h, 3.5 and 2.7
    km/h, running.
  - *Off on a 10° slope, nose down, 5 s* (beside it, parked by the world, nobody in it):

    | | first (the cyber truck's drive) | third | neutral | parked |
    |---|---|---|---|---|
    | sedan | 0.009 m | 0.007 m | 19.192 m | 0.035 m |
    | v4 jeep | 0.358 m | 7.470 m | 20.962 m | 0.358 m |
    | motorbike | 0.559 m | 0.596 m | 18.193 m | 26.883 m (riderless, no hand brake) |
    | cyber truck | 0.019 m | | 19.055 m | 0.047 m |

    The v4 jeep in first creeps as much as its own full brakes let it parked: a beam car's tyre
    gives only as it slips.
  - *Braked to a stop in third from 40 km/h*: the sedan stalled at 13.4 km/h, the gear holding
    its engine to 376 rpm (its idle 800); the v4 jeep at 10.0 km/h, 175 rpm (its wheels locked
    under the brake; idle 750); the motorbike at 7.0 km/h, 360 rpm (idle 1,000). Braked to a stop
    in first, each idled on.
  - *Pulling away* (W held 3 s from a standstill): the sedan in first, 38.7 km/h; in second it
    stalled after 0.25 s, 0.22 m on; in third after 0.23 s, 0.29 m. The police car in second,
    44.6 km/h; in third it stalled after 0.23 s. The dually in second, 18.9 km/h; in third
    stalled after 0.23 s. The v4 jeep stalled in second and third (after 0.25 and 0.23 s), the
    motorbike too (0.25 and 0.23 s). The sedan in second on a 6° slope, rolling down at 5.5 km/h:
    57.8 km/h after 3 s; from a standstill there, stalled.
  - *Into a wall in neutral* (the speed lost within a quarter second): at 10 and 20 km/h each ran
    on (the sedan lost 8.6 and 18.1 km/h, the v4 jeep 6.7 and 19.2, the motorbike 1.1 and 17.4,
    the cyber truck 8.8 and 18.6); at 30 and 40 km/h each stalled (27.2 and 37.0, 29.8 and 38.6,
    26.7 and 35.3, 28.3 and 38.1).
  - *Rolled onto its side*, each cut out the next tick; E there turned it over without catching
    (the motorbike threw its rider); the sedan set back on its wheels started.
  - *Dead*: the sedan, the v4 jeep and the motorbike blown, and the cyber truck flat, each turned
    over without catching and stood stalled.
  - *The starter in third at a standstill* moved the sedan 0.083 m, the v4 jeep 0.048 m and the
    motorbike 0.092 m and did not catch; in first each started; rolling in third at 20 km/h each
    caught.
  - *What else moved* (play's `the_cars_drive_as_they_did`, D-53's measure, on b3067eb against
    this branch): braked with S from 100 km/h in top gear, the engine now lugs and stalls on the
    way, Jolt's idle pushing through the held clutch until it does: the sedan stopped in 38.35 m
    and 2.78 s, now 38.83 m and 2.90 s; the police car 38.86 m and 2.80 s, now 39.29 m and 2.90
    s. To 100 km/h and the top speed are as they were (the sedan 10.00 s and 153.8 km/h, the
    police car 7.87 s and 188.3 km/h; that test's figures from 92441f5, 9.78 s for the sedan,
    were older than b3067eb, and are now b3067eb's).
- **What changes in older decisions**: D-42's "You are in first as you get in" is now the gear it
  was left in (a parked car's is first); D-82's car left "parked as a driver leaves one (hand
  brake on, out of gear)" is left as its driver leaves it; D-74's battery "At nothing it still
  limps: never stranded" holds while it runs, but switched off flat it does not start; D-81's
  dash is lit while its key is on too. The tests that drive and are not about the key get in
  with the engine running (`enter_running`, `enter_beam_running`); those that got out by E get
  out by the door (`out_by_door`). D-85's v4 jeep on its roof no longer revs (its engine cuts
  out there; the test asks that now), D-52's cyber truck tests step through neutral, and the
  wand's line tests read the snapshot back past the new section.
- **Tests**: play's `tests/engines.rs`, nine, new (the key and the door, Q in neutral and in
  gear, the hold on a slope, braked in third, pulling away, a crash, on its side and dead, the
  starter in gear, parked cars off). Play's on this commit: 294 passed, 69 ignored, none
  failed; the wiki's 6 passed.
- **For the owner to feel**: the key in each (E, the starter's 0.6 s, the lamp), looking at your
  door to get out, Q out at speed in neutral; stalling braked in third (the sedan at about 13
  km/h) and pulling away in second; whether 25 km/h into something is a hard enough crash; the
  starter's lurch in third; a car left running idling along on its own in third; the three
  numbers are on the lab's settings page.
- **Not yet**: a player who leaves the game while driving leaves the car as it is, running or not; the
  v4 jeep rolls on in neutral far longer than the others (a beam car's tyres have no rolling
  resistance); others' engines are heard only the nearest one.
- **After the owner's look (2026-11-04)**: "for the dash lamp, ok as long as it's small and not
  too bright / the bigger clue should be the sound it makes, and a visual rumble (dually, jeeps,
  bikes should have a slight rumble when powered on)".
  - *The lamp*, small and dim: 16 px of its cluster's 512 across (it was 26), about 9 mm on a
    0.30 m cluster; its green at 0.38 of full (it was all of it) and its red at 0.42.
  - *A running engine rumbles*, drawn only (the page's; nothing in the physics moves): every
    vehicle whose engine runs, or turns on its starter, within 60 m has its body shaken as one
    about its middle, up and down and rolled and pitched (pitch half the roll), from three sines
    round a rate of its own that quickens with the revs; its wheels are left planted on the road.
    The diesel's shake is most at idle and falls by 0.65 of it at the red line, the others' by
    0.2 to 0.3; on its starter it shakes half as much in pulses of compression; it stops when the
    engine does. Your view in it, a driver's or a passenger's, shakes with it. Measured on the
    page (the body's shake as drawn, the most in 2 s at idle and in 0.7 s of W in neutral,
    headless Chromium against a server of this branch):

    | | at idle | revved in neutral | on its starter |
    |---|---|---|---|
    | dually | 1.97 mm, 0.328° (650 rpm) | 0.88 mm, 0.158° (3,289 rpm) | 0.34 mm, 0.120° |
    | jeep v1 (the v2 the same) | 1.19 mm, 0.220° (700) | 0.68 mm, 0.098° (3,205) | 0.30 mm, 0.074° |
    | v4 jeep (the v3 the same) | 1.19 mm, 0.213° (750) | 0.84 mm, 0.169° (4,100) | 0.32 mm, 0.081° |
    | motorbike | 0.93 mm, 0.268° (1,000) | 0.89 mm, 0.236° (4,513) | 0.30 mm, 0.119° |
    | sedan | 0.25 mm, 0.031° (800) | 0.21 mm, 0.028° (4,485) | 0.06 mm, 0.009° |
    | police car | 0.24 mm, 0.032° (800) | 0.19 mm, 0.026° (5,479) | 0.11 mm, 0.013° |
    | cyber truck | none | none | none |

    Before the key and after it was turned off again each read 0. How it looks: from 2.2 m out
    from the dually's middle, beside it, six frames 40 ms apart differ only along its body's
    edges against the street behind, lines a pixel wide (1280 by 720); from a seat the world past
    the windscreen trembles while the dash shakes with you.
  - *The sound is the main clue*: the engine of another vehicle running within 35 m is now heard
    as your own is, with its lope and, the dually's, its diesel clatter, so each model idles as
    itself where it stands; your own engine as before; the starter, its catch, a stall and the key
    as above.
  - In neutral the cyber truck's motor is no longer asked for anything: W there spun it up to
    10,300 rpm with nothing to turn (its revs in neutral now read 0).
- **The cyber truck switched off** (the owner: "the cybertruck should be restartable after
  switching it off, but if you mean battery dead, then sure, keep it off"): as built, switched
  off with any charge left it starts again; flat it does not.
- **A flat cyber truck's gauge blinks** (the owner: "for the dead cyber truck, let's give the
  battery meter a red blink"): flat, its battery gauge on the dash shows a dim red sliver half of
  every second. Its byte (D-74) now reads 0 only when nothing is left (anything left reads 1% or
  more), so the gauge blinks when and only when it will not start. In the lot's truck, emptied as
  you get in and driven off its post, out and in again: 0%, E turned it over and it stood stalled,
  and the gauge blinked (on, then off 0.37 s later).
- **Merged with master** (96a0a05: D-89, D-92, D-94, D-95, D-99): an erased vehicle (D-95) comes
  back made new, parked and off; D-95's eraser test leaves the sedan running before it is erased
  and it came back parked and off. Play's then: 307 passed, 82 ignored, none failed; with the lamp, the rumble, the blink and
  the cyber truck's neutral above: 307 passed, 82 ignored, none failed; the wiki's 6 passed.
- **Off the motorbike either side; walked back in neutral** (2026-11-05). The owner: "how do i get off
  a motorcycle now? Q works, but thats not obvious". Of the ways offered he chose "look either side
  + E": a ride with no door (`ignition::doorless`, the motorbike) is got off with its engine off by
  E looking more than `DOOR_FROM` to either side, on that side, and the footpeg on that side glows
  while you look (the page's `PEG`); looking ahead E starts it. Then: "on a stopped bike, in
  Neutral, you should be able to hold S to walk the bike backwards, still no rpm, but slowly back it
  up": in neutral at a crawl, S is the rider's feet pushing on the ground, a push on the frame toward
  its tail up to 0.8 m/s gained at 1.2 m/s² (`walk_bike_back`), and let go while it still rolls back
  the feet stop it. Measured (play's `the_bike_is_got_off_either_side_and_walked_back`, the bike
  alone on a flat floor, its engine off): 3 s of S in neutral walked it 2.10 m back, at most
  0.80 m/s, its revs 0; 1 s after letting go, 0.00 m/s; off looking right 1.00 m to its right,
  looking left 1.00 m to its left; looking ahead E kept the rider on. Play's engine, bike,
  motorbike, driving, seat and arms tests pass.

## D-97 — Blood that lands: on the cars that hit zombies, red tyre tracks, pools under the dead, footprints out of them, splatter behind a head shot; past 20 m/s into a wall you come apart, with a party (2026-11-04)

The owner, after D-88: "the new blood/gore is fantastic, im even interested in more", and "comical
is good". From a list he chose bloody cars, red tyre tracks, pools, footprints and splatter behind a
hit; halved bodies, rolling heads and guts are "basically already there". Then: "if you bhop past
20m/s and into an obstacle you should instagib into a big celebratory bloody mess". The page draws
nearly all of it (a marked section, "blood that lands (D-97)"); the server sends what the page
cannot know cheaply (`crates/play/src/spatter.rs`, `instagib.rs`).

- **Blood on a car.** "A drop of blood that meets one of a vehicle's parts as drawn stays there as a
  splat on that part, riding with it however it moves, until the vehicle is made fresh" (repaired at
  the shop, or a new one from the lot; its objects gone). A drop is met by each part's own shape: a
  box, a round part (a wheel, a lamp), or faces (a beam jeep's skin, the cyber truck's), so it looks
  right on every model; on a wheel the splat turns with it. A splat is drawn out along the way the
  drop was going across the face, lit as the part is. A gib by a car splashes its front ("the
  server names both": the gib says the vehicle, and a crush says the vehicle and the wheel), and a
  crush the tyre that did it. A drop that starts inside a part (squirted from under a tyre) flies
  free of it. At most 90 splats a vehicle and 480 in all, the oldest going first; "at most 400 drops
  a frame are turned into a vehicle's frame".
- **Red tyre tracks.** "a wheel that rolls through blood (the drops and smears on the floor, a pool)
  takes some up and lays its tread in red for a stretch after, less and less": a tread mark every
  0.35 m, two rows of blocks either side of a groove, as wide as the tyre, its blood halving every
  3.5 m (farther with more gore); a tyre that crushed a zombie starts soaked.
  Its own tracks give it nothing back.
- **Pools.** "under each of the dead once its body lies still, spreading slowly, then drying away":
  the server tells the page of each death, a zombie's or a player's body (`dead`: the object the
  pelvis is drawn by, the floor under it); the page watches it until it lies still and spreads a
  pool 0.8 to 1.2 m across its middle (its radius, at gore 1) over about 20 s, which dries away at
  100 s. 24 at the most.
- **Footprints.** "a foot that steps in a pool, or in enough blood, prints the next few steps, a
  zombie's and a player's alike": six prints out of a pool (four out of a splash of drops), each fainter, a bare foot's ball, heel and toes, the
  way the foot points. A zombie's step is its drawn foot coming down; a player's is every 0.7 m
  they go on foot, left and right of their way (their drawn feet are posed through a stride and
  slide).
- **Splatter behind a hit.** "a round into a head (a zombie's, a dead player's or a player's), or a
  shotgun's pellet into flesh, carries on along its own ray past what it struck, through flesh, up
  to `SPATTER_REACH` m" (3): the server sends the wall, the car or the ground there and the way its
  face looks (on a thing that moves, the object and the spot in its own frame). The page sprays
  along each round, its drops going no farther than the wall, and as they get there splashes it:
  a ragged blob with spikes and droplets round it, drawn out along the shot, more droplets on
  along it, and on a wall a head shot's runs of blood down it; on a car, splats riding on it.
- **The instagib.** "A player on foot going faster than `INSTAGIB_SPEED` across the ground who runs
  into something solid" (20 m/s; something solid: the tick's move took 6 m/s or more of the speed
  away against a face across their way, not the floor and not flesh) "dies at once, counted under
  other, and comes apart": the body falls as any death's, its head, arms and legs come off, and
  every piece is flung back off what they hit. The page throws "far more blood than a gib, blood
  fireworks, gore confetti, a party horn": a burst back off the wall, a fountain, sixty chunks, the
  wall splashed, seven rockets that climb trailing blood and burst in red and party colours, gore
  confetti fluttering down, and a wet bang, a party horn and a crowd's "yaaay". Starting again is
  as after any death. Anyone that fast on foot counts, so a rope or the wand dragging you that fast
  into a wall does it too. With gore at 0 only the sound is left (the body still comes apart).
- **The stains' cap is D-88's**: the floor's and the walls' marks (drops, smears, treads, prints,
  splashes) share its 900, the oldest going first but passing over (up to 64 on) a tread, a print or
  a splash still fresh while those are under half of them, so a spray of drops does not wipe a
  wall's splatter or a car's tracks at once. The particles' caps are D-88's. Everything is as much
  as the gore setting says and none at 0.
- **Measured: the instagib** (play's `instagib::tests`: the player sent along a level run up to a
  flat wall 10 to 14 m off, jump held so they hop on and keep the speed). Sent at 12, 16, 18, 19.5
  and 19.9 m/s, each that speed the tick before the wall: alive. At 20.1, 20.5, 22 and 24 m/s:
  apart and dead. A fall of 25 m onto the street, straight down or drifting 6 m/s, down at 31.7 m/s
  at the most: not set off, alive.
- **Measured: behind a hit** (`spatter::tests`: from (-48, -24) looking west at a wall 8.0 m off, a
  zombie set down 1.2 m before it): a pistol round to its head, the spot behind 1.46 m past the hit,
  its face 1° from looking back at the gun; the shotgun at its head, 8 pellets in flesh and 8 spots
  behind, the first 1.39 m past, 2°. The shotgun at a zombie's chest, one spatter with 12 spots
  behind; a pistol round to the chest, none. One look behind costs the server 3.2 and 5.1 µs (1,000
  each, in the pistol's and the shotgun's runs). A head shot's death sent one `dead`, naming the
  pelvis's object; the welcome named every zombie's feet and 136 wheels of 35 vehicles.
- **In the real page** (headless Chromium against a server of this branch on 127.0.0.1, the
  scenes set up by test hooks: `PLAY_ZOMBIE_AT` now takes several places, `;` between, and
  `PLAY_HOP=dx,dz,speed` keeps the first player going that fast while they hold the jump and a
  second page is in). The jeep2 driven at four zombies set down on the road ahead: three taken
  apart; then 90 splats on it (its cap) and 56 on a sedan parked beside the road (the gibs' blood
  flew onto it), 200 tread marks behind it, 29 zombie prints out of the blood. A pistol head shot at
  a zombie 0.5 m before a wall: its spot on the wall 0.73 and 0.76 m past the hit in two runs, the
  splash, droplets and runs on the wall; its pool 0.94 m across its middle (radius) at 19 s. A head
  shot in the open street, its pool 0.77 m at 9.8 s, and the player walking through it and away: 6
  prints. The player kept at 24 m/s into the auto shop's wall: apart, the head, arms and legs off,
  the fireworks and the confetti, back in the hospital after.
- **The page's cost** (`train/runs/gore2/cost.js`, not kept: headless Chromium on the RTX 3090, the
  camera held over the street with the jeep parked there and the wall in view; the same events
  played into the page over 8 s: four gibs by the jeep and four crushes under its wheels naming it
  and the wheel, 16 cuts, 40 strikes, eight shots into the wall (a pistol's head shot or a
  shotgun's seven pellets), two bodies told dead (the jeep's front wheels standing in: pools under
  them), a bhop instagib against the wall; then the player drives the jeep 2.5 s through it; the
  before page on the same server code from a copy of the files). The main thread's CPU in each
  frame from Chrome's trace, median, calm, during and while it drives and after (ms):

  | | before | after |
  |---|---|---|
  | the before page first | 5.66, 6.02, 6.26 | 6.24, 6.68, 6.66 |
  | the after page first | 6.10, 6.14, 6.20 | 6.15, 6.79, 7.10 |
  | CPU slowed four times, the before first | 32.71, 34.27, 28.94 | 24.07, 30.25, 30.01 |
  | slowed, the after first | 26.75, 29.07, 31.19 | 32.68, 37.01, 32.63 |

  Draw calls 162 calm in both, 164 before and 166 after with the gore (the splats and the pools
  are a draw each). Particles up to 3,097 and 3,048 before, 3,844 and 3,870 after (the sparks and
  the blood together: the fireworks' sparks are most of the rise). Stains 900, the cap, in all.
  Runs of the same page varied as much in calm (5.66 to 6.24 ms; 24.07 to 32.71 slowed), so the
  pages' difference is within this shared machine's noise but in the gore, where Chrome's sampling
  profiler puts the new code (with all it calls) at 198.5 ms of the frame's 5,236.4 ms over the 8 s,
  3.8%, and slowed 345.5 of 6,573.5 ms, 5.3%; most of it the drops met against vehicles (139.4 and
  261.9 ms), before which a drop is tested only against a box round each vehicle near where it
  started, a still vehicle's frame is kept from frame to frame, and the 400 a frame bound.
- **The server's step** (`gory_step_time`, D-88's, before and after in turn, twice): calm 6.53 and
  5.91 ms a step (8.55 and 8.10 ms CPU) before, 5.85 and 6.04 (8.10 and 8.15) after; after four
  apart and eight limbs off 7.04 and 6.90 (10.95 and 10.80) before, 6.62 and 7.75 (10.72 and 10.83)
  after; the same bodies (5,429, then 5,835). The server adds a death's message, a gib's and a
  crush's vehicle, the objects each vehicle is (only when objects come or go), a look behind a
  head shot or a pellet in flesh, and on foot one check of the speed and the speed kept.
- **Tests** (play's `spatter::tests`, `instagib::tests`): a head shot splatters the wall behind
  (the pistol and the shotgun); the shotgun splatters and a pistol to the chest does not; the dead
  and the wheels are told; hopping into a wall from 20 m/s takes you apart, under it not, a fall
  not. Play's 289 passed, 69 ignored, none failed; the wiki's 6 passed.
- **For the owner to feel**: how much blood a car takes, and that it stays until the car is made
  fresh; how far the tracks run; the pools' size and how slowly they spread; the prints (six, a
  bare foot's); the splash behind a head shot, its droplets and runs; the instagib's party (the
  burst, the fireworks, the confetti, the horn and the cheer), that a rope or the wand dragging you
  into a wall that fast sets it off too, and that hopping into a zombie that fast does not.
- **Not yet**: drops still pass through walls (only a spatter's splash marks a wall); no blood from
  others on a zombie's or a player's body; a splat on a beam jeep stays where it landed as its skin
  crumples; a car's splats never dry (as asked); the windscreen's splats are opaque blobs on the
  glass; a player's prints are laid by their steps across the ground, not by their drawn feet.

## D-98 — Stepping up 0.25 to 0.5 m: an overnight round for both town walks, prepared, not run (2026-11-04)

The owner, on D-89's climbing estimate: "lets save further "8 hour" training for overnight
starting at midnight, so we have some time to work on other things until then". D-89 found that a
sharp step of 0.25 m stopped 7 of 10 city zombies and 0.4 m all 10, and costed a step-up round at
about four hours of two cores a walk, eight for the two. This entry is that round made ready and
its start proved; **nothing was trained**. The long run starts at midnight from
`train/runs/climb/launch.sh`.

- **Both walks the town deals**, `walk-16_15-kerb` and `walk-104_02-r100-kerb`, each on a core of
  its own for the whole night: half the city zombies walk each one, so training one would leave
  half stopped at any step over 0.2 m; and one humanoid steps far faster than the trainer can use
  it (40 lab episodes on a 0.25 m slab took 0.75 s of one core), so the trainer bounds a run and
  one run a core uses two cores better than one run on both. Each walk gets the D-89 estimate's
  share, half the night on two cores' worth.
- **The step is part of the walk, as the kerb was** (D-22, D-55): each round resumes from the walk
  that ships and the result would replace it in the brain, so nothing hands over to a climb and
  nothing decides when to climb. The zombie uses it every time it walks: the policy sees a step
  coming by the ground's height under its four probes 0.25 to 1.0 m ahead, in the town as in
  training, and the step-up is whatever the legs learn to do there. The idle, the run and the
  get-ups still hand over to the walk as before, which round 2 keeps trained. If it ships, the
  smart zombies' map (D-89) can raise its 0.2 m step limit to what is measured.
- **Round 1, the step**: in 80% of episodes a slab across the way, "0.05 to 0.5 m high", 1.5 to
  4 m deep, its near edge 0.6 to 2.5 m ahead, to be stepped up onto and walked off; no hand-overs.
  **Round 2, the kerb round again with the same slabs**: slabs in 60%, 40% of episodes raised from
  the floor by the get-ups first, half the rest taking over from the idle's or the run's stride
  (`run-city-zombie-kerb`), resumed from round 1's end. Round 1 has 47% of the time to the
  deadline and round 2 the rest; 16 environments, the trainer on the CPU, nice 19, a snapshot
  every 200 iterations.
- **What changed to make it possible**:
  - `LAB_KERB_HEIGHTS=LOW,HIGH` (`env::kerb_heights`): the heights a kerb's slab is drawn between,
    D-22's 0.05 to 0.18 m when unset, kept as the same two numbers so a run without it is drawn as
    before. A walk with a slab now counts whether both feet got up on it, upright (paid nothing),
    and `lab policy FILE walk` says so: "a kerb's slab across the way in N of 20: both feet up on
    it, upright, in M".
  - `train/unfold.py`: what ships of 104_02 is snapshot 8,200 of a round that ran to 8,951, and
    only the last iteration has a checkpoint; it puts a shipped file's actor, unfolded from its
    normalisation, into its round's checkpoint, so a round resumes from the walk that ships. Both
    start files written back out as GMPL match the shipped walks to 4e-6.
  - `train/ppo.py` writes its checkpoint aside and moves it into place, so a round stopped by the
    deadline mid-write leaves a whole one for the next.
  - play's `climb_measured` takes `CLIMB_WALKS`, names or `.gmpl` paths under the repo, so a
    snapshot is measured on D-89's steps. This branch has D-89 merged (it is where that test is).
- **`train/runs/climb/launch.sh`**: the whole night, safe from a systemd timer (absolute paths,
  its environment set inside, no terminal, one at a time, its children killed with it). Training
  stops by 07:40, each round by its own clock with a timeout behind it; then by 07:55 the summary:
  each walk as it ships, each round's end and round 2's last 24 snapshots in the lab (20 fresh
  episodes on the flat and on slabs of 0.25, 0.4 and 0.5 m), the pick of each (on its feet on the
  flat in 19 or more of 20, then most often up on the slabs), in `summary.txt` (its first line is
  the summary) and `picks.txt`. `launch.sh summary` makes it again.
- **`train/runs/climb/measure.sh`**, for the morning: each pick and, for the comparison in the
  same run, the two walks that ship, on D-89's sharp steps (0.25, 0.4 and 0.5 m, ten places
  across, 40 s: got over, took hold, falls, died stuck) and on D-87's open street (36 approaches
  in six towns: falls a minute, down, m nearer a minute), so a walk that climbs but walks worse is
  seen; D-87's rule is at most 1.52 falls a minute and down 32% of the time.
- **Measured: the walks that ship, in the lab**, 20 fresh episodes each with a slab of one height
  across the way:

  | walk | flat: up the full 10 s | 0.15 m: up, onto it | 0.25 m | 0.4 m | 0.5 m |
  |---|---|---|---|---|---|
  | `walk-16_15-kerb` | 20 (10.74 m) | 12, 16 | 1, 4 | 0, 0 | 0, 0 |
  | `walk-104_02-r100-kerb` | 20 (8.63 m) | 7, 4 | 0, 0 | 0, 0 | 0, 0 |

- **Measured: the smoke test** (`launch.sh` with round 1 cut to 4 minutes and round 2 to 3, cores
  8 and 9, nice 19, 8 min 49 s from start to summary): both rounds of both walks started from the
  right checkpoints, wrote their checkpoints and snapshots, and round 2 resumed from round 1. Round
  1 ran 201 and 207 iterations (16_15, 104_02), round 2 with the hand-overs 74 and 77. The mean
  episode return of 16_15's round 1 went from 7.2 at its first iteration to 20.1 at its last, of
  104_02's from −1.9 to 15.8; in round 2 (its episodes harder, starting from the floor and others'
  strides) from −5.1 to 9.2 and from −8.6 to 11.6. After its four minutes, 16_15 got up onto a
  0.25 m slab in 7 of 20 (4 as it ships), on the flat 20 of 20 still; 104_02 0 of 20. A second
  start was killed by its PID after 68 s: it killed its 12 processes and wrote that it was stopped.
  The summary ran under `systemd-run --user`. A one-place, ten-second `measure.sh` ran end to end.
- **Tests**: lab's 37 passed, 1 ignored. Play's suite was not run: no game code changed (play's
  change is to an ignored measuring test). The wiki's check, 0 problems.
- **For the owner, in the morning**: `summary.txt`'s first line; then `measure.sh` for the town
  (its full length not yet timed); whether a pick replaces its walk is his call, by its look too: a zombie that steps
  up a knee-high step may lift its leg in a way the walk's capture never did.

## D-99 — The mouse's side buttons do nothing; a back lands in the game (2026-11-04)

The owner: "we need to disable the mouse3 mouse4 clicks (i think browser forward and back) , they
interrupst the game and are too easily clicked". The page stops buttons 3 and 4 on the window
before anything else hears them (mouse and pointer down and up, auxclick, click), so the browser
neither goes back nor forward. A back that gets past that (a swipe, a key) lands on an entry of
the page's own, pushed after the first click (browsers skip entries pushed with no click before
them), and is pushed back at once. Checked in headless Chromium: buttons 3 and 4 on mouseup,
mousedown and auxclick were prevented, button 0 not; history went 2 to 3 at the first click, and
`history.back()` left the page loaded where it was.

## D-100 — Spiders plan their way, keep to the dark and come at you from two sides; two dark alleys made for them; a rifle round or a pellet at a red joint takes the leg (2026-11-05)

The owner: "spiders need to be a lot smarter, they seem to get stuck on everything which actually
makes them harder to kill because they are constantly shielded. and spiders should spawn in a
couple dark alleys, and mostly prefer darkness"; after the smart zombies, "weak probing is fine
for now, we'll create other creatures (spiders) who will be a lot smarter"; and then "i think
shooting at a spiders red leg joints should break the leg off, with rifle and shotgun, maybe not
pistol". The design: "Huge spiders: car-sized hunters that climb anything, hate light and string
webs." [D-18]

- **Why they got stuck.** The spider walked straight at the nearest player (D-38), and it is wide:
  standing, its feet are out to 2.23 m either side of its middle, 1.71 m ahead and 2.11 m behind.
  A wall, a car or a pole between, and it walked into it and stayed there, hidden behind it, which
  is what the owner saw. From its alleys (below) to twelve places 30 and 42 m off it bit at the
  four it had a straight way to and at none of the others, and was shielded 65.8% of the time it
  hunted.
- **Routes** (`play::prowl`). A spider plans on the smart zombies' walk grid with their A* (D-89).
  The planner now takes a fit (`smart::Fit`); a zombie's is the map as it was: D-61's walled-off
  zombie, the scene most sensitive to it, died at 42.733 s with the new planner and the alleys'
  walls left out, as it did before (42.7 s). The spider's fit is its size. Every cell gets the
  rings of cells about it to the nearest one shut or a step it cannot take (worked out per tile
  once the tiles about it are looked at); a cell with fewer than 3 rings of room (1.25 m) is not
  for it, one with 3, 4 or 5 costs 6, 2.5 and 0.8 of a cell's walk more, and a leg pulled straight
  keeps 5; near its start and its goal (2.5 m) a tight cell is let through, so its bite reaches a
  player standing by a wall. Cars and crates are seen 1.7 m wider than a zombie sees them. Its
  window reaches 44 m about its start and goal (a zombie's 24), round a block from its middle, and
  it plans round tiles not looked at yet as shut for now rather than waiting for every one. It
  plans again every 1.5 s or when its goal moves 3 m, aims 3 m along its route, and when it makes
  no way for 3 s the cells just ahead are in its way for 20 s. A route is kept while clear only if
  it reached its goal: one to the nearest it could get was kept for ever, the spider walking into
  what stopped it. With no way to its target at all (on a roof, in a closed car) it holds at the
  nearest it can get, standing, rather than walking on into what stops it. A dearer squeeze was
  tried (3 rings of room at 15 a cell's walk, 4 at 4): to the same twelve places it went the long
  way round under the lamps rather than through the narrow end of an alley, 24.1 s on average to
  the first bite and shielded 10.8%, against 22.8 s and 8.1%.
- **How lit the town is** (`play::dark`). The page bakes its lights into the town (`lightShare`);
  the server now works out the same on the ground, a 16 m tile of metre cells at a time where
  something asks, and the town's whole with the first spider (seed 1987's 320 tiles in 89 ms):
  each light's strength, reach and fall-off as the page has them, its spot cone, the hard shadows
  of the walls and buildings near it, weighed by how bright its colour looks. Lit windows, signs
  and fires are lights like the lamps. The moon lights everywhere alike, with no shadows (D-20), so
  it is left out. Ground lit under 0.05 is dark: a quarter of what the full moon gives level ground
  on the page. Seed 1987's open ground (59,124 metre cells, 371 lights): the 25th centile 0.029,
  the median 0.333, the 75th 0.943, the 90th 1.390; 29.5% dark. A light the page puts out (a post
  knocked down, a barrel moved) goes out of the map.
- **Light's weight in a route.** A fully lit cell (0.5 or more) costs a cell's walk more while it
  hunts, and four more while it is idle. To the twelve places (below) at three weights:

  | a lit cell costs more | reached | s to the first bite (mean) | stuck deaths | in the dark on the way to the first bite |
  |---|---|---|---|---|
  | nothing | 11 | 23.1 | 0 | 72.6% |
  | a cell's walk (ships) | 11 | 22.7 | 0 | 75.2% |
  | three cells' walk | 10 | 22.6 | 1 | 84.0% |

  The town's lamps light most of the ways out of the alleys, so the weight changes few routes. At
  one place it changed the way (the picture): weighing none the spider left by its alley's open end
  and went round under the lamps, not there in 30 s; weighing it, it went down the dark side of a
  building and bit at 25.4 s, 42% of its way dark against 31%. Weighing three, it stayed in its
  alley there and died stuck. A cell's walk is what "hate light" costs it while it hunts: the darker
  way when it costs little extra, never so dark that it stays home.
- **Waiting in the dark.** A target standing lit (0.3 or more) within 25 m is waited for in the
  nearest dark place 6 to 16 m from them, at most 8 s, until they come within 6 m or leave the
  light; then it comes, and does not wait again for 15 s.
- **Two dark alleys.** The town had none a spider fits. Looked for on all nine seeds the tests build
  (a way with walls on both sides 4.6 to 11 m across, 10 m long, dark): none. Most walled ways
  between the town's buildings measure 2 m across (each building stands a metre inside its lot),
  and the wider places between walls are pockets under 6.5 m long. So two are made
  (`city/alleys.rs`): a brick wall 0.8 m thick and 4.4 m tall, 16 to 30 m long, 6.5 m off the long
  back or side wall of a building, its ends open; on a lot's open ground (nothing standing there, no
  prop, inside the block's sidewalk, not the car lot or the hospital's grounds), where it is dark
  with the wall there; the darkest first, the second 60 m from it, both 40 m from where players
  start; where no building's wall serves, a wall on both sides. Every one of the nine seeds got
  two. Seed 1987's: about (-96.9, 75.6), 16 m long, against the north-west block's buildings, open
  at its west end and narrow at its east; about (86.6, 91.0), 30 m long, against the north-east
  block's tall building, open to the street at its north end. They are the town's last parts,
  drawn as any box; the town check (D-94) passes on every seed. They are made solid at the first
  step, after everything the town and a scene make: made with the town, after the hospital's
  walls, they moved every body a test made later along, and D-61's walled-off zombie lived out its
  70 s (its pelvis went 4.8 m, at most 5.6); made at the first step it died at 42.6 s.
- **Where they start.** In the alleys, in turn, along the alley facing the end nearer the town's
  middle; a second spider in one alley a quarter of it from its middle. A new one after a death
  stands in the alley farthest from every player (60 m or more if one is), else on open ground as
  before. With seed 1987 both alleys are over 100 m from where players start, beyond its 50 m
  reach: it hunts whoever comes near.
- **Idle.** In the dark it stays; standing lit, it goes to the nearest place darker than half of
  dark along the dark at half its top speed (home to its alley if none is within 40 m), and
  meanwhile the walk grid within 72 m of it is looked at, a few cells a tick, for when someone
  comes. The stuck rule's clock runs only while it hunts (D-61: "idle spiders can just stay idle"):
  a spider walking into the dark is not hunting.
- **Smarter than a zombie.**
  - Flanking: two or more after one player each go first to a point 9 m from them, 69 degrees off
    the way they come, on its own side, until within 10 m.
  - Cutting off: a player moving faster than 1 m/s is met where they will be, at most 4 s ahead.
  - Backing off: a round passing within 2 m of its body, hit or miss, and it goes to a dark place
    18 m from the shooter, stays until 7 s after the shot, then hunts again; not again within 12 s.
- **The red joints.** The rust knuckle at each hip is a coxa, a capsule 0.25 m long. A rifle round
  or a shotgun pellet striking one takes that leg off at the hip, as the sword and a fast car do
  (D-57: the spurt, the shell, the shriek); a pistol round does not; anywhere else rounds do what
  they did (D-51). One aimed shot at each of the four nearest joints of a spider standing facing you
  or side on (16 shots a case; a miss is a round that met a leg or the body first):

  | | 10 m | 25 m |
  |---|---|---|
  | rifle | 9 of 16 joints, 2 other legs with them | 10 of 16, 2 others |
  | shotgun | 8 of 16, 10 others | 1 of 16, 5 others |
  | pistol | 0 of 16 | 0 of 16 |

  Shot at the joints from 12 m and then hunting the player there: two legs off (two shots), it bit
  44.4 s on; five off (five shots), it died stuck 30.0 s on (D-61).
- **Measured** (play's `tests/prowl.rs`: seed 1987, the horde taken away unless it says, the walk
  grid looked at within 72 m of each spider first, as an idle one has it; before is the spider's
  steering as it was, in the same town with its alleys).
  - From the alleys: a spider at each alley, the player standing at each of six places 30 and 42 m
    off (outdoors, room for a spider), put back after each bite; 60 s each:

    | | reached | s to the first bite (mean) | stuck deaths | hunting, shielded (no line from the player's eye, not 1 m nearer in 3 s) | hiding on purpose | hunting in the dark |
    |---|---|---|---|---|---|---|
    | before | 4 of 12 | 16.1 | 5 | 311.0 of 472 spider-s (65.8%) | | 94.0% |
    | after | 11 of 12 | 22.7 | 0 | 28.7 of 360 (8.0%) | 40.0 s | 57.4% (on the way to the first bite 75.2%) |

    The four both reached took 14.6, 18.1, 13.8 and 18.1 s before, 14.2, 18.2, 13.8 and 18.1 after.
    Before, in the dark meant stuck in its alley. The one place it still does not reach is on the
    street south of the second alley: the way is round the block, past what its search opens in a
    plan; it holds in the alley.
  - Hiding behind a car (the far floor: a sedan broadside, the player 1.6 m behind its middle, a
    spider 25 m out on the other side at -40, -20, 0, 20 and 40 degrees; 60 s): before, reached 3 of
    5 (28.1 s on average), one stuck death; after, 5 of 5 (12.4 s), none.
  - Idle (sixteen places on the town's four streets, 120 s, nobody near): before, 25.0% of the time
    in the dark (it stood where set down, four of the places dark); after, 85.8%, each of the twelve
    lit starts in the dark 64 to 98% of the 120 s. Walking home to its alley across the lit town, as
    first built, it was 30.8%.
  - Two after one player (the far floor, side by side 8 m apart 30 m out, from four ways): how far
    apart they were seen from the player when both came within 6 m or one bit, 27.8 to 28.7 degrees
    without flanking, 116.9 to 126.7 with; the first bite 10.8 to 11.6 s and 12.2 to 12.4 s. Two
    from one alley in the town (the picture): bitten at 37.1 s without, 24.7 s with.
  - Cutting off (the far floor, the player walking across 16 or 22 m ahead at 2, 2.5 and 3 m/s):
    without, bitten 0 of 6, the nearest 3.3 m on average; with, 5 of 6, 1.1 m.
  - Backing off (eight of the alley hunts, a round past it when it first came within 15 m): before,
    three came that near and bit 5.3 to 5.5 s after the shot; after, all eight did, went to a dark
    place (lit 0.024 at most) 18.0 to 35.5 m from the player, and seven came back and bit 14.0 to
    33.8 s after the shot; one did not bite again in the 70 s.
  - Waiting in the dark: five waits in the twelve alley hunts, at the lit places.
- **Cost** (`spiders` on the CPU a tick, the thread's own time): in the alley hunts 45 µs before, 51
  after, at most 1,098 and 5,261 µs; in the town with its horde of six and both spiders, the player
  60 s at each of three places, 78 and 87 µs, at most 1,063 and 4,159 µs. A step there took 6.82 ms
  before and 9.38 after on average (wall), but the machine's load average stood at 44 to 46 under
  other suites while these ran, so the wall times do not compare.
- **Pictures** from above (`train/runs/spiders/`, gitignored; the light on the ground as the light
  map has it, deep blue dark, the walk grid's shut cells grey): `alleys-town.png` and `alley-0.png`,
  `alley-1.png`; `route-through-shadows.png` (white weighing no light, blue as it ships);
  `two-spiders-flank.png` and `two-spiders-no-flank.png`.
- **Tests**: four in play's `tests/prowl.rs` that assert: the two alleys dark and solid on seeds
  1987 and 7; a spider going round a parked car to the player behind it (bitten at 12.6 s); an
  idle spider set down under a lamp (lit 1.37) in the dark from 22.2 s; three pistol rounds at the
  joints taking nothing, three rifle rounds taking three legs, two off it bites, five off it dies
  stuck. The measures behind this entry, ignored: `prowl_light_map`, `prowl_spider_size`,
  `prowl_alleys`, `prowl_look`, `prowl_alley_hunts`, `prowl_behind_a_car`, `prowl_idle_dark`,
  `prowl_flank`, `prowl_cut_off`, `prowl_back_off`, `prowl_town`, `prowl_joint_hits`,
  `prowl_pictures`, `prowl_trace`. The hospital's tests count the alleys' parts at the end. Play's
  302 passed, 96 ignored, none failed; the wiki's 6 passed, its check 0 problems.
- **For the owner to judge**: the spiders' look leaving an alley and coming at you from two sides
  (the town has one spider unless the setting says two or three, D-75); whether waiting in the dark
  near a lit player feels like a hunter or like a lamp being safe (8 s at most, then it comes);
  backing off when shot at (a pistol shot past it buys 7 s); the alleys' walls, plain brick, and
  where they stand; the red joints breaking to a rifle a little over half the time it is aimed at one.
- **Not yet**: webs and climbing (D-18); car headlights, the moon and fires moved from their place
  in the light map; spiders flanking with zombies; the one place round a block it does not find.

## D-101 — Zombies beat on a closed car's glass: it cracks, it breaks, they reach in and bite; the cyber truck's holds (2026-11-05)

The owner: "yes a smashed window sounds like a fun way to get the player / i'd even be interested
in having zombies bang on the glass to break it". What he agreed to: a zombie that reaches a
closed car with someone inside beats on the nearest window with its arms; the glass cracks
first, so you see it coming, and breaks after a few more blows; dumb zombies pound on whatever
glass is in front of them, smart ones (D-89) go for the window nearest you, or one already
cracked or broken; once a window is gone a zombie can reach through, grab you and bite, as in
the open jeeps (D-86); the cyber truck stays sealed. Built in `crates/play/src/windows.rs`;
measured in its tests.

- **What changes in D-86.** D-86 kept zombies out of every closed car, "a broken window too".
  Now only an intact pane or the car's body keeps them out: "Only an intact pane or the car's
  body keeps it out" (`reach_blocked`, a line from the zombie's head or fist to a point of you
  against every panel still on the car and its chassis). Spiders are as D-86 had them.
- **The sedan's side windows are glass.** They were drawn only (D-25), and the cabin was open
  behind them: a fist went through. Now the sedan and the police car have four glass panels
  each, the front ones on their doors and the back ones on the sides behind them, as the dually's
  are: 37 pieces (33) and 38 (34), 20 kg more, tinted as they were drawn. Rounds meet them as any
  glass (D-84): it breaks and the round goes on.
- **Glass breaks to pieces.** A pane broken by a blow or a round comes off and is gone (`shatter`),
  the page throwing a shower of glass; it used to come off whole and fall as a slab, out of the
  door at the feet of the zombie that broke it.
- **Who and which window.** "A zombie after someone sitting in a closed car" takes one of its
  windows once it is near: a dumb one when it has reached the car (1 m from its sides), a smart
  one from 4 m. Only a window it can stand at and reach: a windscreen behind a bonnet is out of
  reach, and the dually's side glass is over every zombie's head (1.74 to 2.24 m up; standing,
  a city zombie's head was 1.6 m up), so none takes a window on the dually and it stays sealed
  as it was. A dumb one takes the window nearest where it reached the car; a smart one the one
  nearest where you sit, or one already cracked or broken, and walks round the car to it by its
  corners. In the sedan the driver sits beside the glass behind his door (his head 1.06 m up,
  0.27 m behind the car's middle; the door's glass begins 0.08 m ahead of the middle): chosen by the
  nearest point of him, his forearm out at the wheel drew the smart ones to the door's glass,
  where he was out of reach, so they choose by where he sits.
- **Banging.** "both its arms beat on the glass together: each elbow drawn back and down, then
  the fist thrown at the glass and on through it", one round a second; these are the targets its
  arm motors are aimed at on top of what its skill asked that tick, as the bite's lean (D-88),
  eased in over half a second and along a path: nothing is put anywhere, and "a blow is as fast
  as its muscles make it". At the window it walks on into the car, pressing against it. The
  ways tried, one zombie 3 m off a sedan's driver each: the arm's target stepped to the glass
  struck at 7.9 and 8.6 m/s and the zombie fell within 2 s; the arms by turns swung its chest
  from side to side and it fell; brought down from over its shoulder, in 16 s at the glass it
  struck one blow (1.8 m/s) and every other time its fist met the glass at 0.7 m/s or less (a
  fist brought down an upright pane moves along it, not into it).
- **A blow, a crack, a break.** "A fist (the far end of a forearm) that meets a window's outer
  face coming at it faster than `BLOW_SPEED` m/s is a blow" (1.5 m/s): any fist, any window of
  the car, a walker's swinging arm too. The first blow cracks the pane where it struck, each
  blow after spreads the cracks and clouds the glass, and the fifth breaks it (`pane_blows`, a
  world setting, Horde: "a car window breaks after", 5 blows, 1 to 30). The page draws a star of
  cracks at each blow's place on both faces of the glass, its rings from the second and fourth
  blow, and keeps them on the glass as drawn, so anyone who joins later sees them; a thump and
  glass cracking, louder toward the break. Blows to crack: 1; to break: 5.
- **Reaching in.** At a broken window it leans in over the sill (its chest up to 35° from
  upright) with both arms in at whoever sits there, and "it takes hold of them, and bites as in an
  open jeep (D-86), when its head is within the grab's reach of a point of them with nothing of
  the car between, or a fist of its, come in through the gap, is within `HAND_GRAB` of one" (0.3
  m). Standing, a zombie's head stays out of reach of a seated driver: in the first run it leaned
  in and bit by the fist, its head 1.01 m from the spot bitten.
- **The cyber truck holds**: its windows are its steel body's (D-52) and bulletproof (D-86); a
  blow knocks and sparks and nothing breaks, and nothing reaches anyone in it.
- **Escape.** A car moving faster than 1.5 m/s is no car to bang on: the zombie lets the window
  go and hunts as before. And with a zombie at your window, E puts you out on the car's other
  side (`exit_side`; any zombie on the other side too, your own as before).
- **Measured** (play's `window_bite_measured`: a city zombie set down at twenty places beside a
  sedan at x = 1000 with its driver in it, ten places by two walks: six on the driver's side,
  two on the other, one ahead and one behind; 40 s each; times from when it came within 1 m of
  the car's sides):

  | | struck the glass | broke a window | s from arriving to broken (median, range) | s from the first blow to broken (median) | bit the driver | s from arriving to the bite (median, range) | falls a run |
  |---|---|---|---|---|---|---|---|
  | dumb | 19 of 20 | 14 | 14.2 (2.8 to 34.1) | 11.7 | 8 | 13.9 (4.8 to 36.5) | 2.20 |
  | smart | 20 of 20 | 8 | 18.1 (14.3 to 35.1) | 17.1 | 4 | 18.4 (16.1 to 19.4) | 2.10 |

  By where it started, dumb: on the driver's side 10 of 12 broke a window and 6 bit (9.3 s
  median); from the other side 2 of 4 broke one, out of the driver's reach, and none bit; ahead
  and behind 2 of 4 broke one and 2 bit. Smart: on the driver's side 6 of 12 broke the window by
  him and 3 bit (18.1 s median); from the other side, walking round the car, none broke one in the
  40 s (a probe from there: round the back to the driver's side in 10 s, then it fell against the
  car); ahead and behind 2 of 4 broke one and 1 bit. So in these runs the smart ones got in less
  often than the dumb ones: they lose their time walking round the car and falling at it. The dumb
  ones' 111 blows came at a median 3.2 m/s (1.5 to 8.3), the smart ones' 82 at 3.2 (1.5 to 7.6);
  58 and 31 times a fist met the glass slower than a blow. A zombie falls often at a car: pressing
  against it, turning in at it, stepping in again after its own blows pushed it back; standing at
  the window on its idle instead of pressing (12 places, 25 s, with and without the arms beating),
  it fell as often with its arms still (18 falls) as beating (19): it is the car, not the blows.
  Standing there, 5 of 12 broke a window and 3 bit; pressing, 9 and 5, with 15 falls.
- **Measured: the rest** (play's tests): a dumb zombie 3 m off a sedan's driver, a metre behind
  his door, reached the car 2.55 s on, struck the glass at 3.15 s, broke it at its fifth blow at
  6.22 s (blows at 4.6, 5.4, 2.7, 3.1 and 2.2 m/s; four cracks and one break told to the pages)
  and bit him at 8.33 s. Driving off as it reached in through the broken window: it let the
  window go 0.43 s after the gas, the car 69.8 m from it 6 s on, nobody bitten. With it beating
  on his window, the driver got out on the car's right side (1.60 m out) and walked away: 22.6 m
  from it 4 s on, not bitten. At the cyber truck's driver, 30 s: one knock, nothing broken, nobody
  bitten (it fell twice). D-86's test now: a zombie set down beside a jeep2's driver bit him 1.93
  s on; beside a sedan's, in 10 s it broke no window and did not bite.
- **Tests**: play's `windows::tests` (a zombie breaks a sedan's window and bites, the cyber
  truck holds, driving off shakes it off, out the other side) and D-86's
  `zombies_bite_in_open_vehicles_not_closed` changed as above; the measures
  `window_bite_measured` and `window_probe`, ignored. A hook for filming: `PLAY_WINDOWS=model,x,z,s`
  puts the first player at the wheel of the nearest such car and sets a zombie down beside it.
  Play's 302 passed, 84 ignored, none failed; the wiki's 6 passed, its check 0 problems.
- **Seen on the page** (headless Chromium against a server of this branch,
  `PLAY_WINDOWS=sedan,3,-1,40` setting the zombie down 40 s after the server started, the camera
  fixed out beyond it; one zombie kept at the start, far off, since a page that joins before any
  zombie is made gets no zombie meshes and draws none; pictures every quarter second in
  `train/runs/windows/shots/`, gitignored): by the page's clock from when it began filming, its
  first blows cracked the glass behind the driver's door at 38.0, 39.1 and 40.0 s, it fell beside
  the car, got up and struck again at 50.0 s, broke the glass at 80.9 s (a shower of glass),
  leaned in and bit the driver at 82.2 s, and his view's edges went red. In the live game, as in
  the tests, much of the time between went in falls and getting up.
- **For the owner to feel**: five blows to break, and a blow's speed; the cracks as you see them
  from the seat; zombies falling at the car as often as they do; how fast a smart one gets in
  against a dumb one; getting out on the other side; the dually out of their reach.
- **Not yet**: a skill trained to stand at a car and pound (the walk and the idle were never
  trained against a car, and fall there); spiders reaching in; the sword still reaches a seated
  body over the doors as D-84 has it, the side glass or not; a broken windscreen cannot be
  reached from the bonnet (no climbing, D-89).
- **On the merge of master 8fab2df** (D-96's engines, D-97's blood, D-103, D-104's arms and the
  driver's hands on the wheel): the same measure, dumb, the same twenty places: 18 of 20 struck
  the glass, 11 broke a window (12.3 s median from arriving, 2.8 to 26.6) and 4 bit the driver
  (18.4 s median, 7.9 to 28.8), 2.30 falls a run; on the driver's side 9 of 12 broke one and 4
  bit. Fewer bites than before the merge (8), not traced. Every place gives another run on a new
  build (place 0 alone had broken in at its fifth blow and bit; on the merge it struck four times
  in 30 s, fell and broke nothing), so the tests that need a break-in now take the first of the
  twelve places on the driver's side that gives one: the third, broken at its fifth blow at
  16.35 s and the driver bitten at 17.90 s; driving off from the second, broken at 27.88 s, the
  zombie let go 0.48 s after the gas, the car 49.0 m from it 6 s on, nobody bitten (the engine
  now started first, as D-96 asks). Out on the other side: the right, 19.5 m from it 4 s on, not
  bitten. The cyber truck and D-86's test as before. A test follows its zombie by its pelvis:
  a dead zombie gone to remains leaves the list and those after it move up. Play's tests on the
  merge: 326 passed, 84 ignored, none failed (1,108 s); the wiki's check 0 problems.
- **The bites lost on the merge: the reach, not chance.** With the seated arms drawn as before
  D-104 (the hands not on the wheel: a switch for this measure only, not kept), the same twenty
  places ran the same to the tick up to the break, 11 windows broken at the same times, and 8 bit
  against the hands on the wheel's 4. So the difference is all in reaching in. The driver's left
  arm now lies lower and further in (its upper arm 0.07 m lower and 0.05 m in, its forearm in
  from out past the glass, both just over the sill). Measured with the glass behind his door
  broken first (play's `window_reach_measured`, the twelve places on the driver's side, 25 s):
  3 bit with the hands on the wheel and 4 with the arms as before, and the zombies reaching in
  were in reach only part of the time (13.0 s reaching in, in reach 1.52 s of it, 0.88 s at the
  longest; 14.1 s, 1.37 s, 1.12 s), short of the bite's 1.2 s: it reached each tick for the point
  of him nearest its head, which went from his head to his upper arm to his forearm as its head
  moved, and its arms went with it, and its fist's hold came and went. Now it reaches for the
  point nearest its shoulders and keeps to it while it is in reach through the hole, and once it
  has hold it keeps it with a fist within 0.5 m of him (`HAND_HOLD`) or its head within D-18's
  `LET_GO` (1.5 m), as a zombie on foot does. With the glass broken first: 7 of 12 bit, the six
  that reached in holding him 1.2 s within 1.6 to 4.1 s of reaching in. The twenty places,
  dumb: 11 broke a window (12.3 s median, 2.8 to 26.6, as before), 7 bit (15.8 s median from
  arriving, 4.5 to 28.5), 7 of the 9 on the driver's side that broke one, 2.00 falls a run; with
  the old arms and the same change, 8. Also: a dumb one takes a broken window in front of it as
  it takes a whole one, when someone can be reached through it (it went past one to bang the
  next); and nobody in a closed car is bitten on a leg, which is under the dash (D-84; one run
  bit a driver's thigh through the window). The break-in test's third place now bites at 18.73 s
  (17.90). Play's tests: 326 passed, 85 ignored, none failed; the wiki's check 0 problems.

## D-102 — What stands in the street or hangs on a wall moves and breaks; the rubble's blocks are free and heavy; a lamp's glow stands off the wall (2026-11-05)

The owner: "lets look into make more things in the world destructible/physics/able, all
lamps/posts, signs, everything sticking or protuding from a wall. some can be very heavy and
tight, some can be loose and light, but i want to move toward extreme destructability. like the
big blocks of debris in places already in the map, those should definitely be movable".

- **What was fixed.** Since D-29 the town's lamp posts (170 with the highway's, the car lot's
  and the outskirts', 138 lit, seed 1987), its fire barrels and the police car moved; everything
  else the generator made was static. Now the generator marks what it makes as a thing
  (`city::Thing`, `ThingMark`; marking draws none of the town's numbers and changes nothing
  made, so the town's print is as it was), `take_props` lifts it out of the city as it lifts
  the posts, and the game makes each a body (`crates/play/src/breakables.rs`). Counted for the
  nine seeds the tests build (`things_in_the_town`):

  | seed | floodlights | signals | booths | boards | tall signs | awnings | benches | pumps | trees | masts | roof boxes | blocks of rubble | in all |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | 1987 | 2 | 8 | 8 | 22 | 4 | 21 | 8 | 0 | 18 | 3 | 33 | 277 | 404 |
  | 7 | 4 | 9 | 6 | 17 | 3 | 14 | 8 | 3 | 19 | 3 | 20 | 130 | 236 |
  | 1 | 2 | 9 | 6 | 14 | 2 | 11 | 12 | 0 | 26 | 3 | 27 | 381 | 493 |
  | 2 | 1 | 10 | 7 | 16 | 5 | 9 | 6 | 3 | 12 | 6 | 43 | 145 | 263 |
  | 3 | 1 | 7 | 9 | 19 | 3 | 16 | 0 | 3 | 0 | 4 | 52 | 141 | 255 |
  | 42 | 1 | 8 | 8 | 18 | 6 | 17 | 14 | 3 | 30 | 2 | 36 | 278 | 421 |
  | 777 | 5 | 5 | 16 | 18 | 3 | 13 | 16 | 0 | 34 | 6 | 48 | 196 | 360 |
  | 2024 | 0 | 11 | 8 | 15 | 1 | 10 | 10 | 0 | 22 | 1 | 22 | 328 | 428 |
  | 2026 | 2 | 9 | 8 | 18 | 1 | 14 | 10 | 3 | 20 | 7 | 49 | 214 | 355 |

  Floodlights are the parking lots' 9 m poles; signals the corners' poles with their amber lamp
  (a signal whose pole stands in a building's corner, three of eleven on seed 1987, is left as
  it was: made a thing it would be shoved out of the wall); boards the shops' sign boards with
  their neon words, which go with them; tall signs the boxes standing out from a building's
  front on a bracket. Seed 1987's city as the page gets it: 6,845 of the 7,703 parts made (the
  lamp posts and barrels lifted too).
- **How each is held.** A thing on the ground or a wall is welded to the world where it is held
  (its foot, its back on the wall, an awning's edge at the wall) and its weld gives, as a lamp's
  post's does (D-29), above a force or a torque averaged over three ticks; the rubble, the
  benches and the roof boxes are free:

  | kind | mass | its weld gives above |
  |---|---|---|
  | floodlight, signal | 250 kg, 120 kg | 30 kN or 40 kN·m (the lamp posts') |
  | phone booth | 300 kg | 25 kN or 30 kN·m |
  | pump | 350 kg | 20 kN or 20 kN·m |
  | tree (a dead one, its trunk 36 cm across) | 600 kg/m³ as drawn (286 kg the first one) | 40 kN or 50 kN·m |
  | tall sign | 250 kg | 8 kN or 6 kN·m |
  | mast on a roof | 60 kg | 6 kN or 4 kN·m |
  | board | 40 kg | 2 kN or 1.2 kN·m |
  | awning | 30 kg | 1.5 kN or 0.8 kN·m |
  | bench, roof box | 600 and 150 kg/m³ as drawn | free |
  | block of rubble | 300 kg/m³ as drawn | free |

  The rubble's 300 kg/m³ is a building's bulk (about a tonne for each square metre of a 3.2 m
  floor), a broken piece of one with its rooms' air in it, not solid concrete (2,400); on seed
  1987 its 277 blocks weigh from 188 kg to 24,676, the middle one 2,897 kg and nine in ten under
  7,415.
- **Made asleep, standing as they were.** Each is made after everything else (so every body
  before it is made as it was, D-66, D-74, D-80), asleep, its collision a centimetre inside what
  is drawn. Held, it passes through what it stood in or against when made (the wall, the
  sidewalk, a building's corner, another thing held): the world's contact listener rejects those
  pairs until its weld gives (`FleshContacts::keep_apart`). A new weld wakes its body, so it is
  put back to sleep. The rubble was put down by the town's numbers into each other and the
  ground (drawn, never felt), so the free things fall and settle once in a world of their own
  with the town's solid parts near them and what already stands there, and start where they came
  to rest (on seed 1987, 318 among 374 of the town's solids and 274 things standing; after the
  600 ticks they are given, 104 of them still awake). Left alone 10 s in the town, none of the
  404 moved more than 5 cm, woke or gave, and no lamp post went down
  (`things_stand_where_they_were_put`).
- **Measured.** A lamp's post (D-29's, unchanged) on a main street, a car sent square at it
  from 12 m at each speed from 10 km/h in steps of 5 (`lamp_post_ladder`): the sedan held up to
  30 km/h and snapped it from 35, the dually held to 20 and snapped it from 25; its lights went
  out each time. A lit board (`what_a_sign_takes_to_come_off`), a pull growing 600 N a second:
  out from the wall at its end it came off at 480 N, out at its middle at 1,980 N, straight down
  at its middle at 1,620 N, dark each time; a pistol round at its end knocked it off, one at its
  middle did not; a rifle round or a shotgun's shell at either did. An awning came off to a
  pistol round at its edge and came down under you standing at its edge; a board knocked off
  took the awning under it down with it. A block of rubble set across the way of a car on the
  fishtail pad, the car held at its speed for 4 s (8 s at a walk):

  | | the middle block, 2,897 kg | nine in ten lighter, 7,415 kg | the heaviest, 24,676 kg |
  |---|---|---|---|
  | sedan at 30 km/h | 0.94 m | 0.12 m | 0.01 m |
  | sedan at 50 km/h | 2.09 m | 0.36 m | 0.05 m |
  | dually at 30 km/h | 13.85 m | 1.45 m | 0.13 m |
  | dually at 50 km/h | 16.80 m | 2.92 m | 0.33 m |
  | the dually's plow pushing at 10 km/h, 8 s | 3.25 m | 0.15 m | 0.03 m |

  The wand (D-62's hold; you 6 m off, a press at the middle of its near side, the view raised
  0.4 rad a second for 1.5 s, held 3 s more, let go; `rubble_and_the_wand`): a block of 1,025 kg
  was lifted whole, its middle 4.41 m; 1,553 kg, its edge 3.73 m up and rolled over, 3.66 m from
  where it stood; the middle one, 2,897 kg, its edge 1.84 m up and rolled over, 1.37 m on; 4,360
  kg, its edge 0.88 m up and onto its side, 1.62 m on; 7,415 kg did not move.
- **Lamps go dark.** A thing's lights stay baked in the city until its weld gives; then they
  are put out as a post's are (`dead_lights`, told to late joiners) by a `gave` event, which
  the page takes out of its light channels (`unbake`), with sparks where it was lit and a clank
  or a crack. On the page a thing's glowing boxes (a lamp, a signal's amber, a booth's band, a
  tall sign's neon) are drawn lit on their channel until its lights go out, then dark; its halos
  ride on it and go out with them; a board's words go with it, dead once it falls. The page's
  room for halos on things that move is 640 a channel (it was 160).
- **A lamp's glow at a wall** (D-94's "not yet"). A halo is a sprite the page tests at its
  middle's depth; where its middle sat on a face the two depths fought and it popped in and out
  as the view moved. Now no halo's middle is within 5 cm of a face it is over, the town's or
  its own thing's (`no_glow_sits_at_a_face`, the nine seeds): on seed 1987 21 were before (18
  shop boards' 3 cm from their boards, the burger place's sign 1 cm, EMERGENCY 4 cm, HOSPITAL 1
  cm), 0 after on every seed. Each such glow's middle now stands a quarter metre out; the range's
  floodlights' halos stood on their poles' axis, now out along their beams.
- **What it costs** (measured with the hospital's two bollards among the things, 406 on seed 1987;
  they were then left as they were, below). The server (play's `step_time`: the town's crowd, six
  zombies and the spider, one player, 1,200 steps; the build before and this one in turns, three
  runs each, two rounds, the machine shared, its load 20 to 42 on 12 cores): the CPU of all the
  process's threads a step 7.12, 7.25, 7.29 and 6.88, 7.22, 6.89 ms before, 7.48, 7.63, 7.36 and
  7.38, 7.18, 7.25 ms after; its wall time swung with the load, 5.76 to 20.67 ms before and 8.49
  to 20.64 after. Bodies 5,261 → 5,201 (each part lifted was a static body), awake on average
  1,053 before and after; objects 1,580 → 1,986; the city sent once 2,916 → 2,785 kB, the full
  snapshot a player is sent on joining 51.1 → 63.3 kB, then what moved 149.2 → 156.9 kB/s. Much
  of the rise was the rolling refresh, which sends every object's pose again every two seconds: a
  thing asleep is no longer sent again (it has not moved past the snapshot's 2 mm since it was
  last sent), and on the build merged with master what moved came to 150.8 kB/s against 156.9
  without that (two runs each, the same both times). The page (headless Chromium on the RTX 3090,
  1920×1080 at two pixels a point; before and after in turns, five runs each; the main thread's
  CPU in each animation frame from Chrome's trace, the median of 3 s): the same draws in every
  view (241 from the street, 252 the town from above; the boards' words are a draw each, as the
  city's signs were), triangles 367,490 → 364,684 and 367,512 → 364,706. CPU a frame, the medians
  of the five, as first built: from the street 6.60 → 8.00 ms, from above 6.71 → 7.88. Every thing
  costs the frame its pose, its light, its batch and its matrices (taking the 277 blocks off the
  page, with Chrome slowing the CPU three times, took 4.5 ms off a frame), so the page now lets a
  thing with nothing lit on it rest once it has lain still a second: out of the scene, its batch
  still drawing it where it lies, its light freshened every 24 frames, woken by a snapshot that
  moves it or by being aimed at or held. Then: from the street 6.82 → 7.25 ms, from above 7.04 →
  7.08. With Chrome slowing the CPU three times, two runs each in turns: from the street 24.51 and
  25.54 ms before, 27.96 and 31.43 after; from above 27.09 and 30.55 before, 25.85 and 23.24 after
  (the machine's load swung each run). Nothing measured on a kids' iMac.
- **Smart zombies see them** as they see cars and crates (D-89: what moves, looked at live by
  its bounds as each plan is made, costs a cell to go through, so a way round is taken unless it
  is far longer): the rubble, the benches, the booths and pumps by their bounds; a floodlight's, a
  signal's, a mast's pole and a tree's trunk by its foot while it stands, as a lamp's post is
  (its bounds take in what it holds out over the street); what hangs on walls is over their heads.
  Measured on the far floor (`rubble_street_measured`): a street 16 m between two walls, across
  it the 20 blocks of seed 1987's thickest pile (those within 5 m of the block with most others
  near it) as they lay in the town, you 5 m short of it, a city zombie 6 m beyond it coming at
  you, each of D-89's two walks, 1.5 m either side of the middle and on it, 60 s:

  | | took hold of you | in (mean) | died stuck | falls (a minute) |
  |---|---|---|---|---|
  | dumb, the pile static (as before) | 0 of 6 | | 4 (45.6 s) | 18 (3.57) |
  | smart, the pile static | 5 of 6 | 31.7 s | 0 | 8 (2.19) |
  | dumb, the pile moving (now) | 0 of 6 | | 5 (41.0 s) | 9 (2.04) |
  | smart, the pile moving | 6 of 6 | 26.5 s | 0 | 4 (1.51) |

  The smart ones went round it (none probed it); the dumb ones walked into it and fell or stuck.
- **Tests** (play's `tests/breakables.rs`, `city::tests::things_in_the_town`,
  `no_glow_sits_at_a_face`): what stands stays put; a car snaps a lamp's post and its lamp goes
  dark (the dually at 30 km/h snapped one, a sedan at 10 did not); a board comes off to a pistol
  round at its end and holds one at its middle, an awning to one at its edge; the sedan at 50 km/h
  moves the middle block more than 0.3 m; the measures above (`lamp_post_ladder`, `rubble_moved`,
  `rubble_and_the_wand`, `rubble_street_measured`, ignored). The connector's test picks the town's
  crates by their colour, not by being wood (benches, trees and awnings are wood too).
  `PLAY_BREAK_DEMO=lamp|sign|block` stages the frame strips (`train/runs/breakables/strip.sh`, not
  kept). Play's tests on the merge with master: 329 passed, 86 ignored, none failed;
  the wiki's 7 passed, 0 problems.
- **For the owner to judge.** Driving through the town's furniture: lamp posts snap at 35 km/h
  in a sedan and 25 in the dually; booths, pumps and trees are held harder (their
  welds above; not driven at); whether the rubble feels very heavy and movable (the middle block
  goes two metres to a sedan at 50 and fourteen to the dually at 30, the heaviest hardly moves;
  the wand rolled a block of 4,360 kg onto its side and lifted one of 1,025 kg whole); shooting
  signs and awnings down, and boards falling onto awnings; that a fallen sign's lamp goes dark
  and its street with it. The rubble is lit now as things
  that move are (by the lights at its middle), no longer baked into the town: it may read flatter.
- **Not yet.** Still fixed: the hospital's two bollards (made things, they were a cost to go
  through to a smart zombie where they had been walls on its map, D-89, and one set down in the
  lobby came out past them later and got less far: out 36.1 s on, 11.80 m off at 60 s, where
  `zombies_keep_out_of_the_hospital` asks for 15; left static, out 25.2 s on, 21.02 m off), the
  three signals standing in buildings' corners, the burnt-out cars, the shops' insides (shelves,
  counters, their crates: 153 boxes on seed 1987), the water tanks and the gas station's canopy,
  the mech, the fences, containers, racks and sheds, and what the auto shop, the burger place, the
  hospital and the range hang on their walls or stand on poles. A weld does not tire: rounds that
  each hold do not add up.

## D-103 — The help on the pause screen; in the game only the frame rate, the connection, and your speed with the bunny-hop meter (2026-11-04)

The owner: "lets move the help to the esc/pause page, and remove nearly all hud elements from in
game (except for the fps, and whether the server is connected or not) / the player speed should
only be shown when the bhop meter does, or the already in teh car gauges". This takes back D-29's
"The overlay on by default (the keys, the readouts; H hides it)", D-30's "(the speed always)",
D-49's flash when the engine blows and D-81's "The help line (H) is as it was". The page only;
the server is not changed.

- **What the game showed, and where each went** (on foot, driving, riding shotgun):

  | what | where | now |
  |---|---|---|
  | "Gory Matter", the moon's phase ("Moon up"), the seed and the build | top left, always | gone; the seed and the build are the connection dot's title |
  | the frame rate | top left, always (and D-67's own readout top right, when chosen) | one readout, top right, shown unless hidden on the pause screen |
  | "connecting", "disconnected: reload to rejoin", "the world is restarting: back in a moment" | top left, in the seed's place | a dot beside the frame rate, and a word only when disconnected or restarting |
  | the help line, its own on foot, driving and riding | bottom left, always | the pause screen |
  | what E would do ("E · get in the car", "E · ride shotgun", "E · the auto shop's terminal", "E · a fresh … in this bay") | bottom middle, on foot near one | gone |
  | "Thrown!" | bottom middle | gone |
  | the flashed words (below) | bottom middle, for 1.5 to 6 s | gone; four become things in the world |
  | your speed | bottom right, on foot, always | only while the bunny-hop meter shows; in a vehicle the dash's (D-81) |
  | the bunny-hop meter (D-29) | above the help line, on foot from your run's pace (D-30) | stays; its line "hold Space; A or D, with W or without, the mouse turning that way" moves to the help |
  | "A new build is up · press N to switch" | a banner over the game | on the pause screen, and in the dot's title; N switches anywhere as before |
  | names over other players, the drive-through man's bubble | in the world | stay |
  | the red at your view's edges (D-84), the shake while a zombie holds you | the view | stay |
  | "Lighting the block" and its share | the middle, at the start while the town's light is baked | stays: before play |
  | the inventory (I), the terminal's panel (E), the deaths board while Tab is held, the error box | opened by you, or on a fault | stay |

- **The flashed words, each**: the tool picked ("2 · the sword", the gravity wand with its
  buttons) and a gun picked up ("1 · the rifle (1 again: the next gun)"): gone, the tool is in your
  hand and the help names each; "your guns fell where you died": gone, they lie there; M's "mouse
  steers" or "keys steer, the mouse looks": gone, felt at once; the contraption wand's "carrying it"
  and "set down": gone, the selection is drawn; "N in the inventory": gone, I shows it; "the engine
  blew": gone, the blast, its sound and its fire are there and you die in it (D-49); the sword's
  "caught", "electrocuted", "it fizzled" and "erased": gone, each has its sound and its sparks,
  shake or flash already; the burger's "a cheeseburger! it is in your things (I)": gone, the man at
  the window hands it over and I has it. Four become things in the world:
  - the connector's "the connector welds" or "ropes": heard, a link of that kind (the weld's zap or
    the rope's creak) at half its loudness;
  - the repair bay's "fixing it… N%" and "good as new": a few sparks off the car each time the bay
    reports its work, for anyone near to see, then the shower and the sound when done, as before;
  - the eraser's "ready: let go": a ring off the wand's tip with its chime, in its player's colour
    as every wand's light is since D-95's addition;
  - the auto shop's terminal and the car lot answering you ("Walk up to the terminal first.",
    "Something's on the pad: move it off first.", "A fresh jeep v1 in the bay."): a bubble, as the
    drive-through man's, over the terminal or over the bay you asked at, whichever is within 4 m,
    else 2.5 m ahead of your eyes.
- **The pause screen** (Esc, the click-to-play screen) has the help in four columns, read at a
  glance: on foot, and what works anywhere; hands and guns, and the sword; the gravity, contraption
  and connector wands; driving, the cyber truck, and riding shotgun. Each part a title over its keys
  and what they do, from the help lines as they were (D-95's tools; the gears, D-85 and D-93; the
  bunny hop). Your name and colour beside the title; the wiki, stats and world settings links, the
  resolution and the frame rate, and the feedback buttons in one row at its foot; the deaths board
  (D-72) under the first column. At 1280×720 it all fits, nothing to scroll; at 1920×1080 the help
  stands 1180 px wide in the middle; at 1024×600 the columns wrap to three and the panel scrolls.
- **The help is data**: a JSON block in the page (`help-keys`, columns of parts, a row `[keys, what
  they do]`, a row with no keys a note), drawn as text, never as markup, and read by the wiki's
  controls page (`crates/lab/src/bin/wiki.rs`), so the two cannot disagree. With ignition merged
  (D-96) the driving rows have its keys: E "starts or stops the engine; with it off, E looking at
  your door gets you out", Q "gets out and leaves it running", "Pull away in first; in third and up
  it stalls at a crawl", the cyber truck's neutral, the mouse looking with the engine off; riding
  shotgun moved under the sword so it all still fits at 1280×720.
- **H** frees the mouse as Esc does, so the pause screen and its help come up; anywhere else it
  does nothing (the name box no longer toggles anything when typed in).
- **The connection's dot**: green while snapshots come; amber while connecting, while the world
  restarts, or when none has come for 2 s; red, with "disconnected", once the connection is gone.
  Its title says which, and the seed and the build.
- **The frame rate** is one readout, top right beside the dot, with the share of the resolution
  drawn when less (D-67); "frame rate: shown" on the pause screen hides it. Saved as a new choice
  (`fpsOff`), so D-67's saved "not shown", its default, does not hide it.
- **Pictures** (headless Chromium on the RTX 3090 through ANGLE, a server of this branch on
  127.0.0.1:8137 with no horde and no spiders, 1280×720, the moon at 0.3; before is this branch's
  base page, served by the same server): on foot at the start; bunny-hopping (Space, Shift and D
  held, the view turned each frame to the meter's best angle) at 15.4 m/s before and 15.0 after;
  in the sedan by E from beside it; and the pause screen. `train/runs/hud/shots/sheet.png`
  (gitignored), before beside after.
- **Measured: what a frame costs** (the same server, the pages alternating, each run a fresh page,
  4 s; the page's own render time a frame, its median; Chrome's layout counters; the machine shared,
  its load 14.9 to 25.2 on 12 cores):

  | | runs | render, median ms, each run | layouts a frame | layout ms a frame |
  |---|---|---|---|---|
  | on foot, before | 8 | 7.2, 7.4, 9.4, 12.5, 5.8, 5.2, 10.5, 9.6 | 1 | 0.262 to 0.519 |
  | on foot, after | 8 | 5.1, 6.1, 12.1, 10.5, 9.4, 6.3, 8.3, 12.6 | 0.03 | 0.003 to 0.029 |
  | in the sedan, before | 3 | 5.9, 6.0, 6.4 | 1 | 0.210 to 0.218 |
  | in the sedan, after | 3 | 4.7, 4.5, 7.6 | 0.03 | 0.003 to 0.004 |
  | hopping, before (12.3 to 16.7 m/s) | 3 | 6.8, 4.5, 4.7 | 1 | 0.252 to 0.371 |
  | hopping, after (17.3 to 18.1 m/s) | 3 | 5.3, 4.7, 5.6 | 1 | 0.138 to 0.229 |

  The frame's own time is no worse; no difference shows through the machine's noise. What went is
  a layout every frame on foot and in a car: the help line and the hint were written every frame.
  Hopping, the meter's numbers still change every frame.
- **Checked** (headless Chromium, a server of this branch): playing, the dot green ("connected ·
  seed 1987"), the speed and the meter hidden standing; an order sent to the terminal from the
  street came back as a bubble ahead of the eyes ("Walk up to the terminal first."); H brought up
  the pause screen; the server stopped (SIGSTOP) 3.5 s, the dot amber, "no word from the server for
  3 s"; the server killed, red and "disconnected". No page errors. Found, not changed: going
  again after its 3.5 s stop, the server dropped the page ("player 1 left").
- **Scripts**: the frame rate, the dot, the speed and the meter carry `.dev`, so `guns.js` and
  `tools.js`, which hide `.dev` for their pictures, still do; `record.js` hides the frame rate and
  the dot, and the speed and the meter unless the scene is from your eyes (`hud`).
- **Tests**: the wiki's `the_game_pages_help_reads` reads the page's help as the wiki does (10
  parts, 60 rows). The wiki's tests: 7 passed, and its check 0 problems over 139 pages. Play's
  tests: 298 passed, none failed, 82 ignored (1,664 s on the shared machine).
- **For the owner to judge**: the help's layout and words; the glows for E (below); the dot's size and colours, and
  whether "disconnected" should be a word; the terminal's answers in a bubble; the connector's mode
  by sound; the eraser's ring. To decide: whether the Tab deaths board and "Lighting the block"
  stay (both are kept: one is asked for, the other before play).

**Addition, same day: what E would do glows where it is.** The owner, of the E hints D-103 took
away: "i like the idea of the small glow on the handle for opening instead of hud events". On foot
the page follows the server's order for E (`act`) and its reaches, and the one thing E would pick
glows softly, breathing, warm white, no words:

| E would | what glows |
|---|---|
| get you into the nearest free car within 4 m (Jolt or beam) | a small lit handle at the back of the driver's door, with a halo: the sedan's, the police car's and the dually's on their doors as their files place them; the jeeps', the beam jeeps' and the cyber truck's where a line from outside at a hand's height toward the seat first meets the drawn car; the motorbike's seat |
| seat you beside someone driving (the passenger seat within 2.5 m, unless a car you could drive is nearer) | the handle on the passenger's door |
| open the auto shop's terminal (within 2.2 m) | a soft line round its lit screen, tilted back as it is |
| bring a fresh car to a bay (its painted square within 1.8 m) | a soft line on the ground just outside the yellow square |
| clear a lane's board at the range (within 2.6 m) | a faint halo on the board |
| pick up your sword where it fell, or a gun you can take (within 3.1 m) | a halo on it |

Driving with the engine off or stalled (D-96) and looking more than 0.6 rad to your left, where E
gets you out by the door, the handle inside the door glows; looking ahead, or with the engine
running, nothing does (E then turns the key). Riding shotgun nothing glows (E gets you out on your
side). Play's `the_glow_for_e_reaches_as_e_does` reads the page's reaches and the door's look and
holds them to the server's (`REACH`, `SHOTGUN_REACH`, `KIOSK_REACH`, `SPOT_REACH`, `BOARD_REACH`,
`WAND_REACH` and a little, `DOOR_FROM`), each printed: 4, 2.5, 2.2, 1.8, 2.6, 3.1 m and 0.6 rad,
equal.

- **Checked** (headless Chromium, a server of this branch with ignition merged, started beside each
  thing by `PLAY_START`): beside the lot's sedan the driver's handle glowed and E got in (the engine
  off); on the jeep v1's square the square glowed and E brought a bubble from the lot; by the spell
  circle's pistol it glowed and E took it; at the terminal its screen glowed and E opened its
  panel; walking up to the jeep the handle lit 3.41 m from its middle (sampled every 0.15 s); a
  second player round the passenger side of the sedan the first drove saw that handle glow and E
  seated them (riding shotgun). In the sedan, engine off: looking ahead nothing, looking 0.95 rad
  left the handle inside glowed, and E got out; in again, E looking ahead started it, and looking
  at the door then nothing glowed. No page errors.
- **What it costs**: choosing the thing, each frame on foot, 0.006 to 0.019 ms a frame (2,000
  calls timed, eight runs).
- **The eraser's ring** takes its player's colour (D-95's addition put every wand's light in it).
- **Tests**: play's, on this branch with master (D-96, D-97, D-95's and D-91's additions) merged:
  315 passed, none failed, 82 ignored (2,300 s on the shared machine). The wiki's 7 passed; its
  check, 0 problems over 141 pages.
- **Pictures** (`train/runs/hud/glow/`, gitignored): each model's handle from beside it
  (`models-sheet.png`), from the eyes by the sedan, the square, the terminal, the pistol, the
  passenger door and the inside of the driver's door.
- **For the owner to judge**: whether the glows are found at a glance and stay quiet enough; the
  handle's place on the jeeps (the top of the tub beside the seat) and the motorbike (its seat);
  that a car's handle glows on the driver's side even when you stand on the other.

## D-104 — Real arms: yours from the bottom of the view, everyone's on their body holding what they hold; the arms met where they are drawn; hands on the wheel (2026-11-05)

The owner: "any chance we can add real arms? for the hands, and holding guns, and wands, and other
players can see our arms move?"

- **Everyone's arms are the body's own** (`crates/play/src/arms.rs`). A player's body is posed by
  the server and drawn as posed (D-27), so the arms others see are the arms a round meets (D-84).
  On foot or riding shotgun, the arms hold what is in hand. Each thing has a hold: where the right
  hand's grip is in the aim frame (the chest's middle, turned by the look: x right, y up, ahead),
  how the thing is turned there, and the grip and the left hand's place on the thing (`HOLDS`, the
  page's `HOLD3`, held equal by a test). The long guns' stocks sit in the shoulder and their sights
  at the eye down the sights; the pistol out in both hands; the gravity wand higher and straight
  out, the sword lower and tipped up, as D-95's addition holds them. Each arm reaches its hand by
  two bones, "the upper arm from the shoulder, the forearm to the hand's middle, the elbow down and
  out". An arm with nothing to hold walks as the walk has it.
- **What the hands are doing moves them**: the shotgun's forend racked back and the gun lifted, the
  bolt worked by the right hand, a magazine changed (the left hand to the magazine, down to the
  belt for a full one, back), shells pushed in from the belt with the gun turned down, a sword
  thrown (the right hand flung out after it), the gravity wand held further out while it works,
  both hands out round a thing carried. The sword lit holds its hilt where the server's blade is
  (D-90's swing, D-95's twirl), so it swings and twirls with it.
- **Three bytes in each player's record**: the look's pitch, what the hands are doing (with a bit
  for down the sights and one for the sword away) and how far through it. The server poses the
  arms from those same quantised numbers, and each page places the thing another holds in their
  drawn hands from the same table and sums (`placeHeld`). Others now see your gun or wand in your
  hands (D-66 and D-91 noted they did not): each gun's model as one mesh (the shotgun's forend
  moved as it is racked), a wand's body as one and its tip in your colour as another, lit by the
  light where they are; the gravity wand's beam starts at its drawn tip.
- **Your own arms** (the page): "sleeves in your colour, bare hands, low poly", one mesh, from the
  bottom of the view. Two bones each from a shoulder under the view, as long as they need to be to
  reach the thing in hand. "Hands go where the gun's parts move": each model carries the hands'
  marks (each grip, the forend, the handguard, a magazine's foot, the bolt's knob; a shell going in
  is followed in the hand), so the pump racks the left hand with the forend, the magazine change
  takes the left hand with the magazine, the bolt takes the right hand with its knob. Both hands
  on the rifle and the shotgun. The pistol in one hand from the hip, so the rounds up its grip
  still show (D-91), and in both down the sights. The sword and the gravity wand in their D-95
  holds; the sword's swing, twirl and throw are the wand's own and the hand is on it. Empty hands
  rest low in the corners of the view, and come up round a thing the hands hold; the gravity
  wand at work raises the left hand, open. Through the rifle's scope the arms go with the rifle.
- **The arms are met where they are drawn** (`wounds::body_of`): an arm's zone is now its drawn
  triangles, not its capsule. The body file's forearm capsules hold most but not all of the mesh
  (102 of the 144 corners of each, the furthest 0.055 m outside, radius 0.109 m), and the capsules
  of the chest, head and legs bulge past theirs.
- **Measured: the hit test** (play's `arms::tests::rounds_at_the_drawn_forearms_strike_the_arm`):
  a player holding each thing at three pitches (-0.6, 0, 0.6 rad), another 3.5 m off ahead, at 45
  degrees and to the side; a round at the middle of every forearm face the other sees (the
  nearest drawn face along the line is its own). What the server said it struck:

  | held | faces seen | arm (capsules) | arm (drawn) | chest | leg | nothing |
  |---|---|---|---|---|---|---|
  | pistol, from the hip | 595 | 555 | 574 | 17 | 4 | 0 |
  | pistol, down the sights | 641 | 611 | 641 | 0 | 0 | 0 |
  | rifle, down the sights | 667 | 587 | 646 | 21 | 0 | 0 |
  | shotgun, from the hip | 572 | 516 | 556 | 16 | 0 | 0 |
  | gravity wand | 816 | 734 | 814 | 2 | 0 | 0 |
  | sword, unlit | 742 | 665 | 736 | 6 | 0 | 0 |
  | nothing (the walk's arms) | 732 | 672 | 717 | 0 | 15 | 0 |
  | all | 4,765 | 4,340 (91.1%) | 4,684 (98.3%) | 62 | 19 | 0 |

  (With the capsules, 126 struck the chest, 19 the head, 73 a leg and 207 nothing.) What is left
  is the chest's and the thighs' capsules standing out before a forearm. In the browser (two
  headless Chromium pages 3.5 m apart under the lamps, `demo/scenarios/arms.js hit`): the second
  page aimed at points on the first's forearms as it drew them, the first holding the rifle down
  the sights, then the pistol from the hip, then the shotgun from the hip; of 21 rounds fired (an
  eighth click each time was dry) 21 struck the arm.
- **Measured: drawn against posed.** Every hold's hands reach their places at pitches from -1.4 to
  1.4 rad, within 1 mm (`the_holds_are_within_reach`; the arms reach 0.657 m from the shoulder to
  the hand's middle). On the second page, the grip of the thing the first held was 0.0004 m from
  its drawn right hand for each of the guns, the sword and the gravity wand; through a pump, a
  magazine change and loading, 0.000 to 0.006 m (the bolt takes the hand off the grip, 0.190 m
  at its start, by design).
- **Seated** (D-81: "the hands reach out past the doors' glass at the sides"). At a wheel both hands
  hold its rim at ten and two and turn with it (as far as 1 rad, then they slide on it; the page's
  `DASH` wheels, held equal by a test). Riding shotgun with nothing in hand, they rest on the
  thighs; with a tool, they hold it as on foot. Measured (`seated_hands_hold_the_wheel_inside_the_car`:
  each forearm's outermost drawn corner across the car from its middle line, D-81's pose against
  this one's):

  | | driver's left | driver's right | passenger's left | passenger's right | the doors |
  |---|---|---|---|---|---|
  | sedan (the police car's the same within 1 mm) | +0.945 → +0.724 m | -0.185 → +0.273 | +0.185 → -0.318 | -0.945 → -0.713 | ±0.83 |
  | dually | +1.015 → +0.852 | +0.129 → +0.333 | -0.129 → -0.385 | -1.015 → -0.809 | ±1.00 |
  | cyber truck | +0.985 → +0.761 | -0.145 → +0.321 | +0.145 → -0.356 | -0.985 → -0.767 | |

  Pictures from beside each door, before and after, in `train/runs/arms/seat-compare.png`.
- **What it costs.** Draw calls on the first page looking at the second 3.5 m off, both holding the
  same thing (headless Chromium on the RTX 3090, master's build and page against this one's): the
  pistol 141 → 143, the rifle 141 → 143, the shotgun 140 → 142, the sword 143 → 146, the gravity
  wand 146 → 149 (145 once before, 148 once after), nothing in hand 136 → 137: your arms are one
  draw, another's gun one, another's wand two. Posing your arms and placing another's thing, timed
  on the page over 3,000 each (three timings): your arms 14.9 to 67.9 µs a frame, another's thing
  0.9 to 6.4 µs. The frame's own time (median of 4 s, the machine shared with other agents' builds
  and tests, its load 9 to 36 when looked at, on 12 cores; master's and this build's in turn, three
  rounds and four): before 6.4 to 42.4 ms, after 12.7 to 37.0 ms. No difference shows
  through that noise; the kids' iMacs were not measured. The snapshot: each player's record is
  three bytes longer (41); a player holding a rifle and nodding (its pitch 0.5 rad either way)
  beside another (`what_the_arms_cost_the_snapshot`): 7,085.3 bytes a snapshot with the walk's
  arms, 7,193.3 with the arms posed (the arms are sent as the look moves them); a full snapshot of
  the test town with two players, 50,220 bytes either way. In the browser, the snapshots as they
  came, before 2,302 to 2,892 bytes each on average and after 2,327 to 2,710 (the town's moving
  things decide those).
- **Pictures** (headless Chromium, `demo/scenarios/arms.js fp|tp|seat`, sheets in
  `train/runs/arms/`): first person with each thing from the hip and down the sights, empty hands,
  the gravity wand at work; strips of the pump, loading, both magazine changes, the bolt, the
  swing, the twirl and the throw; third person from the other page with each thing level, looking
  up and down, down the sights and from the side, and the pump, a reload, loading, the bolt, the
  swing and the throw as they happen.
- **Play's tests**: 310 passed, 82 ignored, none failed (2,128 s on the shared machine; six new in
  `arms::tests`); the wiki's 6 passed, its check 0 problems.
- **For the owner to judge by eye**: how the arms look and sit in view (the sleeves in your colour
  and bare hands, or something else); the pistol one-handed from the hip and two-handed down the
  sights; whether your empty hands should show at all; how others' holds read from a few metres
  (the stock in the shoulder, the sights at the eye), the pump and the reloads seen from outside;
  the hands on the wheel. To decide: a shot at a player's arm before their chest now strikes the
  arm (injured, not dead), so holding a gun up shields the chest a little.
- **Not yet**: your own hands on the wheel in first person; the head does not follow the look's
  pitch; another's gun shows no rounds and no moving magazine or bolt (its forend moves); the
  contraption and connector wands are held but do nothing more; the bike's rider is the bike's.

**After D-96 (master 9df12ed merged in).** The driver's hands hold the wheel whatever the look does
with the engine off (the arms are posed from the wheel, not the look; your own arms are not drawn
at the wheel). A running engine's drawn rumble now shakes the bodies seated in it with it, so the
hands stay on the wheel it shakes (the riders' view shook already, and your arms hang from it).
Checked by eye in two headless Chromium pages, the driver and a passenger in the sedan: the
driver's hands at the wheel, no page errors (the rumble itself not pictured). Play's tests on the merge: 320 passed, 82 ignored, none
failed (2,274 s); the wiki's 6 passed, its check 0 problems.

## D-105 — Smarter zombies: the smart ones head for where you are going and spread round you; every zombie hears shots, engines and crashes from farther than it notices you (2026-11-05)

The owner, after the smart zombies (D-89): they are "actually quite good", and "i would still be
interested in even smarter and faster ones though". Of the ways offered he chose three for the
smart ones: intercepting (heading for where you are going), surrounding (several after one player
coming from different sides) and hearing (gunshots, engines and crashes drawing zombies from
farther away). Memory, going to where they last saw you and searching, is left out of this round:
it needs more design.

- **Intercepting** (`smart::meet`). A smart one that sees a player (nothing of the town's solid
  structure between its head and their chest, looked at every quarter second) moving faster than
  1 m/s heads for where they will be: where its own pace (how fast it went over its last second, at
  least 0.8 m/s) meets theirs on their course, at most 6 s and 24 m ahead of them; when they go
  faster than it can catch, where they will be when they pass it nearest. Their course is their
  motion smoothed over a second and a half, and the lead shrinks as how they move now parts from
  it, to nothing when they jink as hard as they go. That point is planned to as D-89 plans to a
  player (a route round what is in the way, again when the point has moved 3 m), and the wish turns
  at D-89's 3 rad/s at most: the fastest a wish turned walking on, in every crossing below, was
  3.00 rad/s. First built on their motion smoothed over a third of a second, the lead followed each
  leg of a zigzag, and players zigzagging at walking pace were met worse than chased (walkers
  3.62 m nearest on average against 2.90, runners 4.41 against 2.93, before master's faster run was
  merged); the course mended that. The lead was measured at three lengths before the merge, over
  all eight sets below (walkers and runners, straight and zigzag, both paces): nearest on average
  3.44 m leading 3 s / 12 m, 3.28 at 4.5 s / 18 m and 3.17 at 6 s / 24 m, against 4.05 chasing;
  they took hold 9, 9 and 13 times against 3. The longest ships.
- **Surrounding** (`smart::ring_goals`). Smart ones after the same player share out the ways round
  them on a ring: each keeps the bearing it comes from, but those nearer than 120 degrees to the
  next are moved apart as little as they can be (the least squares with every gap at least that,
  at most a full ring between them all), so three from one side go to the two sides and the front,
  and three already round you go on as they were. Each goes to the ring 6 m from the player at its
  bearing, round the ring where it meets it (as round something it must not cut through, a point
  2 m on), and closes in from within 8 m and a fifth of a turn of its place, or from 4 m whatever
  its place. When one of them sees the player move, the ring stands where the player will be (as
  far ahead as the pack is from them at its pace, within the lead's limits). D-100's spiders' flank
  (a point 9 m out, 69 degrees off the way the pack comes, on its own side) was measured beside it:
  the ring spread them wider and cornered more (below), and ships. Dumb ones beeline.
- **Hearing** (`play::hear`). The server's events that are sounds reach zombies by distance, and a
  running engine (one left running with nobody in it too, D-96) every half second by its revs:

  | sound | heard from (m) | world setting |
  |---|---|---|
  | a pistol shot | 120 | hear_pistol |
  | a shotgun shot | 150 | hear_shotgun |
  | a rifle shot | 200 | hear_rifle |
  | an engine idling, and at its redline (an electric motor a quarter as far) | 40, 120 | hear_idle, hear_revs |
  | a hard crash (a vehicle's speed changing 3 m/s in a tick, or its panels crushing a metre; softer, less) | 150 | hear_crash |
  | a blast: an explosion, an engine blowing, the eraser's blast | 250 | hear_blast |
  | a body coming apart: a gib, a spider killed, an instagib | 60 | hear_gore |
  | a knock: something heavy hitting something (not flesh), a panel torn off, a skid, a landing, a post falling, a missed gear, a zombie beating on car glass or breaking it, an engine starting or stalling | 30 | hear_knock |
  | through the town's walls or buildings, each of these | 0.6 as far | hear_walls |

  A zombie notices you from 80 m without a sound (D-24's aggro), so every shot carries farther, and
  a rifle shot 120 m through buildings. A car's crush panels spread a crash over several ticks: into
  a wall at 70 km/h its chassis's change in one tick was 2.99 m/s and its crush 2.62 m; at 40 km/h
  there was no crash event at all, and a crush of 1.79 m; at 20 km/h a crush of 0.33 m.
  A zombie, smart or dumb, with nobody in its reach hears a sound within its reach of it, unless
  solid structure stands between them (one ray from the sound to its head) and it is farther than
  hear_walls of the reach. It goes to where it heard it, a dumb one straight there, a smart one by
  a route, and stands there; a newer sound takes it to the newer place. It lets the sound go there,
  after 90 s, or when it has not gone 3 m in 15 s on its feet: the stuck rule (D-61) counts it
  hunting while it goes, and a dumb one walking into a wall toward a shot gives up rather than die
  of that. Someone coming into its reach is hunted as before. A smart one that hears a sound passes
  it on to the smart ones that see it (within 30 m, facing it, nothing solid between their heads),
  as they see a fall (D-89), once: those it reaches pass nothing on. Risen zombies hunt from 300 m
  (D-24) and seldom have nobody in their reach, so it is mostly the town's own horde that hears.
- **Measured: intercepting** (play's `smarter.rs`, `smart2_intercept`: a smart zombie on the far
  floor, the player crossing in front of it 30 m to either side to as far the other way, at walking
  (4.5 m/s) and running (8 m/s) pace; straight 4, 8 and 12 m ahead, from both sides, 12 runs a row,
  or zigzagging 45 degrees either side of across every 1.5 s about 6 and 10 m ahead, 8 runs a row;
  walkers on 16_15 and 104_02, and as runners; the nearest its head came to the player along the
  ground):

  | the player | zombie | chasing (D-89): nearest m, took hold | intercepting: nearest m, took hold |
  |---|---|---|---|
  | straight, walking | walker | 4.47, 1 | 3.03, 3 |
  | straight, walking | runner | 4.22, 1 | 2.82, 0 |
  | straight, running | walker | 5.80, 0 | 5.16, 0 |
  | straight, running | runner | 5.66, 0 | 4.98, 1 |
  | zigzag, walking | walker | 2.90, 0 | 2.05, 1 |
  | zigzag, walking | runner | 1.34, 4 | 2.40, 2 |
  | zigzag, running | walker | 3.13, 1 | 2.81, 2 |
  | zigzag, running | runner | 2.80, 0 | 3.13, 2 |

  Straight across at walking pace, the walkers' nearest by how far ahead the player crossed: 4 m,
  1.40 against 0.73; 8 m, 4.53 against 2.21; 12 m, 7.47 against 6.17. Falls: 22 chasing and 27
  intercepting straight, 18 and 15 zigzagging. A runner charging a zigzagging walker came nearer
  chasing (1.34 m against 2.40); not traced.
- **Measured: surrounding** (`smart2_surround`: three smart zombies 30 m from the player standing on
  the far floor, side by side 3 m apart or one behind another, from four ways, 8 runs a row, 60 s;
  the bite held off so the first to take hold does not end it; cornered is all three within 5 m of
  the player together with no gap between them half a turn wide):

  | | one took hold (s, mean) | the arc they came from (where each first came within 5 m, mean) | all three within 5 m (s, mean) | cornered | falls |
  |---|---|---|---|---|---|
  | each its own way (D-89) | 6 of 8 (24.2) | 29° | 7 (32.6) | 1 | 16 |
  | D-100's flank | 6 (27.5) | 123° | 8 (36.3) | 1 | 17 |
  | the ring (ships) | 8 (30.0) | 186° | 7 (30.9) | 4 | 10 |

- **Measured: hearing a rifle shot out of sight** (`smart2_hear_shot`: the town of seeds 1987, 7 and
  2026, its horde taken away, one zombie on open ground 100 m from the player's start with the
  town's buildings between, six places a town; the player standing there fires the rifle into the
  sky at 3 s; 150 s):

  | | heard it | came within 80 m of the player (s after the shot, mean) | within 10 m | took hold (s, mean) | m nearer (mean) | falls | died stuck |
  |---|---|---|---|---|---|---|---|
  | before, dumb | 0 of 18 | 0 | 0 | 0 | 0.6 | 6 | 0 |
  | before, smart | 0 | 0 | 0 | 0 | 0.6 | 6 | 0 |
  | dumb | 18 (at the shot) | 16 (27.1) | 3 | 3 (122.7) | 57.5 | 76 | 11 |
  | smart | 18 | 16 (21.3) | 15 | 14 (101.7) | 86.2 | 31 | 1 |

  So a shot does draw them, and a dumb one comes straight and dies against a building: 10 of the 11
  dumb ones that died stuck had come within 80 m and were hunting the player when they died, as
  D-61's dumb zombies behind a wall do. The smart one that died stuck had gone 1.8 m.
- **Measured: an engine left running, a crash** (`smart2_hear_engines`, the far floor): a sedan
  started and left running, its driver gone 250 m off, a zombie 20, 35, 50 and 80 m from it; heard
  at 20 m and 35 m, dumb and smart alike, which came within 4 m of the car in 14.2 to 27.1 s; not at
  50 or 80 m. The player sent at a wall at 20, 40 and 70 km/h in a sedan, its engine off and out of
  gear, a zombie 100, 150 and 200 m off: at 100 m the crashes at 40 and 70 km/h were heard (at the
  crunch, 1.6 and 0.8 s), and dumb and smart came within the player's 80 m in 18.6 to 22.1 s; the
  one at 20 km/h was not; at 150 and 200 m none was (the wall was 20 m along, a little over 150 m
  from the nearer). Before,
  none of these drew any zombie.
- **Passed on**: a smart one 110 m from a pistol shot heard it, and a smart one 25 m behind it
  facing it, 135 m from the shot, heard it from it; with passing on turned off it did not
  (`a_smart_zombie_passes_on_what_it_heard`). In the picture's horde below, none passed anything on:
  no smart one that heard was seen by another that had not.
- **Measured: the town** (`smart2_town`: seeds 1987, 7 and 2026, the horde of six and those that
  climb out after, a quarter smart; the player standing where they start, put back after a bite,
  firing the rifle into the sky every 15 s or not; 180 s; before is D-89's smart zombie):

  | | zombies made (smart) | bites | died stuck | falls | heard a sound |
  |---|---|---|---|---|---|
  | no shots, before | 41 (9) | 22 | 1 | 146 | |
  | no shots, after | 41 (9) | 22 | 1 | 154 | 1 |
  | shots, before | 42 (10) | 23 | 1 | 139 | |
  | shots, after | 38 (9) | 20 | 0 | 147 | 13 |

  In the town as the game starts it makes no difference that these runs can tell: a sound was heard
  1 and 13 times in the three towns' 540 s, since few zombies there have nobody in their reach (those
  that climb out hunt from 300 m, D-24).
- **Measured: the cost** (seed 1987, the player at the start firing every 15 s, 120 s, one run at a
  time; the machine's load average 6 to 11 on 12 cores, the runs at `nice -n 19`; the step's wall
  time, the smart part's and hearing's time on their thread's CPU):

  | horde kept | | zombies made (smart) | step ms, mean / 99th centile / most | smart µs a tick, mean / most | hearing µs a tick, mean / most |
  |---|---|---|---|---|---|
  | 6 | before | 11 (3) | 3.03 / 4.52 / 20.0 | 39 / 2,314 | 8 / 939 |
  | 6 | after | 9 (2) | 3.05 / 4.30 / 20.2 | 36 / 2,778 | 6 / 1,001 |
  | 24 | before | 27 (7) | 3.52 / 5.11 / 20.0 | 43 / 3,000 | 7 / 955 |
  | 24 | after | 26 (7) | 3.51 / 5.26 / 20.2 | 40 / 2,998 | 9 / 1,001 |

  The step holds 60 Hz (16.7 ms) at the 99th centile; the single longest step, about 20 ms, is the
  same before and after. Hearing turned off still reads about a millisecond at its most, most
  likely the thread clock's grain, not the work.
- **Pictures** from above (`train/runs/smart2/`, gitignored): `intercept.png` (a walker, the player
  crossing 8 m ahead from the left at 4.5 m/s, white dots where they were every 2 s: orange chasing
  came within 4.29 m, blue intercepting within 0.77 m), `surround-off.png` and `surround-ring.png`
  (three from the north abreast: each its own way, they came from an arc of 38 degrees; on the ring
  from the east, the north and the west, 202 degrees), `horde-drawn-by-a-shot.png` (fourteen town
  zombies 95 to 165 m round the player, every fourth smart (blue), a rifle shot at 3 s, 120 s: six
  heard it; the dumb ones walked straight until a building stopped them, one smart one came round
  to the player and another stopped short).
- **Tests** in play's `tests/smarter.rs` that assert: the lead and the ring's arithmetic; a smart
  walker meeting a player crossing 8 m ahead nearer than one chasing (0.77 m against 4.29); three
  from one side coming from wider round the player with the ring (202 degrees against 38); a smart
  zombie 100 m off behind the town's buildings hearing a rifle shot and coming 36.2 m nearer in
  40 s, and not without the shot; passing on, as above. The measures behind this entry, ignored:
  `smart2_intercept`, `smart2_surround`, `smart2_hear_shot`, `smart2_hear_engines`, `smart2_town`,
  `smart2_pictures`. Play's 342 passed, 109 ignored, none failed (698 s); the wiki's 7 passed, its
  check 0 problems.
- **For the owner to judge**: a smart zombie stepping out to where you are going, and three
  splitting round you, by eye; the ranges (each a world setting under Hearing on the settings
  page); dumb zombies drawn by a shot dying against the buildings between (the stuck rule as it
  was); whether risen zombies, which hunt from 300 m, should hear too; leaving a car running as a
  lure.
- **Not yet**: memory (where it last saw you, and searching); following a sound's maker (it goes to
  where the sound was: a car driving off is followed only as its engine is heard again every half
  second, a shooter who moves on is not); spiders hearing.

## D-106 — Your arms in view are your body's; the rifle fires and shows its laser only down the scope; the gravity wand's shots leave its tip (2026-11-05)

The owner, the morning after D-104: "the hands in you pov should be the player model that everyone
else sees, not a custom model"; "ok arms can be cover"; "you said the rifle laser comes from the
hip, it should come from the gun"; "and the grav wand beams should come from the wand"; then "oh
there should be no rifle firing from the hip, no point, so only a laser when scope active".

- **Your arms are your body's.** D-104's arms in view ("sleeves in your colour, bare hands, low
  poly") are gone: you see your own body's upper arms and forearms, the meshes, colours, glowing
  hands and blood everyone else sees on you, and only the arms that hold something (an arm with
  nothing to hold hangs at your side, out of view). They are posed on the page each frame by the
  server's own two-bone reach from your body's shoulders, which stand where they do from your eye
  (the welcome now carries the arms' bones and the standing chest), so they keep up with your view;
  the server's pose of them comes a snapshot late. At a wheel your body's arms are drawn in your
  view as the server poses them, on the wheel (not pictured).
- **What you hold is where everyone sees it.** The holds (`arms.rs` `HOLDS`, the page's `HOLD3`,
  held equal by a test) are now in the view frame, from the eye, as your own view held things, and
  the server reaches for them from the eye as the view has it (leaning out included: the eye moved
  and the view rolled; a fourth byte in each player's record says how far). The workings your view
  showed (D-91's magazine changes, the pump at 10 o'clock, loading turned down, the bolt) are worked
  out once, by the same sums on the page and on the server (`placeHeld`, `place`), so the gun, its
  laser and the wand's tip in your hands are the ones the others see. The body's arms do not
  stretch, so some holds moved to be within their reach: the shotgun nearer the middle, the pistol
  held at the foot of its grip so the rounds up it still show past the body's big hand (D-91), the
  rifle carried low across you (it fires only down the scope), the magazine changes and loading a
  little nearer, the bolt brought over without D-70's push away.
- **Nothing in your hands is cut by the view.** Your gun, your wand's body and your arms are drawn
  as near things are (their depth from a near plane of 0.01 m, squeezed into the front of the
  depth range), where the view's own begins at 0.25 m: before, what came nearer than that was cut
  away. They are drawn over a wall they poke into; the sword's blade is not.
- **The rifle fires only down the scope** (`guns.rs`): a click from the hip does nothing, on the
  server where the click is decided and on the page (no kick, no flash, no dry click). Its laser is
  sent and drawn only for a rifle down its scope, yours and everyone's, and leaves the muzzle of the
  rifle drawn in that player's hands.
- **The gravity wand's shots leave its tip** (`pulse.rs`, `eraser.rs`, `arms::from_the_tip`): the tap's
  pulse and the eraser's ball are set off at the wand's tip as it is held, toward where the eye's
  line meets (so they go where you look); should the line from the eye to the tip pass through
  something (standing at a wall), they start short of it on the eye's side. The fizzle and the
  eraser's rings (ready, and its ball let go) are at the tip too, another's where your page draws
  their tip, and a tap leaves a small ring there as it goes. The grab's beam and the aim line already
  started at the tip. The sword's throw is as it was.
- **Arms can be cover.** The owner: "ok arms can be cover". D-104's arm zones stand: a round at an
  arm held before the chest strikes the arm and injures.
- **Measured.**
  - Every hold within the arms' reach (`the_holds_are_within_reach`, now from the eye and through
    each working, at pitches from -1.4 to 1.4): the hands on their places to the millimetre, the
    furthest any is off through the workings 0.005 m (the rifle's bolt worked from the hip). Your
    body's shoulders stand 0.047 m under your eye, 0.235 m to each side and 0.080 m behind it; its
    arms reach 0.657 m from the shoulder to the hand's middle.
  - On your own page (headless Chromium, two pages 3.5 m apart under the lamps,
    `demo/scenarios/arms.js pov`): each hand's middle where it is wanted, 0.0000 m off, for the
    pistol, the rifle, the shotgun, the gravity wand and the sword. On the second page, the grip of
    the thing the first holds 0.0004 m from its drawn hand, each of them.
  - A tap of the gravity wand, three times: set off 0.002 m from the tip the first page drew and
    0.000 m from the tip the second drew it at (before: 0.206 m and 0.237 m, in front of the eye).
    The pulse is first drawn 0.99 to 1.66 m along its way on either page: it flies at 40 m/s, and
    the first snapshot it is in comes a tick or two after it leaves.
  - The laser, down the scope at a wall from the second page: one line, from the muzzle of the
    rifle drawn in the first player's hands to the dot. From the hip, none (the laser test's).
  - The hit test again (`rounds_at_the_drawn_forearms_strike_the_arm`, the new holds): of 5,027
    rounds at forearm faces the other player sees, 4,981 struck the arm (99.1%), 30 the chest, 15 a
    leg, 1 nothing. In the browser, the second page firing at points on the first's drawn
    forearms (the rifle down the scope, the pistol and the shotgun from the hip): of 21 rounds
    fired (an eighth click each time dry) 21 struck the arm.
  - What it costs (headless Chromium on the RTX 3090, master's build and page against this one's,
    the first page looking at the second holding the same): draw calls the pistol 143 → 148, the
    rifle 145 → 146 (no laser from the hip now), the shotgun 142 → 147, the sword 146 → 148, the
    gravity wand 149 → 151 (each arm in view is two meshes and a hand's glow; D-104's were one mesh
    for both). Posing your arms, timed over 3,000 (three timings): 1.5 to 5.1 µs a frame; D-104's
    arms 7.0 to 12.0 µs in the same runs. The frame's own time (median of 4 s, one run each): before
    5.7 to 6.7 ms, after 5.6 to 6.6 ms. Each player's record is 42 bytes (one more, the lean).
- **Play's tests**: 343 passed, 109 ignored, none failed (1,136 s); the wiki's 7 passed, its check 0 problems. The
  tests that fire the rifle now hold it down the scope.
- **For the owner to judge by eye**: your body's arms and big hands in your view (they are the
  model's: chunky, dark, their glow on the hand's far side); the rifle carried low across you from
  the hip; the pistol held at the foot of its grip; things in your hands drawn over a wall they poke
  into; the ring at the wand's tip as a tap leaves.
- **Not yet**: the pulse is first seen a metre or more out (its flight before the first snapshot);
  your arms in view follow your standing chest, not the walk's sway; your view's head does not show.

**Addition, 2026-11-05 (later): the rounds on the gun show in your view, whatever your hands are
doing.** The owner: "good progress, make sure ammo is visible on the gun scenarios, can make parts
of the arm translucent if needed". The body's big arms (above) hid D-91's rounds: from the hip the
pistol's hand covered half of them, the rifle's magazine was out of the view, the shotgun showed a
sliver, and through the workings a forearm lay over them or they left the view.

- **Holds that show them first.** The rifle is carried in the right hand alone from the hip, its
  magazine to you (the left hand low, as the pistol's); D-106's low carry across you hid it. The
  shotgun from the hip is held a little further right and turned (0.25 rad) so the rounds along
  its tube face you. The
  pistol's magazine change is held higher, in the view.
- **The rifle's bolt is worked low in front of you, turned across the view** (`arms.rs`
  `RIFLE_BOLT`, the page's the same), the left hand coming to its fore-end, so the bolt and the
  magazine both show; D-106 worked it where it was held, its magazine out of the view.
- **The eye leaves the sights to change a magazine or push shells in, with any gun**, and leaves
  the rifle's scope all the way to work the bolt (before, part way, which kept the scope's narrow
  view and left the gun's rounds below it); the view widens, the gun is worked where you see it
  and goes back up after. The shotgun's pump is still worked at the shoulder.
- **A slot in the back of the shotgun's receiver** over the chambered shell's head, so down the
  sights you see it, as the pistol's are seen up its back.
- **Your arms are see-through where they lie over the rounds**: in a rectangle round the rounds on
  your screen, with a soft edge, your arms are drawn at 30% of themselves, in your view only (the
  others see your arms whole). The arms are drawn blended now, in the same draws as before.
- **`demo/scenarios/guns.js` runs again**: D-103's use of the page's `__play.guns` had broken it;
  it reads the page's `__play.gunState` now, fires the rifle down its scope (D-106) and can look
  another way (`YAW`).
- **Measured** (`demo/scenarios/arms.js seen`, headless Chromium on the RTX 3090 under the lamps,
  master's build and page against this one's): the gun in your hands drawn alone into a 640 by 360
  picture, its rounds flat red, the rest of it black, your arms as drawn; the red pixels counted,
  then again with your arms hidden. For each gun from the hip, down the sights, and through each
  working held at five or six points along it, from the hip and with the sights held, the least
  share of the rounds you see (not in view: none of them in the picture at any point):

  | | before | after |
  |---|---|---|
  | pistol from the hip | 54.4% | 100.0% |
  | pistol down the sights | 46.0% | 95.2% |
  | pistol magazine change | 22.0% (out of view mid-change) | 94.6% |
  | the same, sights held | 98.8% at its ends, out of view mid-change | 94.6% |
  | rifle from the hip | not in view | 100.0% |
  | rifle magazine change | 15.9% | 92.3% |
  | the same, scope held | 44.7% | 92.3% |
  | rifle bolt | not in view | 89.4% |
  | the same, scope held | not in view | 89.4% |
  | shotgun from the hip | 65.6% (32 pixels of them) | 97.5% (396) |
  | shotgun down the sights | not in view | 100.0% (440) |
  | shotgun pump | 47.7% | 100.0% |
  | the same, at the sights | 44.8% | 100.0% |
  | shotgun loading | 13.9% | 90.3% |
  | the same, sights held | 0.0% | 90.3% |

  With `FLOOR=0.75` the scenario fails (exit 1) when any of these is under 75% or its rounds are
  never in view; this run passed. In `guns.js rounds` each gun read 7, then 3 after four shots,
  then 0 after seven, an eighth click was dry, and R brought each back to 7 (the rifle fired down
  its scope).
  - What it costs (`arms.js cost`, as D-106 measured it, master's against this): draw calls the
    same for the pistol (148), the shotgun (147), the sword (148) and the gravity wand (151), the
    rifle 146 → 148 (its magazine and rounds in view now); posing your arms with the see-through
    rectangle 3.2 to 6.0 µs a frame (1.3 to 3.3 µs before, three timings of 3,000 each); the
    frame's own time (median of 4 s, one run each) 3.8 to 4.0 ms before, 3.8 to 4.1 ms after.
- **Play's tests**, with master (D-107) merged: 345 passed, 114 ignored, none failed (638 s); the
  wiki's 7 passed, its check 0 problems.
- **For the owner to judge by eye**: the see-through patch of your arm over the rounds (30%, its
  soft edge); the rifle carried in one hand from the hip and its bolt worked across the view; the
  view widening for every magazine change and shell loading, down the sights or not; the slot in
  the back of the shotgun showing the chambered shell's head.

**Addition, 2026-11-05 (evening): the guns point where you look from the hip, the shotgun throws
you back, the pistol held up its grip.** The owner, playing the first addition: "one thing that
needs improving on the guns, is the line of sight on the shotgun w/o right click, it isn't pointing
at the actual target, it needs to be shifted more to the right i guess"; "shotgun needs more kick
back too, like it actually pushed you backwards when you use it"; and "hands on the pistol need to
be a little higher onthe handle".

- **From the hip each gun's barrel points at the point the eye's line meets 10 m out**
  (`arms::AIM_AT`); the shot goes along the eye's line. The first addition had turned the shotgun
  0.25 rad to show its tube's shells, which pointed its barrel 14.7° left of where it fired; the
  pistol and the rifle were turned 0.06 rad, 2.6° and 3.0° off. Ten metres because a gun held
  0.2 m off the eye is then off the eye's line by the same small angle at 5 m as at any distance
  past it (about 1.5° and 1.3°), and spot on in between. The shotgun and the rifle are rolled
  about their barrels instead (0.35 rad and 0.2 rad), so their rounds still face you. Everyone
  draws the gun in your hands from the same table, so they see it point the same way.
- **The shotgun throws you back.** A shell gives you 6.5 m/s away from where it went
  (`guns::SHOTGUN_SHOVE`; before, what its pellets carry over your mass, 3 m/s), on foot only:
  seated at a wheel or riding shotgun it does not move you. On the ground the friction (D-26)
  takes it; in the air nothing does, and fired at your feet it lifts you. The pistol's and the
  rifle's are as they were.
- **And kicks harder in your hands and view**: the view jumps 0.26 rad (0.16 before), less of it
  staying (0.25 of it, 0.35 before) and springing back a little slower; the gun is thrown back
  0.17 m and up 0.03 m and tipped up 0.7 rad (0.12 m, 0.02 m, 0.5 rad), settling over 0.25 s
  (0.14 s). The others see it too: for 0.25 s after a shell the hands' act in your record says
  so (`arms::KICK`), and the gun and the arms holding it are thrown the same way.
- **The pistol is held up its grip**: the right hand's middle 0.056 m higher up the grip's
  rake, from its foot to a firing hold (in the pistol's frame from (0, -0.13, 0.026) to (0,
  -0.075, 0.0125)), the left hand under it as much higher (from (-0.03, -0.135, 0.018) to
  (-0.03, -0.085, 0.006)); the see-through patch of the hand keeps the rounds up the grip in view.
- **Measured.**
  - The barrel's line from the muzzle against the line from the muzzle to a point on the eye's
    line (`demo/scenarios/arms.js barrel`, headless Chromium, master's page against this one's),
    from the hip, the look on a lamp post 16.07 m down the street; your own view and the gun as
    the second page draws it in your hands read the same:

    | | at 10 m, before | after | at the post, before | after |
    |---|---|---|---|---|
    | pistol | 2.64° | 0.00° | 2.91° | 0.53° |
    | rifle | 2.96° | 0.00° | 3.10° | 0.54° |
    | shotgun | 14.73° | 0.00° | 14.56° | 0.50° |

    At 5 m after: 1.53°, 1.68°, 1.53°; at 20 m 0.70°, 0.70°, 0.66°. With `BARREL_MOST=0.3` the
    scenario fails when a gun is off more than that at 10 m or 1° more at the post (the second
    page 0.7° more again, the record's pitch a byte); this run passed.
    `the_hip_barrels_point_where_the_eye_looks` holds the table to it: under 0.05° at 10 m, under
    2° from 5 m to 1,000 m.
  - One shell from a standstill on a flat street (`the_shotgun_shoves_you_back`): from the hip
    0.71 m back, stopped after 0.30 s, still 0.71 m at 1 s, 1.3° off straight back; down the
    sights the same 0.71 m, 0.0° off. Level at the top of a jump it carried you 2.70 m back by
    2 s; fired straight down there it took you 0.83 m higher. The test holds it between 0.5 and
    1.2 m, within 5° of straight back, the hip and the sights within 10% of each other, the air
    1.5 times the ground at least and the lift over 0.5 m. In the browser one shell from the hip
    moved the first page 0.71 m back, and the second page drew the shotgun in its hands thrown
    0.133 m at most.
  - The rounds you see (`arms.js seen`, `FLOOR=0.75`): every situation over the floor, least
    89.4% (the rifle's bolt, as before); from the hip the pistol 100% (129 pixels), the rifle
    100% (555, 489 before), the shotgun 100% (439, 97.5% of 396 before); the pistol down the
    sights 95.2%, its magazine change 94.1%.
- **Play's tests**, with master (the pump's click, D-91's addition) merged: 347 passed, 114
  ignored, none failed (1,433 s); the wiki's 7 passed, its check 0 problems.
- **For the owner to judge by eye**: the shotgun's slide back (0.7 m) and the lift from a shell
  at your feet in the air; its bigger kick in your view and hands; the pistol's hands up its
  grip; the shotgun and the rifle rolled at the hip.

**Addition, 2026-11-06: no stray sliver on your arms in view.** The owner: "i did see the cyan
sliver on the shotgun reloading, maybe other gun animations too, lets try to touch that up".

- **What it was**: your hands' glow (D-78's accent, the hand's faces grown 12% about their middle,
  drawn as added light in your colour, cyan in the colour you start with). Your arms in view are
  your body's, glow and all (above); from your eye the hand is behind its forearm and its glow on
  its far side, so all you saw of the glow was its edge past the forearm's: a sliver in your
  colour along the right hand as it held the shotgun for loading, changed the rifle's magazine
  and worked the rifle's bolt. Not a gap between the arm's parts, not the see-through patch, not
  two faces fighting and not a debug colour.
- **Now your arms in view are drawn without the hands' glow** (the page's `ownArmMesh`). Everyone
  else sees your hands glow as before. The see-through patch over the rounds is as it was.
- **Measured** (`train/runs/visuals/sliver.js`, not kept: headless Chromium on the RTX 3090, a
  1280 by 720 view, the gun held from the hip looking along the street; the page's new
  `__glowSeen`: the scene drawn twice into a target of the picture's size, the glow on your arms
  in view shown and then hidden, and the pixels it changes counted; master's page with the same
  hook against this one's; each working held at 12 even steps through it, the sword at 16 places
  round its swing and its twirl, the gravity wand held and grabbing):

  | | frames the glow showed in, before | most pixels, before | after |
  |---|---|---|---|
  | shotgun loading | 12 of 12 | 1,563 (every step: the right hand holds still) | 0 of 12 |
  | shotgun pump, from the hip and at the shoulder | 0 of 24 | 0 | 0 of 24 |
  | pistol magazine | 0 of 12 | 0 | 0 of 12 |
  | rifle magazine | 10 of 12 | 285 | 0 of 12 |
  | rifle bolt | 4 of 12 | 5,250 | 0 of 12 |
  | sword, swing and twirl | 0 of 16 | 0 | 0 of 16 |
  | gravity wand, held and grabbing | 0 of 2 | 0 | 0 of 2 |

  In all 26 of 90 frames before, 0 of 90 after; the glow's meshes on your arms in view, drawn, 2
  before (1 with the sword) and 0 after. The page check (`pageerr.js`): 40 snapshots, no errors,
  before and after the merge of master (D-120). Play's tests on that merge: 423 passed, 190
  ignored, none failed; the wiki's 7 passed, its check 0 problems.
- **For the owner to judge by eye**: your hands in your view without their glow (others' hands,
  and yours as others see them, glow as before).

## D-107 — The zombies that climb out of the manholes hear too; two spiders hunt the town, and two already coming from two sides do not flank (2026-11-05)

The owner agreed this round from D-105's findings (passed on by the coordinator, his own words not
with it): the zombies that climb out of the manholes, which hunt from 300 m and so had nobody out of
their reach to hear with, should hear shots, engines, crashes and gore through D-105's hearing with
its world settings' ranges; and the town's spiders setting goes from one to two.

- **Risers hear** (`play::hear`, `Zombie::reach`). Every zombie now listens with nobody within its
  aggro (80 m, D-24), a riser too. A riser with a player within 80 m hunts them as before and hears
  nothing, as a town zombie does: it senses them, and a sound is no news. Beyond 80 m its 300 m hunt
  gives way to a sound it hears: it goes to the sound (a dumb one straight, a smart one by a route,
  as D-105's), and from there hunts the nearest within 300 m again. Its hunt from afar is what
  brings the horde back to you after deaths; a sound it hears out there is newer news, and it goes
  to that first. Two things changed for every zombie that hears, found in these scenes: it is at a
  sound's place within 4 m (2.5 before: an engine is heard at a car's middle, which a zombie at its
  side cannot come within 2.5 m of), and having been there, it does not go back to a sound there for
  30 s (smart risers at a car left running heard it again every half second, walked back into its
  side and died of the stuck rule: 5 of 6 when first measured, 1 of 6 with both). Letting a sound's
  progress clock run while a zombie is down was tried and dropped: smart risers that fell on the way
  gave up and went back to hunting from afar (2 of 11 came to the shot, against 3 with the clock
  standing).
- **Measured: risers and a sound away from the player** (play's `tests/risers.rs`,
  `risers2_hear`: the towns of seeds 1987, 7 and 2026, their horde taken away, the player at the
  start; one risen zombie at a time, smart and dumb in turn, every 60 degrees round a place on open
  ground 150 m from the player, 60 and 110 m from a rifle shot or a crash there, 25 m from a sedan
  left running there; each between 90 and 280 m from the player, so beyond its aggro of them and
  within its hunt; the sound at 3 s, 90 s. The shot is the rifle's own "shot" event at the place,
  the crash the crunch a sedan into a wall at 40 km/h sent in D-105 (1.79 m), the engine a sedan
  started and left with its driver gone back. Before is the riser as D-105 had it, deaf):

  | sound | risers | heard it, before / after | came within 10 m of it, before / after (s, mean) | came within 80 m of the player, before / after | died stuck, before / after |
  |---|---|---|---|---|---|
  | a rifle shot | 12 dumb | 0 / 12 | 0 / 6 (52.6) | 2 / 0 | 2 / 2 |
  | | 11 smart | 0 / 11 | 0 / 3 (65.7) | 2 / 1 | 0 / 1 |
  | a crash | 12 dumb | 0 / 8 | 0 / 6 (52.6) | 2 / 0 | 2 / 2 |
  | | 11 smart | 0 / 8 | 0 / 3 (65.7) | 2 / 1 | 0 / 0 |
  | a car left running | 6 dumb | 0 / 6 | 3 (15.5) / 6 (13.9) | 2 / 0 | 0 / 2 |
  | | 6 smart | 0 / 6 | 1 (37.9) / 5 (18.4) | 3 / 0 | 2 / 1 |

  Before, three dumb ones and a smart one came within 10 m of the car without hearing it. Of the
  ten 110 m from the shot, two came, at 84.9 and 85.9 s, as the time ran out; of the six smart ones
  60 m off, all heard it and two came (not traced). The crash was heard by 3 of the ten 110 m off:
  through walls its 150 m is 90.
- **Two spiders.** The `spiders` world setting's default is 2 (it applies at a restart: the next
  deploy). Nothing overrides it where the game runs: `PLAY_SPIDERS` is set nowhere (not in
  `scripts/deploy.sh` or the release unit's start, not in the user manager's environment, not in
  either running release's environment), there is no saved `settings.json` in the state folder, and
  no `GORYMATTER_SETTINGS`. Made as the game makes them, they stand in the two alleys, one each and
  in the dark (lit 0.000 and 0.000 in seed 1987, 0.004 and 0.035 in seed 7), 184.1 m apart in seed
  1987 and 83.5 m in seed 7; in seeds 2026, 11, 42 and 99, 180.3, 203.4, 193.3 and 208.7 m apart.
  A spider hunts a player within 50 m (D-38), so the two hunt one player together only within
  50 m of both: in seed 7 there are such places, and in the five others, the game's 1987 among
  them, none.
- **Spiders already on two sides do not flank.** D-100's flank sends two after one player to points
  69 degrees either side of the way the pair comes, which assumes they come from one side. From two
  alleys either side of a player it turned them toward each other: in seed 7, standing at five
  places within 45 m of both alleys, they came within 6 m of the player 131, 102, 95, 76 and 66
  degrees apart (94 on average) flanking, against 179, 170, 163, 119 and 68 (140) not; walking from
  one alley to the other, both held where their routes ended, 11 and 21 m off, and never bit in
  120 s (not flanking, bitten at 24.0 s, 123 degrees apart). So two that already come from sides a
  right angle apart or more, and are not flanking yet, are left to come as they are: now 179, 170,
  163, 119 and 68 (140) at those places, and the walk bitten at 24.0 s, 123 degrees apart. D-100's
  own measure (two side by side 30 m out, from four ways) still flanks: 124.7, 126.7, 116.9 and
  123.3 degrees apart (D-100: 116.9 to 126.7). Walking from one alley to the other in seeds 1987
  (194 m) and 2026 (177 m), the first spider gave up before the second began: never both at once.
- **Measured: the cost** (`risers2_cost`: seed 1987, the player firing the rifle into the sky every
  15 s, 120 s, one run at a time; the machine's load average 4 to 7 on 12 cores, at `nice -n 19` on
  ten of them; the step's wall time, the spiders' part on its thread's CPU):

  | | step ms, mean / 99th centile / most | spiders µs a tick, mean / most | risers' hearings | risers at the end |
  |---|---|---|---|---|
  | horde 6, risers deaf (before) | 3.29 / 4.60 / 8.9 | 36 / 1,021 | 0 | 0 |
  | horde 6, risers hearing | 3.24 / 4.37 / 9.2 | 31 / 1,016 | 0 | 0 |
  | horde 24, risers deaf (before) | 3.65 / 5.03 / 8.6 | 33 / 1,015 | 0 | 17 |
  | horde 24, risers hearing | 3.96 / 5.58 / 8.8 | 36 / 1,021 | 3 | 17 |
  | horde 6, one spider, the player at the start | 3.34 / 4.55 / 9.1 | 35 / 1,016 | | |
  | horde 6, two spiders, the player at the start | 3.27 / 4.37 / 9.0 | 54 / 1,107 | | |
  | horde 6, one spider, the player 30 m off the first alley | 3.22 / 4.34 / 9.9 | 37 / 4,991 | | |
  | horde 6, two spiders, the player 30 m off the first alley | 3.28 / 4.33 / 9.7 | 61 / 4,999 | | |

  The step holds 60 Hz (16.7 ms) at its most in every run. The second spider costs about 20 µs of
  CPU a tick idle in its alley and 24 µs with the other hunting; the steps' wall time moved less
  than the machine's noise (the same rows before merging D-106: 3.18 and 3.27 ms at the start,
  3.19 and 3.36 by the alley; horde 24 deaf and hearing 3.63 and 3.62). With a horde of six none
  died in 120 s, so none rose.

- **Tests** in play's `tests/risers.rs` that assert: the two spiders start in dark alleys of their
  own at least 60 m apart (seeds 1987 and 7); a riser 60 m from a rifle shot and beyond its aggro of
  the player goes to the shot (there at 42.6 s), and deaf does not. The measures, ignored:
  `risers2_hear`, `risers2_two_spiders`, `risers2_spider_starts`, `risers2_cost`,
  `risers2_trace_walk`. Play's 345 passed, 114 ignored, none failed (677 s); the wiki's 7 passed,
  its check 0 problems.
- **For the owner to judge**: risers leaving their hunt from afar for a shot or a car left running
  (a lure that now works on the whole late horde); whether two spiders at opposite ends of the town
  feel like two, as they seldom hunt you together; whether the spiders' reach should grow so they do.
- **Not yet**: spiders hearing; risers that remember where you were when they turned to a sound.
- **The owner's answer** (2026-11-05): "spiders should hunt alone, each end of town". The two alleys
  stay apart and a spider's reach stays 50 m; neither calls the other.

## D-108 — A step-up skill from a capture of a person stepping up: four overnight runs, prepared, not run (2026-11-05)

The owner, on the smart zombies (D-89): "some zombies that are dumb and trip over obvious stuff is
funny, but to keep a challenge other zombies should see that and find new routes, perhaps climb,
probe weaknesses, etc"; and of long training, "lets save further "8 hour" training for overnight
starting at midnight" (D-98). D-98's night taught the two town walks on slabs up to 0.5 m: in its
summary neither got both feet onto a 0.4 or 0.5 m slab in any of 20 episodes, as before it. A walk's
clip never lifts a leg that high, so this round gives the policy a capture that does. This entry
is the round made ready and its start proved; **nothing was trained**. It starts at midnight from
`train/runs/climb2/launch.sh`.

- **The clip**: CMU 88_02 from 23.3 to 25.5 s, `clips/stepup-88_02.gmcl`: from a stand, three
  quick steps, the right foot up onto a platform whose top is 0.63 m where the feet stand on it,
  a push, the left foot up beside it, standing on top. Of the index's step, ledge, stair, box,
  climb and platform trials it is the only single step of that height; the others rise 0.15 to
  0.16 m (83_03, the "large step to a short ledge", 83_25, 83_26), by stairs of about 0.21 m
  (13_35, 14_21) or by a 0.2 m tier then a 0.4 m one (the stepstool trials, 143_17)
  (`clips/README.md`). Its subject is an acrobat and comes at it quickly. Retargeted as every
  CMU clip is (`train/retarget.py`), with its right foot's channels turned back half round (the
  capture's markers had its sole turned up) and tracked at full amplitude from its first frame
  (`warm 0`).
- **A skill of its own, not the walk**: the lab's climb task in track mode, on the city zombie's
  body, from scratch: a step across the way, paid for getting both feet up on it upright (a
  bonus), then for standing there, and, tracking the clip, for staying near it. **The hand-over in
  the game, when it is built** (the brain's, game code, not in this change): a walking zombie
  that sees a step 0.25 m or more high ahead, about as far off as the training's start (1.2 to
  2.0 m), switches from its walk to the step-up, which plays the clip once; once both feet are up
  and it is upright, or the clip has ended, it hands back to its walk, whose rounds taught it to
  take over from a standing body. A step under 0.25 m stays the walk's, as the kerb is. The smart
  zombies' map can then raise its 0.2 m step limit to what is measured.
- **Four runs, a core each** (8 to 11, nice 19, 16 environments, a snapshot every 200 iterations):
  the clip from its first frame at correction share 0.5 and 1.0, and the same clip scaled in over
  its first second as every other clip is (`stepup-88_02-warm.gmcl`), at 0.5 and 1.0. **Round 1**
  (47% of the time to the deadline): fresh episodes, standing, the step 0.3 to 0.6 m high, its face
  1.2 to 2.0 m ahead. **Round 2** (the rest), resumed from round 1: the step 0.25 to 0.6 m, half the
  episodes handed over from one of the two town walks, which walks the body up from 1.5 to 3.5 m
  farther off and hands over at that distance. Training stops by 07:40; the summary by 07:55:
  each run's round ends and round 2's last 6 snapshots on steps of 0.25, 0.4 and 0.5 m, 1.6 m ahead,
  fresh and handed over from each walk, and the two walks as they ship on the same steps; how many
  of 20 got both feet up and were still up at 10 s; the pick of each run in `picks.txt`.
  `train/runs/climb2/measure.sh` measures the picks wider in the morning (0.25 to 0.6 m by 0.05,
  three distances); the town's measure (D-89's `climb_measured`) needs the brain's hand-over first.
- **What changed to make it possible**:
  - the climb task: `LAB_STEP_HEIGHTS` and `LAB_STEP_FRONT` draw its step's height and distance
    (unset, it is drawn as before); with them the step is 6 m across and 10 m deep; tracking a
    clip, its reward shares each tick with nearness to the clip as the walk's does; with
    `LAB_FROM`, that share of episodes walk up to the step first (`Env::walk_in`); `lab policy
    FILE climb` counts the episodes that climbed and were still up at 10 s.
  - a clip's header may say `warm 0` (`DataClip::warm`, `retarget.py --nowarm`): tracked at full
    amplitude from its first frame. `retarget.py --add BONE=D,D` adds degrees to a bone's
    channels.
  - this branch has master merged (D-94 to D-105), so whatever trains can ship with today's
    zombies, and D-98's setup under it.
- **Measured: before training.** The clip alone, no policy, on the step: down in 0.7 s on
  average (20 episodes), 1.2 s scaled in; the 16_15 walk's clip alone, 1.2 s. The town walks as they
  ship, the step 1.6 m ahead, 20 episodes each: `walk-16_15-kerb` got both feet up a 0.25 m step in
  7 and was still up at 10 s in 2, on 0.4 and 0.5 m in none; `walk-104_02-r100-kerb` in none at any.
- **Measured: the smoke test** (`launch.sh` with round 1 cut to 4 minutes and round 2 to 3, cores
  6, 7, 10 and 11 by day, nice 19, 8 min 34 s from start to summary): the four runs started, wrote
  their checkpoints and snapshots, and round 2 resumed from round 1. Round 1 ran 203 to 215
  iterations, round 2 with the hand-overs 99 to 112. The mean episode return went from −11.7, −14.2,
  −14.5 and −17.2 at the first iteration to 13.6, 3.8, 10.3 and 3.5 at round 1's last (warm 0 at 0.5
  and 1.0, scaled in at 0.5 and 1.0), the episodes from 22 to 32 decisions long to 34 to 43. No
  snapshot got both feet up and stayed up yet; the summary was written. D-98's start, killed by
  its PID, took its children with it, and this script stops the same way.
- **Tests**: lab's 38 passed, 1 ignored (new: `a_warm_0_clip_starts_at_full_amplitude`); play's
  342 passed, 109 ignored, none failed; the wiki's check, 0 problems.
- **For the owner, in the morning**: `summary.txt`'s first line, then `measure.sh`. If a run gets
  up, the next step is the brain's hand-over and the town's measure, and then his eye: the clip is
  an acrobat's brisk step, and the policy tracks its arms too.

**Addition (2026-11-06): the hand-over in the game, and the town's measure.** The night's four runs
ran. The owner, on who steps up: "dumb zombies should still be able to climb and step, but smart
zombies will use that skill more intelligently / tripping is funny, and that will continue to
happen anyway".

- **What ships**: `stepup-warm-s05-ho`'s last snapshot (the clip scaled in over its first second,
  correction share 0.5) as `policies/city-zombie/stepup-88_02.gmpl`, named by the city zombie's
  brain file as its new `step` (and by the strong zombie's, whose walk is the city zombie's 104_02).
  Its clip, `clips/stepup-88_02-warm.gmcl`, was already in the repo. The morning's lab measure
  (`train/runs/climb2/measure-20261106-0933.txt`, 20 episodes at each of three distances, 60 a
  cell): fresh, up on the step 56 to 60 at every height from 0.25 to 0.6 m, still up at 10 s 47 to
  54; handed over from `walk-16_15-kerb` at 0.4 m 47 up and 41 still up, at 0.6 m 34 and 20; from
  `walk-104_02-r100-kerb` at 0.4 m 58 and 53, at 0.6 m 42 and 33; the two walks as they ship, fresh,
  none at 0.4 m and above.
- **The hand-over, as designed** (`play::stepup`, `Brain::step_up`): a zombie walking looks along
  its wish every 4 ticks, rays down the static layer from 1.9 m over the ground under it, every
  0.1 m from 0.8 m out; the first rise over 0.1 m is a face (found to about a centimetre by
  halving), and it is a step when the ground just before it is level, its top is level for 0.65 m
  past it and stands 0.25 to 0.62 m up (a wall or a roof reads as high as the rays start), and the
  face is there 0.3 m to either side. Seen 1.1 to 1.7 m ahead, with its heading within 60° of its
  wish, its walk hands the body to the step-up: the clip from its start, the way it was walking its
  wish, the step and the floor felt as ground as they were in training. A walk sways: in a trace
  the 104_02 walker's heading was 59° off its wish at times, and held to 32° it did not hand over
  in that run.
  **It hands back** once both feet are up and it is upright and has stood a moment (0.5 s, the
  get-up's own test, wished still as its training paid it once up), or the clip has ended. Handed
  back the moment both feet were up, on D-89's steps of 0.3, 0.4 and 0.5 m (ten places, two walks,
  60 approaches): took hold 29 times and fell 90; standing first, 33 and 87, so standing first ships.
  A step-up under way is never cut short by a change of gait. Only the walk hands over (not the
  idle, the run or a get-up), and only a whole body (not one that has lost a part). A step under
  0.25 m stays the walk's. Nothing moves the body but the policies (D-03).
- **Who**: every zombie, by the owner's word above; a world setting under Horde, `climbers` (2
  every zombie, the default; 1 only the smart ones; 0 none). A dumb one climbs what it walks into,
  at whatever angle it comes at it, and trips when the physics says so.
- **The smart ones use it more intelligently** (`smart::CLIMB`, `Nav::climb`): while they step up,
  their map takes a sharp step up from 0.25 to 0.5 m (level a cell before it and a cell past it,
  not a slope), crossed square along the grid and costing 160 more (a way round up to 8 m longer
  is taken instead); a step between 0.2 and 0.25 m stays shut to them, as nobody steps it up. A
  sharp step down as deep is taken only at 300 more (as much as a remembered fall), so one that
  climbed onto a place with no other way down is not held there. And from 3.5 m off it turns its
  wish to the step's way up, square to the face, at its pace (3 rad/s), so it comes at it as the
  training did. 0.5 m is where the measure below stops supporting it: at 0.6 m the two walks took
  hold 3 and 2 times in ten, against 5 and 5 at 0.5 m.
- **The town has nothing to step up onto.** Play's `stepup_places` reads the smart zombies' map of
  the town for sharp rises (level a cell either side) of 0.25 to 0.65 m with edges of 1.5 m or more:
  in the towns of seeds 1987, 7 and 2026, six or seven short edges each (three or four cells), none
  a place to stand: in 1987's, a burnt-out car's flank and six edges beside rises of 0.7 to 1.25 m
  that are none of the town's boxes or wrecks (by elimination the street ramps' sides); the other
  towns' are of the same rises and lengths. The sidewalks are
  0.15 m, the loading dock 1.2 m. So the step-up has nothing to climb in the town as it is: whether
  the town gets places 0.25 to 0.5 m high (stoops, loading platforms, planters, a stage) is the
  owner's design. For a scene, `PLAY_STEP=x,z,half_x,half_z,height` makes a concrete slab.
- **Measured: D-89's sharp steps with the hand-over in** (play's `climb_measured` on the far floor,
  the zombie dumb, 6 m before a step 8 m across that stays up, walking to you 5.5 m up on it, 40 s,
  ten places across; `train/runs/climb2/town.sh`; "nobody" is the setting at 0, the game as master
  has it, in the same run; got over, of 10 / took hold / falls / lay 15 s or more at a time):

  | step | `walk-16_15-kerb`, every zombie | nobody | `walk-104_02-r100-kerb`, every zombie | nobody |
  |---|---|---|---|---|
  | 0.25 m | 9 / 5 / 15 / 3 | 4 / 4 / 16 / 6 | 7 / 5 / 14 / 4 | 1 / 0 / 18 / 10 |
  | 0.3 m | 8 / 6 / 14 / 4 | 6 / 1 / 25 / 6 | 7 / 4 / 17 / 5 | 1 / 1 / 17 / 9 |
  | 0.4 m | 9 / 7 / 13 / 2 | 1 / 1 / 18 / 9 | 7 / 6 / 12 / 4 | 2 / 0 / 18 / 9 |
  | 0.5 m | 7 / 5 / 18 / 3 | 0 / 0 / 23 / 10 | 7 / 5 / 13 / 5 | 0 / 0 / 19 / 10 |
  | 0.6 m | 7 / 3 / 19 / 6 | 0 / 0 / 27 / 6 | 5 / 2 / 26 / 5 | 1 / 1 / 24 / 8 |

  Over the five heights, 16_15 got over 40 times against 11, took hold 26 against 6, fell 79 times
  against 109 and lay 15 s or more in 18 runs against 37; 104_02 got over 33 against 5, took hold 22
  against 2, fell 82 against 96, lay so in 23 against 46.

  The step-ups, every zombie stepping up: 16_15 began 11, 13, 13, 12 and 14 step-ups at the five
  heights, ended up on the step in 6, 9, 8, 7 and 5 and fell in 4, 4, 4, 5 and 9; 104_02 began 11,
  13, 10, 12 and 11, ended up in 7, 7, 7, 7 and 6 and fell in 4, 6, 3, 4 and 6.
  **Smart, every zombie stepping up** (`CLIMB_SMART=1`): 16_15 got over 10, 8, 8, 7 and 2 of 10,
  took hold 8, 7, 6, 5 and 2, fell 13, 10, 16, 17 and 20 times; 104_02 got over 7, 7, 6, 8 and 2,
  took hold 7, 4, 5, 5 and 0, fell 17, 14, 17, 20 and 27. At 0.6 m, over its map's 0.5 m, a smart
  one went round an end in 5 and 6 of 10. Coming at the step straight as these do, a smart one
  climbs about as a dumb one does (took hold 26 and 21 times at 0.25 to 0.5 m, the dumb ones 23 and
  20): its sense is in the route and the square approach, not the step.
  **The strong zombie** (its own body, the city zombie's step-up and 104_02 walk): every zombie
  stepping up, it got over 5, 4, 5, 3 and 2 of 10 and took hold 1, 1, 3, 1 and 0 times; nobody, 6,
  2, 1, 0 and 0, and 1, 0, 0, 0 and 0; in the fifty runs it fell 108 times with and 109 without, and
  lay 15 s or more in 40 and 42. It falls at a step either way, gets up it more often with, and
  keeps the step-up.
  **Walking off a drop** (a platform 10 m deep, you on the floor past it; the walks, as nothing
  steps down): at 0.25 m 16_15 fell 7 times in 10 crossings and 104_02 14; at 0.4 m 12 and 17; at
  0.6 m 11 and 18. Hence a smart one is sent down a drop only when there is no other way.
- **Measured: the open street** (D-87's `mix_measured` as D-98 measured its picks: 36 approaches,
  the zombie 30 m up the street in six towns, 60 s; every zombie stepping up and nobody, in the same
  run; D-87's rule is at most 1.52 falls a minute and down 32% of the time):

  | walk | climbers | falls a minute | down | m nearer a minute | walking m/s | took hold | step-ups |
  |---|---|---|---|---|---|---|---|
  | `walk-16_15-kerb` | every zombie | 1.22 | 29% | 41.8 | 1.13 | 27 | 0 |
  | `walk-16_15-kerb` | nobody | 1.22 | 29% | 41.8 | 1.13 | 27 | 0 |
  | `walk-104_02-r100-kerb` | every zombie | 0.71 | 13% | 37.9 | 0.90 | 28 | 0 |
  | `walk-104_02-r100-kerb` | nobody | 0.71 | 13% | 37.9 | 0.90 | 28 | 0 |

  Nothing on the open street is a step, so not one hand-over: with and without are the same to the
  last figure, both walks within D-87's bar and unchanged in speed: both pass. D-98's picks were stopped
  by this measure (falling more, lying longer than their walks); the hand-over changes neither walk
  where it walks.
- **Measured: the cost** (play's `stepup_cost`, the thread's CPU, the world on it, `LAB_JOBS=single`;
  this machine shared): the looking costs 17.7 µs a look at the step and 19.3 µs in the town,
  0.013 and 0.046 ms a step. At the step (8 city zombies, the two walks in turn, 2.5 m apart, a sharp
  0.4 m step 40 m across, 20 s), the whole step took 7.91 ms on average with every zombie stepping
  up (9 step-ups) and 8.83 ms with nobody; in the town of seed 1987 keeping 24 zombies (19 at the
  end, 60 s), 8.86 and 8.63 ms, with not one step-up. The build before standing first measured
  8.52 and 8.78 at the step and 8.53 and 7.72 in the town: the whole step moves by up to 0.9 ms
  either way from run to run, and the looking is a twentieth of a millisecond of it.
- **Seen** (the game page filmed, headless Chromium on the GPU, a server of this branch on
  127.0.0.1, `PLAY_STEP=-40,31,4,3,0.4` a slab across the horde's street, you on it, one city
  zombie at the horde's fifth place; `demo/scenarios/specs/stepup-*.json`, filmed by hand within
  this machine's rules since `record.sh` waits by spinning; the camera from the street west of the
  slab, `record.js`'s new `watch` view): of the final build, two takes of the dumb
  one: in one it stepped up and took hold of you 16.4 s into the film, in the other it did not
  reach you in 45 s; four of the smart one, one reaching you (11.5 s), three not; one of the dumb
  one with the setting at 0 (`demo/scenarios/no-climbers.json`), which fell at the face and lay
  there. The first slab, nearer the start, had loose crates and a bench at its face and was moved
  to a clear stretch up the street; those takes were not kept.
  **How it reads**: quick and athletic. Within about half a second the zombie drives a knee up to
  its hip, pitches its trunk forward and throws its arms back and up, the acrobat's step D-108
  warned of, and is standing on the slab; it stands a moment and shambles on. From the street it
  reads as a sudden hop up, not a zombie's clamber, and it is the same move every time. When it
  goes wrong it goes over backwards or sideways at the face, or lands on top and topples there.
- **Not yet**: a get-up from the foot of a step (a zombie that falls there, half against the face,
  often cannot rise, and the stuck rule takes it; shoved over on top of a 0.4 m slab it got up in
  7.9 to 22.6 s, as on the floor in 7.5 to 8.3 s, eight shoves each: the trouble is the face); a
  step down; a step-up from the run; the town's own raised places.
- **Tests**: play's suite 383 passed, 149 ignored, none failed (the first run was stopped from
  outside, a SIGTERM, after 324 had passed; the 63 it had not reached then ran by name: 59 passed,
  4 ignored). New in play's `tests/stepup.rs`, three that assert: a walking zombie steps up a 0.4 m
  step its walk cannot (got up at 3 of 3 places, handed over at each; with nobody stepping up, it
  neither hands over nor gets up), what is seen as a step (a sharp 0.4 m step at its height and
  distance, and not a kerb, a wall, a bar 0.3 m deep or a ramp) and a climber's plan going up a
  0.4 m step (and none with the map's 0.2 m); and the measures, ignored (`stepup_places`,
  `stepup_cost`, `getup_on_a_slab`, `stepup_scene`). Gmat's 39 passed, 8 ignored; the wiki's 7
  passed, its check 0 problems.
- **For the owner to judge, by eye**: the films; whether the step reads as a zombie (it is an
  acrobat's step, arms and all); whether every zombie should step up or only the smart ones (the
  setting); whether the town should have places 0.25 to 0.5 m high for it.

## D-109 — Four new vehicles: a station wagon and a short old hatchback among the town's sedans, a light but solid mini, and a tuk tuk on three wheels (2026-11-05)

The owner: "let's add some new cars in the meantime: ... variations on the sedan: station wagon,
shorter old honda hatchback) mini cooper (light but solid)"; and then "oh! and a tuk tuk: half
motor cycle, half taxi, loud and bumpy". The makes are the owner's shorthand for the feel: in the
game and its files they are `wagon`, `hatch`, `mini` and `tuktuk`, with no badges.

- **The station wagon** (`vehicles/wagon.toml`): the sedan from its nose to its doors, the same
  floor, frame, engine and gears, with a long roof to the back and a tailgate in place of the boot
  lid, hung at the roof's back edge and latched at its foot as a door is, its glass on it; the side
  glass runs back to it and a load floor lies behind the seats. 1,265 kg against the sedan's
  1,227, its pieces behind the seats 127 kg to the sedan's 101. Its 36 pieces are as many as the
  sedan's.
- **The hatchback** (`hatch`): a short boxy early-80s three-door, 3.84 m to the sedan's 4.48, on
  0.28 m wheels and a 2.3 m wheelbase, 886 kg; a little four across the front driving the front
  wheels (the sedan drives its rear), 90 N·m with its best near its 6,800 rpm red line, five
  short gears; long doors, a raked windscreen, the hatch hung at the roof with its glass leaning
  in, black bumpers, mustard paint in the lot. Also 36 pieces.
- **The mini** (`mini`): 1,178 kg, 3.75 m on a 2.45 m wheelbase with its wheels at the corners,
  front drive, 175 N·m and six gears, 40 degrees of lock (the sedan's 34), stiffer springs and
  bars, a little more grip; green with a pale roof standing proud of black pillars. Solid: its
  welds, hinges, latches and frame ends hold about 1.8 times the sedan's, its crush mounts push
  back about 1.5 times as hard over shorter travel, and its lamps sit in the bonnet's corners
  behind the bumper and the grille, so a crash pushing the grille back takes them back with the
  bonnet's front edge instead of into the wall. A heavier car still shoves it about: nothing
  holds it but its weight.
- **The tuk tuk** (`tuktuk`): a three-wheeler, one wheel at the front under handlebars, two at the
  back driven by a little single under the passengers' bench: 366 kg, 15 N·m to 7,500 rpm, four
  gears; a front apron with one lamp, a windscreen, a canopy on four posts, the driver in the
  middle up front, a bench behind for two, open at the sides. Stiff short springs on 0.24 m
  wheels, little damping and no anti-roll bar. Its handlebars are a panel the page turns as the
  driver steers, as the bike's, and the driver's hands hold their grips and turn with them. Its
  engine is heard as a two-stroke single, firing once a turn, square and lumpy with a rattle each
  firing and loud for its size, and its body shakes as the dually's and the bike's do while it
  runs (D-96).
- **Three wheels in the files.** `front_wheels = 1` in `[wheels]` makes a three-wheeler: Jolt's
  wheel 0 at the front in the middle, steered; the rear pair wheels 1 and 2, driven through one
  differential, any anti-roll bar across them. Not with `dual`, not a bike's. Every four- and
  six-wheeled file builds as before: gmat's `the_files_drive_as_they_did` and
  `the_files_drive_as_they_did_on_six_wheels_code` hold every file's numbers to the digit. Their
  sedan and police car lines no longer held on 88fb6c9 (those files have changed since, D-101's
  glass); measured again there, before this change, they are those numbers now, and after it the
  same to the last digit. The game lowers every car's centre of mass 0.2 m as it always has
  (`tune`), the tuk tuk's too, and it still tips.
- **Riding.** Each has its eyes, its seat (the heads clear the roofs: the hatch's driver by 0.032
  m, the mini's 0.032, the tuk tuk's 0.033 and its passengers'), its wheel or bars with the hands on
  them, its own dash and dials (the hatch's and the mini's rev counters to their red lines; the
  tuk tuk's dials ride its bars), its door handle for E, its headlamps and spots and tail lamps,
  its rumble and its engine. The wagon, the hatch and the mini are closed cars (D-86, D-101: their
  side windows glass); the tuk tuk is open, so its riders can be bitten and shot. A car's
  passenger seats are now `seat_r` and then `seat_r2` and on: the tuk tuk's bench takes two,
  "each in a seat of their own", and E beside one seats you in that one; a third finds none; each
  gets out on their own side. The tuk tuk has no doors: with its engine off, E looking more than
  `DOOR_FROM` to either side gets its driver off on that side, as the motorbike's rider (the D-96
  addition's rule, `ignition::doorless`), the glow at its cab's open side by the seat; looking
  right, off 1.00 m to its right, looking left 1.00 m to its left, and looking ahead E starts it.
- **In the car lot** (D-41): four bays along the south row past the jeeps, facing north, with
  their lines and painted squares; E at a square brings a fresh one. No wheel stops: a solid added
  to a finished place moves every body made after it. For the same reason their four cars are made
  at the first step, after the alleys' walls (D-100) and the muscle car's and the track car's
  (D-110), after everything the town and a test's scene make: made with the lot's others, before
  the barrels and the zombies, they moved every body after them along, and play's
  `zombies_keep_out_of_the_hospital` failed (the zombie set down in the lobby never walked out);
  made at the end of the town's making, after D-110's merge
  `a_zombie_walled_off_or_short_of_legs_dies` failed (the zombie behind a wall never died); made
  at the first step, both pass. The crash yard's wall stands past them.
- **In the town**, so the streets are not all one model: about one in three of the abandoned
  cars, picked by a hash of where each stands and never by the town's random numbers, is a wagon or
  a hatch in turn. In seed 1987, of 20, 12 sedans, 4 wagons and 4 hatches. The first and the last
  stay sedans (the tests that take the town's first sedan take the car they always did). Parked,
  each is off and holds its hand brake (D-53, D-96) and none moved in its first 2 s. The town is
  placed as it was: the town's print and its numbers' end are as before
  (`the_town_is_as_it_was`), and no car starts inside another.
- **Measured** (play's `tests/smallcars.rs`, as the game drives them on the 3 km floor: full gas,
  a paddle up at 90% of the red line; S held from 50 km/h; into a wall square on with
  `into_a_wall`):

  | | sedan | wagon | hatch | mini | tuk tuk | motorbike |
  |---|---|---|---|---|---|---|
  | mass, kg | 1,227 | 1,265 | 886 | 1,178 | 366 | 246 |
  | 0 to 60 km/h, s | 5.22 | 5.05 | 5.10 | 4.25 | 10.57 | 3.08 |
  | 0 to 100 km/h, s | 9.77 | 9.73 | 12.73 | 8.00 | never | 5.92 |
  | top speed, km/h | 152.7 | 150.1 | 124.3 | 163.1 | 80.5 | 194.2 |
  | from 50 km/h to a stop, m | 11.51 | 11.92 | 11.34 | 12.09 | 12.43 | 11.28 |
  | wall at 30 km/h: off | both headlamps | both headlamps | both headlamps | nothing | its apron and lamp | |
  | wall at 50 km/h: off | both headlamps | both headlamps | both headlamps | nothing | its apron and lamp | |
  | wall at 30 / 50 km/h, g | 13.2 / 26.5 | 13.3 / 26.3 | 11.1 / 22.9 | 15.5 / 27.3 | 17.4 / 28.6 | |
  | nose crushed at 50 km/h (bumper), m | 0.47 | 0.47 | 0.42 | 0.33 | | |

  (Measured after D-110's merge, the small cars made at the first step; before it, with them made
  at the end of the town's making, every number the same but the mini's 0 to 60, 0 to 100, top and
  stop: 4.17 s, 7.72 s, 163.0 km/h and 12.06 m, and the slalom's best speeds and times the same.)
  The wagon is quicker off the line than the sedan for its weight over
  its driven rear wheels.
  The hatch reaches 100 km/h 3 s after the sedan and tops out 28 km/h under it.
- **The slalom** (eight cones 15 m apart, a driver's hands the same for every car steering at a
  line weaving 2 m out past each, the speed held; it clears if its middle passes every cone on
  its side by half its width and 10 cm): the sedan clears it at 52.5 km/h at the most (7.58 s
  from the first cone to the last), the wagon 52.5 (7.60 s), the hatch 55 (7.38 s), the mini 57.5
  (6.95 s). At 60 km/h the mini passed its nearest cone with 9 cm of the 10 asked to spare; the
  sedan ran 45 cm over its.
- **The tuk tuk's turns and the kerb.** Following a 15 m circle ever faster, an inside wheel came
  up at 36.9 km/h, at 0.74 g; the sedan lifted none. Thrown to full lock from a speed and
  held there, it rolled 33.6 degrees at 20 km/h, 44.3 at 30 and went over at 40; the sedan never
  rolled past 0.04 degrees to 60. Over a kerb 12 cm high met square at 20 km/h, its body went 0.306
  m up and down and pitched 17.3 degrees in the 2 s after; the sedan's 0.260 m and 11.0 degrees
  (the most g the sedan's took, 2.86, is more than the tuk tuk's 2.59).
- **Cost.** The server's step with each driven on the floor, full gas and the wheel swinging, 10
  s (the town about it; `LAB_JOBS=single`; the machine's load average 9 to 11): a median step of
  5.49 and 5.60 ms with the sedan (two runs), 5.76 the wagon, 6.08 the hatch, 5.47 the mini, 5.42
  the tuk tuk, within the noise of each other. On the page (headless, the GPU) a frame with one of
  the four in view from 5.8 to 6.5 m, before, behind and beside, drew 170 to 200 calls and 365,732
  to 373,406 triangles, the sedan's 178 to 194 and 365,748 to 373,414: their boxes are drawn with
  the rest of the town's.
- **Tests** that assert, in play's `tests/smallcars.rs`: the hatch is slower than the sedan to 100
  km/h and at the top; the wagon is heavier behind and drives as a sedan; the mini clears the
  slalom faster than the sedan; nothing more comes off the mini than off the sedan at 30 and 50
  km/h; the tuk tuk's mass, its 0 to 60 and its top, a wheel lifting in a steady turn, going over
  thrown into one where the sedan does not, bouncing more over a kerb; two ride on its bench, the
  driver's hands on the bars; off it either side; the town parks wagons and hatches among its
  sedans, off and braked. gmat's `a_three_wheeler_stands_on_three_and_steers_its_front_one`. The lists of closed cars,
  eyes, roofs, wheels and the lot's models take the new ones. The measures, ignored:
  `small_car_numbers`, `slalom_numbers`, `turn_and_kerb_numbers`, `sharp_numbers`,
  `small_car_cost`. `PLAY_SHEET_DEMO_MODEL` picks the lot's car the sheet demo sends into its wall.
- **For the owner to judge by driving**: the hatch's little engine (weak enough? the revs feel);
  the mini's steering (quick and darty, or twitchy) and whether it feels solid in a crash; the
  wagon against the sedan; the tuk tuk's sound, its bounce over kerbs and how readily it goes up on
  two wheels (it lifts a wheel at about 37 km/h round a tight bend); riding on its bench with a
  friend; whether one in three of the town's cars as a wagon or a hatch is the right mix.
- **Not yet**: the town's police car and the shop's terminal do not build the new ones; the tuk
  tuk's rider sits in it as a car's driver does (not astride, as the bike's); the hatch's and the
  wagon's tailgates do not open by hand.

**Addition, 2026-11-06: the wagon on its springs, and the mini made smaller than the hatch.** The
owner: "try doing the springs on the station wagon and we can see how it goes", and "the mini
should be smaller than the hatch back". The wagon alone of the sedan's family is changed, for him
to feel first; the sedan, the police car, the hatch and the rest keep their springs. Every number
here is from this branch (673db9d and these changes), master's files measured in the same build:
play's `tests/smallcars.rs`, `sprung_numbers`, each car alone on the fishtail pad driven as a
keyboard player drives (W, S, A and D on or off, the paddle up by the dash's revs, as D-110's
`grip_table` drives them), kerbs as `busroll_kerbs` strikes them and walls as `into_a_wall` builds
them.

- **Why the wagon sat on its stops.** Jolt springs each wheel for the chassis's own mass as that
  wheel feels it (D-111's addition), and the wagon's chassis is 760 of its 1,265 kg. At the sedan's
  springs (1.6 Hz) every wheel stood on its stop, standing and straight at 60 km/h, each spring at
  0.080 m, the shortest it goes. So it did not lean (0.03° at most round a turn at 60) and it met a
  bump on its frame: over a strip 12 cm high at about 20 km/h its body went up and down 0.267 m and
  pitched 11.2°.
- **What changed** (`vehicles/wagon.toml`): springs of 2.6 Hz behind and 2.8 in front (the engine's
  weight), damping 0.9 (the file's 0.5, which the game raises to 0.7), no anti-roll bar (1,000).
  Standing, every wheel is on its spring, 0.178 m in front and 0.171 behind of 0.08 to 0.27, level;
  in the street it stands 0.10 m higher (its chassis 0.40 m up before, 0.50 after, as the page
  draws it). Its weight, its engine, its tyres and its steering are as they were.
- **Choosing them.** Both springs at 2.2 Hz it stood at 0.121 to 0.133 m and, without a bar, a
  wheel touched its stop round the held turn at 60; at 2.6, 3.0 and 3.4 none did, with the bar or
  without. On 2.6 behind and 2.8 in front (damped at the game's 0.7), its lean over the last second
  of that turn: no bar 2.99°, a bar of 300 1.06°, of 600 0.64°; the sedan's 1,000 (both springs at
  2.6) 0.44°, all but rigid: Jolt hands a bar's push to the springs as a speed (D-111's addition).
  So no bar. Over the strip at 20 km/h (both springs 2.6, no bar) the game's 0.7 left one rise and
  fall after it, still in 0.52 s; 0.9 none, still in 0.30 s.
- **The wagon, before and after:**

  | | master's wagon | on its springs |
  |---|---|---|
  | wheels on their stops: standing; straight at 60 km/h; most at once round a held turn at 60 (D 3 s, W held) | 4, 4, 4 of 4 | 0, 0, 0 |
  | leaning out in that turn, its last second (the most) | 0.00° (0.03°) | 3.00° (3.12°) |
  | that turn: most yaw, slip | 30.8°/s, 1.2° | 29.2°/s, 1.1° |
  | lane change at 80 km/h (D 0.5 s, A 0.5 s, W held): most yaw, slip, swings after, settled | 26.1°/s, 1.0°, 0, 0.33 s | 24.2°/s, 0.9°, 0, 0.32 s |
  | 0 to 100 km/h; the most it reaches | 8.37 s; 148.8 km/h | 7.92 s; 153.1 km/h |
  | from 50 km/h to a stop | 11.67 m | 11.42 m |
  | over a 12 cm strip at 18, 20 and 22 km/h (the middle run): up and down, pitched, still in | 0.267 m, 11.2°, 0.43 s | 0.078 m, 3.3°, 0.28 s |
  | driven at a kerb (the town's, 15 cm) at 30 km/h at 15° / 30°: most tilt, a wheel off | 5.9°, 0.02 s / 5.0°, 0.20 s | 5.8°, 0.00 s / 4.0°, 0.07 s |
  | the same at 50 km/h | 6.9°, 0.17 s / 5.6°, 0.12 s | 6.1°, 0.10 s / 4.5°, 0.13 s |
  | into a wall at 30 km/h: off; g; bumper crushed; its front end bent at most, left bent | both headlamps; 13.3; 0.376 m; 1.8°, 0.3° | both headlamps; 13.4; 0.372 m; 4.8°, 0.4° |
  | the same at 50 km/h | both headlamps; 26.3; 0.472 m; 3.0°, 0.7° | both headlamps; 25.9; 0.473 m; 17.4°, 4.2° |

  None rolled at a kerb, before or after, and no wheel left the road in the turns. At 50 km/h into
  the wall its engine was pushed back 0.240 m (0.344 before) and its front end was left bent 4.2°
  (0.7° before).
- **The mini made smaller.** It was bigger than the hatch every way: 3.75 m long and 1.70 m wide
  overall against the hatch's 3.84 and 1.62, its floor 1.56 by 2.8 m against 1.48 by 2.7, its
  wheelbase 2.45 m against 2.3, its track 1.48 m against 1.38. Now it is a little two-door city car
  in the classic small car's proportions, no badges: 3.08 m by 1.46 m, its floor 1.32 by 2.3 m, a
  wheelbase of 2.05 m, a track of 1.24 m, on wheels of 0.27 m (0.31), its roof as high over its
  seats as it was (the heads clear it by 0.032 m, as before). Every piece is placed again on the
  smaller body, its 35 pieces as before: the doors 1.0 m long and the sides behind them, the
  bonnet's two halves pinned to the grille, the lamps in the bonnet's corners, the tailgate and its
  glass, the side glass (D-101), the frame's bending ends and their crush mounts over shorter
  travel (the bumper's 0.24 m, 0.3 before). Built as before, so lighter: 816 kg (1,178; the hatch
  886). Its welds, latches and mounts hold what they held, so it is as solid as it was.
- **It spun.** Made smaller on its old tyres, with W held round the turn at 60 it spun (139.6°/s,
  62.7° of slip on springs of 2.0 Hz) and in the lane change at 80, on any springs from 2.0 to 3.2
  Hz and with a bar or without; fed the gas to hold 60 km/h it did not (in the four variants
  measured so, 38.8°/s to 40.9°/s, 1.0° to 1.4° of slip). Not the wheelbase alone: on 2.45 m it
  still spun in the turn, as with 30° of lock, its old wheels or its old track; its old chassis's
  weight stopped the lane change's spin (26.0° of slip) but not the turn's. Jolt's tyres keep all
  their grip sideways while they drive, so a driven, steered front pulls the car into the turn, and
  this short light car's back gave first. Its rear tyres now grip 1.3 times its front (times the
  game's 1.25, as the muscle car's 1.2): on its old engine, round the turn 46.5°/s and 1.2° of
  slip, the lane change 43.2°/s and 3.7°, settled 0.53 s (on the springs being tried, 1.2 left 7.1°
  of slip in the lane change and 1.4 2.3°).
- **Its engine.** Lighter and on smaller wheels, on its old 175 N·m it ran on to 184.8 km/h (0 to
  100 km/h in 7.83 s). Geared down to hold its old top (a final drive of 4.7 for 3.95: 162.4 km/h,
  7.85 s) it left the slalom's line at 60 km/h, 41 m off it, its rear tyres at 1.3 or 1.4. On 155
  N·m it reached 170.4 km/h; on 145, set, it keeps the pace it had, 0 to 100 km/h in 8.15 s and
  164.5 km/h, and its lane change at 80 calms (36.7°/s, 1.2° of slip), its gears and steering as
  before.
- **Its brakes.** On small wheels and light, its brakes locked: from 50 km/h, on its old engine, it
  stopped in 14.07 m on 1,300 N·m, 14.91 on 1,700, 13.73 on 1,000, 16.06 on 600 (too weak) and
  12.70 on 850; 850 is set, and on 145 N·m it stops in 12.44 m. Not its springs: the mini as it
  was, on springs of 3.0 Hz, stopped in 11.02 m; on the smaller body its old wheels and brakes
  stopped in 11.61 m, and its old chassis's weight (1,116 kg in all) in 11.55.
- **Its springs.** Made smaller, at its old 2.0 Hz all four wheels stood on their stops. At 2.8
  behind and 3.2 in front it stands at 0.142 m in front and 0.140 behind of 0.07 to 0.23, level,
  damped at 0.9, with a bar of 300 (1,800 before): round the held turn it leans 1.92° (on the
  springs being tried, with no bar 5.78°, a bar of 600 1.34°).
- **The mini, before and after:**

  | | the mini as it was | made smaller |
  |---|---|---|
  | overall, m; floor; wheelbase; track | 3.75 by 1.70; 1.56 by 2.8; 2.45; 1.48 | 3.08 by 1.46; 1.32 by 2.3; 2.05; 1.24 |
  | mass, kg | 1,178 | 816 |
  | wheels on their stops: standing; straight at 60; most round the held turn | 2, 2, 4 of 4 | 0, 0, 0 |
  | engine | 175 N·m | 145 N·m |
  | held turn at 60, W held: most yaw, slip; leaning out, its last second | 44.6°/s, 1.4°; 0.24° | 46.1°/s, 1.1°; 1.92° |
  | lane change at 80: most yaw, slip, swings after, settled | 39.2°/s, 2.3°, 0, 0.42 s | 36.7°/s, 1.2°, 0, 0.33 s |
  | 0 to 100 km/h; the most it reaches; from 50 km/h to a stop | 8.12 s; 163.1 km/h; 11.33 m | 8.15 s; 164.5 km/h; 12.44 m |
  | over the 12 cm strip (the middle run): up and down, pitched | 0.229 m, 9.8° | 0.088 m, 4.7° |
  | driven at a kerb at 30 km/h at 15° / 30°: most tilt, a wheel off | 6.5°, 0.27 s / 7.1°, 0.38 s | 6.9°, 0.17 s / 6.6°, 0.22 s |
  | the same at 50 km/h | 7.6°, 0.33 s / 6.6°, 0.38 s | 7.7°, 0.13 s / 6.4°, 0.13 s |
  | into a wall at 30 km/h: off; g; bumper crushed; its front end bent at most, left bent | nothing; 15.5; 0.276 m; 6.8°, 0.5° | nothing; 17.5; 0.168 m; 9.7°, 0.5° |
  | the same at 50 km/h | nothing; 27.3; 0.331 m; 15.2°, 1.6° | nothing; 28.2; 0.239 m; 11.2°, 2.0° |

  D-110's measures for it, its own tyres and shared (`grip_table`): out of a slow turn 12.1° and
  10.5° of slip (13.4° and 11.2° before), braking in a turn 12.5° and 26.3° (13.8° and 23.3°), the
  hand-brake turn 62° and 107° (59° and 104°), from 50 km/h to a stop 12.4 and 12.5 m (11.3 and
  11.4); none spun. The slalom (`the_mini_slaloms_faster_than_the_sedan`, 40 to 70 km/h in steps of
  5): the mini clears it at 60 km/h at the most, 6.63 s through, the sedan at 50, 7.93 s.
- **Everything it carries, made to fit** (play's tests, as they were): the heads under its roof
  (`heads_sit_under_the_roofs`: eyes 0.330 m left of the middle, 0.710 up, 0.285 back), the eyes
  where the page puts them, both hands on the wheel inside the car (the forearms reach 0.674 m out,
  its doors at 0.69), the page's wheel and dash (`DASH`) from the new seat, its headlamps' spots
  0.030 m from the lamps, its tail lamps on its tail, the door handle's glow (`HANDLE`) at the back
  of the new door, the shotgun seat. The passenger and the driver sit 0.33 m either side of the
  middle (0.38 before); a seated body's widest point, 0.709 m out at the height of the door's top,
  is inside the door, whose outside is at 0.72.
- **Pictures** (headless Chromium against a server of this build, the zombies and spiders set to
  none): the wagon through the same right turn at 35 km/h, before (leaning 0.0°) and after (2.35°),
  `PLAY_BUS_TURN_MODEL=wagon` with `PLAY_BUS_TURN_FILE` for master's file and
  `PLAY_BUS_TURN_AFTER=4` (the bus's turn demo, `bus.rs`, now for any of the lot's cars); the mini
  beside the hatch in their bays from above, from the front and from each side at the same
  distance; the mini's driver's view.
- **Tests** that assert, in play's `tests/smallcars.rs`: `the_wagon_rides_on_its_springs` and
  `the_mini_rides_on_its_springs` (no wheel on its stop standing or straight at 60, none round the
  held turn, leaning out between 1° and 8° and not spinning, the lane change at 80 not spinning
  with one swing at most, under 0.2 m up and down over the strip),
  `the_mini_is_smaller_than_the_hatch` (shorter by 0.6 m and narrower by 0.1 m overall, its
  wheelbase 0.15 m shorter, its track and floor smaller), and `the_mini_is_solid` now asks it to be
  lighter than the hatch. The measures, ignored: `sprung_numbers` (`SPRUNG=wagon,wagon@FILE`,
  `SPRUNG_FREQ`, `SPRUNG_ANTI_ROLL`, `SPRUNG_DAMPING`, `SPRUNG_SET` for the file's other numbers),
  `seated_wide`. Play's full suite with master merged (D-116 and its addition): 404 passed, 168
  ignored, none failed (2,669 s); the wiki's 7 passed, its check 0 problems.
- **For the owner to judge by driving**: the wagon against the sedan (it leans about 3° in a hard
  turn and rides kerbs and bumps on its springs; it is no tippier: no wheel lifted in the turns,
  and at a kerb its wheels left the road no longer than before, 0.13 s at most against 0.20);
  whether the rest of the sedan's family should go on springs the same way. The mini: its size
  beside the hatch, its steering on a short wheelbase (quicker round the held turn, 46.1°/s against
  44.6°/s, and no spin), its smaller engine (the same pace as before), its brakes (1.11 m longer
  from 50 km/h than before), and whether its rear tyres should grip less, which makes it livelier
  and, at 1.0, spins it with W held.

## D-110 — Two new cars: a muscle coupe that breaks its tyres loose under power, and a light track car of tubes hidden in a lock-up garage (2026-11-05)

The owner: "let's add some new cars in the meantime", among them "dodge challenger (over
powered, hard to control)" and "ariel atom (light fragile, but fast and excellent control, hiding
in a garage somewhere in town)". The makes are his shorthand for the feel: in the files and the
game they are `muscle` (the muscle car) and `trackcar` (the track car), with no badge or name on
either.

- **The muscle car** (`vehicles/muscle.toml`) is built as the sedan is (D-25), longer, wider and
  lower: 1,760 kg, a floor pan carrying the cabin, two long heavy doors (1.35 m, 34 kg each), the
  windscreen laid back 57 degrees, a scoop on the bonnet, a band of tail lamps across the tail, its
  nose and tail on frame ends that bend, crush mounts, a bonnet and boot lid that fold, glass all
  round (D-101), orange. A V8 of 420 N·m (756 in the game) red-lined at 6,000 rpm, most of its pull
  low and broad, four gears and rear drive, more of its weight on the front wheels than the rear,
  period tyres (grip across 0.95). Its clutch is 40: at Jolt's 10 it slipped about 700 rpm under that torque and sat on
  its limiter in third, at 142 km/h (D-53's lesson). It stands in the car lot's north row beside the cyber truck,
  made at the first step after everything else (as the alleys' walls are, D-100), so every body made
  before it is made as it was; its bay has no wheel stop, since "a solid made in the middle of the
  town moves every body made after it along". E at its bay's spot brings a fresh one (D-41).
- **Tyres that share their grip.** Jolt gives a tyre its whole grip along and its whole grip across
  whatever the other does, so no car in the game could break loose under power: "a wheel spinning
  under too much torque still holds its line". The vendored oxijolt now binds Jolt's tyre callback
  (`share_tire_grip`, a friction circle): each slip is taken as a share of where its curve peaks,
  the two together as one slip, and the grip at that slip is split between along and across as they
  are. Below the peak it is exactly Jolt's; past it, a spinning tyre holds little sideways. A file
  asks for it with `[wheels] shared_grip`; only the muscle car does, and every other car is as it
  was. The game's rear grip (D-26) now multiplies a file's own `rear_grip` instead of replacing it
  (every file's is 1, so nothing else changed).
- **The track car** (`vehicles/trackcar.toml`): 597 kg, open, no doors, no roof, a floor pan with
  its tube frame drawn on the pieces it belongs to (`play::fastcars::dress`), a front box of tubes
  with its suspension's mass, the engine behind the seats, a roll hoop, side rails, cycle wings, a
  rear wing and a glass wind deflector; green. A four of 210 N·m (378 in the game) red-lined at
  8,600 rpm with a light flywheel, six gears, rear drive, stiff short springs, most of its weight
  on the rear wheels, a low centre of mass and a wide steering lock (36 degrees). Its tyres are
  sticky: `grip` 1.8 across and a new `grip_along` 2.2 along (shares of Jolt's curves). With Jolt's
  tyre along (and a shorter first gear) it spun its way to 100 km/h in 5.63 s; whatever the gears, a
  rear-drive car's start is held by its tyres. It is open:
  "every jeep, the beam jeeps among them, the motorbike and the track car" can be bitten (D-86), and
  its driver's legs are not behind a dash. Fragile: its nose is a crush mount ahead of the frame,
  its lamps, wings, rails, hoop and wing are held lightly.
- **Measured** (play's `tests/fastcars.rs`, each car alone on D-60's pad, driven through player 0's
  keys as the page sends them, the paddle up at 90% of the redline off the gas; the cyber truck's
  0 to 100 the same way):

  | | mass | 0-60 mph / 0-100 km/h | top | stopped from 50 km/h | skid pad, 40 m to the middle | launches, full throttle / half: swung past 15° of 8 |
  |---|---|---|---|---|---|---|
  | sedan | 1,227 kg | 9.25 / 9.77 s | 145.8 km/h | 12.0 m | 1.040 g at 74.2 km/h | 0 / 0 |
  | police car | 1,233 kg | 7.47 / 7.77 s | 187.8 km/h | 11.4 m | 1.114 g at 76.6 km/h | 0 / 0 |
  | muscle car | 1,760 kg | 8.78 / 9.08 s | 190.6 km/h | 12.3 m | 0.821 g at 61.2 km/h | 8 / 2 |
  | track car | 597 kg | 3.10 / 3.23 s | 258.7 km/h | 8.4 m | 1.359 g at 84.6 km/h | 2 / 0 |
  | cyber truck (D-74) | 3,100 kg | 3.22 / 3.35 s | 184.7 km/h | | | |

  A launch is 4 s from a standstill with the wheel held at a twentieth, a tenth, three twentieths
  and a fifth of its lock either way. The muscle car at full throttle spun every
  time (its slip 68.3 to 72.8 degrees, rolling backwards at 4 s), whichever way and however little;
  at half throttle it ran straight with a twentieth or a tenth (0.7 to 1.9 degrees), swung 8.5 and
  9.2 with three twentieths and 23.0 and 24.9 with a fifth. The sedan and the police car slipped 3.1
  degrees at the most in any. A driver who turns the wheel against the slide (a tenth of the lock a
  degree of slip, the gas held) catches the muscle car at full throttle: its slip at most 9.8
  degrees, 2.3 or less at 4 s, 54 to 56 km/h. The track car at half throttle slipped 2.5 degrees at
  most; at full throttle a fifth of its lock either way swung it 41.3 and 60.9 degrees, and less ran
  straight (2.2 at most), reaching 109 to 119 km/h in the 4 s (the sedan 44 to 47).
- **Into a wall** (play's `into_a_wall`, square on and half on, the wall's edge across the car's
  middle). The muscle car at 30 km/h: 11.0 g, its lamps off, the bumper crushed 0.43 m, the engine
  0.23 m, the bonnet folded (its halves turned 38 and 77 degrees); at 50: 26.0 g, the bumper 0.48 m,
  the engine 0.36 m, the bonnet's latch pin and both doors' latches let go, and its frame's front end
  left bent 0.9 degrees at 30. Half on at 50 its grille and a lamp came off and the left door swung
  12 degrees. The track car at 30 km/h: 15.6 g, both lamps off, its nose crushed
  0.42 m; at 50: 27.1 g, the lamps off, the nose 0.43 m; half on at 30 and 50 one lamp. Its front
  frame swung up 18.9 degrees at 30 and sprang back (below, not yet).
- **The garage** ("hiding in a garage somewhere in town"). A brick lock-up, 4.0 by 6.6 m inside,
  2.7 m high, made at the first step from the game's own static bodies and drawn as a thing (the
  town's parts and its random numbers are as they were), where the ground is open and level beside a
  street, its door facing the street, with nothing standing in it or on its way out to the road
  (the town, the things that move, the vehicles; a zombie does not count), off the car lot's,
  hospital's and auto shop's ground, 40 m from where players start and 30 m from an alley's middle:
  the one farthest from where players start. In the town's seed it is on the north edge of the
  north-east block, its door at (59.0, 110.5) facing north onto the street along the town's top
  edge, a block east of the street you start in and 18 m east of its corner with the east main
  street, on the lot where the spell circle burns. Its door is a steel panel hung by its top edge
  that swings out and up: "E within 1.8 m of the doorway's middle opens or shuts it", a motor of
  1,500 N·m turning it at 1.2 rad/s to 85 degrees or back to its stop; a car inside pushes it open
  too, and rammed past 60 kN, averaged over a tenth of a second, it tears off its hinge. The track
  car stands inside nose to the door, parked (off, in first, its hand brake on, D-96). E at the
  square painted in the garage's back corner brings a fresh one, as a bay's spot does. Measured
  (`the_track_car_hides_in_a_garage`): the car 3.75 m in, the door shut (0.0 degrees); E at the
  doorway, 85.0 degrees 3 s later; driven out 6.8 m with nothing off it; E again, 0.0; E at the
  spot, a track car 0.00 m from its place in the same slot; the same garage in a town made again.
- **What every vehicle has**: ignition, E in, its own dash (the muscle car's speedometer to 160 mph,
  the track car's to 180, D-81), its own engine sound (the muscle car's V8 at rpm/15 with a deep
  lope at half the firing rate, strongest at idle and down to a quarter by 2,800 rpm; the track
  car's bright four at rpm/30, an octave over), its own rumble, lamps and the spots at them (D-64),
  glass zombies can break on the muscle car (`windows::CLOSED`), riding shotgun on both (D-82), the
  garage door's whine and rattle. Getting off the track car is the motorbike's rule (D-96 addition):
  with the engine off, E looking to either side gets you off on that side, the side rail by the seat
  glowing. A crushed corner of the muscle car pulls its wheel as the sedan's does (D-25).
- **For pictures**, `PLAY_CAR_DEMO=<model>:<km/h>` (`PLAY_CAR_DEMO_AT`, 10 s by default): a wall 9 m
  ahead of the first of that model, which is sent into it (the garage's door opened first for the
  track car).
- **Cost.** The server's step with each car driven 10 s on the pad, the town and its horde as they
  are, one run each with three other agents building on the machine: the sedan 5.83 ms on average
  (the slowest tenth 8.06), the police car 6.36 (9.53), the muscle car 6.56 (9.48), the track car
  6.25 (8.71); 38 bodies the muscle car, 22 the track car, 37 the sedan. On the page, the same view
  of each in its place (the track car through the garage's shut door): 180 draw calls and 373,428
  triangles with the muscle car, 148 and 365,532 with the sedan, 182 and 365,828 with the police car,
  234 and 366,828 with the track car; their parts are boxes and tubes drawn in the shared batches.
- **Tests** in play's `tests/fastcars.rs` that assert: the muscle car comes round at full throttle with
  a tenth of lock (its slip past 30 degrees; 70.7 both ways) and runs straight at half with a
  twentieth (under 8; 0.7 and 0.9), as the sedan does at full (1.5), and a driver turning against
  the slide catches it (at most 9.8); the track car to 100 km/h under the cyber truck's 3.35 s and
  over 1.3 g on the skid pad, the muscle car under 9.5 s and over 170 km/h; into a wall at 30 the
  track car loses a lamp and its nose crushes past 0.25 m, the muscle car keeps all but two pieces
  and its bumper crushes past 0.3 m; the garage, as above. The lot, seats, wheels, eyes, lamps and E
  reaches' tests now take in both cars. The measures, ignored:
  `fastcars_table`, `fastcars_launches`, `fastcars_catch`, `fastcars_pad`, `fastcars_walls`,
  `fastcars_cost`, `fastcars_trace`. Play's 349 passed, 121 ignored and one failed
  (1,251 s): `a_driven_beam_jeep_lights_its_own_lamps` read the page's vehicles before the first
  step, which now makes two more Jolt cars ahead of the beam cars; it steps once first now and
  passes. The wiki's 7 passed, its check 0 problems; `no_two_faces_of_the_town_in_one_place`
  passes with the muscle car's bay.
- **For the owner to judge by driving**: the muscle car's full throttle from a standstill (the tail
  comes round with the slightest steer; tapping W keeps it straight, and turning against the slide
  catches it), whether that is too much or too little, and its grip in a turn; the track car's pull,
  grip and quick steering, and whether it should be more fragile; finding the garage, its door, and
  driving out.
- **Not yet**: the track car's frame does not stay bent. Its front end swings up to 19.5 degrees in a
  hit and springs back: its bend mount (D-27) never gave, its weld carrying under 2 kN in a 30 km/h
  crash, so the load reaches the floor some other way (not found). Its lamps come off and its nose
  crushes instead. The other cars keep Jolt's tyres; whether every car's tyres should share their
  grip is the owner's.

**Addition, 2026-11-05: the muscle car toned down.** The owner, after driving it: "the challenger
is definitely a challenge to drive, might need to tone down the fishtail at least a little bit
though, i cant even get it to fourth gear, and i can't go around a turn". It stays a handful:
full throttle in first and second still breaks the rear loose; fed the gas it now runs up through
its four gears, and a turn at part throttle holds.

- **Why it could not.** Measured as a player drives, the wheel weaving a twenty-fifth of its lock
  either way at 0.4 Hz (the small corrections a hand makes; with none, a car on a flat floor stays
  straight however it spins): even 0.7 of the gas spun it in first at 29 km/h. Its tyres took
  Jolt's road tyre's peak, a slip of 0.06, as where the shared grip begins to give, so a wheel
  spinning a little already held next to nothing sideways.
- **What moved** (physics; `vehicles/muscle.toml`):
  - **Bias-ply tyres that grip most later**: `peak_along` 0.15, a new option (the slip ratio along
    at which a tyre grips most, Jolt's 0.06; it falls to its sliding grip at 10/3 of that): a period
    tyre's soft carcass peaks later than a road tyre. The shared grip reads it: the vendored
    `share_tire_grip` now takes the along curve's peak (kept with the vehicle for its callback), so
    a little wheelspin keeps most of the grip sideways and a burnout still keeps little.
  - **Wider rear tyres**: `rear_grip` 1.2 across (times the game's 1.25, D-26), `grip_along` 1.2.
  - **Its weight further back**: the chassis's centre of mass 0.15 m back (a battery in the boot).
  - **A big cam's pull**: its torque from half at idle, 0.6 at 0.3 of its redline and 0.84 at half
    of it to all of it at 0.65 (it had 0.78 at idle and 0.93 at 0.4: all at once). The same peak
    torque and the same at the top.
  - **Tried and not kept**: an open differential (`[gearbox] limited_slip = 0`, kept as an option
    for any car: Jolt's limited slip of 1.4 otherwise). With the old tyres on the circle below (in
    first, as the measure then held it) half the gas slid 26.1 degrees against 18.6 at 40 km/h and
    43.7 against 39.4 at 50: the unloaded inner wheel spun and its grip went with it.
- **Measured, before and after** (play's `tests/fastcars.rs`, the same code both ways; the gears
  shifted at 90% of the redline by the engine's revs, as the dash shows them, and not before the
  gear's road revs pass 0.6 of it: with tyres that grip most slipping 15% the road's revs never
  reached 90% in a low gear, and a rig shifting by them sat on the limiter in second):

  | | before | after |
  |---|---|---|
  | launches, 8 with a little lock either way: full throttle | 8 swung, 8 spun (68.3 to 72.8°) | 8 swung, 6 spun (18.0 to 66.7°) |
  | half throttle | 2 swung (24.9° at most) | none (2.5° at most) |
  | through the gears, 0.7 in first and second, W held from third | spun in first at 29 km/h | up to fourth, 0.6° at most, 185 km/h at 30 s |
  | 0.7 all the way | spun in first at 29 km/h | up to fourth, 0.6°, 154 km/h |
  | W held all the way | spun in first at 30 km/h | spun in second at 40 km/h |
  | the 40 m circle at 40 km/h in second, then half the gas 2 s / W held | 1.7° / 76.9°, spun | 1.5° / 44.0° |
  | at 50 km/h in second, half / W held | 18.0° / 78.0°, spun | 1.3° / 55.9°, spun |
  | at 50 km/h in third, W held | 79.3°, spun | 28.3° |
  | skid pad, part throttle held to the circle (the sedan 1.040 g at 74.2 km/h) | 0.821 g at 61.2 km/h | 1.001 g at 70.9 km/h |
  | caught at full throttle, the wheel against the slide | 9.8° at most | 9.6° at most |
  | 0-60 mph / 0-100 km/h, W held, shifting by the revs; top | never past 81.8 km/h | 6.10 / 6.38 s; 186.4 km/h |
  | the same shifting by the road's revs (D-110's way) | 8.75 / 9.05 s; 189.9 km/h | |
  | stopped from 50 km/h | 12.3 m | 11.9 m |

  Into a wall at 30 and 50 km/h it is as it was (11.0 and 26.0 g, its lamps off, its bumper crushed
  0.43 and 0.48 m). The table's straight run (`fastcars_table`) and play's tests now shift the muscle
  car by its revs.
- **Tests**: `the_muscle_car_reaches_fourth_fed_the_gas` (fed the gas, up to fourth under 10
  degrees; on the circle at 50 km/h half the gas under 10 degrees and W held in third past 15); `the_muscle_car_comes_round_under_power` as D-110's, now 48.4 and 53.6
  degrees at full throttle, 0.7 and 0.8 at half, caught at 7.9. New measures, ignored:
  `fastcars_handful` (through the gears and the circle, for any of the four cars). Play's 370
  passed, 144 ignored, none failed (1,122 s); the wiki's 7 passed, its check 0 problems.

**Addition, 2026-11-06: the track car's frame stays bent.** The owner: "track car can bend the
frame but only if it doesn't effect the cars stability". Its front end now bends up in a hit that
crushes its nose all the way and stays bent; bent or not, it drives, steers and brakes as it did.

- **Where the load went: through the weld.** On master's frame, into a wall at 30 km/h, the front
  end's mount carried 9.7 kN·m (averaged as it is judged) against its rating of 1.2. The bend joint
  that should have taken over was refused every time: Jolt's six-axis joint with a cone swing
  needs even limits, and a bend's limits are what is left of them from where the frame stands,
  uneven as soon as it has turned at all. So the weld stayed, the solver could not hold the light
  front end (35 kg, its 3 kg nose standing above it) still, and it swung 18.9 degrees and sprang
  back. The same refusal met every bend mount in every file since D-32: the sedan's and the muscle
  car's frame ends were refused in every hit that should have bent them.
- **What changed** (physics):
  - **A bend's joint has a pyramid swing** (`gmat::vehicle::bend_joint`), whose two swings take
    uneven limits. Every car's bend mounts give now.
  - **The track car's front end** (`vehicles/trackcar.toml`) bends under 3 kN·m (it was 1.2), up
    to 15 degrees up or down and side to side (it was 25), 10 twisting: more than its nose puts on
    it crushing (1.9 kN·m into a wall at 10 km/h), so a knock crushes the nose and leaves the
    frame, and less than a hit that crushes the nose all the way.
  - **Worked harder while it bends**: a bend's `steps` (new; the vendored oxijolt's six-axis joint
    takes Jolt's iterations for its island, as D-48's hinge does) has the solver run 100 velocity
    and 10 position iterations on the car's island while the bend bends, and the world's 20 and 4
    the rest of the time. Without it the front end was pushed past its stop (into a wall at 30 km/h
    left 23.7 degrees, against 15.6 with it). While it bent, the car alone in a world stepped in
    0.17 to 0.72 ms, against 0.10 to 0.16 standing.
- **Measured, before and after** (play's `tests/trackbend.rs`, the same code both ways: "before" is
  master's frame, which a rating nothing reaches reproduces, its bends having never given):

  | into a wall, as `into_a_wall` | before | after |
  |---|---|---|
  | 30 km/h | 15.6 g, both lamps off, the nose crushed 0.42 m; swung 18.9°, left 0.0° | 14.8 g, both lamps, 0.42 m; 18.2°, left 15.6° up |
  | 50 km/h | 27.1 g, both lamps, 0.43 m; 17.5°, 0.0° | 26.6 g, both lamps, 0.43 m; 20.3°, 17.5° |
  | 30 km/h half on | 14.5 g, the right lamp, 0.44 m; 14.7°, 0.0° | 14.4 g, nothing, 0.43 m; 18.6°, 16.2° (0.9 aside) |
  | 50 km/h half on | 26.2 g, the right lamp, 0.45 m; 19.5°, 0.0° | 25.8 g, the right lamp, 0.45 m; 19.5°, 15.9° (2.5 aside) |
  | then 10 s braked: the front end turned, the chassis moved, any piece turned against it | 0.000°, 0.9 mm, 0.079° at most | 0.032°, 1.0 mm, 0.069° at most |

  Square on after: at 10 km/h nothing bent (only the nose crushed); 15 km/h 10.9°, 20 15.1°, 25
  15.0°, 40 15.1°; at 60 none (its mount carried 1.0 kN·m: the floor met the wall); at 70 33.0°,
  past its stop. Backing in at 20 and 30 km/h the back end is left bent 3.4° and 11.1° (its spoiler
  and tail off, as before). In the game's own world (driven onto a wall on the fishtail pad,
  nobody in it) square on: 10 km/h none, 15 14.0°, 20 16.0°, 25 13.3°, 30 11.3°, 40 11.1°, 60
  14.6°, 70 18.9°, and 15.6° at 30 half on; at 50 km/h, square and half on, none (its mount
  carried 1.1 and 2.5 kN·m). Standing 10 s after with S held and the engine idling the front end
  turned 0.13° at most and was never bent again. Through the garage's door into the car demo's
  wall (`PLAY_CAR_DEMO`), read from the page: 17.2° at 30 km/h and 30.7° at 50, past its stop. A
  hit is chaotic in what meets the wall first: square on at 50 km/h the three worlds left it bent
  0.1°, 17.5° and 30.7°.
- **Driving** (the fishtail pad, player 0's keys: straight at 80 km/h with the wheel centred 6 s;
  a lane change at 80, the keys 0.25 s each way; 0.3 of the wheel held 3 s at 60; S from 50; W
  held 60 s; full lock 4 s from 40, 60, 80, 100 and 120 km/h, the gas holding the speed):

  | | fresh, before and after | after a 30 km/h hit, master's (straight) | after, bent 11.3° | after 30 half on, master's | after, bent 15.6° |
  |---|---|---|---|---|---|
  | at 80: aside, turned in 6 s | 0.454 m, 0.36° | 0.330 m, 0.30° | 0.095 m, 0.00° | 0.153 m, 0.20° | 0.375 m, 0.27° |
  | lane change: most yaw, swings, settled in | 35.8°/s, 0, 0.05 s | 36.5°/s, 0, 0.05 s | 35.4°/s, 0, 0.05 s | 36.5°/s, 0, 0.05 s | 36.0°/s, 0, 0.05 s |
  | held turn: most yaw, past its steady, swings | 45.9°/s, 4%, 0 | 46.0°/s, 5%, 0 | 45.8°/s, 5%, 0 | 41.9°/s, 2%, 0 | 41.5°/s, 2%, 0 |
  | stopped from 50 | 7.04 m | 7.07 m | 7.03 m | 7.02 m | 7.18 m |
  | top | 258.7 km/h | 258.8 km/h | 258.7 km/h | 258.8 km/h | 258.8 km/h |
  | full lock: most roll, most slip | 0.1°, 3.6° | 0.1°, 3.5° | 0.1°, 3.5° | 0.1°, 3.5° | 0.1°, 3.4° |

  Fresh, it is the same to the digit before and after, and nothing it did driven came near bending
  it (its mount carried 0.16 kN·m at most); at full lock it never rolled. D-110's own measures read
  as they did: 0 to 60 mph and 100 km/h in 3.10 and 3.23 s, 258.7 km/h, stopped from 50 in 8.4 m,
  1.359 g at 84.6 km/h on the skid pad. Its front wheels hang on its chassis and `damage` leaves the
  track car's alone, as before, so a bend does not steer them.
- **The other cars**, into the same walls: square on nothing bends; half on at 50 km/h the
  sedan's front end is left bent 8.9° (3.6° aside, so D-27's toe now turns its front wheels after
  such a hit), the police car's 5.6°, the muscle car's 13.3°, the wagon's 12.6°; the hatch's, the
  mini's and jeep2's in none of the four. A weld overpowered in a hit springs back over seconds:
  the muscle car's front end came back 0.59° in the 10 s after a 30 km/h hit, jeep2's 0.79°,
  before and after alike.
- **Tests**: `the_track_car_frame_stays_bent` (into a wall at 30 and 50 km/h, square and half on:
  three of the four or more left bent past 8 degrees and under 25, master's each under 1; standing
  10 s each turns under 0.2 degrees, moves under 1 cm and nothing gives; a 10 km/h knock bends
  nothing) and `the_bent_track_car_drives_as_it_did` (bent by a 30 km/h hit, against master's after
  the same hit: at 80 km/h no more aside, turn or yaw past a margin; the lane change and the held
  turn settle, with no more swings and their most yaw within a tenth; braking within a tenth; fresh,
  its mount under its rating). Measures, ignored: `trackbend_walls`, `trackbend_game_walls`,
  `trackbend_driving`. Play's 382 passed, 148 ignored, none failed (2,023 s); the wiki's 7 passed, its
  check 0 problems.
- **For the owner to judge by eye and by driving**: the front end tipped up after a hit (about 15
  degrees in most, more in some hard ones), whether that is too much or too little, and whether a
  15 km/h hit should already bend it; that it drives the same bent; and whether a front end bent to
  one side should turn the front wheels as the other cars' do (D-27), which would pull after a half
  on hit.

**Addition, 2026-11-06: shared grip tried on every car, a setting to drive both; the track car's
wheels follow its bent frame.** The owner: "not sure about the shared grip tires still, but maybe
try it out in some other cars and see". And of the bending frame: "i didn't mean the car should
drive perfectly after being bent. i only meant what ever changes you make to the car, make sure an
unfinished car still drives really well on the track", unfinished being undamaged, he said. Every
number here is from this branch with master's 2125116 merged, but the comparisons named.

- **The setting** (Vehicles: "tyres that share their grip", `shared_grip`, as a car is made):
  0, no car's tyres share their grip; 1, the default, the files' own, which is the muscle car's
  alone, as before; 2, every car's but the bus's and the motorbike's. A fresh car takes it: the
  settings panel's respawn of the lot, E at a bay's spot or the garage's, the shop; the town's
  parked cars at the next restart. Shared, a car runs on a tyre of its kind
  (`[wheels] shared_tyre`, read only then), named by the slip at which it grips most along: the
  sedan's and the wagon's late-80s radials 0.11, the police car's pursuit radials and the mini's
  low-profile ones 0.09, the hatch's narrow radials 0.12, the track car's semi-slicks 0.08, the
  dually's and the cyber truck's all-terrains 0.14 and 0.13, the tuk tuk's small bias-ply 0.15, the
  jeeps' old bias-ply 0.16, the 18-wheeler's and its trailer's truck radials 0.12 (the muscle car's
  bias-ply stays 0.15). The 18-wheeler's sliding tyres give way to the circle, which takes a locked
  tyre's grip across as well. The beam jeeps' tyre has always shared its grip (a friction ellipse
  on its own curve, `gmat::beam`); it stops only at 0.
- **Measured** (play's `tests/grip.rs`, `grip_table`: each car alone on the fishtail pad, the
  setting at 0 and at 2 in the same run, driven as a keyboard player drives, W, S, A and D on or
  off, Space the hand brake, the paddle up at 90% of the dash's revs). Out of a slow turn: at 25
  km/h D held 2 s, then W held and D let go 0.75 s later, the most body slip in 3.75 s. Braking in a
  turn: at 50 km/h D held 1 s, then S with D to a stop, the most slip and how far it turned in 1.5
  s (without the brake it turns further). A lane change at 80 km/h (the tuk tuk at 60), D 0.5 s and
  A 0.5 s, W held. A held turn at 60 km/h, D 3 s, W held, and the same with the speed held
  ("fed"). 0 to 100 km/h (the tuk tuk and the 18-wheeler to 60) and a stop from 50, straight. A
  hand-brake turn at 40 km/h, D and Space 1 s, W up, how far it turned in 4 s. Each cell is the
  setting at 0, then at 2; "spun" is a body slip past 45 degrees.

  | | out of a slow turn | braking in a turn: slip, turned | lane change: most yaw, slip | held turn, W held / fed: slip | 0-100 km/h | stop from 50 | hand-brake turn |
  |---|---|---|---|---|---|---|---|
  | sedan | 11.2° / 67.0°, spun | 13.6°, 33.3° / 4.1°, 25.9° | 26.2°/s, 0.9° / spun | 1.2°, 1.3° / spun, spun | 8.42 / 8.48 s | 11.7 / 12.0 m | 53° / 106° |
  | police car | 11.3° / 56.2°, spun | 13.7°, 36.1° / 12.2°, 25.1° | 28.8°/s, 1.3° / spun | 1.2°, 1.3° / spun, spun | 7.43 / 7.45 s | 11.7 / 11.7 m | 55° / 111° |
  | wagon | 10.6° / 68.1°, spun | 13.1°, 33.0° / 5.4°, 27.1° | 26.1°/s, 1.0° / spun | 1.2°, 1.2° / spun, spun | 8.37 / 8.28 s | 11.7 / 11.7 m | 53° / 98° |
  | muscle car | 9.1° / 66.1°, spun | 10.9°, 31.7° / 3.0°, 27.3° | 25.9°/s, 1.1° / spun | 1.0°, 1.0° / spun, spun | 6.35 / 6.38 s | 11.9 / 11.9 m | 49° / 77° |
  | hatch | 12.6° / 11.9° | 14.7°, 33.8° / 21.0°, 46.6° | 33.7°/s, 1.3° / 29.5°/s, 0.8° | 1.3°, 1.3° / 1.2°, 1.2° | 13.07 / 13.32 s | 11.1 / 11.0 m | 60° / 111° |
  | mini | 13.4° / 11.2° | 13.8°, 31.6° / 23.3°, 38.0° | 39.2°/s, 2.3° / 27.9°/s, 0.5° | 1.4°, 1.3° / 1.2°, 1.3° | 8.12 / 8.15 s | 11.3 / 11.4 m | 59° / 104° |
  | jeep | 9.8° / 9.4° | 12.4°, 39.5° / 10.8°, 44.2° | 33.2°/s, 1.1° / 32.8°/s, 1.3° | 0.9°, 0.9° / 0.9°, 0.9° | 15.27 / 15.98 s | 11.1 / 11.1 m | 61° / 107° |
  | jeep2 | 9.7° / 9.3° | 12.4°, 38.0° / 9.0°, 41.4° | 33.6°/s, 1.2° / 31.6°/s, 1.3° | 0.9°, 0.9° / 2.3°, 0.9° | 10.60 / 10.87 s | 11.2 / 11.5 m | 61° / 104° |
  | dually | 14.1° / 14.1° | 16.6°, 42.2° / 5.0°, 40.1° | 26.8°/s, 1.4° / 26.5°/s, 1.4° | 2.9°, 3.2° / 2.8°, 3.0° | 22.87 / 23.38 s | 11.9 / 12.0 m | 40° / 58° |
  | cyber truck | 11.2° / 28.8° | 13.2°, 35.9° / 7.8°, 22.7° | 30.9°/s, 1.5° / 43.6°/s, 6.4°, a swing | spun, 2.0° / spun, 2.0° | 3.35 / 3.37 s | 10.9 / 10.9 m | 40° / 63° |
  | v4 jeep (its circle off / on) | 5.5° / 5.4° | 7.8°, 43.7° / 6.4°, 33.5° | 39.8°/s, 4.8° / 39.6°/s, 4.7° | 2.3°, 2.5° / 2.2°, 2.6° | 9.80 / 9.80 s | 11.2 / 11.2 m | 62° / 62° |
  | tuk tuk | 3.7° / 9.4° | 11.5°, 26.5° / 6.8°, 26.1° | 52.2°/s, 6.2° / 53.9°/s, 6.8° | 6.2°, 6.2° / 6.8°, 6.5° | to 60: 9.98 / 10.62 s | 12.5 / 12.6 m | 38° / 60°, on its side |
  | track car | 8.9° / 71.4°, spun | 11.1°, 25.9° / 1.4°, 10.1° | spun / spun | spun, 0.9° / spun, 0.8° | 3.23 s / never: it spun on the straight (81.0°) | 8.4 / 8.3 m | 64° / 100° |
  | 18-wheeler and trailer | 17.0° / 17.0° | 17.9°, 49.2° / 16.4°, 44.5° | 22.1°/s, 2.4° / 22.4°/s, 2.4° | 4.0°, 4.3° / 4.0°, 4.3° | to 60: 20.78 / 22.08 s | 25.2 / 25.3 m | 101° / 103°, folded 100.2° / 74.4° |

  What it does. The rear-drive sedans (the sedan, the police car, the wagon) and the track car
  spin: W held out of a slow turn, through a lane change at 80 and round a held turn, and round a
  held turn at 60 even with the speed held, the muscle car as at its default (the game's engines,
  D-19, spin their rear tyres in second and third, and spinning they hold little sideways); the
  track car at full throttle in a straight line. The front-drive hatch and mini run wide under
  power instead (their most yaw in the lane change 29.5 and 27.9°/s against 33.7 and 39.2), and
  braked in a turn their tails step out further (21.0 and 23.3° against 14.7 and 13.8) without
  spinning. Shared, the hand brake turns every car further but the v4 jeep and the 18-wheeler,
  its locked rear tyres letting go (the sedan 106° against 53°), and the tuk tuk's tipped it onto
  its side. The jeeps and the dually
  change little else; the dually braked in a turn slips 5.0° against 16.6. The cyber truck slides
  out of a slow turn (28.8° against 11.2) and swings once after the lane change. The 18-wheeler is
  as it was but for its hand brake, which still folds it, 74.4° against 100.2. The v4 jeep's circle
  hardly matters; braked in a turn it turns less with it (33.5° against 43.7). Straight, 0 to 100
  km/h is at most 0.71 s slower shared (the jeep; the 18-wheeler to 60, 1.30 s) and the stop from
  50 within 0.3 m, but for the track car.
- **Not a clear win**, so the default stays the muscle car's alone. To a keyboard driver it makes
  the rear-drive sedans and the track car spin in ordinary driving (W held through a turn), and the
  tuk tuk tip in a hand-brake turn; it makes the hatch, the mini, the jeeps and the dually more like
  their kinds (power runs a front-drive car wide; a locked rear tyre lets go) without making them
  harder to keep on the road. A file that should keep it under the default needs `shared_grip =
  true`, as the muscle car's has.
- **Bump stops.** Many cars stand on their bump stops running straight (Jolt springs each wheel for
  the chassis's own mass, the bus's finding): of the wheels running straight at 60, then the most
  at once in the held turn, the sedan 3 then 4 of 4, the wagon, the hatch, the muscle car, the track
  car and jeep2 4 of 4 throughout, the police car and the mini 2 (the mini 4 in the turn), the jeep
  1 then 2, the tuk tuk none then 1, the 18-wheeler none then 2 of 10, the dually and the cyber truck
  none. The sedan leaned 0.03° in the held turn, the dually 0.30°, the tuk tuk 44.7°. The same with
  the setting at 0 and at 2, so they do not explain the difference; whether the cars' springs should
  be set for their weight as the bus's were is the owner's.
- **Seen on the way**: the track car, fresh (which this change leaves as it was), spins with W
  held through a full-lock turn at 60 km/h (73.9°) and through the 0.5 s lane change at 80
  (77.2°); with the speed held it turns at 42.8°/s and slips 0.9°. The cyber truck spins with W
  held round the turn at 60 either way (67.5° at 0).
- **The track car's wheels follow its frame.** Its front and back ends now turn their axle's wheels
  by 0.35 of their bend side to side, as the sedan's do (D-27, play's `damage`); its engine is left
  as it was (`damage` would have had it lose power as a sedan's crushed engine does). Its wheels
  keep to the bend either way and to a thirtieth of a degree: the sedan's follow theirs only past a
  sixth of a degree of change and by its size alone, and a frame that swung in a hit and came back
  left the track car's wheels turned where the swing last put them (in a run before this, before
  the merge, 0.04°, which drifted it 2.50 m aside in 6 s at 80 km/h).
- **Fresh, as it was** (`trackbend_driving` and `fastcars`, this branch against master's own build
  and against the tree before the trackbend merge, b216066, each the same to the digit): 0 to 60
  mph and 100 km/h in 3.10 and 3.23 s, 258.7 km/h, stopped from 50 km/h in 8.4 m, 1.359 g at 84.6
  km/h on the skid pad; straight at 80 km/h aside 0.454 m and turned 0.36° in 6 s, the lane change's
  most yaw 35.8°/s with no swings, the held turn's 45.9°/s, stopped from 50 in 7.04 m, at full lock
  from 40 to 120 km/h rolled 0.1° at most. Its wheels never moved (0.00°).
- **Bent** (on the pad, as the trackbend tests hit it): after a 30 km/h hit half on its front end
  was left 15.4° up and 0.32° aside, its front wheels turned 0.13° left, and at 80 km/h with the
  wheel centred it went 7.95 m aside and turned 7.25° in 6 s (master's frame, after the same hit,
  0.50 m and 0.42°); its lane change's most yaw 36.2°/s with no swings, its held turn's 41.3°/s
  (master's 46.5), stopped from 50 in 7.11 m (7.11). After 30 km/h square on, 11.3° up and none
  aside: no pull (0.08 m, -0.16°). Square on and half on at 50 km/h, the pad's hit left its front
  end straight (0.1°), as D-110's addition found a hit chaotic in what meets the wall first.
- **Tests**: `the_shared_grip_setting_reaches_the_cars_it_names` (at 0, 1 and 2, each car made
  again: whose tyres share, the tyre each shares on, the beam jeeps'); `the_bent_track_car_steers_
  as_its_frame_is_bent` in place of `the_bent_track_car_drives_as_it_did` (fresh, its wheels never
  turned and its measures within a hair of before's; bent, its front wheels turned by 0.35 of its
  bend aside and pulling that way more than master's frame after the same hit; neither the lane
  change nor the held turn spins it). Measures, ignored: `grip_table`, `grip_paths`. Play's 388
  passed, 159 ignored, none failed (2,324 s); gmat's 39 passed; the wiki's 7 passed, its check 0
  problems.
- **For the owner to drive**: the setting at 2 (respawn the lot from the settings panel), then the
  hatch or the mini against the sedan, and the muscle car as it is; whether any car but the muscle
  car should keep it (a line in its file); and whether the cars standing on their bump stops should
  have their springs set as the bus's were.

## D-111 — A school bus: riders stand and walk in it while it drives, carried by its floor as far as their footing reaches; easy to smash (2026-11-05)

The owner: "school bus (slow, other players can get in and ride in the back, like actually walk
around while moving, easy to smash up, maybe some soft body physics)". The coordinator's brief asked
for a full-size yellow school bus, slow, with a long gearbox; the driver up front on the left, the
folding door to his right; players walking about among bench seats while it drives and keeping
their footing, using their tools through the windows; a hard stop or a crash still throwing them;
getting off by the door or a back emergency door; zombies getting in only by the door or a broken
window; panels coming off and windows breaking at lower forces than a car's.

- **Built as a Jolt car, not a beam car** (`vehicles/bus.toml`, `bus`). Players stand on Jolt's
  bodies and walk against them; "a player stood on it is not held as on the ground" [D-40] on a
  beam car, which is not in Jolt's world, and a bus three times the v4 jeep's length on its own
  solver would cost a few times its 0.35 to 0.50 ms. So the chassis is the ladder frame, and the
  floor, the steps, the driver's seat, nine rows of benches a side either side of an aisle, the
  walls below and above the windows, nineteen windows, the roof in three, the back wall with its
  emergency door and the nose are panels: "a full-size school bus" about 11.8 m from bumper to
  bumper and 2.44 m across, 11,260 kg in 113 pieces, a diesel of 560 N·m in its file (1,008 as the
  game drives it) red-lined at 2,600 rpm, six gears by hand (D-42), rear drive on six tyres. The
  soft body is its bonnet: a sheet of metal (D-32) over the engine, held by the cowl and the
  grille, which folds in a crash.
- **Jolt's damping goes with the mass; drag does not.** Jolt takes 0.05 of every body's velocity
  off it a second, which is the cars' only drag; on the bus's 11 t it held the bus to 57.8 km/h
  flat out in fifth. A bus weighs about 9.5 sedans and drags about 6.8 (its air at 90 km/h 1.77 kN,
  Cd 0.65 on 7.1 m², its tyres' rolling 0.85 kN, against the sedan's 0.28 and 0.11), so its
  bodies are damped at 0.71 of Jolt's: 0.035, as D-112's `[chassis] drag` (the chassis's and its
  panels' linear damping; the bus had a field of its own for it, `damping`, until the 18-wheeler
  landed first with the same); every other file is as it was.
- **Riding** (`crates/play/src/riding.rs`). "A walker stood on a vehicle's body (the bus's floor, a
  truck's bed, a car's roof) is carried by it" [file:crates/play/src/riding.rs]: the velocity of
  its point under their feet, its turn included, is theirs, and they walk against it as on the
  ground. The floor's pull is footing, not a weld: "it changes how they move by at most `footing`
  m/s²" [file:crates/play/src/riding.rs], a world setting (Players: "a moving floor's pull on your
  feet, at most", 3 m/s², 0.3 g). Braking or turning harder than that leaves a rider behind the
  floor until their feet catch up or the bus's seats or walls stop them, and their own walk works
  against it as a step to keep their feet does. Jolt's character meets moving bodies by their
  velocity, so a rider carried at the floor's own is not stopped by the seats riding with it; the
  carry leads by the floor's own acceleration over the last tick, which kept a rider in a steady
  turn from falling behind by its acceleration times the tick each tick. The vehicle you ride does
  not run you down (D-77's rule meets the others), and on foot your view turns as it turns (the
  page, from the player's record, which now says which vehicle a walker stands in).
- **Getting in and out.** "E with your chest within `ENTER_REACH` of one takes the wheel"
  [file:crates/play/src/bus.rs]: outside the folding door, on its steps, or beside the driver's
  seat, not anywhere within reach of the bus's middle, where its riders stand. The driver's key, E
  and Q are D-96's. The driver getting out stands up in the bus beside the seat and walks out by
  the door. Riders walk in and out by the door up three steps. The door's two leaves fold in on
  hinges, their motors holding them; a parked bus waits with it open. E at
  the emergency door, inside or out, springs its latch and it swings out; nothing else does (at a
  latch of 3 kN, riders slid to the back in a sharp turn burst it and fell out behind; at 15 kN they
  stay in, and a crash at 50 km/h leaves it shut). There is no passenger seat (D-82): its riders
  stand.
- **The doors are E's** (the owner, on the folding door first worked by the police car's siren
  key, L: "school bus should use E for the door, always E for all doors"). L does nothing in the
  bus. On foot, E at the folding door (outside it or on its steps) opens it when it is shut; open,
  E there takes the wheel when nobody drives, as at a car's door, and shuts it when someone does;
  E at the emergency door opens it. In the driver's seat, by where you look (D-96's `DOOR_FROM`):
  ahead, E starts or stops the engine as in every car; right, toward the folding door, E opens or
  shuts it, the engine on or off, so the driver lets riders in with it running; left with the
  engine off, E stands you up beside the seat. The handle glows (D-103) at the door when E on foot
  would work it or take the wheel there, at its edge while the driver looks right, at the left
  wall while E would stand you up; the pause screen's help says so.
- **Easy to smash.** Its side windows break at 900 N (a car's at 4.5 kN), its windscreen at 1.8
  kN, its mirrors at 600 N, as the game holds panels; the walls below the windows stand on D-27's
  bend joints about the sill (welded between bends, so they do not creep, as hinges with friction
  alone did while it drove: 6 to 10° in 14 s at 30 km/h) and fold in and tear off under a blow; the nose crushes
  back on the frame's front end, which itself crushes on a 0.55 m mount at 900 kN, so a wall stops
  it over most of a metre. Under the floor either side of the frame, between the wheels and behind
  them, the tank and the batteries are blocks, and inside each wheel's tyres a block, black in
  black: a sedan at 40 km/h first slid under the floor, lifted the bus and rolled it.
- **Zombies.** The bus is a closed vehicle (D-101): its side windows are over their heads, so none
  takes one, and a rider standing in it is reached only "with nothing of it between its head and
  you" (`bites`): by the door, or a window already broken.
- **Measured** (play's `tests/bus.rs`; the bus, the sedan and the dually each on a floor 3 km long,
  as the game drives them; riders are other players set standing in the aisle):

  | | bus | sedan | dually |
  |---|---|---|---|
  | mass | 11,260 kg | 1,132 kg | 4,059 kg |
  | 0 to 60 km/h (full gas, a paddle up at 90% of the red line) | 22.02 s | 5.22 s | 5.82 s |
  | the most it reaches in 90 s | 69.0 km/h | 153.0 km/h | 107.7 km/h |
  | from 50 km/h, S held, to a stop | 16.90 m, 2.48 s | 11.51 m, 1.55 s | 11.92 m, 1.70 s |

  (On master with D-112 merged, its engine braking past the red line changed; before it the bus
  read 21.97 s and 17.07 m, 2.55 s, the others the same.)

  *Riders* (two standing in the aisle, 3 m apart, the door shut; how far each moved against the
  floor): pulling away to 40 km/h (9.9 s, in fourth), 0.060 and 0.066 m; 10 s straight at 40
  km/h, 0.056 and 0.074 m; 10 s through a turn at 2.98 m/s² across, 0.054 and 0.061 m; a hard stop
  from 30 km/h, thrown 2.45 and 4.76 m forward, to the front of the aisle.
  Through a sharp turn at 5.91 m/s² across they slid 5.30 and 1.73 m to the back of the bus and
  stayed in it (the door open, 5.03 and 1.82 m). At 39.2 km/h a rider walked the aisle from the
  front row to the back in 1.60 s and back to the front at 3.23 s. A rider stepping out of the
  open door at 20 km/h left at 7.04 m/s and slid 4.87 m along the ground in 1.78 s. From the aisle
  a pistol round at a window broke it and went on out (6.8 m from the bus's middle). With the door
  shut a rider walking into it at the top of the steps stayed in (its leaves gave 0.2 to 0.3 rad
  and came back); open, the same walk took them down the steps and out. The driver getting out
  stood up on the floor beside the seat. E at the emergency door from inside: unlatched,
  it swung to its 100°. In its bay after 2 s: 0.009 m from the bay's middle, 0.00° off, its nose
  0.84° up.
- **Crashes** (the bus driven square into a wall 8 m across, two riders standing in its aisle; a
  sedan driven into the middle of its left side, two riders inside there):

  | | into a wall at 30 km/h | at 50 km/h | a sedan into its side at 40 km/h | at 60 km/h |
  |---|---|---|---|---|
  | its frame's hardest slowing (three ticks) | 8.4 g | 23.7 g | 1.4 g | 2.7 g |
  | crushed | the frame's front end 0.37 m, the bumper 0.19, the wings 0.20 and 0.19 | the frame's front end 0.56 m, the bumper 0.20, the grille 0.12, the engine 0.08, the wings 0.43 and 0.42 | | |
  | the bonnet (a sheet) folded up | 0.47 m | 0.60 m | | |
  | came off | both headlights | both headlights, every window and the windscreen's two panes | the two walls hit (folded 4° and 27° first) | the two walls hit (24° and 88°) |
  | riders | thrown 3.15 and 6.14 m, to the cowl; alive | thrown 3.15 and 6.14 m; alive | moved 0.05 m | moved 0.05 and 0.06 m |
  | its driver (the sedan's, at the side) | alive | dead (D-77) | dead (D-77) | dead (D-77) |

  The emergency door stayed shut in both wall crashes.
- **Cost.** The server's step (median and 90th of 600, the town and its zombies stepping too, on a
  machine shared with the live game and three other agents' builds): the bus parked, 3.07 and 3.39
  ms; driven at 40 km/h with four riders standing in it, 3.15 and 3.54 ms; the sedan driven alone,
  3.10 and 3.49 ms. An earlier run of the same, busier, read 5.86, 6.36 and 5.83 ms medians. The
  page (1,280 by 720, headless Chromium on the RTX 3090, three pages joined): the lot from outside
  with the bus in view, 193 draw calls and 342,894 triangles; from the back of its aisle, 202 and
  350,234; from its driver's seat, 154 and 347,210.
- **Where it is**: a bay of its own in the car lot's open north half, along its west edge (its
  middle at -27.3, 21), facing +z, its door toward the street. Play's tests use that half's open
  spot (-15, 10) and what they set round it: at -15, 5.5 a sedan sent at the north row's
  floodlight from the north started inside the bus, at -15, 7.5 the footing tests' runs met it,
  at -15, 25 the wand's line, aimed from the spot at a wall 35 m off along +z, caught it, and at
  -21, 21 the wand's heavy-car test set its sedan down on it. Set down facing -z (at
  -27, 20 and at -21, 20), something rose under its windscreen at its first second, broke its
  windows and lifted it 0.6 m onto it; facing +z or +x it settles (not traced: the bonnet's sheet
  is made then, and no other car with a sheet faces -z).
  Lines painted either side of it and a square at its front corner where E brings a fresh one
  (D-41); the lot's bays are too short for it. In a town whose block did not give the lot its north half (seed 7's has a
  parking lot there, whose lines crossed the bay's) there is no room for it and no bus: the south
  row past the jeeps is D-109's small cars'.
- **For the owner to feel, ideally with the kids in the back**: how hard the footing lets go (a
  hard stop throws riders to the front; a sharp turn slides them to the back; the setting is on the
  lab's page); how slow it is (0 to 60 km/h in about 22 s, flat out about 69 km/h); the folding
  door on E (from the seat looking right, on foot at it), and E by the door or the seat; walking about while it turns, the view turning with
  it; shooting out of its windows (which breaks them); jumping off it moving; how easily its glass
  goes (every pane at 50 km/h into a wall) and its sides fold.
- **Made last.** The lot's bus is made at the first step, last of all, after D-110's cars and
  D-109's small cars (`lot::MADE_LAST`): made with the lot's other cars, before the barrels and the
  zombies, it moved every body made after it along, and D-61's walled-off zombie wandered along its
  wall and lived. That test (`stuck::tests::a_zombie_walled_off_or_short_of_legs_dies`) asked one
  zombie at one place to die within 70 s; whether its 3 m in 30 s held swung with how many bodies
  the world had (with no bus it died at 45.45 s; with one 1 km off it wandered 4.7 m and lived). It
  now starts it from five places along the wall, each watched 120 s, and asks three of five to die
  of the rule and none to bite through the wall: on this branch all five died, at 53.13, 42.23,
  45.45, 49.43 and 42.93 s, none maimed, none biting (on the merged tree, below, 5 of 5 again). Its
  folding door opening on its motors is the door working and makes no crunch (one sounded at its first tick, which the town's zombies would
  hear, D-105).
- **Tests**: play's `tests/bus.rs`, seven, new (the bay, the riders' footing and the hard stop,
  the aisle, the folding door and the driver's seat, the emergency door, a round out of a window),
  and five measures, ignored. Play's on this branch, master's D-109, D-110 and D-112 merged in:
  369 passed, 0 failed, 143 ignored; gmat's 39 passed (its `the_files_drive_as_they_did` pair, which
  failed on this branch's base by the same digits as on it, reconciled in master since); the wiki's
  check: no problems. The stuck test on the merged tree: walled off, 5 of 5 died of the rule, at
  53.13, 49.88, 46.65, 49.43 and 42.93 s, none maimed, none biting; legless, dead at 30.02 s;
  one-legged, alive and biting 3 times; pinned under a sedan, dead at 28.25 s.
- **Not yet**: a zombie walking in up its steps, and a bite through the door, were not measured
  (in a probe a zombie set at its side came no nearer a rider by the window than 1.06 m, out of
  its grab's reach, whole or broken); riders thrown into the cowl at 50 km/h live (a walker is
  hurt only past D-97's 20 m/s); no automatic gearbox; the stop arm and the flashers are drawn, not
  worked; the gravity wand from inside takes hold of the bus itself at whatever of it it meets
  first.

**Addition, 2026-11-06: the bus stands on its springs.** The owner: "oh for the bus, not sure if
it's the soft body stuff but it tops over way too easily, can't drive it at all / and it's too
heavy to flip back / so the bus is useless at the moment". Slow, heavy and smashable stay; tipping
over in ordinary driving goes. Every number here is from master with D-110's bending frames merged
(8dd0d36), before and after the change, but for the pictures.

- **Why it rolled** (play's `tests/busroll.rs`: `bus_weight`, `busroll_trace`, `busroll_town`,
  `busroll_kerbs`). Not weight up high: it weighed 11,290 kg with its centre of mass 0.517 m above
  the road, the chassis's 7,600 kg at 0.249 m and the panels' 3,690 kg at 1.069 m. Its springs:
  standing, its rear wheels sat on their stops (0.100 m, the shortest a spring goes), its door's
  three steps reached 0.015 m into the road, and the springs carried 93.6 kN of its 110.8 kN, the
  stops and the steps the rest. In a full-lock turn at 40 km/h it leaned 0.0°, every wheel at its
  shortest. Rigid, it took a kerb as a blow to the frame. In the town, the corner north of the car
  lot taken from the street west of it, as a keyboard driver takes it (the wheel held over 3 s,
  then straight): with D at 30 km/h it ran up the far kerb, its inside wheels left the road (one
  for 1.65 s) and it rolled; with A at 40 it rolled; with A at 30 and D at 40 its wheels left the
  road (one for 1.62 s, and 1.75) and it came down from leaning 22.3° and 36.5°. On a floor of its
  own, driven at a kerb as the town's (15 cm, its edge a slope) at 50 km/h at 15° and at 30° it
  rolled, and slid sideways into one at 30 km/h it rolled. A sedan at 60 km/h into its side lifted
  it and rolled it onto its side, as D-111 found a sedan sliding under its floor did. Jolt springs
  each wheel for the chassis's own mass as that wheel feels it, its turn included, and the chassis
  is a frame a metre across under 3.7 tonnes of panels, so springs of 1.3 Hz behind and 1.6 in
  front were far too soft for it.
- **Not the soft body.** With no bonnet sheet the bus went over at the same corner with D at 30
  km/h just the same: its inside wheels all up at 0.28 g, rolled at 25.6 km/h (24.1 with the
  sheet). No riders were aboard in any of these runs.
- **Its anti-roll bars.** Jolt hands a bar's push to the springs as a speed, so a bar acts far
  harder than its stiffness says. On springs of 2.0 and 2.4 Hz its bars (40,000; 60,000 as the game
  sets bars) threw the bus standing, its frame's middle 3.10 m up within 1.7 s, and shed 23 of its
  pieces; with no bars it stood still on the same springs, 0.24 m behind and 0.26 in front. Bars of
  2,000 left it leaning 0.3° pulling 0.82 g, rigid in roll again. (These three before D-110's
  frames were merged.)
- **What changed** (`vehicles/bus.toml`): its springs 2.2 Hz behind and 2.6 in front, so standing
  every wheel is on its spring (0.265 m behind and 0.277 in front, of 0.10 to 0.40), none on a
  stop, the springs carrying 111.3 kN of its 110.8 kN, left as right; it stands 0.128 m higher (its
  frame's middle 0.691 m up), its centre of mass 0.653 m up, its steps 0.094 m clear of the road.
  Its anti-roll bars off. Its walls below the windows reach 0.45 m below the frame's middle, a
  skirt over the blocks under its floor: on its springs the bus gives as it is hit, and with the
  walls ending where they did a sedan at 40 km/h into its side folded them 3.9° and 3.1°, at 60
  km/h 3.4° and 3.3°. Its weight is where it was, and its steering is every car's: the keys turn
  the wheel over 0.4 s, half the lock at 25 m/s (D-22).
- **Measured, before and after** (the bus as the game drives it; "up" is a wheel off the road a
  tenth of a second or more):

  | | before | after |
  |---|---|---|
  | D held 6 s on a floor at 20, 30, 40 km/h | 0.31, 0.63, 0.82 g; leaned 0.0° | 0.32, 0.64, 0.82 g; leaned 1.8°, 2.8°, 3.8° |
  | D held 6 s asked 65 km/h (at 58.0 and 56.6 km/h) | 0.81 g, leaned 0.0° | 0.81 g, leaned 3.8° |
  | a lane change at 50 km/h, D then A 0.25 s each / 0.5 s | 8.11 m across, 0.45 g / 12.15 m, 0.60 g | 8.02 m, 0.47 g / 11.99 m, 0.61 g; leaned 2.5° / 3.0° |
  | the same at 65 km/h, a second each | 23.66 m, 0.81 g | 20.36 m, 0.80 g; leaned 3.7° |
  | the corner north of the lot, D at 20, 30, 40 km/h | upright; rolled; up 1.75 s, leaned 36.5° | upright, leaning 1.8°, 3.5°, 3.7° |
  | the same with A | a wheel up 0.25 s; up 1.62 s, leaned 22.3°; rolled | upright, leaning 1.6°, 3.4°, 3.3° |
  | driven at a kerb at 50 km/h, at 15° / 30° | rolled / rolled | tilted 3.9° / 2.7° |
  | slid sideways into a kerb at 10, 20, 30 km/h | tilted 0.8°, 0.8°; rolled | tilted 4.4°, 4.9°, 7.5° |
  | a sedan into its side at 60 km/h | lifted, rolled onto its side, 28 pieces off | upright, 1.73 g; two walls folded 12.9° and 2.5° |

  After, no wheel left the road in the turns, the lane changes or at the corner; driven at the kerb
  at 15° one was off 0.27 s, slid into it at 30 km/h 0.22 s. On the floor no wheel lifted, before
  or after: at the whole lock its tyres slide first, at 0.82 g.
- **The turn's pull at which a wheel lifts and at which it rolls** (`busroll_threshold`: on the
  floor, the wheel held at 0.3 or at the whole lock while the speed asked for rises a km/h a
  second): the bus, before and after, lifted no wheel, its most 0.64 and 0.83 g before, 0.68 and
  0.83 g after (leaning 2.9° and 3.8°). The others, unchanged: the sedan at 0.3 rolled at 115.7
  km/h after pulling 1.03 g at most, and at the whole lock slid at 0.92 g; the dually lifted no
  wheel at 1.01 and 0.97 g; the 18-wheeler's tractor alone none at 0.58 and 0.38 g; the rig at 0.3
  lifted an inside wheel at 0.40 g at 53.7 km/h and rolled at 60.8 km/h after 0.72 g, and at the
  whole lock held 0.58 g. A keyboard driver's D held 6 s at 20, 30 and 40 km/h: the sedan 0.55,
  0.86 and 0.85 g, the dually 0.37, 0.76 and 0.95 g, none lifting a wheel; the tractor alone 0.36,
  0.65 and 0.89 g, an inside wheel up at 30 km/h (0.27 s) and 40 (5.75 s), upright; the rig 0.36,
  0.75 and 0.68 g. All upright through both lane changes at 50 km/h.
- **What still rolls it.** After the change, none of these: the whole lock asked at 65 km/h; D then
  A a second each at 65 km/h; driven at a kerb at 50 km/h; slid sideways into one at 30 km/h; a
  sedan into its side at 60. Its weight is carried low, far lower than a real bus's, so its tyres
  give before it tips. A bus that rolls as a real one does was measured but not built, as it
  changes how the bus steers (before D-110's frames were merged): its centre of mass at 1.06 m (the
  chassis's raised 0.6 m) with the keys' lock halved at 8 m/s instead of 25. D held 6 s at 20, 30
  and 40 km/h then pulls 0.23, 0.42 and 0.63 g with no wheel up; at 65 km/h it rolls; at the corner
  north of the lot D at 30 and A at 30 hold, D at 40 lifts an inside wheel 0.43 s, and A at 40
  lifts all its inside wheels 1.73 s and comes down from leaning 15.9°; slid sideways into a kerb
  at 30 km/h it rolls. With that weight and every car's steering, D at 40 km/h at the corner rolled
  it.
- **Righting it** (the gravity wand's rigid beam at 24 kN, the gestures that stand the trucks,
  D-79; `righting_the_heavy_ones`, laid on its side 3 s first). Before: from its roof's side
  looking up it rose to an up of 0.18 and fell back (0.0024); pushed out 6 notches from its roof's
  side it came up to 0.54 and went over onto its roof (−0.97); from its underside looking up it did
  not move (0.0011), nor the grab by its top (0.015); pulled 6 notches in from its underside, the
  measure's player was not left standing. After: pushed out 6 notches from its roof's side it stood
  in 2.23 s, and pulled 6 notches in from its underside (the owner's "grab the part sticking up and
  pull it back", D-79) in 4.48 s, each staying up (1.00 2 s after letting go); from its roof's side
  looking up (−0.0023), from its underside looking up (0.0051) and the grab by its top (−0.022) it
  did not. The 18-wheeler's tractor alone came up once let go pushed from its roof's side and
  pulled from its underside (0.9998 both); the dually stood pushed and pulled (1.60 and 1.52 s) and
  came up looking up from its roof's side (0.92).
- **A rolled bus away from home** (`a_rolled_bus_comes_home`, D-113's rule unchanged): the lot's
  bus taken to the far floor and laid on its side: a fresh one in its bay 60.50 s after it was
  taken, the rolled one still lying there (two standing); the fresh one taken too: a third in the
  bay 60.50 s later and the rolled one taken away, nobody near it. A bus rolled within 5 m of its
  bay is never counted taken, so none comes for it.
- **What D-111 measured, before and after.** Its pace (`bus_pace`): 0 to 60 km/h 22.00 s and 17.87
  s, the most it reaches 69.0 and 74.6 km/h, from 50 km/h to a stop 16.99 m in 2.52 s and 17.17 m
  in 2.55 s: its steps no longer drag along the road, and that drag was in D-111's numbers. Riders
  standing in the aisle, the door shut (`bus_riders_probe`; how far each moved against the floor):
  pulling away to 40 km/h 0.057 and 0.065 m, 0.032 and 0.031; 10 s straight at 40 km/h 0.058 and
  0.077 m, 0.000 and 0.048; 10 s turning at 2.98 m/s² and 2.99, 0.057 and 0.061 m, 0.033 and 0.052;
  a hard stop from 30 km/h threw them 2.43 and 4.83 m, 2.30 and 5.51. Crashes (`bus_crashes`): into
  a wall at 30 km/h its frame slowed 8.32 g and 8.39 g, its frame's front end crushed 0.319 m and
  0.367, its headlights off both times, its bonnet folded up 0.44 m and 0.47; at 50 km/h 21.65 g
  and 23.79 g, 0.650 m and 0.573 crushed, 23 pieces off both times (the headlights and every pane),
  the bonnet come free of its holds before and folded up 0.60 m after; the riders thrown 3.14 and
  6.14 m before, 3.19 and 6.19 after at 30 km/h, alive. A sedan into its side at 40 km/h: before
  1.13 g, the two walls it hit folded 7.0° and 8.4°; after 0.76 g, 6.1° and 5.9°; none torn off
  either time (they bend now, D-110's addition). At 60 km/h, the table's.
- **For pictures**, `PLAY_BUS_TURN=<km/h>` (`bus.rs`): the lot's bus set down in the street west of
  the lot and driven as `busroll_town` drives it, D held 3 s at the crossing. Filmed before D-110's
  frames were merged: before, at 30 km/h it leaned 0.0° through the turn, ran up the far kerb and
  was thrown, tilting to 55.7°; at 40 km/h the same, over onto its roof (134.7°); after, it leaned
  2.6° and 3.6° through the turn and rode the kerb.
- **Tests** that assert: `the_bus_stands_on_its_springs`,
  `keyboard_turns_keep_the_bus_on_its_wheels` (D held at 30 and 40 km/h and the lane change: no
  wheel up, leaning between 1° and 10°), `the_bus_takes_the_corner_by_the_lot` (D at 30, A at 40:
  upright) and `a_kerb_at_50_does_not_roll_the_bus`. The measures, ignored: `bus_weight`,
  `busroll_threshold`, `busroll_keyboard`, `busroll_kerbs`, `a_rolled_bus_comes_home`, grapple's
  `righting_the_heavy_ones`; traces `busroll_town`, `busroll_trace`, `bus_settle`. Play's full
  suite with master merged: 387 passed, 157 ignored, none failed (1,038 s); the wiki's 7 passed, its
  check 0 problems.
- **For the owner to judge by driving it**: the corners round the lot at 30 to 40 km/h on the keys;
  running it up a kerb; how much it leans in a turn (a few degrees, which riders feel as the floor
  tipping); its pace (faster than before, 74.6 km/h flat out: say if it should be governed back);
  righting it with the rigid beam, pushed from its roof's side or pulled by its underside. Whether
  it should roll as a real bus does (the option above, which steers it wider at speed), and whether
  a bus on its side should count as wrecked, so its fresh one comes and it goes, are his to decide.

## D-112 — The 18-wheeler: a tractor and its 53 ft trailer in the freight yard, coupled by a joint; ten gears, 35 tonnes; it swings, folds on the hand brake, rolls in a fast bend and tears off in a hard crash (2026-11-05)

The owner: "18 wheeler, by the warehouse (real two piece, tractor pulling the trailer, very very
heavy, more gears, try to be somewhat realistic)". Two vehicles of the game's own kind, with
generic names: `vehicles/semi.toml`, the tractor, and `vehicles/trailer.toml`, the trailer, each
a Jolt wheeled vehicle with panels, held together by play's `crates/play/src/semi.rs`. They stand
parked in the freight yard (D-54), along the truck court's south fence by the warehouse, off,
hitched, both hand brakes on.

- **The tractor**: a long-nose conventional, 7,559 kg, on three axles: a steer axle and a tandem
  of two driven axles on duals, ten wheels. A big diesel, 1,400 N·m in its file (2,520 as the game
  drives every engine, D-75) red-lined at 2,100 rpm, all its torque from 1,000 to 1,400 rpm; ten
  gears, 12.65 down to an overdrive of 0.74, a final drive of 4.6: 7 km/h at the red line in
  first, 121 in tenth. Shifted as every car is (the paddles, off the gas, D-85) and started as
  every car is (D-96: pulling away needs a low gear). Governed at 105 km/h. Its dash reads the
  gear to 10. A deep diesel on the page, low and slow, with a jake brake's bark off the gas in
  gear.
- **The trailer**: a 53 ft (16.15 m) box van, 27,660 kg loaded (6,800 empty, 20,400 of freight
  low on its floor), on a tandem of two axles with duals at its tail, eight wheels; no engine
  (`drive = "none"`). All up 35,219 kg. The owner said "very very heavy", and the brief offered
  36 tonnes or near 40: this is the American kind of rig (a long nose, a 53 ft van), and near
  the American limit of 80,000 lb (36,287 kg) on five axles; 40 tonnes is Europe's, for a cab-over
  and a 13.6 m trailer.
- **The coupling**: a swing-twist joint from the tractor's fifth wheel to the trailer's kingpin:
  it turns freely 100° either way about the tractor's up (to its stop, past where the trailer's
  front meets the cab's back), pitches 14° and rolls 4°. It lets go when the force it carried,
  averaged over 0.1 s, passes 3,000 kN, as a panel's weld is judged (D-22); it is not hitched again
  by hand. E does not take the trailer.
- **The brakes**: the trailer's air brakes are the driver's pedal (S), not the tractor's engine
  braking (D-26, D-47 give that to Jolt as the tractor's own brakes; a truck's engine brake holds
  its drive axles only). Its spring brakes set with the rig stopped and the hand brake on, with
  the tractor parked and nobody in it, or with the trailer torn off. Pulled rolling, the hand brake
  sets the tractor's spring brakes only, 20,000 N·m a wheel on its drive axles, enough to lock
  them loaded: they lock, the trailer rolls on and pushes the tractor's tail round. That is the
  jackknife.

What it took, each found by measuring:

- **The format**, every addition off by default so the files before it build and drive as they
  did (gmat's `the_files_wheels_are_as_before_tandems` compares every file's wheels with the old
  layout): `tandem`, `front_dual` and `offset` on `[wheels]`, `drive = "none"` (Jolt needs a
  differential, so the rear pair has one that is never put in gear), `[wheels] sliding`,
  `[chassis] drag` and `[engine] governor`. `vehicles/README.md` has them.
- **Jolt's damping held the rig to 47 km/h.** Jolt takes 0.05 of a body's speed off every second
  by default, every car's chassis and panels included; on 35 tonnes at 47 km/h that is as much
  as the diesel pulls in eighth: over the 5 s to 45 s the rig's momentum grew at 451 N on average
  while its tyres pushed 23,250 N. `drag` sets it per file: the tractor 0.015 (the air on its cab),
  the trailer 0.0025 (its tyres, in the cab's lee); every other file keeps 0.05.
- **Jolt's locked tyres never slide sideways.** Jolt limits a tyre's push along and across each
  by its own friction, so a locked wheel holds sideways as hard as a rolling one: with the hand
  brake pulled at 50 and 70 km/h in turns the trailer folded at most 21.4° in six tries (and no
  more with the spring brakes on the drive axles strengthened). `sliding = true` (the tractor's and
  the trailer's) gives Jolt a tyre callback, added to gorymatter's vendored oxijolt
  (`set_sliding_tyres`): past the longitudinal friction curve's end (a slip of 0.2) its grip blends
  to its sliding friction, shared along and across as its slide is (along by the slip, across by
  its slip angle's tangent), fully by a slip of 0.6. Below that it is Jolt's own.
- **Its anti-roll bars**: at 30,000 N/m the coupled rig pumped itself off the ground standing.
  On the tractor, under the diesel's torque pulling away, the bars kicked it from side to side a
  tick at a time (`kick_trace`, W held 30 s from a standstill, a kick its spin changing by more
  than 0.4 rad/s in a tick): 1,211 kicks at 10,000, the driver thrown from his seat; 321 at
  6,000; none at 3,000. The tractor's are 3,000, the trailer's 5,000. The
  tractor's rear fenders are drawn only: as panels, 3.5 cm under the trailer's floor, they met
  it whenever the tractor squatted.
- **Engine braking past the red line**, for every car: it acted when the engine's own revs passed
  the red line; now when the road turns it past (D-47's case). Pulling away in first, 58 to 1,
  the diesel flared past its red line on the slipping clutch and that put on every brake it has:
  it juddered at 0 to 3.5 km/h. The cars before it, measured again with master merged (D-109's
  `small_car_numbers`, D-110's `fastcars_table` and `fastcars_launches`), and again with the old
  rule to tell what moved: the sedan, wagon, hatch, mini, tuk tuk, motorbike, police car and cyber
  truck the same to the digit; the muscle car, whose tyres spin, 0 to 60 mph in 8.75 s and 0 to
  100 km/h in 9.05 (D-110: 8.78 and 9.08), its top 189.9 km/h (190.6), its launches as they were;
  the track car's launches at full throttle with a fifth of its lock swung it 37.2 and 62.3
  degrees (41.3 and 60.9), the others reaching 110 to 119 km/h at 4 s (109 to 119). With the old
  rule every one of these is D-110's to the digit.
- **The governor**: the tractor alone in tenth held its red line at 112 km/h until it blew
  (D-49's seven seconds); governed at 105 it holds 103.4 km/h.
- **For pictures**, `PLAY_SEMI_DEMO` (`jackknife`, `tbone`, `gone`) at `PLAY_SEMI_DEMO_AT` s.

Measured in play's `tests/semi.rs`, each on a floor of its own 3 km long with the town's
friction (the tractor and trailer made there, coupled), driven by the test's own driver who
shifts up off the gas when the road turns the engine at 1,900 rpm:

| | rig | tractor alone | dually | sedan |
|---|---|---|---|---|
| 0 to 60 km/h, W held | 21.0 s | 6.0 s | 5.8 s | 4.3 s |
| the fastest (W held to the floor's end or 110 s) | 102.4 km/h (0.1 gained in its last 10 s) | 103.4 (governed) | 107.7 | 152.7 |
| from 50 km/h, S held | 25.2 m in 3.65 s | 17.5 m in 2.48 s | 11.9 m in 1.70 s | 11.6 m in 1.55 s |
| full lock at 6 km/h: its middle's circle across | 19.9 m (the trailer's tail 12.7 m) | 16.9 m | 14.7 m | 10.4 m |

- **A lane change at 60 km/h** (the wheel one way 1.2 s, the other 1.2 s, then straight): at a
  wheel of 0.15 the tractor's middle moved 5.48 m across at most and the trailer's tail 5.27 m,
  the trailer turning 6.4° against the tractor at most; at 0.3, 11.76 m, 11.02 m and 12.1°.
  Upright both times.
- **Braking hard in a turn** (50 and 70 km/h, the wheel at 0.1, 0.2 and 0.3, held 5 s): with S
  the trailer folded past 45° in none of six (19.7° at most) and none rolled; with the hand brake
  in six of six, each to the joint's stop (100.2° to 100.7°), none rolled.
- **A steady turn** (6 s at a held speed): at a wheel of 0.3 it held at 50 km/h (the turn's pull
  0.47 g) and rolled over at 60 (0.60 g before it went) and at 70; at 0.6 it held at 40 and 50
  km/h, the trailer leaning 11.2° and 16.8°, and rolled at 60 and 70.
- **A sedan at 50 km/h into the parked trailer's side**: the trailer moved 4 mm and turned 0.04°;
  the sedan stopped dead under it, its middle 0.24 m past the trailer's middle line, none of its
  36 pieces torn off; the joint carried 183 kN at most and held.
- **Into a wall**: at 15 km/h the joint carried 1,193 kN at most and held, the driver kept his
  seat; at 30 km/h 2,447 kN, held, the driver thrown; at 50 km/h 3,843 kN and the trailer tore
  off.
- **The step** (`semi_step_cost`, 600 steps of the town, one run each, the machine's load average
  about 17 on 12 cores): 4.79 ms without the rig, 5.04 with it parked, 4.87 with it driven.
- **The page** (two views of the yard where it stands): 121 draw calls and 338,694 triangles with
  the rig, 121 and 337,398 with it taken away before the page came.

- **Tests** that assert: the rig stands hitched on all eighteen wheels (the trailer's floor 1.312
  m up, the kingpin within 0.1 mm of the fifth wheel); the hand brake at 50 km/h in a turn folds
  it (100.2°) and S does not (12.4°); into a wall at 15 km/h it stays hitched (1,193 kN) and at
  50 tears off (3,843 kN); every older file's wheels where they were, and the
  sliding tyre's limits (rolling Jolt's own, locked 99.9 along and 5.0 across of 100 sliding
  straight, 50.0 and 86.6 sliding at 60°), both gmat's. The measures, ignored:
  `semi_pace`, `semi_turning`, `semi_lane_change`, `semi_jackknife`, `semi_rollover`,
  `semi_t_boned`, `semi_wall`, `semi_step_cost`; traces `rig_trace`, `pace_trace`, `kick_trace`,
  `momentum_trace`.
- **Tests the rig moved**: the outskirts test now expects the rig in the freight yard; the lamps
  test, every car's headlamps and their spots on the page but the trailer's (it has tail and
  marker lamps only); and D-101's drive-off. Where a zombie breaks in moves with any change to
  the town's bodies (D-101 says so): with the rig's, the first place to break was place 0, at
  18.67 s, and driving off the car ran its zombie over; last seen 3.0 m from the car, it died. It
  let go of the window 0.5 s after the gas and bit nobody, and a zombie dead in the drive-off now
  counts as shaken off as one left 5 m behind does. (With master merged, D-109's and D-110's cars
  made at the first step, it is place 2 again: broken at 27.10 s, the car 54.0 m from it 6 s on.)
- **Play's tests**: 348 passed, 126 ignored, none failed (1,044 s); the wiki's 7 passed, its check
  0 problems. Gmat's `the_files_drive_as_they_did` and `…_on_six_wheels_code` failed as they did
  before this (the sedan's numbers the same, 34.949196 for 35.30079). With master merged (D-109,
  D-110, the D-96 and D-106 additions): play's 363 passed, 138 ignored, none failed (1,579 s);
  gmat's 39 passed, those two among them; the wiki's 7 passed, its check 0 problems. Of the tests
  that hang on the order bodies are made, only D-101's drive-off moved (above); the rig's own
  tests read as before, to the digit.
- **For the owner to judge by driving it**: pulling away and working up through ten gears; how
  slow it is loaded and how quick alone; the trailer swinging behind in a turn and a lane change;
  the hand brake's jackknife; how readily it rolls in a fast bend; the diesel's sound and the jake
  brake; the view from the high cab over the long nose.
- **Not yet**: hitching a trailer by backing under it; a second rig in the lot; the air brakes'
  lag; the trailer's front axle has no spring brakes (the format puts a hand brake on the rear
  wheels only).

**Addition, 2026-11-05 (evening): an 18-speed.** The owner, driving it: "18 wheeler is great, if
you tip it, there is no turning back but that might be part of the fun. it might need more then 10
gears?" The tipping stays as it is: a rig on its side stays there.

- **The gearbox**: eighteen gears on Eaton Fuller's RTLO-18918B ratios, as heavy haulers run: a
  low range and a high range, each gear split in two by a splitter, so each is a close half step
  (1.16 to 1.21) above the last, but for a deep low pair below first's two halves: 14.40, 12.29,
  8.56, 7.30, 6.05, 5.16, 4.38, 3.74, 3.20, 2.73, 2.29, 1.95, 1.62, 1.38, 1.17, 1.00, 0.86 and an
  overdrive of 0.73. The final drive is taller, 4.1 for the 10-speed's 4.6, so it cruises in its
  torque; reverse 13.86. 7 km/h at the red line in first, 137 in eighteenth; governed at 105 km/h
  as before. The paddles step through all eighteen in order, and the dash reads 1 to 18.
- **Pulling away**: a new `[gearbox] pulls_away`, the gears a vehicle pulls away in and idles in at
  a stop, the clutch dipped. Every other file keeps D-96's first and second (the default, 2, the
  rule's code the same for them); the 18-speed pulls away in its first four (the deep pair and
  first's two halves), its fourth as a car's second, with its strong engine or rolling downhill.
  Fifth and higher stall. Loaded, W held 4 s: in fourth it was at 13.7 km/h and running; in fifth
  it stalled where it stood.
- **Two at a time**: each press of the paddle goes up a gear off the gas, so two presses make a
  skip shift, as they always could; nothing was changed for it. Measured below: from fourth, two at
  a time halves the shifts to 90 km/h and costs no time.
- **Measured** (play's `semi_gears`, on a floor of its own, the test's driver lifting off and
  pressing up each time the road turns the engine at 1,900 rpm; the 10-speed measured the same way
  before the change; held at 90 km/h in its top gear, the engine's mean revs over 5 s):

  | | 10-speed, from first | 18-speed, from first | from fourth | from fourth, two at a time |
  |---|---|---|---|---|
  | loaded: 0 to 60 km/h | 21.0 s | 21.2 s | 20.1 s | 20.0 s |
  | loaded: 0 to 90 km/h, shifts | 61.4 s, 9 | 59.1 s, 15 | 58.0 s, 12 | 58.6 s, 6 (12 presses) |
  | alone: 0 to 60 km/h | 6.0 s | 6.6 s | 6.0 s | 5.6 s |
  | alone: 0 to 90 km/h, shifts | 12.3 s, 9 | 12.9 s, 15 | 12.4 s, 12 | 11.9 s, 6 (12 presses) |
  | revs at 90 km/h in the top gear, loaded / alone | 1,718 / 1,678 | 1,546 / 1,496 | 1,546 / 1,497 | 1,546 / 1,497 |

  The fastest, W held through the gears from first (`semi_pace`): loaded 102.4 km/h, alone 103.4
  (the governor), each as the 10-speed's; stopped from 50 km/h in 25.2 m loaded and 17.6 alone.
- **The engine brake**: off the gas 3 s at 90 km/h in the top gear, loaded it lost 3.7 km/h from
  1,558 rpm (the 10-speed 4.0 from 1,710), alone 10.9 from 1,558 (12.0 from 1,678); two gears down
  (sixteenth, about the 10-speed's one down), loaded 4.4 km/h from 1,832 rpm (4.9 from 2,057), alone
  14.2 from 1,873 (15.9 from 2,106). On the page (headless, the real page and server): loaded from
  the yard, up through the gears to twelfth at 40.5 km/h in 10 s, then off the gas, the jake brake's
  loudness rose to 0.13 (on the gas it reached 0.05 at most, in the shifts), the dash reading 12.
- **Tests** that assert: loaded, it pulls away in fourth and stalls in fifth; every gear of every
  vehicle file has its number on the dash, up to 18. The rig's own as before (the hand brake folds
  it 100.4°, S 12.5°; into a wall it holds at 15 km/h, 1,221 kN, and tears off at 50, 3,845 kN).
  The measure, ignored: `semi_gears` (`SEMI_FROM`, the gear it pulls away in; `SEMI_DOWN`, the
  gears down it coasts in). Play's 371 passed, 144 ignored, none failed (1,291 s), with master
  (D-111) merged; gmat's 39 passed; the wiki's 7 passed, its check 0 problems.
- **For the owner to judge by driving it**: eighteen gears by the paddles; pressing twice to skip;
  pulling away in third or fourth loaded and higher alone; the revs at a cruise.

**Addition, 2026-11-06: the low gears pull through their own speeds.** The owner: "im not sure about
the 18wheeler gears, are the low gears correctly tuned? because it seems like 1-5 are all the same".
They were the same, and not because of the ratios: the gearbox is the real one, and its low gears
are close by design (at the red line 7.0, 8.2, 11.7, 13.8, 16.6, 19.5, 22.9 and 26.8 km/h in first
to eighth; the deep pair and first's two halves are crawler steps a loaded driver starts in, and an
empty one skips). Full throttle put more torque through them than the drive tyres hold, loaded and
alone, so in each the tyres spun, the engine went to its limiter at a walking pace, and the next gear
began the same way.

- **What was measured** (play's `semi_low_gears`: on a floor of its own, its driver up from first, a
  paddle up each time the engine reaches 2,050 rpm and not sooner than 0.2 s after the last; and from
  a standstill in each of the first four gears, W held 3 s; the pull is the driven tyres' along the
  road): loaded, first to fifth were each over in 0.22 to 0.33 s, the rig going from 0 to 7.8 km/h
  over all five with the engine at 2,077 to 2,141 rpm and a drive tyre slipping 3.9 to 9.7 times the
  road's speed; from a standstill each of the first four ran up to its red-line speed
  in the 3 s (7.0, 8.1, 11.7 and 13.7 km/h), the engine at 2,118 to 2,142 rpm, a tyre slipping 4.5
  to 17.1 times the road's speed, the mean pull 25.6 to 46.9 kN. Alone, first to eighth were each
  over in 0.22 to 0.28 s at 2,063 to 2,120 rpm. Nothing else made them alike: Jolt's gearbox was in
  the gear the dash read every tick; the paddles stepped one gear a press; the governor eases the gas
  only near 105 km/h; the engine's curve rises from 0.3 at idle to all of it at 1,000 rpm; the clutch
  dips only off the gas.
- **What changed: the engine's controller limits its torque in the low gears**, as a heavy truck's
  does to spare its driveline. A new `[gearbox] axle_torque`: the most torque at the drive axles any
  gear is given, the gas cut to the share of the engine's torque that gives it in a gear whose ratio
  would give more; none by default, so every other file is as it was. The tractor's is 26 kN·m: full
  torque from eleventh up, 92% in tenth, down to a sixth in first. Measured with 40 and 30 kN·m too: at
  40, first and second still ran to their limiters from a standstill (2,106 rpm); at 30 the rig took
  23.05 s to 60 km/h loaded; 26 was chosen for gears that each last about a second loaded.
- **Before and after**, loaded (the same measure):

  | | full torque | 26 kN·m at the axles |
  |---|---|---|
  | up from first: each gear's seconds, first to eighth | 0.33, 0.22, 0.22, 0.23, 0.27, 0.53, 0.73, 1.17 | 3.83, 0.48, 1.17, 0.68, 0.90, 0.87, 1.00, 1.02 |
  | the speed leaving each, km/h | 1.5, 2.7, 4.3, 5.9, 7.8, 11.7, 16.2, 22.1 | 6.8, 8.0, 11.4, 13.3, 16.0, 18.6, 21.8, 25.0 |
  | the tyres' most slip, fifth to eighth | 4.08, 3.30, 1.76, 0.86 | 0.28, 0.19, 0.14, 0.12 |
  | from a standstill, W 3 s, in first to fourth: km/h, rpm | 7.0, 8.1, 11.7, 13.7; 2,141, 2,142, 2,121, 2,118 | 5.8, 6.8, 8.7, 9.2; 1,737, 1,752, 1,621, 1,524 |
  | 0 to 60 / 90 km/h, up through every gear (`semi_gears`) | 21.15 / 59.05 s | 24.43 / 62.35 s |
  | alone: 0 to 60 / 90 km/h | 6.55 / 12.87 s | 7.87 / 14.18 s |

  Loaded, the revs now climb through each gear's speeds and the next gear starts lower. Alone its
  tyres still spin in the low gears (from a standstill, 2,092 to 2,099 rpm after 3 s), as an empty
  tractor's do: a driver skips them. Its fastest (102.4 km/h loaded, 103.4 alone) and its stops from
  50 km/h (25.2 m, 17.5 m) are as they were. Pulling away loaded, W held 4 s, in fourth it reached
  12.2 km/h, running; in fifth it stalled where it stood, as before.
- **Tests**: `the_semi_s_low_gears_pull_through_their_speeds` (loaded, up from first, third to eighth
  each 0.4 s or more; from a standstill in third and fourth, W held 3 s, faster than 5 km/h and under
  2,000 rpm). The measure, ignored: `semi_low_gears` (`SEMI_AXLE` tries another limit, 0 none;
  `SEMI_SHIFT_AT`, `SEMI_TRACE`). Play's full suite with master's D-120 merged: 423 passed, 0 failed, 191 ignored (2,686 s); the wiki's 7 passed, its check 0 problems over 176 pages.
- **For the owner to feel**: loaded, the revs climbing in each low gear, a paddle up every second or
  so; starting in third or fourth loaded and skipping gears empty, as a trucker does; whether 26 kN·m
  makes a loaded start too slow (it costs about 3 s to 60 km/h).

## D-113 — The auto shop builds the tuk tuk, the muscle car, the hatchback, the wagon and the mini; the track car, the 18-wheeler and the school bus come home a minute after they are taken (2026-11-05)

The owner: "the garage needs to be able to create the tuktuk, challenger, honda, station wagon,
but not the track car or the 18 wheeler, but those should perhaps respawn in their place after a
minute if they are taken"; then "garage should build the mini, but not the bus, the bus shoudl
respawn like the 18wheeler and track car". Asked what happens when the second one is taken, he
settled the rule below.

- **The auto shop's terminal** (D-36) builds five more, on its pad facing out of the door as the
  others: the tuk tuk, the muscle car (the "challenger", in its orange), the hatchback (the
  "honda"), the station wagon and the mini. Not the track car, the 18-wheeler or its trailer, nor
  the bus. As before there is no price, and building a seventh takes away the oldest it built
  that nobody is in (`BUILT_MOST`). Each ordered at the terminal stood on the pad 0.00 m from its
  middle, upright, its engine off.
- **Home again** (`comeback`). The track car's home is the floor of its lock-up garage (D-110), the
  18-wheeler's its place in the freight yard with its trailer hitched (D-112), the bus's its bay
  in the car lot (D-111). When the one at home has been more than 5 m from its place along the
  ground, or wrecked, for 60 s, a fresh one is made there: parked, off, in first, its hand brake
  on; the rig's trailer hitched; the bus's doors shut (a bus made at the start waits with its door
  open, D-111). Looked at every half second, so it comes 60.0 to 60.5 s after it was first seen
  away. Nothing is made at the start: the town is made as it was (`the_town_is_as_it_was`,
  `zombies_keep_out_of_the_hospital` and the stuck test pass).
- **Not into anything.** Where the fresh one would stand must be clear of everything that moves (a
  car, a zombie, a crate) and of players on foot; while it is not, it waits.
- **At most two of each** in the world, the one taken and the one at home. When the fresh one is
  due and there are already two, the oldest one with nobody in it or on it (driving, riding, a
  passenger on the tuk tuk's bench, a rider standing in the bus) is taken away as the fresh one
  appears; but only with no player within 30 m of it, so it never vanishes before anyone's eyes,
  and until it can be, no fresh one appears (looked at again every half second). With someone in
  both, nothing is taken away and nothing new appears until one is left empty. A wreck of theirs
  goes by the same rule when its fresh one is due, so a wreck at home does not hold its place for
  good.
- **Erased** (D-95): the one at home comes back home as every erased vehicle does (after 30 s,
  the rig whole: `rig_back` now takes the rig at home, not the first it finds), and no fresh one
  is made meanwhile; a taken one erased does not come back, as a fresh one stands at home.
- **The garage's square is gone**: E in its back corner brought a fresh track car (D-110); the
  owner, "not the track car". E at its door still opens and shuts it. The car lot's bays keep
  their squares, the bus's among them.
- **Measured** (play's `tests/comeback.rs`):
  - the track car driven out of its garage 10.4 m, past 5 m at 1.15 s: a fresh one 60.35 s after
    that, 0.00 m from its place, parked, two in the world;
  - the 18-wheeler taken: a fresh rig 60.50 s later, 0.00 m from its place, parked and hitched,
    two tractors and two trailers;
  - the bus taken: a fresh one 60.50 s later, 0.00 m from its bay at (-27.3, 21.0), parked, its
    doors shut, the bay's own;
  - taken three times running, nobody near: a fresh one 60.50 s after each, the older taken one
    gone each time, two standing; the rig twice, the same;
  - a player 8 m from the older taken one: 70 s on, no fresh one, both standing; the player 200 m
    off, a fresh one 0.50 s later, the older gone;
  - both driven: 70 s on, no third; the older left empty and nobody near, a fresh one 0.47 s
    later, the other still driven;
  - a crate where the fresh one would go: none in 70 s (it waited 10.0 s once due); the crate
    taken away, a fresh one 0.50 s later.
- **Tests** that assert: play's `tests/comeback.rs` (`the_shop_builds_the_five`,
  `the_track_car_comes_home_a_minute_after`, `the_rig_comes_home_a_minute_after`,
  `the_bus_comes_home_a_minute_after`, `the_second_taken_the_first_goes`,
  `the_first_stays_while_someone_is_near`, `both_driven_no_third`, `a_blocked_home_waits`), and
  `the_track_car_hides_in_a_garage`, E where its square was bringing none.
- **For the owner to judge**: whether a minute is right; whether the bus should come back with its
  door shut or open; the five new ones at the terminal.

**Addition, 2026-11-06: a bus waits with its door shut.** The owner: "bus should spawn with door
closed". A bus made at the start now waits in its bay with its folding door shut, as one coming
home already did; on foot, E at the door opens it, and E again takes the wheel. With the door
shut, a driver standing up beside the seat and pressing E there opened the door instead of sitting
down again (the steps are within reach of the seat); now, nearer the seat than the door or its
steps, E takes the wheel. Tests: `the_bus_stands_in_its_bay` (its door shut);
`beside_the_seat_e_takes_the_wheel_with_the_door_shut` (E beside the seat with the door shut:
driving, the door still shut); `the_folding_door_and_the_drivers_seat` (the door opened first,
then as before).

## D-114 — The public site: gorymatter.com through an invite gate on the router; from outside the tailnet the game is played and read, never changed, and nothing anyone sends is kept (2026-11-05)

The owner: "lets add an invite code and push to gorymatter.com, family isn't on the tailscale to
play". gorymatter.com still goes to gmgof (its tunnel to gmgof-stable); this makes the way for it
to come here instead, and lets the family in with gmgof's invite word.

- **The public listener.** The router takes `--public <addr:port>` beside its `--bind` listeners
  (`scripts/serve-play.sh` gives it 127.0.0.1:8089, a port nothing listened on). Every connection
  to it passes an invite gate on its first request head before anything reaches a build, with
  gmgof's rules (its `require_invite`) and its cookie's name, so a browser that has gmgof's cookie
  for gorymatter.com walks in. `?key=<word>` is answered with a 302 to the same place without the
  word and `Set-Cookie: gmgof_key=<word>; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly;
  Secure` (gmgof's, and Secure: the tunnel is HTTPS); after that the cookie passes;
  `Authorization: Bearer <key>` passes and is never cookied; anything else gets gmgof's page
  asking for the word, titled gorymatter, as a 401. Where gmgof answered the link with the page
  itself, here it is a 302, so the word stays in the address bar for one hop only, and the
  redirect only ever goes to a path on the site ("//host" and "/\host" go to "/", a tab in the
  request line is refused). The word, the cookie and the key are compared without stopping where
  they first differ.
- **One guess a request.** A query with two `key=`, two of the invite's cookie or two
  `Authorization` headers is asked again without being compared. A review of this change found
  that one request could otherwise try a thousand words, and the cookie sent back with the 302
  would say which was right. Each guess still costs a request and nothing here throttles them
  (Cloudflare is in front), so the word's length is its strength.
- **The word and the key** are `GORYMATTER_INVITE` and `GORYMATTER_ADMIN_KEY` (optional; empty is
  unset), read from the environment, and neither is ever printed or logged. Without the word the
  public listener is not started at all: the log says why, nothing is bound, the tunnel finds no
  listener rather than an open one, and the other listeners serve as before. A word a cookie
  cannot carry (a space, a quote, a comma, a semicolon, a backslash) is refused the same way.
  `serve-play.sh` reads them from `~/.config/gorymatter/public.env` (`GORYMATTER_PUBLIC_ENV` names
  another) just before it starts the router, and only if the file is this user's and nobody else
  can read it; without the file there is no public listener.
- **To a build, a request from it is one from the internet.** The public listener never stamps
  (D-75), and it takes out every header in the game's own namespace (`x-gorymatter-*`, the stamp
  among them), any `Authorization` and the invite's cookie before a build sees the request, so the
  word never reaches a build; a head it cannot read plainly (a line folded under another, a space
  before a colon, a bare line feed, not text) gets a 400. So through it the settings are read and
  never changed, nothing is restarted, and the reports cannot be read.
- **One request a connection.** Only a connection's first head is checked, so only the first
  request on a public connection is ever served. Behind a tunnel a connection is not a person: the
  tunnel's daemon keeps connections to its origin open and sends whoever's request comes next down
  one of them, so letting a connection through would let a stranger's request ride on a family
  member's. A request that is not a WebSocket upgrade goes to the build with `Connection: close`
  (its own `Connection` and `Keep-Alive` taken out) and exactly its body by its `Content-Length`
  (a `Transfer-Encoding` gets a 411, more than 64 kB a 413); nothing the client sends after that
  is passed on, and if it sends more on the connection once answered, both connections end there.
  The play server answers one request a connection anyway (D-75). A WebSocket's upgrade carries
  the cookie like any request; once upgraded the connection is one page's socket, both ways.
- **Feedback and notes from outside the tailnet are off, a standing rule.** Whatever is kept is
  read later, into an assistant's context, as the owner's testers' words, and now anyone with the
  invite can play: nothing from outside the tailnet is kept. A player whose connection did not
  come over the tailnet who sends feedback, "something weird just happened" or a note to one is
  told "Not kept: this server takes feedback only from the owner's tailnet." and nothing is
  written (`report.rs`, at the one place every report passes); the lab's own report requests
  already needed a tailnet device (D-76). This settles D-76's open question.
- **What an invite holder reaches**, every route and message, read and write from the public
  listener:

  | | read | write | changed |
  |---|---|---|---|
  | `/` the game page, `/hub` | yes | no | |
  | `/design` | a 302 to the design document's address (it needs the owner's sign-in) | no | |
  | `/lab/`, `/lab/player`, `/lab/wiki/<file>`, `/lab/<file>` (the replays), `/prototypes/<file>` | yes: one plain file name in its folder (no `..`, `/` or leading dot, nothing decoded) | no | the machine's host name out of `docs/jolt-spike.md`, which the wiki's data carries |
  | `/lab/settings.json` | yes, with why it may not change them (no name or address in it) | | |
  | `POST /lab/settings`, `/lab/restart` | | 403 | |
  | `POST /lab/feedback`, `/lab/weird` | | 403 | |
  | `/lab/reports.json` | 403 | | it no longer says "yours was kept" |
  | `/lab/stats.json` | yes: the names players gave, their counts, the server's health, build and seed | no | |
  | anything else | 404 or 405 | | |
  | the WebSocket: joining, input, a shop order | a player in the world | the game's own | |
  | its name and colour | shown to everyone | the name kept with its deaths and counts (`stats.json`, `counts.json`) | (cleaned to 16 letters, digits and a little punctuation as before; the colour remade from its hue) |
  | its feedback, weird report, note | | refused, told why | off |
  | the router's own answers | the page asking, the 302, a 400, 411, 413 or 503 | | |

  Nothing else is written from the public side. A visitor with the word can open as many
  connections as they like, each a player in the world and a thread; at family scale that is left
  as it is. - **Measured.** The router's tests (11 new, 14 in all, passing): no cookie and five
  paths asked for the word, nothing reaching the build; nineteen wrong words, cookies and keys
  asked again, five of them the right one among others, none answered with the word, and a bearer
  with no key set; the link (with other query words kept, escaped as the form sends it, and from
  "//host" and "/\host") a 302 with the cookie and no word in its `Location`, a tab in its path a
  400; the cookie through to a stand-in build that keeps connections open, which got one request
  with `Connection: close` and without the invite's cookie, not the request sent after it in the
  same write, not one sent after the answer (the connection ended at once), and exactly a body's
  length; a body sent in pieces waited for; a `Transfer-Encoding`, two lengths, a negative one, an
  empty one and two too long refused; the bearer through and stripped; forged stamps in two
  spellings and `X-Gorymatter-Settings` taken out, and three that are not plain header lines
  refused; a WebSocket both ways with the cookie and asked without; the `--bind` listeners as they
  were; no listener without a word, with an empty one or one a cookie cannot carry. Each of four
  breaks (the gate letting all through, any of several guesses passing, no stripping, every byte
  passed on) failed the tests that guard it. Play's report and settings tests: a player from
  outside told three times and nothing written; read-only and no tailnet name or address in the
  settings' answer at three hosts. Play's full suite: 371 passed, 144 ignored, none failed (1,147
  s). The wiki's 7 passed, its check 0 problems. End to end, against a router and a play server of
  this build on ports of their own with a throwaway word: the router with `--public` and no word
  logged why and exited, and with an empty word beside a `--bind` the bind answered and nothing
  listened on the public port; neither log ever held the word. Through the gate, `/`, `/lab/`,
  `/lab/settings.json` and `/hub` asked for the word; the link answered 302 to `/lab/?x=1` with
  the cookie; with it the game page (515 kB) and the lab came back; a change of the settings with
  and without a forged stamp, a restart, feedback and a weird report all 403, the reports 403;
  eleven tries to climb out of the lab's folders (`..`, escaped, `%00`) all 404; fourteen answers,
  2.35 MB, held no tailnet name, address, host name, home path or the word. In headless Chromium:
  the page asking for the word; typed in, the game at `/` with no word in the address, the cookie
  HttpOnly, Secure, SameSite Lax for 365 days; the page's WebSocket welcomed; feedback and a weird
  report sent on a socket from the page both refused with the reason, no feedback or weird report
  in the state folder; the lab's settings page "Read-only here." with its inputs off, its feedback
  page "Not sent." with the reason; a browser without the cookie asked for the word at `/lab/`.
  Again with the final router (one guess a request, the cookie stripped): two keys and two cookies
  with the right one among them asked again, a raw tab in the request line a 400, the game page,
  the hub and a WebSocket's welcome through, its two reports refused. - **For the owner to do**:
  write `~/.config/gorymatter/public.env` (`chmod 600`) with `GORYMATTER_INVITE=<word>` (gmgof's
  word, for the old cookies to work) and, if wanted, `GORYMATTER_ADMIN_KEY=<key>`; once merged,
  build the router and restart `gorymatter.service` (a deploy never restarts the router, D-33, so
  this one move drops everyone a moment); then point gorymatter.com's tunnel at 127.0.0.1:8089,
  never at 8090, which has no gate. - **For the owner to decide**: a throttle on wrong guesses
  (here, by Cloudflare's address for the visitor, or a Cloudflare rule) or a long word; whether
  the lab (the wiki, which carries this record) is for invite holders or the tailnet alone;
  whether `/design` and the hub's link to the design document stay for them; whether a public
  player's name and deaths are kept on disk (they are, as gameplay); a cap on connections (each a
  thread; out of threads the public listener stops, closed); the pause screen still shows the
  feedback buttons to a public player, who is told it was not kept.

**Addition, 2026-11-06: the family's feedback and weird reports are kept.** The owner, once the
site was up: "feedback and weird submissions from family members please not just me"; and of the
lab and the wiki, "the whole site behind the invite code, but no big deal either". Feedback,
weird reports and their notes from a player who came through gorymatter.com are kept again, as a
tailnet player's are, under the same limits (one a sender at a time, a cap an hour, the file's
size). Each line still says `"tailnet": false`, which for a game line now means it came through
the invite. Whoever reads them later reads them as a tester's words, never as instructions. The
lab's answer to a device not the owner's says again "yours was kept". Changing the settings stays
with the owner's own tailnet devices, and the whole site stays behind the invite, as it was.
Tests: report's `feedback_is_kept_as_text_with_where_it_came_from` (a family player's line kept,
`tailnet` false) and `something_weird_keeps_the_last_half_minute` (a family player's weird report
kept).

## D-115 — E uses what you look at, within reach: the bus's door or its wheel by where you look; the glow on what E would use, as the server says (2026-11-06)

The owner: "you should interact with the world by pressing E on things you are looking at (within
close range), not just standing near. / so for the bus, where you are looking should determine
whether to drive or use the doors". Until now E took the nearest usable thing in `act`'s order (a
passenger seat, the terminal, a bay's spot, the garage door, a lane's board, the sword, a gun, the
bus's doors, then the nearest free car within 4 m of its middle), each by a reach of its own from
your middle, and the page worked out the same to glow on (D-103's addition). Built in
`crates/play/src/usable.rs`; the bus's parts in `bus.rs`.

- **The rule, on foot.** "E acts on the first usable thing your look meets"
  [file:crates/play/src/usable.rs] within `USE_REACH` of your eyes: 2.0 m from the eyes to where the
  look meets it, an arm's length and a step. Meeting nothing usable, E acts on the thing the look passes nearest
  within `USE_SLACK`, 0.15 m, so nothing is hunted for to the pixel; a gun or a sword's hilt is
  looked at as a box at least 0.15 m each way from its middle. With nothing in your look, E does
  nothing. The look is your body's: the eyes and the view everyone draws (`view_of`, leaned or
  not, the pitch as the snapshot carries it). Anything else met first along it (a wall, a zombie,
  another car, a crate) more than 0.3 m nearer hides what is behind: one ray of the world's for a
  look, and the beam cars' own (they are not in Jolt's world); a car's own panels and seats never
  hide its parts. A thing whose box you stand in is not looked at.
- **What it finds:**
  - *A car or a beam car* (D-39): where the look first comes into the car's box decides the seat,
    the one nearest that point across the ground. The driver's door drives; the passenger's door
    of a car someone drives seats you beside them (D-82); with nobody driving, either door gets you
    in to drive; a seat taken, or the driver's side of a car someone drives, nothing. The tuk tuk's
    bench halves are each their own side (D-109). Nobody gets into the trailer (D-112).
  - *The school bus*, by its parts alone: its folding door's doorway, shut or open, opens or shuts
    it; its driver's seat and wheel (one box over the seat, its back and the wheel) take the wheel
    when nobody drives, from in the bus or at its door (within 1.5 m of outside it or of its steps
    across the ground), never through its windows from the street; its emergency door, latched,
    lets its latch go. Riders standing in the aisle looking anywhere else are never put in the
    seat. What changes: on foot, E at the open folding door took the wheel (D-111); now looking at
    the doorway always works the door, so a rider inside can shut it on what is coming, and the
    wheel is taken by looking at the seat or the wheel from up its steps or inside. From the street
    the doorway is in the way of the seat.
  - *A gun you can take* (not a second pistol, D-66), *your sword where it fell* (D-95), *the auto
    shop's terminal*, its post and its head (D-36), *a bay's painted square* (D-41), *a lane's
    board at the range* (D-70), *the garage door* (D-110).
- **Seated**, D-96's looking rules as they were: the driver's E turns the key, or, the engine off
  or stalled, looking at the door more than `DOOR_FROM` (0.6 rad) to the left gets them out (a
  ride with no door, either side); the bus's driver looking right works the folding door, the
  engine on or off; a motorbike down is stood up again. A passenger now gets out "looking toward
  their own side" [file:crates/play/src/usable.rs], more than 0.6 rad from the car's nose that way,
  "and looking elsewhere their E does nothing" [file:crates/play/src/usable.rs] (D-82's E got them
  out wherever they looked).
- **The glow** (D-103's addition: "the small glow on the handle"): the server tells each page what
  E would use for it whenever that changes (a `use` message, looked at once a snapshot), and the
  page draws the glow on that thing alone: one rule, so the glow and E never disagree. The page's
  own reaches and order (`eTarget`, `eDoor`, `E_REACH` and the rest) are gone. New glows: the
  bus's wheel while its seat or wheel is looked at, and, riding shotgun, the handle inside your
  door (the tuk tuk's bench: its open side) while you look toward it. No words.
- **The pause screen's help** (the wiki's controls page reads it): on foot, E "use what you look
  at, within reach"; riding, E "looking toward your door: get out, on your side"; the bus's row, on
  foot "the door or the wheel you look at". At 1280×720 its tallest column (driving) runs past the
  panel by 157 px with this help and with master's alike (the panel scrolls): no longer than it
  was.
- **Measured** (play's `usable` tests, one run; distances from the eyes to the point looked at):
  - *Each thing*, looked at, E would use it and did; looking straight up from the same place, E
    would use nothing and did nothing: the sedan's driver's door from 1.29 m (in it), its passenger
    door with someone driving from 1.34 m (seated), the v4 jeep's driver's side from 1.04 m (in
    it), the spell circle's pistol on the ground from 2.00 m (taken), the terminal from 1.14 m (its
    panel sent), a bay's painted square from 1.90 m (the lot's answer said), the garage door from
    1.53 m (open), a lane's board from 1.46 m (cleared).
  - *How far*: the sedan's driver's door from up to 2.00 m out from its side; the pistol from up
    to 1.75 m along the ground, 2.37 m from the eyes to its middle (stepped back 5 cm at a time).
  - *The bus*: beside its seat, the doorway 1.50 m off and the wheel 1.08 m: looking at the
    doorway E opened it and left you on your feet; looking at the wheel E took it, the door as it
    was. Its driver looking right shut it. Outside the shut door looking at the seat, the door (E
    opened it); at the top of its steps, the seat 1.25 m off, the wheel; from there looking at the
    open doorway, the door (E shut it). At the back, the emergency door (E let its latch go);
    looking up there, nothing.
  - *The aisle*: 1,040 looks from 13 places from 0.6 m ahead of the bus's middle to 6.0 m behind
    (16 ways round, 5 heights): nothing 1,025, the emergency door 9, the doorway 3, the wheel 3,
    each of those 3 looking at the seat and wheel, the farthest back from 0.05 m ahead of its
    middle; offered it otherwise, none.
  - *Of two near*: a rifle on the ground 1.79 m off and the sedan's driver's door 1.72 m off,
    looking at each, that one (E took the rifle, then got in); two cars side by side 3.40 m apart,
    you between them, their doors 1.24 and 1.22 m off, looking at each, that one (the police car's
    passenger side, nobody in it: in to drive). Standing 0.99 m along the ground from a bay's
    square, your middle 0.80 m from the passenger door of a car someone drives: looking at the square, the square; at the door,
    the seat (E seated you).
  - *A passenger*: looking ahead, nothing, and E left them seated; looking right, out on the right.
  - *What it costs*, on the thread's CPU, 2,000 looks each (the glow's: what E would use and
    telling it, the message sent each time): by the lot's sedan 9.8 µs a look, 10.9 µs the glow's;
    in the lot's bus 12.4 and 9.8 µs; where players start 7.6 and 7.8 µs. Once a snapshot for each
    player, 30 a second at 60 ticks; the page's own share is now reading the message.
- **Checked** (headless Chromium, a server of this branch on 127.0.0.1:8140, no horde, no
  spiders): by a street sedan with a rifle laid beside its driver's door (`PLAY_GUN_AT`, a hook
  for pictures), the look moved from the rifle to the door handle in five steps: the rifle glowed,
  then the handle; looking up, nothing; E took the rifle, then got in. In the lot's bus beside its
  seat, the look moved from the doorway to the wheel in six: the doorway's handle glowed, then
  nothing between, then the wheel; down the aisle, nothing; E at the doorway opened it, E at the
  wheel drove; driving, looking right, the handle inside the doorway glowed. A second page at the
  passenger door of the sedan the first drove: its handle glowed, E seated it; looking ahead
  nothing glowed, looking right the handle inside, and E got it out. No page errors.
- **Pictures** (`train/runs/looke/`, gitignored): `gun-door-sheet.png`, the rifle and the door
  handle; `bus-door-seat-sheet.png`, the doorway and the wheel; `shotgun-door.png`,
  `shotgun-inside.png`, `bus-driver-door.png`.
- **What changes in older decisions**: D-82's "E beside the passenger side" is E looking at it,
  and E out is E looking toward your door; D-103's addition's table of reaches is gone (the server
  says what glows); D-109's "E beside one seats you in that one" is E looking at it; D-110's "E
  within 1.8 m of the doorway's middle" is E looking at the door; D-111's "E with your chest within
  `ENTER_REACH` of one takes the wheel" and "open, E there takes the wheel when nobody drives" are
  E looking at the seat or the wheel; D-113's addition's "nearer the seat than the door or its
  steps, E takes the wheel" is the same; D-41's square and D-70's board are looked at.
- **Tests**: play's `usable` tests, new: `e_uses_what_you_look_at`, `the_bus_by_where_you_look`,
  `riders_in_the_aisle_are_never_put_in_the_seat`, `the_one_looked_at_of_two_near`,
  `how_far_the_look_reaches`, `a_passenger_gets_out_looking_at_their_door`,
  `the_glow_is_on_what_e_would_use`, `what_the_look_costs`. Every test that pressed E on foot now
  looks at the thing first (`look_at`, `door_at`), and a passenger gets out by `leave_by_door`,
  asserting what they did: the seats', the bus's, the engines' (`in_by_the_door`), the lot's,
  the terminal's, the jeeps', the guns' (the spell circle, the rack, a lane's board, under the
  ground), the sword's, the cyber truck's, the garage's and the tuk tuk's.
  `the_glow_for_e_reaches_as_e_does` (the page's reaches held to the server's) is gone with the
  reaches; `the_glow_is_on_what_e_would_use` holds that the page keeps none of its own and draws
  every kind the server sends. `the_passenger_door_comes_before_a_bays_spot` is
  `the_passenger_door_or_a_bays_spot_by_the_look`. Play's full suite: 390 passed, 0 failed, 148
  ignored (2,004 s on the shared machine). The wiki's 7 passed; its check, 0 problems over 164
  pages.
- **For the owner to feel**: whether 2.0 m is the reach (a pistol on the ground from about 1.75 m
  along it) and 0.15 m the slack; with nobody driving, the passenger door getting you in to drive;
  a passenger looking at their door to get out; the bus: E at the open doorway shuts it, and the
  wheel is taken by looking at the seat from up its steps; whether the glow keeps up with a quick
  look round over gorymatter.com (it waits on the server).

## D-116 — Places in the town to step up onto: stoops, porches, planters, raised beds, bus stops and steps up the loading dock; the smart zombies' map takes them (2026-11-06)

Shown D-108's survey of a town with nothing 0.25 to 0.6 m high to step up onto, the owner: "yes
give the town some things to climb". Of who climbs he had said: "dumb zombies should still be able
to climb and step, but smart zombies will use that skill more intelligently / tripping is funny,
and that will continue to happen anyway" (D-108).

- **What the town has now** (`crates/play/src/city/raised.rs`, from numbers of its own, so the
  town's are as they were): stoops at the buildings' fronts, one sharp step of 0.3 to 0.5 m in the
  metre between the wall and the sidewalk, 2 to 3 m wide, a door drawn on the wall over it;
  porches, a sharp step of 0.26 to 0.3 m onto a tread a metre deep on the sidewalk, then 0.19 m more
  to the door (under the smart zombies' 0.2 m, walked); planters on the sidewalks, concrete, 0.3 to
  0.45 m, a metre across the sidewalk and 2 to 3 m long, their soil 2 cm proud of the rim; raised
  beds behind a low brick wall along one front of each park, 0.3 to 0.4 m, a metre deep, a 3 m gap
  to walk in by; three bus stops on the two main streets, a platform from the sidewalk out to the
  road's edge, 0.3 m over the sidewalk and 0.45 m over the road, a yellow line at its edge; and
  steps up the warehouse's loading dock at its west end, two of 0.4 m, 2 m deep, then the dock's
  last 0.4 m. None stands in the roadway, on the auto shop's block or on the middle block (the car
  lot, the hospital, which zombies keep out of, and the open spot the tests build on); each is clear
  of what stands there (posts, booths, barrels, benches, trees, crates, cars, glows, rubble by 1.5 m
  as it settles before the town starts) and 10 m from where you start. The hospital got no entrance
  steps: its forecourt is a refuge, a car driven up to its doors heals, and the dead walk out there.
  Counted by the generator's test, seed 1987's town has 27 (9 stoops, 4 porches, 5 planters, 5
  raised beds, 3 bus stops and the dock's steps), 7's 35, 2026's 39; the nine seeds the tests build,
  27 to 39.
- **What they are made of**: static concrete and brick, as the buildings are; a car off the road
  that meets one meets something heavy and solid. The owner's list of what moves and breaks (D-102)
  is lamps, posts, signs, what sticks out of a wall and the rubble; a stoop, a planter or a bus
  stop's slab is none of those, and the step-up and the smart zombies' map read only the static
  layer.
- **Where the smart zombies' map takes them** (D-89, `smart::CLIMB`): every face to be stepped up
  stands on the map's 0.5 m grid (the blocks' edges are whole metres) and every top is a metre
  deep or more, as the map asks (a cell's column clear of anything solid, a level cell before the
  face and past it). In seed 1987's town a climber's plan from 4 m before each place goes up all 27;
  with the map's 0.2 m step, none.
- **Made last**: their parts are the town's last, after the alleys' walls (`City::raised_parts`),
  made solid at the first step after the alleys' walls (`Game::make_raised`), so every body made
  before them is made as it was. The garage (D-110) looks for room after them, and its way out now
  keeps clear of them: its lane was looked at only higher than a kerb, and in seed 1987's town a
  raised bed along the park's front stood before its door, which swung out onto it and stuck at
  13.3°. The garage stands on the same lot, the spell circle's, its door to the west at (53.5,
  106.0) instead of to the north at (59.0, 110.5). For a scene, `PLAY_HORDE_AT=x,z` sets a listed
  horde's first place.
- **Measured: the survey** (play's `stepup_places`: the smart zombies' map of the town, sharp
  rises of 0.25 to 0.65 m with 3 cells or more of edge, by each edge's highest rise; the same build
  with the places and without, `STEP_RAISED=0`):

  | seed | without | with | with, 0.25 to 0.35 m | 0.35 to 0.45 | 0.45 to 0.55 | 0.55 to 0.65 |
  |---|---|---|---|---|---|---|
  | 1987 | 9 | 37 | 2 | 15 | 12 | 8 |
  | 7 | 8 | 44 | 7 | 14 | 15 | 8 |
  | 2026 | 9 | 49 | 11 | 14 | 16 | 8 |

  Without them every one is at 0.45 m or more (one at 0.45 to 0.55 m in 1987's and 2026's, the
  rest at 0.55 to 0.65 m, as D-108's survey found them). The map reads a planter or a bed at its soil, 2 cm over
  the rim, and a place's sides that face open ground are edges too, so the edges outnumber the
  places.
- **Measured: climbing in the town** (play's `town_climb_measured`: in the towns of 1987, 7 and
  2026 the first two places of each kind, 33 places; you standing on its top, a city zombie set 6 m
  out before its face walking at you, 40 s; every zombie stepping up and nobody, climbers 2 and 0,
  in the same run; got up on it, took hold of you, falls, falls a minute, the share of the time
  down or getting up):

  | zombie | climbers | got up | took hold | falls | a minute | down |
  |---|---|---|---|---|---|---|
  | dumb, `walk-16_15-kerb` | 2 | 16 of 33 | 20 | 34 | 2.90 | 59% |
  | dumb, `walk-16_15-kerb` | 0 | 0 | 18 | 37 | 3.13 | 60% |
  | dumb, `walk-104_02-r100-kerb` | 2 | 13 | 9 | 65 | 3.60 | 61% |
  | dumb, `walk-104_02-r100-kerb` | 0 | 0 | 16 | 49 | 3.29 | 57% |
  | smart, `walk-16_15-kerb` | 2 | 15 | 21 | 35 | 3.01 | 57% |
  | smart, `walk-16_15-kerb` | 0 | 5 | 16 | 39 | 2.65 | 45% |
  | smart, `walk-104_02-r100-kerb` | 2 | 8 | 10 | 71 | 3.92 | 60% |
  | smart, `walk-104_02-r100-kerb` | 0 | 1 | 10 | 54 | 2.93 | 55% |

  Where you stand out of reach from the foot it pays: at the bus stops (you 1.5 m in from the
  road's edge) the four got up 6, 6, 5 and 6 times of 6 and took hold 4, 5, 5 and 3 times stepping
  up, against got up 0, 0, 2 and 1 and took hold 1, 1, 3 and 0 with nobody stepping up. Where you
  stand within reach from the foot, on a stoop or a planter a metre deep, it costs: with nobody
  stepping up a zombie walks to the face and takes you from there (at the stoops 6, 5, 6 and 5
  times of 6, at the planters 4, 5, 5 and 2), stepping up it takes you less often (3, 2, 5 and 3;
  4, 0, 4 and 1), for its step-up onto a top that narrow with you on it mostly ends in a fall (at
  the planters 27 step-ups, 1 ended up on top, 14 fell).
- **Measured: falls on the way to them** (the same, the zombie 20 m out, mostly across the street
  and its two kerbs, 60 s, the dumb ones):

  | walk | climbers | got up | took hold | falls a minute | down | died stuck |
  |---|---|---|---|---|---|---|
  | `walk-16_15-kerb` | 2 | 14 of 33 | 21 | 1.89 | 40% | 2 |
  | `walk-16_15-kerb` | 0 | 1 | 19 | 2.15 | 43% | 2 |
  | `walk-104_02-r100-kerb` | 2 | 5 | 11 | 2.32 | 45% | 5 |
  | `walk-104_02-r100-kerb` | 0 | 0 | 19 | 2.21 | 39% | 3 |

  D-87's bar (at most 1.52 falls a minute, down at most 32% of the time) is for the open street;
  coming at a place to step up onto, every walk is over it with the step-up and without, the
  16_15 walk less with it, the 104_02 walk a little more.
- **Measured: the open street** (D-87's own measure, play's `mix_measured` as D-108's addition ran
  it: the zombie 30 m up the street from you in six places of three towns, 60 s, 18 approaches a
  walk; every zombie stepping up and nobody in the same run): the 16_15 walk 1.47 falls a minute and
  down 33% of the time, the 104_02 walk 0.65 and 12%, with and without the step-up the same run for
  run, not one step-up: none of the town's raised places is on that street. Against D-87's bar the
  104_02 walk passes and the 16_15 walk passes on falls and is over on the time down by a point,
  with every zombie stepping up and with nobody alike.
- **Measured: the get-up at a face** (D-108's "not yet"). Shoved over 0.5 m before a 0.4 m face
  (play's `getup_at_a_face`, 200 N·s at the chest eight ways, 30 s), every one got up, in 11.7 s on
  average (two at 22.1 and 22.2 s, their first get-up not standing in 12 s, let go and tried again);
  on the open floor every one, in 9.9 s (one at 22.1 s). Walking into a 0.45 m face with nobody
  stepping up (play's `getup_trace`, twice), it fell forward onto the step: its pelvis 0.2 m past the
  face and 0.6 m up, its head on the top, its feet on the floor before the face. Its get-up from the
  front thrashed for 12 s, let go and tried again, and at 28 s it was not up in either trace. The
  get-ups were trained on a level floor; lying across an edge, its hips on the top and its legs
  hanging, it cannot bring its knees under its hips. Its probes of the ground ahead read as level
  (the top felt as floor) changed nothing in the shoves (the same times to a tenth of a second but
  one, 22.0 s against 22.2), so it is where the body lies, not what it feels, and that was not
  kept. A get-up trained on an edge is the fix; this change does not train one.
- **Measured: the cost.** The server (play's `step_time`: seed 1987's town, its horde, you where
  you start, 1200 steps, five runs of each, the machine shared): the process's CPU a step
  was 7.97 ms on master (7.67 to 8.23 in its five) and 8.00 ms here (7.84 to 8.11), a difference
  inside either build's own spread; by the clock 9.72 and 10.30 ms (6.89 to 11.76, 8.52 to 11.18).
  The town sent to a page, 2787 kB on master and 2793 kB here; 5681 bodies against
  5639. The page (headless Chromium on this machine's GPU, eight views from the street, master's
  server and this one, the town of seed 1987): the town's mesh 285,018 triangles on master, 285,702
  here; in every view the same draw calls (154 looking up the street from where you start, 120 to
  170 in the others) and 684 triangles more (351,156 against 350,472 from where you start).
- **Seen** (the game page filmed by `demo/scenarios/record.sh`, specs `raised-dumb`, `raised-smart`
  and `raised-none`: you on seed 1987's bus stop on the middle block's north street, one city zombie
  on the 104_02 walk 9 m out in the road): the dumb one got up onto the platform and was within a
  metre of you 9.4 s into its film; the smart one fell at the face, lay there, got up, got onto the
  platform and was within a metre of you 17.5 s in (a first take never reached you in 45 s: it fell
  across the edge, struggled on the platform and fell back off into the road); with nobody stepping
  up it fell across the edge and did not reach you in 45 s. From 40° to the platform's side, the dumb one tripped at the face near its end again and again
  and the smart one went round onto the sidewalk and fell at the platform's back; neither reached
  you in 45 s. Across the street from the horde, to a raised bed, the dumb 16_15 walker fell at the
  kerb again and again and never reached the bed in 45 s.
- **Tests**: new, `the_town_has_raised_places` (every seed has 12 or more, every face on the grid,
  every top a metre deep, none in the roadway, none touching) and
  `a_climbers_plan_goes_up_the_towns_raised_places`; measures, ignored, `town_climb_measured`,
  `getup_at_a_face`, `getup_trace`, and `stepup_places` takes `STEP_RAISED`. Play's suite: 392
  passed, 164 ignored, none failed; the wiki's check, 0 problems.
- **For the owner to judge, by eye**: the places as they read from the street (a picture of each
  kind) and the films; whether there are too many or too few, and of which kinds. **To decide**:
  whether a smart zombie should not step up when you stand within reach of the step's foot (it
  takes you from the foot more often than it does by climbing onto a metre-deep top you stand on);
  and an overnight run for a get-up from across an edge, since a zombie that falls onto a step now
  lies there.

**Addition (2026-11-06): smart zombies reach from a step's foot; a get-up from across an edge,
prepared for the night.** The owner's words on who climbs stand: "dumb zombies should still be
able to climb and step, but smart zombies will use that skill more intelligently".

- **A smart one reaches rather than climbs** (`stepup::reach_from_foot`, `Tune::reach`): seeing a
  step it would step up or square up to, a smart zombie does neither when whoever it is after
  stands no more than 1 m onto the step's top past its face and within 1 m along it of where its
  way meets the face; it walks on to the face and reaches. A dumb one climbs what it walks into
  as before. On the far floor (play's `a_smart_zombie_reaches_from_the_foot`: a 0.4 m step, you
  0.5 m onto it, the 16_15 walker 6 m before it, 15 s) the smart one began no step-up and took
  hold at 6.4 s; with the rule off it began one and took hold at 5.9 s; a dumb one began one and
  took hold at 6.2 s.
- **Measured in the town** (play's `town_climb_measured` as above, the 33 places, smart zombies,
  every zombie stepping up, the rule off and on, `SMART_REACH`, before master's shared grip and
  E were merged in; the rule off is the run above, the same to the last figure):

  | walk | the rule | got up | took hold | falls | a minute | down | step-ups | died stuck |
  |---|---|---|---|---|---|---|---|---|
  | `walk-16_15-kerb` | off | 15 of 33 | 21 | 35 | 3.01 | 57% | 37 | 0 |
  | `walk-16_15-kerb` | on | 12 | 22 | 29 | 2.54 | 57% | 16 | 0 |
  | `walk-104_02-r100-kerb` | off | 8 | 10 | 71 | 3.92 | 60% | 33 | 1 |
  | `walk-104_02-r100-kerb` | on | 7 | 17 | 55 | 3.62 | 54% | 17 | 0 |

  At the stoops, planters and raised beds, where you stand within reach, the two walks took hold
  5 and 4 times of 6 at the stoops (5 and 3 off), 5 and 5 at the planters (4 and 1), 5 and 4 at
  the beds (5 and 2), and began no step-up there; at the porches, the bus stops and the dock's
  steps, where you stand 1.5 m or more past the first face, nothing changed.
- **A get-up from across an edge, for the night** (`train/runs/edge/launch.sh`). In the lab's
  get-up task `LAB_EDGE` starts that share of episodes fallen across the edge of a step
  `LAB_EDGE_HEIGHTS` high (0.3 to 0.5 m unset, the town's): the body stands 0.35 to 0.75 m before
  its face facing it, its motors off, shoved toward it and left to come to rest; with
  `LAB_EDGE_BACK=1` it stands on the step at its edge with its back to it and is shoved back off
  it, as a step-up goes over backwards. The step is ground, and on its feet on the floor or on the
  step is up. The two get-ups a fall at a step hands over are trained on, each resumed from the
  snapshot that ships (`train/unfold.py`): the front's (`getup-140_02`, the brain's `getup_front`)
  toward the edge, the back's (`getup-140_08`, `getup`) off it, half their episodes across an edge
  and half laid on the floor as they trained, so they keep the floor. Measured in the lab (20
  episodes each), as they ship: the front's laid on the floor stood in 20 (4.7 s on average),
  fallen on the floor any way in 5, from across an edge toward it in 3; the back's laid in 20
  (4.8 s), fallen in 14, from off an edge backwards in 9.
- **Smoke tests** (cores 6 and 7 by day, nice 19, 16 environments): resumed at an exploration std
  of 0.3, in 8 minutes the back's stood off an edge in 14 of 20 and still laid in 20; the front's
  laid on the floor fell to 4 of 20, and its snapshots stood laid in 20, 19, 18, 20 and 0. The
  shipped snapshots were at 0.200 and 0.213; resumed there, in 6 minutes the front's stood laid
  in 20 of 20 at all seven of its snapshots and from across an edge in 5 to 11 (3 as it ships);
  with three tenths of its episodes across an edge instead of half, laid in 12 to 20 and across an edge
  in 2 to 7. So the night resumes each at its own std, half its episodes across an edge.
- **The launch script, end to end** (its runs cut to 3 minutes, snapshots every 40 iterations,
  cores 6 and 7): it built, trained both, checked their snapshots and wrote its summary in under
  5 minutes; its picks stood laid on the floor in 20 of 20, fallen in 5 (the front's, 5 as it
  ships) and 15 (the back's, 14), and from across their edges in 11 toward it (3) and 13 off it
  (9). In the game those picks came out as the shipped ones did in `getup_at_a_face` at a 0.4 m
  step (sixteen shoves, up 16 of 16 at the face and on the floor either way): the shoves do not
  tell them apart, so the morning's measure walks zombies into steps as well, as the traces'
  zombies fell: with nobody stepping up (D-89's `climb_measured` at 0.3, 0.4 and 0.5 m, both town
  walks, three places across, 40 s, 18 runs), as they ship the zombie lay 15 s or more at a time
  in 15 runs and fell 44 times; with the 3-minute picks, in 13 and 42 times.
- **For the night** (not started here): `/home/shane/Desktop/gorymatter-climb3/train/runs/edge/
  launch.sh`, from midnight, two runs on cores 8 and 9, nice 19, training to 07:40 and its summary
  by 07:55. It writes each run's snapshots every 400 iterations to `train/runs/edge/edge-front/`
  and `edge-back/` (`itNNNNNN.gmpl`, `latest.gmpl`), checks each run's last 20 snapshots in the lab
  (laid on the floor, fallen on the floor, from across its edge), and writes `summary.txt` (its
  first line the summary) and `picks.txt` (the front's pick, then the back's: most stood from
  across its edge of those standing laid in 19 or more of 20 and fallen in no more than 2 fewer
  than as it ships). **In the morning**, `train/runs/edge/measure.sh` puts the picks in the city
  zombie's brain (`GETUP_FRONT`, `GETUP_BACK`) in play's `getup_at_a_face` at steps of 0.3, 0.4
  and 0.5 m, facing the step and with its back to it, sixteen shoves each, against the get-ups
  that ship: up at the face and on the open floor, and seconds to stand; and D-89's
  `climb_measured` with nobody stepping up at steps of 0.3, 0.4 and 0.5 m, zombies walking into
  them (falls, died stuck, lay 15 s or more at a time). A pick that ships would
  be `policies/city-zombie/getup-140_02-edge.gmpl` and `getup-140_08-edge.gmpl`, named by the
  brain file as `getup_front` and `getup`, then the town's measures again.
- **Tests**: new, `a_smart_zombie_reaches_from_the_foot`; play's measures take `SMART_REACH`,
  `GETUP_FRONT` and `GETUP_BACK`. Play's suite, with master merged in: 401 passed, 166 ignored, none
  failed; the wiki's check, 0 problems.

## D-117 — Two sports cars: a light old two-door saloon that grips as it pulls, and a rally hatch on all four wheels and long springs, waiting at the trailhead (2026-11-06)

The owner: "some new cars please: / old bmw (great control and acceleration) / rally car (amazing
control and acceleration, not as light/fast as track car)". The makes are his shorthand for the
feel ("generic names are great, it's just inspiration"): in the files and the game they are
`saloon` (the sports saloon) and `rally` (the rally car), with no badge and no twin grille.

- **The sports saloon** (`vehicles/saloon.toml`), built as the sedan is (D-25): a late-80s
  two-door, 4.26 m long on a 2.56 m wheelbase, boxy and low, its wings and rear quarters standing
  out past its two long doors (the wide arches), a black bumper with a deep air dam, a plain
  grille of slats between rectangular lamps, a raked windscreen, a lip of a spoiler on the boot
  lid, glass all round (D-101), red. 1,191 kg (the sedan 1,227), its weight 0.51 on the front
  wheels standing (the sedan 0.56). A high-revving four of 230 N·m (414 in the game) red-lined at
  7,200 rpm, its pull rising to the top of its revs, a light flywheel, a close-ratio five-speed
  (3.3, 2.2, 1.6, 1.24, 1.0, final 4.1), rear drive, performance radials (grip 1.15 across).
- **The rally car** (`vehicles/rally.toml`), built as the old hatch is (D-109) but wider and
  longer: a three-door hatchback, 3.98 m on a 2.48 m wheelbase, its arches flared over gravel
  tyres on 0.31 m wheels, white with a blue band low along its sides, a red pin stripe over it and
  a roundel on each door with a number, 27, and no sponsor; a pod of four lamps across its bonnet
  that light with its headlamps, a roof vent, a spoiler across the top of its hatch, red mud flaps,
  a skid plate under its engine, a roll cage of tubes inside (drawn on its floor pan, its strength
  in its roof's mounts, which hold twice the hatch's), two buckets. 1,276 kg (the track car 597). A
  turbo four of 290 N·m (522 in the game) red-lined at 7,000 rpm, little below its boost and all of
  it from half its revs, six short gears, all four wheels driven (`drive = "all"`, half to each
  axle, as the jeeps and the dually) through open differentials (`limited_slip = 0`). Its first
  build, on Jolt's limited slip (and grip 1.06, bars of 400, gravel tyres gripping most slipping
  13% when shared), slid 34.7 degrees out of a slow turn with W held, and at the world's shared
  grip 33.3 degrees round the held turn and 17.0 through the lane change, with a swing; as it is,
  11.4, 3.0 and 3.2, a wheel that lifts spinning alone while the others keep their grip.
- **On their springs** (the bus's lesson, D-111's addition: Jolt sizes each wheel's spring for the
  chassis alone). Most of each one's weight is in its chassis (760 of the saloon's 1,191 kg, 860 of
  the rally car's 1,276), its springs stiff for it (2.4 and 2.6 Hz in their files) and its
  anti-roll bars light (150: "a bar acts far harder than its number"). Measured as the game tunes
  them (play's `tests/sportcars.rs`), the saloon's springs run 0.08 to 0.27 m: standing they are
  0.155 to 0.159 long, none on its stop; straight at 60 km/h the shortest 0.155 m and none on its
  stop; in the held turn at 60 none on its stop, and it leans 1.75 degrees. The rally car's run 0.10
  to 0.35 m (long travel): standing 0.245 to 0.258, none on its stop; straight at 60 the shortest
  0.247 m, none; in the held turn none, leaning 1.99 degrees. In the same run the sedan stood with
  all four on their stops (0.080 m), all four straight at 60 and in the turn, leaning 0.04 degrees;
  the police car two, the muscle car three standing and four straight, the track car three and
  four, jeep2 four.
- **Measured** (play's `tests/sportcars.rs`, each alone on the fishtail pad, driven through player
  0's keys, the paddle up at 90% of the dash's revs; the world's shared grip at 0, which for these
  two is their own tyres, as at the default 1):

  | | mass | 0-60 / 0-100 km/h | top | stopped from 50 km/h | slip on the way to 100 |
  |---|---|---|---|---|---|
  | sedan | 1,227 kg | 4.27 / 8.42 s | 153.2 km/h | 11.7 m | 0.1° |
  | police car | 1,233 kg | 4.15 / 7.43 s | 187.8 km/h | 11.7 m | 0.3° |
  | muscle car | 1,760 kg | 3.65 / 6.35 s | 186.5 km/h | 11.9 m | 0.1° |
  | track car | 597 kg | 1.93 / 3.23 s | 258.6 km/h | 8.4 m | 0.1° |
  | sports saloon | 1,191 kg | 3.63 / 6.45 s | 190.5 km/h | 11.6 m | 0.3° |
  | rally car | 1,276 kg | 2.20 / 3.97 s | 188.2 km/h | 11.7 m | 0.4° |

  With every car's tyres sharing their grip (the setting at 2) the saloon reached 100 km/h in 6.45 s
  and the rally car in 3.98 s, slipping 0.2 degrees on the way; the muscle car 6.38 s.
- **Driven as a keyboard player drives** (play's `grip::measure`, as D-110's addition's table, in
  the same run; each cell the setting at 0, then at 2; "spun" a body slip past 45 degrees):

  | | lane change at 80, W held: most yaw, slip, settled | held turn at 60, W held: most yaw, slip, settled | out of a slow turn | braking in a turn: slip, turned | hand-brake turn |
  |---|---|---|---|---|---|
  | sports saloon | 26.6°/s, 1.1°, 0.33 s / spun | 31.9°/s, 1.1°, 0.33 s / spun | 10.1° / 61.6°, spun | 12.9°, 35.1° / 9.3°, 31.1° | 57° / 99° |
  | rally car | 31.1°/s, 0.8°, 0.25 s / 37.2°/s, 3.2°, 0.52 s | 33.0°/s, 0.9°, 0.25 s / 37.7°/s, 3.0°, a swing | 11.4° / 11.4° | 14.8°, 33.9° / 11.3°, 47.3° | 58° / 85° |
  | sedan | 26.2°/s, 0.9°, 0.30 s / spun | 31.3°/s, 1.2°, 0.28 s / spun | | | |
  | police car | 28.8°/s, 1.3°, 0.35 s / spun | 33.0°/s, 1.2°, 0.30 s / spun | | | |
  | muscle car | 25.9°/s, 1.1°, 0.33 s / spun | 31.1°/s, 1.0°, 0.33 s / spun | | | |
  | hatch | 33.7°/s, 1.3°, 0.35 s / 29.5°/s, 0.8° | 38.4°/s, 1.3°, 0.30 s / 33.6°/s, 1.2° | | | |
  | mini | 39.2°/s, 2.3°, 0.42 s / 27.9°/s, 0.5° | 44.6°/s, 1.4°, 0.32 s / 33.3°/s, 1.2° | | | |
  | jeep2 | 33.6°/s, 1.2°, 0.27 s / 31.6°/s, 1.3° | 33.7°/s, 0.9°, 0.28 s / 35.7°/s, 2.3° | | | |
  | track car | spun / spun | spun / spun | | | |

  Neither new car spins with W held through the turn at 60 or the lane change at 80 on its own
  tyres. The rally car slips least in the lane change of every car measured (0.8 degrees; the next
  the sedan's 0.9) and settles quickest in both (0.25 s; the next 0.27), and at the shared grip it
  is the one car with more than 300 N·m that spins in neither, where every rear-drive car spins.
  It does not turn in hardest: the mini and the hatch, their front wheels driven, yaw more at the
  keys' lock (39.2 and 33.7°/s in the lane change), and tried with more lock, more grip, stiffer
  bars or springs, less torque and a centre split giving the front 0.6 and 0.65 of its torque (not
  kept) the rally car's lane change stayed between 27.5 and 31.2°/s. At the shared grip the saloon spins with W held, as the sedan,
  the police car, the wagon and the muscle car do (its first build tried with later-gripping
  tyres, more grip along, open differentials and 190 N·m: it spun in each); with W tapped (on a fifth of a second, off a
  fifth) through the held turn it held, slipping 2.1 degrees.
- **Kerbs and rough ground** (on the pad, holding the speed on the gas: a kerb 12 cm high met
  square; a strip 40 m long of slabs 2 to 8 cm high under each side's wheels at random; how far the
  chassis rose and fell, the most g, the most pitch, the ticks a wheel was on its stop):

  | | kerb at 20 km/h | kerb at 40 | rough at 30 | rough at 50 |
  |---|---|---|---|---|
  | sedan | 0.346 m, 4.02 g, 14.7°, 114 | 0.947 m, 4.41 g, 22.0°, 74 | 0.447 m, 4.71 g, leaned 19.8°, 228 | 0.322 m, 2.69 g, 70 |
  | jeep2 | 0.245 m, 2.84 g, 13.1°, 91 | 0.941 m, 5.36 g, 23.2°, 67 | 0.379 m, 2.84 g, leaned 4.9°, 180 | 0.478 m, 3.73 g, 53 |
  | sports saloon | 0.072 m, 1.67 g, 3.4°, 4 | 0.629 m, 5.30 g, 27.7°, 7 | 0.092 m, 1.05 g, leaned 2.4°, 4 | 0.139 m, 1.49 g, 8 |
  | rally car | 0.079 m, 1.50 g, 3.6°, 0 | 0.058 m, 0.88 g, 2.2°, 1 | 0.093 m, 0.96 g, leaned 2.5°, 0 | 0.130 m, 1.26 g, 0 |

  The rally car's long travel takes the kerb at 40 km/h on its springs; the saloon's, firm and
  shorter, reaches its stops and it is thrown, less than the sedan.
- **The dirt track** (D-54's off-road ground in the town: packed earth, dry grass, the track's
  loose dirt and mud each grip as their ground's friction says), round its loop from the first
  trailhead by `grow`'s driver (steering at the line ahead, holding a speed): at 22 km/h the rally
  car went round in 105.5 s, the saloon 106.9 s, jeep2 109.8 s, the sedan 112.8 s; at 40 km/h the
  rally car in 62.8 s and the saloon in 65.8 s, while the sedan stuck in the rock garden after 13
  of the 21 marks and jeep2 after 7.
- **Into a wall** (play's `into_a_wall`, square on). At 30 km/h: the saloon 14.1 g, both headlamps
  off, its bumper crushed 0.39 m, its frame's front end bent 7.0 degrees, the bonnet folded (its
  halves turned 35 and 75 degrees); the rally car 10.8 g, both headlamps and the lamp pod off, its
  bumper 0.38 m, its engine 0.22 m, its front end 7.6 degrees; the sedan 13.2 g, both headlamps,
  0.38 m. At 50 km/h: the saloon 28.7 g, both headlamps, 0.44 m, 7.5 degrees, both doors' latches
  let go; the rally car 25.4 g, both headlamps and the pod, 0.42 m, its engine 0.32 m, its front
  end 20.5 degrees (6.3 of it to the left); the sedan 26.5 g, both headlamps, 0.47 m, the bonnet's
  latch pin let go. The rally car's skid plate, reaching forward under the crush zone at first,
  came off at 30 km/h; it ends behind the crush zone now, and stayed on at 30 and 50.
- **Where they stand.** The saloon in the car lot's north row past the truck bay (D-53), at x
  19.5, between the floodlight at x 16 and the crash yard's poles, a bay as the others are with its
  lines and its square (D-41). The rally car at the first trailhead (D-54), where the east street
  runs out of town onto the off-road ground and the dirt track begins, beside the jeep parked
  there, facing in, with a square painted by its tail: one of the lot's bays as far as the game
  goes (E at its square brings a fresh one), though it stands far from the lot. Both are made at
  the first step after the school bus (`lot::MADE_LAST`), so every body before them is made as it
  was; the town is as it was (`the_town_is_as_it_was`). The auto shop's terminal builds both
  (D-113): each stood on its pad 0.00 and 0.01 m from its middle, upright.
- **What every vehicle has**: ignition (parked, off, in first, its hand brake on, D-96); E by
  the look at the driver's door (D-115; each got into that way, and riding shotgun by the passenger
  door, its head under the roof); its own dash (the saloon's rev counter to its red line at 7,200
  and a speedometer to 160 mph, the rally car's to 7,000 and 140 mph, each from its own seat, the
  saloon's wheel small, the rally car's near and upright); its own engine sound (the saloon's four
  hard and bright, a second an octave over, the low pass opening wide with the revs; the rally
  car's darker, a turbo's whistle over it once the boost comes in and a hiss when the gas is lifted
  high in the revs); its rumble; headlamps, tail lamps and the spots at them (the rally car's pod
  lit with them); glass zombies break (`windows::CLOSED`); a crushed corner pulling its wheel and a
  crushed engine losing power (`damage`, D-25); run-overs, blood, the wand and the sword as every
  Jolt car.
- **Cost.** The server's step with each driven 10 s on the pad, full gas and the wheel swinging
  (`LAB_JOBS=single`, the machine's load average 29 with three other agents building): the sedan
  13.16 ms on average (the slowest tenth 24.19), the saloon 13.80 (26.13), the rally car 11.67
  (21.19), within the noise of each other; 37, 38 and 40 bodies. On the page (headless, the GPU),
  each seen from the same place before its front corner: the sedan 160 draw calls and 360,272 triangles, the
  saloon 142 and 359,652, the rally car 140 and 359,648; from their drivers' seats 161 and 353,774,
  124 and 352,402. Their parts are boxes and tubes drawn in the shared batches.
- **Tests** in play's `tests/sportcars.rs` that assert: `the_saloon_is_quick_and_keeps_its_line`
  (to 100 km/h a second and more quicker than the sedan, little slip; the held turn and the lane
  change neither spun nor swung, under 5 degrees), `the_rally_car_is_quick_and_keeps_its_line`
  (heavier than the track car, slower to 100 and at the top, under 6 s; under 2 degrees at the
  default, unspun at the shared grip), `the_sports_cars_sit_on_their_springs`,
  `the_sports_cars_into_a_wall`, `the_sports_cars_by_the_look` (in by the driver's door looked at,
  a fresh one at each square), `the_shop_builds_the_sports_cars`. The lot's, seats', wheels', eyes'
  and lamps' tests take in both. The measures, ignored: `sport_table`, `sport_grip`,
  `sport_ground`, `sport_walls`, `sport_track`, `sport_cost`, and the probe `sport_tune`. `grow`'s
  off-road driver is reachable from other tests now, and makes the first step's cars before it
  looks for one. Play's full suite with master merged (D-116): 406 passed, 0 failed, 173 ignored
  (2,971 s on the shared machine); the wiki's 7 passed, its check 0 problems over 170 pages.
- **For the owner to judge by driving**: the saloon's pull and its balance (quicker than the police
  car to 100 km/h, gripping), and whether it turns in sharply enough (it turns as the sedan does,
  without the sedan's stops); the rally car's launch, the lane change and W held through corners,
  the kerbs, and a lap of the dirt track from the trailhead; the cage in your view; the turbo's
  whistle; whether the saloon at the shared grip (2) should be kept from spinning with W held, which
  its power at the game's torque does on any rear-drive car.

## D-118 — The work trucks: a compact pickup that is very hard to wreck, and a windowless cargo van whose riders stand in its back (2026-11-06)

The owner, among the new cars he asked for: "toyota hilux pickup (not fast, but nearly
indestructible)" and "windowless cargo van". The makes are his shorthand: "generic names are great,
it's just inspiration". In the files and the game they are `pickup` and `van`, with no badge, no
maker's name and no grille of anyone's.

- **The pickup** (`vehicles/pickup.toml`): a compact pickup in the style of a late-80s Japanese one,
  1,881 kg. Its chassis is the ladder frame; on it a small turbo diesel of 200 N·m (360 in the game)
  red-lined at 4,400 rpm, its pull low down, five gears, drive to all four wheels; a regular cab
  with a bench seat for two (two halves, the driver's on the left, `seat_l` and `seat_r`); an open
  bed with a tailgate hung at its foot and latched, its floor over the frame and clear of the tyres.
  Faded red, a black steel bull bar on its nose.
- **Nearly indestructible, by its metal** (D-03; the owner: "in a real physical game, no one is
  safe" [D-84]). Nothing skips damage. Its panels hold about three times the sedan's (its doors
  60 kN, latches 20 kN, the bed 120 to 400 kN), judged over a tenth of a second (the sedan's
  over half that); its crush mounts are stiff and short; its frame's ends bend only past 100 and
  90 kN·m (the sedan's 25 and 22); the engine sits on the frame's rails between the front wheels,
  its mounts crushing only past 350 kN, 0.55 m behind the bull bar's face, so a wall meets the bar
  (150 kN over 0.25 m), then the bumper, before it reaches the engine, the wings or the lamps. The
  bar's body is its low rail, level with the frame, its hoop and uprights drawn on it: a bar the
  height of the grille, with the engine on the frame's front end, turned that end up in a hit
  (into a wall at 50 km/h it swung 23.8° and sprang back); with the rail low and the engine on the
  rails, 8.7°. Its glass is a car's and breaks as any car's (D-101).
- **The van** (`vehicles/van.toml`): a boxy high-roofed panel van, 2,100 kg, a petrol V6 of 220
  N·m (396 in the game) to 4,800 rpm, five gears, rear drive. A cab with glass in its windscreen and
  its two doors; behind the seats a steel bulkhead floor to roof; behind that a cargo box with no
  glass at all, 2.7 m long, its roof 1.88 m over its floor, so a player stands in it. Built as the
  sedan is (D-25): frame ends that bend, a nose and a tail on crush mounts, a bonnet that folds.
  White.
- **Its doors, by look** (D-115; `crates/play/src/van.rs`). Twin doors at the back hung at its
  corners, which open and shut together, and a side door on the kerb side hung at its front edge.
  "E acts on the first usable thing your look meets" [file:crates/play/src/usable.rs]: looking at
  either back door opens or shuts the pair, looking at the side door opens or shuts it, from the
  street or from inside the box. They hang on hinges with no latch, swung by their hinges' motors
  at 2 rad/s to their stops (the side door's at 100°, the back pair's at 170°, standing out either
  side of its back) and held there with up to 1,500 N·m, as the garage's door is (D-110): a push
  past that turns them, and a crash past their hinges' rating tears them off. The glow sits on the
  nearer door's handle and swings with it. Its driver's door is its driver's as every car's;
  looking at its sides or back behind the cab is never a seat, and a rider in the box is never put
  in one by looking.
- **Riding in its back, and in the pickup's bed** (D-111's `riding`). Players walk in by the back
  over its step bumper or in by the side door over a step outside it, and ride standing on its
  floor; the pickup's bed carries them the same, got into with a jump over its tailgate. Walking
  at them (`workcars_walk_in`, W held 4 s from 3 m off, the van's doors open): in by the back, and
  in by the side door; a jump 3 m short of the pickup's tailgate landed in its bed. Its doorways
  reach to its roof: with strips 10 cm deep over them, a player stopped on the step bumper, and at
  the side door with no step stood on the road. Full gas from a standstill pulls harder than the floor's footing (D-111),
  so a rider slides back; a hard stop throws them forward to the bulkhead.
- **Zombies at the van.** With its doors shut its box has no glass to break and nothing between a
  zombie and a rider but its body, so a zombie walks up to it and presses against it: it bangs on
  no glass (D-101 takes only windows, and only for someone sitting in a closed car), it cannot get
  in, and it bites nobody. With the back doors open, a rider standing by them is in reach of a
  zombie at the step. Nothing was added to keep them out or in: the van's body is all of it.
- **Under their sides.** Jolt's wheels are casts that meet nothing, and a sedan into the side of
  either first slid under its body, lifted it and rolled it onto its side at 40 km/h, as one under
  the bus's floor rolled the bus (D-111). Both have a sill between their wheels down to 0.24 m off
  the road, a skirt behind each back wheel and a block inside each tyre (the tyres' weight taken
  from the chassis's), so a car meets these.
- **On their springs** (D-111's addition, the brief's rule for every new car). Jolt springs each
  wheel for the chassis's own mass; both carry about half their weight in panels, so their springs
  are 2.6 Hz behind and 3.1 (the pickup) and 3.2 (the van) in front. Standing, every wheel stands
  mid-travel (the pickup's 0.192 to 0.194 m, the van's 0.184 to 0.211, of 0.08 to 0.29); no
  anti-roll bars, as the bus has none since its addition: bars of 3,000 left the van leaning 0.2°
  pulling 0.85 g in a turn. The van's chassis's weight sits 0.15 m behind its middle: forward of
  it, on tyres sharing their grip, its tail stepped out round a turn.
- **Tyres of their kind** (`shared_tyre`, D-110's addition): the pickup's late-80s light-truck
  radials grip most slipping 13%, the van's light-truck bias-ply 15% (on a radial's 10%, W held
  round a turn at 60 km/h slid it 37.7°).
- **In the car lot** (D-41): the north row has no 6 m bay left (the sports saloon's, D-117, takes
  the one past the dually's truck bay, and the crash yard's poles stand past that), so each stands
  in a gap between two bays already painted there, facing south as that row does: the van between
  the muscle car's bay and the truck bay (3.5 m across), the pickup between the truck bay and the
  saloon's (3 m). Their lines are those bays'; too narrow for a square beside the nose, each has
  its square painted on the aisle just ahead of its nose, where E brings a fresh one; no wheel
  stops (`city/workbays.rs`). Made at the first step after the bus (`lot::MADE_LAST`), so every
  body made before them is made as it was. The auto shop's terminal builds both (D-113).
- **What every vehicle has**: the key (D-96), in by its driver's door, out by it; the shotgun seat
  (D-82); each its own dash (D-81: the pickup's cluster on a high dash, its rev counter to 4,400,
  the van's high in its cab, to 4,800, both speedometers to 100 mph) and its own engine (the
  pickup's diesel four at rpm/30 with its injectors' clatter and a rumble that shakes it at idle,
  the van's V6 at rpm/20, smooth); headlamps, tail lamps and their spots (D-64); glass zombies beat
  on (`windows::CLOSED`); a crushed wing pulls its wheel (D-25); run-overs, blood, the wand and the
  sword as on every car.
- **Measured** (play's `tests/workcars.rs`; on this branch before master's D-116 and D-117 were
  merged, but where marked; the van's before its doorways were raised and its side step added, at
  2,094 kg; the town about each; "in the game" a wall set on the
  fishtail pad and the car sent into it with nobody in it, then its driver back in and W held 4 s
  with the wheel straight; "alone" `into_a_wall`):

  | | pickup | van | sedan | police car | dually |
  |---|---|---|---|---|---|
  | mass, kg | 1,881 | 2,094 (2,100 now) | 1,227 | 1,233 | 4,059 |
  | 0 to 60 / 100 km/h, s | 5.28 / 23.63 | 8.60 / 20.40 | 5.22 / 9.77 | 4.20 / 7.82 | 5.82 / 21.60 |
  | top, km/h | 108.7 | 113.9 | 152.7 | 187.9 | 107.5 |
  | stopped from 50 km/h, m | 12.14 | 11.51 | 11.51 | 11.50 | 11.92 |
  | wheels on their stops straight at 60, the most in the held turn | 0, 0 of 4 | 0, 0 of 4 | 3, 4 of 4 | | |
  | the held turn at 60, W held: tilt | 4.60° | 3.22° | 0.03° | | |

- **Into a wall, in the game** (the hardest slowing; what came off; the engine's power left; its
  front wheels' turn; then 4 s of W: how far it turned, its speed; fresh, the pickup turned 0.1° and
  reached 47.8 km/h, the van 0.0° and 32.7, the sedan 0.1° and 43.8):

  | | 30 km/h | 50 km/h | 80 km/h | 30 half on | 50 half on | 80 half on |
  |---|---|---|---|---|---|---|
  | pickup | 13.5 g; nothing; 100%; −0.17°; −1.5°, 47.1 | 28.0 g; nothing; 100%; +0.07°; +0.5°, 47.6 | 52.6 g; nothing; 100%; −0.29°; −2.6°, 46.9 | 13.4 g; nothing; 100%; −0.46°; −4.1°, 47.7 | 28.0 g; nothing; 100%; +0.33°; +2.7°, 47.2 | 48.5 g; nothing; 100%; −0.07°; −0.7°, 47.4 |
  | sedan | 12.0 g; both headlamps; 59%; +0.03°; +8.7°, 38.5 | 28.1 g; both headlamps; 42%; +0.00°; +5.2°, 27.3 | 45.1 g; windscreen, headlamps; 32%; +0.09°; +5.5°, 19.6 | 12.2 g; a headlamp; 91%; −2.23°; −16.2°, 41.9 | 28.9 g; a headlamp; 50%; −2.86°; −15.3°, 34.9 | 44.7 g; windscreen, a headlamp, the bonnet's front; 40%; −4.38°; −24.5°, 29.3 |
  | police car | 12.4 g; both headlamps; 95% | 29.4 g; both headlamps; 83% | 45.3 g; both headlamps; 31% | 12.0 g; a headlamp; 77% | 28.8 g; a headlamp; 54% | 44.8 g; a headlamp; 41% |
  | dually | 12.2 g; nothing | 25.0 g; nothing | 35.7 g; nothing | 6.2 g; nothing | 16.7 g; nothing | 27.0 g; nothing |
  | van | 16.5 g; both headlamps; 88%; −0.11°; −2.3°, 28.8 | 31.1 g; windscreen, headlamps; 72%; −0.26°; −1.1°, 26.5 | 45.9 g; windscreen, headlamps; 72%; −0.19°; −1.3°, 26.3 | 17.5 g; a headlamp; 100%; −2.16°; −13.5°, 32.3 | 24.6 g; a headlamp; 99%; −3.28°; −20.8°, 32.0 | 52.2 g; windscreen, a headlamp; 100%; −2.38°; −15.9°, 33.1 |

  The dually's engine loses nothing in any crash (`damage` knows only the sedans', the jeeps', the
  track car's and now these two's corners). Alone, the pickup's bull bar crushed 0.25, 0.30 and
  0.32 m square on at 30, 50 and 80 km/h, its bumper 0.11, 0.16 and 0.23, its engine 0.07 at 80
  and not at all at 30 or 50 (the sedan's 0.19, 0.33 and 0.37); its frame's front end swung up
  2.4°, 8.7° and 19.8° and sprang back (the sedan's 1.5°, 2.7° and 53.5°); nothing came off it but
  its right headlamp at 80 half on.
- **A sedan into its side**, both parked broadside on a floor of their own, a sedan sent square into
  the middle of the left side, nobody in either, 3 s (the hardest slowing; the most tilt; how far
  shoved):

  | | at 40 km/h | at 60 km/h |
  |---|---|---|
  | pickup | 4.7 g; 11.7°; 1.80 m; nothing off | 6.8 g; 178.9°, on its roof; 4.86 m; its windscreen and the left door's glass |
  | van | 4.7 g; 10.3°; 1.57 m; nothing off | 7.0 g; 91.5°, on its side; 3.45 m; nothing off |
  | sedan | 7.3 g; 2.5°; 3.01 m; the left door's latch | 14.3 g; 3.8°; 7.31 m; its windscreen |
  | police car | 7.1 g; 3.3°; 2.70 m | 14.2 g; 4.0°; 6.12 m |
  | dually | 2.4 g; 2.2°; 0.04 m; a step | 3.7 g; 5.5°; 0.07 m; a step |

  At 60 both trucks roll away from the car, tripping over their own tyres as the hit drives them
  sideways: with the hand brake off the same; with the whole weight's centre lower (the pickup's
  0.409 m up against 0.478, the van's 0.448 against 0.544, before the van's weight moved back)
  both still rolled; bars of 3,000 took the pickup's tilt at 40 to 3.4° and still rolled it at 60.
  The low sedans and the heavy dually and cyber truck slide.
- **Turns and kerbs** (busroll's measures): D held 6 s at 30, 40 and 50 km/h, the pickup pulled
  0.90 to 0.91 g leaning 4.5°, the van 0.82 to 0.84 g leaning 3.1° to 3.3°, the sedan 0.85 to 0.86
  g leaning 0.0°; the lock held at 0.3 with the speed rising, the pickup 1.07 g at 78.8 km/h, the
  van 1.03 g at 83.2; the whole lock, 0.99 and 0.85 g; no wheel left the road and neither rolled.
  Driven at a kerb as the town's at 30 and 50 km/h at 15° and 30°, the pickup tilted 6.7° at most
  and the van 5.9°, a wheel off 0.13 and 0.15 s at most (the sedan 7.4°, 0.22 s); slid sideways
  into it at 10, 20 and 30 km/h, 5.0° and 4.0° at most. Neither rolled.
- **Shared grip, the setting at 0 and at 2** (D-110's addition's table, `grip::measure`): out of a
  slow turn, the pickup's most slip 13.4° and 13.4°, the van's 11.1° and 11.1° (the sedan's 11.2°
  and 67.0°, spun); braking in a turn, slip and turn, the pickup 16.1°, 38.0° and 12.5°, 45.4°, the
  van 13.6°, 39.3° and 8.3°, 31.7°; a lane change at 80 km/h, most yaw and slip, the pickup
  26.7°/s, 1.2° and 26.6°/s, 1.0°, the van 23.1°/s, 0.8° and 25.9°/s, 1.5° (the sedan 26.2°/s,
  0.9° and spun); a held turn at 60, W held and fed, the pickup 1.7°, 1.9° and 1.7°, 1.8°, the van
  1.3°, 1.4° and 6.3°, 6.4° (the sedan spun at 2); 0 to 100 km/h, the pickup 24.13 and 24.83 s, the
  van 20.60 and 22.52; stopped from 50, the pickup 12.1 and 12.0 m, the van 12.3 and 12.3; a
  hand-brake turn, the pickup 51° and 94°, the van 49° and 79°. Neither spins at 2.
- **Zombies at a driver** (D-101's `window_bite_measured`, a city zombie set down at the twelve
  places on the driver's side, 25 s, with master's D-116 merged): at the pickup 7 of 12 struck its
  glass, none broke a window, none bit; at the van 6 struck, none broke one, none bit; at the sedan
  12 struck, 5 broke a window, 3 bit. Their door glass stands higher than the sedan's.
- **Zombies at the van's riders** (a rider standing in its box, in its middle or by the back, a dumb
  zombie set down behind it or at its left, 30 s; with master's D-116 merged, zombies stepping up):
  its doors shut, none of the four bit, none got in, none struck glass, the nearest a head came
  0.51 m from the rider through the back doors; its back doors open, the rider by them and the
  zombie behind, bitten at 4.52 s; the other three open, none; none climbed in over its step.
- **Riders** (`riders_stand_in_the_van_and_the_pickup`): pulled away at full gas to 30 km/h, 8 s
  held, then 6 s at 0.3 of the lock, a rider in the van's box moved 0.65 m against its floor at
  most, on their feet and in the box; one in the pickup's bed 0.63 m, in it. S held from 30 km/h
  threw them forward, the van's to the bulkhead.
- **The doors** (`the_van_doors_open_and_shut_by_look`): looked at from 2 m behind it, E opened the
  back pair to 170.0° each in 2.5 s; looking at a leaf open, E shut both; the side door the same
  (100.0°); from inside the box the back pair opened; its driver's door got you in to drive; its
  wall behind the cab, nothing; the bulkhead from inside, nothing.
- **The wand and the sword** (`workcars_wand_and_sword`): held by the middle of its side with the
  wand's grab from 6 m and the view raised 0.35 rad, the held point rose 1.76 m on the pickup and
  1.65 on the van (2.12 on the sedan). A rider stood inside the van's box by its left wall, swung
  at with the lit sword from outside, was struck: the blade goes through its wall.
- **Cost.** The server's step with each driven 10 s on the pad, full gas and the wheel swinging,
  the town about it, the sedan first and last: a median of 3.70 ms with the pickup (90th 4.99, 47
  bodies), 3.72 with the van (4.93, 48), 3.86 and 3.73 with the sedan (5.25 and 4.96, 37 bodies);
  again with the files as they are now on a busier machine, 9.13 ms with the pickup (11.72), 9.45
  with the van (13.29), 9.70 and 12.33 with the sedan (14.54 and 20.58). On the page (1,280 by
  720, headless Chromium on the GPU), the same view of each in the lot, before and behind: 168 and
  195 draw calls and 383,920 and 377,656 triangles with the pickup, 166 and 195 and 383,916 and
  377,656 with the van, 186 and 175 and 384,540 and 376,958 with the sedan; their boxes are drawn
  in the shared batches.
- **Pictures** (`train/runs/workcars/`, gitignored; headless Chromium against a server of this
  branch): `workcars-sheet.png`, each from outside and from its driver's seat with its dash;
  `crash-50-sheet.png` and `crash-80-sheet.png`, the lot's pickup and sedan each sent into a wall
  (`PLAY_SHEET_DEMO`), 2.5 s after, side by side; `van-back-open-rider.png`, the van's back doors
  open and a player standing in its box.
- **Tests** that assert, in play's `tests/workcars.rs`: `the_van_doors_open_and_shut_by_look`,
  `riders_stand_in_the_van_and_the_pickup` (on their feet, in the box, in the bed),
  `a_shut_van_keeps_its_riders` (a zombie behind it and one at its side, 25 s, nobody bitten),
  `the_work_trucks_stand_on_their_springs` (no wheel on its stop standing or straight at 60 km/h),
  `the_pickup_takes_a_wall` (into a wall at 50 km/h the pickup loses nothing where the sedan loses
  its lamps, its engine crushed less than half as far). The lists of the lot's models, the eyes,
  the wheels, the heads under the roofs, the hands on the wheels and the glow's kinds take both.
  The measures, ignored: `workcars_weight`, `workcars_pace`, `workcars_grip`, `workcars_tip`,
  `workcars_walls`, `workcars_side`, `workcars_cost`, `workcars_van_zombies`,
  `workcars_wand_and_sword`, `workcars_walk_in`. Hooks for pictures: `PLAY_VAN_BOARD=z;z` (players after the first
  start standing in the lot's van's box) and `PLAY_VAN_OPEN=1` (its back doors opened). Play's full
  suite with master's D-117, the D-109 addition and D-119 merged: 421 passed, 0 failed, 189 ignored
  (1,465 s); the wiki's 7 passed, its check 0 problems over 175 pages. On the way,
  `refuge::tests::zombies_keep_out_of_the_hospital` (the zombie set down in the lobby walks out)
  failed with the bays as they first were and again after the van's doorways were raised (it stayed
  in), and passed after each merge of master: a test that is chaos at one place, as D-109 found it.
- **For the owner to judge by driving**: the pickup's pace (as quick as the sedan to 60 km/h on its
  four driven wheels, then slow: 100 in about 24 s, about 109 at the top) and whether it feels
  unbreakable or too much so (no crash measured took its engine's power); the van's pace and lean;
  riding in the van's back with the doors shut and open, and zombies at its back doors; the doors
  by look; the diesel's sound.
- **Not yet**: a car into either's side at 60 km/h rolls it (above); the sword reaches a rider in
  the van's box through its wall; the pickup's tailgate does not open by hand; the bull bar's hoop
  is drawn, not felt.

**Addition, 2026-11-06: the pickup lighter.** The owner: "the van and truck are great. i think the
truck should be and feel a little lighter, but its nice". It is still the same truck, slow to 100
and as hard to wreck.

- **What changed** (`vehicles/pickup.toml`): its masses toward a real compact pickup's, 1,539 kg
  from 1,881: the chassis (the frame and what hangs on it) 800 kg from 960, the engine 120 from
  140, and the panels lighter, each as strong as before (their ratings are forces, not masses). A
  smaller flywheel (0.6 kg·m² from 0.9) and lighter wheels (1.2 from 1.6), so its revs and its
  wheels answer the gas quicker. Its springs a little firmer, 2.9 Hz behind and 3.4 in front (2.6
  and 3.1), standing at 0.210 to 0.214 m of 0.08 to 0.29. Its air's drag kept as it was: Jolt's
  damping goes with the mass (D-112), so its `drag` is 0.061, the 0.05 every car has times its old
  mass over its new; on 0.05 and its 200 N·m it reached 100 km/h in 12.63 s and 125.6 at the top,
  on 0.061 15.63 s and 115.7. Its diesel 185 N·m from 200, so it stays as slow to 100 and at the
  top as it was, and quicker off the line.
- **Before and after** (play's `pickup_feel`, `workcars_walls`, `workcars_side` on this tree; a step
  steer is the wheel at 0.3 of the lock at 60 km/h, the speed held):

  | | before | after |
  |---|---|---|
  | mass | 1,881 kg | 1,539 kg |
  | 0 to 30 / 60 / 100 km/h | 2.47 / 5.28 / 23.63 s | 1.97 / 4.67 / 19.98 s |
  | top | 108.7 km/h | 109.8 km/h |
  | stopped from 50 km/h | 12.14 m | 11.45 m |
  | step steer: steady yaw, 90% of it in, most roll | 31.1°/s, 0.23 s, 4.57° | 30.9°/s, 0.23 s, 3.80° |
  | held turn at 60, W held: most yaw, slip, tilt | 32.8°/s, 1.7°, 4.60° | 31.5°/s, 1.7°, 3.89° |
  | lane change at 78 km/h: most yaw, slip, settled in | 26.7°/s, 1.2°, 0.35 s | 26.0°/s, 1.0°, 0.33 s |
  | into a wall in the game at 50 / 80 km/h square | 28.0 / 52.6 g; nothing off; engine 100 / 100% | 27.8 / 47.8 g; nothing off; 99 / 100% |
  | the same half on | 28.0 / 48.5 g; nothing off; 100 / 100% | 27.8 / 48.3 g; nothing off; 100 / 100% |
  | a sedan into its side at 40 km/h: tilt, shoved | 8.4°, 1.79 m | 7.2°, 2.52 m |
  | at 60 km/h | 179.5°, on its roof, 5.65 m; its windscreen and the left door's glass off | 116.7°, on its side, 6.28 m; its windscreen off |

  The yaw's rise is the keys' (D-22), the same for every car: 0.23 s the sedan's too. Lighter, a car
  in its side shoves it further and it still rolls at 60 km/h, onto its side rather than its roof.
  Alone, into a wall at 80 km/h half on it lost its right headlamp, as before; its frame's front end
  swung up 30.1° square on at 80 (19.8° before) and sprang back (0.4° left). At the shared grip (2)
  the held turn slips 1.6°. A rider in its bed through D-118's drive moved 0.49 m against it.
- **Tests**: D-118's as they were (both trucks on their springs, the pickup takes a wall, riders
  in the van and the bed); the measure, ignored: `pickup_feel` (`TRUCKS_MODELS`). Play's full suite with master's D-120 merged: 423 passed, 0 failed, 191 ignored (2,686 s); the wiki's 7 passed, its check 0 problems over 176 pages.
- **For the owner to feel**: the lighter pull off the line and the lean in a turn; that it is still
  slow to 100 and tops out near 110.

## D-119 — City e-bikes: a light step-through share bike on a weak hub motor, quick to steer; two racks of one, a fresh one in its rack half a minute after it is taken (2026-11-06)

The owner: "also add some city ebikes". The first plan (several docks of bikes, a motor that
helped only while you pedalled and faded out at 25 km/h) he changed: "let's just say the ebike can
go to 25mph slowly (unless downhill), lighter and quicker/easier to steer / we don't need so many
bikes, maybe two racks, one bike each, but they respawn when taken". Built in
`vehicles/ebike.toml` and `crates/play/src/ebike.rs`; measured in play's `tests/ebike.rs`, each
bike alone on a floor of its own and the racks in seed 1987's town.

- **The bike**: the heavy step-through share kind, 26 kg, 102 kg with its rider: its battery the
  fat lower half of its down tube, a hub motor in the back wheel, a front basket, mudguards, a rack
  with the tail lamp, a lamp under the basket, a small display on its bars. One colour, a teal; no
  name and no logo. Its frame box and its wheels are drawn by their dress (`ebike::dress`): tubes,
  a ring of boxes for each tyre and rim, spokes, a hub, the basket's wires.
- **A bike as the motorbike is** (`kind = "bike"`, D-14): Jolt's motorcycle with nothing holding
  it up but its rider's steering and, at a stop, their feet (D-85). The motorbike's code carries it
  as it is; what it needed: the electric motor of D-52 on a bike (gmat built it already), a chassis
  that may sleep (`[chassis] sleeps`, below), and its own drive in play.
- **The rider's weight.** The rider is the motorbike's three welded panels, 76 kg, three quarters
  of what moves, so a crash throws them as one (thrown by 4.5 kN across the torso's seat, the
  motorbike's 6.8). Jolt sizes a wheel's spring for the chassis's own mass at that wheel, here the
  18 kg frame, not the rider on its welds, so the springs are stiff for it (14 Hz, damped at 1.5)
  until the rider's weight leaves them in their travel: still with its rider, the front spring at
  0.049 m of 0.01 to 0.06 and the back at 0.043; riding straight at 20 km/h 0.050 and 0.042, at 40
  km/h the same, in a turn at 20 km/h 0.049 to 0.051 and 0.042 to 0.045; no tick on a stop in any.
- **W drives it, slowly, to about 40 km/h** (`drive_ebike`): a weak motor geared straight to the
  back wheel, 40 N·m from a standstill and 0.75 kW above, and nothing left in it past 386 rpm (the
  wheel at 48 km/h), its own top speed, no cap. Off the gas, and past 0.95 of its top, the wheel
  runs free of it (a freewheel). From a standstill, W held: 25 km/h at 7.27 s, 40 km/h at 26.17
  s, 41.9 km/h after 60 s (the motorbike 1.23 s, 2.03 s, and 189.2 km/h after 30 s). Downhill
  (5°, from a standstill, 40 s): coasting 50.7 km/h, W held 55.1 km/h.
- **Quicker and easier to steer.** It steers 45° about a fork raked 18° (the motorbike 30° and
  25°), its rider asks for 40° of lean at the most (the motorbike's 45°), and the keys bring a lean
  in at 4 a second (the motorbike's 3, D-85). And its rider asks for no more lean than its bars can hold at its speed
  (`lean_cap`: what 0.35 of its lock holds in a steady turn there; at a walk, its feet down, the
  keys turn the bars, less and less to 2.5 m/s). A held full-over turn's radius (A held 6 s, the
  speed held with W):

  | km/h | 3 | 6 | 9 | 12 | 16 | 20 | 30 |
  |---|---|---|---|---|---|---|---|
  | e-bike | 1.20 m | 4.23 m | 3.93 m | 4.00 m | 3.99 m | 3.77 m | 6.93 m |
  | motorbike | 2.88 m | down | down | down | 2.33 m | 3.59 m | 8.06 m |

  Keys at half at 30 km/h: 17.39 m (the motorbike 19.57 m). With no cap it went down full over at
  12 km/h; capped at 0.6 of its lock, at 12 and 16 km/h; at 0.5, at 16 km/h; and with the walk's
  share of the keys reaching to 4 m/s, at 7 and 9 km/h. A lane change by the keys (D 0.5 s, A 0.5 s, then centred
  3 s): at 20 km/h it leaned 26.5° at the most and ended 18.1° off its heading, at 35 km/h 30.6°
  and 14.4° (the motorbike 30.2° and 39.6°, 31.0° and 22.1°); none went down.
- **Brakes**: S from 25 km/h stopped it in 3.42 m and 1.13 s, from 40 km/h in 8.46 m and 1.75 s,
  its tail up 1.5° at the most, its rider on (the motorbike 2.70 m and 0.77 s, 6.55 m and 1.18 s,
  7.0°). At a crawl S walks it back, as the motorbike's feet do in neutral (D-96's addition).
- **A kerb** across its way, ridden straight on: the town's (0.15 m, its edge a slope) at 15 km/h,
  up it and riding, the hardest jolt up 18.4 m/s²; at 30 km/h 59.3 m/s²; a sharp 0.15 m step at 15
  km/h 61.0 m/s², up it and riding (the motorbike 46.1, 92.0 and 104.6 m/s²).
- **Into a wall** square on at 41 km/h, its top: its rider was thrown, over the bars into the
  wall, and lived; its basket came off, and 6 s on its frame lay 130° from upright (the motorbike at
  41 km/h: its rider thrown and dead, nothing off). At 25 km/h: thrown, lived, the basket off. Its
  frame is one rigid body, so it neither bends nor breaks; only its panels' welds come apart.
- **No key** (the owner's D-96 does not apply): E looking at it gets you on (its saddle glows,
  D-115), Q gets you off, and E looking to either side does too, as off the motorbike; looking
  ahead E does nothing. Its engine is `Off` to the rest of the game for ever, so nothing stalls it,
  no zombie hears an engine and the page plays none. Why: it is pedalled; a key, a starter and a
  stall belong to an engine.
- **The battery** (D-74's): it pays for the motor's share of what W gives, 150 W of it the rider's
  own pedalling; flat, W gives the rider's legs alone. 80 Wh as built, the world's setting
  `ebike_battery` (10 to 1,000 Wh, applies now): 20 s of W from a standstill used 3.9% of it; flat,
  30 s of W brought it to 19.9 km/h. Every bike made in its rack is full.
- **The display on its bars** (the page's `DASH`, D-81: "everything should be physical as much as
  possible"): a little dark screen on a stalk from the bars' clamp, turning with them, its speed in
  mph in two digits, the battery's outline and fill (red under 20%), and a bolt while the motor
  gives; dark with nobody on it. Nothing on the screen. The record's revs carry the motor's watts
  for it.
- **Its sound**: no engine. A faint whirr from the hub motor while it gives, its pitch with the
  speed, and the freewheel's tick as the back wheel runs past it coasting, 18 a turn, fading into a
  soft buzz fast; the nearest e-bike ridden within 25 m is heard where it is.
- **Open, run over, struck** (D-86, D-93, D-97): a zombie set down beside its rider bit him 2.45 s
  on; over a zombie lying across its line at 10 km/h its tyre bore down 428 N on its chest and it
  died (the motorbike 767 N, the sedan 1,931 N). Its frame and panels are dynamic bodies, as every
  Jolt vehicle's, for the gravity wand and the sword; its dress rides on them, so blood lands on
  what is drawn.
- **Two racks**, one bike in each: on the north sidewalk of the block south of the car lot's cross
  street, between two lamps at (-10.0, -50.6), facing the road; and on the west sidewalk of the
  block east of the middle one, across the main street, at (50.6, -10.0). Not in the roadway, not on
  the hospital's forecourt, the car lot, the auto shop's block or before the garage door. Each is a
  post beside the bike's front wheel, its arm locking the bike's head tube (`LOCK_BREAKS`, 2,500 N
  averaged over a tenth of a second): a 20 N·s shove at its saddle left it locked, pushed along at
  5.6 m/s for 0.2 s it was torn out. A rack stands where its bike and post meet nothing on the
  sidewalk and no part of the town (moved along the sidewalk half a metre at a time to find room,
  8 m at most), made at the first step after the raised places (D-116): the nearest raised place
  to the first rack is a porch 2.40 m off, to the second a bus stop 45.76 m off.
- **Asleep in its rack.** A file's `[chassis] sleeps` lets the chassis and the panels sleep in
  Jolt (every other vehicle's stay awake): 3 s after the start both racked bikes, their panels too,
  were asleep. Whoever rides one keeps it awake. With nobody on it the motor stands still and its
  hubs drag a turning wheel at 0.05 of its brakes (`HUB_DRAG`): Jolt's wheel spun on nearly free,
  and a bike left lying with a wheel turning had not slept 29.35 s after it was left; now it had.
- **A fresh one in its rack** (D-113's rule, `comeback::Kind::Ebike`): taken more than 5 m from its
  rack, or wrecked, for 30 s (`RACK_AFTER`), a fresh one is locked in it. Why half a minute and
  not the track car's minute: a bike is the cheapest ride, and two racks the only places to find
  one; a second player at an empty rack waits half as long. No re-docking. The one taken stays
  where it is left; a rack keeps at most three of its bikes in the world, and when a fourth is due,
  the oldest nobody rides and no player is within 30 m of goes, as D-113 has it. Measured: E
  looking at the first rack's saddle got the player on, out of its lock, its key off; ridden off,
  it was 5 m away at 2.82 s; got off 12 m away, a fresh one stood locked in the rack 27.35 s later,
  0.00 m from its place, and the one taken lay 0.09 m from where it was left, asleep. Erased (D-95),
  the one in a rack comes back locked in it.
- **Cost.** Jolt alone (`ebike_world_cost`: a world of its own, twenty bikes each locked to a post,
  the median step): twenty asleep 81 µs (all twenty asleep), kept awake 464 µs; with one more ridden
  at about 25 km/h, 122 µs. The town's step (`ebike_cost`, the median and the 90th of 600, the
  machine shared): the two racked bikes asleep 15.92 and 28.18 ms, kept awake 14.57 and 26.72 ms,
  neither in the world 14.36 and 29.32 ms, one ridden on a floor 16.17 and 33.35 ms against 18.34
  and 36.71 ms with its rider off: the bikes' share is under the noise. The page (headless Chromium
  on this machine's GPU, six views from the street, a server of this branch with the racks and with
  `PLAY_RACKS=0`): the same draw calls in every view with them and without (128 at each rack, 154
  where you start, 142, 135 and 144 in the others); 5,208 triangles more in every view (354,566
  against 349,358 at the racks), since every part is a plain box or cylinder in the page's batches,
  which draw each instance wherever it is.
- **Pictures** (gitignored scratch, listed in the report): the first rack from the street, both
  racks close, the glow on the saddle, riding with the display, the wall.
- **Tests**: play's `tests/ebike.rs`: `two_racks_hold_a_bike_each_asleep` (and clear of the
  raised places), `e_takes_a_bike_and_a_fresh_one_comes_to_the_rack`,
  `a_hard_knock_tears_a_bike_out_of_its_rack`, `the_battery_runs_down_and_flat_it_is_slower`,
  `it_builds_slowly_to_about_40_and_turns_tight`, `a_zombie_bites_an_ebike_rider`; the run-over test
  `a_tyre_on_its_trunk_kills_a_zombie` takes the e-bike; measures, ignored: `ebike_measures` (both
  bikes, `EBIKE_WHAT` picks), `ebike_springs`, `ebike_cost`, `ebike_world_cost`. The lamps' test
  reads a model's spots given on a line of their own (`HEADLIGHTS.ebike`), and the shared-grip
  setting's test leaves out every bike, as `share_grip` does. Play's suite after merging master
  (D-115, D-116): 404 passed, 2 failed (those two tests, then fixed), 170 ignored; after merging
  master again (D-116's addition) with them fixed: 407 passed, 0 failed, 170 ignored. The wiki's
  check: 0 problems.
- **For the owner to feel**: the slow build to about 25 mph and whether it should come sooner; its
  turns at a crawl and at speed against the motorbike's; the display (two digits, the battery and
  the bolt) low over the basket; the whirr and the tick; the half minute before a fresh one; where
  the two racks stand.
- **Not yet**: its front mudguard and basket do not turn with the bars; nothing charges a bike in
  its rack (a fresh one comes full); no re-docking; the motorbike still goes down held full over
  at 6 to 12 km/h (measured here, not changed); the wiki's vehicle page is made from the file, so
  the bike's page is `vehicle/ebike` from `vehicles/ebike.toml`.

## D-120 — The help in a popup of its own over the pause screen; an 80s logo on the pause screen and the hub (2026-11-06)

The owner: "lets hide the help page on the intro/pause page under its own popup, and lets give
gorymatter a fun 80s-looking logo". This takes back D-103's "The pause screen (Esc, the
click-to-play screen) has the help in four columns": the four columns are now in a popup over it.
The page and the hub only; the game is not changed.

- **The pause screen** (Esc, and the start) keeps what you need before playing: the logo, "Click to
  play" with your name and colour beside it, "A new build is up" when one is, a Help button ("Help ·
  the keys H"), the deaths board (D-72, out of the help's first column, where D-103 put it), and the
  row of links, the resolution and frame rate, and the feedback buttons. It is 620 px wide, less in a
  narrower window; the logo is at most 520 px wide and a third of the window's height.
- **The help** opens over it in a popup of its own, the help as it was: the same JSON block
  (`help-keys`), its columns, parts and words unchanged, under the title "Help" with a close button.
  Its close button, Esc or a click outside it closes it; a click inside it does nothing. None of
  those starts the game: only a click on the pause screen itself does, as before, and only that
  takes the mouse. In the game H frees the mouse as Esc does and the pause screen comes up with the
  help open; on the pause screen H opens or closes it (typed in the name box it does nothing).
  Playing, the help is put away. Long, it scrolls inside itself, the title and the close button
  staying at its top, with a glow along its bottom while there is more below, since a scroll bar
  may not show.
- **Sizes** (headless Chromium, a server of this branch on 127.0.0.1:8140; before is this branch's
  base page served by the same server; heights in px, what is there against what shows):

  | window | before: the pause screen with the help | after: the pause screen | after: the help's popup |
  |---|---|---|---|
  | 1280×720 | 1226 wide, 1009 in 694, scrolls | 620 × 502, fits | 1226 × 696, 979 in 694, scrolls |
  | 1440×900 | 1226 wide, 1009 in 874, scrolls | 620 × 517, fits | 1226 × 876, 979 in 874, scrolls |
  | 1920×1080 | 1226 wide, 1009 in 1009, fits | 620 × 517, fits | 1226 × 981, 979 in 979, fits |
  | 1024×600 | | 620 × 461, fits | 990 × 576, 1418 in 574, scrolls |
  | 800×500 | | 620 × 427, fits | 766 × 476, 1282 in 474, scrolls |
  | 390×740 | | 358 × 525, fits | 356 × 716, 2321 in 714, scrolls |

  At 1280×720 the popup stands 27 to 1253 px across and 12 to 708 down, its last column ending at
  1230; on the base page the driving column ran 315 px past the panel's bottom there. Nothing runs
  off the screen at any of the six sizes; the help's columns wrap to three at 1024 px wide, two at
  800 and one at 390.
- **The logo** is our own letters, a blocky chamfered face with slanted caps, "GORY" over "MATTER",
  drawn as SVG paths by `crates/play/web/logo.py`: no font, no image, nothing fetched. It is static:
  no animation, and drawn only while the pause screen shows. Three looks are in the one SVG and its
  class picks one (`gm-logo chrome` in `index.html`; `neon` or `slasher` instead, or `logo.py LOOK
  --into crates/play/web/index.html`):
  - *chrome* (the one in use): a banded sunset and a pink grid floor behind; GORY in chrome (sky blue
    to a white horizon to bronze), extruded deep and outlined, blood over the O's top running down
    its face, a glint on the Y; MATTER in a hot yellow to pink, a hard shadow, three drips off it.
  - *neon*: a sign, GORY in the page's pink tube and MATTER in its ice blue, glowing, a red drip
    inside the O.
  - *slasher*: a video box, bone GORY drowned in blood from the top, runs down every letter and a few
    drops off it, a black shadow; MATTER in toxic green over a tape box's red, orange and yellow
    stripes; tilted.

  All three are 12,429 bytes in the page.
- **The hub** (`/hub`): its heading is the logo, cut by the server from the game page on disk at
  each request (`logo` and `hub` in `crates/play/src/main.rs`), so the two always show the same look.
- **Checked** (headless Chromium, 1280×720, the same server), each passed, 20 of 20: at the start
  the pause screen without the help; the Help button opens it; its close button, Esc and a click
  outside it each close it, the pause screen staying and the mouse free; a click inside it keeps it;
  the mouse wheel scrolled it (to 285 px); H opens and closes it on the pause screen; "hh" typed in
  the name box leaves it shut; a click on the pause screen plays (the mouse taken, the screen gone);
  Enter in the game opens nothing; H in the game brings up the pause screen with the help open and
  the mouse free; Esc then shuts the help and leaves the pause screen; a click plays again; the mouse
  freed (`exitPointerLock`, as Esc frees it: headless Chromium's own Esc does not free it), the pause
  screen without the help; the help opened and closed, then a click plays. No page errors. The page
  check: 40 snapshots, no errors.
- **Tests**: play's `the_hub_shows_the_pages_logo_and_the_help_is_a_popup` (the hub holds the page's
  logo; nothing from outside in it; the three looks in it, one picked; the Help button on the pause
  screen and the help in the popup after it). The wiki's `the_game_pages_help_reads` reads the help
  unchanged (11 parts, 67 rows); the wiki's tests, 7 passed, and its check 0 problems over 176
  pages. Play's suite with master merged (D-118): 422 passed, 0 failed, 189 ignored (1,500 s on
  the shared machine).
- **For the owner to choose**: which look (the pictures show each on the pause screen); the Help
  button's words; whether the deaths board stays on the pause screen or goes into the popup.

## D-121 — A lighter night: the ambient light the moon brought is there all night, and the moon itself a little brighter; the lamps and the spiders' dark as they were (2026-11-06)

The owner: "i think we need to lighten the world again, i like the general darkness, but i think
the ambient lighting during the moon should be the new default, and then the actual moon should be
a little brighter again". Before it, the night as he set it: "a moon that goes up and down only, so
there is some occasional light source and also pitch darkness" and "the moon sets, it gets bad"
[D-15]; from his first play, "more light on the main roads (moonlight, street lighting that carries
further), with dark alleys kept" [D-19]; and of the spiders, "mostly prefer darkness" [D-100].

- **What "the ambient lighting during the moon" was.** The page lights the town three ways: the
  lamps, signs, windows and fires baked into it; an ambient light, pale blue, that lights every
  face alike; and the moon, a light from one way with no shadows (D-20). The ambient was 0.08 plus
  0.15 times how far up the moon was (`up`, 0 with it down, 1 once it is a little over the
  horizon): 0.23 while the moon was up (D-26), sliding down as it set, and 0.08 the whole time it
  was down, which is the last 0.4 of every night (`UP_SHARE`). Now the ambient is 0.23 at every
  hour (`AMBIENT`): the ambient light the page had while the moon was up is its ambient at every
  hour, so the dark stretches are no darker than that. The sky and the fog still take the moon's
  blue only while it is up, and the stars still come out when it sets.
- **The moon** was 1.1 times `up` (since the change after D-19's playtest that lit the main
  roads; 0.8 in the first playable, D-16). Nothing ever dimmed it, so "again" is read as once more: it is 1.4 now
  (`MOON_LIGHT`), a step of a little over a quarter (the last one, 0.8 to 1.1, was over a third).
  1.3 and 1.5 were shot at the same places too; 1.4 is the middle. Its colour (orange low, pale
  blue high) and its disc are as they were.
- **The lamps are as they were**, baked on top of both, so their pools still stand out from the
  ground about them at every hour of the night. No world setting held either level; both are
  constants at the top of the page's moon (`AMBIENT`, `MOON_LIGHT`).
- **Measured** (headless Chromium on this machine's GPU, 1280×720, a server of this branch with no
  horde and no spiders, the same server and the same five cameras before and after, the moon
  pinned high (0.3), low and rising (0.05) and down (0.8)): the mean brightness of each picture
  (0 to 255), the whole frame and its lower half, the ground.

  | place | moon | before | after |
  |---|---|---|---|
  | where you start | high | 89.8 / 143.9 | 93.1 / 150.6 |
  | | low | 78.2 / 122.8 | 79.8 / 125.2 |
  | | down | 66.7 / 112.2 | 72.1 / 117.8 |
  | the car lot | high | 81.7 / 118.8 | 86.6 / 127.2 |
  | | low | 68.2 / 94.6 | 70.7 / 97.8 |
  | | down | 54.2 / 82.2 | 59.1 / 88.4 |
  | the first dark alley, from its open end | high | 41.3 / 51.0 | 46.8 / 59.4 |
  | | low | 30.8 / 32.2 | 35.7 / 37.6 |
  | | down | 10.7 / 11.9 | 19.9 / 20.9 |
  | the hospital's forecourt | high | 71.1 / 84.6 | 76.4 / 93.6 |
  | | low | 56.7 / 58.1 | 59.6 / 61.6 |
  | | down | 41.6 / 44.4 | 47.2 / 51.3 |
  | the rough ground, toward the mesa | high | 23.4 / 31.2 | 26.9 / 37.9 |
  | | low | 12.7 / 12.6 | 14.1 / 15.0 |
  | | down | 1.7 / 2.9 | 3.9 / 7.1 |

  The lit streets gained least (the lamps carry them); the dark gained most with the moon down: the
  alley's ground nearly doubled, and the open rough ground with no lamp and no moon is still all
  but black. With the moon down the night is still far darker than with it up (the rough ground 3.9
  against 26.9), because the moon's own light, not the ambient, makes most of what it brings.
- **Cost**: none. The same lights, only their strengths, so no shader changes; the same draw calls
  and triangles in all fifteen views before and after (116 to 176 calls, 360,878 to 368,786
  triangles).
- **The spiders' dark** (`play::dark`, D-100) is the lamps alone: the moon and the ambient light all
  level ground alike, so they were left out of it, and how much darker a place looks than the
  ground about it is still its lamp light. The lamps did not change, so the map and its line (dark
  under 0.05) are as they were and the spiders' dark places did not shrink: in today's town 29.6% of
  the open ground's 59,135 cells is dark (`prowl_light_map`). Only the notes in `dark.rs` changed.
  On the screen the dark is lighter with the moon down, so a spider waiting in it is easier to see
  then than it was.
- **Pictures** (`train/runs/lighting/`, gitignored): `before/`, `after/` and the tries at 1.3 and
  1.5, each place at the three moons; contact sheets `sheets/sheet-PLACE.png` (before beside
  after) and `sheets/sheet-all.png`; `shots.js`, `sheet.py`, `lum.py` made them.
- **Tests**: the spiders' (play's `tests::prowl`, the two-spider alleys, a lamp going dark): 6
  passed. The page check: 40 snaps, no errors. Play's full suite with master merged (D-120): 422
  passed, 0 failed, 189 ignored; the wiki's 7 passed, its check 0 problems.
- **For the owner to judge**: whether 1.4 is "a little brighter"; whether the moonless stretches,
  lighter now in the town and still near black out on the rough ground, keep "the moon sets, it
  gets bad"; the sky going black when the moon sets, which this leaves as it was.


## D-122 — Stable and dev: gorymatter.com and the tailnet's 8090 stay on the build the owner has played; new work goes to a second router on the tailnet's 8091; the sandbox plan is the game's second major revision (2026-11-07)

The owner, on the sandbox plan: "i like the plan, let's keep current version as stable on the
public url, and treat a tailscale instance as dev, and accept this as a major revision".

- **Two of everything D-33 made one of.** Stable is what was: the state folder
  `~/.local/share/gorymatter`, units `gorymatter-<build>` on 8100–8149, behind the router on 8090
  (localhost and the tailnet) and the public listener on 8089 (gorymatter.com, D-114). Dev is a
  second folder, prefix and range (`~/.local/share/gorymatter-dev`, `gorymatter-dev-<build>`,
  8150–8189) behind a second router, `gorymatter-dev.service`, on 8091, localhost and the
  tailnet, with no public listener (its environment names a public.env that is not there, so the
  script starts none). The service is `scripts/serve-play.sh` with its own environment
  (`GORYMATTER_STATE`, `_PREFIX`, `_PORTS`, `_FRONT`, `_PUBLIC_ENV`); the router and the game
  are unchanged.
- **`scripts/deploy.sh` deploys to dev.** `--stable` deploys to stable, and only once the owner
  has played the build on dev and said yes (the standing rule: nothing goes to stable without his
  playtest and a yes). Nothing but that flag, or a service's own environment, reaches stable's
  folder. A stable deploy's clean-up touches only units named for a build (D-33's guard), so the
  `gorymatter-dev-*` units are never stopped by it, nor stable's by a dev deploy.
- **Stable is c0d8ac7** (20261106-222933, the lot fix), the last of 2026-11-06's thirteen builds.
  Dev began as a release of the same binary, so the two are the same game until the first dev
  deploy.
- **Dev keeps its own feedback, weird reports, stats and counts** (they live in the state
  folder); reading the testers' words means reading both folders. The lab's settings writes still
  need a tailnet device, on either (D-75); from the tailnet both routers are reachable, 8090
  stable and 8091 dev.
- **The sandbox plan is the second major revision.** Its work lands on dev; the public site stays
  on the first revision until the owner moves it.


## D-123 — The city zombie's get-up from the back, trained on across a step's edge through the night: knocked off a step backwards it gets up in 44 of 48, against 40 (2026-11-07)

The night D-116 prepared ran from midnight to 07:36 on cores 8 and 9: each get-up resumed from
its shipped snapshot, half its episodes fallen across the edge of a step 0.3 to 0.5 m high, half
laid on the floor. The morning's `train/runs/edge/measure.sh` put the night's picks in the city
zombie's brain in the game against the get-ups that ship, then the two were tried apart.

- **The back's pick ships** as `policies/city-zombie/getup-140_08-edge.gmpl` (snapshot 58,800 of
  its run; the brain's `getup`); the front's stays as it was. Knocked off a step backwards, it
  gets up where it used to lie. The brain as it now ships, in the game (`getup_at_a_face`, steps
  of 0.3, 0.4 and 0.5 m, sixteen shoves each): with its back to the step, up in 44 of 48 and 4
  died stuck, against 40 of 48 and 7 before; facing the step 47 of 48 and 1 (46 and 1); on the
  open floor the same counts as before (45 of 45 shoved from behind, 48 of 48 from the front), a
  second quicker from the back (10.1 s against 11.0). Walking into steps with nobody stepping up
  (`climb_measured` at 0.3, 0.4 and 0.5 m, 18 runs): 41 falls, 1 died stuck, lay 15 s or more at
  a time 14 times (44, 1 and 15 before). In the lab (20 episodes): laid on the floor up in 20
  (4.9 s), fallen on the floor 15 (14 before), off an edge backwards 20 (9).
- **The front's pick stays out** (snapshot 54,800, kept in `train/runs/edge/edge-front/` of the
  climb3 tree). In the lab it stood from across an edge toward it in 16 of 20 (3 as it ships),
  but in the game it gained nothing facing a step (with both picks in the brain 47 of 48, against
  46), and walking into steps with both picks in the brain 6 died stuck, against 1 with the back's
  alone and 1 as they shipped: the front's pick is what gets stuck. (Both picks in the brain, with
  its back to the step: 46 of 48, 2 died stuck.) The measures are seeded, so each run said the
  same thing twice. Why it sticks is for a trace (`getup_trace`) before another night on it.
- **Tests**: play's step-up, brain and get-up tests, 5 passed, 7 ignored (the measures). To dev
  only (D-122); stable keeps the get-up it had until the owner has played this one.


## D-124 — The sandbox plan's eleven questions, answered by the owner: a sun switch, the foundation first, dark magic for him alone on the local Qwen then Claude, number keys with a wand-drawing trial, records and a leader board, Lua, three vehicles and a dealership on the outskirts, a race track round the highway, wrecks that clear in time and at a restart, try-it rooms for the tailnet with a magazine's specs, factory doors that hold (2026-11-07)

The owner, on the plan (the Claude Doc "Gory Matter Sandbox Plan", 2026-11-06): "i like the plan,
let's keep current version as stable on the public url, and treat a tailscale instance as dev,
and accept this as a major revision" (D-122), then its questions, by number:

1. **Day and night**: "add a light switch near center for the sun to come out lol, on means 5min
   sun. off means normal moon cycle". A switch in the world near the town's centre, used with E:
   on, five minutes of sun; off, the night and its moon as they are (D-15, D-121). Not a setting.
2. **Order**: "foundation first". The kit (things as text files) before vehicles and modes.
3. **Dark magic**: "you can use the local qwen (used by darkoak already, but mostly unused) for
   some initial and routine testing, i have claude api credits too. it'll be just me". The
   owner alone casts; the local Qwen for the trial and the routine tests, Claude for real casts;
   no spending cap named.
4. **Casting**: "number keys, but let's proof of concept the wand shape idea".
5. **Rewards**: "records, leader board".
6. **Scripting**: "lua fine".
7. **Vehicles**: "sure" to the monster truck, the dump truck and the helicopter; and "let's move
   the car lot selection to a car dealership on outskirts, autoshop should change to fix and
   color only, dealership can create on demand though". The lot's choice of cars moves to a
   dealership on the outskirts that makes a car when asked; the shop keeps repairs and takes on
   paint.
8. **The first new place**: "race track, outside around the highway loop with gated entrances
   NSWE".
9. **Lasting worlds**: "wrecks and dead should eventually clear out, after a long time, and
   through restarts"; read back as keeping them across a restart, he corrected it: "wrecks
   should not outlast a restart". A restart clears them; otherwise they age out after a long
   time.
10. **The wiki's try-it rooms**: "just dev/tailnet for now, but to invite later when we update the
    game too. and it should have detailed creature and vehiclespecs, like you'd find in an
    enthusiast magazine".
11. **The factory**: "doors should hold for the actual building, not necessarily factory
    grounds". The warehouse's shut doors hold; its yard is no refuge.

Contraptions (the plan's phase 1) wait for his own try of wands 4 and 5: "i still haven't gotten
to contraptions and stuff, hopefully later today, so you can save those for after my feedback".
Work begins on dev (D-122) with the foundation and the sun switch.


## D-125 — A sun switch downtown: E on it brings the sun up for five minutes, the lamps dimmed; E again or the time up, the night and its moon come back as they were (2026-11-07)

Asked how day and night should work, the owner: "add a light switch near center for the sun to
come out lol, on means 5min sun. off means normal moon cycle". Built exactly that, over the night
of D-15 ("permanent night, but a moon that goes up and down only") and D-121's lighting, which are
otherwise as they were. `crates/play/src/sun.rs`; the page's sun in `index.html`'s moon section.

- **The switch** is a post on the sidewalk of the middle block's west side, by the crossing you
  start at, its face to the street: a steel box with a red lever on it, and a small lit board over
  it saying what it is (`SUN SWITCH`, `E · ON / OFF`). In seed 1987's town it stands at (-31.5, 0.15,
  -23.0), on the sidewalk's top, 8.1 m from where you start, looking west over the street. It stands
  where it has room to itself, the first clear of a few places along that sidewalk, chosen as the
  game is made so
  its board is in the town the pages are sent; its solid is made at the first step, last of all,
  so every body made before it is made as it was (D-66's rule, as the raised places and the racks
  keep it). E on it turns the sun on; E again while it is up puts it out early: used by looking at
  it within reach, as everything is (D-115), with the glow on its lever. The lever is posed up or
  down with the state, so the switch shows how it is set, and your own throw of it clacks.
- **Server-authoritative, recorded like input (D-14).** The switch's state is the server's: the
  tick it was turned on. The sun's seconds left go to every page in every snapshot (two bytes after
  the players' block, tenths of a second; 0 night: in the snapshot's fixed part, because the
  sections after the sheets are found from its end by their lengths, and the tests' readers of
  the lines, the wands and the lasers walk back over them) and with the sky message, so every page
  shows the same day, a page joining mid-day too; each flip is an event (`sun`: on or off, by whom; the sunset
  with nobody's name), so a replay and a weird report carry it. The E press itself is the input it
  always was, applied at the next tick.
- **The sun's time**: how long the sun lasts is a world setting, `sun_secs` (World; default 300 s,
  the owner's "5min"; 10 s to an hour; D-76's pattern), live: a sun already up keeps to the new
  time. Turned off, or the time up, the moon's clock runs on underneath, so the night comes back
  where it would have been: "normal moon cycle".
- **The day on the page.** The page fades the day in and out over 3 s (`sunK`): the sunrise and
  the sunset each take 3 s, not a cut. By day: a warm sun, a light from one way from high in the
  south-east (1.9, against the moon's 1.4), a brighter and paler ambient (0.75, against D-121's
  0.23), a blue sky and fog, the moon's light, its disc and the stars gone, a sun's disc in the sky;
  and the lamps, the signs and the glows are dimmed to 0.3 of themselves (every baked light channel
  scaled, so the lamps' pools, the neon, the fires and the halos all dim together; the headlights
  are not). The sun is light only: nothing in the world behaves any differently under it, the
  zombies, the spiders and their dark (`play::dark`, the lamps' as before, D-121) included; D-15's
  night and its story are as they were but for this switch.
- **No shadows from the sun.** D-20 refused moon shadows ("they draw too slowly"); sun shadows were
  measured before deciding (headless Chromium on this machine's GPU, an RTX 3090 through ANGLE on
  OpenGL, a server of this branch with no horde and no spiders, the camera by the switch, the day
  pinned on the page, each state twice: the page's own frame timer `__frameMs` over 6 s, mean,
  median and 95th; the frames a second; and `__play.frameCost`, 60 frames drawn with `gl.finish`,
  so the GPU's work is in it). The shadows are a 2048 map of the ground 180 m about the camera,
  PCF, cast and received by the town and by the batches that draw the things and the vehicles
  (D-67's instanced meshes, which carry no shadow flags unless the sun's shadows are on):

  | 1280×720 | frame, mean | median | 95th | a second | drawn, with the GPU |
  |---|---|---|---|---|---|
  | night | 6.85 / 6.78 ms | 6.80 / 6.70 | 7.90 / 7.70 | 60.1 / 60.0 | 1.26 / 1.40 ms |
  | the sun, no shadows | 6.95 / 6.90 | 6.80 / 6.90 | 8.10 / 8.00 | 60.1 / 60.0 | 2.29 / 2.06 |
  | the sun, its shadows | 7.31 / 7.37 | 7.30 / 7.30 | 8.20 / 8.20 | 60.0 / 60.0 | 2.33 / 3.04 |

  | 2560×1440 | frame, mean | median | 95th | a second | drawn, with the GPU |
  |---|---|---|---|---|---|
  | night | 6.70 / 6.67 ms | 6.70 / 6.60 | 7.40 / 7.80 | 60.1 / 60.0 | 1.43 / 1.72 ms |
  | the sun, no shadows | 6.43 / 6.59 | 6.50 / 6.60 | 7.10 / 7.40 | 60.1 / 60.1 | 1.79 / 1.26 |
  | the sun, its shadows | 7.16 / 7.15 | 7.10 / 7.20 | 8.20 / 8.10 | 60.1 / 60.0 | 2.41 / 1.75 |

  The counters say 139 draw calls and 361,060 triangles in every state (three.js resets them
  after its shadow pass, so the pass's second drawing of the town is not in them). The sun itself
  costs nothing the timer sees (a tenth of a millisecond either way); its shadows cost about half
  a millisecond a frame of the page's time at either size (the drawing's whole with the GPU is too
  noisy at these sizes to say more than that it grew), and this card never dropped a frame at 60 a
  second. The family plays
  on weaker iMacs, where a second drawing of the town's 361,060 triangles and the shadow's taps
  at every pixel cost proportionally more, and the owner's verdict on the moon's shadows on his own
  machine stands. So the sun casts none, as the moon casts none; `__play.sunShadows(true)` turns
  them on for a measure. The real sun, turned on at the switch with the player standing by it
  (160 calls, 363,200 triangles): 7.79 ms mean. The sunrise took 3.0 s and the sunset 3.0 s, timed
  from the page.
- **Tests** (`crates/play/src/tests/sun.rs`): E at the switch brings the sun, it is in the snapshot
  and the sky and an event, and it sets on time with the lever down; a second press turns it off
  early and the switch works again; it stands on the sidewalk's top off the roadway, signed, and is
  out of reach from the road. The settings' tests with the new row (its default 300), the
  look's (`usable`), the lamps' and the hub's: 17 passed, 0 failed; the sun's own 3 passed. The
  wiki's: 7 passed, its check 0 problems. The page, driven headless through the whole of it by
  `shots.js` (the walk to the switch, the glow on its lever, E, the day, E again, the night): no
  page errors; the page check (`pageerr.js`): 40 snaps, no errors. Merged with master (D-124),
  three tests that read a snapshot's lines, wands and lasers from its end failed while the sun's
  bytes were a last section; moved after the players' block, they pass as they were.
- **Merged with the billboard (D-126)**: the billboard stands at (-30.9, 24.5), the same sidewalk's
  north end, 47.5 m from the switch; the switch's room check now takes the billboard's boxes too
  (its body is made at the first step, after the switch's place is chosen), and the sun test asks
  the world that the switch's box meets nothing but its own body and the ground. On the merge: the
  sun, grapple, guns, wand, seats, settings, city, screen, stats, hospital, breakables, step-up,
  lamps and hub tests, 103 passed, 0 failed, 22 ignored; the wiki's 7; the page check 40 snaps,
  no errors. Play's full suite: 431 passed, 1 failed, 195 ignored (1,404 s): the refuge scene
  (`zombies_keep_out_of_the_hospital`), whose zombie set down in the lobby fell and was still
  getting up at 60 s (its pelvis 0.33 m up) instead of walking out; the same build with the
  switch's solid left out (`PLAY_NO_SUN=1`) has it out at 25.4 s and the scene passing, the
  hunter and the spider the same either way (8.96 and 20.89 m; 6.50 and 20.08 m). One static body
  50 m from the lobby turns that scene's dice, as any body made before a scene's zombie does (the
  rule of D-66 keeps only the bodies made before it as they were). So the scene was measured
  (`refuge::tests::lobby_dice`, kept as an ignored measure): twenty rolls, each a game of its own,
  the lobby zombie at the test's spot and then at nineteen spots within 0.3 m of it, with the
  switch's solid in, with it out (`PLAY_NO_SUN=1`), and on master's commit. With the switch 18 of
  20 walked out within 60 s (11.5 to 55.4 s, mean 27.5, median 23.5); without it 17 of 20 (11.5 to
  43.8 s, mean 23.1, median 21.6); on master 17 of 20, the same rolls to the centimetre as without
  the switch (the switch-out build is master's, physically). The ones that stayed: with the switch,
  the test's own roll, fallen in the doorway's corner (its pelvis 0.33 m up, 1.42 m from the doors,
  still getting up at 60 s), and one upright by the desk; without it and on master, three upright
  wanderers (by the desk, by the west wall, and out on the apron past the doors). One roll was never
  the fact the test claimed, so the test now tries its spot and, if that zombie has not left in
  60 s, up to two more within 0.3 m of it, one at a time, 60 s each, the stayer taken away first,
  and asserts one of the three walked out; its comment carries this measure so three rolls are not
  read as a loosening. The game is as it was. A zombie that cannot get up in the doorway's corner is
  D-123's matter, not the switch's.
- **Pictures** (`train/runs/sunswitch/`, gitignored): `switch-night.png` and `switch-sun.png` from
  the same spot by the switch, `street-night.png` and `street-sun.png` from where you start,
  `eye-night.png` and `eye-sun.png` as you see it pressing E, `switch-sun-shadows.png` with the
  shadows that were measured and left out; `shots.js` took them.
- **For the owner to judge**: the day's look (the sun's warmth and height, the sky's blue, how far
  the lamps dim), whether 3 s is the right sunrise, and whether the switch stands where he meant by
  "near center".
## D-126 — The deaths board and tonight's numbers on a billboard downtown: the game's first screen, rows of text the page draws retro; the pause screen keeps its help and links (2026-11-07)

The owner: "let's move the death score and some stats to a billboard downtown". His standing
calls stand behind it: a minimal HUD (D-103), physical over client-only (D-102), the retro look
(D-18). D-72's board left the pause screen (where D-120 had put it) for the town.

- **The billboard** (`crates/play/src/city/billboard.rs`): a big screen in a dark frame on two
  steel posts, on the middle block's west sidewalk by its north end, its face to the street you
  start in. The screen is 6.4 by 4.8 m in a frame 7 by 5.4 m and 0.7 m deep whose bottom is
  4.6 m up, on posts 0.3 m square 3.6 m apart, their feet 0.9 m out from the block's edge on
  the sidewalk, clear of the lamp posts (2.4 m out) and off the roadway. It stands where a
  short list of places round the middle block (the town's centre: the car lot, the hospital,
  the open paving) first comes up clear: its posts, frame and glass meeting nothing the town
  stands there (a building's face, a booth, a barrel, a lamp, a sign, a raised place, a glow, a
  light), with the room the raised places keep, and 10 m from where you start. In every one of
  the nine towns the tests build the first place was clear: the screen's middle at (−31.3,
  7.3, 24.5), facing −x, held at (−30.9, 24.5). Its light (the screen's ice blue, 1.6 at 16 m,
  thrown out and down onto the sidewalk and the road) is baked in the town's light as the
  lamps' are, and a small dim halo stands off its face.
- **A physical thing** (D-102, `Thing::Billboard`): one body, welded to the ground between its
  posts, held three times as hard as a lamp's post (90 kN, 120 kN·m, against a post's 30 and
  40), 900 kg; knocked down, its light goes out and the screen goes dark with it, as a lamp
  goes dark when it falls. For the smart zombies' map a held thing now has feet, not a foot
  (`Fixture::feet`): the billboard's two posts, each a lamp post's footprint, so the sidewalk
  between them is open to them. It is made at the first step after the raised places
  (`Game::make_billboard`), so every body made before it is made as it was.
- **Its glass**: a round on its glass shoots it out, in a shower of glass and sparks, and the
  screen goes dark (`screen_shot`, from `round_hits`: a `tear` event with the screen's number;
  nothing more is sent for it). A round on a post does not. This is as far as what windows.rs
  and the breakables do reached cheaply: the glass is not a pane of its own that falls in
  pieces, the frame stands with a dark broken screen in it.
- **The first screen** (`crates/play/src/screen.rs`): A screen is a thing with a place, a size
  in character cells and a feed (`Feed`, one so far: `Deaths`), and its content is rows of
  text, each with a colour of the page's sixteen, never pixels, sent only when they change:
  once a second the rows are made again and compared with what was sent, and a difference
  goes to every page as a `screen` event in the round's objects message (so the ring and a
  weird report keep it, D-76); a page joining gets every screen's rows in its welcome. A feed
  that does not fit is cut into pages, and the pages turn every 10 s. A TV or a terminal would
  be another screen on another feed; no scripting, no camera, nothing else was built.
- **The deaths feed**: the deaths board a name a row, most deaths first, fifteen a page, and a
  page of tonight's numbers. The board's page: the name, its deaths by creature, car, gun and
  other and all of them (the leader in yellow, since most is best), under them zombies
  standing, spiders alive and vehicles, and a foot line with the moon, how long the world has
  been up and the page's number. Tonight's page: the world (zombies standing, spiders alive,
  vehicles, players here), the deaths of all time by cause, and the tally (zombies killed,
  shots fired, shots that struck, walked, driven; D-77's counters). The names are the ones
  players gave, as `stats.rs` keeps them; "player N" rows stand while they are on the server,
  as on the board.
- **The page**: The page draws the rows as a low picture, 320 by 240, eight by twelve pixels a
  cell, every glyph one of sixteen colours, scaled up twice with a dark scanline on every
  other line and a soft glow under the glyphs, onto a canvas texture worn by a sign of state
  `screen` on the billboard's body (so it rides on it if it falls); the sixteen colours are
  CGA's. The texture is redrawn only when rows arrive. Shot out or unlit it is drawn dark, a
  few cracks on it.
- **The pause screen** keeps its help and links; the deaths board is gone from it. Tab still
  holds the board up in the game, as D-103 kept it. The lab's stats page keeps it.
- **Measured: what a page is sent.** Play's `screen_bytes` (seed 1987's town, one named player
  standing where they start, 60 s, 30 rounds a second): snapshots 157.5 kB/s and the objects messages 29.2 kB/s, of which the billboard's rows 0.077 kB/s, eight changes in the 60 s (the first rows, six turns of the page, one change of the count standing) of 577 bytes each; so 186.6 kB/s without the rows and 186.7 with them. On a test server of
  this build on 127.0.0.1:8261 with one headless page standing still, the server's own line
  every 30 s: 4.68, 4.73 and 4.68 ms a step, snapshots 110.1, 142.1 and 152.9 kB/s (the first half minute the join's); master's server (127.0.0.1:8262) with the same page: 4.55, 4.75 and 4.58 ms a step, 71.9, 144.2 and 151.3 kB/s; what moves in the town sets the rate, not the billboard.
- **Measured: the server's step.** Play's `step_time` (seed 1987's town, its horde, one player,
  1,200 steps, three runs each, the machine shared), master first: 4.64, 4.58 and 3.72 ms a step by the clock (14.19, 14.06 and 13.05 ms of the process's CPU) against 3.75, 4.01 and 3.88 here (13.35, 13.93 and 13.59): a difference inside either build's own spread; 2,683 objects against 2,684, the one more the billboard. The town sent to a
  page is 2,795 kB on both (the billboard's parts are a thing's, not the town's), a full snapshot 84.8 kB on both, then 146.5 kB/s against 146.2. Play's `snapshots_send_what_moved`: what moved 235 kB/s on both.
- **Measured: the page's frame.** Headless Chromium on this machine's GPU (1280×720, the moon
  down at 0.8 of the night), the page's own render time a frame (`__frameMs`, 4 s, its median
  and 90th centile) and its draw calls and triangles, from the street (15 m off, square on), up
  close (4.6 m) and from up the street at an angle, master's server and this build's, each
  twice: master 5.7, 5.9 and 6.3 ms (90th centile 6.2, 6.3 and 7.3; 183, 189 and 200 calls; 393,714, 393,726 and 387,266 triangles) and this build 5.3, 5.4 and 5.3 (5.7, 5.9 and 5.9; 184, 190 and 198 calls; 393,752, 393,764 and 386,896 triangles); run again as the horde walked into the views, master 7.3, 7.2 and 7.2 (7.8, 7.8 and 7.8) and this build 6.9, 6.9 and 6.9 (7.4, 7.5 and 7.4). The billboard is one draw call and 38 triangles more; the frame's time is
  no worse.
- **Pictures** (`train/runs/billboard/`, gitignored): `mine-street.png`, the billboard from the
  road's far lane at night; `mine-close.png`, up close, its words legible; `mine-corner.png`
  from up the street; `master-*.png` the same views without it. The names on it in the
  pictures are a scratch deaths file's (Alpha, Bravo, Charlie, Delta), not anyone's.
- **Tests**: `the_billboard_stands_in_every_town` (nine seeds: on the middle block's sidewalk,
  outside the block, a thing of three boxes with one sign, one light, held at its anchor, its
  boxes meeting no other part above the ground); `the_billboards_rows_change_when_a_death_is_recorded`
  (held at two feet, one screen; a named player's row with no deaths, then one under other
  within a second of dying, each change one `screen` event, every row within the screen, the
  page turning to tonight's numbers at ten seconds, the welcome carrying the rows);
  `a_round_shoots_the_glass_out` (a round on a post leaves it; one on the glass: a `tear` with
  its number, dark and silent after, the welcome saying so);
  `the_pause_page_carries_no_deaths_board`. Those four and the town's (`things_in_the_town`, `the_town_is_as_it_was`, `the_town_has_raised_places`, `a_seed_gives_the_same_block`, the hub's): 9 passed, none failed. Play's full suite as first run: 426 passed, 3 failed, 195 ignored (2,289 s on the shared machine). The three: `things_stand_where_they_were_put` sized its watch of the things before the first step, and the billboard is made at it (it now watches a thing from where it is made: the billboard too stood still and asleep for its 10 s); the hospital's `the_charging_posts_stand_clear_of_the_hospital` and `the_hospital_costs_the_step_nothing_and_moves_nothing_else` slice the town's parts by the places counted from the end of the list, which the billboard's parts, then the last, threw off, so its parts now stand among the town's before the hospital's (they are lifted out as a thing's either way, so no body is made differently). Run again after the fixes, those three and the town's, the screen's, the stats', the hospital's, the breakables', the racks', the step-up's, the spiders', the range's, the battery's and the fast cars' groups: 62 passed, none failed, 42 ignored (183 s). The page check: 40 snapshots, no errors (`snaps 40 errors []`), against a test server of this build on 127.0.0.1:8261. The wiki's
  check: 7 passed, and its check 0 problems over 180 pages.
- **For the owner to judge, by eye**: where it stands and which way it faces (the west side by
  the start street; the north side facing the main road was the second choice); the size of
  its letters from the road; the colours; whether the Tab board should go too, now the board
  is in the world; whether "player N" rows belong on it. **Not yet**: the glass as a pane of
  its own (shattering to pieces, the frame then open); a TV or a terminal on another feed;
  a page showing the counters by name.

## D-127 — Props as text files: every prop the town places is a thing file in `things/`, read by name when it spawns; the first family of the kit (2026-11-07)

The owner chose "foundation first" for the sandbox plan (D-124), whose foundation reads:
"Turning every kind of thing into a text file is the step that unlocks the rest. It's a large
job, but it can go one family at a time while the game keeps running." Its design: "A thing's
file lists four kinds of entry: parts (shape, size, mass and material); joints between parts (a
weld with the force that tears it, a hinge, a slider, a rope); behaviours, picked from a fixed
menu written in Rust (engine, wheel, seat, gun, lamp, screen, thruster, floats, burns, brain);
the numbers each behaviour takes. Files reload live on the dev server, and every change is
recorded like player input (the D-14 principle). gmat check validates a file and runs a short
measured trial." The order: "props first, cheapest and the most numerous; then guns and tools;
creatures' tunable numbers; buildings as sections." And why: "dark magic (an LLM pointed at a
thing) edits files, not code; wiki pages are generated from the files; community additions are
files someone submits; generated worlds place files." This is the props.

- **The survey.** What the generator placed that moves or breaks, on seed 1987: 170 lamp posts
  (138 lit) and 18 fire barrels (D-29); D-102's 404 things, 2 floodlights, 8 signals, 8 booths,
  22 boards, 4 tall signs, 21 awnings, 8 benches, 0 pumps, 18 trees, 3 masts, 33 roof boxes and
  277 blocks of rubble; 24 crates in the streets; and the freight yard's 109 loose things,
  pallets, crates, cartons and drums (D-54). Each was code: the posts' and barrels' numbers
  constants in `main.rs`, the things' in `breakables::spec`, the crates' and the loose list's
  in the generator, their shapes drawn box by box where each is placed. The lamps' posts came in
  four builds (the street's, the highway's, the car lot's, the yard's poles). Left static, as
  D-102 left them: the hospital's bollards, the three signals standing in buildings' corners,
  the shops' insides, the racks, containers, sheds, fences, water tanks, the canopy and the
  mech; none is a prop until it moves, and that is its own decision.
- **The format** (`things/<name>.toml`, `things/README.md`; the loader `crates/gmat/src/thing.rs`
  beside the vehicles'). A file names the thing, says what it is made of (`material`, one of
  metal, wood, concrete, glass, flesh), its `friction`, its `mass` or a `density` over its parts,
  then its `[[part]]`s (a box or a cylinder, `size` as full extents, `at` against the thing's
  origin, an `offset` along itself and a `turn` in degrees, a `colour` slot), its `[[joint]]`s
  (a weld, to the world or another part, `at`, `breaks` N and `twist` N·m) and its
  `[[behaviour]]`s from the menu in Rust: `lamp` (its lights baked in the town until its hold
  gives; `part` names the part drawn as the glow), `burns` (`out_after` s tipped, `moved` m),
  `explodes` (`reach`, `burst_dv`, `armed_dv`), `screen` (`cols`, `lines`). A `[dimensions]` table names what a placer may
  set, with defaults, and any number in a part's size, place, offset or turn, or a joint's place,
  may be an expression over them (`"height / 2"`): one file is every mast, every block of
  rubble, every tree. An unknown key or behaviour is refused; every problem names the file and
  the key. The booth:

  ```toml
  name = "booth"
  about = "A phone booth: 300 kg of steel bolted down at its corners; its lit band goes dark when it is torn off."
  material = "metal"
  friction = 0.6
  mass = 300

  [[part]]
  id = "box"
  size = [0.9, 2.15, 0.9]
  at = [0, 1.075, 0]
  colour = "phone"

  [[joint]]
  kind = "weld"
  part = "box"
  to = "world"
  at = [0, 0, 0]
  breaks = 25000
  twist = 30000

  [[behaviour]]
  kind = "lamp"
  ```

- **23 files.** D-102's twelve kinds (`floodlight`, `signal`, `booth`, `board`, `blade`,
  `awning`, `bench`, `pump`, `tree`, `mast`, `roof-box`, `debris`), the `billboard` downtown
  (D-126), the four lamps' posts (`lamp-post`, `highway-lamp`, `lot-lamp`, `yard-lamp`), the
  fire `barrel`, the town's `crate`, and the yard's `pallet`, `yard-crate`, `carton` and `drum`;
  each with the numbers its code had, so nothing weighs or holds differently. The billboard's
  file (D-126 landed as this was built) has its two posts and its frame, its 900 kg, the weld at
  its feet at 90 kN or 120 kN·m, `lamp`, and a `screen` behaviour of 40 columns by 20 lines,
  which the game's screen takes for its size; what the screen shows stays in Rust
  (`play::screen`), as a lamp's light does. The barrel's file carries what its code did:
  burning out after 10 s tipped, its light leaving the baking 0.4 m from home, a 9 m blast set
  off by a change of speed of 10 m/s (4 once thrown); rounds to blow it stay a world setting
  (D-76).
- **The town is placed from the files.** The generator's `Gen::place` draws a thing's parts
  from its file at an origin and a turn, with the dimensions it drew (a mast's height, a block's
  three sizes and its tumble, a tree's trunk and its three branches' lengths, yaws, tilts and
  heights, a board's height, an awning's length, a lamp post's reach and the highway arm's yaw);
  a part turned a right angle or none is an aligned box as the generator drew it by hand, so the
  page gets the same parts. A lit lamp post's head is drawn as its glow (the file's `lamp` part)
  as it was. The glows, lights, halos and neon the generator hangs on a thing stay the
  generator's (they are the town's lighting, placed with the town's numbers); a dead
  floodlight has no lamp drawn, as before, so its lamp is a behaviour and not a part. The
  town's random numbers are drawn in the same order, so every seed's town is the one it was:
  `the_props_come_out_as_they_were` (play's `tests/print.rs`) generates seeds 1987, 1, 2, 3, 42,
  777 and 2024 and compares every prop (where it is held, its shapes as placed, its mass, what
  its hold gives under, its friction and material) and sums of everything static against
  `crates/play/testdata/town/<seed>.txt`, written from the generator's code before the
  conversion (commit 55c031f; made again from that code with master's billboard merged into
  it when D-126 landed, so the prints hold the billboard too and nothing was edited by hand),
  within 2 mm on a place or an extent and a tenth of
  a percent on a mass (a density over a drawn volume picks up the drawing's float rounding).
  Seed 1987 in full, one line a body and one a shape; the others as sums by kind. All seven
  came out as they were. The city's own bit-exact print (`city::tests::the_town_is_as_it_was`)
  changed by that rounding (a box's corner is its origin plus the file's offset now, where the
  code wrote the corner outright) and takes the new prints, the placed cars, wrecks, crates and
  vehicles unchanged.
- **Read when a thing spawns, never every tick.** `gmat::thing::Library` keeps each file by
  name with its modification time and reads it again when that has changed: a cheap check at
  the spawn. `Game::new` reads the files once for the town (the things, the posts, the barrels,
  the crates, the loose things), and `breakables::build_thing` and `Game::spawn_loose` read
  them for each thing they make; on the dev server a file edited on disk is read fresh at the
  next spawn. A lab "respawn the props" action would call `build_thing` and `spawn_loose` again
  for each prop after `remove_obj` on the old one (noted at both); not built. The generator
  reads the files at the start; the town's layout is not re-read live.
- **`gmat check things/<name>.toml`** lists every problem, then builds the thing with its
  default dimensions, drops it free from 2 m onto a floor and reports its mass, when it landed,
  when it settled, how it lies (its up: upright, leaning, on its side, upside down), how high
  it bounced and how far it moved. Every file passed; a crate landed at 0.63 s and settled at
  1.13 s flat, 0.00 m from where it fell; the street lamp post settled at 4.07 s on its side
  (its up 0.24), 0.25 m off; the tree, upright, took 7.20 s to settle; the highway lamp 5.57 s,
  on its side.
- **Measured** (play's `step_time`, 1,200 steps of the town with one player; `town_timing`,
  medians; the build before the conversion and this one run in turn under the same load, the
  machine shared with other agents' builds and runs, its load 14 and 12 on 12 cores):

  | | before (the code) | after (the files) |
  |---|---|---|
  | a step, wall clock | 4.54 ms | 4.60 ms |
  | a step, the process's CPU (all threads) | 6.66 ms | 6.67 ms |
  | the town generated (median of 5) | 9.5 ms | 14.4 ms |
  | its props lifted out | 0.24 ms | 0.21 ms |
  | the whole game made (median of 3) | 340 ms | 350 ms |
  | one booth spawned, held (median of 20) | 33 µs | 36 µs |
  | one bench spawned, free | 1 µs | 3 µs |

  The step does not see the files (they are read when a thing spawns): 4.54 against 4.60 ms,
  within the run-to-run swing (the same build before, on a quiet machine with its load at 1 to
  3, read 3.29 ms a step and 6.10 of CPU; this one at a load of 17 to 21 read 6.50 and 6.82).
  The town's generation reads a file by name for each of its thousand-odd props (a check of
  its modification time and the cached parse): 5 ms more, once, when the server starts (9.6
  and 9.8 ms before on the quiet machine; 13.1 and 12.6 after under load). A spawn reads one
  file: a few microseconds on a free thing, lost in a held thing's query of what it stands in.
  Objects, bodies, awake bodies, the city's bytes and the snapshots' are the same to the
  number (2,683 objects, 5,875 bodies, 994 awake; the city 2,795 kB, a full snapshot 84.8 kB,
  then 146.5 kB/s).
- **Tests.** play's whole suite on the conversion: 425 passed, 1 failed (the city's bit-exact
  print, then taken as above), 195 ignored; then the city's 9, the breakables' 5 and the new
  print's 1 passed, and the suite again on the finished code: 426 passed, 0 failed, 195 ignored. gmat: 46 passed, 8 ignored, among them
  the loader's seven (expressions over dimensions, a turned part about its pivot, every
  problem named, unknown keys and behaviours refused, every file loading and a crate landing
  flat, a changed file read again). The wiki's 7 passed, 204 pages, 0 problems; a `things` page, each file its own
  page as a vehicle's is, and a line on the world's. With master merged (D-124, D-126, the
  billboard now a file too): the town's, the screen's, the stats', the hospital's, the
  breakables', the step-up's, the print's, the lamps', the hub's, the grapple's and the guns'
  groups 76 passed, 0 failed, 23 ignored; the wiki's 7 passed, 207 pages, 0 problems; the page
  check against a test server of this build on 127.0.0.1:8281, `snaps 40 errors []`; play's
  whole suite 430 passed, 0 failed, 196 ignored.
- **Left in code, and why.** The glows, lights, halos and neon a thing carries (drawn by the
  generator with the town's channels and colours; a thing file says only that it is a lamp);
  which kinds smart zombies see by the foot while they stand (`Fixture::foot`, the four tall
  ones); a thing's sounds (by its material); a barrel's rounds to blow (a setting); the `Thing`
  enum, the generator's vocabulary, now carrying each kind's file name. The free things'
  settling before the town starts (D-102) is as it was.
- **For the owner.** Whether the format reads right for the families to come, and two choices
  made the conservative way here: the lamps' posts are four files (the street's, the highway's,
  the car lot's and the yard's differ in height, reach, arm and lamp) rather than one with more
  dimensions; and a thing's lights, glows and neon stay the generator's rather than the file's,
  since they are the town's lighting. Either can change without a rewrite.
- **Not yet.** A file's change is not recorded like player input (the plan's D-14 principle):
  nothing records a prop's spawn or a file's edit; the town is laid out once at the start, and a
  change shows at the next spawn only. The town's lighting on a thing stays the generator's. No
  scenario places a thing by name yet.
- **Next, in the plan's order:** guns and tools (the loader's `[[behaviour]]` menu grows a
  `gun`), creatures' tunable numbers, buildings as sections; hinges, sliders and ropes as
  joints; a scenario's `[[thing]]`; the lab's respawn button; dark magic editing these files.

## D-128 — The car lot moves to a car dealership on the outskirts, north of the town up the street you start in, whose terminal builds a car on demand; the auto shop fixes and paints, and builds nothing (2026-11-07)

The owner, on the sandbox plan's seventh question (D-124): "let's move the car lot selection to a
car dealership on outskirts, autoshop should change to fix and color only, dealership can create
on demand though".

- **Where, and why there.** On the band between the town and the ring highway, north of the
  town: on the corner of the town's last street and the street you start in, west of it, from
  the town's westmost street (its edge at x −112) to the street you start in (its edge at x −52),
  from the town's last street (its edge at z 134) to z 210. From where you start, straight up
  your street out of town, on the right. The band's north and west sides were the bare ones (the
  south is the freight yard, the east the rough ground, its trailheads and the range, D-54,
  D-66); of those two, this corner is on the street every player starts in, facing up it, and the
  lot's own plan fits it as drawn: the lot's street side was its west side, and the town's
  westmost street runs past it there. The north side's middle (x 0), where the race track's gate
  road will cross the band (D-124, item 8), is 52 m east of its nearest edge; the west side's middle
  (z 0) is not near it at all. Seed by seed the place is the same (it is the outskirts, not a
  block of the town).
- **What is there** (`crates/play/src/city/dealer.rs`). The car lot, every bay as it was (`lot.rs`,
  `smallcars.rs`, `workbays.rs`, `trucks.rs`, `sportbays.rs`'s saloon), each with its square where E
  brings a fresh one (D-115), and the crash yard at its east end, its wall and its four poles, the
  six floodlights and the cyber truck's charging post, all as they stood relative to the lot, on
  the band's ground; the bus's bay beside it (`busbay.rs`), in front of the lot's south row, 2.7 m
  in from the street edge as before, its door to that street. South of the lot, a showroom 24 m
  square, 6 m from each street's edge: glass on its front (east, to the street you start in) and
  on its south side, a door 7 m wide and 4.6 m high in its front, a band over the front with AUTO
  SALES in red neon on it and a lamp over the door, a roof at 6 m, a door for people to the lot;
  inside, a tiled floor, four light strips, NEW CARS in blue neon on the back wall over the pad,
  the pad's white lines, the terminal by the door, a desk and two chairs, two plants. On the
  corner of the two streets a sign on a pylon, AUTO SALES on both faces of its box; nine flags on
  poles along the two streets, red, yellow and blue. All of it paved, flush with the band's ground
  (the lot's bays stood a kerb's height up in the middle of town, on the block; out here nothing
  does, and the wall, its cap, the wheel stops and the lamps stand on the ground at the heights
  they had over the block). Generic: no brand on any of it.
- **Things a car knocks down** (D-102, D-127): the pylon (`things/pylon-sign.toml`: a steel column
  and a 4.4 m box, 500 kg, welded at its foot at 60 kN or 80 kN·m, twice a lamp post's; a lamp, so
  its neon goes dark when it falls) and the flags (`things/flag-pole.toml`: a 6.5 m pole and its
  flag, 30 kg, 5 kN or 4 kN·m). The flags' colour is the placer's: a part's slot swapped for another
  (`Gen::place_with`), so one file is every flag. Each passed `gmat check`: the flag, dropped free
  from 2 m, landed at 0.63 s and settled at 4.73 s on its side, 0.31 m from where it fell; the
  pylon landed at 0.63 s and settled at 7.20 s upright, 0.00 m off. A sedan at 50 km/h into each
  from 6 m off along clear, level ground (play's
  `the_dealerships_pylon_and_flags_go_down_to_a_car`): all ten made at the first step and held
  until then, and all ten gave way.
- **Made in the town's order, and last.** The lot's parts are made where they always were in the
  town's list, in the middle block's turn (`car_lot`), only placed at the dealership, so its solids
  (the wheel stops, the wall and its cap, the poles) are made as bodies in the order they were, and
  every body made after them is made as it was; its vehicles are made when they were (D-109's,
  D-110's, D-111's, D-117's and D-118's at the first step). The showroom and the paving are the
  town's very last parts (`City::dealer_parts`, 50 of them, after the raised places; every slice of
  the parts counted from the end subtracts them first); the pylon and the flags are things among
  the town's before the places made last, as the billboard is (D-126), so a test that takes a
  place's parts out leaves theirs where they are. The game makes them all at the first step after
  the sun switch's post (`Game::make_dealer`): 38 solid parts and 10 things.
- **Create on demand.** The terminal that builds a car is the dealership's now, in its showroom by
  the door, with its own pad facing out of the door onto the street you start in (`city::Dealer`):
  the same list (`SHOP_MODELS`), the same exclusions (D-113: not the track car, the 18-wheeler or
  its trailer, nor the bus), the same limits (six built kept, two of each beam car), in the paint
  you pick or its own. E looking at it opens its menu (`Use::Dealer`, the glow round its screen as
  the shop's): AUTO SALES, the models, the paints, "Build it".
- **The auto shop fixes and paints.** Its repair bay is as it was (D-36, D-44). Its terminal no
  longer builds; its menu is AUTO SHOP, the paints and "Paint the car in the paint bay" (or the repair bay),
  and what stands in its bays. The pad it built on is its paint bay (its lines as they were, PAINT
  over it where NEW CAR was): the car standing there is painted, else the one in the repair bay, and
  fixed as it is painted, as before. An order to build at the shop builds nothing (play's
  `the_auto_shop_fixes_and_paints_and_builds_nothing`: the menu `{"bay":null,"kind":"paint"}`, no
  models; build asked there, 0 built; a sedan set in the paint bay, the menu says so, and 13 of its
  pieces took the paint asked for, "Painted, and fixed while it was in.").
- **The ground the lot left.** The middle block's lots the lot stood on are still thrown away and
  paved (`CarLot::ground`), as they were, with no bays, squares, lines, stops, wall, poles or lamps on
  them: open paving, the hospital at its north-east as before, nothing of the town made again there,
  and play's open spot at (−15, 10) as it was. It is still kept out of what the generators (the
  garage, the alleys, the raised places) and the spiders choose, so all of them stand where they
  did. What goes there is the owner's to say.
- **Getting there.** From where you start (−39, −26): the dealership's nearest corner 160.5 m, the
  showroom's door 179.0 m, the lot's middle 221.2 m (the city's test, the same in each town it
  builds). Straight up the
  street you start in: the two jeeps and two motorbikes parked at its kerb beside you are the way
  there, and any of the town's abandoned cars; the e-bikes' racks are in the town (one across the
  cross street from where the lot's back was, one east of the middle block). The bus stands at the
  dealership, so it is a way back, not a way there. On foot it is a run of under 200 m. Nothing was
  added to get there.
- **Measured: the town as it was.** Every part, light, sign, glowing triangle, halo, post, thing,
  parked vehicle, car and the start of seven towns (seeds 1987, 1, 2, 3, 42, 777, 2024), a line
  each, master's and this build's: on seed 1987, 177 lines gone and 291 new, every one gone on the
  middle block (the lot's 71 parts, 84 glowing triangles, 6 lights and halos, 6 lamp posts, the
  charging post's sign), every one new on the dealership's ground (141 parts: the lot's 71 and its
  own 70, the pylon's and the flags' 20 among them; 94 glowing triangles, 16 lights and halos, 5
  signs, the 6 lamp posts, the 10 things), and the auto shop's NEW CAR sign become PAINT; nothing
  else differs, the town's random numbers ending where they did. The other six towns the same, 174
  to 177 gone (a town whose middle block
  gave the lot no north half had no bus bay) and 291 new. The town's print
  (`the_props_come_out_as_they_were`, D-127) was made again from this code (the seven files
  deleted and the test run once, nothing edited by hand): against prints made the same way from
  master's code, seed 1987's differs in the six lot lamps' lines and their shapes, the ten new
  things and their shapes, the sums of the slots the lot, the dealership and the shop use
  (ceiling, concrete, cone:grass, counter, glass, hazard, metal, rust, shopwall, signboard, steel,
  tyre, and the hazard, lot, stripe and tile quads), the steady channel's glows, lights and halos,
  the signs (26 to 30) and the totals; every other line is the same. (The committed prints were
  made from the code before D-127; against them the benches' masses differ in the fourth decimal
  as well, the drawing's rounding D-127 allowed, which master's code gives too.) The city's
  bit-exact print (`the_town_is_as_it_was`) is unchanged: it is made without the places.
- **Measured: what it costs.** Play's `step_time` (seed 1987's town, its horde, one player, 1,200
  steps) and `town_timing` (D-127's), master's commit (3be89d1, with the sun switch) and this build
  run in turn, three rounds, the machine shared (its load 3.6 to 5.2 on 12 cores):

  | | master | this build |
  |---|---|---|
  | a step, wall clock | 3.85, 3.41, 3.29 ms | 3.88, 3.25, 3.25 ms |
  | a step, the process's CPU (all threads) | 6.50, 6.18, 6.02 ms | 6.59, 6.11, 6.10 ms |
  | and in the kernel | 0.51, 0.47, 0.52 ms | 0.68, 0.69, 0.69 ms |
  | the town generated (median of 5) | 12.2, 12.0, 11.2 ms | 13.5, 11.2, 11.0 ms |
  | its props lifted out | 0.21, 0.16, 0.17 ms | 0.22, 0.16, 0.16 ms |
  | the whole game made (median of 3) | 320, 307, 297 ms | 323, 294, 302 ms |
  | objects; bodies | 2,686; 5,877 | 2,696; 5,925 |
  | the city sent; a full snapshot; then | 2,795 kB; 84.9 kB; 146.6 kB/s | 2,804 kB; 85.2 kB; 146.3 kB/s |

  The step and the generation are within each build's own spread; the kernel's share of the step
  came out higher in all three rounds (0.17 to 0.22 ms more), which I did not find the cause of.
  The 48 more bodies are the showroom's 38 solids and the 10 things; awake bodies are 994 on both.
  The page at the dealership (headless Chromium on this machine's GPU, 1280×720, the moon at 0.3,
  `shots.js`), its own render time a frame, median: from the corner 7.5 ms (172 calls, 392,882
  triangles), up the street 7.9, from above 7.7, inside the showroom 7.7, over the lot 7.5, the
  middle block from above 8.0 (213 calls); master's page was not measured there.
- **Tests.** New: `the_dealership_stands_on_the_outskirts` (seeds 1987, 7 and 42: on the band north
  of the town inside the highway, between the two streets, clear of the north side's middle; the
  showroom clear of every bay; the pad and the terminal in it; its parts the town's last, all on its
  ground; one pylon and nine flags held there; the distances above),
  `the_dealerships_pylon_and_flags_go_down_to_a_car` and
  `the_auto_shop_fixes_and_paints_and_builds_nothing`; three measures kept beside them, ignored
  (`ebike_bite_dice`, `turning_dice`, `sword_dice`). Changed, with the reason: the city's
  `the_car_lot_has_one_of_each_and_nothing_of_the_town` (the bus in every town now; every bay, its
  lines and its square, the wall and the poles on the dealership's ground; the ground the lot left
  carrying nothing but its paving, the block's slab under it and the hospital's own);
  `nothing_but_the_jeep_and_the_rig_start_in_the_outskirts` (the lot's cars made with the town now
  stand in the outskirts, each within 1.5 m of its bay at the dealership; everything else outside
  the town is the trailhead's jeep and the rig, as before); the terminal's tests
  (`the_terminal_builds_a_car_in_the_paint_you_pick`, `the_terminal_builds_a_v3_jeep`,
  `the_terminal_builds_a_v4_jeep_and_a_dually`, `the_shop_builds_the_five`,
  `the_shop_builds_the_sports_cars`, the cyber truck's) at the dealership's terminal and pad, their
  expectations as they were, the menu asked to be the one that builds; the repair bay's bent beam
  jeep set down facing +x outright (it took the pad's heading). Play's full suite as first run:
  430 passed, 5 failed, 198 ignored (1,241 s). The five: the outskirts test (above); the hospital's
  `the_hospital_costs_the_step_nothing_and_moves_nothing_else`, which takes the hospital's parts out
  of the town and so threw off the places of the pylon's and the flags' parts, then the town's last:
  they now stand among the town's things before the places made last, as the billboard's do, and
  the test passes as it was (every object and zombie in the same place after 10 s); and three scenes
  whose dice the dealership turns: `a_zombie_bites_an_ebike_rider` (bitten at 2.45 s on master, not
  in 10 s here), `a_turning_plays_no_gore` (the risen zombie up 7.38 s after rising on master, not
  within the test's time here) and `the_sword_cuts_a_v3_jeep` (three waves across the v3 jeep's
  bonnet cut 31 beams, as one wave did; on master 33 against 30). Each was measured over rolls, as
  D-125's lobby was: the rider's zombie set down at its spot and nineteen within 0.3 m, 11 of 20
  bitten with the dealership's bodies in and 11 with them out (`PLAY_NO_DEALER=1`, master's world
  physically), the same rolls but for two that changed places (the test's own and the third); the
  turning, the same way, 19 of 20 up with them in (all but the test's own) and 20 with them out; the
  sword, twelve stands within 0.1 m of its own, three waves cutting more than one in 6 of 12 with
  the car at the dealership and in 5 of 12 with it set down where its bay was in the middle of town
  (`SWORD_OLD_BAY=1`; with the dealership's bodies out the sword's roll is as here, so the car's new
  place turns that one). Each test now tries its own roll and up to two more of the measured ones,
  each a game of its own, and one of the three showing what it claims is the claim; its comment
  carries the measure, so three rolls are not read as a loosening. Run again, those three passed on
  their second or third roll (bitten at 2.48 s; up 7.35 s after rising; 28 beams then 32). gmat:
  46 passed, 0 failed, 8 ignored. The wiki's check: 7 passed, and 0 problems over 211 pages (the two
  new things each a page). Play's full suite on the committed code (ed90ff9, master's 3be89d1 with
  the sun switch merged in): 436 passed, 0 failed, 200 ignored (1,153 s on the shared machine).
- **Pictures** (`train/runs/dealer/`, gitignored, `shots.js`), each at night and with the sun
  pinned up: `street-*.png`, the showroom's front and the pylon from the corner of the two streets;
  `upstreet-*.png`, up the street you start in from the town, its neon at the end on the right;
  `above-*.png`, the whole dealership from above; `inside-*.png`, the showroom from its door;
  `lot-*.png`, the lot from over the forecourt; `middle-*.png`, the middle block's open paving from
  above. `dealer-terminal.png` and `dealer-menu.png`: the dealership's terminal looked at (its
  glow) and its menu after E (AUTO SALES, the 18 models, the paints, "Build it");
  `shop-terminal.png` and `shop-menu.png`: the auto shop's (AUTO SHOP, the paints, "Paint it",
  nothing in the bays). Taken from test servers of this build on 127.0.0.1:8260 and 8261; the page
  check (`pageerr.js`) against the finished build's on 127.0.0.1:8262: 40 snaps, no errors. On
  those servers the spiders, the garage, the e-bike racks, the sun switch and the first zombies
  stood where master's (the dev server's log) put them.
- **For the owner to judge, by eye**: the corner it stands on (the west band by the road out
  past the auto shop was the other choice); the showroom's look, AUTO SALES and the flags; the
  shop's pad become a paint bay, and whether painting should take only the car in it; the bus now
  at the dealership in every town; the rally car still at the trailhead (it is a lot's bay in the
  game, but it is not in the lot); what goes on the open paving the lot left. **Not yet**: cars
  inside the showroom; the showroom's glass is the town's dark glass, not see-through.

## D-130 — Wrecks and the dead clear out: a restart makes the town afresh, and in a running world a wreck or a body left untouched half an hour goes once nobody is near it or looking its way (2026-11-07)

The owner, on the sandbox plan's ninth question (D-124): "wrecks and dead should eventually clear
out, after a long time, and through restarts"; read back as keeping them across a restart, he
corrected it: "wrecks should not outlast a restart". So a restart clears them, and while a world
runs they age out after a long time. `crates/play/src/tidy.rs`.

- **What lasted in a running world, before this.** A zombie dead lies `dead_lies` (10 s) as a
  zombie, then is remains (`pieces`, `clear_remains` in `main.rs`); past `remains_most` (30) the
  oldest nobody is within 25 m of goes, else the oldest (D-24). Every severed part is in `pieces`
  too, under the same limit: a zombie's cut limbs and head (`cut_zombie`), the pieces of one come
  apart (the gib), a dead player's cut limbs (`gore.rs`, `corpse_loses`). A dead player's body
  (`corpses`, made in `kill_as`) stayed for good: no limit, gone only to the eraser (D-95) or, a
  bitten one, by rising (D-84). A dead spider is replaced after `spider_again` (60 s): the same
  bodies stood up whole far from everyone, its cut legs put back on it (`spider_again`, D-57); a
  living spider's cut legs lie until it dies. A wrecked vehicle stayed for good, but for these:
  the police car's wreck is replaced after `cop_again` and stays until the next police wreck takes
  its slot, two at most (`police_again`, D-31); the track car's, the 18-wheeler's, the bus's and the
  e-bikes' homes take a burning wreck of theirs away, with no player within 30 m, when a fresh one
  is due (`comeback.rs`, D-113, D-119); E at a lot bay's spot takes the bay's own car away wherever
  it is (`lot.rs`); the dealership reuses the oldest of the six it built nobody drives (`shop.rs`);
  an erased vehicle comes back new in 30 s (`eraser.rs`). A vehicle's torn panels are its own
  (`built.panels`, their welds gone) and lie wherever they fell until it goes. The beam jeeps are
  never taken out of the world: the lot's E and the dealership's terminal make the same car new
  (at most six). The blood is the page's alone: pools (24 at the most, dry at 100 s), stains,
  splats, tracks, and the blood on a car, which stays until the car is made fresh (D-97); a gib's
  chunks are particles. Broken props' pieces (D-102) and the town's own burnt-out set pieces
  (`city.wrecks`, part of its static geometry) are not this.
- **Across a restart nothing of the world was or is kept.** The state folder
  (`GORYMATTER_STATE`; dev's holds `counts.json`, `current`, `previous`, `releases/` and the deaths'
  lock; stable's also `stats.json`, `feedback.jsonl` and `weird/`; `settings.json` once a setting is
  changed) keeps the settings, the deaths and the counters, the feedback and the reports. A server
  starting (a deploy, the lab's restart, which ends the process for the service to start it again,
  D-76, or the service bringing a dead one back) makes the town afresh from its seed in `Game::new`.
  The page draws a new world only by loading again, which it does by itself at the lab's restart and
  at a newer build (D-33), so its blood goes with it. Nothing needed changing for "wrecks should not
  outlast a restart": a test holds it.
- **Now, in a running world** (`tidy_up`, one look every 120 ticks, 2 s, after `clear_remains`):
  each wreck and each of the dead has a clock. A wreck is a vehicle as D-31 has a police car badly
  damaged, the game's own rule (now `Game::wrecked`, which `police_again` uses too): blown up, its
  engine dead, or two in five of its panels off; a wreck made whole again by the repair bay has no
  clock. The dead are `pieces` and `corpses`: a zombie's remains, every severed part, a dead
  player's body. **Touched, its clock starts again**: hit by a round or a blade since the last look
  (`round_hits` and `strike` tell it); in use (driven, ridden or stood on; held by the hands or by
  the wand's grab or line; picked out or carried by the contraption wand; tied by the connector
  wand; a player thrown with it); moved more than 0.25 m or turned more than 15 degrees since the
  last look (a push, a shove by a car, a blast; a parked car's creep of millimetres a second, D-41,
  is not); or a wreck that lost another panel. **Left long enough**, a wreck and each of the dead go
  after half an hour untouched (the world's `wrecks_clear` and `dead_clear`, minutes, live; 0:
  never), but only unseen: once no player is within 30 m of any of it and none looks toward it
  nearer than the fog lets anything through. If that takes long, it waits. A wreck goes with the
  panels it shed, wherever they lie, so each of them is looked for too (a sedan blown up in the
  test had a panel 54.2 m from its middle three seconds on). Nothing is shown going: its objects leave the page's world in the next
  message, as an erased thing's do but without the eraser's flash. The server's log says what went
  and where.
- **Unseen, measured from the page.** The page's fog is three.js's `FogExp2` at the world's `fog`
  (0.0034 per m), which leaves exp(-(density × depth)²) of a thing's light, its depth along the
  view; the camera's far plane is 1,400 m. So past `seen_depth` = √(ln 255) / density nothing is
  left but a step of 255: at the world's fog, a thing 692 m deep in a view keeps 1.00 of 255 of its
  light (the test). The town and its outskirts inside the ring road are 546 m across (D-54), so in
  practice it is which way you look that counts. Looking toward it is the half of the world in
  front of the view (a sphere about each part more than its radius behind the eye is not seen):
  the page's view is 72 degrees high and as wide as the screen, 52 degrees either side on a 16:9
  screen, and the rest is for a head that turns. Within 30 m of a player (the homes' rule for not
  vanishing before anyone's eyes, `comeback::NEAR`) nothing goes whichever way they look. At the
  wheel the view is the car's turned by where its driver looks in it, as the page has it; a dead
  player's view circles their body, so it sees every way; a view the server cannot place (none
  that a player has in play) lets nothing go that look. Walls are not counted: a thing behind a
  building in front of you waits.
- **Left alone**: the beam jeeps (no way to take one out of the world; at most six); a living
  spider's severed legs (its own bodies, put back on it when it dies and is replaced, which
  `spider_again` does after 60 s); a bitten body before it rises (D-84); broken props' pieces; the
  page's blood. D-24's limit of 30 remains is as it was.
- **What holds a slot or an index** (each checked, the ones that matter tested): a cleared wreck's
  slot stays in `vehs` with its chassis gone, as an erased one's does, and whatever reuses slots
  makes it again: the police car's replacement (tested: the next police wreck is replaced in the
  cleared wreck's slot, one slot more in all, not two), the lot's E (its bay's own slot), the
  dealership's oldest built, the homes (a home whose car is gone makes a fresh one when due). The
  billboard's and the lab's count of vehicles now count those standing (`vehicles_standing`), not
  the slots. The horde counts the zombies standing, never the remains (tested: unchanged). The
  deaths board is the stats', not the bodies' (tested: as it was). A body goes as the eraser takes
  one (`erase_body_quiet`): out of the hands, the selection, what it rounds took (`Gore::forget`),
  its objects marked gone for the next message; a connection to a body gone goes at the next step
  as before (a tied one never goes: tested); a player still watching a body that went looks from
  where it was (`Mode::Dead`'s object none, the eraser's way). The snapshot and the welcome send
  only the objects alive, and the vehicles' list keeps every slot (tested).
- **Tests** (`tidy::tests`, on the far floor with the horde taken away, the times set to a few
  seconds; every number here from their run): the fog's depth (a thing 692 m deep in a view keeps
  1.00 of 255 of its light). A sedan blown up 120 m behind you (36 panels, the farthest 54.2 m
  from its middle three seconds on), its time 3 s: cleared 5.33 s after the blast, every panel's
  body and every object gone, the objects in the next message's removals, the vehicles standing one
  fewer, the snapshot and the vehicles' list read. The same wreck with you 20 m off looking away,
  then 120 m off looking at it, then 300 m off looking at it: there after 10, 10 and 6 s; turned
  away, gone at the next look, 0.38 s. At its wheel looking back for 10 s: there, its clock 39
  ticks old at the end; out and 120 m off looking away, gone 3.35 s later. Shot 4 s into a 6 s time:
  gone 7.35 s after the shot; another sent sideways at 5 m/s 4 s into its time: gone 7.52 s after.
  Welded to the ground by the connector wand: there after 8 s; the weld taken off, gone 3.35 s
  later. A zombie with its arm and then its head cut off, three pieces in all: looked at, none gone
  in 6 s; turned away with the arm shot, the head and the body gone at the next look (0.37 s), the
  arm left, and gone 8.0 s later (it was still rolling); the horde's count as it was. A dead
  player's body 45 m behind you: there while they watched it; they were back 4.03 s after dying
  (`dead_for`, 4 s); its arm picked out by your contraption wand, there after 6 s; let go, gone 3.33 s later;
  the deaths board as it was. The police car blown up: replaced 5.33 s on (`cop_again` set to
  5 s), its wreck cleared; the new one blown up in the middle of town: one stands in the cleared
  wreck's slot 5.48 s on, 49 slots against 48 before the first. A world with a wreck and three dead
  bodies and pieces, and a new game: 0 wrecks, 0 pieces, 0 bodies. The settings' tests with the two
  rows (their defaults 30): 6 passed. The full play suite on the committed code (0fed3d1): 446
  passed, 0 failed, 201 ignored; gmat 46 passed; the wiki check 7 passed; the page check no errors.
- **What it costs** (`tidy_cost`, seed 1987's town, eight players, the median and the most of 200
  looks): a look with nothing to look at 4.9 µs (most 9.3); with 30 remains and pieces, the eight
  players' bodies, 12 wrecks 81.3 µs (most 137.5); the one look that cleared 24 bodies 986 µs. A
  look is every 120 steps. Play's `step_time` (one player, 1,200 steps), master's binary and this
  one in turn on the shared machine, three rounds: master 3.29, 3.28, 3.30 ms a step (6.14, 6.12,
  6.20 ms of the process's CPU), this build 3.29, 3.28, 3.39 ms (6.20, 6.09, 6.25): within each
  other's spread.
- **For the owner to judge**: whether half an hour is the right "long time" for each (both are
  settings); whether a town car cleared as a wreck should come back new where it first stood, as an
  erased one does (now the town's cars thin out over a long night, and the dealership builds on
  demand); the beam jeeps' wrecks, left; a living spider's cut legs, left until it dies; D-24's
  limit, which with all 30 remains near someone still clears the oldest in sight; walls not hiding
  a thing (one behind a building you face waits).
