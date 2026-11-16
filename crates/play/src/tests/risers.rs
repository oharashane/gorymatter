//! Risers hearing and two spiders, measured (D-107): how many risen zombies come to a shot, an
//! idling engine and a crash away from the player, before and after; whether the town's two
//! spiders start in their own dark alleys and come at a player from two sides; what it costs.
//!
//!     cargo test -p play --release risers2_ -- --ignored --nocapture

use super::*;
use crate::tests::prowl::{places_near, town, warm};
use crate::tests::smart::{feet, list, pelvis, pool, put, zombie};

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

/// The distance from `p` to the segment `a`–`b` along the ground.
fn off_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (p, a, b) = (p.with_y(0.0), a.with_y(0.0), b.with_y(0.0));
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + d * t).distance(p)
}

/// The town (`seed`) with its horde taken away and two spiders made as the game makes them.
fn two_spiders(seed: u32) -> Game {
    let mut g = town(seed, crate::prowl::Tune::default(), false);
    g.make_n_spiders(2);
    g
}

/// Where each spider starts: its place, which alley it is in (within 3 m of its middle line),
/// how lit it is, and the two's distance apart.
fn starts(g: &mut Game) -> (Vec<(Vec3, Option<usize>, f32)>, f32) {
    let mut out = Vec::new();
    for i in 0..g.spiders.len() {
        let p = g.spiders[i].spider.torso_state(&g.world).0;
        let alley = g
            .city
            .alleys
            .iter()
            .position(|a| off_segment(p, a.ends[0], a.ends[1]) < 3.0);
        let lit = g.den.light.at(p);
        out.push((p, alley, lit));
    }
    let apart = if out.len() == 2 {
        (out[0].0 - out[1].0).with_y(0.0).length()
    } else {
        0.0
    };
    (out, apart)
}

#[test]
fn two_spiders_start_in_dark_alleys_of_their_own() {
    for seed in [1987, 7] {
        let mut g = two_spiders(seed);
        let (s, apart) = starts(&mut g);
        eprintln!("SPIDERS seed {seed}: {s:?}, {apart:.1} m apart");
        assert_eq!(s.len(), 2);
        assert!(s.iter().all(|x| x.1.is_some() && x.2 < dark::DARK), "{s:?}");
        assert_ne!(s[0].1, s[1].1);
        assert!(apart >= 60.0, "{apart}");
    }
}

/// Where the two spiders start in the towns of several seeds (`RISERS_SEEDS`), and where a player
/// could stand within reach of both (open ground within 45 m of each, every 4 m).
#[test]
#[ignore = "a look: cargo test --release risers2_spider_starts -- --ignored --nocapture"]
fn risers2_spider_starts() {
    let seeds: Vec<u32> = list("RISERS_SEEDS", "1987,7,2026,11,42,99");
    let out = pool(&seeds, |&seed| {
        let mut g = two_spiders(seed);
        let (s, apart) = starts(&mut g);
        let both = overlap(&mut g, 45.0).len();
        format!(
            "STARTS seed {seed}: {:?}, {apart:.1} m apart, {both} places within 45 m of both",
            s.iter()
                .map(|(p, a, l)| format!("({:.1}, {:.1}) alley {a:?} lit {l:.3}", p.x, p.z))
                .collect::<Vec<_>>()
        )
    });
    for o in out {
        eprintln!("{o}");
    }
}

/// Open ground a player could stand on within `r` m of both spiders' starts, every 4 m.
fn overlap(g: &mut Game, r: f32) -> Vec<Vec3> {
    if g.spiders.len() < 2 {
        return Vec::new();
    }
    let a = g.spiders[0].spider.torso_state(&g.world).0;
    let b = g.spiders[1].spider.torso_state(&g.world).0;
    let mid = (a + b) * 0.5;
    let half = r + 4.0;
    let refuge = g.refuge_rects();
    let mut out = Vec::new();
    let mut z = mid.z - half;
    while z <= mid.z + half {
        let mut x = mid.x - half;
        while x <= mid.x + half {
            let p = Vec3::new(x, 0.0, z);
            x += 4.0;
            if (p - a).with_y(0.0).length() > r || (p - b).with_y(0.0).length() > r {
                continue;
            }
            let (f, cost) = g.nav.cell_now(&g.world, p);
            let inside = refuge.iter().any(|q| {
                p.x > q[0].min(q[2])
                    && p.x < q[0].max(q[2])
                    && p.z > q[1].min(q[3])
                    && p.z < q[1].max(q[3])
            });
            let up = oxijolt::RayCast::new(
                RVec3::new(p.x, f + 0.5, p.z),
                oxijolt::Vec3::new(0.0, 30.0, 0.0),
            );
            let roofed = matches!(g.world.cast_ray(&up, &QueryFilter::new()), Ok(Some(_)));
            if cost != 0 && cost <= crate::smart::OPEN && f < 0.3 && !inside && !roofed {
                out.push(p.with_y(f));
            }
        }
        z += 4.0;
    }
    out
}

// ---------------------------------------------------------------- risers hearing

/// The D-107 knobs by name: "before" (risen zombies deaf, D-105) or "after".
fn tune_of(name: &str) -> crate::smart::Tune {
    let mut t = crate::smart::Tune::default();
    t.risers = name != "before";
    // ("before" is D-105's game: each zombie after the nearest player within its reach, a riser
    // within 300 m, seen or not; D-179 took that away)
    t.telepathy = name == "before";
    t
}

/// A sound for the risers to hear at `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sound {
    /// A rifle shot, as the rifle's own "shot" event.
    Shot,
    /// A sedan started and left running there, its driver gone back.
    Idle,
    /// A crash: the crunch a sedan into a wall at 40 km/h sent (1.79 m, D-105).
    Crash,
}

/// What one riser did.
#[derive(Clone, Copy, Debug, Default)]
struct Came {
    heard: Option<f32>,
    /// Within 10 m of the sound's place (s after it); within the player's aggro (it hunts them).
    came: Option<f32>,
    hunted: Option<f32>,
    falls: u32,
    died: bool,
}

/// Open ground about `from` at `radii` m every `step` degrees: a walk cell clear of walls, its
/// floor low, more than 90 m and less than 280 m from `away` (beyond a zombie's aggro of a
/// player there, within a riser's hunt).
fn ground_about(g: &mut Game, from: Vec3, radii: &[f32], step: f32, away: Vec3) -> Vec<Vec3> {
    let mut out = Vec::new();
    for &r in radii {
        let mut a = 0.0f32;
        while a < 360.0 {
            let p = from + Vec3::new(a.to_radians().cos(), 0.0, a.to_radians().sin()) * r;
            a += step;
            let d = (p - away).with_y(0.0).length();
            if !(90.0..280.0).contains(&d) {
                continue;
            }
            warm(g, p, 8.0);
            let (f, cost) = g.nav.cell_now(&g.world, p);
            let room = g
                .nav
                .room(&g.world, 0, crate::smart::cell_of(p))
                .unwrap_or(0);
            // (over the town's ground, where it has hills, D-186)
            let f_up = f - g.ground_at(p.x, p.z);
            if cost != 0 && cost <= crate::smart::OPEN && f_up < 0.3 && room >= 4 {
                out.push(p.with_y(f));
            }
        }
    }
    out
}

/// The places of the sounds (seed `seed`): open ground 150 m from the player's start with room
/// for a car, the first `most` round.
fn sound_places(seed: u32, most: usize) -> Vec<Vec3> {
    let mut g = town(seed, crate::prowl::Tune::default(), false);
    let start = feet(&g).unwrap();
    let mut out = Vec::new();
    for k in 0..12 {
        let a = (k as f32 * 30.0).to_radians();
        let p = start + Vec3::new(a.cos(), 0.0, a.sin()) * 150.0;
        warm(&mut g, p, 16.0);
        let (f, cost) = g.nav.cell_now(&g.world, p);
        let room = g
            .nav
            .room(&g.world, 0, crate::smart::cell_of(p))
            .unwrap_or(0);
        // (over the town's ground, where it has hills, D-186)
        let f_up = f - g.ground_at(p.x, p.z);
        if cost == crate::smart::OPEN && f_up < 0.3 && room >= crate::smart::ROOM_MOST {
            out.push(p.with_y(f));
            if out.len() >= most {
                break;
            }
        }
    }
    out
}

/// A risen zombie (smart or not) at `place` in the town (`seed`, its horde taken away), the player
/// at the start; at 3 s `sound` at `at`; `secs` s.
fn riser_and_sound(
    seed: u32,
    tune: crate::smart::Tune,
    at: Vec3,
    place: Vec3,
    smart: bool,
    sound: Sound,
    secs: f32,
) -> Came {
    let mut g = town(seed, crate::prowl::Tune::default(), false);
    g.smart_tune = tune;
    let you = feet(&g).unwrap();
    let slot = (sound == Sound::Idle).then(|| crate::tests::smart::sedan_at(&mut g, at, 0.0));
    // (the car set down and settled first: its landing is a knock a zombie near hears)
    for _ in 0..120 {
        g.step();
    }
    let z = zombie(&mut g, place, 0.0, "walk-16_15-kerb");
    g.zombies[z].hunts = true;
    // (standing until the sound, as it stood hunting the player before D-179: since then it is the
    // zombie nearest them and wandered off, and on its new way fell where it did not get up)
    g.sleep.zombies_off = std::env::var("RISER_WANDER").is_err();
    if smart {
        g.zombies[z].wits = crate::smart::Wits::smart();
    }
    let aggro = g.settings.get(settings::K::Aggro);
    let fire = (3.0 / DT) as u64;
    let mut c = Came::default();
    for t in 0..(secs / DT) as u64 {
        if t == fire {
            match (sound, slot) {
                (Sound::Shot, _) => g.event("shot", at + Vec3::Y * 1.6, json!({"kind": "rifle"})),
                (Sound::Crash, _) => g.event("crunch", at + Vec3::Y * 0.35, json!({"m": 1.79})),
                (Sound::Idle, Some(slot)) => {
                    // (in, started, out again: the player is back at the start a tick later)
                    put(&mut g, at + Vec3::new(-2.5, 0.0, 0.0));
                    g.enter_running(0, slot).expect("in the car");
                    g.step();
                    g.quit_vehicle(0);
                }
                _ => {}
            }
        }
        g.step();
        if feet(&g).is_some_and(|p| p.distance(you) > 1.0) && g.players[0].mode == Mode::Walk {
            put(&mut g, you);
        }
        let s = (t as f32 - fire as f32) * DT;
        let Some(br) = g.zombies[z].brain.as_ref() else {
            c.died = true;
            break;
        };
        c.falls = br.falls;
        if c.heard.is_none() && g.zombies[z].wits.heard.is_some() {
            c.heard = Some(s);
        }
        let p = pelvis(&g, z);
        if c.came.is_none() && t >= fire && (p - at).with_y(0.0).length() < 10.0 {
            c.came = Some(s);
        }
        if c.hunted.is_none() && (p - you).with_y(0.0).length() < aggro {
            c.hunted = Some(s);
        }
        if std::env::var("RISER_LIE").is_ok() && t % 150 == 0 {
            let b = g.zombies[z].brain.as_ref();
            eprintln!(
                "RISER TRACE {s:.1} s: at {p:.1}, {:.1} m from the sound, heard {:?}, {:?} {:?}, ups {}",
                (p - at).with_y(0.0).length(),
                g.zombies[z].wits.heard.map(|h| h.at),
                b.map(|b| b.now),
                b.map(|b| b.want),
                b.map_or(0, |b| b.ups)
            );
        }
    }
    // (how it lies at the end, for D-179's finding: its chest's front down is on its front)
    if std::env::var("RISER_LIE").is_ok() {
        let st = State::read(&g.world, &g.zombies[z].body);
        let b = g.zombies[z].brain.as_ref();
        eprintln!(
            "RISER LIES: pelvis {:.2} m up, its chest's front {:.2} up, state {:?}, its last get-up from {:?}, falls {}, ups {}",
            st.pos[h::PELVIS].y,
            (st.rot[h::CHEST] * Vec3::Z).y,
            b.map(|b| b.now),
            b.and_then(|b| b.lay),
            b.map_or(0, |b| b.falls),
            b.map_or(0, |b| b.ups)
        );
    }
    c
}

/// Risen zombies 60 and 110 m from a rifle shot or a crash, and 25 m from a car left idling, the
/// sound 150 m from the player (each riser between 90 and 280 m from them: beyond its aggro of
/// them, within its hunt); every 60 degrees round, smart and dumb in turn; seeds 1987, 7 and 2026
/// (`RISERS_SEEDS`); before (deaf, D-105) and after; 90 s.
#[test]
#[ignore = "slow: cargo test --release risers2_hear -- --ignored --nocapture"]
fn risers2_hear() {
    let seeds: Vec<u32> = list("RISERS_SEEDS", "1987,7,2026");
    let secs: f32 = list("RISERS_SECS", "90")[0];
    let mut jobs = Vec::new();
    for &seed in &seeds {
        let Some(&at) = sound_places(seed, 1).first() else {
            eprintln!("HEAR seed {seed}: no place for the sound");
            continue;
        };
        let mut g = town(seed, crate::prowl::Tune::default(), false);
        let start = feet(&g).unwrap();
        for sound in [Sound::Shot, Sound::Idle, Sound::Crash] {
            let radii: &[f32] = if sound == Sound::Idle {
                &[25.0]
            } else {
                &[60.0, 110.0]
            };
            let places = ground_about(&mut g, at, radii, 60.0, start);
            eprintln!(
                "HEARPLACES seed {seed} {sound:?} at ({:.1}, {:.1}): {} places",
                at.x,
                at.z,
                places.len()
            );
            for (k, p) in places.into_iter().enumerate() {
                for name in ["before", "after"] {
                    jobs.push((name, seed, sound, at, p, k % 2 == 1));
                }
            }
        }
    }
    let out = pool(&jobs, |&(name, seed, sound, at, p, smart)| {
        let c = riser_and_sound(seed, tune_of(name), at, p, smart, sound, secs);
        eprintln!(
            "HEARRUN {name} seed {seed} {sound:?} smart {smart} at ({:.1}, {:.1}), {:.0} m from it: {c:?}",
            p.x,
            p.z,
            (p - at).with_y(0.0).length()
        );
        c
    });
    eprintln!(
        "HEAR: sound | | risers | heard it | came within 10 m of it (s, mean) | came within 80 m of the player | falls | died stuck"
    );
    for sound in [Sound::Shot, Sound::Idle, Sound::Crash] {
        for name in ["before", "after"] {
            for smart in [false, true] {
                let v: Vec<&Came> = jobs
                    .iter()
                    .zip(&out)
                    .filter(|(j, _)| j.0 == name && j.2 == sound && j.5 == smart)
                    .map(|(_, c)| c)
                    .collect();
                let came: Vec<f32> = v.iter().filter_map(|c| c.came).collect();
                eprintln!(
                    "HEAR: {sound:?} | {name}, {} | {} | {} | {} ({:.1}) | {} | {} | {}",
                    if smart { "smart" } else { "dumb" },
                    v.len(),
                    v.iter().filter(|c| c.heard.is_some()).count(),
                    came.len(),
                    mean(&came),
                    v.iter().filter(|c| c.hunted.is_some()).count(),
                    v.iter().map(|c| c.falls).sum::<u32>(),
                    v.iter().filter(|c| c.died).count(),
                );
            }
        }
    }
}

/// A riser beyond its aggro of the player, 45 m from a rifle shot, goes to the shot it hears; in
/// the game before (D-105's, deaf and hunting from 300 m with D-179's telepathy), it goes on at the
/// player.
#[test]
fn a_riser_goes_to_a_shot_it_hears() {
    let at = sound_places(1987, 1)[0];
    let mut g = town(1987, crate::prowl::Tune::default(), false);
    let start = feet(&g).unwrap();
    // (45 m from the shot since D-179, 60 before: walking straight at it at about 1.2 m/s from 60 m,
    // one fell 20 m short at 37 s and was 20 s getting up off its back; 60 m left no room for one
    // fall, which the hunt from 300 m before it had no need of)
    let place = ground_about(&mut g, at, &[45.0], 30.0, start)[0];
    for name in ["before", "after"] {
        let c = riser_and_sound(1987, tune_of(name), at, place, true, Sound::Shot, 60.0);
        eprintln!("RISER {name}: {c:?}");
        if name == "after" {
            assert!(c.heard.is_some() && c.came.is_some(), "{c:?}");
        } else {
            assert!(c.heard.is_none() && c.came.is_none(), "{c:?}");
        }
    }
}

// ---------------------------------------------------------------- two spiders

/// How two spiders came at one player.
#[derive(Clone, Copy, Debug, Default)]
struct Two {
    /// Both hunting the player at once at some point; the angle between them seen from the player
    /// when both were first within 6 m of them or one bit (degrees); the first bite (s).
    both: bool,
    angle: Option<f32>,
    bite: Option<f32>,
}

/// The town (`seed`) with its two spiders as the game makes them, the player standing at `stand`
/// (or walking along `path` at 4.5 m/s and then standing at its end); `secs` s.
fn two_hunt(seed: u32, flank: bool, path: &[Vec3], secs: f32) -> Two {
    let mut g = two_spiders(seed);
    g.den.tune.flank = flank;
    for i in 0..g.spiders.len() {
        let p = g.spiders[i].spider.torso_state(&g.world).0;
        warm(&mut g, p, 72.0);
    }
    let mut at = path[0];
    put(&mut g, at);
    let (mut leg, mut out) = (1, Two::default());
    for t in 0..(secs / DT) as u64 {
        // (along the path at walking pace, then standing)
        let mut left = 4.5 * DT;
        while leg < path.len() && left > 0.0 {
            let d = path[leg] - at;
            if d.length() <= left {
                left -= d.length();
                at = path[leg];
                leg += 1;
            } else {
                at += d.normalize() * left;
                left = 0.0;
            }
        }
        if g.players[0].mode == Mode::Walk {
            put(&mut g, at);
        }
        g.step();
        let you = feet(&g).unwrap_or(at);
        out.both |= g.spiders.iter().all(|s| s.hunting && s.dead.is_none());
        let p: Vec<Vec3> = g
            .spiders
            .iter()
            .map(|s| s.spider.torso_state(&g.world).0)
            .collect();
        let near = p.iter().all(|q| (*q - you).with_y(0.0).length() < 6.0);
        let bit = g.spiders.iter().any(|s| s.bitten > 0);
        if out.angle.is_none() && out.both && (near || bit) {
            let (a, c) = ((p[0] - you).with_y(0.0), (p[1] - you).with_y(0.0));
            out.angle = Some(a.angle_between(c).to_degrees());
        }
        if bit && out.bite.is_none() {
            out.bite = Some(t as f32 * DT);
        }
        if std::env::var("TRACE").is_ok() && t % 120 == 0 {
            let m: Vec<String> = g
                .spiders
                .iter()
                .zip(&p)
                .map(|(s, q)| {
                    format!(
                        "({:.1}, {:.1}) {:.1} m {:?} hunting {} speed {:.2}",
                        q.x,
                        q.z,
                        (*q - you).with_y(0.0).length(),
                        s.wits.mode,
                        s.hunting,
                        s.speed
                    )
                })
                .collect();
            eprintln!(
                "TRACE {:.0} s: you ({:.1}, {:.1}) {m:?}",
                t as f32 * DT,
                you.x,
                you.z
            );
        }
        g.events.clear();
    }
    out
}

/// The seed-7 walk with flanking, traced (`TRACE=1`).
#[test]
#[ignore = "a look: TRACE=1 cargo test --release risers2_trace_walk -- --ignored --nocapture"]
fn risers2_trace_walk() {
    let walk = walk_between(7);
    let r = two_hunt(7, true, &walk, 60.0);
    eprintln!("TRACED {r:?}");
}

/// A walk for the player through the town (seed `seed`) from 30 m off the first spider's alley to
/// 25 m short of the second's, along the smart zombies' route.
fn walk_between(seed: u32) -> Vec<Vec3> {
    let mut g = two_spiders(seed);
    let a = g.spiders[0].spider.torso_state(&g.world).0;
    let b = g.spiders[1].spider.torso_state(&g.world).0;
    let way = (b - a).with_y(0.0).normalize_or_zero();
    let from = places_near(&mut g, a, &[30.0])
        .into_iter()
        .min_by(|p, q| (*p - b).length().total_cmp(&(*q - b).length()))
        .unwrap_or(a + way * 30.0);
    let to = places_near(&mut g, b, &[25.0])
        .into_iter()
        .min_by(|p, q| (*p - a).length().total_cmp(&(*q - a).length()))
        .unwrap_or(b - way * 25.0);
    let d = (to - from).with_y(0.0);
    let n = (d.length() / 8.0).ceil() as i32;
    for k in 0..=n {
        warm(&mut g, from + d * (k as f32 / n as f32), 24.0);
    }
    // (planned on from where each plan's window ends until one reaches)
    let mut path = vec![from];
    let mut tick = 0;
    while path.len() < 400 && tick < 20_000 {
        tick += 1;
        let here = *path.last().unwrap();
        let Some(r) = crate::smart::plan(
            &mut g.nav,
            &g.world,
            tick,
            here,
            to,
            &[],
            &[],
            None,
            60_000,
            &[],
        ) else {
            continue;
        };
        let reached = r.reached || r.straight;
        let end = r.points.last().copied().unwrap_or(to);
        path.extend(r.points);
        if reached || (end - here).length() < 1.0 {
            break;
        }
    }
    path
}

/// The town's two spiders after one player, flanking (D-100) on and off: standing at each place
/// within 45 m of both starts (seed 7 has some; seeds 1987, 2026 none), and walking from one alley
/// to the other (seeds 1987, 7 and 2026); 60 s standing, 120 s walking.
#[test]
#[ignore = "slow: cargo test --release risers2_two_spiders -- --ignored --nocapture"]
fn risers2_two_spiders() {
    let seeds: Vec<u32> = list("RISERS_SEEDS", "1987,7,2026");
    let mut jobs: Vec<(String, u32, bool, Vec<Vec3>, f32)> = Vec::new();
    for &seed in &seeds {
        let mut g = two_spiders(seed);
        let places = overlap(&mut g, 45.0);
        for p in places.iter().step_by(2).take(5) {
            for flank in [false, true] {
                jobs.push((
                    format!("standing ({:.0}, {:.0})", p.x, p.z),
                    seed,
                    flank,
                    vec![*p],
                    60.0,
                ));
            }
        }
        let walk = walk_between(seed);
        eprintln!(
            "WALK seed {seed}: {} points, {:.0} m, from ({:.0}, {:.0}) to ({:.0}, {:.0})",
            walk.len(),
            walk.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f32>(),
            walk[0].x,
            walk[0].z,
            walk[walk.len() - 1].x,
            walk[walk.len() - 1].z
        );
        for flank in [false, true] {
            jobs.push(("walking between".into(), seed, flank, walk.clone(), 120.0));
        }
    }
    let out = pool(&jobs, |(what, seed, flank, path, secs)| {
        let r = two_hunt(*seed, *flank, path, *secs);
        eprintln!("TWORUN seed {seed} {what} flank {flank}: {r:?}");
        r
    });
    eprintln!(
        "TWO: seed | how | flank | runs | both hunting | apart (degrees, mean; each) | first bite (s, mean)"
    );
    for &seed in &seeds {
        for how in ["standing", "walking"] {
            for flank in [false, true] {
                let v: Vec<&Two> = jobs
                    .iter()
                    .zip(&out)
                    .filter(|(j, _)| j.1 == seed && j.2 == flank && j.0.starts_with(how))
                    .map(|(_, r)| r)
                    .collect();
                if v.is_empty() {
                    continue;
                }
                let a: Vec<f32> = v.iter().filter_map(|r| r.angle).collect();
                let b: Vec<f32> = v.iter().filter_map(|r| r.bite).collect();
                eprintln!(
                    "TWO: {seed} | {how} | {flank} | {} | {} | {:.0} ({:?}) | {:.1} ({} bit)",
                    v.len(),
                    v.iter().filter(|r| r.both).count(),
                    mean(&a),
                    a.iter().map(|x| x.round()).collect::<Vec<_>>(),
                    mean(&b),
                    b.len()
                );
            }
        }
    }
}

// ---------------------------------------------------------------- what it costs

/// The town (seed 1987) with its horde of `horde`, a quarter smart, `spiders` spiders as the game
/// makes them, the player standing at `stand` (the start, or 30 m off the first alley) firing the
/// rifle into the sky every 15 s; `secs` s, one run at a time. The step (ms, wall: mean, 99th
/// centile, most) and the spiders' part (µs a tick, CPU: mean, most), and the risers' hearings.
fn cost(
    tune: crate::smart::Tune,
    horde: usize,
    spiders: usize,
    near_alley: bool,
    secs: f32,
) -> String {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.smart_tune = tune;
    g.settings.v.0[settings::K::Horde as usize] = horde as f32;
    g.horde = horde;
    crate::tests::smart::set_share(&mut g, 0.25);
    g.step();
    g.make_n_spiders(spiders);
    g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Rifle));
    g.players[0].slot = 1;
    let mut stand = feet(&g).unwrap();
    if near_alley {
        let a = g.city.alleys[0].middle();
        if let Some(p) = places_near(&mut g, a, &[30.0]).first() {
            stand = *p;
        }
    }
    put(&mut g, stand);
    crate::prowl::cost_taken();
    let mut times = Vec::new();
    let (mut bites, mut risen_heard) = (0, 0);
    for t in 0..(secs / DT) as u64 {
        let t0 = Instant::now();
        if t % 900 == 450 && g.players[0].mode == Mode::Walk {
            if let Some(gun) = g.players[0].gun.as_mut() {
                gun.mag = gun.mag.max(1);
            }
            let up = feet(&g).unwrap() + Vec3::new(0.0, 30.0, -10.0);
            crate::guns::tests::shoot_at(&mut g, up);
        } else {
            g.step();
        }
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
        bites += g
            .events
            .iter()
            .filter(|e| e["k"] == "bite" || e["k"] == "turning")
            .count();
        g.events.clear();
        if feet(&g).is_some_and(|p| p.distance(stand) > 1.5) && g.players[0].mode == Mode::Walk {
            put(&mut g, stand);
        }
        if g.players[0].gun.is_none() && g.players[0].mode == Mode::Walk {
            g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Rifle));
            g.players[0].slot = 1;
        }
        risen_heard += g
            .zombies
            .iter()
            .filter(|z| z.hunts && z.wits.heard.is_some_and(|h| h.since == g.tick))
            .count();
    }
    let (all, n, most) = crate::prowl::cost_taken();
    let mut s = times.clone();
    s.sort_by(|a, b| a.total_cmp(b));
    format!(
        "{:.2} / {:.2} / {:.1} | {:.0} / {:.0} | {bites} | {risen_heard} | {}",
        times.iter().sum::<f64>() / times.len() as f64,
        s[((s.len() as f64 * 0.99) as usize).min(s.len() - 1)],
        s[s.len() - 1],
        all / n.max(1) as f64,
        most,
        g.zombies.iter().filter(|z| z.hunts).count()
    )
}

/// The step with risers hearing or deaf (horde 6 and 24, one spider) and with one and two spiders
/// (the player at the start, and 30 m off the first alley); 120 s each, one at a time.
#[test]
#[ignore = "slow: cargo test --release risers2_cost -- --ignored --nocapture"]
fn risers2_cost() {
    let secs: f32 = list("RISERS_SECS", "120")[0];
    let mut rows = Vec::new();
    for horde in [6, 24] {
        for name in ["before", "after"] {
            rows.push((
                format!("horde {horde}, risers {name}, 1 spider at the start"),
                tune_of(name),
                horde,
                1,
                false,
            ));
        }
    }
    for near in [false, true] {
        for n in [1, 2] {
            let at = if near {
                "30 m off the first alley"
            } else {
                "at the start"
            };
            rows.push((
                format!("horde 6, {n} spiders, the player {at}"),
                tune_of("after"),
                6,
                n,
                near,
            ));
        }
    }
    eprintln!(
        "COST: what | step ms mean / 99th / most (wall) | spiders µs mean / most (CPU) | bites | risers' hearings | risers at the end"
    );
    for (what, tune, horde, n, near) in rows {
        let r = cost(tune, horde, n, near, secs);
        eprintln!("COST: {what} | {r}");
    }
}
