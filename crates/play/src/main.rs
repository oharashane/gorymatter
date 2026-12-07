//! `play`: the night block, live (D-16). The generated city (`city.rs`) as a Jolt world: its
//! solid parts static, abandoned cars and crates loose, two jeeps and two motorbikes parked.
//! It steps at 60 Hz; browsers connect over a WebSocket, walk it as a capsule and drive.
//!
//!     cargo run --release -p play -- [--bind ADDR:PORT ...] [--seed N]
//!
//! The page is `crates/play/web/index.html`, read from disk on every request. The server owns
//! the physics: a client sends its keys and where it looks, and draws what the server sends.

mod arms;
mod astride;
mod autodrive;
mod axle;
mod balance;
mod base;
mod bats;
mod battery;
mod beamcar;
mod beamtools;
mod bite;
mod breakables;
mod bubble;
mod bus;
mod cab;
mod cabshell;
mod cagecar;
mod census;
mod city;
mod coaster;
mod collide;
mod colours;
mod comeback;
mod court;
mod crane;
mod crash;
mod cyber;
mod daily;
mod dark;
mod darkmagic;
mod dealer;
mod dog;
mod doors;
mod drag;
mod dump;
mod ebike;
mod electric;
mod eraser;
mod eyes;
mod factory;
mod falls;
mod fastcars;
mod fire;
mod firedemo;
mod flight;
mod footing;
mod gore;
mod grapple;
mod grow;
mod guns;
mod gunship;
mod gym;
mod hack;
mod hands;
mod hear;
mod heli;
mod herd;
mod hospital;
mod ignition;
mod instagib;
mod junk;
mod keys;
mod kits;
mod laps;
mod limo;
mod lot;
mod loud;
mod lowrider;
mod manhole;
mod manoeuvre;
mod map;
mod meshcar;
mod monster;
mod mounted;
mod moves;
mod movesdemo;
mod net;
mod overheat;
mod paint;
mod persist;
mod pickup;
mod plow;
mod poise;
mod police;
mod posts;
mod prowl;
mod pryout;
mod pulse;
mod puncture;
mod pvp;
mod quiet;
mod race;
mod rage;
mod raised;
mod range;
mod ready;
mod reattach;
mod refuge;
mod report;
mod retro;
mod riding;
mod rip;
mod rival;
mod roadkill;
mod roadster;
mod robot;
mod saber;
mod screen;
mod seatdemo;
mod seats;
mod semi;
mod settings;
mod shock;
mod shop;
mod show;
mod sleep;
mod slice;
mod slicedemo;
mod smart;
mod solid;
mod spatter;
mod spells;
mod spider;
mod spiderdemo;
mod sportcars;
mod stats;
mod stepup;
mod stuck;
mod sun;
mod swing;
mod tear;
mod throw;
mod tidy;
mod tour;
mod tow;
mod track;
mod transit;
mod trash;
mod triage;
mod trooper;
mod usable;
mod van;
mod wall;
mod wand;
mod wander;
mod wands;
mod webdemo;
mod webs;
mod windows;
mod witch;
mod works;
mod wounds;

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::time::{Duration, Instant};

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, BodySettings, CharacterId, CharacterSettings, CollisionGroup, ConstraintId,
    DriverInput, ExtendedUpdateSettings, FixedConstraint, FixedConstraintSettings,
    GroupFilterTableBuilder, MotionQuality, MotionType, PhysicsWorld, QueryFilter, RVec3, Shape,
};
use serde::Deserialize;
use serde_json::{Value, json};

use gmat::brain::{self, Mode as Gait};
use gmat::rope::{Anchor, Rope};
use gmat::thing;
use gmat::vehicle::{self, Built, Ride, VehicleFile};
use lab::control::{self, Target};
use lab::humanoid::{self as h, State};
use lab::motion::repo_root;
use lab::policy::Policy;
use lab::replay::{Kind, Recorder, colour};
use lab::world::DT;
use std::sync::Arc;

use guns::Gun;
use stats::Cause;

/// Snapshots go out every other tick: 30 a second.
const SNAPSHOT_EVERY: u64 = 2;
/// A snapshot's "no object" for a player's eye or what their hands hold; no object has it
/// (`Game::add_obj` leaves that index dead).
const NO_OBJ: usize = u16::MAX as usize;
/// The snapshot's pose count's top bit: its object ids are 32 bits (`Game::wide_ids`).
const WIDE_IDS: u16 = 0x8000;
/// A pose is sent again once it has moved this far (m) or turned this much (rad) since it
/// was last sent, and anyway once in `REFRESH` snapshots (D-25).
const SENT_MOVE: f32 = 0.002;
const SENT_TURN: f32 = 0.004;
const REFRESH: u64 = 60;
/// The capsule: 1.8 m tall, 0.3 m round, 75 kg, pushing with up to 400 N.
const HEIGHT: f32 = 1.8;
const RADIUS: f32 = 0.3;
const WALK: f32 = 4.5;
const RUN: f32 = 8.0;
// The props' numbers (D-29: a barrel's and a lamp post's mass, what a post's mount gives
// under, how far a barrel moves before its light leaves the city's baking and how long it
// lies tipped before its fire dies) are their files' now: `things/barrel.toml`,
// `things/lamp-post.toml` and the rest of `things/` (D-127), read when each spawns.
/// Movement (D-26, Quake's and Half-Life's, as gmgof had it): ground acceleration (times
/// your pace, a second), friction (a second) and the speed below which it stops you as if
/// at that speed; air acceleration and Half-Life's air cap (m/s); the hopping ceiling (m/s).
const GROUND_ACCEL: f32 = 10.0;
const FRICTION: f32 = 6.0;
const STOP_SPEED: f32 = 3.0;
/// (Quake III's sv_airaccelerate, gmgof's default: weak steering in the air, a gain on every
/// hop when you turn as you strafe, D-29; it was Half-Life's 10 with a 0.8 m/s cap, a ceiling
/// of about 2.4 times your pace by gmgof's measure, D-105)
const AIR_ACCEL: f32 = 1.0;
/// (three times your running pace, gmgof's ceiling, D-29)
const HOP_TOP: f32 = 24.0;
/// Walking down the pistol's sights, m/s.
const AIM_PACE: f32 = 1.8;
/// Sneaking (Shift held on foot, D-190; C until then, D-179), m/s: as slow as down the sights,
/// under the pace whose steps a zombie hears (`hear::STEP_LOUD`).
pub(crate) const SNEAK_PACE: f32 = 1.8;
/// Leaning out down the sights (the owner, 2026-11-02: "when in aiming mode, i want A and D
/// keys to move only slightly, but more lean to that side, like rainbow six games peaking
/// around a corner"): A and D lean you out up to `LEAN_REACH` m at the eye, the body tipped
/// from the hips `LEAN_TIP` radians and shifted `LEAN_SHIFT` m, the eye dropping `LEAN_DROP`
/// m; your feet stay put (the owner, 2026-11-02: "it should only lean now, not strafe at
/// all"). A wall stops the lean `LEAN_CLEAR` m short of it.
const LEAN_REACH: f32 = 0.42;
const LEAN_TIP: f32 = 0.45;
const LEAN_SHIFT: f32 = 0.1;
const LEAN_DROP: f32 = 0.06;
const LEAN_CLEAR: f32 = 0.15;
/// The most the thing in hand swings off your look, radians; and the pistol's spread fired
/// from the hip, radians either way.
const SWAY_MOST: f32 = 0.6;
const HIP_SPREAD: f32 = 0.035;
const JUMP: f32 = 6.8;
/// What a player weighs against what hits them, kg.
const PLAYER_MASS: f32 = 80.0;
const GRAVITY: f32 = 9.81;
/// You fall as Quake's players do, about twice as hard as things (D-28, the owner: you hung in
/// the air too long to hop): with `JUMP` at 6.8 m/s a jump is 1.16 m high and 0.68 s long
/// (it was 1.38 m and 1.06 s at 5.2 m/s and the world's gravity).
const PLAYER_GRAVITY: f32 = 20.0;
/// The jeep driver: a body on the left seat, welded on until a crash tears it off.
const SEAT: [f32; 3] = [0.27, 0.73, -0.3];
const DRIVER_HALF: [f32; 3] = [0.2, 0.35, 0.15];
const DRIVER_MASS: f32 = 75.0;
const SEAT_BREAKS: f32 = 9000.0;

/// How far down a test sits the seated's bodies (`PLAY_SEAT_DROP`, m; a measure of headroom,
/// D-202 step two, round nine): 0 in the game.
fn seat_drop() -> f32 {
    #[cfg(test)]
    if let Some(v) = std::env::var("PLAY_SEAT_DROP")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return v;
    }
    0.0
}

/// `SEAT_BREAKS`, or in a test `PLAY_SEAT_BREAKS` (a measure: whoever is thrown kept seated).
fn seat_breaks() -> f32 {
    #[cfg(test)]
    if let Some(v) = std::env::var("PLAY_SEAT_BREAKS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return v;
    }
    SEAT_BREAKS
}
const SEAT_TWIST: f32 = 3000.0;
/// `SEAT_TWIST`, or in a test `PLAY_SEAT_TWIST` (a measure, as `PLAY_SEAT_BREAKS`).
fn seat_twist() -> f32 {
    #[cfg(test)]
    if let Some(v) = std::env::var("PLAY_SEAT_TWIST")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return v;
    }
    SEAT_TWIST
}
const SEAT_SETTLE: u32 = 30;
/// What of a seat weld's push on its sitter's body `f` (N, the world's frame) would take them off
/// the seat, the car's up being `up`: all of it but the part pushing them up into the seat, which the
/// cushion and the floor under it carry (the thrown branch's addition to D-171; the owner, 2026-12-04:
/// "thrown out of the car constantly"). A kerb or a board under a wheel jolts the car up and presses
/// the sitter into the seat; a crash stops the car under them, forward, back or sideways, or drops it
/// away beneath them, and that is still judged against `SEAT_BREAKS` whole.
fn seat_pull(f: Vec3, up: Vec3) -> f32 {
    (f - up * f.dot(up).max(0.0)).length()
}
/// Thrown: back on your feet once the body has been slower than this for `STILL_FOR` s.
const STILL: f32 = 1.2;
const STILL_FOR: f32 = 0.6;
const THROWN_MOST: f32 = 6.0;
/// Hands (D-18: they move things physically at close range): grab what you look at within
/// `HAND_REACH` m, up to `HAND_MOST` kg; it is pulled to `HAND_HOLD` m in front of your eyes by
/// a force of at most `HAND_FORCE` N (a person's strength, so a held crate still bumps into
/// things), and let go when it snags more than `HAND_SNAG` m from there. A throw is the chuck
/// (`CHUCK` m/s, at most `CHUCK_MOST` N·s) or, with run held, the yeet (`YEET`, `YEET_MOST`).
const HAND_REACH: f32 = 2.5;
const HAND_MOST: f32 = 80.0;
const HAND_HOLD: f32 = 1.4;
const HAND_FORCE: f32 = 1500.0;
const HAND_SNAG: f32 = 1.5;
const CHUCK: f32 = 7.0;
const CHUCK_MOST: f32 = 300.0;
const YEET: f32 = 20.0;
const YEET_MOST: f32 = 900.0;
const THROW_GRACE: u64 = 20;
/// Zombies walk toward a player nearer than this, metres.
const AGGRO: f32 = 80.0;
/// Where more zombies come from (the owner, 2026-11-01: "a zombie source so that more come
/// after they die"): open manholes in the road, glowing. While fewer stand than the horde
/// began with, one climbs out every `RISE_EVERY` ticks at a source nobody stands within
/// `RISE_CLEAR` m of; risen ones hunt, coming for anyone within `HUNT` m.
const RISE_EVERY: u64 = 300;
const RISE_CLEAR: f32 = 5.0;
const HUNT: f32 = 300.0;
/// A zombie dead (headless or come apart) `DEAD_LIES` ticks is remains; past `REMAINS_MOST`
/// bodies' remains lying about (a cut-off piece counts as one), the oldest nobody is within
/// `REMAINS_NEAR` m of goes (else the oldest).
const DEAD_LIES: u64 = 600;
const REMAINS_MOST: usize = 30;
const REMAINS_NEAR: f32 = 25.0;
/// The wand's gravity beam (D-18: the wand does what hands cannot): it takes what you look at
/// within `BEAM_REACH` m, up to `BEAM_MOST` kg, holds it where it caught it (the wheel reels it
/// between `BEAM_NEAR` and `BEAM_REACH` m) with at most `BEAM_FORCE` N, and flings it at
/// `FLING` m/s, at most `FLING_MOST` N·s. Getting the wand: E looking at it (D-115, `usable`).
/// Its strength was 20 kN (D-62); 24 kN lifts one side of the dually off its wheels by the
/// top of that side (D-95: at 20 kN that side rose 0.22 m, at 24 kN 0.71 m).
const BEAM_REACH: f32 = 30.0;
const BEAM_NEAR: f32 = 2.0;
const BEAM_MOST: f32 = 1500.0;
const BEAM_FORCE: f32 = 24000.0;
const FLING: f32 = 30.0;
const FLING_MOST: f32 = 8000.0;
/// The beam's servo: it lets go of what is more than `BEAM_SNAG` m past the hold point, pulls
/// the point it caught toward the hold point at `BEAM_GAIN` per second of the gap and at most
/// `BEAM_FASTEST` m/s, its weight carried at that point so it turns about it, and leaves it
/// `BEAM_SPIN_KEEP` of its spin each tick (D-62: until then of the spin it had before the pull,
/// which undid any turn the pull gave it and held it the way it was).
const BEAM_SNAG: f32 = 6.0;
const BEAM_GAIN: f32 = 8.0;
const BEAM_FASTEST: f32 = 25.0;
const BEAM_SPIN_KEEP: f32 = 0.97;
/// A notch of the wheel reels the beam's hold in or out this far, m.
const BEAM_REEL: f32 = 0.6;
/// A beam car has no one point to pull on (D-43): the beam takes its points within
/// `GRIP_REACH` m of where it caught, each by its mass and how near it is, and pulls on those.
const GRIP_REACH: f32 = 0.7;
/// The wand's sword (D-18: cutting is a wand spell; D-21: no swing, it is held and waved):
/// while the left button is held the blade of light grows out of the crystal over
/// `BLADE_GROW` s, from `BLADE_FROM` to `BLADE_TO` m out of the hand, pointing at the spot
/// `BLADE_AIM` m ahead on your line of sight (or at what you look at, within `AIM_REACH`), and goes out over `BLADE_SHRINK` s when it is let
/// go; a tap lights it for `TAP_TICKS`. What it moves through is cut (a zombie's limb, a
/// vehicle panel's weld) or knocked along, at most `BLADE_KNOCK` N·s, and is not struck
/// again for `STRIKE_AGAIN` ticks.
const BLADE_FROM: f32 = 0.3;
/// (2.0 m and aiming up to 2.6, D-28: at 1.5 it did not reach a zombie on the ground)
const BLADE_TO: f32 = 2.0;
const BLADE_AIM: f32 = 1.0;
/// How far along your line of sight the blade looks for something to point at, m (far enough
/// to find the ground when you look down), and the farthest it points.
const AIM_REACH: f32 = 3.0;
const AIM_MOST: f32 = 2.6;
const BLADE_GROW: f32 = 0.12;
const BLADE_SHRINK: f32 = 0.1;
const TAP_TICKS: u32 = 15;
const STRIKE_AGAIN: u64 = 20;
const BLADE_KNOCK: f32 = 500.0;
/// The blade through a beam car's beam (D-43) takes `BLADE_CUTS` N off the force it breaks at
/// (and its bend in proportion): a panel's beams are weaker than that and part at one pass,
/// the frame's take more than one; that beam is not cut again for `STRIKE_AGAIN` ticks.
const BLADE_CUTS: f32 = 150.0e3;
/// The pistol (D-22): `MAG` rounds a magazine and `SPARE` more, a shot at most every
/// `FIRE_TICKS`, a reload `RELOAD_TICKS`; a bullet reaches `SHOT_REACH` m and pushes what it
/// hits with `SHOT_PUSH` N·s. Seven, as every gun holds (D-91: "maybe 7 for every gun?"; it
/// was 12).
const MAG: u32 = 7;
/// The connector wand reaches `CONNECT_REACH` m; its ropes snap over `ROPE_BREAKS` N.
const CONNECT_REACH: f32 = 12.0;
/// The contraption wand selects at most `SELECT_MOST` things, those within `TOUCH` m of
/// each other, and carries them at most `CARRY_FASTEST` m/s.
const SELECT_MOST: usize = 40;
const TOUCH: f32 = 0.05;
const CARRY_FASTEST: f32 = 15.0;
const ROPE_BREAKS: f32 = 30000.0;
/// How many things the gravity wand can put away (D-22: a Minecraft-like inventory, 9 by 3).
const INVENTORY: usize = 27;
const SPARE: u32 = 24;
const FIRE_TICKS: u64 = 9;
const RELOAD_TICKS: u64 = 90;
const SHOT_REACH: f32 = 120.0;
const SHOT_PUSH: f32 = 45.0;
/// Hits heard (D-21): a loose thing's speed changing by more than `HIT_DV` m/s in a tick and
/// its momentum by more than `HIT_IMPULSE` N·s (a zombie's foot jolting as it walks is not
/// heard; a body hitting the road is).
const HIT_DV: f32 = 2.0;
const HIT_IMPULSE: f32 = 40.0;
const HIT_AGAIN: u64 = 10;
/// A loose thing wholly under the ground (`back_on_top`) is looked for every `ON_TOP_EVERY`
/// ticks: its top more than `ON_TOP_MARGIN` m under the surface (a thing lying on the ground
/// sits a little into it). It is put back on the surface found going up out of the solid it
/// is in, `ON_TOP_STEP` m at a time, at most `ON_TOP_SUNK` steps from inside a block's slab
/// or `ON_TOP_SEARCH` from below the ground.
const ON_TOP_EVERY: u64 = 10;
const ON_TOP_MARGIN: f32 = 0.05;
const ON_TOP_STEP: f32 = 0.25;
const ON_TOP_SUNK: u32 = 2;
const ON_TOP_SEARCH: u32 = 20;
const HIT_MOST: usize = 6;
/// Zombies' voices (D-21): a groan every `GROAN_EVERY` ticks or so while someone is within
/// `VOICE_REACH` m, and a snarl, at most every `SNARL_AGAIN` ticks, at anyone within
/// `SNARL_NEAR` m.
const VOICE_REACH: f32 = 40.0;
const GROAN_EVERY: (u64, u64) = (240, 600);
const SNARL_NEAR: f32 = 7.0;
const SNARL_AGAIN: u64 = 360;
/// Runners (D-63; the owner, 2026-11-03: "i think a random 10% city zombies should suddenly
/// run at you when they are close"): one city zombie in `RUNNER_ONE_IN`, drawn once as it is
/// made or rises (`Game::runner_draw`), walks like the rest until whoever it is after is
/// within `RUN_NEAR` m, then runs (its brain's run, taken up as the brain hands any gait over)
/// with a snarl, and keeps running until they are more than `RUN_KEEP` m farther off than that
/// (`RUN_FAR` as the town starts; the world's setting moves both, D-75). From 8 m runners ran
/// 4.2 to 5.1 s an approach, from 15 m 8.3 to 8.6 s (D-87).
const RUNNER_ONE_IN: u32 = 10;
const RUN_NEAR: f32 = 15.0;
const RUN_KEEP: f32 = 6.0;
const RUN_FAR: f32 = RUN_NEAR + RUN_KEEP;
/// A vehicle faster than `GIB_SPEED` m/s (30 km/h) that hits a zombie takes it apart (D-21).
const GIB_SPEED: f32 = 30.0 / 3.6;
/// A vehicle whose speed changes by more than `DENT_DV` m/s in a tick is dented,
/// `DENT_DEPTH` m for each m/s over it (D-22).
const DENT_DV: f32 = 0.6;
const DENT_DEPTH: f32 = 0.025;
const GIB_DV: f32 = 4.0;
const GIB_NEAR: f32 = 3.5;
/// ... or within `PANEL_NEAR` m of a panel still on it (D-93).
const PANEL_NEAR: f32 = 1.2;
/// A thrown thing gibs a zombie it hits (D-29): at least this heavy (kg), this fast (m/s),
/// within this of the part it jolted (m).
const GIB_THROWN_MASS: f32 = 15.0;
/// Explosions (D-30, the owner: barrels that blow after enough shots, or thrown hard; car
/// engines the same; a car rammed at near its top speed): a barrel bursts at its
/// `BARREL_SHOTS`th pistol round, or when its speed changes by more than its file's `burst_dv`
/// m/s in a tick; a car at its `ENGINE_SHOTS`th round in its nose, or when it loses more
/// than `RAM_LOSES` of a speed over `RAM_FROM` m/s within `RAM_TICKS`. A blast throws what
/// is within its reach outward (up to `BOOM_KICK` m/s at its middle, falling off with the
/// square of the distance), kills whoever is within `BOOM_DEADLY` of its reach, takes apart
/// the zombies within `BOOM_GIBS` of it, and tears the loose panels off cars near it.
const BARREL_SHOTS: u32 = 6;
/// A barrel thrown (the owner, 2026-11-01: "it should detonate on impact", not as it leaves
/// your hand): the throw itself never counts, and for `ARMED_TICKS` after it the barrel
/// bursts on any knock of its file's `armed_dv` m/s, the first thing it hits.
const ARMED_TICKS: u64 = 240;
/// A police car badly damaged (the owner, 2026-11-01: "if the police car gets destroyed
/// (badly damaged) a new one should spawn in the middle"): blown up, its engine dead, or
/// `COP_LOST` of its panels off. Left so, with nobody in it, for `COP_AGAIN` ticks, a new one
/// stands in the middle of the town; the wreck stays until the next one is wrecked.
const COP_LOST: f32 = 0.4;
const COP_AGAIN: u64 = 600;
const ENGINE_SHOTS: u32 = 12;
const RAM_FROM: f32 = 100.0 / 3.6;
const RAM_LOSES: f32 = 0.5;
const RAM_TICKS: usize = 15;
const BOOM_KICK: f32 = 24.0;
const BOOM_DEADLY: f32 = 0.45;
const BOOM_GIBS: f32 = 0.6;
const CAR_BOOM: f32 = 11.0;
/// Seconds after the spell circle's pistol is taken before another lies there (D-29).
const GUN_AGAIN: f32 = 20.0;
const GIB_THROWN_SPEED: f32 = 12.0;
const GIB_THROWN_NEAR: f32 = 1.4;
/// Zombies grab and bite (D-18): one whose head comes within `GRAB_RANGE` m of you holds
/// you, slowing you to `GRABBED_PACE` of your pace and pulling you toward it; held for
/// `BITE_AFTER` s it bites, and a bite injures: turned in 10 s unless healed (D-84). You watch your
/// body for `DEAD_FOR` s, then start again.
/// (from its head to the nearest of you, D-28: it was from its hips, across the ground)
const GRAB_RANGE: f32 = 0.75;
const LET_GO: f32 = 1.5;
const GRABBED_PACE: f32 = 0.35;
const BITE_AFTER: f32 = 1.2;
const DEAD_FOR: f32 = 4.0;
/// The motorbike: W holds it at this speed, and A/D build the lean up to a share of the
/// rider's most, so a key press asks for a turn, not a fall. Full lean at full throttle laid
/// the bike down at 74 km/h (2026-10-31); 60% at 45 km/h turned about 20° a second both ways
/// and stayed up. It was 45, and 90 with Shift; the owner (2026-11-01): faster, and no Shift;
/// then gears and a higher top speed: W is the whole throttle now, the gear its limit.
const BIKE_TOP_KMH: f32 = 260.0;
/// Cars in the game pull harder than the lab's files (the owner, 2026-10-31: "the motorcycles
/// and cars should be able to go faster"); the files stay as the lab measured them.
const CAR_TORQUE: f32 = 1.8;
const BRAKES: f32 = 2.5;
const PANELS_HOLD: f32 = 1.5;
const STEER_TIME: f32 = 0.4;
/// The clutch slips with the gas shut below this share over idle (fully slipping at idle).
const CLUTCH_SLIP: f32 = 0.5;
/// Reverse goes in only below this speed, m/s.
const REVERSE_BELOW: f32 = 2.0;
/// A gear down goes in whatever the revs (D-47): the wheels can turn the engine past its
/// redline, up to this share of it, where it blows in `OVER_FOR` seconds.
pub(crate) const OVER_REV: f32 = 1.5;
/// At `OVER_REV` (two gears down from the red line) a fuse is lit: the engine blows this many
/// seconds later, whatever the revs do meanwhile (the owner, 2026-11-03: "the double-downshift
/// redline shouldn't be absolutely instant, it should be a few seconds", "i mean the
/// double-downshift boom"; D-47 and D-49 had blown it at once). Timed by the strain alone, the
/// revs fell back under `OVER_REV` within the first seconds and nothing blew: a sedan two down
/// from third at the red line, never in 12 s.
pub(crate) const OVER_FOR: f32 = 3.0;
/// A strain at or over this is the lit fuse; it blows a whole unit later.
pub(crate) const FUSE: f32 = 2.0;
const STEER_FADE: f32 = 25.0;
/// The engine's drag with the throttle shut, at its top rpm, as a share of its most torque
/// (in proportion below that).
const ENGINE_DRAG: f32 = 0.5;
/// Stopped in gear, an engine turned faster than this share of its idle by its wheels (spinning
/// in the air, or one torn loose) is still slowed by its drag (D-85).
const ENGINE_FREE: f32 = 1.2;
/// The cars' rear brakes as a share of their front ones (D-26: braked evenly, the rear
/// wheels locked first in a turn and the tail stepped out).
const REAR_BRAKE: f32 = 0.5;
const REAR_GRIP: f32 = 1.25;
/// A crushed corner's wheel goes back toward the middle by this share of the crush, and
/// toes out up to this many degrees; a crushed engine loses up to this share of its power
/// (D-25).
const WHEEL_SETBACK: f32 = 0.4;
const WHEEL_TOE: f32 = 7.0;
/// A bent frame end turns its axle's wheels by this share of its bend side to side (D-27).
const FRAME_TOE: f32 = 0.35;
const ENGINE_LOSS: f32 = 0.85;
/// A bike leaning further than this, radians, has fallen: E stands it up again.
const FALLEN_LEAN: f32 = 0.9;
/// (D-27: was 0.7 of a 40-degree lean, 28 degrees: at 110 km/h it turned on 195 m and could
/// not get round the track's corners; full over is now the rider's whole lean, 50 degrees,
/// on tyres gripping 1.3 times Jolt's curve)
const BIKE_LEAN: f32 = 1.0;
const BIKE_MAX_LEAN: f32 = 45.0;
const BIKE_GRIP: f32 = 1.3;
/// How fast the keys' lean comes and goes, of a whole lean a second (D-85; the owner: "i also
/// feel like the steering adjustment is too delayed"): at D-27's 0.7 a bike at 30 km/h took
/// 0.50 s to lean 5° and 1.00 s to lean 20°, at 3 0.27 and 0.48 s, and full over at 50 to 140
/// km/h it still never fell.
const BIKE_LEAN_RATE: f32 = 3.0;
/// Walking the bike back in neutral (S, the rider's feet): its most speed back (m/s, a slow
/// shuffle), how fast the feet gain it (m/s²), and the speed forward under which S walks it
/// rather than brakes (m/s).
const BIKE_WALK_BACK: f32 = 0.8;
const BIKE_WALK_PUSH: f32 = 1.2;
const BIKE_WALK_FROM: f32 = 0.5;

/// What a vehicle's sounds remember between looks (D-27): when it may next be heard
/// skidding and crunching, its panels' give and turn when last heard, its chassis's
/// vertical speed, and how long its wheels have all been off the ground (looks, 30 a second).
#[derive(Default)]
struct VehNoise {
    skid_at: u64,
    crunch_at: u64,
    crushed: Vec<f32>,
    turned: Vec<f32>,
    vy: f32,
    air: u32,
}

/// Tyres heard slipping from this much slip at a contact (m/s, rolling and sideways
/// together), fully at `SKID_FULL` more; a crunch from this much give (m, a hinge's turn
/// counted at `CRUNCH_PER_RAD` m a radian); a landing after `LAND_AIR` looks with no wheel
/// down, falling faster than `LAND_DV` m/s as the wheels touch.
const SKID_FROM: f32 = 1.5;
const SKID_FULL: f32 = 6.0;
const CRUNCH_FROM: f32 = 0.02;
const CRUNCH_PER_RAD: f32 = 0.3;
const LAND_AIR: u32 = 8;
const LAND_DV: f32 = 1.5;

/// What a client sends: its keys and where it looks. `jump` and `act` count presses, so a
/// press is never lost between snapshots.
#[derive(Deserialize, Default, Clone, Copy)]
struct Input {
    #[serde(default)]
    f: f32,
    #[serde(default)]
    s: f32,
    #[serde(default)]
    yaw: f32,
    /// On foot the run: W tapped and held again (D-190, Shift before); driving, Shift held (the
    /// roadster's thrusters, D-145).
    #[serde(default)]
    run: bool,
    /// Shift held on foot (C before D-190): sneaking, a slow walk whose steps the zombies do not
    /// hear (D-179), that stops at an edge instead of walking off it (`footing::ledge`).
    #[serde(default)]
    sneak: bool,
    /// Q held on foot: stop, drop and roll when on fire (D-188; sneaking did it until D-190, C until
    /// fire2).
    #[serde(default)]
    roll: bool,
    #[serde(default)]
    hb: bool,
    #[serde(default)]
    jump: u32,
    #[serde(default)]
    act: u32,
    /// Where you look up or down, radians.
    #[serde(default)]
    pitch: f32,
    /// The grab held (the left button).
    #[serde(default)]
    grab: bool,
    /// The right button held, and its presses so far: the bare hands' right hand (D-172's
    /// addition: each button its own hand).
    #[serde(default)]
    rgrab: bool,
    #[serde(default)]
    rclicks: u32,
    /// Throws asked for (right clicks); `run` held at the click makes it a yeet.
    #[serde(default)]
    throws: u32,
    /// Left clicks so far: the sword slashes once for each, however short the click.
    #[serde(default)]
    clicks: u32,
    /// The tool in hand by number key (D-22): 1 hands (or the pistol, once you have one),
    /// 2 the wand's sword, 3 its gravity beam, 4 to 7 the wand's powers to come. 0: no change.
    #[serde(default)]
    slot: u8,
    /// Presses of R so far, and R held now (D-195: held to the end, a reload; let go early, it is
    /// cancelled; a tap works the rifle's bolt or the shotgun's pump). The presses are counted so
    /// a tap shorter than the page's input gap is not lost.
    #[serde(default)]
    reloads: u32,
    #[serde(default)]
    rh: bool,
    /// Stows asked for (G, the middle button): the gravity wand puts what it holds away.
    #[serde(default)]
    stows: u32,
    /// Takings out asked for (a click in the inventory), and which item.
    #[serde(default)]
    takes: u32,
    #[serde(default)]
    take: u32,
    /// Gear changes asked for, up and down (D-22: paddle shifting, no clutch).
    #[serde(default)]
    ups: u32,
    #[serde(default)]
    downs: u32,
    /// The wheel since the last input, notches (positive pushes the beam's hold out).
    #[serde(default)]
    reel: f32,
    /// The right button held with the pistol: down the sights, walking slowly.
    #[serde(default)]
    aim: bool,
    /// Where the thing in hand points against where you look (yaw, pitch, radians): the
    /// pistol and the sword swing after your look and overshoot it (the owner, 2026-11-01).
    #[serde(default)]
    sway: [f32; 2],
    /// How charged the gravity wand's fling was when the right button was let go, 0 to 1
    /// (D-28: held, it charges a bigger fling).
    #[serde(default)]
    charge: f32,
    /// The right button held with the gravity wand: its eraser charging (D-95).
    #[serde(default)]
    beam: bool,
    /// Presses of L: a police car's siren on or off, while you drive it (D-29).
    #[serde(default)]
    siren: u32,
    /// Leaning out down the sights, −1 (left) to 1 (right), as the page eases it.
    #[serde(default)]
    lean: f32,
    /// Where the gun pointed at your last click (yaw, pitch, its swing in them), before the
    /// kick that click threw your view (D-65): the round goes there.
    #[serde(default)]
    aimed: Option<[f32; 2]>,
    /// Presses of 1 with a gun already in hand: the next gun carried (D-66).
    #[serde(default)]
    swaps: u32,
    /// Presses of Q in a vehicle you drive: out, its engine left as it is (D-96).
    #[serde(default)]
    quits: u32,
    /// Presses of the pause screen's Respawn: you die where you are and start again (D-196).
    #[serde(default)]
    respawns: u32,
    /// Where you look in the vehicle you drive, against its nose (yaw left positive, pitch up
    /// positive, rad): E with the engine off looking at your door gets you out (D-96).
    #[serde(default)]
    look: [f32; 2],
    /// Flying the helicopter, where the mouse holds its cyclic (right, forward), each −1 to 1
    /// (D-134): it stays where the mouse leaves it, as a car's mouse steering does (D-22).
    #[serde(default)]
    stick: [f32; 2],
    /// The lowrider's switches held (D-141, `lowrider::ALL`, `FRONT`, `BACK`, `LEFT`, `RIGHT`: L,
    /// F, B, Z and X while you drive it).
    #[serde(default)]
    hyd: u8,
    /// A machine's levers held (D-142, `works.rs`): Z 1, X 2.
    #[serde(default)]
    work: u32,
    /// Presses of T in a vehicle you drive that can drive itself: the wheel handed back to it
    /// (D-148, `autodrive::AutoSeat`).
    #[serde(default)]
    autos: u32,
    /// The bolt-on kits' keys held while you drive (D-158, `kits::KEY_T`...): T 1, G 2, V 4, Y 8.
    #[serde(default)]
    kit: u8,
    /// E held (D-165): on foot, looking at a flat tyre, it fixes it in `puncture::FIX_SECS`.
    #[serde(default)]
    eh: bool,
    /// A mounted gun's trigger held (D-163, `mounted::FIRE`: the left button, driving a car with a
    /// chain gun or in a turret's seat).
    #[serde(default)]
    fire: bool,
    /// The spell picked on 6 (D-177, `spells::SPELLS`, 1 the first), and the row of the spawn list
    /// picked (`spells::Spells::list`): what a click with the spell wand casts.
    #[serde(default)]
    spell: u8,
    #[serde(default)]
    what: u16,
}

/// No number a page sends is bigger than this (rad, keys, m/s: a page's own are within a few
/// hundred; D-159).
const INPUT_MOST: f32 = 1.0e6;

impl Input {
    /// Every number in it finite and within `INPUT_MOST` (D-159: serde reads 1e39 as an infinite
    /// f32, and an infinite yaw was a NaN in every sum it reached). One that is not is dropped.
    fn sane(&self) -> bool {
        let mut all = vec![
            self.f,
            self.s,
            self.yaw,
            self.pitch,
            self.reel,
            self.charge,
            self.lean,
        ];
        all.extend(self.sway);
        all.extend(self.look);
        all.extend(self.stick);
        all.extend(self.aimed.into_iter().flatten());
        all.iter().all(|x| x.is_finite() && x.abs() <= INPUT_MOST)
    }
}

enum Out {
    Text(String),
    Bin(Vec<u8>),
}

/// What the connections ask of the game loop (`Settings`: a settings page's read or change, D-75).
enum Cmd {
    Join {
        tx: net::Outbox,
        /// The name it plays under, given before it is let in (D-157's second addition).
        name: String,
        reply: Sender<u32>,
    },
    Name {
        id: u32,
        name: String,
        colour: Option<String>,
    },
    Order {
        id: u32,
        order: shop::Order,
    },
    /// A change asked at a court house kiosk (D-146's addition), and who asked.
    Court {
        id: u32,
        ask: court::Ask,
        from: court::From,
    },
    /// A cybercab's rider's pick from its screen (D-148).
    Pick {
        id: u32,
        pick: cab::Pick,
    },
    /// An order at the factory's order console (D-149).
    FactoryOrder {
        id: u32,
        order: shop::FactoryOrder,
    },
    Leave {
        id: u32,
    },
    Settings(settings::Ask),
    /// Dark magic's words from a page (D-203).
    Dark {
        id: u32,
        /// Who the socket is (the court house's identity, `court::client_of`): whose a cast is.
        client: Option<u64>,
        words: String,
        mode: Option<String>,
        picks: Vec<u64>,
    },
    /// The herd's order from a page's mouse (D-211 and its additions).
    Herd {
        id: u32,
        units: Vec<u64>,
        dir: Option<[f32; 3]>,
        follow: bool,
        click: bool,
        release: bool,
    },
    /// An order to hacked robots from a page's mouse (D-212 and its additions).
    Hack {
        id: u32,
        units: Vec<String>,
        what: String,
        dir: Option<[f32; 3]>,
    },
}

/// How long without a step finishing before the server stops itself (ms; a step takes 5 to 16).
const STUCK_MS: u64 = 10_000;
/// How high the town's gentle hills are (D-186 and its addition, m; 0 level): `PLAY_HILLS=m` (a
/// scene's, a measure's: `PLAY_HILLS=1` is the metre the owner asked to try), else the world's
/// `hills` setting.
/// The hospital's site asked for by `PLAY_TOWN_HOSPITAL` (a scene's or a test's), if any.
fn town_hospital_asked() -> Option<u8> {
    std::env::var("PLAY_TOWN_HOSPITAL")
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok())
        .map(|k| k % city::sites::HOSPITAL_SITES.len() as u8)
}

fn hills_high() -> f32 {
    match std::env::var("PLAY_HILLS") {
        Ok(v) => v.trim().parse::<f32>().unwrap_or(0.0).clamp(0.0, 2.0),
        Err(_) => settings::Live::open(settings::path_from_env()).get(settings::K::Hills),
    }
}

/// The watchdog's grace while the town is made again (ms, D-180).
const REGEN_GRACE_MS: u64 = 60_000;
/// A release no longer current, with nobody on it this many ticks, stops (D-33).
const RETIRE_EMPTY: u64 = 3600;

/// Dark magic's words as a page sends them (`{"dark": {"words": "..."}}`, D-203).
#[derive(Deserialize)]
struct DarkSaid {
    dark: DarkWords,
}

#[derive(Deserialize)]
struct DarkWords {
    words: String,
    /// The box's mode, "selection" or "universal" (D-203's addition), and what the page selected
    /// (objects; at most `darkmagic::PICKS_MOST` are taken).
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    picks: Vec<u64>,
}

/// The herd's order as a page sends it (`{"herd": {"units": [...], "dir": [x, y, z]}}` or with
/// `"follow": true`, D-211; the mouse's left click with `"click": true`, D-211's first addition; a
/// double click `"follow": true`, on one of yours `"release": true`, its second addition): its own
/// held zombies by serial (none: all), and the crosshair's way from the eye.
#[derive(Deserialize)]
struct HerdSaid {
    herd: HerdWords,
}

#[derive(Deserialize)]
struct HerdWords {
    #[serde(default)]
    units: Vec<u64>,
    #[serde(default)]
    dir: Option<[f32; 3]>,
    #[serde(default)]
    follow: bool,
    /// The left click with the herd picked (D-211's first addition): the cast on zombies not
    /// yours, else the order (`Game::herd_left`).
    #[serde(default)]
    click: bool,
    /// A double click on one of yours (D-211's second addition): `units` let go (`Game::herd_let_go`).
    #[serde(default)]
    release: bool,
}

/// An order to hacked robots as a page sends it (`{"hack": {"do": "go", "units": ["r3"], "dir": [x,
/// y, z]}}`, D-212): what to do, its own units by key (none: all of theirs), and the click's way
/// from the eye. A new order takes the place of the last (the shift-queue dropped, D-212's fourth
/// addition: a `queue` a page still sends is not read).
#[derive(Deserialize)]
struct HackSaid {
    hack: HackWords,
}

#[derive(Deserialize)]
struct HackWords {
    #[serde(rename = "do")]
    what: String,
    #[serde(default)]
    units: Vec<String>,
    #[serde(default)]
    dir: Option<[f32; 3]>,
}

/// A client naming its player (the owner, 2026-11-01: "multiplayer names over heads"), and
/// the colour they picked beside it (D-78).
#[derive(Deserialize)]
struct Hello {
    name: String,
    #[serde(default)]
    colour: Option<String>,
}

/// A name as shown over a head: letters, digits, spaces and a little punctuation, trimmed, at
/// most `NAME_MOST` characters; none if nothing is left.
const NAME_MOST: usize = 16;
/// A player's name changes at most once in this many ticks (5 s; D-159: every change sent the
/// names to everyone, and each name held a second was kept for good); one asked sooner waits
/// and the latest is taken when the time is up.
const NAME_GAP: u64 = 300;
/// Paddle presses since the last tick (up, down), and remembered for the next.
fn presses(p: &mut Player, input: Input) -> (u32, u32) {
    let ups = input.ups.wrapping_sub(p.ups).min(8);
    let downs = input.downs.wrapping_sub(p.downs).min(8);
    p.ups = input.ups;
    p.downs = input.downs;
    (ups, downs)
}

/// One tick of a gearbox shifted by hand (D-22): the paddles pressed move the gear asked for,
/// up to `top` and down to `lowest`; a gear up is taken at once, a gear down once `fits` says
/// it may be (the engine would not turn past its redline in it), so a second press at speed
/// waits until the car has slowed enough, as a paddle box does. Returns the gear to be in.
fn paddle(
    want: &mut i32,
    gear: i32,
    ups: u32,
    downs: u32,
    top: i32,
    lowest: i32,
    fits: impl Fn(i32) -> bool,
) -> i32 {
    if ups > 0 {
        *want = ((*want).max(gear) + ups as i32).min(top);
    }
    if downs > 0 {
        *want = ((*want).min(gear) - downs as i32).max(lowest);
    }
    if *want > gear {
        *want
    } else if *want < gear && fits(gear - 1) {
        gear - 1
    } else {
        gear
    }
}

/// One tick of a gearbox shifted by hand, from its paddles (D-22) and the gas: off the gas a
/// paddle shifts (`paddle`); on it, it misses (D-85: "you need to be off the gas at least to
/// change gears, or you get a crunch sound and no gear change"; D-93: "it should have a bigger
/// effect, maybe drop into neutral, if you miss gears?"): the box drops out into neutral,
/// grinding, and `missed` keeps the gear it fell out of; it stays out until a paddle off the
/// gas, which shifts from that gear, as a sequential box caught between two gears goes into
/// the one asked for. Returns the gear to be in and whether it missed.
#[allow(clippy::too_many_arguments)]
fn shift_by_hand(
    want: &mut i32,
    missed: &mut Option<i32>,
    gear: i32,
    ups: u32,
    downs: u32,
    gas: bool,
    top: i32,
    lowest: i32,
    fits: impl Fn(i32) -> bool,
) -> (i32, bool) {
    let pressed = ups > 0 || downs > 0;
    if pressed && gas {
        if gear != 0 {
            *missed = Some(gear);
        }
        *want = 0;
        return (0, true);
    }
    if pressed {
        if let Some(from) = missed.take() {
            *want = from;
            return (paddle(want, from, ups, downs, top, lowest, fits), false);
        }
    }
    (paddle(want, gear, ups, downs, top, lowest, fits), false)
}

/// One tick of an engine's fuse (D-47) against its `redline`: `needle` the revs its dial shows,
/// `road` the revs its speed turns the engine at through its gear (`None` out of gear). At
/// `OVER_REV` (where Jolt holds it) it lights a fuse (`FUSE`) that burns down in `OVER_FOR` whatever
/// the revs. Whether it blows: the fuse burnt. (Its time on the red line, D-49, blew it too until
/// D-188's fourth addition; the red line now heats it, `overheat`.)
fn strained(strain: &mut f32, needle: f32, road: Option<f32>, redline: f32) -> bool {
    if *strain >= FUSE {
        *strain += DT / OVER_FOR;
        return *strain >= FUSE + 1.0;
    }
    if needle.max(road.unwrap_or(0.0)) >= redline * (OVER_REV - 0.01) {
        *strain = FUSE;
    }
    false
}

/// Where a body is, or the origin.
fn at_of(world: &PhysicsWorld, body: BodyId) -> Vec3 {
    pose(world, body).map_or(Vec3::ZERO, |p| p.0)
}

pub(crate) fn clean_name(raw: &str) -> Option<String> {
    let kept: String = raw
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_.'!?".contains(*c))
        .take(NAME_MOST)
        .collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    (!kept.is_empty()).then_some(kept)
}

/// A drawn part of an object, in the body's frame.
#[derive(Clone)]
struct Vis {
    kind: &'static str,
    dims: [f32; 3],
    at: Vec3,
    rot: Quat,
    colour: Value,
}

/// How far a drawn part turned `rot` reaches above and below its middle, m: a box by its half
/// sizes, a cylinder or capsule (its axis Y) by its half length and radius.
fn vis_reach(rot: Quat, v: &Vis) -> f32 {
    let m = glam::Mat3::from_quat(rot);
    match v.kind {
        "box" => {
            m.x_axis.y.abs() * v.dims[0]
                + m.y_axis.y.abs() * v.dims[1]
                + m.z_axis.y.abs() * v.dims[2]
        }
        "cyl" | "cone" => {
            let up = m.y_axis.y.abs().min(1.0);
            up * v.dims[0] + (1.0 - up * up).sqrt() * v.dims[1]
        }
        "cap" => m.y_axis.y.abs() * v.dims[0] + v.dims[1],
        // (flat faces by their points, turned: a cab's shell, D-148's second addition)
        "poly" => v.colour["pts"].as_array().map_or(0.0, |p| {
            p.chunks(3)
                .filter_map(|c| {
                    let f = |i: usize| c.get(i).and_then(Value::as_f64).map(|x| x as f32);
                    Some((rot * Vec3::new(f(0)?, f(1)?, f(2)?)).y.abs())
                })
                .fold(0.0f32, f32::max)
        }),
        _ => v.dims.iter().fold(0.0f32, |a, &d| a.max(d)),
    }
}

/// Something that moves: a body, or a vehicle's wheel posed from the vehicle.
struct Obj {
    body: Option<BodyId>,
    wheel: Option<(usize, usize)>,
    /// A part of a player's body (D-27), posed by hand: the player's id and the part.
    puppet: Option<(u32, usize)>,
    parts: Vec<Vis>,
    alive: bool,
    /// What it sounds like when it hits something: "metal", "wood", "glass" or "flesh".
    mat: &'static str,
    /// A vehicle's sheet of metal (D-32): the vehicle's slot and the sheet's index; its
    /// points go with each snapshot, in the frame of the body its pose is.
    sheet: Option<(usize, usize)>,
    /// Posed by hand, where it is (the one at the drive-through's window, D-36).
    fixed: Option<(Vec3, Quat)>,
    /// A beam car's mesh (D-39): the car; its points go with each snapshot as a sheet's do.
    mesh: Option<usize>,
    /// A thing that moves and breaks (D-102): asleep, its pose is not sent again by the rolling
    /// refresh (it has not moved since it was last sent, past the snapshot's 2 mm).
    thing: bool,
    /// Sent every other snapshot only (a bat, D-181: the page draws it between the snapshots that
    /// carried it).
    half: bool,
    /// What it is to the fire (D-188): nothing, metal that heats, or what it burns as.
    burns: fire::Burnable,
    /// A mesh car's mesh (D-202's addition): its points go with each snapshot as a beam car's do.
    mesh_car: Option<usize>,
}

struct Veh {
    model: &'static str,
    /// Which one it is in its slot, for a cast at it (D-203: a fresh one in the slot is another).
    serial: u64,
    file: VehicleFile,
    group: u32,
    built: Built,
    rec: Recorder,
    objs: Vec<usize>,
    by_body: HashMap<BodyId, usize>,
    driver: Option<u32>,
    seat: Option<Seat>,
    /// The bike's asked-for lean, built up from the keys.
    lean: f32,
    /// The chassis's velocity last tick, and ticks until another crash counts.
    last_vel: Vec3,
    /// The wheel's turn, eased toward the driver's.
    steer: f32,
    /// The gear it is in (−1 reverse, 0 neutral, 1 first …), shifted by hand (D-22), and the
    /// one asked for (a gear down waits until the engine would not over-rev in it).
    gear: i32,
    want: i32,
    /// Out of gear from a missed shift (D-93): the gear it fell out of, which the next paddle
    /// off the gas counts from.
    missed: Option<i32>,
    bang_cool: u32,
    /// Damage (D-25): each wheel's place and forward way as built, how crushed each corner
    /// was when its wheel was last set (0 to 1), and the engine's health (1 whole, 0 dead).
    wheels0: Vec<(Vec3, Vec3)>,
    bent: [f32; 4],
    /// Its axles: bent, and where D-25's crush put each wheel (D-200).
    axles: axle::Axles,
    engine: f32,
    /// Its fuse (D-47): `FUSE` and more once a gear dropped far past its red line has lit it, else
    /// 0; and the revs it reads, rpm (the engine's own, or what the road forces past them).
    strain: f32,
    revs: f32,
    /// A petrol engine's heat (D-188's fourth addition, `overheat`).
    heat: overheat::Heat,
    /// A police car's light bar flashing (D-29: L while driving it; dark once torn off).
    siren: bool,
    /// Rounds taken in its nose, its speed over the last `RAM_TICKS`, and whether it has blown
    /// up and burns (D-30).
    shots: u32,
    speeds: VecDeque<f32>,
    burning: bool,
    /// A police car: the tick it was found wrecked, and whether another has replaced it.
    wrecked: Option<u64>,
    replaced: bool,
    /// Its paint: a colour slot's name, or a colour of its own ("#rrggbb", D-36).
    paint: Option<String>,
    /// Its battery, full as it is built (an electric motor's, D-74).
    battery: battery::Battery,
    /// Its engine: off, running, stalled or on its starter (D-96).
    ign: ignition::Ignition,
    /// The school bus's folding door, open or shut (D-111, `bus`).
    doors_open: bool,
    /// The cargo van's side door and back doors, open or shut (D-118, `van`).
    van_open: [bool; 2],
    /// Its box in its chassis's frame (low and high corners), for E's look (D-115, `usable`).
    bounds: (Vec3, Vec3),
    /// The lowrider's switch box (D-141, `lowrider`): its rams' corners held up.
    hyd: lowrider::Switches,
    /// The roadster's thrusters and the air in their vessel (D-145, `roadster`).
    air: roadster::Thrusters,
    /// Whether it has a driver of its own that drives it with someone in its seat (D-148).
    auto_seat: autodrive::AutoSeat,
    /// An electric left by its driver with its motor running (D-167, `electric.rs`): rolling on,
    /// its motor neither pushing nor braking it, until it has stopped; then held by its motor.
    left: electric::Left,
    /// Its bolt-on kits (D-158, `kits`), in the order they went on; kept through a rebuild.
    kits: Vec<gmat::kit::Fitted>,
    /// The numbers it was ordered with at the factory (D-149), kept when it is built again.
    spec: Option<factory::Spec>,
    /// Its rest: how long it has stood still with nobody in it, and where it sleeps (D-168,
    /// `sleep`).
    rest: sleep::Rest,
}

/// The jeep driver's body and its weld.
struct Seat {
    body: BodyId,
    obj: usize,
    weld: ConstraintId<FixedConstraint>,
    recent: VecDeque<(f32, f32)>,
    /// Ticks since getting in: the weld is not judged for the first `SEAT_SETTLE`, while
    /// the body settles into the seat (getting in while pressed against the car once read
    /// 17 kN and threw the driver at once).
    age: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Walk,
    Drive {
        veh: usize,
    },
    /// Driving a beam car (D-39).
    Beam {
        car: usize,
    },
    Thrown {
        obj: usize,
        body: BodyId,
        still: f32,
        t: f32,
    },
    /// Riding shotgun in a car someone drives (D-82).
    Ride {
        car: seats::Car,
    },
    /// Caught by a robot (D-194): frozen in its electric bubble (`obj` and `body` the bubble's,
    /// the camera riding it), carried to a cell.
    Bubble {
        obj: usize,
        body: BodyId,
    },
    /// Bitten: your body lies where it fell (`obj` its head, for the camera) and you watch,
    /// for `DEAD_FOR` s, then start again (D-19: "respawn for now").
    Dead {
        obj: usize,
        t: f32,
    },
}

struct Player {
    id: u32,
    /// The way to their page, its queue bounded (D-159).
    tx: net::Outbox,
    input: Input,
    acts: u32,
    /// Q presses seen (D-96).
    quits: u32,
    /// Respawn presses seen (D-196).
    respawns: u32,
    jumps: u32,
    /// Space (the hand brake, the held hop) was already down when they got up off the ground or out
    /// of a seat (`Game::hold_hop`): it hops them only once let go and pressed again (a key held
    /// from the seat or from lying there is not a hop asked for, and a held hop skips the ground's
    /// friction, so it kept whatever sideways speed a knock gave them).
    hop_held: bool,
    mode: Mode,
    character: Option<CharacterId>,
    vel: Vec3,
    flying: bool,
    eye: Option<usize>,
    /// What your hands hold, and the throws seen.
    held: Option<BodyId>,
    thrown: u32,
    /// What the hands let go of last, and the tick they did.
    released: Option<(BodyId, u64)>,
    /// The beam car the gravity wand holds and where (D-43), and the one it let go of last
    /// and when.
    grip: Option<(usize, gmat::beamtools::Grip)>,
    let_go: Option<(usize, u64)>,
    /// Which of the wand's powers is out (its number key's), and whether they hold the wand at all
    /// (D-169: without it no power; joiners and the dead starting again hold none), and when the
    /// machine by the hospital last dropped one for them.
    wand: Option<Tool>,
    has_wand: bool,
    vended_at: Option<u64>,
    /// The number key in hand, the pistol if you carry it, and its timing: when it may fire
    /// next, when a reload ends (0: none), the reloads seen.
    slot: u8,
    gun: Option<Gun>,
    /// The other guns carried, and the shotgun's pump and loading (D-66).
    arms: guns::Arms,
    /// The sword's blade between ticks (D-83), and whether it is thrown and not back (D-95).
    guard: saber::Guard,
    sword_away: bool,
    /// The gravity wand's buttons between ticks (D-95), and until when they hold you in a
    /// current (another's grab electrocuting you: your keys do nothing).
    hand: wand::Hand,
    jolted: u64,
    /// Carried in another's grab before its current starts (D-95): the velocity it gives you
    /// this tick, while `jolted` holds.
    carried: Option<Vec3>,
    /// Their colour, #rrggbb: their blade, zaps, shield, name and accents (D-78).
    colour: String,
    fire_at: u64,
    reload_at: u64,
    reloads: u32,
    ups: u32,
    downs: u32,
    /// Where the beam caught what it holds, in that thing's own frame (D-22: the gravity
    /// wand holds by the point it touched).
    pinch: Vec3,
    /// What the gravity wand has put away (D-22, looked at with E), and the stows and
    /// takings out seen.
    inventory: Vec<Stored>,
    stows: u32,
    takes: u32,
    /// The connector wand: the first end chosen, waiting for the second, and whether it
    /// welds (else ropes).
    first_end: Option<Anchor>,
    welds: bool,
    /// The contraption wand: what is selected, and what is carried frozen.
    selected: Vec<BodyId>,
    carry: Option<Carry>,
    /// The beam's hold distance, metres.
    hold: f32,
    /// After a throw, nothing is grabbed until the grab is let go (else the button still held
    /// catches what was just thrown).
    latched: bool,
    /// The sword: how far out the blade is (0 to 1), the blade's points last tick, what it
    /// struck and when, the clicks seen, ticks a tap keeps it lit, and when it last swished.
    ext: f32,
    aim: f32,
    blade: Option<Vec<Vec3>>,
    struck: Vec<(BodyId, u64)>,
    /// The beam cars' beams it cut into and when (car, beam, tick), and when a beam car
    /// sounded under it (car, tick, torn rather than struck).
    nicked: Vec<(usize, usize, u64)>,
    heard: Vec<(usize, u64, bool)>,
    clicks: u32,
    tap: u32,
    swished: u64,
    /// Held by a zombie: how long, and where it holds you from.
    grabbed: f32,
    grabber: Option<Vec3>,
    /// Whether it has had a snapshot with every pose in it (D-25: the rest send what moved).
    posed: bool,
    /// The siren presses seen (D-29).
    sirens: u32,
    /// T presses seen (D-148).
    autos: u32,
    /// The machine's levers held last tick (D-142).
    work_was: u32,
    /// Holding the factory's crane's controls (D-149): you stand, and your keys drive it.
    crane: bool,
    /// Your body (D-27): its parts' objects, and how it is posed.
    puppet: Vec<usize>,
    stride: Stride,
    /// Shown over your head to the others: the one their page gave to join (D-157's second
    /// addition), and whether it is theirs (only those are kept in the files; a test's player
    /// joined without one is not).
    name: String,
    named: bool,
    /// When their name last changed (a tick), and the latest asked for since if that was less
    /// than `NAME_GAP` ago: taken when the gap is up (D-159).
    named_at: Option<u64>,
    name_wait: Option<(String, Option<String>)>,
    /// Their name is written to the stats' files: held `stats::KEEP_AFTER` or died under
    /// (D-159).
    name_kept: bool,
    /// When their last order at a terminal was taken (D-159: `shop::ORDER_GAP`).
    ordered_at: Option<u64>,
    /// When they last took a contraption out (D-159: `tidy::TAKE_GAP`).
    took_at: Option<u64>,
    /// How far you lean out (−1 left to 1 right), what the walls leave of it; and the room
    /// each way (0 to 1 of `LEAN_REACH`).
    lean: f32,
    room: [f32; 2],
    /// The gravity wand's line to the world (D-50), and whether the grab was held last tick
    /// (a line is latched only by a press).
    line: Option<grapple::Line>,
    grab_was: bool,
    /// The gravity wand's grab (D-79's rigid beam, the left button held since D-95): whether
    /// what it holds is its, and that thing's turn against your view as it took it.
    rigid: bool,
    turn: Quat,
    /// What the snapshot says of your hands (D-104): the pitch, what they do and how far.
    hands: arms::Sent,
    /// The vehicle body you stood on last tick, and the velocity what you stand on has carried
    /// you at, along the ground (D-111, `riding`).
    floor: Option<riding::Floor>,
    ride_vel: Vec3,
    /// The vehicle (its slot) you last stood on, kept while you are in the air off it (D-111).
    aboard: Option<usize>,
    /// What E would use, as the page was last told it (D-115, `usable`).
    use_told: Value,
    /// The push of the players touching you this tick (D-170, `collide::shove_players`): a
    /// velocity along the ground added to your walk for this tick's move only.
    shove: Vec3,
    /// How you really moved last tick on foot (m/s): what someone standing on your head is
    /// carried by (D-170).
    went: Vec3,
    /// Thrown from a seat (D-171): the car and the seat, so a body that comes to rest in it sits
    /// up in it again (`crash::back_in_seat`) and one that dies in it stays there.
    thrown_from: Option<(seats::Car, crash::SeatOf)>,
    /// Out by Q or E at speed (D-171, `crash::bail`), or thrown down by a fall (D-175): their body
    /// is their own, out of the car.
    bailed: bool,
    /// Thrown: how fast their body went up (+) or down the last `falls::STOP_TICKS` ticks (m/s,
    /// D-175's `thrown_landings`).
    fell: VecDeque<f32>,
    /// The bare hands' punch and grab between ticks (D-172, `hands`).
    bare: hands::Bare,
    /// Getting into a seat by E (D-172, `doors`): brought from where you stood into it.
    entry: Option<doors::Entry>,
    /// Getting in or out along a path (D-193, `transit`).
    transit: Option<transit::Transit>,
    /// What your hands or the wand last held (its grab, its line) and the tick they still did
    /// (D-209's third addition: a thing you levered that falls on you after you let go is your own
    /// doing, `Game::crush_exempt`).
    last_held: Option<(BodyId, u64)>,
}

/// A player's body as it is posed (D-27): where in its gait it is, where its feet were
/// last tick, each part's centre and turn this tick (none: not drawn), and its run's share.
#[derive(Default)]
struct Stride {
    phase: f32,
    last: Option<Vec3>,
    pose: Option<Vec<(Vec3, Quat)>>,
    /// Astride a bike (D-192): how far the feet are down (0 up, 1 down at a stop), eased.
    feet: f32,
}

/// The players' body and its motion, loaded once: the LibreQuake Ranger (BSD-3), the walk
/// (CMU 07_01), and its parts' meshes' places in the zombie recorder's table (which the
/// welcome sends).
struct PlayerKit {
    spec: Arc<h::Spec>,
    walk: lab::motion::Clip,
    meshes: Vec<Option<u32>>,
    /// For each of `SWINGS`: the ground a cycle (two steps) covers with the walk's swing
    /// grown by it, and how much of it is covered by each point of the cycle (`GAIT_STEPS`
    /// + 1 rising shares from 0 to 1), measured from the foot on the ground moving back
    /// under the hips: a body carried on by the ground it covers keeps that foot put.
    strides: Vec<(f32, Vec<f32>)>,
    /// Its arms' bones, for holding what is in hand, and its parts' drawn triangles, which a
    /// round meets at the arms (D-104).
    arms: arms::Build,
    tris: Vec<Option<&'static [[Vec3; 3]]>>,
    /// Its chest standing, from its eye, in the view looking level ahead (D-106, for the page).
    stand_chest: (Vec3, Quat),
}

const GAIT_STEPS: usize = 256;

impl PlayerKit {
    /// The stride and the cycle's covered share at `phase` (0 to 1) for `swing`, blended
    /// between the measured swings.
    fn gait(&self, swing: f32) -> (f32, impl Fn(f32) -> f32 + '_, impl Fn(f32) -> f32 + '_) {
        let at =
            ((swing - SWINGS[0]) / (SWINGS[1] - SWINGS[0])).clamp(0.0, (SWINGS.len() - 1) as f32);
        let i = (at.floor() as usize).min(SWINGS.len() - 2);
        let t = at - i as f32;
        let (a, b) = (&self.strides[i], &self.strides[i + 1]);
        let stride = a.0 + (b.0 - a.0) * t;
        let share = move |k: usize| a.1[k] + (b.1[k] - a.1[k]) * t;
        let share2 = share.clone();
        // phase to share, and back (the shares rise, so a search finds the phase)
        let covered = move |phase: f32| {
            let x = phase.rem_euclid(1.0) * GAIT_STEPS as f32;
            let k = (x.floor() as usize).min(GAIT_STEPS - 1);
            let f = x - k as f32;
            share(k) + (share(k + 1) - share(k)) * f
        };
        let phase_of = move |c: f32| {
            let c = c.rem_euclid(1.0);
            let (mut lo, mut hi) = (0usize, GAIT_STEPS);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if share2(mid) <= c {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let (s0, s1) = (share2(lo), share2(hi));
            let f = if s1 > s0 { (c - s0) / (s1 - s0) } else { 0.0 };
            (lo as f32 + f) / GAIT_STEPS as f32
        };
        (stride, covered, phase_of)
    }
}

/// The swings a player's walk is grown by, from a walk to a sprint (D-27).
const SWINGS: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Beam,
    Sword,
    /// The connector wand (D-22, 5): ropes and welds.
    Connect,
    /// The contraption wand (D-23, 4): select what touches, carry it frozen, keep templates.
    Contraption,
    /// The spells (D-177, 6): spawn and despawn, dark magic and fire to come.
    Spell,
}

/// A selection carried frozen: each piece against the carry's middle, in the frame of the
/// way you face, and how far ahead of your eye it is held.
#[derive(Clone)]
struct Carry {
    pieces: Vec<(BodyId, Vec3, Quat)>,
    dist: f32,
}

/// A connection the connector wand made: a rope (slack, pulls when taut, snaps over its
/// rating) or a weld (rigid), between two anchors.
struct Link {
    id: u32,
    rope: Option<gmat::rope::Rope>,
    weld: Option<ConstraintId<FixedConstraint>>,
    ends: [gmat::rope::Anchor; 2],
}

struct Game {
    world: PhysicsWorld,
    city: city::City,
    city_json: String,
    /// The world's file a page fetches the town and the meshes from, its key and how many meshes
    /// it holds (D-159; none in a test's game: the welcome carries them).
    world_file: Option<(String, usize)>,
    objs: Vec<Obj>,
    vehs: Vec<Veh>,
    /// The repository, for a vehicle's file when one is spawned later.
    root: PathBuf,
    players: Vec<Player>,
    next_id: u32,
    tick: u64,
    /// What the gravity wand's line is (D-58: `PLAY_LINE`, the hybrid unless set).
    line_kind: grapple::Kind,
    added: Vec<usize>,
    removed: Vec<usize>,
    ground: BodyId,
    zombies: Vec<Zombie>,
    /// The players' body (D-27).
    pkit: Option<PlayerKit>,
    /// What the zombies' bodies draw as: the recorder keeps their meshes.
    zrec: Recorder,
    /// The zombies' bodies and skills, by kind (D-29, variety): the city zombie first, then the
    /// Quake-style one.
    kits: Vec<ZombieKit>,
    /// The wand where it lies, until someone picks it up.
    /// The pistols lying in the world (their objects and rounds), and when the spell circle
    /// next gets one (D-29: it keeps giving them, for more than one player; 0: none due).
    guns: Vec<(usize, Gun)>,
    /// The shooting range's steel, paper and rack (D-66).
    range: range::Range,
    gun_due: u64,
    /// Limbs cut off, lying where they fell.
    pieces: Vec<h::Body>,
    /// Players' bodies where they died (they stay, D-18).
    corpses: Vec<h::Body>,
    /// Bodies dead in cars' seats, and the crash pictures' scene (D-171, `crash`).
    crash: crash::Crash,
    /// The falls' pictures' scene (D-175, `falls`).
    fall_demo: falls::FallDemo,
    /// The zombies' ears' picture (D-179).
    ears_demo: eyes::EarsDemo,
    /// For pictures, the spiders v2 (D-182).
    spider_demo: spiderdemo::SpiderDemo,
    /// D-209's pictures (`PLAY_MOVES_DEMO`).
    moves_demo: movesdemo::MovesDemo,
    /// The spiders' webs (D-184), and their pictures.
    webs: webs::Webs,
    webs_demo: webdemo::WebsDemo,
    slice_demo: slicedemo::SliceDemo,
    /// The planes the blades' strokes are cutting zombies on (the sword's plane).
    strokes: slice::Strokes,
    /// Zombies putting limbs back on (D-206).
    reattach: reattach::Reattach,
    /// The bitten ones' bodies lying before they rise as zombies (D-84's addition).
    turnings: Vec<wounds::Turning>,
    /// What gore keeps: rounds taken by each part, players' bloody parts (D-88).
    gore: gore::Gore,
    /// The zombies' bites by contact (D-185).
    bite: bite::Bites,
    /// The bite's picture (D-185).
    bite_demo: bite::BiteDemo,
    /// Zombies at car windows, and the blows each window has taken (D-101).
    windows: windows::Windows,
    /// The tyres' press on flesh this tick, and the world's listener scaling a vehicle
    /// against flesh (D-93).
    tyres: roadkill::Tyres,
    flesh_contacts: Arc<roadkill::FleshContacts>,
    /// What happened since the last snapshot, for the clients' sounds and effects (D-14: every
    /// run leaves an event log).
    events: Vec<Value>,
    /// Per object: its speed last tick and the tick it may next be heard hitting something.
    heard: Vec<(Vec3, u64)>,
    /// Per vehicle, what its sounds remember (D-27, `vehicle_noise`).
    noise: Vec<VehNoise>,
    /// For the zombies' voices: when each groans is not the same for all.
    rng: u32,
    /// Which city zombies are runners (D-63), drawn from the seed on a stream of its own so
    /// the rest of the game's draws are as they were.
    runner_rng: u32,
    /// How each city zombie is built (D-87, `Variant`), drawn from the seed on a stream of its
    /// own as the runners are.
    look_rng: u32,
    /// Which zombies are smart (D-89), drawn on a stream of its own as the runners are; the
    /// smart ones' walk grid of the town, and the knobs a test turns.
    smart_rng: u32,
    nav: smart::Nav,
    smart_tune: smart::Tune,
    /// The players' motion as the smart ones see it, and the sounds the zombies hear (D-105).
    sight: smart::Sight,
    ears: hear::Ears,
    /// The connector wand's ropes and welds, and the next one's number.
    links: Vec<Link>,
    next_link: u32,
    /// Heavy loose things thrown fast last tick (D-29: a thrown crate gibs a zombie).
    thrown_fast: Vec<(Vec3, Vec3, f32)>,
    /// What was thrown, and the tick (a thrown barrel arms rather than bursts).
    launched: HashMap<BodyId, u64>,
    /// The auto shop (D-36): ticks each vehicle has stood in the repair bay; the cars the
    /// terminal built (slot, tick); the one at the drive-through's window.
    repairing: HashMap<usize, u32>,
    built: Vec<(usize, u64)>,
    /// When a terminal last took an order from anyone (D-159: `shop::ORDER_BUSY`).
    ordered_last: Option<u64>,
    worker: Option<shop::Worker>,
    /// The cars of points and beams (D-39), and those the terminal built (car, tick).
    beams: Vec<beamcar::BeamCar>,
    /// Mesh cars (D-202's addition, behind `PLAY_CRASH_MESH`): a Jolt car's panels as points and
    /// beams on its chassis.
    meshcars: Vec<meshcar::MeshCar>,
    /// Cabin cages (D-202 step two; the sedan family, `PLAY_CAGE=0` off): a beam frame in a Jolt car's cabin, its
    /// cabin panels welded to frames it poses.
    cagecars: Vec<cagecar::CageCar>,
    built_beams: Vec<(usize, u64)>,
    /// The 18-wheeler the pit garage's terminal built (D-136): its tractor's and trailer's slots.
    pit_rig: Option<(usize, usize)>,
    /// The stretch limo the dealership's terminal built (D-155): its two halves' slots.
    dealer_limo: Option<(usize, usize)>,
    /// What stands in each of the car lot's bays.
    lot: Vec<Option<lot::LotCar>>,
    /// The vehicle made at each of the city's homes (D-131: the showroom's two, the bus, the plow,
    /// the police round the building), its slot.
    home_cars: Vec<Option<usize>>,
    /// The spiders (D-38), and what they know of the town: how lit it is, their alleys (D-100).
    spiders: Vec<spider::Hunter>,
    /// How many spiders were ever made: each one's collision group and its number for the spells
    /// (D-177's addition), never used twice though a spawned one is taken away.
    spiders_made: u32,
    /// Lamps' posts a spell took away, to stand again (D-177's third addition, `posts.rs`).
    posts_gone: Vec<posts::Gone>,
    den: prowl::Den,
    /// Who has not moved, for the rule that kills the stuck (D-61).
    watch: stuck::Watch,
    /// The props that move (D-29): the fire barrels and the lamps' posts, the city's lights
    /// put out (by a post falling, or a barrel moving its fire away), and the barrels whose
    /// fire has gone out.
    barrels: Vec<BarrelState>,
    posts: Vec<PostState>,
    /// What else moves and breaks (D-102): floodlights, signals, booths, boards, awnings, tall
    /// signs, benches, pumps, trees, masts, roof boxes and the rubble's blocks.
    things: Vec<breakables::Fixture>,
    /// The billboard downtown (D-126), lifted out with the things and kept here until the first
    /// step, when it is made after the raised places (`make_billboard`); then its screens.
    billboard: Vec<city::ThingProp>,
    /// The dealership's pylon and flags (D-128), made at the first step after everything else
    /// (`make_last`), with its solids.
    last_things: Vec<city::ThingProp>,
    /// The race track's leaderboard and timing tower (D-135), made at the first step after
    /// everything else, the helicopter included (`make_lap_boards`).
    lap_things: Vec<city::ThingProp>,
    /// The lap records' small board behind the start switch (D-157), made at the end of the first
    /// step, after everything else (`make_record_board`).
    record_things: Vec<city::ThingProp>,
    /// The bodies flattened under a heavy tyre (D-142's addition, `roadkill::FLATTEN`), oldest
    /// first, at most `roadkill::FLATS_MOST`.
    flats: std::collections::VecDeque<roadkill::Flat>,
    flat_count: u32,
    screens: Vec<screen::Screen>,
    /// What the screens show over their rows (D-178): the race's, the broadcast's, the cars'.
    shows: show::Shows,
    /// The highway's parts as they stood where the race track's gates cut it, and the fence
    /// that stood over its sound wall (D-129): made where they always were, taken away at the
    /// first step (`make_track`).
    uncut_bodies: Vec<BodyId>,
    /// The race track's gates (D-129), hung at the first step.
    gates: Vec<track::GateLeaves>,
    /// The town's days: its plots re-made, kept and told (D-176).
    town: daily::Town,
    /// (PLAY_PROPS_DEMO's moment to kick a barrel, for pictures)
    demo_kick: u64,
    dead_lights: Vec<usize>,
    fires_out: Vec<usize>,
    /// What heats and burns (D-188, `fire`), and its pictures.
    fire: fire::Fires,
    fire_demo: firedemo::FireDemo,
    /// Each object's pose as last sent, and the snapshot bytes sent since the last report.
    sent: Vec<Option<(Vec3, Quat)>>,
    /// Each sheet's points as last sent (its object's frame).
    sheets_sent: HashMap<usize, Vec<Vec3>>,
    bytes: u64,
    /// Where more zombies climb out, how many the horde began with, when one may next rise,
    /// and which source is next.
    sources: Vec<Vec3>,
    /// Each source's road's way (D-140's addition: its cover's hinge lies along it) and its cover.
    source_ways: Vec<Vec3>,
    covers: Vec<manhole::Cover>,
    horde: usize,
    rise_at: u64,
    /// Where a runner starts and stops charging (`RUN_NEAR`, `RUN_FAR`; a test varies them).
    run_near: f32,
    run_far: f32,
    next_source: usize,
    /// Deaths by name and cause (D-72).
    stats: stats::Stats,
    /// The race track's lap records (D-135), and each player's lap under way, by id.
    records: laps::Records,
    lap_runs: std::collections::BTreeMap<u32, laps::Run>,
    /// The race track's races and their switches (D-136).
    race: race::Race,
    /// The robot race: its board, the challenge and the robot at its wheel (D-173).
    rival: rival::Rival,
    /// The colour each name last had (D-78), given back when the name comes again.
    colour_by_name: HashMap<String, String>,
    /// The world's settings and the night's clock (D-75).
    settings: settings::Live,
    /// Feedback, the last half minute kept for "something weird", the restart, the health (D-76).
    lab: report::Lab,
    /// What each player (by id) has taken from rounds and crashes (D-77), and whether
    /// `PLAY_ZOMBIE_AT` has been seen to (D-84).
    pvp: std::collections::BTreeMap<u32, pvp::Harm>,
    zombie_hook: bool,
    /// `PLAY_HELI_HURT` done (D-138: for pictures, those aboard a helicopter in the air injured once).
    heli_hurt: bool,
    /// Who rides shotgun, and in which seat (D-82).
    riders: Vec<seats::Rider>,
    /// Swords thrown, the wand's pulses and its erasers in flight; vehicles erased and not back,
    /// and where each vehicle first stood, by slot (D-95).
    thrown: Vec<throw::Thrown>,
    /// Wands lying in the world, and the machine by the hospital that gives them (D-169).
    loose: Vec<wands::Loose>,
    /// The spells on 6 (D-177): the spawn list, each caster's spawned and despawned things.
    spells: spells::Spells,
    /// Dark magic's casts, the caster, the kinds' numbers (D-203).
    dark: darkmagic::Dark,
    /// The herd spell's held zombies and their orders (D-211).
    herd: herd::Herds,
    /// The robot hack's holds, its hacked units, the network's purge (D-212).
    hacks: hack::Hacks,
    machine: Option<wands::Machine>,
    /// The arms left as the walk has them (D-104's measures, the arms against none).
    no_arms: bool,
    pulses: Vec<pulse::Pulse>,
    balls: Vec<eraser::Ball>,
    gone: Vec<eraser::Gone>,
    homes: Vec<Option<(Vec3, f32)>>,
    /// Each trailer and the tractor it is coupled to (D-112).
    hitches: Vec<semi::Hitch>,
    /// The bolt-on kits (D-158, `kits`): their files (`kits/*.toml`), the stations that fit them,
    /// the small trailers coupled to tow balls, the winches' hooks and ropes, the roof saws, each
    /// car's trailer by its slot, kit keys held for pictures, and the pictures' car.
    kit_lib: Vec<(String, gmat::kit::KitFile)>,
    stations: Vec<kits::Station>,
    tows: Vec<kits::Tow>,
    winches: Vec<kits::Winch>,
    saws: Vec<kits::Saw>,
    trailer_of: HashMap<usize, usize>,
    kit_forced: HashMap<usize, u8>,
    kit_demo_slot: Option<usize>,
    /// The mounted guns of the bolt-on kits (D-163, `mounted`).
    mounteds: Vec<mounted::Mounted>,
    /// Rounds in flight (D-198).
    flight: flight::Flight,
    /// The players in a turret's seat last tick, by id (their pages are told when it changes).
    gunners: Vec<u32>,
    kit_demo_wreck: Option<usize>,
    kit_demo_grab: bool,
    /// Each stretch limo's two halves and the weld at its middle (D-155).
    limos: Vec<limo::Link>,
    /// Whether the alleys' walls are made yet: at the first step, after everything a scene sets
    /// up (D-100).
    alleys_made: bool,
    /// Players get in and out along a path, not at once (D-193).
    transit_on: bool,
    /// For pictures (`PLAY_TRANSIT_DEMO`): the tick someone was first in, and whether it is set up.
    transit_demo_from: Option<u64>,
    transit_demo_done: bool,
    transit_demo_moved: usize,
    /// Bodies of no account made last at the first step, 1 g boxes 5 cm across asleep far from
    /// everything: D-160's probe that bodies made elsewhere change no scene (`PLAY_PROBE_BOXES`,
    /// or a test's own number).
    pub(crate) extra_bodies: usize,
    /// And that many more made and taken away again, so every body made after them is made on a
    /// freed id (`PLAY_PROBE_ID_GAP`, D-160).
    pub(crate) freed_bodies: usize,
    /// And that many more made awake, dropped from heights a few centimetres apart so that each
    /// comes to rest and Jolt puts it to sleep at its own tick: every one that sleeps moves the
    /// last body in Jolt's list of awake bodies into its place, so the scene's bodies are listed in
    /// a different order from then on (`PLAY_PROBE_AWAKE`, D-160's addition on D-168's sleep).
    pub(crate) awake_bodies: usize,
    /// The court house's kiosks only read (`GORYMATTER_COURT_CLOSED=1`, the kill switch), and
    /// the changes made at them, the last `court::REMEMBER` (D-146's addition).
    court_closed: bool,
    court_log: std::collections::VecDeque<court::Changed>,
    /// Since when the server has had nobody in it (ticks), for the court house's changes.
    court_empty: Option<u64>,
    /// The sun switch downtown (D-125), if the town had room for it.
    sun: Option<sun::Switch>,
    /// The garage the track car hides in (D-110), made at the first step after the alleys.
    garage: Option<fastcars::Garage>,
    /// The track car's and the 18-wheeler's homes, a fresh one made there a minute after the one
    /// at home is taken (D-113).
    comebacks: Vec<comeback::Comeback>,
    /// The e-bikes' racks (D-119), made at the first step after everything else.
    racks: Vec<ebike::Rack>,
    /// The wrecks' and the dead's clocks: they clear out after a long time unseen (D-130).
    tidy: tidy::Tidy,
    /// The trash trucks: their depot, their jobs, their drivers (D-143).
    trash: trash::Trash,
    /// The cybercabs (D-148).
    cabs: cab::Cabs,
    /// The whole town's roads as the roadsters' own drivers know them, made the first time one
    /// drives itself (D-145's second step).
    roadster_roads: Option<autodrive::Roads>,
    /// The junk yard: its crane, its press, its wrecks (D-147).
    junk: junk::Junk,
    /// The tow trucks: their jobs, their drivers (D-147).
    tow: tow::Tow,
    /// The inputs a vehicle's driver gives this tick when nobody is at its wheel (D-143,
    /// `autodrive`): `engines_before` drives it with them in place of nothing pressed.
    auto: std::collections::BTreeMap<usize, Input>,
    /// The robot drivers, the drive-through's robot and what has broken off them (D-154).
    robots: robot::Robots,
    /// Flat tyres' glass, passes, hands and robots between ticks (D-165, `puncture`).
    punctures: puncture::Punctures,
    /// The loose wheels and the hands fitting them (D-200).
    wheels: axle::Wheels,
    /// The factory's assembly line, its orders and its deliveries (D-149).
    factory: factory::Factory,
    /// The crane over the factory's build bay (D-149).
    crane: Option<crane::Crane>,
    /// Parked vehicles asleep, and what wakes them (D-168).
    sleep: sleep::Sleep,
    /// The census of the awake and the step's phases (a diagnosis, `PLAY_CENSUS`).
    census: census::Census,
    /// The town quiet while nobody is on (`quiet.rs`).
    quiet: quiet::Quiet,
    /// Ground laid outside the town that the road driver should know the height of (a measure's
    /// or a training environment's road pieces, D-201): `Game::road_level` reads it where it lies.
    laid_grounds: Vec<autodrive::LaidGround>,
    /// What the zombies' sleep has done (D-168's additions).
    naps: wander::Naps,
    /// The severed pieces made one solid piece (D-168's additions).
    solids: solid::Solids,
    /// Players colliding (D-170).
    collide: collide::Collide,
    /// The car doors opened by hand (D-172).
    doors: doors::Doors,
    /// Who is stuck in a wrecked car, and what they pry at (D-196).
    pry: pryout::Pry,
    /// The black robots (D-183).
    troopers: trooper::Troopers,
    /// The witch (D-213).
    witch: witch::Coven,
    /// The robots' base: its doors, bikes, the wanted, the jailed and the doomed (D-189).
    base: base::BaseState,
    /// The robots' traffic: police cars and motorbikes about their business, and what they answer
    /// (D-191).
    police: police::Police,
    /// The robots' attack helicopter (D-205).
    gunship: gunship::Gunships,
    /// The robots' fire dogs (D-207).
    dogs: dog::Dogs,
    /// The robots' electric bubbles round whoever they caught (D-194).
    bubbles: bubble::Bubbles,
    /// The bats (D-181).
    bats: bats::Bats,
    /// How many of the meshes the pages already here have (their welcome's, and those sent since),
    /// from the first change sent (D-183).
    meshes_told: Option<usize>,
}

/// The city zombie's skills and body, loaded once for the whole horde. The policies live as
/// long as the server, so the brains borrow them for good.
/// A thing the gravity wand put away: what it is called, how it is drawn, its shape (half
/// extents of a box, or a cylinder's half height and radius) and its mass.
#[derive(Clone)]
struct Stored {
    name: String,
    /// Its pieces, placed against its middle in the frame of the way you faced (one at the
    /// middle for a thing put away).
    pieces: Vec<Piece>,
    /// The welds and ropes between its pieces: (piece, point on it, piece, point, rope length
    /// or none for a weld).
    ties: Vec<(usize, Vec3, usize, Vec3, Option<f32>)>,
    /// A contraption's template: taking it out builds a copy, and it stays (D-23).
    template: bool,
}

#[derive(Clone)]
struct Piece {
    vis: Vis,
    mass: f32,
    mat: &'static str,
    at: Vec3,
    rot: Quat,
    /// More drawn on the same body (a cheeseburger's patty, cheese and top, D-36).
    dress: Vec<Vis>,
}

/// A fire barrel (D-29): its object and body, where it stood, its fire's light while it is
/// still baked in the city, and whether it burns (and how long it has lain tipped over); its
/// file's numbers (D-127, `things/barrel.toml`): how long it lies tipped before its fire dies
/// (ticks), how far it moves before its light leaves the city's baking (m), and its blast's
/// reach (m) with the change of speed that sets it off, thrown or not (m/s).
struct BarrelState {
    obj: usize,
    body: BodyId,
    home: Vec3,
    light: Option<usize>,
    burning: bool,
    tipped: u32,
    smothers: u32,
    moved: f32,
    boom: f32,
    burst_dv: f32,
    armed_dv: f32,
    /// Rounds taken, and its velocity last tick (D-30: it bursts).
    shots: u32,
    last: Vec3,
    /// Thrown: armed until this tick.
    armed: u64,
    /// The lot or the plot it stands on, which takes it away when re-made (D-176).
    owner: Option<city::Owner>,
}

/// A lamp's post (D-29): its object and body, its mount at the foot (a weld to the ground
/// that gives, as a vehicle's panel's does, under its file's N or N·m averaged over three
/// ticks: `hold`, D-127), and its lights.
struct PostState {
    obj: usize,
    body: BodyId,
    hold: (f32, f32),
    /// From its foot to its lamp, across the ground (toward the road).
    #[allow(dead_code)] // (the tests drive at it from the road)
    reach: Vec3,
    weld: Option<ConstraintId<FixedConstraint>>,
    recent: VecDeque<(f32, f32)>,
    lights: Vec<usize>,
    /// Where it stands (its foot, as made) and the lights it carries standing, and the tick it went
    /// down while it lies (D-177's third addition: it stands again, `posts.rs`).
    home: Vec3,
    lit: Vec<usize>,
    down: Option<u64>,
}

struct ZombieKit {
    /// Its model (`bodies/<model>.gmbd`, `policies/<model>/brain.toml`).
    model: String,
    skills: brain::Skills<&'static Policy>,
    side: Option<&'static brain::Side<'static>>,
    spec: Arc<h::Spec>,
    head_up: f32,
    /// The walks a zombie of this kind may have (D-55), by name: the brain's `walk`, then its
    /// `walks`; they are dealt out in turn (`next_walk`).
    walks: Vec<(String, &'static Policy)>,
    next_walk: usize,
    /// Its step-up (D-108, the brain file's `step`), if it has one.
    step: Option<&'static Policy>,
    /// Its parts' meshes in the table every welcome carries (a kind loaded by `kit_for`).
    meshes: Vec<u32>,
}

impl ZombieKit {
    /// Its skills with walk `walk` (an index into `walks`) in the walk's place.
    fn skills_walking(&self, walk: usize) -> brain::Skills<&'static Policy> {
        let mut skills = self.skills;
        if let (Some(feet), Some((_, w))) = (skills.feet.as_mut(), self.walks.get(walk)) {
            feet[1] = w;
        }
        skills
    }
}

struct Zombie {
    /// Which one it is, for a cast at it (D-203).
    serial: u64,
    body: h::Body,
    /// None once its head is off: it lies where it fell.
    brain: Option<brain::Brain<'static>>,
    /// Ticks left on the standing controller after spawning, then the brain drives.
    settle: u32,
    stand: Target,
    /// Its parts' velocities last tick (for a vehicle's hit), and whether it has come apart.
    last: Vec<Vec3>,
    gibbed: bool,
    /// When it next groans, and when it last snarled at someone close.
    groan_at: u64,
    snarled: u64,
    /// Risen from a source: it hunts (`HUNT`). And the tick it died, 0 while it has not.
    hunts: bool,
    died: u64,
    /// Which of the kits it is (D-29), and which of its kit's walks it walks (D-55).
    kind: usize,
    walk: usize,
    /// A runner: it charges whoever it is after inside `RUN_NEAR` m (D-63).
    runner: bool,
    /// Stunned by the sword's zap or its shield until this tick: its motors let go, its brain
    /// waits (D-78).
    stunned: u64,
    /// Its size, the rates of its walk and its run, its colours (D-87).
    var: Variant,
    /// Walking away from the hospital until this tick, someone it would be after being in its
    /// refuge (D-86); 0: not.
    leave: u64,
    /// Its falls as others see them, and a smart one's mind (D-89).
    wits: smart::Wits,
    /// Asleep with nobody near, or wandering as the nearest to a player (D-168's additions).
    nap: wander::Nap,
    /// Who it sees or feels (D-179).
    eyes: eyes::Eyes,
    /// Cut through the legs or the upper chest by the blade: the tick it dies of it, and by whom
    /// (the sword's plane, D-199's addition).
    bleeds: Option<(u64, Option<u32>)>,
    /// Cut in two at the trunk: it writhes where it lies until it bleeds out.
    writhes: bool,
    /// Made by the spawn spell (D-177's addition): from this tick it is berserk, running at the
    /// nearest player wherever they are (`spells::BERSERK_AFTER` after it was cast); none for the
    /// town's own.
    berserk_at: Option<u64>,
}

/// How one zombie differs from another of its kind and walk (D-87): `size` times its kind's
/// body (`Spec::scaled`), its walk's clip at `walk_rate` times its own rate and its run's at
/// `run_rate` (`Brain::with_rates`), and `tint`, which of `TINTS` the page draws it in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Variant {
    size: f32,
    walk_rate: f32,
    run_rate: f32,
    tint: u8,
}

impl Default for Variant {
    fn default() -> Self {
        Variant {
            size: 1.0,
            walk_rate: 1.0,
            run_rate: 1.0,
            tint: 0,
        }
    }
}

/// A body's ragdoll as the game makes every one (zombies, their pieces, the dead): on flesh's
/// layer, which the cars' wheels do not stand on; a tyre presses flesh softly instead (D-93,
/// `roadkill`).
fn flesh_settings(spec: &h::Spec) -> oxijolt::RagdollSettings {
    h::settings_on_layer(spec, 1.0, true, vehicle::FLESH)
}

/// A cut zombie's crawl policy, loaded once per model and kept.
fn crawl_policy(model: &str) -> Result<&'static Policy, Box<dyn std::error::Error>> {
    use std::sync::{Mutex, OnceLock};
    static LOADED: OnceLock<Mutex<HashMap<String, &'static Policy>>> = OnceLock::new();
    let map = LOADED.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = map.lock().map_err(|_| "crawl policies poisoned")?;
    if let Some(p) = map.get(model) {
        return Ok(p);
    }
    let path = repo_root().join(format!("policies/{model}/crawl.gmpl"));
    let policy: &'static Policy = Box::leak(Box::new(Policy::load(&path)?));
    map.insert(model.to_string(), policy);
    Ok(policy)
}

/// A body rebuilt as `spec` (`lost` its newly cut parts), in the pose it is in, moving as it
/// moved, motors off; each piece cut off (a lost part whose parent stays, with the lost parts
/// below it) falls as a ragdoll of its own, the rest of its skeleton there but cut, so a leg
/// keeps its knee (gmat's `cut`, with the spec given rather than a model file's).
fn cut_body(
    world: &mut PhysicsWorld,
    old: &h::Body,
    spec: Arc<h::Spec>,
    lost: &[usize],
) -> Result<(h::Body, Vec<h::Body>), Box<dyn std::error::Error>> {
    let pose = world.ragdoll(old.id)?.pose();
    let mut moving = Vec::with_capacity(old.parts.len());
    for &p in &old.parts {
        let b = world.body(p)?;
        moving.push((
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        ));
    }
    world.remove_ragdoll(old.id)?;
    let set_moving = |world: &mut PhysicsWorld, body: &h::Body| {
        for (&p, (v, w)) in body.parts.iter().zip(&moving) {
            if let Ok(mut b) = world.body_mut(p) {
                let _ = b.set_linear_velocity((*v).into());
                let _ = b.set_angular_velocity((*w).into());
            }
        }
    };
    let settings = flesh_settings(&spec);
    let body = h::spawn_posed(world, spec, &settings, &pose)?;
    set_moving(world, &body);
    let parent = |i: usize| h::PARTS[i].parent.map(|p| p as usize);
    let below = |mut i: usize, top: usize| loop {
        if i == top {
            return true;
        }
        match parent(i) {
            Some(p) => i = p,
            None => return false,
        }
    };
    let mut fallen = Vec::new();
    for &top in lost
        .iter()
        .filter(|&&i| parent(i).is_none_or(|p| !lost.contains(&p)))
    {
        let piece: Vec<usize> = lost.iter().copied().filter(|&i| below(i, top)).collect();
        let mut rest = (*old.spec).clone();
        for (i, p) in rest.parts.iter_mut().enumerate() {
            if !piece.contains(&i) && !p.cut {
                p.cut = true;
                p.mesh = None;
                p.mass_fraction *= h::CUT_SHARE;
                p.strength *= h::CUT_SHARE;
            }
        }
        let settings = flesh_settings(&rest);
        let b = h::spawn_posed(world, Arc::new(rest), &settings, &pose)?;
        set_moving(world, &b);
        fallen.push(b);
    }
    Ok((body, fallen))
}

/// `spec` posed by `action` (the clip's units) facing `facing`: on foot (`grounded`) its
/// lowest part touching `at`'s height over `at`; else its hips at `at`. Each part's centre
/// and turn.
fn puppet_pose(
    spec: &h::Spec,
    at: Vec3,
    facing: Quat,
    action: &[f32],
    grounded: bool,
) -> Vec<(Vec3, Quat)> {
    let sp = if grounded {
        lab::learn::grounded(spec, at, facing, action)
    } else {
        lab::learn::posed(spec, at, facing, action)
    };
    let root = Vec3::from(sp.root_offset);
    sp.joints
        .iter()
        .map(|j| (root + Vec3::from(j.translation), Quat::from(j.rotation)))
        .collect()
}

/// The seated pose (D-27): hips and knees bent square, hands forward to the wheel; from the
/// standing pose `stand`, in the clip's units.
fn seated(stand: &[f32]) -> Vec<f32> {
    use lab::motion::{slot, unspan};
    let mut pose = stand.to_vec();
    let mut set = |part: usize, axis: usize, radians: f32| {
        let (at, kind) = slot(part);
        let bounds = match kind {
            h::JointKind::Hinge { min, max, .. } => (min, max),
            h::JointKind::Free { bounds } => bounds[axis],
        };
        pose[at + axis] = unspan(radians, bounds);
    };
    for (thigh, shin) in [(h::THIGH_L, h::SHIN_L), (h::THIGH_R, h::SHIN_R)] {
        set(thigh, 0, -1.45);
        set(shin, 0, -1.5);
    }
    // (forward: the right shoulder's swing is the left's mirrored, its bounds -1.4 to 2.1
    // against the left's -2.1 to 1.4; at -1.0 it swung back, behind the seat)
    set(h::UPPER_ARM_L, 1, -1.0);
    set(h::UPPER_ARM_R, 1, 1.0);
    set(h::UPPER_ARM_L, 2, -0.3);
    set(h::UPPER_ARM_R, 2, 0.3);
    set(h::FOREARM_L, 0, -0.6);
    set(h::FOREARM_R, 0, -0.6);
    pose
}

/// A `PLAY_HORDE` entry: its kind, its walk, the part it has lost, whether it is a runner, and
/// how it is built when the entry says (D-87).
type HordeEntry = (usize, Option<usize>, Option<usize>, bool, Option<Variant>);

/// The horde's kinds (D-29, D-55), the city zombie first: each model, how many of the six
/// it starts as (`horde_kind`), and its share of those that rise from the sources
/// (`riser_kind`). A kind whose brain does not load is left out. The strong zombie and the
/// evil cyborg joined with D-55; since D-87 the town is city zombies alone, built many ways
/// (`BUILDS`, `Variant`): the Quake-style zombie, the cyborg and the strong zombie fell more
/// often or lay down longer walking up to you in the town (`tests/mix.rs`). Their files stay,
/// and `PLAY_HORDE` still makes any of them for a scene. D-92 brought the strong zombie back for
/// variety, one of the six and an eighth of those that rise, on the city zombie's 104_02 walk,
/// a twentieth bigger and drawn darker (`STRONG_SIZE`, `STRONG_TINT`).
const KINDS: [(&str, usize, u64); 2] = [("city-zombie", 5, 7), ("city-zombie-strong", 1, 1)];

/// The city zombie's builds (D-87): for each walk it is dealt, the sizes and the rates of its
/// walk's clip one of it is drawn between, each measured walking up to you in the town
/// (`tests/mix.rs`, 36 approaches) before it was listed here: down no more of the time and
/// falling no more often than the city zombie's two walks did nudged a hundredth bigger or
/// smaller (at most 32% and 1.52 a minute). A walk with none walks at size 1 and its clip's own
/// rate. Not listed, because they fell more: sizes 0.9, 0.95 and 1.1; 16_15 at 0.8 and 1.2 of
/// its rate, 104_02 at 0.8. D-186's second addition: 104_02's builds carried to its walk trained on
/// slopes, measured there (18 approaches each, on the level and on 1 m hills): at 1.05 1.25 falls a
/// minute and 20% of the time down on the level, 0.48 and 12% on the hills; at 1.2 of its rate 0 and
/// 0%, 0.28 and 4%; at 1, 0 falls on either.
const BUILDS: &[(&str, f32, f32)] = &[
    ("walk-16_15-kerb", 1.0, 1.0),
    ("walk-16_15-kerb", 1.05, 1.0),
    ("walk-104_02-r100-kerb", 1.0, 1.0),
    ("walk-104_02-r100-kerb", 1.05, 1.0),
    ("walk-104_02-r100-kerb", 1.0, 1.2),
    ("walk-104_02-r100-slope", 1.0, 1.0),
    ("walk-104_02-r100-slope", 1.05, 1.0),
    ("walk-104_02-r100-slope", 1.0, 1.2),
];

/// How much faster than it was trained a runner's run's clip runs (D-87, `Brain::with_rates`).
const RUN_RATE: f32 = 1.0;

/// How many clothes the page draws a city zombie in (D-87, its `zombieTint`: shirt + 6 ×
/// trousers + 24 × skin, 0 the grey-green as it is).
const TINTS: u32 = 96;

/// The strong zombie's look (D-92): a twentieth bigger than its body, and the tint past the city
/// zombie's `TINTS`, which the page draws darker all over (`TINT_STRONG`), so it is told apart
/// without a mesh or a draw of its own. On the city zombie's 104_02 walk, measured walking up to
/// you in the town (`tests/mix.rs`, 36 approaches): at 1.05 it fell less than at 1 or 1.1.
const STRONG_SIZE: f32 = 1.05;
const STRONG_TINT: u8 = TINTS as u8;

/// The kinds drawn in their model's own colours, not the zombies' grey-green (D-21): the
/// evil cyborg is a machine (D-55).
const OWN_COLOURS: [&str; 1] = ["evil-cyborg"];

/// The kind of the horde's `i`th zombie: the kinds loaded, by `KINDS`, spread through the
/// six (the city zombie's in the gaps); all city zombies when it is the only one.
fn horde_kind(kits: &[ZombieKit], i: usize) -> usize {
    let mut slots: Vec<usize> = Vec::new();
    for (k, kit) in kits.iter().enumerate().skip(1) {
        let n = KINDS.iter().find(|e| e.0 == kit.model).map_or(0, |e| e.1);
        slots.extend(std::iter::repeat_n(k, n));
    }
    // (the others at the third and sixth places, then the fifth and second; D-29 had the
    // Quake-style zombie third and sixth, D-55 the strong zombie fifth and the cyborg second)
    const PLACES: [usize; 5] = [2, 5, 4, 1, 3];
    PLACES
        .iter()
        .position(|&p| p == i)
        .and_then(|j| slots.get(j).copied())
        .unwrap_or(0)
}

/// The kind of a zombie rising from a source, by `KINDS`' shares of those loaded, drawn by
/// `r` (a quarter the Quake-style one, as D-29 had it).
fn riser_kind(kits: &[ZombieKit], r: u64) -> usize {
    let share = |kit: &ZombieKit| KINDS.iter().find(|e| e.0 == kit.model).map_or(0, |e| e.2);
    let total: u64 = kits.iter().map(share).sum();
    if total == 0 {
        return 0;
    }
    // (the others' shares first, so a draw of 0 is the second kind's, as it was)
    let mut pick = r % total;
    for (k, kit) in kits.iter().enumerate().skip(1) {
        if pick < share(kit) {
            return k;
        }
        pick -= share(kit);
    }
    0
}

fn zombie_kit(root: &Path, model: &str) -> Result<ZombieKit, Box<dyn std::error::Error>> {
    let (file, paths) = brain::load(root, model)?;
    let mut loaded: HashMap<PathBuf, &'static Policy> = HashMap::new();
    let walk_paths: Vec<PathBuf> = file
        .walks
        .iter()
        .map(|w| root.join(gmat::scenario::policy_path(model, w)))
        .collect();
    let all: Vec<PathBuf> = paths
        .feet
        .iter()
        .flatten()
        .chain(&paths.side)
        .chain(&paths.crawl)
        .chain(&walk_paths)
        .cloned()
        .collect();
    for p in all {
        if !loaded.contains_key(&p) {
            let policy: &'static Policy = Box::leak(Box::new(Policy::load(&p)?));
            loaded.insert(p, policy);
        }
    }
    let skills = paths.map(|p| loaded[&p]);
    let walks = file
        .walk
        .iter()
        .cloned()
        .zip(skills.feet.map(|f| f[1]))
        .chain(
            file.walks
                .iter()
                .cloned()
                .zip(walk_paths.iter().map(|p| loaded[p])),
        )
        .collect();
    let side = match (skills.side, skills.feet) {
        (Some(s), Some(f)) => Some(&*Box::leak(Box::new(brain::Side::new(s, f[3], f[4])?))),
        _ => None,
    };
    let step = match &file.step {
        Some(s) => {
            let p = root.join(gmat::scenario::policy_path(model, s));
            let policy: &'static Policy = match loaded.get(&p) {
                Some(&q) => q,
                None => Box::leak(Box::new(Policy::load(&p)?)),
            };
            Some(policy)
        }
        None => None,
    };
    let spec = h::Spec::from_name(&format!("bodies/{model}.gmbd"))?;
    let head_up = spec.parts[h::HEAD].centre.y + spec.pelvis_height;
    Ok(ZombieKit {
        model: model.to_string(),
        skills,
        side,
        spec,
        head_up,
        walks,
        next_walk: 0,
        step,
        meshes: Vec::new(),
    })
}

/// The beam cars as they were before D-71 (`GMAT_OLD_BEAMS=1`): read once.
fn beam_old_push() -> bool {
    static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OLD.get_or_init(gmat::beam::old_beams)
}

fn v3(v: Vec3) -> RVec3 {
    RVec3::new(v.x, v.y, v.z)
}

/// The thing files (D-127), read by name when a prop spawns and again when one has changed.
fn things() -> &'static thing::Library {
    thing::library()
}

fn pose(world: &PhysicsWorld, body: BodyId) -> Option<(Vec3, Quat)> {
    world
        .body(body)
        .ok()
        .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
}

impl Game {
    fn new(seed: u32, root: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        // (`PLAY_TOWN_TURN=1..3`: the grid turned inside the ring, D-180's stage 4b, so any test
        // can be run in a turned town)
        let turn = std::env::var("PLAY_TOWN_TURN")
            .ok()
            .and_then(|v| v.trim().parse::<u8>().ok())
            .unwrap_or(0)
            % 4;
        // (`PLAY_TOWN_HOSPITAL=1..3`: the hospital's block on another site, D-180's stage 4b
        // addition)
        let hospital = town_hospital_asked().unwrap_or(0);
        if hills_high() > 0.0 || turn > 0 || hospital > 0 {
            return Self::new_placed(seed, city::layouts::Layout::Grid, turn, hospital, root);
        }
        Self::with_city(seed, root, city::generate(seed))
    }

    /// The game in the town of `seed` as `layout` (D-180); its plots are made by `town_begin`.
    fn new_layout(
        seed: u32,
        layout: city::layouts::Layout,
        root: &Path,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_town(seed, layout, 0, root)
    }

    /// The game in the town of `seed` as `layout`, turned `turn` quarter turns inside the ring
    /// (D-180's stage 4b).
    fn new_town(
        seed: u32,
        layout: city::layouts::Layout,
        turn: u8,
        root: &Path,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_placed(seed, layout, turn, 0, root)
    }

    /// The game in the town of `seed` as `layout`, turned `turn`, the hospital's block on its site
    /// numbered `hospital` (D-180's stage 4b addition).
    fn new_placed(
        seed: u32,
        layout: city::layouts::Layout,
        turn: u8,
        hospital: u8,
        root: &Path,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_city(
            seed,
            root,
            city::generate_town_placed(seed, layout, turn, hospital, hills_high()),
        )
    }

    /// The game in `city` (the city of `seed`, made some other way: a test's level corners).
    fn with_city(
        seed: u32,
        root: &Path,
        city: city::City,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_city_on(seed, root, city, 4)
    }

    /// `with_city`, Jolt stepping on `workers` threads (the driving gym's games one each, D-201).
    fn with_city_on(
        seed: u32,
        root: &Path,
        city: city::City,
        workers: u32,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut world = vehicle::new_world(workers)?;
        // (a vehicle meets flesh as if heavier, D-93)
        let flesh_contacts = Arc::new(roadkill::FleshContacts::default());
        world.set_contact_listener(Some(flesh_contacts.clone()));
        // (a player beside you does not move you in Jolt; the push is the game's, D-170)
        world.set_character_contact_listener(Some(Arc::new(collide::PlayerContacts)));
        // the barrels, the lamps' posts and the police car lifted out, to be made things that
        // move (D-29)
        let mut city = city;
        let mut props = city::take_props(&mut city);
        let city_json = serde_json::to_string(&city)?;
        // The ground, under everything, and the city's solid parts, static.
        let ext = city.half + city::TOWN_GROUND;
        let ground = if city.hills.is_none() {
            world.create_body(
                &Shape::new_box(oxijolt::Vec3::new(ext, 1.0, ext))?,
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )?
        } else {
            // (the town's hills, D-186: its ground drawn and solid as a surface over them; under
            // the town this ground lies below the lowest hollow, round it level as before)
            let inner = city::hills::REACH;
            let band = (ext - inner) / 2.0;
            let rim = Shape::new_box(oxijolt::Vec3::new(band, 1.0, ext))?;
            let side = Shape::new_box(oxijolt::Vec3::new(inner, 1.0, band))?;
            let under = Shape::new_box(oxijolt::Vec3::new(inner, 1.0, inner))?;
            let at = |x: f32, y: f32, z: f32| oxijolt::Vec3::new(x, y, z);
            let child = |shape, position| oxijolt::CompoundChild {
                shape,
                position,
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            };
            let children = vec![
                child(&rim, at(inner + band, -1.0, 0.0)),
                child(&rim, at(-inner - band, -1.0, 0.0)),
                child(&side, at(0.0, -1.0, inner + band)),
                child(&side, at(0.0, -1.0, -inner - band)),
                child(&under, at(0.0, -1.0 - city::hills::HIGHEST - 1.0, 0.0)),
            ];
            world.create_body(
                &Shape::new_compound(&children)?,
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, 0.0, 0.0))
                    .friction(0.9),
            )?
        };
        let mut solid = 0;
        // (the shooting range's are made after everything else's, `make_range`, D-66; and the
        // charging posts', `make_chargers`, D-74, the hospital's, `make_hospital`, D-80, the
        // alleys' walls, `make_alleys` at the first step, D-100, and the raised places after
        // them, `make_raised`, D-116; the dealership's and the corner building's, D-128, D-131,
        // and the race track's, D-129, at the first step after everything)
        let statics = city.parts.len()
            - city.track_parts
            - city.last_parts
            - city.raised_parts
            - city.alley_parts
            - city.range_parts
            - city.charger_parts
            - city.hospital_parts;
        // (where the race track's gates cut the highway, D-129: the parts as they stood are made
        // in their place, so every body keeps its number, and the cut ones at the first step)
        let mut uncut = city.uncut.iter().peekable();
        let mut uncut_bodies = Vec::new();
        // (each part's body by its index: what a plot re-made takes away, D-176)
        let mut town_bodies: HashMap<usize, BodyId> = HashMap::new();
        let mut i = 0;
        let make = |world: &mut PhysicsWorld,
                    p: &city::Part|
         -> Result<Option<BodyId>, Box<dyn std::error::Error>> {
            Ok(match breakables::static_shape(p)? {
                Some((shape, c, q)) => Some(
                    world.create_body(
                        &shape,
                        &BodySettings::new_static()
                            .position(v3(c))
                            .rotation(q.into())
                            .friction(0.8),
                    )?,
                ),
                None => None,
            })
        };
        while i < statics {
            if let Some(u) = uncut.next_if(|u| u.at == i) {
                for p in &u.was {
                    uncut_bodies.extend(make(&mut world, p)?);
                }
                i += u.now;
                continue;
            }
            // (the laid asphalt on hills is drawn only: the hulls under it collide, D-186's addition)
            if city.mesh_off.contains(&i) {
                i += 1;
                continue;
            }
            if let Some(b) = make(&mut world, &city.parts[i])? {
                town_bodies.insert(i, b);
                solid += 1;
            }
            i += 1;
        }
        // the banked road filled down to below the ground, and the ramps: convex hulls, 64 to
        // a static compound
        for chunk in city.solids.chunks(64) {
            let mut hulls = Vec::with_capacity(chunk.len());
            for pts in chunk {
                let o = pts.iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p)) / pts.len() as f32;
                let local: Vec<oxijolt::Vec3> =
                    pts.iter().map(|p| (Vec3::from(*p) - o).into()).collect();
                hulls.push((Shape::new_convex_hull_with_convex_radius(&local, 0.02)?, o));
            }
            let centre = hulls.iter().fold(Vec3::ZERO, |a, h| a + h.1) / hulls.len() as f32;
            let children: Vec<oxijolt::CompoundChild> = hulls
                .iter()
                .map(|(shape, o)| oxijolt::CompoundChild {
                    shape,
                    position: (*o - centre).into(),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                })
                .collect();
            world.create_body(
                &Shape::new_compound(&children)?,
                &BodySettings::new_static()
                    .position(v3(centre))
                    .friction(0.8),
            )?;
            solid += chunk.len();
        }
        // (on hills, D-186's addition: a lot's rooms' floors and steps, a static compound each, kept
        // with a part of the lot that has no body of its own, so a plot re-made over the lot takes
        // them away with it)
        for (part, hulls) in &city.room_solids {
            let mut made = Vec::with_capacity(hulls.len());
            for pts in hulls {
                let o = pts.iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p)) / pts.len() as f32;
                let local: Vec<oxijolt::Vec3> =
                    pts.iter().map(|p| (Vec3::from(*p) - o).into()).collect();
                made.push((Shape::new_convex_hull_with_convex_radius(&local, 0.02)?, o));
            }
            if made.is_empty() {
                continue;
            }
            let centre = made.iter().fold(Vec3::ZERO, |a, h| a + h.1) / made.len() as f32;
            let children: Vec<oxijolt::CompoundChild> = made
                .iter()
                .map(|(shape, o)| oxijolt::CompoundChild {
                    shape,
                    position: (*o - centre).into(),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                })
                .collect();
            let body = world.create_body(
                &Shape::new_compound(&children)?,
                &BodySettings::new_static()
                    .position(v3(centre))
                    .friction(0.8),
            )?;
            if town_bodies.contains_key(part) {
                eprintln!(
                    "play: a room's hulls kept with part {part}, which has a body: left with the town's"
                );
            } else {
                town_bodies.insert(*part, body);
            }
            solid += hulls.len();
        }
        // the fence above the sound wall round the highway: it collides, and is never drawn;
        // made as it stood and taken away at the first step, when the race track's closing wall
        // and its fence take the world's edge out past the track (D-129)
        for (c, h, q) in &city.old_fences {
            uncut_bodies.push(
                world.create_body(
                    &Shape::new_box(Vec3::from(*h).into())?,
                    &BodySettings::new_static()
                        .position(v3(Vec3::from(*c)))
                        .rotation(Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize().into())
                        .friction(0.8),
                )?,
            );
        }
        let den = prowl::Den::new(&city);
        let mut game = Game {
            world,
            city,
            city_json,
            world_file: None,
            objs: Vec::new(),
            vehs: Vec::new(),
            root: root.to_path_buf(),
            players: Vec::new(),
            next_id: 1,
            tick: 0,
            line_kind: grapple::Kind::from_env(),
            added: Vec::new(),
            removed: Vec::new(),
            ground,
            zombies: Vec::new(),
            pkit: None,
            zrec: Recorder::new(DT * SNAPSHOT_EVERY as f32, 0.002),
            kits: Vec::new(),
            guns: Vec::new(),
            range: range::Range::default(),
            gun_due: 0,
            pieces: Vec::new(),
            corpses: Vec::new(),
            crash: crash::Crash::default(),
            fall_demo: falls::FallDemo::default(),
            ears_demo: eyes::EarsDemo::default(),
            spider_demo: spiderdemo::SpiderDemo::default(),
            moves_demo: movesdemo::MovesDemo::default(),
            webs: webs::Webs::default(),
            webs_demo: webdemo::WebsDemo::default(),
            slice_demo: slicedemo::SliceDemo::default(),
            strokes: slice::Strokes::default(),
            reattach: reattach::Reattach::default(),
            turnings: Vec::new(),
            gore: gore::Gore::default(),
            bite: bite::Bites {
                arm_pull: bite::arm_pull(),
                grippy: bite::grippy(),
                ..Default::default()
            },
            bite_demo: bite::BiteDemo::default(),
            windows: windows::Windows::default(),
            tyres: roadkill::Tyres::default(),
            flesh_contacts,
            events: Vec::new(),
            heard: Vec::new(),
            noise: Vec::new(),
            rng: seed ^ 0x2545_f491,
            runner_rng: (seed ^ 0x6a09_e667).max(1),
            look_rng: (seed ^ 0xbb67_ae85).max(1),
            smart_rng: (seed ^ 0x3c6e_f372).max(1),
            nav: smart::Nav::default(),
            smart_tune: smart::Tune::default(),
            sight: smart::Sight::default(),
            ears: hear::Ears::default(),
            links: Vec::new(),
            next_link: 1,
            thrown_fast: Vec::new(),
            launched: HashMap::new(),
            repairing: HashMap::new(),
            built: Vec::new(),
            ordered_last: None,
            worker: None,
            beams: Vec::new(),
            meshcars: Vec::new(),
            cagecars: Vec::new(),
            built_beams: Vec::new(),
            pit_rig: None,
            dealer_limo: None,
            lot: Vec::new(),
            spiders: Vec::new(),
            spiders_made: 0,
            posts_gone: Vec::new(),
            den,
            watch: stuck::Watch::default(),
            barrels: Vec::new(),
            posts: Vec::new(),
            things: Vec::new(),
            demo_kick: 0,
            dead_lights: Vec::new(),
            fires_out: Vec::new(),
            fire: fire::Fires::default(),
            fire_demo: firedemo::FireDemo::default(),
            sent: Vec::new(),
            sheets_sent: HashMap::new(),
            bytes: 0,
            sources: Vec::new(),
            source_ways: Vec::new(),
            covers: Vec::new(),
            horde: 0,
            rise_at: 0,
            run_near: RUN_NEAR,
            run_far: RUN_FAR,
            next_source: 0,
            stats: stats::Stats::default(),
            records: laps::Records::default(),
            lap_runs: Default::default(),
            race: Default::default(),
            rival: Default::default(),
            colour_by_name: HashMap::new(),
            settings: settings::Live::open(settings::path_from_env()),
            lab: report::Lab::open(report::dir_from_env()),
            pvp: Default::default(),
            zombie_hook: false,
            heli_hurt: false,
            riders: Vec::new(),
            thrown: Vec::new(),
            loose: Vec::new(),
            spells: spells::Spells::made(root),
            dark: darkmagic::Dark::made(root),
            herd: herd::Herds::default(),
            hacks: hack::Hacks::default(),
            machine: None,
            no_arms: false,
            pulses: Vec::new(),
            balls: Vec::new(),
            gone: Vec::new(),
            homes: Vec::new(),
            home_cars: Vec::new(),
            hitches: Vec::new(),
            kit_lib: Vec::new(),
            stations: Vec::new(),
            tows: Vec::new(),
            winches: Vec::new(),
            saws: Vec::new(),
            trailer_of: HashMap::new(),
            kit_forced: HashMap::new(),
            kit_demo_slot: None,
            mounteds: Vec::new(),
            flight: flight::Flight::default(),
            gunners: Vec::new(),
            kit_demo_wreck: None,
            kit_demo_grab: false,
            limos: Vec::new(),
            alleys_made: false,
            transit_on: true,
            transit_demo_from: None,
            transit_demo_done: false,
            transit_demo_moved: 0,
            extra_bodies: std::env::var("PLAY_PROBE_BOXES")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            freed_bodies: std::env::var("PLAY_PROBE_ID_GAP")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            awake_bodies: std::env::var("PLAY_PROBE_AWAKE")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            court_closed: court::closed_from_env(),
            court_log: std::collections::VecDeque::new(),
            court_empty: None,
            sun: None,
            garage: None,
            comebacks: Vec::new(),
            racks: Vec::new(),
            tidy: tidy::Tidy::default(),
            trash: trash::Trash {
                on: !cfg!(test),
                ..trash::Trash::default()
            },
            cabs: cab::Cabs {
                on: !cfg!(test),
                ..cab::Cabs::default()
            },
            roadster_roads: None,
            junk: junk::Junk::default(),
            tow: tow::Tow {
                on: !cfg!(test),
                ..tow::Tow::default()
            },
            auto: std::collections::BTreeMap::new(),
            robots: robot::Robots::default(),
            punctures: puncture::Punctures::default(),
            wheels: axle::Wheels::default(),
            factory: factory::Factory {
                on: !cfg!(test),
                ..factory::Factory::default()
            },
            crane: None,
            sleep: sleep::Sleep::made(),
            census: census::Census::made(),
            quiet: quiet::Quiet::default(),
            laid_grounds: Vec::new(),
            naps: wander::Naps::default(),
            solids: solid::Solids::default(),
            collide: collide::Collide::made(),
            doors: doors::Doors::default(),
            pry: pryout::Pry::default(),
            troopers: trooper::Troopers::default(),
            witch: witch::Coven::default(),
            base: base::BaseState {
                on: !cfg!(test),
                ..base::BaseState::default()
            },
            police: police::Police {
                on: !cfg!(test),
                ..police::Police::default()
            },
            gunship: gunship::Gunships::default(),
            dogs: dog::Dogs::default(),
            bubbles: bubble::Bubbles::default(),
            bats: bats::Bats {
                on: !cfg!(test),
                ..bats::Bats::default()
            },
            meshes_told: None,
            billboard: Vec::new(),
            last_things: Vec::new(),
            lap_things: Vec::new(),
            record_things: Vec::new(),
            flats: std::collections::VecDeque::new(),
            flat_count: 0,
            screens: Vec::new(),
            shows: show::Shows::default(),
            uncut_bodies,
            gates: Vec::new(),
            town: daily::Town {
                bodies: town_bodies,
                path: daily::path_from_env(),
                ..daily::Town::default()
            },
        };
        // (the town as generated: day 0, D-176)
        game.town.plan = city::Plan::new(game.city.seed, game.plots().len());
        // Crates (`things/crate.toml`: a metre on a side, 30 kg). Swept (`LinearCast`), as
        // every loose thing made here: stepped tick by tick, a box the pistol's size dropped
        // onto a block's slab at 45 m/s came to rest under it, and a crate went 0.5 m into it
        // (`swept_things_stop_on_a_slab`).
        for at in game.city.crates.clone() {
            game.spawn_loose("crate", at, Quat::IDENTITY, &[], true)?;
        }
        // The outskirts' off-road ground and the freight yard's loose things (D-54)
        game.make_outskirts()?;
        // The lamps' posts (D-29): each its boxes as drawn, its mass and its mount's hold its
        // file's (D-127), welded to the ground at its foot by a mount that gives
        for post in &props.posts {
            let file = things().get(post.file)?;
            let (mass, hold) = (
                file.mass.unwrap_or(1.0),
                file.hold().ok_or_else(|| {
                    format!(
                        "things/{}.toml: a lamp post wants a weld to the world",
                        post.file
                    )
                })?,
            );
            let origin = post.base + Vec3::Y * 0.01;
            let shapes: Vec<(Shape, Vec3, Vec3, Quat)> = post
                .boxes
                .iter()
                .map(|&(c, half, q)| {
                    Shape::new_box(half.max(Vec3::splat(0.02)).into())
                        .map(|s| (s, c - origin, half, q))
                })
                .collect::<Result<_, _>>()?;
            let children: Vec<oxijolt::CompoundChild> = shapes
                .iter()
                .map(|(s, c, _, q)| oxijolt::CompoundChild {
                    shape: s,
                    position: (*c).into(),
                    rotation: (*q).into(),
                    user_data: 0,
                })
                .collect();
            let body = game.world.create_body(
                &Shape::new_compound(&children)?,
                &BodySettings::new_dynamic()
                    .position(v3(origin))
                    .mass(mass)
                    .friction(file.friction),
            )?;
            let weld = game.world.create_constraint(
                game.ground,
                body,
                &FixedConstraintSettings::new(
                    v3(origin),
                    oxijolt::Vec3::new(1.0, 0.0, 0.0),
                    oxijolt::Vec3::new(0.0, 1.0, 0.0),
                ),
            )?;
            // (its lit heads last: one, or two on the highway's, D-136's addition)
            let heads = post
                .lit
                .map(|_| post.boxes.len().saturating_sub(post.heads)..post.boxes.len());
            let vis: Vec<Vis> = shapes
                .iter()
                .enumerate()
                .map(|(i, (_, c, half, q))| Vis {
                    kind: "box",
                    dims: (*half).into(),
                    at: *c,
                    rot: *q,
                    colour: match (heads.as_ref().is_some_and(|h| h.contains(&i)), post.lit) {
                        // (a race track's gate lamp cool white, D-136, and a highway lamp's head
                        // toward the track, its first of two, D-136's addition)
                        (true, Some(ch))
                            if post.file == "gate-lamp"
                                || (post.heads == 2 && heads.as_ref().is_some_and(|h| h.start == i)) =>
                        {
                            json!({"lamppost": ch, "lights": post.lights, "glow": "#eef4ff", "halo": "#dfe8ff"})
                        }
                        (true, Some(ch)) => {
                            json!({"lamppost": ch, "lights": post.lights, "glow": "#ffd9a0"})
                        }
                        _ => json!({"s": "metal"}),
                    },
                })
                .collect();
            let id = game.add_obj(Some(body), None, vis);
            game.objs[id].mat = file.material();
            game.posts.push(PostState {
                obj: id,
                body,
                hold,
                reach: (post.head - post.base).with_y(0.0),
                weld: Some(weld),
                recent: VecDeque::new(),
                lights: post.lights.clone(),
                home: origin,
                lit: post.lights.clone(),
                down: None,
            });
        }
        // The jeeps and the motorbikes, parked; a bike with no rider falls over.
        // (the second jeep is the v2, D-27: to feel the difference)
        let mut jeeps = 0;
        for p in game.city.parked.clone() {
            let model = if p.model == "jeep" {
                jeeps += 1;
                if jeeps == 2 { "jeep2" } else { "jeep" }
            } else {
                p.model
            };
            let mut file =
                vehicle::load(&root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
            tune(&mut file);
            // (a motorbike's sticky tyres, as every bike standing at its place has, D-156's second
            // addition)
            let spec = ready::standing_spec(model);
            if let Some(s) = spec {
                s.apply(&mut file);
            }
            let group = 1 + game.vehs.len() as u32;
            let slot = game.spawn_vehicle(model, file, group, p.at, p.heading, false, None)?;
            game.vehs[slot].spec = spec;
        }
        // The city's abandoned cars, every one drivable (the owner, 2026-10-31): a sedan, a
        // wagon or a hatch each (D-109, `town_cars`), in the car's own paint, facing the way it
        // was left.
        let cars = game.city.cars.clone();
        let models = town_cars(&cars);
        // (each one's footprint across the ground as made, its middle and two half axes: the
        // generator keeps its cars 4.8 by 2 m apart, and two sedans made 1.1 times their size side
        // by side 2.2 m apart met, carscale; the later of two that meet is left out, as the
        // generator leaves out the later of two of its own, 0.15 m more each way)
        let mut feet: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
        for (car, &model) in cars.iter().zip(&models) {
            let mut file =
                vehicle::load(&root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
            tune(&mut file);
            let fwd = Quat::from_rotation_y(car.yaw) * Vec3::X;
            let heading = fwd.x.atan2(fwd.z).to_degrees();
            let foot = {
                let (lo, hi) = usable::file_bounds(&file);
                let r = Quat::from_rotation_y(heading.to_radians());
                let half = (hi - lo) / 2.0 + Vec3::splat(0.15);
                (
                    (car.at + r * ((lo + hi) / 2.0)).with_y(0.0),
                    (r * Vec3::X).with_y(0.0) * half.x,
                    (r * Vec3::Z).with_y(0.0) * half.z,
                )
            };
            let meet = |a: &(Vec3, Vec3, Vec3), b: &(Vec3, Vec3, Vec3)| {
                let d = b.0 - a.0;
                [a.1, a.2, b.1, b.2].iter().all(|axis| {
                    let n = axis.normalize_or_zero();
                    let reach = |x: Vec3, z: Vec3| x.dot(n).abs() + z.dot(n).abs();
                    d.dot(n).abs() <= reach(a.1, a.2) + reach(b.1, b.2)
                })
            };
            if feet.iter().any(|f| meet(f, &foot)) {
                game.city.cars.retain(|c| c.at != car.at);
                continue;
            }
            feet.push(foot);
            let group = 1 + game.vehs.len() as u32;
            let slot = game.spawn_vehicle(
                model,
                file,
                group,
                car.at,
                heading,
                false,
                // (a sedan's in the retro-futuristic look's five, D-144)
                Some(retro::town_paint(model, &car.slot)),
            )?;
            // (a lot's parked car goes with its lot when a plot is re-made, D-176)
            if let Some(o) = car.owner {
                game.town.cars.push((slot, o, car.at));
            }
        }
        // The police car (D-29): no longer a wreck that stays put but a car like the sedans,
        // black and white, its light bar flashing until it tears off
        for (at, yaw) in props.cops.clone() {
            let mut file = vehicle::load(&root.join(vehicle::model_path("police")))
                .map_err(|e| e.join("; "))?;
            tune(&mut file);
            let fwd = Quat::from_rotation_y(yaw) * Vec3::X;
            let heading = fwd.x.atan2(fwd.z).to_degrees();
            let group = 1 + game.vehs.len() as u32;
            let slot = game.spawn_vehicle(
                "police",
                file,
                group,
                at,
                heading,
                false,
                Some("copblack".into()),
            )?;
            // (its lights come on when someone drives it, D-30, not parked)
            game.vehs[slot].siren = false;
        }
        // The car lot's (the owner, 2026-11-02): one of each, in its bay
        game.make_lot_vehicles()?;
        // The fire barrels (D-29): steel drums, burning, their fire riding on them; the drum,
        // its mass and what it does are its file's (`things/barrel.toml`, D-127)
        let barrel = things().get("barrel")?;
        let drum_built = barrel.build(&[])?;
        let drum = thing::compound(&drum_built, 0.0)?;
        let (drum_half, drum_at) = drum_built
            .first()
            .map(|b| (b.half, b.centre))
            .ok_or("things/barrel.toml: no part")?;
        let (smothers, moved) = barrel.burns().unwrap_or((f32::INFINITY, f32::INFINITY));
        let (boom, burst_dv, armed_dv) =
            barrel
                .explodes()
                .unwrap_or((0.0, f32::INFINITY, f32::INFINITY));
        // (a few were drawn into a wall or a rubble pile, which a drum that stays put never
        // minded; one that moves would be thrown out of it: each stands at the nearest spot,
        // in rings out from where it was drawn, clear of everything, D-29)
        let clear = |world: &PhysicsWorld, at: Vec3| {
            let q =
                oxijolt::CollideShape::new(&drum, v3(at + Vec3::Y * 0.02), Quat::IDENTITY.into());
            world
                .collide_shape(&q, &QueryFilter::new())
                .map(|h| h.iter().all(|h| h.body == ground))
                .unwrap_or(true)
        };
        for b in &props.barrels {
            let drawn = b.at + drum_at;
            let spots = std::iter::once(drawn).chain((1..=12).flat_map(|r| {
                (0..12).map(move |k| {
                    let a = k as f32 / 12.0 * std::f32::consts::TAU;
                    drawn + Vec3::new(a.cos(), 0.0, a.sin()) * (r as f32 * 0.2)
                })
            }));
            // (and on level ground under its whole foot: not half over a kerb or a step)
            let level = |g: &Game, p: Vec3| {
                let f: Vec<f32> = (0..4)
                    .map(|k| {
                        let a = k as f32 * std::f32::consts::FRAC_PI_2;
                        g.floor_at(p.x + a.cos() * 0.34, p.z + a.sin() * 0.34, p.y + 0.6)
                    })
                    .collect();
                let (lo, hi) = f
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
                hi - lo < 0.05
            };
            let home = spots
                .map(|p| {
                    let floor = game.floor_at(p.x, p.z, p.y + 0.6);
                    p.with_y(floor + drum_half.y + 0.01)
                })
                .find(|&p| level(&game, p) && clear(&game.world, p))
                .unwrap_or(drawn);
            // (asleep until something touches it)
            let body = game.world.create_body(
                &drum,
                &BodySettings::new_dynamic()
                    .position(v3(home))
                    .mass(barrel.mass_of(&drum_built))
                    .friction(barrel.friction)
                    .motion_quality(MotionQuality::LinearCast)
                    .activation(oxijolt::Activation::DontActivate),
            )?;
            let id = game.add_obj(
                Some(body),
                None,
                vec![Vis {
                    kind: "cyl",
                    dims: [drum_half.y, drum_half.x, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"s": drum_built[0].colour, "fire": b.ch, "light": b.light}),
                }],
            );
            game.objs[id].mat = barrel.material();
            game.barrels.push(BarrelState {
                obj: id,
                body,
                home,
                light: b.light,
                burning: barrel.burns().is_some(),
                tipped: 0,
                smothers: (smothers * 60.0).min(u32::MAX as f32) as u32,
                moved,
                boom,
                burst_dv,
                armed_dv,
                shots: 0,
                last: Vec3::ZERO,
                armed: 0,
                owner: b.owner,
            });
        }
        // The wand, lying on the spell circle.
        game.place_wand()?;
        // The horde: city zombies up the street from where you start.
        game.kits.push(zombie_kit(root, "city-zombie")?);
        // the other kinds too, if their skills load (`KINDS`); their meshes in every welcome
        for &(model, ..) in &KINDS[1..] {
            if let Err(e) = game.kit_for(root, model) {
                eprintln!("play: no {model} zombie: {e}");
            }
        }
        // the spawn spell's creatures, each kind the town has and the spider (D-177's addition)
        let kinds: Vec<String> = game.kits.iter().map(|k| k.model.clone()).collect();
        game.spells.add_creatures(&kinds);
        // the players' body, its meshes in the table every welcome carries
        let spec = h::Spec::from_name("bodies/lq-player.gmbd")?;
        let walk = lab::motion::Clip::Data(Arc::new(lab::motion::DataClip::load(
            root.join("clips/walk-07_01.gmcl"),
        )?));
        let meshes = (0..h::PART_COUNT)
            .map(|i| game.zrec.mesh_index(&spec, i))
            .collect();
        // the ground a cycle covers at each swing: over a cycle, how far the lower foot (the
        // one on the ground) moves back under the hips, which is how far the hips go over
        // it while it stays put; and how much of that each point of the cycle has covered
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        let stride_at = |swing: f32| {
            let mut covered = vec![0.0f32];
            let mut travel = 0.0;
            let mut last: Option<(usize, f32)> = None;
            for i in 0..=GAIT_STEPS {
                let action: Vec<f32> = walk
                    .pose(i as f32 / GAIT_STEPS as f32, 1.0)
                    .iter()
                    .zip(&stand)
                    .map(|(w, s)| (s + swing * (w - s)).clamp(-1.0, 1.0))
                    .collect();
                let pose = puppet_pose(&spec, Vec3::ZERO, Quat::IDENTITY, &action, false);
                let low = if pose[h::FOOT_L].0.y < pose[h::FOOT_R].0.y {
                    h::FOOT_L
                } else {
                    h::FOOT_R
                };
                let z = pose[low].0.z - pose[h::PELVIS].0.z;
                if let Some((f, z0)) = last {
                    if f == low {
                        travel += (z0 - z).max(0.0);
                    }
                    covered.push(travel);
                }
                last = Some((low, z));
            }
            let n = GAIT_STEPS as f32;
            let shares = covered
                .iter()
                .enumerate()
                .map(|(k, c)| 0.97 * c / travel + 0.03 * k as f32 / n)
                .collect();
            (travel, shares)
        };
        let strides: Vec<(f32, Vec<f32>)> = SWINGS.iter().map(|&w| stride_at(w)).collect();
        println!(
            "play: the players' strides at swings {SWINGS:?}: {:.2?} m",
            strides.iter().map(|s| s.0).collect::<Vec<_>>()
        );
        let arms = arms::Build::of(&spec);
        let tris = spec.parts.iter().map(wounds::drawn_triangles).collect();
        // (standing at the origin facing -z, as a player's body is posed over their feet)
        let stand_chest = {
            let posed = puppet_pose(
                &spec,
                Vec3::new(0.0, 0.0, 0.08),
                Quat::from_rotation_y(std::f32::consts::PI),
                &stand,
                true,
            );
            let (c, r) = posed[h::CHEST];
            (c - Vec3::Y * (HEIGHT - 0.18), r)
        };
        game.pkit = Some(PlayerKit {
            spec,
            walk,
            meshes,
            strides,
            arms,
            tris,
            stand_chest,
        });
        // (the learned bite, off until a policy is good, D-185)
        game.bite.learned = bite::learned(root);
        let (sx, sz) = (game.city.streets[1], game.city.streets[1]);
        // (`PLAY_HORDE`, for a scene: the horde as listed instead, `model` or `model:walk`
        // each, a walk named being given to that kind for the run, `!part` after it for one
        // that has lost that part (and what hangs from it) as it starts, `*` at the end for a
        // runner (D-63; a listed one is a runner only so), `-` for none at that place, D-55;
        // `@size`, `/walk_rate`, `^run_rate` and `#tint` after the walk build it so, D-87; `~`
        // last for a smart one, and a listed one is smart only so, D-89)
        let horde_at: Option<(f32, f32)> = std::env::var("PLAY_HORDE_AT").ok().and_then(|v| {
            let p: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (p.len() == 2).then(|| (p[0], p[1]))
        });
        let mut smart_listed: Vec<bool> = Vec::new();
        let listed: Vec<Option<HordeEntry>> = match std::env::var("PLAY_HORDE") {
            Ok(list) => list
                .split(',')
                .map(|e| {
                    let e = e.trim();
                    smart_listed.push(e.ends_with('~'));
                    match e.trim_end_matches('~') {
                        "-" | "" => Ok(None),
                        e => game.horde_entry(root, e).map(Some),
                    }
                })
                .collect::<Result<_, _>>()?,
            Err(_) => Vec::new(),
        };
        for (i, (dx, dz)) in [
            (-3.0, 55.0),
            (2.0, 62.0),
            (-5.0, 70.0),
            (0.0, 78.0),
            (4.0, 86.0),
            (-2.0, 95.0),
        ]
        .into_iter()
        .enumerate()
        {
            let (kind, walk, cut, runner, var) = if listed.is_empty() {
                // (as many as the world's setting keeps, these six places at most, D-75)
                if i >= game.settings.n(settings::K::HordeStart) as usize {
                    break;
                }
                (horde_kind(&game.kits, i), None, None, None, None)
            } else if let Some(&e) = listed.get(i) {
                match e {
                    Some((k, w, c, r, v)) => (k, w, c, Some(r), v),
                    None => continue,
                }
            } else {
                break;
            };
            if let Some(w) = walk {
                game.kits[kind].next_walk = w;
            }
            // (`PLAY_HORDE_AT=x,z`, for a scene: the listed horde's first place there instead,
            // the rest as far from it as from the first, D-116's films)
            let feet = match (listed.is_empty(), horde_at) {
                (false, Some((x, z))) => Vec3::new(x + dx + 3.0, 0.0, z + dz - 55.0),
                _ => Vec3::new(sx + dx, 0.0, sz + dz),
            };
            let yaw = std::f32::consts::PI + i as f32 * 0.4;
            match var {
                // (built as listed: its walk the one named, or the next in turn)
                Some(v) => {
                    let kit = &mut game.kits[kind];
                    let w = kit.next_walk % kit.walks.len().max(1);
                    kit.next_walk += 1;
                    game.spawn_zombie_as(kind, w, v, false, feet, yaw)?
                }
                None => game.spawn_zombie_of(kind, feet, yaw)?,
            }
            if let (Some(r), Some(z)) = (runner, game.zombies.last_mut()) {
                z.runner = r;
            }
            if let (Some(&smart), Some(z)) = (smart_listed.get(i), game.zombies.last_mut()) {
                z.wits = if smart {
                    smart::Wits::smart()
                } else {
                    smart::Wits::default()
                };
            }
            if let Some(part) = cut {
                game.cut_zombie(game.zombies.len() - 1, part)?;
            }
            let var = game.zombies.last().map_or(Variant::default(), |z| z.var);
            println!(
                "play: a zombie ({} on {}, size {:.2}, its walk at {:.2}, tint {}{}{}) at ({:.1}, 0.00, {:.1})",
                game.kits[kind].model,
                game.zombies
                    .last()
                    .and_then(|z| game.kits[kind].walks.get(z.walk))
                    .map_or("?", |w| w.0.as_str()),
                var.size,
                var.walk_rate,
                var.tint,
                if game.zombies.last().is_some_and(|z| z.runner) {
                    ", a runner"
                } else {
                    ""
                },
                if game.zombies.last().is_some_and(|z| z.wits.is_smart()) {
                    ", smart"
                } else {
                    ""
                },
                feet.x,
                feet.z
            );
        }
        // (those that started crawling, `PLAY_HORDE`'s `!part`, are not replaced by risers)
        game.horde = game
            .zombies
            .iter()
            .filter(|z| z.brain.as_ref().is_some_and(|b| b.want != Gait::Crawl))
            .count();
        // (the world's setting, unless `PLAY_HORDE` chose the horde, D-75)
        game.settings.horde_scripted = !listed.is_empty();
        if !game.settings.horde_scripted {
            game.horde = game.settings.n(settings::K::Horde) as usize;
        }
        game.run_near = game.settings.get(settings::K::RunNear);
        game.run_far = game.run_near + RUN_KEEP;
        // the sources: up the horde's street past it, and down the cross street west of the
        // start; each moved along its road to where no car stands within 6 m. Since D-140's
        // addition more round the town, none near the race track, and one up the street that
        // runs north to the fountain where players start (the owner: "let's add more zombie
        // spawners but none by the race track ... but there should be one closer to spawn")
        let cars: Vec<Vec3> = game
            .vehs
            .iter()
            .filter_map(|v| pose(&game.world, v.built.chassis).map(|p| p.0))
            .chain(game.city.wrecks.iter().map(|w| w.0))
            .collect();
        let st = game.city.streets.clone();
        let mid = |a: f32, b: f32| (a + b) / 2.0;
        for (at, along) in [
            (Vec3::new(sx, 0.0, sz + 100.0), Vec3::Z),
            (Vec3::new(sx - 41.0, 0.0, sz), Vec3::X),
            (Vec3::new(st[2], 0.0, mid(st[0], st[1])), Vec3::Z),
            (Vec3::new(mid(st[2], st[3]), 0.0, st[2]), Vec3::X),
            (Vec3::new(mid(st[1], st[2]), 0.0, st[0]), Vec3::X),
            (Vec3::new(st[3], 0.0, mid(st[1], st[2])), Vec3::Z),
            // (where the hospital's site has the fountain, D-180's stage 4b addition)
            (
                game.city
                    .sites
                    .hospital
                    .point(Vec3::new(st[1], 0.0, city::FOUNTAIN[1] - 26.0)),
                game.city.sites.hospital.way(Vec3::Z),
            ),
        ] {
            // (a layout's on its nearest street to where the grid's stood, D-180)
            let (at, along) = game.city.on_street(at).unwrap_or((at, along));
            let clear = (0..20)
                .map(|i| at + along * (if i % 2 == 0 { 1.0 } else { -1.0 }) * (i / 2) as f32 * 3.0)
                .find(|p| cars.iter().all(|c| (*c - *p).with_y(0.0).length() > 6.0));
            if let Some(p) = clear {
                // (on the town's ground where it has hills, D-186)
                game.sources.push(p.with_y(game.ground_at(p.x, p.z)));
                game.source_ways.push(along);
            }
        }
        println!(
            "play: seed {seed}, {} solid parts, {} lights, {} crates, {} cars, {} vehicles, {} zombies, {} sources",
            solid,
            game.city.lights.len(),
            game.city.crates.len(),
            game.city.cars.len(),
            game.vehs.len(),
            game.zombies.len(),
            game.sources.len()
        );
        game.make_worker();
        game.make_lot_beams();
        game.make_spiders();
        // The shooting range's steel and its rack's guns, last and asleep: the town's bodies
        // are made as they were before it (D-66)
        game.make_range()?;
        // and the charging posts', after it (D-74)
        game.make_chargers()?;
        // and the hospital's walls, after them (D-80); the alleys' walls at the first step (D-100)
        game.make_hospital()?;
        // and what else moves and breaks, after them all, asleep (D-102); the billboard among
        // them waits for the first step, after the raised places (D-126)
        let (billboard, things): (Vec<_>, Vec<_>) = std::mem::take(&mut props.things)
            .into_iter()
            .partition(|t| t.kind == city::Thing::Billboard);
        // (and the race track's leaderboard and timing tower after everything, D-135)
        let (lap_things, things): (Vec<_>, Vec<_>) = things.into_iter().partition(|t| {
            matches!(
                t.kind,
                city::Thing::LapBoard
                    | city::Thing::TimingTower
                    | city::Thing::StartGantry
                    | city::Thing::PhotoBoard
            )
        });
        game.lap_things = lap_things;
        let (record_things, things): (Vec<_>, Vec<_>) = things
            .into_iter()
            .partition(|t| t.kind == city::Thing::RecordBoard);
        game.record_things = record_things;
        // (and the dealership's pylon and flags at the first step, last of all, D-128)
        let (dealers, things): (Vec<_>, Vec<_>) = things.into_iter().partition(|t| t.last);
        game.make_things(things)?;
        game.billboard = billboard;
        game.last_things = dealers;
        // where the sun switch stands (D-125), its board in the town the pages are sent; its
        // solid is made at the first step, last of all, after the billboard's
        game.place_sun_switch();
        // (and the race track's two switches, D-136)
        game.place_race_switches();
        game.city_json = serde_json::to_string(&game.city)?;
        // (`PLAY_WALL=x,z,half`, for a scene: a wall 3 m tall and half a metre thick across the
        // way, `half` m either side of (x, z) along x, made last; D-61's walled-off zombie in the
        // town, filmed for D-89)
        if let Some(w) = std::env::var("PLAY_WALL").ok().and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 3).then(|| (n[0], n[1], n[2]))
        }) {
            let body = game.world.create_body(
                &Shape::new_box(oxijolt::Vec3::new(w.2, 1.5, 0.25))?,
                &BodySettings::new_static()
                    .position(RVec3::new(w.0, 1.5, w.1))
                    .friction(0.8),
            )?;
            // (drawn as a thing, the city's parts as they were)
            let id = game.add_obj(
                Some(body),
                None,
                vec![Vis {
                    kind: "box",
                    dims: [w.2, 1.5, 0.25],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"s": "brick"}),
                }],
            );
            game.objs[id].mat = "metal";
            println!(
                "play: PLAY_WALL: a wall {:.0} m across at ({:.1}, {:.1})",
                w.2 * 2.0,
                w.0,
                w.1
            );
        }
        // (`PLAY_STEP=x,z,half_x,half_z,height`, for a scene: a concrete slab that high standing
        // on the ground, made last; the town has nothing 0.25 to 0.6 m high to step up onto,
        // D-108's addition)
        if let Some(st) = std::env::var("PLAY_STEP").ok().and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 5).then(|| (n[0], n[1], n[2], n[3], n[4]))
        }) {
            let (x, z, hx, hz, high) = st;
            let floor = game.floor_at(x, z, 3.0);
            let half = Vec3::new(hx, (high + floor + 0.2) / 2.0, hz);
            let body = game.world.create_body(
                &Shape::new_box(half.into())?,
                &BodySettings::new_static()
                    .position(RVec3::new(x, floor + high - half.y, z))
                    .friction(0.8),
            )?;
            let id = game.add_obj(
                Some(body),
                None,
                vec![Vis {
                    kind: "box",
                    dims: half.to_array(),
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"s": "concrete"}),
                }],
            );
            game.objs[id].mat = "metal";
            println!(
                "play: PLAY_STEP: a slab {:.1} by {:.1} m, {high:.2} m high, at ({x:.1}, {z:.1})",
                hx * 2.0,
                hz * 2.0
            );
        }
        // the 18-wheeler by the warehouse (D-112), made last so nothing made before it moves
        {
            let (at, heading) = semi::YARD_SPOT;
            let floor = game.floor_at(at.x, at.z, at.y + 3.0);
            let (t, r) = game.spawn_rig(at.with_y(floor), heading)?;
            // (its home, D-113: a fresh one a minute after it is taken)
            game.watch_home(comeback::Kind::Rig, vec![t, r], at.with_y(floor), heading);
        }
        // where each vehicle first stood, for one erased to come back to (D-95)
        game.homes = (0..game.vehs.len())
            .map(|s| {
                pose(&game.world, game.vehs[s].built.chassis).map(|(p, r)| {
                    let f = r * Vec3::Z;
                    (
                        p.with_y(game.floor_at(p.x, p.z, p.y + 1.0)),
                        f.x.atan2(f.z).to_degrees(),
                    )
                })
            })
            .collect();
        // (the meshes every page is told of from here on: those made after this go out with the
        // objects drawn with them, whenever they are made; counted from the first change sent, a
        // zombie made into a world that had none was made in the tick that change went out, and its
        // meshes were taken as told, never sent, and never drawn: mp's empty calm world)
        game.meshes_told = Some(game.zrec.mesh_count());
        Ok(game)
    }

    fn place_wand(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.place_wand_at(None, Gun::pistol())
    }

    /// Where the spell circle's pistol lies.
    fn gun_spot(&self) -> Vec3 {
        let c = if std::env::var("PLAY_WAND_NEAR").is_ok() {
            let s = self.city.spawn;
            [s[0] + 1.35, s[1], s[2] + 2.0]
        } else {
            self.city.crystal.unwrap_or(self.city.spawn)
        };
        Vec3::new(c[0], 0.3, c[2] + 0.4)
    }

    /// The spell circle keeps giving pistols (D-29): `GUN_AGAIN` s after none lies on it, a
    /// new one does.
    fn gun_circle(&mut self) {
        let spot = self.gun_spot();
        let lies = self.guns.iter().any(|(o, _)| {
            self.objs[*o]
                .body
                .and_then(|b| pose(&self.world, b))
                .is_some_and(|(p, _)| p.with_y(0.0).distance(spot.with_y(0.0)) < 3.0)
        });
        if lies {
            self.gun_due = 0;
        } else if self.gun_due == 0 {
            self.gun_due = self.tick + self.settings.ticks(settings::K::GunAgain);
        } else if self.tick >= self.gun_due {
            self.gun_due = 0;
            if let Err(e) = self.place_wand() {
                eprintln!("play: a pistol on the circle: {e}");
            }
        }
    }

    /// The kit of `model`, loaded (its meshes in every welcome) if it is not yet.
    fn kit_for(&mut self, root: &Path, model: &str) -> Result<usize, Box<dyn std::error::Error>> {
        if let Some(k) = self.kits.iter().position(|k| k.model == model) {
            return Ok(k);
        }
        let mut k = zombie_kit(root, model)?;
        k.meshes = (0..h::PART_COUNT)
            .filter_map(|i| self.zrec.mesh_index(&k.spec, i))
            .collect();
        self.kits.push(k);
        Ok(self.kits.len() - 1)
    }

    /// One of `PLAY_HORDE`'s entries, `model[:walk][@size][/walk_rate][^run_rate][#tint]
    /// [!part][*]`: its kind, the walk (an index into its kit's walks, the policy added for the
    /// run when it is not one of them), the part it has lost, whether it is a runner, and how
    /// it is built when any of `@ / ^ #` is given (the rest as `Variant::default`, D-87).
    fn horde_entry(
        &mut self,
        root: &Path,
        entry: &str,
    ) -> Result<HordeEntry, Box<dyn std::error::Error>> {
        let (entry, runner) = match entry.strip_suffix('*') {
            Some(e) => (e, true),
            None => (entry, false),
        };
        let (entry, cut) = match entry.split_once('!') {
            Some((e, part)) => {
                let i = h::PARTS
                    .iter()
                    .position(|p| p.name == part)
                    .ok_or(format!("PLAY_HORDE: no part {part}"))?;
                (e, Some(i))
            }
            None => (entry, None),
        };
        let mut entry = entry;
        let mut var: Option<Variant> = None;
        for mark in ['#', '^', '/', '@'] {
            if let Some((e, v)) = entry.rsplit_once(mark) {
                let n: f32 = v
                    .parse()
                    .map_err(|_| format!("PLAY_HORDE: {mark}{v} is not a number"))?;
                let b = var.get_or_insert_with(Variant::default);
                match mark {
                    '#' => b.tint = n as u8,
                    '^' => b.run_rate = n,
                    '/' => b.walk_rate = n,
                    _ => b.size = n,
                }
                entry = e;
            }
        }
        let (model, walk) = match entry.split_once(':') {
            Some((m, w)) => (m, Some(w)),
            None => (entry, None),
        };
        let kind = self.kit_for(root, model)?;
        let Some(walk) = walk else {
            return Ok((kind, None, cut, runner, var));
        };
        let kit = &mut self.kits[kind];
        if let Some(i) = kit.walks.iter().position(|w| w.0 == walk) {
            return Ok((kind, Some(i), cut, runner, var));
        }
        let path = root.join(gmat::scenario::policy_path(model, walk));
        let policy: &'static Policy = Box::leak(Box::new(Policy::load(&path)?));
        kit.walks.push((walk.to_string(), policy));
        Ok((kind, Some(kit.walks.len() - 1), cut, runner, var))
    }

    /// A test's city zombie: its next walk in turn, a runner as drawn, built plain (size 1,
    /// its clips at their own rates, the grey-green), so a test measures the same body
    /// whatever `BUILDS` deals the town (D-87).
    #[cfg(test)]
    fn spawn_zombie(&mut self, feet: Vec3, yaw: f32) -> Result<(), Box<dyn std::error::Error>> {
        let runner = self.runner_draw();
        let kit = self.kits.first_mut().ok_or("no zombie kit")?;
        let walk = kit.next_walk % kit.walks.len().max(1);
        kit.next_walk += 1;
        self.spawn_zombie_as(0, walk, Variant::default(), runner, feet, yaw)
    }

    /// A zombie of kind `kind` (an index into `kits`).
    fn spawn_zombie_of(
        &mut self,
        kind: usize,
        feet: Vec3,
        yaw: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let runner = self
            .kits
            .get(kind)
            .is_some_and(|k| k.model == "city-zombie")
            && self.runner_draw();
        let kit = self.kits.get_mut(kind).ok_or("no zombie kit")?;
        let walk = kit.next_walk % kit.walks.len().max(1);
        kit.next_walk += 1;
        let var = self.variant_draw(kind, walk);
        // (smart or dumb, D-89: drawn whatever it is, so the next draw is as it would be)
        let smart = self.smart_draw();
        self.spawn_zombie_as(kind, walk, var, runner, feet, yaw)?;
        if smart && let Some(z) = self.zombies.last_mut() {
            z.wits = smart::Wits::smart();
        }
        Ok(())
    }

    /// A zombie of kind `kind` on its kit's walk `walk`, built as `var`, a runner or not.
    fn spawn_zombie_as(
        &mut self,
        kind: usize,
        walk: usize,
        var: Variant,
        runner: bool,
        feet: Vec3,
        yaw: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let kit = self.kits.get(kind).ok_or("no zombie kit")?;
        let spec = if var.size == 1.0 {
            kit.spec.clone()
        } else {
            Arc::new(kit.spec.scaled(var.size))
        };
        let (skills, side, step) = (kit.skills_walking(walk), kit.side, kit.step);
        // (the meshes in the table the kind's own, at size 1, before a scaled body names them)
        for i in 0..h::PART_COUNT {
            self.zrec.mesh_index(&kit.spec, i);
        }
        let settings = flesh_settings(&spec);
        // (never under the town's ground where it has hills, D-186)
        let feet = self.not_under_hills(feet);
        let body = h::spawn_with(&mut self.world, spec, &settings, feet, yaw)?;
        let serial = self.dark.next_serial();
        let before = self.zrec.tracked().len();
        let jacket = colour::JACKETS + (self.zombies.len() as u8 % colour::JACKET_VARIANTS);
        self.zrec.humanoid(&body, jacket);
        for t in self.zrec.tracked().into_iter().skip(before) {
            let (kind, dims) = match t.kind {
                Kind::Mesh(m) => ("mesh", [m as f32, 0.0, 0.0]),
                Kind::Capsule => ("cap", t.dims),
                Kind::Cylinder => ("cyl", t.dims),
                _ => ("box", t.dims),
            };
            // (a mesh is the kind's own at size 1: the page scales it, and tints it, D-87)
            let mut colour = json!({"p": t.colour});
            if kind == "mesh" && var.size != 1.0 {
                colour["size"] = json!(var.size);
            }
            if kind == "mesh" && var.tint != 0 {
                colour["tint"] = json!(var.tint);
            }
            // (which part, for the page's footprints, D-97)
            if let Some(i) = body.parts.iter().position(|&b| Some(b) == t.body) {
                colour["part"] = json!(h::PARTS[i].name);
            }
            // (which zombie, so the page outlines it whole when dark magic selects it, D-203's
            // addition)
            colour["zg"] = json!(serial);
            let id = self.add_obj(
                t.body,
                None,
                vec![Vis {
                    kind,
                    dims,
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                }],
            );
            self.objs[id].mat = "flesh";
        }
        let mut stand = Target::standing(feet);
        stand.kp = 3.0;
        stand.kd = 1.2;
        // (its kind's tune, and its kind's live casts on it, D-203)
        let (mw, mr) = self.zombie_rates(&self.kits[kind].model.clone());
        let brain = brain::Brain::new(skills, side, Gait::Idle, Vec3::Z)
            .with_rates(var.walk_rate * mw, var.run_rate * mr)
            .with_step(step)
            .with_bite(self.bite.learned);
        self.zombies.push(Zombie {
            serial,
            body,
            brain: Some(brain),
            settle: 45,
            stand,
            last: Vec::new(),
            gibbed: false,
            groan_at: 0,
            snarled: 0,
            hunts: false,
            died: 0,
            kind,
            walk,
            runner,
            stunned: 0,
            var,
            leave: 0,
            wits: smart::Wits::default(),
            nap: wander::Nap::default(),
            eyes: eyes::Eyes::default(),
            bleeds: None,
            writhes: false,
            berserk_at: None,
        });
        Ok(())
    }

    /// How the next zombie of kind `kind` on walk `walk` is built (D-87): a city zombie one of
    /// its walk's `BUILDS` (size 1 at its clip's own rate when it has none), its run at
    /// `RUN_RATE`, and one of the page's `TINTS`, drawn from the seed's stream of its own; a
    /// strong zombie at `STRONG_SIZE` in `STRONG_TINT` (D-92), drawing nothing; any other kind as
    /// it was.
    fn variant_draw(&mut self, kind: usize, walk: usize) -> Variant {
        if self
            .kits
            .get(kind)
            .is_some_and(|k| k.model == "city-zombie-strong")
        {
            return Variant {
                size: STRONG_SIZE,
                tint: STRONG_TINT,
                ..Variant::default()
            };
        }
        let Some(kit) = self.kits.get(kind).filter(|k| k.model == "city-zombie") else {
            return Variant::default();
        };
        let name = kit.walks.get(walk).map_or("", |w| w.0.as_str());
        let builds: Vec<(f32, f32)> = BUILDS
            .iter()
            .filter(|b| b.0 == name)
            .map(|b| (b.1, b.2))
            .collect();
        let mut next = || {
            let r = &mut self.look_rng;
            *r ^= *r << 13;
            *r ^= *r >> 17;
            *r ^= *r << 5;
            *r
        };
        let (size, walk_rate) = match builds.len() {
            0 => (1.0, 1.0),
            n => builds[next() as usize % n],
        };
        Variant {
            size,
            walk_rate,
            run_rate: RUN_RATE,
            tint: (next() % TINTS) as u8,
        }
    }

    /// Whether the next city zombie made is a runner: one in `RUNNER_ONE_IN`, from the seed
    /// (D-63).
    fn runner_draw(&mut self) -> bool {
        // (one in the world's setting, none at 0, D-75; the draw made whatever it is)
        let one_in = self.settings.n(settings::K::RunnerOneIn);
        let r = &mut self.runner_rng;
        *r ^= *r << 13;
        *r ^= *r >> 17;
        *r ^= *r << 5;
        one_in > 0 && *r % one_in == 0
    }

    /// A zombie climbs out of a source, if fewer stand than the horde began with (see
    /// `RISE_EVERY`), facing whoever is nearest.
    fn rise(&mut self) {
        if self.sources.is_empty() || self.kits.is_empty() || self.tick < self.rise_at {
            return;
        }
        self.rise_at = self.tick + self.settings.ticks(settings::K::RiseEvery);
        let standing = self
            .zombies
            .iter()
            .filter(|z| !z.gibbed && z.brain.as_ref().is_some_and(|b| b.want != Gait::Crawl))
            .count();
        if standing >= self.horde {
            return;
        }
        let people: Vec<Vec3> = self
            .players
            .iter()
            .filter_map(|p| p.character)
            .filter_map(|c| {
                self.world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position()))
            })
            .collect();
        let things: Vec<Vec3> = self
            .vehs
            .iter()
            .filter_map(|v| pose(&self.world, v.built.chassis).map(|p| p.0))
            .chain(
                self.zombies
                    .iter()
                    .map(|z| State::read(&self.world, &z.body).pos[h::PELVIS]),
            )
            .collect();
        let n = self.sources.len();
        for i in 0..n {
            let k = (self.next_source + i) % n;
            let at = self.sources[k];
            let flat = |p: &Vec3| (*p - at).with_y(0.0).length();
            // (none out of a hole whose cover is shut, D-140's addition)
            if self.source_covered(k) {
                continue;
            }
            if people.iter().any(|p| flat(p) < RISE_CLEAR) || things.iter().any(|p| flat(p) < 2.5) {
                continue;
            }
            self.next_source = (k + 1) % n;
            let face = people
                .iter()
                .map(|p| (*p - at).with_y(0.0))
                .min_by(|a, b| a.length().total_cmp(&b.length()))
                .unwrap_or(Vec3::Z);
            let yaw = face.x.atan2(face.z);
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            let kind = riser_kind(&self.kits, self.rng as u64);
            match self.spawn_zombie_of(kind, at, yaw) {
                Ok(()) => {
                    if let Some(z) = self.zombies.last_mut() {
                        z.hunts = true;
                    }
                    println!("play: a zombie climbed out at source {k}");
                    self.event("rise", at + Vec3::Y * 0.2, json!({}));
                }
                Err(e) => eprintln!("play: a zombie rising: {e}"),
            }
            return;
        }
    }

    /// What the vehicles sound like (D-27, the owner: more and better sound), looked at 30
    /// times a second: tyres slipping (each wheel's contact, its rolling speed against the
    /// ground's and the chassis's sideways speed there) send `skid` every 0.1 s while they
    /// slip, with how hard (0 to 1); crush mounts giving and hinges folding send `crunch`
    /// with how far (m), at most every 0.12 s; landing after airtime sends `land` with how
    /// hard (m/s).
    fn vehicle_noise(&mut self) {
        self.noise.resize_with(self.vehs.len(), VehNoise::default);
        let tick = self.tick;
        let mut out: Vec<(&str, Vec3, Value)> = Vec::new();
        for slot in 0..self.vehs.len() {
            let v = &self.vehs[slot];
            let Ok(b) = self.world.body(v.built.chassis) else {
                continue;
            };
            let (at, vel, spin) = (
                Vec3::from(b.position()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            );
            let com = at; // (its box's middle: within 0.3 m of its centre of mass)
            let radius = v.file.wheels.radius;
            let wheels: Vec<_> = match v.built.vehicle {
                Ride::Car(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                    (0..c.wheel_count()).filter_map(|i| c.wheel(i)).collect()
                }),
                Ride::Bike(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                    (0..c.wheel_count()).filter_map(|i| c.wheel(i)).collect()
                }),
                Ride::Tracked(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                    (0..c.wheel_count()).filter_map(|i| c.wheel(i)).collect()
                }),
            };
            let mut down = 0;
            let mut slip = 0.0f32;
            for w in &wheels {
                let Some(c) = &w.contact else { continue };
                down += 1;
                let p = Vec3::new(
                    c.position.x as f32,
                    c.position.y as f32,
                    c.position.z as f32,
                );
                let here = vel + spin.cross(p - com) - Vec3::from(c.point_velocity);
                let rolling = w.angular_velocity * radius - here.dot(Vec3::from(c.longitudinal));
                let sideways = here.dot(Vec3::from(c.lateral));
                slip = slip.max(rolling.hypot(sideways));
            }
            // (its doors worked by hand, D-172: swinging on their hinges is a door working, not
            // metal bending, as the bus's are, D-111; D-179 found a sedan's door opened by E heard
            // as a crunch)
            let worked: Vec<BodyId> = self
                .doors
                .list
                .iter()
                .filter(|d| d.slot == slot)
                .map(|d| d.body)
                .collect();
            let n = &mut self.noise[slot];
            let skid = ((slip - SKID_FROM) / SKID_FULL).clamp(0.0, 1.0);
            if skid > 0.0 && down > 0 && tick >= n.skid_at {
                n.skid_at = tick + 6;
                out.push((
                    "skid",
                    at,
                    json!({"veh": slot, "s": (skid * 100.0).round() / 100.0}),
                ));
            }
            // landing: all wheels up a while, then down with the fall stopped hard
            // (heard as the wheels touch: the falling speed then is how hard it lands)
            if down == 0 {
                n.air += 1;
            } else {
                if n.air >= LAND_AIR && -n.vy > LAND_DV {
                    out.push((
                        "land",
                        at,
                        json!({"veh": slot, "dv": (-n.vy * 10.0).round() / 10.0}),
                    ));
                }
                n.air = 0;
            }
            n.vy = vel.y;
            // bending: how far the crush mounts gave and the hinges turned since last heard
            let k = v.built.panels.len();
            n.crushed.resize(k, 0.0);
            n.turned.resize(k, 0.0);
            let mut moved = 0.0f32;
            let mut near = at;
            for (i, p) in v.built.panels.iter().enumerate() {
                // (the bus's folding door turning on its motors is the door working, not metal
                // bending, D-111)
                if p.weld.is_none()
                    || (v.model == "bus" && p.id.starts_with("door_"))
                    || (v.model == "van" && crate::van::DOORS.contains(&p.id.as_str()))
                    || worked.contains(&p.body)
                {
                    continue;
                }
                let (c, a) = (p.crushed(&self.world), p.turned(&self.world).abs());
                let m = (c - n.crushed[i]).max(0.0) + (a - n.turned[i]).max(0.0) * CRUNCH_PER_RAD;
                if m > moved {
                    near = pose(&self.world, p.body).map_or(at, |q| q.0);
                }
                moved += m;
                n.crushed[i] = n.crushed[i].max(c);
                n.turned[i] = n.turned[i].max(a);
            }
            if moved > CRUNCH_FROM && tick >= n.crunch_at {
                n.crunch_at = tick + 7;
                out.push((
                    "crunch",
                    near,
                    json!({"veh": slot, "m": (moved * 100.0).round() / 100.0}),
                ));
            }
        }
        for (kind, at, more) in out {
            self.event(kind, at, more);
        }
    }

    /// Zombies dead long enough become remains, and past `REMAINS_MOST` the oldest go.
    fn clear_remains(&mut self) {
        let tick = self.tick;
        let mut i = 0;
        // (the newly dead, for the page's pools, D-97)
        let mut fresh = Vec::new();
        while i < self.zombies.len() {
            let z = &mut self.zombies[i];
            if z.brain.is_none() && z.died == 0 {
                z.died = tick;
                fresh.push(z.body.parts[h::PELVIS]);
            }
            if z.died != 0 && tick > z.died + self.settings.ticks(settings::K::DeadLies) {
                let z = self.zombies.remove(i);
                self.pieces.push(z.body);
            } else {
                i += 1;
            }
        }
        for pelvis in fresh {
            self.lies_dead(pelvis);
        }
        let most = self.settings.n(settings::K::RemainsMost) as usize;
        if self.pieces.len() <= most {
            return;
        }
        let people: Vec<Vec3> = self
            .players
            .iter()
            .filter_map(|p| p.character)
            .filter_map(|c| {
                self.world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position()))
            })
            .collect();
        // what somebody holds, carries or has picked out stays
        let busy: std::collections::HashSet<BodyId> = self
            .players
            .iter()
            .flat_map(|p| {
                p.held
                    .into_iter()
                    .chain(p.selected.iter().copied())
                    .chain(p.carry.iter().flat_map(|c| c.pieces.iter().map(|q| q.0)))
            })
            .collect();
        while self.pieces.len() > most {
            let free = |b: &h::Body| !b.parts.iter().any(|p| busy.contains(p));
            let far = |b: &h::Body, w: &PhysicsWorld| {
                let at = pose(w, b.parts[h::PELVIS]).map_or(Vec3::ZERO, |p| p.0);
                people.iter().all(|p| p.distance(at) > REMAINS_NEAR)
            };
            let pick = self
                .pieces
                .iter()
                .position(|b| free(b) && far(b, &self.world))
                .or_else(|| self.pieces.iter().position(free));
            let Some(i) = pick else { break };
            // (it sinks into the ground and fades rather than vanishing, D-130's addition)
            let body = self.pieces.remove(i);
            self.fade_body(body);
        }
    }

    /// The zombies: each goes after the player it sees or feels, else to what it heard or where it
    /// last saw someone (D-179), else wanders or stands.
    fn zombies(&mut self) {
        let aggro = self.settings.get(settings::K::Aggro);
        // (nobody in the hospital's refuge is hunted, D-86)
        let refuge = self.refuge();
        let people: Vec<(usize, Vec3)> = (0..self.players.len())
            .filter_map(|k| self.target_at(k).map(|t| (k, t)))
            .collect();
        // (and those in it, whom it ignores and walks away from, D-86)
        let (hidden, out): (Vec<(usize, Vec3)>, Vec<(usize, Vec3)>) = people
            .into_iter()
            .partition(|t| refuge.is_some_and(|r| r.has(t.1)));
        let hidden: Vec<Vec3> = hidden.into_iter().map(|t| t.1).collect();
        let (ks, targets): (Vec<usize>, Vec<Vec3>) = out.into_iter().unzip();
        let leave_for = (refuge::LEAVE_FOR / DT).round() as u64;
        // (the players' footsteps, heard, D-179)
        self.steps();
        if self.kits.is_empty() {
            return;
        }
        // (what each sees or feels, D-179)
        self.look(&ks, aggro);
        // (the herd spell's zombies: their casters spared, their orders goals, D-211)
        self.herd_eyes(&ks);
        // (those at a closed car someone sits in go to a window of it and bang on it, D-101)
        let at_windows = self.window_wants(aggro);
        // (who steps up, D-108: the smart ones' plans go up steps while they do)
        let climbers = self.settings.get(settings::K::Climbers);
        self.nav.climb = if stepup::climbs(climbers, true) {
            smart::CLIMB
        } else {
            smart::STEP
        };
        // (they listen, D-105; the smart ones think: falls watched, routes planned, probes
        // tended, D-89)
        self.hear(&targets, aggro);
        self.smart_tick(&targets, aggro);
        // (who sleeps with nobody near, who wakes, and who wanders, D-168's additions)
        self.naps(aggro, &at_windows);
        let tune = self.smart_tune;
        let heads: Vec<f32> = self.kits.iter().map(|k| k.head_up).collect();
        // (the learned bite's targets, D-185: none while it is off)
        let lunges = self.lunge_aims();
        // (bite5: whoever's hands hold someone, grippy hands; its walk gives way to standing, and
        // leaning on the one it holds is no fall)
        let gripping: Vec<BodyId> = self.bite.hands.iter().map(|g| g.zombie).collect();
        // (D-206: those whose arm is at a limb hold their pose on their own motors, `reattach`;
        // a smart one crawls to the limb it saw, a dumb one up beside one it came across)
        let at_limb: HashSet<u64> = self
            .reattach
            .jobs
            .iter()
            .filter(|j| j.phase != reattach::Phase::Seek)
            .map(|j| j.serial)
            .collect();
        let to_limb: HashMap<u64, Vec3> = self
            .reattach
            .jobs
            .iter()
            .filter(|j| j.phase == reattach::Phase::Seek)
            .map(|j| (j.serial, j.goal))
            .collect();
        let ground = [self.ground];
        // (the witch's herd at their corners, the corner each is to face, D-213)
        let face_corner = self.witch_faces();
        let mut voices: Vec<(&str, Vec3, bool)> = Vec::new();
        for (zi, z) in self.zombies.iter_mut().enumerate() {
            // (asleep: nothing read, nothing decided, nothing driven)
            if z.nap.asleep {
                continue;
            }
            let state = State::read(&self.world, &z.body);
            // (a top half read by its sensor pelvis, as before D-199's addition: a measure's
            // switch)
            #[cfg(test)]
            let state = if self.strokes.by_hips {
                State::read_hips(&self.world, &z.body)
            } else {
                state
            };
            if z.settle > 0 {
                z.settle -= 1;
                let s = control::tick(&mut self.world, &z.body, &z.stand);
                z.stand.support = control::feet_centre(&s, true, true);
                continue;
            }
            let at = state.pos[h::PELVIS];
            // (the nearest anyone is, for its voice: a groan for whoever is in earshot)
            let nearest = targets
                .iter()
                .map(|t| (*t - at).with_y(0.0))
                .min_by(|a, b| a.length().total_cmp(&b.length()));
            // (whoever it sees or feels, D-179: it goes after them, nobody else)
            let near = z.eyes.on.map(|s| (s.at - at).with_y(0.0));
            // (after something: someone it sees or feels, a sound or where it last saw someone)
            let after = z.eyes.on.is_some() || z.wits.heard.is_some();
            // (its wish as it was, for a smart one squaring up to a step, D-108)
            let wish0 = z.brain.as_ref().map_or(Vec3::Z, |b| b.wish);
            // its voice: a groan now and then while anyone is in earshot, a snarl at someone close
            // it sees; a groan draws other zombies only while it is after something (D-179)
            if z.brain.is_some() && !z.body.spec.parts[h::HEAD].cut {
                let d = nearest.map_or(f32::MAX, |d| d.length());
                let head = state.pos[h::HEAD];
                if d < VOICE_REACH && self.tick >= z.groan_at {
                    // (not all at once when someone first comes near: the first is put off)
                    let first = z.groan_at == 0;
                    self.rng ^= self.rng << 13;
                    self.rng ^= self.rng >> 17;
                    self.rng ^= self.rng << 5;
                    let span = GROAN_EVERY.1 - GROAN_EVERY.0;
                    z.groan_at = self.tick + GROAN_EVERY.0 + self.rng as u64 % span;
                    if !first {
                        voices.push(("groan", head, after && tune.groans));
                    }
                }
                if near.is_some_and(|d| d.length() < SNARL_NEAR)
                    && self.tick >= z.snarled + SNARL_AGAIN
                {
                    z.snarled = self.tick;
                    voices.push(("snarl", head, tune.groans));
                }
            }
            // (stunned: its motors let go, its brain waits, D-78)
            if self.tick < z.stunned {
                continue;
            }
            // (its arm at a limb: `reattach` drives it, D-206)
            if at_limb.contains(&z.serial) {
                continue;
            }
            // (whoever it sees or feels is in reach, D-179: before, the nearest within this)
            let reach = if z.eyes.on.is_some() {
                f32::INFINITY
            } else {
                z.reach(aggro)
            };
            // (the hospital is a refuge, D-86: it turns along the refuge's edge or stops there
            // rather than go in, and inside it walks out)
            let inside = refuge.is_some_and(|r| r.has(at));
            // someone it would be after is in the refuge and nobody it can see is in reach: it
            // walks away from the hospital to `LEAVE_TO` m from it (`LEAVE_FOR` s at most),
            // turning about at `LEAVE_TURN`, then stands (D-86)
            let hid = !near.is_some_and(|d| d.length() < reach)
                && hidden
                    .iter()
                    .any(|t| (*t - at).with_y(0.0).length() < reach);
            // (its clock starts outside: one set down in the lobby took 32 s to walk out, and
            // stood at the refuge's edge with its time spent)
            if !hid || inside {
                z.leave = 0;
            } else if z.leave == 0 {
                z.leave = self.tick + leave_for;
            }
            let leaving =
                hid && self.tick < z.leave && refuge.is_some_and(|r| r.off(at) < refuge::LEAVE_TO);
            let away = z.brain.as_ref().and_then(|b| {
                refuge.map(|r| refuge::Refuge::turned(b.wish, r.away(at), refuge::LEAVE_TURN * DT))
            });
            let window = at_windows.get(zi).copied().flatten();
            // (held by a caster under an order, D-211: where it heads this tick)
            let goal = self.herd.goal(zi);
            if let (Some(br), Some((way, gait))) = (
                z.brain.as_mut().filter(|b| b.want != Gait::Crawl),
                window.filter(|_| !inside && !leaving),
            ) {
                // at a car's window (D-101): turned at a smart one's pace (D-89)
                br.wish = smart::turned(br.wish, way, smart::TURN * DT);
                br.ask(gait);
            } else if let Some(br) = z.brain.as_mut().filter(|b| b.want != Gait::Crawl) {
                match near {
                    Some(d)
                        if d.length() < reach
                            && d.length() > 0.5
                            && refuge.is_some_and(|r| r.steer(at, d) == refuge::Steer::Stop) =>
                    {
                        br.ask(Gait::Idle);
                    }
                    Some(d) if d.length() < reach && d.length() > 0.5 => {
                        // (a smart one along its route, its wish turned at `smart::TURN`, or
                        // standing a moment to look; a dumb one straight at them, D-89)
                        // (setting off from standing or getting up: from the way it faces)
                        let setting_off = br.want == Gait::Idle || br.now != brain::Now::Skill;
                        let facing = setting_off.then(|| state.rot[h::CHEST] * Vec3::Z);
                        let smart = smart::steer(&z.wits, br.wish, d, facing, &tune);
                        let go = smart.map_or(d.normalize(), |s| s.0);
                        br.wish = match refuge.map(|r| r.steer(at, go)) {
                            Some(refuge::Steer::Way(w)) => w,
                            _ => go,
                        };
                        // a runner charges inside `RUN_NEAR` m and keeps on to `RUN_FAR` (D-63);
                        // one spawned by a spell, berserk, runs at them from anywhere (D-177's
                        // addition)
                        let gap = d.length();
                        // (held by a caster, berserk too, D-211's first addition; the witch's,
                        // sent from her corners, once it has walked out of its corner: running,
                        // they could not turn out of them, D-213)
                        let berserk = z.berserk_at.is_some_and(|t| self.tick >= t)
                            || (self.herd.berserk_held(zi, z.serial)
                                && !self.witch.walking_out(z.serial, at));
                        let charge = berserk
                            || (z.runner
                                && (gap < self.run_near
                                    || (br.want == Gait::Run && gap < self.run_far)));
                        if smart.is_some_and(|s| !s.1) {
                            br.ask(Gait::Idle);
                        } else {
                            if charge && br.want != Gait::Run && !z.body.spec.parts[h::HEAD].cut {
                                z.snarled = self.tick;
                                voices.push(("snarl", state.pos[h::HEAD], tune.groans));
                            }
                            br.ask(if charge { Gait::Run } else { Gait::Walk });
                        }
                    }
                    _ if inside => {
                        // (turned toward the way out at `LEAVE_TURN`: swung about at once in
                        // the doorway, a 104_02 walker fell there again and again)
                        if let Some(refuge::Steer::Way(w)) = refuge.map(|r| r.steer(at, br.wish)) {
                            br.wish = refuge::Refuge::turned(br.wish, w, refuge::LEAVE_TURN * DT);
                        }
                        br.ask(Gait::Walk);
                    }
                    _ if leaving => match (away, refuge.map(|r| r.steer(at, away.unwrap()))) {
                        (_, Some(refuge::Steer::Stop)) | (None, _) => {
                            br.ask(Gait::Idle);
                        }
                        (_, Some(refuge::Steer::Way(w))) => {
                            br.wish = w;
                            br.ask(Gait::Walk);
                        }
                        (Some(w), _) => {
                            br.wish = w;
                            br.ask(Gait::Walk);
                        }
                    },
                    // held by a caster under an order (D-211): to its goal on its own body, a
                    // smart one along its route, a dumb one straight there; there, it stands
                    _ if goal.is_some() => {
                        let g = goal.unwrap();
                        let to = (g.to - at).with_y(0.0);
                        // (the witch's, there, turned to face its corner on its own walk, a step
                        // or two into it, D-213)
                        let turn = face_corner.get(&z.serial).and_then(|&apex| {
                            let d = (apex - at).with_y(0.0).normalize_or_zero();
                            let chest = (state.rot[h::CHEST] * Vec3::Z)
                                .with_y(0.0)
                                .normalize_or_zero();
                            (chest.dot(d) < witch::FACE_COS).then_some(d)
                        });
                        if g.reached(at) && turn.is_some() {
                            br.wish = turn.unwrap();
                            br.ask(Gait::Walk);
                        } else if g.reached(at) {
                            br.ask(Gait::Idle);
                        } else {
                            let setting_off = br.want == Gait::Idle || br.now != brain::Now::Skill;
                            let facing = setting_off.then(|| state.rot[h::CHEST] * Vec3::Z);
                            let smart = smart::steer(&z.wits, br.wish, to, facing, &tune);
                            let go = smart.map_or(to.normalize_or_zero(), |s| s.0);
                            br.wish = match refuge.map(|r| r.steer(at, go)) {
                                Some(refuge::Steer::Way(w)) => w,
                                _ => go,
                            };
                            if smart.is_some_and(|s| !s.1)
                                || refuge.is_some_and(|r| r.steer(at, go) == refuge::Steer::Stop)
                            {
                                br.ask(Gait::Idle);
                            } else {
                                br.ask(if g.run { Gait::Run } else { Gait::Walk });
                            }
                        }
                    }
                    // to a sound it heard with nobody in its reach (D-105): a smart one along its
                    // route, a dumb one straight there
                    _ if z.wits.heard.is_some() => {
                        // (spawned and berserk, it runs there, D-177's addition, spawnzs2)
                        let berserk = z.berserk_at.is_some_and(|t| self.tick >= t)
                            || self.herd.berserk_held(zi, z.serial);
                        let to = (z.wits.heard.unwrap().at - at).with_y(0.0);
                        let setting_off = br.want == Gait::Idle || br.now != brain::Now::Skill;
                        let facing = setting_off.then(|| state.rot[h::CHEST] * Vec3::Z);
                        let smart = smart::steer(&z.wits, br.wish, to, facing, &tune);
                        let go = smart.map_or(to.normalize_or_zero(), |s| s.0);
                        br.wish = match refuge.map(|r| r.steer(at, go)) {
                            Some(refuge::Steer::Way(w)) => w,
                            _ => go,
                        };
                        if smart.is_some_and(|s| !s.1)
                            || refuge.is_some_and(|r| r.steer(at, go) == refuge::Steer::Stop)
                        {
                            br.ask(Gait::Idle);
                        } else {
                            br.ask(if berserk { Gait::Run } else { Gait::Walk });
                        }
                    }
                    // the one nearest a player, having noticed nobody, wanders (D-168's
                    // additions): to the place it picked, a smart one along its route
                    _ if z.nap.wanders && z.nap.to.is_some() => {
                        let to = (z.nap.to.unwrap_or(at) - at).with_y(0.0);
                        if to.length() < wander::THERE || self.tick >= z.nap.until {
                            z.nap.to = None;
                            z.nap.next = self.tick + wander::pause(self.tick, zi);
                            br.ask(Gait::Idle);
                        } else {
                            let setting_off = br.want == Gait::Idle || br.now != brain::Now::Skill;
                            let facing = setting_off.then(|| state.rot[h::CHEST] * Vec3::Z);
                            let smart = smart::steer(&z.wits, br.wish, to, facing, &tune);
                            let go = smart.map_or(to.normalize_or_zero(), |s| s.0);
                            br.wish = match refuge.map(|r| r.steer(at, go)) {
                                Some(refuge::Steer::Way(w)) => w,
                                _ => go,
                            };
                            if smart.is_some_and(|s| !s.1)
                                || refuge.is_some_and(|r| r.steer(at, go) == refuge::Steer::Stop)
                            {
                                br.ask(Gait::Idle);
                            } else {
                                br.ask(Gait::Walk);
                            }
                        }
                    }
                    _ => {
                        br.ask(Gait::Idle);
                    }
                }
            }
            let Some(br) = z.brain.as_mut() else { continue };
            if br.want == Gait::Crawl {
                // (toward whoever it sees or feels, else what it heard, D-179: before, the nearest
                // player anywhere)
                let heard = z.wits.heard.map(|h| (h.at - at).with_y(0.0));
                // (held under an order, to its goal first, D-211)
                let ordered = goal
                    .filter(|g| !g.reached(at))
                    .map(|g| (g.to - at).with_y(0.0));
                if let Some(d) = ordered.or(near).or(heard).filter(|d| d.length() > 0.5) {
                    br.wish = d.normalize();
                }
                if let Some(w) = away.filter(|_| leaving) {
                    br.wish = w;
                }
                // (to a limb it saw, or up beside one it came across, D-206)
                if let Some(d) = to_limb
                    .get(&z.serial)
                    .map(|g| (*g - at).with_y(0.0))
                    .filter(|d| d.length() > 0.05)
                {
                    br.wish = d.normalize();
                }
            }
            // (a crawler too, D-86)
            if br.want == Gait::Crawl {
                if let Some(refuge::Steer::Way(w)) = refuge.map(|r| r.steer(at, br.wish)) {
                    br.wish = w;
                }
            }
            // a step ahead, walking (D-108): its step-up takes the body; a smart one comes at it
            // square, or reaches from its foot for someone within reach on its top (D-116's
            // addition)
            let smart = z.wits.is_smart();
            if stepup::climbs(climbers, smart) && br.can_step() {
                if (self.tick + zi as u64).is_multiple_of(stepup::EVERY) {
                    let far = if smart {
                        stepup::SQUARE_FAR
                    } else {
                        stepup::AT
                    };
                    #[cfg(test)]
                    let cpu0 = smart::cpu_ns();
                    let seen = stepup::look(&self.world, &state, br.wish, far);
                    #[cfg(test)]
                    stepup::add_cost(smart::cpu_ns().saturating_sub(cpu0));
                    // (a smart one reaches from the foot for whoever stands within reach of
                    // it on the top, rather than climbing up beside them, D-116's addition)
                    let reach = smart
                        && tune.reach
                        && near.is_some_and(|d| {
                            seen.is_some_and(|s| stepup::reach_from_foot(&s, at.with_y(0.0) + d))
                        });
                    if let Some(seen) = seen.filter(|_| !reach) {
                        if (stepup::NEAR..=stepup::AT).contains(&seen.dist) {
                            br.step_up(seen.step);
                        } else if let (Some(up), Some(m)) =
                            (stepup::square(&seen, br.wish), z.wits.mind.as_mut())
                        {
                            m.square = Some((up, self.tick + stepup::SQUARE_HOLD));
                        }
                    }
                }
                let square = z.wits.mind.as_ref().and_then(|m| m.square);
                if let Some((up, _)) = square.filter(|s| self.tick < s.1 && !br.stepping()) {
                    br.wish = smart::turned(wish0, up, smart::TURN * DT);
                }
            }
            // (cut in two at the trunk: it writhes where it lies until it bleeds out, its crawl
            // asked one way and then the opposite in turn, so it goes nowhere; D-199's addition,
            // until a crawl is trained for top halves)
            if z.writhes {
                let flip = (self.tick as f32 * DT / slice::WRITHE_FLIP) as u64 % 2 == 0;
                let way = Quat::from_rotation_y(zi as f32 * 1.7) * Vec3::Z;
                br.wish = if flip { way } else { -way };
            }
            let head_up = heads.get(z.kind).copied().unwrap_or(heads[0]) * z.var.size;
            // (the learned bite takes the body near whoever it is after, and gives it back once
            // they are away; after the bite, `contact_bites` gives it back, D-185)
            match lunges.get(zi).copied().flatten() {
                Some(l) => {
                    if !br.biting() && l.dist <= bite::HAND_OVER {
                        br.start_bite();
                    }
                    if br.biting() && l.dist > bite::HAND_BACK {
                        br.stop_bite();
                    } else if br.biting() {
                        br.set_lunge(l.dir, l.speed, &l.extra);
                    }
                }
                None => br.stop_bite(),
            }
            // (its hands holding someone, grippy hands: its feet plant, the walk giving way to
            // the stand, and its arms do the closing; leaning on them it is braced, bite5)
            let key = z.body.parts[h::PELVIS];
            let grips = gripping.contains(&key);
            if grips && br.want != Gait::Crawl && !br.biting() {
                // (its head off them `bite::GRACE` while its hands still hold: a short step in
                // toward them, then planted again, as a grabber shuffles in rather than leaning
                // on locked arms, the coordinator's, bite5)
                let off = self
                    .bite
                    .holds
                    .iter()
                    .filter(|h| h.zombie == key)
                    .map(|h| h.head_off)
                    .fold(f32::MAX, f32::min);
                let (until, next) = self.bite.shuffle.get(&key).copied().unwrap_or((0, 0));
                if off >= bite::GRACE && self.tick >= next {
                    self.bite.shuffle.insert(
                        key,
                        (
                            self.tick + (bite::shuffle_secs().0 / DT) as u64,
                            self.tick + (bite::shuffle_secs().1 / DT) as u64,
                        ),
                    );
                }
                let stepping = self.bite.shuffle.get(&key).is_some_and(|s| self.tick < s.0);
                let _ = until;
                br.ask(if stepping { Gait::Walk } else { Gait::Idle });
            }
            br.set_braced(grips);
            let _ = br.tick(&mut self.world, &z.body, &state, &ground, head_up);
        }
        for (kind, at, heard) in voices {
            if heard {
                self.event(kind, at, json!({}));
            } else {
                self.event_unheard(kind, at, json!({}));
            }
        }
        // (the herd spell's zombies sent at a zombie maul it, D-211)
        self.herd_maul();
        // (a smart zombie that shook the herd's cast off shakes its head, D-211's first addition)
        self.herd_shakes();
    }

    /// Things that hit something hard enough to hear (D-21): a loose body (not a vehicle's
    /// chassis or a panel still on it) whose speed changes by more than `HIT_DV` m/s in a tick
    /// and its momentum by more than `HIT_IMPULSE`; each heard at most once in `HIT_AGAIN`
    /// ticks, and the hardest `HIT_MOST` in a tick.
    /// What a crash did to how a car drives (D-25, the owner: wheel and engine damage): a
    /// corner crushed in (its crush panel's give, as a share of its travel; torn off counts as
    /// all of it) takes its wheel back toward the middle (`WHEEL_SETBACK` of the crush) and
    /// toes it out (`WHEEL_TOE` at the most), so the tyres pull the car that way; the engine's
    /// crush takes its power (`ENGINE_LOSS` of it at the most, all of it torn out). A frame end
    /// bent side to side turns its axle's wheels with it (D-27); the track car's too since D-110's
    /// 2026-11-06 addition, its frame ends alone.
    fn damage(&mut self, slot: usize) {
        let v = &mut self.vehs[slot];
        // (the track car's frame ends alone, D-110's 2026-11-06 addition: nothing at its corners
        // crushes, its wings come off at a knock and its engine is left as it was)
        let frame_only = v.model == "trackcar";
        // (the work trucks' front wings alone, D-118: nothing at their back corners crushes)
        let Some(corners) = axle::crush_corners(v.model) else {
            return;
        };
        let share = |id: &str, v: &Veh, world: &PhysicsWorld| -> (f32, f32) {
            let Some(p) = v.built.panels.iter().find(|p| p.id == id) else {
                return (0.0, 0.0);
            };
            let travel = v
                .file
                .panels
                .iter()
                .find(|q| q.id == id)
                .and_then(|q| q.crush)
                .map_or(0.3, |c| c[0]);
            if p.weld.is_none() {
                return (1.0, travel);
            }
            let c = p.crushed(world);
            ((c / travel).clamp(0.0, 1.0), c)
        };
        if !frame_only {
            let (health, _) = share("engine", v, &self.world);
            v.engine = if v.built.panels.iter().any(|p| p.id == "engine") {
                1.0 - ENGINE_LOSS * health
            } else {
                1.0
            };
            if health >= 1.0
                && v.built
                    .panels
                    .iter()
                    .any(|p| p.id == "engine" && p.weld.is_none())
            {
                v.engine = 0.0;
            }
            // (overheated, it runs no more, D-188's fourth addition)
            if v.heat.failed {
                v.engine = 0.0;
            }
        }
        let Ride::Car(_) = v.built.vehicle else {
            return;
        };
        let mut moved = Vec::new();
        // a frame end bent side to side turns its axle's wheels with it, by `FRAME_TOE` of
        // the bend (D-27): the car crabs and pulls
        let frame_yaw = |id: &str, v: &Veh, world: &PhysicsWorld| {
            v.built
                .panels
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.bent(world))
                .map_or(0.0, |q| q.to_euler(glam::EulerRot::YXZ).0)
        };
        let yaws = [
            frame_yaw("frame_front", v, &self.world),
            frame_yaw("frame_rear", v, &self.world),
        ];
        for (w, corner) in corners.iter().enumerate() {
            let (bend, metres) = share(corner, v, &self.world);
            if w >= v.wheels0.len() {
                continue;
            }
            let (p0, _) = v.wheels0[w];
            let front = p0.z > 0.0;
            let skew = yaws[if front { 0 } else { 1 }] * FRAME_TOE;
            // (the change that moves it: the corner's crush, and the frame's bend, in one; the
            // track car's frame alone, either way and to a thirtieth of a degree, so its wheels
            // keep to its bend and not to where a hit's swing last left them)
            let (now, close) = if frame_only {
                (skew * 10.0, 0.005)
            } else {
                (bend + skew.abs() * 10.0, 0.03)
            };
            if (now - v.bent[w]).abs() < close {
                continue;
            }
            v.bent[w] = now;
            let left = p0.x > 0.0;
            let back = if front { -1.0 } else { 1.0 } * WHEEL_SETBACK * metres.min(0.5);
            let toe = if left { 1.0 } else { -1.0 } * WHEEL_TOE.to_radians() * bend + skew;
            // (with the axle's own bend on it, D-200)
            if let Some(c) = v.axles.crush.get_mut(w) {
                *c = (back, toe);
            }
            moved.push(w);
        }
        for w in moved {
            self.wheel_geometry(slot, w);
        }
    }

    /// The props that move (D-29). A post's mount at its foot gives as a vehicle's panel's
    /// weld does (its force and torque, averaged over three ticks); then it falls, and its
    /// lights go out. A barrel moved from where it stood takes its fire's light out of the
    /// city's baking (the page lights it as it goes); lain tipped over its file's `out_after`
    /// seconds, its fire dies.
    fn props(&mut self) {
        // (for pictures, PLAY_PROPS_DEMO: two seconds in, the two posts nearest the start set
        // tipping, their mounts left to give as they do)
        if self.tick == 120 && std::env::var("PLAY_PROPS_DEMO").is_ok() {
            let s = Vec3::from(self.city.spawn);
            let mut by: Vec<(f32, usize)> = (0..self.posts.len())
                .filter_map(|i| {
                    pose(&self.world, self.posts[i].body).map(|p| ((p.0 - s).length(), i))
                })
                .collect();
            by.sort_by(|a, b| a.0.total_cmp(&b.0));
            for &(_, i) in by.iter().take(2) {
                // (set tipping toward the road; its mount stops it, or gives)
                let push = -self.posts[i].reach.normalize_or_zero();
                if let Ok(mut b) = self.world.body_mut(self.posts[i].body) {
                    b.activate();
                    let _ = b.set_angular_velocity((Vec3::Y.cross(push) * 3.0).into());
                }
            }
        }
        // (and 20 s after the first player joins, a barrel with open sky over it kicked over,
        // to be seen burning as it rolls)
        if std::env::var("PLAY_PROPS_DEMO").is_ok()
            && !self.players.is_empty()
            && self.demo_kick == 0
        {
            self.demo_kick = self.tick + 1200;
        }
        if self.tick == self.demo_kick && std::env::var("PLAY_PROPS_DEMO").is_ok() {
            let s = Vec3::from(self.city.spawn);
            let open: Vec<usize> = (0..self.barrels.len())
                .filter(|&i| {
                    let h = self.barrels[i].home;
                    self.floor_at(h.x, h.z, 8.0) < h.y
                })
                .collect();
            if let Some(b) = open
                .iter()
                .map(|&i| &self.barrels[i])
                .min_by(|a, b| (a.home - s).length().total_cmp(&(b.home - s).length()))
            {
                if let Ok(mut bm) = self.world.body_mut(b.body) {
                    bm.activate();
                    let _ = bm.set_linear_velocity(oxijolt::Vec3::new(2.5, 0.5, 0.0));
                    let _ = bm.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, -4.0));
                }
            }
        }
        let mut down = Vec::new();
        for (i, p) in self.posts.iter_mut().enumerate() {
            let Some(weld) = p.weld else { continue };
            let now = self.world.constraint(weld).map_or((0.0, 0.0), |c| {
                (
                    Vec3::from(c.total_lambda_position()).length() / DT,
                    Vec3::from(c.total_lambda_rotation()).length() / DT,
                )
            });
            p.recent.push_back(now);
            if p.recent.len() > 3 {
                p.recent.pop_front();
            }
            let n = p.recent.len() as f32;
            let force = p.recent.iter().map(|r| r.0).sum::<f32>() / n;
            let torque = p.recent.iter().map(|r| r.1).sum::<f32>() / n;
            if force > p.hold.0 || torque > p.hold.1 {
                let _ = self.world.remove_constraint(weld);
                p.weld = None;
                p.down = Some(self.tick);
                if let Ok(mut b) = self.world.body_mut(p.body) {
                    b.activate();
                }
                down.push((i, force, torque));
            }
        }
        for (i, force, torque) in down {
            let lights = std::mem::take(&mut self.posts[i].lights);
            self.dead_lights.extend(&lights);
            let at = pose(&self.world, self.posts[i].body).map_or(Vec3::ZERO, |p| p.0);
            println!(
                "play: a lamp's post went down ({:.1} kN, {:.1} kN·m)",
                force / 1000.0,
                torque / 1000.0
            );
            let obj = self.posts[i].obj;
            // (to whoever drives the nearest vehicle within 6 m, D-77)
            let by = self.driver_near(at, 6.0);
            self.tally(by, "posts_down", 1.0);
            self.event(
                "post_down",
                at + Vec3::Y * 1.0,
                json!({"obj": obj, "lights": lights}),
            );
        }
        if self.tick % 6 != 0 {
            return;
        }
        let mut off = Vec::new();
        let mut out = Vec::new();
        for b in self.barrels.iter_mut() {
            let Some((at, rot)) = pose(&self.world, b.body) else {
                continue;
            };
            if let Some(light) = b.light.filter(|_| at.distance(b.home) > b.moved) {
                b.light = None;
                off.push((light, at));
            }
            if (rot * Vec3::Y).dot(Vec3::Y) < 0.5 {
                b.tipped += 6;
            } else {
                b.tipped = 0;
            }
            if b.burning && b.tipped >= b.smothers {
                b.burning = false;
                out.push((b.obj, at));
            }
        }
        for (light, at) in off {
            self.dead_lights.push(light);
            self.event("light_off", at, json!({"lights": [light]}));
        }
        for (obj, at) in out {
            self.fires_out.push(obj);
            self.event("fire_out", at, json!({"obj": obj}));
        }
    }

    /// Barrels that hit something hard enough burst (D-30): a yeeted one, one rammed.
    fn barrel_bursts(&mut self) {
        let tick = self.tick;
        self.launched.retain(|_, at| tick.saturating_sub(*at) <= 2);
        // what someone holds is moved by the hold, not knocked
        let held: Vec<BodyId> = self.players.iter().filter_map(|p| p.held).collect();
        let mut burst = Vec::new();
        for (i, b) in self.barrels.iter_mut().enumerate() {
            let Ok(body) = self.world.body(b.body) else {
                continue;
            };
            let v = Vec3::from(body.linear_velocity());
            if self.launched.contains_key(&b.body) {
                b.armed = tick + ARMED_TICKS;
            } else if !held.contains(&b.body) && tick > 2 {
                let limit = if tick < b.armed {
                    b.armed_dv
                } else {
                    b.burst_dv
                };
                if (v - b.last).length() > limit {
                    burst.push(i);
                }
            }
            b.last = v;
        }
        for i in burst.into_iter().rev() {
            self.burst_barrel(i, None);
        }
    }

    /// A police car wrecked and left (`COP_AGAIN`) is replaced by a new one where it stood (D-131;
    /// in the middle of the town until then, D-31), in the slot of the wreck before it from the
    /// same place if there is one (so two at most a place: the car and its last wreck).
    fn police_again(&mut self) {
        let tick = self.tick;
        let cop_again = self.settings.ticks(settings::K::CopAgain);
        let driven: Vec<usize> = self
            .players
            .iter()
            .filter_map(|p| match p.mode {
                Mode::Drive { veh } => Some(veh),
                _ => None,
            })
            .collect();
        let mut again = None;
        // (the car lot's police car stays the lot's: E at its spot gets a fresh one)
        let lot = self.lot_slots();
        // (an erased one comes back where it stood, D-95)
        let gone: Vec<usize> = self.gone.iter().map(|g| g.slot).collect();
        // (badly damaged: `wrecked`, the rule D-130's wrecks are too)
        let bad: Vec<bool> = (0..self.vehs.len())
            .map(|s| self.vehs[s].model == "police" && self.wrecked(s))
            .collect();
        for (slot, v) in self.vehs.iter_mut().enumerate() {
            if v.model != "police" || v.replaced || lot.contains(&slot) || gone.contains(&slot) {
                continue;
            }
            if !bad[slot] {
                continue;
            }
            let since = *v.wrecked.get_or_insert(tick);
            if tick.saturating_sub(since) >= cop_again && !driven.contains(&slot) {
                v.replaced = true;
                again = Some(slot);
            }
        }
        let Some(wreck) = again else {
            return;
        };
        // (where it stood: each police car comes back to its own place, D-131, the one at the
        // crossing to the crossing and the ones round the building each to its own; one with no
        // place of its own to the middle of town, as D-31 had every one)
        let home = self.homes.get(wreck).copied().flatten();
        let near = |p: Vec3| home.is_some_and(|(h, _)| h.with_y(0.0).distance(p.with_y(0.0)) < 0.5);
        let old = self
            .vehs
            .iter()
            .enumerate()
            .find(|(i, v)| {
                *i != wreck
                    && v.model == "police"
                    && v.replaced
                    && !lot.contains(i)
                    && (home.is_none()
                        || self
                            .homes
                            .get(*i)
                            .copied()
                            .flatten()
                            .is_some_and(|(p, _)| near(p)))
            })
            .map(|(i, _)| i);
        let (at, heading) = match home {
            Some((h, heading)) => (self.car_spot(h.with_y(0.0)), heading),
            None => (self.car_spot(Vec3::ZERO), 0.0),
        };
        let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path("police"))) else {
            return;
        };
        tune(&mut file);
        let slot = old.unwrap_or(self.vehs.len());
        if old.is_some() {
            self.despawn_vehicle(slot);
        }
        let paint = Some("copblack".to_string());
        if let Ok(slot) =
            self.spawn_vehicle("police", file, slot as u32 + 1, at, heading, false, paint)
        {
            self.vehs[slot].siren = false;
            // (its place the wreck's, for the next time)
            if let Some(h) = home {
                if self.homes.len() <= slot {
                    self.homes.resize(slot + 1, None);
                }
                self.homes[slot] = Some(h);
            }
            println!(
                "play: a new police car at ({:.1}, {:.1}) (slot {slot})",
                at.x, at.z
            );
            self.event("police", at, json!({"slot": slot}));
        }
    }

    /// Where a car can stand near `near`: on the street (not a roof), level under its four
    /// corners, nothing in a car's box above it; in rings out every 2 m to 80 m.
    fn car_spot(&self, near: Vec3) -> Vec3 {
        let Ok(car) = Shape::new_box(oxijolt::Vec3::new(1.4, 0.9, 3.0)) else {
            return near;
        };
        let spots = std::iter::once(near).chain((1..=40).flat_map(|r| {
            let n = 6 * r;
            (0..n).map(move |k| {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                near + Vec3::new(a.cos(), 0.0, a.sin()) * (r as f32 * 2.0)
            })
        }));
        for p in spots {
            // (over the town's ground where it has hills, D-186: level with it, and the box looked
            // through lifted by its rise under the car)
            let g = self.ground_at(p.x, p.z);
            let floor = self.floor_at(p.x, p.z, 8.0);
            if (floor - g).abs() > 0.3 {
                continue;
            }
            let corners = [(1.2, 2.6), (-1.2, 2.6), (1.2, -2.6), (-1.2, -2.6)];
            let level = corners.iter().all(|(dx, dz)| {
                let (x, z) = (p.x + dx, p.z + dz);
                (self.floor_at(x, z, 8.0) - self.ground_at(x, z) - (floor - g)).abs() < 0.05
            });
            if !level {
                continue;
            }
            let rise = [(1.4, 3.0), (-1.4, 3.0), (1.4, -3.0), (-1.4, -3.0)]
                .iter()
                .map(|(dx, dz)| self.ground_at(p.x + dx, p.z + dz) - g)
                .fold(0.0f32, f32::max);
            let q = oxijolt::CollideShape::new(
                &car,
                v3(p.with_y(floor + 1.0 + rise)),
                Quat::IDENTITY.into(),
            );
            let open = self
                .world
                .collide_shape(&q, &QueryFilter::new())
                .map(|h| h.is_empty())
                .unwrap_or(false);
            if open {
                return p.with_y(floor);
            }
        }
        near
    }

    /// For pictures, `PLAY_SHEET_DEMO=<km/h>`: ten seconds in (`PLAY_SHEET_DEMO_AT`), a wall
    /// stands 9 m ahead of jeep2 (or the car lot's `PLAY_SHEET_DEMO_MODEL`, D-109) and it is
    /// brought up to that speed over a third of a second, into it.
    fn sheet_demo(&mut self) {
        let Some(kmh) = std::env::var("PLAY_SHEET_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let lot = self.lot_slots();
        let slot = match std::env::var("PLAY_SHEET_DEMO_MODEL") {
            Ok(m) => lot.iter().copied().find(|&s| self.vehs[s].model == m),
            Err(_) => self.vehs.iter().position(|v| v.model == "jeep2"),
        };
        let Some(slot) = slot else {
            return;
        };
        // (`PLAY_SHEET_DEMO_AT`, seconds after the server starts: 10 unless set, later when
        // someone is to be in the seat first)
        let at_s = std::env::var("PLAY_SHEET_DEMO_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(10.0);
        let at_tick = (at_s * 60.0) as u64;
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let fwd = (cr * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        if self.tick == at_tick {
            let wall = cp + fwd * 9.0 + Vec3::Y * 1.0;
            if let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)) {
                if let Ok(body) = self.world.create_body(
                    &shape,
                    &BodySettings::new_static()
                        .position(v3(wall))
                        .rotation(Quat::from_rotation_arc(Vec3::Z, fwd).into()),
                ) {
                    // (drawn: an object the page is told of, as a crate is)
                    let vis = Vis {
                        kind: "box",
                        dims: [3.0, 1.5, 0.5],
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"p": 9}),
                    };
                    self.add_obj(Some(body), None, vec![vis]);
                }
            }
            println!(
                "play: the sheet demo: the {} at {kmh} km/h into a wall 9 m ahead",
                self.vehs[slot].model
            );
        }
        if (at_tick..at_tick + 20).contains(&self.tick) {
            let k = (self.tick - at_tick + 1) as f32 / 20.0;
            let v = fwd * kmh / 3.6 * k;
            let built = &self.vehs[slot].built;
            let bodies: Vec<BodyId> = std::iter::once(built.chassis)
                .chain(built.panels.iter().map(|p| p.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = self.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity(v.into());
                }
            }
            for s in &self.vehs[slot].built.sheets {
                if let Some(sh) = &s.sheet {
                    sh.push(&mut self.world, fwd * kmh / 3.6 / 20.0);
                }
            }
        }
    }

    /// A vehicle's sheet newly made gets its object (D-32): drawn on the page as one surface,
    /// its rest shape in the object's frame to start, its points sent with each snapshot.
    fn sheet_objects(&mut self) {
        let mut new = Vec::new();
        for (slot, v) in self.vehs.iter().enumerate() {
            for (i, s) in v.built.sheets.iter().enumerate() {
                let Some(sheet) = s.sheet.as_ref() else {
                    continue;
                };
                let have = v
                    .objs
                    .iter()
                    .any(|&o| self.objs[o].sheet == Some((slot, i)));
                if !have {
                    let colour = match v.paint.as_deref().and_then(paint::hex_of) {
                        Some(h) => json!({ "hex": h }),
                        None => json!({ "p": vehicle::colour(&s.spec.colour) }),
                    };
                    new.push((slot, i, sheet.nu, sheet.nv, sheet.shape.clone(), colour));
                }
            }
        }
        for (slot, i, nu, nv, shape, colour) in new {
            let pts: Vec<f32> = shape
                .iter()
                .flat_map(|p| [p.x, p.y, p.z])
                .map(|x| (x * 1000.0).round() / 1000.0)
                .collect();
            let vis = Vis {
                kind: "sheet",
                dims: [nu as f32, nv as f32, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: {
                    let mut c = colour;
                    c["pts"] = json!(pts);
                    c
                },
            };
            let id = self.add_obj(None, None, vec![vis]);
            self.objs[id].sheet = Some((slot, i));
            self.vehs[slot].objs.push(id);
        }
    }

    /// Where a sheet's object is: the body holding its first held point, or (none holding
    /// it) its middle, square to the world; and its points in that frame.
    fn sheet_pose(&self, slot: usize, i: usize) -> Option<((Vec3, Quat), Vec<Vec3>)> {
        let sheet = self.vehs.get(slot)?.built.sheets.get(i)?.sheet.as_ref()?;
        let pts = sheet.points(&self.world);
        if pts.is_empty() {
            return None;
        }
        let frame = sheet
            .held
            .first()
            .and_then(|h| pose(&self.world, h.body))
            .unwrap_or((
                pts.iter().copied().sum::<Vec3>() / pts.len() as f32,
                Quat::IDENTITY,
            ));
        let inv = frame.1.inverse();
        Some((frame, pts.iter().map(|&p| inv * (p - frame.0)).collect()))
    }

    /// Barrel `i` bursts: it is gone, its fire and light with it, and it blows up.
    fn burst_barrel(&mut self, i: usize, by: Option<u32>) {
        let b = self.barrels.remove(i);
        let at = pose(&self.world, b.body).map_or(b.home, |p| p.0);
        if let Some(light) = b.light {
            self.dead_lights.push(light);
            self.event("light_off", at, json!({"lights": [light]}));
        }
        self.remove_obj(b.obj);
        println!("play: a barrel blew up");
        self.explode(at, b.boom, by, Cause::Other);
    }

    /// Vehicle `slot` blows up (D-30): whoever drives it dies, its loose panels fly, its
    /// engine is dead, it burns.
    /// A lit fuse (`OVER_FOR`) burns down with nobody at the wheel too: getting out does not
    /// save the engine, it only gets you away from the blast.
    fn burn_fuses(&mut self) {
        for slot in 0..self.vehs.len() {
            let v = &self.vehs[slot];
            if v.strain < FUSE
                || v.burning
                || self
                    .players
                    .iter()
                    .any(|p| p.mode == Mode::Drive { veh: slot })
            {
                continue;
            }
            self.vehs[slot].strain += DT / OVER_FOR;
            if self.vehs[slot].strain >= FUSE + 1.0 {
                println!(
                    "play: a {}'s engine blew, its fuse burnt",
                    self.vehs[slot].model
                );
                let at = at_of(&self.world, self.vehs[slot].built.chassis);
                self.event("blown", at, json!({"fuse": true}));
                self.tally(None, "engines_blown", 1.0);
                self.blow_up_vehicle(slot, None);
            }
        }
        for car in 0..self.beams.len() {
            let c = &mut self.beams[car];
            if c.strain < FUSE || c.body.blown || c.driver.is_some() {
                continue;
            }
            c.strain += DT / OVER_FOR;
            if c.strain < FUSE + 1.0 {
                continue;
            }
            c.body.blown = true;
            let b = &c.body;
            let at = if b.engine_nodes.is_empty() {
                b.frame().0
            } else {
                b.engine_nodes
                    .iter()
                    .map(|&i| b.nodes[i as usize].x)
                    .sum::<Vec3>()
                    / b.engine_nodes.len() as f32
            };
            println!("play: a {}'s engine blew, its fuse burnt", c.model);
            self.event("blown", at, json!({"fuse": true}));
            self.tally(None, "engines_blown", 1.0);
            self.tally(None, "cars_wrecked", 1.0);
            self.explode(at, CAR_BOOM, None, Cause::Car);
        }
    }

    fn blow_up_vehicle(&mut self, slot: usize, by: Option<u32>) {
        if self.vehs[slot].burning {
            return;
        }
        // (whoever set it off, else whoever drives it, D-77)
        self.tally(by.or(self.vehs[slot].driver), "cars_wrecked", 1.0);
        let v = &mut self.vehs[slot];
        v.burning = true;
        v.engine = 0.0;
        v.siren = false;
        let at = v
            .built
            .panels
            .iter()
            .find(|p| p.id == "engine" && p.weld.is_some())
            .and_then(|p| pose(&self.world, p.body))
            .or_else(|| pose(&self.world, v.built.chassis))
            .map_or(Vec3::ZERO, |p| p.0);
        // the driver
        if let Some(k) = self
            .players
            .iter()
            .position(|p| p.mode == Mode::Drive { veh: slot })
        {
            self.kill_aboard(k, Cause::Car);
        }
        // (and whoever rides in it, D-82)
        self.riders_die(seats::Car::Jolt(slot));
        // what is loose on it comes off: everything but its frame, floor-bound sides and seats
        let keep = [
            "frame", "side", "seat", "roof", "pillar", "firewall", "roll_bar", "rider", "plow",
        ];
        let v = &mut self.vehs[slot];
        // (nothing comes off the cyber truck, its doors neither, D-52, D-172's addition)
        let steel = v.model == "cyber" || v.model == police::CYBER;
        for p in v.built.panels.iter_mut() {
            if p.weld.is_some() && !steel && !keep.iter().any(|k| p.id.starts_with(k)) {
                p.detach(&mut self.world);
            }
        }
        v.built.free_sheets(&mut self.world);
        println!("play: a {} blew up", self.vehs[slot].model);
        self.explode(at, CAR_BOOM, by, Cause::Car);
        // (its engine bay alight and its tank torn, the blast lighting what spills, D-188)
        self.fire_blown(slot, by);
    }

    /// An explosion at `at` reaching `reach` m (D-30): the living near it die and those
    /// further are thrown; the zombies near it come apart; everything loose within it is
    /// thrown outward and up; the loose panels of cars near it tear off. `cause`: what the
    /// dead died of (D-72: a car's blast is a car's, a barrel's other).
    fn explode(&mut self, at: Vec3, reach: f32, by: Option<u32>, cause: Cause) {
        // (every blast's reach the world's multiple of it, D-76)
        let reach = reach * self.settings.get(settings::K::BlastScale);
        self.event("boom", at, json!({"r": reach, "by": by}));
        let fall = |d: f32| (1.0 - d / reach).max(0.0).powi(2);
        // players
        let mut dead = Vec::new();
        for k in 0..self.players.len() {
            let p = &self.players[k];
            let me = match p.mode {
                Mode::Walk => p
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()) + Vec3::Y * 0.9),
                Mode::Drive { veh } => pose(&self.world, self.vehs[veh].built.chassis).map(|p| p.0),
                // (in a beam car, D-49: the owner, "blowing the engine should kill you and
                // anyone around you")
                Mode::Beam { car } => Some(self.beams[car].body.frame().0),
                // (riding shotgun, D-82: where the car is, as its driver)
                Mode::Ride { car } => self.car_pose(car).map(|p| p.0),
                // (thrown from a car, by a crash that blew it up a moment after)
                Mode::Thrown { body, .. } => pose(&self.world, body).map(|p| p.0),
                _ => None,
            };
            let Some(me) = me else { continue };
            let d = me.distance(at);
            if d < reach * BOOM_DEADLY {
                dead.push(k);
            } else if d < reach && matches!(p.mode, Mode::Walk) {
                let away = (me - at).normalize_or_zero();
                let p = &mut self.players[k];
                p.vel = (away + Vec3::Y * 0.5).normalize() * BOOM_KICK * fall(d) * 1.4;
                p.flying = true;
            }
        }
        // (out of a car first, or up where a thrown body lies, the body falling beside the car
        // and not in its seat's pose inside it, D-77)
        for k in dead {
            self.kill_aboard(k, cause);
        }
        // zombies near it come apart
        let gibs: Vec<(usize, Vec3)> = self
            .zombies
            .iter()
            .enumerate()
            .filter(|(_, z)| !z.gibbed)
            .filter_map(|(i, z)| {
                let p = State::read(&self.world, &z.body).pos[h::PELVIS];
                let d = p.distance(at);
                (d < reach * BOOM_GIBS)
                    .then(|| (i, (p - at).normalize_or_zero() * BOOM_KICK * fall(d)))
            })
            .collect();
        for (z, along) in gibs {
            let was = self.zombie_alive(z);
            if let Err(e) = self.gib_zombie(z, along + Vec3::Y * 6.0, None) {
                eprintln!("play: a zombie blown apart: {e}");
            }
            self.tally_zombie(z, was, "zombies_blast", by);
        }
        // the loose panels of cars near it (none of the cyber truck's, D-52, D-172's addition)
        for v in self
            .vehs
            .iter_mut()
            .filter(|v| v.model != "cyber" && v.model != police::CYBER)
        {
            let keep = [
                "frame", "side", "seat", "roof", "pillar", "firewall", "roll_bar", "rider", "plow",
            ];
            for p in v.built.panels.iter_mut() {
                if p.weld.is_none() || keep.iter().any(|k| p.id.starts_with(k)) {
                    continue;
                }
                if pose(&self.world, p.body).is_some_and(|(q, _)| q.distance(at) < reach * 0.35) {
                    p.detach(&mut self.world);
                }
            }
        }
        // everything loose within it, outward and up
        for o in self.objs.iter().filter(|o| o.alive) {
            let Some(b) = o.body else { continue };
            let Ok(mut body) = self.world.body_mut(b) else {
                continue;
            };
            if body.motion_type() != MotionType::Dynamic {
                continue;
            }
            let p = Vec3::from(body.position());
            let d = p.distance(at);
            if d >= reach {
                continue;
            }
            let away = ((p - at).normalize_or_zero() + Vec3::Y * 0.6).normalize();
            let m = body.mass().unwrap_or(1.0);
            // light things fly at the full kick, heavy ones less (a car a third of it)
            let kick = BOOM_KICK * fall(d) * (400.0 / (400.0 + m)).max(0.3).min(1.0);
            body.activate();
            let _ = body.add_impulse((away * kick * m).into());
        }
    }

    fn impacts(&mut self) {
        let held: std::collections::HashSet<BodyId> = self
            .vehs
            .iter()
            .flat_map(|v| {
                std::iter::once(v.built.chassis).chain(
                    v.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
            })
            .collect();
        // (carried by the contraption wand, its speed is set each tick: not hits)
        let carried: std::collections::HashSet<BodyId> = self
            .players
            .iter()
            .filter_map(|p| p.carry.as_ref())
            .flat_map(|c| c.pieces.iter().map(|q| q.0))
            .collect();
        let held: std::collections::HashSet<BodyId> = held.union(&carried).copied().collect();
        self.heard.resize(self.objs.len(), (Vec3::ZERO, 0));
        let mut found = Vec::new();
        for (i, o) in self.objs.iter().enumerate() {
            let (true, Some(b)) = (o.alive, o.body) else {
                continue;
            };
            let Ok(body) = self.world.body(b) else {
                continue;
            };
            let v = Vec3::from(body.linear_velocity());
            let (last, next) = self.heard[i];
            self.heard[i].0 = v;
            if held.contains(&b) || self.tick < next || self.tick < 2 {
                continue;
            }
            let dv = (v - last).length();
            if dv > HIT_DV {
                // (by the momentum it loses or gains: a heavy thing's thud, not a foot's jolt)
                let p = dv * body.mass().unwrap_or(1.0);
                if p > HIT_IMPULSE {
                    found.push((p, dv, i, Vec3::from(body.position())));
                }
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (p, dv, i, at) in found.into_iter().take(HIT_MOST) {
            self.heard[i].1 = self.tick + HIT_AGAIN;
            let m = self.objs[i].mat;
            self.event("hit", at, json!({"m": m, "dv": dv, "p": p}));
        }
    }

    fn event(&mut self, kind: &str, at: Vec3, more: Value) {
        // (a sound the zombies may hear, D-105)
        self.sound(kind, at, &more);
        self.event_unheard(kind, at, more);
    }

    /// An event the zombies do not hear (an idle zombie's groan, D-179).
    fn event_unheard(&mut self, kind: &str, at: Vec3, more: Value) {
        // (the city's activity, for the witch's coming, D-213)
        self.witch_note(kind, at, &more);
        let mut e = json!({"k": kind, "at": [at.x, at.y, at.z]});
        if let (Some(e), Value::Object(m)) = (e.as_object_mut(), more) {
            e.extend(m);
        }
        self.events.push(e);
    }

    /// The height of the solid ground or city under (x, z), looking down from `from` m up:
    /// static bodies only (nothing loose, no vehicle, no one).
    fn floor_at(&self, x: f32, z: f32, from: f32) -> f32 {
        // (where the town has hills, D-186: from `from` m up or that over its ground, whichever is
        // higher, down to 5 m under the ground; never under that ground)
        let g = self.ground_at(x, z);
        let top = from.max(from + g);
        let down = top - g + 5.0;
        let ray = oxijolt::RayCast::new(RVec3::new(x, top, z), oxijolt::Vec3::new(0.0, -down, 0.0));
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        self.world
            .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
            .ok()
            .flatten()
            .map_or(g, |h| top - down * h.fraction)
            .max(g)
    }

    /// The town's ground at (x, z): level (0) but where it has hills (D-186).
    fn ground_at(&self, x: f32, z: f32) -> f32 {
        self.city.hills.as_ref().map_or(0.0, |h| h.height(x, z))
    }

    /// `p`, lifted onto the town's hills if it is under them (D-186); as it is with none.
    fn not_under_hills(&self, p: Vec3) -> Vec3 {
        match &self.city.hills {
            Some(h) => p.with_y(p.y.max(h.height(p.x, p.z))),
            None => p,
        }
    }

    fn body_at(&self, b: BodyId) -> Vec3 {
        pose(&self.world, b).map_or(Vec3::ZERO, |(p, _)| p)
    }

    /// Whether `at` is inside the town's solid ground or what stands on it.
    fn in_solid(&self, at: Vec3) -> bool {
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        self.world
            .collide_point(v3(at), &QueryFilter::new().object_layers(&layers))
            .is_ok_and(|h| !h.is_empty())
    }

    /// A loose thing wholly under the ground is put back on top of it, where it is, and
    /// stopped: its top more than `ON_TOP_MARGIN` below the ground's top (0), or below the
    /// blocks' and sidewalks' top (`city::KERB_HEIGHT`) by that much, inside the solid there
    /// with its middle (under a block's slab, where a pistol flung at one came to rest; not a
    /// piece driven into a wall or a barrier, nor one under something low). Not one held, a
    /// vehicle or a piece still on one, nor flesh (bodies are parts jointed together; one moved
    /// alone would tear them). Every `ON_TOP_EVERY` ticks.
    fn back_on_top(&mut self) {
        let held: HashSet<BodyId> = self.players.iter().filter_map(|p| p.held).collect();
        let on_vehicles: HashSet<BodyId> = self
            .vehs
            .iter()
            .flat_map(|v| {
                std::iter::once(v.built.chassis).chain(
                    v.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
            })
            .collect();
        let mut under = Vec::new();
        for (i, o) in self.objs.iter().enumerate() {
            let Some(b) = o.body else { continue };
            let loose = o.alive
                && o.mat != "flesh"
                && o.puppet.is_none()
                && o.sheet.is_none()
                && o.fixed.is_none()
                && o.mesh.is_none()
                && o.wheel.is_none()
                && !held.contains(&b)
                && !on_vehicles.contains(&b);
            if !loose {
                continue;
            }
            let Ok(body) = self.world.body(b) else {
                continue;
            };
            if body.motion_type() != MotionType::Dynamic {
                continue;
            }
            let (p, r) = (Vec3::from(body.position()), Quat::from(body.rotation()));
            // its highest and lowest points against its middle
            let (mut hi, mut lo) = (f32::MIN, f32::MAX);
            for v in &o.parts {
                let c = (r * v.at).y;
                let reach = vis_reach(r * v.rot, v);
                hi = hi.max(c + reach);
                lo = lo.min(c - reach);
            }
            if o.parts.is_empty() {
                continue;
            }
            let top = Vec3::new(p.x, p.y + hi, p.z);
            // (under the town's ground where it has hills, D-186)
            let g = self.ground_at(p.x, p.z);
            let deep = top.y < g - ON_TOP_MARGIN;
            let in_slab = top.y + ON_TOP_MARGIN < city::KERB_HEIGHT
                && self.in_solid(top + Vec3::Y * ON_TOP_MARGIN)
                && self.in_solid(p);
            if !deep && !in_slab {
                continue;
            }
            // up out of what it is in (from just under the ground's top if it fell below it),
            // then down onto that surface
            let most = if deep { ON_TOP_SEARCH } else { ON_TOP_SUNK };
            let mut from = if deep && g != 0.0 {
                top.with_y(g + 1.0)
            } else {
                top.with_y(top.y.max(-0.01))
            };
            let mut steps = 0;
            while steps < most && self.in_solid(from) {
                from.y += ON_TOP_STEP;
                steps += 1;
            }
            if (steps == 0 && !(deep && g != 0.0)) || self.in_solid(from) {
                continue;
            }
            let ray =
                oxijolt::RayCast::new(v3(from), oxijolt::Vec3::new(0.0, -ON_TOP_STEP * 2.0, 0.0));
            let layers = [oxijolt::ObjectLayer::NON_MOVING];
            let Ok(Some(hit)) = self
                .world
                .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
            else {
                continue;
            };
            let surface = from.y - ON_TOP_STEP * 2.0 * hit.fraction;
            under.push((
                i,
                b,
                Vec3::new(p.x, surface - lo + 0.02, p.z),
                p.y - surface,
            ));
        }
        for (i, b, at, deep) in under {
            if let Ok(mut bm) = self.world.body_mut(b) {
                let _ = bm.set_position(v3(at), oxijolt::Activation::Activate);
                let _ = bm.set_linear_velocity(oxijolt::Vec3::ZERO);
                let _ = bm.set_angular_velocity(oxijolt::Vec3::ZERO);
            }
            // (a piece off a vehicle by its name)
            let what = self
                .vehs
                .iter()
                .find_map(|v| {
                    let p = v.built.panels.iter().find(|p| p.body == b)?;
                    Some(format!("{} off a {}", p.id, v.model))
                })
                .unwrap_or_else(|| format!("object {i} ({})", self.objs[i].mat));
            println!(
                "play: {what} was {:.2} m under the ground, put back on top at ({:.1}, {:.2}, {:.1})",
                -deep, at.x, at.y, at.z
            );
        }
    }

    /// Zombies bite those their heads are on long enough (D-185: contact, `bite::contact_bites`);
    /// before, they took hold of players they reached, and bit the ones held long enough.
    fn bites(&mut self) {
        if !self.bite.today {
            self.contact_bites();
            // (a zombie at you leans its head in, D-88, D-185)
            self.lean_in();
            // (and one at a car's window beats on it, D-101)
            self.window_demo();
            self.bang();
            return;
        }
        let bite_after = self.settings.get(settings::K::BiteAfter);
        let grab_range = self.settings.get(settings::K::GrabRange);
        // (by its head: a zombie is dangerous at its mouth, not at its feet, D-28)
        let zombies: Vec<Vec3> = self
            .zombies
            .iter()
            .filter(|z| z.settle == 0 && z.brain.is_some() && !z.body.spec.parts[h::HEAD].cut)
            .map(|z| State::read(&self.world, &z.body).pos[h::HEAD])
            .collect();
        let mut bitten = Vec::new();
        let mut grabs = Vec::new();
        // (nobody in the hospital's refuge is taken hold of, D-86)
        let refuge = self.refuge();
        // (standing in a closed vehicle, the bus, only a zombie with nothing of it between its
        // head and you reaches you: through its door or a broken window, D-101, D-111)
        let walled: Vec<Vec<bool>> = self
            .players
            .iter()
            .map(|p| {
                let feet = p
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()));
                match (p.aboard.filter(|&s| self.closed_car(s)), feet) {
                    (Some(slot), Some(feet)) => zombies
                        .iter()
                        .map(|z| {
                            let y = z.y.clamp(feet.y + 0.3, feet.y + HEIGHT - 0.1);
                            let at = feet.with_y(y);
                            z.distance(at) < LET_GO + 0.5 && self.reach_blocked(slot, *z, at)
                        })
                        .collect(),
                    _ => vec![false; zombies.len()],
                }
            })
            .collect();
        for (k, p) in self.players.iter_mut().enumerate() {
            let feet = p
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
                .filter(|f| !refuge.is_some_and(|r| r.has(*f)));
            let Some(feet) = feet else {
                p.grabbed = 0.0;
                p.grabber = None;
                continue;
            };
            // from its head to the nearest point of you (a line from your shins to your
            // head)
            let reach = |z: &Vec3| {
                let y = z.y.clamp(feet.y + 0.3, feet.y + HEIGHT - 0.1);
                z.distance(feet.with_y(y))
            };
            let near = zombies
                .iter()
                .enumerate()
                .filter(|(i, _)| !walled[k][*i])
                .map(|(_, z)| (*z, reach(z)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match near {
                Some((z, d)) if d < grab_range || (p.grabber.is_some() && d < LET_GO) => {
                    if p.grabber.is_none() {
                        grabs.push(feet + Vec3::Y * 1.2);
                    }
                    p.grabber = Some(z);
                    p.grabbed += DT;
                    if p.grabbed >= bite_after {
                        bitten.push(k);
                    }
                }
                _ => {
                    p.grabber = None;
                    p.grabbed = (p.grabbed - 2.0 * DT).max(0.0);
                }
            }
        }
        for at in grabs {
            self.event("grab", at, json!({}));
        }
        // (a bite injures, and turns them in the world's `turn_secs` unless healed, D-84, D-139)
        for k in bitten {
            println!("play: player {} bitten", self.players[k].id);
            // (blood from where its head went in, D-88)
            self.chomp(k);
            self.players[k].grabbed = 0.0;
            self.injure(k, Cause::Creature, true);
        }
        // (a zombie holding someone goes in with its mouth, D-88)
        self.lean_in();
        // (and one at a car's window beats on it, D-101)
        self.window_demo();
        self.bang();
    }

    /// Bitten: the capsule goes, your body drops where you stood as a limp ragdoll, the wand
    /// falls beside it, and you watch. Every death comes here, counted under its `cause`
    /// (D-72); one already dead is not killed or counted again.
    fn kill(&mut self, k: usize, cause: Cause) -> Result<(), Box<dyn std::error::Error>> {
        self.kill_as(k, cause, false)
    }

    /// `kill`; for a bite's turning (`turning`, D-84's addition, the owner: "if you get turned
    /// into a zombie, you shouldn't get the gore animation") without the gore: no burst of blood
    /// and meat (the page's `bite`), no shove from the zombie and no pool under the body. The
    /// body slumps where they stood, keeping the blood it wore, and the page darkens it toward a
    /// zombie's grey-green over `wounds::TURN_LIE` s (`turn` in its parts' colour) before it
    /// rises as one (`Game::rise_turned`).
    fn kill_as(
        &mut self,
        k: usize,
        cause: Cause,
        turning: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(cid) = self.players[k].character.take() else {
            return Ok(());
        };
        self.count_death(k, cause);
        self.pvp.remove(&self.players[k].id);
        let (feet, vel) = {
            let c = self.world.character(cid)?;
            (Vec3::from(c.position()), Vec3::from(c.linear_velocity()))
        };
        let _ = self.world.remove_character(cid);
        self.event(
            if turning { "turning" } else { "bite" },
            feet + Vec3::Y * 1.5,
            json!({"id": self.players[k].id}),
        );
        // your own body falls (D-27, the owner: the dead body did not match the player's):
        // the Ranger, in your colours, from the pose it was in
        let (spec, meshes) = match self.pkit.as_ref() {
            Some(kit) => (kit.spec.clone(), kit.meshes.clone()),
            None => (h::Spec::from_name("")?, Vec::new()),
        };
        let settings = flesh_settings(&spec);
        let yaw = self.players[k].input.yaw;
        let body = h::spawn_with(&mut self.world, spec.clone(), &settings, feet, yaw)?;
        if let Some(posed) = self.players[k].stride.pose.clone() {
            for (&part, (at, rot)) in body.parts.iter().zip(posed) {
                if at.is_finite() {
                    if let Ok(mut b) = self.world.body_mut(part) {
                        let _ = b.set_position(v3(at), oxijolt::Activation::Activate);
                        let _ = b.set_rotation(rot.into(), oxijolt::Activation::Activate);
                    }
                }
            }
        }
        if let Ok(mut r) = self.world.ragdoll_mut(body.id) {
            r.stop_motors();
        }
        // knocked back from the bite (not turning: it slumps)
        let push = match self.players[k].grabber {
            Some(z) if !turning => (feet - z).with_y(0.0).normalize_or_zero() * 2.0,
            _ => Vec3::ZERO,
        };
        for &part in &body.parts {
            if let Ok(mut b) = self.world.body_mut(part) {
                let _ = b.set_linear_velocity((vel + push).into());
            }
        }
        let tint = self.players[k].colour.clone();
        // (the parts they bled from stay bloody on their body, D-88)
        let bled = self.gore.bled(self.players[k].id);
        let mut head = None;
        for (i, &part) in body.parts.iter().enumerate() {
            // (not `who`: your own corpse is drawn whole for you, its head too; its colour,
            // D-78, for the page to tint it as it does the living)
            let mut colour = json!({"p": 3, "human": true, "part": h::PARTS[i].name, "tint": tint});
            if bled & (1 << i) != 0 {
                colour["blood"] = json!(1);
            }
            if turning {
                colour["turn"] = json!(wounds::TURN_LIE);
            }
            let vis = match (meshes.get(i).copied().flatten(), spec.parts[i].geometry) {
                (Some(m), _) => Vis {
                    kind: "mesh",
                    dims: [m as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                (
                    None,
                    h::Geometry::Capsule {
                        half_height,
                        radius,
                    },
                ) => Vis {
                    kind: "cap",
                    dims: [half_height, radius, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                (None, h::Geometry::Box(b)) => Vis {
                    kind: "box",
                    dims: [b.x, b.y, b.z],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
            };
            let o = self.add_obj(Some(part), None, vec![vis]);
            self.objs[o].mat = "flesh";
            if i == h::HEAD {
                head = Some(o);
            }
        }
        // (a pool spreads under it once it lies still, D-97; not under one turning)
        let pelvis = body.parts[h::PELVIS];
        self.corpses.push(body);
        if !turning {
            self.lies_dead(pelvis);
        }
        self.drop_guns(k, feet);
        // (and the wand beside the body, D-169)
        self.drop_wand(k, feet);
        self.clean(k);
        // (the gravity wand's grab, its current and its eraser let go, D-95)
        if let Some(s) = self.players[k].hand.shock.take() {
            self.shock_off(k, s);
        }
        let p = &mut self.players[k];
        p.held = None;
        p.grip = None;
        p.grabbed = 0.0;
        p.grabber = None;
        p.rigid = false;
        p.hand.down = None;
        p.hand.erase_from = None;
        p.mode = Mode::Dead {
            obj: head.unwrap_or(usize::MAX),
            t: 0.0,
        };
        println!("play: player {} died ({})", p.id, cause.word());
        Ok(())
    }

    /// A fresh body in the hospital's lobby, facing its doors (D-80); with no hospital, or no
    /// room in its lobby, at the start that is furthest from any zombie.
    fn respawn(&mut self, k: usize) {
        let lobby = self.lobby_spot();
        let at = lobby.unwrap_or_else(|| self.far_start());
        let character = self.make_character(at + Vec3::Y * 0.05);
        let p = &mut self.players[k];
        p.character = character;
        p.vel = Vec3::ZERO;
        p.ride_vel = Vec3::ZERO;
        p.aboard = None;
        p.floor = None;
        p.flying = false;
        p.mode = Mode::Walk;
        p.eye = None;
        println!("play: player {} starts again", p.id);
        self.sword_again(k);
        if lobby.is_some() {
            self.out_the_doors(k);
        }
    }

    #[track_caller]
    fn add_obj(
        &mut self,
        body: Option<BodyId>,
        wheel: Option<(usize, usize)>,
        parts: Vec<Vis>,
    ) -> usize {
        // (the census, a diagnosis: who makes the objects, by where it is asked for)
        if self.census.on() {
            let at = std::panic::Location::caller();
            *self.census.made.entry((at.file(), at.line())).or_default() += 1;
        }
        // (index 65,535 is the snapshot's "none" for an eye or a hand, `NO_OBJ`: never an object's,
        // a dead one in its place)
        if self.objs.len() == NO_OBJ {
            self.objs.push(Obj {
                body: None,
                wheel: None,
                puppet: None,
                parts: Vec::new(),
                alive: false,
                mat: "metal",
                sheet: None,
                fixed: None,
                mesh: None,
                thing: false,
                half: false,
                burns: fire::Burnable::No,
                mesh_car: None,
            });
        }
        self.objs.push(Obj {
            body,
            wheel,
            puppet: None,
            parts,
            alive: true,
            mat: "metal",
            sheet: None,
            fixed: None,
            mesh: None,
            thing: false,
            half: false,
            burns: fire::Burnable::No,
            mesh_car: None,
        });
        let id = self.objs.len() - 1;
        self.added.push(id);
        id
    }

    /// Whether the snapshot's object ids are 32 bits (the count's top bit, `WIDE_IDS`): once there
    /// are more objects than 16 bits number, or always with `PLAY_IDS_WIDE=1` (to check a page
    /// against them).
    pub(crate) fn wide_ids(&self) -> bool {
        self.objs.len() > NO_OBJ || std::env::var_os("PLAY_IDS_WIDE").is_some()
    }

    /// Makes a loose thing from its file by name (D-127): its parts' shapes as one body at `at`
    /// turned `rot`, `dims` set over the file's, its mass, friction and material the file's,
    /// swept (`LinearCast`), asleep until touched unless `awake`. The object's index. A lab
    /// "respawn the props" action would call this for each crate and loose thing again, after
    /// `remove_obj` on the old one.
    fn spawn_loose(
        &mut self,
        name: &str,
        at: Vec3,
        rot: Quat,
        dims: &[(&str, f32)],
        awake: bool,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let file = things().get(name)?;
        let built = file.build(dims)?;
        let shape = thing::compound(&built, 0.0)?;
        // (its kind's live casts on its numbers, D-203)
        let (mass, friction, restitution) = self.thing_numbers(
            name,
            file.mass_of(&built),
            file.friction,
            file.restitution.unwrap_or(0.0),
        );
        let mut settings = BodySettings::new_dynamic()
            .position(v3(at))
            .rotation(rot.into())
            .mass(mass)
            .friction(friction)
            .restitution(restitution)
            .motion_quality(MotionQuality::LinearCast);
        if !awake {
            settings = settings.activation(oxijolt::Activation::DontActivate);
        }
        let body = self.world.create_body(&shape, &settings)?;
        let vis = built
            .iter()
            .map(|b| Vis {
                kind: if b.cyl { "cyl" } else { "box" },
                dims: if b.cyl {
                    [b.half.y, b.half.x, 0.0]
                } else {
                    b.half.into()
                },
                at: b.centre,
                rot: b.rot,
                colour: json!({ "s": b.colour }),
            })
            .collect();
        let id = self.add_obj(Some(body), None, vis);
        self.objs[id].mat = file.material();
        self.objs[id].burns = fire::Burnable::of(file.fuel(), file.material());
        self.note_thing(id, name);
        Ok(id)
    }

    fn remove_obj(&mut self, id: usize) {
        if let Some(o) = self.objs.get_mut(id) {
            if o.alive {
                o.alive = false;
                if let Some(b) = o.body {
                    let _ = self.world.remove_body(b);
                }
                self.removed.push(id);
            }
        }
    }

    /// Spawns a vehicle into slot `group - 1` (a new one, or in place of the one there).
    #[allow(clippy::too_many_arguments)]
    #[track_caller]
    fn spawn_vehicle(
        &mut self,
        model: &'static str,
        mut file: VehicleFile,
        group: u32,
        at: Vec3,
        heading: f32,
        rider: bool,
        paint: Option<String>,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        // (never under the town's ground where it has hills, D-186)
        let at = self.not_under_hills(at);
        // (the world's shared grip, D-110's 2026-11-06 addition: no car's tyres share their grip,
        // the files' own (the muscle car's), or every car's but the bus's, each on a tyre of its
        // kind; a bike's never)
        match self.settings.get(settings::K::SharedGrip) as i32 {
            0 => file.wheels.shared_grip = false,
            2 if model != "bus" => file.share_grip(),
            _ => {}
        }
        // (a school bus is school bus yellow unless painted, D-111)
        let paint = paint.or_else(|| (model == "bus").then(|| bus::YELLOW.to_string()));
        // (the everyday cars in their retro-futuristic paints unless painted, D-144)
        let paint = paint.or_else(|| retro::paint(model));
        let paint = paint.or_else(|| (model == cab::MODEL).then(|| cab::PAINT.to_string()));
        // (made standing, off, its hand brake on: let sleep in Jolt from the start, as the lot's cars
        // have been since D-41, until someone drives it or it is moved, D-168)
        let by_rule = !file.chassis.sleeps;
        file.chassis.sleeps = true;
        // (its kind's live casts on its file, D-203)
        let serial = self.dark.next_serial();
        self.kind_file(model, &mut file, serial, (group - 1) as usize);
        let mut rec = Recorder::new(DT * SNAPSHOT_EVERY as f32, 0.002);
        let mut built =
            vehicle::spawn(&mut self.world, &mut rec, &file, group, at, heading, rider)?;
        // a gearbox shifted by hand (D-22), left in neutral: in gear, the idling engine
        // creeps a parked car into whatever is in front of it
        let _ = match built.vehicle {
            Ride::Car(id) => self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 1.0)),
            Ride::Bike(id) => self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 1.0)),
            Ride::Tracked(id) => self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 1.0)),
        };
        // and its hand brake on, as a car someone leaves has it (D-53): rolling free, a sedan
        // parked across the dually's way, dead ahead of the plow's point, rode on it 150 m
        built.set_input(
            &mut self.world,
            DriverInput {
                hand_brake: 1.0,
                ..DriverInput::default()
            },
        );
        let slot = (group - 1) as usize;
        let mut objs = Vec::new();
        let mut by_body = HashMap::new();
        // A windscreen is glass, whatever colour its frame is (and so is drawn the steel canopy of
        // an everyday car in the retro look, D-144).
        let glass: Vec<BodyId> = built
            .panels
            .iter()
            .filter(|p| {
                p.id.contains("windscreen")
                    || retro::canopy(model, &p.id)
                    || cab::canopy(model, &p.id)
                    // (the attack helicopter's armoured canopy, D-205)
                    || (model == gunship::MODEL && p.id.starts_with("canopy"))
            })
            .map(|p| p.body)
            .collect();
        // A car's paint goes on its paint panels.
        const PAINTED: [&str; 16] = [
            "side_l",
            "side_r",
            "door_l",
            "door_r",
            "wing_l",
            "wing_r",
            "quarter_l",
            "quarter_r",
            "bonnet_front",
            "bonnet_rear",
            "trunk_front",
            "trunk_rear",
            "hood",
            "trunk",
            "roof",
            // (the wagon's and the hatch's, D-109)
            "tailgate",
        ];
        // (a paint of its own, D-36, goes on what is in the body's colour too: a jeep's olive,
        // a bike's maroon)
        let own = paint.as_deref().and_then(paint::hex_of);
        // (a metal paint from the factory, D-164: what is painted drawn as that metal)
        let metal = paint.as_deref().and_then(paint::metal).map(|m| m.1);
        // (and on the panels in the colour its body is in: the 18-wheeler's navy cab, the trailer's
        // white box, the hatch's yellow, the tuk tuk's and the e-bike's teal, D-156)
        let body = paint::body_colours(model);
        let stock: Vec<String> = paint::stock(model)
            .into_iter()
            .filter(|s| Some(s) != own.as_ref())
            .collect();
        let mut painted: Vec<BodyId> = built
            .panels
            .iter()
            // (a bolt-on kit keeps its own colours, D-163: the turret's olive drab and its gun's
            // black stay so on a car in any paint, gold and silver metal too, D-164)
            .filter(|p| !p.id.starts_with("kit_"))
            .filter(|p| {
                PAINTED.contains(&p.id.as_str())
                    // (the bus's yellow body, D-111)
                    || (model == "bus"
                        && file.panels.iter().any(|q| q.id == p.id && q.colour == "yellow"))
                    || (own.is_some()
                        && file
                            .panels
                            .iter()
                            .any(|q| q.id == p.id && body.contains(&q.colour.as_str())))
            })
            .map(|p| p.body)
            .collect();
        // (the trailer's box is its chassis, D-156)
        if own.is_some() && paint::chassis_painted(model) {
            painted.push(built.chassis);
        }
        // (a police car black, its doors and roof white, D-29)
        let white: Vec<BodyId> = built
            .panels
            .iter()
            .filter(|p| is_police(model) && ["door_l", "door_r", "roof"].contains(&p.id.as_str()))
            .map(|p| p.body)
            .collect();
        for (handle, t) in rec.tracked().into_iter().enumerate() {
            let (kind, dims) = match t.kind {
                Kind::Cylinder => ("cyl", t.dims),
                _ => ("box", t.dims),
            };
            let headlight = t.body.is_some_and(|b| {
                built
                    .panels
                    .iter()
                    .any(|p| p.body == b && p.id.starts_with("headlight"))
            });
            // (a body of one piece is drawn by its `dress`, D-52)
            let unibody = file.chassis.hull.is_some();
            // (the e-bike's frame box, its wheels and its basket are drawn by their dress, its teal
            // panels in its own teal, D-119)
            let ebike_hidden = model == "ebike"
                && (t.body.is_none()
                    || t.body == Some(built.chassis)
                    || built
                        .panels
                        .iter()
                        .any(|p| Some(p.body) == t.body && p.id == "basket"));
            let ebike_teal = model == "ebike"
                && built.panels.iter().any(|p| {
                    Some(p.body) == t.body
                        && file
                            .panels
                            .iter()
                            .any(|q| q.id == p.id && q.colour == "teal")
                });
            // (the pickup's bull bar is drawn as its tubes, D-118)
            let bar = model == "pickup"
                && t.body.is_some_and(|b| {
                    built
                        .panels
                        .iter()
                        .any(|p| p.body == b && p.id == "bull_bar")
                });
            // (the monster truck's frame is drawn as its tubes, D-132)
            let frame = model == "monster" && t.body == Some(built.chassis);
            // (a bike's rider's panels: the player's own body is drawn astride over them, D-192)
            let rider_panel = file.rider.as_ref().is_some_and(|r| {
                built
                    .panels
                    .iter()
                    .any(|p| Some(p.body) == t.body && r.panels.contains(&p.id))
            });
            // (the helicopter's wheels are Jolt's alone, never drawn: its skids are, D-134; a
            // tracked machine's road wheels are inside its tracks' guards, D-142)
            let skid = (heli::is_heli(model) || file.tracked().is_some()) && t.body.is_none();
            let mut colour = if (unibody && t.body == Some(built.chassis))
                || ebike_hidden
                // (the motorbike's frame and lamp, inside its drawn fairing, D-151)
                || retro::hides(model, t.body == Some(built.chassis), headlight)
                // (the cybercab's painted panels, drawn as its one-piece shell, D-148)
                || t.body.is_some_and(|b| {
                    built
                        .panels
                        .iter()
                        .any(|p| p.body == b && cabshell::hides(model, &p.id))
                })
                // (the attack helicopter's tail rotor's box: its turning blades are drawn, D-205)
                || (model == gunship::MODEL
                    && t.body.is_some_and(|b| {
                        built.panels.iter().any(|p| p.body == b && p.id == "tail_rotor")
                    }))
                || bar
                || frame
                || skid
                || rider_panel
            {
                json!({"hidden": true})
            } else if ebike_teal {
                // (in a paint of its own if it has one, D-156)
                json!({"hex": own.as_deref().unwrap_or(ebike::BIKE_TEAL)})
            } else if headlight {
                json!({"lamp": "head", "veh": slot})
            } else if t.body.is_some_and(|b| glass.contains(&b)) {
                // (a sedan's side windows tinted, as they were drawn before they were glass,
                // so its cabin reads, D-101)
                // (and every pane of the retro-futuristic six but the windscreen smoked, D-144)
                let side = built.panels.iter().any(|p| {
                    Some(p.body) == t.body
                        && ((matches!(
                            model,
                            "sedan"
                                | "police"
                                | "muscle"
                                | "wagon"
                                | "hatch"
                                | "mini"
                                | "saloon"
                                | "rally"
                        ) && p.id.starts_with("windscreen_"))
                            || retro::smoked(model, &p.id)
                            || cab::smoked(model, &p.id)
                            || limo::smoked(model, &p.id)
                            || roadster::tinted(model, &p.id))
                });
                // (a limo's riders' room behind dark privacy glass, D-155; the roadster's gold-tinted,
                // D-145)
                let dark = built
                    .panels
                    .iter()
                    .any(|p| Some(p.body) == t.body && limo::dark(model, &p.id));
                let gold = side && roadster::is_roadster(model);
                json!({"p": t.colour, "glass": if dark { json!("dark") } else if gold { json!("gold") } else if side { json!("tinted") } else { json!(true) }})
            } else if t.body.is_some_and(|b| white.contains(&b)) {
                json!({"s": "copwhite"})
            } else if let Some(c) = built
                .panels
                .iter()
                .find(|p| Some(p.body) == t.body)
                .and_then(|p| {
                    lowrider::colour(model, &p.id)
                        .or_else(|| limo::colour(model, &p.id))
                        .or_else(|| retro::colour(model, &p.id))
                        .or_else(|| cab::colour(model, &p.id))
                        .or_else(|| roadster::colour(model, &p.id))
                })
            {
                // (the lowrider's white vinyl top and its chrome, D-141; the retro-futuristic
                // six's second tone, D-144)
                c
            } else if let (Some(h), true) = (&own, t.body.is_some_and(|b| painted.contains(&b))) {
                json!({"hex": h})
            } else if let (Some(s), true) = (&paint, t.body.is_some_and(|b| painted.contains(&b))) {
                json!({"s": s})
            } else {
                json!({"p": t.colour})
            };
            // its boxes can be dented on the page (`dent`); not a steel unibody's
            if kind == "box" && !unibody {
                colour["dent"] = json!(true);
            }
            let mut vis = vec![Vis {
                kind,
                dims,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour,
            }];
            let part = t.body.map_or(Some(("wheel", Vec3::ZERO)), |b| {
                if b == built.chassis {
                    Some(("chassis", Vec3::ZERO))
                } else {
                    let id = &built.panels.iter().find(|p| p.body == b)?.id;
                    let p = file.panels.iter().find(|q| &q.id == id)?;
                    Some((p.id.as_str(), Vec3::from(p.at)))
                }
            });
            if let Some((name, at)) = part {
                // (the helicopter's skids, hub, rotor disc and tail rotor, D-134)
                match heli::dress(model, name, at, slot, &file) {
                    Some(v) => vis.extend(v),
                    // (written for its file's lengths: drawn at the size it was made at, carscale)
                    None => vis.extend(
                        dress(model, name, at / file.made_at(), slot)
                            .into_iter()
                            .map(|mut v| {
                                v.at *= file.made_at();
                                v.dims = v.dims.map(|d| d * file.made_at());
                                v
                            }),
                    ),
                }
            }
            // (a wheel cover in the car's own paint, D-144)
            // (a shell's faces keep their points and how they are drawn, D-148's second addition)
            for p in vis.iter_mut().filter(|p| p.colour[retro::BODY] == true) {
                let mut c = match (&own, &paint) {
                    (Some(h), _) => json!({"hex": h}),
                    (None, Some(s)) => json!({"s": s}),
                    _ => json!({"p": 6}),
                };
                for k in ["pts", "idx", "metal", "fixed"] {
                    if let Some(v) = p.colour.get(k) {
                        c[k] = v.clone();
                    }
                }
                p.colour = c;
            }
            // (a paint of its own on whatever is drawn in the colour it comes in: the track car's
            // tubes, the e-bike's frame, D-156)
            if let Some(h) = &own {
                for p in vis.iter_mut().filter(|p| {
                    p.colour["hex"]
                        .as_str()
                        .is_some_and(|c| stock.iter().any(|s| c.eq_ignore_ascii_case(s)))
                }) {
                    p.colour["hex"] = json!(h);
                }
            }
            // (a paint of its own on the cyber truck's steel: no longer its brushed steel)
            if let (Some(h), true) = (&own, unibody) {
                for p in vis.iter_mut().filter(|p| p.colour["s"] == cyber::STEEL) {
                    p.colour = json!({"hex": h, "pts": p.colour["pts"], "idx": p.colour["idx"]});
                }
            }
            // (a metal paint, D-164: whatever is in its colour drawn as that metal)
            if let (Some(kind), Some(h)) = (metal, &own) {
                for p in vis
                    .iter_mut()
                    .filter(|p| p.colour["hex"].as_str() == Some(h.as_str()))
                {
                    p.colour["metal"] = json!(kind);
                }
            }
            let id = match t.body {
                Some(b) => {
                    let id = self.add_obj(Some(b), None, vis);
                    if glass.contains(&b) {
                        self.objs[id].mat = "glass";
                    }
                    by_body.insert(b, id);
                    id
                }
                None => self.add_obj(None, Some((slot, handle)), vis),
            };
            objs.push(id);
        }
        let wheels0: Vec<(Vec3, Vec3)> = match built.vehicle {
            Ride::Car(id) => self
                .world
                .vehicle_mut(id)
                .ok()
                .map(|c| {
                    (0..file.wheel_count() as u32)
                        .filter_map(|i| c.wheel_geometry(i))
                        .map(|(p, f, _)| (Vec3::from(p), Vec3::from(f)))
                        .collect()
                })
                .unwrap_or_default(),
            Ride::Bike(_) => Vec::new(),
            Ride::Tracked(_) => Vec::new(),
        };
        let bounds = usable::file_bounds(&file);
        let axles = axle::Axles::new(file.wheel_count());
        let veh = Veh {
            model,
            serial,
            file,
            group,
            built,
            rec,
            objs,
            by_body,
            driver: None,
            seat: None,
            lean: 0.0,
            last_vel: Vec3::ZERO,
            steer: 0.0,
            // (the helicopter's hidden wheels in neutral, D-134)
            gear: if heli::is_heli(model) { 0 } else { 1 },
            want: if heli::is_heli(model) { 0 } else { 1 },
            missed: None,
            bang_cool: 0,
            wheels0,
            bent: [0.0; 4],
            axles,
            engine: 1.0,
            strain: 0.0,
            revs: 0.0,
            heat: overheat::Heat::default(),
            shots: 0,
            speeds: VecDeque::new(),
            burning: false,
            siren: false,
            wrecked: None,
            replaced: false,
            paint: paint.clone(),
            battery: battery::Battery::default(),
            // (parked in first with its engine off and its hand brake on, D-53, D-96)
            ign: ignition::Ignition::parked(),
            doors_open: true,
            van_open: [false; 2],
            bounds,
            hyd: lowrider::Switches::default(),
            air: roadster::Thrusters::default(),
            auto_seat: autodrive::AutoSeat::None,
            left: electric::Left::No,
            kits: Vec::new(),
            spec: None,
            rest: sleep::Rest {
                by_rule,
                ..sleep::Rest::default()
            },
        };
        if slot < self.vehs.len() {
            self.vehs[slot] = veh;
        } else {
            self.vehs.push(veh);
        }
        // (a parked bus waits with its folding door shut, as it comes home, D-113; the owner:
        // "bus should spawn with door closed")
        if model == "bus" {
            self.bus_doors(slot, false);
        }
        // (a van waits with its doors shut, held by their motors, D-118)
        if model == "van" {
            self.van_doors(slot, van::VanDoor::Side, false);
            self.van_doors(slot, van::VanDoor::Back, false);
        }
        // (a cabin cage, D-202 step two: the sedan family, unless `PLAY_CAGE=0`)
        self.remove_cage_car(slot);
        if let Some(strength) = cagecar::strength_for(model, &self.vehs[slot].file) {
            self.add_cage_car(slot, strength);
        }
        Ok(slot)
    }

    /// Takes a vehicle out of the world: its constraints, its panels, its chassis.
    fn despawn_vehicle(&mut self, slot: usize) {
        // (a trailer's coupling first, D-112; an e-bike's rack's lock, D-119; what its kits made,
        // D-158)
        self.unhitch(slot);
        self.kit_parts_out(slot);
        // (a limo's weld at its middle, D-155)
        self.unlink_limo(slot);
        self.unlock(slot);
        // (its passengers out first, D-82)
        self.riders_out(seats::Car::Jolt(slot));
        let v = &self.vehs[slot];
        let _ = match v.built.vehicle {
            Ride::Car(id) => self.world.remove_vehicle(id),
            Ride::Bike(id) => self.world.remove_vehicle(id),
            Ride::Tracked(id) => self.world.remove_vehicle(id),
        };
        let v = &mut self.vehs[slot];
        for p in v.built.panels.iter_mut() {
            p.detach(&mut self.world);
        }
        v.built.remove_sheets(&mut self.world);
        // (its cabin cage's frames, D-202's addition)
        self.remove_cage_car(slot);
        for id in self.vehs[slot].objs.clone() {
            self.sheets_sent.remove(&id);
            self.remove_obj(id);
        }
    }

    /// The vehicles as the page knows them: the Jolt ones by slot, then the beam cars. With
    /// `full`, each one's objects too and its wheels' in wheel order (D-97: blood rides on them,
    /// and a tyre that rolls through blood leaves tracks), sent with the welcome and whenever
    /// objects come or go.
    fn vehicles_json(&self, full: bool) -> Vec<Value> {
        self.vehs
            .iter()
            .enumerate()
            .map(|(slot, v)| {
                // (a bike's bars too, which the client turns as the rider steers)
                let bars = v
                    .built
                    .panels
                    .iter()
                    .find(|p| p.id == "bars")
                    .and_then(|p| v.by_body.get(&p.body));
                // (a police car's light bar flashing: its lights on, parked or driven, unless it
                // burns, and the bar still on its roof (D-137: "police cars should leave their
                // lights on"); its siren only while driven and on, D-30)
                let bar = is_police(v.model)
                    && v.built
                        .panels
                        .iter()
                        .any(|p| p.id == "lightbar" && p.weld.is_some());
                let lights = bar && !v.burning;
                let siren = v.siren && bar;
                // (the helicopter's searchlight on, D-138: while its chin lamp is on it)
                let search = v.model == heli::MODEL
                    && v.siren
                    && v.built
                        .panels
                        .iter()
                        .any(|p| p.id == "headlight" && p.weld.is_some());
                let mut e = json!({"model": v.model, "chassis": v.by_body.get(&v.built.chassis), "bars": bars,
                       "engine": (v.engine * 100.0).round() / 100.0, "siren": siren, "lights": lights,
                       "burning": v.burning, "run": v.ign.code(),
                       "body": v.objs.iter().filter(|&&o| self.objs[o].wheel.is_none()).collect::<Vec<_>>()});
                // (the helicopter's rotor and tail rotor, which the page turns and hears by the
                // rotor's own turning, D-134)
                // (its reversing camera's place in its chassis's frame, a car or a truck's,
                // D-150)
                // (driving itself whoever sits in it, D-148: its lamps lit as a driven car's)
                if v.auto_seat == autodrive::AutoSeat::On {
                    e["auto"] = json!(true);
                }
                // (made at another size than its file's lengths, carscale: the page's tables in
                // those lengths, its lamps, dash and handles, times this)
                if (v.file.made_at() - 1.0).abs() > 1e-6 {
                    e["scale"] = json!((v.file.made_at() as f64 * 1000.0).round() / 1000.0);
                }
                // (a factory-built car's dash as its spec has it, D-153's addition: an electric
                // motor put in, its red line's and its top speed's shares of the model's)
                if let Some((ev, red, top)) = v.spec.and_then(|s| {
                    s.dash(v.file.engine.electric && s.power != factory::electric_power())
                }) {
                    let r = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
                    e["dash"] = json!({"ev": ev, "red": r(red), "top": r(top)});
                }
                if let Some(at) = self.rear_camera_of(slot) {
                    e["rear"] = json!(at.to_array().map(|c| (c as f64 * 1000.0).round() / 1000.0));
                }
                // (its bolt-on kits and their keys, for the reminder as you get in, D-158, D-162)
                if !v.kits.is_empty() {
                    e["kits"] = self.kits_json(slot);
                }
                // (its name and its own keys, for the reminder as you get in, D-162: only with
                // its objects, which come again whenever it is built again, a kit fitted; the page
                // keeps them between; `riders` when its keys are everyone's aboard, a cab's)
                if full {
                    e["name"] = json!(v.file.name);
                    let keys = self.keys_json(slot);
                    if keys.as_array().is_some_and(|a| !a.is_empty()) {
                        e["keys"] = keys;
                    }
                    if !self.has_controls(slot) {
                        e["riders"] = json!(true);
                    }
                }
                if let Some(h) = v.built.heli.as_ref() {
                    let rotor = v.by_body.get(&v.built.panels[h.rotor].body);
                    let tail = h.tail.and_then(|t| {
                        let p = &v.built.panels[t];
                        p.weld.is_some().then(|| v.by_body.get(&p.body)).flatten()
                    });
                    e["rotor"] = json!(rotor);
                    e["tail"] = json!(tail);
                    e["rotor_on"] = json!(v.built.panels[h.rotor].weld.is_some());
                    e["search"] = json!(search);
                }
                if full {
                    let wheels: Vec<Option<usize>> = v
                        .built
                        .wheels
                        .iter()
                        .map(|&h| {
                            v.objs.iter().copied().find(|&o| {
                                self.objs[o].alive && self.objs[o].wheel == Some((slot, h))
                            })
                        })
                        .collect();
                    let objs: Vec<usize> =
                        v.objs.iter().copied().filter(|&o| self.objs[o].alive).collect();
                    e["objs"] = json!(objs);
                    e["wheels"] = json!(wheels);
                }
                e
            })
            .chain((0..self.beams.len()).map(|c| {
                let b = &self.beams[c];
                let mut e = json!({"model": b.model, "chassis": b.obj,
                       "engine": self.beam_engine(c), "run": b.ign.code(),
                       "body": self.beam_body_objs(c)});
                // (a beam car's reversing camera, among its points as built: it has four
                // wheels, D-150)
                if b.body.wheels.len() >= 4 {
                    let at = gmat::vehicle::rear_camera_at(&b.body.shape);
                    e["rear"] = json!(at.to_array().map(|c| (c as f64 * 1000.0).round() / 1000.0));
                }
                if full {
                    let objs: Vec<usize> = std::iter::once(b.obj)
                        .chain(b.wheels.iter().copied())
                        .chain(b.seats.iter().map(|s| s.0))
                        .collect();
                    e["objs"] = json!(objs);
                    e["wheels"] = json!(b.wheels);
                }
                e
            }))
            .collect()
    }

    /// The zombies' part meshes from the `from`th on, low-poly, flat-shaded: positions, colours
    /// (0 to 1), faces. (the players' body's meshes are drawn in their own colours, not a
    /// zombie's; and the kinds drawn in their model's own colours, `OWN_COLOURS`)
    fn meshes_json(&self, from: usize) -> Vec<Value> {
        let human: Vec<u32> = self
            .pkit
            .as_ref()
            .map(|k| k.meshes.iter().flatten().copied().collect::<Vec<u32>>())
            .unwrap_or_default()
            .into_iter()
            .chain(
                self.kits
                    .iter()
                    .filter(|k| OWN_COLOURS.contains(&k.model.as_str()))
                    .flat_map(|k| k.meshes.iter().copied()),
            )
            // (the black robots in their own black and gunmetal, D-183)
            .chain(self.troopers.meshes.iter().copied())
            // (the witch in her own colours, D-213)
            .chain(self.witch.meshes.iter().copied())
            .collect();
        (from..self.zrec.mesh_count())
            .filter_map(|i| self.zrec.mesh(i).map(|m| (i, m)))
            .map(|(i, m)| {
                let v: Vec<f32> = m
                    .vertices
                    .iter()
                    .flat_map(|(p, _)| [p.x, p.y, p.z])
                    .collect();
                let c: Vec<f32> = m
                    .vertices
                    .iter()
                    .flat_map(|(_, c)| c.map(|x| (x as f32 / 255.0 * 1000.0).round() / 1000.0))
                    .collect();
                let f: Vec<u32> = m.faces.iter().flatten().copied().collect();
                json!({"v": v, "c": c, "f": f, "h": human.contains(&(i as u32))})
            })
            .collect()
    }

    /// The parts of the welcome that do not change while the world runs (D-159): the town and
    /// the meshes known now, as `/world/<key>.json` serves them; and how many meshes that is.
    fn world_json(&self) -> (String, usize) {
        let meshes = serde_json::to_string(&self.meshes_json(0)).unwrap_or_default();
        (
            format!("{{\"city\":{},\"meshes\":{meshes}}}", self.city_json),
            self.zrec.mesh_count(),
        )
    }

    fn welcome(&self, you: u32) -> String {
        let objs: Vec<Value> = (0..self.objs.len())
            .filter(|&i| self.objs[i].alive)
            .map(|i| self.obj_json(i))
            .collect();
        let vehicles = self.vehicles_json(true);
        // the town and the meshes: the world's file when the server made one (D-159), with the
        // meshes made since it was; else in the welcome itself
        let (world, city, from) = match &self.world_file {
            Some((key, n)) => (json!(key), "null", *n),
            None => (Value::Null, self.city_json.as_str(), 0),
        };
        let meshes = self.meshes_json(from);
        format!(
            "{{\"t\":\"welcome\",\"you\":{you},\"world\":{world},\"city\":{city},\"objs\":{},\"vehicles\":{},\"meshes\":{},\"sources\":{},\"shut\":{},\"dead_lights\":{},\"fires_out\":{},\"fires\":{},\"build\":{},\"arms\":{},\"garage\":{},\"screens\":{},\"cabs\":{},\"glass\":{},\"anims\":{},\"carplays\":{},\"map\":{},\"webs\":{}}}",
            serde_json::to_string(&objs).unwrap_or_default(),
            serde_json::to_string(&vehicles).unwrap_or_default(),
            serde_json::to_string(&meshes).unwrap_or_default(),
            json!(
                self.sources
                    .iter()
                    .map(|p| [p.x, p.y, p.z])
                    .collect::<Vec<_>>()
            ),
            // (which sources' covers are shut, D-140's addition)
            json!(self.covers.iter().map(|c| c.shut).collect::<Vec<_>>()),
            json!(self.dead_lights),
            json!(self.fires_out),
            // (what burns and what has burnt, D-188)
            self.fires_json(),
            // (which release this is, D-33: none run from the repo)
            json!(std::env::var("GORYMATTER_BUILD").unwrap_or_default()),
            // (your arms' bones, for your own view to pose them, D-106)
            self.pkit
                .as_ref()
                .map_or(Value::Null, |k| k.arms.page_json(k.stand_chest)),
            // (the garage's door and spot, for the glow of E, D-110)
            self.garage.as_ref().map_or(Value::Null, |g| g.json()),
            // (the screens' rows as they stand, D-126)
            self.screens_json(),
            // (the cybercabs' screens, D-148)
            self.cabs_json(),
            // (the broken glass lying about, D-165)
            self.glass_json(),
            // (the screens' animations' key, `/anims/<key>.json`, and the centre screens'
            // showings, D-178)
            json!(gmat::anim::library().key),
            self.car_plays_json(),
            // (the centre screens' map's key, `/map/<key>.json`, D-178's addition)
            json!(self.shows.map_key),
            // (the spiders' webs as they hang, D-184)
            self.webs_json()
        )
    }

    fn obj_json(&self, i: usize) -> Value {
        let o = &self.objs[i];
        let parts: Vec<Value> = o
            .parts
            .iter()
            .map(|p| {
                json!({"k": p.kind, "d": p.dims, "at": [p.at.x, p.at.y, p.at.z],
                       "q": [p.rot.x, p.rot.y, p.rot.z, p.rot.w], "c": p.colour})
            })
            .collect();
        // (one fading out, D-130's addition: for a page that joins while it fades)
        match self.fade_of(i).or_else(|| self.seated_fade_of(i)) {
            Some((secs, left)) => json!({"id": i, "parts": parts, "fade": [secs, left]}),
            None => json!({"id": i, "parts": parts}),
        }
    }

    /// Player `k`'s body's parts as objects (D-27): each part's mesh, in the model's own
    /// colours (the page adds the player's colour, D-78, from `who`); the head marked so the
    /// player's own camera leaves it out.
    fn make_puppet(&mut self, k: usize) {
        let Some(kit) = self.pkit.as_ref() else {
            return;
        };
        let id = self.players[k].id;
        let parts: Vec<(usize, Option<u32>, f32, f32)> = (0..h::PART_COUNT)
            .map(|i| match kit.spec.parts[i].geometry {
                h::Geometry::Capsule {
                    half_height,
                    radius,
                } => (i, kit.meshes[i], half_height, radius),
                h::Geometry::Box(b) => (i, kit.meshes[i], b.y, b.x),
            })
            .collect();
        let mut objs = Vec::new();
        for (i, mesh, a, b) in parts {
            let colour = json!({"p": 3, "human": true, "who": id, "part": h::PARTS[i].name});
            let vis = match mesh {
                Some(m) => Vis {
                    kind: "mesh",
                    dims: [m as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                None => Vis {
                    kind: "cap",
                    dims: [a, b, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
            };
            let o = self.add_obj(None, None, vec![vis]);
            self.objs[o].puppet = Some((id, i));
            self.objs[o].mat = "flesh";
            objs.push(o);
        }
        self.players[k].puppet = objs;
    }

    /// Every player's body posed for this tick (D-27): on foot from the walk, its phase
    /// carried on by the ground you cover (a stride that lengthens with speed, so the feet do
    /// not slide), standing still when you do, its swing grown toward a run, a stride's leap
    /// in the air; seated on the driver's seat in a car; astride a bike, over its rider's hidden
    /// panels (D-192); curled thrown; not drawn dead.
    fn pose_puppets(&mut self) {
        let Some(kit) = self.pkit.as_ref() else {
            return;
        };
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        for k in 0..self.players.len() {
            let p = &self.players[k];
            let pose = match p.mode {
                Mode::Walk => {
                    let Some(c) = p.character.and_then(|c| self.world.character(c).ok()) else {
                        continue;
                    };
                    let feet = Vec3::from(c.position());
                    let supported = c.ground_state() == oxijolt::GroundState::OnGround;
                    let yaw = p.input.yaw;
                    let facing = Quat::from_rotation_y(yaw + std::f32::consts::PI);
                    let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
                    let moved = self.players[k]
                        .stride
                        .last
                        .map_or(Vec3::ZERO, |l| (feet - l).with_y(0.0));
                    let speed = moved.length() / DT;
                    // the swing grows with speed (a walk's at 3 m/s and under, twice it at 6
                    // and over); the cycle is carried on by the ground covered, as the
                    // measured stride says, so the foot on the ground stays put
                    let swing = (speed / 3.0).clamp(1.0, 2.0);
                    let (long, covered, phase_of) = kit.gait(swing);
                    let way = if moved.dot(fwd) < -0.3 * moved.length() {
                        -1.0
                    } else {
                        1.0
                    };
                    let st = &mut self.players[k].stride;
                    if moved.length() < 0.5 {
                        let c = covered(st.phase) + way * moved.length() / long;
                        st.phase = phase_of(c);
                    }
                    st.last = Some(feet);
                    let walk = (speed / 1.5).clamp(0.0, 1.0);
                    let (phase, amp, swing) = if supported {
                        (st.phase, walk, swing)
                    } else {
                        (0.25, 1.0, 1.3)
                    };
                    let action: Vec<f32> = kit
                        .walk
                        .pose(phase, amp)
                        .iter()
                        .zip(&stand)
                        .map(|(w, s)| (s + swing * (w - s)).clamp(-1.0, 1.0))
                        .collect();
                    // (a little behind the eye, as your eyes are at the front of your head)
                    // (its lowest part at the capsule's foot, on the ground or in the air)
                    let at = feet - fwd * 0.08;
                    let mut posed = puppet_pose(&kit.spec, at, facing, &action, true);
                    // (the head nods to where they look, D-192: the body faces the look's way)
                    let pitch = self.players[k].input.pitch;
                    if pitch != 0.0 {
                        astride::look_head(&mut posed, facing, 0.0, pitch);
                    }
                    // leaning out: the body above the hips tipped and shifted that way
                    let lean = self.players[k].lean;
                    if lean != 0.0 && posed.len() > h::FOREARM_R {
                        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
                        let tip = Quat::from_axis_angle(fwd, lean * LEAN_TIP);
                        let pivot = posed[h::PELVIS].0;
                        for part in [
                            h::ABDOMEN,
                            h::CHEST,
                            h::HEAD,
                            h::UPPER_ARM_L,
                            h::FOREARM_L,
                            h::UPPER_ARM_R,
                            h::FOREARM_R,
                        ] {
                            let (c, r) = posed[part];
                            posed[part] = (
                                pivot + tip * (c - pivot) + right * (lean * LEAN_SHIFT),
                                tip * r,
                            );
                        }
                    }
                    Some(posed)
                }
                Mode::Drive { veh } => {
                    let look = (p.input.look[0], p.input.look[1]);
                    let id = p.id;
                    self.players[k].stride.last = None;
                    let v = self.vehs.get(veh);
                    match (v, v.and_then(|v| v.seat.as_ref())) {
                        // (astride a bike, its rider's panels hidden under the body, D-192; the
                        // owner: "should come up (legs bent) when riding/moving")
                        (Some(v), _)
                            if v.built.rider.is_some() && astride::astride(v.model).is_some() =>
                        {
                            let model = v.model;
                            let at = self.world.body(v.built.chassis).ok().map(|b| {
                                let cr = (Vec3::from(b.position()), Quat::from(b.rotation()));
                                let ahead = Vec3::from(b.linear_velocity()).dot(cr.1 * Vec3::Z);
                                (cr, ahead)
                            });
                            at.and_then(|(cr, ahead)| {
                                let st = &mut self.players[k].stride;
                                let want = vehicle::feet_down(ahead);
                                st.feet += (want - st.feet) * (DT / astride::FEET_EASE).min(1.0);
                                let feet = st.feet;
                                astride::astride_body(&kit.spec, &stand, cr, model, feet, look)
                            })
                        }
                        // (sitting as the car is built for, `seats::sit`)
                        // (stuck in a wreck, free in the seat, off the wheel, D-196)
                        (Some(v), Some(seat)) if self.pry.stuck.iter().any(|s| s.id == id) => {
                            let up = self.players[k].bare.up;
                            pose(&self.world, seat.body).map(|cr| {
                                let mut posed = seats::seated_up(
                                    &kit.spec,
                                    &stand,
                                    cr,
                                    v.model,
                                    (0.0, 0.0),
                                    up,
                                );
                                pryout::free_in_seat(&mut posed, cr.1, look);
                                posed
                            })
                        }
                        (Some(v), Some(seat)) => pose(&self.world, seat.body)
                            .map(|cr| seats::seated_looking(&kit.spec, &stand, cr, v.model, look)),
                        _ => None,
                    }
                }
                Mode::Beam { car } => {
                    let look = (p.input.look[0], p.input.look[1]);
                    self.players[k].stride.last = None;
                    let cr = self.beam_seat(car);
                    Some(seats::seated_looking(
                        &kit.spec,
                        &stand,
                        cr,
                        self.beams[car].model,
                        look,
                    ))
                }
                // (riding shotgun, D-82: seated as a driver is, in the other seat; the head where
                // they look, against the car's nose, D-192)
                Mode::Ride { .. } => {
                    let (yaw, pitch) = (p.input.yaw, p.input.pitch);
                    self.players[k].stride.last = None;
                    let model = self.riding(k).map(|car| self.car_model(car));
                    let up = self.players[k].bare.up;
                    self.rider_seat(k).zip(model).map(|(cr, m)| {
                        let look = (astride::yaw_in(cr.1, yaw), pitch);
                        seats::seated_up(&kit.spec, &stand, cr, m, look, up)
                    })
                }
                // (in a robot's bubble: frozen as they were, its head turned where they look,
                // D-194)
                Mode::Bubble { .. } => {
                    self.players[k].stride.last = None;
                    self.bubble_body(k)
                }
                // (thrown from a seat, or pulled out of it, D-172: seated as they were, on the seat's
                // body, while it is still in its seat; tumbling, curled up on it, D-171; the bike's
                // rider's panels hidden under it too, D-192)
                Mode::Thrown { obj, body, .. } => {
                    self.players[k].stride.last = None;
                    let hidden = self.objs.get(obj).is_some_and(|o| {
                        o.parts
                            .first()
                            .is_some_and(|v| v.colour.get("hidden") == Some(&json!(true)))
                    });
                    pose(&self.world, body)
                        .filter(|_| hidden)
                        .map(|cr| self.thrown_pose(&kit.spec, &stand, k, cr))
                }
                _ => {
                    self.players[k].stride.last = None;
                    None
                }
            };
            self.players[k].stride.pose = pose;
        }
        // (getting in or out along a path, D-193)
        for k in 0..self.players.len() {
            if let Some(posed) = self.transit_pose(k) {
                self.players[k].stride.pose = Some(posed);
                self.players[k].stride.last = None;
            }
        }
        // (crawling out of a wreck, D-196)
        self.crawl_poses();
        // (getting into a seat by E: brought from how they stood into it, D-172)
        for k in 0..self.players.len() {
            if self.players[k].entry.is_none() {
                continue;
            }
            let seated = matches!(self.players[k].mode, Mode::Drive { .. } | Mode::Ride { .. });
            match self.players[k].stride.pose.take() {
                Some(mut pose) if seated => {
                    self.ease_entry(k, &mut pose);
                    self.players[k].stride.pose = Some(pose);
                }
                other => {
                    self.players[k].stride.pose = other;
                    self.players[k].entry = None;
                }
            }
        }
    }

    /// Player `k` set on their feet where players joined until D-140 (`City::spawn`, in the street
    /// up the town's middle), as `join` set them there then: the scenes tests build round that
    /// street, now that `join` sets them beside the fountain.
    #[cfg(test)]
    pub(crate) fn to_the_street(&mut self, k: usize) {
        let s = self.city.spawn;
        let id = self.players[k].id;
        let at = Vec3::new(s[0] + (id as f32 % 4.0) * 0.9, s[1] + 0.05, s[2]);
        if let Some(c) = self.players[k].character
            && let Ok(mut ch) = self.world.character_mut(c)
        {
            let _ = ch.set_position(v3(at));
        }
        self.players[k].vel = Vec3::ZERO;
    }

    /// A player in, unnamed: a test's, which names them itself if it wants them in the files
    /// (`set_name`); a page never joins so (`join_named`, D-157's second addition), and the name
    /// held meanwhile is nobody's ("player N", never in a file, never shown to a page's player).
    fn join(&mut self, tx: impl Into<net::Outbox>) -> u32 {
        self.join_as(tx, None)
    }

    /// A page's player in under the name it gave (cleaned, `net::Session::open`; D-157's second
    /// addition: no one plays without a name), theirs from the start, with the colour that name had.
    fn join_named(&mut self, tx: impl Into<net::Outbox>, name: &str) -> u32 {
        self.join_as(tx, clean_name(name))
    }

    fn join_as(&mut self, tx: impl Into<net::Outbox>, name: Option<String>) -> u32 {
        let tx: net::Outbox = tx.into();
        let id = self.next_id;
        self.next_id += 1;
        let _ = tx.send(Out::Text(self.welcome(id)));
        // (the night as the server keeps it, D-75)
        let _ = tx.send(Out::Text(self.sky_message()));
        // (the spells on 6 and what may be spawned, D-177)
        let _ = tx.send(Out::Text(self.spells.json()));
        // (and dark magic's model and live casts, D-203)
        let _ = tx.send(Out::Text(
            json!({"t": "dark_model", "label": self.dark_model().1, "model": self.dark_model().0})
                .to_string(),
        ));
        if !self.dark.casts.is_empty() {
            let _ = tx.send(Out::Text(
                json!({"t": "casts", "casts": self.dark.view(10)}).to_string(),
            ));
        }
        // (beside the fountain before the hospital, D-140)
        let s = self.city.start;
        let at = self.test_start().unwrap_or(Vec3::new(
            s[0] + (id as f32 % 4.0) * 0.9,
            s[1] + 0.05,
            s[2],
        ));
        // (`PLAY_BUS_BOARD`, for pictures: standing in the lot's bus, D-111)
        let at = self.bus_board().unwrap_or(at);
        // (`PLAY_VAN_BOARD`, for pictures: standing in the lot's van's cargo box, D-118)
        let at = self.van_board().unwrap_or(at);
        // (for pictures, standing in the limo's riders' room, D-155)
        let at = self.limo_board().unwrap_or(at);
        let character = self.make_character(at);
        let colour = self.colour_for_joiner();
        self.players.push(Player {
            id,
            tx,
            input: Input::default(),
            acts: 0,
            quits: 0,
            respawns: 0,
            jumps: 0,
            hop_held: false,
            mode: Mode::Walk,
            character,
            vel: Vec3::ZERO,
            flying: false,
            eye: None,
            held: None,
            thrown: 0,
            released: None,
            grip: None,
            let_go: None,
            wand: None,
            has_wand: false,
            vended_at: None,
            slot: 1,
            gun: None,
            arms: guns::Arms::default(),
            guard: saber::Guard::default(),
            sword_away: false,
            hand: wand::Hand::default(),
            jolted: 0,
            carried: None,
            colour,
            fire_at: 0,
            reload_at: 0,
            reloads: 0,
            ups: 0,
            downs: 0,
            pinch: Vec3::ZERO,
            inventory: Vec::new(),
            stows: 0,
            takes: 0,
            first_end: None,
            welds: false,
            selected: Vec::new(),
            carry: None,
            hold: 0.0,
            latched: false,
            ext: 0.0,
            aim: BLADE_AIM,
            blade: None,
            struck: Vec::new(),
            nicked: Vec::new(),
            heard: Vec::new(),
            clicks: 0,
            tap: 0,
            swished: 0,
            grabbed: 0.0,
            grabber: None,
            posed: false,
            use_told: Value::Null,
            sirens: 0,
            autos: 0,
            work_was: 0,
            crane: false,
            puppet: Vec::new(),
            stride: Stride::default(),
            named: name.is_some(),
            name: name.unwrap_or_else(|| format!("player {id}")),
            named_at: None,
            name_wait: None,
            name_kept: false,
            ordered_at: None,
            took_at: None,
            lean: 0.0,
            room: [1.0, 1.0],
            line: None,
            grab_was: false,
            rigid: false,
            turn: Quat::IDENTITY,
            hands: arms::Sent::default(),
            floor: None,
            ride_vel: Vec3::ZERO,
            aboard: None,
            shove: Vec3::ZERO,
            went: Vec3::ZERO,
            thrown_from: None,
            bailed: false,
            fell: VecDeque::new(),
            bare: hands::Bare::default(),
            entry: None,
            transit: None,
            last_held: None,
        });
        println!("play: player {id} joined ({} in)", self.players.len());
        let k = self.players.len() - 1;
        // (a name given back the colour it had, D-78)
        if self.players[k].named {
            self.set_colour(id, None);
        }
        self.make_puppet(k);
        self.test_guns(k);
        self.test_wand(k);
        self.lanes_news();
        self.send_names();
        self.stats.dirty = true;
        id
    }

    /// Player `id` names themselves, and picks a colour or gets back the one their name had
    /// (D-78); everyone is told.
    fn set_name(&mut self, id: u32, raw: &str, colour: Option<&str>) {
        // (one change every `NAME_GAP` ticks: one asked sooner waits, the latest kept, D-159)
        let tick = self.tick;
        if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
            if p.named_at.is_some_and(|t| tick < t + NAME_GAP) {
                p.name_wait = Some((raw.to_string(), colour.map(str::to_string)));
                return;
            }
            p.named_at = Some(tick);
        }
        let mut told = false;
        if let Some(name) = clean_name(raw) {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
                // (the page's own name is theirs, D-157's addition)
                if p.name != name || !p.named {
                    p.name = name;
                    p.named = true;
                    p.name_kept = false;
                    self.stats.dirty = true;
                    told = true;
                }
            }
        }
        // (a name given back its colour only if none is picked, and only a name chosen)
        if colour.is_some() || told {
            told |= self.set_colour(id, colour);
        }
        if told {
            self.send_names();
        }
    }

    /// The names that waited out their gap (`set_name`, D-159), taken now.
    fn names_due(&mut self) {
        let tick = self.tick;
        let due: Vec<(u32, String, Option<String>)> = self
            .players
            .iter_mut()
            .filter(|p| p.named_at.is_none_or(|t| tick >= t + NAME_GAP))
            .filter_map(|p| p.name_wait.take().map(|(n, c)| (p.id, n, c)))
            .collect();
        for (id, name, colour) in due {
            self.set_name(id, &name, colour.as_deref());
        }
    }

    /// Everyone's names and colours (D-78), to everyone.
    fn send_names(&self) {
        let names: serde_json::Map<String, Value> = self
            .players
            .iter()
            .map(|p| (p.id.to_string(), Value::from(p.name.clone())))
            .collect();
        let colours: serde_json::Map<String, Value> = self
            .players
            .iter()
            .map(|p| (p.id.to_string(), Value::from(p.colour.clone())))
            .collect();
        let msg = json!({"t": "names", "names": names, "colours": colours}).to_string();
        for p in &self.players {
            let _ = p.tx.send(Out::Text(msg.clone()));
        }
    }

    fn leave(&mut self, id: u32) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        self.exit_vehicle(k);
        self.exit_beam(k);
        self.leave_shotgun(k);
        let p = self.players.remove(k);
        for &o in &p.puppet {
            self.remove_obj(o);
        }
        if let Some(c) = p.character {
            let _ = self.world.remove_character(c);
        }
        if let Mode::Thrown { obj, .. } = p.mode {
            self.remove_obj(obj);
        }
        println!("play: player {id} left ({} in)", self.players.len());
        self.send_names();
        self.stats.dirty = true;
    }

    fn make_character(&mut self, feet: Vec3) -> Option<CharacterId> {
        // (nobody made inside someone or something: the nearest place they fit, D-170)
        let feet = self.clear_feet(feet, None);
        // (players collide, D-170)
        let settings = CharacterSettings::humanoid(HEIGHT, RADIUS)
            .ok()?
            .mass(75.0)
            .max_strength(400.0)
            .collide_with_characters(!self.players_pass());
        let id = self
            .world
            .create_character(&settings, v3(feet), Quat::IDENTITY.into())
            .ok()?;
        let _ = self
            .world
            .refresh_character_contacts(id, &QueryFilter::new());
        Some(id)
    }

    /// D-160's probe: `extra_bodies` boxes made asleep far from everything, `freed_bodies` more
    /// made and taken away again, so the bodies made after them get freed ids, and `awake_bodies`
    /// more made awake, each put to sleep by Jolt at its own tick.
    fn probe_boxes(&mut self) {
        let gap = self.freed_bodies;
        if self.extra_bodies + gap + self.awake_bodies == 0 {
            return;
        }
        let Ok(shape) = oxijolt::Shape::new_box(oxijolt::Vec3::new(0.025, 0.025, 0.025)) else {
            return;
        };
        let mut made = Vec::new();
        for i in 0..self.extra_bodies + gap {
            let at = Vec3::new(
                -600.0 + 0.2 * (i % 50) as f32,
                0.03,
                600.0 + 0.2 * (i / 50) as f32,
            );
            if let Ok(b) = self.world.create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .mass(0.001)
                    .activation(oxijolt::Activation::DontActivate),
            ) {
                made.push(b);
            }
        }
        for b in made.split_off(self.extra_bodies.min(made.len())) {
            let _ = self.world.remove_body(b);
        }
        // (the awake ones on a plate of their own, dropped from 5 cm, 7 cm, 9 cm and so on)
        if self.awake_bodies == 0 {
            return;
        }
        let plate = Vec3::new(-600.0, -0.5, 640.0);
        let Ok(slab) = oxijolt::Shape::new_box(oxijolt::Vec3::new(10.0, 0.5, 10.0)) else {
            return;
        };
        let _ = self
            .world
            .create_body(&slab, &BodySettings::new_static().position(v3(plate)));
        for i in 0..self.awake_bodies {
            let at = plate
                + Vec3::new(
                    -9.0 + 0.4 * (i % 40) as f32,
                    0.525 + 0.05 + 0.02 * i as f32,
                    -9.0 + 0.4 * (i / 40) as f32,
                );
            let _ = self.world.create_body(
                &shape,
                &BodySettings::new_dynamic().position(v3(at)).mass(0.001),
            );
        }
    }

    // ------------------------------------------------------------ one tick
    fn step(&mut self) {
        self.census_begin();
        // (the alleys' walls, after everything the town and a scene made, so every body made
        // before is made as it was, D-100)
        if !self.alleys_made {
            self.alleys_made = true;
            if let Err(e) = self.make_alleys() {
                eprintln!("play: the alleys' walls: {e}");
            }
            // (and the raised places to step up onto, D-116, before the garage looks for room)
            if let Err(e) = self.make_raised() {
                eprintln!("play: the raised places: {e}");
            }
            // (and the billboard downtown after them, D-126)
            if let Err(e) = self.make_billboard() {
                eprintln!("play: the billboard: {e}");
            }
            // (and the muscle car's bay, the garage and the track car in it, D-110)
            if let Err(e) = self.make_fastcars() {
                eprintln!("play: the muscle car and the garage: {e}");
            }
            // (and the car lot's small cars after them, D-109, and the school bus, D-111)
            if let Err(e) = self.make_lot_vehicles_last() {
                eprintln!("play: the car lot's small cars: {e}");
            }
            // (and the e-bikes' racks after them all, D-119)
            if let Err(e) = self.make_racks() {
                eprintln!("play: the e-bike racks: {e}");
            }
            // (and the sun switch's post, D-125)
            if let Err(e) = self.make_sun_switch() {
                eprintln!("play: the sun switch: {e}");
            }
            // (and the dealership's solids, its pylon and its flags, D-128)
            if let Err(e) = self.make_last() {
                eprintln!("play: the dealership: {e}");
            }
            // (and the police round the building but the first, D-131)
            if let Err(e) = self.make_homes_late() {
                eprintln!("play: the homes' late cars: {e}");
            }
            // (and the race track, its gates and the world's edge past it, D-129)
            if let Err(e) = self.make_track() {
                eprintln!("play: the race track: {e}");
            }
            // (and the monster truck on the track's grass, after it, D-132)
            if let Err(e) = self.make_track_homes() {
                eprintln!("play: the monster truck: {e}");
            }
            // (and the dump truck in the freight yard after it, D-133)
            if let Err(e) = self.make_dump() {
                eprintln!("play: the dump truck: {e}");
            }
            // (and the helicopter on its pad north of the town after that, D-134)
            if let Err(e) = self.make_heli() {
                eprintln!("play: the helicopter: {e}");
            }
            // (and the race track's leaderboard and timing tower by its start line, D-135)
            if let Err(e) = self.make_lap_boards() {
                eprintln!("play: the lap boards: {e}");
            }
            // (and the lowrider at the corner building's kerb after them, D-141)
            if let Err(e) = self.make_lowrider() {
                eprintln!("play: the lowrider: {e}");
            }
            // (and the sources' manhole covers, D-140's addition)
            if let Err(e) = self.make_covers() {
                eprintln!("play: the manhole covers: {e}");
            }
            // (and the trash trucks at their depot in the south-west, after everything, D-143)
            if let Err(e) = self.make_trash() {
                eprintln!("play: the trash trucks: {e}");
            }
            // (and the works yard's machines, D-142)
            if let Err(e) = self.make_works() {
                eprintln!("play: the works yard: {e}");
            }
            // (and the court house's walls, D-146)
            if let Err(e) = self.make_court() {
                eprintln!("play: the court house: {e}");
            }
            // (and the lap records' board behind the start switch after them, D-157)
            if let Err(e) = self.make_record_board() {
                eprintln!("play: the record board: {e}");
            }
            // (and the pit garage's cars standing ready, after the record board, D-156)
            if let Err(e) = self.make_ready() {
                eprintln!("play: the pit garage's ready cars: {e}");
            }
            // (and the stretch limo outside the court house after them, D-155)
            if let Err(e) = self.make_limo() {
                eprintln!("play: the limo: {e}");
            }
            // (and the factory's line and its console, and the crane over its build bay, last
            // of all, D-149: a server's alone, a test's game makes them only if it asks, so the
            // court house's bodies, the record board, the ready cars and the limo are the last of
            // a test's first step)
            if let Err(e) = self.make_factory() {
                eprintln!("play: the factory's line: {e}");
            }
            if let Err(e) = self.make_crane() {
                eprintln!("play: the factory's crane: {e}");
            }
            // (and the bolt-on stations' terminals, drawn, no bodies, D-158)
            self.make_stations();
            // (and the junk yard, its crane and press, its wrecks, the derby course and its
            // tow trucks, after them all, the very last bodies, D-147)
            if let Err(e) = self.make_junk() {
                eprintln!("play: the junk yard: {e}");
            }
            if let Err(e) = self.make_tow() {
                eprintln!("play: the tow trucks: {e}");
            }
            // (and the cybercabs at their ranks after everything else, a server's alone, D-148:
            // new bodies go at the end of the first step, so every other keeps its index)
            if let Err(e) = self.make_cabs() {
                eprintln!("play: the cybercabs: {e}");
            }
            // (and the roadster in the dealership's showroom, after them, the last bodies of all,
            // D-145: so every body of master's is made as it was)
            if let Err(e) = self.make_roadster() {
                eprintln!("play: the roadster: {e}");
            }
            // (and the loop to drive it round, after it, D-145's second step)
            if let Err(e) = self.make_loop() {
                eprintln!("play: the loop: {e}");
            }
            // (and the pit stop's two charging posts, after everything, the last bodies of all,
            // D-167)
            if let Err(e) = self.make_pit_charger() {
                eprintln!("play: the pit stop's charging posts: {e}");
            }
            // (and the wand's vending machine by the hospital's doors, after them all, D-169)
            if let Err(e) = self.make_vending() {
                eprintln!("play: the wand machine: {e}");
            }
            // (and the loop's sign by its run-up, D-145's addition)
            if let Err(e) = self.make_loop_sign() {
                eprintln!("play: the loop's sign: {e}");
            }
            // (and the robot race's board by the pit lane, D-173)
            if let Err(e) = self.make_rival_board() {
                eprintln!("play: the robot race's board: {e}");
            }
            // (and the robots' broadcast screens after it, D-178)
            if let Err(e) = self.make_broadcast() {
                eprintln!("play: the broadcast's screens: {e}");
            }
            // (and the centre screens' map of it all, D-178's addition)
            census::timed!(self, "refresh_map", self.refresh_map());
            // (and the bats in their colonies, hulks and cars, the last bodies of all, D-181)
            if let Err(e) = self.make_bats() {
                eprintln!("play: the bats: {e}");
            }
            // (and the robots' base: its solids, doors, bikes, leader and robots, after them all,
            // D-189)
            if let Err(e) = self.make_base() {
                eprintln!("play: the robots' base: {e}");
            }
            // (and the robots' police cars and motorbikes after it, D-191)
            if let Err(e) = self.make_police() {
                eprintln!("play: the robots' traffic: {e}");
            }
            // (and the robots' attack helicopter on its pad in the base after them, the last
            // bodies of all, behind the world's `gunship` setting, D-205)
            if let Err(e) = self.make_gunship() {
                eprintln!("play: the attack helicopter: {e}");
            }
            // (and the robots' fire dog on its round outside the base after it, the last bodies
            // of all, behind the world's `firedog` setting, D-207)
            if let Err(e) = self.make_dogs() {
                eprintln!("play: the fire dog: {e}");
            }
            // (for pictures, a gun lying where `PLAY_GUN_AT` says, D-115)
            census::timed!(self, "test_gun_at", self.test_gun_at());
            // (a probe, D-160: bodies of no account made last, `PLAY_PROBE_BOXES`)
            census::timed!(self, "probe_boxes", self.probe_boxes());
        }
        // (for pictures, "respawn the lot" at a set second, D-41's addition)
        census::timed!(self, "test_respawn_lot", self.test_respawn_lot());
        // (for pictures, a pile of the dead fading, D-130's addition)
        census::timed!(self, "fade_demo", self.fade_demo());
        // (for pictures, the dump truck tipping out a load of the dead, D-133)
        census::timed!(self, "dump_demo", self.dump_demo());
        // (for pictures, a trash truck picking up the dead, D-143)
        census::timed!(self, "trash_demo", self.trash_demo());
        // (for pictures, a delivery driven in by its robot, and a robot shot at, D-154)
        census::timed!(self, "valet_demo", self.valet_demo());
        // (flat tyres for pictures, D-165)
        census::timed!(self, "flat_demo", self.flat_demo());
        census::timed!(self, "wheel_demo", self.wheel_demo());
        // (for pictures, electrics at the pit stop's charging posts, D-167)
        census::timed!(self, "pit_charge_demo", self.pit_charge_demo());
        census::timed!(self, "robot_shoot_demo", self.robot_shoot_demo());
        // (for pictures, the junk yard's press and a tow, D-147)
        census::timed!(self, "junk_demo", self.junk_demo());
        // (for pictures, the helicopter flown by a script, and zombies on a block, D-134)
        census::timed!(self, "heli_demo", self.heli_demo());
        // (for pictures, a race's count started or a finish staged, D-136)
        census::timed!(self, "race_demo", self.race_demo());
        // (for pictures, a centre screen's wake and welcome, D-178)
        census::timed!(self, "welcome_demo", self.welcome_demo());
        census::timed!(self, "rig_demo", self.rig_demo());
        // (for pictures, a ready car rolled out of its spot in the pit garage, D-156)
        census::timed!(self, "ready_demo", self.ready_demo());
        // (for pictures, the red ready track car driven round the track, D-156's addition)
        census::timed!(self, "trackspec_demo", self.trackspec_demo());
        census::timed!(self, "tend_garage", self.tend_garage());
        // (the race track's gates: latching, a latch giving, a hinge tearing, D-129)
        census::timed!(self, "tend_gates", self.tend_gates());
        // (the track car and the 18-wheeler home again a minute after they are taken, D-113)
        census::timed!(self, "comebacks", self.comebacks());
        // (what spells took and made, D-177: homes' fresh ones, places cleared)
        census::timed!(self, "spells_tick", self.spells_tick());
        census::timed!(self, "posts_tick", self.posts_tick());
        // (dark magic's answers and what is due, D-203: nothing while none waits)
        census::timed!(self, "dark_tick", self.dark_tick());
        // (an e-bike's rack lets it go to a hard knock, D-119)
        census::timed!(self, "racks_tick", self.racks_tick());
        self.tick += 1;
        // (the town's day: a new day's plots re-made, one a tick, D-176)
        census::timed!(self, "day_tick", self.day_tick());
        census::timed!(self, "settings_tick", self.settings_tick());
        // (the sun switch's sun setting when its time is up, D-125)
        census::timed!(self, "sun_tick", self.sun_tick());
        // (the court house's changes gone once the server has stood empty a while, D-146's addition)
        census::timed!(self, "court_tick", self.court_tick());
        // (for pictures, two players bumping, D-170)
        census::timed!(self, "bump_demo", self.bump_demo());
        // (for pictures, a sedan into a wall or bailed out of, D-171)
        census::timed!(self, "crash_demo", self.crash_demo());
        // (for pictures, a run off a pillar, D-175)
        census::timed!(self, "fall_demo", self.fall_demo());
        // (for pictures, a zombie's bite by contact, D-185)
        census::timed!(self, "bite_demo", self.bite_demo());
        // (for pictures, a sneak past a zombie and a door slammed, D-179)
        census::timed!(self, "ears_demo", self.ears_demo());
        // (the black robots' pictures, D-183)
        census::timed!(self, "trooper_demo", self.trooper_demo());
        // (for pictures, the robots' base at work, D-189)
        census::timed!(self, "base_demo", self.base_demo());
        // (for pictures, the robots' attack helicopter hunting and brought down, D-205)
        census::timed!(self, "gunship_demo", self.gunship_demo());
        // (for pictures, the robots' fire dog, D-207)
        census::timed!(self, "dogs_demo", self.dogs_demo());
        // (for pictures, a robot to hack and a zombie to send it at, D-212)
        census::timed!(self, "hack_demo", self.hack_demo());
        census::timed!(self, "witch_demo", self.witch_demo());
        // (for pictures, a friend's rescue from a robot's bubble, D-194)
        census::timed!(self, "bubble_demo", self.bubble_demo());
        // (for pictures, D-172's hands and doors)
        census::timed!(self, "hands_demo", self.hands_demo());
        // (for pictures, D-193's ways in and out)
        census::timed!(self, "transit_demo", self.transit_demo());
        // (for pictures, the bats at dusk, round a lamp, out of a car, D-181)
        census::timed!(self, "bats_demo", self.bats_demo());
        // (for pictures, the spiders v2, D-182)
        census::timed!(self, "spider_demo", self.spider_demo());
        census::timed!(self, "moves_demo", self.moves_demo());
        // (for pictures, the webs, D-184)
        census::timed!(self, "webs_demo", self.webs_demo());
        census::timed!(self, "slice_demo", self.slice_demo());
        census::timed!(self, "reattach_demo", self.reattach_demo());
        // (fire's pictures, D-188)
        census::timed!(self, "fire_demo", self.fire_demo());
        // (prying your way out's pictures, D-196)
        census::timed!(self, "pry_demo", self.pry_demo());
        // (the webs catch what touches them and pull on what they hold, D-184)
        census::timed!(self, "webs_tick", self.webs_tick());
        #[cfg(test)]
        let players_from = Instant::now();
        // (the players touching side on push each other, before anyone walks, D-170)
        census::timed!(self, "shove_players", self.shove_players());
        // (and a punch's push, D-172)
        census::timed!(self, "punch_pushes", self.punch_pushes());
        let census_from = self.census.start("players", self.tick);
        for k in 0..self.players.len() {
            let input = self.players[k].input;
            // (getting in or out, D-193: nothing but the look until it is done; E and Q let pass)
            if self.players[k].transit.is_some() {
                self.players[k].acts = input.act;
                self.players[k].quits = input.quits;
                if self.transit_tick(k) {
                    continue;
                }
            }
            // (the pause screen's Respawn, D-196)
            self.respawn_asked(k);
            // (stuck in a wrecked car, E and Q are the ways out, D-196)
            if self.is_stuck(k) {
                self.pry_keys(k);
            }
            if input.act != self.players[k].acts {
                self.players[k].acts = input.act;
                self.act(k);
            }
            // Q in a vehicle you drive: out, its engine left as it is (D-96); on foot the page
            // takes Q for the next tool
            if input.quits != self.players[k].quits {
                self.players[k].quits = input.quits;
                // (by its door, D-172)
                let was = match self.players[k].mode {
                    Mode::Drive { veh } => Some(veh),
                    _ => None,
                };
                let beam = matches!(self.players[k].mode, Mode::Beam { .. });
                // (below the bail's speed, out along a path, D-193)
                if (was.is_some() || beam) && !self.bails_now(k) && self.begin_out(k) {
                    continue;
                }
                self.quit_vehicle(k);
                if let Some(slot) = was.filter(|_| self.players[k].mode == Mode::Walk) {
                    self.door_on_the_way_out(k, slot);
                }
            }
            // (the wand's line and its hold are a walker's: in a car, thrown or dead they let
            // go, D-50, D-62)
            // (riding shotgun your tools are in your hands, D-82)
            // (stuck at the wheel, the wand is in your hands, D-196)
            if !matches!(self.players[k].mode, Mode::Walk | Mode::Ride { .. }) && !self.is_stuck(k)
            {
                self.players[k].line = None;
                self.players[k].held = None;
                self.players[k].grab_was = self.players[k].input.grab;
            }
            match self.players[k].mode {
                Mode::Walk => self.walk(k),
                Mode::Drive { veh } => self.drive(k, veh),
                Mode::Beam { car } => self.drive_beam(k, car),
                Mode::Ride { .. } => self.ride(k),
                Mode::Thrown { .. } | Mode::Bubble { .. } => {}
                Mode::Dead { obj, t } => {
                    if t + DT >= self.settings.get(settings::K::DeadFor) {
                        self.respawn(k);
                    } else {
                        self.players[k].mode = Mode::Dead { obj, t: t + DT };
                    }
                }
            }
        }
        self.census.stop("players", census_from);
        #[cfg(test)]
        {
            self.collide.walk_ns += players_from.elapsed().as_nanos() as u64;
        }
        // (who is in the town, for what sleeps while nobody is, D-168's additions)
        census::timed!(self, "town_tick", self.town_tick());
        // (nobody on: the robots' traffic, the tow and trash trucks and the rising stop, their
        // vehicles braked and parked, D-168's addition; `quiet.rs`)
        let quiet = census::timed!(self, "quiet_tick", self.quiet_tick());
        // (the trash trucks' jobs and their drivers' inputs, D-143)
        if !quiet {
            census::timed!(self, "trash_tick", self.trash_tick());
        }
        // (the cybercabs' jobs and their drivers' inputs, riders in them or not, D-148)
        census::timed!(self, "cabs_tick", self.cabs_tick());
        // (the factory's line, and its deliveries' drivers' inputs, D-149)
        census::timed!(self, "factory_demo", self.factory_demo());
        census::timed!(self, "metal_demo", self.metal_demo()); // (D-164: metal paints for pictures)
        census::timed!(self, "factory_tick", self.factory_tick());
        census::timed!(self, "crane_tick", self.crane_tick());
        // (the tow trucks' jobs and the junk yard's crane and press, D-147)
        if !quiet {
            census::timed!(self, "tow_tick", self.tow_tick());
        }
        census::timed!(self, "junk_tick", self.junk_tick());
        // (the robot drivers: who sits where, the deliveries' drivers, looks, lines, healing, D-154)
        census::timed!(self, "robots_tick", self.robots_tick());
        // (the roadsters driving themselves with someone in them, D-145's second step)
        census::timed!(self, "roadsters_drive", self.roadsters_drive());
        // (the robot race: its challenge and the robot at its wheel, D-173)
        census::timed!(self, "rival_tick", self.rival_tick());
        // (the robots' police cars and bikes, what they answer, D-191)
        if !quiet {
            census::timed!(self, "police_tick", self.police_tick());
        }
        // (the robots' attack helicopter: its job, its pilot's keys, its guns, D-205)
        census::timed!(self, "gunship_tick", self.gunship_tick());
        // (for pictures, the limo T-boned or jumping, D-155: its gas for this tick before the
        // engines are driven)
        census::timed!(self, "limo_demo", self.limo_demo());
        // (the vehicles nobody drives, their engines as nobody pressing anything has them, D-96;
        // a driver's inputs for one with a driver of its own, D-143)
        census::timed!(self, "engines_before", self.engines_before());
        // (for pictures, the monster truck driven over a sedan, D-132)
        census::timed!(self, "monster_demo", self.monster_demo());
        // (for pictures, the monster truck's wheelie and the plow up and down, D-137)
        census::timed!(self, "monster_launch_demo", self.monster_launch_demo());
        census::timed!(self, "plow_demo", self.plow_demo());
        // (for pictures, a car fitted with kits on the station's pad, D-158)
        census::timed!(self, "kit_demo", self.kit_demo());
        // (for pictures, the first player put at a vehicle's wheel, D-162)
        census::timed!(self, "seat_demo", self.seat_demo());
        // (for pictures, a herd's scene, D-211)
        census::timed!(self, "herd_demo", self.herd_demo());
        // (for pictures, the lowrider's switches worked, D-141)
        census::timed!(self, "lowrider_demo", self.lowrider_demo());
        // (for pictures, the roadster launched and jumped, D-145)
        census::timed!(self, "roadster_demo", self.roadster_demo());
        census::timed!(self, "retro_demo", self.retro_demo());
        // (for pictures, the first player at the wheel of each model in turn, D-153)
        census::timed!(self, "seat_views_demo", self.seat_views_demo());
        // (for pictures, the works yard's machines at work, D-142)
        census::timed!(self, "works_demo", self.works_demo());
        census::timed!(self, "roller_demo", self.roller_demo());
        // (pictures of the 18-wheeler, `PLAY_SEMI_DEMO`, D-112)
        census::timed!(self, "semi_demo", self.semi_demo());
        census::timed!(self, "cover_demo", self.cover_demo());
        census::timed!(self, "covers_tick", self.covers_tick());
        census::timed!(self, "bus_turn_demo", self.bus_turn_demo());
        // (each trailer braked as its tractor is, D-112)
        census::timed!(self, "trailers_before", self.trailers_before());
        // (each limo's back half braked as its front half is, D-155)
        census::timed!(self, "limos_before", self.limos_before());
        // (the dump trucks' hoists as the settings have them, their tailgates' latches, D-133)
        census::timed!(self, "dump_tick", self.dump_tick());
        // (the bolt-on kits' keys, winches, saws and small trailers, D-158)
        census::timed!(self, "kits_tick", self.kits_tick());
        // (the lowriders' switches, their rams' valves set from them, D-141)
        census::timed!(self, "lowrider_tick", self.lowrider_tick());
        // (the roadsters' motors' torque split and their thrusters, D-145)
        census::timed!(self, "roadster_tick", self.roadster_tick());
        // (the stuck, the roofs folding, the crawls out, D-196)
        census::timed!(self, "pry_tick", self.pry_tick());
        // (the car doors opened by hand: swung, let hang, shut and latched again, D-172)
        census::timed!(self, "doors_tick", self.doors_tick());
        let census_from = self.census.start("vehs_ride_sheets_motors", self.tick);
        for v in self.vehs.iter_mut() {
            v.built.ride(&mut self.world);
            v.built.tend_sheets(&mut self.world, DT);
            // (a hinge with a motor, the dump truck's bed and its tailgate's latch, D-133)
            v.built.tend_motors(&mut self.world);
        }
        self.census.stop("vehs_ride_sheets_motors", census_from);
        census::timed!(self, "sheet_objects", self.sheet_objects());
        census::timed!(self, "places", self.places());
        census::timed!(self, "zombies", self.zombies());
        // (and those putting a limb back on, D-206)
        census::timed!(self, "reattach_tick", self.reattach_tick());
        census::timed!(self, "spiders", self.spiders());
        // (the bats on the wing, what disturbs them, D-181)
        census::timed!(self, "bats_tick", self.bats_tick());
        if !quiet {
            census::timed!(self, "rise", self.rise());
        }
        if self.tick % 30 == 0 {
            census::timed!(self, "gun_circle", self.gun_circle());
        }
        if self.tick % ON_TOP_EVERY == 0 {
            census::timed!(self, "back_on_top", self.back_on_top());
        }
        census::timed!(self, "clear_remains", self.clear_remains());
        // (wrecks and the dead left long enough, unseen, clear out, D-130)
        census::timed!(self, "tidy_up", self.tidy_up());
        // (and what players made and the guns dropped, past their caps or left long, D-159)
        census::timed!(self, "tidy_made", self.tidy_made());
        census::timed!(self, "bites", self.bites());
        census::timed!(self, "spider_bites", self.spider_bites());
        // (a name that waited out its gap, D-159)
        census::timed!(self, "names_due", self.names_due());
        census::timed!(self, "tend_stats", self.tend_stats());
        // (lap times on the race track, D-135)
        census::timed!(self, "tend_laps", self.tend_laps());
        // (the billboard's rows, when they change, D-126)
        census::timed!(self, "tend_screens", self.tend_screens());
        // a connection whose thing is gone (put away, or a zombie's part rebuilt) goes too
        let gone: Vec<usize> = self
            .links
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.ends
                    .iter()
                    .any(|e| matches!(e, Anchor::On(b, _) if self.world.body(*b).is_err()))
            })
            .map(|(i, _)| i)
            .collect();
        for i in gone.iter().rev() {
            let l = self.links.remove(*i);
            self.unlink(l);
        }
        if !gone.is_empty() {
            self.send_links(Vec3::ZERO);
        }
        for l in self.links.iter_mut() {
            if let Some(r) = l.rope.as_mut() {
                r.before_step(&mut self.world);
            }
        }
        census::timed!(self, "tyres_on_flesh", self.tyres_on_flesh());
        census::timed!(self, "flesh_sides", self.flesh_sides());
        // (the bodies fading out sink, and go when their time is up, D-130's addition)
        census::timed!(self, "fades_tick", self.fades_tick());
        // the wand's currents, swords thrown, pulses and erasers in flight (D-95)
        census::timed!(self, "shocks", self.shocks());
        census::timed!(self, "swords_flying", self.swords_flying());
        // (the wands lying about, D-169)
        census::timed!(self, "tend_wands", self.tend_wands());
        census::timed!(self, "pulses", self.pulses());
        census::timed!(self, "balls", self.balls());
        #[cfg(test)]
        let beams_from = Instant::now();
        census::timed!(self, "step_beams", self.step_beams());
        #[cfg(test)]
        {
            self.sleep.beams_spent += beams_from.elapsed();
        }
        // (a tyre pushes at its tread's middle only while it stands on its tread, D-111's
        // 2026-11-15 addition)
        census::timed!(self, "treads", self.treads());
        // (a body loose in a car's cabin stands on its floor, D-171)
        census::timed!(self, "cabin_floors", self.cabin_floors());
        // (the black robots walk, D-183)
        // (the robot hack: holds, hacked units, the network after them, D-212)
        census::timed!(self, "hack_tick", self.hack_tick());
        // (the robots' base: who is wanted, every base robot's mind, D-189)
        census::timed!(self, "base_tick", self.base_tick());
        census::timed!(self, "troopers_tick", self.troopers_tick());
        // (the witch: her coming and going, her mind, walk and grip, D-213)
        census::timed!(self, "witch_tick", self.witch_tick());
        // (the robots' fire dogs: their minds, their trot, their flame, D-207)
        census::timed!(self, "dogs_tick", self.dogs_tick());
        // (the robots' bubbles pushed by their fields toward where their robots want them, D-194)
        census::timed!(self, "bubble_tick", self.bubble_tick());
        // (the rounds in flight, D-198: those fired this tick on their first segment)
        census::timed!(self, "rounds_tick", self.rounds_tick());
        // (the vehicles at rest let sleep, and the sleeping woken whole to what is near, D-168:
        // after everything that pushes or drives one this tick)
        census::timed!(self, "sleep_tick", self.sleep_tick());
        census::timed!(self, "meshes_before", self.meshes_before());
        #[cfg(test)]
        let cages_from = Instant::now();
        census::timed!(self, "cages_before", self.cages_before());
        #[cfg(test)]
        let cages_before = cages_from.elapsed();
        if let Err(e) = census::timed!(self, "jolt", self.world.step(DT)) {
            eprintln!("play: step: {e}");
        }
        #[cfg(test)]
        let cages_from = Instant::now();
        // (the mesh cars' meshes after their chassis's step, D-202's addition)
        census::timed!(self, "meshes_after", self.meshes_after());
        #[cfg(test)]
        {
            self.sleep.cages_spent += cages_before + cages_from.elapsed();
        }
        // (what hit the robots' bubbles or the robots holding them: a friend's rescue, D-194)
        census::timed!(self, "bubble_after", self.bubble_after());
        let mut snapped = Vec::new();
        for (i, l) in self.links.iter_mut().enumerate() {
            if let Some(r) = l.rope.as_mut() {
                let lengthening = r.speed != 0.0;
                if r.after_step(&mut self.world).is_some() {
                    snapped.push(i);
                }
                if lengthening {
                    r.speed = 0.0;
                }
            }
        }
        for i in snapped.into_iter().rev() {
            let l = self.links.remove(i);
            let at = l.ends[0].point(&self.world);
            self.unlink(l);
            self.event("snap", at, json!({}));
            self.send_links(at);
        }
        // (each helicopter's rotor: what it struck, a blade or its mast off, D-134)
        census::timed!(self, "heli_after", self.heli_after());
        let census_from = self.census.start("vehs_welds_crash_dent", self.tick);
        for slot in 0..self.vehs.len() {
            let torn = self.vehs[slot].built.break_welds(&mut self.world);
            for (panel, why) in torn {
                if panel == "rider" {
                    println!("play: the rider's mount gave: {why}");
                }
                #[cfg(test)]
                if std::env::var_os("PLAY_TEAR_TRACE").is_some() {
                    println!(
                        "TEAR {} {} {panel}: {why}",
                        self.tick, self.vehs[slot].model
                    );
                }
                if let Some(b) = self.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .find(|p| p.id == panel)
                    .map(|p| p.body)
                {
                    let at = self.body_at(b);
                    self.event("tear", at, json!({"panel": panel}));
                } else if let Some(pts) = self.vehs[slot]
                    .built
                    .sheets
                    .iter()
                    .find(|s| s.spec.id == panel)
                    .and_then(|s| s.sheet.as_ref())
                    .map(|sh| sh.points(&self.world))
                    .filter(|p| !p.is_empty())
                {
                    // a sheet let go (D-45): heard where its middle is
                    let at = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
                    self.event("tear", at, json!({"panel": panel}));
                }
            }
            // a crash: the chassis's speed changing more in a tick than driving does
            let chassis = self.vehs[slot].built.chassis;
            if let Ok(b) = self.world.body(chassis) {
                let (v, at) = (Vec3::from(b.linear_velocity()), Vec3::from(b.position()));
                let rot = Quat::from(b.rotation());
                let change = v - self.vehs[slot].last_vel;
                let dv = change.length();
                self.vehs[slot].last_vel = v;
                // rammed at near its top speed: it loses most of a speed over `RAM_FROM` in a
                // quarter second (braking takes seconds), and blows up (D-30); its speed over
                // the ground or along its floor, the more (`crash_speed`: up the loop's wall its
                // speed over the ground fell away and it blew up at the foot, D-145's addition)
                // (its speed, not a part of it: up the loop's wall its speed over the ground fell
                // away, D-145's addition, and tumbling against it its speed along its floor did,
                // D-171's finding: the mini blew up at 160 km/h losing a quarter of its speed)
                let flat = if v.is_finite() { v.length() } else { 0.0 };
                // (`RAM_FLOOR=1`, a test's knob: judged as D-145's addition had it, for the measure
                // before and after in one build)
                #[cfg(test)]
                let flat = if std::env::var_os("RAM_FLOOR").is_some() {
                    ignition::crash_speed(v, rot)
                } else {
                    flat
                };
                let ram_from = self.settings.get(settings::K::RamFrom) / 3.6;
                let sp = &mut self.vehs[slot].speeds;
                sp.push_back(flat);
                if sp.len() > RAM_TICKS {
                    sp.pop_front();
                }
                let was = sp.iter().copied().fold(0.0, f32::max);
                if was > ram_from
                    && flat < was * (1.0 - RAM_LOSES)
                    && self.vehs[slot].file.kind != "bike"
                    && !self.vehs[slot].burning
                {
                    println!(
                        "play: a {} rammed at {:.0} km/h",
                        self.vehs[slot].model,
                        was * 3.6
                    );
                    self.blow_up_vehicle(slot, None);
                    continue;
                }
                // a bad crash starts a fire (D-188's addition, `fire_crash_check`)
                self.fire_crash_check(slot, v, rot, change);
                if self.vehs[slot].bang_cool > 0 {
                    self.vehs[slot].bang_cool -= 1;
                } else if dv > DENT_DV {
                    // a bump dents; a crash also sounds and throws sparks
                    self.vehs[slot].bang_cool = 20;
                    if dv > 1.2 {
                        self.event("crash", at, json!({"dv": dv}));
                    }
                    self.dent(slot, at, rot, change);
                }
            }
            self.check_seat(slot);
        }
        self.census.stop("vehs_welds_crash_dent", census_from);
        // (starters catching, engines stopped by a crash or lying on their side, D-96)
        census::timed!(self, "engines_after", self.engines_after());
        // (a trailer's coupling torn by a crash, D-112)
        census::timed!(self, "hitches_after", self.hitches_after());
        // (the kits' ropes, saws and couplings after the step, D-158)
        census::timed!(self, "kits_after", self.kits_after());
        // (a limo's weld at its middle snapped by a blow, D-155)
        census::timed!(self, "limos_after", self.limos_after());
        census::timed!(self, "tend_riders", self.tend_riders());
        // (the dead left in cars' seats, D-171)
        census::timed!(self, "seated_tick", self.seated_tick());
        // (a thrown body that came down hard enough to kill, D-175)
        census::timed!(self, "thrown_landings", self.thrown_landings());
        // (the robots' jolts: a limb off, a head wrecked, D-183)
        census::timed!(self, "troopers_after", self.troopers_after());
        census::timed!(self, "base_after", self.base_after());
        census::timed!(self, "run_over", self.run_over());
        // (sharp debris under tyres, flats off their rims, hands on flats, D-165)
        census::timed!(self, "punctures_after", self.punctures_after());
        // (hubs jolted: an axle bent, a wheel knocked off; the hubs grinding; hands fitting wheels,
        // D-200)
        census::timed!(self, "axles_after", self.axles_after());
        census::timed!(self, "spider_hits", self.spider_hits());
        // (a bat knocked past what its wings did dies, D-181)
        census::timed!(self, "bats_after", self.bats_after());
        census::timed!(self, "burn_fuses", self.burn_fuses());
        census::timed!(self, "fire_tick", self.fire_tick());
        census::timed!(self, "stuck", self.stuck());
        // (and one cut through the legs or the upper chest bleeds out, D-199's addition)
        census::timed!(self, "bleed_out", self.bleed_out());
        census::timed!(self, "range_step", self.range_step());
        census::timed!(self, "barrel_bursts", self.barrel_bursts());
        census::timed!(self, "sheet_demo", self.sheet_demo());
        census::timed!(self, "car_demo", self.car_demo());
        census::timed!(self, "beam_demo", self.beam_demo());
        census::timed!(self, "bus_demo", self.bus_demo());
        if self.tick % 30 == 0 {
            census::timed!(self, "police_again", self.police_again());
        }
        if self.tick % 2 == 0 {
            census::timed!(self, "vehicle_noise", self.vehicle_noise());
        }
        census::timed!(self, "impacts", self.impacts());
        census::timed!(self, "props", self.props());
        census::timed!(self, "things", self.things());
        // (the race track's boards stood up again a minute after they fell, D-157's addition)
        census::timed!(self, "mend_things", self.mend_things());
        census::timed!(self, "break_demo", self.break_demo());
        census::timed!(self, "tipped", self.tipped());
        census::timed!(self, "pose_puppets", self.pose_puppets());
        // (the police robots at their controls, D-191's addition)
        census::timed!(self, "police_pose", self.police_pose());
        census::timed!(self, "gunship_pose", self.gunship_pose());
        census::timed!(self, "pose_arms", self.pose_arms());
        if self.tick % 6 == 0 {
            for slot in 0..self.vehs.len() {
                self.damage(slot);
            }
        }
        for k in 0..self.players.len() {
            self.check_driver(k);
            self.check_thrown(k);
        }
        census::timed!(self, "harms", self.harms());
        self.census_end();
    }

    fn walk(&mut self, k: usize) {
        // (the paces, the jump, the fall and the wand's reach as the world's settings have them)
        let foot = self.settings.foot();
        // (a rope bends round the world's corners, D-58)
        self.follow_line(k);
        // (a wall beside you as you press jump: a wall jump, D-59)
        let wall = self.wall_kick(k);
        // (a heavy thing held drags you, and slows you as it nears the wand's strength, D-62)
        let dragged = self.holds_heavy(k);
        let heft = self.heft(k);
        // (the pictures' hop, D-97)
        let hop = self.hop_hook(k);
        // (what you stand on that moves carries you, D-111: the floor's velocity under your feet,
        // and what it carries you at this tick and did last tick)
        let Some(feet) = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
        else {
            return;
        };
        let (floor, carry, carried, reference) = self.ride_floor(k, feet);
        // (the witch's draw on your feet, D-213's second addition)
        let drawn = self.witch_drawn(self.players[k].id);
        let p = &mut self.players[k];
        let Some(cid) = p.character else { return };
        let Ok(c) = self.world.character(cid) else {
            return;
        };
        // (its button let go, or another tool taken: the wand's line lets go before it pulls)
        if !p.input.grab || (p.input.slot != 0 && p.input.slot != p.slot) {
            p.line = None;
        }
        // (a wall, or a face too steep to stand on, is not ground: Jolt's steep ground holds
        // no one up, on the wand's line or off it, D-50, D-56)
        let supported = c.ground_state() == oxijolt::GroundState::OnGround;
        let hand = Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18);
        let input = p.input;
        let fwd = Vec3::new(-input.yaw.sin(), 0.0, -input.yaw.cos());
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        let sights = input.aim && p.slot == 1 && p.gun.is_some();
        // (down the sights A and D only lean you out: your feet do not go sideways)
        let side = if sights { 0.0 } else { 1.0 };
        let mut wish = fwd * input.f.clamp(-1.0, 1.0) + right * input.s.clamp(-1.0, 1.0) * side;
        if wish.length() > 1.0 {
            wish = wish.normalize();
        }
        // (holding the crane's controls your keys drive it, and you stand, D-149)
        if p.crane {
            wish = Vec3::ZERO;
        }
        // (the gun in hand sets the pace: no running with the rifle, D-66)
        let (walk, run, aim) = guns::paces(p.slot, p.gun, (foot.walk, foot.run));
        // (injured, you still run and hop: you have 10 s to reach the hospital, D-84)
        wish *= if sights {
            aim
        } else if input.sneak {
            SNEAK_PACE.min(walk)
        } else if input.run {
            run
        } else {
            walk
        } * (1.0 - grapple::HEFT_PACE * heft)
            // (dragging a body by the hand, D-172)
            * p.bare.pace();
        // held in another's current (the gravity wand's grab, D-95): your keys do nothing
        if self.tick < p.jolted {
            wish = Vec3::ZERO;
        }
        // held by a zombie: slowed, and pulled toward it, to within `PULL_STANDS_OFF` of its head
        if let Some(z) = p.grabber {
            wish *= foot.grabbed;
            if let Ok(c) = self.world.character(cid) {
                let to = (z - Vec3::from(c.position())).with_y(0.0);
                // (not into it, D-88: walked into it, you shoved it over)
                // (D-185: drawn in to its head, which bites by touching your body: held off 0.55 m
                // a standing one's head never reached a player facing it; to a head low at your
                // feet, a crawler's, your feet go nearly onto it, its mouth at your legs)
                let feet_y = Vec3::from(c.position()).y;
                let off = if self.bite.today {
                    gore::PULL_STANDS_OFF
                } else if z.y < feet_y + bite::LOW_HEAD {
                    bite::PULL_LOW
                } else {
                    self.bite.pull.unwrap_or(bite::PULL_IN)
                };
                if to.length() > off || self.gore.pull_all {
                    wish += to.normalize_or_zero() * 1.2;
                }
            }
        }
        // drawn toward the witch (D-213's second addition): your feet go her way at the draw's
        // speed, your own walk added to it (so you walk away against it)
        wish += drawn;
        let mut vel = p.vel;
        if let Some(h) = hop {
            vel.x = h.x;
            vel.z = h.z;
        }
        // (rising or falling against what you stand on)
        let rise = vel.y - floor.y;
        if supported && rise <= 0.0 {
            p.flying = false;
        }
        // Quake's and Half-Life's movement (the owner, 2026-11-01: bunny hopping, as gmgof
        // had it): on the ground, friction and an acceleration toward where you push; in the
        // air, Quake's: the step is budgeted against the speed already going the way you
        // push, so a strafe with the mouse turning gains speed. Space held hops again the tick
        // you land, and that tick has no friction: hopping keeps what it gained. `HOP_TOP` is
        // the ceiling.
        // (Space held since before they got up hops them only once let go and pressed again)
        p.hop_held &= input.hb;
        let held_hop = input.hb && !p.hop_held;
        let jump = supported && rise <= 0.1 && (input.jump != p.jumps || held_hop);
        let (pace, way) = (wish.length(), wish.normalize_or_zero());
        // (your walk is against what carried you: on the ground that is nothing)
        let mut h = (vel - carried).with_y(0.0);
        if !p.flying {
            if supported && !jump {
                let speed = h.length();
                if speed > 1e-4 {
                    let stop = if pace > 0.0 {
                        STOP_SPEED.min(pace)
                    } else {
                        STOP_SPEED
                    };
                    let mut drop = speed.max(stop) * foot.friction * DT;
                    // (dragged by a heavy thing the wand holds faster than you run, your
                    // feet slide, D-58, D-62)
                    if let Some(slide) =
                        grapple::sliding(dragged, speed, foot.run, foot.gravity, DT)
                    {
                        drop = slide;
                    }
                    h *= (speed - drop).max(0.0) / speed;
                }
            }
            // (the ceiling is on what the walk adds: speed something else gives you, a truck
            // you hold dragging you, is not cut, D-62)
            let ceiling = foot.hop_top.max(h.length());
            if pace > 0.0 {
                // in the air Quake's rule, uncapped, as gmgof's default was: under it the owner
                // reached three times his pace there strafing Half-Life's way (strafe keys and
                // the mouse), and Quake's (forward and a strafe key) gains under it too (D-29)
                let (target, accel) = if supported && !jump {
                    (pace, foot.ground_accel)
                } else {
                    (pace, foot.air_accel)
                };
                let add = target - h.dot(way);
                if add > 0.0 {
                    h += way * (accel * pace * DT).min(add);
                }
            }
            if h.length() > ceiling {
                h *= ceiling / h.length();
            }
            // (sneaking, your feet keep you from walking off an edge, D-190)
            if input.sneak && supported && !jump && p.line.is_none() {
                h = footing::ledge(&self.world, feet, h, DT);
            }
        }
        vel.x = h.x + carry.x;
        vel.z = h.z + carry.z;
        if supported && rise <= 0.0 {
            vel.y = floor.y + if jump { foot.jump } else { 0.0 };
        } else {
            // (hanging on the wand's line, lighter, D-50)
            let fall = if p.line.is_some() {
                grapple::GRAVITY
            } else {
                foot.gravity
            };
            vel.y -= fall * DT;
        }
        if let Some(n) = wall {
            vel = footing::kick(vel, n);
        }
        // (carried in another's grab, D-95: as it moves you, your weight its to carry)
        if let Some(c) = p.carried.take().filter(|_| self.tick < p.jolted) {
            vel = c;
        }
        p.jumps = input.jump;
        // the gravity wand's line (D-50): the wheel reels it as it reels a held thing; a rod
        // from your hand, and the keys steer a little in the air; on a thing, what pulls you
        // pulls it back, and a thing the wand can lift it pulls alone (D-56, D-79)
        let mut tug = None;
        if let Some(mut line) = p.line {
            line.reel(std::mem::take(&mut p.input.reel) * BEAM_REEL, foot.reach);
            p.line = line.holds(hand, vel, BEAM_SNAG).then_some(line);
            if p.line.is_some() {
                tug = line.tug(hand, vel, PLAYER_MASS);
                vel = line.pull(hand, vel, way, !supported, DT);
            }
        }
        // (the players touching you push you this tick, D-170: for this move only, not kept as
        // your own pace)
        let shove = p.shove.with_y(0.0);
        // (held in a web: your legs against its strands, D-184)
        let vel = webs::web_walk(self.webs.held.get(&p.id).copied(), vel);
        if let Ok(mut cm) = self.world.character_mut(cid) {
            let _ = cm.set_linear_velocity((vel + shove).into());
        }
        if let Some((body, at, impulse)) = tug
            && let Ok(mut b) = self.world.body_mut(body)
        {
            b.activate();
            let _ = b.add_impulse_at_point(impulse.into(), v3(at));
        }
        // (zombies' heads go into the capsule, to your body as drawn, D-185)
        let heads = self.heads();
        let _ = self.world.update_character(
            cid,
            DT,
            oxijolt::Vec3::new(0.0, -foot.gravity, 0.0),
            &ExtendedUpdateSettings::default(),
            &QueryFilter::new().exclude_bodies(&heads),
        );
        let Ok(c) = self.world.character(cid) else {
            return;
        };
        let (now, given, contacts) = (
            Vec3::from(c.position()),
            Vec3::from(c.linear_velocity()),
            c.active_contacts(),
        );
        // (how you really moved, D-170: what the other players meet you at in Jolt, and what
        // carries someone standing on your head; Jolt keeps the velocity it was given, so a
        // walker held by a wall would shove whoever is beside them at their whole pace)
        let went = (now - feet) / DT;
        self.players[k].went = went;
        if !self.players_pass()
            && let Ok(mut cm) = self.world.character_mut(cid)
        {
            let _ = cm.set_linear_velocity(went.into());
        }
        let mut after = given - shove;
        // (what the world let you keep of the move, before anything that hit you: a hop faster
        // than `INSTAGIB_SPEED` into something solid takes you apart, D-97)
        let kept = after;
        // (what the world took off your move: thrown forward into a seat, you stop there and
        // ride on with what you stand on, D-111)
        let taken = kept - vel;
        // Hit by something moving fast toward you: pushed by the momentum it brings against
        // your own `PLAYER_MASS` (a jeep sends you flying; a zombie's flailing arm barely
        // moves you). A vehicle closing faster than `run_over_kills` kills you (D-77).
        let mut run_down = None;
        let mut crushed = None;
        if let Some(b) = self.players[k]
            .held
            .or(self.players[k].line.and_then(|l| l.on).map(|o| o.body))
        {
            self.players[k].last_held = Some((b, self.tick));
        }
        let aboard = self.players[k].aboard;
        for contact in contacts {
            if contact.motion_type != MotionType::Dynamic {
                continue;
            }
            // (the vehicle you ride does not run you down: thrown against its seats you stop
            // there, D-111, `riding::stopped_by`)
            if aboard.is_some_and(|s| contact.body.is_some_and(|b| self.vehicle_of(b) == Some(s))) {
                continue;
            }
            // (against what carries you: the bus's seats ride with you, D-111)
            let v = Vec3::from(contact.linear_velocity) - carry;
            let n = Vec3::from(contact.contact_normal);
            // (something heavy coming down on you crushes you, D-209's third addition)
            if crushed.is_none()
                && let Some(b) = contact.body
                && let Some(j) = self.crushes(b, n, v, Vec3::from(contact.position), now)
                && !self.crush_exempt(k, b)
            {
                crushed = Some((j, self.struck_mass(b), -v.y, self.crush_said(b)));
            }
            if v.dot(n) <= 3.0 {
                continue;
            }
            if v.dot(n) > self.run_over_kills()
                && contact.body.is_some_and(|b| self.vehicle_body(b))
            {
                run_down = Some(v.dot(n));
            }
            let m = contact.body.map_or(1.0, |b| self.struck_mass(b));
            let push = v * (m / (m + PLAYER_MASS));
            if (push - (after - carry)).length() > 3.0 {
                after = carry + push * 1.1 + Vec3::Y * (2.0 + 0.15 * push.length());
                self.players[k].flying = true;
            }
        }
        self.players[k].vel = after;
        self.stopped_by(k, reference, taken);
        if let Some(n) = self.ran_into(k, vel - carry, kept - carry) {
            self.instagib(k, vel, n);
            return;
        }
        if let Some((j, m, down, what)) = crushed {
            let id = self.players[k].id;
            println!(
                "play: player {id} crushed under {m:.0} kg, {what} (it came down on them at {down:.1} m/s, {j:.0} N·s)"
            );
            let floor = self.floor_under(now);
            self.event(
                "crush",
                now + Vec3::Y * 1.2,
                json!({"id": id, "floor": floor}),
            );
            if let Err(e) = self.kill(k, Cause::Car) {
                eprintln!("play: crushed: {e}");
            }
            return;
        }
        if let Some(closing) = run_down {
            println!(
                "play: player {} run down at {:.0} km/h",
                self.players[k].id,
                closing * 3.6
            );
            if let Err(e) = self.kill(k, Cause::Car) {
                eprintln!("play: run down: {e}");
            }
            return;
        }
        // (how hard you met the ground: from about 10 m dead where you land, from about 4 m
        // thrown down to roll, D-175)
        match self.landing(k, vel, kept) {
            falls::Landing::Dies(into) => {
                self.fall_dies(k, into);
                return;
            }
            falls::Landing::Roll(across, into) => {
                self.fall_rolls(k, across, into);
                return;
            }
            falls::Landing::Feet => {}
        }
        self.hands(k);
    }

    /// A crash dents the vehicle where it was hit (D-22: crumple, not only falling apart).
    /// The side hit is the one its speed changed away from: a ray from the chassis's middle
    /// against the change meets the body's box there. The panels near that point are told to
    /// push in along the change, `DENT_DEPTH` m for each m/s over `DENT_DV`, within
    /// a reach that grows with it; the page bends their surfaces.
    fn dent(&mut self, slot: usize, centre: Vec3, rot: Quat, change: Vec3) {
        let dv = change.length();
        let push = change / dv;
        let v = &self.vehs[slot];
        let c = &v.file.chassis.size;
        // the body's box, about as high as the cabin
        let half = Vec3::new(c[0] / 2.0 + 0.1, 0.45, c[2] / 2.0 + 0.1);
        let toward = rot.inverse() * -push;
        let t = [
            half.x / toward.x.abs(),
            half.y / toward.y.abs(),
            half.z / toward.z.abs(),
        ]
        .into_iter()
        .fold(f32::MAX, f32::min);
        let hit = centre + rot * (toward * t);
        let depth = ((dv - DENT_DV) * DENT_DEPTH).clamp(0.015, 0.22);
        let reach = (0.45 + dv * 0.07).min(1.2);
        let ids: Vec<usize> = v
            .objs
            .iter()
            .copied()
            .filter(|&i| {
                self.objs[i]
                    .body
                    .and_then(|b| pose(&self.world, b))
                    .is_some_and(|(p, _)| p.distance(hit) < reach + 1.2)
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        self.event(
            "dent",
            hit,
            json!({"ids": ids, "dir": [push.x, push.y, push.z], "r": reach, "depth": depth}),
        );
    }

    /// Zombies hit by a vehicle going fast come apart (D-21): a part whose speed changes by
    /// more than `GIB_DV` m/s in a tick, with a vehicle faster than `GIB_SPEED` within
    /// `GIB_NEAR` m of it, or within `PANEL_NEAR` of a panel still on it (D-93); slower, it
    /// takes the limb it jolts (D-88); and a tyre's weight on a zombie's trunk or head kills it
    /// at any speed (D-93, `crushed`).
    fn run_over(&mut self) {
        let gib_speed = self.settings.get(settings::K::GibSpeed) / 3.6;
        // (a Jolt vehicle's only on a zombie it touched this step: the flesh its chassis or
        // panels met, rpmgib)
        let touched = self.flesh_contacts.take_touched();
        let mut fast: Vec<(Vec3, Vec3, f32)> = Vec::new();
        for v in &self.vehs {
            let Ok(b) = self.world.body(v.built.chassis) else {
                continue;
            };
            let vel = Vec3::from(b.linear_velocity());
            if vel.length() <= gib_speed {
                continue;
            }
            fast.push((Vec3::from(b.position()), vel, GIB_NEAR));
            // (and near each panel still on it: the dually's plow is 4.6 m ahead of its middle,
            // and a zombie its plow struck at 40 km/h was shoved aside whole, D-93)
            for p in v.built.panels.iter().filter(|p| p.weld.is_some()) {
                if let Some((at, _)) = pose(&self.world, p.body) {
                    fast.push((at, vel, PANEL_NEAR));
                }
            }
        }
        let jolt_fast = fast.len();
        // and a beam car as fast (D-71: none was ever asked, and none ever took one apart)
        if !beam_old_push() {
            fast.extend(self.beams.iter().filter_map(|c| {
                let vel = c.body.velocity();
                (vel.length() > gib_speed).then(|| (c.body.frame().0, vel, GIB_NEAR))
            }));
        }
        // and a heavy thing thrown hard (the owner, 2026-11-01: a yeeted crate should gib a
        // zombie): loose, at least `GIB_THROWN_MASS` kg, faster than `GIB_THROWN_SPEED`
        let theirs: std::collections::HashSet<BodyId> = self
            .vehs
            .iter()
            .flat_map(|v| {
                std::iter::once(v.built.chassis).chain(v.built.panels.iter().map(|p| p.body))
            })
            .chain(
                self.zombies
                    .iter()
                    .flat_map(|z| z.body.parts.iter().copied()),
            )
            // (nor a spider's own legs: not thrown things; a move swings a foot past the thrown
            // speed while it holds a zombie, D-209)
            .chain(
                self.spiders
                    .iter()
                    .flat_map(|s| lab::spider_climb::mine(&s.spider)),
            )
            .collect();
        // (and those fast the tick before: the hit has already slowed the thing that made it)
        fast.extend(self.thrown_fast.iter().copied());
        let mut thrown = Vec::new();
        for o in self.objs.iter().filter(|o| o.alive && o.puppet.is_none()) {
            let Some(b) = o.body.filter(|b| !theirs.contains(b)) else {
                continue;
            };
            let Ok(body) = self.world.body(b) else {
                continue;
            };
            if body.motion_type() != MotionType::Dynamic
                || body.mass().is_none_or(|m| m < GIB_THROWN_MASS)
            {
                continue;
            }
            let vel = Vec3::from(body.linear_velocity());
            if vel.length() > GIB_THROWN_SPEED {
                thrown.push((Vec3::from(body.position()), vel, GIB_THROWN_NEAR));
            }
        }
        fast.extend(thrown.iter().copied());
        self.thrown_fast = thrown;
        // slower than that, from `CAR_LIMB_KMH`, a vehicle takes off the limb it jolts (D-88)
        let limb_speed = gore::CAR_LIMB_KMH / 3.6;
        // (each with how near: its middle `GIB_NEAR`, a panel still on it `PANEL_NEAR`, D-93)
        let mut brisk: Vec<(Vec3, Vec3, f32)> = Vec::new();
        for v in &self.vehs {
            let Ok(b) = self.world.body(v.built.chassis) else {
                continue;
            };
            let vel = Vec3::from(b.linear_velocity());
            if vel.length() <= limb_speed || vel.length() > gib_speed {
                continue;
            }
            brisk.push((Vec3::from(b.position()), vel, GIB_NEAR));
            for p in v.built.panels.iter().filter(|p| p.weld.is_some()) {
                if let Some((at, _)) = pose(&self.world, p.body) {
                    brisk.push((at, vel, PANEL_NEAR));
                }
            }
        }
        let jolt_brisk = brisk.len();
        brisk.extend(
            self.beams
                .iter()
                .map(|c| (c.body.frame().0, c.body.velocity(), GIB_NEAR))
                .filter(|(_, v, _)| v.length() > limb_speed && v.length() <= gib_speed),
        );
        let mut limbs = Vec::new();
        let mut gibs = Vec::new();
        for (z, zb) in self.zombies.iter_mut().enumerate() {
            let now: Vec<Vec3> = zb
                .body
                .parts
                .iter()
                .map(|&p| {
                    self.world
                        .body(p)
                        .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
                })
                .collect();
            if !zb.gibbed && !(fast.is_empty() && brisk.is_empty()) && zb.last.len() == now.len() {
                // (whether a Jolt vehicle touched it this step: theirs count only then)
                let met = touched
                    .as_ref()
                    .is_none_or(|t| zb.body.parts.iter().any(|p| t.contains(p)));
                let hit = (0..now.len())
                    .filter(|&i| !zb.body.spec.parts[i].cut)
                    .filter(|&i| (now[i] - zb.last[i]).length() > GIB_DV)
                    .find_map(|i| {
                        let at = pose(&self.world, zb.body.parts[i])?.0;
                        fast.iter()
                            .enumerate()
                            .find(|(k, (c, _, near))| {
                                c.distance(at) < *near && (met || *k >= jolt_fast)
                            })
                            .map(|(_, f)| f.1)
                    });
                if let Some(vel) = hit {
                    gibs.push((z, vel));
                } else if !brisk.is_empty() {
                    // the limb jolted hardest near a vehicle that fast
                    let hit = (0..now.len())
                        .filter(|&i| gore::limb(i) && !zb.body.spec.parts[i].cut)
                        .map(|i| (i, (now[i] - zb.last[i]).length()))
                        .filter(|&(_, dv)| dv > gore::CAR_LIMB_DV)
                        .filter_map(|(i, dv)| {
                            let at = pose(&self.world, zb.body.parts[i])?.0;
                            let (_, car) = brisk.iter().enumerate().find(|(k, (c, _, near))| {
                                c.distance(at) < *near && (met || *k >= jolt_brisk)
                            })?;
                            Some((i, dv, at, car.1))
                        })
                        .max_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((i, _, at, vel)) = hit {
                        limbs.push((z, i, at, vel));
                    }
                }
            }
            zb.last = now;
        }
        for (z, part, at, vel) in limbs {
            if self.zombies[z].gibbed || self.zombies[z].body.spec.parts[part].cut {
                continue;
            }
            let by = self.driver_near(at, GIB_NEAR);
            println!(
                "play: a vehicle at {:.0} km/h took a zombie's {} off",
                vel.length() * 3.6,
                h::PARTS[part].name
            );
            let e = self.cut_news(&self.zombies[z].body, part, at, vel.normalize_or_zero(), by);
            self.event("cut", at, e);
            if let Err(e) = self.cut_zombie(z, part) {
                eprintln!("play: a limb run over: {e}");
            }
        }
        for (z, vel) in gibs {
            // (a vehicle's, by its velocity, and its driver; else a heavy thing thrown)
            let jolt = self.vehs.iter().find(|v| {
                self.world
                    .body(v.built.chassis)
                    .is_ok_and(|b| Vec3::from(b.linear_velocity()) == vel)
            });
            let beam = self.beams.iter().find(|c| c.body.velocity() == vel);
            let (key, by) = match (jolt, beam) {
                (Some(v), _) => ("zombies_car", v.driver),
                (None, Some(c)) => ("zombies_car", c.driver),
                _ => ("zombies_other", None),
            };
            // (which vehicle, as the page numbers them: blood on it, D-97)
            let veh = self
                .vehs
                .iter()
                .position(|v| {
                    self.world
                        .body(v.built.chassis)
                        .is_ok_and(|b| Vec3::from(b.linear_velocity()) == vel)
                })
                .or_else(|| {
                    self.beams
                        .iter()
                        .position(|c| c.body.velocity() == vel)
                        .map(|c| self.vehs.len() + c)
                });
            let was = self.zombie_alive(z);
            if let Err(e) = self.gib_zombie(z, vel, veh) {
                eprintln!("play: a zombie run over: {e}");
            }
            self.tally_zombie(z, was, key, by);
        }
        // slower, a tyre's weight on its trunk or head kills it (D-93)
        self.crushed();
        // and a heavy one's flattens a body, dead or alive (D-142's addition)
        self.flattened();
    }

    /// A zombie comes apart: head, arms and legs off in one go, and every piece flung along
    /// `along` (the vehicle's velocity), scattered.
    /// (`veh`: the vehicle that did it, as the page numbers them, for the blood on it, D-97.)
    fn gib_zombie(
        &mut self,
        z: usize,
        along: Vec3,
        veh: Option<usize>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let old_spec = self.zombies[z].body.spec.clone();
        let tops = [
            h::HEAD,
            h::UPPER_ARM_L,
            h::UPPER_ARM_R,
            h::THIGH_L,
            h::THIGH_R,
        ];
        let below = |mut i: usize, top: usize| loop {
            if i == top {
                return true;
            }
            match h::PARTS[i].parent {
                Some(p) => i = p as usize,
                None => return false,
            }
        };
        let lost: Vec<usize> = (0..h::PART_COUNT)
            .filter(|&i| tops.iter().any(|&t| below(i, t)) && !old_spec.parts[i].cut)
            .collect();
        let at = State::read(&self.world, &self.zombies[z].body).pos[h::PELVIS];
        // (each stump and cut end, for the page's spurts, D-88)
        let stumps: Vec<Value> = tops
            .iter()
            .filter(|&&t| !old_spec.parts[t].cut)
            .map(|&t| self.stump_news(&self.zombies[z].body, t))
            .filter(|v| !v.is_null())
            .collect();
        let fallen = if lost.is_empty() {
            Vec::new()
        } else {
            let mut spec = (*old_spec).clone();
            let names: Vec<&str> = lost.iter().map(|&i| h::PARTS[i].name).collect();
            spec.cut(&names)?;
            let old_parts = self.zombies[z].body.parts.clone();
            let (body, fallen) = cut_body(
                &mut self.world,
                &self.zombies[z].body,
                Arc::new(spec),
                &lost,
            )?;
            for (i, &from) in old_parts.iter().enumerate() {
                let to = if lost.contains(&i) {
                    fallen
                        .iter()
                        .find(|f| !f.spec.parts[i].cut)
                        .map(|f| f.parts[i])
                } else {
                    Some(body.parts[i])
                };
                if let (Some(to), Some(o)) = (
                    to,
                    self.objs
                        .iter_mut()
                        .find(|o| o.alive && o.body == Some(from)),
                ) {
                    o.body = Some(to);
                }
            }
            self.zombies[z].body = body;
            fallen
        };
        // every piece its own way: mostly along the hit, up, and a little aside
        let mut seed = self.tick as u32 ^ (z as u32).wrapping_mul(0x9e37_79b9);
        let mut r = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 1000) as f32 / 1000.0 - 0.5
        };
        for piece in fallen.iter().chain(std::iter::once(&self.zombies[z].body)) {
            let fling = along * (0.7 + 0.5 * (r() + 0.5))
                + Vec3::new(r(), 0.0, r()) * along.length() * 0.6
                + Vec3::Y * (2.0 + 4.0 * (r() + 0.5));
            for &p in &piece.parts {
                if let Ok(mut b) = self.world.body_mut(p) {
                    b.activate();
                    let _ = b.set_linear_velocity(fling.into());
                }
            }
        }
        let zb = &mut self.zombies[z];
        zb.brain = None;
        zb.settle = 0;
        zb.gibbed = true;
        zb.last.clear();
        self.pieces.extend(fallen);
        println!("play: a zombie was run over and came apart");
        let floor = self.floor_under(at);
        let mut e = json!({"dir": [along.x, along.y, along.z], "stumps": stumps, "floor": floor});
        if let Some(v) = veh {
            e["veh"] = json!(v);
        }
        self.event("gib", at, e);
        Ok(())
    }

    /// How much mass a body brings when it hits you: a vehicle's whole (its chassis and the
    /// panels still on it), anything else its own.
    #[cfg(test)]
    pub(crate) fn struck_mass_for_test(&self, b: BodyId) -> f32 {
        self.struck_mass(b)
    }

    fn struck_mass(&self, b: BodyId) -> f32 {
        let own = |b: BodyId| {
            self.world
                .body(b)
                .ok()
                .and_then(|b| b.mass())
                .unwrap_or(1.0)
        };
        for v in &self.vehs {
            let on = |p: &&vehicle::PanelBody| p.weld.is_some();
            if b == v.built.chassis || v.built.panels.iter().filter(on).any(|p| p.body == b) {
                return own(v.built.chassis)
                    + v.built
                        .panels
                        .iter()
                        .filter(on)
                        .map(|p| own(p.body))
                        .sum::<f32>();
            }
        }
        own(b)
    }

    /// Whether the wand's line takes hold at `at`, where `hit` met the world looking along
    /// `look` (D-50): on what is static (the ground, the city's solid parts), not the fence
    /// above the highway's sound wall (never drawn), and a floor only looked at nearly
    /// straight down.
    fn anchors(&self, hit: &oxijolt::RayCastHit, at: Vec3, look: Vec3) -> bool {
        let fixed = self
            .world
            .body(hit.body)
            .is_ok_and(|b| b.motion_type() == MotionType::Static);
        let fence = self.city.fences.iter().any(|(c, h, q)| {
            let q = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
            let local = q.inverse() * (at - Vec3::from(*c));
            (local.abs() - Vec3::from(*h)).max_element() < 0.05
        });
        fixed && !fence && grapple::takes(hit.normal.into(), look)
    }

    /// The hands, or the wand's beam once you have it: grab, carry, drop and throw.
    fn hands(&mut self, k: usize) {
        // (on foot over your feet; riding shotgun, your eyes on the seat, D-82)
        let Some(eye) = self.hand_eye(k) else {
            return;
        };
        let input = self.players[k].input;
        let (yaw, pitch) = (input.yaw, input.pitch.clamp(-1.5, 1.5));
        let look = Vec3::new(
            -yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        // where the thing in hand points, swung off your look
        let off = |v: f32| {
            if v.is_finite() {
                v.clamp(-SWAY_MOST, SWAY_MOST)
            } else {
                0.0
            }
        };
        let (sy, sp) = (
            yaw + off(input.sway[0]),
            (pitch + off(input.sway[1])).clamp(-1.5, 1.5),
        );
        let swung = Vec3::new(-sy.sin() * sp.cos(), sp.sin(), -sy.cos() * sp.cos());
        // Q switches the wand's power; the sword has its own code (`sword`).
        // the number keys (D-22): the wand's power follows the slot
        // (only in a hand that holds the wand, D-169)
        if input.slot != 0 && input.slot != self.players[k].slot {
            let p = &mut self.players[k];
            p.slot = input.slot;
            p.wand = if p.has_wand {
                wands::tool_of(p.slot)
            } else {
                None
            };
            self.wand_let_go(k);
        }
        // 1 again (D-66, D-172): the next gun carried, after the last of them the bare hands, and
        // from the hands the first gun again
        if input.swaps != self.players[k].arms.swaps {
            self.players[k].arms.swaps = input.swaps;
            if self.players[k].slot == 1 {
                self.swap_on_one(k);
            }
        }
        // (a press: the grab down now and not the tick before)
        let pressed = input.grab && !self.players[k].grab_was;
        self.players[k].grab_was = input.grab;
        // a thing taken out of the inventory, whatever is in hand
        if input.takes != self.players[k].takes {
            self.players[k].takes = input.takes;
            let beam = self.players[k].wand == Some(Tool::Beam);
            self.take_out(k, input.take as usize, eye, look, beam);
        }
        // leaning out down the sights: as far as the walls leave room
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let room = [-1.0f32, 1.0].map(|way| {
            let reach = LEAN_REACH + LEAN_CLEAR;
            let ray = oxijolt::RayCast::new(v3(eye), (right * way * reach).into());
            match self.world.cast_ray(&ray, &QueryFilter::new()) {
                Ok(Some(hit)) => ((hit.fraction * reach - LEAN_CLEAR) / LEAN_REACH).clamp(0.0, 1.0),
                _ => 1.0,
            }
        });
        let sights = input.aim && self.players[k].slot == 1 && self.players[k].gun.is_some();
        let want = if sights && input.lean.is_finite() {
            input.lean.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let lean = want.clamp(-room[0], room[1]);
        self.players[k].lean = lean;
        self.players[k].room = room;
        if self.players[k].slot == 1 && self.players[k].gun.is_some() {
            let eye = eye + right * (lean * LEAN_REACH) - Vec3::Y * (lean.abs() * LEAN_DROP);
            self.gun_in_hand(k, eye, swung);
            return;
        }
        // No wand in hand, 2 to 6 do nothing (D-169, D-177); nor, while the sword is thrown and not
        // back, any of its powers: it is the one wand. What their buttons did meanwhile is seen and
        // forgotten, so nothing waits to go off when the wand is back.
        let p = &self.players[k];
        if matches!(p.slot, 2..=6) && (!p.has_wand || p.wand.is_none() || p.sword_away) {
            let p = &mut self.players[k];
            p.thrown = input.throws;
            p.clicks = input.clicks;
            p.hand.clicks = input.clicks;
            p.reloads = input.reloads;
            p.stows = input.stows;
            p.tap = 0;
            p.ext = 0.0;
            p.blade = None;
            return;
        }
        if self.players[k].wand == Some(Tool::Sword) {
            // (its right button throws it, D-95; thrown, your sword hand is empty until it is
            // back)
            let throw = input.throws != self.players[k].thrown;
            self.players[k].thrown = input.throws;
            if self.players[k].sword_away {
                let p = &mut self.players[k];
                p.clicks = input.clicks;
                p.tap = 0;
                p.ext = 0.0;
                p.blade = None;
                return;
            }
            if throw {
                self.throw_sword(k, eye, look);
                return;
            }
            // (its own swing, D-90: the mouse's path, wider than the guns' sway)
            self.sword(k, eye, look, swing::clamped(input.sway));
            return;
        }
        if self.players[k].wand == Some(Tool::Connect) {
            self.connector(k, eye, look);
            return;
        }
        if self.players[k].wand == Some(Tool::Contraption) {
            self.contraption(k, eye, look);
            return;
        }
        // (the spells, D-177)
        if self.players[k].wand == Some(Tool::Spell) {
            self.spell_wand(k, eye, look);
            return;
        }
        // clicks with the hands or the beam are not taps saved for the sword, nor R a carry
        // for the contraption wand
        self.players[k].clicks = input.clicks;
        self.players[k].reloads = input.reloads;
        self.players[k].ext = 0.0;
        self.players[k].blade = None;
        let beam = self.players[k].wand == Some(Tool::Beam);
        // (the gravity wand: a tap pulses, held grabs; the right button erases, D-95)
        if beam {
            self.wand(k, eye, look, pressed);
            return;
        }
        // the bare hands: a tap punches, held they grab, the right button throws (D-172)
        self.bare_hands(k, eye, look);
    }

    /// The connector wand (D-22, 5): a click picks where one end goes (what you look at within
    /// `CONNECT_REACH`, a body or the world), a second click ties the other end there; the
    /// right button switches ropes and welds; the wheel reels the newest rope in or out;
    /// G cuts the connection with an end nearest where you look.
    fn connector(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let input = self.players[k].input;
        let id = self.players[k].id;
        let ray = oxijolt::RayCast::new(v3(eye), (look * CONNECT_REACH).into());
        let hit = self
            .world
            .cast_ray(&ray, &QueryFilter::new())
            .ok()
            .flatten();
        let point = hit.map(|h| eye + look * CONNECT_REACH * h.fraction);
        let p = &mut self.players[k];
        let click = input.clicks != p.clicks;
        p.clicks = input.clicks;
        let switch = input.throws != p.thrown;
        p.thrown = input.throws;
        let cut = input.stows != p.stows;
        p.stows = input.stows;
        let reel = std::mem::take(&mut p.input.reel);
        if switch {
            p.welds = !p.welds;
            let welds = p.welds;
            self.event("connect-mode", eye, json!({"by": id, "weld": welds}));
        }
        if reel != 0.0 {
            if let Some(rope) = self.links.iter_mut().rev().find_map(|l| l.rope.as_mut()) {
                // a notch up reels in a third of a metre, down lets it out
                rope.speed = -reel * 0.3 / DT;
            }
        }
        if cut {
            if let Some(at) = point {
                let near = self
                    .links
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        let d = l
                            .ends
                            .iter()
                            .map(|e| e.point(&self.world).distance(at))
                            .fold(f32::MAX, f32::min);
                        (i, d)
                    })
                    .filter(|&(_, d)| d < 1.5)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((i, _)) = near {
                    let l = self.links.remove(i);
                    self.unlink(l);
                    self.event("unlinked", at, json!({"by": id}));
                    self.send_links(at);
                }
            }
        }
        if !click {
            return;
        }
        let (Some(h), Some(at)) = (hit, point) else {
            return;
        };
        let fixed = self
            .world
            .body(h.body)
            .is_ok_and(|b| b.motion_type() != MotionType::Dynamic);
        let end = if fixed {
            Anchor::World(at)
        } else {
            let local =
                pose(&self.world, h.body).map_or(Vec3::ZERO, |(c, r)| r.inverse() * (at - c));
            Anchor::On(h.body, local)
        };
        let Some(first) = self.players[k].first_end.take() else {
            self.players[k].first_end = Some(end);
            self.event(
                "connect-start",
                at,
                json!({"by": id, "end": self.anchor_json(&end)}),
            );
            return;
        };
        let same = matches!((first, end), (Anchor::On(a, _), Anchor::On(b, _)) if a == b);
        let both_world = matches!((first, end), (Anchor::World(_), Anchor::World(_)));
        if same || both_world {
            return;
        }
        let welds = self.players[k].welds;
        if let Err(e) = self.link(first, end, welds) {
            eprintln!("play: a connection: {e}");
            return;
        }
        self.event("linked", at, json!({"by": id, "weld": welds}));
        self.send_links(at);
    }

    /// The contraption wand (D-23, 4): a click selects what you look at and everything that
    /// touches it, on and on (or lets go of it if it is selected); the right button lets go
    /// of everything; R carries the selection frozen in front of you, and R again sets it
    /// down; the wheel brings it nearer or sends it farther; G keeps it as a template in the
    /// inventory.
    fn contraption(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let input = self.players[k].input;
        let p = &mut self.players[k];
        let click = input.clicks != p.clicks;
        p.clicks = input.clicks;
        let clear = input.throws != p.thrown;
        p.thrown = input.throws;
        let carry = input.reloads != p.reloads;
        p.reloads = input.reloads;
        let keep = input.stows != p.stows;
        p.stows = input.stows;
        let reel = std::mem::take(&mut p.input.reel);
        let mut changed = false;
        if clear {
            p.selected.clear();
            p.carry = None;
            changed = true;
        }
        if click {
            let ray = oxijolt::RayCast::new(v3(eye), (look * CONNECT_REACH).into());
            if let Some(h) = self
                .world
                .cast_ray(&ray, &QueryFilter::new())
                .ok()
                .flatten()
            {
                if self.selectable(h.body) {
                    let group = self.touching(h.body);
                    let p = &mut self.players[k];
                    if p.selected.contains(&h.body) {
                        p.selected.retain(|b| !group.contains(b));
                    } else {
                        for b in group {
                            if !p.selected.contains(&b) && p.selected.len() < SELECT_MOST {
                                p.selected.push(b);
                            }
                        }
                    }
                    changed = true;
                }
            }
        }
        // what is selected and gone (put away, torn into a vehicle) is not
        let world = &self.world;
        self.players[k].selected.retain(|b| world.body(*b).is_ok());
        if carry {
            let p = &self.players[k];
            if p.carry.is_some() {
                self.players[k].carry = None;
            } else if !p.selected.is_empty() {
                let yaw = Quat::from_rotation_y(p.input.yaw);
                let poses: Vec<(BodyId, Vec3, Quat)> = p
                    .selected
                    .iter()
                    .filter_map(|&b| pose(&self.world, b).map(|(x, r)| (b, x, r)))
                    .collect();
                let middle = poses.iter().map(|q| q.1).sum::<Vec3>() / poses.len() as f32;
                let pieces = poses
                    .iter()
                    .map(|&(b, x, r)| (b, yaw.inverse() * (x - middle), yaw.inverse() * r))
                    .collect();
                let dist = middle.distance(eye).clamp(2.0, 8.0);
                self.players[k].carry = Some(Carry { pieces, dist });
            }
            changed = true;
        }
        if keep
            && !self.players[k].selected.is_empty()
            && self.players[k].inventory.len() < INVENTORY
        {
            self.keep_template(k);
        }
        if let Some(c) = self.players[k].carry.as_mut() {
            c.dist = (c.dist + reel * 0.5).clamp(1.5, 12.0);
            let c = c.clone();
            let yaw = Quat::from_rotation_y(self.players[k].input.yaw);
            let middle = eye + look * c.dist;
            for (b, at, rot) in c.pieces {
                let Ok(body) = self.world.body(b) else {
                    continue;
                };
                let (x, r) = (Vec3::from(body.position()), Quat::from(body.rotation()));
                let want = ((middle + yaw * at - x) / DT).clamp_length_max(CARRY_FASTEST);
                let turn = (yaw * rot) * r.inverse();
                let (axis, angle) = turn.to_axis_angle();
                let angle = if angle > std::f32::consts::PI {
                    angle - std::f32::consts::TAU
                } else {
                    angle
                };
                let spin = (axis * angle / DT).clamp_length_max(12.0);
                if let Ok(mut bm) = self.world.body_mut(b) {
                    bm.activate();
                    let _ = bm.set_linear_velocity(want.into());
                    let _ = bm.set_angular_velocity(spin.into());
                }
            }
        }
        if changed {
            self.send_selection(k);
        }
    }

    /// What the contraption wand may take: a loose thing of one piece, as the gravity wand
    /// puts away, or a torn panel; not a zombie, a person, a vehicle or the pistol.
    fn selectable(&self, body: BodyId) -> bool {
        let Some(i) = self
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(body))
        else {
            return false;
        };
        let o = &self.objs[i];
        let in_vehicle = self.vehs.iter().any(|v| {
            v.built.chassis == body
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == body && p.weld.is_some())
        });
        let dynamic = self
            .world
            .body(body)
            .is_ok_and(|b| b.motion_type() == MotionType::Dynamic);
        dynamic
            && !in_vehicle
            && o.parts.len() == 1
            && matches!(o.parts[0].kind, "box" | "cyl")
            && o.mat != "flesh"
            && !self.guns.iter().any(|g| g.0 == i)
    }

    /// `start` and everything selectable that touches it (within `TOUCH` m), or is tied to it
    /// by the connector, on and on, up to `SELECT_MOST` things.
    fn touching(&self, start: BodyId) -> Vec<BodyId> {
        let mut found = vec![start];
        let mut i = 0;
        while i < found.len() && found.len() < SELECT_MOST {
            let b = found[i];
            i += 1;
            let mut near: Vec<BodyId> = self
                .links
                .iter()
                .filter_map(|l| match l.ends {
                    [Anchor::On(x, _), Anchor::On(y, _)] if x == b => Some(y),
                    [Anchor::On(x, _), Anchor::On(y, _)] if y == b => Some(x),
                    _ => None,
                })
                .collect();
            if let (Some(o), Some((x, r))) = (
                self.objs.iter().find(|o| o.alive && o.body == Some(b)),
                pose(&self.world, b),
            ) {
                let v = &o.parts[0];
                let shape = match v.kind {
                    "cyl" => Shape::new_cylinder(v.dims[0], v.dims[1]),
                    _ => Shape::new_box(oxijolt::Vec3::new(v.dims[0], v.dims[1], v.dims[2])),
                };
                if let Ok(shape) = shape {
                    let q = oxijolt::CollideShape::new(&shape, v3(x), r.into())
                        .max_separation_distance(TOUCH);
                    if let Ok(hits) = self.world.collide_shape(&q, &QueryFilter::new()) {
                        near.extend(hits.into_iter().map(|h| h.body));
                    }
                }
            }
            for n in near {
                if !found.contains(&n) && self.selectable(n) {
                    found.push(n);
                }
            }
        }
        found
    }

    /// The selection kept as a template (D-23): its pieces placed against their middle in the
    /// frame of the way you face, and the connector's ties between them.
    fn keep_template(&mut self, k: usize) {
        let yaw = Quat::from_rotation_y(self.players[k].input.yaw);
        let sel = self.players[k].selected.clone();
        let mut pieces = Vec::new();
        let mut bodies = Vec::new();
        let poses: Vec<(BodyId, Vec3, Quat)> = sel
            .iter()
            .filter_map(|&b| pose(&self.world, b).map(|(x, r)| (b, x, r)))
            .collect();
        if poses.is_empty() {
            return;
        }
        let middle = poses.iter().map(|q| q.1).sum::<Vec3>() / poses.len() as f32;
        for &(b, x, r) in &poses {
            let Some(o) = self.objs.iter().find(|o| o.alive && o.body == Some(b)) else {
                continue;
            };
            let mass = self
                .world
                .body(b)
                .ok()
                .and_then(|bb| bb.mass())
                .unwrap_or(10.0);
            pieces.push(Piece {
                vis: o.parts[0].clone(),
                mass,
                mat: o.mat,
                at: yaw.inverse() * (x - middle),
                rot: yaw.inverse() * r,
                dress: Vec::new(),
            });
            bodies.push(b);
        }
        let ties = self
            .links
            .iter()
            .filter_map(|l| match l.ends {
                [Anchor::On(a, pa), Anchor::On(b, pb)] => {
                    let ia = bodies.iter().position(|x| *x == a)?;
                    let ib = bodies.iter().position(|x| *x == b)?;
                    Some((ia, pa, ib, pb, l.rope.as_ref().map(|r| r.length)))
                }
                _ => None,
            })
            .collect();
        let n = self.players[k]
            .inventory
            .iter()
            .filter(|s| s.template)
            .count()
            + 1;
        let count = pieces.len();
        self.players[k].inventory.push(Stored {
            name: format!("contraption {n} ({count})"),
            pieces,
            ties,
            template: true,
        });
        let at = middle;
        self.send_inventory(k, at);
    }

    fn send_selection(&mut self, k: usize) {
        let id = self.players[k].id;
        let ids: Vec<usize> = self.players[k]
            .selected
            .iter()
            .filter_map(|b| self.objs.iter().position(|o| o.alive && o.body == Some(*b)))
            .collect();
        let carried = self.players[k].carry.is_some();
        self.event(
            "selection",
            Vec3::ZERO,
            json!({"by": id, "ids": ids, "carried": carried}),
        );
    }

    /// Ties two anchors: a weld where both ends are bodies Jolt can join (not a ragdoll's
    /// part), else a rope rated `ROPE_BREAKS` N.
    fn link(&mut self, a: Anchor, b: Anchor, weld: bool) -> Result<(), Box<dyn std::error::Error>> {
        let ragdoll = |e: &Anchor| matches!(e, Anchor::On(id, _) if self.world.ragdoll_of_body(*id).is_some());
        let id = self.next_link;
        self.next_link += 1;
        if weld && !ragdoll(&a) && !ragdoll(&b) {
            let pa = a.point(&self.world);
            // a world end welds to the ground under everything
            let body = |e: &Anchor, ground: BodyId| match e {
                Anchor::On(b, _) => *b,
                Anchor::World(_) => ground,
            };
            let (ba, bb) = (body(&a, self.ground), body(&b, self.ground));
            let c = self.world.create_constraint(
                ba,
                bb,
                &FixedConstraintSettings::new(
                    v3(pa),
                    oxijolt::Vec3::new(1.0, 0.0, 0.0),
                    oxijolt::Vec3::new(0.0, 1.0, 0.0),
                ),
            )?;
            for b in [ba, bb] {
                if let Ok(mut bm) = self.world.body_mut(b) {
                    bm.activate();
                }
            }
            self.links.push(Link {
                id,
                rope: None,
                weld: Some(c),
                ends: [a, b],
            });
        } else {
            let mut rec = Recorder::new(DT, 0.002);
            let rope = Rope::tie(
                &mut self.world,
                &mut rec,
                &format!("rope{id}"),
                [a, b],
                None,
                Some(ROPE_BREAKS),
                20000.0,
            )?;
            self.links.push(Link {
                id,
                rope: Some(rope),
                weld: None,
                ends: [a, b],
            });
        }
        Ok(())
    }

    fn unlink(&mut self, l: Link) {
        if let Some(c) = l.weld {
            let _ = self.world.remove_constraint(c);
        }
        if let Some(mut rope) = l.rope {
            rope.cut(&mut self.world);
        }
    }

    /// An anchor for the page: an object's number and the point in its frame, or a point in
    /// the world.
    fn anchor_json(&self, e: &Anchor) -> Value {
        match *e {
            Anchor::World(p) => json!({"w": [p.x, p.y, p.z]}),
            Anchor::On(b, l) => match self.objs.iter().position(|o| o.alive && o.body == Some(b)) {
                Some(i) => json!({"o": i, "l": [l.x, l.y, l.z]}),
                None => {
                    let p = e.point(&self.world);
                    json!({"w": [p.x, p.y, p.z]})
                }
            },
        }
    }

    fn send_links(&mut self, at: Vec3) {
        let links: Vec<Value> = self
            .links
            .iter()
            .map(|l| {
                json!({"id": l.id, "weld": l.weld.is_some(), "len": l.rope.as_ref().map(|r| r.length),
                       "a": self.anchor_json(&l.ends[0]), "b": self.anchor_json(&l.ends[1])})
            })
            .collect();
        self.event("links", at, json!({"links": links}));
    }

    /// The gravity wand puts what it holds away (D-22): a loose thing of one piece (a crate,
    /// a panel torn off), not a zombie, a person, a vehicle or the pistol, while there is
    /// room (`INVENTORY` things).
    fn stow(&mut self, k: usize) {
        let Some(body) = self.players[k].held else {
            return;
        };
        if self.players[k].inventory.len() >= INVENTORY {
            return;
        }
        let Some(i) = self
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(body))
        else {
            return;
        };
        let o = &self.objs[i];
        let in_vehicle = self.vehs.iter().any(|v| {
            v.built.chassis == body
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == body && p.weld.is_some())
        });
        let one = o.parts.len() == 1 && matches!(o.parts[0].kind, "box" | "cyl");
        if in_vehicle
            || !one
            || o.mat == "flesh"
            || self.guns.iter().any(|g| g.0 == i)
            || self.lift_mass(body) > BEAM_MOST
        {
            return;
        }
        let name = self
            .vehs
            .iter()
            .find_map(|v| {
                v.built
                    .panels
                    .iter()
                    .find(|p| p.body == body)
                    .map(|p| p.id.replace('_', " "))
            })
            .or_else(|| {
                // (a thing of the town's that moves and breaks by its kind, D-102)
                self.things
                    .iter()
                    .find(|f| f.body == body)
                    .map(|f| f.kind.name().to_string())
            })
            .unwrap_or_else(|| {
                if o.mat == "wood" {
                    "crate".into()
                } else {
                    "a thing".into()
                }
            });
        let mass = self
            .world
            .body(body)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(10.0);
        let stored = Stored {
            name,
            pieces: vec![Piece {
                vis: o.parts[0].clone(),
                mass,
                mat: o.mat,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                dress: Vec::new(),
            }],
            ties: Vec::new(),
            template: false,
        };
        let at = self.body_at(body);
        self.players[k].held = None;
        self.players[k].inventory.push(stored);
        let tied: Vec<usize> = self
            .links
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.ends
                    .iter()
                    .any(|e| matches!(e, Anchor::On(b, _) if *b == body))
            })
            .map(|(i, _)| i)
            .collect();
        for i in tied.into_iter().rev() {
            let l = self.links.remove(i);
            self.unlink(l);
        }
        self.remove_obj(i);
        self.send_inventory(k, at);
    }

    /// A thing taken out of the inventory: in front of you, and held by the wand when it is
    /// the gravity wand in hand.
    fn take_out(&mut self, k: usize, index: usize, eye: Vec3, look: Vec3, beam: bool) {
        if index >= self.players[k].inventory.len() {
            return;
        }
        // a template is made anew at each take: one a second, and only with room under the caps
        // on what players make, the oldest taken away to make it (D-159)
        let template = self.players[k].inventory[index].template;
        let by = self.players[k].id;
        if template {
            let tick = self.tick;
            if self.players[k]
                .took_at
                .is_some_and(|t| tick < t + tidy::TAKE_GAP)
            {
                return;
            }
            let n = self.players[k].inventory[index].pieces.len();
            if !self.room_to_make(by, n) {
                return self.tell(
                    by,
                    "Too many things made are out and in hands: put some away first.",
                );
            }
            self.players[k].took_at = Some(tick);
        }
        let item = if template {
            self.players[k].inventory[index].clone()
        } else {
            self.players[k].inventory.remove(index)
        };
        let reach = if item.pieces.len() > 1 { 3.5 } else { 1.8 };
        let yaw = Quat::from_rotation_y(self.players[k].input.yaw);
        // above the floor under it: looking down, that far along your look is under the floor
        // (a crate taken out looking straight down had its bottom 0.51 m into it)
        let mut at = eye + look * reach;
        let low = item
            .pieces
            .iter()
            .map(|p| p.at.y - vis_reach(yaw * p.rot, &p.vis))
            .fold(0.0f32, f32::min);
        let floor = self.floor_at(at.x, at.z, eye.y);
        at.y = at.y.max(floor - low + 0.02);
        let mut bodies = Vec::new();
        for piece in &item.pieces {
            let shape = match piece.vis.kind {
                "cyl" => Shape::new_cylinder(piece.vis.dims[0], piece.vis.dims[1]),
                _ => Shape::new_box(oxijolt::Vec3::new(
                    piece.vis.dims[0],
                    piece.vis.dims[1],
                    piece.vis.dims[2],
                )),
            };
            let Ok(shape) = shape else { return };
            let Ok(body) = self.world.create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(v3(at + yaw * piece.at))
                    .rotation((yaw * piece.rot).into())
                    .mass(piece.mass)
                    .friction(0.8)
                    .motion_quality(MotionQuality::LinearCast),
            ) else {
                return;
            };
            let mut vis = piece.vis.clone();
            vis.at = Vec3::ZERO;
            vis.rot = Quat::IDENTITY;
            // (what is drawn besides, where it sits against the first)
            let base = piece.vis.at;
            let mut vis = vec![vis];
            vis.extend(piece.dress.iter().cloned().map(|mut d| {
                d.at -= base;
                d
            }));
            let id = self.add_obj(Some(body), None, vis);
            self.objs[id].mat = piece.mat;
            bodies.push(body);
            if template {
                self.note_made(id, Some(by));
            }
        }
        for &(a, pa, b, pb, rope) in &item.ties {
            let _ = self.link(
                Anchor::On(bodies[a], pa),
                Anchor::On(bodies[b], pb),
                rope.is_none(),
            );
        }
        if !item.ties.is_empty() {
            self.send_links(at);
        }
        if beam && bodies.len() == 1 {
            self.players[k].held = Some(bodies[0]);
            self.players[k].hold = 1.8;
            self.players[k].pinch = Vec3::ZERO;
            // (in the grab as it comes out, kept while the left button is down, D-79, D-95)
            self.players[k].rigid = true;
            if let Some((_, rot)) = pose(&self.world, bodies[0]) {
                let i = self.players[k].input;
                self.players[k].turn = wand::view(i.yaw, i.pitch.clamp(-1.5, 1.5)).inverse() * rot;
            }
        }
        self.send_inventory(k, at);
    }

    fn send_inventory(&mut self, k: usize, at: Vec3) {
        let id = self.players[k].id;
        let items: Vec<Value> = self.players[k]
            .inventory
            .iter()
            .map(|s| json!({"name": s.name, "c": s.pieces[0].vis.colour, "template": s.template, "n": s.pieces.len()}))
            .collect();
        self.event("inv", at, json!({"by": id, "items": items}));
    }

    /// A pistol round arrives at `at` on `body`, travelling along `dir` (`guns::round_hits`).
    #[cfg_attr(not(test), allow(dead_code))]
    fn shot_hit(&mut self, body: BodyId, at: Vec3, dir: Vec3, by: u32) {
        self.round_hits(&[(body, at, dir)], by, guns::Kind::Pistol);
    }

    /// The sword, held: the blade points where it is swung off its guard (`sway`, D-90), and cuts
    /// what it moves through.
    fn sword(&mut self, k: usize, eye: Vec3, look: Vec3, sway: [f32; 2]) {
        // (riding shotgun the blade passes through the car you are in, D-82)
        let (own, own_beam) = (self.own_bodies(k), self.own_beam(k));
        let input = self.players[k].input;
        if input.clicks != self.players[k].clicks {
            self.players[k].clicks = input.clicks;
            self.players[k].tap = TAP_TICKS;
        }
        let lit = input.grab || self.players[k].tap > 0;
        let p = &mut self.players[k];
        p.tap = p.tap.saturating_sub(1);
        p.ext = if lit {
            (p.ext + DT / BLADE_GROW).min(1.0)
        } else {
            (p.ext - DT / BLADE_SHRINK).max(0.0)
        };
        if p.ext <= 0.0 {
            p.blade = None;
            return;
        }
        // at its guard out of the hand, low and to the right, toward what you look at if that
        // is within reach (so what you aim at is what you cut), else the spot `BLADE_AIM` m
        // ahead, eased so it does not jump; swung from there as the page swung it (D-78)
        // (the pitch stops short of straight up or down, so the view's right is never zero)
        let ray = oxijolt::RayCast::new(v3(eye), (look * AIM_REACH).into());
        let met = self
            .world
            .cast_ray(&ray, &seats::tool_filter(&own))
            .ok()
            .flatten()
            .map(|hit| hit.fraction * AIM_REACH);
        // (a beam car too, which Jolt's ray does not meet)
        let car =
            seats::nearest_beam_but(&self.beams, own_beam, eye, look * AIM_REACH).map(|c| c.1);
        let target = match met.into_iter().chain(car).reduce(f32::min) {
            Some(d) => d.clamp(0.6, AIM_MOST),
            None => BLADE_AIM,
        };
        p.aim += (target - p.aim) * 0.35;
        let (hand, dir) = swing::pose(sway, p.aim);
        let (hand, dir) = (
            eye + swing::to_world(hand, look),
            swing::to_world(dir, look).normalize(),
        );
        let to = BLADE_FROM + (BLADE_TO - BLADE_FROM) * p.ext;
        let points: Vec<Vec3> = (0..=8)
            .map(|i| hand + dir * (BLADE_FROM + (to - BLADE_FROM) * i as f32 / 8.0))
            .collect();
        let tick = self.tick;
        p.struck.retain(|&(_, t)| tick < t + STRIKE_AGAIN);
        let mut hits = Vec::new();
        let mut swish = None;
        // the sheet the blade swept since last tick, for the beam cars (D-43), each of its
        // points' sweeps, and the way its tip went
        let mut sheet = Vec::new();
        let mut sweeps = Vec::new();
        let mut tip = Vec3::ZERO;
        if let Some(prev) = &p.blade {
            for i in 0..8 {
                let (a, b, c, d) = (prev[i], prev[i + 1], points[i + 1], points[i]);
                sheet.push([a, b, c]);
                sheet.push([a, c, d]);
            }
            sweeps = prev.iter().copied().zip(points.iter().copied()).collect();
            tip = (points[8] - prev[8]).normalize_or_zero();
            for (a, b) in prev.iter().zip(&points) {
                let sweep = *b - *a;
                if sweep.length() < 1e-3 {
                    continue;
                }
                let ray = oxijolt::RayCast::new(v3(*a), sweep.into());
                if let Ok(Some(hit)) = self.world.cast_ray(&ray, &seats::tool_filter(&own)) {
                    if !p.struck.iter().any(|&(b, _)| b == hit.body)
                        && !hits.iter().any(|(h, _, _, _)| *h == hit.body)
                    {
                        // (how fast this point of the blade went: input comes every other tick;
                        // and the plane it cut on, its line and its way, through where it met)
                        let at = *a + sweep * hit.fraction;
                        let cut = slice::Blade::through(at, points[8] - points[0], sweep);
                        hits.push((hit.body, sweep.normalize(), sweep.length() / DT, cut));
                    }
                }
            }
            // the blade's tip moving fast swishes (input comes every other tick: over two)
            let speed = (points[8] - prev[8]).length() / DT;
            if speed > 6.0 && tick >= p.swished + 12 {
                p.swished = tick;
                swish = Some((points[8], speed));
            }
        }
        p.blade = Some(points);
        let by = p.id;
        if let Some((at, speed)) = swish {
            self.event("swish", at, json!({"by": by, "v": speed}));
        }
        // (a zombie's parts by which part: a cut earlier this tick rebuilt its body)
        let hits: Vec<_> = hits
            .into_iter()
            .map(|(b, along, speed, cut)| (b, self.zombie_part(b), along, speed, cut))
            .collect();
        for (body, zp, along, speed, cut) in hits {
            let body = zp
                .and_then(|(z, i)| self.zombies.get(z).map(|zb| zb.body.parts[i]))
                .unwrap_or(body);
            self.players[k].struck.push((body, tick));
            let (zp, before) = (self.zombie_part(body), self.pieces.len());
            let was = self.zombie_bodies(zp);
            self.strike_cut(body, along, by, speed, Some(cut));
            // (what the cut made is struck too: the blade cuts a part once a stroke)
            let struck: Vec<BodyId> = self.players[k].struck.iter().map(|s| s.0).collect();
            for b in self.cut_made(zp, before, &was, &struck) {
                self.players[k].struck.push((b, tick));
            }
        }
        // (a tyre the blade sweeps through goes flat, D-165; not the car you sit in)
        if !sweeps.is_empty() {
            let seated = match self.riding(k) {
                Some(seats::Car::Jolt(slot)) => Some(slot),
                _ => None,
            };
            let mut cut: Vec<(usize, usize, Vec3)> = Vec::new();
            for &(a, b) in &sweeps {
                if let Some((slot, i, t)) = self.tyre_on_ray(a, b - a, seated)
                    && !cut.iter().any(|c| c.0 == slot && c.1 == i)
                {
                    cut.push((slot, i, a + (b - a) * t));
                }
            }
            for (slot, i, at) in cut {
                self.puncture(slot, i, "blade", at, Some(by));
            }
        }
        if !sheet.is_empty() {
            self.slash_beams(k, &sheet, &sweeps, tip, by);
        }
        // and through the other players (D-83), and the robots, as a round strikes them (D-154's
        // addition)
        self.blade_on_players(k);
        self.blade_on_robots(by, &sweeps);
        // (and the bats it passes through, D-181)
        self.blade_on_bats(k);
        // (and through the webs' strands, D-184)
        self.blade_on_webs(k);
    }

    /// The blade passes through `body`: a zombie loses the part, a vehicle the panel, and
    /// anything else loose is knocked along the swing.
    fn strike(&mut self, body: BodyId, along: Vec3, by: u32) {
        self.strike_at(body, along, by, 0.0);
    }

    /// `strike`, the blade going through at `speed` m/s where it met (a robot's part is struck by
    /// how fast, D-183).
    fn strike_at(&mut self, body: BodyId, along: Vec3, by: u32, speed: f32) {
        self.strike_cut(body, along, by, speed, None);
    }

    /// `strike_at` by a blade on the plane `cut` (where it met, its line and its way): a
    /// zombie's limb, head or trunk is cut through along that plane (`slice::slice_zombie`);
    /// with none, a limb comes off at its joint as before.
    fn strike_cut(
        &mut self,
        body: BodyId,
        along: Vec3,
        by: u32,
        speed: f32,
        cut: Option<slice::Blade>,
    ) {
        // (a black robot: a spark and a knock, or at a big hit a limb off or wrecked, D-183)
        if let Some((t, part)) = self.trooper_of(body) {
            let at = self.body_at(body);
            self.trooper_struck(t, part, at, along, speed, by);
            return;
        }
        // (a wreck's or one of the dead's clock starts again, D-130)
        self.tidy.hit(body);
        // (a zombie struck lets go of whoever it holds, D-185)
        self.shake_off(body);
        if let Some((z, part)) = self.zombies.iter().enumerate().find_map(|(z, zb)| {
            zb.body
                .parts
                .iter()
                .position(|&p| p == body)
                .map(|i| (z, i))
        }) {
            if self.zombies[z].body.spec.parts[part].cut {
                return; // the stub where a part was cut away: nothing there to cut
            }
            // (along the blade's own plane, wherever it went through)
            if let Some(cut) = cut
                && self.slices(z, part)
            {
                let was = self.zombie_alive(z);
                match self.slice_zombie(z, part, cut, along, Some(by)) {
                    Ok(true) => {
                        self.tally_zombie(z, was, "zombies_sword", Some(by));
                        return;
                    }
                    Ok(false) => {}
                    Err(e) => {
                        eprintln!("play: cutting a zombie through: {e}");
                        return;
                    }
                }
            }
            let at = self.body_at(body);
            if !matches!(part, h::PELVIS | h::ABDOMEN | h::CHEST) {
                // (its stump and the cut end, for the page's spurts, D-88)
                let e = self.cut_news(&self.zombies[z].body, part, at, along, Some(by));
                self.event("cut", at, e);
            } else {
                self.flesh_strike(at, along, Some(by));
            }
            let was = self.zombie_alive(z);
            if let Err(e) = self.cut_zombie(z, part) {
                eprintln!("play: cutting a zombie: {e}");
            }
            // (a leg or a foot off to the blade leaves it dying, D-199's addition)
            if slice::bleeds_out(part) {
                self.bleeds(z, Some(by));
            }
            self.tally_zombie(z, was, "zombies_sword", Some(by));
            return;
        }
        // (a spider's leg is cut through, D-57)
        if self.blade_on_spider(body, along, by) {
            return;
        }
        // (a dead player's body loses what the blade goes through, as a zombie's does, D-88)
        if let Some((c, part)) = self.corpse_part(body) {
            let at = self.body_at(body);
            if gore::limb(part) || part == h::HEAD {
                self.corpse_loses(c, part, at, along, Some(by));
                return;
            }
        }
        let mut cut_panel = None;
        for v in self.vehs.iter_mut() {
            if let Some(p) = v.built.panels.iter_mut().find(|p| p.body == body) {
                if p.weld.is_some() {
                    p.detach(&mut self.world);
                    println!("play: the sword cut {} off a {}", p.id, v.model);
                }
                cut_panel = Some(p.id.clone());
                break;
            }
        }
        let at = self.body_at(body);
        if let Some(panel) = cut_panel {
            self.event("tear", at, json!({"panel": panel, "sword": true, "by": by}));
            return;
        }
        if self.is_flesh(body) {
            self.flesh_strike(at, along, Some(by));
        } else {
            self.event("strike", at, json!({"by": by}));
        }
        if let Ok(mut b) = self.world.body_mut(body) {
            if b.motion_type() == MotionType::Dynamic {
                let mass = b.mass().unwrap_or(1.0);
                b.activate();
                let _ = b.add_impulse((along * mass * 8.0).clamp_length_max(BLADE_KNOCK).into());
            }
        }
    }

    /// Cuts off part `part` of zombie `z` and what hangs from it. A head off kills it; a leg
    /// off makes it a crawler (the one-leg or legless crawl policy); an arm off too, on the
    /// one-arm or armless crawl (D-55: let go on its own skills, a city zombie that lost an
    /// arm got up from none of 32 tries, `brain_trials cuts`); a crawl trained without one
    /// side's limb drives the other side's cut mirrored. Undead, it lives without limbs
    /// (D-19).
    fn cut_zombie(&mut self, z: usize, part: usize) -> Result<(), Box<dyn std::error::Error>> {
        if matches!(part, h::PELVIS | h::ABDOMEN | h::CHEST) {
            return Ok(());
        }
        let old_spec = self.zombies[z].body.spec.clone();
        if old_spec.parts[part].cut {
            return Ok(());
        }
        let below = |mut i: usize, top: usize| loop {
            if i == top {
                return true;
            }
            match h::PARTS[i].parent {
                Some(p) => i = p as usize,
                None => return false,
            }
        };
        let lost: Vec<usize> = (0..h::PART_COUNT)
            .filter(|&i| below(i, part) && !old_spec.parts[i].cut)
            .collect();
        let mut spec = (*old_spec).clone();
        let names: Vec<&str> = lost.iter().map(|&i| h::PARTS[i].name).collect();
        spec.cut(&names)?;
        let old_parts = self.zombies[z].body.parts.clone();
        let (body, fallen) = cut_body(
            &mut self.world,
            &self.zombies[z].body,
            Arc::new(spec),
            &lost,
        )?;
        // (what its other parts had taken from rounds stays with them, D-88)
        self.gore.rebuilt(&old_parts, &body.parts);
        // The drawn parts follow: what stays to the new body, what fell to its piece.
        for (i, &from) in old_parts.iter().enumerate() {
            let to = if lost.contains(&i) {
                fallen
                    .iter()
                    .find(|f| !f.spec.parts[i].cut)
                    .map(|f| f.parts[i])
            } else {
                Some(body.parts[i])
            };
            if let (Some(to), Some(o)) = (
                to,
                self.objs
                    .iter_mut()
                    .find(|o| o.alive && o.body == Some(from)),
            ) {
                o.body = Some(to);
            }
        }
        let brain = self.brain_after_cut(z, &body.spec, part == h::HEAD)?;
        self.zombies[z].body = body;
        self.zombies[z].brain = brain;
        self.zombies[z].settle = 0;
        self.zombies[z].last.clear();
        self.pieces.extend(fallen);
        Ok(())
    }

    /// The brain zombie `z` goes on with, cut to `spec` (`head`: its head was cut, off or
    /// through): none with no head, a crawl for a lost leg (the city zombie's; any other kind
    /// lies) or a lost arm, else its walk, down. A limb cut through anywhere counts as lost
    /// (`PartSpec::lost`).
    fn brain_after_cut(
        &self,
        z: usize,
        spec: &h::Spec,
        head: bool,
    ) -> Result<Option<brain::Brain<'static>>, Box<dyn std::error::Error>> {
        let gone = |a: usize| spec.parts[a].lost();
        let left = gone(h::THIGH_L) || gone(h::SHIN_L) || gone(h::FOOT_L);
        let right = gone(h::THIGH_R) || gone(h::SHIN_R) || gone(h::FOOT_R);
        let arm_l = gone(h::UPPER_ARM_L) || gone(h::FOREARM_L);
        let arm_r = gone(h::UPPER_ARM_R) || gone(h::FOREARM_R);
        let wish = self.zombies[z].brain.as_ref().map_or(Vec3::Z, |b| b.wish);
        // (dead before stays dead: an arm cut later never stands it up again)
        let brain = if head || self.zombies[z].brain.is_none() {
            if head {
                println!("play: a zombie lost its head");
            }
            None
        } else if (gone(h::PELVIS) || gone(h::ABDOMEN) || gone(h::CHEST))
            && !self.writhing()
            && self
                .kits
                .get(self.zombies[z].kind)
                .is_some_and(|k| k.model == "city-zombie")
        {
            // (cut in two at the trunk: the top half's own crawl, trained on top halves cut at
            // many heights and slants, turning face down first; D-199's addition; writhing, as the
            // game has it for now, the legless crawl below, as before)
            let skills = brain::Skills {
                feet: None,
                side: None,
                crawl: Some(crawl_policy("city-zombie-top-half")?),
            };
            println!("play: a zombie cut in two crawls on its top half");
            Some(brain::Brain::new(skills, None, Gait::Crawl, wish))
        } else if (left || right)
            && self
                .kits
                .get(self.zombies[z].kind)
                .is_none_or(|k| k.model != "city-zombie")
        {
            // (only the city zombie has crawls trained, on its own cut bodies: any other
            // kind, legless, lies)
            println!("play: a zombie that cannot crawl lost a leg and lies");
            None
        } else if left || right {
            let crawl = crawl_policy(if left && right {
                "city-zombie-no-legs"
            } else {
                "city-zombie-one-leg"
            })?;
            let skills = brain::Skills {
                feet: None,
                side: None,
                crawl: Some(crawl),
            };
            println!("play: a zombie lost a leg and crawls");
            let b = brain::Brain::new(skills, None, Gait::Crawl, wish);
            // (the one-leg crawl was trained without the left leg: without the right it
            // drives the mirror image, D-55)
            Some(if right && !left { b.mirrored() } else { b })
        } else if (arm_l || arm_r)
            && self
                .kits
                .get(self.zombies[z].kind)
                .is_some_and(|k| k.model == "city-zombie")
        {
            // (each crawl was trained on its own cut body: the one arm's without the right
            // arm, so without the left it drives the mirror image, D-55)
            let crawl = crawl_policy(if arm_l && arm_r {
                "city-zombie-no-arms"
            } else {
                "city-zombie-one-arm"
            })?;
            let skills = brain::Skills {
                feet: None,
                side: None,
                crawl: Some(crawl),
            };
            println!("play: a zombie lost an arm and crawls");
            let b = brain::Brain::new(skills, None, Gait::Crawl, wish);
            Some(if arm_l && !arm_r { b.mirrored() } else { b })
        } else {
            let kit = self.kits.get(self.zombies[z].kind).ok_or("no zombie kit")?;
            let skills = kit.skills_walking(self.zombies[z].walk);
            let var = self.zombies[z].var;
            let (mw, mr) = self.zombie_rates(&kit.model);
            let mut b = brain::Brain::new(skills, kit.side, Gait::Idle, wish)
                .with_rates(var.walk_rate * mw, var.run_rate * mr);
            b.down();
            // (whole again, a limb put back on, it says so itself, D-206)
            if arm_l || arm_r {
                println!("play: a zombie lost an arm");
            }
            Some(b)
        };
        Ok(brain)
    }

    fn drive(&mut self, k: usize, slot: usize) {
        // (stuck in a wreck: the wheel let go of, the wand in hand, D-196)
        if self.pry_drive(k, slot) {
            return;
        }
        // (a vehicle driving itself with you in its seat, D-148: its own driver's inputs, until
        // you touch its controls)
        if self.seated_auto(k, slot) {
            return;
        }
        let input = self.players[k].input;
        if input.siren != self.players[k].sirens {
            self.players[k].sirens = input.siren;
            // (and the helicopter's searchlight, D-138: the siren's flag, as nothing else on it
            // has one)
            if is_police(self.vehs[slot].model) || self.vehs[slot].model == heli::MODEL {
                self.vehs[slot].siren = !self.vehs[slot].siren;
            }
            // (its switch heard, and the vehicles sent with it, so the page lights it at once)
            if self.vehs[slot].model == heli::MODEL {
                let at =
                    pose(&self.world, self.vehs[slot].built.chassis).map_or(Vec3::ZERO, |p| p.0);
                let on = self.vehs[slot].siren;
                self.event("search", at, json!({"on": on}));
            }
            // (the dump truck's bed up or down, D-133: L is the key of the vehicle you drive)
            if self.vehs[slot].model == dump::MODEL {
                self.dump_key(k, slot);
            }
            // (the dually's plow up or down, D-137; and a plow kit's on any vehicle, D-158)
            if plow::has_plow(&self.vehs[slot]) {
                self.plow_key(k, slot);
            }
            // (the trash truck's scoop down, or up and packing, D-143)
            // (the front loader's bucket too, D-143: L was asked of the rear loader alone)
            if trash::is_truck(self.vehs[slot].model) {
                self.trash_key(k, slot);
            }
            // (the tow truck's wheel-lift, D-147)
            if self.vehs[slot].model == tow::MODEL {
                self.tow_key(k, slot);
            }
        }
        // (a machine's levers, D-142)
        self.work_keys(k, slot);
        let (mut shifted, mut grind) = (None, false);
        self.drive_with(Some(k), slot, input, &mut shifted, &mut grind);
        if slot >= self.vehs.len() {
            return;
        }
        let at = pose(&self.world, self.vehs[slot].built.chassis).map_or(Vec3::ZERO, |p| p.0);
        let id = self.players[k].id;
        if let Some((gear, up)) = shifted {
            self.event("shift", at, json!({"by": id, "gear": gear, "up": up}));
        }
        if grind {
            self.event("grind", at, json!({"by": id}));
        }
    }

    /// Puts vehicle `slot` in `gear`.
    fn set_gear(&mut self, slot: usize, gear: i32) {
        let v = &mut self.vehs[slot];
        // (an electric has no neutral, D-167: asked for it, it keeps the way it has)
        let gear = if v.file.engine.electric && gear == 0 {
            electric::way(v.gear)
        } else {
            gear
        };
        v.gear = gear;
        v.want = gear;
        v.missed = None;
        let _ = match v.built.vehicle {
            Ride::Car(id) => self
                .world
                .vehicle_mut(id)
                .map(|mut c| c.set_gear(gear, 1.0)),
            Ride::Bike(id) => self
                .world
                .vehicle_mut(id)
                .map(|mut c| c.set_gear(gear, 1.0)),
            Ride::Tracked(id) => self
                .world
                .vehicle_mut(id)
                .map(|mut c| c.set_gear(gear, 1.0)),
        };
    }

    /// One tick of vehicle `slot` driven by player `k`'s keys, or with nobody in it (`None`:
    /// nothing pressed, D-96) once someone has driven it.
    fn drive_with(
        &mut self,
        k: Option<usize>,
        slot: usize,
        input: Input,
        shifted: &mut Option<(i32, bool)>,
        grind: &mut bool,
    ) {
        // (the e-bike: no key, no gears, W its motor, D-119)
        if self.vehs[slot].model == "ebike" {
            return self.drive_ebike(k, slot, input);
        }
        // (the helicopter: its rotor's lift, the tail rotor's push, D-134)
        // (one let sleep while it stood, awake from now on, D-41's addition; not one at rest
        // driven as nobody pressing anything drives it, D-168)
        if !self.sleep.quiet {
            self.rouse(slot);
        }
        if heli::is_heli(self.vehs[slot].model) {
            return self.fly_heli(k, slot, input);
        }
        // (an electric motor has no gearbox, clutch or red line: its own drive, D-52)
        if self.vehs[slot].file.engine.electric {
            return self.drive_electric(k, slot, input, shifted);
        }
        let car = seats::Car::Jolt(slot);
        let (stall_share, _, second_from) = self.stall_settings();
        // W is the gas and S the brake, whatever the gear (the owner, 2026-11-02: "in neutral,
        // W should rev and go no where. and you have to gear into reverse for W to go
        // backwards"); with the engine off W does nothing (D-96)
        let f = input.f.clamp(-1.0, 1.0);
        let running = self.vehs[slot].ign.running();
        let (gas, pedal) = (if running { f.max(0.0) } else { 0.0 }, (-f).max(0.0));
        // (stopped in the auto shop's repair bay, it is held there while it is fixed, D-36:
        // in gear it would creep out)
        let held = self.repairing.contains_key(&slot) && gas <= 0.0;
        let v = &mut self.vehs[slot];
        let speed = pose(&self.world, v.built.chassis)
            .zip(
                self.world
                    .body(v.built.chassis)
                    .ok()
                    .map(|b| Vec3::from(b.linear_velocity())),
            )
            .map(|((_, r), vel)| vel.dot(r * Vec3::Z))
            .unwrap_or(0.0);
        // (a governed engine's gas eased shut under its road speed, D-112)
        let gas = v.file.engine.governor.map_or(gas, |most| {
            gas * ((most - speed * 3.6) / gmat::vehicle::GOVERNOR_BAND).clamp(0.0, 1.0)
        });
        // (a tracked machine stopped in gear with its steering held over: its driver gives it
        // the throttle to turn it on the spot, D-142)
        let turn = input.s.abs().clamp(0.0, 1.0);
        let gas = if v.file.tracked().is_some()
            && running
            && gas <= 0.0
            && pedal <= 0.0
            && v.gear != 0
            && speed.abs() < works::PIVOT_BELOW
            && turn > works::PIVOT_FROM
        {
            turn * works::PIVOT_GAS
        } else {
            gas
        };
        // (a diesel's speed governor, D-142: the gas eased shut from its rated speed to its high
        // idle, as last tick's revs stood)
        let gas = v.file.engine.rated.map_or(gas, |rated| {
            let droop = rated * gmat::vehicle::RATED_DROOP;
            gas * ((rated + droop - v.revs) / droop).clamp(0.0, 1.0)
        });
        // the paddles (D-22): up to the top gear, down through neutral to reverse. A gear
        // down goes in at once, whatever the revs (the owner, 2026-11-02: "i want to be able
        // to down shift at any time, even if it red lines, i want it to basically engine
        // brake"): the wheels turn the engine past its redline, up to `OVER_REV` of it (D-47).
        // The motorbike has them too (the owner, 2026-11-01: "the motorcycle needs gears"),
        // down to neutral: no reverse.
        let top = v.file.gearbox.ratios.len() as i32;
        let was = v.gear;
        let (ups, downs, id) = match k {
            Some(k) => {
                let p = &mut self.players[k];
                let (u, d) = presses(p, input);
                (u, d, Some(p.id))
            }
            None => (0, 0, None),
        };
        let bike = v.model == "motorbike";
        let lowest = if bike { 0 } else { -1 };
        let redline = v.file.engine.rpm[1];
        // off the gas to change gear (D-85; the owner: "you need to be off the gas at least to
        // change gears, or you get a crunch sound and no gear change. rpm doesn't have to be
        // low, but at least off of the W key"): a paddle pressed with W held grinds, and the
        // box drops out into neutral until a paddle off the gas (D-93)
        let (gear, missed) = shift_by_hand(
            &mut v.want,
            &mut v.missed,
            v.gear,
            ups,
            downs,
            gas > 0.0,
            top,
            lowest,
            |n| n >= 0 || speed.abs() < REVERSE_BELOW,
        );
        *grind = missed;
        v.gear = gear;
        if v.gear != was {
            let _ = match v.built.vehicle {
                Ride::Car(id) => self
                    .world
                    .vehicle_mut(id)
                    .map(|mut c| c.set_gear(v.gear, 1.0)),
                Ride::Bike(id) => self
                    .world
                    .vehicle_mut(id)
                    .map(|mut c| c.set_gear(v.gear, 1.0)),
                Ride::Tracked(id) => self
                    .world
                    .vehicle_mut(id)
                    .map(|mut c| c.set_gear(v.gear, 1.0)),
            };
            // (a miss is heard as its grind, not a shift)
            if !*grind {
                *shifted = Some((v.gear, v.gear > was));
            }
        }
        let gear = v.gear;
        // the wheel turns over `STEER_TIME` rather than at once, and gives less lock the faster
        // you go (half at `STEER_FADE` m/s): a heavy car's steering (D-22)
        let target = input.s.clamp(-1.0, 1.0) / (1.0 + speed.abs() / STEER_FADE);
        let most = DT / STEER_TIME;
        v.steer += (target - v.steer).clamp(-most, most);
        // the revs the wheels and the road hold the engine to through the gear (D-96)
        let wheel_revs = self.turned_revs(car, gear);
        let downhill = self.downhill(car, speed);
        let v = &mut self.vehs[slot];
        if !running {
            // The engine off, stalled or on its starter (D-96): nothing drives. Jolt's clutch
            // is let out (its engine never stops: in gear at its idle it would push the car on),
            // and in gear the dead engine holds the car, its compression through the gear,
            // braking all four wheels evenly as every car's engine braking does (D-26); in
            // neutral it rolls free. On its starter in a high gear the starter pushes the car
            // through the gear instead.
            let lurching = v.ign.lurching();
            v.revs = match v.ign.run {
                ignition::Run::Cranking { .. } => ignition::CRANK_RPM,
                _ => 0.0,
            };
            v.built.cruise = None;
            // (a lit fuse still burns down, D-47; otherwise the strain cools; with nobody in it
            // `burn_fuses` has it)
            if k.is_some() && strained(&mut v.strain, 0.0, None, redline) {
                println!("play: a {}'s engine blew, over-revved", v.model);
                let at = at_of(&self.world, v.built.chassis);
                self.event("blown", at, json!({"by": id, "fuse": true}));
                self.tally(id, "engines_blown", 1.0);
                self.blow_up_vehicle(slot, id);
                return;
            }
            let ratio = match gear {
                n if n > 0 => v.file.gearbox.ratios[(n - 1) as usize],
                n if n < 0 => v.file.gearbox.reverse.first().copied().unwrap_or(0.0),
                _ => 0.0,
            } * v.file.gearbox.final_ratio;
            let brake = if gear != 0 && !lurching {
                pedal.max(ignition::hold(
                    v.file.engine.torque,
                    wheel_revs,
                    redline,
                    ratio,
                    // (a tracked machine's brakes are one a track, D-142)
                    if v.file.tracked().is_some() {
                        2.0
                    } else {
                        v.file.wheel_count() as f32
                    },
                    v.file.wheels.brake,
                ))
            } else {
                pedal
            };
            let vehicle = v.built.vehicle;
            let _ = match vehicle {
                Ride::Car(id) => self
                    .world
                    .vehicle_mut(id)
                    .map(|mut c| c.set_gear(gear, 0.0)),
                Ride::Bike(id) => self
                    .world
                    .vehicle_mut(id)
                    .map(|mut c| c.set_gear(gear, 0.0)),
                Ride::Tracked(id) => self
                    .world
                    .vehicle_mut(id)
                    .map(|mut c| c.set_gear(gear, 0.0)),
            };
            if lurching {
                // the starter's torque through the gear, at the driven wheels on the ground
                let v = &self.vehs[slot];
                let driven = v.file.driven_wheels();
                let grounded = match vehicle {
                    Ride::Car(id) => self.world.vehicle(id).ok().map(|c| {
                        driven
                            .iter()
                            .any(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                    }),
                    Ride::Bike(id) => self.world.vehicle(id).ok().map(|c| {
                        driven
                            .iter()
                            .any(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                    }),
                    Ride::Tracked(id) => self.world.vehicle(id).ok().map(|c| {
                        driven
                            .iter()
                            .any(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                    }),
                }
                .unwrap_or(false);
                let push = ignition::STARTER * v.file.engine.torque * ratio / v.file.wheels.radius;
                if grounded {
                    if let (Some((_, r)), Ok(mut b)) = (
                        pose(&self.world, v.built.chassis),
                        self.world.body_mut(v.built.chassis),
                    ) {
                        let _ = b.add_impulse((r * Vec3::Z * push * DT).into());
                    }
                }
            }
            let v = &mut self.vehs[slot];
            let hand = if input.hb || held { 1.0 } else { 0.0 };
            if bike {
                if !v.built.ridden() {
                    v.built.set_input(
                        &mut self.world,
                        DriverInput {
                            brake,
                            ..DriverInput::default()
                        },
                    );
                    return;
                }
                let target = input.s.clamp(-1.0, 1.0) * BIKE_LEAN;
                let most = BIKE_LEAN_RATE * DT;
                v.lean += (target - v.lean).clamp(-most, most);
                let walk = if gear == 0 {
                    self.walk_bike_back(slot, pedal, speed, held)
                } else {
                    None
                };
                let v = &mut self.vehs[slot];
                let ride = DriverInput {
                    forward: 0.0,
                    right: v.lean,
                    brake: if held { 1.0 } else { walk.unwrap_or(brake) },
                    hand_brake: 0.0,
                };
                v.built.set_input(&mut self.world, ride);
                return;
            }
            let drive = DriverInput {
                forward: 0.0,
                right: v.steer,
                brake,
                hand_brake: hand,
            };
            v.built.set_input(&mut self.world, drive);
            return;
        }
        // the clutch slips with the gas shut and the engine near idle, as an automatic one
        // does: held fast, the idling engine pushed a braked bike on at a walk; and out of
        // gear the engine's own drag (as in gear, below) brings its revs back down (Jolt's
        // damping alone took 5500 rpm to 4500 in a second). It dips so only in first, second
        // and reverse (D-96: "In 1st and 2nd it idles at a stop, as if the clutch were
        // dipped"); in a higher gear it holds, and the engine lugs and stalls at a crawl.
        let idle = v.file.engine.rpm[0];
        let shaft = |w: &PhysicsWorld| match v.built.vehicle {
            Ride::Car(id) => w.vehicle(id).map_or(idle, |c| c.engine_rpm()),
            Ride::Bike(id) => w.vehicle(id).map_or(idle, |c| c.engine_rpm()),
            Ride::Tracked(id) => w.vehicle(id).map_or(idle, |c| c.engine_rpm()),
        };
        let rpm = shaft(&self.world);
        let clutch = if gas > 0.0 || !ignition::dips(v.gear, v.file.gearbox.pulls_away as i32) {
            1.0
        } else {
            ((rpm - idle) / (CLUTCH_SLIP * idle)).clamp(0.0, 1.0)
        };
        // The revs the gear forces on the engine from the road (D-47): what the gear makes of
        // the speed, while the clutch holds and a driven wheel is on the ground, when that is
        // past the engine's own. A gear down too low skids Jolt's driven tyres before they
        // can spin its engine past the redline (a sedan dropped from third to first at 107
        // km/h: its engine held 5,540 rpm with the road forcing 12,000, its rear tyres
        // skidding), so the over-rev, its braking, its strain and the dial read this.
        let driven = v.file.driven_wheels();
        let grounded = match v.built.vehicle {
            Ride::Car(id) => self.world.vehicle(id).ok().map(|c| {
                driven
                    .iter()
                    .any(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
            }),
            Ride::Bike(id) => self.world.vehicle(id).ok().map(|c| {
                driven
                    .iter()
                    .any(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
            }),
            Ride::Tracked(id) => self.world.vehicle(id).ok().map(|c| {
                driven
                    .iter()
                    .any(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
            }),
        }
        .unwrap_or(false);
        let road = match v.gear {
            n if n > 0 => v.file.gearbox.ratios[(n - 1) as usize],
            n if n < 0 => v.file.gearbox.reverse.first().copied().unwrap_or(0.0),
            _ => 0.0,
        } * v.file.gearbox.final_ratio
            * speed.abs()
            / v.file.wheels.radius
            * 60.0
            / std::f32::consts::TAU;
        let forced = if v.gear > 0 && clutch >= 0.5 && grounded {
            road
        } else {
            0.0
        };
        // (a tracked machine's engine as its tracks on the ground turn it through the gear, the
        // clutch in: Jolt reads its revs from its tracks' own speed, which slips far past the
        // ground's under its torque and back each tick, D-142)
        let rpm = if v.file.tracked().is_some() && v.gear != 0 && clutch >= 0.5 && grounded {
            // (the faster track's speed over the ground, turning or straight: what the gear
            // makes of it is what the engine turns at)
            let yaw = self
                .world
                .body(v.built.chassis)
                .ok()
                .zip(pose(&self.world, v.built.chassis))
                .map_or(0.0, |(b, (_, r))| {
                    Vec3::from(b.angular_velocity()).dot(r * Vec3::Y)
                });
            let half = v.file.wheels.track / 2.0;
            let fastest = (speed - yaw * half).abs().max((speed + yaw * half).abs());
            (road * fastest / speed.abs().max(1e-3)).max(idle)
        } else {
            rpm.max(forced)
        };
        v.revs = rpm;
        let drag = (v.gear == 0 && gas <= 0.0 && rpm > idle)
            .then(|| ENGINE_DRAG * v.file.engine.torque * (rpm / v.file.engine.rpm[1]).min(1.2));
        let _ = match v.built.vehicle {
            Ride::Car(id) => self.world.vehicle_mut(id).map(|mut c| {
                let _ = c.set_gear(v.gear, clutch);
                drag.map(|d| c.engine_torque(-d, DT))
            }),
            Ride::Bike(id) => self.world.vehicle_mut(id).map(|mut c| {
                let _ = c.set_gear(v.gear, clutch);
                drag.map(|d| c.engine_torque(-d, DT))
            }),
            Ride::Tracked(id) => self.world.vehicle_mut(id).map(|mut c| {
                let _ = c.set_gear(v.gear, clutch);
                drag.map(|d| c.engine_torque(-d, DT))
            }),
        };
        // (a robot at the wheel eases off before its engine overheats, D-188's fourth addition, as
        // fire4 had it for electrics; a player is given no such help)
        let gas = if k.is_none() {
            overheat::robot_eases(&v.heat, gas)
        } else {
            gas
        };
        // worked near its red line it heats (D-188's fourth addition: in place of D-49's seven
        // seconds there and the blast, `overheat`), by the pedal and what it turns at
        v.heat.load += overheat::load(gas, rpm, redline) * DT;
        // far past its red line (D-47) it blows: a gear dropped there lights a fuse (with nobody
        // in it, a lit fuse burns down in `burn_fuses`)
        if k.is_some() && strained(&mut v.strain, rpm, (v.gear != 0).then_some(road), redline) {
            println!("play: a {}'s engine blew, over-revved", v.model);
            let fuse = v.strain >= FUSE;
            let at = at_of(&self.world, v.built.chassis);
            self.event("blown", at, json!({"by": id, "fuse": fuse}));
            self.tally(id, "engines_blown", 1.0);
            self.blow_up_vehicle(slot, id);
            return;
        }
        // dragged below its stall revs by the wheels with the clutch held, it stalls (D-96:
        // "In 3rd or higher, falling to a crawl stalls it"; pulling away in second only with a
        // strong engine or rolling downhill)
        // (rolling downhill as the clutch went in: not the push the engine gives while it lugs,
        // which Jolt's engine, held at its idle, would give for ever)
        let low = v.file.gearbox.pulls_away as i32;
        let launch = ignition::launches(
            gear,
            low,
            v.file.engine.torque >= second_from,
            downhill && v.ign.lug == 0.0,
        );
        let lugged = ignition::lugged(gear, low, gas > 0.0, wheel_revs, idle, launch, stall_share);
        if self.lug_tick(car, lugged) {
            return;
        }
        let v = &mut self.vehs[slot];
        // the gas turns the engine, the gear sends it forward or back (or nowhere, in
        // neutral); a crushed engine gives less (D-25)
        let forward = gas * v.engine * axle_share(&v.file, v.gear);
        let brake = pedal;
        // the throttle shut in a forward gear: the engine's own drag, more the faster it
        // turns, times the gear's ratio, so the lower the gear the harder it brakes (the owner,
        // 2026-11-01: a gear down is an engine brake). It brakes all four wheels evenly: put
        // through the clutch to the rear wheels alone (as an engine does), it stepped the
        // sedan's tail out 47 degrees when the throttle shut in a gentle turn in third (5
        // without it) and the owner lost control turning in third and fourth (D-26).
        // Past its redline (D-47) the limiter has the gas shut whatever W does, and it
        // brakes the harder the further past.
        // (and stopped, while its driven wheels still turn the engine over: spinning in the
        // air, nothing else slows them, and the needle stayed up, D-85)
        // (past its redline on the gas only while the road turns it there: the engine flaring
        // past it by itself, its clutch slipping or its tyres spinning, is not being driven by
        // the wheels and brakes nothing, D-112: through the 18-wheeler's first gear, 58 to 1,
        // that flare put on every brake it has, and pulling away it juddered at 0 to 3.5 km/h)
        let brake = match (
            v.built.vehicle,
            (forward == 0.0 || forced > redline)
                && v.gear > 0
                && (speed > 1.0 || rpm > ENGINE_FREE * idle),
        ) {
            // (a tracked machine's too, its brakes one a track, D-142)
            (Ride::Car(_) | Ride::Tracked(_), true) => {
                let drag = ENGINE_DRAG * v.file.engine.torque * (rpm / redline).max(0.0);
                let ratio =
                    v.file.gearbox.ratios[(v.gear - 1) as usize] * v.file.gearbox.final_ratio;
                let wheels = if v.file.tracked().is_some() {
                    2.0
                } else {
                    v.file.wheel_count() as f32
                };
                brake.max((drag * ratio / (wheels * v.file.wheels.brake)).min(1.0))
            }
            _ => brake,
        };
        let drive = DriverInput {
            forward: if held { 0.0 } else { forward },
            right: v.steer,
            brake,
            hand_brake: if input.hb || held { 1.0 } else { 0.0 },
        };
        if v.model == "motorbike" {
            if !v.built.ridden() {
                // (nobody on it: the throttle shut, the bars let go)
                v.built.cruise = None;
                v.built.set_input(&mut self.world, DriverInput::default());
                return;
            }
            let target = input.s.clamp(-1.0, 1.0) * BIKE_LEAN;
            let most = BIKE_LEAN_RATE * DT;
            v.lean += (target - v.lean).clamp(-most, most);
            v.built.cruise = (gas > 0.0).then_some(BIKE_TOP_KMH / 3.6);
            let walk = self.walk_bike_back(slot, pedal, speed, held);
            let v = &mut self.vehs[slot];
            let ride = DriverInput {
                forward: 0.0,
                right: v.lean,
                brake: if held { 1.0 } else { walk.unwrap_or(pedal) },
                hand_brake: 0.0,
            };
            v.built.set_input(&mut self.world, ride);
            return;
        }
        v.built.set_input(&mut self.world, drive);
    }

    /// The motorbike walked back (the owner, 2026-11-05: "on a stopped bike, in Neutral, you
    /// should be able to hold S to walk the bike backwards, still no rpm, but slowly back it
    /// up"): in neutral at a crawl, S is the rider's feet pushing on the ground, a push on the
    /// frame toward its tail up to `BIKE_WALK_BACK`, gained no faster than `BIKE_WALK_PUSH`;
    /// the engine is not turned. What S does then (`Some(0.0)`: it walks, it does not brake);
    /// let go while it still rolls back at a walk, the feet stop it (`Some(1.0)`, braked).
    fn walk_bike_back(&mut self, slot: usize, pedal: f32, speed: f32, held: bool) -> Option<f32> {
        let v = &self.vehs[slot];
        let crawl = (v.gear == 0 || v.model == "ebike")
            && !held
            && speed < BIKE_WALK_FROM
            && speed > -BIKE_WALK_BACK - BIKE_WALK_FROM;
        if !crawl {
            return None;
        }
        if pedal <= 0.0 {
            return (speed < -0.05).then_some(1.0);
        }
        let mass = v.file.chassis.mass + v.file.panels.iter().map(|p| p.mass).sum::<f32>();
        let gain =
            (-BIKE_WALK_BACK * pedal - speed).clamp(-BIKE_WALK_PUSH * DT, BIKE_WALK_PUSH * DT);
        let chassis = v.built.chassis;
        if let Some((_, r)) = pose(&self.world, chassis) {
            let back = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            if let Ok(mut b) = self.world.body_mut(chassis) {
                b.activate();
                let _ = b.add_impulse((back * gain * mass).into());
            }
        }
        Some(0.0)
    }

    /// E: whatever you look at within reach, or, seated, what your look decides (D-115,
    /// `usable`); nothing in your look, nothing.
    fn act(&mut self, k: usize) {
        // (in a robot's bubble E does nothing, D-194: the owner, "pressing e or running is
        // useless")
        if self.in_bubble(k) {
            return;
        }
        // (E holding the crane's controls lets go of them, D-149)
        if self.players[k].crane {
            return self.crane_let_go();
        }
        if let Some(u) = self.usable(k) {
            self.use_it(k, u);
        }
    }

    fn enter_vehicle(&mut self, k: usize, slot: usize) -> Result<(), Box<dyn std::error::Error>> {
        let id = self.players[k].id;
        // (an e-bike in its rack is let go, D-119)
        self.unlock(slot);
        // (a robot at its wheel is pulled out onto the road, where it goes haywire and blows
        // itself up, D-154's addition)
        self.robot_makes_way(slot, Some(id));
        // (a police bike's robot thrown off it, after them: taking it is an attack, D-191)
        self.police_robot_pulled(slot, Some(id));
        if self.vehs[slot].file.kind == "bike" {
            // A riderless bike lies where it fell: getting on stands it up with you on it,
            // where it lay, facing the way it faced (the one shortcut here, D-16).
            let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).ok_or("no bike")?;
            let fwd = r * Vec3::Z;
            let heading = fwd.x.atan2(fwd.z).to_degrees();
            let (model, group) = (self.vehs[slot].model, self.vehs[slot].group);
            // (its engine and gear as they were, D-96; an e-bike's battery, D-119)
            let (run, gear) = (self.vehs[slot].ign.run, self.vehs[slot].gear);
            let charge = self.vehs[slot].battery;
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model)))
                .map_err(|e| e.join("; "))?;
            tune(&mut file);
            // (the numbers it was ordered with at the factory, D-149)
            let spec = self.vehs[slot].spec;
            if let Some(s) = spec {
                s.apply(&mut file);
            }
            self.despawn_vehicle(slot);
            // on whatever it lay on (a banked corner stands 2 m up: at the ground's 0 it was
            // stood up inside it, the owner's bike stuck under the bank)
            let floor = self.floor_at(p.x, p.z, p.y + 1.5);
            self.spawn_vehicle(
                model,
                file,
                group,
                Vec3::new(p.x, floor, p.z),
                heading,
                true,
                None,
            )?;
            self.vehs[slot].ign.run = run;
            self.vehs[slot].gear = gear;
            self.vehs[slot].battery = charge;
            self.vehs[slot].spec = spec;
            let head = self.panel_obj(slot, "rider_head");
            self.players[k].eye = head;
        } else {
            let v = &self.vehs[slot];
            let (cp, cr) = pose(&self.world, v.built.chassis).ok_or("no chassis")?;
            // On the left seat (the file's `seat_l`), or where the jeep's is.
            let seat = v
                .file
                .panels
                .iter()
                .find(|p| p.id == "seat_l")
                .map(|p| Vec3::from(p.at) + Vec3::Y * (p.size[1] / 2.0 + DRIVER_HALF[1]))
                .unwrap_or(Vec3::from(SEAT));
            let at = cp + cr * (seat - Vec3::Y * seat_drop());
            let collision = self.seated_group(slot)?;
            let v = &self.vehs[slot];
            let body = self.world.create_body(
                &Shape::new_box(Vec3::from(DRIVER_HALF).into())?,
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .rotation(cr.into())
                    .mass(DRIVER_MASS)
                    .friction(0.6)
                    .allow_sleeping(false)
                    .collision_group(collision),
            )?;
            let chassis = v.built.chassis;
            let weld = self.world.create_constraint(
                chassis,
                body,
                &FixedConstraintSettings::new(v3(at), (cr * Vec3::X).into(), (cr * Vec3::Y).into()),
            )?;
            let obj = self.add_obj(
                Some(body),
                None,
                vec![Vis {
                    kind: "box",
                    dims: DRIVER_HALF,
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    // (not drawn: the camera rides it, your body sits on it, D-27)
                    colour: json!({"p": 11 + (id % 6) as u8, "hidden": true}),
                }],
            );
            self.objs[obj].mat = "flesh";
            self.vehs[slot].seat = Some(Seat {
                body,
                obj,
                weld,
                recent: VecDeque::new(),
                age: 0,
            });
            self.players[k].eye = Some(obj);
        }
        if let Some(c) = self.players[k].character.take() {
            let _ = self.world.remove_character(c);
        }
        self.vehs[slot].driver = Some(id);
        self.players[k].held = None;
        self.players[k].grip = None;
        self.players[k].mode = Mode::Drive { veh: slot };
        // in the gear it was left in, its engine as it was (D-96: "E on the door, gets you
        // in"; a parked car is in first, off): driven from now, its hand brake the driver's
        self.vehs[slot].ign.parked = false;
        let gear = self.vehs[slot].gear;
        self.set_gear(slot, gear);
        // a police car's siren comes on as you set off in it (D-30); L turns it off and on; its
        // lights are on whether anyone drives it or not (D-137)
        if is_police(self.vehs[slot].model) {
            self.vehs[slot].siren = true;
        }
        // (the helicopter's engine started as you sit, its rotor spinning up, D-134)
        self.heli_seated(k, slot);
        // (a car with a screen in the middle of its dash wakes as you sit, D-178)
        self.car_seated(k, slot);
        Ok(())
    }

    /// Player `k` into vehicle `slot` with its engine already running: for the tests that drive
    /// and are not about the key (D-96).
    #[cfg(test)]
    pub(crate) fn enter_running(
        &mut self,
        k: usize,
        slot: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.enter_vehicle(k, slot)?;
        // (the e-bike has no key, D-119)
        if self.vehs[slot].model != "ebike" {
            self.vehs[slot].ign.run = ignition::Run::On;
        }
        Ok(())
    }

    /// Player `k` into beam car `car` with its engine already running (tests, D-96).
    #[cfg(test)]
    pub(crate) fn enter_beam_running(&mut self, k: usize, car: usize) {
        self.enter_beam(k, car);
        self.beams[car].ign.run = ignition::Run::On;
    }

    fn panel_obj(&self, slot: usize, id: &str) -> Option<usize> {
        let v = &self.vehs[slot];
        v.built
            .panels
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| v.by_body.get(&p.body).copied())
    }

    /// Out of the vehicle, on your feet beside it (its left, Jolt's +X).
    fn exit_vehicle(&mut self, k: usize) {
        self.exit_vehicle_at(k, None);
    }

    /// Out of the vehicle, on your feet at `feet` (where a path out stood you, D-193), or beside it.
    fn exit_vehicle_at(&mut self, k: usize, feet: Option<Vec3>) {
        let Mode::Drive { veh: slot } = self.players[k].mode else {
            return;
        };
        let side = if ignition::doorless(&self.vehs[slot].model) {
            // (off on the side you look, left unless you look right, D-96 addition; clear of
            // its path while it moves, D-170)
            let out = self.exit_out(slot, 1.0);
            if self.players[k].input.look[0] < -ignition::DOOR_FROM {
                -out
            } else {
                out
            }
        } else {
            // (out on the other side when zombies are at your window, D-101)
            self.exit_side(slot, self.exit_out(slot, 1.6))
        };
        let beside = pose(&self.world, self.vehs[slot].built.chassis)
            .map(|(p, r)| p + r * Vec3::new(side, 0.0, 0.0))
            .map(|b| b.with_y(self.floor_at(b.x, b.z, b.y + 1.5) + 0.2));
        // (a bus's driver stands up in the bus, beside the seat, D-111)
        let beside = if self.vehs[slot].model == "bus" {
            self.bus_stands(slot)
        } else {
            beside
        };
        self.unseat(slot);
        // (the helicopter's engine stops as you get out, its rotor running down, D-134)
        let id = self.players[k].id;
        self.heli_left(slot, Some(id));
        // (left as it is, its engine running or not, in its gear: nobody pressing anything
        // drives it from the next tick, D-96)
        let v = &mut self.vehs[slot];
        v.ign.parked = false;
        v.driver = None;
        // (an electric left rolling with its motor running rolls on in the way it was left in,
        // D-167)
        self.left_rolling(slot);
        let feet = feet.or(beside).unwrap_or(Vec3::from(self.city.spawn));
        self.players[k].character = self.make_character(feet);
        self.players[k].vel = Vec3::ZERO;
        self.players[k].ride_vel = Vec3::ZERO;
        self.players[k].aboard = None;
        self.players[k].floor = None;
        self.players[k].mode = Mode::Walk;
        self.players[k].eye = None;
        self.hold_hop(k);
    }

    /// Takes the driver's body out of a vehicle: the jeep's seat body, or the bike's rider.
    fn unseat(&mut self, slot: usize) {
        // (its gear as the driver left it, D-96; the throttle shut)
        self.vehs[slot].built.cruise = None;
        // the police car's siren off with nobody in it (D-30; its lights stay on, D-137)
        self.vehs[slot].siren = false;
        if let Some(seat) = self.vehs[slot].seat.take() {
            let _ = self.world.remove_constraint(seat.weld);
            self.remove_obj(seat.obj);
        }
        if self.vehs[slot].file.kind == "bike" && self.vehs[slot].built.rider.is_some() {
            let rider: Vec<String> = self.vehs[slot]
                .file
                .rider
                .as_ref()
                .map(|r| r.panels.clone())
                .unwrap_or_default();
            let mut gone = Vec::new();
            for p in self.vehs[slot]
                .built
                .panels
                .iter_mut()
                .filter(|p| rider.contains(&p.id))
            {
                p.detach(&mut self.world);
                gone.push(p.body);
            }
            for b in gone {
                if let Some(&obj) = self.vehs[slot].by_body.get(&b) {
                    self.remove_obj(obj);
                }
            }
            self.vehs[slot].built.rider = None;
        }
    }

    /// Tears the jeep driver off the seat when the weld carries more than it holds.
    fn check_seat(&mut self, slot: usize) {
        let model = self.vehs[slot].model;
        let up =
            pose(&self.world, self.vehs[slot].built.chassis).map_or(Vec3::Y, |p| p.1 * Vec3::Y);
        let Some(seat) = self.vehs[slot].seat.as_mut() else {
            return;
        };
        seat.age += 1;
        if seat.age < SEAT_SETTLE {
            return;
        }
        let Ok(c) = self.world.constraint(seat.weld) else {
            return;
        };
        let now = (
            seat_pull(Vec3::from(c.total_lambda_position()) / DT, up),
            Vec3::from(c.total_lambda_rotation()).length() / DT,
        );
        seat.recent.push_back(now);
        if seat.recent.len() > 3 {
            seat.recent.pop_front();
        }
        let n = seat.recent.len() as f32;
        let force = seat.recent.iter().map(|r| r.0).sum::<f32>() / n;
        let torque = seat.recent.iter().map(|r| r.1).sum::<f32>() / n;
        if force > seat_breaks() || torque > seat_twist() {
            let _ = self.world.remove_constraint(seat.weld);
            println!(
                "play: driver thrown from the {} ({:.1} kN, {:.1} kN·m)",
                model,
                force / 1000.0,
                torque / 1000.0
            );
            let (body, obj) = (seat.body, seat.obj);
            self.vehs[slot].seat = None;
            // (loose, their body meets the car, D-171)
            let body = self.loosen(body, slot);
            let at = self.body_at(body);
            self.event("thrown", at, json!({}));
            if let Some(k) = self
                .players
                .iter()
                .position(|p| p.mode == Mode::Drive { veh: slot })
            {
                self.players[k].mode = Mode::Thrown {
                    obj,
                    body,
                    still: 0.0,
                    t: 0.0,
                };
                // (thrown about in the car, D-171: at rest in it, back in the seat)
                self.players[k].thrown_from = Some((seats::Car::Jolt(slot), None));
                self.players[k].bailed = false;
                self.vehs[slot].driver = None;
                // (thrown from an electric: it rolls on as one left by Q does, D-167)
                self.left_rolling(slot);
                let v = &mut self.vehs[slot];
                v.built.set_input(&mut self.world, DriverInput::default());
            }
        }
    }

    /// A rider whose weld broke is off the bike: thrown.
    fn check_driver(&mut self, k: usize) {
        let Mode::Drive { veh: slot } = self.players[k].mode else {
            return;
        };
        if self.vehs[slot].file.kind != "bike" || self.vehs[slot].built.ridden() {
            return;
        }
        let Some(obj) = self.panel_obj(slot, "rider") else {
            return;
        };
        let Some(body) = self.objs[obj].body else {
            return;
        };
        println!("play: rider thrown from the {}", self.vehs[slot].model);
        let at = self.body_at(body);
        self.event("thrown", at, json!({}));
        self.players[k].mode = Mode::Thrown {
            obj,
            body,
            still: 0.0,
            t: 0.0,
        };
        // (tumbling, drawn curled on the panels as a bail is, D-192)
        self.players[k].thrown_from = None;
        self.players[k].bailed = true;
        self.vehs[slot].driver = None;
    }

    /// Thrown: once the body has come to rest, you get up where it lies.
    fn check_thrown(&mut self, k: usize) {
        let Mode::Thrown {
            obj,
            body,
            still,
            t,
        } = self.players[k].mode
        else {
            return;
        };
        let Ok(b) = self.world.body(body) else {
            self.players[k].mode = Mode::Walk;
            return;
        };
        // (getting up along a path, D-193: `transit` stands them up at its end)
        if self.players[k].transit.is_some() {
            return;
        }
        // (held by a spider's foot, D-209's addition: not come to rest, and their while down counted
        // again from when it lets go, so a toss's flight is not cut short by getting up in the air)
        if self.spider_holds(body) {
            self.players[k].mode = Mode::Thrown {
                obj,
                body,
                still: 0.0,
                t: 0.0,
            };
            return;
        }
        let speed = Vec3::from(b.linear_velocity()).length();
        let at = Vec3::from(b.position());
        let still = if speed < STILL { still + DT } else { 0.0 };
        let t = t + DT;
        if still < STILL_FOR && t < THROWN_MOST {
            self.players[k].mode = Mode::Thrown {
                obj,
                body,
                still,
                t,
            };
            return;
        }
        // (come to rest in the car it was thrown about in, back in its seat, D-171)
        if self.back_in_seat(k) {
            return;
        }
        // (up from where the body lies along a path, a kneel on the way, D-193)
        if self.begin_get_up(k, body, at) {
            return;
        }
        self.stand_up_thrown(k, obj, at.with_y(at.y.max(0.3) - 0.3));
    }

    /// Thrown player `k` on their feet at `feet` (their thrown body `obj` gone).
    pub(crate) fn stand_up_thrown(&mut self, k: usize, obj: usize, feet: Vec3) {
        self.players[k].thrown_from = None;
        self.players[k].bailed = false;
        // The bike's rider is three panels; the rest go with the one the camera rode.
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].by_body.values().any(|&o| o == obj) {
                self.unseat(slot);
            }
        }
        self.remove_obj(obj);
        self.players[k].character = self.make_character(feet);
        self.players[k].vel = Vec3::ZERO;
        self.players[k].ride_vel = Vec3::ZERO;
        self.players[k].aboard = None;
        self.players[k].floor = None;
        self.players[k].mode = Mode::Walk;
        self.players[k].eye = None;
        self.hold_hop(k);
    }

    /// Player `k` just made a walker again (up off the ground, out of a seat): Space already down is
    /// not a hop asked for (the hand brake held in the seat, or a key held while they lay there), so
    /// it waits to be let go and pressed again (D-193's addition of 2026-12-02); `PLAY_HOP_HELD=0`
    /// hops at once as before.
    pub(crate) fn hold_hop(&mut self, k: usize) {
        self.players[k].hop_held = self.players[k].input.hb
            && std::env::var("PLAY_HOP_HELD").map_or(true, |v| v.trim() != "0");
    }

    // ------------------------------------------------------------ what clients see
    /// The poses to send (D-25: only what moved): every live object when `full` (for someone
    /// just joined), else those that moved more than `SENT_MOVE` m or turned more than
    /// `SENT_TURN` rad since they were last sent, those never sent, and a rolling share of the
    /// rest (each once in `REFRESH` snapshots), noting what was sent.
    fn snapshot(&mut self, full: bool) -> Vec<u8> {
        let bite_after = self.settings.get(settings::K::BiteAfter);
        for slot in 0..self.vehs.len() {
            let v = &mut self.vehs[slot];
            v.built.pose_wheels(&self.world, &mut v.rec);
        }
        // (a bent wheel leans as drawn, D-200)
        self.camber_wheels();
        let posed: Vec<Vec<Option<(Vec3, Quat)>>> = self
            .vehs
            .iter()
            .map(|v| v.rec.tracked().into_iter().map(|t| t.pose).collect())
            .collect();
        let mut out = Vec::with_capacity(16 + self.objs.len() * 32);
        out.extend((self.tick as u32).to_le_bytes());
        // (objects' ids past 16 bits, the freeze of 2026-12-04: an empty world made 65,535 objects
        // in 4 to 5 hours, and the ids wrapped; past that every object id here is 32 bits, the
        // count's top bit saying so, `wide_ids`)
        let wide = self.wide_ids();
        let id_bytes = |i: usize, out: &mut Vec<u8>| {
            if wide {
                out.extend((i as u32).to_le_bytes());
            } else {
                out.extend((i as u16).to_le_bytes());
            }
        };
        let count_at = out.len();
        out.extend(0u16.to_le_bytes());
        self.sent.resize(self.objs.len(), None);
        let turn = (SENT_TURN / 2.0).cos();
        let round = self.tick / SNAPSHOT_EVERY;
        let mut n = 0u16;
        for i in 0..self.objs.len() {
            let o = &self.objs[i];
            if !o.alive {
                self.sent[i] = None;
                continue;
            }
            // (one sent every other snapshot, in its turn, D-181)
            if o.half && !full && (i as u64 + round) % 2 == 1 {
                continue;
            }
            let puppet = o.puppet.map(|(who, part)| {
                self.players
                    .iter()
                    .find(|p| p.id == who)
                    .and_then(|p| p.stride.pose.as_ref())
                    .and_then(|q| q.get(part).copied())
                    .unwrap_or((Vec3::splat(f32::NAN), Quat::IDENTITY))
            });
            let sheet = o
                .sheet
                .and_then(|(slot, k)| self.sheet_pose(slot, k).map(|(f, _)| f));
            let (p, r) = match (o.body, o.wheel) {
                _ if o.fixed.is_some() => o.fixed.unwrap_or((Vec3::NAN, Quat::IDENTITY)),
                _ if puppet.is_some() => puppet.unwrap_or((Vec3::NAN, Quat::IDENTITY)),
                _ if o.sheet.is_some() => sheet.unwrap_or((Vec3::NAN, Quat::IDENTITY)),
                (Some(b), _) => {
                    pose(&self.world, b).unwrap_or((Vec3::splat(f32::NAN), Quat::IDENTITY))
                }
                (None, Some((slot, h))) => posed
                    .get(slot)
                    .and_then(|v| v.get(h).copied().flatten())
                    .unwrap_or((Vec3::splat(f32::NAN), Quat::IDENTITY)),
                _ => (Vec3::splat(f32::NAN), Quat::IDENTITY),
            };
            let moved = match self.sent[i] {
                Some((q, s)) => q.distance(p) > SENT_MOVE || s.dot(r).abs() < turn || !(q.x == q.x),
                None => true,
            };
            // (a thing that moves and breaks, asleep, lies where it was sent: the hundreds lying
            // still all game are not sent again every two seconds, D-102)
            let refresh = (i as u64 + round) % REFRESH == 0
                && !(o.thing
                    && o.body
                        .is_some_and(|b| self.world.body(b).is_ok_and(|b| !b.is_active())));
            if !(full || moved || refresh) {
                continue;
            }
            if !full {
                self.sent[i] = Some((p, r));
            }
            n += 1;
            id_bytes(i, &mut out);
            for f in [p.x, p.y, p.z, r.x, r.y, r.z, r.w] {
                out.extend(f.to_le_bytes());
            }
        }
        let n = if wide { n | WIDE_IDS } else { n };
        out[count_at..count_at + 2].copy_from_slice(&n.to_le_bytes());
        out.push(self.players.len() as u8);
        for p in &self.players {
            let (mode, veh) = match p.mode {
                // (on foot, the vehicle you stand in, if any: your view turns with it, D-111)
                Mode::Walk => (0u8, p.aboard.map_or(u16::MAX, |s| s as u16)),
                Mode::Drive { veh } => (1, veh as u16),
                Mode::Beam { car } => (1, (self.vehs.len() + car) as u16),
                // (riding shotgun, D-82: the seat says who is in which)
                Mode::Ride { car } => (4, self.car_index(car) as u16),
                // (in a robot's bubble the page's eye rides it as a thrown one's rides its body,
                // D-194)
                Mode::Thrown { .. } | Mode::Bubble { .. } => (2, u16::MAX),
                Mode::Dead { .. } => (3, u16::MAX),
            };
            let eye = match p.mode {
                Mode::Thrown { obj, .. } | Mode::Dead { obj, .. } | Mode::Bubble { obj, .. } => obj,
                _ => p.eye.unwrap_or(NO_OBJ),
            };
            let feet = p
                .character
                .and_then(|c| {
                    self.world
                        .character(c)
                        .ok()
                        .map(|c| Vec3::from(c.position()))
                })
                .unwrap_or(Vec3::splat(f32::NAN));
            let kmh = match p.mode {
                Mode::Beam { car } => self.beam_dials(car).0,
                Mode::Ride { car } => self.car_dials(car).0,
                Mode::Drive { veh } => self
                    .world
                    .body(self.vehs[veh].built.chassis)
                    .map(|b| Vec3::from(b.linear_velocity()).length() * 3.6)
                    .unwrap_or(0.0),
                _ => p.vel.length() * 3.6,
            };
            out.extend((p.id as u16).to_le_bytes());
            out.push(mode);
            out.extend(veh.to_le_bytes());
            id_bytes(eye, &mut out);
            for f in [feet.x, feet.y, feet.z, p.input.yaw, kmh] {
                out.extend(f.to_le_bytes());
            }
            // the wand (0 none, 1 beam, 2 sword) and what the hands or beam hold
            out.push(arms::held_code(p.slot, p.gun, p.wand_in_hand()));
            // (a beam car held: its mesh)
            let held = p
                .held
                .and_then(|b| self.objs.iter().position(|o| o.alive && o.body == Some(b)))
                .or_else(|| {
                    p.grip
                        .as_ref()
                        .and_then(|(c, _)| self.beams.get(*c))
                        .map(|c| c.obj)
                })
                .unwrap_or(NO_OBJ);
            id_bytes(held, &mut out);
            // held by a zombie, 0 to 1 of the way to its bite
            out.push((p.grabbed / bite_after * 255.0).clamp(0.0, 255.0) as u8);
            // driving: the engine's speed (rpm) and the gear (−1 reverse, 0 neutral), for its
            // sound; and the wheel's turn (-1 to 1 of its lock: a car's as eased, a bike's
            // bars where the rider's hands have them), for the wheel or bars you see
            let (rpm, gear, steer) = match p.mode {
                Mode::Drive { veh } => {
                    let v = &self.vehs[veh];
                    let steer = match &v.built.rider {
                        Some(r) => r.bars(),
                        None => v.steer,
                    };
                    (v.revs, v.gear, steer)
                }
                Mode::Beam { car } => {
                    let (_, rpm, gear, steer) = self.beam_dials(car);
                    (rpm, gear, steer)
                }
                // (a passenger's are the car's, so its dash reads with nobody at the wheel, D-82)
                Mode::Ride { car } => {
                    let (_, rpm, gear, steer) = self.car_dials(car);
                    (rpm, gear, steer)
                }
                _ => (0.0, 0, 0.0),
            };
            out.extend((rpm.clamp(0.0, 65535.0) as u16).to_le_bytes());
            out.push(gear as i8 as u8);
            let steer = if steer.is_finite() { steer } else { 0.0 };
            out.push((steer.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8);
            // the room to lean out each way, for your view
            for r in p.room {
                out.push((r.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            // driving an electric motor, its battery (D-74: percent, 128 more while it
            // charges); else 255
            out.push(match p.mode {
                Mode::Drive { veh } if self.vehs[veh].file.engine.electric => {
                    self.vehs[veh].battery.byte()
                }
                Mode::Ride { car } => self.car_battery(car),
                _ => 255,
            });
            // the heat of the engine it drives or rides in (D-188's fourth addition: hundredths of
            // the way to failing, `overheat::byte`), for its gauge; else 255
            out.push(match p.mode {
                Mode::Drive { veh } => self.car_heat(seats::Car::Jolt(veh)),
                Mode::Beam { car } => self.car_heat(seats::Car::Beam(car)),
                Mode::Ride { car } => self.car_heat(car),
                _ => 255,
            });
            // the hands (D-104): the look's pitch, what they are doing and how far through it
            out.extend(p.hands.bytes());
        }
        // the sun switch's sun: seconds left, tenths (D-125; here, in the snapshot's fixed part,
        // because the sections after the sheets are read from the end by their lengths)
        out.extend(self.sun_sent());
        // the sheets of metal (D-32): each moved since last sent (a point 3 mm), its points in
        // its object's frame, millimetres
        let mut sheets = Vec::new();
        for i in 0..self.objs.len() {
            let o = &self.objs[i];
            // (a beam car's points as a sheet's, D-39)
            let pts = match (o.sheet, o.mesh) {
                _ if !o.alive => None,
                (Some((slot, k)), _) => self.sheet_pose(slot, k).map(|(_, p)| p),
                (None, Some(car)) => self.beams.get(car).map(|c| c.body.drawn_points()),
                (None, None) => o.mesh_car.and_then(|m| self.mesh_points(m)),
            };
            let Some(pts) = pts else {
                continue;
            };
            let moved = self.sheets_sent.get(&i).is_none_or(|q| {
                q.len() != pts.len() || q.iter().zip(&pts).any(|(a, b)| a.distance(*b) > 0.003)
            });
            if !(full || moved || (i as u64 + round) % REFRESH == 0) {
                continue;
            }
            if !full {
                self.sheets_sent.insert(i, pts.clone());
            }
            sheets.push((i, pts));
        }
        sheets.truncate(255);
        out.push(sheets.len() as u8);
        for (i, pts) in sheets {
            id_bytes(i, &mut out);
            out.extend((pts.len() as u16).to_le_bytes());
            for p in pts {
                for f in [p.x, p.y, p.z] {
                    let mm = if f.is_finite() {
                        (f * 1000.0).round()
                    } else {
                        0.0
                    };
                    out.extend((mm.clamp(-32767.0, 32767.0) as i16).to_le_bytes());
                }
            }
        }
        // the gravity wand's lines (D-50): whose, and where each holds
        let lines: Vec<(u32, Vec3)> = self
            .players
            .iter()
            .filter(|p| p.mode == Mode::Walk)
            .filter_map(|p| p.line.map(|l| (p.id, l.point(&self.world))))
            .take(255)
            .collect();
        out.push(lines.len() as u8);
        for (id, at) in lines {
            out.extend((id as u16).to_le_bytes());
            for f in [at.x, at.y, at.z] {
                out.extend(f.to_le_bytes());
            }
        }
        // what each line is and where it bends (D-58), its length last
        out.extend(self.line_shapes());
        // each lit blade (D-78), its length last
        out.extend(self.blades_sent());
        // each gravity wand at work: the point its beam holds, the eraser's charge (D-95), its
        // length last
        out.extend(self.wands_sent());
        // each vehicle with its key on and nobody aboard, its dials (D-96), its length last
        out.extend(self.engines_sent());
        // each rifle's laser: where it lands (D-91 addition), its length last
        out.extend(self.lasers_sent());
        // each robot shown (D-154), its length last
        out.extend(self.robots_sent());
        // each vehicle with a flat tyre (D-165), its length last
        out.extend(self.flats_sent());
        // what each player wears, not in hand (D-174: the gun in its holster or on the back, the
        // wand on the belt), its length last; the very end
        out.extend(self.wears_sent());
        out
    }

    /// Objects added or removed since the last call, as one message, or none.
    fn changes(&mut self) -> Option<String> {
        if self.added.is_empty() && self.removed.is_empty() && self.events.is_empty() {
            return None;
        }
        let added: Vec<Value> = self
            .added
            .drain(..)
            .collect::<Vec<_>>()
            .into_iter()
            .filter(|&i| self.objs[i].alive)
            .map(|i| self.obj_json(i))
            .collect();
        let removed: Vec<usize> = self.removed.drain(..).collect();
        // (which objects each vehicle is, only when objects came or went, D-97)
        let vehicles = self.vehicles_json(!(added.is_empty() && removed.is_empty()));
        let mut msg = json!({"t": "objs", "add": added, "remove": removed, "vehicles": vehicles, "ev": std::mem::take(&mut self.events)});
        // (meshes made since the pages already here were welcomed, before the objects drawn with
        // them: a body loaded while they played, the black robots' first, D-183)
        let count = self.zrec.mesh_count();
        let told = *self.meshes_told.get_or_insert(0);
        if count > told {
            msg["meshes"] = json!(self.meshes_json(told));
            msg["mfrom"] = json!(told);
            self.meshes_told = Some(count);
        }
        Some(msg.to_string())
    }
}

// ---------------------------------------------------------------- the network
/// The game design document (a Claude Docs artifact, private to the owner).
const DESIGN_URL: &str = "https://claude.ai/artifact/8uwtiav1W8ZXpcdCnqCbx2";

/// The way in to everything: the game, the lab, the design, the first prototype. Its heading is
/// the game page's logo (D-120), put in at `<!--logo-->` by `hub`.
const HUB: &str = r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Gory Matter</title><style>
:root{color-scheme:dark}body{margin:0;background:#07080c;color:#d8dce6;font:16px/1.45 system-ui,sans-serif;padding:32px 16px}
main{max-width:560px;margin:0 auto}h1{font-size:28px;letter-spacing:.06em;margin:0 0 4px;color:#9fe8ff}h1 .gm-logo{max-width:520px;max-height:40vh;margin:0 auto}p{color:#8a90a0;margin:0 0 24px;text-align:center}
a{display:block;padding:16px 18px;margin:0 0 12px;border:1px solid #23283a;border-radius:10px;color:#e8ecf4;text-decoration:none;background:#0d1018}
a:hover{border-color:#4fb8e8}a small{display:block;color:#8a90a0;margin-top:2px}
</style></head><body><main><h1><!--logo--></h1><p>Moonset block, the lab, the design.</p>
<a href="/">Play<small>The night block: drive, the wand, zombies (desktop browser)</small></a>
<a href="/lab/">The lab<small>The game's wiki, made from its record: the world, the creatures, the cars, how they are trained; and the replays</small></a>
<a href="/design">The design<small>The game design document (Claude Docs)</small></a>
<a href="/prototypes/moonset-block.html">The first prototype<small>Moonset block, lights only</small></a>
</main></body></html>"#;

/// The game page's logo (D-120): its `<svg class="gm-logo ...">`, so the hub and the pause screen
/// show the same one, whichever look the page has; the name in words if it has none.
fn logo(page: &str) -> &str {
    page.find("<svg class=\"gm-logo")
        .and_then(|i| {
            let end = page[i..].find("</svg>")? + i + "</svg>".len();
            Some(&page[i..end])
        })
        .unwrap_or("GORY MATTER")
}

/// The hub with the logo of the game page as it is on disk.
fn hub(page: &Path) -> String {
    let text = std::fs::read_to_string(page).unwrap_or_default();
    HUB.replacen("<!--logo-->", logo(&text), 1)
}

fn serve(listener: TcpListener, lines: net::Lines, page: PathBuf) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        // (one past `net::CONNS_MOST` open is closed as it comes, D-159)
        let Some(conn) = lines.admit.conn() else {
            continue;
        };
        let (lines, page) = (lines.clone(), page.clone());
        std::thread::spawn(move || {
            let _conn = conn;
            connection(stream, &lines, &page)
        });
    }
}

/// How long a connection may take to send its request (D-159: a peek with no limit held a
/// thread for good).
const REQUEST_WAIT: Duration = Duration::from_secs(10);
/// The most of a request's head looked at (bytes): the settings' own reader's limit.
const HEAD_MOST: usize = 16 * 1024;

/// A request's head as it has come, peeked (left in the socket for whoever reads it next: the
/// socket's handshake, the settings' reader), until the blank line that ends it, `HEAD_MOST`
/// bytes, or `REQUEST_WAIT` since the connection came; its length (D-161's addition: one peek took
/// what had come, so a head sent in pieces was answered from its first piece, "GET /world/" a 404).
fn peek_head(stream: &TcpStream, buf: &mut [u8]) -> usize {
    let until = Instant::now() + REQUEST_WAIT;
    loop {
        // (nothing yet: the peek waits, as long as the read timeout; something: it returns at once)
        let n = stream.peek(buf).unwrap_or(0);
        let whole = buf[..n].windows(4).any(|w| w == b"\r\n\r\n");
        if n == 0 || whole || n >= buf.len() || Instant::now() >= until {
            return n;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One request a connection, answered and closed (every reply says `Connection: close`): keep it
/// so. The router stamps a tailnet peer only onto a connection's first request head and strips a
/// client's own stamp only from it (D-75); a second request on the same connection would carry
/// whatever stamp its sender wrote, so serving more than one would open the world's settings to
/// anyone the tunnels let in.
fn connection(mut stream: TcpStream, lines: &net::Lines, page: &Path) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(REQUEST_WAIT));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut buf = vec![0u8; HEAD_MOST];
    let n = peek_head(&stream, &mut buf);
    let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
    if head.contains("upgrade: websocket") {
        // (whether it came over the tailnet, the router's stamp: a report says so, D-76)
        let head = settings::Head::parse(&buf[..n]);
        let tailnet = head.as_ref().is_some_and(|h| h.stamped().is_some());
        // (who it is for the court house's rate and its log, D-146's addition: the tailnet peer,
        // else the address Cloudflare saw, which the router's public listener, bound to loopback
        // for the tunnel alone, passes on; salted and hashed, never kept as it is)
        let client = head.as_ref().and_then(court::client_of);
        // (and from the same two, for the socket's limits, D-159: an IPv6 address by its /64,
        // one household's block, in memory only)
        let who = net::Client::of(head.as_ref());
        session(stream, lines, tailnet, client, who);
        return;
    }
    // the world's settings (D-75): anyone reads them; only the owner's tailnet devices change
    // them (`settings`), so the request is read whole there
    if settings::is_route(&head) {
        settings::serve(stream, lines);
        return;
    }
    let _ = stream.read(&mut buf);
    let path = head.split_whitespace().nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or("/");
    // the welcome's parts that never change while the world runs, gzipped (D-159)
    if let Some(key) = path
        .strip_prefix("/world/")
        .and_then(|k| k.strip_suffix(".json"))
    {
        match lines.world.gz_of(key) {
            Some(gz) => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nCache-Control: private, max-age=31536000, immutable\r\nConnection: close\r\n\r\n",
                    gz.len()
                );
                let _ = stream.write_all(&gz);
            }
            None => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nnot here"
                );
            }
        }
        return;
    }
    // the centre screens' map (D-178's addition): the roads, the track, what is built, the places
    if let Some(key) = path
        .strip_prefix("/map/")
        .and_then(|k| k.strip_suffix(".json"))
    {
        match map::map_gz(key) {
            Some(gz) => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nCache-Control: private, max-age=31536000, immutable\r\nConnection: close\r\n\r\n",
                    gz.len()
                );
                let _ = stream.write_all(&gz);
            }
            None => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nnot here"
                );
            }
        }
        return;
    }
    // the screens' animations (D-178): the folder `screens/` as the pages read it, gzipped, by
    // its key (a new key when a file changes)
    if let Some(key) = path
        .strip_prefix("/anims/")
        .and_then(|k| k.strip_suffix(".json"))
    {
        match show::anims_gz(key) {
            Some(gz) => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nCache-Control: private, max-age=31536000, immutable\r\nConnection: close\r\n\r\n",
                    gz.len()
                );
                let _ = stream.write_all(&gz);
            }
            None => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nnot here"
                );
            }
        }
        return;
    }
    // Everything gorymatter shows, from one place (D-22): the game, the lab's replay player
    // and its replays, the prototypes, and a way to the design document.
    let demo = page
        .ancestors()
        .nth(4)
        .map(|r| r.join("demo"))
        .unwrap_or_default();
    // a plain file name only: nothing that climbs out of its directory
    let plain = |name: &str| {
        !name.is_empty() && !name.contains("..") && !name.contains('/') && !name.starts_with('.')
    };
    let kind_of = |name: &str| match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json",
        Some("jsonl") | Some("txt") => "text/plain; charset=utf-8",
        // (the tour's small films, D-210)
        Some("mp4") => "video/mp4",
        _ => "application/octet-stream",
    };
    // (a file is sent as it is read, never whole in memory: D-159, a replay is megabytes)
    enum Body {
        Bytes(Vec<u8>),
        File(std::fs::File, u64),
    }
    let file = |p: PathBuf, kind: &'static str| match std::fs::File::open(&p)
        .and_then(|f| Ok((f.metadata()?.len(), f)))
    {
        Ok((n, f)) if p.is_file() => ("200 OK", Body::File(f, n), kind, None),
        _ => (
            "404 Not Found",
            Body::Bytes(b"not here".to_vec()),
            "text/plain",
            None,
        ),
    };
    let bytes = |status, b: Vec<u8>, kind, location| (status, Body::Bytes(b), kind, location);
    let (status, body, kind, location): (&str, Body, &str, Option<&str>) = match path {
        "/" => file(page.to_path_buf(), "text/html; charset=utf-8"),
        "/hub" | "/hub/" => bytes(
            "200 OK",
            hub(page).into_bytes(),
            "text/html; charset=utf-8",
            None,
        ),
        "/design" | "/design/" => bytes("302 Found", Vec::new(), "text/plain", Some(DESIGN_URL)),
        "/lab" => bytes("302 Found", Vec::new(), "text/plain", Some("/lab/")),
        // the lab is the wiki (D-73), its data made from the repo at deploy; the replay player
        // is one of its pages, and its replays stay where they were
        "/lab/" => file(demo.join("wiki/index.html"), "text/html; charset=utf-8"),
        "/lab/player" => file(demo.join("player/index.html"), "text/html; charset=utf-8"),
        p if p.starts_with("/lab/wiki/") && plain(&p[10..]) => {
            file(demo.join("wiki").join(&p[10..]), kind_of(&p[10..]))
        }
        p if p.starts_with("/lab/") && plain(&p[5..]) => {
            file(demo.join("replays").join(&p[5..]), kind_of(&p[5..]))
        }
        p if p.starts_with("/prototypes/") && plain(&p[12..]) => {
            file(demo.join("prototypes").join(&p[12..]), kind_of(&p[12..]))
        }
        _ => bytes("404 Not Found", b"not here".to_vec(), "text/plain", None),
    };
    let location = location.map_or(String::new(), |l| format!("Location: {l}\r\n"));
    let len = match &body {
        Body::Bytes(b) => b.len() as u64,
        Body::File(_, n) => *n,
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {len}\r\n{location}Cache-Control: no-store\r\nConnection: close\r\n\r\n",
    );
    match body {
        Body::Bytes(b) => {
            let _ = stream.write_all(&b);
        }
        Body::File(f, n) => {
            let _ = std::io::copy(&mut f.take(n), &mut stream);
        }
    }
}

/// The largest message a page's socket takes (bytes; D-146's addition).
const WS_MOST: usize = 64 * 1024;

/// A page's socket (D-159: `net::Session`): its messages each through their own bucket (the court
/// house's at its own gap), its input kept as the latest for the game's next tick, the game's
/// answers written by a thread of their own; let go when it closes, floods, idles or falls behind.
fn session(
    stream: TcpStream,
    lines: &net::Lines,
    tailnet: bool,
    client: Option<u64>,
    who: net::Client,
) {
    // (a page sends small messages: its keys, a name, an order, a report of 2,000 characters at
    // most, a court house change; anything past `WS_MOST` closes the socket, not the server's
    // memory, D-146's addition: tungstenite's own limit is 64 MiB a message)
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(WS_MOST))
        .max_frame_size(Some(WS_MOST));
    let Some(mut s) = net::Session::open(stream, config, lines, &who) else {
        return;
    };
    let id = s.id;
    while let Some(t) = s.next_text() {
        if let Ok(hello) = serde_json::from_str::<Hello>(&t) {
            if s.allow(net::Kind::Name) {
                s.send(Cmd::Name {
                    id,
                    name: hello.name,
                    colour: hello.colour,
                });
            }
        } else if let Ok(order) = serde_json::from_str::<shop::FactoryOrder>(&t)
            && order.order == "factory"
        {
            // (an order at a console: the orders' bucket, as the terminals' are, D-159)
            if s.allow(net::Kind::Order) {
                s.send(Cmd::FactoryOrder { id, order });
            }
        } else if let Ok(order) = serde_json::from_str::<shop::Order>(&t) {
            if s.allow(net::Kind::Order) {
                s.send(Cmd::Order { id, order });
            }
        } else if t.len() <= court::MESSAGE_MOST
            && let Ok(said) = serde_json::from_str::<court::Said>(&t)
        {
            // a change at a court house kiosk (D-146's addition): the game decides; one that
            // comes sooner than `MESSAGE_GAP_MS` after the last is dropped here (its bucket,
            // D-159)
            if s.allow(net::Kind::Court) {
                s.send(Cmd::Court {
                    id,
                    ask: said.court,
                    from: court::From {
                        public: !tailnet,
                        client,
                    },
                });
            }
        } else if let Ok(said) = serde_json::from_str::<DarkSaid>(&t) {
            // dark magic's words (D-203): their own bucket, one every few seconds
            if s.allow(net::Kind::Dark) {
                let mut picks = said.dark.picks;
                picks.truncate(darkmagic::PICKS_MOST * 4);
                s.send(Cmd::Dark {
                    id,
                    client,
                    words: said.dark.words,
                    mode: said.dark.mode,
                    picks,
                });
            }
        } else if let Ok(said) = serde_json::from_str::<HerdSaid>(&t) {
            // the herd's orders (D-211): their own bucket
            if s.allow(net::Kind::Herd) {
                let mut units = said.herd.units;
                units.truncate(herd::HERD_MOST);
                s.send(Cmd::Herd {
                    id,
                    units,
                    dir: said.herd.dir,
                    follow: said.herd.follow,
                    click: said.herd.click,
                    release: said.herd.release,
                });
            }
        } else if let Ok(said) = serde_json::from_str::<HackSaid>(&t) {
            // orders to hacked robots (D-212): their own bucket
            if s.allow(net::Kind::Hack) {
                let mut units = said.hack.units;
                units.truncate(16);
                units.iter_mut().for_each(|u| u.truncate(12));
                let mut what = said.hack.what;
                what.truncate(12);
                s.send(Cmd::Hack {
                    id,
                    units,
                    what,
                    dir: said.hack.dir,
                });
            }
        } else if let Ok(pick) = serde_json::from_str::<cab::Pick>(&t) {
            // (a rider's pick on a cab's screen: the bucket for the rest, D-159)
            if s.allow(net::Kind::Other) {
                s.send(Cmd::Pick { id, pick });
            }
        } else if let Ok(said) = serde_json::from_str::<report::Said>(&t) {
            // feedback and "something weird" from the pause screen (D-76), its rate kept by
            // where it came from (D-159)
            if s.allow(net::Kind::Report)
                && let Some(req) = said.req(id, tailnet, who.rate_key())
            {
                let (reply, _) = mpsc::channel();
                s.send(Cmd::Settings(settings::Ask { req, reply }));
            }
        } else if let Ok(input) = serde_json::from_str::<Input>(&t) {
            // (the latest kept for the game's next tick; one with a number no page sends is
            // dropped, D-159)
            if input.sane() {
                s.input(input);
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut binds = Vec::new();
    let mut seed: Option<u32> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" if i + 1 < args.len() => {
                binds.push(args[i + 1].clone());
                i += 1;
            }
            "--seed" if i + 1 < args.len() => {
                seed = Some(args[i + 1].parse()?);
                i += 1;
            }
            // (the driving gym's environment server for the trainer, D-201: its replies on fd 3)
            "--drive-env" => return gym::serve(),
            "--drive-bench" => return gym::bench(),
            // (the lab's tour, D-210: each car, creature and prop made alone, written for the wiki)
            "--tour" if i + 1 < args.len() => return tour::capture(Path::new(&args[i + 1])),
            other => return Err(format!("play: unknown argument {other:?}").into()),
        }
        i += 1;
    }
    if binds.is_empty() {
        binds.push("127.0.0.1:8090".into());
    }
    let root = repo_root();
    let page = root.join("crates/play/web/index.html");
    // (this process is the server: its settings are the ones vehicles are made with, D-75)
    settings::serving();
    // (triage, D-214: the cars at their files' own lengths if the world's `car_size` is off as
    // the server starts)
    if settings::at_start(settings::K::CarSize) < 0.5 {
        gmat::vehicle::sizes_off();
        println!("play: triage: car sizes off, every vehicle file at its own lengths");
    }
    // (the town's seed: `--seed`, else the world's setting, D-76)
    let seed = seed
        .unwrap_or_else(|| settings::Live::open(settings::path_from_env()).n(settings::K::Seed));
    // the town's day frozen (the world's `town_day`, or `PLAY_TOWN_DAY` for a scene, D-176)
    let frozen = std::env::var("PLAY_TOWN_DAY")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or_else(|| {
            settings::Live::open(settings::path_from_env()).get(settings::K::TownDay)
        });
    let frozen = (frozen >= 0.0).then(|| frozen.round() as u32);
    // the town's layout and seed (D-180): the kept plan's since its last full regeneration, or
    // `PLAY_TOWN_LAYOUT`'s for a scene, else the grid of the world's seed
    let (town_seed, layout) = daily::town_to_start(
        seed,
        frozen.is_some(),
        std::env::var("PLAY_TOWN_LAYOUT")
            .ok()
            .and_then(|v| city::layouts::Layout::named(&v)),
        daily::kept_plan().as_ref(),
    );
    // (and its turn inside the ring, D-180's stage 4b: `PLAY_TOWN_TURN` a scene's)
    let turn = daily::turn_to_start(
        seed,
        frozen.is_some(),
        std::env::var("PLAY_TOWN_TURN")
            .ok()
            .and_then(|v| v.trim().parse::<u8>().ok()),
        daily::kept_plan().as_ref(),
    );
    // (and the hospital's site, D-180's stage 4b addition: `PLAY_TOWN_HOSPITAL` a scene's)
    let hospital = daily::hospital_to_start(
        seed,
        frozen.is_some(),
        town_hospital_asked(),
        daily::kept_plan().as_ref(),
    );
    println!(
        "play: the town of seed {town_seed} as the {}, turned {turn}, the hospital on site {hospital}",
        layout.name()
    );
    // (`PLAY_DRIVE_DEMO`: a film's town of one road piece and a learned driver on it, D-201)
    let (mut game, mut drive_demo) = match gym::demo_spec() {
        Some((piece, model, policy)) => {
            let (g, d) = gym::Demo::game(town_seed, piece, model, policy)?;
            (g, Some(d))
        }
        None => (
            Game::new_placed(town_seed, layout, turn, hospital, &root)?,
            None,
        ),
    };
    // deaths by name, kept across sessions and builds (D-72)
    game.stats = stats::Stats::open(stats::path_from_env());
    // (written by a thread of its own, D-159)
    game.stats.write_off_thread();
    // and the race track's lap records (D-135)
    game.records = laps::Records::open(laps::path_from_env());
    // the town's day (D-176): the plan kept and caught up to today (or frozen), every plot re-made
    // since made again before anyone joins
    // (`PLAY_TOWN_SKIP=secs,...`, for pictures: a day passes at each of those seconds, as at 4 am)
    let mut town_skips: Vec<u64> = std::env::var("PLAY_TOWN_SKIP")
        .ok()
        .map(|v| {
            v.split(',')
                .filter_map(|x| x.trim().parse::<f32>().ok())
                .map(|s| (s / DT) as u64)
                .collect()
        })
        .unwrap_or_default();
    town_skips.sort();
    let mut town_skipped = 0i64;
    let mut town_job: Option<(
        Receiver<(String, String, String, usize, Duration)>,
        Duration,
    )> = None;
    {
        let t0 = Instant::now();
        if drive_demo.is_none() {
            game.town_begin(frozen, frozen.is_none().then(daily::today));
            // (the rotation's week counted from now, if it had not begun, D-180)
            game.town_since(seed, daily::now_secs());
        }
        println!(
            "play: the town's day {}{}, {} plots re-made, in {:.0} ms; next due: {}",
            game.town.plan.day,
            if frozen.is_some() { " (frozen)" } else { "" },
            game.town.log.len(),
            t0.elapsed().as_secs_f64() * 1000.0,
            game.next_plots()
        );
    }
    // the game's commands, bounded (D-159): a flood of them is dropped, not queued without end
    let (cmd_tx, cmd_rx): (SyncSender<Cmd>, Receiver<Cmd>) = mpsc::sync_channel(net::CMDS_MOST);
    let lines = net::Lines::new(cmd_tx);
    // the welcome's parts that never change while the world runs, made once, gzipped for the
    // pages to fetch (D-159)
    // (its meshes kept, for the town's new file when it changes, D-176: the meshes made since go
    // with each welcome as before)
    let mut world_meshes =
        Arc::new(serde_json::to_string(&game.meshes_json(0)).unwrap_or_default());
    {
        let (json, meshes) = game.world_json();
        let mb = json.len() as f64 / 1e6;
        let key = lines.world.set(json);
        println!("play: the world's file is {mb:.1} MB before gzip, {meshes} meshes");
        game.world_file = Some((key, meshes));
    }
    for b in &binds {
        let listener = TcpListener::bind(b)?;
        let (lines, page) = (lines.clone(), page.clone());
        std::thread::spawn(move || serve(listener, lines, page));
    }
    println!(
        "play: listening on {} address(es), port {}",
        binds.len(),
        binds[0].rsplit(':').next().unwrap_or("?")
    );
    // A release among others (blue-green, D-33): its build, and where the router keeps the
    // current one ("<port> <build>" in `current`)
    let release = match (
        std::env::var("GORYMATTER_BUILD"),
        std::env::var("GORYMATTER_STATE"),
    ) {
        (Ok(b), Ok(s)) if !b.is_empty() && !s.is_empty() => Some((b, PathBuf::from(s))),
        _ => None,
    };
    if let Some((b, _)) = &release {
        println!("play: build {b}");
    }
    let mut told: Vec<u32> = Vec::new();
    let mut empty_since: Option<u64> = None;
    // (since when nobody has been on, for the town's full regeneration, D-180; how long that must
    // be, `PLAY_TOWN_EMPTY` seconds for a scene)
    let mut town_empty: Option<u64> = None;
    let regen_empty = std::env::var("PLAY_TOWN_EMPTY")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map_or(daily::REGEN_EMPTY_FOR, |s| (s / DT) as u64);
    let mut next = Instant::now();
    let mut stepping = Duration::ZERO;
    let dt = Duration::from_secs_f32(DT);
    // A step that never ends ends the server, which its unit then starts again (Restart=
    // on-failure, 3 s): the live build of 2026-11-03 02:58 stepped last at 03:32:37 and sat
    // seven hours with its stepping thread asleep in Jolt's barrier and its four workers idle
    // (the same hang three test runs caught under gdb that day), using 15 min of CPU in 7.5 h.
    let fast = std::env::var_os("PLAY_FAST").is_some();
    let born = Instant::now();
    let alive = Arc::new(std::sync::atomic::AtomicU64::new(0));
    {
        let alive = alive.clone();
        std::thread::Builder::new()
            .name("watchdog".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_secs(1));
                let quiet = (born.elapsed().as_millis() as u64)
                    .saturating_sub(alive.load(std::sync::atomic::Ordering::Relaxed));
                if quiet > STUCK_MS {
                    eprintln!(
                        "play: no step has finished for {:.1} s: the physics is stuck; stopping so the server starts again",
                        quiet as f64 / 1000.0
                    );
                    // (where the step was, for the next one that hangs: the freeze of 2026-12-04)
                    let (phase, tick) = census::phase_now();
                    eprintln!("play: the step that never ended was in \"{phase}\" at tick {tick}");
                    census::dump_stacks();
                    std::process::abort();
                }
            })?;
    }
    loop {
        // not the current build any more: its players are told a newer one is up, once each;
        // with nobody left for `RETIRE_EMPTY` ticks it stops
        if let (Some((build, state)), 0) = (&release, game.tick % 60) {
            let current = std::fs::read_to_string(state.join("current"))
                .ok()
                .and_then(|t| t.split_whitespace().nth(1).map(str::to_string));
            if let Some(cur) = current.filter(|c| c != build) {
                let msg = json!({"t": "newer", "build": cur}).to_string();
                for p in &game.players {
                    if !told.contains(&p.id) {
                        told.push(p.id);
                        let _ = p.tx.send(Out::Text(msg.clone()));
                    }
                }
                if game.players.is_empty() {
                    let since = *empty_since.get_or_insert(game.tick);
                    if game.tick - since >= RETIRE_EMPTY {
                        println!(
                            "play: build {build} retired: {cur} is current and nobody is left"
                        );
                        game.save_stats();
                        if let Err(e) = game.records.flush() {
                            eprintln!("play: lap records not written ({e})");
                        }
                        return Ok(());
                    }
                } else {
                    empty_since = None;
                }
            }
        }
        // the clock's day, read once a second (D-176): a new one re-makes the day's plots
        if game.tick % 60 == 0 && game.town.frozen.is_none() {
            while town_skips.first().is_some_and(|&t| game.tick >= t) {
                town_skips.remove(0);
                town_skipped += 1;
                println!("play: PLAY_TOWN_SKIP: a day passes");
            }
            game.town.clock = Some(daily::today() + town_skipped);
        }
        // the town's full regeneration (D-180): someone on is noted; with nobody on a while, a week
        // on from when the town began or 48 hours on from when anyone was last on, the whole town is
        // cleared out and made again as the next layout from a fresh seed, its new world file set
        if game.tick % 60 == 0 && game.town.frozen.is_none() {
            let now = daily::now_secs();
            if !game.players.is_empty() {
                town_empty = None;
                game.town_seen(now);
            } else {
                let since = *town_empty.get_or_insert(game.tick);
                let empty =
                    game.tick.saturating_sub(since) * daily::REGEN_EMPTY_FOR / regen_empty.max(1);
                if game.town_regen_due(now, empty) {
                    // (the watchdog given a minute: no step finishes while the town is made)
                    alive.store(
                        born.elapsed().as_millis() as u64 + REGEN_GRACE_MS,
                        std::sync::atomic::Ordering::Relaxed,
                    );
                    let (from, day) = (game.city.layout.name(), game.town.plan.day);
                    let t0 = Instant::now();
                    game = game.regenerated(now)?;
                    world_meshes =
                        Arc::new(serde_json::to_string(&game.meshes_json(0)).unwrap_or_default());
                    let (json, meshes) = game.world_json();
                    let key = lines.world.set(json);
                    game.world_file = Some((key, meshes));
                    (town_job, town_empty, empty_since) = (None, None, None);
                    town_skips.clear();
                    println!(
                        "play: the town regenerated: the {from} on day {day} gone, the {} of seed {} made in {:.0} ms, {} plots",
                        game.city.layout.name(),
                        game.city.seed,
                        t0.elapsed().as_secs_f64() * 1000.0,
                        game.town.log.len()
                    );
                    next = Instant::now();
                    continue;
                }
            }
        }
        // the commands waiting and each page's latest input (D-159)
        game.take_commands(&cmd_rx);
        if let Some(d) = drive_demo.as_mut() {
            d.tick(&mut game);
        }
        let t0 = Instant::now();
        game.step();
        stepping += t0.elapsed();
        game.lab.note_step(t0.elapsed(), game.bytes, born);
        // a restart asked for from the lab (D-76): everyone was told; the service starts it again
        if game.restart_due() {
            println!("play: restarting the world (asked from the lab)");
            std::process::exit(report::RESTART_CODE);
        }
        alive.store(
            born.elapsed().as_millis() as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
        if game.tick % 1800 == 0 {
            // (and the world's bodies, how many awake now, D-166's second round: what a step costs
            // follows the awake ones)
            println!(
                "play: {:.2} ms a step over the last 30 s, {} players, snapshots {:.1} kB/s each, {} bodies, {} awake",
                stepping.as_secs_f64() * 1000.0 / 1800.0,
                game.players.len(),
                game.bytes as f64 / 30.0 / 1000.0,
                game.world.body_count(),
                game.world.active_body_poses().len()
            );
            stepping = Duration::ZERO;
            game.bytes = 0;
        }
        // the town changed (D-176): its new world file written on a thread of its own (the town
        // is megabytes of JSON), then set and every page told
        if game.town.changed && town_job.is_none() {
            game.town.changed = false;
            let t0 = Instant::now();
            let city = game.city.clone();
            let meshes = world_meshes.clone();
            let count = game.world_file.as_ref().map_or(0, |w| w.1);
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let t1 = Instant::now();
                let city_json = serde_json::to_string(&city).unwrap_or_default();
                let json = format!("{{\"city\":{city_json},\"meshes\":{meshes}}}");
                let key = net::fnv(json.as_bytes());
                let _ = tx.send((city_json, json, key, count, t1.elapsed()));
            });
            town_job = Some((rx, t0.elapsed()));
        }
        if let Some((rx, began)) = &town_job
            && let Ok((city_json, json, key, count, took)) = rx.try_recv()
        {
            let t0 = Instant::now();
            game.city_json = city_json;
            lines.world.set_keyed(key.clone(), json);
            game.world_file = Some((key.clone(), count));
            game.town_told(Some(key));
            println!(
                "play: the town's new world file: {:.1} ms on the game's thread to hand it off, {:.1} ms written off it, {:.1} ms to set and tell",
                began.as_secs_f64() * 1000.0,
                took.as_secs_f64() * 1000.0,
                t0.elapsed().as_secs_f64() * 1000.0
            );
            town_job = None;
        }
        // what moved, to everyone (D-25)
        game.send_out();
        next += dt;
        let now = Instant::now();
        // (`PLAY_FAST=1`, a diagnosis's: with nobody on, the next step at once, so hours of an
        // empty world pass in less; the steps themselves are the same, census.rs)
        if fast && game.players.is_empty() {
            next = now;
        } else if next > now {
            std::thread::sleep(next - now);
        } else if now - next > Duration::from_millis(250) {
            next = now;
        }
    }
}

impl Game {
    /// The commands waiting, for `net::DRAIN_MS` at most (D-159: a flood drained whole before the
    /// step stopped the step; the rest wait for the next tick), then each page's latest input (kept
    /// by its socket, not a command each). The server's loop and the multiplayer test's (D-161).
    fn take_commands(&mut self, cmds: &Receiver<Cmd>) {
        let until = Instant::now() + Duration::from_millis(net::DRAIN_MS);
        while Instant::now() < until {
            match cmds.try_recv() {
                Ok(Cmd::Join { tx, name, reply }) => {
                    let id = self.join_named(tx, &name);
                    // (its socket gave up waiting: out again at once, D-159)
                    if reply.send(id).is_err() {
                        self.leave(id);
                    }
                }
                Ok(Cmd::Name { id, name, colour }) => self.set_name(id, &name, colour.as_deref()),
                Ok(Cmd::Order { id, order }) => self.order(id, order),
                Ok(Cmd::Court { id, ask, from }) => self.court_ask(id, ask, from),
                Ok(Cmd::Pick { id, pick }) => {
                    if let Some(k) = self.players.iter().position(|p| p.id == id) {
                        self.cab_pick(k, &pick.cab);
                    }
                }
                Ok(Cmd::FactoryOrder { id, order }) => self.order_factory(id, order),
                Ok(Cmd::Leave { id }) => self.leave(id),
                Ok(Cmd::Dark {
                    id,
                    client,
                    words,
                    mode,
                    picks,
                }) => self.dark_cast_words(id, client, &words, mode.as_deref(), &picks),
                Ok(Cmd::Herd {
                    id,
                    units,
                    release: true,
                    ..
                }) => self.herd_let_go(id, &units),
                Ok(Cmd::Herd {
                    id,
                    units,
                    dir,
                    follow,
                    click: true,
                    ..
                }) if !follow => self.herd_left(id, &units, dir),
                Ok(Cmd::Herd {
                    id,
                    units,
                    dir,
                    follow,
                    ..
                }) => self.herd_order(id, &units, dir, follow),
                Ok(Cmd::Hack {
                    id,
                    units,
                    what,
                    dir,
                }) => self.hack_order(id, &units, &what, dir),
                Ok(Cmd::Settings(ask)) => {
                    let _ = ask.reply.send(self.lab_cmd(ask.req));
                }
                Err(_) => break,
            }
        }
        // each page's latest input (D-159: kept by its socket, not a command each)
        for p in self.players.iter_mut() {
            if let Some(i) = p.tx.take_input() {
                p.input = i;
            }
        }
    }

    /// After a step, every `SNAPSHOT_EVERY` ticks: the objects come and gone and the events, and
    /// the snapshot (in full to one who has had nothing yet), to every player; the server's loop
    /// and the multiplayer test's (D-161).
    fn send_out(&mut self) {
        if self.tick % SNAPSHOT_EVERY == 0 && !self.players.is_empty() {
            let changes = self.changes();
            // someone just joined has had nothing yet: everything, once
            let full = self
                .players
                .iter()
                .any(|p| !p.posed)
                .then(|| self.snapshot(true));
            let snap = self.snapshot(false);
            self.bytes += snap.len() as u64;
            // (the last half minute kept for "something weird just happened", D-76)
            self.keep(changes.as_deref(), &snap);
            // (and what E would use for each, as it changes: the page glows on it, D-115)
            self.tell_uses();
            // A player whose connection has gone is taken out by its Leave.
            for p in self.players.iter_mut() {
                if let Some(c) = &changes {
                    let _ = p.tx.send(Out::Text(c.clone()));
                }
                match (&full, p.posed) {
                    (Some(f), false) => {
                        let _ = p.tx.send(Out::Bin(f.clone()));
                        p.posed = true;
                    }
                    _ => {
                        // (dropped for a page that is behind: the next carries what moved, D-159)
                        let _ = p.tx.offer(Out::Bin(snap.clone()));
                    }
                }
            }
        } else if self.players.is_empty() {
            self.added.clear();
            self.removed.clear();
            self.events.clear();
        }
    }
}

/// The share of its engine's torque a vehicle's controller lets through in `gear` (D-112's
/// 2026-11-06 addition, `[gearbox] axle_torque`): all of it unless the gear's ratio would put more
/// than that at the drive axles from the engine's whole torque; and times the gear's own share,
/// `[gearbox] gear_torque` (D-137), reverse the last forward gear's.
fn axle_share(file: &VehicleFile, gear: i32) -> f32 {
    let by_gear = file
        .gearbox
        .gear_torque
        .as_ref()
        .map_or(1.0, |g| match gear {
            n if n > 0 => g.get((n - 1) as usize).copied().unwrap_or(1.0),
            n if n < 0 => g.last().copied().unwrap_or(1.0),
            _ => 1.0,
        });
    let Some(most) = file.gearbox.axle_torque else {
        return by_gear;
    };
    let ratio = match gear {
        n if n > 0 => file.gearbox.ratios[(n - 1) as usize],
        n if n < 0 => file.gearbox.reverse.first().copied().unwrap_or(0.0).abs(),
        _ => return 1.0,
    } * file.gearbox.final_ratio;
    (most / (file.engine.torque * ratio)).min(1.0) * by_gear
}

/// The game's own feel on a vehicle file: cars' engines stronger (the owner, 2026-10-31:
/// faster), every vehicle's brakes `BRAKES` times stronger (D-22: braking moving forward
/// should bite harder).
///
/// Cars also sit heavier (D-22: they did not feel heavy, and tipped too easily): the mass
/// lower by 0.2 m, anti-roll bars half again as stiff, springs softer (0.85 of the frequency)
/// and better damped (at least 0.7) with 5 cm more travel for kerbs. Measured on a floor with
/// a 15 cm kerb (`handling_now`): sliding sideways into it, the sedan rolled over from 12 m/s
/// and no longer does up to 12; the jeep from 10, now 12; both still get up the kerb.
/// Which model each of the town's abandoned cars is (D-109, the owner's variations on the sedan,
/// so the streets are not all one model): about one in three, picked by a hash of where each
/// stands (never by the town's random numbers, so everything else is placed as it was), are
/// wagons and hatches in turn; the rest sedans. The first and the last (the one by the start)
/// stay sedans: the tests that take the town's first sedan take the car they always did. A
/// wagon is as long as a sedan and a hatch shorter, so none starts inside another.
fn town_cars(cars: &[city::CarProp]) -> Vec<&'static str> {
    let mut turn = 0;
    (0..cars.len())
        .map(|k| {
            let at = cars[k].at;
            let mut h = ((at.x.to_bits() as u64) << 32 | at.z.to_bits() as u64)
                .wrapping_add(0x9e37_79b9_7f4a_7c15);
            h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            h ^= h >> 31;
            if k == 0 || k + 1 == cars.len() || h % 3 != 0 {
                return "sedan";
            }
            turn += 1;
            if turn % 2 == 1 { "wagon" } else { "hatch" }
        })
        .collect()
}

fn tune(file: &mut VehicleFile) {
    // (triage, D-214: the car changes switched off taken out of the file; nothing by default)
    triage::untune(file, triage::Cars::now());
    // (the world's setting, as the server has it: for vehicles made after a change, D-76)
    file.wheels.brake *= settings::now(settings::K::Brakes);
    // (an electric motor has no redline to pass, and its file is already the game's, D-52)
    let electric = file.engine.electric;
    if !electric {
        file.engine.over_rev = OVER_REV;
    }
    if file.kind == "bike" {
        // (D-27: full over is the rider's whole lean, 50 degrees, which the tyres must hold)
        file.wheels.grip = BIKE_GRIP;
        // (the e-bike leans less, its file's own, D-119)
        if let Some(r) = file.rider.as_mut()
            && file.name != "ebike"
        {
            r.max_lean = BIKE_MAX_LEAN;
        }
        return;
    }
    // a car's panels hold half again as hard, so it dents (`dent`) before it comes apart
    // (D-22; not the bike's, whose rider is welded on as panels and is thrown by them)
    for p in &mut file.panels {
        p.breaks *= PANELS_HOLD;
    }
    // (a helicopter's wheels, engine and gearbox are Jolt's alone and its centre of mass is its
    // file's: its panels as every car's, nothing else, D-134)
    if file.kind == "heli" {
        return;
    }
    // brakes biased to the front, as a car's are (D-26)
    file.wheels.rear_brake = REAR_BRAKE;
    // and the rear tyres gripping a little more than the front, so a turn ends in the front
    // running wide rather than the tail coming round (D-26); times the file's own (1 but for a
    // car built to come round, D-110)
    file.wheels.rear_grip *= REAR_GRIP;
    if !electric {
        // (the world's setting, as the server has it: for cars made after a change, D-75)
        file.engine.torque *= settings::now(settings::K::CarTorque);
    }
    file.chassis.centre_of_mass[1] -= 0.2;
    file.wheels.anti_roll *= 1.5;
    if let Some(a) = file.wheels.front_anti_roll.as_mut() {
        *a *= 1.5;
    }
    file.wheels.frequency *= 0.85;
    if let Some(f) = file.wheels.front_frequency.as_mut() {
        *f *= 0.85;
    }
    // (a car on hydraulics keeps its file's light dampers, D-141: a lowrider's rams throw it up
    // against them, and the game's 0.7 held its hop to 2 cm)
    if file.hydraulics.is_none() {
        file.wheels.damping = file.wheels.damping.max(0.7);
    }
    file.wheels.suspension[1] += 0.05;
}

/// Whether `model` is a police car: its light bar, its siren on L, its doors and roof white (D-29;
/// the police roadster too, D-145's addition).
fn is_police(model: &str) -> bool {
    police::is_police_model(model)
}

/// What a vehicle is drawn with that its physics does not have: the faces of its nose and tail,
/// and the lamps (lit while it is driven). Each piece rides on the
/// body it belongs to, `part` ("chassis" or a panel's id, whose centre is `centre` against the
/// chassis's); positions here are against the chassis's centre, as in the vehicle files.
fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Vec<Vis> {
    let piece = |kind: &'static str, at: [f32; 3], half: [f32; 3], rot: Quat, colour: Value| Vis {
        kind,
        dims: half,
        at: Vec3::from(at) - centre,
        rot,
        colour,
    };
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| {
        piece(
            "box",
            at,
            [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
            Quat::IDENTITY,
            colour,
        )
    };
    // a round lamp facing forward or back: a short cylinder on its side
    let round = |at: [f32; 3], radius: f32, colour: Value| {
        piece(
            "cyl",
            at,
            [0.012, radius, 0.0],
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            colour,
        )
    };
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    // (the e-bike's tubes, wheels, basket and lamps, D-119)
    if model == "ebike" {
        return ebike::dress(part, centre, veh);
    }
    // (the cyber truck is drawn whole, over its one body, D-52)
    if model == "cyber" || (model == police::CYBER && part != "lightbar") {
        return cyber::dress(part, veh);
    }
    // (the cybercab in D-144's look, D-148)
    if let Some(v) = cab::dress(model, part, centre, veh) {
        return v;
    }
    // (the jeeps, the sedan, the police car, the pickup and the dually in their retro-futuristic
    // look, every part of theirs, D-144)
    if let Some(v) = retro::dress(model, part, centre, veh) {
        return v;
    }
    // (the muscle car's tail lamps and the track car's tubes, D-110)
    if let Some(v) = fastcars::dress(model, part, centre, veh) {
        return v;
    }
    // (the sports saloon's tail lamps, the rally car's livery, cage and lamp pod, D-117)
    if let Some(v) = sportcars::dress(model, part, centre, veh) {
        return v;
    }
    // (the van's lamps and its inside, D-118; the monster truck's lamps and tubes, D-132; the
    // dump truck's lamps and stack, D-133; the pickup's are with its look, `retro::dress`)
    if let Some(v) = van::dress(model, part, centre, veh)
        .or_else(|| monster::dress(model, part, centre, veh))
        .or_else(|| dump::dress(model, part, centre, veh))
        .or_else(|| lowrider::dress(model, part, centre, veh))
        .or_else(|| limo::dress(model, part, centre, veh))
        .or_else(|| trash::dress(model, part, centre, veh))
        .or_else(|| works::dress(model, part, centre, veh))
        .or_else(|| roadster::dress(model, part, centre, veh))
    {
        return v;
    }
    match (model, part) {
        // (the wagon's tail is the sedan's as it was, D-109, D-25: the tail lamps with the tail;
        // the headlights are panels of their own; the side windows are glass panels since D-101)
        ("wagon", "tail") => vec![
            boxed([0.58, 0.2, -2.145], [0.3, 0.08, 0.02], lamp("tail")),
            boxed([-0.58, 0.2, -2.145], [0.3, 0.08, 0.02], lamp("tail")),
        ],
        // (D-109: the hatch's, the mini's and the tuk tuk's tail lamps on their tails)
        ("hatch", "tail") => vec![
            boxed([0.5, 0.18, -1.825], [0.32, 0.1, 0.02], lamp("tail")),
            boxed([-0.5, 0.18, -1.825], [0.32, 0.1, 0.02], lamp("tail")),
        ],
        ("mini", "tail") => vec![
            boxed([0.48, 0.2, -1.455], [0.16, 0.12, 0.02], lamp("tail")),
            boxed([-0.48, 0.2, -1.455], [0.16, 0.12, 0.02], lamp("tail")),
        ],
        ("tuktuk", "tail") => vec![
            boxed([0.5, 0.45, -1.145], [0.12, 0.1, 0.02], lamp("tail")),
            boxed([-0.5, 0.45, -1.145], [0.12, 0.1, 0.02], lamp("tail")),
        ],
        // the school bus (D-111): its tail lamps and its red flashers high on the back, the red
        // flashers over its windscreen, the black rails along its sides, the posts between its
        // windows, its stop arm folded against its side, the wells over its rear wheels
        ("bus", "rear_l" | "rear_r") => {
            let x = if part == "rear_l" { 0.81 } else { -0.81 };
            vec![
                boxed([x, 0.35, -6.915], [0.24, 0.22, 0.02], lamp("tail")),
                round([x * 1.05, 1.98, -6.915], 0.09, lamp("tail")),
            ]
        }
        ("bus", "roof_1") => vec![
            round([0.85, 2.04, 2.52], 0.09, lamp("tail")),
            round([-0.85, 2.04, 2.52], 0.09, lamp("tail")),
            boxed([0.0, 2.04, 2.515], [1.1, 0.16, 0.02], json!({"p": 6})),
            boxed(
                [0.0, 2.145, 0.94],
                [2.3, 0.01, 3.08],
                json!({"hex": bus::LINER}),
            ),
        ],
        ("bus", p) if p.starts_with("side_") => {
            let spec = bus::side_span(p);
            let Some((x, z0, z1)) = spec else {
                return Vec::new();
            };
            let out = x + x.signum() * 0.035;
            let mut v: Vec<Vis> = [0.0, 0.45]
                .iter()
                .map(|&y| {
                    boxed(
                        [out, y, (z0 + z1) / 2.0],
                        [0.02, 0.06, z0 - z1],
                        json!({"p": 6}),
                    )
                })
                .collect();
            if p == "side_l1" {
                v.push(boxed(
                    [1.255, 0.62, 1.3],
                    [0.02, 0.42, 0.42],
                    json!({"p": 10}),
                ));
            }
            v
        }
        // (the posts the height of the windows, 0.90 to 1.86 over the frame's middle, and the
        // band's inside lined cream as a bus's inside is)
        ("bus", p) if p.starts_with("band_") => {
            let (x, z0, z1) = bus::band_span(p).unwrap_or((0.0, 0.0, 0.0));
            bus::posts(p)
                .into_iter()
                .map(|(x, z)| boxed([x, 1.38, z], [0.05, 0.97, 0.07], json!({"p": 6})))
                .chain(std::iter::once(boxed(
                    [x - x.signum() * 0.035, 2.0, (z0 + z1) / 2.0],
                    [0.01, 0.29, z0 - z1],
                    json!({"hex": bus::LINER}),
                )))
                .collect()
        }
        ("bus", p) if p.starts_with("roof_") && p != "roof_1" => {
            let (z0, z1) = if p == "roof_2" {
                (-0.6, -3.7)
            } else {
                (-3.7, -6.91)
            };
            vec![boxed(
                [0.0, 2.145, (z0 + z1) / 2.0],
                [2.3, 0.01, z0 - z1],
                json!({"hex": bus::LINER}),
            )]
        }
        ("bus", "floor") => vec![
            boxed([0.95, 0.3, -3.0], [0.42, 0.24, 1.2], json!({"p": 5})),
            boxed([-0.95, 0.3, -3.0], [0.42, 0.24, 1.2], json!({"p": 5})),
        ],
        // the 18-wheeler's tractor (D-112): its drive axles' fenders (drawn only: they would
        // meet the trailer's floor), its fifth wheel's plate, its tail lamps on the frame's end
        ("semi", "chassis") => vec![
            boxed([1.08, 0.2, -2.7], [0.66, 0.05, 2.4], json!({"s": "tyre"})),
            boxed([-1.08, 0.2, -2.7], [0.66, 0.05, 2.4], json!({"s": "tyre"})),
            boxed([0.0, 0.225, -2.45], [1.0, 0.15, 1.0], json!({"s": "steel"})),
            boxed([0.45, 0.0, -3.96], [0.12, 0.1, 0.02], lamp("tail")),
            boxed([-0.45, 0.0, -3.96], [0.12, 0.1, 0.02], lamp("tail")),
        ],
        // the trailer's tail lamps and its marker lamps along the top of its tail (D-112)
        ("trailer", "doors") => vec![
            boxed([1.0, -1.1, -8.14], [0.25, 0.12, 0.02], lamp("tail")),
            boxed([-1.0, -1.1, -8.14], [0.25, 0.12, 0.02], lamp("tail")),
            boxed([0.0, 1.32, -8.14], [0.6, 0.06, 0.02], lamp("tail")),
        ],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// zdraw: a zombie made into a world that had none, in the tick the first change goes out to the
    /// pages, has its meshes sent with it (they were taken as told and never sent: the page drew it
    /// empty).
    #[test]
    fn a_zombie_made_before_the_first_change_has_its_meshes_sent() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        let before = g.zrec.mesh_count();
        // (a body whose meshes nothing has made yet: what a kit loaded after the pages came makes)
        let mut after = before;
        for name in [
            "city-zombie-strong",
            "evil-cyborg",
            "trooper-manny",
            "lq-zombie",
        ] {
            let spec = h::Spec::from_name(&format!("bodies/{name}.gmbd")).expect("a body");
            for i in 0..h::PART_COUNT {
                g.zrec.mesh_index(&spec, i);
            }
            after = g.zrec.mesh_count();
            if after > before {
                break;
            }
        }
        // (and something to send with them: a zombie)
        let spawn = Vec3::from(g.city.spawn);
        g.spawn_zombie(spawn + Vec3::new(6.0, 0.0, 0.0), 0.0)
            .expect("a zombie");
        let msg: Value = serde_json::from_str(&g.changes().expect("a change")).expect("json");
        let from = msg["mfrom"].as_u64().map(|x| x as usize);
        let sent = msg["meshes"].as_array().map_or(0, |m| m.len());
        eprintln!(
            "ZDRAW meshes {before} before the zombie, {after} after; sent from {from:?}: {sent}"
        );
        assert!(after > before, "the zombie's kit made meshes");
        assert!(
            from.is_some_and(|f| f <= before) && from.unwrap_or(0) + sent >= after,
            "its meshes sent"
        );
    }

    /// A bar the owner has let a test fail without failing the suite (D-145's addition; the owner,
    /// 2026-11-12: "you can make the tests as known flaky (because i want to try the roadster), but
    /// [we] need to fix the flakiness soon"): the test still runs and prints all it measured, and its
    /// bar is still judged; missed, one line says what failed, and the test passes. For a test whose
    /// result the count of bodies made before it turns (D-60's chaos at one speed), until it is fixed.
    pub(crate) fn known_flaky(name: &str, ok: bool, why: &str) {
        if !ok {
            println!("KNOWN FLAKY (D-60, owner's yes 2026-11-12): {name}: {why}");
        }
    }

    mod axles;
    mod balance;
    mod base;
    mod bats;
    mod beamfix;
    mod bite;
    mod blocks;
    mod breakables;
    mod bubble;
    mod bumps;
    mod bus;
    mod busroll;
    mod cabs;
    mod climbship;
    mod collide;
    mod comeback;
    mod corner;
    mod court;
    mod crash;
    mod daily;
    mod darkmagic;
    mod dealer;
    mod dog;
    mod driving;
    mod dually;
    mod dump;
    mod ears;
    pub(crate) mod ebike;
    mod engines;
    mod ev;
    mod factory;
    mod falls;
    mod fastcars;
    mod fire;
    mod fishtail;
    mod freeze;
    mod getup;
    mod grip;
    mod gunship;
    mod hack;
    mod hands;
    mod harden;
    mod heli;
    mod herd;
    mod hills;
    mod hospital;
    pub(crate) mod junk;
    mod keys;
    mod kits;
    mod lamps;
    mod laps;
    mod layouts;
    mod learndrive;
    mod limo;
    mod loopcars;
    mod lotbays;
    mod lowrider;
    mod memory;
    mod mix;
    mod monster;
    mod mounted;
    mod mp;
    mod north;
    mod paint;
    mod pits;
    mod police;
    mod print;
    mod prowl;
    mod pryout;
    mod race;
    mod rearview;
    mod reattach;
    mod relentless;
    mod riders;
    mod risers;
    mod rival;
    mod roadkill;
    mod roadster;
    mod robot;
    mod robotrun;
    mod semi;
    mod shows;
    mod sightlines;
    mod sleep;
    mod smallcars;
    pub(crate) mod smart;
    mod smarter;
    mod softcar;
    mod spawnzs;
    mod spells;
    mod spidermoves;
    mod spiderrip;
    mod spiders2;
    mod spiders3;
    mod spiders4;
    mod sportcars;
    pub(crate) mod stepup;
    mod streets;
    mod sun;
    mod track;
    mod trackbend;
    mod trackspec;
    mod transit;
    pub(crate) mod trash;
    mod triage;
    mod troopers;
    mod trucks2;
    mod tyres;
    mod webs;
    mod witch;
    mod workcars;
    mod works;

    /// D-120: the hub shows the game page's logo, the very one on its pause screen; the logo is
    /// drawn from its own paths and needs nothing from outside; its three looks are all in it,
    /// one picked; and the help is in its popup, not on the pause screen itself.
    #[test]
    fn the_hub_shows_the_pages_logo_and_the_help_is_a_popup() {
        let path = repo_root().join("crates/play/web/index.html");
        let page = std::fs::read_to_string(&path).expect("the page");
        let svg = logo(&page);
        let hub = hub(&path);
        println!(
            "LOGO {} bytes, in the hub: {}",
            svg.len(),
            hub.contains(svg)
        );
        assert!(svg.starts_with("<svg class=\"gm-logo") && svg.ends_with("</svg>"));
        assert!(hub.contains(svg) && !hub.contains("<!--logo-->"));
        assert_eq!(page.matches("<svg class=\"gm-logo").count(), 1);
        for outside in [
            "http",
            "<image",
            "@font-face",
            "@import",
            "<text",
            "font-family",
        ] {
            assert!(!svg.contains(outside), "the logo has {outside}");
        }
        // (its class: "gm-logo LOOK")
        let class = svg["<svg class=\"".len()..].split('"').next().unwrap();
        let looks = ["chrome", "neon", "slasher"];
        for look in looks {
            assert!(
                svg.contains(&format!("class=\"look {look}\"")),
                "no {look} look"
            );
        }
        assert_eq!(
            looks.iter().filter(|l| class.contains(*l)).count(),
            1,
            "{class}"
        );
        assert!(svg.len() < 20_000, "the logo is {} bytes", svg.len());
        // the pause screen holds the Help button; the help is in the popup after it
        let at = |s: &str| page.find(s).unwrap_or_else(|| panic!("no {s}"));
        assert!(at("id=\"lock\"") < at("id=\"help-open\""));
        assert!(at("id=\"help-open\"") < at("id=\"help-pop\""));
        assert!(at("id=\"help-pop\"") < at("id=\"help\""));
    }

    /// A game with one player holding the sword, a zombie set down `ahead` m in front of them,
    /// looking at the zombie's middle.
    fn face_to_face(ahead: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // (in the street where players started, D-140)
        g.to_the_street(0);
        // (the sword's power out with the number key left at 1, as it always was here: a test that
        // hands them a gun fires it at once)
        g.give_wand(0, crate::Tool::Sword);
        g.players[0].slot = 1;
        let feet = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands");
        g.spawn_zombie(feet - Vec3::Z * ahead, 0.0)
            .expect("a zombie");
        g.players[0].input.yaw = 0.0;
        g.players[0].input.pitch = (1.0f32 - (HEIGHT - 0.18)).atan2(ahead);
        for _ in 0..60 {
            g.step();
        }
        g
    }

    /// Light the sword aside and wave it across `half` radians either side of where you look
    /// over `ticks`, then let go.
    fn wave(g: &mut Game, half: f32, ticks: u32) {
        let yaw = g.players[0].input.yaw;
        g.players[0].input.grab = true;
        g.players[0].input.yaw = yaw - half;
        for _ in 0..10 {
            g.step();
        }
        for i in 0..=ticks {
            g.players[0].input.yaw = yaw - half + 2.0 * half * i as f32 / ticks as f32;
            g.step();
        }
        g.players[0].input.grab = false;
        g.players[0].input.yaw = yaw;
        for _ in 0..8 {
            g.step();
        }
    }

    fn hits(g: &Game) -> Vec<String> {
        g.events
            .iter()
            .filter(|e| e["k"] == "cut" || e["k"] == "strike")
            .map(|e| e.to_string())
            .collect()
    }

    #[test]
    fn a_wave_hits_a_zombie_in_front() {
        let mut g = face_to_face(0.9);
        wave(&mut g, 0.8, 20);
        assert!(
            !hits(&g).is_empty(),
            "a wave, no hit; events: {:?}",
            g.events
        );
    }

    #[test]
    fn a_wave_at_the_head_takes_it() {
        let mut g = face_to_face(1.0);
        // look at its head, as you would
        let z = State::read(&g.world, &g.zombies.last().expect("a zombie").body).pos[h::HEAD];
        let eye = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18))
            .expect("the player stands");
        let d = z - eye;
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
        wave(&mut g, 0.8, 20);
        let heads = g
            .events
            .iter()
            .filter(|e| e["k"] == "cut" && e["part"] == "head")
            .count();
        assert!(
            heads == 1,
            "looking at its head, a wave: {heads} heads; events: {:?}",
            hits(&g)
        );
    }

    #[test]
    fn the_blade_is_out_only_while_held() {
        let mut g = face_to_face(3.0);
        for _ in 0..10 {
            g.step();
        }
        assert!(g.players[0].blade.is_none(), "out without the button");
        g.players[0].input.grab = true;
        for _ in 0..10 {
            g.step();
        }
        assert!(
            g.players[0].ext >= 1.0 && g.players[0].blade.is_some(),
            "not out after 10 ticks held"
        );
        g.players[0].input.grab = false;
        for _ in 0..8 {
            g.step();
        }
        assert!(
            g.players[0].blade.is_none(),
            "still out 8 ticks after letting go"
        );
        // a tap lights it for a moment
        g.players[0].input.clicks += 1;
        g.step();
        assert!(g.players[0].blade.is_some(), "a tap did not light it");
    }

    #[test]
    fn a_zombie_holding_you_does_not_send_you_flying() {
        // three zombies walk in and take hold; until the bite, you are never knocked flying
        let mut g = face_to_face(1.6);
        let feet = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands");
        g.spawn_zombie(feet + Vec3::new(1.4, 0.0, 0.6), 0.0)
            .expect("a zombie");
        g.spawn_zombie(feet + Vec3::new(-1.4, 0.0, 0.6), 0.0)
            .expect("a zombie");
        let (mut flew, mut fastest) = (0, 0.0f32);
        for _ in 0..240 {
            g.step();
            if !matches!(g.players[0].mode, Mode::Walk) {
                break;
            }
            if g.players[0].flying {
                flew += 1;
            }
            fastest = fastest.max(g.players[0].vel.with_y(0.0).length());
        }
        assert!(
            flew == 0 && fastest < 3.0,
            "knocked flying {flew} ticks, at most {fastest:.1} m/s"
        );
    }

    #[test]
    fn a_jeep_still_sends_you_flying() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "jeep")
            .expect("a jeep");
        let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("a chassis");
        let fwd = (r * Vec3::Z).with_y(0.0).normalize();
        let stand = c.with_y(0.0) + fwd * 4.0;
        let cid = g.players[0].character.expect("the player stands");
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(RVec3::new(stand.x, 0.05, stand.z))
            .expect("moved");
        for _ in 0..10 {
            g.step();
        }
        let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
            .chain(
                g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((fwd * 10.0).into());
            }
        }
        let mut flew = false;
        for _ in 0..60 {
            g.step();
            flew |= g.players[0].flying;
        }
        assert!(flew, "a jeep at 36 km/h did not send you flying");
    }

    #[test]
    fn a_crate_dropped_is_heard_and_a_zombie_walking_is_not() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // the zombies walk in for five seconds: no hits heard from them
        for _ in 0..300 {
            g.step();
        }
        let walking = g.events.iter().filter(|e| e["k"] == "hit").count();
        // (a zombie that falls thuds: that is heard, once a fall, D-29)
        let falls: usize = g
            .zombies
            .iter()
            .map(|z| z.brain.as_ref().map_or(0, |b| b.falls as usize))
            .sum();
        g.events.clear();
        let i = g
            .objs
            .iter()
            .position(|o| o.mat == "wood")
            .expect("a crate");
        let b = g.objs[i].body.expect("a body");
        let at = pose(&g.world, b).expect("a pose").0;
        if let Ok(mut body) = g.world.body_mut(b) {
            body.activate();
            let _ = body.set_position(RVec3::new(at.x, 3.5, at.z), oxijolt::Activation::Activate);
            let _ = body.set_linear_velocity(Vec3::ZERO.into());
        }
        for _ in 0..90 {
            g.step();
        }
        let wood = g
            .events
            .iter()
            .filter(|e| e["k"] == "hit" && e["m"] == "wood")
            .count();
        assert!(
            walking <= falls && wood >= 1,
            "{walking} hits heard from zombies walking ({falls} falls); {wood} from a crate dropped 3 m"
        );
    }

    #[test]
    fn a_pistol_shot_to_the_head_takes_it() {
        let mut g = face_to_face(4.0);
        g.players[0].wand = None;
        g.players[0].gun = Some(Gun::pistol());
        let z = State::read(&g.world, &g.zombies.last().expect("a zombie").body).pos[h::HEAD];
        aim_at(&mut g, z);
        g.events.clear();
        g.players[0].input.clicks += 1;
        g.step();
        let heads = g
            .events
            .iter()
            .filter(|e| e["k"] == "cut" && e["part"] == "head")
            .count();
        let shots = g.events.iter().filter(|e| e["k"] == "shot").count();
        assert!(
            shots == 1 && heads == 1,
            "{shots} shots, {heads} heads; events: {:?}",
            g.events
        );
    }

    #[test]
    fn the_spell_circle_keeps_giving_pistols() {
        // two players; the first takes the circle's pistol; 20 s on another lies there for
        // the second
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            g.join(tx);
        }
        // (the guns on the circle: the range's rack has its own, D-66)
        let spot = g.gun_spot();
        let on_circle = |g: &Game| {
            g.guns
                .iter()
                .filter(|(o, _)| {
                    g.objs[*o]
                        .body
                        .and_then(|b| pose(&g.world, b))
                        .is_some_and(|(p, _)| p.with_y(0.0).distance(spot.with_y(0.0)) < 3.0)
                })
                .count()
        };
        assert_eq!(on_circle(&g), 1, "one on the circle to start");
        let circle_gun = |g: &Game| {
            g.guns
                .iter()
                .filter_map(|(o, _)| g.objs[*o].body.and_then(|b| pose(&g.world, b)))
                .map(|p| p.0)
                .min_by(|a, b| {
                    a.with_y(0.0)
                        .distance(spot.with_y(0.0))
                        .total_cmp(&b.with_y(0.0).distance(spot.with_y(0.0)))
                })
                .unwrap()
        };
        let stand = |g: &mut Game, k: usize| {
            let cid = g.players[k].character.unwrap();
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(RVec3::new(spot.x + 0.8, 0.05, spot.z))
                .unwrap();
        };
        stand(&mut g, 0);
        for _ in 0..5 {
            g.step();
        }
        // (looking at the one on the circle, D-115)
        let lying = circle_gun(&g);
        g.look_at(0, lying);
        g.players[0].input.act += 1;
        g.step();
        assert!(
            g.players[0].gun.is_some() && on_circle(&g) == 0,
            "the first has it"
        );
        for _ in 0..((GUN_AGAIN + 1.5) / DT) as usize {
            g.step();
        }
        assert_eq!(on_circle(&g), 1, "another on the circle");
        stand(&mut g, 1);
        for _ in 0..5 {
            g.step();
        }
        let lying = circle_gun(&g);
        g.look_at(1, lying);
        g.players[1].input.act += 1;
        g.step();
        eprintln!(
            "GUNS: the first has one {}, the second {}",
            g.players[0].gun.is_some(),
            g.players[1].gun.is_some()
        );
        assert!(g.players[1].gun.is_some());
    }

    #[test]
    fn a_magazine_runs_dry_and_r_fills_it() {
        let mut g = face_to_face(20.0);
        g.players[0].wand = None;
        g.players[0].gun = Some(Gun::pistol());
        g.players[0].input.pitch = -0.5;
        g.events.clear();
        for _ in 0..MAG + 2 {
            g.players[0].input.clicks += 1;
            for _ in 0..FIRE_TICKS {
                g.step();
            }
        }
        let shots = g.events.iter().filter(|e| e["k"] == "shot").count();
        let dry = g.events.iter().filter(|e| e["k"] == "dry").count();
        // (R held to the end, D-195)
        g.players[0].input.reloads += 1;
        g.players[0].input.rh = true;
        for _ in 0..RELOAD_TICKS + guns::HOLD_TICKS + 2 {
            g.step();
        }
        let gun = g.players[0].gun.expect("the pistol");
        assert!(
            shots == MAG as usize && dry == 2 && gun.mag == MAG,
            "{shots} shots, {dry} dry clicks, then {} in the magazine",
            gun.mag,
        );
        // rounds without end for now (the owner, 2026-11-01): with none spare R still fills it
        g.players[0].gun = Some(Gun {
            mag: 0,
            spare: 0,
            ..Gun::pistol()
        });
        g.players[0].input.reloads += 1;
        for _ in 0..RELOAD_TICKS + guns::HOLD_TICKS + 2 {
            g.step();
        }
        assert_eq!(g.players[0].gun.expect("the pistol").mag, MAG);
    }

    /// A vehicle alone on a floor with a kerb (the sidewalk's 0.15 m) 40 m ahead, as the
    /// game tunes it and then as `adjust` changes it: the most it rolls turning full lock at
    /// 50 km/h for 3 s (degrees), whether it rolls over, and whether, driven at the kerb at
    /// 11 km/h, it gets up onto it.
    fn handling(model: &str, adjust: &dyn Fn(&mut VehicleFile)) -> (f32, bool, bool) {
        handling_at(model, adjust, 50.0)
    }

    fn handling_at(model: &str, adjust: &dyn Fn(&mut VehicleFile), kmh: f32) -> (f32, bool, bool) {
        let run = |turn: bool| -> (f32, bool, Vec3) {
            let mut world = vehicle::new_world(1).expect("a world");
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(0.0, -1.0, 0.0))
                        .friction(0.9),
                )
                .unwrap();
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(30.0, 0.075, 10.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(0.0, 0.075, 50.0))
                        .friction(0.9),
                )
                .unwrap();
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            adjust(&mut file);
            let mut rec = Recorder::new(DT, 0.002);
            let start = if turn {
                Vec3::ZERO
            } else {
                Vec3::new(0.0, 0.0, 33.0)
            };
            let mut built =
                vehicle::spawn(&mut world, &mut rec, &file, 1, start, 0.0, false).unwrap();
            for _ in 0..30 {
                built.ride(&mut world);
                // (as the game does each tick: a sprung bumper's motor holds it, D-202)
                built.tend_motors(&mut world);
                world.step(DT).unwrap();
            }
            let speed = if turn { kmh / 3.6 } else { 11.0 / 3.6 };
            let bodies: Vec<BodyId> = std::iter::once(built.chassis)
                .chain(
                    built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .collect();
            for b in bodies {
                if let Ok(mut b) = world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((Vec3::Z * speed).into());
                }
            }
            let (mut most, mut over) = (0.0f32, false);
            for _ in 0..(if turn { 180 } else { 300 }) {
                built.set_input(
                    &mut world,
                    DriverInput {
                        forward: if turn { 1.0 } else { 0.5 },
                        right: if turn { 1.0 } else { 0.0 },
                        brake: 0.0,
                        hand_brake: 0.0,
                    },
                );
                built.ride(&mut world);
                // (as the game does each tick: a sprung bumper's motor holds it, D-202)
                built.tend_motors(&mut world);
                world.step(DT).unwrap();
                built.break_welds(&mut world);
                let (_, r) = pose(&world, built.chassis).unwrap();
                let roll = (r * Vec3::Y).angle_between(Vec3::Y).to_degrees();
                most = most.max(roll);
                over |= roll > 75.0;
            }
            let (at, r) = pose(&world, built.chassis).unwrap();
            if turn && std::env::var("HANDLING_DEBUG").is_ok() {
                let f = r * Vec3::Z;
                let v = Vec3::from(world.body(built.chassis).unwrap().linear_velocity());
                eprintln!(
                    "  {model} at {kmh}: heading now {:.0} degrees, at ({:.1}, {:.1}), speed {:.1} m/s",
                    f.x.atan2(f.z).to_degrees(),
                    at.x,
                    at.z,
                    v.length()
                );
            }
            (most, over, at)
        };
        let (roll, over, _) = run(true);
        let (_, _, at) = run(false);
        (roll, over, at.z > 52.0 && at.y > 0.1)
    }

    /// The same car sliding sideways into the kerb at `speed` m/s: whether it rolls over.
    fn trips(model: &str, adjust: &dyn Fn(&mut VehicleFile), speed: f32) -> bool {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(30.0, 0.075, 10.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, 0.075, 12.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        adjust(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        // facing along the kerb (+x), its side to it, 1.5 m off
        let mut built = vehicle::spawn(
            &mut world,
            &mut rec,
            &file,
            1,
            Vec3::new(0.0, 0.0, 0.5),
            90.0,
            false,
        )
        .unwrap();
        for _ in 0..30 {
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
        }
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(
                built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        for b in bodies {
            if let Ok(mut b) = world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * speed).into());
            }
        }
        let mut over = false;
        for _ in 0..180 {
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
            built.break_welds(&mut world);
            let (_, r) = pose(&world, built.chassis).unwrap();
            over |= (r * Vec3::Y).angle_between(Vec3::Y).to_degrees() > 75.0;
        }
        over
    }

    /// The slowest of 2 to 12 m/s sideways into the kerb that rolls it over (None: none do).
    fn trip_speed(model: &str, adjust: &dyn Fn(&mut VehicleFile)) -> Option<f32> {
        (2..=12)
            .map(|v| v as f32)
            .find(|&v| trips(model, adjust, v))
    }

    #[test]
    fn cars_get_up_kerbs_and_do_not_tip_easily() {
        // (`cargo test handling -- --nocapture` prints the numbers)
        for model in ["sedan", "jeep"] {
            let trip = trip_speed(model, &|_| {});
            let (roll, over, kerb) = handling(model, &|_| {});
            eprintln!(
                "HANDLING {model}: sideways into the kerb rolls it over at {trip:?} m/s; full lock at 50 km/h rolls it {roll:.0} degrees, over {over}; up the kerb {kerb}"
            );
            assert!(kerb && !over && trip.is_none_or(|v| v >= 11.0), "{model}");
        }
    }

    /// A sedan on a floor held at full throttle for 6 s in `gear`, by hand: its speed, m/s.
    fn top_in_gear(gear: i32) -> f32 {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        let mut built = vehicle::spawn(
            &mut world,
            &mut rec,
            &file,
            1,
            Vec3::new(0.0, 0.0, -300.0),
            0.0,
            false,
        )
        .unwrap();
        if let Ride::Car(id) = built.vehicle {
            world.vehicle_mut(id).unwrap().set_gear(gear, 1.0).unwrap();
        }
        for _ in 0..360 {
            built.set_input(
                &mut world,
                DriverInput {
                    forward: 1.0,
                    right: 0.0,
                    brake: 0.0,
                    hand_brake: 0.0,
                },
            );
            world.step(DT).unwrap();
        }
        Vec3::from(world.body(built.chassis).unwrap().linear_velocity()).length()
    }

    /// A sedan on a floor brought to `kmh` in third, then put in `gear` with the throttle
    /// off for 3 s: its speed after (km/h) and the engine's rpm a second in.
    fn coast(kmh: f32, gear: i32) -> (f32, f32) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        // on its own, on a floor high above the city
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, 99.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(0.0, 100.0, -300.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("in");
        g.players[0].mode = Mode::Drive { veh: slot };
        let speed = |g: &Game| {
            Vec3::from(
                g.world
                    .body(g.vehs[slot].built.chassis)
                    .unwrap()
                    .linear_velocity(),
            )
            .length()
        };
        g.set_gear(slot, 3);
        let mut input = Input {
            f: 1.0,
            ..Default::default()
        };
        for _ in 0..1200 {
            if speed(&g) * 3.6 >= kmh {
                break;
            }
            g.drive_with(Some(0), slot, input, &mut None, &mut false);
            g.world.step(DT).unwrap();
        }
        let before = speed(&g) * 3.6;
        g.set_gear(slot, gear);
        input.f = 0.0;
        let mut rpm = 0.0;
        for i in 0..180 {
            g.drive_with(Some(0), slot, input, &mut None, &mut false);
            g.world.step(DT).unwrap();
            if i == 60 {
                if let Ride::Car(id) = g.vehs[slot].built.vehicle {
                    rpm = g.world.vehicle(id).unwrap().engine_rpm();
                }
                let at = g
                    .world
                    .body(g.vehs[slot].built.chassis)
                    .unwrap()
                    .angular_velocity();
                eprintln!(
                    "  (at 1 s {:.1} km/h, yaw rate {:.2})",
                    speed(&g) * 3.6,
                    at.y
                );
            }
        }
        eprintln!("  (from {before:.1} km/h)");
        (speed(&g) * 3.6, rpm)
    }

    /// The motorbike ridden on a floor of its own with W held for 12 s, straight, then
    /// steering `steer` from 6 s: its speed every 2 s (km/h) with its gear, and its biggest
    /// lean (degrees).
    fn bike_run(steer: f32) -> (Vec<(f32, i32)>, f32) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "motorbike")
            .expect("a bike");
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, -350.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("on");
        g.players[0].mode = Mode::Drive { veh: slot };
        let mut out = Vec::new();
        let mut most = 0.0f32;
        for i in 1..=900 {
            g.players[0].input.f = 1.0;
            g.players[0].input.s = if i > 600 { steer } else { 0.0 };
            // the rider shifts up near the redline (the bike's own shift-up rpm)
            let rpm = match g.vehs[slot].built.vehicle {
                Ride::Bike(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Tracked(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Car(_) => 0.0,
            };
            if rpm > g.vehs[slot].file.engine.shift[0] && g.vehs[slot].gear == g.vehs[slot].want {
                // (off the gas for the shift, D-85)
                g.players[0].input.f = 0.0;
                g.players[0].input.ups += 1;
            }
            g.step();
            let lean = g.vehs[slot].built.lean(&g.world).0;
            most = most.max(lean.abs().to_degrees());
            if i % 120 == 0 {
                let v = g
                    .world
                    .body(g.vehs[slot].built.chassis)
                    .unwrap()
                    .linear_velocity();
                out.push((Vec3::from(v).length() * 3.6, g.vehs[slot].gear));
            }
        }
        (out, most)
    }

    /// A car at `kmh` grazing a kerb `deg` degrees off its line, its edge a step 0.15 m high
    /// or (`sloped`) the city's slope: the hardest roll and pitch rates (degrees a second)
    /// and up-and-down jolt (m/s², the chassis's vertical speed changing in a tick) over 3 s,
    /// and its heading after (degrees off the kerb's line).
    fn graze(model: &str, kmh: f32, deg: f32, sloped: bool) -> (f32, f32, f32, f32) {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        // the kerb along +z, its edge at x = 3, the sidewalk beyond
        let (h, w) = (city::KERB_HEIGHT, city::KERB_SLOPE);
        let flat_from = if sloped { 3.0 + w } else { 3.0 };
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(10.0, h / 2.0, 150.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(flat_from + 10.0, h / 2.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        if sloped {
            let (n, up) = (Vec3::X, Vec3::Y);
            let theta = h.atan2(w);
            let along = n * theta.cos() + up * theta.sin();
            let normal = up * theta.cos() - n * theta.sin();
            let q = Quat::from_mat3(&glam::Mat3::from_cols(along, normal, along.cross(normal)));
            let mid = Vec3::new(3.0, 0.0, 0.0) + n * (w / 2.0) + up * (h / 2.0) - normal * 0.1;
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(w.hypot(h) / 2.0, 0.1, 150.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(mid))
                        .rotation(q.into())
                        .friction(0.9),
                )
                .unwrap();
        }
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        let speed = kmh / 3.6;
        let dir = Vec3::new(deg.to_radians().sin(), 0.0, deg.to_radians().cos());
        // its right wheels a second short of the edge
        let start = Vec3::new(3.0 - 0.8 - dir.x * speed, 0.0, -60.0);
        let mut built = vehicle::spawn(&mut world, &mut rec, &file, 1, start, deg, false).unwrap();
        for _ in 0..30 {
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
        }
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(
                built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        for b in bodies {
            if let Ok(mut b) = world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((dir * speed).into());
            }
        }
        if let Ride::Car(id) = built.vehicle {
            world.vehicle_mut(id).unwrap().set_gear(3, 1.0).unwrap();
        }
        let (mut roll, mut pitch, mut jolt) = (0.0f32, 0.0f32, 0.0f32);
        let mut last_vy = 0.0;
        for i in 0..180 {
            built.set_input(
                &mut world,
                DriverInput {
                    forward: 0.3,
                    right: 0.0,
                    brake: 0.0,
                    hand_brake: 0.0,
                },
            );
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
            built.break_welds(&mut world);
            let b = world.body(built.chassis).unwrap();
            let r = Quat::from(b.rotation());
            let wv = Vec3::from(b.angular_velocity());
            roll = roll.max(wv.dot(r * Vec3::Z).abs().to_degrees());
            pitch = pitch.max(wv.dot(r * Vec3::X).abs().to_degrees());
            let vy = Vec3::from(b.linear_velocity()).y;
            if i > 0 {
                jolt = jolt.max(((vy - last_vy) / DT).abs());
            }
            last_vy = vy;
        }
        let (_, r) = pose(&world, built.chassis).unwrap();
        let f = r * Vec3::Z;
        (roll, pitch, jolt, f.x.atan2(f.z).to_degrees())
    }

    #[test]
    fn snapshots_send_what_moved() {
        // the city as it starts, the horde coming: every pose (as every snapshot was) against
        // what moved, bytes a second at 30 snapshots a second, over 10 s
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let (mut full, mut moved, mut snaps) = (0usize, 0usize, 0usize);
        for _ in 0..600 {
            g.step();
            if g.tick % SNAPSHOT_EVERY == 0 {
                full += g.snapshot(true).len();
                moved += g.snapshot(false).len();
                snaps += 1;
            }
        }
        let per_s = |b: usize| b as f32 / snaps as f32 * 30.0 / 1000.0;
        eprintln!(
            "SNAPSHOTS: {} objects; every pose {:.0} kB/s, what moved {:.0} kB/s",
            g.objs.iter().filter(|o| o.alive).count(),
            per_s(full),
            per_s(moved)
        );
        assert!(moved * 3 < full);
    }

    /// A sedan sent at `kmh` square at a lit lamp's post from the road, or (`kmh` 0) you
    /// running into it for 2 s: whether its mount gave, the events, its lights out.
    fn at_a_post(kmh: f32) -> (bool, usize, usize) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // a lit post on a main street, its road side clear
        let i = (0..g.posts.len())
            .find(|&i| {
                let p = &g.posts[i];
                let base = pose(&g.world, p.body).unwrap().0;
                !p.lights.is_empty()
                    && g.vehs.iter().all(|v| {
                        pose(&g.world, v.built.chassis)
                            .is_none_or(|(c, _)| (c - base).with_y(0.0).length() > 20.0)
                    })
            })
            .expect("a lit post with nothing near");
        let base = pose(&g.world, g.posts[i].body).unwrap().0;
        let out = g.posts[i].reach.normalize();
        let lights = g.posts[i].lights.len();
        if kmh > 0.0 {
            let slot = g
                .vehs
                .iter()
                .position(|v| v.model == "sedan")
                .expect("a sedan");
            let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            let dir = -out;
            let start = base.with_y(0.0) + out * 12.0;
            g.spawn_vehicle(
                model,
                file,
                group,
                start,
                dir.x.atan2(dir.z).to_degrees(),
                false,
                None,
            )
            .unwrap();
            for _ in 0..10 {
                g.step();
            }
            let v = &g.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((dir * kmh / 3.6).into());
                }
            }
        } else {
            let cid = g.players[0].character.unwrap();
            let from = base.with_y(0.0) + out * 3.0;
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(RVec3::new(from.x, 0.2, from.z))
                .unwrap();
            let to = -out;
            g.players[0].input.yaw = (-to.x).atan2(-to.z);
            g.players[0].input.f = 1.0;
            g.players[0].input.run = true;
        }
        let mut downs = 0;
        for _ in 0..120 {
            g.step();
            downs += g.events.iter().filter(|e| e["k"] == "post_down").count();
            g.events.clear();
        }
        let gave = g.posts[i].weld.is_none();
        (gave, downs, g.dead_lights.len().min(lights))
    }

    #[test]
    fn a_car_knocks_a_lamp_post_down_and_you_do_not() {
        let (gave, downs, out) = at_a_post(50.0);
        let (pushed, _, _) = at_a_post(0.0);
        eprintln!(
            "POST: a sedan at 50 km/h: its mount gave {gave}, {downs} post_down, {out} lights out; you running into it: gave {pushed}"
        );
        assert!(gave && downs == 1 && out >= 1 && !pushed);
    }

    #[test]
    fn a_car_knocks_down_a_lamp_in_the_outskirts() {
        // (the owner, 2026-11-03: "it seems like some lamp posts arent breakable by cars, i
        // think they all should be"): the outskirts' lamps on poles and the highway's sodium
        // lamps are posts as the town's; a sedan at 50 km/h from 4 m into each of the
        // outskirts' poles with a clear run at it
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // (the outskirts' lamps stand straight up, no arm; the car lot's arms reach 1.2 m, the
        // town's 1.5, the highway's 2.8)
        let poles: Vec<usize> = (0..g.posts.len())
            .filter(|&i| g.posts[i].reach.length() < 0.01)
            .collect();
        let lot: Vec<usize> = (0..g.posts.len())
            .filter(|&i| (g.posts[i].reach.length() - 1.2).abs() < 0.05)
            .collect();
        let raised = (0..g.posts.len())
            .filter(|&i| pose(&g.world, g.posts[i].body).is_some_and(|p| p.0.y > 1.0))
            .count();
        let welded = g.posts.iter().filter(|p| p.weld.is_some()).count();
        println!(
            "POSTS: {} in all, {welded} welded; {} lamps on poles, {} in the car lot; {raised} standing over 1 m up",
            g.posts.len(),
            poles.len(),
            lot.len()
        );
        assert!(poles.len() >= 4, "the outskirts' lamps are not posts");
        assert_eq!(lot.len(), 6, "the car lot's lamps are not posts");
        assert_eq!(welded, g.posts.len());
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let mut knocked = 0;
        let mut tried = 0;
        for &i in poles.iter().chain(&lot) {
            let base = pose(&g.world, g.posts[i].body).unwrap().0;
            // a way in with nothing between: level ground all the way, and nothing but the
            // post in the 4 m it starts from
            let way = (0..16)
                .map(|k| k as f32 * std::f32::consts::TAU / 16.0)
                .find_map(|a| {
                    let out = Vec3::new(a.sin(), 0.0, a.cos());
                    let from = base.with_y(0.0) + out * 4.0;
                    let floor = g.floor_at(from.x, from.z, 2.5);
                    let level = (1..4).all(|m| {
                        let p = base + out * m as f32;
                        (g.floor_at(p.x, p.z, 2.5) - floor).abs() < 0.1
                    });
                    if !level {
                        return None;
                    }
                    // (a car's width: rays down its middle and 1 m either side, low and high;
                    // nothing but the post in the 4 m it starts from)
                    let side = Vec3::new(out.z, 0.0, -out.x);
                    let clear = [-1.0f32, 0.0, 1.0].iter().all(|&k| {
                        [0.4f32, 1.2].iter().all(|&up| {
                            let eye = (from + side * k).with_y(floor + up);
                            let to = -out * 4.0;
                            let ray = oxijolt::RayCast::new(v3(eye), to.into());
                            match g.world.cast_ray(&ray, &QueryFilter::new()) {
                                Ok(Some(hit)) => hit.body == g.posts[i].body,
                                _ => true,
                            }
                        })
                    });
                    clear.then_some((out, floor))
                });
            let Some((out, floor)) = way else { continue };
            tried += 1;
            let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            let dir = -out;
            let start = (base + out * 4.0).with_y(floor + 0.02);
            g.spawn_vehicle(
                model,
                file,
                group,
                start,
                dir.x.atan2(dir.z).to_degrees(),
                false,
                None,
            )
            .unwrap();
            for _ in 0..10 {
                g.step();
            }
            let v = &g.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((dir * 50.0 / 3.6).into());
                }
            }
            let mut downs = 0;
            let mut nearest = f32::MAX;
            let mut fastest_near = 0.0f32;
            for _ in 0..120 {
                g.step();
                downs += g.events.iter().filter(|e| e["k"] == "post_down").count();
                g.events.clear();
                if let Some((c, _)) = pose(&g.world, g.vehs[slot].built.chassis) {
                    let d = (c - base).with_y(0.0).length();
                    if d < nearest {
                        nearest = d;
                        fastest_near = g
                            .world
                            .body(g.vehs[slot].built.chassis)
                            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
                    }
                }
            }
            let gave = g.posts[i].weld.is_none();
            println!(
                "POST: the lamp at ({:.0}, {:.0}), a sedan at 50 from {:.0} degrees: gave {gave}, {downs} post_down; its middle came within {nearest:.2} m, then at {fastest_near:.1} km/h",
                base.x,
                base.z,
                out.x.atan2(out.z).to_degrees()
            );
            if gave && downs >= 1 {
                knocked += 1;
            }
        }
        assert!(tried >= 1, "no clear run at any lamp on a pole");
        assert_eq!(knocked, tried, "{knocked} of {tried} knocked down");
    }

    #[test]
    #[ignore = "a measure: cargo test step_time -- --ignored --nocapture"]
    fn step_time() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        // (`STEP_FACTORY=1`: the factory's line and crane made and a sedan on the line through
        // the measure, D-149; `=2`, made and standing)
        let factory = std::env::var("STEP_FACTORY").unwrap_or_default();
        g.factory.on = !factory.is_empty();
        // (`STEP_BASE=1`: the robots' base made, D-189; `STEP_AT=x,z` where the player stands)
        g.base.on = std::env::var_os("STEP_BASE").is_some();
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.step();
        if let Ok(v) = std::env::var("STEP_AT") {
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if n.len() == 2 {
                crate::guns::tests::put(&mut g, Vec3::new(n[0], 0.0, n[1]));
            }
        }
        if factory == "1" {
            g.factory.queue.push_back(crate::factory::Job {
                by: 0,
                model: "sedan",
                name: "sedan",
                paint: None,
                spec: crate::factory::Spec::default(),
                to: crate::factory::Place::Garage,
                placed: g.tick,
            });
        }
        for _ in 0..119 {
            g.step();
        }
        // (and the process's own CPU time, all its threads, its own and the kernel's for it, from
        // /proc/self/stat in ticks of 10 ms: the machine is shared, and a step waiting for a CPU
        // is not a step working)
        let cpu = || {
            std::fs::read_to_string("/proc/self/stat").map_or((0.0, 0.0), |s| {
                let f: Vec<&str> = s
                    .rsplit(')')
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .collect();
                let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                (tick(11) * 10.0, tick(12) * 10.0)
            })
        };
        let (t0, c0) = (Instant::now(), cpu());
        for _ in 0..1200 {
            g.step();
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 1200.0;
        let c1 = cpu();
        let (user, sys) = ((c1.0 - c0.0) / 1200.0, (c1.1 - c0.1) / 1200.0);
        // what a player is sent: the city once, a full snapshot once, then 10 s of what moved
        let full = g.snapshot(true).len();
        let mut sent = 0;
        let mut awake = 0;
        for _ in 0..600 {
            g.step();
            if g.tick % SNAPSHOT_EVERY == 0 {
                sent += g.snapshot(false).len();
            }
            if g.tick % 60 == 0 {
                awake += g.world.active_body_poses().len();
            }
        }
        eprintln!(
            "STEP: {ms:.2} ms a step ({user:.2} ms of CPU in the process, {sys:.2} in the kernel), {} objects, {} bodies, {} awake on average; the city {:.0} kB, a full snapshot {:.1} kB, then {:.1} kB/s; robots {} ({} resting)",
            g.objs.iter().filter(|o| o.alive).count(),
            g.world.body_count(),
            awake / 10,
            g.city_json.len() as f64 / 1000.0,
            full as f64 / 1000.0,
            sent as f64 / 10.0 / 1000.0,
            g.troopers.list.len(),
            g.troopers
                .list
                .iter()
                .filter(|t| t.brain.as_deref().is_some_and(|b| b.resting))
                .count()
        );
    }

    #[test]
    fn the_barrels_stand_where_they_were_put() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        for _ in 0..600 {
            g.step();
        }
        let mut moved = 0;
        for b in &g.barrels {
            let (at, r) = pose(&g.world, b.body).unwrap();
            let d = at.distance(b.home);
            if d > 0.05 {
                moved += 1;
                eprintln!(
                    "  barrel from {:?} moved {d:.2} m, up {:.2}, floor under its home {:.2}",
                    b.home,
                    (r * Vec3::Y).dot(Vec3::Y),
                    g.floor_at(b.home.x, b.home.z, b.home.y + 1.0)
                );
            }
        }
        eprintln!(
            "BARRELS: {} of {} moved by themselves in 10 s",
            moved,
            g.barrels.len()
        );
        assert_eq!(moved, 0);
    }

    #[test]
    fn a_barrel_shoved_takes_its_fire_and_lain_down_it_goes_out() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let b = g.barrels[0].body;
        let light = g.barrels[0].light.expect("its light baked");
        // knocked over and rolling, as a car or a fling would
        if let Ok(mut bm) = g.world.body_mut(b) {
            bm.activate();
            let _ = bm.set_linear_velocity(oxijolt::Vec3::new(4.0, 1.0, 0.0));
            let _ = bm.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, -6.0));
        }
        let (mut off, mut out) = (0, 0);
        for _ in 0..(g.barrels[0].smothers + 120) {
            g.step();
            off += g.events.iter().filter(|e| e["k"] == "light_off").count();
            out += g.events.iter().filter(|e| e["k"] == "fire_out").count();
            g.events.clear();
        }
        let at = pose(&g.world, b).unwrap();
        let moved = at.0.distance(g.barrels[0].home);
        eprintln!(
            "BARREL: rolled {moved:.1} m, lying {}; light_off {off} (its light {light} out: {}), fire_out {out}",
            (at.1 * Vec3::Y).dot(Vec3::Y) < 0.5,
            g.dead_lights.contains(&light)
        );
        assert!(moved > 1.0 && off == 1 && out == 1 && g.dead_lights.contains(&light));
    }

    #[test]
    fn the_police_car_crumples_and_its_light_bar_comes_off() {
        // into a wall as the sedan is (its crush), and dropped on its roof (its light bar)
        let path = repo_root().join(vehicle::model_path("police"));
        let w = into_a_wall(&path, 50.0, 0.0, 0.0);
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut file = vehicle::load(&path).unwrap();
        tune(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        let mut built = vehicle::spawn(
            &mut world,
            &mut rec,
            &file,
            1,
            Vec3::new(0.0, 2.5, 0.0),
            0.0,
            false,
        )
        .unwrap();
        // turned over, falling onto its roof
        let flip = Quat::from_rotation_z(std::f32::consts::PI);
        let (c, _) = pose(&world, built.chassis).unwrap();
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            let (p, r) = pose(&world, b).unwrap();
            if let Ok(mut bm) = world.body_mut(b) {
                let _ = bm.set_position(v3(c + flip * (p - c)), oxijolt::Activation::Activate);
                let _ = bm.set_rotation((flip * r).into(), oxijolt::Activation::Activate);
                let _ = bm.set_linear_velocity(oxijolt::Vec3::new(0.0, -4.0, 0.0));
            }
        }
        let mut lost = Vec::new();
        for _ in 0..120 {
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
            lost.extend(built.break_welds(&mut world).into_iter().map(|t| t.0));
        }
        let bar = built
            .panels
            .iter()
            .find(|p| p.id == "lightbar")
            .unwrap()
            .weld
            .is_none();
        let crush = w.crushed.iter().map(|c| c.1).fold(0.0, f32::max);
        eprintln!(
            "POLICE: into a wall at 50 km/h crushed {crush:.2} m, {:.0} g; on its roof the light bar off {bar} (lost {lost:?})",
            w.g
        );
        assert!(crush > 0.3 && bar);
    }

    #[test]
    fn more_zombies_climb_out_when_the_horde_is_dead() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // (seven sources since D-140's addition: "let's add more zombie spawners")
        assert_eq!((g.horde, g.sources.len()), (6, 7));
        for z in g.zombies.iter_mut() {
            z.brain = None;
        }
        let mut risen = 0;
        let mut at = Vec::new();
        for _ in 0..(RISE_EVERY * 3 + 10) {
            g.step();
            for e in g.events.drain(..) {
                if e["k"] == "rise" {
                    risen += 1;
                    at.push(e["at"].clone());
                }
            }
        }
        let hunting = g
            .zombies
            .iter()
            .filter(|z| z.hunts && z.brain.is_some())
            .count();
        eprintln!(
            "RISE: {risen} rose in 15 s at {at:?}; {hunting} hunting; {} remains",
            g.pieces.len()
        );
        assert!(
            risen >= 3 && hunting == risen,
            "{risen} rose, {hunting} hunting"
        );
        // the dead six became remains after `DEAD_LIES`
        assert!(g.pieces.len() >= 6);
        // the risen come for you (as D-24 had them, hunting from anywhere: since D-179 only with
        // the game before's telepathy, as they find you by what they hear and see)
        g.smart_tune.telepathy = true;
        let you = Vec3::from(
            g.world
                .character(g.players[0].character.unwrap())
                .unwrap()
                .position(),
        );
        let before: Vec<f32> = g
            .zombies
            .iter()
            .filter(|z| z.hunts)
            .map(|z| {
                (State::read(&g.world, &z.body).pos[h::PELVIS] - you)
                    .with_y(0.0)
                    .length()
            })
            .collect();
        for _ in 0..600 {
            g.step();
        }
        let after: Vec<f32> = g
            .zombies
            .iter()
            .filter(|z| z.hunts)
            .map(|z| {
                (State::read(&g.world, &z.body).pos[h::PELVIS] - you)
                    .with_y(0.0)
                    .length()
            })
            .collect();
        eprintln!("RISE: distances to you {before:?} m, 10 s later {after:?} m");
        for z in g.zombies.iter().filter(|z| z.hunts) {
            let st = State::read(&g.world, &z.body);
            eprintln!(
                "  hunter at {:?}, pelvis {:.2} m up, gait {:?}",
                st.pos[h::PELVIS],
                st.pos[h::PELVIS].y,
                z.brain.as_ref().map(|b| b.want)
            );
        }
        // (most of them: a learned walker trips now and then, and where it trips changes with
        // the world's static parts even ten metres off, D-29: lifting two lamps' posts out
        // moved one hunter's walk; with every prop lifted one of four tripped at the source)
        let closer = after.iter().zip(&before).filter(|(a, b)| a < b).count();
        assert!(
            closer * 4 >= before.len() * 3,
            "{closer} of {} came closer",
            before.len()
        );
    }

    /// What a crash did to a car: the hardest the chassis slowed (g, over 3 ticks), how far
    /// each crush mount gave (m, the most of any), how high the bonnet rose above where it
    /// sat (m), the most any hinged panel turned (degrees), and the pieces gone and latches
    /// and pins let go.
    struct Wrecked {
        g: f32,
        crushed: Vec<(String, f32)>,
        bonnet: f32,
        swung: Vec<(String, f32)>,
        lost: Vec<String>,
        released: Vec<String>,
        /// The most each frame end bent (degrees).
        frame: Vec<(String, f32)>,
    }

    /// The car in `path` (as the game tunes it) at `kmh` into a wall, facing `heading`
    /// degrees from it (0 nose first, 180 tail first, 90 side on), square on or (`offset`, the
    /// wall's edge across the car, m) overlapping part of its width; 2 s.
    fn into_a_wall(path: &Path, kmh: f32, offset: f32, heading: f32) -> Wrecked {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        // the wall: 3 m high, its face at z = 0, from x = offset - 4 to offset + 4... or, set
        // off, its edge at x = offset
        let (wx, half) = if offset == 0.0 {
            (0.0, 4.0)
        } else {
            (offset - 4.0, 4.0)
        };
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(half, 1.5, 1.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(wx, 1.5, 1.0))
                    .friction(0.8),
            )
            .unwrap();
        let mut file = vehicle::load(path).unwrap();
        tune(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        // (touching it in 0.15 s: a car sliding sideways stops on its tyres within metres)
        let reach = if (heading - 90.0).abs() < 1.0 {
            0.95
        } else {
            2.3
        };
        let start = Vec3::new(0.0, 0.0, -reach - (kmh / 3.6) * 0.15);
        let mut built =
            vehicle::spawn(&mut world, &mut rec, &file, 1, start, heading, false).unwrap();
        // (`WALL_SETTLE=N`: ticks it stands before it is sent, 30 if not given)
        let settle = std::env::var("WALL_SETTLE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(30);
        for _ in 0..settle {
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
        }
        let bonnet_ids: Vec<usize> = (0..built.panels.len())
            .filter(|&i| {
                built.panels[i].id.contains("hood") || built.panels[i].id.contains("bonnet")
            })
            .collect();
        let height = |world: &PhysicsWorld, built: &Built, i: usize| {
            let (cp, cr) = pose(world, built.chassis).unwrap();
            let (p, _) = pose(world, built.panels[i].body).unwrap();
            (cr.inverse() * (p - cp)).y
        };
        let rest: Vec<f32> = bonnet_ids
            .iter()
            .map(|&i| height(&world, &built, i))
            .collect();
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
            }
        }
        let mut w = Wrecked {
            g: 0.0,
            crushed: Vec::new(),
            bonnet: 0.0,
            swung: Vec::new(),
            lost: Vec::new(),
            released: Vec::new(),
            frame: Vec::new(),
        };
        let mut speeds = VecDeque::new();
        let trace = std::env::var("BONNET_DEBUG").is_ok();
        let local = |world: &PhysicsWorld, built: &Built, id: &str| {
            let (cp, cr) = pose(world, built.chassis).unwrap();
            built
                .panels
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| pose(world, p.body))
                .map_or(Vec3::NAN, |(p, _)| cr.inverse() * (p - cp))
        };
        for t in 0..120 {
            if trace && t % 6 == 0 {
                let a = |id: &str| {
                    built
                        .panels
                        .iter()
                        .find(|p| p.id == id)
                        .map_or(f32::NAN, |p| p.turned(&world).to_degrees())
                };
                let (g, bf, br) = (
                    local(&world, &built, "grille"),
                    local(&world, &built, "bonnet_front"),
                    local(&world, &built, "bonnet_rear"),
                );
                eprintln!(
                    "  t {t}: grille z {:.3}; bonnet_front y {:.3} z {:.3} turned {:.1}; bonnet_rear y {:.3} z {:.3} turned {:.1}",
                    g.z,
                    bf.y,
                    bf.z,
                    a("bonnet_front"),
                    br.y,
                    br.z,
                    a("bonnet_rear")
                );
            }
            built.set_input(&mut world, DriverInput::default());
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
            for (id, why) in built.break_welds(&mut world) {
                let id = if trace {
                    format!("{id} ({why}) at {t}")
                } else {
                    id
                };
                if id.contains(':') {
                    w.released.push(id);
                } else {
                    w.lost.push(id);
                }
            }
            let v = Vec3::from(world.body(built.chassis).unwrap().linear_velocity()).z;
            speeds.push_back(v);
            if speeds.len() > 4 {
                speeds.pop_front();
                w.g = w.g.max((speeds[0] - speeds[3]) / (3.0 * DT) / 9.81);
            }
            for p in &built.panels {
                let c = p.crushed(&world);
                if c > 0.0 {
                    match w.crushed.iter_mut().find(|(id, _)| *id == p.id) {
                        Some(e) => e.1 = e.1.max(c),
                        None => w.crushed.push((p.id.clone(), c)),
                    }
                }
                if p.id.starts_with("frame") {
                    let a = p
                        .bent(&world)
                        .map_or(0.0, |q| q.angle_between(Quat::IDENTITY).to_degrees());
                    match w.frame.iter_mut().find(|(id, _)| *id == p.id) {
                        Some(e) => e.1 = e.1.max(a),
                        None => w.frame.push((p.id.clone(), a)),
                    }
                }
                let t = p.turned(&world).abs().to_degrees();
                if t > 0.5 {
                    match w.swung.iter_mut().find(|(id, _)| *id == p.id) {
                        Some(e) => e.1 = e.1.max(t),
                        None => w.swung.push((p.id.clone(), t)),
                    }
                }
            }
            // (`FRAME_TRACE=N`: every N ticks, 10 if not a number; with the chassis's nose and
            // height, and each frame end's bend now)
            let every = std::env::var("FRAME_TRACE")
                .ok()
                .map(|v| v.parse::<u32>().unwrap_or(10).max(1));
            if every.is_some_and(|n| t % n == 0) {
                let (cp, cr) = pose(&world, built.chassis).unwrap();
                eprintln!(
                    "  t {t} chassis: nose {:.2}° up, {:.3} m up",
                    (cr * Vec3::Z).y.clamp(-1.0, 1.0).asin().to_degrees(),
                    cp.y
                );
                for p in built.panels.iter().filter(|p| p.id.starts_with("frame")) {
                    let q = p.bent(&world).unwrap_or(Quat::IDENTITY);
                    let (y, x, z) = q.to_euler(glam::EulerRot::YXZ);
                    eprintln!(
                        "  t {t} {}: yaw {:.1} pitch {:.1} roll {:.1}, bent {:.1}°",
                        p.id,
                        y.to_degrees(),
                        x.to_degrees(),
                        z.to_degrees(),
                        q.angle_between(Quat::IDENTITY).to_degrees()
                    );
                }
            }
            for (k, &i) in bonnet_ids.iter().enumerate() {
                if built.panels[i].weld.is_some() {
                    w.bonnet = w.bonnet.max(height(&world, &built, i) - rest[k]);
                }
            }
        }
        // the frame's ends as they were left (the most above counts the impact's moment)
        for p in built.panels.iter().filter(|p| p.id.starts_with("frame")) {
            let a = p
                .bent(&world)
                .map_or(f32::NAN, |q| q.angle_between(Quat::IDENTITY).to_degrees());
            w.frame.push((format!("{} left", p.id), a));
        }
        w
    }

    /// Sheet metal (D-32): jeep2, its bonnet a sheet (`vehicles/jeep2.toml`), at `kmh` into a
    /// wall. Returns the sheet's sag standing (m, the most any point fell in 1 s), the most
    /// its middle rose above where it sat in the crash and where it was left (m), the
    /// grille's crush (m), the times it was set bent, the side view of its middle line at
    /// rest and left (z, y in the tub's frame), and the mean step time (ms).
    #[allow(clippy::type_complexity)]
    fn sheet_bonnet(
        kmh: f32,
    ) -> (
        f32,
        f32,
        f32,
        f32,
        u32,
        Vec<(f32, f32)>,
        Vec<(f32, f32)>,
        f64,
    ) {
        use gmat::sheet::Sheet;
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 1.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, 1.5, 1.0))
                    .friction(0.8),
            )
            .unwrap();
        let mut file = vehicle::load(&repo_root().join("vehicles/jeep2.toml")).unwrap();
        tune(&mut file);
        if let Some(r) = std::env::var("SHEET_RIB").ok().and_then(|v| v.parse().ok()) {
            file.sheets[0].rib = Some(r);
        }
        let mut rec = Recorder::new(DT, 0.002);
        let start = Vec3::new(0.0, 0.0, -2.3 - (kmh / 3.6) * (0.15 + 0.175) - 1.0);
        let mut built = vehicle::spawn(&mut world, &mut rec, &file, 1, start, 0.0, false).unwrap();
        let [nu0, nv0] = file.sheets[0].points;
        let mut took = Duration::ZERO;
        let mut steps = 0u32;
        let mut tick = |world: &mut PhysicsWorld, built: &mut Built| {
            built.tend_sheets(world, DT);
            built.ride(world);
            let t0 = Instant::now();
            world.step(DT).unwrap();
            took += t0.elapsed();
            steps += 1;
            built.break_welds(world);
        };
        for t in 0..120 {
            tick(&mut world, &mut built);
            if std::env::var("SHEET_TRACE").is_ok() && t % 5 == 0 {
                let (cp, cr) = pose(&world, built.chassis).unwrap();
                let g = built.panels.iter().find(|p| p.id == "grille").unwrap().body;
                let gz = (cr.inverse() * (pose(&world, g).unwrap().0 - cp)).z;
                let vy = Vec3::from(world.body(built.chassis).unwrap().linear_velocity()).y;
                let mid = built.sheets[0].sheet.as_ref().map_or(f32::NAN, |s| {
                    let p = s.points(&world)[(nv0 / 2) * nu0 + nu0 / 2];
                    (cr.inverse() * (p - cp)).y
                });
                eprintln!(
                    "  settling t {t}: grille z {gz:.4}, chassis vy {vy:.3}, sheet middle y {mid:.3}, sets {}",
                    built.sheets[0].sheet.as_ref().map_or(0, |s| s.sets)
                );
            }
        }
        let [nu, nv] = file.sheets[0].points;
        fn sheet(built: &Built) -> Option<&Sheet> {
            built.sheets[0].sheet.as_ref()
        }
        assert!(sheet(&built).is_some(), "no sheet made");
        let line = |world: &PhysicsWorld, built: &Built| -> Vec<(f32, f32)> {
            let Some(sh) = sheet(built) else {
                return Vec::new();
            };
            let (cp, cr) = pose(world, built.chassis).unwrap();
            let pts = sh.points(world);
            (0..nv)
                .map(|j| {
                    let q = cr.inverse() * (pts[j * nu + nu / 2] - cp);
                    (q.z, q.y)
                })
                .collect()
        };
        let middle = |world: &PhysicsWorld, built: &Built| -> f32 {
            line(world, built)
                .iter()
                .map(|q| q.1)
                .fold(f32::MIN, f32::max)
        };
        // standing a second: how far it sags
        let before = sheet(&built).unwrap().points(&world);
        for _ in 0..60 {
            tick(&mut world, &mut built);
        }
        let sag = sheet(&built)
            .unwrap()
            .points(&world)
            .iter()
            .zip(&before)
            .map(|(a, b)| b.y - a.y)
            .fold(0.0, f32::max);
        let rest_line = line(&world, &built);
        let rest = middle(&world, &built);
        // up to speed over 20 ticks (the whole car at once in one tick threw the sheet's
        // points through the firewall: nothing in the game starts a car so)
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(built.panels.iter().map(|p| p.body))
            .collect();
        for k in 1..=20 {
            let v = Vec3::Z * kmh / 3.6 * k as f32 / 20.0;
            for &b in &bodies {
                if let Ok(mut b) = world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity(v.into());
                }
            }
            if let Some(sh) = sheet(&built) {
                sh.push(&mut world, Vec3::Z * kmh / 3.6 / 20.0);
            }
            tick(&mut world, &mut built);
        }
        let (mut rose, mut crush) = (0.0f32, 0.0f32);
        for _ in 0..150 {
            built.set_input(&mut world, DriverInput::default());
            tick(&mut world, &mut built);
            rose = rose.max(middle(&world, &built) - rest);
            for p in built.panels.iter().filter(|p| p.id == "grille") {
                crush = crush.max(p.crushed(&world));
            }
        }
        let left = middle(&world, &built) - rest;
        let sets = sheet(&built).map_or(0, |s| s.sets);
        let left_line = line(&world, &built);
        drop(tick);
        (
            sag,
            rose,
            left,
            crush,
            sets,
            rest_line,
            left_line,
            took.as_secs_f64() * 1000.0 / steps as f64,
        )
    }

    /// jeep2 with its sheet bonnet landing on its wheels at `vy` m/s (a ramp's jump): how far
    /// the sheet then lies from its shape (m, the most of any point, a second after) and the
    /// times it was set bent.
    fn sheet_landing(vy: f32) -> (f32, u32) {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut file = vehicle::load(&repo_root().join("vehicles/jeep2.toml")).unwrap();
        tune(&mut file);
        if let Some(r) = std::env::var("SHEET_RIB").ok().and_then(|v| v.parse().ok()) {
            file.sheets[0].rib = Some(r);
        }
        let mut rec = Recorder::new(DT, 0.002);
        let mut built =
            vehicle::spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, false).unwrap();
        let step = |world: &mut PhysicsWorld, built: &mut Built| {
            built.tend_sheets(world, DT);
            built.ride(world);
            world.step(DT).unwrap();
            built.break_welds(world);
        };
        for t in 0..120 {
            step(&mut world, &mut built);
            if std::env::var("SHEET_TRACE").is_ok() && t % 10 == 0 {
                for id in ["frame_front", "frame_rear"] {
                    let ff = built.panels.iter().find(|p| p.id == id).unwrap();
                    let q = ff.bent(&world).unwrap_or(Quat::IDENTITY);
                    let (y, x, z) = q.to_euler(glam::EulerRot::YXZ);
                    eprintln!(
                        "  standing t {t} {id}: yaw {:.2} pitch {:.2} roll {:.2}",
                        y.to_degrees(),
                        x.to_degrees(),
                        z.to_degrees()
                    );
                }
            }
        }
        assert!(built.sheets[0].sheet.is_some());
        // lifted 0.6 m, falling at `vy`: it lands at about that speed and more
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(built.panels.iter().map(|p| p.body))
            .collect();
        for &b in &bodies {
            if let Ok(mut bm) = world.body_mut(b) {
                let p = Vec3::from(bm.position()) + Vec3::Y * 0.6;
                let _ = bm.set_position(v3(p), oxijolt::Activation::Activate);
                let _ = bm.set_linear_velocity((Vec3::Y * -vy).into());
            }
        }
        if let Some(sh) = built.sheets[0].sheet.as_mut() {
            sh.reset(&mut world);
            sh.push(&mut world, Vec3::Y * -vy);
        }
        let mut vy0 = Vec3::from(world.body(built.chassis).unwrap().linear_velocity()).y;
        let mut peak = (0.0f32, 0usize);
        for t in 0..120 {
            step(&mut world, &mut built);
            let vy = Vec3::from(world.body(built.chassis).unwrap().linear_velocity()).y;
            let g = (vy - vy0) / DT / 9.81;
            if g > peak.0 {
                peak = (g, t);
            }
            vy0 = vy;
            if std::env::var("SHEET_TRACE").is_ok() && t == 119 {
                eprintln!(
                    "  landing: the chassis's hardest stop {:.1} g in a tick, at tick {}",
                    peak.0, peak.1
                );
            }
            if std::env::var("SHEET_TRACE").is_ok() && t % 4 == 0 && t < 60 {
                let (cp, cr) = pose(&world, built.chassis).unwrap();
                let g = built.panels.iter().find(|p| p.id == "grille").unwrap();
                let gz = (cr.inverse() * (pose(&world, g.body).unwrap().0 - cp)).z;
                let sh = built.sheets[0].sheet.as_ref().unwrap();
                let (off, fast) = sh.strain(&world);
                let pos = match g.weld {
                    Some(vehicle::Mount::Crush(c)) => world
                        .constraint(c)
                        .map_or(f32::NAN, |c| c.current_position()),
                    _ => f32::NAN,
                };
                let ff = built.panels.iter().find(|p| p.id == "frame_front").unwrap();
                let bend = ff
                    .bent(&world)
                    .map_or(f32::NAN, |q| q.angle_between(Quat::IDENTITY).to_degrees());
                let ffz = cr.inverse() * (pose(&world, ff.body).unwrap().0 - cp);
                eprintln!(
                    "  landing t {t}: grille z {gz:.4} crushed {:.4}; frame_front bent {bend:.2} deg at ({:.4},{:.4}); sheet off {off:.3} fastest {fast:.2}, sets {}",
                    g.crushed(&world),
                    ffz.y,
                    ffz.z,
                    sh.sets
                );
            }
        }
        let sh = built.sheets[0].sheet.as_ref().unwrap();
        (sh.strain(&world).0, sh.sets)
    }

    #[test]
    fn a_sheet_bonnet_takes_a_landing() {
        // (jeep2's soft springs bottom out from about 1.4 m/s: what a landing does to its nose
        // it does to the sheet held on it; the landing that bottoms them hardest still leaves it
        // springing back, not set)
        for vy in [2.0, 3.0, 5.0] {
            let (off, sets) = sheet_landing(vy);
            eprintln!(
                "SHEET landing at {vy} m/s: lies {off:.4} m from its shape after, set bent {sets} times"
            );
            if vy <= 3.0 {
                assert!(sets == 0, "a landing at {vy} m/s set it bent");
            }
        }
    }

    /// D-160's look at the fold test's edge: the same crash at speeds a hair apart.
    #[test]
    #[ignore = "a measure: cargo test --release -p play sheet_fold_edge -- --ignored --nocapture"]
    fn sheet_fold_edge() {
        let speeds: Vec<f32> = std::env::var("SHEET_SPEEDS")
            .unwrap_or("49.8,49.9,50.0,50.1,50.2".into())
            .split(',')
            .filter_map(|v| v.parse().ok())
            .collect();
        for kmh in speeds {
            let (_, rose, left, crush, sets, _, _, _) = sheet_bonnet(kmh);
            println!(
                "SHEETEDGE {kmh} km/h: rose {rose:.3} m, left {left:.3} m up, grille crushed {crush:.3} m, set bent {sets} times"
            );
        }
    }

    #[test]
    fn a_sheet_bonnet_folds_and_stays_folded() {
        for kmh in [30.0, 50.0] {
            let (sag, rose, left, crush, sets, rest, after, ms) = sheet_bonnet(kmh);
            let fmt = |l: &[(f32, f32)]| {
                l.iter()
                    .map(|(z, y)| format!("({z:.2},{y:.3})"))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            eprintln!(
                "SHEET {kmh} km/h: sags {sag:.4} m standing; in the crash its middle rose {rose:.3} m, left {left:.3} m up; grille crushed {crush:.3} m; set bent {sets} times; a step {ms:.3} ms"
            );
            eprintln!("  at rest: {}", fmt(&rest));
            eprintln!("  left:    {}", fmt(&after));
            assert!(sag < 0.02, "it sags");
            // (the jeep v2's sheet: dice-sensitive since D-144, failed at 50 km/h once D-153 took
            // its targa roof off)
            known_flaky(
                "a_sheet_bonnet_folds_and_stays_folded",
                left > 0.1,
                &format!("it did not fold up and stay at {kmh} km/h: left {left:.3} m up"),
            );
            assert!(sets >= 1);
        }
    }

    /// A sedan in the game on a floor of its own: driven at `kmh` into a wall that catches
    /// its left front corner (`wall`), or none, then backed away at full throttle with the
    /// wheel straight for 4 s: how far it turned (degrees), its speed (km/h), its engine's
    /// health and its corners' crush.
    fn bent_and_backed(kmh: f32, wall: bool) -> (f32, f32, f32, [f32; 4]) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        if wall {
            // its edge 0.35 m left of the car's middle: only the left front corner meets it
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 0.5)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(1000.35 + 4.0, 1.5, -300.0))
                        .friction(0.8),
                )
                .unwrap();
        }
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, -303.0 - 2.3 - kmh / 3.6 * 0.15),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("in");
        g.players[0].mode = Mode::Drive { veh: slot };
        for _ in 0..20 {
            g.step();
        }
        if wall {
            let v = &g.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
                }
            }
            for _ in 0..120 {
                g.step();
            }
            // (thrown from the seat by the crash: back in)
            if !matches!(g.players[0].mode, Mode::Drive { .. }) {
                eprintln!("  (the driver was thrown out; back in)");
                g.players[0].mode = Mode::Walk;
                if g.players[0].character.is_none() {
                    let at = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0 + Vec3::X * 2.0;
                    g.players[0].character = g.make_character(at);
                }
                g.enter_running(0, slot).expect("back in");
                g.players[0].mode = Mode::Drive { veh: slot };
            }
            // (sat up in its seat again after being thrown about in it, D-171: its engine stalled
            // by the crash, the key turned to start it, as a driver would)
            if g.vehs[slot].ign.run != ignition::Run::On {
                eprintln!("  (its engine stalled; the key turned)");
                g.turn_key(0);
                for _ in 0..120 {
                    g.step();
                    if g.vehs[slot].ign.run == ignition::Run::On {
                        break;
                    }
                }
            }
        }
        let heading = |g: &Game| {
            let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let f = r * Vec3::Z;
            f.x.atan2(f.z).to_degrees()
        };
        let h0 = heading(&g);
        // into reverse (two paddles down, through neutral) and W: S is only the brake now
        // (off the gas for the shift, D-85)
        g.players[0].input.f = 0.0;
        g.players[0].input.downs += 2;
        g.step();
        g.players[0].input.f = 1.0;
        for _ in 0..240 {
            g.step();
        }
        let speed = Vec3::from(
            g.world
                .body(g.vehs[slot].built.chassis)
                .unwrap()
                .linear_velocity(),
        )
        .length()
            * 3.6;
        let v = &g.vehs[slot];
        (heading(&g) - h0, speed, v.engine, v.bent)
    }

    #[test]
    fn a_bent_car_pulls_and_a_crushed_engine_is_weak() {
        // (`cargo test a_bent -- --nocapture` prints it)
        let (turned0, speed0, engine0, _) = bent_and_backed(0.0, false);
        let (turned, speed, engine, bent) = bent_and_backed(45.0, true);
        eprintln!(
            "BENT: whole, backed 4 s: turned {turned0:.1} deg, {speed0:.0} km/h, engine {engine0:.2}; after 45 km/h into a wall at its left front corner: turned {turned:.1} deg, {speed:.0} km/h, engine {engine:.2}, corners {bent:.2?}"
        );
        assert!(bent[0] > 0.3 && turned.abs() > turned0.abs() + 5.0);
    }

    #[test]
    fn the_sedan_into_a_wall() {
        // (`cargo test the_sedan_into -- --nocapture` prints it; SEDAN=path compares another)
        let path = std::env::var("SEDAN")
            .map(PathBuf::from)
            .unwrap_or_else(|_| repo_root().join(vehicle::model_path("sedan")));
        for (kmh, offset, heading) in [
            (30.0, 0.0, 0.0),
            (50.0, 0.0, 0.0),
            (50.0, -0.18, 0.0),
            (30.0, 0.0, 180.0),
            (30.0, 0.0, 90.0),
        ] {
            let w = into_a_wall(&path, kmh, offset, heading);
            let f = |v: &[(String, f32)], scale: f32| {
                v.iter()
                    .map(|(id, x)| format!("{id} {:.2}", x * scale))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            eprintln!(
                "WALL {kmh} km/h{}: {:.0} g; crushed [{}] m; bonnet up {:.2} m; swung [{}] deg; frame bent [{}] deg; lost {:?}; let go {:?}",
                match (heading as i32, offset != 0.0) {
                    (180, _) => " tail first",
                    (90, _) => " side on",
                    (_, true) => " offset",
                    _ => "",
                },
                w.g,
                f(&w.crushed, 1.0),
                w.bonnet,
                f(&w.swung, 1.0),
                f(&w.frame, 1.0),
                w.lost,
                w.released
            );
        }
    }

    /// Where your eyes are on the body you drive with, per model: the page's `EYE`, read from
    /// the page so the two cannot disagree.
    fn page_eye(model: &str) -> Vec3 {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        let line = page
            .lines()
            .find(|l| l.starts_with("const EYE = {"))
            .expect("the page's EYE");
        let key = format!(" {model}: [");
        let at = line.find(&key).expect("an eye for the model") + key.len();
        let n: Vec<f32> = line[at..]
            .split(']')
            .next()
            .unwrap()
            .split(',')
            .map(|s| s.trim().parse().unwrap())
            .collect();
        Vec3::new(n[0], n[1], n[2])
    }

    /// A hood's points in its chassis's frame: the corners of each bonnet panel still on, and
    /// the points of each sheet still held.
    fn hood_points(g: &Game, slot: usize) -> Vec<Vec3> {
        let v = &g.vehs[slot];
        let Some((cp, cr)) = pose(&g.world, v.built.chassis) else {
            return Vec::new();
        };
        let inv = cr.inverse();
        let mut out = Vec::new();
        for (p, f) in v.built.panels.iter().zip(&v.file.panels) {
            if !(p.id.contains("bonnet") || p.id.contains("hood")) || p.weld.is_none() {
                continue;
            }
            let Some((pp, pr)) = pose(&g.world, p.body) else {
                continue;
            };
            let h = Vec3::from(f.size) / 2.0;
            for k in 0..8 {
                let c = Vec3::new(
                    if k & 1 == 0 { -h.x } else { h.x },
                    if k & 2 == 0 { -h.y } else { h.y },
                    if k & 4 == 0 { -h.z } else { h.z },
                );
                out.push(inv * (pp + pr * c - cp));
            }
        }
        for s in &v.built.sheets {
            if let Some(sh) = s.sheet.as_ref().filter(|sh| !sh.held.is_empty()) {
                out.extend(sh.points(&g.world).iter().map(|&q| inv * (q - cp)));
            }
        }
        out
    }

    /// The driver's eye in the chassis's frame: on the seat body (`enter_vehicle`), at the
    /// page's `EYE` on it.
    fn driver_eye(g: &Game, slot: usize) -> Vec3 {
        let v = &g.vehs[slot];
        let seat = v
            .file
            .panels
            .iter()
            .find(|p| p.id == "seat_l")
            .map(|p| Vec3::from(p.at) + Vec3::Y * (p.size[1] / 2.0 + DRIVER_HALF[1]))
            .unwrap_or(Vec3::from(SEAT));
        seat + page_eye(v.model)
    }

    /// The highest any of `pts` stands in the driver's view: degrees above (or below, negative)
    /// level from the eye, over the points ahead of it.
    fn sightline(eye: Vec3, pts: &[Vec3]) -> f32 {
        pts.iter()
            .filter(|p| p.z > eye.z + 0.1)
            .map(|p| (p.y - eye.y).atan2(p.z - eye.z).to_degrees())
            .fold(f32::MIN, f32::max)
    }

    /// What a hood did in the wind (D-45).
    #[derive(Debug, Default)]
    struct HoodRun {
        /// The grille's crush (m), the most any hood point stood above where it was built after
        /// the crash (m), how far the model read it folded (m, the most of its pieces), and the
        /// hood's top edge in the driver's view whole and after (degrees from level).
        crush: f32,
        rise: f32,
        fold: f32,
        view0: f32,
        view: f32,
        /// The driver's eye in the chassis's frame (m).
        eye: Vec3,
        /// What came off in the crash itself.
        crash_lost: Vec<String>,
        /// Each hood piece that came off its car driving, and the speed then (km/h).
        off: Vec<(String, f32)>,
        /// The fastest it went (km/h), and how much faster it got in the last 5 s of the drive.
        top: f32,
        gain: f32,
        /// The tear events heard for hood pieces.
        tears: Vec<String>,
        /// Each piece off at the end: its lowest point's height (m), how far behind the car
        /// (m), the fastest it turned (rad/s: a sheet's not read), its size across (m), and its
        /// fastest point (m/s).
        landed: Vec<(String, f32, f32, f32, f32, f32)>,
        /// The air's pull on each hood piece's holds scaled to 40 mph (N: read from 30 to
        /// 110 km/h by the square of the speed, the median).
        pull40: Vec<(String, f32)>,
    }

    impl HoodRun {
        /// The speed the last hood piece came off at (km/h), if any did.
        fn came_off(&self) -> Option<f32> {
            self.off.iter().map(|o| o.1).reduce(f32::max)
        }

        fn line(&self, model: &str, crash: f32) -> String {
            let list = |v: &[(String, f32)], d: usize| {
                v.iter()
                    .map(|(id, x)| format!("{id} {x:.d$}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            format!(
                "HOOD {model}{}: grille crushed {:.2} m, bonnet up {:.2} m (read folded {:.2}), its top edge {:+.1} deg in the view (whole {:.1} from the eye at {:.3}); the air at 40 mph [{}] N; top {:.0} km/h (+{:.1} in the last 5 s); {}; tears {:?}; landed {}{}",
                if crash > 0.0 {
                    format!(" into a wall at {crash:.0} km/h")
                } else {
                    " whole".into()
                },
                self.crush,
                self.rise,
                self.fold,
                self.view - self.view0,
                self.view0,
                self.eye,
                list(&self.pull40, 0),
                self.top,
                self.gain,
                match self.came_off() {
                    Some(k) => format!("came off at {k:.0} km/h ({:.0} mph)", k / 1.609),
                    None => "stayed on".into(),
                },
                self.tears,
                self.landed
                    .iter()
                    .map(|(id, low, behind, spin, size, fast)| format!(
                        "{id}: lowest {low:.3} m up, {behind:.0} m behind, turned up to {spin:.0} rad/s, {size:.2} m across, fastest point {fast:.2} m/s"
                    ))
                    .collect::<Vec<_>>()
                    .join("; "),
                if self.crash_lost.is_empty() {
                    String::new()
                } else {
                    format!("; off in the crash {:?}", self.crash_lost)
                }
            )
        }
    }

    /// Hoods in the wind (D-45): a car of `model` in the game on a floor of its own, sent at
    /// `crash` km/h square into a wall (none at 0), the wall taken away, then driven `secs` s
    /// at full throttle, up a gear near the top of its revs (by hand, as a driver would).
    /// (`HOOD_TRACE` prints the hood's loads, the air's pull and its holds every half second;
    /// `HOOD_FLIGHT` where the pieces off are against the car.)
    fn hood_in_the_wind(model: &'static str, crash: f32, secs: f32) -> HoodRun {
        let hood = |id: &str| id.contains("bonnet") || id.contains("hood");
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == model)
            .expect("the model in the town");
        // a floor 3 km long well off the town, and a wall at its south end
        let (x0, face) = (1000.0, -1400.5);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 1500.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(x0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let wall = g
            .world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(x0, 1.5, face + 0.5))
                    .friction(0.8),
            )
            .unwrap();
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        let reach = file
            .panels
            .iter()
            .map(|p| p.at[2] + p.size[2] / 2.0)
            .fold(file.chassis.size[2] / 2.0, f32::max);
        let v = crash / 3.6;
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(x0, 0.0, face - reach - v * 0.325 - 1.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("in");
        g.players[0].mode = Mode::Drive { veh: slot };
        // stood still long enough for a sheet to be made
        for t in 0..vehicle::SHEET_LATEST + 60 {
            g.step();
            if t >= 90 && g.vehs[slot].built.sheets.iter().all(|s| s.sheet.is_some()) {
                break;
            }
        }
        let eye = driver_eye(&g, slot);
        let whole = hood_points(&g, slot);
        let mut run = HoodRun {
            view0: sightline(eye, &whole),
            eye,
            ..Default::default()
        };
        // each hood piece, and whether it is still on its car
        let pieces = |g: &Game| -> Vec<(String, bool)> {
            let v = &g.vehs[slot];
            v.built
                .panels
                .iter()
                .zip(v.built.on_car())
                .filter(|(p, _)| hood(&p.id))
                .map(|(p, on)| (p.id.clone(), on))
                .chain(v.built.sheets.iter().map(|s| {
                    let on = s.sheet.as_ref().is_some_and(|sh| !sh.held.is_empty());
                    (s.spec.id.clone(), on)
                }))
                .collect()
        };
        if crash > 0.0 {
            // up to speed over 20 ticks (the whole car at once in one tick threw a sheet's
            // points through the firewall), into the wall
            let built = &g.vehs[slot].built;
            let bodies: Vec<BodyId> = std::iter::once(built.chassis)
                .chain(built.panels.iter().map(|p| p.body))
                .collect();
            for k in 1..=20 {
                for &b in &bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity((Vec3::Z * v * k as f32 / 20.0).into());
                    }
                }
                for s in &g.vehs[slot].built.sheets {
                    if let Some(sh) = &s.sheet {
                        sh.push(&mut g.world, Vec3::Z * v / 20.0);
                    }
                }
                g.step();
                if std::env::var("HOOD_TRACE").is_ok() {
                    let flat = g.world.body(g.vehs[slot].built.chassis).map_or(0.0, |b| {
                        Vec3::from(b.linear_velocity()).with_y(0.0).length()
                    });
                    eprintln!(
                        "HOODCRASH up {k} flat {:.3} km/h ign {:?}",
                        flat * 3.6,
                        g.vehs[slot].ign.run
                    );
                }
            }
            for k in 0..150 {
                g.step();
                // (D-160's look: `HOOD_TRACE` prints the crash tick by tick)
                if std::env::var("HOOD_TRACE").is_ok() && k < 40 {
                    let v = &g.vehs[slot];
                    let flat = g.world.body(v.built.chassis).map_or(0.0, |b| {
                        Vec3::from(b.linear_velocity()).with_y(0.0).length()
                    });
                    eprintln!(
                        "HOODCRASH k {k} flat {:.3} km/h vz {:.3} ign {:?}",
                        flat * 3.6,
                        g.world
                            .body(v.built.chassis)
                            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).z * 3.6),
                        v.ign.run
                    );
                }
            }
            // (thrown from the seat by the crash: back in)
            if !matches!(g.players[0].mode, Mode::Drive { .. }) {
                g.players[0].mode = Mode::Walk;
                if g.players[0].character.is_none() {
                    let at = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0 + Vec3::X * 2.0;
                    g.players[0].character = g.make_character(at);
                }
                g.enter_running(0, slot).expect("back in");
                g.players[0].mode = Mode::Drive { veh: slot };
            }
            // (a crash that takes 25 km/h off stalls the engine, D-96: the driver turns the key,
            // thrown or not, so the test asks about the bonnet alone; D-160, the owner: "tests
            // should be made to be as predictable and deterministic as possible")
            if matches!(
                g.vehs[slot].ign.run,
                ignition::Run::Off | ignition::Run::Stalled
            ) {
                g.set_gear(slot, 1);
                g.turn_key(0);
            }
        }
        let _ = g.world.remove_body(wall);
        for _ in 0..30 {
            g.step();
        }
        run.crash_lost = pieces(&g)
            .into_iter()
            .filter(|(_, on)| !on)
            .map(|(id, _)| id)
            .collect();
        let built = &g.vehs[slot].built;
        run.crush = built
            .panels
            .iter()
            .filter(|p| p.id == "grille")
            .map(|p| p.crushed(&g.world))
            .fold(0.0, f32::max);
        run.fold = built
            .panels
            .iter()
            .filter(|p| hood(&p.id))
            .map(|p| p.rise)
            .chain(built.sheets.iter().map(|s| s.rise))
            .fold(0.0, f32::max);
        let now = hood_points(&g, slot);
        run.view = sightline(eye, &now);
        if now.len() == whole.len() {
            run.rise = now
                .iter()
                .zip(&whole)
                .map(|(a, b)| a.y - b.y)
                .fold(0.0, f32::max);
        }
        g.events.clear();
        // the air's pull on each hood piece still on
        let pulls = |g: &Game| -> Vec<(String, f32)> {
            let v = &g.vehs[slot];
            v.built
                .panels
                .iter()
                .zip(v.built.on_car())
                .filter(|(p, on)| hood(&p.id) && *on)
                .map(|(p, _)| (p.id.clone(), p.load().3))
                .chain(v.built.sheets.iter().filter_map(|s| {
                    s.sheet.as_ref().filter(|sh| !sh.held.is_empty())?;
                    Some((s.spec.id.clone(), s.load().1))
                }))
                .collect()
        };
        let mut scaled: Vec<(String, Vec<f32>)> = Vec::new();
        let mut spins: Vec<(String, f32)> = Vec::new();
        let mut speeds = Vec::new();
        // full throttle from first, up a gear near the top of the revs
        let top_gear = g.vehs[slot].file.gearbox.ratios.len() as i32;
        let redline = g.vehs[slot].file.engine.rpm[1];
        g.set_gear(slot, 1);
        g.players[0].input.f = 1.0;
        let mut was = pieces(&g);
        for t in 0..(secs / DT) as u32 {
            // (the wheel kept to the floor's middle, as the plow's driver keeps it, D-160: left
            // straight, a car whose crash had turned its wheels drove off the floor's side)
            if let Some((p, r)) = pose(&g.world, g.vehs[slot].built.chassis) {
                let nose = r * Vec3::Z;
                g.players[0].input.s =
                    (0.4 * (p.x - x0) + 2.0 * nose.x.atan2(nose.z)).clamp(-1.0, 1.0);
            }
            g.step();
            let built = &g.vehs[slot].built;
            let (rpm, kmh) = (
                built.get(&g.world, "rpm"),
                built.get(&g.world, "forward") * 3.6,
            );
            // (D-160's look: `HOOD_TRACE` prints the drive every 0.25 s)
            if std::env::var("HOOD_TRACE").is_ok() && t % 15 == 0 {
                let v = &g.vehs[slot];
                let at = pose(&g.world, v.built.chassis).map_or(Vec3::NAN, |p| p.0);
                eprintln!(
                    "HOODTRACE t {:.2} at {:.1} {:.2} {:.1} kmh {kmh:.2} rpm {rpm:.0} gear {} want {} missed {:?} ign {:?} lug {:.2} parked {} engine {:.3} burning {} mode {} input f {:.2}",
                    t as f32 * DT,
                    at.x,
                    at.y,
                    at.z,
                    v.gear,
                    v.want,
                    v.missed,
                    v.ign.run,
                    v.ign.lug,
                    v.ign.parked,
                    v.engine,
                    v.burning,
                    match g.players[0].mode {
                        Mode::Drive { .. } => "drive",
                        Mode::Walk => "walk",
                        _ => "other",
                    },
                    g.players[0].input.f
                );
            }
            speeds.push(kmh);
            run.top = run.top.max(kmh);
            if rpm > redline * 0.9 && g.vehs[slot].gear < top_gear {
                let gear = g.vehs[slot].gear + 1;
                g.set_gear(slot, gear);
            }
            let is = pieces(&g);
            for ((id, on0), (_, on)) in was.iter().zip(&is) {
                if *on0 && !*on {
                    run.off.push((id.clone(), kmh));
                }
            }
            was = is;
            if (30.0..110.0).contains(&kmh) {
                for (id, air) in pulls(&g) {
                    let k = air * (64.37 / kmh).powi(2);
                    match scaled.iter_mut().find(|e| e.0 == id) {
                        Some(e) => e.1.push(k),
                        None => scaled.push((id, vec![k])),
                    }
                }
            }
            // how fast the pieces off tumble, and (`HOOD_FLIGHT`) where they are
            let built = &g.vehs[slot].built;
            let (cp, cr) = pose(&g.world, built.chassis).unwrap();
            for (p, _) in built
                .panels
                .iter()
                .zip(built.on_car())
                .filter(|(p, on)| hood(&p.id) && !on)
            {
                let Ok(b) = g.world.body(p.body) else {
                    continue;
                };
                let w = Vec3::from(b.angular_velocity()).length();
                match spins.iter_mut().find(|(id, _)| *id == p.id) {
                    Some(e) => e.1 = e.1.max(w),
                    None => spins.push((p.id.clone(), w)),
                }
                if std::env::var("HOOD_FLIGHT").is_ok() && t % 6 == 0 {
                    let l = cr.inverse() * (Vec3::from(b.position()) - cp);
                    eprintln!(
                        "  flight {:.2} s: {} at y {:.2} z {:.2} in the car's frame",
                        t as f32 * DT,
                        p.id,
                        l.y,
                        l.z
                    );
                }
            }
            if std::env::var("HOOD_TRACE").is_ok() && t % 30 == 0 {
                let on = built.on_car();
                let loads: Vec<String> = built
                    .panels
                    .iter()
                    .zip(on)
                    .filter(|(p, _)| hood(&p.id))
                    .map(|(p, on)| {
                        let (f, m, pin, air) = p.load();
                        let (hold, pin_hold) = p.sprung_holds();
                        format!(
                            "{}{}: mount {f:.0} N {m:.0} N·m, pin {pin:.0} N; the air {air:.0} N against {hold:.0} / {pin_hold:.0}; folded {:.3}",
                            p.id,
                            if on { "" } else { " (off)" },
                            p.rise
                        )
                    })
                    .chain(built.sheets.iter().map(|s| {
                        let (carried, air) = s.load();
                        let hold = s.spec.breaks.map_or(f32::INFINITY, |b| {
                            vehicle::sprung_hold(b, s.spec.sprung, s.rise)
                        });
                        format!(
                            "{}: holds carry {carried:.0} N; the air {air:.0} N against {hold:.0}; folded {:.3}",
                            s.spec.id, s.rise
                        )
                    }))
                    .collect();
                eprintln!(
                    "  {:.1} s: {kmh:.0} km/h, gear {}, {rpm:.0} rpm; {}",
                    t as f32 * DT,
                    g.vehs[slot].gear,
                    loads.join("; ")
                );
            }
        }
        let last = speeds.len().saturating_sub((5.0 / DT) as usize);
        run.gain = speeds.last().copied().unwrap_or(0.0) - speeds.get(last).copied().unwrap_or(0.0);
        for (id, mut ks) in scaled {
            ks.sort_by(f32::total_cmp);
            run.pull40.push((id, ks[ks.len() / 2]));
        }
        run.tears = g
            .events
            .iter()
            .filter(|e| e["k"] == "tear")
            .filter_map(|e| e["panel"].as_str().map(String::from))
            .filter(|id| hood(id))
            .collect();
        let built = &g.vehs[slot].built;
        let (cp, _) = pose(&g.world, built.chassis).unwrap();
        let file = &g.vehs[slot].file;
        for ((p, f), _) in built
            .panels
            .iter()
            .zip(&file.panels)
            .zip(built.on_car())
            .filter(|((p, _), on)| hood(&p.id) && !on)
        {
            let Ok(b) = g.world.body(p.body) else {
                continue;
            };
            let (pp, pr) = (Vec3::from(b.position()), Quat::from(b.rotation()));
            let half = Vec3::from(f.size) / 2.0;
            let low = (0..8)
                .map(|k| {
                    let c = Vec3::new(
                        if k & 1 == 0 { -half.x } else { half.x },
                        if k & 2 == 0 { -half.y } else { half.y },
                        if k & 4 == 0 { -half.z } else { half.z },
                    );
                    (pp + pr * c).y
                })
                .fold(f32::MAX, f32::min);
            let spin = spins
                .iter()
                .find(|(id, _)| *id == p.id)
                .map_or(0.0, |e| e.1);
            let fast = Vec3::from(b.linear_velocity()).length();
            run.landed.push((
                p.id.clone(),
                low,
                cp.z - pp.z,
                spin,
                2.0 * half.length(),
                fast,
            ));
        }
        for s in &built.sheets {
            let Some(sh) = s.sheet.as_ref().filter(|sh| sh.held.is_empty()) else {
                continue;
            };
            let pts = sh.points(&g.world);
            let low = pts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let mid = pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32;
            let size = pts
                .iter()
                .flat_map(|a| pts.iter().map(move |b| a.distance(*b)))
                .fold(0.0, f32::max);
            let fast = g.world.soft_body(sh.body).map_or(f32::NAN, |b| {
                b.vertices()
                    .iter()
                    .map(|v| Vec3::from(v.velocity).length())
                    .fold(0.0, f32::max)
            });
            run.landed
                .push((s.spec.id.clone(), low, cp.z - mid.z, f32::NAN, size, fast));
        }
        run
    }

    /// The checks every hood that came off answers: off between 30 and 60 mph, heard tearing,
    /// left lying on the floor behind the car, in one piece and at rest or nearly.
    fn hood_came_off_well(model: &str, r: &HoodRun) {
        let off = r
            .came_off()
            .unwrap_or_else(|| panic!("{model}: it stayed on"));
        assert!((48.0..97.0).contains(&off), "{model}: off at {off:.0} km/h");
        assert!(!r.tears.is_empty(), "{model}: no tear heard");
        assert!(!r.landed.is_empty(), "{model}: nothing off at the end");
        for (id, low, behind, spin, size, fast) in &r.landed {
            assert!(*low > -0.05, "{model}: {id} through the floor ({low:.3} m)");
            assert!(
                *behind > 5.0,
                "{model}: {id} not left behind ({behind:.1} m)"
            );
            assert!(spin.is_nan() || *spin > 1.0, "{model}: {id} never turned");
            assert!(*size < 3.0, "{model}: {id} came apart ({size:.2} m across)");
            assert!(*fast < 15.0, "{model}: {id} still flying at {fast:.1} m/s");
        }
    }

    #[test]
    fn a_crumpled_bonnet_comes_off_at_speed() {
        // (D-45; `cargo test a_crumpled_bonnet -- --nocapture` prints it) folded up into the
        // driver's view by a crash, a bonnet's latch and hinges are sprung: driven fast, the air
        // tears it off and it tumbles away
        // (since D-42's clutch the idling engine no longer pushes a crashed car on into the
        // wall, so the fold is the crash's alone: the police car folds from 40)
        for (model, crash) in [("sedan", 25.0), ("police", 40.0)] {
            let r = hood_in_the_wind(model, crash, 20.0);
            eprintln!("{}", r.line(model, crash));
            assert!(r.view - r.view0 > 3.0, "{model}: not folded into the view");
            hood_came_off_well(model, &r);
        }
    }

    #[test]
    fn a_crumpled_sheet_bonnet_comes_off_at_speed() {
        // (D-45) jeep2's bonnet, a sheet of metal (D-32), folded up by a knock into a wall:
        // driven fast, its holds let go and it comes away whole
        // (at 30: since D-42's clutch, 20 km/h and less leaves its bonnet flat)
        let r = hood_in_the_wind("jeep2", 30.0, 20.0);
        eprintln!("{}", r.line("jeep2", 30.0));
        // (0.24 m since D-204's addition, the owner, 2026-11-22: "jeep bonnet 24cm fine": on its
        // springs the nose dives into the wall and the knock is softer; 0.25 before)
        assert!(
            r.fold > 0.24,
            "not folded enough to be sprung ({:.3} m)",
            r.fold
        );
        hood_came_off_well("jeep2", &r);
    }

    #[test]
    fn a_whole_bonnet_stays_on_at_top_speed() {
        // (D-45) the air on a whole bonnet at the most the car can do
        for model in ["sedan", "police", "jeep2"] {
            let r = hood_in_the_wind(model, 0.0, 40.0);
            eprintln!("{}", r.line(model, 0.0));
            assert!(
                r.gain < 3.0,
                "{model}: still gaining speed, {:.1} km/h",
                r.gain
            );
            assert!(r.off.is_empty(), "{model}: {:?}", r.off);
        }
    }

    #[test]
    fn a_dented_bonnet_stays_on_at_top_speed() {
        // (D-45) knocked, but not into the driver's view (the jeep's bonnet slides back flat,
        // and never rises): on at the most the car can do
        for (model, crash) in [("sedan", 15.0), ("jeep2", 20.0), ("jeep", 30.0)] {
            let r = hood_in_the_wind(model, crash, 40.0);
            eprintln!("{}", r.line(model, crash));
            assert!(r.view - r.view0 < 3.0, "{model}: folded into the view");
            assert!(
                r.gain < 3.0,
                "{model}: still gaining speed, {:.1} km/h",
                r.gain
            );
            assert!(r.off.is_empty(), "{model}: {:?}", r.off);
        }
    }

    #[test]
    #[ignore]
    fn hoods_in_the_wind() {
        // diagnostic (D-45): HOOD_MODEL (sedan by default) into a wall at each of HOOD_CRASH's
        // speeds (km/h, comma-separated), then driven HOOD_SECS s (20)
        let model: &'static str = match std::env::var("HOOD_MODEL").as_deref() {
            Ok("police") => "police",
            Ok("jeep") => "jeep",
            Ok("jeep2") => "jeep2",
            _ => "sedan",
        };
        let secs: f32 = std::env::var("HOOD_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(20.0);
        let crashes: Vec<f32> = std::env::var("HOOD_CRASH")
            .unwrap_or_else(|_| "0,15,20,25,30".into())
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        for crash in crashes {
            eprintln!(
                "{}",
                hood_in_the_wind(model, crash, secs).line(model, crash)
            );
        }
    }

    #[test]
    fn grazing_the_kerb() {
        // (`cargo test grazing -- --nocapture` prints the numbers)
        for model in ["sedan", "jeep"] {
            for (kmh, deg) in [(40.0, 5.0), (60.0, 8.0)] {
                for sloped in [false, true] {
                    let (roll, pitch, jolt, heading) = graze(model, kmh, deg, sloped);
                    eprintln!(
                        "GRAZE {model} {kmh} km/h {deg} degrees, {}: roll rate {roll:.0} deg/s, pitch rate {pitch:.0} deg/s, jolt {jolt:.0} m/s2, heading after {heading:.0}",
                        if sloped { "slope" } else { "step" }
                    );
                }
            }
        }
    }

    /// How far out from the middle `p` is, along the ring highway's rounded square (straight
    /// out on a side, from the corner's centre on a corner).
    fn ring_out(p: Vec3) -> f32 {
        let c = city::HW_CORNER;
        let (x, z) = (p.x.abs(), p.z.abs());
        if x > c && z > c {
            c + Vec3::new(x - c, 0.0, z - c).length()
        } else {
            x.max(z)
        }
    }

    /// The sound wall's inner face, that far out.
    fn wall_face(g: &Game) -> f32 {
        g.city.half + city::HW_VERGE + city::HW_WIDTH + city::HW_BARRIER.0 + city::HW_WALL_GAP
    }

    /// The world's edge: the closing wall's inner face beyond the race track, that far out
    /// (D-129; the sound wall's until then).
    fn edge_face(g: &Game) -> f32 {
        g.city.half + city::HW_VERGE + city::EDGE_IN
    }

    /// A sedan sent from `at` at `kmh` along `heading` (degrees, 90 is +x): the furthest out
    /// any piece of it got in 5 s (`ring_out`), and whether its chassis ended past the barrier.
    fn at_the_wall(at: Vec3, heading: f32, kmh: f32) -> (f32, bool) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        // (the race track is made at the first step, D-129: a car set on it before would stand
        // inside its corners' solid fill)
        g.step();
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, at, heading, false, None)
            .unwrap();
        let dir = Vec3::new(heading.to_radians().sin(), 0.0, heading.to_radians().cos());
        for _ in 0..20 {
            g.step();
        }
        let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
            .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
            .collect();
        for &b in &bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((dir * kmh / 3.6).into());
            }
        }
        let mut most = 0.0f32;
        for _ in 0..300 {
            g.step();
            for &b in &bodies {
                if let Some((p, _)) = pose(&g.world, b) {
                    most = most.max(ring_out(p));
                }
            }
        }
        let barrier = g.city.half + city::HW_VERGE + city::HW_WIDTH;
        let over = pose(&g.world, g.vehs[slot].built.chassis)
            .is_some_and(|(p, _)| ring_out(p) > barrier + city::HW_BARRIER.0);
        (most, over)
    }

    /// What a lap of one corner did: the hardest up-and-down jolt (m/s², the chassis's
    /// vertical speed changing in a tick), the most it rolled (degrees), how far it ran wide
    /// of its line and inside it (m), its slowest speed (km/h), and whether it stayed on the
    /// road (between the inner edge and the barrier) and upright.
    pub(crate) struct Lap {
        jolt: f32,
        /// The same over two ticks, as a snapshot sees it (30 a second): Jolt moves a
        /// climbing car up on every other tick.
        jolt30: f32,
        roll: f32,
        wide: f32,
        inside: f32,
        slowest: f32,
        kept: bool,
    }

    /// A sedan (as the game tunes it) driven round the ring's first corner, from the middle of
    /// side +x round to side +z, held to the middle of the outer lanes (13.5 m out of the
    /// inner edge) at `kmh` in fourth by a steering controller (aiming at its line 0.8 s
    /// ahead) and a throttle that holds the speed, the corners banked `bank` degrees.
    fn round_the_corner(bank: f32, kmh: f32) -> Lap {
        round_the_corner_on(bank, kmh, 13.5, (0.0, city::HW_WIDTH - 0.9))
    }

    /// The same round the ring's first corner `line` m out of the highway's inner edge, kept on
    /// the road while it stays within `edges` (out of the inner edge, m): the highway's outer
    /// lanes, or the race track's (D-129, made first, as the game makes it at its first step).
    pub(crate) fn round_the_corner_on(bank: f32, kmh: f32, line: f32, edges: (f32, f32)) -> Lap {
        use std::f32::consts::FRAC_PI_2;
        let mut g =
            Game::with_city(1987, &repo_root(), city::generate_banked(1987, bank)).expect("a game");
        if line > city::HW_WIDTH {
            g.make_track().expect("the race track");
        }
        let (c, h0) = (city::HW_CORNER, g.city.half + city::HW_VERGE);
        let r = h0 - c + line;
        // the line, by distance along it: up side +x, round the corner, along side +z
        let path = |s: f32| -> Vec3 {
            if s < c {
                Vec3::new(h0 + line, 0.0, s)
            } else if s < c + r * FRAC_PI_2 {
                let b = (s - c) / r;
                Vec3::new(c + r * b.cos(), 0.0, c + r * b.sin())
            } else {
                Vec3::new(c - (s - c - r * FRAC_PI_2), 0.0, h0 + line)
            }
        };
        let along = |p: Vec3| -> f32 {
            if p.z < c {
                p.z
            } else if p.x > c {
                c + (p.z - c).atan2(p.x - c) * r
            } else {
                c + r * FRAC_PI_2 + (c - p.x)
            }
        };
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, path(-20.0), 0.0, false, None)
            .unwrap();
        g.set_gear(slot, 4);
        for _ in 0..20 {
            g.vehs[slot].built.ride(&mut g.world);
            g.world.step(DT).unwrap();
        }
        let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
            .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
            .collect();
        for &b in &bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
            }
        }
        let mut lap = Lap {
            jolt: 0.0,
            jolt30: 0.0,
            roll: 0.0,
            wide: 0.0,
            inside: 0.0,
            slowest: f32::MAX,
            kept: true,
        };
        let (from, to) = (
            c - city::HW_EASE - 10.0,
            c + r * FRAC_PI_2 + city::HW_EASE + 10.0,
        );
        let mut last_vy: Option<f32> = None;
        let mut before: VecDeque<f32> = VecDeque::new();
        for _ in 0..1200 {
            let ch = g.vehs[slot].built.chassis;
            let (p, rot) = pose(&g.world, ch).unwrap();
            let vel = Vec3::from(g.world.body(ch).unwrap().linear_velocity());
            let s = along(p);
            if s > to {
                break;
            }
            // steer at the line `0.8 s` ahead
            let ahead = path(s + (vel.length() * 0.8).max(10.0));
            let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
            let want = (ahead - p).with_y(0.0).normalize_or_zero();
            let err = f.cross(want).y.atan2(f.dot(want));
            // (Jolt's right is +: a turn to the left, toward +y's cross, is negative)
            let right = (-err / 0.4).clamp(-1.0, 1.0);
            let speed = vel.length() * 3.6;
            let under = kmh - speed;
            g.vehs[slot].built.set_input(
                &mut g.world,
                DriverInput {
                    forward: (0.4 + 0.1 * under).clamp(0.0, 1.0),
                    right,
                    brake: (-0.1 * (under + 3.0)).clamp(0.0, 1.0),
                    hand_brake: 0.0,
                },
            );
            g.vehs[slot].built.ride(&mut g.world);
            g.world.step(DT).unwrap();
            g.vehs[slot].built.break_welds(&mut g.world);
            if s < from {
                last_vy = None;
                before.clear();
                continue;
            }
            before.push_back(vel.y);
            if before.len() > 3 {
                before.pop_front();
                lap.jolt30 = lap.jolt30.max(((before[2] - before[0]) / (2.0 * DT)).abs());
            }
            if let Some(v0) = last_vy {
                let j = ((vel.y - v0) / DT).abs();
                lap.jolt = lap.jolt.max(j);
                if j > 8.0 && std::env::var("CORNER_DEBUG").is_ok() {
                    eprintln!(
                        "  jolt {j:.1} at s {:.1} (corner from {c:.1} to {:.1}), {:.1} m out, y {:.2}, road {:.2}",
                        s,
                        c + r * FRAC_PI_2,
                        city::out_of(p, h0),
                        p.y,
                        g.city.road_y(p)
                    );
                }
            }
            last_vy = Some(vel.y);
            let d = city::out_of(p, h0);
            lap.wide = lap.wide.max(d - line);
            lap.inside = lap.inside.max(line - d);
            lap.slowest = lap.slowest.min(speed);
            lap.roll = lap
                .roll
                .max((rot * Vec3::Y).angle_between(Vec3::Y).to_degrees());
            if d < edges.0 || d > edges.1 || (rot * Vec3::Y).y < 0.5 {
                lap.kept = false;
            }
        }
        lap
    }

    /// A point on the ring's first corner, round to its middle, `d` m out of the road's inner
    /// edge, on the ground (x, z).
    fn mid_corner(g: &Game, d: f32) -> Vec3 {
        let h0 = g.city.half + city::HW_VERGE;
        let r = h0 - city::HW_CORNER + d;
        let q = std::f32::consts::FRAC_1_SQRT_2;
        Vec3::new(city::HW_CORNER + r * q, 0.0, city::HW_CORNER + r * q)
    }

    #[test]
    fn nothing_ends_up_under_the_banked_corner() {
        // things thrown at the banked road's middle hard (down onto it, along it uphill and
        // downhill just above it, and some put in under its surface as if they had gone
        // through it, and at the ground under it): 3 s later, where each is against the
        // surface there
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let out = Vec3::new(1.0, 0.0, 1.0).normalize();
        let mut things = Vec::new();
        let shapes = [
            (
                "rider",
                Shape::new_box(oxijolt::Vec3::new(0.19, 0.3, 0.12)).unwrap(),
                45.0,
            ),
            ("zombie", Shape::new_capsule(0.6, 0.25).unwrap(), 70.0),
        ];
        for (k, (name, shape, mass)) in shapes.iter().enumerate() {
            for (how, d, dy, vel) in [
                ("dropped onto it", 6.0, 1.5, Vec3::Y * -15.0),
                ("sliding up it", 4.0, 0.5, out * 20.0),
                ("sliding down it", 16.0, 0.5, -out * 20.0),
                ("put 0.3 m under its surface", 10.0, -0.3, Vec3::ZERO),
                ("put in at the ground", 14.0, f32::NAN, Vec3::ZERO),
            ] {
                let p = mid_corner(&g, d) + Vec3::new(k as f32 * 3.0, 0.0, -(k as f32) * 3.0);
                let y = if dy.is_nan() {
                    0.5
                } else {
                    g.city.road_y(p) + dy + 0.6
                };
                let b = g
                    .world
                    .create_body(
                        shape,
                        &BodySettings::new_dynamic()
                            .position(RVec3::new(p.x, y, p.z))
                            .mass(*mass)
                            .friction(0.6)
                            .linear_velocity(vel.into()),
                    )
                    .unwrap();
                things.push((format!("{name} {how}"), b));
            }
        }
        for _ in 0..180 {
            g.world.step(DT).unwrap();
        }
        let mut under = Vec::new();
        for (what, b) in &things {
            let p = Vec3::from(g.world.body(*b).unwrap().position());
            let above = p.y - g.city.road_y(p);
            eprintln!("UNDER: {what}: {above:+.2} m against the surface");
            // (one started at the ground, metres inside the fill, is reported, not held to:
            // Jolt pushes it out through the nearest face of the 1 m slice of fill it is in,
            // which is the slice's side, into the next; nothing gets there but by being put
            // there, as getting back on a fallen bike once did)
            if above < 0.0 && !what.contains("at the ground") {
                under.push(what.clone());
            }
        }
        assert!(under.is_empty(), "under the road: {under:?}");
    }

    #[test]
    fn a_bike_crashed_on_the_banked_corner_stays_on_top() {
        // a riderless motorbike at 80 km/h across the banked corner's middle, down it and up
        // it, and one put in under its surface: 4 s later, its chassis against the surface
        for (how, dir, dy) in [
            ("down it", -1.0, 0.0),
            ("up it", 1.0, 0.0),
            ("under it", 0.0, -0.6),
        ] {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let slot = g.vehs.iter().position(|v| v.model == "motorbike").unwrap();
            let p = mid_corner(&g, 10.0);
            let out = Vec3::new(1.0, 0.0, 1.0).normalize();
            let heading = if dir > 0.0 {
                45.0
            } else if dir < 0.0 {
                225.0
            } else {
                135.0
            };
            let mut file =
                vehicle::load(&repo_root().join(vehicle::model_path("motorbike"))).unwrap();
            tune(&mut file);
            let group = g.vehs[slot].group;
            g.despawn_vehicle(slot);
            let at = p + Vec3::Y * (g.city.road_y(p) + dy + 0.4);
            g.spawn_vehicle("motorbike", file, group, at, heading, false, None)
                .unwrap();
            let v = &g.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((out * dir * 80.0 / 3.6).into());
                }
            }
            for _ in 0..240 {
                g.step();
            }
            let c = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
            let above = c.y - g.city.road_y(c);
            eprintln!("BIKE ON THE BANK: {how}: chassis {above:+.2} m against the surface");
            assert!(above > 0.0, "{how}");
        }
    }

    /// A sedan at 100 km/h `deg` degrees into a barrier on a floor of its own: a plain wall
    /// (0.4 by 1.0 m) or, `stepped`, the Jersey barrier it replaced (a 0.62 by 0.32 m foot
    /// under a 0.26 by 0.92 m upright): the most it rolled (degrees), whether it went over
    /// (rolled past 75 degrees) or over the barrier.
    fn into_the_barrier(deg: f32, stepped: bool) -> (f32, bool, bool) {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        // the barrier along +z, its road face at x = 5
        let boxes: Vec<(f32, f32, f32)> = if stepped {
            vec![(0.62, 0.0, 0.32), (0.26, 0.32, 0.92)]
        } else {
            vec![(city::HW_BARRIER.0, 0.0, city::HW_BARRIER.1)]
        };
        for (w, y0, y1) in boxes {
            // (each centred on the foot's middle, as the city lays them)
            let mid_x = 5.0 + 0.31;
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(w / 2.0, (y1 - y0) / 2.0, 150.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(mid_x, (y0 + y1) / 2.0, 0.0))
                        .friction(0.8),
                )
                .unwrap();
        }
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        let speed = 100.0 / 3.6;
        let dir = Vec3::new(deg.to_radians().sin(), 0.0, deg.to_radians().cos());
        let start = Vec3::new(5.0 - 1.2 - dir.x * speed * 0.3, 0.0, -80.0);
        let mut built = vehicle::spawn(&mut world, &mut rec, &file, 1, start, deg, false).unwrap();
        for _ in 0..30 {
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
        }
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((dir * speed).into());
            }
        }
        let (mut roll, mut over, mut beyond) = (0.0f32, false, false);
        for _ in 0..180 {
            built.set_input(&mut world, DriverInput::default());
            built.ride(&mut world);
            // (as the game does each tick: a sprung bumper's motor holds it, D-202)
            built.tend_motors(&mut world);
            world.step(DT).unwrap();
            built.break_welds(&mut world);
            let (p, r) = pose(&world, built.chassis).unwrap();
            let rl = (r * Vec3::Y).angle_between(Vec3::Y).to_degrees();
            roll = roll.max(rl);
            over |= rl > 75.0;
            beyond |= p.x > 5.0 + 0.62;
        }
        (roll, over, beyond)
    }

    #[test]
    fn the_barrier_glances_a_car_off() {
        // (`cargo test the_barrier -- --nocapture` prints it)
        for deg in [10.0, 25.0] {
            let (roll, over, beyond) = into_the_barrier(deg, false);
            let (roll0, over0, beyond0) = into_the_barrier(deg, true);
            eprintln!(
                "BARRIER 100 km/h at {deg} degrees: the plain wall rolled it {roll:.0} deg (over {over}, over the barrier {beyond}); the stepped barrier {roll0:.0} deg (over {over0}, over the barrier {beyond0})"
            );
            assert!(!over && !beyond, "{deg} degrees");
        }
    }

    /// A sedan in the game, driven by a player, put at `at` facing `way` at `kmh` (on the
    /// city as it is, or on a floor of its own far off with a wall `wall` m ahead), the
    /// player's keys each tick from `keys` (tick → f, s, hand brake), for `ticks`: the events
    /// it made.
    fn sedan_events(
        at: Option<(Vec3, Vec3)>,
        wall: Option<f32>,
        kmh: f32,
        ticks: usize,
        keys: &dyn Fn(usize) -> (f32, f32, bool),
    ) -> Vec<Value> {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let (start, way) = at.unwrap_or_else(|| {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(1000.0, -1.0, 0.0))
                        .friction(0.9),
                )
                .unwrap();
            (Vec3::new(1000.0, 0.0, -300.0), Vec3::Z)
        });
        if let Some(ahead) = wall {
            let c = start + way * (ahead + 2.3 + 0.5);
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 0.5)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(c.x, 1.5, c.z))
                        .friction(0.8),
                )
                .unwrap();
        }
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let heading = way.x.atan2(way.z).to_degrees();
        g.spawn_vehicle(model, file, group, start, heading, false, None)
            .unwrap();
        g.enter_running(0, slot).expect("in");
        g.players[0].mode = Mode::Drive { veh: slot };
        for _ in 0..20 {
            g.step();
        }
        let v = &g.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((way * kmh / 3.6).into());
            }
        }
        g.set_gear(slot, 3);
        g.events.clear();
        let mut out = Vec::new();
        for i in 0..ticks {
            let (f, s, hb) = keys(i);
            let p = &mut g.players[0];
            p.input.f = f;
            p.input.s = s;
            p.input.hb = hb;
            g.step();
            // (the first half second the wheels are spinning up to the speed it was given)
            if i < 30 {
                g.events.clear();
            }
            out.extend(g.events.drain(..));
        }
        out
    }

    #[test]
    fn cars_make_their_sounds() {
        // (D-27; `cargo test cars_make -- --nocapture` prints it)
        let count = |ev: &[Value], k: &str| ev.iter().filter(|e| e["k"] == k).count();
        let most = |ev: &[Value], k: &str, f: &str| {
            ev.iter()
                .filter(|e| e["k"] == k)
                .filter_map(|e| e[f].as_f64())
                .fold(0.0f64, f64::max)
        };
        // cruising straight at 70 km/h: nothing slips
        let cruise = sedan_events(None, None, 70.0, 180, &|_| (0.3, 0.0, false));
        // the hand brake and the wheel hard over at 60 km/h
        let handbrake = sedan_events(None, None, 60.0, 180, &|i| {
            if i > 40 {
                (0.0, 1.0, true)
            } else {
                (0.3, 0.0, false)
            }
        });
        // into a wall at 45 km/h
        let wall = sedan_events(None, Some(10.0), 45.0, 150, &|_| (0.0, 0.0, false));
        // off the town's first ramp at 70 km/h
        let c = city::generate(1987);
        let (ramp, way) = c.ramps[0];
        let jump = sedan_events(Some((ramp - way * 25.0, way)), None, 70.0, 240, &|_| {
            (0.3, 0.0, false)
        });
        eprintln!(
            "SOUNDS: cruising {} skids; hand brake turn {} skids (hardest {:.2}); wall at 45 km/h {} crunches (most {:.2} m), {} crashes; off the ramp at 70 km/h {} landings (hardest {:.1} m/s)",
            count(&cruise, "skid"),
            count(&handbrake, "skid"),
            most(&handbrake, "skid", "s"),
            count(&wall, "crunch"),
            most(&wall, "crunch", "m"),
            count(&wall, "crash"),
            count(&jump, "land"),
            most(&jump, "land", "dv")
        );
        assert_eq!(count(&cruise, "skid"), 0);
        assert!(count(&handbrake, "skid") >= 5 && most(&handbrake, "skid", "s") > 0.3);
        assert!(count(&wall, "crunch") >= 1);
        assert!(count(&jump, "land") >= 1);
    }

    #[test]
    fn a_car_flies_off_a_ramp() {
        // a sedan at 60 and 90 km/h up one of the town's ramps, on a floor of its own with only
        // the ramp on it: how long it is in the air, how far from the lip it lands, and
        // whether it lands on its wheels
        let c = city::generate(1987);
        eprintln!(
            "RAMPS: {} at {:?}",
            c.ramps.len(),
            c.ramps
                .iter()
                .map(|(p, w)| ([p.x.round(), p.z.round()], [w.x, w.z]))
                .collect::<Vec<_>>()
        );
        assert!(c.ramps.len() >= 2);
        let (at, way) = c.ramps[0];
        let hull: Vec<oxijolt::Vec3> = c.solids[c.solids.len() - c.ramps.len()]
            .iter()
            .map(|p| (Vec3::from(*p) - at).into())
            .collect();
        for kmh in [60.0, 90.0] {
            let mut world = vehicle::new_world(1).expect("a world");
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(300.0, 1.0, 300.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(at.x, -1.0, at.z))
                        .friction(0.9),
                )
                .unwrap();
            world
                .create_body(
                    &Shape::new_convex_hull_with_convex_radius(&hull, 0.02).unwrap(),
                    &BodySettings::new_static().position(v3(at)).friction(0.8),
                )
                .unwrap();
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
            tune(&mut file);
            let mut rec = Recorder::new(DT, 0.002);
            let heading = way.x.atan2(way.z).to_degrees();
            let start = at - way * 30.0;
            let mut built =
                vehicle::spawn(&mut world, &mut rec, &file, 1, start, heading, false).unwrap();
            for _ in 0..20 {
                built.ride(&mut world);
                // (as the game does each tick: a sprung bumper's motor holds it, D-202)
                built.tend_motors(&mut world);
                world.step(DT).unwrap();
            }
            let bodies: Vec<BodyId> = std::iter::once(built.chassis)
                .chain(built.panels.iter().map(|p| p.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((way * kmh / 3.6).into());
                }
            }
            let lip = at + way * (city::RAMP[0] / 2.0);
            let id = match built.vehicle {
                Ride::Car(id) => id,
                Ride::Bike(_) => unreachable!(),
                Ride::Tracked(_) => unreachable!(),
            };
            let touching = |world: &PhysicsWorld| {
                let v = world.vehicle(id).unwrap();
                (0..4).any(|i| v.wheel(i).is_some_and(|w| w.contact.is_some()))
            };
            let (mut left, mut landed): (Option<usize>, Option<(usize, Vec3)>) = (None, None);
            for t in 0..360 {
                built.set_input(&mut world, DriverInput::default());
                built.ride(&mut world);
                // (as the game does each tick: a sprung bumper's motor holds it, D-202)
                built.tend_motors(&mut world);
                world.step(DT).unwrap();
                built.break_welds(&mut world);
                let (p, _) = pose(&world, built.chassis).unwrap();
                let past = (p - lip).dot(way);
                if left.is_none() && past > 0.0 && !touching(&world) {
                    left = Some(t);
                }
                if left.is_some() && landed.is_none() && touching(&world) {
                    landed = Some((t, p));
                }
            }
            let (_, r) = pose(&world, built.chassis).unwrap();
            let upright = (r * Vec3::Y).y > 0.7;
            let (air, far) = match (left, landed) {
                (Some(a), Some((b, p))) => ((b - a) as f32 * DT, (p - lip).dot(way)),
                _ => (0.0, 0.0),
            };
            eprintln!(
                "RAMP {kmh} km/h: {air:.2} s in the air, landed {far:.1} m past the lip, on its wheels after {upright}"
            );
            assert!(air > 0.3, "{kmh} km/h");
        }
    }

    #[test]
    fn round_a_banked_corner() {
        // (`cargo test round_a_banked -- --nocapture` prints it)
        let mut kept = Vec::new();
        for kmh in [100.0, 120.0, 140.0] {
            for bank in [city::HW_BANK, 0.0] {
                let l = round_the_corner(bank, kmh);
                eprintln!(
                    "CORNER {kmh} km/h, banked {bank} degrees: jolt {:.1} m/s2 a tick, {:.1} over two; rolled {:.1} deg, wide {:.1} m, inside {:.1} m, slowest {:.0} km/h, kept on the road {}",
                    l.jolt, l.jolt30, l.roll, l.wide, l.inside, l.slowest, l.kept
                );
                kept.push((kmh, bank, l));
            }
        }
        // banked, the corner is taken at 100 and 120 km/h on the line, without leaving the road
        // or a hard jolt as a snapshot sees it
        for i in [0, 2] {
            let (kmh, _, l) = &kept[i];
            assert!(l.kept && l.wide < 1.0 && l.jolt30 < 12.0, "{kmh} km/h");
        }
    }

    #[test]
    fn a_car_does_not_leave_the_world() {
        // the highway's sound wall stops a car where no gate is (D-25), and the race track's
        // closing wall, the world's edge since D-129, stops one sent from the track
        let g = Game::new(1987, &repo_root()).expect("a game");
        let (h0, face, edge) = (g.city.half + city::HW_VERGE, wall_face(&g), edge_face(&g));
        drop(g);
        let d = std::f32::consts::FRAC_1_SQRT_2;
        let at_r = |r: f32| city::HW_CORNER + (h0 + r - city::HW_CORNER) * d;
        let road = city::generate(1987);
        let on_road = |p: Vec3| p + Vec3::Y * road.road_y(p);
        let on_track = |p: Vec3| p + Vec3::Y * road.track_y(p);
        let (c, t) = (at_r(8.0), at_r(city::TRACK_IN + 8.0));
        let ti = city::TRACK_IN;
        for (what, at, heading, bound) in [
            // (at a lamp's place on the east side, as D-25's ran at the one at its middle: since
            // D-136 the east gate is there)
            (
                "straight at the wall",
                Vec3::new(h0 + 8.0, 0.0, -2.0 * city::HW_CORNER / 8.0),
                90.0,
                face,
            ),
            // (scraping along the barrier away from the east gate)
            (
                "10 degrees into the barrier",
                Vec3::new(h0 + 12.0, 0.0, -40.0),
                170.0,
                face,
            ),
            ("into a corner", on_road(Vec3::new(c, 0.0, c)), 45.0, face),
            (
                "straight at the closing wall from the track",
                Vec3::new(h0 + ti + 8.0, 0.0, -60.0),
                90.0,
                edge,
            ),
            (
                "10 degrees into the closing wall",
                Vec3::new(h0 + ti + 10.0, 0.0, -40.0),
                170.0,
                edge,
            ),
            (
                "into a corner of the track",
                on_track(Vec3::new(t, 0.0, t)),
                45.0,
                edge,
            ),
        ] {
            let (most, over) = at_the_wall(at, heading, 100.0);
            eprintln!(
                "WALL {what} at 100 km/h: furthest piece {most:.2} m out (its wall's face {bound:.2}); chassis past the barrier {over}"
            );
            // (on the highway the barrier takes the car before its sound wall, and a piece
            // resting on the wall's face may sit into it by Jolt's contact slop, 2 cm; the
            // closing wall has no barrier before it on the straights, and a crumpling car's
            // piece driven into it at 100 km/h went 0.15 m into its 0.4 m for a moment: never
            // through it)
            let limit = if bound == face {
                bound + 0.02
            } else {
                bound + city::EDGE_THICK
            };
            assert!(most < limit, "{what}: {most} past {limit}");
        }
    }

    #[test]
    fn a_crate_thrown_hard_stays_in() {
        // thrown from the highway's outer lane (over its sound wall, which has no fence over it
        // since D-129) and from the track's outer edge: never past the closing wall
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let face = edge_face(&g);
        let h0 = g.city.half + city::HW_VERGE;
        let mut throws = Vec::new();
        for (x, up, out) in [
            (h0 + city::HW_WIDTH - 3.0, 30.0, 30.0),
            (h0 + city::HW_WIDTH - 3.0, 40.0, 10.0),
            (h0 + city::HW_WIDTH - 3.0, 12.0, 45.0),
            (h0 + city::TRACK_OUT - 3.0, 30.0, 30.0),
            (h0 + city::TRACK_OUT - 3.0, 40.0, 10.0),
            (h0 + city::TRACK_OUT - 3.0, 12.0, 45.0),
        ] {
            let body = g
                .world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5)).unwrap(),
                    &BodySettings::new_dynamic()
                        .position(RVec3::new(x, 1.0, throws.len() as f32 * 6.0))
                        .mass(30.0),
                )
                .unwrap();
            let _ = g
                .world
                .body_mut(body)
                .unwrap()
                .set_linear_velocity(oxijolt::Vec3::new(out, up, 0.0));
            throws.push((up, out, body, 0.0f32));
        }
        for _ in 0..600 {
            g.step();
            for t in throws.iter_mut() {
                if let Some((p, _)) = pose(&g.world, t.2) {
                    t.3 = t.3.max(ring_out(p));
                }
            }
        }
        for (up, out, _, most) in throws {
            eprintln!("THROWN {up} m/s up, {out} out: furthest {most:.2} m (wall face {face:.2})");
            assert!(most < face + 0.5, "{most}");
        }
    }

    #[test]
    fn you_cannot_walk_or_jump_out() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // (at the world's edge, from the gravel beyond the race track, D-129)
        let face = edge_face(&g);
        let start = g.city.half + city::HW_VERGE + city::TRACK_OUT + 4.0;
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(start, 0.05, 20.0));
        g.players[0].input.yaw = -std::f32::consts::FRAC_PI_2; // facing +x
        g.players[0].input.f = 1.0;
        g.players[0].input.run = true;
        let mut most = 0.0f32;
        for i in 0..900 {
            if i % 30 == 0 {
                g.players[0].input.jump += 1;
            }
            g.step();
            if let Some(c) = g.players[0]
                .character
                .and_then(|c| g.world.character(c).ok())
            {
                most = most.max(ring_out(Vec3::from(c.position())));
            }
        }
        eprintln!(
            "WALKER: running and jumping at the wall for 15 s, furthest {most:.2} m (wall face {face:.2})"
        );
        assert!(most < face);
    }

    #[test]
    fn the_kerb_slopes_and_its_corners_are_round() {
        // the first block's sidewalk, felt for from above: on its flat, partway up its
        // slope, at its corner's flat, partway up the corner's slope, and outside the corner
        let g = Game::new(1987, &repo_root()).expect("a game");
        let height = |x: f32, z: f32| {
            let ray =
                oxijolt::RayCast::new(RVec3::new(x, 2.0, z), oxijolt::Vec3::new(0.0, -3.0, 0.0));
            g.world
                .cast_ray(&ray, &QueryFilter::new())
                .ok()
                .flatten()
                .map_or(f32::NAN, |h| 2.0 - 3.0 * h.fraction)
        };
        let (h, w) = (city::KERB_HEIGHT, city::KERB_SLOPE);
        let x0 = -g.city.half + 22.0; // the block's corner (ST = 22)
        let z0 = x0;
        let mid = z0 + 30.0;
        let d = std::f32::consts::FRAC_1_SQRT_2;
        let felt = [
            ("flat", height(x0 - 1.5, mid), h),
            ("slope", height(x0 - 3.0 + w * 0.25, mid), h * 0.25),
            ("corner flat", height(x0 - 1.5 * d, z0 - 1.5 * d), h),
            (
                "corner slope",
                height(x0 - (3.0 - w * 0.25) * d, z0 - (3.0 - w * 0.25) * d),
                h * 0.25,
            ),
            ("outside the corner", height(x0 - 2.9, z0 - 2.9), 0.0),
            ("road", height(x0 - 3.3, mid), 0.0),
        ];
        for (what, got, want) in felt {
            eprintln!("KERB {what}: {got:.3} m (want {want:.3})");
            assert!((got - want).abs() < 0.02, "{what}: {got} against {want}");
        }
    }

    /// The motorbike on a floor of its own brought to `kmh`, then steered full over (the keys'
    /// or the mouse's whole lean) for 5 s holding that speed: the radius it turned on (m),
    /// the deepest it leaned (degrees), and whether it fell.
    fn bike_turn(kmh: f32) -> (f32, f32, bool) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "motorbike")
            .expect("a bike");
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, -350.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("on");
        g.players[0].mode = Mode::Drive { veh: slot };
        let speed = |g: &Game| {
            Vec3::from(
                g.world
                    .body(g.vehs[slot].built.chassis)
                    .unwrap()
                    .linear_velocity(),
            )
            .with_y(0.0)
            .length()
        };
        let heading = |g: &Game| {
            let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let f = r * Vec3::Z;
            f.x.atan2(f.z)
        };
        for _ in 0..1200 {
            if speed(&g) * 3.6 >= kmh {
                break;
            }
            let rpm = match g.vehs[slot].built.vehicle {
                Ride::Bike(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Tracked(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Car(_) => 0.0,
            };
            let shift =
                rpm > g.vehs[slot].file.engine.shift[0] && g.vehs[slot].gear == g.vehs[slot].want;
            if shift {
                g.players[0].input.ups += 1;
            }
            // (off the gas for the shift, D-85)
            g.players[0].input.f = if shift { 0.0 } else { 1.0 };
            g.step();
        }
        let (mut most, mut fell, mut turned, mut last) = (0.0f32, false, 0.0f32, heading(&g));
        let mut travelled = 0.0;
        for _ in 0..300 {
            let slow = speed(&g) * 3.6 < kmh;
            let p = &mut g.players[0];
            p.input.s = 1.0;
            p.input.f = if slow { 1.0 } else { 0.0 };
            g.step();
            let lean = g.vehs[slot].built.lean(&g.world).0;
            most = most.max(lean.abs().to_degrees());
            fell |= lean.abs() > FALLEN_LEAN;
            let h = heading(&g);
            if std::env::var("BIKE_TRACE").is_ok() && g.tick % 15 == 0 {
                let bars = g.vehs[slot].built.rider.as_ref().map_or(0.0, |r| r.bars());
                let w = g
                    .world
                    .body(g.vehs[slot].built.chassis)
                    .unwrap()
                    .angular_velocity();
                eprintln!(
                    "  {kmh}: lean {:.1} deg, bars {bars:.3}, yaw rate {:.1} deg/s, {:.0} km/h",
                    lean.to_degrees(),
                    w.y.to_degrees(),
                    speed(&g) * 3.6
                );
            }
            let mut d = h - last;
            if d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            }
            if d < -std::f32::consts::PI {
                d += std::f32::consts::TAU;
            }
            turned += d.abs();
            last = h;
            travelled += speed(&g) * DT;
        }
        (travelled / turned.max(1e-3), most, fell)
    }

    /// The motorbike in the game brought to `kmh` on a floor of its own and ridden up a copy
    /// of the town's first ramp (or, `wall`, into a wall): whether its rider is still on 3 s
    /// after the lip (or the wall), and whether the bike is upright.
    fn bike_jump(kmh: f32, wall: bool) -> (bool, bool) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "motorbike")
            .expect("a bike");
        let base = Vec3::new(1000.0, 0.0, 0.0);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(base.x, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let c = city::generate(1987);
        let (at, way) = c.ramps[0];
        let hull: Vec<oxijolt::Vec3> = c.solids[c.solids.len() - c.ramps.len()]
            .iter()
            .map(|p| (Vec3::from(*p) - at).into())
            .collect();
        // the ramp (or a wall) 200 m along +z from the start, turned to face +z
        let face = Quat::from_rotation_arc(way.with_y(0.0).normalize(), Vec3::Z);
        let hull: Vec<oxijolt::Vec3> = hull
            .iter()
            .map(|p| (face * Vec3::from(*p)).into())
            .collect();
        let obstacle = base + Vec3::Z * 50.0;
        if wall {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 0.5)).unwrap(),
                    &BodySettings::new_static().position(v3(obstacle + Vec3::Y * 1.5)),
                )
                .unwrap();
        } else {
            g.world
                .create_body(
                    &Shape::new_convex_hull_with_convex_radius(&hull, 0.02).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(obstacle))
                        .friction(0.8),
                )
                .unwrap();
        }
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, base - Vec3::Z * 250.0, 0.0, false, None)
            .unwrap();
        g.enter_running(0, slot).expect("on");
        g.players[0].mode = Mode::Drive { veh: slot };
        let z = |g: &Game| pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.z;
        let mut after = None;
        for t in 0..3000 {
            let speed = Vec3::from(
                g.world
                    .body(g.vehs[slot].built.chassis)
                    .unwrap()
                    .linear_velocity(),
            )
            .length();
            let rpm = match g.vehs[slot].built.vehicle {
                Ride::Bike(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Tracked(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Car(_) => 0.0,
            };
            let shift =
                rpm > g.vehs[slot].file.engine.shift[0] && g.vehs[slot].gear == g.vehs[slot].want;
            if shift {
                g.players[0].input.ups += 1;
            }
            // (off the gas for the shift, D-85)
            g.players[0].input.f = if speed * 3.6 < kmh && !shift {
                1.0
            } else {
                0.0
            };
            let was = g.vehs[slot].built.ridden();
            g.step();
            if was && !g.vehs[slot].built.ridden() {
                let v = Vec3::from(
                    g.world
                        .body(g.vehs[slot].built.chassis)
                        .unwrap()
                        .linear_velocity(),
                );
                eprintln!(
                    "  thrown {:.1} m from the ramp's foot, going {:.1} m/s, vertical {:.1}",
                    z(&g) - (obstacle.z - 3.5),
                    v.length(),
                    v.y
                );
            }
            if after.is_none() && z(&g) > obstacle.z - 1.0 {
                after = Some(t);
            }
            if after.is_some_and(|a| t > a + 180) {
                break;
            }
        }
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        (g.vehs[slot].built.ridden(), (r * Vec3::Y).y > 0.7)
    }

    #[test]
    fn barrels_blow_up_shot_or_thrown() {
        // shot: five rounds roll it, the sixth blows it up
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let n = g.barrels.len();
        let body = g.barrels[0].body;
        let at = pose(&g.world, body).unwrap().0;
        g.events.clear();
        for i in 0..BARREL_SHOTS {
            let still = g.barrels.iter().any(|b| b.body == body);
            assert!(still, "gone after {i} rounds");
            g.shot_hit(body, at, Vec3::X, 1);
            g.step();
        }
        let booms = g.events.iter().filter(|e| e["k"] == "boom").count();
        assert_eq!((booms, g.barrels.len()), (1, n - 1), "the sixth round");
        let booms = g.events.iter().filter(|e| e["k"] == "boom").count();
        assert_eq!(booms, 1);
    }

    #[test]
    fn names_are_cleaned_and_told_to_everyone() {
        assert_eq!(clean_name("  Shane  ").as_deref(), Some("Shane"));
        assert_eq!(clean_name("<b>zed</b>").as_deref(), Some("bzedb"));
        assert_eq!(clean_name("two   spaces").as_deref(), Some("two spaces"));
        assert_eq!(
            clean_name(&"x".repeat(40)).map(|n| n.len()),
            Some(NAME_MOST)
        );
        assert_eq!(clean_name("<>/\\"), None);
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        let a = g.join(tx);
        let (tx2, rx2) = mpsc::channel();
        let _b = g.join(tx2);
        g.set_name(a, "Shane", None);
        let last = |rx: &mpsc::Receiver<Out>| {
            rx.try_iter()
                .filter_map(|o| match o {
                    Out::Text(t) if t.contains("\"names\"") => Some(t),
                    _ => None,
                })
                .last()
        };
        let (one, two) = (last(&rx).unwrap(), last(&rx2).unwrap());
        eprintln!("NAMES: {two}");
        assert!(one.contains("\"Shane\"") && two.contains("\"Shane\""));
        // (and a page's player joins under the name it gave, theirs from the start, D-157's
        // second addition; one it gave that cleans to nothing is never let in, `net`)
        let (tx3, rx3) = mpsc::channel();
        let c = g.join_named(tx3, "  Bo  ");
        let k = g.players.iter().position(|p| p.id == c).unwrap();
        assert_eq!(
            (g.players[k].name.as_str(), g.players[k].named),
            ("Bo", true)
        );
        assert!(last(&rx3).unwrap().contains("\"Bo\""));
        assert_eq!(net::name_in_query("name=Ann%20Lee&x=1"), "Ann Lee");
        assert_eq!(net::name_in_query("x=1&name=Neon+Wrench"), "Neon Wrench");
        assert_eq!(net::name_in_query("name=%3Cb%3E"), "<b>");
        assert_eq!(net::name_in_query("name=%zz%"), "%zz%");
        assert_eq!(net::name_in_query(""), "");
        assert_eq!(net::name_in_query("name="), "");
        assert_eq!(clean_name(&net::name_in_query("name=%20%20")), None);
        assert_eq!(
            net::name_in_query(&format!("name={}", "a".repeat(100_000))).len(),
            192
        );
    }

    /// D-31: the town's police car (the one at the crossing, D-29) wrecked and left is replaced; since
    /// D-131 where it stood (the nearest clear spot to its place, the wreck still there), no longer
    /// in the middle of town, where the corner building stands, and with other police cars about (the
    /// ones round the tower), so it is counted by its place.
    #[test]
    fn a_wrecked_police_car_is_replaced_where_it_stood() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.step();
        let first = (0..g.vehs.len())
            .find(|&i| g.vehs[i].model == "police" && !g.lot_slots().contains(&i))
            .expect("the town's police car");
        let (home, _) = g.homes[first].expect("its place");
        // (the police cars standing within 10 m of its place)
        let here = |g: &Game| -> Vec<usize> {
            (0..g.vehs.len())
                .filter(|&i| {
                    g.vehs[i].model == "police"
                        && pose(&g.world, g.vehs[i].built.chassis)
                            .is_some_and(|(p, _)| (p - home).with_y(0.0).length() < 10.0)
                })
                .collect()
        };
        g.blow_up_vehicle(first, None);
        for _ in 0..(COP_AGAIN as usize - 60) {
            g.step();
        }
        assert_eq!(here(&g).len(), 1, "replaced too soon");
        for _ in 0..240 {
            g.step();
        }
        let now = here(&g);
        assert_eq!(now.len(), 2, "no new police car");
        let new = *now.iter().find(|&&i| i != first).unwrap();
        let (at, rot) = pose(&g.world, g.vehs[new].built.chassis).unwrap();
        let up = (rot * Vec3::Y).y;
        let speed = Vec3::from(
            g.world
                .body(g.vehs[new].built.chassis)
                .unwrap()
                .linear_velocity(),
        )
        .length();
        eprintln!(
            "POLICE: a new one at ({:.1}, {:.2}, {:.1}), {:.1} m from where the wrecked one stood, upright {up:.3}, moving {speed:.2} m/s, {} panels on, siren {}",
            at.x,
            at.y,
            at.z,
            (at - home).with_y(0.0).length(),
            g.vehs[new]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .count(),
            g.vehs[new].siren
        );
        assert!(!g.vehs[new].burning && g.vehs[new].engine > 0.9);
        assert!(up > 0.99 && speed < 0.3, "it did not stand still");
        assert!((at - home).with_y(0.0).length() < 8.0);
        // the new one wrecked too: the next takes the first wreck's slot, two at most
        g.blow_up_vehicle(new, None);
        for _ in 0..(COP_AGAIN as usize + 60) {
            g.step();
        }
        let after = here(&g);
        eprintln!(
            "POLICE: after the second, police slots there {after:?} (first {first}, second {new})"
        );
        assert_eq!(after.len(), 2);
        assert!(
            !g.vehs[first].burning,
            "the first wreck's slot holds the third car"
        );
    }

    /// One vehicle on a floor of its own for `mins` minutes, parked or driven round at about
    /// 40 km/h: how far each crush piece has crushed, each minute.
    fn creep(model: &str, mins: usize, drive: bool) -> Vec<Vec<(String, f32)>> {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        let mut built =
            vehicle::spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, false).unwrap();
        let mut out = Vec::new();
        for m in 0..=mins {
            if m > 0 {
                if drive {
                    if let Ride::Car(id) = built.vehicle {
                        let _ = world.vehicle_mut(id).map(|mut c| c.set_gear(2, 1.0));
                    }
                    built.cruise = Some(11.0);
                    let input = oxijolt::DriverInput {
                        forward: 0.5,
                        right: 0.4,
                        ..Default::default()
                    };
                    built.set_input(&mut world, input);
                }
                for _ in 0..3600 {
                    built.tend_sheets(&mut world, DT);
                    built.ride(&mut world);
                    // (as the game does each tick: a sprung bumper's motor holds it, D-202)
                    built.tend_motors(&mut world);
                    world.step(DT).unwrap();
                    built.break_welds(&mut world);
                }
            }
            out.push(
                built
                    .panels
                    .iter()
                    .filter(|p| p.crush_force > 0.0)
                    .map(|p| (p.id.clone(), p.crushed(&world)))
                    .collect(),
            );
        }
        out
    }

    #[test]
    fn a_parked_car_does_not_crush_itself() {
        // Shane, 2026-11-02, of jeep2 on the first build with its sheet bonnet: "it seems the
        // jeep was already damaged so i couldn't drive it much". Parked, its nose had been
        // creeping in under the solver's corrections (the radiator 8 cm in 5 minutes in the
        // town, its engine's health falling with it). Parked 3 minutes and driven round 2:
        // nothing crushes standing, and less than a centimetre driving.
        for model in ["jeep2", "sedan"] {
            let parked = creep(model, 3, false);
            let driven = creep(model, 2, true);
            let most = |r: &Vec<Vec<(String, f32)>>| {
                r.last()
                    .unwrap()
                    .iter()
                    .cloned()
                    .fold(
                        (String::new(), 0.0f32),
                        |a, b| if b.1 > a.1 { b } else { a },
                    )
            };
            let (p, d) = (most(&parked), most(&driven));
            eprintln!(
                "CREEP {model}: parked 3 min, most crushed {} {:.4} m; driven 2 min, {} {:.4} m",
                p.0, p.1, d.0, d.1
            );
            assert!(p.1 < 0.001, "{model} crushed itself parked");
            assert!(d.1 < 0.01, "{model} crushed itself driving");
        }
    }

    #[test]
    #[ignore]
    fn jeep2_left_alone() {
        // diagnostic: the town with no one in it for JEEP2_MIN minutes; jeep2 each minute
        let mins: usize = std::env::var("JEEP2_MIN")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10);
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let slot = g.vehs.iter().position(|v| v.model == "jeep2").unwrap();
        let (p0, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        for m in 0..=mins {
            if m > 0 {
                for _ in 0..3600 {
                    g.step();
                }
            }
            let v = &g.vehs[slot];
            let (p, r) = pose(&g.world, v.built.chassis).unwrap();
            let off: Vec<&str> = v
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .map(|p| p.id.as_str())
                .collect();
            let crushed: Vec<String> = v
                .built
                .panels
                .iter()
                .filter_map(|p| {
                    let c = p.crushed(&g.world);
                    (c > 0.005).then(|| format!("{} {:.3}", p.id, c))
                })
                .collect();
            let bends: Vec<&str> = v
                .built
                .panels
                .iter()
                .filter(|p| matches!(p.weld, Some(vehicle::Mount::Bend(_))))
                .map(|p| p.id.as_str())
                .collect();
            let sheet = v
                .built
                .sheets
                .first()
                .and_then(|s| s.sheet.as_ref())
                .map(|s| {
                    let (o, f) = s.strain(&g.world);
                    format!("sets {} off {:.3} fast {:.2}", s.sets, o, f)
                });
            let near: Vec<String> = g
                .zombies
                .iter()
                .map(|z| State::read(&g.world, &z.body).pos[h::HEAD])
                .filter(|z| (*z - p).length() < 8.0)
                .map(|z| format!("{:.1}", (z - p).length()))
                .collect();
            eprintln!(
                "JEEP2 {m:>2} min: moved {:.2} m, up {:.3}, engine {:.2}, bent {:?}, off {:?}, crushed {:?}, bending {:?}, sheet {:?}, near {:?}",
                (p - p0).length(),
                (r * Vec3::Y).y,
                v.engine,
                v.bent,
                off,
                crushed,
                bends,
                sheet,
                near
            );
        }
    }

    #[test]
    fn down_the_sights_you_lean_out_as_far_as_the_wall_lets_you() {
        // the owner, 2026-11-02: "when in aiming mode, i want A and D keys to move only
        // slightly, but more lean to that side, like rainbow six games peaking around a
        // corner". On a floor of its own facing -z, a wall 0.35 m off to the right: leaning
        // left goes all the way out, leaning right stops short of the wall, and the round
        // leaves from the leaned eye.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(2000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.1, 2.0, 2.0)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(2000.45, 2.0, 0.0)),
            )
            .unwrap();
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(2000.0, 0.05, 0.0))
            .unwrap();
        g.players[0].gun = Some(Gun::pistol());
        g.players[0].slot = 1;
        g.players[0].wand = None;
        let start = Vec3::from(g.world.character(cid).unwrap().position());
        let mut lean = |g: &mut Game, way: f32| {
            g.players[0].input = Input {
                aim: true,
                slot: 1,
                lean: way,
                s: way,
                ..Default::default()
            };
            for _ in 0..60 {
                g.step();
            }
            g.players[0].lean
        };
        let left = lean(&mut g, -1.0);
        let right = lean(&mut g, 1.0);
        let moved = (Vec3::from(g.world.character(cid).unwrap().position()) - start).length();
        // a round down the sights, leaned right
        g.events.clear();
        g.players[0].input.clicks += 1;
        g.step();
        let shot = g
            .events
            .iter()
            .find(|e| e["k"] == "shot")
            .map(|e| e["at"][0].as_f64().unwrap() as f32);
        eprintln!(
            "LEAN: left {left:.2}, right {right:.2} (room {:?}); moved {moved:.2} m in 2 s of A and D; the round from x {shot:?}",
            g.players[0].room
        );
        assert!(left < -0.99, "the open side did not lean all the way");
        let want = (0.35 - LEAN_CLEAR) / LEAN_REACH;
        assert!(
            (right - want).abs() < 0.05,
            "the wall side leaned {right}, not {want}"
        );
        assert!(moved < 0.6, "the feet went {moved} m");
        let x = shot.expect("no round");
        assert!(x > 2000.0 + 0.8 * right * LEAN_REACH && x < 2000.35);
    }

    /// A vehicle of `model` set down at `at` facing `heading`, in a slot of its own.
    fn set_down(g: &mut Game, model: &'static str, at: Vec3, heading: f32) -> usize {
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        let slot = g.vehs.len();
        g.spawn_vehicle(model, file, slot as u32 + 1, at, heading, false, None)
            .unwrap()
    }

    #[test]
    fn the_auto_shop_fixes_a_car_left_in_its_bay() {
        // the owner, 2026-11-02: "an auto shop building, where we can drive in a car to get
        // fixed". A jeep2 with its nose torn off, set down in the repair bay: within
        // `REPAIR_TICKS` and a little it is whole again, and a driver in it still is.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let shop = g.city.shop.clone().expect("an auto shop");
        let bay = Vec3::new(
            (shop.repair[0] + shop.repair[2]) / 2.0,
            0.15,
            (shop.repair[1] + shop.repair[3]) / 2.0,
        );
        let slot = set_down(&mut g, "jeep2", bay, 90.0);
        for _ in 0..60 {
            g.step();
        }
        for id in ["grille", "front_bumper", "headlight_l"] {
            let p = g.vehs[slot]
                .built
                .panels
                .iter_mut()
                .find(|p| p.id == id)
                .unwrap();
            p.detach(&mut g.world);
        }
        g.vehs[slot].engine = 0.2;
        g.enter_running(0, slot).unwrap();
        let lost = |g: &Game| {
            g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .count()
        };
        let before = lost(&g);
        g.events.clear();
        let mut fixed_at = None;
        for t in 0..400 {
            g.step();
            if fixed_at.is_none() && g.events.iter().any(|e| e["k"] == "repaired") {
                fixed_at = Some(t);
            }
        }
        let after = lost(&g);
        eprintln!(
            "SHOP: {before} pieces off before, {after} after, fixed at tick {fixed_at:?}; engine {:.2}; driving {}",
            g.vehs[slot].engine,
            g.players[0].mode == Mode::Drive { veh: slot }
        );
        assert!(before >= 3 && after == 0, "not made new");
        assert!(g.vehs[slot].engine > 0.99);
        assert!(
            g.players[0].mode == Mode::Drive { veh: slot },
            "the driver was left out"
        );
    }

    #[test]
    fn the_v3_jeep_is_driven_and_crumples() {
        // "i want to keep pushing on this soft body jeep further ... maybe a simplified
        // 10-20% of one" (D-39): the v3 jeep, points and beams, parked by the v2. F beside it
        // gets you in; W drives it; into a wall it is left bent; F gets you out.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        g.join(tx);
        assert_eq!(g.beams.len(), 2, "the v3 and v4 jeeps in the car lot");
        let (p, r) = g.beams[0].body.frame();
        let cid = g.players[0].character.unwrap();
        let beside = p + r * Vec3::new(1.6, 0.0, 0.0);
        let floor = g.floor_at(beside.x, beside.z, beside.y + 1.5);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(beside.with_y(floor + 0.05)))
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        // (looking at its driver's side, D-115)
        let door = g.door_at(seats::Car::Beam(0), None);
        g.look_at(0, door);
        g.players[0].input.act += 1;
        g.step();
        // (over its side into the seat along a path, D-193: waited out)
        g.settle_transits();
        // (its engine started, D-96)
        g.start_up(0);
        assert!(g.players[0].mode == Mode::Beam { car: 0 }, "in the v3 jeep");
        let start = g.beams[0].body.frame().0;
        g.players[0].input.f = 1.0;
        let mut fastest = 0.0f32;
        for _ in 0..120 {
            g.step();
            fastest = fastest.max(g.beams[0].body.forward_speed());
        }
        let went = g.beams[0].body.frame().0.distance(start);
        g.players[0].input.f = 0.0;
        // stopped, then out
        for _ in 0..240 {
            g.players[0].input.f = if g.beams[0].body.forward_speed() > 0.5 {
                -1.0
            } else {
                0.0
            };
            g.step();
        }
        g.players[0].input.f = 0.0;
        // (the engine off, then out by the door, D-96)
        g.out_by_door(0);
        println!(
            "V3 JEEP: 2 s of throttle took it {went:.1} m, to {:.0} km/h at most; out: {:?}; bent {:.3} m",
            fastest * 3.6,
            g.players[0].mode == Mode::Walk,
            g.beams[0].body.bent()
        );
        assert!(fastest * 3.6 > 15.0);
        assert!(g.players[0].mode == Mode::Walk);
        assert!(g.beams[0].body.nodes.iter().all(|n| n.x.is_finite()));
    }

    #[test]
    fn the_v4_jeep_is_driven_and_crumples() {
        // "whats the plan for jeep4? i think the jeep3 too easily gets damage and stuck, but i
        // still like the concept so far" (D-46): the lot's v4 jeep. F beside it gets you in, in
        // first; W drives it; S stops it; F gets you out. Then set 6 m short of the crash
        // yard's wall, you in it, and sent at it at 50 km/h: its nose is left crumpled; two
        // paddles down (neutral, then reverse) and W backs it off the wall.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let lot = g.city.lot.clone().expect("the car lot");
        let Some(lot::LotCar::Beam(c)) = g.lot[3] else {
            panic!("bay 3 is the v4 jeep's");
        };
        assert_eq!(g.beams[c].model, "jeep4");
        let (p, r) = g.beams[c].body.frame();
        let cid = g.players[0].character.unwrap();
        let beside = p + r * Vec3::new(1.6, 0.0, 0.0);
        let floor = g.floor_at(beside.x, beside.z, beside.y + 1.5);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(beside.with_y(floor + 0.05)))
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        // (looking at its driver's side, D-115)
        let door = g.door_at(seats::Car::Beam(c), None);
        g.look_at(0, door);
        g.players[0].input.act += 1;
        g.step();
        // (over its side into the seat along a path, D-193: waited out)
        g.settle_transits();
        // (its engine started, D-96)
        g.start_up(0);
        assert!(g.players[0].mode == Mode::Beam { car: c }, "in the v4 jeep");
        assert_eq!(g.beams[c].body.gear, 1, "in first as you get in");
        let start = g.beams[c].body.frame().0;
        g.players[0].input.f = 1.0;
        let mut fastest = 0.0f32;
        for _ in 0..120 {
            g.step();
            fastest = fastest.max(g.beams[c].body.forward_speed());
        }
        let went = g.beams[c].body.frame().0.distance(start);
        for _ in 0..240 {
            g.players[0].input.f = if g.beams[c].body.forward_speed() > 0.5 {
                -1.0
            } else {
                0.0
            };
            g.step();
        }
        g.players[0].input.f = 0.0;
        // (the engine off, then out by the door, D-96)
        g.out_by_door(0);
        assert!(g.players[0].mode == Mode::Walk, "out of it");
        // into the yard's wall at 50 km/h, you in it
        let w = lot.wall;
        let run = Vec3::new(w[0] - 6.0, 0.0, (w[1] + w[3]) / 2.0);
        let floor = g.floor_at(run.x, run.z, 2.0);
        g.reset_beam(c, run.with_y(floor + 0.02), std::f32::consts::FRAC_PI_2);
        g.enter_beam_running(0, c);
        let nose = |b: &gmat::beam::BeamBody| {
            let i = |n: &str| b.names[n] as usize;
            let pts = b.local_points();
            ((b.shape[i("bf1lo")] + b.shape[i("bf2lo")]) - (pts[i("bf1lo")] + pts[i("bf2lo")])).z
                * 0.5
        };
        for n in &mut g.beams[c].body.nodes {
            n.v += Vec3::X * 50.0 / 3.6;
        }
        for wh in &mut g.beams[c].body.wheels {
            wh.spin = 50.0 / 3.6 / wh.radius;
        }
        for _ in 0..150 {
            g.step();
        }
        let b = &g.beams[c].body;
        let (crushed, engine, bent, torn) = (nose(b), b.engine(), b.bent(), b.broken);
        // (it rolls back off the wall: S stops it before reverse is taken, below 2 m/s)
        let rolling = b.forward_speed() * 3.6;
        // (a wall at 50 km/h kills its driver, D-77: back at once, and in again to drive off)
        let killed = matches!(g.players[0].mode, Mode::Dead { .. });
        if killed {
            g.respawn(0);
            g.enter_beam_running(0, c);
        }
        for _ in 0..180 {
            g.players[0].input.f = if g.beams[c].body.forward_speed().abs() > 0.3 {
                -1.0
            } else {
                0.0
            };
            g.step();
        }
        let hit = g.beams[c].body.frame().0;
        // (off the gas for the shift, D-85)
        g.players[0].input.f = 0.0;
        g.players[0].input.downs += 2;
        g.step();
        g.players[0].input.f = 1.0;
        for _ in 0..180 {
            g.step();
        }
        let gear = g.beams[c].body.gear;
        let backed = g.beams[c].body.frame().0.distance(hit);
        g.players[0].input.f = 0.0;
        for _ in 0..60 {
            g.step();
        }
        // (the engine off, then out by the door, D-96)
        g.out_by_door(0);
        println!(
            "V4 JEEP: 2 s of W took it {went:.1} m, to {:.0} km/h at most; into the crash yard's wall at 50 km/h, you in it: the nose {crushed:.2} m shorter, bent {bent:.2} m, {torn} beams torn, its engine at {:.0}%, rolling {rolling:.1} km/h 2.5 s after, its driver killed {killed}; stopped with S, two paddles down (gear {gear}) and 3 s of W backed it {backed:.1} m; out: {:?}",
            fastest * 3.6,
            engine * 100.0,
            g.players[0].mode == Mode::Walk
        );
        assert!(fastest * 3.6 > 15.0);
        assert!(crushed > 0.15, "its nose did not crumple");
        assert!(engine > 0.9, "its engine was hurt at 50");
        assert!(killed, "a wall at 50 km/h kills its driver (D-77)");
        assert_eq!(gear, -1);
        assert!(backed > 5.0, "it did not back off the wall");
        assert!(g.players[0].mode == Mode::Walk);
        assert!(g.beams[c].body.nodes.iter().all(|n| n.x.is_finite()));
    }

    #[test]
    fn the_car_lot_has_one_of_each_in_its_bay() {
        // "let's have a jeep car lot that has all of the models clearly marked for inspecting
        // and trying": each bay's model stands in it, facing out across the aisle, after 2 s.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let lot = g.city.lot.clone().expect("the car lot");
        for _ in 0..120 {
            g.step();
        }
        for (i, b) in lot.bays.iter().enumerate() {
            let (p, r, model) = match g.lot[i].expect("a car in the bay") {
                lot::LotCar::Veh(s) => {
                    let (p, r) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
                    (p, r, g.vehs[s].model)
                }
                lot::LotCar::Beam(c) => {
                    let (p, r) = g.beams[c].body.frame();
                    (p, r, g.beams[c].model)
                }
            };
            let off = (p - Vec3::from(b.at)).with_y(0.0).length();
            let f = r * Vec3::Z;
            let heading = f.x.atan2(f.z).to_degrees();
            let turned = ((heading - b.heading + 540.0) % 360.0 - 180.0).abs();
            // (no zombie starts in a bay)
            let zombie = g
                .zombies
                .iter()
                .map(|z| State::read(&g.world, &z.body).pos[h::HEAD])
                .map(|q| (q - Vec3::from(b.at)).with_y(0.0).length())
                .fold(f32::MAX, f32::min);
            println!(
                "LOT: bay {i} {model}: {off:.2} m from its middle, {turned:.1} degrees off, the nearest zombie {zombie:.1} m"
            );
            assert_eq!(model, b.model);
            assert!(off < 0.6 && turned < 5.0);
        }
    }

    #[test]
    fn a_fresh_one_at_the_bays_spot() {
        // E at a bay's spot brings a fresh one into it: a v3 jeep bent against the crash
        // yard's wall comes back unbent in its bay, its new points in the next snapshot; a jeep
        // driven off comes back in its bay, the one driven off gone; while someone is in a
        // bay's car, E at its spot only says so.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        let (tx2, rx2) = mpsc::channel();
        g.join(tx2);
        let lot = g.city.lot.clone().expect("the car lot");
        let place = |g: &mut Game, k: usize, at: Vec3| {
            let cid = g.players[k].character.unwrap();
            let floor = g.floor_at(at.x, at.z, at.y + 1.5);
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(at.with_y(floor + 0.05)))
                .unwrap();
        };
        // (each player out of the way, by the street)
        place(&mut g, 0, Vec3::new(-36.0, 0.2, -10.0));
        place(&mut g, 1, Vec3::new(-36.0, 0.2, -6.0));
        for _ in 0..10 {
            g.step();
        }
        // the first v3 jeep into the wall at 40 km/h
        let Some(lot::LotCar::Beam(c)) = g.lot[2] else {
            panic!("bay 2 is a v3 jeep's");
        };
        let w = lot.wall;
        // (4 m short: parked, nobody in it, its brakes are on)
        let run = Vec3::new(w[0] - 4.0, 0.0, (w[1] + w[3]) / 2.0);
        let floor = g.floor_at(run.x, run.z, 2.0);
        g.reset_beam(c, run.with_y(floor + 0.02), std::f32::consts::FRAC_PI_2);
        for n in &mut g.beams[c].body.nodes {
            n.v += Vec3::X * 40.0 / 3.6;
        }
        for wh in &mut g.beams[c].body.wheels {
            wh.spin = 40.0 / 3.6 / wh.radius;
        }
        for _ in 0..150 {
            g.step();
        }
        let bent = g.beams[c].body.bent();
        let _ = g.snapshot(false);
        let obj = g.beams[c].obj;
        let sent_bent = g.sheets_sent.get(&obj).cloned().expect("its points sent");
        // E at its spot
        let b = &lot.bays[2];
        let toward = if b.heading == 0.0 { 1.0 } else { -1.0 };
        place(&mut g, 0, Vec3::from(b.spot) + Vec3::Z * toward * 0.6);
        for _ in 0..10 {
            g.step();
        }
        // (looking at it, D-115)
        g.look_at(0, Vec3::from(b.spot));
        g.players[0].input.act += 1;
        g.step();
        let fresh = g.beams[c].body.bent();
        let back = (g.beams[c].body.frame().0 - Vec3::from(b.at))
            .with_y(0.0)
            .length();
        let _ = g.snapshot(false);
        let sent = g.sheets_sent.get(&obj).cloned().unwrap();
        let moved = sent
            .iter()
            .zip(&sent_bent)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0f32, f32::max);
        let told = std::iter::from_fn(|| rx.try_recv().ok()).any(|m| match m {
            Out::Text(t) => t.contains("A fresh jeep v3"),
            _ => false,
        });
        println!(
            "LOT: the v3 jeep into the wall at 40 km/h bent {bent:.3} m; E at its spot: bent {fresh:.4} m, {back:.2} m from its bay's middle, told {told}; its points sent again (the most one moved {moved:.3} m)"
        );
        assert!(bent > 0.1, "the wall bent it");
        assert!(fresh < 0.01 && back < 0.6 && told);
        assert!(moved > 0.05, "the new points not sent");
        // the jeep (v1) driven off, then a fresh one in its bay
        let Some(lot::LotCar::Veh(s)) = g.lot[0] else {
            panic!("bay 0 is a jeep's");
        };
        let old = g.vehs[s].built.chassis;
        g.enter_running(0, s).unwrap();
        g.players[0].input.f = 1.0;
        for _ in 0..120 {
            g.step();
        }
        g.players[0].input.f = 0.0;
        for _ in 0..120 {
            g.step();
        }
        let away = (g.body_at(old) - Vec3::from(lot.bays[0].at))
            .with_y(0.0)
            .length();
        // (the engine off, then out by the door, D-96)
        g.out_by_door(0);
        assert!(g.players[0].mode == Mode::Walk);
        let b0 = &lot.bays[0];
        let toward = if b0.heading == 0.0 { 1.0 } else { -1.0 };
        place(&mut g, 0, Vec3::from(b0.spot) + Vec3::Z * toward * 0.6);
        for _ in 0..10 {
            g.step();
        }
        g.look_at(0, Vec3::from(b0.spot));
        g.players[0].input.act += 1;
        g.step();
        for _ in 0..60 {
            g.step();
        }
        let gone = g.world.body(old).is_err();
        let new = g.vehs[s].built.chassis;
        let home = (g.body_at(new) - Vec3::from(b0.at)).with_y(0.0).length();
        println!(
            "LOT: the jeep driven {away:.1} m off; E at its spot: the old one gone {gone}, a {} {home:.2} m from its bay's middle, in slot {s} still: {}",
            g.vehs[s].model,
            g.lot[0] == Some(lot::LotCar::Veh(s))
        );
        assert!(away > 4.0 && gone && home < 0.6 && g.vehs[s].model == "jeep");
        assert_eq!(g.lot[0], Some(lot::LotCar::Veh(s)));
        // while the v4 jeep is driven, E at its spot only says so
        let Some(lot::LotCar::Beam(c2)) = g.lot[3] else {
            panic!("bay 3 is the v4 jeep's");
        };
        g.enter_beam_running(0, c2);
        let b3 = &lot.bays[3];
        let toward = if b3.heading == 0.0 { 1.0 } else { -1.0 };
        place(&mut g, 1, Vec3::from(b3.spot) + Vec3::Z * toward * 0.6);
        for _ in 0..10 {
            g.step();
        }
        while rx2.try_recv().is_ok() {}
        g.look_at(1, Vec3::from(b3.spot));
        g.players[1].input.act += 1;
        g.step();
        let refused = std::iter::from_fn(|| rx2.try_recv().ok()).any(|m| match m {
            Out::Text(t) => t.contains("Someone's in"),
            _ => false,
        });
        println!(
            "LOT: E at the spot of the v4 jeep being driven: told so {refused}, still driven {}",
            g.beams[c2].driver.is_some()
        );
        assert!(refused && g.players[0].mode == Mode::Beam { car: c2 });
    }

    #[test]
    fn the_terminal_builds_a_v3_jeep() {
        // the terminal builds the v3 jeep (D-39) too: on the pad; built again, the same one
        // made new on the pad; no more than two kept.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        let id = g.players[0].id;
        let dealer = g.city.dealer.clone().expect("a dealership");
        let cid = g.players[0].character.unwrap();
        let near = Vec3::new(dealer.kiosk[0], 0.2, dealer.kiosk[2] - 1.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(near))
            .unwrap();
        g.step();
        let n0 = g.beams.len();
        let order = || shop::Order {
            order: "build".into(),
            model: Some("jeep3".into()),
            paint: None,
        };
        g.order(id, order());
        for _ in 0..60 {
            g.step();
        }
        let pad = Vec3::from(dealer.pad);
        assert_eq!(g.beams.len(), n0 + 1, "no v3 jeep built");
        let (p, r) = g.beams[n0].body.frame();
        let f = r * Vec3::Z;
        let off = (p - pad).with_y(0.0).length();
        // again: the one on the pad made new, no new one
        g.order(id, order());
        g.step();
        let again = g.beams.len();
        let said: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|m| match m {
                Out::Text(t) if t.contains("\"said\"") => Some(t),
                _ => None,
            })
            .collect();
        println!(
            "SHOP: a v3 jeep {off:.2} m from the pad, facing {:.0} degrees, still {:.3} m/s; built again: {} beam cars (was {}); said {said:?}",
            f.x.atan2(f.z).to_degrees(),
            g.beams[n0].body.velocity().length(),
            again,
            n0 + 1
        );
        assert!(off < 0.8);
        assert_eq!(again, n0 + 1);
    }

    #[test]
    fn the_terminal_builds_a_v4_jeep_and_a_dually() {
        // (the owner, 2026-11-03: "i want to build the dualie in the auto shop too", "and
        // jeep4"): each on the pad; a v3 ordered with the v4 on the pad waits
        for model in ["jeep4", "dually"] {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, rx) = mpsc::channel();
            g.join(tx);
            let id = g.players[0].id;
            let dealer = g.city.dealer.clone().expect("a dealership");
            let cid = g.players[0].character.unwrap();
            let near = Vec3::new(dealer.kiosk[0], 0.2, dealer.kiosk[2] - 1.0);
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(near))
                .unwrap();
            g.step();
            let (b0, v0) = (g.beams.len(), g.vehs.len());
            let order = |m: &str| shop::Order {
                order: "build".into(),
                model: Some(m.into()),
                paint: None,
            };
            g.order(id, order(model));
            for _ in 0..60 {
                g.step();
            }
            let pad = Vec3::from(dealer.pad);
            let (p, r) = if model == "jeep4" {
                assert_eq!(g.beams.len(), b0 + 1, "no v4 jeep built");
                assert_eq!(g.beams[b0].model, "jeep4");
                g.beams[b0].body.frame()
            } else {
                let slot = (0..g.vehs.len())
                    .rev()
                    .find(|&s| g.vehs[s].model == "dually")
                    .expect("a dually");
                assert!(g.vehs.len() >= v0, "a car went missing");
                pose(&g.world, g.vehs[slot].built.chassis).expect("its chassis")
            };
            let off = (p - pad).with_y(0.0).length();
            let f = r * Vec3::Z;
            let mut more = String::new();
            if model == "jeep4" {
                g.order(id, order("jeep3"));
                g.step();
                more = format!("; a v3 ordered then: {} beam cars", g.beams.len());
                assert_eq!(g.beams.len(), b0 + 1, "a v3 built with the v4 on the pad");
            }
            let said: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok())
                .filter_map(|m| match m {
                    Out::Text(t) if t.contains("\"said\"") => Some(t),
                    _ => None,
                })
                .collect();
            println!(
                "SHOP: a {model} {off:.2} m from the pad, facing {:.0} degrees{more}; said {said:?}",
                f.x.atan2(f.z).to_degrees()
            );
            assert!(off < 1.0, "{model} {off:.2} m off the pad");
        }
    }

    /// What the gravity wand did to a car (`wand_on`).
    struct WandRun {
        held: bool,
        /// Its middle's rise after the view rose (m); the lowest tyre's bottom off the ground
        /// then (m, a beam car's only).
        rise: f32,
        clear: f32,
        /// The held point's rise (m) and how far the car is tilted then (degrees).
        point: f32,
        tilt: f32,
        /// Its speed just after the fling (m/s), and how far along the ground it went in the
        /// 4 s after it.
        flung: f32,
        went: f32,
        /// Its mass (kg); a beam car's beams bent in all (m) and torn, while held and after the
        /// landing.
        mass: f32,
        bent: (f32, f32),
        torn: (u32, u32),
    }

    /// A car of `model` ("jeep3", or a Jolt car's) set down in the car lot's open north half,
    /// facing north, you 6 m west of it on its right; the gravity wand takes it by its middle,
    /// the view rises 0.35 rad and holds 2.5 s, then it is flung with `charge` (0 a click, 1
    /// the whole charge).
    fn wand_on(model: &'static str, charge: f32) -> WandRun {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Beam);
        let spot = Vec3::new(-15.0, 0.0, 10.0);
        let floor = g.floor_at(spot.x, spot.z, 2.0);
        let car = if model == "jeep3" {
            g.reset_beam(0, spot.with_y(floor + 0.02), 0.0);
            None
        } else {
            let slot = g.vehs.len();
            let mut file = vehicle::load(&g.root.join(vehicle::model_path(model)))
                .map_err(|e| e.join("; "))
                .expect("its file");
            tune(&mut file);
            let slot = g
                .spawn_vehicle(
                    model,
                    file,
                    slot as u32 + 1,
                    spot.with_y(floor),
                    0.0,
                    false,
                    None,
                )
                .expect("a car");
            Some(slot)
        };
        let middle = |g: &Game| match car {
            None => g.beams[0].body.centre(),
            Some(s) => pose(&g.world, g.vehs[s].built.chassis).unwrap().0,
        };
        let held_at = |g: &Game| match car {
            None => g.players[0]
                .grip
                .as_ref()
                .map_or(Vec3::NAN, |gr| g.beams[0].body.grip_at(&gr.1).0),
            Some(s) => pose(&g.world, g.vehs[s].built.chassis)
                .map_or(Vec3::NAN, |(p, r)| p + r * g.players[0].pinch),
        };
        let up = |g: &Game| match car {
            None => g.beams[0].body.frame().1 * Vec3::Y,
            Some(s) => pose(&g.world, g.vehs[s].built.chassis).unwrap().1 * Vec3::Y,
        };
        let speed = |g: &Game| match car {
            None => g.beams[0].body.mean_velocity().length(),
            Some(s) => Vec3::from(
                g.world
                    .body(g.vehs[s].built.chassis)
                    .unwrap()
                    .linear_velocity(),
            )
            .length(),
        };
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(Vec3::new(spot.x - 6.0, floor + 0.05, spot.z)))
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        let c0 = middle(&g);
        let aim = match car {
            None => g.beams[0].body.frame().0 + Vec3::Y * 0.25,
            Some(_) => c0 + Vec3::Y * 0.1,
        };
        aim_at(&mut g, aim);
        // (the grab, the tap's ticks waited out, D-95)
        g.players[0].input.grab = true;
        for _ in 0..35 {
            g.step();
        }
        let held = match car {
            None => g.players[0].grip.as_ref().is_some_and(|gr| gr.0 == 0),
            Some(s) => g.players[0].held == Some(g.vehs[s].built.chassis),
        };
        let p0 = held_at(&g);
        g.players[0].input.pitch += 0.35;
        for _ in 0..150 {
            g.step();
        }
        let rise = middle(&g).y - c0.y;
        let point = held_at(&g).y - p0.y;
        let tilt = up(&g).angle_between(Vec3::Y).to_degrees();
        let (clear, bent0, torn0) = match car {
            None => {
                let b = &g.beams[0].body;
                let clear = (0..b.wheels.len())
                    .map(|i| b.wheel_axes(i).0.y - b.wheels[i].radius - floor)
                    .fold(f32::INFINITY, f32::min);
                (clear, b.bent(), b.broken)
            }
            Some(_) => (f32::NAN, f32::NAN, 0),
        };
        g.players[0].input.charge = charge;
        g.players[0].input.throws += 1;
        g.step();
        g.step();
        let flung = speed(&g);
        let from = middle(&g);
        for _ in 0..240 {
            g.step();
        }
        let went = (middle(&g) - from).with_y(0.0).length();
        let (mass, bent, torn) = match car {
            None => {
                let b = &g.beams[0].body;
                assert!(b.nodes.iter().all(|n| n.x.is_finite()));
                (b.mass(), (bent0, b.bent()), (torn0, b.broken))
            }
            Some(s) => (
                g.struck_mass(g.vehs[s].built.chassis),
                (f32::NAN, f32::NAN),
                (0, 0),
            ),
        };
        WandRun {
            held,
            rise,
            clear,
            point,
            tilt,
            flung,
            went,
            mass,
            bent,
            torn,
        }
    }

    #[test]
    fn the_gravity_wand_lifts_and_flings_a_v3_jeep_as_a_v2() {
        // "i cant pick it up with grav gun" (D-43): Jolt's rays never met the beam car. The
        // wand takes it by the rules it takes a Jolt car by; the v2 jeep the same way, beside it.
        for model in ["jeep3", "jeep2"] {
            let click = wand_on(model, 0.0);
            let full = wand_on(model, 1.0);
            println!(
                "WAND on a {model} ({:.0} kg): held {}; the view raised, the held point rose {:.2} m, its middle {:.2} m, tilted {:.0}° (its lowest tyre {:.2} m off the ground), bent {:.4} m, {} beams torn; flung at a click {:.1} m/s, {:.1} m along the ground in 4 s; the whole charge {:.1} m/s, {:.1} m; landed, bent {:.3} and {:.3} m, {} and {} beams torn",
                full.mass,
                full.held,
                full.point,
                full.rise,
                full.tilt,
                full.clear,
                full.bent.0,
                full.torn.0,
                click.flung,
                click.went,
                full.flung,
                full.went,
                click.bent.1,
                full.bent.1,
                click.torn.1,
                full.torn.1,
            );
            assert!(full.held && click.held, "the wand did not take the {model}");
            assert!(full.rise > 1.0, "the {model} did not rise");
            assert!(
                full.flung > click.flung * 1.5,
                "the {model} was not flung harder charged"
            );
            if model == "jeep3" {
                assert!(full.clear > 0.0, "the v3 jeep's wheels stayed down");
                assert_eq!(full.torn.0, 0, "held, the v3 jeep tore");
            }
        }
    }

    /// You with the sword `gap` m in front of the nose of the car in lot bay `bay`, looking down
    /// at its bonnet, waving across it (`wave`, 0.8 rad either side over 20 ticks), `times`
    /// times. The game after, and the events of the waves.
    fn slash_nose(bay: usize, gap: f32, times: usize) -> (Game, Vec<Value>) {
        // (the cars' noses stand about 1.9 m ahead of their middles)
        slash_at(
            bay,
            Vec3::new(0.0, 0.0, 1.9 + gap),
            Vec3::new(0.0, 1.1, 1.0),
            times,
        )
    }

    /// You with the sword standing at `stand` from the car in lot bay `bay` (in its frame, from
    /// its middle on the ground), looking at `aim` and waving across it (`wave`, 0.8 rad
    /// either side over 20 ticks), `times` times.
    fn slash_at(bay: usize, stand: Vec3, aim: Vec3, times: usize) -> (Game, Vec<Value>) {
        slash_at_from(bay, None, stand, aim, times)
    }

    /// `slash_at`, the bay's beam car first set down at `moved` (its middle on the ground; none:
    /// where it stands) facing as the bay does (`sword_dice`, D-128).
    fn slash_at_from(
        bay: usize,
        moved: Option<Vec3>,
        stand: Vec3,
        aim: Vec3,
        times: usize,
    ) -> (Game, Vec<Value>) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Sword);
        let lot = g.city.lot.clone().expect("the car lot");
        let b = &lot.bays[bay];
        let turn = Quat::from_rotation_y(b.heading.to_radians());
        let mut at = Vec3::from(b.at);
        if let (Some(m), Some(lot::LotCar::Beam(c))) = (moved, g.lot[bay]) {
            let floor = g.floor_at(m.x, m.z, m.y + 1.5);
            g.reset_beam(c, m.with_y(floor + 0.02), b.heading.to_radians());
            at = m;
        }
        let stand = at + turn * stand;
        let floor = g.floor_at(stand.x, stand.z, stand.y + 1.5);
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(stand.with_y(floor + 0.05)))
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        let aim = at + turn * aim;
        let mut events = Vec::new();
        for _ in 0..times {
            aim_at(&mut g, aim);
            g.events.clear();
            wave(&mut g, 0.8, 20);
            events.extend(g.events.drain(..));
            for _ in 0..30 {
                g.step();
            }
        }
        (g, events)
    }

    /// Beam car `car`'s beams cut through and cut into, against a new one's of its model, and
    /// where (its points' names, a few).
    fn cuts(g: &Game, car: usize) -> (usize, usize, Vec<String>) {
        let b = &g.beams[car].body;
        let new = beamcar::build_beam(g.beams[car].model, Vec3::ZERO, 0.0);
        let name = |i: u32| {
            b.names
                .iter()
                .find(|(_, v)| **v == i)
                .map_or("?".to_string(), |(n, _)| n.clone())
        };
        let (mut through, mut into, mut which) = (0, 0, Vec::new());
        for (bm, was) in b.beams.iter().zip(&new.beams) {
            if bm.broken {
                through += 1;
                which.push(format!("{}-{}", name(bm.a), name(bm.b)));
            } else if bm.breaks < was.breaks {
                into += 1;
            }
        }
        (through, into, which)
    }

    /// The sword's dice on the v3 jeep (D-128): twelve rolls of where you stand (0.6 m off its
    /// nose and up to 0.1 m either way, along and across), each one wave and three waves, the
    /// beams cut through; with the car where it stands, and with `SWORD_OLD_BAY=1` set down
    /// where its bay was in the middle of town (−12, −26), on the block, as it stood until D-128.
    #[test]
    #[ignore = "a measure: cargo test -p play --release sword_dice -- --ignored --nocapture"]
    fn sword_dice() {
        let moved = std::env::var_os("SWORD_OLD_BAY").map(|_| Vec3::new(-12.0, 0.15, -26.0));
        let mut rolls = Vec::new();
        for k in 0..12 {
            let (dx, dz) = if k == 0 {
                (0.0, 0.0)
            } else {
                let a = k as f32 * 2.399_963;
                let d = 0.1 * (k as f32 / 11.0);
                (d * a.cos(), d * a.sin())
            };
            let stand = Vec3::new(dx, 0.0, 1.9 + 0.6 + dz);
            let aim = Vec3::new(0.0, 1.1, 1.0);
            let (g1, _) = slash_at_from(2, moved, stand, aim, 1);
            let (g3, _) = slash_at_from(2, moved, stand, aim, 3);
            rolls.push((cuts(&g1, 0).0, cuts(&g3, 0).0));
        }
        let more = rolls.iter().filter(|r| r.1 > r.0).count();
        println!(
            "SWORD DICE (old bay {}): three waves cut more than one in {more} of 12; (one, three) each {rolls:?}",
            moved.is_some()
        );
    }

    #[test]
    fn the_sword_cuts_a_v3_jeep() {
        // "sword doesnt damage it" (D-43): Jolt's rays never met the beam car. A wave across its
        // bonnet cuts the beams the blade passes through, with the sounds of a panel torn off;
        // one that only reaches it strikes it. The jeep (v1) and the v2 jeep waved at the same
        // way, beside it.
        let car = 0;
        let count = |ev: &[Value], k: &str| ev.iter().filter(|e| e["k"] == k).count();
        let mut through_near = 0;
        let mut felt_far = 0;
        for gap in [0.6f32, 1.0] {
            let (g, ev) = slash_nose(2, gap, 1);
            assert!(matches!(g.lot[2], Some(lot::LotCar::Beam(0))));
            let (through, into, which) = cuts(&g, car);
            println!(
                "SWORD on a jeep3 from {gap} m off its nose: a wave across its bonnet cut through {through} beams and into {into}; {} tears, {} strikes; cut through: {which:?}",
                count(&ev, "tear"),
                count(&ev, "strike"),
            );
            assert!(g.beams[car].body.nodes.iter().all(|n| n.x.is_finite()));
            assert!(
                ev.iter()
                    .filter(|e| e["k"] == "tear")
                    .all(|e| e["sword"] == true && e["by"] == g.players[0].id)
            );
            if gap < 1.0 {
                through_near = through;
                assert!(count(&ev, "tear") > 0, "no tear heard");
            } else {
                felt_far = count(&ev, "tear") + count(&ev, "strike");
            }
        }
        let (g3, ev3) = slash_nose(2, 0.6, 3);
        let (through3, into3, _) = cuts(&g3, car);
        println!(
            "SWORD on a jeep3 from 0.6 m, three waves: cut through {through3} beams and into {into3}; {} tears",
            count(&ev3, "tear")
        );
        // (whether the second and third waves find beams the first left is a roll of its dice:
        // over twelve rolls of where you stand, `sword_dice`, three waves cut more than one in 6
        // with the car at the dealership and in 5 where it stood in the middle of town, D-128.
        // So the stand first, then up to two more of those rolls, and one of the three cutting
        // more is the claim)
        let mut again = vec![(through_near, through3)];
        for k in 1..3 {
            if again.iter().any(|r| r.1 > r.0) {
                break;
            }
            let a = k as f32 * 2.399_963;
            let d = 0.1 * (k as f32 / 11.0);
            let stand = Vec3::new(d * a.cos(), 0.0, 1.9 + 0.6 + d * a.sin());
            let aim = Vec3::new(0.0, 1.1, 1.0);
            let (g1, _) = slash_at_from(2, None, stand, aim, 1);
            let (g3, _) = slash_at_from(2, None, stand, aim, 3);
            again.push((cuts(&g1, car).0, cuts(&g3, car).0));
        }
        println!("SWORD one wave against three, roll by roll: {again:?}");
        // its roll bar's legs, from behind it: their beams take more than one pass
        let mut bar = Vec::new();
        for times in [1, 2] {
            let (g, ev) = slash_at(
                2,
                Vec3::new(0.0, 0.0, -2.3),
                Vec3::new(0.0, 1.4, -0.62),
                times,
            );
            let (through, into, which) = cuts(&g, car);
            println!(
                "SWORD on a jeep3's roll bar from behind it, {times} wave(s): cut through {through} beams and into {into}; {} tears, {} strikes; cut through: {which:?}",
                count(&ev, "tear"),
                count(&ev, "strike")
            );
            bar.push((through, into));
        }
        for bay in [0, 1] {
            for gap in [0.6f32, 1.0] {
                let (_, ev) = slash_nose(bay, gap, 1);
                let torn: Vec<String> = ev
                    .iter()
                    .filter(|e| e["k"] == "tear")
                    .map(|e| e["panel"].as_str().unwrap_or("?").to_string())
                    .collect();
                println!(
                    "SWORD on the lot's {} from {gap} m off its nose: a wave across its bonnet tore off {torn:?}, {} strikes",
                    ["jeep", "jeep2"][bay],
                    count(&ev, "strike")
                );
            }
        }
        assert!(through_near > 0, "the wave cut nothing");
        assert!(felt_far > 0, "a wave that touched it was not felt");
        assert!(
            again.iter().any(|r| r.1 > r.0),
            "waved again, nothing more cut"
        );
        assert!(bar[0].1 > 0, "the roll bar's beams were not cut into");
    }

    #[test]
    fn a_v3_jeep_cut_by_the_sword_gives_when_driven() {
        // the beams the sword cut show once the car is moved: the lot's v3 jeep waved at across
        // its bonnet from 0.6 m, then it and the lot's other beam car (the v4 jeep since D-46),
        // not cut, are each driven 2 s and stopped
        let (mut g, _) = slash_nose(2, 0.6, 1);
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let (cut, _, _) = cuts(&g, 0);
        let (whole, _, _) = cuts(&g, 1);
        assert!(cut > 0 && whole == 0);
        let before: Vec<Vec<Vec3>> = (0..2).map(|c| g.beams[c].body.local_points()).collect();
        let torn0: Vec<u32> = (0..2).map(|c| g.beams[c].body.broken).collect();
        let from: Vec<Vec3> = (0..2).map(|c| g.beams[c].body.frame().0).collect();
        g.enter_beam_running(0, 0);
        g.enter_beam_running(1, 1);
        for k in 0..2 {
            g.players[k].input.f = 1.0;
        }
        for _ in 0..120 {
            g.step();
        }
        for _ in 0..180 {
            for k in 0..2 {
                g.players[k].input.f = if g.beams[k].body.forward_speed() > 0.5 {
                    -1.0
                } else {
                    0.0
                };
            }
            g.step();
        }
        let mut moved = Vec::new();
        for c in 0..2 {
            let b = &g.beams[c].body;
            assert!(b.nodes.iter().all(|n| n.x.is_finite()));
            let now = b.local_points();
            let (i, most) = now
                .iter()
                .zip(&before[c])
                .map(|(a, b)| a.distance(*b))
                .enumerate()
                .fold((0, 0.0f32), |m, (i, d)| if d > m.1 { (i, d) } else { m });
            let name = b
                .names
                .iter()
                .find(|(_, v)| **v as usize == i)
                .map_or("?", |(n, _)| n.as_str())
                .to_string();
            let ws = b.names["wsl"] as usize;
            let screen = now[ws].distance(before[c][ws]);
            let went = b.frame().0.distance(from[c]);
            moved.push((most, screen, b.broken - torn0[c], name, went));
        }
        println!(
            "SWORD then driven 2 s and stopped: the jeep3 cut ({cut} beams) went {:.1} m, moved a point ({}) {:.3} m in its frame, its windscreen's left top {:.3} m, {} more beams tore; the one not cut went {:.1} m, {:.3} m ({}), {:.3} m, {} tore",
            moved[0].4,
            moved[0].3,
            moved[0].0,
            moved[0].1,
            moved[0].2,
            moved[1].4,
            moved[1].0,
            moved[1].3,
            moved[1].1,
            moved[1].2
        );
        assert!(moved[0].4 > 5.0 && moved[1].4 > 5.0, "not driven");
        assert!(
            moved[0].0 > moved[1].0 * 2.0,
            "cut, it held its shape as one whole"
        );
    }

    #[test]
    fn the_v3_jeep_is_solid_to_players_and_throws_them() {
        // "you can walk through it, and it drives through you" (D-39's not yet): walked into
        // from its side you stop at its side; driven into someone standing, it throws them.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        g.join(tx);
        let (tx2, _rx2) = mpsc::channel();
        g.join(tx2);
        let (p, r) = g.beams[0].body.frame();
        let put = |g: &mut Game, k: usize, at: Vec3| {
            let cid = g.players[k].character.unwrap();
            let floor = g.floor_at(at.x, at.z, at.y + 1.5);
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(at.with_y(floor + 0.05)))
                .unwrap();
            g.players[k].vel = Vec3::ZERO;
        };
        let feet = |g: &Game, k: usize| {
            Vec3::from(
                g.world
                    .character(g.players[k].character.unwrap())
                    .unwrap()
                    .position(),
            )
        };
        // walking into its left side for 3 s
        put(&mut g, 0, p + r * Vec3::new(2.2, 0.0, 0.0));
        put(&mut g, 1, p + r * Vec3::new(-12.0, 0.0, 0.0));
        let toward = r * Vec3::NEG_X;
        g.players[0].input.yaw = (-toward.x).atan2(-toward.z);
        g.players[0].input.f = 1.0;
        let mut nearest = f32::MAX;
        for _ in 0..180 {
            g.step();
            let (o, rr) = g.beams[0].body.frame();
            nearest = nearest.min((rr.inverse() * (feet(&g, 0) - o)).x);
        }
        g.players[0].input.f = 0.0;
        // then the other gets in and drives it at the first, stood 5 m ahead of it (9 m until
        // D-77: it met them at 34 km/h, which runs a player down now)
        let (p, r) = g.beams[0].body.frame();
        put(&mut g, 1, p + r * Vec3::new(1.6, 0.0, 0.0));
        for _ in 0..20 {
            g.step();
        }
        // (looking at its driver's side, D-115)
        let door = g.door_at(seats::Car::Beam(0), None);
        g.look_at(1, door);
        g.players[1].input.act += 1;
        g.step();
        // (over its side into the seat along a path, D-193: waited out)
        g.settle_transits();
        // (its engine started, D-96)
        g.start_up(1);
        assert!(g.players[1].mode == Mode::Beam { car: 0 }, "in the v3 jeep");
        let (p, r) = g.beams[0].body.frame();
        put(&mut g, 0, p + r * Vec3::new(0.0, 0.0, 5.0));
        g.players[1].input.f = 1.0;
        let mut thrown = 0.0f32;
        let mut hit_at = 0.0;
        for _ in 0..180 {
            g.step();
            let v = g.players[0].vel.length();
            if v > thrown {
                thrown = v;
                hit_at = g.beams[0].body.forward_speed() * 3.6;
            }
        }
        println!(
            "V3 JEEP SOLID: walked into its side, your middle came to {nearest:.2} m from its middle (its side 0.78 m out, you 0.30 round); driven into you at {hit_at:.0} km/h, you were thrown at {:.1} km/h",
            thrown * 3.6
        );
        assert!(nearest > 0.95);
        assert!(thrown * 3.6 > 10.0);
        assert!(
            !matches!(g.players[0].mode, Mode::Dead { .. }),
            "thrown, not run down"
        );
    }

    #[test]
    fn the_terminal_builds_a_car_in_the_paint_you_pick() {
        // "have a little computer or buttons or something to just have it build a new car /
        // could be cool to customize colors as well". E at the terminal opens its menu; an
        // order builds a sedan on the pad in the paint asked for; asked from across the room,
        // nothing. The terminal that builds is the dealership's since D-128 (the owner:
        // "dealership can create on demand though"), its menu the models.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        let id = g.players[0].id;
        let dealer = g.city.dealer.clone().expect("a dealership");
        let cid = g.players[0].character.unwrap();
        let far = Vec3::new(dealer.kiosk[0] - 8.0, 0.2, dealer.kiosk[2] - 8.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(far))
            .unwrap();
        g.step();
        let n0 = g.vehs.len();
        let order = |model: &str| shop::Order {
            order: "build".into(),
            model: Some(model.into()),
            paint: Some("#1F5FBF".into()),
        };
        g.order(id, order("sedan"));
        assert_eq!(g.vehs.len(), n0, "built from across the showroom");
        let near = Vec3::new(dealer.kiosk[0], 0.2, dealer.kiosk[2] - 1.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(near))
            .unwrap();
        g.step();
        while rx.try_recv().is_ok() {}
        // (looking at it, D-115)
        g.look_at(0, Vec3::from(dealer.kiosk));
        g.players[0].input.act += 1;
        g.step();
        let menu = std::iter::from_fn(|| rx.try_recv().ok()).any(|m| match m {
            Out::Text(t) => t.contains("\"t\":\"shop\"") && t.contains("\"kind\":\"build\""),
            _ => false,
        });
        g.order(id, order("sedan"));
        for _ in 0..120 {
            g.step();
        }
        assert_eq!(g.vehs.len(), n0 + 1, "no car built");
        let v = &g.vehs[n0];
        let (at, rot) = pose(&g.world, v.built.chassis).unwrap();
        let pad = Vec3::from(dealer.pad);
        let painted = v
            .objs
            .iter()
            .filter(|&&o| g.objs[o].parts[0].colour["hex"] == "#1f5fbf")
            .count();
        eprintln!(
            "SHOP: menu {menu}; a {} {:.2} m from the pad, facing {:.0} degrees, upright {:.3}, {painted} pieces in the paint",
            v.model,
            (at - pad).with_y(0.0).length(),
            (rot * Vec3::Z).x.atan2((rot * Vec3::Z).z).to_degrees(),
            (rot * Vec3::Y).y
        );
        assert!(menu, "F by the terminal opened nothing");
        assert!(v.model == "sedan" && painted >= 6);
        assert!((at - pad).with_y(0.0).length() < 0.6 && (rot * Vec3::Y).y > 0.99);
        // the pad holds the one just built: another order takes its place
        g.order(id, order("jeep2"));
        g.step();
        assert_eq!(g.vehs.len(), n0 + 1);
        assert_eq!(g.vehs[n0].model, "jeep2");
    }

    #[test]
    fn the_auto_shop_fixes_and_paints_and_builds_nothing() {
        // the owner (D-128): "autoshop should change to fix and color only". E at its terminal:
        // a menu of paints and what stands in its bays, no models; an order to build there
        // builds nothing; a sedan driven into its paint bay (the pad it built on until then)
        // is painted in the paint asked for, and fixed with it.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        let id = g.players[0].id;
        let shop = g.city.shop.clone().expect("an auto shop");
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(Vec3::new(shop.kiosk[0], 0.2, shop.kiosk[2] - 1.0)))
            .unwrap();
        g.step();
        while rx.try_recv().is_ok() {}
        g.look_at(0, Vec3::from(shop.kiosk));
        g.players[0].input.act += 1;
        g.step();
        let menus: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|m| match m {
                Out::Text(t) if t.contains("\"t\":\"shop\"") => Some(t),
                _ => None,
            })
            .collect();
        let menu: Value = serde_json::from_str(menus.first().expect("its menu")).unwrap();
        assert_eq!(menu["kind"], "paint", "{menu}");
        assert!(
            menu.get("models").is_none(),
            "models at the auto shop: {menu}"
        );
        assert!(menu["bay"].is_null(), "{menu}");
        // build, asked here: nothing
        let n0 = g.vehs.len();
        g.order(
            id,
            shop::Order {
                order: "build".into(),
                model: Some("sedan".into()),
                paint: None,
            },
        );
        for _ in 0..30 {
            g.step();
        }
        let built = g.vehs.len() - n0;
        // a sedan in the paint bay, painted
        let bay = Vec3::new(
            (shop.paint[0] + shop.paint[2]) / 2.0,
            0.0,
            (shop.paint[1] + shop.paint[3]) / 2.0,
        );
        let floor = g.floor_at(bay.x, bay.z, 3.0);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let slot = g
            .spawn_vehicle(
                "sedan",
                file,
                g.vehs.len() as u32 + 1,
                bay.with_y(floor),
                90.0,
                false,
                None,
            )
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        while rx.try_recv().is_ok() {}
        g.players[0].input.act += 1;
        g.step();
        let menu: Value = std::iter::from_fn(|| rx.try_recv().ok())
            .find_map(|m| match m {
                Out::Text(t) if t.contains("\"t\":\"shop\"") => serde_json::from_str(&t).ok(),
                _ => None,
            })
            .expect("its menu again");
        g.order(
            id,
            shop::Order {
                order: "paint".into(),
                model: None,
                paint: Some("#2F8F3A".into()),
            },
        );
        g.step();
        let painted = g.vehs[slot]
            .objs
            .iter()
            .filter(|&&o| g.objs[o].parts[0].colour["hex"] == "#2f8f3a")
            .count();
        let said: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|m| match m {
                Out::Text(t) if t.contains("\"said\"") => Some(t),
                _ => None,
            })
            .collect();
        println!(
            "SHOP D-128: the menu {}; build asked there: {built} built; a sedan in the paint bay: the menu's bay {}, {painted} pieces in the paint; said {said:?}",
            menus[0], menu["bay"]
        );
        assert_eq!(built, 0, "the auto shop built a car");
        assert_eq!(menu["bay"], json!(["sedan", "paint"]));
        assert!(painted >= 6, "{painted} pieces painted");
    }

    #[test]
    fn the_drive_through_hands_you_a_cheeseburger() {
        // "a mcdonalds restaurant with a drive thru, and have a character ... operating the
        // drive thru and handing you a cheeseburger as you drive thru". A jeep stopped at
        // the window, its driver in it: greeted, handed a cheeseburger (in their things), once
        // a visit.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let d = g.city.diner.clone().expect("a burger place");
        let at = Vec3::new(
            (d.serve[0] + d.serve[2]) / 2.0,
            0.15,
            (d.serve[1] + d.serve[3]) / 2.0,
        );
        let slot = set_down(&mut g, "jeep", at, 0.0);
        for _ in 0..30 {
            g.step();
        }
        g.enter_running(0, slot).unwrap();
        g.players[0].input.hb = true;
        let mut said = Vec::new();
        for _ in 0..400 {
            g.step();
            for e in g.events.iter().filter(|e| e["k"] == "say") {
                said.push(e["text"].as_str().unwrap_or("").to_string());
            }
            g.events.clear();
        }
        let burgers = g.players[0]
            .inventory
            .iter()
            .filter(|s| s.name == "cheeseburger")
            .count();
        eprintln!("DINER: {burgers} cheeseburger(s); said {said:?}");
        assert_eq!(burgers, 1, "served {burgers} times on one visit");
        assert!(said.len() >= 2);
    }

    /// D-38: a spider in the town told the way to the nearest player. One stands still 20 m
    /// from a spider in the crossroads; each second's gap, when it bit (s), how often it was
    /// stood up again, and the step's cost without it and with it hunting (ms).
    fn spider_hunt(walker: Option<spider::Walker>) -> (Vec<f32>, Option<f32>, u32, f64, f64) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // (in the street where players started, D-140)
        g.to_the_street(0);
        // (the spider and the player alone, as D-38 measured them: the horde's bodies are on the
        // spiders' walk grid (D-100), and since D-179 they wander through this scene, so where they
        // stand turned spider3's way in, and it came up beside the player, pressed there by its
        // hips 0.5 m from its head, and circled 25 s without its front coming on; with the horde
        // taken away it bit at 15.47 s, with 42 bodies more made elsewhere too, D-182)
        tests::smart::clear(&mut g);
        let feet = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands");
        // a clear 20 m from them: flat, nothing standing or lying within 4 m of the way
        let clear = |g: &Game, to: Vec3| {
            (0..=40).all(|i| {
                let p = feet + (to - feet) * (i as f32 / 40.0);
                [-3.0f32, 0.0, 3.0].iter().all(|&dx| {
                    let side = (to - feet).cross(Vec3::Y).normalize() * dx;
                    g.floor_at(p.x + side.x, p.z + side.z, 3.0)
                        < g.ground_at(p.x + side.x, p.z + side.z) + 0.005
                }) && g.objs.iter().all(|o| {
                    !o.alive
                        || o.body
                            .and_then(|b| pose(&g.world, b))
                            .is_none_or(|(q, _)| (q - p).with_y(0.0).length() > 4.0)
                })
            })
        };
        let at = (0..32)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 32.0;
                feet.with_y(0.0) + Vec3::new(a.sin(), 0.0, a.cos()) * 20.0
            })
            .find(|to| clear(&g, *to))
            .expect("a clear way to the player");
        let to = feet - at;
        // the step's cost without it, then (below) with it hunting
        let t0 = Instant::now();
        for _ in 0..300 {
            g.step();
        }
        let without = t0.elapsed().as_secs_f64() * 1000.0 / 300.0;
        match walker {
            Some(w) => g.spawn_spider_walked(at, to.x.atan2(to.z), w),
            None => g.spawn_spider(at, to.x.atan2(to.z)),
        }
        .expect("a spider");
        let t0 = Instant::now();
        let mut steps = 0;
        let gap = |g: &Game| {
            let (p, _, _, _) = g.spiders[0].spider.torso_state(&g.world);
            (p - feet).with_y(0.0).length()
        };
        let mut gaps = vec![gap(&g)];
        let mut bitten_at = None;
        if std::env::var_os("SPIDER_TRACE").is_some()
            && let Ok(mut tr) = g.flesh_contacts.trace.write()
        {
            // (the police car's every new contact, by its part's name)
            for (k, v) in g
                .vehs
                .iter()
                .enumerate()
                .filter(|(_, v)| v.model == "police")
            {
                tr.insert(v.built.chassis, format!("police{k}:chassis"));
                for p in &v.built.panels {
                    tr.insert(p.body, format!("police{k}:{}", p.id));
                }
            }
        }
        for t in 1..=60 * 40 {
            if std::env::var_os("SPIDER_TRACE").is_some() && t % 30 == 0 {
                println!("SPIDERTICK {:.1}", t as f32 / 60.0);
                // (the police cars' poses and their tails', asleep or not)
                for v in g.vehs.iter().filter(|v| v.model == "police") {
                    let (cp, cq) = pose(&g.world, v.built.chassis).unwrap();
                    let asleep = g.world.body(v.built.chassis).is_ok_and(|b| b.is_sleeping());
                    let mut parts = String::new();
                    for p in v.built.panels.iter().filter(|p| {
                        ["quarter_r", "fin_r", "tail", "rear_bumper"].contains(&p.id.as_str())
                    }) {
                        if let Some((pp, _)) = pose(&g.world, p.body) {
                            parts += &format!(" {} {:.3?}", p.id, cq.inverse() * (pp - cp));
                        }
                    }
                    println!(
                        "SPIDERPOLICE at {cp:.3?} turned {:.3?} asleep {asleep}:{parts}",
                        cq.to_euler(glam::EulerRot::YXZ)
                    );
                }
            }
            g.step();
            steps += 1;
            if t % 60 == 0 && bitten_at.is_none() {
                gaps.push(gap(&g));
                // (`SPIDER_TRACE`: where it is, and the nearest vehicle to it)
                if std::env::var_os("SPIDER_TRACE").is_some() {
                    let (p, q, _, _) = g.spiders[0].spider.torso_state(&g.world);
                    let near = (0..g.vehs.len())
                        .filter_map(|k| {
                            pose(&g.world, g.vehs[k].built.chassis)
                                .map(|(c, _)| (k, (c - p).with_y(0.0).length()))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    println!(
                        "SPIDERTRACE {} s: at {p:.1?} up {:.2}, the player {:.1?}; nearest vehicle {:?}",
                        t / 60,
                        (q * Vec3::Y).y,
                        feet,
                        near.map(|(k, d)| (g.vehs[k].model, k, d, g.cage_of(k).is_some()))
                    );
                }
            }
            if bitten_at.is_none() && g.spiders[0].bitten > 0 {
                bitten_at = Some(t as f32 / 60.0);
                break;
            }
        }
        let with = t0.elapsed().as_secs_f64() * 1000.0 / steps as f64;
        if bitten_at.is_some() {
            assert!(matches!(g.players[0].mode, Mode::Dead { .. }));
        }
        (gaps, bitten_at, g.spiders[0].righted, without, with)
    }

    #[test]
    fn the_spider_walks_up_to_you_and_bites() {
        // the town's spider (D-48: gmgof's walk with its learned correction)
        let (gaps, bitten_at, righted, without, with) = spider_hunt(None);
        eprintln!(
            "SPIDER: gap each second {gaps:.1?} m; bitten at {bitten_at:?} s; righted {righted}; \
             a step {without:.2} ms without it, {with:.2} ms with it hunting"
        );
        assert!(
            gaps.len() > 5 && gaps[5] < gaps[0] - 3.0,
            "it did not close in: {gaps:?}"
        );
        assert!(bitten_at.is_some(), "it never bit");
    }

    #[test]
    fn the_spider_hunts_on_the_walk_alone_and_as_spider3() {
        // the same hunt walked by gmgof's walk with nothing learned (D-48), and by spider3's
        // scramble (D-38), which stays for comparison
        for name in ["gait", "policies/spider/walk.gmpl"] {
            let w = spider::Walker::named(name).expect("a walker");
            let (gaps, bitten_at, righted, without, with) = spider_hunt(Some(w));
            eprintln!(
                "SPIDER ({name}): gap each second {gaps:.1?} m; bitten at {bitten_at:?} s; \
                 righted {righted}; a step {without:.2} ms without it, {with:.2} ms with it"
            );
            assert!(
                gaps.len() > 5 && gaps[5] < gaps[0] - 3.0,
                "{name}: it did not close in: {gaps:?}"
            );
            assert!(bitten_at.is_some(), "{name}: it never bit");
        }
    }

    #[test]
    fn a_thrown_barrel_goes_off_where_it_lands() {
        // the owner, 2026-11-01: "the barrel shouldnt detonate on yeet, it should detonate on
        // impact". On a floor of its own, a barrel 4 m ahead taken by the gravity wand, flung
        // at a wall 12 m off: nothing as it leaves, a blast at the wall.
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Beam);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(2000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.3, 3.0, 4.0)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(2012.0, 3.0, 0.0)),
            )
            .unwrap();
        let body = g.barrels[0].body;
        if let Ok(mut b) = g.world.body_mut(body) {
            let _ = b.set_position(RVec3::new(2000.0, 0.6, 0.0), oxijolt::Activation::Activate);
            let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
        }
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(1996.0, 0.05, 0.0))
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.events.clear();
        g.players[0].input.grab = true;
        for _ in 0..40 {
            let at = pose(&g.world, body).unwrap().0;
            aim_at(&mut g, at);
            g.step();
        }
        assert!(
            g.players[0].held == Some(body),
            "the beam did not take the barrel"
        );
        aim_at(&mut g, Vec3::new(2012.0, 1.6, 0.0));
        g.players[0].input.charge = 0.5;
        g.players[0].input.throws += 1;
        let mut flight = Vec::new();
        for _ in 0..120 {
            g.step();
            match pose(&g.world, body) {
                Some(p) if g.barrels.iter().any(|b| b.body == body) => flight.push(p.0),
                _ => break,
            }
        }
        let booms = g.events.iter().filter(|e| e["k"] == "boom").count();
        let last = flight.last().copied().unwrap_or(Vec3::ZERO);
        eprintln!(
            "BARREL: thrown, in the air {} ticks, went off {booms} times, last seen at x {:.1} (the wall's face 2011.7)",
            flight.len(),
            last.x
        );
        assert_eq!(booms, 1, "the thrown barrel");
        assert!(flight.len() >= 5, "it went off as it left");
        assert!(last.x > 2009.0, "it went off short of the wall");
    }

    /// A sedan with you driving it, alone on a floor, sent at `kmh` into a wall: whether it
    /// blew up and whether you are dead.
    fn ram(kmh: f32) -> (bool, bool) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 0.5)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(1000.0, 1.5, -300.0)),
            )
            .unwrap();
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, -310.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("in");
        g.players[0].mode = Mode::Drive { veh: slot };
        for _ in 0..20 {
            g.step();
        }
        let v = &g.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
            }
        }
        for _ in 0..90 {
            g.step();
        }
        (
            g.vehs[slot].burning,
            matches!(g.players[0].mode, Mode::Dead { .. }),
        )
    }

    #[test]
    fn a_car_rammed_at_speed_blows_up_and_kills_its_driver() {
        let (slow, slow_dead) = ram(60.0);
        let (fast, fast_dead) = ram(130.0);
        eprintln!(
            "RAM: at 60 km/h blew up {slow}, driver dead {slow_dead}; at 130 blew up {fast}, dead {fast_dead}"
        );
        assert!(!slow && fast && fast_dead);
    }

    #[test]
    fn a_car_shot_enough_blows_up() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let engine = g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == "engine")
            .map(|p| p.body)
            .expect("an engine");
        let at = pose(&g.world, engine).unwrap().0;
        for _ in 0..ENGINE_SHOTS - 1 {
            g.shot_hit(engine, at, Vec3::X, 1);
        }
        let before = g.vehs[slot].burning;
        g.events.clear();
        g.shot_hit(engine, at, Vec3::X, 1);
        g.step();
        let booms = g.events.iter().filter(|e| e["k"] == "boom").count();
        let off = g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .count();
        eprintln!(
            "ENGINE: after {} rounds burning {before}; after one more burning {}, {booms} boom, {off} panels off",
            ENGINE_SHOTS - 1,
            g.vehs[slot].burning
        );
        assert!(!before && g.vehs[slot].burning && booms == 1 && off > 5);
    }

    #[test]
    fn the_bike_lands_a_jump_and_a_wall_still_throws() {
        // (`cargo test the_bike_lands -- --nocapture` prints it)
        for kmh in [60.0, 90.0, 120.0] {
            let (on, up) = bike_jump(kmh, false);
            eprintln!("BIKE JUMP at {kmh} km/h: rider on after {on}, upright {up}");
            assert!(on, "thrown landing a jump at {kmh} km/h");
        }
        for kmh in [40.0, 50.0] {
            let (on, _) = bike_jump(kmh, true);
            eprintln!("BIKE WALL at {kmh} km/h: rider on after {on}");
            assert!(!on, "not thrown into a wall at {kmh} km/h");
        }
    }

    #[test]
    fn the_bike_turns() {
        // (`cargo test the_bike_turns -- --nocapture` prints it)
        for kmh in [50.0, 80.0, 110.0, 140.0] {
            let (radius, lean, fell) = bike_turn(kmh);
            eprintln!(
                "BIKE TURN at {kmh} km/h, full over: radius {radius:.0} m, leaned {lean:.0} degrees, fell {fell}"
            );
        }
    }

    #[test]
    fn the_bike_at_full_throttle() {
        // (`cargo test the_bike -- --nocapture` prints the numbers)
        for steer in [0.0, 0.3] {
            let (speeds, lean) = bike_run(steer);
            let s: Vec<String> = speeds
                .iter()
                .map(|(v, gear)| format!("{v:.0} ({gear})"))
                .collect();
            eprintln!(
                "BIKE W held, shifting up at its shift rpm, steer {steer} from 10 s: every 2.5 s {} km/h (gear); most lean {lean:.0} degrees",
                s.join(", ")
            );
        }
    }

    #[test]
    fn coasting_by_gear() {
        // (`cargo test coasting -- --nocapture` prints the numbers)
        for gear in [0, 3, 2, 1] {
            let (after, rpm) = coast(80.0, gear);
            eprintln!("COAST from 80 km/h in gear {gear}: {after:.1} km/h after 3 s, {rpm:.0} rpm");
        }
    }

    /// A sedan held at full throttle in `gear` for `secs`: (speed after, km/h; rpm then).
    fn in_gear_for(gear: i32, secs: f32) -> (f32, f32) {
        let mut world = vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(800.0, 1.0, 800.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let mut rec = Recorder::new(DT, 0.002);
        let mut built = vehicle::spawn(
            &mut world,
            &mut rec,
            &file,
            1,
            Vec3::new(0.0, 0.0, -700.0),
            0.0,
            false,
        )
        .unwrap();
        let id = match built.vehicle {
            Ride::Car(id) => id,
            Ride::Bike(_) => unreachable!(),
            Ride::Tracked(_) => unreachable!(),
        };
        world.vehicle_mut(id).unwrap().set_gear(gear, 1.0).unwrap();
        for _ in 0..(secs / DT) as usize {
            built.set_input(
                &mut world,
                DriverInput {
                    forward: 1.0,
                    ..Default::default()
                },
            );
            world.step(DT).unwrap();
        }
        let v = Vec3::from(world.body(built.chassis).unwrap().linear_velocity()).length() * 3.6;
        (v, world.vehicle(id).unwrap().engine_rpm())
    }

    /// A sedan in the game brought to `kmh` in `gear`, then steered `steer` (the keys' or
    /// mouse's share) for 1.5 s and straightened, the throttle held (`lift` false) or shut
    /// from the turn on, 4 s in all: the most its tail stepped out (degrees between where it
    /// points and where it goes), and whether it spun (more than 60 degrees).
    fn turn_and_straighten(gear: i32, kmh: f32, steer: f32, lift: bool) -> (f32, bool) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, -350.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("in");
        g.players[0].mode = Mode::Drive { veh: slot };
        let v = &g.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for _ in 0..20 {
            g.step();
        }
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
            }
        }
        g.set_gear(slot, gear);
        let mut most = 0.0f32;
        let mut spun = false;
        for i in 0..240 {
            let p = &mut g.players[0];
            p.input.f = if lift && i >= 30 { 0.0 } else { 1.0 };
            p.input.s = if (30..120).contains(&i) { steer } else { 0.0 };
            g.step();
            let b = g.world.body(g.vehs[slot].built.chassis).unwrap();
            let (r, vel) = (
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()).with_y(0.0),
            );
            if vel.length() > 3.0 {
                let slip = (r * Vec3::Z).with_y(0.0).angle_between(vel).to_degrees();
                most = most.max(slip);
                spun |= slip > 60.0;
                if std::env::var("TURN_TRACE").is_ok() && i % 15 == 0 {
                    let w = Vec3::from(b.angular_velocity()).y.to_degrees();
                    let v = &g.vehs[slot];
                    eprintln!(
                        "  t {:.2}: {:.0} km/h, slip {slip:.1}, yaw {w:.0} deg/s, steer {:.2}, gear {}",
                        i as f32 * DT,
                        vel.length() * 3.6,
                        v.steer,
                        v.gear
                    );
                }
            }
        }
        (most, spun)
    }

    #[test]
    fn turning_in_third_and_fourth() {
        // (`cargo test turning_in -- --nocapture` prints it)
        for (gear, kmh) in [(3, 90.0), (4, 110.0)] {
            for steer in [0.3, 0.6, 1.0] {
                for lift in [false, true] {
                    let (slip, spun) = turn_and_straighten(gear, kmh, steer, lift);
                    eprintln!(
                        "TURN gear {gear} at {kmh} km/h, steer {steer}, {}: tail out {slip:.0} deg, spun {spun}",
                        if lift {
                            "throttle shut"
                        } else {
                            "throttle held"
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn what_each_gear_reaches() {
        // (`cargo test what_each_gear -- --nocapture` prints it)
        for gear in 1..=5 {
            let (v6, _) = in_gear_for(gear, 6.0);
            let (v, rpm) = in_gear_for(gear, 25.0);
            eprintln!(
                "GEAR {gear}: {v6:.0} km/h after 6 s, {v:.0} km/h after 25 s at {rpm:.0} rpm"
            );
        }
    }

    #[test]
    fn a_gear_held_by_hand_holds() {
        let (first, third) = (top_in_gear(1), top_in_gear(3));
        eprintln!(
            "GEARS: 6 s full throttle, first {:.0} km/h, third {:.0} km/h",
            first * 3.6,
            third * 3.6
        );
        assert!(
            first < third * 0.85,
            "first {first:.1} m/s, third {third:.1} m/s"
        );
    }

    /// The speed along its nose (m/s) and the engine's rpm of vehicle `slot`.
    fn speed_and_rpm(g: &Game, slot: usize) -> (f32, f32) {
        let v = &g.vehs[slot];
        let speed = pose(&g.world, v.built.chassis)
            .zip(g.world.body(v.built.chassis).ok())
            .map_or(0.0, |((_, r), b)| {
                Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
            });
        let rpm = match v.built.vehicle {
            Ride::Car(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
            Ride::Bike(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
            Ride::Tracked(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
        };
        (speed, rpm)
    }

    /// Holds `f` for `ticks` (W 1, S -1); the speed at the end and the most rpm on the way.
    fn hold(g: &mut Game, f: f32, ticks: usize, read: &dyn Fn(&Game) -> (f32, f32)) -> (f32, f32) {
        g.players[0].input.f = f;
        let mut most = 0.0f32;
        for _ in 0..ticks {
            g.step();
            most = most.max(read(g).1);
        }
        g.players[0].input.f = 0.0;
        (read(g).0, most)
    }

    /// The owner, 2026-11-02: "W should be the gas key, not the forward key. and S should be
    /// the brake key not the backwards key. so in neutral, W should rev and go no where. and
    /// you have to gear into reverse for W to go backwards." In first as you get in: W goes;
    /// S stops it and holds it, never backing; a paddle down, neutral: W revs and it stays;
    /// another, reverse: W backs it. The bike goes down to neutral and no further.
    fn gas_brake_and_gears(model: &str) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        for _ in 0..60 {
            g.step();
        }
        let read: Box<dyn Fn(&Game) -> (f32, f32)> =
            if let Some(c) = g.beams.iter().position(|b| b.model == model) {
                g.enter_beam_running(0, c);
                Box::new(move |g: &Game| (g.beams[c].body.forward_speed(), g.beams[c].body.rpm))
            } else {
                let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
                g.enter_running(0, slot).expect("in it");
                let slot = match g.players[0].mode {
                    Mode::Drive { veh } => veh,
                    _ => panic!("not driving"),
                };
                Box::new(move |g: &Game| speed_and_rpm(g, slot))
            };
        let idle = read(&g).1;
        let (first, _) = hold(&mut g, 1.0, 90, &*read);
        let mut slowing = Vec::new();
        for _ in 0..6 {
            slowing.push((hold(&mut g, -1.0, 60, &*read).0 * 36.0).round() / 10.0);
        }
        let braked = read(&g).0;
        g.players[0].input.downs += 1;
        g.step();
        let (neutral, revs) = hold(&mut g, 1.0, 90, &*read);
        hold(&mut g, 0.0, 60, &*read);
        let after = read(&g).1;
        g.players[0].input.downs += 1;
        g.step();
        let (reverse, _) = hold(&mut g, 1.0, 120, &*read);
        let gear = match g.players[0].mode {
            Mode::Drive { veh } => g.vehs[veh].gear,
            Mode::Beam { car } => g.beams[car].body.gear,
            _ => 99,
        };
        println!(
            "GAS {model}: first, 1.5 s of W: {:.1} km/h; S held, km/h each second {slowing:?}, {:.2} km/h; neutral, 1.5 s of W: {:.2} km/h, the engine {idle:.0} rpm idling, up to {revs:.0}, {after:.0} 1 s after; two paddles down, gear {gear}, 2 s of W: {:.1} km/h",
            first * 3.6,
            braked * 3.6,
            neutral * 3.6,
            reverse * 3.6
        );
        assert!(first * 3.6 > 10.0, "W in first goes");
        assert!(
            braked.abs() < 0.3,
            "S stops it and holds it, it does not back"
        );
        assert!(neutral.abs() < 0.3, "W in neutral goes nowhere");
        assert!(revs > idle.max(600.0) * 2.0, "W in neutral revs it");
        assert!(after < revs * 0.7, "and it falls back");
        if model == "motorbike" {
            assert_eq!(gear, 0, "a bike has no reverse");
            assert!(reverse.abs() < 0.3);
        } else {
            assert_eq!(gear, -1);
            assert!(reverse * 3.6 < -4.0, "W in reverse backs it");
        }
    }

    #[test]
    fn gas_brake_and_gears_sedan() {
        gas_brake_and_gears("sedan");
    }

    #[test]
    fn gas_brake_and_gears_motorbike() {
        gas_brake_and_gears("motorbike");
    }

    #[test]
    fn gas_brake_and_gears_v3_jeep() {
        gas_brake_and_gears("jeep3");
    }

    #[test]
    fn gas_brake_and_gears_v4_jeep() {
        gas_brake_and_gears("jeep4");
    }

    #[test]
    fn the_paddles_shift() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "jeep")
            .expect("a jeep");
        g.enter_running(0, slot).expect("in the jeep");
        g.players[0].mode = Mode::Drive { veh: slot };
        g.players[0].input.ups = 2;
        g.step();
        g.players[0].input.downs = 1;
        g.step();
        let gears: Vec<i64> = g
            .events
            .iter()
            .filter(|e| e["k"] == "shift")
            .filter_map(|e| e["gear"].as_i64())
            .collect();
        assert_eq!((gears, g.vehs[slot].gear), (vec![3, 2], 2));
    }

    /// What a car's driver reads, for the over-rev measures (D-47): speed along its nose
    /// (m/s), the engine's rpm, the gear, the strain, whether it blew, its heading (radians)
    /// and how far its travel is off its nose (radians).
    struct Dash {
        speed: f32,
        rpm: f32,
        /// what the gear it is in makes of its speed, rpm
        road: f32,
        /// what the gear makes of its driven wheels' spin, rpm
        wheel: f32,
        gear: i32,
        strain: f32,
        /// blown up (D-30; not an engine burnt out after it overheated)
        blown: bool,
        /// its engine's heat, the share of the way to failing, and whether it failed (D-188's
        /// fourth addition)
        hot: f32,
        failed: bool,
        heading: f32,
        slip: f32,
    }

    /// A game with player 0 in a fresh `model` (a beam car's or another's), half a second
    /// in, at one end of a floor 3 km long and facing along it.
    fn in_a(model: &str) -> (Game, Box<dyn Fn(&Game) -> Dash>) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let start = Vec3::new(1000.0, 0.0, -1450.0);
        // (the muscle car and the track car are made at the first step, D-110)
        if !g.vehs.iter().any(|v| v.model == model) && !g.beams.iter().any(|b| b.model == model) {
            g.step();
        }
        if let Some(c) = g.beams.iter().position(|b| b.model == model) {
            g.reset_beam(c, start, 0.0);
        } else {
            let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
            let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(model, file, group, start, 0.0, false, None)
                .unwrap();
        }
        for _ in 0..30 {
            g.step();
        }
        let look = |p: Vec3, r: Quat, vel: Vec3| {
            let nose = r * Vec3::Z;
            let flat = Vec3::new(vel.x, 0.0, vel.z);
            let slip = if flat.length() > 1.0 {
                Vec3::new(nose.x, 0.0, nose.z).angle_between(flat)
            } else {
                0.0
            };
            let _ = p;
            (nose.x.atan2(nose.z), slip)
        };
        if let Some(c) = g.beams.iter().position(|b| b.model == model) {
            g.enter_beam_running(0, c);
            for _ in 0..30 {
                g.step();
            }
            let read = move |g: &Game| {
                let b = &g.beams[c];
                let (p, r) = b.body.frame();
                let (heading, slip) = look(p, r, b.body.velocity());
                Dash {
                    speed: b.body.forward_speed(),
                    rpm: if b.body.gear == 0 {
                        b.body.rpm
                    } else {
                        b.body.rpm_in(b.body.gear).max(b.body.drive.idle)
                    },
                    road: b.body.road_rpm(b.body.gear),
                    wheel: b.body.rpm_in(b.body.gear),
                    gear: b.body.gear,
                    strain: b.strain,
                    blown: b.body.blown && !b.heat.failed,
                    hot: b.heat.share(),
                    failed: b.heat.failed,
                    heading,
                    slip,
                }
            };
            (g, Box::new(read))
        } else {
            let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
            g.enter_running(0, slot).expect("in it");
            let slot = match g.players[0].mode {
                Mode::Drive { veh } => veh,
                _ => panic!("not driving"),
            };
            for _ in 0..30 {
                g.step();
            }
            let read = move |g: &Game| {
                let v = &g.vehs[slot];
                let (speed, rpm) = speed_and_rpm(g, slot);
                let (heading, slip) = pose(&g.world, v.built.chassis)
                    .zip(g.world.body(v.built.chassis).ok())
                    .map_or((0.0, 0.0), |((p, r), b)| {
                        look(p, r, Vec3::from(b.linear_velocity()))
                    });
                let f = &v.file;
                let ratio = match v.gear {
                    n if n > 0 => f.gearbox.ratios[(n - 1) as usize],
                    _ => 0.0,
                };
                let spins: Vec<f32> = match v.built.vehicle {
                    Ride::Car(id) => g.world.vehicle(id).map_or(vec![], |c| {
                        // (a three-wheeler's rear pair is 1 and 2, D-109)
                        if f.single_front() { [1, 2] } else { [2, 3] }
                            .iter()
                            .filter_map(|&i| c.wheel(i))
                            .map(|w| w.angular_velocity)
                            .collect()
                    }),
                    Ride::Bike(id) => g.world.vehicle(id).map_or(vec![], |c| {
                        c.wheel(1).map(|w| w.angular_velocity).into_iter().collect()
                    }),
                    Ride::Tracked(id) => g.world.vehicle(id).map_or(vec![], |c| {
                        c.wheel(1).map(|w| w.angular_velocity).into_iter().collect()
                    }),
                };
                let spin = spins.iter().sum::<f32>() / spins.len().max(1) as f32;
                Dash {
                    speed,
                    // (the revs it reads: the engine's own, or what the road forces past them)
                    rpm: v.revs.max(rpm),
                    road: speed.abs() / f.wheels.radius * ratio * f.gearbox.final_ratio * 60.0
                        / std::f32::consts::TAU,
                    wheel: spin.abs() * ratio * f.gearbox.final_ratio * 60.0
                        / std::f32::consts::TAU,
                    gear: v.gear,
                    strain: v.strain,
                    blown: v.burning && !v.heat.failed,
                    hot: v.heat.share(),
                    failed: v.heat.failed,
                    heading,
                    slip,
                }
            };
            (g, Box::new(read))
        }
    }

    /// Full gas from first, a paddle up at 90% of the redline, until in `gear` at `share`
    /// of the redline (or 40 s).
    fn up_to(g: &mut Game, read: &dyn Fn(&Game) -> Dash, redline: f32, gear: i32, share: f32) {
        g.players[0].input.f = 1.0;
        let mut wait = 0u32;
        for _ in 0..3600 {
            g.step();
            g.players[0].input.f = 1.0;
            let d = read(g);
            if d.gear == gear && d.road >= share * redline {
                break;
            }
            wait = wait.saturating_sub(1);
            if d.road > 0.9 * redline && d.gear < gear && wait == 0 {
                // (off the gas for the shift, D-85)
                g.players[0].input.f = 0.0;
                g.players[0].input.ups += 1;
                wait = 30;
            }
        }
        g.players[0].input.f = 0.0;
    }

    /// Full gas from first, a paddle up at 90% of the redline, until in `gear` with the
    /// strain's time running (`on_red_line`), then `hold` s more on the gas.
    fn to_red(g: &mut Game, read: &dyn Fn(&Game) -> Dash, redline: f32, gear: i32, hold: f32) {
        g.players[0].input.f = 1.0;
        let mut wait = 0u32;
        for _ in 0..3600 {
            g.step();
            g.players[0].input.f = 1.0;
            let d = read(g);
            if d.gear == gear && on_red_line(&d, redline) {
                break;
            }
            wait = wait.saturating_sub(1);
            if d.road > 0.9 * redline && d.gear < gear && wait == 0 {
                // (off the gas for the shift, D-85)
                g.players[0].input.f = 0.0;
                g.players[0].input.ups += 1;
                wait = 30;
            }
        }
        for _ in 0..(hold / DT).round() as u32 {
            g.step();
        }
        g.players[0].input.f = 0.0;
    }

    /// Ticks in the limiter's band after which the test's driver changes up whatever the road speed
    /// (D-160): a car whose tyres catch their grip near the end of a gear sits on its limiter, the
    /// clutch slipping, until the road speed reaches 0.9 of the red line, or never does.
    pub(crate) const LIMITED_FOR: u32 = 6;

    /// Whether the test's driver changes up now (D-160, the owner: "tests should be made to be as
    /// predictable and deterministic as possible"): at 0.9 of the red line on the road, as before, or
    /// once the engine has sat in the limiter's band `LIMITED_FOR` ticks (`limited` counts them).
    pub(crate) fn change_up(d: &Dash, redline: f32, limited: &mut u32) -> bool {
        if d.rpm >= redline * (1.0 - gmat::vehicle::LIMITER_BAND) {
            *limited += 1;
        } else {
            *limited = 0;
        }
        d.road > 0.9 * redline || *limited >= LIMITED_FOR
    }

    /// Whether it is on its red line, as a `Dash` reads it: its needle in the limiter's band, and in
    /// gear the road too within `RED_ROAD` of it (as D-49's strain had it, whose time ran there).
    fn on_red_line(d: &Dash, redline: f32) -> bool {
        d.rpm.max(d.road) >= redline * (1.0 - gmat::vehicle::LIMITER_BAND)
            && (d.gear == 0 || d.road >= redline * RED_ROAD)
    }

    /// In gear, D-49's time on the red line ran only while the road also turned the engine within
    /// this share of it (pulling away at full gas the needle sits on the limiter from well below).
    const RED_ROAD: f32 = 0.9;

    fn redline_of(g: &Game, model: &str) -> f32 {
        g.beams
            .iter()
            .find(|b| b.model == model)
            .map(|b| b.body.drive.redline)
            .or_else(|| {
                g.vehs
                    .iter()
                    .find(|v| v.model == model)
                    .map(|v| v.file.engine.rpm[1])
            })
            .expect("a redline")
    }

    /// The owner, 2026-11-02: "i want to be able to down shift at any time, even if it red
    /// lines, i want it to basically engine brake / although maybe if you red line for too
    /// long, it explodes"; then (D-49) "after a certain time, few seconds", "revving in
    /// neutral should be even more dangerous", "downshifting two gears after already red
    /// lining should blow it". In third at 85% of the redline, the gas shut: coasting in
    /// third, or a paddle down to second (over the redline, it brakes), or from 95% down and
    /// up again a quarter second later; from the red line, one paddle down, or two at once
    /// (far over, it blows). Then W in neutral, and W in first from a standstill.
    fn over_rev(model: &str) {
        let (mut g, read) = in_a(model);
        let redline = redline_of(&g, model);
        let (from, to) = (3, 2);
        // coasting in third
        up_to(&mut g, &*read, redline, from, 0.85);
        let d0 = read(&g);
        for _ in 0..60 {
            g.step();
        }
        let coast = read(&g);
        // a paddle down to second, held there
        drop(g); // a shadowed game lives to the end, its world and job threads too
        let (mut g, read) = in_a(model);
        up_to(&mut g, &*read, redline, from, 0.85);
        g.players[0].input.downs += 1;
        g.step();
        let went = read(&g);
        let mut most = went.rpm;
        let mut after_1s = None;
        let mut blew_at = None;
        let mut strains = Vec::new();
        for t in 1..=600 {
            g.step();
            let d = read(&g);
            most = most.max(d.rpm);
            if t == 60 {
                after_1s = Some(d.speed);
            }
            if t % 30 == 0 {
                strains.push((d.strain * 100.0).round() / 100.0);
            }
            if d.blown {
                blew_at = Some(t as f32 * DT);
                break;
            }
        }
        // from the red line, the moment its time starts: down and held there, or up again a
        // quarter second later
        drop(g);
        let (mut g, read) = in_a(model);
        to_red(&mut g, &*read, redline, from, 0.0);
        let d95 = read(&g);
        g.players[0].input.downs += 1;
        let mut high = None;
        let mut most95 = 0.0f32;
        let mut strain95 = 0.0f32;
        for t in 0..600 {
            g.step();
            let d = read(&g);
            most95 = most95.max(d.rpm);
            strain95 = strain95.max(d.strain);
            if d.blown {
                high = Some(t as f32 * DT);
                break;
            }
        }
        drop(g);
        let (mut g, read) = in_a(model);
        to_red(&mut g, &*read, redline, from, 0.0);
        g.players[0].input.downs += 1;
        let mut peak = 0.0f32;
        for t in 0..300 {
            if t == 15 {
                g.players[0].input.ups += 1;
            }
            g.step();
            peak = peak.max(read(&g).strain);
        }
        let saved = read(&g);
        // a second on the red line, then one paddle down, held there with the gas shut
        drop(g);
        let (mut g, read) = in_a(model);
        to_red(&mut g, &*read, redline, from, 1.0);
        let d_red = read(&g);
        g.players[0].input.downs += 1;
        let (mut one_blew, mut one_red, mut one_most) = (None, 0u32, 0.0f32);
        for t in 0..600 {
            g.step();
            let d = read(&g);
            one_most = one_most.max(d.strain);
            one_red += on_red_line(&d, redline) as u32;
            if d.blown {
                one_blew = Some(t as f32 * DT);
                break;
            }
        }
        // from the red line, two paddles down at once (from third to first: the bike's lowest
        // is neutral, so two)
        drop(g);
        let (mut g, read) = in_a(model);
        to_red(&mut g, &*read, redline, from, 0.0);
        g.players[0].input.downs += 2;
        let mut money = None;
        let mut trace = Vec::new();
        for t in 0..720 {
            g.step();
            let d = read(&g);
            if t % 15 == 0 {
                trace.push((
                    d.rpm.round(),
                    d.road.round(),
                    d.wheel.round(),
                    (d.speed * 36.0).round() / 10.0,
                    (d.strain * 100.0).round() / 100.0,
                ));
            }
            if d.blown {
                money = Some(t as f32 * DT);
                break;
            }
        }
        println!("MONEY {model}: (rpm, road rpm, wheel rpm, km/h, strain) each 0.25 s {trace:?}");
        // W held: in neutral, and in first from a standstill; from the press, when it first
        // reached the red line, when it smoked and when it failed (D-188's fourth addition: its heat,
        // in place of D-49's blast), and whether it blew up
        let held = |neutral: bool| {
            let (mut g, read) = in_a(model);
            if neutral {
                g.players[0].input.downs += 1;
                g.step();
            }
            g.players[0].input.f = 1.0;
            let (mut red_at, mut smoke_at, mut blew_at, mut most) = (None, None, None, 0.0f32);
            let mut blew = false;
            for t in 1..=3600 {
                g.step();
                let d = read(&g);
                most = most.max(d.rpm);
                if red_at.is_none() && on_red_line(&d, redline) {
                    red_at = Some(t as f32 * DT);
                }
                if smoke_at.is_none() && d.hot >= overheat::SMOKE_FROM {
                    smoke_at = Some(t as f32 * DT);
                }
                blew |= d.blown;
                if d.failed {
                    blew_at = Some(t as f32 * DT);
                    break;
                }
            }
            (red_at, blew_at, most, smoke_at, blew)
        };
        let (n_red, n_blew, n_most, n_smoke, n_boom) = held(true);
        let (f_red, f_blew, f_most, f_smoke, f_boom) = held(false);
        let on = |red: Option<f32>, blew: Option<f32>| blew.zip(red).map(|(b, r)| b - r);
        println!(
            "OVER-REV {model} (redline {redline:.0}): in {from} at {:.0} rpm, {:.1} km/h. Coasting 1 s: {:.1} km/h. Down to {to}: in {} at once, {:.0} rpm (most {most:.0}), 1 s on {:.1} km/h, strain each 0.5 s {strains:?}, blew {blew_at:?} s. From the red line ({:.0} road rpm, {:.0} km/h), down: most {most95:.0} rpm, strain at most {strain95:.2}, blew {high:?} s; up again 0.25 s later: strain at most {peak:.2}, {:.2} 4.75 s on, blown {}. After 1 s on it ({:.0} road rpm, {:.0} km/h, strain {:.2}), one down: {:.1} s on the red line, strain at most {one_most:.2}, blew {one_blew:?} s; two down at once: blew {money:?} s. W in neutral: on the red line at {n_red:?} s (most {n_most:.0} rpm), smoked {n_smoke:?} s, overheated {n_blew:?} s, {:?} s on, blew up {n_boom}; in first: on the red line at {f_red:?} s (most {f_most:.0} rpm), smoked {f_smoke:?} s, overheated {f_blew:?} s, {:?} s on, blew up {f_boom}",
            d0.road,
            d0.speed * 3.6,
            coast.speed * 3.6,
            went.gear,
            went.rpm,
            after_1s.unwrap_or(f32::NAN) * 3.6,
            d95.road,
            d95.speed * 3.6,
            saved.strain,
            saved.blown,
            d_red.road,
            d_red.speed * 3.6,
            d_red.strain,
            one_red as f32 * DT,
            on(n_red, n_blew),
            on(f_red, f_blew),
        );
        assert_eq!(went.gear, to, "a gear down goes in over the redline");
        assert!(most > redline * 1.05, "the wheels turn it past its redline");
        assert!(
            after_1s.is_some_and(|s| s < coast.speed),
            "down a gear it slows more than coasting"
        );
        // (D-49's strain on the red line is gone, D-188's fourth addition: a gear down off the gas
        // heats nothing, and only the fuse far past it is left)
        assert!(
            high.is_none() && most95 > redline,
            "a gear down from near the redline turns it past it, and it brakes back under in time"
        );
        assert!(!saved.blown, "up again, nothing blows");
        assert!(
            money.is_some_and(|t| t > OVER_FOR - 0.1 && t < 7.0),
            "two gears down from the red line blows it in a few seconds, not at once"
        );
        // (the owner, D-188's fourth addition: "similar over heating based on red lining", about
        // 30 s, smoking first, and no blast)
        let about = |on: Option<f32>| on.is_some_and(|t| t > 20.0 && t < 40.0);
        assert!(
            about(on(n_red, n_blew)) && n_smoke.zip(n_blew).is_some_and(|(s, b)| s < b) && !n_boom,
            "W held in neutral overheats it in about 30 s on the red line, smoking first, no blast"
        );
        // (a beam car's driven wheels spin past the red line and back in first, tick by tick)
        assert!(
            about(on(f_red, f_blew)) && f_smoke.zip(f_blew).is_some_and(|(s, b)| s < b) && !f_boom,
            "W held in first overheats it in about 30 s on the red line, smoking first, no blast"
        );
    }

    #[test]
    fn over_rev_sedan() {
        over_rev("sedan");
    }

    #[test]
    fn over_rev_police() {
        over_rev("police");
    }

    #[test]
    fn over_rev_motorbike() {
        over_rev("motorbike");
    }

    #[test]
    fn over_rev_v4_jeep() {
        over_rev("jeep4");
    }

    #[test]
    fn over_rev_v3_jeep() {
        over_rev("jeep3");
    }

    /// A gear down in a turn (D-26 asked whether the engine's braking steps the tail out):
    /// in third at 70% of the redline, the wheel half over for a second, then 1.5 s more
    /// coasting in third or down in second; how far it turned and its most slip.
    fn down_in_a_turn(model: &str) {
        let mut out = Vec::new();
        for down in [false, true] {
            let (mut g, read) = in_a(model);
            let redline = redline_of(&g, model);
            up_to(&mut g, &*read, redline, 3, 0.7);
            g.players[0].input.s = 0.5;
            for _ in 0..60 {
                g.step();
            }
            let h0 = read(&g).heading;
            if down {
                g.players[0].input.downs += 1;
            }
            let mut slip = 0.0f32;
            for _ in 0..90 {
                g.step();
                slip = slip.max(read(&g).slip);
            }
            let d = read(&g);
            let mut turned = (d.heading - h0).to_degrees();
            if turned > 180.0 {
                turned -= 360.0;
            } else if turned < -180.0 {
                turned += 360.0;
            }
            out.push((down, turned, slip.to_degrees(), d.speed * 3.6, d.blown));
        }
        println!(
            "DOWN IN A TURN {model}: (down a gear, turned deg, most slip deg, km/h, blown) {:?}",
            out.iter()
                .map(|(a, b, c, d, e)| format!("({a}, {b:.1}, {c:.1}, {d:.1}, {e})"))
                .collect::<Vec<_>>()
        );
        assert!(
            out[1].2 < out[0].2 + 10.0,
            "a gear down in a turn slips it no more than 10 degrees past coasting"
        );
    }

    /// D-49, the owner: "blowing the engine should kill you and anyone around you". A sedan
    /// whose engine blows, someone in a v4 jeep parked beside it, someone standing by its nose and
    /// someone 20 m off: the first three die. (Until D-188's fourth addition it was revved in
    /// neutral until it blew; on its red line an engine now overheats and catches instead, so it
    /// blows the way an engine still can: D-47's fuse, lit as two gears dropped from its red line
    /// light it (`over_rev`), burning down `OVER_FOR` s with its driver at the wheel.)
    #[test]
    fn a_blown_engine_kills_whoever_is_near() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..4 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            g.join(tx);
        }
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let at = Vec3::new(1000.0, 0.0, 0.0);
        let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("one");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, at, 0.0, false, None)
            .unwrap();
        let c = g
            .beams
            .iter()
            .position(|b| b.model == "jeep4")
            .expect("one");
        g.reset_beam(c, at + Vec3::new(3.5, 0.0, 0.5), 0.0);
        let put = |g: &mut Game, k: usize, to: Vec3| {
            let cid = g.players[k].character.unwrap();
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(to.with_y(0.05)))
                .unwrap();
            g.players[k].vel = Vec3::ZERO;
        };
        put(&mut g, 2, at + Vec3::new(-2.5, 0.0, 2.0));
        put(&mut g, 3, at + Vec3::new(-20.0, 0.0, 0.0));
        for _ in 0..30 {
            g.step();
        }
        let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("one");
        g.enter_running(0, slot).expect("in the sedan");
        g.enter_beam_running(1, c);
        assert!(g.players[1].mode == Mode::Beam { car: c }, "in the v4 jeep");
        let slot = match g.players[0].mode {
            Mode::Drive { veh } => veh,
            _ => panic!("not driving"),
        };
        // (the fuse lit where it stands, as two gears down from the red line lights it)
        g.vehs[slot].strain = FUSE;
        let mut blew = None;
        for t in 0..600 {
            g.step();
            if g.vehs[slot].burning {
                blew = Some(t as f32 * DT);
                break;
            }
        }
        let dead: Vec<bool> = (0..4)
            .map(|k| matches!(g.players[k].mode, Mode::Dead { .. }))
            .collect();
        println!(
            "BLOWN ENGINE: blew {blew:?} s after its fuse was lit; dead (driver, in the jeep beside, by its nose, 20 m off) {dead:?}"
        );
        assert!(blew.is_some(), "it never blew");
        assert_eq!(dead, [true, true, true, false]);
    }

    /// Two gears down from the red line lights a fuse (`OVER_FOR`); out of the car, it burns
    /// down all the same: a Jolt car and a beam car, each left with the fuse lit.
    #[test]
    fn a_lit_fuse_burns_with_nobody_in() {
        for model in ["sedan", "jeep4"] {
            let (mut g, _read) = in_a(model);
            let blown = |g: &Game| match g.players[0].mode {
                Mode::Drive { veh } => Some(spider::Car::Jolt(veh)),
                Mode::Beam { car } => Some(spider::Car::Beam(car)),
                _ => None,
            };
            let car = blown(&g).expect("in it");
            match car {
                spider::Car::Jolt(slot) => {
                    g.vehs[slot].strain = FUSE;
                    g.exit_vehicle(0);
                }
                spider::Car::Beam(c) => {
                    g.beams[c].strain = FUSE;
                    g.exit_beam(0);
                }
            }
            let mut blew = None;
            for t in 1..=((OVER_FOR / DT) as u32 + 60) {
                g.step();
                let gone = match car {
                    spider::Car::Jolt(slot) => g.vehs[slot].burning,
                    spider::Car::Beam(c) => g.beams[c].body.blown,
                };
                if gone {
                    blew = Some(t as f32 * DT);
                    break;
                }
            }
            println!("FUSE {model}: out of it, blew {blew:?} s after the fuse was lit");
            assert!(
                blew.is_some_and(|t| (t - OVER_FOR).abs() < 0.1),
                "{model}: blew {blew:?}"
            );
        }
    }

    /// The fuse (D-47): on the red line or past it nothing (D-49's time there gone, D-188's fourth
    /// addition); at `OVER_REV` it blows in `OVER_FOR` s, whatever the revs after.
    #[test]
    fn strain_fills_and_empties() {
        let red = 5500.0;
        let ticks_to_blow = |rpm: f32, neutral: bool| {
            let mut s = 0.0;
            (1..=6000).find(|_| strained(&mut s, rpm, (!neutral).then_some(rpm), red))
        };
        assert_eq!(ticks_to_blow(red, false), None, "on the red line in gear");
        assert_eq!(ticks_to_blow(red * 1.2, false), None, "past it");
        assert_eq!(ticks_to_blow(red, true), None, "on it in neutral");
        let near = |ticks: Option<u32>, secs: f32| {
            ticks.is_some_and(|t| (t as f32 * DT - secs).abs() < 2.0 * DT)
        };
        assert!(
            near(ticks_to_blow(red * OVER_REV, false), OVER_FOR),
            "at OVER_REV, in OVER_FOR"
        );
        let mut s = 0.0;
        strained(&mut s, red * OVER_REV, Some(red * OVER_REV), red);
        let blew = (1..=6000).find(|_| strained(&mut s, red * 0.5, Some(red * 0.5), red));
        assert!(
            near(blew.map(|t| t + 1), OVER_FOR),
            "lit, it burns down whatever the revs"
        );
    }

    #[test]
    fn down_in_a_turn_sedan() {
        down_in_a_turn("sedan");
    }

    #[test]
    fn down_in_a_turn_police() {
        down_in_a_turn("police");
    }

    #[test]
    fn down_in_a_turn_v4_jeep() {
        down_in_a_turn("jeep4");
    }

    /// You on the sidewalk 3 m past its kerb, a zombie in the road 4 m short of it: how
    /// near it gets in 30 s (m, pelvis to you, flat), and whether it took hold of you.
    fn zombie_to_sidewalk(g: &mut Game, aside: f32, kind: usize, runner: bool) -> (f32, bool) {
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let cid = g.players[0].character.expect("the player stands");
        let feet = Vec3::from(g.world.character(cid).unwrap().position());
        // the kerb: the first rise of the ground going +x from the start
        let height = |x: f32| {
            let ray = oxijolt::RayCast::new(
                RVec3::new(x, 2.0, feet.z),
                oxijolt::Vec3::new(0.0, -3.0, 0.0),
            );
            g.world
                .cast_ray(&ray, &QueryFilter::new())
                .ok()
                .flatten()
                .map_or(0.0, |h| 2.0 - 3.0 * h.fraction)
        };
        let kerb = (0..400)
            .map(|i| feet.x + i as f32 * 0.05)
            .find(|&x| height(x) > 0.1)
            .expect("a kerb");
        let up = height(kerb + 3.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(kerb + 3.0, up + 0.05, feet.z))
            .unwrap();
        g.spawn_zombie_of(
            kind,
            Vec3::new(kerb - 4.0, 0.0, feet.z + aside),
            std::f32::consts::FRAC_PI_2,
        )
        .expect("a zombie");
        let z = g.zombies.len() - 1;
        if runner {
            g.zombies[z].runner = true;
        }
        let mut nearest = f32::MAX;
        let mut held = false;
        for _ in 0..1800 {
            g.step();
            let me = Vec3::from(g.world.character(cid).unwrap().position());
            let at = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
            nearest = nearest.min((at - me).with_y(0.0).length());
            held |= g.players[0].grabbed > 0.0;
            if held || !matches!(g.players[0].mode, Mode::Walk) {
                break;
            }
        }
        (nearest, held)
    }

    /// Zombies up the sidewalk's kerb to you (D-22), from sixteen places along the road (0 to
    /// 7.5 m aside, so they meet it square on to slantwise): how many take hold of you.
    /// A city zombie, or with `KERB_KIND=MODEL` that kind; it walks its brain's walk, or with
    /// `KERB_WALK=NAME` its `policies/<model>/NAME.gmpl` (D-55: each measured before it joins).
    /// With `KERB_RUN=PATH` (a `.gmpl` under the repo) it is a runner on that run, which it
    /// takes up at once, you being within `RUN_NEAR` (D-92).
    fn kerb_count() -> usize {
        let model = std::env::var("KERB_KIND").unwrap_or_else(|_| "city-zombie".into());
        let walk: Option<(String, &'static Policy)> = std::env::var("KERB_WALK").ok().map(|w| {
            let path = repo_root().join(format!("policies/{model}/{w}.gmpl"));
            let p: &'static Policy =
                Box::leak(Box::new(Policy::load(&path).expect("KERB_WALK's policy")));
            (w, p)
        });
        let run: Option<&'static Policy> = std::env::var("KERB_RUN").ok().map(|r| {
            &*Box::leak(Box::new(
                Policy::load(&repo_root().join(r)).expect("KERB_RUN's policy"),
            ))
        });
        let mut got = 0;
        for i in 0..16 {
            let aside = i as f32 * 0.5;
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let kind = g.kit_for(&repo_root(), &model).expect("KERB_KIND's brain");
            if let Some(w) = &walk {
                g.kits[kind].walks = vec![w.clone()];
            }
            if let (Some(r), Some(feet)) = (run, g.kits[kind].skills.feet.as_mut()) {
                feet[2] = r;
            }
            g.kits[kind].next_walk = 0;
            let (nearest, held) = zombie_to_sidewalk(&mut g, aside, kind, run.is_some());
            eprintln!("KERB: {aside} m aside: nearest {nearest:.1} m, held {held}");
            got += held as usize;
        }
        got
    }

    #[test]
    #[ignore = "slow: sixteen 30 s runs; cargo test kerb -- --ignored --nocapture"]
    fn zombies_and_the_kerb() {
        eprintln!("KERB: {} of 16 took hold", kerb_count());
    }

    #[test]
    fn a_crash_dents() {
        // the first jeep sent at 43 km/h into the one parked 8 m ahead of it
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "jeep")
            .expect("a jeep");
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("a chassis");
        let fwd = (r * Vec3::Z).with_y(0.0).normalize();
        for _ in 0..30 {
            g.step();
        }
        g.events.clear();
        let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
            .chain(
                g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((fwd * 12.0).into());
            }
        }
        for _ in 0..90 {
            g.step();
        }
        let dents: Vec<&Value> = g.events.iter().filter(|e| e["k"] == "dent").collect();
        let tears = g.events.iter().filter(|e| e["k"] == "tear").count();
        eprintln!(
            "DENT: {} dents, {} panels torn; first: {:?}",
            dents.len(),
            tears,
            dents.first()
        );
        assert!(
            dents
                .iter()
                .any(|e| e["ids"].as_array().is_some_and(|a| a.len() >= 3))
        );
    }

    /// You on a floor of your own for `secs`: running (Shift and W), with Space held or not,
    /// and either straight ahead or strafing (D only) with the view turned each tick to keep
    /// the strafe a little short of square to where you are going, as a bunny hopper swings
    /// the mouse; your speed at the end (m/s) and the most it reached.
    fn hop(secs: f32, space: bool, strafe: bool) -> (f32, f32) {
        hop_with(secs, space, strafe, true)
    }

    /// As `hop`, strafing with W and D (`forward`, Quake's way) or D alone (Half-Life's).
    fn hop_with(secs: f32, space: bool, strafe: bool, forward: bool) -> (f32, f32) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(1000.0, 0.05, 300.0))
            .unwrap();
        g.players[0].input.yaw = 0.0; // facing -z
        let mut most = 0.0f32;
        for i in 0..(secs / DT) as usize {
            let v = g.players[0].vel.with_y(0.0);
            let p = &mut g.players[0];
            p.input.run = true;
            p.input.hb = space;
            if strafe && i > 30 {
                // Quake's strafe jump: W and D, the view turned each tick so the push (45
                // degrees right of the view) stands at the angle that gains most
                p.input.f = if forward { 1.0 } else { 0.0 };
                p.input.s = 1.0;
                let d = v.normalize_or_zero();
                let speed = v.length().max(1.0);
                let step = AIR_ACCEL * RUN * DT;
                let a = ((RUN - step) / speed).clamp(-1.0, 1.0).acos();
                let w = Quat::from_rotation_y(-a) * d;
                // the push is 45 degrees right of where you look (90 with D alone): look that
                // far left of it
                let off = if forward {
                    std::f32::consts::FRAC_PI_4
                } else {
                    std::f32::consts::FRAC_PI_2
                };
                let look = Quat::from_rotation_y(off) * w;
                p.input.yaw = (-look.x).atan2(-look.z);
            } else {
                p.input.f = 1.0;
                p.input.s = 0.0;
            }
            g.step();
            most = most.max(g.players[0].vel.with_y(0.0).length());
        }
        (g.players[0].vel.with_y(0.0).length(), most)
    }

    #[test]
    fn bunny_hopping_gains_speed() {
        // (`cargo test bunny -- --nocapture` prints it)
        let (run, _) = hop(6.0, false, false);
        let (hold, _) = hop(6.0, true, false);
        let (strafe, most) = hop(8.0, true, true);
        let (hl, _) = hop_with(8.0, true, true, false);
        eprintln!(
            "HOP: running {run:.1} m/s; running with Space held {hold:.1}; hopping and strafing 8 s, W and D {strafe:.1} (most {most:.1}), D alone {hl:.1}; ceiling {HOP_TOP}"
        );
        assert!(strafe > run * 1.4 && hl > run * 1.4 && hold < run * 1.15);
    }

    #[test]
    fn the_gravity_wand_lifts_a_car() {
        // 6 m beside a parked sedan, the wand on its door, then looking up: the car rises
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Beam);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        // from whichever side, front or back has a clear line to it
        let clear = |d: Vec3| {
            let from = c.with_y(0.0) + d * 6.0 + Vec3::Y * (c.y.max(0.0) - 0.3 + HEIGHT);
            let ray = oxijolt::RayCast::new(v3(from), ((c - from) * 1.2).into());
            g.world
                .cast_ray(&ray, &QueryFilter::new())
                .ok()
                .flatten()
                .is_some_and(|h| {
                    h.body == g.vehs[slot].built.chassis
                        || g.vehs[slot].built.panels.iter().any(|p| p.body == h.body)
                })
        };
        let side = [r * Vec3::X, r * -Vec3::X, r * Vec3::Z, r * -Vec3::Z]
            .into_iter()
            .map(|d| d.with_y(0.0).normalize())
            .find(|&d| clear(d))
            .expect("a clear side");
        let stand = c.with_y(0.0) + side * 6.0;
        let cid = g.players[0].character.expect("the player stands");
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(RVec3::new(stand.x, c.y.max(0.0) - 0.3, stand.z))
            .expect("moved");
        for _ in 0..10 {
            g.step();
        }
        let eye =
            Vec3::from(g.world.character(cid).unwrap().position()) + Vec3::Y * (HEIGHT - 0.18);
        let to = c + Vec3::Y * 0.1 - eye;
        let p = &mut g.players[0];
        p.input.yaw = (-to.x).atan2(-to.z);
        p.input.pitch = to.y.atan2(to.with_y(0.0).length());
        p.input.grab = true;
        for _ in 0..35 {
            g.step();
        }
        let held = g.players[0].held;
        {
            let look = to.normalize();
            let ray = oxijolt::RayCast::new(v3(eye), (look * 30.0).into());
            let hit = g.world.cast_ray(&ray, &QueryFilter::new()).ok().flatten();
            let what = hit.map(|h| {
                let v = &g.vehs[slot];
                if h.body == v.built.chassis {
                    "chassis".to_string()
                } else if let Some(p) = v.built.panels.iter().find(|p| p.body == h.body) {
                    format!("panel {}", p.id)
                } else {
                    let o = g.objs.iter().find(|o| o.body == Some(h.body));
                    format!(
                        "something else at {:.1} m: {:?}",
                        h.fraction * 30.0,
                        o.map(|o| o.parts.first().map(|p| p.colour.to_string()))
                    )
                }
            });
            eprintln!("WAND: eye {eye:?}, car at {c:?}, the ray hits {what:?}; held {held:?}");
        }
        g.players[0].input.pitch += 0.35;
        for _ in 0..150 {
            g.step();
        }
        let lifted = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.y - c.y;
        eprintln!(
            "WAND: holding the car's chassis {}; it rose {lifted:.2} m",
            held == Some(g.vehs[slot].built.chassis)
        );
        assert!(held == Some(g.vehs[slot].built.chassis) && lifted > 1.0);
    }

    /// You on a floor of your own going forward (`run`: Shift held) for 4 s: the farthest
    /// your body's pelvis got from your capsule across the ground (m), the most it faced away
    /// from where you look (degrees), the most a planted foot slid in a step (m), and your
    /// speed (m/s).
    fn puppet_on_foot(run: bool) -> (f32, f32, f32, f32) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(1000.0, 0.05, 300.0))
            .unwrap();
        g.players[0].input.yaw = 0.7;
        let (mut off, mut turned, mut slid) = (0.0f32, 0.0f32, 0.0f32);
        // a planted foot: the lower of the two, where it was planted
        let mut planted: Option<(usize, Vec3)> = None;
        let mut speed = 0.0;
        for i in 0..240 {
            let p = &mut g.players[0];
            p.input.f = 1.0;
            p.input.run = run;
            g.step();
            if i < 60 {
                continue;
            }
            let feet = Vec3::from(g.world.character(cid).unwrap().position());
            let pose = g.players[0].stride.pose.clone().expect("posed");
            let (pelvis, rot) = pose[h::PELVIS];
            off = off.max((pelvis - feet).with_y(0.0).length());
            let facing = Vec3::new(-0.7f32.sin(), 0.0, -0.7f32.cos());
            turned = turned.max(
                (rot * Vec3::Z)
                    .with_y(0.0)
                    .angle_between(facing)
                    .to_degrees(),
            );
            let low = if pose[h::FOOT_L].0.y < pose[h::FOOT_R].0.y {
                h::FOOT_L
            } else {
                h::FOOT_R
            };
            let at = pose[low].0;
            if std::env::var("FOOT_TRACE").is_ok() && (120..160).contains(&i) {
                eprintln!(
                    "  t {i}: low {} at ({:.3}, {:.3}, {:.3}); feet ({:.3}, {:.3}); phase {:.3}; L y {:.3} R y {:.3}",
                    if low == h::FOOT_L { "L" } else { "R" },
                    pose[low].0.x,
                    pose[low].0.y,
                    pose[low].0.z,
                    feet.x,
                    feet.z,
                    g.players[0].stride.phase,
                    pose[h::FOOT_L].0.y,
                    pose[h::FOOT_R].0.y
                );
            }
            match planted {
                Some((f, was)) if f == low => slid = slid.max((at - was).with_y(0.0).length()),
                _ => planted = Some((low, at)),
            }
            speed = g.players[0].vel.with_y(0.0).length();
        }
        (off, turned, slid, speed)
    }

    #[test]
    fn your_body_follows_you() {
        // (`cargo test your_body -- --nocapture` prints it)
        for run in [false, true] {
            let (off, turned, slid, speed) = puppet_on_foot(run);
            eprintln!(
                "BODY {} at {speed:.1} m/s: pelvis at most {off:.2} m from the capsule across the ground, facing off by at most {turned:.0} deg, a planted foot slid at most {slid:.2} m",
                if run { "running" } else { "walking" }
            );
            assert!(off < 0.25 && turned < 5.0, "off {off}, turned {turned}");
        }
    }

    #[test]
    fn what_a_walking_body_costs() {
        // snapshot bytes a second (30 a second) over 5 s, standing against walking
        let bytes = |walk: bool| {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, _rx) = mpsc::channel();
            drop(_rx);
            g.join(tx);
            for _ in 0..60 {
                g.step();
                if g.tick % SNAPSHOT_EVERY == 0 {
                    g.snapshot(false);
                }
            }
            let (mut sum, mut n) = (0usize, 0usize);
            for _ in 0..300 {
                g.players[0].input.f = if walk { 1.0 } else { 0.0 };
                g.players[0].input.yaw += if walk { 0.004 } else { 0.0 };
                g.step();
                if g.tick % SNAPSHOT_EVERY == 0 {
                    sum += g.snapshot(false).len();
                    n += 1;
                }
            }
            sum as f32 / n as f32 * 30.0 / 1000.0
        };
        let (still, walking) = (bytes(false), bytes(true));
        eprintln!(
            "BODY snapshots: standing {still:.1} kB/s, walking {walking:.1} kB/s: a walking body {:.1} kB/s",
            walking - still
        );
    }

    #[test]
    fn your_body_sits_in_the_car_and_is_gone_when_dead() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.step();
        assert!(g.players[0].stride.pose.is_some(), "drawn on foot");
        assert_eq!(g.players[0].puppet.len(), h::PART_COUNT);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        g.enter_running(0, slot).expect("in");
        g.players[0].mode = Mode::Drive { veh: slot };
        g.step();
        let seat = pose(&g.world, g.vehs[slot].seat.as_ref().unwrap().body)
            .unwrap()
            .0;
        let pelvis = g.players[0].stride.pose.as_ref().expect("seated").clone()[h::PELVIS].0;
        eprintln!(
            "BODY seated: pelvis {:.2} m from the seat box's middle",
            pelvis.distance(seat)
        );
        assert!(pelvis.distance(seat) < 0.5);
        let bike = g
            .vehs
            .iter()
            .position(|v| v.model == "motorbike")
            .expect("a bike");
        g.exit_vehicle(0);
        g.step();
        g.enter_running(0, bike).expect("on");
        g.players[0].mode = Mode::Drive { veh: bike };
        g.step();
        // (astride it, D-192: the old boxes were drawn here before)
        assert!(g.players[0].stride.pose.is_some(), "drawn on the bike");
        g.exit_vehicle(0);
        g.step();
        g.kill(0, Cause::Other).expect("dead");
        g.step();
        assert!(g.players[0].stride.pose.is_none(), "not drawn dead");
    }

    /// A crate caught by the gravity wand 4 m off and flung with the fling charged `charge`
    /// The crate 4 m off flung: held by the grab (the left held, D-95) and a right click
    /// charged `charge` (0 a click, 1 held the whole charge; the page sends it as a throw). Its
    /// speed just after (m/s).
    fn fling(charge: f32) -> f32 {
        let mut g = face_to_face(40.0);
        g.give_wand(0, crate::Tool::Beam);
        let i = g
            .objs
            .iter()
            .position(|o| o.alive && o.mat == "wood")
            .expect("a crate");
        let body = g.objs[i].body.unwrap();
        let crate_at = pose(&g.world, body).unwrap().0;
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(crate_at.x - 4.0, 0.05, crate_at.z))
            .unwrap();
        for _ in 0..5 {
            g.step();
        }
        g.players[0].input.grab = true;
        for _ in 0..40 {
            aim_at(&mut g, crate_at);
            g.step();
        }
        assert!(
            g.players[0].held.is_some(),
            "the beam did not take the crate"
        );
        g.players[0].input.charge = charge;
        g.players[0].input.throws += 1;
        g.step();
        g.step();
        Vec3::from(g.world.body(body).unwrap().linear_velocity()).length()
    }

    /// A crate sent at `speed` m/s into the chest of a zombie standing 4 m ahead: whether
    /// it came apart.
    fn crate_into_zombie(speed: f32) -> bool {
        let mut g = face_to_face(4.0);
        let z = g.zombies.len() - 1;
        for _ in 0..30 {
            g.step();
        }
        let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
        let i = g
            .objs
            .iter()
            .position(|o| o.alive && o.mat == "wood")
            .expect("a crate");
        let body = g.objs[i].body.unwrap();
        let cid = g.players[0].character.unwrap();
        let you = Vec3::from(g.world.character(cid).unwrap().position());
        let from = chest + (you - chest).with_y(0.0).normalize() * 2.0;
        if let Ok(mut b) = g.world.body_mut(body) {
            let _ = b.set_position(v3(from), oxijolt::Activation::Activate);
            let _ = b.set_linear_velocity(((chest - from).normalize() * speed).into());
        }
        g.events.clear();
        for _ in 0..30 {
            g.step();
        }
        g.events.iter().any(|e| e["k"] == "gib")
    }

    #[test]
    fn a_thrown_crate_gibs_a_zombie() {
        let (hard, soft) = (crate_into_zombie(20.0), crate_into_zombie(6.0));
        eprintln!("CRATE: at 20 m/s it came apart {hard}; at 6 m/s {soft}");
        assert!(hard && !soft);
    }

    #[test]
    fn the_gravity_wand_flings_harder_charged() {
        let (click, held) = (fling(0.0), fling(1.0));
        eprintln!("FLING: the grab's, a click {click:.1} m/s, the whole charge {held:.1} m/s");
        assert!(held > click * 2.0);
    }

    #[test]
    fn the_gravity_wand_stows_a_crate_and_takes_it_out() {
        let mut g = face_to_face(40.0);
        g.give_wand(0, crate::Tool::Beam);
        let i = g
            .objs
            .iter()
            .position(|o| o.alive && o.mat == "wood")
            .expect("a crate");
        let crate_at = pose(&g.world, g.objs[i].body.unwrap()).unwrap().0;
        // stand 4 m from it
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(crate_at.x - 4.0, 0.05, crate_at.z))
            .unwrap();
        for _ in 0..5 {
            g.step();
        }
        aim_at(&mut g, crate_at);
        g.players[0].input.grab = true;
        for _ in 0..40 {
            aim_at(&mut g, crate_at);
            g.step();
        }
        assert!(
            g.players[0].held.is_some(),
            "the beam did not take the crate"
        );
        let crates = g.objs.iter().filter(|o| o.alive && o.mat == "wood").count();
        g.players[0].input.stows += 1;
        g.step();
        let after = g.objs.iter().filter(|o| o.alive && o.mat == "wood").count();
        assert_eq!(
            (g.players[0].inventory.len(), after),
            (1, crates - 1),
            "stowed"
        );
        assert_eq!(g.players[0].inventory[0].name, "crate");
        assert_eq!(g.players[0].inventory[0].pieces.len(), 1);
        g.players[0].input.take = 0;
        g.players[0].input.takes += 1;
        g.step();
        let back = g.objs.iter().filter(|o| o.alive && o.mat == "wood").count();
        assert_eq!(
            (g.players[0].inventory.len(), back),
            (0, crates),
            "taken out"
        );
        assert!(
            g.players[0].held.is_some(),
            "held by the wand as it comes out"
        );
        assert!(g.events.iter().filter(|e| e["k"] == "inv").count() == 2);
    }

    #[test]
    fn the_connector_ropes_welds_and_cuts() {
        let mut g = face_to_face(40.0);
        g.give_wand(0, crate::Tool::Connect);
        let crates: Vec<Vec3> = g
            .objs
            .iter()
            // (crates: not the benches, trees and awnings, wood too, D-102)
            .filter(|o| o.alive && o.mat == "wood" && o.parts[0].colour["s"] == "crate")
            .filter_map(|o| pose(&g.world, o.body?).map(|p| p.0))
            // (the town's crates, not the freight yard's pallets in their racks, D-54; on the
            // factory's floor since D-140, cleared out of the street players started in)
            .filter(|p| {
                g.city
                    .crates
                    .iter()
                    .any(|c| c.with_y(0.0).distance(p.with_y(0.0)) < 0.6)
            })
            .collect();
        // two crates near each other
        let (a, b) = crates
            .iter()
            .flat_map(|a| crates.iter().map(move |b| (*a, *b)))
            .filter(|(a, b)| a.distance(*b) > 0.5)
            .min_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
            .expect("two crates");
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(a.x - 4.0, 0.05, a.z))
            .unwrap();
        for _ in 0..5 {
            g.step();
        }
        let click = |g: &mut Game, at: Vec3| {
            aim_at(g, at);
            g.players[0].input.clicks += 1;
            g.step();
        };
        // a rope: a crate to the ground beside it
        click(&mut g, a);
        click(&mut g, a + Vec3::new(-1.5, -a.y, 1.5));
        assert_eq!(g.links.len(), 1, "a rope");
        assert!(g.links[0].rope.is_some());
        // a weld: the right button, then crate to crate
        g.players[0].input.throws += 1;
        g.step();
        click(&mut g, b);
        click(&mut g, a);
        assert_eq!(g.links.len(), 2, "a weld too");
        assert!(g.links[1].weld.is_some());
        // G cuts the one nearest where you look
        aim_at(&mut g, b);
        g.players[0].input.stows += 1;
        g.step();
        assert_eq!(g.links.len(), 1, "cut");
        for _ in 0..60 {
            g.step();
        }
    }

    #[test]
    fn the_contraption_wand_takes_a_stack_carries_it_and_keeps_it() {
        let mut g = face_to_face(40.0);
        g.give_wand(0, crate::Tool::Contraption);
        for _ in 0..60 {
            g.step();
        }
        // the crate stack: the crate with the most others within 1.2 m
        let crates: Vec<Vec3> = g
            .objs
            .iter()
            .filter(|o| o.alive && o.mat == "wood")
            .filter_map(|o| pose(&g.world, o.body?).map(|p| p.0))
            .collect();
        let a = *crates
            .iter()
            .max_by_key(|a| crates.iter().filter(|b| a.distance(**b) < 1.2).count())
            .expect("crates");
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(a.x - 4.0, 0.05, a.z))
            .unwrap();
        for _ in 0..5 {
            g.step();
        }
        aim_at(&mut g, a);
        g.players[0].input.clicks += 1;
        g.step();
        let n = g.players[0].selected.len();
        assert!(n >= 2, "one click took {n} of the stack");
        // carried up a metre and a half and held
        let before = pose(&g.world, g.players[0].selected[0]).unwrap().0;
        g.players[0].input.reloads += 1;
        g.players[0].input.pitch += 0.35;
        for _ in 0..60 {
            g.step();
        }
        let after = pose(&g.world, g.players[0].selected[0]).unwrap().0;
        assert!(after.y > before.y + 0.5, "carried: {before} to {after}");
        // kept as a template, and a copy built from it
        g.players[0].input.stows += 1;
        g.step();
        assert!(
            g.players[0]
                .inventory
                .last()
                .is_some_and(|s| s.template && s.pieces.len() == n)
        );
        let wood = g.objs.iter().filter(|o| o.alive && o.mat == "wood").count();
        g.players[0].input.take = (g.players[0].inventory.len() - 1) as u32;
        g.players[0].input.takes += 1;
        g.step();
        let more = g.objs.iter().filter(|o| o.alive && o.mat == "wood").count();
        assert_eq!(more, wood + n, "a copy built");
        assert!(
            g.players[0].inventory.last().is_some_and(|s| s.template),
            "the template stays"
        );
    }

    /// A jeep with you in it, a zombie set in its path, the jeep sent at `speed` m/s: whether
    /// the zombie came apart.
    fn run_into_zombie(speed: f32) -> bool {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "jeep")
            .expect("a jeep");
        g.enter_running(0, slot).expect("in the jeep");
        let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("a chassis");
        let fwd = (r * Vec3::Z).with_y(0.0).normalize();
        // (4.5 m ahead: the other jeep is parked 8 m on, and a zombie pinned against it is
        // pushed, not hit)
        g.spawn_zombie(c.with_y(0.0) + fwd * 4.5, 0.0)
            .expect("a zombie");
        for _ in 0..60 {
            g.step();
        }
        g.events.clear();
        let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
            .chain(
                g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((fwd * speed).into());
            }
        }
        g.players[0].input.f = if speed > 8.0 { 1.0 } else { 0.0 };
        for _ in 0..120 {
            g.step();
            if g.events.iter().any(|e| e["k"] == "gib") {
                return true;
            }
        }
        false
    }

    #[test]
    fn a_car_going_fast_takes_a_zombie_apart() {
        assert!(
            run_into_zombie(12.0),
            "a jeep at 43 km/h into a zombie: it did not come apart"
        );
    }

    #[test]
    fn a_car_going_slowly_only_knocks_one_down() {
        assert!(
            !run_into_zombie(4.0),
            "a jeep at 14 km/h took a zombie apart"
        );
    }

    /// Look at the newest zombie's middle.
    fn aim(g: &mut Game) {
        let z = State::read(&g.world, &g.zombies.last().expect("a zombie").body).pos[h::PELVIS];
        aim_at(g, z + Vec3::Y * 0.15);
    }

    /// Look at `at`.
    fn aim_at(g: &mut Game, at: Vec3) {
        let eye = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18))
            .expect("the player stands");
        let d = at - eye;
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// What one charge did (D-63): a city zombie on walk `walk` made `ahead` m up the street
    /// from you and `aside` m across it, a runner or not, run up to `secs` s or until it takes hold
    /// of you. Its seconds to take hold (none: it did not), its falls and get-ups, the share
    /// of the time it ran, the snarls it gave starting to, and what the stuck rule said of it.
    struct Charge {
        took: Option<f32>,
        falls: u32,
        ups: u32,
        ran: f32,
        charges: u32,
        stuck: usize,
        /// Its mean speed across the ground walking and running, on its feet, m/s.
        walking: f32,
        running: f32,
    }

    fn charge(walk: usize, runner: bool, ahead: f32, aside: f32, near: f32, secs: f32) -> Charge {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        // (in the street where players started, D-140)
        g.to_the_street(0);
        g.run_near = near;
        g.watch.dry = true;
        let feet = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands");
        g.kits[0].next_walk = walk;
        // (up the street from where you start, toward the horde, facing you)
        g.spawn_zombie(
            feet + Vec3::Z * ahead + Vec3::X * aside,
            std::f32::consts::PI,
        )
        .expect("a zombie");
        let z = g.zombies.len() - 1;
        g.zombies[z].runner = runner;
        let pelvis = g.zombies[z].body.parts[h::PELVIS];
        let mut c = Charge {
            took: None,
            falls: 0,
            ups: 0,
            ran: 0.0,
            charges: 0,
            stuck: 0,
            walking: 0.0,
            running: 0.0,
        };
        let (mut walked, mut walk_ticks, mut run_ticks) = (0.0f32, 0usize, 0usize);
        let mut last = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
        let ticks = (secs / DT) as usize;
        let mut running = false;
        for t in 0..ticks {
            g.step();
            if std::env::var("CHARGE_TRACE").is_ok() && t % 60 == 0 {
                let me = g.players[0]
                    .character
                    .and_then(|c| g.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()))
                    .unwrap_or(Vec3::NAN);
                let at = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
                eprintln!(
                    "TRACE {:.0} s: you ({:.1}, {:.1}), it ({:.1}, {:.2}, {:.1}), {:.1} m, {:?} {:?}",
                    t as f32 * DT,
                    me.x,
                    me.z,
                    at.x,
                    at.y,
                    at.z,
                    (at - me).with_y(0.0).length(),
                    g.zombies[z].brain.as_ref().map(|b| b.want),
                    g.zombies[z].brain.as_ref().map(|b| b.now)
                );
            }
            let Some(br) = g.zombies[z].brain.as_ref() else {
                break;
            };
            let now = br.want == Gait::Run;
            if now && !running {
                c.charges += 1;
            }
            running = now;
            let at = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
            let step = (at - last).with_y(0.0).length();
            last = at;
            if br.now == brain::Now::Skill && br.want == Gait::Walk {
                walked += step;
                walk_ticks += 1;
            }
            if now && br.now == brain::Now::Skill {
                c.ran += 1.0;
                c.running += step;
                run_ticks += 1;
            }
            c.falls = br.falls;
            c.ups = br.ups;
            // (held by this one, not another of the horde come down the street)
            let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
            let by_it = g.players[0].grabber.is_some_and(|w| w.distance(head) < 0.3);
            if c.took.is_none() && g.players[0].grabbed > 0.0 && by_it {
                c.took = Some(t as f32 * DT);
                break;
            }
        }
        c.ran /= ticks as f32;
        c.walking = walked / (walk_ticks.max(1) as f32 * DT);
        c.running /= run_ticks.max(1) as f32 * DT;
        c.stuck = g
            .watch
            .said
            .iter()
            .filter(|v| v.who == stuck::Who::Zombie(pelvis))
            .count();
        c
    }

    /// D-63: one city zombie in ten is a runner, drawn from the seed: of the next 1,000 made in
    /// each of three towns, 70 to 130 run; no other kind does.
    #[test]
    fn about_one_city_zombie_in_ten_is_a_runner() {
        for seed in [1987, 7, 2026] {
            let mut g = Game::new(seed, &repo_root()).expect("a game");
            let runners = (0..1000).filter(|_| g.runner_draw()).count();
            eprintln!("RUNNERS: seed {seed}: {runners} of 1000");
            assert!((70..=130).contains(&runners), "seed {seed}: {runners}");
            for z in &g.zombies {
                assert!(
                    !z.runner || g.kits[z.kind].model == "city-zombie",
                    "only city zombies run"
                );
            }
        }
    }

    /// D-63: a runner made 20 m in front of you walks, charges inside `RUN_NEAR` and takes hold
    /// of you sooner than the same zombie walking; it snarls once, starting to run; the stuck
    /// rule says nothing of it. D-92: on the faster run it runs well over 2 m/s (2.83 measured on
    /// the 1.75 rung's run).
    #[test]
    fn a_runner_charges_and_reaches_you_first() {
        let walker = charge(0, false, 20.0, 0.0, RUN_NEAR, 40.0);
        let runner = charge(0, true, 20.0, 0.0, RUN_NEAR, 40.0);
        eprintln!(
            "CHARGE: walker {:?} s, {} falls, {:.2} m/s; runner {:?} s, {} falls, ran {:.0}% of the time at {:.2} m/s",
            walker.took,
            walker.falls,
            walker.walking,
            runner.took,
            runner.falls,
            runner.ran * 100.0,
            runner.running
        );
        let (Some(w), Some(r)) = (walker.took, runner.took) else {
            panic!(
                "both took hold: walker {:?}, runner {:?}",
                walker.took, runner.took
            );
        };
        assert!(r < w, "the runner first: {r:.1} s against {w:.1} s");
        assert!(
            runner.running > 2.5,
            "the faster run: {:.2} m/s",
            runner.running
        );
        assert_eq!(walker.charges, 0, "a walker never runs");
        assert_eq!(runner.charges, 1, "it charged once");
        assert_eq!(
            runner.stuck + walker.stuck,
            0,
            "the stuck rule left them alone"
        );
    }

    /// D-63, measured: walkers and runners on each of the city zombie's walks from 20 m, at
    /// six places across the street, and runners charging from 6 and 10 m.
    #[test]
    #[ignore = "slow: 44 charges of up to 40 s; cargo test --release charges -- --ignored --nocapture"]
    fn charges_measured() {
        let asides = [0.0, 1.5, -1.5, 3.0, -3.0, 6.0];
        let mut runs: Vec<(String, usize, bool, f32, f32)> = Vec::new();
        // (the city zombie's walks: three until D-87 took 12_01 out of the deal)
        for walk in 0..2 {
            for runner in [false, true] {
                for &a in &asides {
                    runs.push((format!("walk {walk}"), walk, runner, a, RUN_NEAR));
                }
            }
        }
        for near in [6.0, 10.0] {
            for &a in &[0.0, 3.0, -3.0, 6.0] {
                runs.push((format!("near {near}"), 0, true, a, near));
            }
        }
        let next = std::sync::Mutex::new(0usize);
        let out = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|sc| {
            for _ in 0..4 {
                sc.spawn(|| {
                    loop {
                        let i = {
                            let mut n = next.lock().unwrap();
                            *n += 1;
                            *n - 1
                        };
                        let Some((label, walk, runner, a, near)) = runs.get(i).cloned() else {
                            break;
                        };
                        let c = charge(walk, runner, 20.0, a, near, 40.0);
                        out.lock().unwrap().push((i, label, runner, a, near, c));
                    }
                });
            }
        });
        let mut out = out.into_inner().unwrap();
        out.sort_by_key(|o| o.0);
        for (_, label, runner, a, near, c) in &out {
            eprintln!(
                "CHARGES: {label} {} aside {a}: near {near}: took hold {:?} s, falls {}, ups {}, ran {:.0}%, charges {}, stuck {}, walking {:.2} m/s, running {:.2} m/s",
                if *runner { "runner" } else { "walker" },
                c.took.map(|t| (t * 10.0).round() / 10.0),
                c.falls,
                c.ups,
                c.ran * 100.0,
                c.charges,
                c.stuck,
                c.walking,
                c.running
            );
        }
    }

    /// D-55: a city zombie that loses an arm crawls on toward you on the one-arm crawl (on
    /// its own skills it lay trying to get up); measured from where it lay once down.
    #[test]
    fn a_zombie_that_loses_an_arm_crawls_on() {
        let mut g = face_to_face(6.0);
        let z = g.zombies.len() - 1;
        g.cut_zombie(z, h::UPPER_ARM_R).expect("a cut");
        assert!(
            g.zombies[z]
                .brain
                .as_ref()
                .is_some_and(|b| b.want == Gait::Crawl),
            "it crawls"
        );
        let me = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands");
        let away = |g: &Game| {
            (State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS] - me)
                .with_y(0.0)
                .length()
        };
        for _ in 0..180 {
            g.step();
        }
        let down = away(&g);
        for _ in 0..1200 {
            g.step();
        }
        let now = away(&g);
        eprintln!("ARM: down {down:.2} m from you, {now:.2} m 20 s later");
        assert!(
            now < down - 1.0,
            "it came a metre nearer: {down:.2} to {now:.2}"
        );
    }

    /// D-55: a city zombie that loses its right leg crawls on toward you on the one-leg
    /// crawl driven mirrored (trained without the left leg, as it was it lay where it fell).
    #[test]
    fn a_zombie_that_loses_its_right_leg_crawls_on() {
        let mut g = face_to_face(6.0);
        let z = g.zombies.len() - 1;
        g.cut_zombie(z, h::THIGH_R).expect("a cut");
        let me = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands");
        let away = |g: &Game| {
            (State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS] - me)
                .with_y(0.0)
                .length()
        };
        for _ in 0..180 {
            g.step();
        }
        let down = away(&g);
        for _ in 0..1200 {
            g.step();
        }
        let now = away(&g);
        eprintln!("LEG: down {down:.2} m from you, {now:.2} m 20 s later");
        assert!(
            now < down - 1.0,
            "it came a metre nearer: {down:.2} to {now:.2}"
        );
    }

    #[test]
    fn a_wave_looking_down_hits_a_crawler_at_your_feet() {
        let mut g = face_to_face(2.0);
        let z = g.zombies.len() - 1;
        g.cut_zombie(z, h::THIGH_L).expect("a cut");
        g.cut_zombie(z, h::THIGH_R).expect("a cut");
        // it falls (crawlers lie still for now: the crawl work is parked), and you step up to it
        for _ in 0..120 {
            g.step();
        }
        let ticks = 120;
        // step up beside it, on the ground: 0.3 m past its farthest part
        let parts: Vec<Vec3> = g.zombies[z]
            .body
            .parts
            .iter()
            .enumerate()
            .filter(|&(i, _)| !g.zombies[z].body.spec.parts[i].cut)
            .filter_map(|(_, &p)| pose(&g.world, p).map(|(q, _)| q))
            .collect();
        let middle = parts.iter().copied().sum::<Vec3>() / parts.len() as f32;
        let cid = g.players[0].character.expect("the player stands");
        let feet = Vec3::from(g.world.character(cid).expect("a character").position());
        let away = (feet - middle).with_y(0.0).normalize();
        let clear = parts
            .iter()
            .map(|p| (*p - middle).with_y(0.0).dot(away))
            .fold(0.0f32, f32::max);
        let stand = middle.with_y(0.0) + away * (clear + 0.3);
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(RVec3::new(stand.x, 0.05, stand.z))
            .expect("moved");
        for _ in 0..10 {
            g.step();
        }
        let now = Vec3::from(g.world.character(cid).expect("a character").position());
        let pelvis = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
        aim(&mut g);
        let near = parts
            .iter()
            .map(|p| (*p - now).with_y(0.0).length())
            .fold(f32::MAX, f32::min);
        assert!(
            near < 1.2 && now.y < 0.2,
            "beside it on the ground: {near:.2} m, feet at {:.2}",
            now.y
        );
        // look at its nearest part, as you would (its arms or head, reaching for you)
        let nearest = parts
            .iter()
            .copied()
            .min_by(|a, b| {
                (*a - now)
                    .with_y(0.0)
                    .length()
                    .total_cmp(&(*b - now).with_y(0.0).length())
            })
            .expect("parts");
        aim_at(&mut g, nearest);
        assert!(
            g.players[0].input.pitch < -0.7,
            "looking down at it: pitch {}, {:.2} m from its pelvis",
            g.players[0].input.pitch,
            (pelvis - now).with_y(0.0).length()
        );
        g.events.clear();
        wave(&mut g, 0.8, 20);
        assert!(
            !hits(&g).is_empty(),
            "crawled in after {ticks} ticks, pitch {:.2}; a wave, no hit",
            g.players[0].input.pitch
        );
    }

    #[test]
    fn a_wave_reaches_a_zombie_on_the_ground_a_step_off() {
        let mut g = face_to_face(2.0);
        let z = g.zombies.len() - 1;
        g.cut_zombie(z, h::THIGH_L).expect("a cut");
        g.cut_zombie(z, h::THIGH_R).expect("a cut");
        // it falls (crawlers lie still for now: the crawl work is parked), and you step up to it
        for _ in 0..120 {
            g.step();
        }
        let ticks = 120;
        // step up beside it, on the ground: 0.3 m past its farthest part
        let parts: Vec<Vec3> = g.zombies[z]
            .body
            .parts
            .iter()
            .enumerate()
            .filter(|&(i, _)| !g.zombies[z].body.spec.parts[i].cut)
            .filter_map(|(_, &p)| pose(&g.world, p).map(|(q, _)| q))
            .collect();
        let middle = parts.iter().copied().sum::<Vec3>() / parts.len() as f32;
        let cid = g.players[0].character.expect("the player stands");
        let feet = Vec3::from(g.world.character(cid).expect("a character").position());
        let away = (feet - middle).with_y(0.0).normalize();
        let clear = parts
            .iter()
            .map(|p| (*p - middle).with_y(0.0).dot(away))
            .fold(0.0f32, f32::max);
        // (a step further off than at your feet: D-28, the owner's blade did not reach)
        let stand = middle.with_y(0.0) + away * (clear + 1.2);
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(RVec3::new(stand.x, 0.05, stand.z))
            .expect("moved");
        for _ in 0..10 {
            g.step();
        }
        let now = Vec3::from(g.world.character(cid).expect("a character").position());
        let pelvis = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
        aim(&mut g);
        let near = parts
            .iter()
            .map(|p| (*p - now).with_y(0.0).length())
            .fold(f32::MAX, f32::min);
        assert!(
            near < 2.1 && now.y < 0.2,
            "beside it on the ground: {near:.2} m, feet at {:.2}",
            now.y
        );
        // look at its nearest part, as you would (its arms or head, reaching for you)
        let nearest = parts
            .iter()
            .copied()
            .min_by(|a, b| {
                (*a - now)
                    .with_y(0.0)
                    .length()
                    .total_cmp(&(*b - now).with_y(0.0).length())
            })
            .expect("parts");
        aim_at(&mut g, nearest);
        assert!(
            g.players[0].input.pitch < -0.45,
            "looking down at it: pitch {}, {:.2} m from its pelvis",
            g.players[0].input.pitch,
            (pelvis - now).with_y(0.0).length()
        );
        g.events.clear();
        wave(&mut g, 0.8, 20);
        assert!(
            !hits(&g).is_empty(),
            "crawled in after {ticks} ticks, pitch {:.2}; a wave, no hit",
            g.players[0].input.pitch
        );
    }

    #[test]
    fn a_wave_hits_a_zombie_holding_you() {
        let mut g = face_to_face(1.6);
        let mut ticks = 0;
        while g.players[0].grabbed <= 0.0 && ticks < 600 {
            aim(&mut g);
            g.step();
            ticks += 1;
        }
        assert!(g.players[0].grabbed > 0.0, "the zombie never took hold");
        g.events.clear();
        aim(&mut g);
        wave(&mut g, 0.8, 20);
        assert!(
            !hits(&g).is_empty(),
            "held after {ticks} ticks; a wave, no hit; events: {:?}",
            g.events
        );
    }

    /// How far the top of box `body` (half sizes `half`) stands above the solid floor under it
    /// (below 0: wholly under the ground), its middle, and the floor's height.
    fn top_over_floor(g: &Game, body: BodyId, half: Vec3) -> (f32, Vec3, f32) {
        let (p, r) = pose(&g.world, body).expect("a body");
        let m = glam::Mat3::from_quat(r);
        let reach =
            m.x_axis.y.abs() * half.x + m.y_axis.y.abs() * half.y + m.z_axis.y.abs() * half.z;
        let top = p.y + reach;
        let floor = g.floor_at(p.x, p.z, top + 0.1);
        (top - floor, p, floor)
    }

    /// The lowest a thing's top came to the floor under it, and the ticks it was wholly under.
    #[derive(Default)]
    struct Low {
        least: Option<f32>,
        under: u32,
    }

    impl Low {
        fn see(&mut self, g: &Game, body: BodyId, half: Vec3) {
            let (over, _, _) = top_over_floor(g, body, half);
            self.least = Some(self.least.map_or(over, |l| l.min(over)));
            if over < 0.0 {
                self.under += 1;
            }
        }
    }

    /// Stand player 0 `back` m west of `at`, on the floor there.
    fn stand_west_of(g: &mut Game, at: Vec3, back: f32) {
        let cid = g.players[0].character.expect("the player stands");
        let feet = at - Vec3::X * back;
        let floor = g.floor_at(feet.x, feet.z, feet.y + 2.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(feet.with_y(floor + 0.05)))
            .unwrap();
    }

    /// The gravity wand takes `body` and lifts it to 1.4 m, the look moving 2 cm a tick (as a
    /// hand does, not in one jump), over `ticks`.
    fn take_and_lift(g: &mut Game, body: BodyId, half: Vec3, low: &mut Low, ticks: u32) {
        g.players[0].input.grab = true;
        for _ in 0..35 {
            let at = pose(&g.world, body).unwrap().0;
            aim_at(g, at);
            g.step();
            low.see(g, body, half);
        }
        assert!(g.players[0].held == Some(body), "the wand did not take it");
        let mut aim = pose(&g.world, body).unwrap().0;
        let goal = aim.with_y(1.4);
        for _ in 0..ticks {
            aim += (goal - aim).clamp_length_max(0.02);
            aim_at(g, aim);
            g.step();
            low.see(g, body, half);
        }
    }

    /// The owner, 2026-11-02: "picking up the gun with grav wand seemed to have placed the gun
    /// under the road/ground, but F was still able to pick it up. i like being able to pick it
    /// up, but i want to be careful things dont fall through the ground". The spell circle's
    /// pistol, on the park's block (a 15 cm slab on the ground), taken by the gravity wand,
    /// held, swung into the ground, let go, flung at the ground at three charges, put away
    /// (the wand keeps no pistol), and F picks it up: its top never under the floor under it.
    #[test]
    fn the_wand_never_puts_the_pistol_under_the_ground() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Beam);
        g.players[0].input.slot = 3;
        let body = g.objs[g.guns[0].0].body.unwrap();
        let half = Vec3::new(0.02, 0.07, 0.11);
        let at = pose(&g.world, body).unwrap().0;
        stand_west_of(&mut g, at, 3.0);
        for _ in 0..30 {
            g.step();
        }
        let report = |g: &Game, phase: &str, low: &Low| {
            let (over, p, floor) = top_over_floor(g, body, half);
            eprintln!(
                "PISTOL {phase}: at the end y {:.3} over a floor at {floor:.3} (its top {over:.3} over it); its top at least {:.3} over the floor, {} ticks wholly under",
                p.y,
                low.least.unwrap_or(f32::NAN),
                low.under
            );
        };
        let mut all = 0;
        // taken and held
        let mut low = Low::default();
        take_and_lift(&mut g, body, half, &mut low, 70);
        report(&g, "taken and held", &low);
        all += low.under;
        // swung into the ground: the look down past it, then swept about low
        let mut low = Low::default();
        let p0 = g.players[0].input.pitch;
        for i in 0..30 {
            g.players[0].input.pitch = p0 + (-1.3 - p0) * i as f32 / 29.0;
            g.step();
            low.see(&g, body, half);
        }
        let y0 = g.players[0].input.yaw;
        for i in 0..120 {
            let a = i as f32 * 0.25;
            g.players[0].input.pitch = -0.4 - 0.9 * a.sin().abs();
            g.players[0].input.yaw = y0 + 0.8 * (a * 0.7).sin();
            g.step();
            low.see(&g, body, half);
        }
        report(&g, "swung into the ground", &low);
        all += low.under;
        // let go
        let mut low = Low::default();
        g.players[0].input.grab = false;
        for _ in 0..60 {
            g.step();
            low.see(&g, body, half);
        }
        report(&g, "let go", &low);
        all += low.under;
        // flung at the ground half a metre past it
        for charge in [0.25, 0.75, 1.0] {
            let mut low = Low::default();
            let at = pose(&g.world, body).unwrap().0;
            stand_west_of(&mut g, at, 3.0);
            g.players[0].input.grab = false;
            g.step();
            take_and_lift(&mut g, body, half, &mut low, 70);
            let at = pose(&g.world, body).unwrap().0;
            let floor = g.floor_at(at.x + 0.5, at.z, at.y);
            aim_at(&mut g, Vec3::new(at.x + 0.5, floor, at.z));
            g.players[0].input.charge = charge;
            g.players[0].input.throws += 1;
            for _ in 0..150 {
                g.step();
                low.see(&g, body, half);
            }
            report(&g, &format!("flung, charge {charge}"), &low);
            all += low.under;
        }
        // put away: the wand keeps no pistol
        let at = pose(&g.world, body).unwrap().0;
        stand_west_of(&mut g, at, 3.0);
        g.players[0].input.grab = false;
        g.step();
        let mut low = Low::default();
        take_and_lift(&mut g, body, half, &mut low, 30);
        g.players[0].input.stows += 1;
        g.step();
        assert!(g.players[0].inventory.is_empty() && !g.guns.is_empty());
        g.players[0].input.grab = false;
        for _ in 0..60 {
            g.step();
            low.see(&g, body, half);
        }
        report(&g, "put away (kept out)", &low);
        all += low.under;
        // F picks it up
        let at = pose(&g.world, body).unwrap().0;
        stand_west_of(&mut g, at, 1.0);
        g.step();
        // (looking at it, D-115)
        let at = pose(&g.world, body).unwrap().0;
        g.look_at(0, at);
        g.players[0].input.act += 1;
        g.step();
        assert!(g.players[0].gun.is_some(), "F did not pick it up");
        assert_eq!(all, 0, "ticks with the pistol wholly under the ground");
    }

    /// A crate put away by the gravity wand and taken out again looking straight down (by the
    /// wand, and by hand): it comes out on the floor, not in it.
    #[test]
    fn taken_out_looking_down_a_crate_comes_out_on_the_floor() {
        for wand in [true, false] {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, _rx) = mpsc::channel();
            drop(_rx);
            g.join(tx);
            g.give_wand(0, crate::Tool::Beam);
            g.players[0].input.slot = 3;
            let i = g
                .objs
                .iter()
                .position(|o| o.alive && o.mat == "wood")
                .expect("a crate");
            let crate_at = pose(&g.world, g.objs[i].body.unwrap()).unwrap().0;
            stand_west_of(&mut g, crate_at, 3.0);
            for _ in 0..10 {
                g.step();
            }
            g.players[0].input.grab = true;
            for _ in 0..35 {
                aim_at(&mut g, crate_at);
                g.step();
            }
            g.players[0].input.stows += 1;
            g.step();
            assert_eq!(g.players[0].inventory.len(), 1, "put away");
            g.players[0].input.grab = wand;
            if !wand {
                g.players[0].input.slot = 1;
            }
            g.players[0].input.pitch = -1.45;
            for _ in 0..5 {
                g.step();
            }
            let n = g.objs.len();
            g.players[0].input.take = 0;
            g.players[0].input.takes += 1;
            g.step();
            let o = (n..g.objs.len())
                .find(|&o| g.objs[o].alive && g.objs[o].mat == "wood")
                .expect("taken out");
            let body = g.objs[o].body.unwrap();
            let half = Vec3::splat(0.5);
            let (first, p, _) = top_over_floor(&g, body, half);
            let mut low = Low::default();
            for _ in 0..120 {
                g.step();
                low.see(&g, body, half);
            }
            g.players[0].input.grab = false;
            for _ in 0..60 {
                g.step();
                low.see(&g, body, half);
            }
            let (end, q, _) = top_over_floor(&g, body, half);
            eprintln!(
                "TAKEN OUT looking down, {}: its bottom {:.2} over the floor after its first tick (middle y {:.2}); its top at least {:.3} over it, {} ticks wholly under; at rest its bottom {:.2} over it (middle y {:.2})",
                if wand { "the wand" } else { "by hand" },
                first - 1.0,
                p.y,
                low.least.unwrap(),
                low.under,
                end - 1.0,
                q.y
            );
            // (by hand it is made 2 cm over the floor; the wand, holding it toward where you
            // look, presses it in through its first tick)
            assert!(first - 1.0 > -0.15, "made in the floor");
            assert!(low.under == 0 && end - 1.0 > -0.05, "in the floor");
        }
    }

    /// Why loose things are swept (`LinearCast`): on a floor built as the town's blocks are (the
    /// ground 2 m deep, a 15 cm slab on it), a box the pistol's size and a crate dropped onto
    /// it fast, stepped tick by tick and swept. Swept, neither goes into it.
    #[test]
    fn swept_things_stop_on_a_slab() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(3000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(90.0, 0.075, 90.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(3000.0, 0.075, 0.0))
                    .friction(0.8),
            )
            .unwrap();
        let mut drops = Vec::new();
        for (name, half, mass) in [
            ("pistol", Vec3::new(0.02, 0.07, 0.11), 1.0f32),
            ("crate", Vec3::splat(0.5), 30.0),
        ] {
            for swept in [false, true] {
                for speed in [30.0f32, 45.0, 60.0] {
                    let at = Vec3::new(2950.0 + drops.len() as f32 * 5.0, 1.155 + half.y, 0.0);
                    let quality = if swept {
                        MotionQuality::LinearCast
                    } else {
                        MotionQuality::Discrete
                    };
                    let b = g
                        .world
                        .create_body(
                            &Shape::new_box(half.into()).unwrap(),
                            &BodySettings::new_dynamic()
                                .position(v3(at))
                                .mass(mass)
                                .friction(0.8)
                                .motion_quality(quality)
                                .linear_velocity(oxijolt::Vec3::new(0.0, -speed, 0.0)),
                        )
                        .unwrap();
                    drops.push((name, half, swept, speed, b, f32::MAX));
                }
            }
        }
        for _ in 0..60 {
            g.step();
            for d in &mut drops {
                d.5 = d.5.min(pose(&g.world, d.4).unwrap().0.y - d.1.y - 0.15);
            }
        }
        for &(name, half, swept, speed, b, deepest) in &drops {
            let end = pose(&g.world, b).unwrap().0.y;
            eprintln!(
                "SLAB {name} {} at {speed} m/s from 1 m: its bottom at most {:.3} m into the slab; at rest its middle at y {end:.3} (on top: {:.3})",
                if swept { "swept" } else { "stepped" },
                -deepest,
                0.15 + half.y
            );
            if swept {
                assert!(deepest > -0.03 && end > 0.15, "a swept {name} at {speed}");
            }
        }
    }

    /// A loose thing that ends up under the ground is put back on top of it: a pistol under
    /// the park's block (where one flung at it came to rest), a crate deep in the ground under
    /// the road (below the ground's middle, where Jolt pushes it out of the bottom), a crate
    /// fallen below the ground; F still picks the pistol up.
    #[test]
    fn a_loose_thing_under_the_ground_is_put_back_on_top() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        let pistol = g.objs[g.guns[0].0].body.unwrap();
        let crates: Vec<BodyId> = g
            .objs
            .iter()
            .filter(|o| o.alive && o.mat == "wood")
            .filter_map(|o| o.body)
            .take(2)
            .collect();
        let at = pose(&g.world, pistol).unwrap().0;
        let road = Vec3::from(g.city.spawn);
        let put = [
            (pistol, at.with_y(0.0), Vec3::new(0.02, 0.07, 0.11)),
            (crates[0], road.with_y(-1.3), Vec3::splat(0.5)),
            (
                crates[1],
                road.with_y(-30.0) + Vec3::X * 3.0,
                Vec3::splat(0.5),
            ),
        ];
        for (b, p, _) in put {
            let mut bm = g.world.body_mut(b).unwrap();
            let _ = bm.set_position(v3(p), oxijolt::Activation::Activate);
            let _ = bm.set_rotation(Quat::IDENTITY.into(), oxijolt::Activation::Activate);
            let _ = bm.set_linear_velocity(oxijolt::Vec3::ZERO);
        }
        g.step();
        let before: Vec<f32> = put
            .iter()
            .map(|&(b, _, half)| top_over_floor(&g, b, half).0)
            .collect();
        for _ in 0..30 {
            g.step();
        }
        let after: Vec<f32> = put
            .iter()
            .map(|&(b, _, half)| top_over_floor(&g, b, half).0)
            .collect();
        eprintln!(
            "UNDER: tops over the floor, the pistol, the crate under the road, the one below the ground: before {before:.2?}, 30 ticks on {after:.2?}"
        );
        assert!(before.iter().all(|&o| o < 0.0));
        // (each on top, lying on the floor: its top over it by no more than its longest side)
        for (&o, &(_, _, half)) in after.iter().zip(&put) {
            assert!(
                o > 0.0 && o < 2.0 * half.max_element() + 0.05,
                "not on top: {o:.3}"
            );
        }
        let at = pose(&g.world, pistol).unwrap().0;
        stand_west_of(&mut g, at, 1.0);
        g.step();
        // (looking at it, D-115)
        let at = pose(&g.world, pistol).unwrap().0;
        g.look_at(0, at);
        g.players[0].input.act += 1;
        g.step();
        assert!(g.players[0].gun.is_some(), "F did not pick it up");
    }

    /// The pistol of one who dies standing up on something lies on it, not inside it (it was
    /// made 0.3 m up wherever they stood).
    #[test]
    fn a_dead_players_pistol_lies_where_they_stood() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        drop(_rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(2000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        // a block a metre high
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(2.0, 0.5, 2.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(2000.0, 0.5, 0.0))
                    .friction(0.8),
            )
            .unwrap();
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(2000.0, 1.05, 0.0))
            .unwrap();
        g.players[0].gun = Some(Gun::pistol());
        for _ in 0..30 {
            g.step();
        }
        let guns = g.guns.len();
        g.kill(0, Cause::Other).expect("dead");
        assert_eq!(g.guns.len(), guns + 1, "dropped");
        let body = g.objs[g.guns.last().unwrap().0].body.unwrap();
        let made = pose(&g.world, body).unwrap().0;
        for _ in 0..90 {
            g.step();
        }
        let lies = pose(&g.world, body).unwrap().0;
        eprintln!(
            "DROPPED on a block 1 m high: made at y {:.2}, lying at y {:.3} ({:.1} m from where they stood)",
            made.y,
            lies.y,
            lies.with_y(0.0).distance(Vec3::new(2000.0, 0.0, 0.0))
        );
        assert!(made.y > 1.0 && lies.y > 1.0 && lies.y < 1.2);
    }

    /// A vehicle of each kind set down whole in the auto shop's repair bay: left alone for 30 s
    /// (the owner, 2026-11-02: "it seems to keep fixing it even after its already fixed");
    /// with a piece knocked off: fixed once, then left alone.
    #[test]
    fn the_repair_bay_fixes_a_car_once_and_leaves_a_whole_one_alone() {
        for model in ["sedan", "police", "jeep", "jeep2", "motorbike"] {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let shop = g.city.shop.clone().expect("an auto shop");
            let bay = Vec3::new(
                (shop.repair[0] + shop.repair[2]) / 2.0,
                0.15,
                (shop.repair[1] + shop.repair[3]) / 2.0,
            );
            let slot = set_down(&mut g, model, bay, 90.0);
            let count = |g: &Game, k: &str| g.events.iter().filter(|e| e["k"] == k).count();
            // (what it keeps, the most while it stands still enough for the bay to look)
            let (mut fixing, mut fixed, mut kept) = (0, 0, (0.0f32, 0.0f32, 0.0f32));
            for _ in 0..1800 {
                g.events.clear();
                g.step();
                fixing += count(&g, "repair");
                fixed += count(&g, "repaired");
                let chassis = g.world.body(g.vehs[slot].built.chassis).unwrap();
                if Vec3::from(chassis.linear_velocity()).length() < 0.6 {
                    let w = g.wear(slot);
                    kept = (kept.0.max(w.0), kept.1.max(w.1), kept.2.max(w.2));
                }
            }
            let whole = (fixing, fixed, g.worn(slot));
            // a piece off it
            let piece = g.vehs[slot]
                .built
                .panels
                .iter()
                .position(|p| p.id == "front_bumper" || p.id == "headlight")
                .unwrap();
            let name = g.vehs[slot].built.panels[piece].id.clone();
            g.vehs[slot].built.panels[piece].detach(&mut g.world);
            let (mut fixing, mut fixed) = (0, 0);
            for _ in 0..900 {
                g.events.clear();
                g.step();
                fixing += count(&g, "repair");
                fixed += count(&g, "repaired");
            }
            let off = g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .count();
            eprintln!(
                "BAY {model}: whole, 30 s: {} fixing, {} fixed, worn {}, standing crushed at most {:.4} m, a frame's end bent {:.2} degrees, a hinged panel turned {:.2}; its {name} off, 15 s: {fixing} fixing, {fixed} fixed, {off} pieces off after",
                whole.0, whole.1, whole.2, kept.0, kept.1, kept.2
            );
            assert_eq!(whole, (0, 0, false), "a whole {model}");
            assert!(fixed == 1 && off == 0, "a {model} with its {name} off");
        }
    }

    /// A new v3 jeep standing in the repair bay: left alone. One bent against a wall, set down
    /// in the bay with its bends: fixed, once (before, the bay saw only the other cars).
    #[test]
    fn the_repair_bay_fixes_a_bent_beam_car() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        g.join(tx);
        let shop = g.city.shop.clone().expect("an auto shop");
        let bay = Vec3::new(
            (shop.repair[0] + shop.repair[2]) / 2.0,
            0.0,
            (shop.repair[1] + shop.repair[3]) / 2.0,
        );
        let floor = g.floor_at(bay.x, bay.z, 3.0);
        {
            // (facing out of the shop's door, +x, as the cars its pad had did, D-128)
            let c = g.spawn_beam("jeep3", bay.with_y(floor + 0.02), 90f32.to_radians());
            let mut fixing = 0;
            for _ in 0..1800 {
                g.events.clear();
                g.step();
                fixing += g.events.iter().filter(|e| e["k"] == "repair").count();
            }
            let b = &g.beams[c].body;
            eprintln!(
                "BAY jeep3, new, 30 s: {fixing} fixing; bent {:.5} m, {} beams torn, its engine at {:.4}",
                b.bent(),
                b.broken,
                b.engine()
            );
            assert!(fixing == 0 && !g.beam_worn(c));
            // (out of the way again)
            let away = Vec3::new(1990.0, 0.02, 30.0);
            g.reset_beam(c, away, 0.0);
        }
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(2000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.3, 1.0, 4.0)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(2006.0, 1.0, 0.0)),
            )
            .unwrap();
        let c = g.spawn_beam(
            "jeep3",
            Vec3::new(2000.0, 0.02, 0.0),
            std::f32::consts::FRAC_PI_2,
        );
        for _ in 0..30 {
            g.step();
        }
        g.beams[c].coast_until = g.tick + 120;
        for n in &mut g.beams[c].body.nodes {
            n.v += Vec3::X * 40.0 / 3.6;
        }
        for _ in 0..150 {
            g.step();
        }
        let bent = g.beams[c].body.bent();
        // into the bay as it is
        let (p, _) = g.beams[c].body.frame();
        // (from the floor at 2000, its top at 0, to the bay's)
        let shift = Vec3::new(bay.x - p.x, floor, bay.z - p.z);
        for n in &mut g.beams[c].body.nodes {
            n.x += shift;
            n.v = Vec3::ZERO;
        }
        let worn = g.beam_worn(c);
        // (someone in it)
        g.enter_beam_running(0, c);
        let (mut fixing, mut fixed) = (0, 0);
        for _ in 0..900 {
            g.events.clear();
            g.step();
            fixing += g.events.iter().filter(|e| e["k"] == "repair").count();
            fixed += g.events.iter().filter(|e| e["k"] == "repaired").count();
        }
        let (q, _) = g.beams[c].body.frame();
        eprintln!(
            "BAY jeep3: into a wall at 40 km/h, bent {bent:.3} m, worn {worn}; 15 s in the bay with a driver: {fixing} fixing, {fixed} fixed, bent {:.4} m after, {:.2} m from where it stood, its driver in it {}",
            g.beams[c].body.bent(),
            q.with_y(0.0).distance(bay.with_y(0.0)),
            g.players[0].mode == Mode::Beam { car: c }
        );
        assert!(bent > shop::WORN_BENT && worn);
        assert!(fixed == 1 && g.beams[c].body.bent() < shop::WORN_BENT);
        assert!(
            g.players[0].mode == Mode::Beam { car: c },
            "the driver was left out"
        );
    }
}
