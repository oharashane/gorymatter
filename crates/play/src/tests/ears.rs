//! Zombies find you by what they hear and see (D-179): no telepathy. The scenes are on the far floor
//! (`tests::smart::quiet`: the town's horde taken away, its spider told to stand), in moonlight alone
//! unless the sun is up; the player is driven by their keys.
//!
//!     cargo test -p play --release ears -- --nocapture

use super::*;
use crate::spider::tests::AT;
use crate::tests::smart::{block, feet, pelvis, put, quiet, zombie};
use std::f32::consts::PI;

const WALK: &str = "walk-16_15-kerb";

/// Player 0's keys: going along `way` (along the ground; zero stands), running or sneaking.
fn keys(g: &mut Game, way: Vec3, run: bool, sneak: bool) {
    let p = &mut g.players[0];
    if way.length() < 1e-3 {
        p.input.f = 0.0;
    } else {
        // (the page's forward is (-sin yaw, 0, -cos yaw))
        p.input.yaw = (-way.x).atan2(-way.z);
        p.input.f = 1.0;
    }
    p.input.s = 0.0;
    p.input.run = run;
    p.input.sneak = sneak;
}

/// What zombie `z` made of the scene: saw someone, heard (and what), felt, the nearest its middle
/// came to the player, how far it went.
#[derive(Debug, Default)]
struct Made {
    saw: u32,
    heard: Vec<&'static str>,
    felt: u32,
    nearest: f32,
    went: f32,
}

fn made(g: &Game, z: usize, nearest: f32, from: Vec3) -> Made {
    let key = g.zombies[z].body.parts[h::PELVIS];
    let at = pelvis(g, z);
    Made {
        saw: g.zombies[z].eyes.saw,
        heard: g
            .ears
            .log
            .iter()
            .filter(|l| l.1 == key)
            .map(|l| l.2)
            .collect(),
        felt: g.zombies[z].eyes.felt,
        nearest,
        went: (at - from).with_y(0.0).length(),
    }
}

/// Steps `secs`, the player's keys set by `drive` each tick (from the tick's second), the nearest
/// zombie `z` came to them kept.
fn run_for(g: &mut Game, z: usize, secs: f32, mut drive: impl FnMut(&mut Game, f32)) -> f32 {
    let mut nearest = f32::MAX;
    for i in 0..(secs / DT) as u32 {
        drive(g, i as f32 * DT);
        g.step();
        if let (a, Some(b)) = (pelvis(g, z), feet(g)) {
            nearest = nearest.min((a - b).with_y(0.0).length());
        }
    }
    nearest
}

// ---------------------------------------------------------------- the page and the server agree

/// Every sound the page's `SOUNDS` has is in `loud.rs`, by its name or as a variant of it (the
/// table is made again by `train/runs/ears/loud.js` when a page sound changes).
#[test]
fn every_page_sound_has_a_loudness() {
    let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).unwrap();
    let from = page.find("const SOUNDS = {").expect("the page's SOUNDS");
    let body = &page[from..];
    let end = body.find("\n};").expect("its end");
    let mut missing = Vec::new();
    let mut n = 0;
    for line in body[..end].lines().skip(1) {
        let t = line.strip_prefix("  ").unwrap_or("");
        if t.starts_with(' ') || t.starts_with("//") {
            continue;
        }
        let Some((name, _)) = t.split_once(": ") else {
            continue;
        };
        let name = name.trim_matches('\'');
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            continue;
        }
        n += 1;
        let pre = format!("{name}:");
        if crate::hear::loud(name).is_none()
            && !crate::loud::LOUD.iter().any(|l| l.0.starts_with(&pre))
        {
            missing.push(name.to_string());
        }
    }
    eprintln!(
        "SOUNDS: {n} on the page, {} without a loudness: {missing:?}",
        missing.len()
    );
    assert!(n > 100, "{n}");
    assert!(missing.is_empty(), "{missing:?}");
    // the yardstick
    let pistol = crate::hear::reach_of_level(crate::hear::loud("shot:pistol").unwrap().0, 4.0, 1.2);
    assert!((pistol - crate::hear::PISTOL).abs() < 0.01, "{pistol}");
}

/// The page's footsteps grow with the pace as the zombies hear them (`hear::STEP_LOUD`).
#[test]
fn the_page_steps_as_loud_as_the_zombies_hear_them() {
    let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).unwrap();
    let line = page
        .lines()
        .find(|l| l.starts_with("const STEP_LOUD = "))
        .expect("the page's STEP_LOUD");
    let nums: Vec<f32> = line
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect();
    let want: Vec<f32> = crate::hear::STEP_LOUD
        .iter()
        .flat_map(|&(v, k)| [v, k])
        .collect();
    assert_eq!(nums, want);
    // a sneak is under the threshold; a walk, a run and a sprint heard farther each
    let r = |v: f32| crate::hear::step_reach(v, false);
    eprintln!(
        "STEPS: sneak {:.1} m, walk {:.1}, run {:.1}, sprint (12 m/s) {:.1}; on the sidewalk {:.1}, {:.1}, {:.1}, {:.1}",
        r(SNEAK_PACE),
        r(4.5),
        r(8.0),
        r(12.0),
        crate::hear::step_reach(SNEAK_PACE, true),
        crate::hear::step_reach(4.5, true),
        crate::hear::step_reach(8.0, true),
        crate::hear::step_reach(12.0, true)
    );
    assert_eq!(r(SNEAK_PACE), 0.0);
    assert_eq!(crate::hear::step_reach(SNEAK_PACE, true), 0.0);
    assert!(r(4.5) > 0.0 && r(4.5) < r(8.0) && r(8.0) < r(12.0));
}

/// The table of what is heard how far, for the record (`--nocapture`).
#[test]
#[ignore = "a list: cargo test -p play --release ears_reaches -- --ignored --nocapture"]
fn ears_reaches() {
    for (k, l, r, f) in crate::loud::LOUD {
        eprintln!(
            "REACH {k}: {:.1} m (loudness {l}, ref {r}, rolloff {f})",
            crate::hear::reach_of_level(*l, *r, *f)
        );
    }
}

// ---------------------------------------------------------------- the scenes

/// A zombie with a building between it and a player walking up and down 30 m off does not come for
/// them (nor hear their steps); before D-179 it came.
#[test]
fn ears_a_zombie_behind_a_building_does_not_come_for_a_quiet_player() {
    for telepathy in [false, true] {
        let mut g = quiet();
        g.smart_tune.telepathy = telepathy;
        // (a block 20 m wide and 8 m tall between, its near face 8 m from the zombie)
        block(
            &mut g,
            AT + Vec3::new(0.0, 4.0, 15.0),
            Vec3::new(10.0, 4.0, 3.0),
        );
        let z = zombie(&mut g, AT, 0.0, WALK);
        let from = AT;
        put(&mut g, AT + Vec3::new(-6.0, 0.0, 30.0));
        let nearest = run_for(&mut g, z, 30.0, |g, t| {
            // (walking across behind the building and back, 12 m each way)
            let way = if (t / 2.67) as u32 % 2 == 0 {
                Vec3::X
            } else {
                -Vec3::X
            };
            keys(g, if t < 1.0 { Vec3::ZERO } else { way }, false, false);
        });
        let m = made(&g, z, nearest, from);
        eprintln!("BEHIND telepathy={telepathy}: {m:?}");
        if telepathy {
            assert!(m.went > 5.0, "the game before came for them: {m:?}");
        } else {
            assert_eq!(m.saw, 0, "{m:?}");
            assert!(m.heard.is_empty(), "{m:?}");
            assert!(m.went < 2.0, "{m:?}");
        }
    }
}

/// A player running past 12 m behind a zombie facing away is heard, and seen when it turns; walking
/// the same way, nothing.
#[test]
fn ears_a_running_player_draws_a_zombie_that_a_walk_does_not() {
    for run in [false, true] {
        let mut g = quiet();
        let z = zombie(&mut g, AT, 0.0, WALK);
        let from = AT;
        let start = AT + Vec3::new(-25.0, 0.0, -12.0);
        put(&mut g, start);
        let pace = if run { 8.0 } else { 4.5 };
        let nearest = run_for(&mut g, z, 20.0, |g, t| {
            // (along x at z -12, 50 m, then standing)
            let x = feet(g).map_or(0.0, |f| f.x - AT.x);
            let go = t >= 1.0 && x < 25.0;
            keys(g, if go { Vec3::X } else { Vec3::ZERO }, run, false);
        });
        let m = made(&g, z, nearest, from);
        eprintln!(
            "PAST {}: {m:?}; steps heard of theirs {}",
            if run { "running" } else { "walking" },
            g.ears.steps.len()
        );
        let _ = pace;
        if run {
            assert!(m.heard.contains(&"step"), "{m:?}");
            assert!(m.saw > 0, "{m:?}");
            assert!(m.went > 3.0, "{m:?}");
        } else {
            assert!(m.heard.is_empty() && m.saw == 0 && m.felt == 0, "{m:?}");
            assert!(m.went < 2.0, "{m:?}");
        }
    }
}

/// A sneak (C) 4 m behind a zombie facing away, from 5 m to one side of it to 5 m to the other,
/// goes unnoticed; a walk the same way is heard.
#[test]
fn ears_a_sneak_past_a_zombie_facing_away_goes_unnoticed() {
    for sneak in [true, false] {
        let mut g = quiet();
        let z = zombie(&mut g, AT, 0.0, WALK);
        let from = AT;
        put(&mut g, AT + Vec3::new(-5.0, 0.0, -4.0));
        let nearest = run_for(&mut g, z, 10.0, |g, t| {
            let x = feet(g).map_or(0.0, |f| f.x - AT.x);
            let go = t >= 1.0 && x < 5.0;
            keys(g, if go { Vec3::X } else { Vec3::ZERO }, false, sneak);
        });
        let m = made(&g, z, nearest, from);
        eprintln!("SNEAK {sneak}: {m:?}");
        if sneak {
            assert!(m.heard.is_empty() && m.saw == 0 && m.felt == 0, "{m:?}");
            assert!(m.went < 2.0, "{m:?}");
        } else {
            assert!(m.heard.contains(&"step"), "{m:?}");
        }
    }
}

/// A car's door opened and slammed 25 m from a zombie facing away: the opening is too quiet, the
/// slam draws it to the car.
#[test]
fn ears_a_car_door_slam_draws_a_zombie() {
    let mut g = quiet();
    let car = AT + Vec3::new(0.0, 0.0, -25.0);
    let slot = crate::tests::smart::sedan_at(&mut g, car, 0.0);
    let z = zombie(&mut g, AT, 0.0, WALK);
    let from = AT;
    put(&mut g, AT + Vec3::new(-150.0, 0.0, 0.0));
    for _ in 0..60 {
        g.step();
    }
    let door = g.seat_door(slot, None).expect("the driver's door");
    // (what it heard of the car set down left behind)
    g.ears.log.clear();
    assert!(g.open_door(slot, door, None), "it opened");
    for _ in 0..90 {
        g.step();
    }
    let opened = made(&g, z, 0.0, from);
    let t0 = g.tick;
    g.close_door_at(slot, door, t0);
    let mut shut_at = None;
    let mut nearest = f32::MAX;
    for _ in 0..(20.0 / DT) as u32 {
        g.step();
        if shut_at.is_none() && g.door_shut(slot, door) {
            shut_at = Some(g.tick);
        }
        nearest = nearest.min((pelvis(&g, z) - car).with_y(0.0).length());
    }
    let m = made(&g, z, nearest, from);
    eprintln!(
        "DOOR: opened {opened:?}; shut at {:?} s; then {m:?}, its nearest to the car {nearest:.2} m",
        shut_at.map(|t| (t - t0) as f32 * DT)
    );
    assert!(opened.heard.is_empty(), "{opened:?}");
    assert!(shut_at.is_some());
    assert!(m.heard.contains(&"door"), "{m:?}");
    assert!(nearest < 15.0, "{m:?}");
}

/// A pistol shot draws the zombies about, facing away, 50 to 100 m off.
#[test]
fn ears_a_gunshot_draws_the_zombies_around() {
    let mut g = quiet();
    put(&mut g, AT);
    g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Pistol));
    g.players[0].slot = 1;
    let mut zs = Vec::new();
    for (i, r) in [50.0f32, 65.0, 80.0, 95.0, 100.0, 70.0].iter().enumerate() {
        let a = i as f32 * PI / 3.0;
        let at = AT + Vec3::new(a.sin(), 0.0, a.cos()) * *r;
        // (facing away from the player)
        zs.push((zombie(&mut g, at, a, WALK), at));
    }
    for _ in 0..60 {
        g.step();
    }
    crate::guns::tests::shoot_at(&mut g, AT + Vec3::new(0.0, 30.0, -10.0));
    for _ in 0..(20.0 / DT) as u32 {
        g.step();
    }
    let me = feet(&g).unwrap_or(AT);
    let mut drawn = 0;
    for &(z, at) in &zs {
        let m = made(&g, z, 0.0, at);
        let nearer = (at - me).with_y(0.0).length() - (pelvis(&g, z) - me).with_y(0.0).length();
        eprintln!("SHOT: {m:?}, {nearer:.1} m nearer");
        if m.heard.contains(&"pistol") && nearer > 5.0 {
            drawn += 1;
        }
    }
    assert_eq!(drawn, zs.len());
}

/// A player standing still 45 m ahead of a zombie in moonlight is not seen; under the sun, or 20 m
/// off in moonlight, they are.
#[test]
fn ears_the_dark_lowers_sight() {
    for (sun, d) in [(false, 45.0), (true, 45.0), (false, 20.0)] {
        let mut g = quiet();
        if sun {
            assert!(g.sun.is_some(), "the sun switch");
            g.flip_sun(0);
        }
        let z = zombie(&mut g, AT, 0.0, WALK);
        put(&mut g, AT + Vec3::new(0.0, 0.0, d));
        let nearest = run_for(&mut g, z, 8.0, |_, _| {});
        let m = made(&g, z, nearest, AT);
        eprintln!(
            "DARK sun={sun} {d} m: {m:?}, light there {:.3}",
            g.den.light.at(AT + Vec3::Z * d)
        );
        if sun || d < 30.0 {
            assert!(m.saw > 0 && m.went > 3.0, "{m:?}");
        } else {
            assert!(m.saw == 0 && m.went < 2.0, "{m:?}");
        }
    }
}

// ---------------------------------------------------------------- the town, measured

/// What a run in the town did: zombies made, heard a sound (and of what), saw someone, came within
/// 30 m of a player; the step's time (ms, mean and 99th centile), what looking and hearing took a
/// tick on their thread's CPU (µs, mean and most) and the looks' rays a tick.
#[derive(Debug, Default)]
struct Run {
    made: usize,
    heard: usize,
    heard_shot: usize,
    heard_voice: usize,
    saw: usize,
    came: usize,
    first_heard_far: Vec<f32>,
    step_mean: f64,
    step_p99: f64,
    look_mean: f64,
    look_most: f64,
    rays: f64,
    hear_mean: f64,
    hear_most: f64,
}

/// The town of `seed` with a horde of `horde` (risen as the game raises them), `players` players
/// about where players start, walking round in circles (or standing), the first firing the pistol
/// once at `shot` s (none: never); `secs` s.
fn town_run(
    seed: u32,
    tune: crate::smart::Tune,
    horde: usize,
    players: usize,
    walk: bool,
    shot: Option<f32>,
    secs: f32,
) -> Run {
    let mut g = Game::new(seed, &repo_root()).expect("a game");
    for _ in 0..players {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.to_the_street(0);
    let start = feet(&g).expect("the player stands");
    for k in 1..players {
        let a = k as f32 * 2.0 * PI / players as f32;
        let at = start + Vec3::new(a.sin(), 0.0, a.cos()) * 20.0;
        if let Some(c) = g.players[k].character {
            let floor = g.floor_at(at.x, at.z, 5.0);
            let _ = g
                .world
                .character_mut(c)
                .unwrap()
                .set_position(v3(at.with_y(floor + 0.05)));
        }
    }
    g.smart_tune = tune;
    g.settings.v.0[settings::K::Horde as usize] = horde as f32;
    g.horde = horde;
    g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Pistol));
    g.players[0].slot = 1;
    let mut r = Run::default();
    let mut made: HashSet<BodyId> = HashSet::new();
    let mut saw: HashSet<BodyId> = HashSet::new();
    let mut came: HashSet<BodyId> = HashSet::new();
    let mut times = Vec::new();
    crate::eyes::cost_taken();
    crate::hear::cost_taken();
    let mut fired = false;
    let mut rays = 0u64;
    for t in 0..(secs / DT) as u64 {
        let s = t as f32 * DT;
        for k in 0..players {
            let p = &mut g.players[k];
            p.input.f = if walk { 1.0 } else { 0.0 };
            p.input.yaw = s * 0.25 + k as f32;
        }
        let t0 = Instant::now();
        if shot.is_some_and(|at| s >= at) && !fired && g.players[0].mode == Mode::Walk {
            fired = true;
            let up = feet(&g).unwrap_or(start) + Vec3::new(0.0, 30.0, -10.0);
            crate::guns::tests::shoot_at(&mut g, up);
            g.players[0].input.aim = false;
        } else {
            g.step();
        }
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
        g.events.clear();
        let people: Vec<Vec3> = (0..players).filter_map(|k| g.target_at(k)).collect();
        for z in &g.zombies {
            let key = z.body.parts[h::PELVIS];
            made.insert(key);
            if z.eyes.on.is_some() {
                saw.insert(key);
            }
            let at = pose(&g.world, key).map_or(Vec3::ZERO, |p| p.0);
            if people.iter().any(|p| (*p - at).with_y(0.0).length() < 30.0) {
                came.insert(key);
            }
        }
        if t % 60 == 59 {
            rays += crate::eyes::cost_taken_peek();
        }
    }
    let log = &g.ears.log;
    let who: HashSet<BodyId> = log.iter().filter(|l| l.2 != "seen").map(|l| l.1).collect();
    r.heard = who.len();
    r.heard_shot = log
        .iter()
        .filter(|l| l.2 == "pistol")
        .map(|l| l.1)
        .collect::<HashSet<_>>()
        .len();
    r.heard_voice = log
        .iter()
        .filter(|l| l.2 == "voice")
        .map(|l| l.1)
        .collect::<HashSet<_>>()
        .len();
    let mut firsts: Vec<f32> = who
        .iter()
        .filter_map(|w| log.iter().find(|l| l.1 == *w && l.2 != "seen").map(|l| l.4))
        .collect();
    firsts.sort_by(|a, b| b.total_cmp(a));
    r.first_heard_far = firsts.into_iter().take(8).collect();
    r.made = made.len();
    r.saw = saw.len();
    r.came = came.len();
    let n = times.len().max(1) as f64;
    r.step_mean = times.iter().sum::<f64>() / n;
    let mut sorted = times.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    r.step_p99 = sorted[((sorted.len() as f64 * 0.99) as usize).min(sorted.len() - 1)];
    let (most, mean, left) = crate::eyes::cost_taken();
    (r.look_most, r.look_mean) = (most, mean);
    r.rays = (rays + left) as f64 / n;
    (r.hear_most, r.hear_mean) = crate::hear::cost_taken();
    r
}

/// What sight and hearing cost a tick with the full horde (24) and four players walking about where
/// players start, the first firing the pistol at 60 s; 120 s, seed 1987 (`EARS_SEEDS`). Before
/// (D-179's telepathy knob on) and after, side by side.
#[test]
#[ignore = "a measure: cargo test -p play --release ears_cost -- --ignored --nocapture --test-threads=1"]
fn ears_cost() {
    let seeds: Vec<u32> = crate::tests::smart::list("EARS_SEEDS", "1987");
    for seed in seeds {
        for telepathy in [true, false] {
            let mut tune = crate::smart::Tune::default();
            tune.telepathy = telepathy;
            let r = town_run(seed, tune, 24, 4, true, Some(60.0), 120.0);
            eprintln!(
                "COST seed {seed} {}: made {} heard {} saw {} came {}; step {:.2} ms mean, {:.2} p99; look {:.1} µs mean, {:.0} most, {:.2} rays a tick; hear {:.1} µs mean, {:.0} most",
                if telepathy { "before" } else { "after" },
                r.made,
                r.heard,
                r.saw,
                r.came,
                r.step_mean,
                r.step_p99,
                r.look_mean,
                r.look_most,
                r.rays,
                r.hear_mean,
                r.hear_most
            );
        }
    }
}

/// One pistol shot in the town (seed 1987, `EARS_SEEDS`; its horde of 24 risen over the first
/// minute, one player standing where players start): how many zombies hear anything, the shot, a
/// zombie's voice, and how far off the farthest first heard, with the voices of zombies after
/// something drawing others and without (D-179's `groans`); 120 s, the shot at 60.
#[test]
#[ignore = "a measure: cargo test -p play --release ears_groans -- --ignored --nocapture --test-threads=1"]
fn ears_groans() {
    let seeds: Vec<u32> = crate::tests::smart::list("EARS_SEEDS", "1987");
    for seed in seeds {
        for groans in [false, true] {
            let mut tune = crate::smart::Tune::default();
            tune.groans = groans;
            let r = town_run(seed, tune, 24, 1, false, Some(60.0), 120.0);
            eprintln!(
                "GROANS seed {seed} {}: made {} heard anything {} (the shot {}, a groan or snarl {}), farthest first heard {:?} m; saw {} came within 30 m {}",
                if groans { "on" } else { "off" },
                r.made,
                r.heard,
                r.heard_shot,
                r.heard_voice,
                r.first_heard_far
                    .iter()
                    .map(|d| (d * 10.0).round() / 10.0)
                    .collect::<Vec<_>>(),
                r.saw,
                r.came
            );
        }
    }
}

/// Zombies that fall and stay down (D-179's finding: a riser wandering off as the nearest to the
/// player fell and lay 60 s): the town of `EARS_SEEDS` (1987) with its horde of 24 risen as the
/// game raises them and four players standing about where players start (each one's nearest
/// zombie wanders, D-168), `EARS_SECS` (180) s. Every fall: wandering or not, got up (and in how
/// long), or down 30 s and more; how each lay 3 s after it fell (its chest's front down: on its
/// front; up: on its back; else its side).
#[test]
#[ignore = "a measure: cargo test -p play --release ears_falls -- --ignored --nocapture --test-threads=1"]
fn ears_falls() {
    let seeds: Vec<u32> = crate::tests::smart::list("EARS_SEEDS", "1987");
    let secs: f32 = crate::tests::smart::list("EARS_SECS", "180")[0];
    for seed in seeds {
        let mut g = Game::new(seed, &repo_root()).expect("a game");
        for _ in 0..4 {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.to_the_street(0);
        let start = feet(&g).expect("the player stands");
        for k in 1..4 {
            let a = k as f32 * 2.0 * PI / 4.0;
            let at = start + Vec3::new(a.sin(), 0.0, a.cos()) * 20.0;
            if let Some(c) = g.players[k].character {
                let floor = g.floor_at(at.x, at.z, 5.0);
                let _ = g
                    .world
                    .character_mut(c)
                    .unwrap()
                    .set_position(v3(at.with_y(floor + 0.05)));
            }
        }
        g.settings.v.0[settings::K::Horde as usize] = 24.0;
        g.horde = 24;
        // (each fall: the zombie, when, wandering, how it lay 3 s on, when it was up again)
        struct Fall {
            key: BodyId,
            at: u64,
            wanders: bool,
            lay: Option<&'static str>,
            up: Option<u64>,
        }
        let mut falls: Vec<Fall> = Vec::new();
        let mut was: HashMap<BodyId, bool> = HashMap::new();
        let n = (secs / DT) as u64;
        for t in 0..n {
            g.step();
            g.events.clear();
            // (the players kept where they stand)
            for z in &g.zombies {
                let Some(b) = z.brain.as_ref() else { continue };
                if b.want == Gait::Crawl {
                    continue;
                }
                let key = z.body.parts[h::PELVIS];
                let on_feet = b.now == brain::Now::Skill;
                let before = was.insert(key, on_feet).unwrap_or(true);
                if before && !on_feet {
                    falls.push(Fall {
                        key,
                        at: t,
                        wanders: z.nap.wanders,
                        lay: None,
                        up: None,
                    });
                }
                if let Some(f) = falls
                    .iter_mut()
                    .rev()
                    .find(|f| f.key == key && f.up.is_none())
                {
                    if on_feet && !before {
                        f.up = Some(t);
                    } else if f.lay.is_none() && t >= f.at + (3.0 / DT) as u64 {
                        let st = State::read(&g.world, &z.body);
                        let y = (st.rot[h::CHEST] * Vec3::Z).y;
                        f.lay = Some(if y < -0.5 {
                            "front"
                        } else if y > 0.5 {
                            "back"
                        } else {
                            "side"
                        });
                    }
                }
            }
        }
        let long = (30.0 / DT) as u64;
        let ended = |f: &Fall| f.at + long <= n;
        let count = |pred: &dyn Fn(&Fall) -> bool| falls.iter().filter(|f| pred(f)).count();
        let up = count(&|f| f.up.is_some_and(|u| u < f.at + long));
        let stayed = count(&|f| ended(f) && f.up.is_none_or(|u| u >= f.at + long));
        let late = count(&|f| !ended(f) && f.up.is_none());
        let mut ups: Vec<f32> = falls
            .iter()
            .filter_map(|f| f.up.map(|u| (u - f.at) as f32 * DT))
            .collect();
        ups.sort_by(|a, b| a.total_cmp(b));
        let lay = |which: &str, stayed: bool| {
            count(&|f| {
                f.lay == Some(which)
                    && (!stayed || (ended(f) && f.up.is_none_or(|u| u >= f.at + long)))
            })
        };
        eprintln!(
            "FALLS seed {seed}, {secs} s: {} falls ({} by a wanderer) by {} zombies; up within 30 s {up} (median {:.1} s), down 30 s or more {stayed} ({} of them wanderers'), down at the end within 30 s of falling {late}; lay 3 s on: front {} back {} side {}; of those down 30 s and more: front {} back {} side {}",
            falls.len(),
            count(&|f| f.wanders),
            falls.iter().map(|f| f.key).collect::<HashSet<_>>().len(),
            ups.get(ups.len() / 2).copied().unwrap_or(0.0),
            count(&|f| f.wanders && ended(f) && f.up.is_none_or(|u| u >= f.at + long)),
            lay("front", false),
            lay("back", false),
            lay("side", false),
            lay("front", true),
            lay("back", true),
            lay("side", true),
        );
    }
}
