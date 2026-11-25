//! The bats (D-181): where they roost and that it is dark there, asleep; out at night round the
//! lamps and home before the moon rises; a player near, a shot, a car's door bursting them out; a
//! hit killing one; what they cost.

use super::*;
use crate::bats::{Doing, Home, flight};

/// A game with bats, one player at `at` (or where players start), the horde taken away, stepped
/// once.
fn game(at: Option<Vec3>) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.bats.on = true;
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    // (the horde away and the spiders still: nobody bites the player standing about)
    super::smart::clear(&mut g);
    g.step();
    if let Some(p) = at {
        super::smart::put(&mut g, p);
    }
    g
}

fn counts(g: &Game) -> String {
    let n = g.bats_count();
    format!(
        "hanging {} inside {} flying {} holding {} dead {} gone {}",
        n[0], n[1], n[2], n[3], n[4], n[5]
    )
}

/// Where they roost: every colony's spots on ground the light map calls dark, hanging still and
/// asleep a second after the first step.
#[test]
fn bats_roost_in_the_dark_asleep() {
    let mut g = game(Some(Vec3::new(0.0, 0.0, -40.0)));
    // (by day, all at home)
    g.sun.as_mut().unwrap().on_at = Some(g.tick);
    for _ in 0..120 {
        g.step();
    }
    let n = g.bats.list.len();
    println!(
        "BATS {n} bats, {} colonies, {} spots, {} cars hold some; {}",
        g.bats.colonies.len(),
        g.bats.spots.len(),
        g.bats.cars.len(),
        counts(&g)
    );
    for (c, col) in g.bats.colonies.iter().enumerate() {
        let spots: Vec<&crate::bats::Spot> =
            g.bats.spots.iter().filter(|s| s.colony == c).collect();
        let lit = spots
            .iter()
            .map(|s| g.den.light.at(s.at))
            .fold(0.0f32, f32::max);
        println!(
            "BATS colony {c} {} at ({:.1}, {:.1}, {:.1}): {} spots, ground lit at most {lit:.3}",
            col.place,
            col.at.x,
            col.at.y,
            col.at.z,
            spots.len()
        );
        assert!(lit < dark::DARK, "colony {c} is on lit ground ({lit})");
    }
    assert!(
        g.bats.colonies.len() >= 4,
        "colonies under the bridge and in the alleys"
    );
    let hanging: Vec<usize> = (0..n)
        .filter(|&i| g.bats.list[i].doing == Doing::Hang)
        .collect();
    let asleep = hanging
        .iter()
        .filter(|&&i| {
            g.bats.list[i]
                .body
                .is_some_and(|b| g.world.body(b).is_ok_and(|b| !b.is_active()))
        })
        .count();
    println!("BATS hanging {} of which asleep {asleep}", hanging.len());
    assert_eq!(asleep, hanging.len(), "every bat that hangs sleeps");
    assert!(
        g.bats
            .list
            .iter()
            .any(|b| matches!(b.home, Home::Hulk(_)) && b.doing == Doing::Inside)
    );
}

/// Out all night (the owner: "bats should be out all night, maybe most active during darkest part
/// of the night, and go away during sun"; then "keep the bats for now, but let's keep a close eye on
/// impact"): with a player 12 m south of the bridge, about a third of the bats within `OUT_NEAR`
/// out while the moon is up, nearly all of them (at most `MOST_OUT`) once it sets, circling the
/// lamps, none killed by a wall or the ground; the sun sends them all home, hanging asleep; it set,
/// they pour out at once.
#[test]
fn bats_out_all_night_busiest_in_the_dark_home_to_the_sun() {
    let me = Vec3::new(10.0, 0.0, 262.0);
    let mut g = game(Some(me));
    g.settings.moon = 0.2;
    // (those that may go out: hanging within reach of the player)
    let near = (0..g.bats.list.len())
        .filter(|&i| {
            matches!(g.bats.list[i].home, Home::Spot(_) | Home::Hulk(_))
                && g.bat_at(i).is_some_and(|p| p.distance(me) < 120.0)
        })
        .count();
    let out = |g: &Game| {
        let n = g.bats_count();
        n[2] + n[3]
    };
    let stats = |g: &mut Game, secs: usize, low: &mut f32, lamp_d: &mut Vec<f32>| {
        let mut most = 0;
        let mut sum = 0usize;
        for _ in 0..secs {
            for _ in 0..60 {
                g.step();
            }
            most = most.max(out(g));
            sum += out(g);
            for b in &g.bats.list {
                if b.doing == Doing::Fly
                    && let Some((p, _)) = b.body.and_then(|x| pose(&g.world, x))
                {
                    *low = low.min(p.y - g.floor_at(p.x, p.z, p.y));
                    if let Some(l) = g.bats.flocks.get(&b.flock).and_then(|f| f.lamp)
                        && b.goal == crate::bats::Goal::Lamp
                    {
                        lamp_d.push(p.with_y(0.0).distance(l.with_y(0.0)));
                    }
                }
            }
        }
        (most, sum as f32 / secs as f32)
    };
    let (mut low, mut lamp_d) = (f32::MAX, Vec::new());
    // the moon up (it stays up through these 30 s)
    let (most_up, moon_up) = stats(&mut g, 30, &mut low, &mut lamp_d);
    println!(
        "BATS under the moon: {moon_up:.1} out on average (most {most_up}) of the {near} within reach of the player; {}",
        counts(&g)
    );
    // the moon set: the darkest
    g.settings.moon = crate::bats::MOON_SETS;
    let (most, dark) = stats(&mut g, 60, &mut low, &mut lamp_d);
    lamp_d.sort_by(f32::total_cmp);
    let med = lamp_d.get(lamp_d.len() / 2).copied().unwrap_or(f32::NAN);
    println!(
        "BATS the moon down: {dark:.1} out on average, most {most}; lowest {low:.2} m over the ground; from their lamp circling, median {med:.1} m; deaths {}; {:.1} µs a tick on the bats",
        g.bats.deaths,
        g.bats.spent as f64 / g.bats.ticks.max(1) as f64 / 1000.0,
    );
    // the sun: all home
    g.sun.as_mut().unwrap().on_at = Some(g.tick);
    let mut home = None;
    for t in 0..(90 * 60) {
        g.step();
        if home.is_none() && out(&g) == 0 {
            home = Some(t);
        }
    }
    let asleep = g
        .bats
        .list
        .iter()
        .filter(|b| {
            b.doing == Doing::Hang
                && b.body
                    .is_some_and(|x| g.world.body(x).is_ok_and(|b| !b.is_active()))
        })
        .count();
    let hanging = g.bats_count()[0];
    println!(
        "BATS the sun up: all home {:.1} s after; {}; of {hanging} hanging {asleep} asleep; home again {}",
        home.map_or(f32::NAN, |t| t as f32 * DT),
        counts(&g),
        g.bats.home_again
    );
    // (any still out, as they are)
    for (i, b) in g.bats.list.iter().enumerate() {
        if matches!(b.doing, Doing::Fly | Doing::Grab(_))
            && let Some((p, _)) = b.body.and_then(|x| pose(&g.world, x))
        {
            let (come, spot) = match b.home {
                Home::Spot(k) => (g.bats.spots[k].come, g.bats.spots[k].at),
                _ => (Vec3::ZERO, Vec3::ZERO),
            };
            println!(
                "BATS still out {i}: {:?} home {:?} goal {:?} at ({:.1}, {:.1}, {:.1}), {:.1} m from where it comes in, {:.1} from its spot",
                b.doing,
                b.home,
                b.goal,
                p.x,
                p.y,
                p.z,
                p.distance(come),
                p.distance(spot)
            );
        }
    }
    // the sun set (the moon up again by now): they pour out
    g.sun.as_mut().unwrap().on_at = None;
    let mut poured = Vec::new();
    for _ in 0..8 {
        for _ in 0..60 {
            g.step();
        }
        poured.push(out(&g));
    }
    println!("BATS the sun set: out each second after {poured:?}");
    assert!(
        most_up <= crate::bats::MOST_OUT && most <= crate::bats::MOST_OUT,
        "never more than the most in the air"
    );
    assert!(
        moon_up > near.min(crate::bats::MOST_OUT) as f32 * 0.15,
        "some out under the moon"
    );
    assert!(
        dark > near.min(crate::bats::MOST_OUT) as f32 * 0.7,
        "nearly all that may in the dark"
    );
    assert!(dark > moon_up * 1.8, "busiest in the dark");
    assert_eq!(g.bats.deaths, 0, "none killed by a wall or the ground");
    assert!(home.is_some(), "all home under the sun");
    assert_eq!(asleep, hanging, "every one home hangs asleep");
    assert!(
        poured[2] as f32 >= moon_up * 0.6,
        "they pour out as the sun sets"
    );
}

/// Keeping an eye on what they cost (the owner: "keep the bats for now, but let's keep a close eye
/// on impact"): a player 12 m south of the bridge at moon-down, the same game with and without bats,
/// stepped in turn: the bats' own time a tick under `MOST_MS`, their share of the snapshot to one
/// page under `MOST_KB`; the step's mean and 99th centile with and without them printed.
#[test]
fn bats_impact_is_kept_small() {
    const MOST_MS: f64 = 0.3;
    const MOST_KB: f64 = 10.0;
    let make = |bats: bool| {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.bats.on = bats;
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        super::smart::clear(&mut g);
        g.step();
        super::smart::put(&mut g, Vec3::new(10.0, 0.0, 262.0));
        g.settings.moon = 0.7;
        g
    };
    let mut games = [make(false), make(true)];
    for g in games.iter_mut() {
        for _ in 0..(15 * 60) {
            g.step();
        }
        g.bats.spent = 0;
        g.bats.ticks = 0;
    }
    let mut times: [Vec<u64>; 2] = Default::default();
    let (mut bytes, mut snaps, mut flying) = ([0usize; 2], [0usize; 2], 0usize);
    let (blocks, block) = (6, 300);
    for _ in 0..blocks {
        for (k, g) in games.iter_mut().enumerate() {
            for t in 0..block {
                let t0 = Instant::now();
                g.step();
                times[k].push(t0.elapsed().as_nanos() as u64);
                if g.tick % SNAPSHOT_EVERY == 0 {
                    bytes[k] += g.snapshot(false).len();
                    snaps[k] += 1;
                }
                if k == 1 && t % 60 == 0 {
                    flying += g.bats_count()[2];
                }
            }
        }
    }
    let kb = |k: usize| bytes[k] as f64 / snaps[k].max(1) as f64 * 30.0 / 1000.0;
    let share = kb(1) - kb(0);
    let own = games[1].bats.spent as f64 / games[1].bats.ticks.max(1) as f64 / 1e6;
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    for (k, name) in ["no bats", "bats"].iter().enumerate() {
        let v = &mut times[k];
        v.sort_unstable();
        let mean = v.iter().sum::<u64>() as f64 / v.len() as f64 / 1e6;
        println!(
            "BATS impact, {name}: the step {mean:.2} ms mean, {:.2} 99th centile; snapshots {:.1} kB/s",
            v[v.len() * 99 / 100] as f64 / 1e6,
            kb(k)
        );
    }
    println!(
        "BATS impact: {} bats, {:.1} on the wing on average; their own {own:.3} ms a tick (at most {MOST_MS}); their snapshot share {share:.1} kB/s (at most {MOST_KB}); the machine's load {}",
        games[1].bats.list.len(),
        flying as f32 / (blocks * block / 60) as f32,
        load.split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ")
    );
    assert!(own < MOST_MS, "the bats' own time a tick: {own:.3} ms");
    assert!(share < MOST_KB, "the bats' snapshot share: {share:.1} kB/s");
}

/// A burst is heard (D-179's hearing): its reach by how many burst, and a zombie 25 m from a colony
/// with nobody in its sight goes to it when the colony bursts.
#[test]
fn a_burst_of_bats_is_heard_by_zombies() {
    let mut g = game(Some(Vec3::new(0.0, 0.0, 120.0)));
    g.sun.as_mut().unwrap().on_at = Some(g.tick);
    for n in [1, 4, 7, 10] {
        let r = g.reach_of("bats", &json!({ "n": n })).map_or(0.0, |r| r.0);
        println!("BATS a burst of {n}: heard {r:.1} m");
    }
    let (c, at) = bridge_colony(&g);
    let n0 = hanging_in(&g, c);
    let feet = Vec3::new(at.x + 25.0, 0.0, at.z - 6.0);
    let yaw = 0.0;
    g.spawn_zombie(feet.with_y(g.floor_at(feet.x, feet.z, 3.0)), yaw)
        .expect("a zombie");
    for _ in 0..60 {
        g.step();
    }
    let z = g.zombies.len() - 1;
    let pelvis = g.zombies[z].body.parts[0];
    let far0 =
        pose(&g.world, pelvis).map_or(f32::NAN, |p| p.0.with_y(0.0).distance(at.with_y(0.0)));
    g.disturb(at, 1.0, "a test");
    for _ in 0..(12 * 60) {
        g.step();
    }
    let heard = g.ears.log.iter().any(|e| e.1 == pelvis && e.2 == "bats");
    let far1 =
        pose(&g.world, pelvis).map_or(f32::NAN, |p| p.0.with_y(0.0).distance(at.with_y(0.0)));
    println!(
        "BATS colony {c} ({n0}) burst: the zombie heard it {heard}, {far0:.1} m from the colony before, {far1:.1} m 12 s after"
    );
    assert!(heard, "the zombie heard the burst");
    assert!(far1 < far0 - 5.0, "and went toward it");
}

/// The first colony under the bridge and the ground under it.
fn bridge_colony(g: &Game) -> (usize, Vec3) {
    let c = g
        .bats
        .colonies
        .iter()
        .position(|c| c.place == "under the bridge")
        .expect("a colony under the bridge");
    (c, g.bats.colonies[c].at)
}

/// Bats of colony `c` that hang.
fn hanging_in(g: &Game, c: usize) -> usize {
    g.bats
        .list
        .iter()
        .filter(|b| {
            b.doing == Doing::Hang && matches!(b.home, Home::Spot(k) if g.bats.spots[k].colony == c)
        })
        .count()
}

/// By day (the moon up), a player walking in under a colony bursts it out; they circle while the
/// player is there and, the player gone, are home hanging and asleep again.
#[test]
fn bats_burst_when_a_player_comes_near_and_go_back() {
    let mut g = game(Some(Vec3::new(0.0, 0.0, 200.0)));
    // (by day: the sun up)
    g.sun.as_mut().unwrap().on_at = Some(g.tick);
    for _ in 0..60 {
        g.step();
    }
    let (c, at) = bridge_colony(&g);
    let n0 = hanging_in(&g, c);
    // (the player walks in from 30 m off, out of their hearing, to 3 m from under it: a setup for
    // the senses of spawnzs2, where bats hear a player coming near rather than know of one set down
    // there; the bar as it was, half out within 4 s of their coming)
    let goal = at.with_y(0.0) + Vec3::new(0.0, 0.0, -3.0);
    // (from whichever way the ground to it is open: nothing at knee or chest height along the 30 m,
    // across a body's width)
    let open = |g: &Game, from: Vec3| {
        let side = (goal - from).with_y(0.0).normalize_or_zero().cross(Vec3::Y) * 0.35;
        [0.25f32, 0.4, 1.3].iter().all(|&h| {
            [-1.0f32, 0.0, 1.0].iter().all(|&k| {
                let a = from.with_y(g.floor_at(from.x, from.z, 3.0) + h) + side * k;
                let b = goal.with_y(g.floor_at(goal.x, goal.z, 3.0) + h) + side * k;
                let ray = oxijolt::RayCast::new(v3(a), (b - a).into());
                g.world
                    .cast_ray(&ray, &QueryFilter::new())
                    .ok()
                    .flatten()
                    .is_none()
            })
        })
    };
    // (the ways in, the open ones first; one the player stalls on, 2 s without half a metre, is
    // given up for the next)
    let mut ways: Vec<Vec3> = [
        Vec3::new(0.0, 0.0, -30.0),
        Vec3::new(30.0, 0.0, 0.0),
        Vec3::new(-30.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 30.0),
    ]
    .into_iter()
    .map(|d| goal + d)
    .collect();
    ways.sort_by_key(|&p| !open(&g, p));
    let feet_of = |g: &Game| {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .unwrap_or(goal)
    };
    let mut first = None;
    let mut walked = 0u64;
    let mut arrived = None;
    let mut t = 0u64;
    let mut way = 0usize;
    let mut from = ways[0];
    super::smart::put(&mut g, from);
    let mut made = (feet_of(&g), 0u64);
    while arrived.is_none_or(|a| t < a + 240) && t < 120 * 60 {
        let feet = feet_of(&g);
        let d = (goal - feet).with_y(0.0);
        if arrived.is_none() && d.length() > 0.5 {
            if (feet - made.0).with_y(0.0).length() > 0.5 {
                made = (feet, t);
            } else if t > made.1 + 120 && way + 1 < ways.len() {
                way += 1;
                from = ways[way];
                super::smart::put(&mut g, from);
                made = (feet_of(&g), t);
                first = None;
            }
            g.players[0].input.yaw = (-d.x).atan2(-d.z);
            g.players[0].input.f = 1.0;
            walked += 1;
        } else {
            g.players[0].input.f = 0.0;
            arrived.get_or_insert(t);
        }
        g.step();
        if std::env::var("BATS_TRACE").is_ok() && t % 60 == 0 {
            eprintln!(
                "TRACE {:.0} s: feet {feet:?}, to go {:.1} m, from {from:?}",
                t as f32 * DT,
                d.length()
            );
        }
        if first.is_none() && hanging_in(&g, c) < n0 {
            first = Some(t);
        }
        t += 1;
    }
    let out = n0 - hanging_in(&g, c);
    let rel = |x: Option<u64>| match (x, arrived) {
        (Some(x), Some(a)) => (x as f32 - a as f32) * DT,
        _ => f32::NAN,
    };
    println!(
        "BATS a player walking in under colony {c} ({n0} hanging), {:.1} s walking: the first let go {:.2} s from their coming, {out} out 4 s after it; {}",
        walked as f32 * DT,
        rel(first),
        counts(&g)
    );
    assert!(arrived.is_some(), "the player came");
    assert!(out * 2 >= n0, "the colony burst out");
    // the player goes away; they come home
    super::smart::put(&mut g, Vec3::new(0.0, 0.0, 120.0));
    let mut home = None;
    for t in 0..(90 * 60) {
        g.step();
        if home.is_none() && hanging_in(&g, c) == n0 {
            home = Some(t);
        }
    }
    let asleep = g
        .bats
        .list
        .iter()
        .filter(|b| {
            b.doing == Doing::Hang
                && b.body
                    .is_some_and(|x| g.world.body(x).is_ok_and(|b| !b.is_active()))
        })
        .count();
    println!(
        "BATS the player gone: all {n0} home {:.1} s after; {}; asleep {asleep}; deaths {}",
        home.map_or(f32::NAN, |t| t as f32 * DT),
        counts(&g),
        g.bats.deaths
    );
    assert!(home.is_some(), "they all came home");
    assert_eq!(g.bats.deaths, 0);
}

/// A rifle shot 25 m from a colony bursts it out; a pistol's 60 m off does not.
#[test]
fn a_shot_near_bursts_a_colony() {
    let mut g = game(Some(Vec3::new(0.0, 0.0, 150.0)));
    g.sun.as_mut().unwrap().on_at = Some(g.tick);
    for _ in 0..30 {
        g.step();
    }
    let (c, at) = bridge_colony(&g);
    let n0 = hanging_in(&g, c);
    g.event(
        "shot",
        at.with_y(1.5) + Vec3::new(0.0, 0.0, -60.0),
        json!({"kind": "pistol"}),
    );
    for _ in 0..120 {
        g.step();
    }
    let far = n0 - hanging_in(&g, c);
    g.event(
        "shot",
        at.with_y(1.5) + Vec3::new(0.0, 0.0, -25.0),
        json!({"kind": "rifle"}),
    );
    for _ in 0..120 {
        g.step();
    }
    let near = n0 - hanging_in(&g, c);
    println!("BATS a pistol 60 m off: {far} of {n0} out; a rifle 25 m off: {near} out");
    assert_eq!(far, 0);
    assert!(near * 2 >= n0);
}

/// A door of a car that holds bats opened: they burst out over it and fly.
#[test]
fn a_car_door_opened_lets_its_bats_out() {
    let mut g = game(Some(Vec3::new(0.0, 0.0, -40.0)));
    g.sun.as_mut().unwrap().on_at = Some(g.tick);
    for _ in 0..30 {
        g.step();
    }
    let (slot, doors) = g.bats.cars.first().cloned().expect("a car holds bats");
    let mine: Vec<usize> = (0..g.bats.list.len())
        .filter(|&i| g.bats.list[i].home == Home::Car(slot))
        .collect();
    let inside = mine.len();
    let car = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    // (nobody standing in their way: the player well off)
    super::smart::put(&mut g, car + Vec3::new(0.0, 0.0, 12.0));
    g.step();
    assert!(g.open_door(slot, doors[0], None), "the door opens");
    for _ in 0..90 {
        g.step();
    }
    let out: Vec<Vec3> = mine
        .iter()
        .map(|&i| &g.bats.list[i])
        .filter(|b| b.doing == Doing::Fly)
        .filter_map(|b| b.body.and_then(|x| pose(&g.world, x)).map(|p| p.0))
        .collect();
    let up = out.iter().map(|p| p.y - car.y).fold(f32::MAX, f32::min);
    let off = out.iter().map(|p| p.distance(car)).fold(0.0, f32::max);
    println!(
        "BATS the {}'s door opened: {inside} were in it, {} flying 1.5 s on, lowest {up:.1} m over its middle, farthest {off:.1} m off; {}",
        g.vehs[slot].model,
        out.len(),
        counts(&g)
    );
    assert_eq!(out.len(), inside, "every one came out");
    assert!(g.bats.cars.iter().all(|c| c.0 != slot));
    assert_eq!(g.bats.deaths, 0);
}

/// A bat on the wing struck dies and falls: a pistol round's push, the sword's blade through one
/// hanging, a car at 50 km/h.
#[test]
fn a_hit_kills_a_bat_and_it_falls() {
    let mut g = game(Some(Vec3::new(0.0, 0.0, 250.0)));
    g.bats.all_out = true;
    for _ in 0..(8 * 60) {
        g.step();
    }
    let flying: Vec<usize> = (0..g.bats.list.len())
        .filter(|&i| g.bats.list[i].doing == Doing::Fly)
        .collect();
    assert!(!flying.is_empty());
    // a round's push (the pistol's) on one in flight
    let i = flying[0];
    let body = g.bats.list[i].body.unwrap();
    let (p, _) = pose(&g.world, body).unwrap();
    let push = crate::guns::Kind::Pistol.spec().push;
    g.knock(body, p, Vec3::X * push);
    g.step();
    let dead = matches!(g.bats.list[i].doing, Doing::Dead(_));
    let mut fell = 0.0;
    for _ in 0..(6 * 60) {
        g.step();
    }
    if let Some((q, _)) = pose(&g.world, body) {
        fell = p.y - q.y;
    }
    let ground = pose(&g.world, body).map_or(f32::NAN, |(q, _)| q.y - g.floor_at(q.x, q.z, q.y));
    println!(
        "BATS a pistol round's push ({push} N·s): dead {dead}, fell {fell:.1} m, {ground:.2} m over the ground 6 s on"
    );
    assert!(dead);
    assert!(ground < 0.3, "it lies on the ground");
    // the sword through one hanging
    g.bats.all_out = false;
    let j = (0..g.bats.list.len())
        .find(|&j| g.bats.list[j].doing == Doing::Hang)
        .or_else(|| {
            // (all out: one taken home now)
            None
        });
    if let Some(j) = j {
        let at = g.bat_at(j).unwrap();
        g.players[0].blade = Some(vec![
            at + Vec3::new(-0.5, 0.0, 0.0),
            at + Vec3::new(0.5, 0.0, 0.0),
        ]);
        g.blade_on_bats(0);
        g.players[0].blade = None;
        println!(
            "BATS the sword through one hanging: dead {}",
            matches!(g.bats.list[j].doing, Doing::Dead(_))
        );
        assert!(matches!(g.bats.list[j].doing, Doing::Dead(_)));
    }
    // a car at 50 km/h into one just in front of it
    let k = (0..g.bats.list.len())
        .find(|&k| g.bats.list[k].doing == Doing::Fly)
        .expect("one flying");
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let chassis = g.vehs[slot].built.chassis;
    let (cp, cq) = pose(&g.world, chassis).unwrap();
    let fwd = cq * Vec3::Z;
    let b = g.bats.list[k].body.unwrap();
    {
        let mut bb = g.world.body_mut(b).unwrap();
        let _ = bb.set_position(
            v3(cp + fwd * 3.2 + Vec3::Y * 0.4),
            oxijolt::Activation::Activate,
        );
        let _ = bb.set_linear_velocity(Vec3::ZERO.into());
    }
    g.bats.list[k].vel = Vec3::ZERO;
    for bd in std::iter::once(chassis).chain(g.vehs[slot].built.panels.iter().map(|p| p.body)) {
        if let Ok(mut bb) = g.world.body_mut(bd) {
            bb.activate();
            let _ = bb.set_linear_velocity((fwd * 50.0 / 3.6).into());
        }
    }
    let mut died = None;
    for t in 0..30 {
        g.step();
        if died.is_none() && matches!(g.bats.list[k].doing, Doing::Dead(_)) {
            died = Some(t);
        }
    }
    println!(
        "BATS a sedan at 50 km/h: dead {:?} ticks on; deaths {}",
        died, g.bats.deaths
    );
    assert!(died.is_some());
}

/// The bat's flight measured in an empty world: the force of a beat in still air and at speed,
/// level cruise, a tight circle, a drop off a hang.
#[test]
fn bat_flight_measured() {
    use flight::{Pilot, State};
    let w = flight::MASS * flight::G;
    for v in [0.0f32, 4.0, 6.0, 8.0] {
        let s = State {
            p: Vec3::ZERO,
            v: Vec3::new(0.0, 0.0, v),
            q: Quat::IDENTITY,
            w: Vec3::ZERO,
        };
        for (amp, a) in [(1.0f32, 0.3f32), (1.1, 0.5)] {
            let n = 120;
            let sum: Vec3 = (0..n)
                .map(|i| flight::forces(&s, i as f32 / n as f32, amp, a).total())
                .sum::<Vec3>()
                / n as f32;
            println!(
                "BATFLY a beat at {v} m/s, half stroke {amp} rad, twist {a} rad: up {:.3} N ({:.2} of its weight), along {:+.3} N",
                sum.y,
                sum.y / w,
                sum.z
            );
        }
    }
    let fly = |p0: Vec3,
               v0: Vec3,
               q0: Quat,
               secs: f32,
               wish: &dyn Fn(&State) -> Vec3|
     -> Vec<(State, f32, f32)> {
        let mut world = lab::world::new_world(0).unwrap();
        lab::world::floor(&mut world).unwrap();
        let body = world
            .create_body(
                &crate::bats::spread_shape().unwrap(),
                &BodySettings::new_dynamic()
                    .position(v3(p0))
                    .rotation(q0.into())
                    .linear_velocity(v0.into())
                    .mass(flight::MASS)
                    .linear_damping(0.0)
                    .angular_damping(0.05)
                    .motion_quality(MotionQuality::LinearCast),
            )
            .unwrap();
        let mut pilot = Pilot::new(0.0);
        let mut out = Vec::new();
        for _ in 0..(secs / DT) as usize {
            let b = world.body(body).unwrap();
            let s = State {
                p: Vec3::from(b.position()),
                v: Vec3::from(b.linear_velocity()),
                q: Quat::from(b.rotation()),
                w: Vec3::from(b.angular_velocity()),
            };
            let o = pilot.fly(&s, wish(&s), DT);
            let mut b = world.body_mut(body).unwrap();
            for (f, at) in o.forces {
                b.add_force_at_point(f.into(), v3(at)).unwrap();
            }
            b.add_force(o.drag.into()).unwrap();
            b.add_torque(o.torque.into()).unwrap();
            drop(b);
            let _ = world.step(DT).unwrap();
            out.push((s, pilot.amp, pilot.alpha));
        }
        out
    };
    let hold = |y: f32, s: &State| ((y - s.p.y) * 1.0).clamp(-3.0, 3.0);
    // level cruise at 6.5 m/s, 10 m up
    let run = fly(
        Vec3::new(0.0, 10.0, -80.0),
        Vec3::new(0.0, 0.0, 6.0),
        Quat::IDENTITY,
        12.0,
        &|s| Vec3::new(0.0, hold(10.0, s), 6.5),
    );
    let late = &run[run.len() / 2..];
    let sp = late.iter().map(|r| r.0.v.length()).sum::<f32>() / late.len() as f32;
    let (lo, hi) = late.iter().fold((f32::MAX, f32::MIN), |(a, b), r| {
        (a.min(r.0.p.y), b.max(r.0.p.y))
    });
    let amp = late.iter().map(|r| r.1).sum::<f32>() / late.len() as f32;
    println!(
        "BATFLY level: {sp:.2} m/s, {lo:.2} to {hi:.2} m up, half stroke {amp:.2} rad on average"
    );
    assert!((sp - 6.5).abs() < 0.5 && hi - lo < 0.5);
    // a circle of 4 m at 6 m/s round a point 8 m up
    let c = Vec3::new(0.0, 8.0, 0.0);
    let run = fly(
        Vec3::new(4.0, 8.0, 0.0),
        Vec3::new(0.0, 0.0, 6.0),
        Quat::IDENTITY,
        15.0,
        &move |s| {
            let d = (s.p - c).with_y(0.0);
            let r = d.length().max(0.1);
            let out = d / r;
            Vec3::Y.cross(out) * -6.0 + out * (4.0 - r) * 3.0 + Vec3::Y * hold(8.0, s)
        },
    );
    let late = &run[run.len() / 2..];
    let r = late
        .iter()
        .map(|x| (x.0.p - c).with_y(0.0).length())
        .sum::<f32>()
        / late.len() as f32;
    let bank = late
        .iter()
        .map(|x| (x.0.q * Vec3::Y).y.acos().to_degrees())
        .sum::<f32>()
        / late.len() as f32;
    let (lo, hi) = late.iter().fold((f32::MAX, f32::MIN), |(a, b), x| {
        (a.min(x.0.p.y), b.max(x.0.p.y))
    });
    let sp = late.iter().map(|x| x.0.v.length()).sum::<f32>() / late.len() as f32;
    println!(
        "BATFLY circling: {r:.2} m round at {sp:.2} m/s, banked {bank:.0} degrees, {lo:.2} to {hi:.2} m up"
    );
    assert!(r < 6.0 && hi - lo < 1.5);
    // let go of a hang 6.2 m up: how far it drops before it flies
    let run = fly(
        Vec3::new(0.0, 6.2, 0.0),
        Vec3::ZERO,
        flight::facing(Vec3::NEG_Y, Vec3::Z),
        6.0,
        &|s| Vec3::new(0.0, hold(6.0, s), 6.5),
    );
    let low = run.iter().map(|x| x.0.p.y).fold(f32::MAX, f32::min);
    let end = run.last().unwrap().0;
    println!(
        "BATFLY off a hang 6.2 m up: down to {low:.2} m, then {:.2} m up at {:.2} m/s 6 s on",
        end.p.y,
        end.v.length()
    );
    assert!(low > 2.0 && end.p.y > 5.0);
}

/// What they cost, all on the wing at once: the bats' own time a tick, the whole step's against the
/// same game without them, and the snapshot's bytes. `BATS_SCALES` (comma-separated) sets the
/// colonies', hulks' and cars' shares to measure (0 none).
#[test]
fn bats_cost_measured() {
    let scales: Vec<f32> = std::env::var("BATS_SCALES")
        .ok()
        .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![0.0, 1.0]);
    for scale in scales {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.bats.on = scale > 0.0;
        g.bats.scale = scale;
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        g.step();
        super::smart::put(&mut g, Vec3::new(0.0, 0.0, 200.0));
        g.bats.all_out = true;
        for _ in 0..(10 * 60) {
            g.step();
        }
        g.bats.spent = 0;
        g.bats.most = 0;
        g.bats.ticks = 0;
        g.bats.samples = Some(Vec::new());
        let (mut step_ns, mut bytes, mut snaps, mut flying, mut awake) =
            (0u128, 0usize, 0usize, 0usize, 0usize);
        let ticks = 20 * 60;
        for t in 0..ticks {
            let t0 = Instant::now();
            g.step();
            step_ns += t0.elapsed().as_nanos();
            if t % SNAPSHOT_EVERY as usize == 0 {
                bytes += g.snapshot(false).len();
                snaps += 1;
            }
            if t % 60 == 0 {
                flying += g.bats_count()[2];
                awake += g
                    .bats
                    .list
                    .iter()
                    .filter(|b| {
                        b.body
                            .is_some_and(|x| g.world.body(x).is_ok_and(|b| b.is_active()))
                    })
                    .count();
            }
        }
        let secs = ticks / 60;
        let mut v = g.bats.samples.take().unwrap_or_default();
        v.sort_unstable();
        // (the thread's own time on the CPU over the same ticks, its reading's cost taken off)
        let mut c = std::mem::take(&mut g.bats.cpu);
        c.sort_unstable();
        let reading = {
            let a = crate::smart::cpu_ns();
            let b = crate::smart::cpu_ns();
            b.saturating_sub(a) as f64 / 1000.0
        };
        let cpct = |p: f64| {
            c.get(((c.len() as f64 * p) as usize).min(c.len().saturating_sub(1)))
                .map_or(0.0, |&x| x as f64 / 1000.0 - reading)
        };
        let cmean =
            c.iter().map(|&x| x as f64).sum::<f64>() / c.len().max(1) as f64 / 1000.0 - reading;
        let pct = |p: f64| {
            v.get(((v.len() as f64 * p) as usize).min(v.len().saturating_sub(1)))
                .map_or(0.0, |&x| x as f64 / 1000.0)
        };
        println!(
            "BATS cost at {scale}: {} bats, {:.0} on the wing and {:.0} awake on average; the bats {:.1} µs a tick (median {:.0}, 99th centile {:.0}, most {:.0}), on the CPU {:.1} µs (median {:.0}, 99th centile {:.0}); the step {:.2} ms; snapshots {:.1} kB/s",
            g.bats.list.len(),
            flying as f32 / secs as f32,
            awake as f32 / secs as f32,
            g.bats.spent as f64 / g.bats.ticks.max(1) as f64 / 1000.0,
            pct(0.5),
            pct(0.99),
            g.bats.most as f64 / 1000.0,
            cmean,
            cpct(0.5),
            cpct(0.99),
            step_ns as f64 / ticks as f64 / 1e6,
            bytes as f64 / snaps as f64 * 30.0 / 1000.0
        );
    }
}

/// A trace of one colony's bats out and home (`BATS_TRACE=colony`), for looking at, not a check.
#[test]
fn bats_trace() {
    let Ok(c) = std::env::var("BATS_TRACE") else {
        return;
    };
    let c: usize = c.parse().unwrap_or(0);
    let mut g = game(Some(Vec3::new(0.0, 0.0, 250.0)));
    g.settings.moon = 0.7;
    let members: Vec<usize> = (0..g.bats.list.len())
        .filter(|&i| matches!(g.bats.list[i].home, Home::Spot(k) if g.bats.spots[k].colony == c))
        .collect();
    let secs: f32 = std::env::var("BATS_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30.0);
    for t in 0..((secs + 40.0) * 60.0) as usize {
        if t == (secs * 60.0) as usize {
            g.sun.as_mut().unwrap().on_at = Some(g.tick);
            println!("TRACE the sun up");
        }
        g.step();
        if t % 30 == 0 {
            for &i in members.iter().take(5) {
                let b = &g.bats.list[i];
                let s = b.body.and_then(|x| {
                    g.world
                        .body(x)
                        .ok()
                        .map(|bb| (Vec3::from(bb.position()), Vec3::from(bb.linear_velocity())))
                });
                let (come, spot) = match b.home {
                    Home::Spot(k) => (g.bats.spots[k].come, g.bats.spots[k].at),
                    _ => (Vec3::ZERO, Vec3::ZERO),
                };
                let lamp = g.bats.flocks.get(&b.flock).and_then(|f| f.lamp);
                if let Some((p, v)) = s {
                    println!(
                        "TRACE {:5.1} bat {i}: {:?} {:?} p ({:6.1} {:5.2} {:6.1}) |v| {:4.1} vy {:+4.1} amp {:.2} a {:.2} avoid ({:+4.1} {:+4.1} {:+4.1}) low {:.1} to come {:5.1} to spot {:5.1} lamp {:?} swoop {}",
                        t as f32 / 60.0,
                        b.doing,
                        b.goal,
                        p.x,
                        p.y,
                        p.z,
                        v.length(),
                        v.y,
                        b.pilot.amp,
                        b.pilot.alpha,
                        b.avoid.x,
                        b.avoid.y,
                        b.avoid.z,
                        b.low,
                        p.distance(come),
                        p.distance(spot),
                        lamp.map(|l| (
                            l.x.round(),
                            l.y.round(),
                            l.z.round(),
                            p.with_y(0.0).distance(l.with_y(0.0)).round()
                        )),
                        b.swoop
                    );
                } else {
                    println!("TRACE {:5.1} bat {i}: {:?}", t as f32 / 60.0, b.doing);
                }
            }
        }
    }
    println!("TRACE end: {}; deaths {}", counts(&g), g.bats.deaths);
}

/// A trace of a bat set down on the ground at `BATS_GROUND=x,z` (its home its own), for looking at.
#[test]
fn bats_ground_trace() {
    let Ok(at) = std::env::var("BATS_GROUND") else {
        return;
    };
    let v: Vec<f32> = at.split(',').filter_map(|x| x.parse().ok()).collect();
    let mut g = game(Some(Vec3::new(0.0, 0.0, 120.0)));
    g.sun.as_mut().unwrap().on_at = Some(g.tick);
    for _ in 0..30 {
        g.step();
    }
    let i = (0..g.bats.list.len())
        .find(|&i| matches!(g.bats.list[i].home, Home::Hulk(_)))
        .unwrap();
    let p = Vec3::new(v[0], g.floor_at(v[0], v[1], 5.0) + 0.1, v[1]);
    g.bat_out_for_test(i, p);
    for t in 0..(20 * 60) {
        g.step();
        if t % 15 == 0 {
            let b = &g.bats.list[i];
            if let Some(body) = b.body
                && let Ok(bb) = g.world.body(body)
            {
                let q = Quat::from(bb.rotation());
                println!(
                    "GROUND {:5.2} {:?} {:?} p {:?} v {:?} up {:?} amp {:.2} a {:.2} avoid {:?} low {:.1} unstick {:?} sprang {}",
                    t as f32 / 60.0,
                    b.doing,
                    b.goal,
                    Vec3::from(bb.position()),
                    Vec3::from(bb.linear_velocity()),
                    q * Vec3::Y,
                    b.pilot.amp,
                    b.pilot.alpha,
                    b.avoid,
                    b.low,
                    b.unstick,
                    b.sprang
                );
            }
        }
    }
}

/// The server's step with no bats, with every bat at home asleep (the sun up), and with every bat
/// on the wing (the moon down, all out), three games of the same town side by side, stepped in turn
/// a block at a time so the machine's load falls on all three alike: the step's time (mean, median,
/// 99th centile, wall clock), the bats' own share, and the snapshot's bytes a second to one page.
/// `BATS_BLOCKS` blocks of `BATS_BLOCK` ticks each (8 of 300).
#[test]
fn bats_step_cost_measured() {
    let blocks: usize = std::env::var("BATS_BLOCKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let block: usize = std::env::var("BATS_BLOCK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let make = |bats: bool, sun: bool, out: bool| {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.bats.on = bats;
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        super::smart::clear(&mut g);
        g.step();
        super::smart::put(&mut g, Vec3::new(0.0, 0.0, 250.0));
        if sun {
            g.sun.as_mut().unwrap().on_at = Some(g.tick);
        }
        g.bats.all_out = out;
        g
    };
    let mut games = [
        make(false, false, false),
        make(true, true, false),
        make(true, false, true),
    ];
    let names = ["no bats", "all at home asleep", "all on the wing"];
    // (settled: the flyers out, the roosting ones asleep)
    for g in games.iter_mut() {
        for _ in 0..(12 * 60) {
            g.step();
        }
        g.bats.spent = 0;
        g.bats.ticks = 0;
    }
    let mut times: [Vec<u64>; 3] = Default::default();
    let mut bytes = [0usize; 3];
    let mut snaps = [0usize; 3];
    let mut flying = [0usize; 3];
    let mut awake = [0usize; 3];
    let load0 = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    for _ in 0..blocks {
        for (k, g) in games.iter_mut().enumerate() {
            for t in 0..block {
                let t0 = Instant::now();
                g.step();
                times[k].push(t0.elapsed().as_nanos() as u64);
                if g.tick % SNAPSHOT_EVERY == 0 {
                    bytes[k] += g.snapshot(false).len();
                    snaps[k] += 1;
                }
                if t % 60 == 0 {
                    flying[k] += g.bats_count()[2];
                    awake[k] += g
                        .bats
                        .list
                        .iter()
                        .filter(|b| {
                            b.body
                                .is_some_and(|x| g.world.body(x).is_ok_and(|b| b.is_active()))
                        })
                        .count();
                }
            }
        }
    }
    let load1 = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    println!(
        "BATS step cost: the machine's load {} then {}",
        load0
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" "),
        load1
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ")
    );
    let samples = (blocks * block / 60).max(1);
    for k in 0..3 {
        let v = &mut times[k];
        v.sort_unstable();
        let at = |p: f64| v[((v.len() as f64 * p) as usize).min(v.len() - 1)] as f64 / 1e6;
        let mean = v.iter().sum::<u64>() as f64 / v.len() as f64 / 1e6;
        let g = &games[k];
        println!(
            "BATS step cost, {}: {} bats, {:.1} on the wing, {:.0} of their bodies awake; the step {mean:.2} ms mean, {:.2} median, {:.2} 99th centile; the bats' own {:.3} ms a tick; snapshots {:.1} kB/s",
            names[k],
            g.bats.list.len(),
            flying[k] as f32 / samples as f32,
            awake[k] as f32 / samples as f32,
            at(0.5),
            at(0.99),
            g.bats.spent as f64 / g.bats.ticks.max(1) as f64 / 1e6,
            bytes[k] as f64 / snaps[k].max(1) as f64 * 30.0 / 1000.0
        );
    }
}
