//! Where a walker's feet find footing (D-56): a wall never holds you up. Off the wand's line,
//! Jolt's steep ground (a contact steeper than the character's 50 degree slope, a wall) held
//! a player pressed into it as if stood on it; now only ground you could stand on holds you.
//! These measure the walls and slopes it changes and the town's footing it must not: kerbs,
//! ramps, steps, the outskirts' rough ground and rocks, a car's roof, a crate, a ledge's edge.

use crate::{Game, Mode, pose, v3};
use glam::{Quat, Vec3};
use lab::motion::repo_root;
use lab::world::DT;
use oxijolt::{BodySettings, Shape};
use std::sync::mpsc;

/// A game with one player on foot.
fn game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    g
}

/// The open spot south of the car lot (the wand's tests use it): the floor there.
fn spot(g: &Game) -> Vec3 {
    let s = Vec3::new(-15.0, 0.0, 10.0);
    s.with_y(g.floor_at(s.x, s.z, 2.0))
}

/// A static box, `half` its half sizes, at `at` turned `rot`.
fn add_box(g: &mut Game, at: Vec3, half: Vec3, rot: Quat) {
    g.world
        .create_body(
            &Shape::new_box(half.into()).expect("a box"),
            &BodySettings::new_static()
                .position(v3(at))
                .rotation(rot.into())
                .friction(0.8),
        )
        .expect("a static box");
}

fn feet(g: &Game) -> Vec3 {
    g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .expect("the player stands")
}

/// The player put at `at` (their feet), still, no keys held, facing `yaw`.
fn put(g: &mut Game, at: Vec3, yaw: f32) {
    let cid = g.players[0].character.expect("a character");
    g.world
        .character_mut(cid)
        .expect("its character")
        .set_position(v3(at))
        .expect("set down");
    let p = &mut g.players[0];
    p.vel = Vec3::ZERO;
    p.flying = false;
    p.input.f = 0.0;
    p.input.s = 0.0;
    p.input.run = false;
    p.input.hb = false;
    p.input.yaw = yaw;
    p.input.pitch = 0.0;
}

/// What a fall or a slide did: the feet's height over `floor` at the end, when they came within
/// 5 cm of it (s), and the longest they stood still (under 0.05 m/s) higher than 0.2 m up (s).
#[derive(Debug)]
struct Fall {
    end: f32,
    down: Option<f32>,
    held: f32,
    top: f32,
}

fn fall_for(g: &mut Game, floor: f32, secs: f32, mut each: impl FnMut(&mut Game, usize)) -> Fall {
    let (mut down, mut still, mut held, mut top) = (None, 0usize, 0usize, f32::MIN);
    let mut last = feet(g);
    for t in 0..(secs / DT).round() as usize {
        each(g, t);
        g.step();
        let f = feet(g);
        let h = f.y - floor;
        top = top.max(h);
        if down.is_none() && h < 0.05 {
            down = Some((t + 1) as f32 * DT);
        }
        if (f - last).length() / DT < 0.05 && h > 0.2 {
            still += 1;
            held = held.max(still);
        } else {
            still = 0;
        }
        last = f;
    }
    Fall {
        end: feet(g).y - floor,
        down,
        held: held as f32 * DT,
        top,
    }
}

fn said(f: &Fall) -> String {
    format!(
        "{:.2} m up at the end, on the floor {}, stood still up there at most {:.2} s",
        f.end,
        f.down.map_or("never".into(), |t| format!("at {t:.2} s")),
        f.held
    )
}

/// A wall 15 m high and 50 m along, its face 2.3 m south of the spot (as the wand's tests).
fn wall_world() -> (Game, Vec3) {
    let mut g = game();
    let floor = spot(&g);
    add_box(
        &mut g,
        floor + Vec3::new(0.0, 7.5, 2.45),
        Vec3::new(25.0, 7.5, 0.15),
        Quat::IDENTITY,
    );
    put(&mut g, floor + Vec3::Y * 0.05, 0.0);
    for _ in 0..30 {
        g.step();
    }
    (g, floor)
}

/// Facing the wall (south, +z).
const SOUTH: f32 = std::f32::consts::PI;

/// Let go `up` m over the floor, 5 cm off the wall's face, facing it, W held into it or not,
/// for `secs`.
fn by_the_wall(up: f32, push: bool, secs: f32) -> Fall {
    let (mut g, floor) = wall_world();
    put(&mut g, floor + Vec3::new(0.0, up, 2.3 - 0.3 - 0.05), SOUTH);
    fall_for(&mut g, floor.y, secs, |g, _| {
        g.players[0].input.f = if push { 1.0 } else { 0.0 };
    })
}

#[test]
fn falling_by_a_wall_pushed_into_it() {
    let mut held = Vec::new();
    for up in [3.0, 6.0] {
        let (free, pushed) = (by_the_wall(up, false, 2.0), by_the_wall(up, true, 2.0));
        eprintln!(
            "FOOTING by a wall, let go {up} m up, 2 s: alone {}; W held into it {}",
            said(&free),
            said(&pushed)
        );
        held.push(pushed);
    }
    assert!(
        held.iter().all(|f| f.down.is_some() && f.held < 0.1),
        "the wall held you"
    );
}

#[test]
fn a_running_jump_into_a_wall() {
    // running at it from 5.3 m off its face, a jump 1.2 m short of it, W held after; and the
    // same with Space held (a hop the tick you land)
    let mut runs = Vec::new();
    for hold in [false, true] {
        let (mut g, floor) = wall_world();
        put(&mut g, floor + Vec3::new(0.0, 0.05, -3.0), SOUTH);
        let mut jumped = false;
        let f = fall_for(&mut g, floor.y, 4.0, |g, _| {
            let p = &mut g.players[0];
            p.input.f = 1.0;
            p.input.run = true;
            p.input.hb = hold && jumped;
            if !jumped && feet(g).z > floor.z + 2.3 - 1.2 {
                g.players[0].input.jump += 1;
                jumped = true;
            }
        });
        eprintln!(
            "FOOTING a running jump into a wall{}, 4 s: at most {:.2} m up; {}",
            if hold { ", Space held" } else { "" },
            f.top,
            said(&f)
        );
        runs.push(f);
    }
    assert!(
        runs.iter().all(|f| f.held < 0.1 && f.top < 2.0),
        "the wall held you or you climbed it"
    );
}

/// A face `deg` degrees steep (a static slab 12 m along it), the player let go 0.6 m over it
/// 1 m up the face from where it is 3 m up, W held up it or not, 3 s.
fn slide(deg: f32, push: bool) -> Fall {
    let mut g = game();
    let floor = spot(&g);
    let th = deg.to_radians();
    // rotated about x: its top faces up and south, rising to the north
    let q = Quat::from_rotation_x(th);
    let top = floor + Vec3::new(0.0, 3.0, 0.0);
    add_box(&mut g, top - q * Vec3::Y * 0.5, Vec3::new(4.0, 0.5, 6.0), q);
    put(&mut g, floor + Vec3::Y * 0.05, 0.0);
    for _ in 0..10 {
        g.step();
    }
    let on = top + q * Vec3::NEG_Z * 1.0;
    put(&mut g, on + Vec3::Y * 0.6, 0.0);
    fall_for(&mut g, floor.y, 3.0, |g, _| {
        g.players[0].input.f = if push { 1.0 } else { 0.0 };
    })
}

#[test]
fn sliding_down_a_steep_face() {
    let mut ok = true;
    for deg in [40.0, 55.0, 70.0] {
        let (free, pushed) = (slide(deg, false), slide(deg, true));
        eprintln!(
            "FOOTING a face {deg} degrees steep, let go on it 3 m up and more, 3 s: alone {}; W held up it {} (at most {:.2} m up)",
            said(&free),
            said(&pushed),
            pushed.top
        );
        ok &= if deg > 50.0 {
            free.down.is_some() && pushed.down.is_some()
        } else {
            free.down.is_none()
        };
    }
    assert!(ok, "held on a steep face, or slid off one you can stand on");
}

/// What a walk to a point did.
#[derive(Debug)]
struct Walked {
    /// When the feet came within `NEAR` of it (flat), s.
    reached: Option<f32>,
    /// The longest the feet were slower than 0.3 m/s along the ground on the way, s.
    stalled: f32,
    /// The highest the feet rose over where they started, and where they ended.
    top: f32,
    end: Vec3,
}

const NEAR: f32 = 0.5;

/// From where the player is, W held toward `to` (running or not) until within `NEAR` of it
/// or `secs` gone.
fn walk_to(g: &mut Game, to: Vec3, run: bool, secs: f32) -> Walked {
    let start = feet(g);
    let (mut reached, mut slow, mut stalled, mut top) = (None, 0usize, 0usize, 0.0f32);
    let mut last = start;
    for t in 0..(secs / DT).round() as usize {
        let d = (to - last).with_y(0.0);
        if d.length() < NEAR {
            reached = Some(t as f32 * DT);
            break;
        }
        let p = &mut g.players[0];
        p.input.yaw = (-d.x).atan2(-d.z);
        p.input.f = 1.0;
        p.input.run = run;
        g.step();
        let f = feet(g);
        if (f - last).with_y(0.0).length() / DT < 0.3 {
            slow += 1;
            stalled = stalled.max(slow);
        } else {
            slow = 0;
        }
        top = top.max(f.y - start.y);
        last = f;
    }
    g.players[0].input.f = 0.0;
    g.players[0].input.run = false;
    Walked {
        reached,
        stalled: stalled as f32 * DT,
        top,
        end: feet(g),
    }
}

fn went(w: &Walked) -> String {
    format!(
        "{}, slowest stretch {:.2} s, rose {:.2} m",
        w.reached
            .map_or("not there".into(), |t| format!("there in {t:.2} s")),
        w.stalled,
        w.top
    )
}

/// Walks (and runs) from `from` to `to`, set down on the ground at `from` first: each said.
fn both_paces(g: &mut Game, from: Vec3, to: Vec3, secs: f32) -> [Walked; 2] {
    [false, true].map(|run| {
        let at = from.with_y(g.floor_at(from.x, from.z, from.y + 3.0) + 0.05);
        let d = to - at;
        put(g, at, (-d.x).atan2(-d.z));
        for _ in 0..20 {
            g.step();
        }
        walk_to(g, to, run, secs)
    })
}

#[test]
fn the_town_underfoot() {
    let mut g = game();
    let mut lines = Vec::new();
    let mut ok = true;
    let mut note = |what: &str, w: &[Walked; 2], lines: &mut Vec<String>| {
        ok &= w.iter().all(|w| w.reached.is_some());
        lines.push(format!(
            "FOOTING {what}: walking {}; running {}",
            went(&w[0]),
            went(&w[1])
        ));
    };
    // the kerb east of the start: up it square on and at 30 degrees, and down it again
    let start = feet(&g);
    let height = |g: &Game, x: f32, z: f32| g.floor_at(x, z, 2.0);
    let kerb = (0..400)
        .map(|i| start.x + i as f32 * 0.05)
        .find(|&x| height(&g, x, start.z) > 0.1)
        .expect("a kerb");
    let up = height(&g, kerb + 3.0, start.z);
    let w = both_paces(
        &mut g,
        Vec3::new(kerb - 3.0, 0.0, start.z),
        Vec3::new(kerb + 3.0, up, start.z),
        6.0,
    );
    note(
        &format!("up the kerb ({up:.2} m) square on"),
        &w,
        &mut lines,
    );
    let w = both_paces(
        &mut g,
        Vec3::new(kerb - 3.0, 0.0, start.z),
        Vec3::new(kerb + 3.0, up, start.z + 6.0 / 3f32.sqrt()),
        6.0,
    );
    note("up the kerb at 30 degrees", &w, &mut lines);
    let w = both_paces(
        &mut g,
        Vec3::new(kerb + 3.0, up, start.z),
        Vec3::new(kerb - 3.0, 0.0, start.z),
        6.0,
    );
    note("down the kerb", &w, &mut lines);
    // a jump ramp, up it and off its lip
    let (at, way) = g.city.ramps[0];
    let w = both_paces(&mut g, at - way * 8.0, at + way * 6.0, 8.0);
    note("up a jump ramp and off its lip", &w, &mut lines);
    // the warehouse dock's outside ramp, up onto the dock (as the sedan drives it)
    let w = both_paces(
        &mut g,
        Vec3::new(-48.0, 0.0, -228.3),
        Vec3::new(-75.0, 1.2, -228.3),
        12.0,
    );
    note(
        &format!(
            "up the dock's ramp (onto it: {:.2} m up)",
            w[0].end.y.min(w[1].end.y)
        ),
        &w,
        &mut lines,
    );
    // the outskirts: up the mesa's steep north face, through the rock garden, along the track
    let o = g.city.outskirts.clone().expect("the outskirts");
    let w = both_paces(&mut g, o.climb.0, o.climb.1, 20.0);
    note("up the mesa's north face", &w, &mut lines);
    let w = both_paces(
        &mut g,
        Vec3::new(231.0, 0.0, -50.0),
        Vec3::new(226.0, 0.0, -22.0),
        20.0,
    );
    note("through the rock garden", &w, &mut lines);
    let w = both_paces(
        &mut g,
        Vec3::new(o.track[0][0], 0.0, o.track[0][1]),
        Vec3::new(o.track[1][0], 0.0, o.track[1][1]),
        20.0,
    );
    note("along the track's first 23 m", &w, &mut lines);
    // straight across rough ground off the track, 40 m east from the creek's west bank
    let w = both_paces(
        &mut g,
        Vec3::new(190.0, 0.0, -120.0),
        Vec3::new(205.0, 0.0, -160.0),
        20.0,
    );
    note("across the rough ground off the track", &w, &mut lines);
    for l in &lines {
        eprintln!("{l}");
    }
    assert!(ok, "a walk did not get there");
}

#[test]
fn steps_and_a_staircase() {
    // the town has no stairs: steps of their own at the open spot, each from 3 m short
    let mut lines = Vec::new();
    let mut ok = true;
    for rise in [0.15, 0.3, 0.4, 0.45] {
        let mut g = game();
        let floor = spot(&g);
        add_box(
            &mut g,
            floor + Vec3::new(0.0, rise / 2.0, 3.0),
            Vec3::new(3.0, rise / 2.0, 2.0),
            Quat::IDENTITY,
        );
        let w = both_paces(
            &mut g,
            floor + Vec3::new(0.0, 0.0, -1.0),
            floor + Vec3::new(0.0, rise, 4.0),
            5.0,
        );
        if rise <= 0.4 {
            ok &= w.iter().all(|w| w.reached.is_some());
        }
        lines.push(format!(
            "FOOTING a step {rise} m high: walking {}; running {}",
            went(&w[0]),
            went(&w[1])
        ));
    }
    // eight steps of 0.18 m on treads of 0.28 m
    let mut g = game();
    let floor = spot(&g);
    for i in 0..8 {
        let h = 0.18 * (i + 1) as f32;
        add_box(
            &mut g,
            floor + Vec3::new(0.0, h / 2.0, 1.0 + 0.28 * i as f32 + 2.0),
            Vec3::new(1.5, h / 2.0, 2.0),
            Quat::IDENTITY,
        );
    }
    let w = both_paces(
        &mut g,
        floor + Vec3::new(0.0, 0.0, -2.0),
        floor + Vec3::new(0.0, 1.44, 4.6),
        6.0,
    );
    ok &= w
        .iter()
        .all(|w| w.reached.is_some() && w.end.y > floor.y + 1.4);
    lines.push(format!(
        "FOOTING up a staircase (8 steps of 0.18 m): walking {}; running {}",
        went(&w[0]),
        went(&w[1])
    ));
    for l in &lines {
        eprintln!("{l}");
    }
    assert!(ok, "a step or the staircase stopped you");
}

/// Stood on something at `at` (feet) for 3 s, still: how far the feet moved and how far they
/// sank.
fn stand(g: &mut Game, at: Vec3) -> (f32, f32) {
    put(g, at + Vec3::Y * 0.05, 0.0);
    for _ in 0..30 {
        g.step();
    }
    let a = feet(g);
    for _ in 0..180 {
        g.step();
    }
    let b = feet(g);
    ((b - a).with_y(0.0).length(), a.y - b.y)
}

/// Straight down onto whatever is under `x, z` from `from` m up: where it meets it.
fn top_at(g: &Game, x: f32, z: f32, from: f32) -> Vec3 {
    let ray = oxijolt::RayCast::new(
        oxijolt::RVec3::new(x, from, z),
        oxijolt::Vec3::new(0.0, -from - 2.0, 0.0),
    );
    let hit = g
        .world
        .cast_ray(&ray, &oxijolt::QueryFilter::new())
        .ok()
        .flatten()
        .expect("something under it");
    Vec3::new(x, from - (from + 2.0) * hit.fraction, z)
}

#[test]
fn a_car_roof_and_a_crate_hold_you() {
    let mut g = game();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let chassis = g.vehs[slot].built.chassis;
    // (parked asleep: woken and settled on its springs first)
    if let Ok(mut b) = g.world.body_mut(chassis) {
        b.activate();
    }
    for _ in 0..120 {
        g.step();
    }
    let (c, r) = pose(&g.world, chassis).expect("the sedan");
    let roof = top_at(&g, c.x, c.z, c.y + 4.0);
    let (moved, sank) = stand(&mut g, roof);
    let on_roof = feet(&g).y > roof.y - 0.1;
    // a step along it toward its nose, then still: still on it?
    let nose = r * Vec3::Z;
    let w = walk_to(&mut g, roof + nose * 0.6, false, 2.0);
    for _ in 0..120 {
        g.step();
    }
    let after = feet(&g);
    let still_on = after.y > roof.y - 0.25;
    eprintln!(
        "FOOTING on a sedan's roof ({:.2} m up), 3 s still: moved {moved:.3} m, sank {sank:.3} m, on it {on_roof}; 0.6 m along it {}, 2 s on: {:.2} m over the roof, on it {still_on}",
        roof.y - g.floor_at(c.x + 3.0, c.z, 2.0),
        went(&w),
        after.y - roof.y
    );
    // a crate at the open spot
    let floor = spot(&g);
    let i = g
        .objs
        .iter()
        .position(|o| o.alive && o.mat == "wood")
        .expect("a crate");
    let body = g.objs[i].body.expect("its body");
    if let Ok(mut b) = g.world.body_mut(body) {
        let _ = b.set_position_and_rotation(
            v3(floor + Vec3::new(0.0, 0.52, 3.0)),
            oxijolt::Quat::IDENTITY,
            oxijolt::Activation::Activate,
        );
        let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
    }
    put(&mut g, floor + Vec3::new(4.0, 0.05, 0.0), 0.0);
    for _ in 0..60 {
        g.step();
    }
    let (at, _) = pose(&g.world, body).expect("the crate");
    let top = top_at(&g, at.x, at.z, at.y + 2.0);
    let (cmoved, csank) = stand(&mut g, top);
    let on_crate = feet(&g).y > top.y - 0.1;
    let (at2, _) = pose(&g.world, body).expect("the crate");
    eprintln!(
        "FOOTING on a crate ({:.2} m up), 3 s still: moved {cmoved:.3} m, sank {csank:.3} m, on it {on_crate} (the crate moved {:.3} m)",
        top.y - floor.y,
        (at2 - at).length()
    );
    assert!(on_roof && on_crate && moved < 0.05 && cmoved < 0.05);
    assert!(matches!(g.players[0].mode, Mode::Walk));
}

#[test]
fn at_a_ledge_s_edge() {
    // a block 1.2 m high (the dock's height) with its north edge at the spot: stood still
    // with your middle `d` m past the edge, 2 s: still on it?
    let mut lines = Vec::new();
    let mut stayed = Vec::new();
    for d in [0.0f32, 0.1, 0.2, 0.25, 0.3] {
        let mut g = game();
        let floor = spot(&g);
        add_box(
            &mut g,
            floor + Vec3::new(0.0, 0.6, 3.0),
            Vec3::new(3.0, 0.6, 3.0),
            Quat::IDENTITY,
        );
        put(&mut g, floor + Vec3::new(0.0, 1.25, -d), 0.0);
        for _ in 0..120 {
            g.step();
        }
        let on = feet(&g).y > floor.y + 1.1;
        stayed.push((d, on));
        lines.push(format!("{d} m past: {}", if on { "on it" } else { "fell" }));
    }
    // walked toward the edge from 3 m back, W let go with your middle 1 m short of it
    let mut g = game();
    let floor = spot(&g);
    add_box(
        &mut g,
        floor + Vec3::new(0.0, 0.6, 3.0),
        Vec3::new(3.0, 0.6, 3.0),
        Quat::IDENTITY,
    );
    put(&mut g, floor + Vec3::new(0.0, 1.25, 3.0), 0.0);
    for _ in 0..20 {
        g.step();
    }
    let mut short = false;
    for _ in 0..240 {
        let z = feet(&g).z - floor.z;
        short |= z <= 1.0;
        g.players[0].input.f = if short { 0.0 } else { 1.0 };
        g.step();
    }
    let f = feet(&g);
    let walked_on = f.y > floor.y + 1.1;
    eprintln!(
        "FOOTING at a ledge's edge 1.2 m up, still 2 s with your middle past it: {}; walked at it and W let go 1 m short: stopped {:.2} m short of it, {}",
        lines.join(", "),
        f.z - floor.z,
        if walked_on { "on it" } else { "fell" }
    );
    assert!(
        walked_on && stayed.iter().filter(|s| s.0 <= 0.1).all(|s| s.1),
        "fell from on it"
    );
}

#[test]
fn on_top_of_the_rocks() {
    // every rock of the outskirts (D-54): set down on its highest point, 3 s still; and
    // stepped onto from 2 m off, walking at it
    let mut g = game();
    let tops: Vec<Vec3> = g
        .city
        .parts
        .iter()
        .filter_map(|p| match p {
            crate::city::Part::Surface { v, s, .. } if s == "rock" => v
                .iter()
                .map(|p| Vec3::from(*p))
                .reduce(|a, b| if b.y > a.y { b } else { a }),
            _ => None,
        })
        .collect();
    let (mut stood, mut low, mut low_stood, mut walked_on) = (0, 0, 0, 0);
    let mut heights = Vec::new();
    for top in &tops {
        let ground = g.floor_at(top.x + 3.0, top.z, top.y + 1.0);
        let up = top.y - ground;
        put(&mut g, *top + Vec3::Y * 0.1, 0.0);
        for _ in 0..180 {
            g.step();
        }
        let on = feet(&g).y > top.y - 0.25;
        stood += on as usize;
        if up < 0.5 {
            low += 1;
            low_stood += on as usize;
        }
        heights.push(up);
        // from 2 m west of it, W held at its top for 2 s
        let from = Vec3::new(top.x - 2.0, 0.0, top.z);
        let at = from.with_y(g.floor_at(from.x, from.z, top.y + 1.0) + 0.05);
        put(&mut g, at, (-(top.x - at.x)).atan2(-(top.z - at.z)));
        for _ in 0..10 {
            g.step();
        }
        let w = walk_to(&mut g, *top, false, 2.0);
        walked_on += (w.end.y > top.y - 0.35) as usize;
    }
    let most = heights.iter().copied().fold(0.0f32, f32::max);
    eprintln!(
        "FOOTING the rocks: {} of them (the highest {most:.2} m), set down on top and still 3 s: on it {stood}; of the {low} under 0.5 m, {low_stood}; walked onto from 2 m off, on top after 2 s: {walked_on}",
        tops.len()
    );
    assert!(tops.len() >= 40);
}
