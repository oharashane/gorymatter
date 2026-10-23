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
