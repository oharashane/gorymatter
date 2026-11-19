//! Smarter zombies, measured (D-105): intercepting a player who crosses in front, three smart ones
//! surrounding one player, and hearing (a rifle shot out of sight, an idling engine, a crash); the
//! town as a whole, and what it all costs a step.
//!
//! The scenes on the far floor are D-89's (`tests::smart`): the town's horde taken away, its spider
//! told to stand. `SMART2_THREADS` (`MIX_THREADS`, 3) runs that many at once.
//!
//!     cargo test -p play --release smart2_ -- --ignored --nocapture

use super::*;
use crate::smart::{Surround, meet, ring_goals, ring_ways};
use crate::spider::tests::AT;
use crate::tests::smart::{feet, holds, list, make_smart, pelvis, pool, put, quiet, zombie};
use std::f32::consts::PI;

/// Where the measures write their pictures and logs.
fn runs() -> PathBuf {
    let d = repo_root().join("train/runs/smart2");
    std::fs::create_dir_all(&d).ok();
    d
}

/// A picture saved as a PNG in `runs()` (through a PPM and Python's PIL), its path.
fn save(pic: &crate::tests::prowl::Picture, name: &str) -> PathBuf {
    let ppm = runs().join(format!("{name}.ppm"));
    let mut bytes = format!("P6\n{} {}\n255\n", pic.w, pic.h).into_bytes();
    for p in &pic.rgb {
        bytes.extend_from_slice(p);
    }
    std::fs::write(&ppm, bytes).expect("the picture written");
    let png = runs().join(format!("{name}.png"));
    let ok = std::process::Command::new("python3")
        .args([
            "-c",
            "import sys; from PIL import Image; Image.open(sys.argv[1]).save(sys.argv[2])",
        ])
        .arg(&ppm)
        .arg(&png)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        std::fs::remove_file(&ppm).ok();
        png
    } else {
        ppm
    }
}

/// The D-105 knobs by name: "before" all three off (D-89's smart zombie), "after" as it ships, and
/// `+meet=0`, `+surround=off|flank|ring`, `+hear=0`, `+relay=0`, `+spread=DEG`, `+ring=M`,
/// `+lead=S`, `+far=M` on either.
fn tune_of(name: &str) -> crate::smart::Tune {
    let mut parts = name.split('+');
    let mut t = crate::smart::Tune::default();
    if parts.next() == Some("before") {
        t.meet = false;
        t.surround = Surround::Off;
        t.hear = false;
    }
    for p in parts {
        let (k, v) = p.split_once('=').unwrap_or((p, "1"));
        let on = v != "0";
        let num = v.parse::<f32>().unwrap_or(0.0);
        match k {
            "meet" => t.meet = on,
            "hear" => t.hear = on,
            "relay" => t.relay = on,
            "risers" => t.risers = on,
            "surround" => {
                t.surround = match v {
                    "flank" => Surround::Flank,
                    "ring" => Surround::Ring,
                    _ => Surround::Off,
                }
            }
            "spread" => t.spread = num.to_radians(),
            "ring" => t.ring = num,
            "lead" => t.lead_most = num,
            "far" => t.lead_far = num,
            _ => panic!("no knob {k}"),
        }
    }
    t
}

fn tunes(var: &str, default: &str) -> Vec<String> {
    std::env::var(var)
        .unwrap_or_else(|_| default.into())
        .split(';')
        .map(String::from)
        .collect()
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

// ---------------------------------------------------------------- the arithmetic

#[test]
fn meet_aims_ahead_and_ring_ways_spread_out() {
    // a player 10 m ahead and 20 m to the left crossing to the right at 4.5 m/s, a zombie at 1 m/s
    let at = Vec3::ZERO;
    let p = Vec3::new(-20.0, 0.0, 10.0);
    let v = Vec3::new(4.5, 0.0, 0.0);
    let a = meet(at, p, v, 1.0, 3.0, 12.0).expect("a point ahead of them");
    assert!(a.x > p.x + 5.0 && (a.z - 10.0).abs() < 1e-3, "{a}");
    // going away from it faster than it walks: at them
    assert!(
        meet(
            at,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::new(0.0, 0.0, 4.5),
            1.0,
            3.0,
            12.0
        )
        .is_none()
    );
    // slower than it, coming at it: met where its pace meets theirs (|p + v t| = s t)
    let b = meet(
        at,
        Vec3::new(10.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 0.5),
        1.0,
        30.0,
        30.0,
    )
    .expect("a meeting");
    let t = (b.z - 0.0) / 0.5;
    assert!((b.length() - t).abs() < 0.01, "{b} at {t} s");
    // three from one side spread round, the middle one kept; two from opposite sides kept
    let t = Vec3::ZERO;
    let pack = [
        Vec3::new(-1.0, 0.0, 30.0),
        Vec3::new(0.0, 0.0, 30.0),
        Vec3::new(1.0, 0.0, 30.0),
    ];
    let mut w = ring_ways(t, &pack, 2.0 * PI / 3.0);
    let mid = w[1];
    assert!((mid - PI / 2.0).abs() < 0.01, "{w:?}");
    w.sort_by(|a, b| a.total_cmp(b));
    let gaps = [w[1] - w[0], w[2] - w[1], w[0] + 2.0 * PI - w[2]];
    assert!(gaps.iter().all(|g| *g > 2.0 * PI / 3.0 - 0.01), "{gaps:?}");
    let two = ring_ways(
        t,
        &[Vec3::new(0.0, 0.0, 20.0), Vec3::new(0.0, 0.0, -20.0)],
        2.0 * PI / 3.0,
    );
    assert!((two[0] - PI / 2.0).abs() < 1e-4 && (two[1] + PI / 2.0).abs() < 1e-4);
    // on the ring at its place it closes in; across from it, it goes round, not through
    let g = ring_goals(t, &pack, 2.0 * PI / 3.0, 6.0);
    assert!(g[1].is_some_and(|p| (p - Vec3::new(0.0, 0.0, 6.0)).length() < 0.1));
    for k in [0, 2] {
        let p = g[k].expect("round the ring");
        assert!(p.length() > 5.9 && (p - pack[k]).length() < 32.0, "{p}");
    }
}

// ---------------------------------------------------------------- intercepting

/// What one crossing did.
#[derive(Clone, Copy, Debug, Default)]
struct Crossed {
    /// The nearest its head came to the player's middle (m, along the ground), and when it took
    /// hold (s), if it did.
    nearest: f32,
    took: Option<f32>,
    falls: u32,
    /// Ticks it headed for where they would be; the fastest its wish turned walking on (rad/s).
    meets: u32,
    turn_most: f32,
}

/// A smart zombie on `walk` (a runner if `runner`) at `AT` facing +z, the player crossing `off` m
/// ahead of it from `from` (−1 the left, +1 the right) 30 m to the side to as far the other way at
/// `pace` m/s, straight, or zigzagging (`zig` s each way, 45° either side of across, about the same
/// line); `trail` gets the zombie's middle and the player's every quarter second.
#[allow(clippy::too_many_arguments)]
fn crossing(
    tune: crate::smart::Tune,
    walk: &str,
    runner: bool,
    off: f32,
    from: f32,
    pace: f32,
    zig: f32,
    mut trail: Option<&mut Vec<(Vec3, Vec3)>>,
) -> Crossed {
    let mut g = quiet();
    let start = AT + Vec3::new(30.0 * from, 0.0, off);
    put(&mut g, start);
    let z = zombie(&mut g, AT, 0.0, walk);
    make_smart(&mut g, z);
    g.smart_tune = tune;
    g.zombies[z].runner = runner;
    // (settled a second, the player standing where they start)
    for _ in 0..60 {
        g.step();
        put(&mut g, start);
    }
    let mut c = Crossed {
        nearest: f32::MAX,
        ..Default::default()
    };
    let secs = if zig > 0.0 {
        60.0 / (pace * 0.7071)
    } else {
        60.0 / pace
    } + 2.0;
    let mut wish = g.zombies[z].brain.as_ref().map_or(Vec3::Z, |b| b.wish);
    let mut was_walking = false;
    let mut p = start;
    for t in 0..(secs / DT) as u64 {
        if zig > 0.0 {
            // (45° off across, the side changing every `zig` s, the first leg half as long)
            let leg = ((t as f32 * DT / zig) + 0.5).floor() as i32;
            let side = if leg % 2 == 0 { 1.0 } else { -1.0 };
            let way = Vec3::new(-from * 0.7071, 0.0, side * 0.7071);
            if (p.x - AT.x) * from > -30.0 {
                p += way * pace * DT;
            }
        } else {
            let x = (30.0 - pace * t as f32 * DT).max(-30.0) * from;
            p = AT + Vec3::new(x, 0.0, off);
        }
        if g.players[0].mode == Mode::Walk {
            put(&mut g, p);
        }
        g.step();
        let Some(br) = g.zombies[z].brain.as_ref() else {
            break;
        };
        c.falls = br.falls;
        // (the wish's turn walking on, not setting off nor at them: as D-89's scenes measure it)
        let walking = br.now == brain::Now::Skill
            && br.want != Gait::Idle
            && (pelvis(&g, z) - p).with_y(0.0).length() > 3.0;
        if walking && was_walking {
            let (a, b) = (
                wish.with_y(0.0).normalize_or_zero(),
                br.wish.with_y(0.0).normalize_or_zero(),
            );
            c.turn_most = c.turn_most.max(a.dot(b).clamp(-1.0, 1.0).acos() / DT);
        }
        was_walking = walking;
        wish = br.wish;
        let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
        c.nearest = c.nearest.min((head - p).with_y(0.0).length());
        if let Some(tr) = trail.as_deref_mut() {
            if t % 15 == 0 {
                tr.push((pelvis(&g, z), p));
            }
        }
        if holds(&g, z) {
            c.took = Some(t as f32 * DT);
            break;
        }
    }
    c.meets = g.zombies[z].wits.mind.as_ref().map_or(0, |m| m.meets);
    c
}

/// The player crossing in front of a smart zombie at walking and running pace (4.5 and 8 m/s),
/// 4, 8 and 12 m ahead, from either side, straight or zigzagging (`SMART2_ZIG` s each way, 0);
/// walkers and runners on both walks; with and without intercepting (`SMART2_TUNES`,
/// "after+meet=0;after").
#[test]
#[ignore = "slow: cargo test --release smart2_intercept -- --ignored --nocapture"]
fn smart2_intercept() {
    let names = tunes("SMART2_TUNES", "after+meet=0;after");
    let paces: Vec<f32> = list("SMART2_PACES", "4.5,8");
    let offs: Vec<f32> = list("SMART2_OFFS", "4,8,12");
    let zig: f32 = list("SMART2_ZIG", "0")[0];
    let walks = ["walk-16_15-kerb", "walk-104_02-r100-slope"];
    let mut jobs = Vec::new();
    for n in &names {
        for &pace in &paces {
            for runner in [false, true] {
                for w in walks {
                    for &off in &offs {
                        for from in [-1.0f32, 1.0] {
                            jobs.push((n.clone(), pace, runner, w, off, from));
                        }
                    }
                }
            }
        }
    }
    let out = pool(&jobs, |(n, pace, runner, w, off, from)| {
        let c = crossing(tune_of(n), w, *runner, *off, *from, *pace, zig, None);
        eprintln!("CROSSRUN {n} {pace} m/s runner {runner} {w} {off} m from {from}: {c:?}");
        c
    });
    eprintln!(
        "CROSS: tune | player m/s | zombie | runs | took hold | nearest m (mean) | nearest m by 4/8/12 m ahead | falls | fastest turn (rad/s)"
    );
    for n in &names {
        for &pace in &paces {
            for runner in [false, true] {
                let pick: Vec<(&(String, f32, bool, &str, f32, f32), &Crossed)> = jobs
                    .iter()
                    .zip(&out)
                    .filter(|(j, _)| j.0 == *n && j.1 == pace && j.2 == runner)
                    .collect();
                let near: Vec<f32> = pick.iter().map(|(_, c)| c.nearest).collect();
                let by: Vec<String> = offs
                    .iter()
                    .map(|o| {
                        let v: Vec<f32> = pick
                            .iter()
                            .filter(|(j, _)| j.4 == *o)
                            .map(|(_, c)| c.nearest)
                            .collect();
                        format!("{:.2}", mean(&v))
                    })
                    .collect();
                eprintln!(
                    "CROSS: {n} | {pace} | {} | {} | {} | {:.2} | {} | {} | {:.2}",
                    if runner { "runner" } else { "walker" },
                    pick.len(),
                    pick.iter().filter(|(_, c)| c.took.is_some()).count(),
                    mean(&near),
                    by.join(" / "),
                    pick.iter().map(|(_, c)| c.falls).sum::<u32>(),
                    pick.iter().map(|(_, c)| c.turn_most).fold(0.0, f32::max),
                );
            }
        }
    }
}

/// A smart zombie meets a player crossing in front of it nearer than it comes chasing them.
#[test]
fn a_smart_zombie_heads_for_where_a_crossing_player_will_be() {
    let w = "walk-16_15-kerb";
    let chase = crossing(tune_of("after+meet=0"), w, false, 8.0, -1.0, 4.5, 0.0, None);
    let met = crossing(tune_of("after"), w, false, 8.0, -1.0, 4.5, 0.0, None);
    eprintln!("MEET: chasing {chase:?}; meeting {met:?}");
    assert!(met.meets > 0);
    assert!(
        met.nearest + 1.0 < chase.nearest,
        "met {:.2} m against {:.2} m",
        met.nearest,
        chase.nearest
    );
}

// ---------------------------------------------------------------- surrounding

/// How three after one player came.
#[derive(Clone, Debug, Default)]
struct Pack {
    /// When one first took hold (s; its bite held off, so they all come), if one did.
    took: Option<f32>,
    /// Each one's bearing when it first came within 5 m (rad).
    came: Vec<Option<f32>>,
    /// When all three were first within 5 m together (s), and their bearings then.
    all: Option<f32>,
    bearings: Vec<f32>,
    falls: u32,
    stuck: u32,
}

impl Pack {
    /// The arc the bearings cover (rad: a full turn less the widest gap between them).
    fn arc(b: &[f32]) -> f32 {
        if b.len() < 2 {
            return 0.0;
        }
        let mut s = b.to_vec();
        s.sort_by(|a, b| a.total_cmp(b));
        let mut widest = s[0] + 2.0 * PI - s[s.len() - 1];
        for w in s.windows(2) {
            widest = widest.max(w[1] - w[0]);
        }
        2.0 * PI - widest
    }

    /// The arc they came from (each where it first came within 5 m).
    fn came_arc(&self) -> f32 {
        Pack::arc(&self.came.iter().flatten().copied().collect::<Vec<_>>())
    }

    /// Cornered: all three within 5 m of the player together with no way out between them half a
    /// turn wide.
    fn cornered(&self) -> bool {
        self.all.is_some() && Pack::arc(&self.bearings) > PI
    }
}

/// Three smart zombies on the far floor 30 m from the player standing at `AT`, from `way` (rad),
/// `abreast` (side by side 3 m apart) or in a column 3 m apart; until all three are within 5 m of
/// the player together, or 60 s. A hold's bite is held off (the player's grab clock kept at 0), so
/// the first to take hold does not end it.
fn pack(
    tune: crate::smart::Tune,
    way: f32,
    abreast: bool,
    mut trail: Option<&mut Vec<Vec<Vec3>>>,
) -> Pack {
    let mut g = quiet();
    put(&mut g, AT);
    let out = Vec3::new(way.cos(), 0.0, way.sin());
    let side = Vec3::new(-out.z, 0.0, out.x);
    let walks = [
        "walk-16_15-kerb",
        "walk-104_02-r100-slope",
        "walk-16_15-kerb",
    ];
    let mut zs = Vec::new();
    for (k, w) in walks.iter().enumerate() {
        let k = k as f32 - 1.0;
        let at = if abreast {
            AT + out * 30.0 + side * (3.0 * k)
        } else {
            AT + out * (30.0 + 3.0 * k)
        };
        // (facing the player)
        let yaw = (-out.x).atan2(-out.z);
        let z = zombie(&mut g, at, yaw, w);
        make_smart(&mut g, z);
        zs.push(z);
    }
    g.smart_tune = tune;
    let mut p = Pack {
        came: vec![None; 3],
        ..Default::default()
    };
    let said0 = g.watch.said.len();
    for t in 0..(60.0 / DT) as u64 {
        g.step();
        if p.took.is_none()
            && zs
                .iter()
                .any(|&z| g.zombies[z].brain.is_some() && holds(&g, z))
        {
            p.took = Some(t as f32 * DT);
        }
        g.players[0].grabbed = 0.0;
        if feet(&g).is_some_and(|f| f.distance(AT) > 1.0) && g.players[0].mode == Mode::Walk {
            put(&mut g, AT);
        }
        let at: Vec<Option<Vec3>> = zs
            .iter()
            .map(|&z| g.zombies[z].brain.as_ref().map(|_| pelvis(&g, z)))
            .collect();
        let bearing = |a: Vec3| (a.z - AT.z).atan2(a.x - AT.x);
        let within = |a: &Option<Vec3>| a.is_some_and(|a| (a - AT).with_y(0.0).length() < 5.0);
        for (k, a) in at.iter().enumerate() {
            if p.came[k].is_none() && within(a) {
                p.came[k] = a.map(bearing);
            }
        }
        if let Some(tr) = trail.as_deref_mut() {
            if t % 15 == 0 {
                tr.resize(3, Vec::new());
                for (k, a) in at.iter().enumerate() {
                    if let Some(a) = a {
                        tr[k].push(*a);
                    }
                }
            }
        }
        if at.iter().all(within) {
            p.all = Some(t as f32 * DT);
            p.bearings = at.iter().flatten().map(|a| bearing(*a)).collect();
            break;
        }
    }
    p.falls = zs
        .iter()
        .filter_map(|&z| g.zombies[z].brain.as_ref().map(|b| b.falls))
        .sum();
    p.stuck = g.watch.said[said0.min(g.watch.said.len())..].len() as u32;
    p
}

/// Three smart zombies after one player standing, from four ways, abreast and in a column; off,
/// D-100's flank and the ring (`SMART2_TUNES`).
#[test]
#[ignore = "slow: cargo test --release smart2_surround -- --ignored --nocapture"]
fn smart2_surround() {
    let names = tunes(
        "SMART2_TUNES",
        "after+surround=off;after+surround=flank;after+surround=ring",
    );
    let ways: Vec<f32> = list("SMART2_WAYS", "90,0,270,180");
    let mut jobs = Vec::new();
    for n in &names {
        for &w in &ways {
            for abreast in [true, false] {
                jobs.push((n.clone(), w, abreast));
            }
        }
    }
    let out = pool(&jobs, |(n, w, abreast)| {
        let p = pack(tune_of(n), w.to_radians(), *abreast, None);
        eprintln!(
            "PACKRUN {n} from {w} abreast {abreast}: first hold {:?}, came within 5 m from {:?} (arc {:.0}°), all three within 5 m at {:?} from {:?} (arc {:.0}°), falls {}, stuck {}",
            p.took,
            p.came
                .iter()
                .map(|b| b.map(|b| b.to_degrees().round()))
                .collect::<Vec<_>>(),
            p.came_arc().to_degrees(),
            p.all,
            p.bearings
                .iter()
                .map(|b| b.to_degrees().round())
                .collect::<Vec<_>>(),
            Pack::arc(&p.bearings).to_degrees(),
            p.falls,
            p.stuck
        );
        p
    });
    eprintln!(
        "PACK: tune | runs | one took hold | s to the first hold (mean) | the arc they came from (mean °) | all three within 5 m | s to (mean) | cornered | falls | stuck"
    );
    for n in &names {
        let pick: Vec<&Pack> = jobs
            .iter()
            .zip(&out)
            .filter(|(j, _)| j.0 == *n)
            .map(|(_, p)| p)
            .collect();
        let took: Vec<f32> = pick.iter().filter_map(|p| p.took).collect();
        let all: Vec<f32> = pick.iter().filter_map(|p| p.all).collect();
        let came: Vec<f32> = pick.iter().map(|p| p.came_arc().to_degrees()).collect();
        eprintln!(
            "PACK: {n} | {} | {} | {:.1} | {:.0} | {} | {:.1} | {} | {} | {}",
            pick.len(),
            took.len(),
            mean(&took),
            mean(&came),
            all.len(),
            mean(&all),
            pick.iter().filter(|p| p.cornered()).count(),
            pick.iter().map(|p| p.falls).sum::<u32>(),
            pick.iter().map(|p| p.stuck).sum::<u32>(),
        );
    }
}

/// Three smart ones from one side come at a player from wider round them than without.
#[test]
fn three_smart_zombies_spread_round_the_player() {
    let off = pack(tune_of("after+surround=off"), PI / 2.0, true, None);
    let ring = pack(tune_of("after"), PI / 2.0, true, None);
    eprintln!(
        "RING: off came from an arc of {:.0}° ({:?}, all at {:?}), the ring {:.0}° ({:?}, all at {:?})",
        off.came_arc().to_degrees(),
        off.came,
        off.all,
        ring.came_arc().to_degrees(),
        ring.came,
        ring.all
    );
    assert!(ring.came.iter().all(|c| c.is_some()));
    assert!(ring.came_arc() > off.came_arc() + 0.5);
}

// ---------------------------------------------------------------- hearing

/// The town (seed `seed`) with its horde taken away and its spider told to stand, the player where
/// they start, holding the rifle.
fn town_quiet(seed: u32, tune: crate::smart::Tune) -> Game {
    let mut g = Game::new(seed, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.smart_tune = tune;
    g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Rifle));
    g.players[0].slot = 1;
    g
}

/// Places on the town's open ground `r` m from `from` (3 m clear all round, within a metre of its
/// height), nothing of its solid structure between a zombie's head there and a player's chest at
/// `from`, every `step` degrees round.
fn hidden_places(g: &mut Game, from: Vec3, r: f32, step: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    let mut a = 0.0f32;
    while a < 360.0 {
        let p = from + Vec3::new(a.to_radians().cos(), 0.0, a.to_radians().sin()) * r;
        a += step;
        let (floor, cost) = g.nav.cell_now(&g.world, p);
        if cost == 0 || cost > crate::smart::OPEN || (floor - from.y).abs() > 1.0 {
            continue;
        }
        for dz in -1..=1 {
            for dx in -1..=1 {
                g.nav
                    .cell_now(&g.world, p + Vec3::new(dx as f32, 0.0, dz as f32) * 8.0);
            }
        }
        let c = crate::smart::cell_of(p);
        let room = loop {
            if let Some(r) = g.nav.room(&g.world, 0, c) {
                break r;
            }
        };
        if room < crate::smart::ROOM_MOST {
            continue;
        }
        let head = p.with_y(floor + 1.6);
        if g.clear_sight(head, from + Vec3::Y * 1.3) {
            continue;
        }
        out.push(p.with_y(floor));
    }
    out
}

/// A rifle shot into the sky by the player (D-66's rifle, its own path: the "shot" event).
fn rifle_up(g: &mut Game) {
    let at = feet(g).unwrap() + Vec3::new(0.0, 30.0, -10.0);
    crate::guns::tests::shoot_at(g, at);
}

/// What one zombie did after a sound.
#[derive(Clone, Copy, Debug, Default)]
struct Drawn {
    /// When it heard it (s from the sound), when it came within the player's aggro (it hunts them
    /// from there), within 10 m of them, and took hold.
    heard: Option<f32>,
    reach: Option<f32>,
    near: Option<f32>,
    took: Option<f32>,
    /// How far it went toward the sound's place (m), and its falls; the stuck rule took it.
    nearer: f32,
    falls: u32,
    died: bool,
}

/// A zombie (smart or not) at `place` in the town, the player at its start firing the rifle into
/// the sky at 3 s; `secs` s.
fn shot_in_town(
    seed: u32,
    tune: crate::smart::Tune,
    place: Vec3,
    smart: bool,
    secs: f32,
    shoot: bool,
) -> Drawn {
    let mut g = town_quiet(seed, tune);
    let you = feet(&g).unwrap();
    let w = "walk-16_15-kerb";
    let z = zombie(&mut g, place, 0.0, w);
    if smart {
        g.zombies[z].wits = crate::smart::Wits::smart();
    }
    let aggro = g.settings.get(settings::K::Aggro);
    let mut d = Drawn::default();
    let d0 = (place - you).with_y(0.0).length();
    let fire = (3.0 / DT) as u64;
    for t in 0..(secs / DT) as u64 {
        if t == fire && shoot {
            rifle_up(&mut g);
        } else {
            g.step();
        }
        if feet(&g).is_some_and(|p| p.distance(you) > 1.0) && g.players[0].mode == Mode::Walk {
            put(&mut g, you);
        }
        let s = (t as f32 - fire as f32) * DT;
        let Some(br) = g.zombies[z].brain.as_ref() else {
            d.died = true;
            break;
        };
        d.falls = br.falls;
        if d.heard.is_none() && g.zombies[z].wits.heard.is_some() {
            d.heard = Some(s);
        }
        let p = pelvis(&g, z);
        let gap = (p - you).with_y(0.0).length();
        d.nearer = d.nearer.max(d0 - gap);
        if std::env::var("TRACE").is_ok() && t % 120 == 0 {
            eprintln!(
                "TRACE {s:.0} s: at ({:.1}, {:.1}) gap {gap:.1} {:?} {:?} falls {} heard {:?} order {:?} aim {:?}",
                p.x,
                p.z,
                br.want,
                br.now,
                br.falls,
                g.zombies[z].wits.heard.map(|h| h.at),
                g.zombies[z].wits.mind.as_ref().map(|m| m.order),
                g.zombies[z].wits.mind.as_ref().and_then(|m| m.aim),
            );
        }
        if d.reach.is_none() && gap < aggro {
            d.reach = Some(s);
        }
        if d.near.is_none() && gap < 10.0 {
            d.near = Some(s);
        }
        if holds(&g, z) {
            d.took = Some(s);
            break;
        }
    }
    d
}

fn drawn_row(name: &str, v: &[Drawn]) -> String {
    let some = |f: fn(&Drawn) -> Option<f32>| {
        let x: Vec<f32> = v.iter().filter_map(f).collect();
        format!("{} ({:.1} s)", x.len(), mean(&x))
    };
    format!(
        "{name} | {} | {} | {} | {} | {} | {:.1} | {} | {}",
        v.len(),
        some(|d| d.heard),
        some(|d| d.reach),
        some(|d| d.near),
        some(|d| d.took),
        mean(&v.iter().map(|d| d.nearer).collect::<Vec<_>>()),
        v.iter().map(|d| d.falls).sum::<u32>(),
        v.iter().filter(|d| d.died).count(),
    )
}

const DRAWN_HEAD: &str = "what | runs | heard it (when, mean) | within aggro of you (s after the shot) | within 10 m | took hold | m nearer you (mean) | falls | died stuck";

/// A rifle shot 100 m from a zombie out of sight (the town's buildings between), seeds 1987, 7 and
/// 2026, places every 20 degrees round the player's start; dumb and smart, before and after
/// (`SMART2_TUNES`); 150 s.
#[test]
#[ignore = "slow: cargo test --release smart2_hear_shot -- --ignored --nocapture"]
fn smart2_hear_shot() {
    let names = tunes("SMART2_TUNES", "before;after");
    let seeds: Vec<u32> = list("SMART2_SEEDS", "1987,7,2026");
    let r: f32 = list("SMART2_R", "100")[0];
    let secs: f32 = list("SMART2_SECS", "150")[0];
    let most: usize = list("SMART2_PLACES", "6")[0];
    let mut places = Vec::new();
    for &seed in &seeds {
        let mut g = town_quiet(seed, tune_of("after"));
        let you = feet(&g).unwrap();
        let found = hidden_places(&mut g, you, r, 20.0);
        eprintln!(
            "SHOTPLACES seed {seed}: {} out of sight {r} m from {you}: {found:?}",
            found.len()
        );
        for p in found.into_iter().take(most) {
            places.push((seed, p));
        }
    }
    let mut jobs = Vec::new();
    for n in &names {
        for smart in [false, true] {
            for &(seed, p) in &places {
                jobs.push((n.clone(), smart, seed, p));
            }
        }
    }
    let out = pool(&jobs, |(n, smart, seed, p)| {
        let d = shot_in_town(*seed, tune_of(n), *p, *smart, secs, true);
        eprintln!("SHOTRUN {n} smart {smart} seed {seed} at {p}: {d:?}");
        d
    });
    eprintln!("SHOT: {DRAWN_HEAD}");
    for n in &names {
        for smart in [false, true] {
            let v: Vec<Drawn> = jobs
                .iter()
                .zip(&out)
                .filter(|(j, _)| j.0 == *n && j.1 == smart)
                .map(|(_, d)| *d)
                .collect();
            let k = if smart { "smart" } else { "dumb" };
            eprintln!("SHOT: {}", drawn_row(&format!("{n}, {k}"), &v));
        }
    }
}

/// A smart zombie out of its reach of the player, the town's buildings between, hears a rifle
/// shot and comes round them.
#[test]
fn a_rifle_shot_draws_a_zombie_from_beyond_its_reach() {
    let mut g = town_quiet(1987, tune_of("after"));
    let you = feet(&g).unwrap();
    let place = hidden_places(&mut g, you, 100.0, 20.0)[0];
    for (name, shoot) in [("quiet", false), ("a shot", true)] {
        let d = shot_in_town(1987, tune_of("after"), place, true, 40.0, shoot);
        eprintln!("HEARD {name}: {d:?}");
        if shoot {
            assert!(d.heard.is_some_and(|s| s < 0.1), "{d:?}");
            assert!(d.nearer > 15.0, "{d:?}");
        } else {
            assert!(d.heard.is_none() && d.nearer < 3.0, "{d:?}");
        }
    }
}

/// A smart zombie beyond a pistol shot's reach hears it from a smart one it sees that heard it, and
/// not with passing it on turned off.
#[test]
fn a_smart_zombie_passes_on_what_it_heard() {
    for relay in [false, true] {
        let mut g = quiet();
        put(&mut g, AT);
        g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Pistol));
        g.players[0].slot = 1;
        // (the one that hears 110 m off; the other 25 m behind it, facing it, 135 m off)
        let near = zombie(&mut g, AT + Vec3::Z * 110.0, PI, "walk-16_15-kerb");
        let far = zombie(&mut g, AT + Vec3::Z * 135.0, PI, "walk-16_15-kerb");
        for z in [near, far] {
            g.zombies[z].wits = crate::smart::Wits::smart();
        }
        g.smart_tune.relay = relay;
        for _ in 0..60 {
            g.step();
        }
        crate::guns::tests::shoot_at(&mut g, AT + Vec3::new(0.0, 30.0, -10.0));
        g.step();
        let heard = |z: usize| g.zombies[z].wits.heard.is_some();
        eprintln!(
            "RELAY {relay}: the near one heard {}, the far one {}",
            heard(near),
            heard(far)
        );
        assert!(heard(near));
        assert_eq!(heard(far), relay);
    }
}

/// A sedan left idling (its engine started, its driver out and gone 250 m off, D-96), a zombie
/// `r` m from it; or the player sent in a sedan at `kmh`, its engine off and out of gear, into a
/// wall 20 m ahead, a zombie `r` m off (beyond its reach of the player); 60 s. `near` is when it
/// came within 4 m of the car, `reach` within the player's aggro.
fn engine_or_crash(tune: crate::smart::Tune, r: f32, crash: Option<f32>, smart: bool) -> Drawn {
    let mut g = quiet();
    let car_at = AT + Vec3::new(0.0, 0.0, 40.0);
    let slot = crate::tests::smart::sedan_at(&mut g, car_at, 0.0);
    g.smart_tune = tune;
    let mut d = Drawn::default();
    let chassis = g.vehs[slot].built.chassis;
    let z = zombie(
        &mut g,
        car_at + Vec3::new(r, 0.0, 0.0),
        -PI / 2.0,
        "walk-16_15-kerb",
    );
    if smart {
        g.zombies[z].wits = crate::smart::Wits::smart();
    }
    put(&mut g, car_at + Vec3::new(-2.0, 0.0, 0.0));
    match crash {
        None => {
            g.enter_running(0, slot).expect("in, its engine running");
            for _ in 0..30 {
                g.step();
            }
            g.quit_vehicle(0);
            g.step();
            put(&mut g, AT + Vec3::new(-250.0, 0.0, 0.0));
        }
        Some(kmh) => {
            crate::tests::smart::block(
                &mut g,
                car_at + Vec3::new(0.0, 1.5, 22.0),
                Vec3::new(4.0, 1.5, 1.0),
            );
            g.enter_vehicle(0, slot).expect("in");
            g.set_gear(slot, 0);
            for _ in 0..20 {
                g.step();
            }
            // (sent off at the speed, and again a quarter second later once its wheels spin up,
            // as the spider's crash tests send a car)
            let v = Vec3::Z * kmh / 3.6;
            for again in 0..2 {
                let mut bodies: Vec<BodyId> = std::iter::once(chassis)
                    .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
                    .collect();
                if let Some(s) = &g.vehs[slot].seat {
                    bodies.push(s.body);
                }
                for b in bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        let _ = b.set_linear_velocity(v.into());
                    }
                }
                // (sent off, not crashed: its speed last tick is the speed it was sent at)
                g.vehs[slot].last_vel = v;
                if again == 0 {
                    for _ in 0..15 {
                        g.step();
                    }
                }
            }
        }
    }
    let aggro = g.settings.get(settings::K::Aggro);
    let mut crashed = 0;
    for t in 0..(60.0 / DT) as u64 {
        g.step();
        let s = t as f32 * DT;
        for e in g
            .events
            .iter()
            .filter(|e| e["k"] == "crash" || e["k"] == "crunch")
        {
            if crashed < 4 {
                crashed += 1;
                eprintln!("CRASH {crash:?} km/h at {s:.2} s: {e}");
            }
        }
        if std::env::var("TRACE").is_ok() {
            for e in g.events.iter().filter(|e| e["k"] != "lane") {
                eprintln!("TRACE {s:.2} s: {e}");
            }
        }
        if std::env::var("TRACE").is_ok() && t % 15 == 0 {
            let c = pose(&g.world, chassis).map_or(car_at, |c| c.0);
            let kinds: Vec<String> = g.events.iter().map(|e| e["k"].to_string()).collect();
            eprintln!(
                "TRACE {s:.2} s: car z {:.2} (wall face {:.2}) events {kinds:?}",
                c.z - car_at.z,
                21.0
            );
        }
        g.events.clear();
        if crash.is_none() && g.players[0].mode == Mode::Walk {
            put(&mut g, AT + Vec3::new(-250.0, 0.0, 0.0));
        }
        let Some(br) = g.zombies[z].brain.as_ref() else {
            d.died = true;
            break;
        };
        d.falls = br.falls;
        if d.heard.is_none() && g.zombies[z].wits.heard.is_some() {
            d.heard = Some(s);
        }
        let p = pelvis(&g, z);
        let car = pose(&g.world, chassis).map_or(car_at, |c| c.0);
        let gap = (p - car).with_y(0.0).length();
        d.nearer = d.nearer.max(r - gap);
        if crash.is_some() && d.reach.is_none() && gap < aggro {
            d.reach = Some(s);
        }
        if d.near.is_none() && gap < 4.0 {
            d.near = Some(s);
        }
        if holds(&g, z) {
            d.took = Some(s);
            break;
        }
    }
    d
}

/// A car left idling heard from 20 to 80 m, and a crash at 20, 40 and 70 km/h from 100 to 200 m; dumb
/// and smart, before and after (`SMART2_TUNES`).
#[test]
#[ignore = "slow: cargo test --release smart2_hear_engines -- --ignored --nocapture"]
fn smart2_hear_engines() {
    let names = tunes("SMART2_TUNES", "before;after");
    let idles: Vec<f32> = list("SMART2_IDLE_R", "20,35,50,80");
    let crashes: Vec<f32> = list("SMART2_CRASH_R", "100,150,200");
    let kmhs: Vec<f32> = list("SMART2_KMH", "20,40,70");
    let mut jobs = Vec::new();
    for n in &names {
        for smart in [false, true] {
            for &r in &idles {
                jobs.push((n.clone(), smart, r, None));
            }
            for &r in &crashes {
                for &k in &kmhs {
                    jobs.push((n.clone(), smart, r, Some(k)));
                }
            }
        }
    }
    let out = pool(&jobs, |(n, smart, r, k)| {
        let d = engine_or_crash(tune_of(n), *r, *k, *smart);
        eprintln!("ENGINERUN {n} smart {smart} {r} m crash {k:?}: {d:?}");
        d
    });
    eprintln!(
        "ENGINE: what | runs | heard it | within aggro of the player (a crash) | within 4 m of the car | took hold | m nearer (mean) | falls | died stuck"
    );
    for (j, d) in jobs.iter().zip(&out) {
        let what = match j.3 {
            None => format!("{}, smart {}, idling {} m off", j.0, j.1, j.2),
            Some(k) => format!("{}, smart {}, a crash at {k} km/h {} m off", j.0, j.1, j.2),
        };
        eprintln!("ENGINE: {}", drawn_row(&what, &[*d]));
    }
}

// ---------------------------------------------------------------- the town

/// What one run in the town did.
#[derive(Clone, Copy, Debug, Default)]
struct Town {
    bites: u32,
    stuck: u32,
    falls: u32,
    made: u32,
    smart: u32,
    heard: u32,
    step_mean: f64,
    step_p99: f64,
    step_most: f64,
    smart_mean: f64,
    smart_most: f64,
    hear_mean: f64,
    hear_most: f64,
}

/// The town (seed `seed`) with its horde of `horde`, a quarter smart, the player standing where
/// they start, firing the rifle into the sky every `every` s (0: never); `secs` s, the stuck rule
/// live, the player put back after a bite.
fn town(seed: u32, tune: crate::smart::Tune, horde: usize, every: f32, secs: f32) -> Town {
    let mut g = Game::new(seed, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.smart_tune = tune;
    g.settings.v.0[settings::K::Horde as usize] = horde as f32;
    g.horde = horde;
    crate::tests::smart::set_share(&mut g, 0.25);
    g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Rifle));
    g.players[0].slot = 1;
    let spot = feet(&g).expect("the player stands");
    let mut o = Town::default();
    let mut seen: HashSet<BodyId> = HashSet::new();
    let mut falls: std::collections::HashMap<BodyId, u32> = std::collections::HashMap::new();
    let mut times = Vec::new();
    crate::smart::cost_taken();
    crate::hear::cost_taken();
    let said0 = g.watch.said.len();
    let every = (every / DT) as u64;
    for t in 0..(secs / DT) as u64 {
        let t0 = Instant::now();
        if every > 0 && t % every == every / 2 && g.players[0].mode == Mode::Walk {
            rifle_up(&mut g);
        } else {
            g.step();
        }
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
        o.bites += g
            .events
            .iter()
            .filter(|e| e["k"] == "bite" || e["k"] == "turning")
            .count() as u32;
        g.events.clear();
        if let Some(p) = feet(&g) {
            if p.distance(spot) > 1.5 && g.players[0].mode == Mode::Walk {
                put(&mut g, spot);
                if let Some(gun) = g.players[0].gun.as_mut() {
                    gun.mag = gun.mag.max(1);
                }
            }
        }
        if g.players[0].gun.is_none() && g.players[0].mode == Mode::Walk {
            g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Rifle));
            g.players[0].slot = 1;
        }
        for z in &g.zombies {
            let pelvis = z.body.parts[h::PELVIS];
            if seen.insert(pelvis) {
                o.made += 1;
                o.smart += z.wits.is_smart() as u32;
            }
            if let Some(b) = z.brain.as_ref() {
                falls.insert(pelvis, b.falls);
            }
        }
    }
    o.falls = falls.values().sum();
    o.heard = g.ears.log.iter().filter(|l| !l.3).count() as u32;
    o.stuck = g.watch.said[said0.min(g.watch.said.len())..]
        .iter()
        .filter(|v| matches!(v.who, stuck::Who::Zombie(_)))
        .count() as u32;
    let n = times.len().max(1) as f64;
    o.step_mean = times.iter().sum::<f64>() / n;
    o.step_most = times.iter().copied().fold(0.0, f64::max);
    let mut sorted = times.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    o.step_p99 = sorted[((sorted.len() as f64 * 0.99) as usize).min(sorted.len() - 1)];
    (o.smart_most, o.smart_mean) = crate::smart::cost_taken();
    (o.hear_most, o.hear_mean) = crate::hear::cost_taken();
    o
}

/// The town with a quarter smart, before and after (`SMART2_TUNES`): seeds 1987, 7 and 2026, its
/// horde of 6 (`SMART2_HORDE`), the player standing, firing the rifle every 15 s or not
/// (`SMART2_EVERY`, "0,15"); 180 s.
#[test]
#[ignore = "slow: cargo test --release smart2_town -- --ignored --nocapture"]
fn smart2_town() {
    let names = tunes("SMART2_TUNES", "before;after");
    let seeds: Vec<u32> = list("SMART2_SEEDS", "1987,7,2026");
    let hordes: Vec<usize> = list("SMART2_HORDE", "6");
    let everys: Vec<f32> = list("SMART2_EVERY", "0,15");
    let secs: f32 = list("SMART2_SECS", "180")[0];
    let mut jobs = Vec::new();
    for &horde in &hordes {
        for &every in &everys {
            for n in &names {
                for &seed in &seeds {
                    jobs.push((n.clone(), seed, horde, every));
                }
            }
        }
    }
    let out = pool(&jobs, |(n, seed, horde, every)| {
        let o = town(*seed, tune_of(n), *horde, *every, secs);
        eprintln!("TOWNRUN {n} seed {seed} horde {horde} shots every {every} s: {o:?}");
        o
    });
    eprintln!(
        "TOWN: horde | shots every s | tune | zombies made (smart) | bites | died stuck | falls | heard | step ms mean / 99th / most (wall) | smart µs mean / most (CPU) | hear µs mean / most (CPU)"
    );
    for &horde in &hordes {
        for &every in &everys {
            for n in &names {
                let v: Vec<&Town> = jobs
                    .iter()
                    .zip(&out)
                    .filter(|(j, _)| j.0 == *n && j.2 == horde && j.3 == every)
                    .map(|(_, o)| o)
                    .collect();
                let k = v.len().max(1) as f64;
                eprintln!(
                    "TOWN: {horde} | {every} | {n} | {} ({}) | {} | {} | {} | {} | {:.2} / {:.2} / {:.1} | {:.0} / {:.0} | {:.0} / {:.0}",
                    v.iter().map(|o| o.made).sum::<u32>(),
                    v.iter().map(|o| o.smart).sum::<u32>(),
                    v.iter().map(|o| o.bites).sum::<u32>(),
                    v.iter().map(|o| o.stuck).sum::<u32>(),
                    v.iter().map(|o| o.falls).sum::<u32>(),
                    v.iter().map(|o| o.heard).sum::<u32>(),
                    v.iter().map(|o| o.step_mean).sum::<f64>() / k,
                    v.iter().map(|o| o.step_p99).sum::<f64>() / k,
                    v.iter().map(|o| o.step_most).fold(0.0, f64::max),
                    v.iter().map(|o| o.smart_mean).sum::<f64>() / k,
                    v.iter().map(|o| o.smart_most).fold(0.0, f64::max),
                    v.iter().map(|o| o.hear_mean).sum::<f64>() / k,
                    v.iter().map(|o| o.hear_most).fold(0.0, f64::max),
                );
            }
        }
    }
}

// ---------------------------------------------------------------- pictures

/// Pictures from above (`train/runs/smart2/`): a smart zombie's way to a player crossing in front
/// of it with and without intercepting; three smart ones after one player with and without the
/// ring; a horde in the town drawn by a rifle shot.
#[test]
#[ignore = "pictures: cargo test --release smart2_pictures -- --ignored --nocapture"]
fn smart2_pictures() {
    use crate::tests::prowl::Picture;
    // intercepting: the player crossing 8 m ahead from the left at 4.5 m/s
    let (off, pace) = (8.0, 4.5);
    let mut ways = Vec::new();
    for n in ["after+meet=0", "after"] {
        let mut tr = Vec::new();
        let c = crossing(
            tune_of(n),
            "walk-16_15-kerb",
            false,
            off,
            -1.0,
            pace,
            0.0,
            Some(&mut tr),
        );
        eprintln!("PIC cross {n}: {c:?}");
        ways.push(tr);
    }
    let floor = |pic: &mut Picture| {
        for p in pic.rgb.iter_mut() {
            *p = [24, 26, 32];
        }
    };
    let grid = |pic: &mut Picture, lo: Vec3, hi: Vec3| {
        let mut x = lo.x.ceil();
        while x < hi.x {
            pic.line(
                Vec3::new(x, 0.0, lo.z),
                Vec3::new(x, 0.0, hi.z),
                0.02,
                [40, 42, 50],
            );
            x += 5.0;
        }
        let mut z = lo.z.ceil();
        while z < hi.z {
            pic.line(
                Vec3::new(lo.x, 0.0, z),
                Vec3::new(hi.x, 0.0, z),
                0.02,
                [40, 42, 50],
            );
            z += 5.0;
        }
    };
    let (lo, hi) = (
        AT + Vec3::new(-34.0, 0.0, -6.0),
        AT + Vec3::new(34.0, 0.0, 16.0),
    );
    let mut pic = Picture::new(lo.x, lo.z, hi.x, hi.z, 14.0);
    floor(&mut pic);
    grid(&mut pic, lo, hi);
    pic.line(
        AT + Vec3::new(-30.0, 0.0, off),
        AT + Vec3::new(30.0, 0.0, off),
        0.12,
        [255, 255, 255],
    );
    for (k, tr) in ways.iter().enumerate() {
        let c = if k == 0 {
            [235, 120, 90]
        } else {
            [60, 230, 255]
        };
        for w in tr.windows(2) {
            pic.line(w[0].0, w[1].0, 0.18, c);
        }
        // (where the player was every two seconds, and the zombie then)
        for (i, (z, p)) in tr.iter().enumerate() {
            if i % 8 == 0 && k == 1 {
                pic.dot(*p, 0.35, [255, 255, 255]);
                pic.line(*z, *p, 0.04, [120, 140, 160]);
            }
        }
    }
    pic.dot(AT, 0.5, [255, 210, 60]);
    eprintln!("PICTURE {}", save(&pic, "intercept").display());
    // surrounding: three from the north abreast, off and the ring
    for n in ["after+surround=off", "after"] {
        let mut tr = Vec::new();
        let p = pack(tune_of(n), PI / 2.0, true, Some(&mut tr));
        eprintln!("PIC pack {n}: took {:?} came {:?}", p.took, p.came);
        let (lo, hi) = (
            AT + Vec3::new(-16.0, 0.0, -14.0),
            AT + Vec3::new(16.0, 0.0, 34.0),
        );
        let mut pic = Picture::new(lo.x, lo.z, hi.x, hi.z, 16.0);
        floor(&mut pic);
        grid(&mut pic, lo, hi);
        let cs = [[235, 120, 90], [120, 220, 120], [60, 200, 255]];
        for (k, t) in tr.iter().enumerate() {
            for w in t.windows(2) {
                pic.line(w[0], w[1], 0.16, cs[k]);
            }
            if let Some(e) = t.last() {
                pic.dot(*e, 0.4, cs[k]);
            }
        }
        pic.dot(AT, 0.45, [255, 255, 255]);
        let name = if n.contains("off") {
            "surround-off"
        } else {
            "surround-ring"
        };
        eprintln!("PICTURE {}", save(&pic, name).display());
    }
    // a horde drawn by a shot: twelve town zombies 90 to 170 m round the player, a quarter smart,
    // a rifle shot at 3 s; 120 s
    let mut g = town_quiet(1987, tune_of("after"));
    let you = feet(&g).unwrap();
    let mut placed = Vec::new();
    for r in [95.0, 130.0, 165.0] {
        for p in hidden_places(&mut g, you, r, 30.0) {
            placed.push(p);
        }
    }
    let mut zs = Vec::new();
    for (k, p) in placed.iter().enumerate().take(14) {
        let z = zombie(&mut g, *p, 0.0, "walk-16_15-kerb");
        if k % 4 == 1 {
            g.zombies[z].wits = crate::smart::Wits::smart();
        }
        // (by its pelvis: the dead are taken out of the list as remains)
        zs.push(g.zombies[z].body.parts[h::PELVIS]);
    }
    let mut tr: Vec<Vec<Vec3>> = vec![Vec::new(); zs.len()];
    for t in 0..(120.0 / DT) as u64 {
        if t == (3.0 / DT) as u64 {
            rifle_up(&mut g);
        } else {
            g.step();
        }
        if feet(&g).is_some_and(|p| p.distance(you) > 1.0) && g.players[0].mode == Mode::Walk {
            put(&mut g, you);
        }
        if t % 15 == 0 {
            for (k, &body) in zs.iter().enumerate() {
                let alive = g
                    .zombies
                    .iter()
                    .any(|z| z.body.parts[h::PELVIS] == body && z.brain.is_some());
                if let Some((p, _)) = pose(&g.world, body).filter(|_| alive) {
                    tr[k].push(p);
                }
            }
        }
    }
    let heard = g.ears.log.iter().filter(|l| !l.3).count();
    let passed = g.ears.log.iter().filter(|l| l.3).count();
    eprintln!(
        "PIC horde: {} zombies, heard {heard}, passed on {passed}",
        zs.len()
    );
    let (lo, hi) = (you - Vec3::splat(180.0), you + Vec3::splat(180.0));
    let mut pic = crate::tests::prowl::town_picture(&mut g, lo.x, lo.z, hi.x, hi.z, 3.0, false);
    for (k, t) in tr.iter().enumerate() {
        let c = if k % 4 == 1 {
            [60, 230, 255]
        } else {
            [235, 120, 90]
        };
        for w in t.windows(2) {
            pic.line(w[0], w[1], 0.6, c);
        }
        if let Some(s) = t.first() {
            pic.dot(*s, 1.6, c);
        }
    }
    pic.dot(you, 2.2, [255, 255, 255]);
    eprintln!("PICTURE {}", save(&pic, "horde-drawn-by-a-shot").display());
}
