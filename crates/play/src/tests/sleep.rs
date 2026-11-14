//! Parked vehicles sleep, and the service trucks until they are needed (D-168).

use super::fishtail::Rig;
use super::*;

/// The fastest any body of vehicle `slot` moves (m/s) and turns (rad/s) now.
fn fastest(g: &Game, slot: usize) -> (f32, f32) {
    let v = &g.vehs[slot];
    std::iter::once(v.built.chassis)
        .chain(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        )
        .filter_map(|b| g.world.body(b).ok())
        .fold((0.0f32, 0.0f32), |(l, a), b| {
            (
                l.max(Vec3::from(b.linear_velocity()).length()),
                a.max(Vec3::from(b.angular_velocity()).length()),
            )
        })
}

/// A measure for the wait (D-168): how long a vehicle the world sets down takes to settle, each of
/// the town's, and whether an awake one at rest stands truly still.
#[test]
#[ignore = "a measure: cargo test -p play --release settle_measure -- --ignored --nocapture --test-threads=1"]
fn settle_measure() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    // (as before D-168: nothing let sleep by the rule; the lot's as they were)
    g.sleep.off = std::env::var_os("SLEEP_ON").is_none();
    g.step();
    let n = g.vehs.len();
    let mut last = vec![0u32; n];
    let mut most = vec![(0.0f32, 0.0f32); n];
    for t in 1..=1800u32 {
        g.step();
        for s in 0..n {
            if g.world.body(g.vehs[s].built.chassis).is_err() {
                continue;
            }
            let (l, a) = fastest(&g, s);
            if l > 0.03 || a > 0.03 {
                last[s] = t;
            }
            if t > 600 {
                most[s] = (most[s].0.max(l), most[s].1.max(a));
            }
        }
    }
    let at0: Vec<Option<(Vec3, Quat)>> = (0..n)
        .map(|s| pose(&g.world, g.vehs[s].built.chassis))
        .collect();
    let state = |g: &Game, s: usize| {
        g.world.body(g.vehs[s].built.chassis).ok().map(|b| {
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            )
        })
    };
    let s0: Vec<_> = (0..n).map(|s| state(&g, s)).collect();
    g.step();
    let s1: Vec<_> = (0..n).map(|s| state(&g, s)).collect();
    g.step();
    let s2: Vec<_> = (0..n).map(|s| state(&g, s)).collect();
    for _ in 0..3600 {
        g.step();
    }
    let mut by_time: Vec<(u32, usize)> = (0..n).map(|s| (last[s], s)).collect();
    by_time.sort();
    for (t, s) in by_time {
        let v = &g.vehs[s];
        let Some((p0, _)) = at0[s] else { continue };
        let Some((p1, _)) = pose(&g.world, v.built.chassis) else {
            continue;
        };
        let asleep = g.world.body(v.built.chassis).is_ok_and(|b| !b.is_active());
        let fixed = s0[s] == s1[s] && s1[s] == s2[s];
        let pos_fixed = s0[s].map(|x| (x.0, x.1)) == s2[s].map(|x| (x.0, x.1));
        println!(
            "SETTLE {:>10} slot {s:>3}: last over 0.03 at {:>5.2} s; from 10 s on at most {:.5} m/s {:.5} rad/s; state the same three ticks {fixed}, pose {pos_fixed}; crept {:.4} m in the next 60 s; parked {} sleeps {} asleep {asleep}",
            v.model,
            t as f32 * DT,
            most[s].0,
            most[s].1,
            p0.distance(p1),
            v.ign.parked,
            v.file.chassis.sleeps,
        );
    }
}

/// A measure for the wait (D-168): how long a car takes to settle once its driver has braked it to
/// a stop and got out, its engine switched off (E, then E at the door) or left running (Q).
#[test]
#[ignore = "a measure: cargo test -p play --release left_measure -- --ignored --nocapture --test-threads=1"]
fn left_measure() {
    for model in [
        "sedan", "jeep", "pickup", "bus", "police", "dually", "van", "mini",
    ] {
        for off in [true, false] {
            let mut r = Rig::new(model);
            r.g.sleep.off = true;
            for _ in 0..240 {
                r.step(1.0, 0.0);
            }
            let kmh = r.pose().2.length() * 3.6;
            let (mut stop, mut slow) = (0, 0);
            while slow < 3 && stop < 1200 {
                r.step(-1.0, 0.0);
                stop += 1;
                slow = if r.pose().2.length() < 0.05 {
                    slow + 1
                } else {
                    0
                };
            }
            r.g.players[0].input.f = 0.0;
            if off {
                r.g.out_by_door(0);
            } else {
                r.g.players[0].input.quits += 1;
            }
            let slot = r.slot;
            let (mut last, mut last_chassis) = (0, 0);
            let mut most = 0.0f32;
            for t in 1..=900u32 {
                r.g.step();
                let (l, a) = fastest(&r.g, slot);
                if l > 0.03 || a > 0.03 {
                    last = t;
                }
                let b = r.g.world.body(r.g.vehs[slot].built.chassis).unwrap();
                let (cl, ca) = (
                    Vec3::from(b.linear_velocity()).length(),
                    Vec3::from(b.angular_velocity()).length(),
                );
                if cl > crate::sleep::REST_UNDER || ca > crate::sleep::REST_TURN {
                    last_chassis = t;
                }
                most = most.max(l);
            }
            println!(
                "LEFT {model:>8} {}: braked from {kmh:.0} km/h to a stop in {:.2} s, gear {}; any body last over 0.03 at {:.2} s after, its chassis last over the rest's bar at {:.2} s; fastest after {most:.3} m/s",
                if off { "engine off" } else { "left running" },
                stop as f32 * DT,
                r.g.vehs[slot].gear,
                last as f32 * DT,
                last_chassis as f32 * DT,
            );
        }
    }
}

/// A probe (D-168): which bodies of a town car kept awake keep moving, and when.
#[test]
#[ignore = "a probe: cargo test -p play --release jitter_probe -- --ignored --nocapture --test-threads=1"]
fn jitter_probe() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.sleep.off = std::env::var_os("SLEEP_ON").is_none();
    g.step();
    let slots: Vec<usize> = std::env::var("SLOTS")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![5, 12, 19, 33, 25]);
    for t in 1..=1500u32 {
        g.step();
        for &s in &slots {
            let v = &g.vehs[s];
            let mut worst: (f32, &str) = (0.0, "");
            let cb = g.world.body(v.built.chassis).unwrap();
            let (cl, ca) = (
                Vec3::from(cb.linear_velocity()).length(),
                Vec3::from(cb.angular_velocity()).length(),
            );
            for p in v.built.panels.iter().filter(|p| p.weld.is_some()) {
                if let Ok(b) = g.world.body(p.body) {
                    let l = Vec3::from(b.linear_velocity()).length();
                    if l > worst.0 {
                        worst = (l, &p.id);
                    }
                }
            }
            if (t % 60 == 0 && t <= 600) || (t > 600 && (worst.0 > 0.03 || cl > 0.03)) {
                let (p, _) = pose(&g.world, v.built.chassis).unwrap();
                println!(
                    "JITTER t {:>6.2} {} slot {s} at ({:.1}, {:.2}, {:.1}): chassis {cl:.5} m/s {ca:.5} rad/s; fastest panel {} {:.5} m/s; age {} still {}",
                    t as f32 * DT,
                    v.model,
                    p.x,
                    p.y,
                    p.z,
                    worst.1,
                    worst.0,
                    v.built.age,
                    v.built.still
                );
            }
        }
    }
}

/// Every awake body of the world by what it is a part of: how many awake, of how many.
pub(crate) fn census(g: &Game) -> Vec<(String, usize, usize)> {
    use std::collections::BTreeMap;
    let mut of: HashMap<BodyId, String> = HashMap::new();
    for v in &g.vehs {
        of.insert(v.built.chassis, format!("vehicle {}", v.model));
        for p in &v.built.panels {
            of.insert(
                p.body,
                if p.weld.is_some() {
                    format!("vehicle {}", v.model)
                } else {
                    "panels off vehicles".to_string()
                },
            );
        }
    }
    for z in &g.zombies {
        for &b in &z.body.parts {
            of.insert(
                b,
                if z.brain.is_some() {
                    "zombies up".to_string()
                } else {
                    "zombies lying dead".to_string()
                },
            );
        }
    }
    for c in &g.corpses {
        for &b in &c.parts {
            of.insert(b, "corpses".to_string());
        }
    }
    for c in &g.pieces {
        for &b in &c.parts {
            of.insert(b, "severed pieces".to_string());
        }
    }
    for hk in &g.junk.hulks {
        of.insert(hk.body, "the junk yard's hulks".to_string());
    }
    if let Some(c) = &g.junk.crane {
        for b in [c.gantry, c.trolley, c.magnet] {
            of.insert(b, "the junk yard's crane and press".to_string());
        }
    }
    if let Some(p) = &g.junk.press {
        for b in [p.platen, p.pusher] {
            of.insert(b, "the junk yard's crane and press".to_string());
        }
    }
    if let Some(c) = &g.crane {
        for b in [c.bridge, c.trolley, c.hook] {
            of.insert(b, "the factory's crane".to_string());
        }
    }
    for gate in &g.gates {
        for l in &gate.leaves {
            of.insert(l.body, "gates' leaves".to_string());
        }
    }
    for c in &g.covers {
        of.insert(c.body, "manhole lids".to_string());
    }
    for p in &g.posts {
        of.insert(p.body, "lamp posts".to_string());
    }
    for o in g.objs.iter().filter(|o| o.alive) {
        if let Some(b) = o.body {
            of.entry(b).or_insert_with(|| {
                if o.thing {
                    "things that move and break".to_string()
                } else {
                    format!("other objects ({})", o.mat)
                }
            });
        }
    }
    let mut count: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (b, what) in &of {
        if g.world.body(*b).is_ok() {
            count.entry(what.clone()).or_default().1 += 1;
        }
    }
    for p in g.world.active_body_poses() {
        let what = of.get(&p.id).cloned().unwrap_or_else(|| {
            "bodies with no object (creatures' and machines' parts)".to_string()
        });
        count.entry(what).or_default().0 += 1;
    }
    let mut out: Vec<(String, usize, usize)> = count
        .into_iter()
        .filter(|(_, (a, _))| *a > 0)
        .map(|(k, (a, t))| (k, a, t))
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}

/// The process's CPU so far, ms (all threads).
pub(crate) fn cpu_ms() -> f64 {
    std::fs::read_to_string("/proc/self/stat").map_or(0.0, |s| {
        let f: Vec<&str> = s
            .rsplit(')')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        (tick(11) + tick(12)) * 10.0
    })
}

/// A measure (D-168): the town as a server runs it (the trash trucks, the tow truck, the cabs, the
/// factory, the horde), nobody playing, stepped `SLEEP_SECS` s (150): the CPU a step and the bodies
/// awake over each half minute, and at the end what is awake. `SLEEP_OFF=1` as before D-168
/// (nothing let sleep by the rule, every truck out looking, the cut dead left to Jolt);
/// `SLEEP_ROAM=1` every truck out looking as before with the rule on (the parked vehicles alone);
/// `SLEEP_DEAD_AWAKE=1` the dead with a part cut off left to Jolt; `SLEEP_WAIT=1` the front loader
/// waiting at home too, as first built (it keeps its rounds since the owner's word);
/// `SLEEP_NO=trash,tow,cabs,factory,horde` without those; `SLEEP_RIDE=1` one player joins at 30 s
/// and rides the first cab through the town, to the junk yard, the works yard, downtown and round
/// again.
#[test]
#[ignore = "a measure: cargo test -p play --release sleep_idle_town -- --ignored --nocapture --test-threads=1"]
fn sleep_idle_town() {
    let no = std::env::var("SLEEP_NO").unwrap_or_default();
    let secs: usize = std::env::var("SLEEP_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(150);
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.sleep.off = std::env::var_os("SLEEP_OFF").is_some();
    let roam = g.sleep.off || std::env::var_os("SLEEP_ROAM").is_some();
    (g.trash.roam, g.tow.roam) = (roam, roam);
    let all_wait = std::env::var_os("SLEEP_WAIT").is_some();
    let ride = std::env::var_os("SLEEP_RIDE").is_some();
    // (`SLEEP_DEAD_AWAKE=1`: the dead with a part cut off left to Jolt, as before)
    g.sleep.dead_awake = g.sleep.off || std::env::var_os("SLEEP_DEAD_AWAKE").is_some();
    g.trash.on = !no.contains("trash");
    g.tow.on = !no.contains("tow");
    g.cabs.on = !no.contains("cabs");
    g.factory.on = !no.contains("factory");
    if no.contains("horde") {
        crate::tests::smart::clear(&mut g);
    }
    let what = format!(
        "{}{}{}",
        if g.sleep.off {
            "as before".to_string()
        } else {
            format!(
                "parked vehicles sleeping, the trucks {}, the cut dead {}",
                if roam {
                    "out looking"
                } else if all_wait {
                    "all waiting at home"
                } else {
                    "waiting at home but the front loader on its rounds"
                },
                if g.sleep.dead_awake {
                    "awake"
                } else {
                    "sleeping"
                }
            )
        },
        if ride {
            ", one player riding a cab through"
        } else {
            ""
        },
        if no.is_empty() {
            String::new()
        } else {
            format!(", without {no}")
        }
    );
    let (mut c0, mut awake, mut wall) = (cpu_ms(), 0usize, std::time::Instant::now());
    let stops = [9usize, 5, 7, 2, 9, 5, 7, 2];
    let mut next = 0;
    // (how far the rider's cab has gone, m)
    let (mut rode, mut cab_was) = (0.0f32, None::<Vec3>);
    for t in 1..=secs * 60 {
        if all_wait && t == 2 {
            for tr in g.trash.trucks.iter_mut() {
                tr.rounds = false;
            }
        }
        // (the rider: in the first cab at 30 s, told a place; there, the next)
        if ride && t == 1800 {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
            if let Some(slot) = g.cabs.cabs.first().and_then(|c| c.slot) {
                g.enter_vehicle(0, slot).expect("in the cab");
            }
        }
        if ride && t >= 1800 && t % 60 == 0 && !g.cabs.cabs.is_empty() {
            let c = &g.cabs.cabs[0];
            if t == 1800
                || (c.driver.arrived && c.driver.goal != crate::autodrive::Goal::Halt)
                || c.driver.goal == crate::autodrive::Goal::Halt
            {
                let p = &crate::cab::PLACES[stops[next % stops.len()]];
                next += 1;
                g.cabs.cabs[0].job = crate::cab::Job::Told;
                g.cabs.cabs[0].driver.set(crate::cab::stop(p.at, p.way));
            }
        }
        g.step();
        if ride && t >= 1800 && t % 60 == 0 {
            if let Some(p) = g
                .cabs
                .cabs
                .first()
                .and_then(|c| c.slot)
                .map(|s| at_of(&g, s).0)
            {
                rode += cab_was.map_or(0.0, |q| q.distance(p));
                cab_was = Some(p);
            }
        }
        if t % 60 == 0 {
            awake += g.world.active_body_poses().len();
        }
        if t % 1800 == 0 {
            let c1 = cpu_ms();
            println!(
                "IDLE TOWN {what}: to {:>3} s: {:.2} ms of CPU a step ({:.2} ms by the clock), {} bodies, {} awake on average, {} vehicles asleep of {}; woken so far {:?}, put to sleep by the rule {}, the cut dead {}",
                t / 60,
                (c1 - c0) / 1800.0,
                wall.elapsed().as_secs_f64() * 1000.0 / 1800.0,
                g.world.body_count(),
                awake / 30,
                (0..g.vehs.len())
                    .filter(|&s| g.standing(s) && g.asleep(s))
                    .count(),
                (0..g.vehs.len()).filter(|&s| g.standing(s)).count(),
                g.sleep.woke,
                g.sleep.put,
                g.sleep.laid
            );
            (c0, awake, wall) = (cpu_ms(), 0, std::time::Instant::now());
        }
    }
    if ride {
        println!(
            "IDLE TOWN {what}: the rider's cab went {rode:.0} m in {} s, {next} places told",
            secs - 30
        );
    }
    println!(
        "IDLE TOWN {what}: over the whole run the rule itself took {:.1} µs a step, the beam cars' own step {:.1} µs ({} beam cars)",
        g.sleep.spent.as_secs_f64() * 1e6 / (secs * 60) as f64,
        g.sleep.beams_spent.as_secs_f64() * 1e6 / (secs * 60) as f64,
        g.beams.len()
    );
    for (k, a, t) in census(&g) {
        println!("IDLE TOWN {what}: awake at the end: {a:>5} of {t:>5} {k}");
    }
    let mut up: Vec<String> = (0..g.vehs.len())
        .filter(|&s| g.standing(s) && !g.asleep(s))
        .map(|s| {
            let v = &g.vehs[s];
            let (l, a) = fastest(&g, s);
            format!(
                "{} (slot {s}, let sleep {}, still {} ticks, driven {}, fastest {l:.3} m/s {a:.3} rad/s)",
                v.model,
                v.file.chassis.sleeps,
                v.rest.still,
                v.rest.driven
            )
        })
        .collect();
    up.sort();
    println!("IDLE TOWN {what}: vehicles awake at the end: {up:#?}");
}

/// How many of vehicle `slot`'s bodies that hang together are awake, of how many.
fn awake_of(g: &Game, slot: usize) -> (usize, usize) {
    let v = &g.vehs[slot];
    let all: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        )
        .collect();
    (
        all.iter()
            .filter(|&&b| g.world.body(b).is_ok_and(|b| b.is_active()))
            .count(),
        all.len(),
    )
}

/// The town of 1987 with one player where players start, the horde away, stepped `secs` s.
fn town(secs: f32) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    for _ in 0..(secs / DT) as usize {
        g.step();
    }
    g
}

/// Where vehicle `slot`'s chassis is, and its turn.
fn at_of(g: &Game, slot: usize) -> (Vec3, Quat) {
    pose(&g.world, g.vehs[slot].built.chassis).expect("its chassis")
}

/// Its chassis's speed (m/s).
fn speed_of(g: &Game, slot: usize) -> f32 {
    g.world
        .body(g.vehs[slot].built.chassis)
        .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length())
}

/// D-168 (the owner: "yes parked cars should sleep after a while"): the town's vehicles, set down
/// where the world parks them, are every one asleep in Jolt ten seconds on, chassis and panels, and
/// stand where they stood; the bodies awake fall with them.
#[test]
fn the_towns_parked_vehicles_fall_asleep() {
    let mut g = town(0.5);
    let awake0 = g.world.active_body_poses().len();
    let standing: Vec<usize> = (0..g.vehs.len()).filter(|&s| g.standing(s)).collect();
    let mut slept: Vec<Option<u32>> = vec![None; g.vehs.len()];
    let mut from: Vec<Option<Vec3>> = vec![None; g.vehs.len()];
    for t in 30..=600u32 {
        g.step();
        for &s in &standing {
            if slept[s].is_none() && g.asleep(s) {
                slept[s] = Some(t);
                from[s] = Some(at_of(&g, s).0);
            }
        }
    }
    for _ in 0..600 {
        g.step();
    }
    let awake1 = g.world.active_body_poses().len();
    let up: Vec<String> = standing
        .iter()
        .filter(|&&s| !g.asleep(s))
        .map(|&s| format!("{} (slot {s})", g.vehs[s].model))
        .collect();
    let last = slept.iter().flatten().max().copied().unwrap_or(0);
    let (crept, who) = standing
        .iter()
        .filter_map(|&s| from[s].map(|p| (p.distance(at_of(&g, s).0), s)))
        .fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
    println!(
        "SLEEP TOWN: {} vehicles standing, {} asleep 20 s on, the last to fall asleep {:.2} s after it was made; awake still: {up:?}; bodies awake {awake0} half a second in, {awake1} at 20 s; the farthest any stands from where it first slept {crept:.4} m (the {}, slot {who}); woken {:?}, put to sleep by the rule {}",
        standing.len(),
        standing.len() - up.len(),
        last as f32 * DT,
        g.vehs[who].model,
        g.sleep.woke,
        g.sleep.put
    );
    assert!(up.is_empty(), "not asleep 20 s on: {up:?}");
    assert!(crept < 0.01, "a sleeping vehicle moved {crept} m");
    assert!(
        awake1 * 4 < awake0,
        "{awake1} bodies awake of {awake0} before"
    );
}

/// D-168: a car driven, braked to a stop and left (its engine off, in gear) is awake the whole
/// wait and asleep soon after it, where it stopped; its driver back in it, it is awake and kept so,
/// and drives off as it did.
#[test]
fn a_car_left_sleeps_after_the_wait_and_wakes_to_its_driver() {
    for model in ["sedan", "pickup", "police"] {
        let mut r = Rig::new(model);
        for _ in 0..240 {
            r.step(1.0, 0.0);
        }
        let kmh = r.pose().2.length() * 3.6;
        let mut slow = 0;
        while slow < 3 {
            r.step(-1.0, 0.0);
            slow = if r.pose().2.length() < 0.05 {
                slow + 1
            } else {
                0
            };
        }
        r.g.players[0].input.f = 0.0;
        // (left in first: it pulls away in first again, D-96)
        let slot = r.slot;
        r.g.set_gear(slot, 1);
        r.g.out_by_door(0);
        assert!(r.g.players[0].mode == Mode::Walk, "{model}: not out");
        // (the player well away from it: someone standing by a car keeps it awake)
        let (p0, _) = at_of(&r.g, slot);
        crate::tests::smart::put(&mut r.g, p0 + Vec3::new(8.0, 0.0, 0.0));
        let wait = (crate::sleep::WAIT / DT) as u32;
        let (mut let_at, mut asleep_at) = (None, None);
        for t in 1..=wait + 600 {
            r.g.step();
            if let_at.is_none() && r.g.vehs[slot].file.chassis.sleeps {
                let_at = Some(t);
            }
            if asleep_at.is_none() && r.g.asleep(slot) {
                asleep_at = Some(t);
            }
        }
        let (p1, _) = at_of(&r.g, slot);
        for _ in 0..600 {
            r.g.step();
        }
        let (p2, _) = at_of(&r.g, slot);
        let (let_at, asleep_at) = (
            let_at.map_or(f32::NAN, |t| t as f32 * DT),
            asleep_at.map_or(f32::NAN, |t| t as f32 * DT),
        );
        // back in it
        r.g.enter_running(0, slot).expect("in it again");
        r.g.step();
        let (awake, all) = awake_of(&r.g, slot);
        let kept = !r.g.vehs[slot].file.chassis.sleeps;
        for _ in 0..240 {
            r.step(1.0, 0.0);
        }
        let went = at_of(&r.g, slot).0.distance(p2);
        println!(
            "SLEEP LEFT {model}: braked from {kmh:.0} km/h and left off in gear {}; let sleep {let_at:.2} s after, asleep {asleep_at:.2} s after; moved {:.4} m in the 10 s after that; its driver back in: {awake} of {all} bodies awake the next tick, kept awake {kept}; {went:.1} m in 4 s on W",
            r.g.vehs[slot].gear,
            p1.distance(p2)
        );
        // (the wait runs from when its driver is out of the seat, a tick or two before this clock)
        assert!(
            let_at >= crate::sleep::WAIT - 0.1 && let_at < crate::sleep::WAIT + 3.0,
            "{model}: let sleep {let_at} s after"
        );
        assert!(
            asleep_at < crate::sleep::WAIT + 6.0,
            "{model}: asleep {asleep_at} s after"
        );
        assert!(p1.distance(p2) < 0.001, "{model}: it moved asleep");
        assert!(
            awake == all && kept,
            "{model}: {awake} of {all} awake, kept {kept}"
        );
        assert!(went > 8.0, "{model}: it went {went} m");
    }
}

/// A car of `model` alone on a floor of its own, as `engines`' slopes: `deg` degrees down toward
/// +z from `up` m up it (a valley if `valley`: rising again past the floor's middle), set down
/// facing downhill; a player on foot far from it. Settled 1.5 s.
fn on_a_slope(model: &'static str, deg: f32, up: f32, valley: bool) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    let origin = Vec3::new(1000.0, 0.0, 0.0);
    let mut floor = |q: Quat, along: f32| {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 150.0)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(origin + q * Vec3::new(0.0, -1.0, along)))
                    .rotation(q.into())
                    .friction(0.9),
            )
            .unwrap();
    };
    let q = Quat::from_rotation_x(deg.to_radians());
    if valley {
        floor(q, -150.0);
        floor(Quat::from_rotation_x(-deg.to_radians()), 150.0);
    } else {
        floor(q, 0.0);
    }
    let at = origin + q * Vec3::new(0.0, 0.0, -up);
    let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle(model, file, group, at + Vec3::Y * 0.1, 0.0, false, None)
        .unwrap();
    for _ in 0..90 {
        g.step();
    }
    (g, slot)
}

/// Player 0 into vehicle `slot`, its gear set, and out by the door (its engine off), then well
/// away from it.
fn leave_in_gear(g: &mut Game, slot: usize, gear: i32) {
    g.enter_vehicle(0, slot).expect("in");
    g.step();
    g.set_gear(slot, gear);
    g.step();
    g.out_by_door(0);
    assert!(g.players[0].mode == Mode::Walk, "not out");
    let (p, _) = at_of(g, slot);
    crate::tests::smart::put(g, p + Vec3::new(10.0, 0.0, 0.0));
}

/// D-168 (the brief: "A car parked on a slope with its engine off in gear must still hold, and one
/// left in neutral must still roll off"): on a 6° slope a sedan parked as the world leaves one and
/// one left off in first both hold and sleep, and hold asleep; left in neutral it rolls off, on 6°
/// and on a third of a degree, and is never asleep while it rolls; in a valley it rolls down, up
/// the far side and back, and is never asleep anywhere but at the bottom.
#[test]
fn asleep_in_gear_it_holds_and_in_neutral_it_rolls_off() {
    // parked, and left in first
    for (how, gear) in [("parked as made", None), ("left off in first", Some(1))] {
        let (mut g, slot) = on_a_slope("sedan", 6.0, 0.0, false);
        if let Some(gear) = gear {
            leave_in_gear(&mut g, slot, gear);
        }
        let (p0, _) = at_of(&g, slot);
        let mut asleep_at = None;
        for t in 1..=1200u32 {
            g.step();
            if asleep_at.is_none() && g.asleep(slot) {
                asleep_at = Some(t as f32 * DT);
            }
        }
        let (p1, _) = at_of(&g, slot);
        for _ in 0..1800 {
            g.step();
        }
        let (p2, _) = at_of(&g, slot);
        println!(
            "SLEEP SLOPE sedan {how} on 6°: asleep {asleep_at:?} s on; {:.3} m down the slope in 20 s, {:.4} m more in the next 30 s, asleep {}",
            p0.distance(p1),
            p1.distance(p2),
            g.asleep(slot)
        );
        assert!(asleep_at.is_some(), "{how}: it never slept");
        assert!(p0.distance(p1) < 0.3, "{how}: it did not hold");
        assert!(
            p1.distance(p2) < 0.001 && g.asleep(slot),
            "{how}: it moved asleep"
        );
    }
    // left in neutral: it rolls off
    for deg in [6.0f32, 0.3] {
        let (mut g, slot) = on_a_slope("sedan", deg, 100.0, false);
        leave_in_gear(&mut g, slot, 0);
        let (p0, _) = at_of(&g, slot);
        let (mut slept_rolling, mut at10) = (0u32, 0.0);
        for t in 1..=1800u32 {
            g.step();
            if g.asleep(slot) {
                slept_rolling += 1;
            }
            if t == 600 {
                at10 = at_of(&g, slot).0.distance(p0);
            }
        }
        let went = at_of(&g, slot).0.distance(p0);
        println!(
            "SLEEP SLOPE sedan left off in neutral on {deg}°: {at10:.2} m in 10 s, {went:.1} m in 30 s, {:.2} m/s then; ticks asleep {slept_rolling}",
            speed_of(&g, slot)
        );
        assert!(
            slept_rolling == 0,
            "{deg}°: asleep {slept_rolling} ticks while it rolled"
        );
        assert!(
            went > if deg > 1.0 { 50.0 } else { 5.0 },
            "{deg}°: it rolled only {went} m"
        );
    }
    // a valley: down, up the far side and back
    let (mut g, slot) = on_a_slope("sedan", 4.0, 25.0, true);
    leave_in_gear(&mut g, slot, 0);
    let (mut turns, mut last_sign, mut far_asleep, mut most) = (0, 0.0f32, 0u32, 0.0f32);
    for _ in 0..3600u32 {
        g.step();
        let (p, r) = at_of(&g, slot);
        let v = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(r * Vec3::Z));
        if v.abs() > 0.2 && v.signum() != last_sign {
            if last_sign != 0.0 {
                turns += 1;
            }
            last_sign = v.signum();
        }
        most = most.max(v.abs());
        if g.asleep(slot) && (p.z).abs() > 3.0 {
            far_asleep += 1;
        }
    }
    let (p, _) = at_of(&g, slot);
    println!(
        "SLEEP SLOPE sedan left off in neutral 25 m up one side of a 4° valley: {most:.1} m/s at most, turned back {turns} times in 60 s, {:.2} m from the bottom then at {:.2} m/s, asleep {}; ticks asleep more than 3 m from the bottom {far_asleep}",
        p.z,
        speed_of(&g, slot),
        g.asleep(slot)
    );
    assert!(turns >= 2, "it turned back only {turns} times");
    assert!(
        far_asleep == 0,
        "asleep {far_asleep} ticks up the valley's side"
    );
}

/// How far along the parked sedan is set down for the crash's own spread (mm).
const NUDGES: [f32; 4] = [-1.0, 1.0, 2.0, 3.0];
/// The crash's bar (the coordinator's, 2026-11-14, D-168): asleep against awake, each car ends no
/// further apart than `CRASH_MARGIN` times the furthest any of the awake nudges put it, `CRASH_FLOOR`
/// m at the least; and the struck car's speed a tenth of a second after they met is within
/// `CRASH_SPEED` of the awake run's. A bar on the edge of a chaotic spread fails by chance (one
/// more draw lands past the largest of four about one time in five); a car that did not wake, woke
/// late or froze is off by metres, not centimetres.
const CRASH_MARGIN: f32 = 2.0;
const CRASH_FLOOR: f32 = 0.05;
const CRASH_SPEED: f32 = 0.05;

/// What a crash into a parked sedan came to: for the striker and the struck, where each ended
/// (x, z), its heading (rad), how many panels it kept; the tick they first met and the striker's
/// speed then (m/s), and whether the struck was asleep as the striker set off.
#[derive(Debug, PartialEq)]
struct Crash {
    met: u32,
    speed: f32,
    /// The striker's and the struck's speeds a tenth of a second after they met (m/s).
    after: [f32; 2],
    asleep_before: bool,
    striker: ([f32; 2], f32, usize),
    struck: ([f32; 2], f32, usize),
}

/// A sedan driven from a standstill on W into a sedan parked `ahead` m on, `aside` m off its
/// line and turned `turn` degrees, which the world made 15 s before: let sleep as every parked
/// car is, or kept awake (`awake`).
fn crash(awake: bool, ahead: f32, aside: f32, turn: f32) -> Crash {
    crash_moved(awake, ahead, aside, turn, 0.0)
}

/// `crash`, the parked sedan set down `nudge` m further along (for the crash's own spread).
fn crash_moved(awake: bool, ahead: f32, aside: f32, turn: f32, nudge: f32) -> Crash {
    let mut r = Rig::new("sedan");
    let (p0, _, _) = r.pose();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    let slot = r.g.vehs.len();
    let at = Vec3::new(p0.x + aside, p0.y, p0.z + ahead + nudge);
    let struck =
        r.g.spawn_vehicle("sedan", file, slot as u32 + 1, at, turn, false, None)
            .unwrap();
    if awake {
        r.g.sleep.keep_awake = vec![struck];
    }
    for _ in 0..900 {
        r.step(0.0, 0.0);
    }
    // (asleep as the striker sets off; what comes near wakes it before they meet)
    let asleep_before = r.g.asleep(struck);
    let (mut met, mut speed, mut after) = (0, 0.0, [0.0; 2]);
    for t in 1..=600u32 {
        let v = r.pose().2.length();
        r.step(1.0, 0.0);
        if met == 0 && speed_of(&r.g, struck) > 0.2 {
            (met, speed) = (t, v);
        }
        if met > 0 && t == met + 6 {
            after = [r.pose().2.length(), speed_of(&r.g, struck)];
        }
    }
    for _ in 0..300 {
        r.step(-1.0, 0.0);
    }
    let end = |g: &Game, s: usize| {
        let (p, q) = at_of(g, s);
        let nose = q * Vec3::Z;
        (
            [p.x, p.z],
            nose.x.atan2(nose.z),
            g.vehs[s]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .count(),
        )
    };
    Crash {
        met,
        speed,
        after,
        asleep_before,
        striker: end(&r.g, r.slot),
        struck: end(&r.g, struck),
    }
}

/// D-168 (the brief: "the same crash into a parked car gives the same measured result whether the
/// parked car had gone to sleep or was kept awake (same numbers, not 'close')"): a sedan driven
/// into a parked sedan's tail, into its corner, and into its side, the parked one asleep and kept
/// awake. To the last digit they are the same only up to the contact (the same tick, the same
/// speed): Jolt zeroes a body's velocity as it sleeps, and an awake parked sedan is never in one
/// state (its crush mounts tick), so after it the two runs part as two awake runs part when the
/// parked car is set down a millimetre on. So the bar is the crash's own spread, measured here
/// (`NUDGES`), with a margin (`CRASH_MARGIN`).
#[test]
fn the_same_crash_into_a_car_asleep_or_kept_awake() {
    let mut differ: Vec<String> = Vec::new();
    for (name, ahead, aside, turn) in [
        ("its tail, square", 60.0, 0.0, 0.0),
        ("its corner, 0.8 m off", 60.0, 0.8, 0.0),
        ("its side, at 90°", 60.0, 0.0, 90.0),
    ] {
        let a = crash(true, ahead, aside, turn);
        let s = crash(false, ahead, aside, turn);
        println!("SLEEP CRASH into {name}, kept awake: {a:?}");
        println!("SLEEP CRASH into {name}, let sleep:  {s:?}");
        let apart = |x: &Crash, y: &Crash| {
            let d =
                |p: [f32; 2], q: [f32; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
            (d(x.striker.0, y.striker.0), d(x.struck.0, y.struck.0))
        };
        // (the crash's own spread: the parked one kept awake every time, set down a millimetre or
        // a few on or back)
        let mut spread = (0.0f32, 0.0f32);
        let mut each = Vec::new();
        // (the panels each kept in the awake runs: the fewest and the most)
        let mut kept = [(a.striker.2, a.striker.2), (a.struck.2, a.struck.2)];
        for mm in NUDGES {
            let b = crash_moved(true, ahead, aside, turn, mm / 1000.0);
            let d = apart(&a, &b);
            each.push(format!(
                "{mm:+} mm {:.3}/{:.3} panels {}/{}",
                d.0, d.1, b.striker.2, b.struck.2
            ));
            spread = (spread.0.max(d.0), spread.1.max(d.1));
            kept[0] = (kept[0].0.min(b.striker.2), kept[0].1.max(b.striker.2));
            kept[1] = (kept[1].0.min(b.struck.2), kept[1].1.max(b.struck.2));
        }
        let gap = apart(&a, &s);
        println!(
            "SLEEP CRASH into {name}: asleep against awake, the striker ends {:.3} m apart and the struck {:.3} m (their speeds 0.1 s after they met {:.3}/{:.3} against {:.3}/{:.3} m/s); awake against awake set down otherwise (striker/struck, m): {}; the most {:.3} and {:.3}",
            gap.0,
            gap.1,
            s.after[0],
            s.after[1],
            a.after[0],
            a.after[1],
            each.join(", "),
            spread.0,
            spread.1
        );
        assert!(!a.asleep_before, "{name}: the one kept awake slept");
        assert!(s.asleep_before, "{name}: the one let sleep was awake");
        println!(
            "SLEEP CRASH into {name}: panels kept, striker/struck: asleep {}/{}, awake {}/{}, over the awake runs {} to {} and {} to {}",
            s.striker.2,
            s.struck.2,
            a.striker.2,
            a.struck.2,
            kept[0].0,
            kept[0].1,
            kept[1].0,
            kept[1].1
        );
        // (exact: asleep or awake they meet at the same tick and speed)
        assert!(
            a.met == s.met && a.speed == s.speed,
            "{name}: met {} at {} against {} at {}",
            a.met,
            a.speed,
            s.met,
            s.speed
        );
        // (the bar, each number: twice the furthest of the awake nudges, and 0.05 m at the least)
        let bar = (
            (CRASH_MARGIN * spread.0).max(CRASH_FLOOR),
            (CRASH_MARGIN * spread.1).max(CRASH_FLOOR),
        );
        if gap.0 > bar.0 || gap.1 > bar.1 {
            differ.push(format!(
                "{name}: {:.3}/{:.3} m against a bar of {:.3}/{:.3} m",
                gap.0, gap.1, bar.0, bar.1
            ));
        }
        // (and the struck car's speed a tenth of a second after they met within 5% of the awake
        // run's)
        let off = (s.after[1] - a.after[1]).abs() / a.after[1].max(1e-3);
        println!(
            "SLEEP CRASH into {name}: the struck car's speed 0.1 s after they met {:.2}% from the awake run's",
            off * 100.0
        );
        if off > CRASH_SPEED {
            differ.push(format!(
                "{name}: the struck car at {:.3} m/s against {:.3} 0.1 s after they met",
                s.after[1], a.after[1]
            ));
        }
        if !(kept[0].0..=kept[0].1).contains(&s.striker.2)
            || !(kept[1].0..=kept[1].1).contains(&s.struck.2)
        {
            differ.push(format!(
                "{name}: panels kept {}/{} outside the awake runs' {} to {} and {} to {}",
                s.striker.2, s.struck.2, kept[0].0, kept[0].1, kept[1].0, kept[1].1
            ));
        }
    }
    assert!(
        differ.is_empty(),
        "asleep, the crash came out otherwise than awake: {differ:?}"
    );
}

/// The town's sleeping sedans the world parked, not yet used by a cause of `wakes`.
fn sleepers(g: &Game) -> Vec<usize> {
    (0..g.vehs.len())
        .filter(|&s| {
            g.vehs[s].model == "sedan" && g.vehs[s].ign.parked && g.standing(s) && g.asleep(s)
        })
        .collect()
}

/// A place `out` m off vehicle `slot`'s left side, level with its middle.
fn beside(g: &Game, slot: usize, out: f32) -> Vec3 {
    let (p, r) = at_of(g, slot);
    p + r * Vec3::X * out
}

/// D-168 (the brief: "Asleep must be invisible to play. Anything that would move or use an awake
/// car wakes it at once"): each of the town's sleeping sedans in turn is met by one thing, and is
/// awake, every body of it, when that thing acts on it, and answers as an awake one does. One line
/// a cause; every one that failed is said at the end.
#[test]
fn a_sleeping_car_wakes_to_what_would_move_an_awake_one() {
    let mut g = town(8.0);
    let mut cars = sleepers(&g);
    assert!(cars.len() >= 12, "only {} sleeping sedans", cars.len());
    let mut bad: Vec<String> = Vec::new();
    let mut said = |g: &Game, what: &str, slot: usize, ok: bool, more: String| {
        let (a, n) = awake_of(g, slot);
        println!(
            "SLEEP WAKES {what}: {a} of {n} bodies awake; {more}{}",
            if ok { "" } else { "  FAILED" }
        );
        if !ok {
            bad.push(what.to_string());
        }
    };
    let whole = |g: &Game, s: usize| {
        let (a, n) = awake_of(g, s);
        a == n
    };
    // (up to 15 s for it to be asleep again after what the last cause did about it)
    let rest = |g: &mut Game, s: usize| {
        for _ in 0..900 {
            if g.asleep(s) {
                break;
            }
            g.step();
        }
        g.asleep(s)
    };

    // a round (at a sedan set down on a clear floor: nothing between you and it)
    let base = Vec3::new(2000.0, 0.0, 0.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(40.0, 1.0, 40.0)).unwrap(),
            &BodySettings::new_static()
                .position(v3(base - Vec3::Y))
                .friction(0.9),
        )
        .unwrap();
    let mut set_down = |g: &mut Game, at: Vec3| {
        let slot = g.vehs.len();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.spawn_vehicle("sedan", file, slot as u32 + 1, at, 0.0, false, None)
            .expect("a sedan")
    };
    let s = set_down(&mut g, base + Vec3::new(-20.0, 0.05, -20.0));
    let stand = beside(&g, s, 7.0).with_y(0.0);
    crate::guns::tests::put(&mut g, stand);
    g.players[0].gun = Some(crate::guns::Gun::full(guns::Kind::Pistol));
    g.players[0].slot = 1;
    for _ in 0..30 {
        g.step();
    }
    let before = rest(&mut g, s);
    let (p0, _) = at_of(&g, s);
    g.events.clear();
    crate::guns::tests::shoot_at(&mut g, p0 + Vec3::Y * 0.2);
    g.step();
    let ok = before && whole(&g, s);
    g.step();
    let hits: Vec<String> = g
        .events
        .iter()
        .map(|e| e.to_string().chars().take(70).collect())
        .collect();
    said(
        &g,
        "a round",
        s,
        ok,
        format!(
            "asleep before {before}; every body awake the tick of the shot {ok}; the shot's events {hits:?}"
        ),
    );

    // a blast
    let s = cars.pop().unwrap();
    let before = rest(&mut g, s);
    let at = beside(&g, s, 4.0);
    g.explode(at, 11.0, None, Cause::Other);
    g.step();
    let ok = before && whole(&g, s);
    let v = speed_of(&g, s);
    for _ in 0..120 {
        g.step();
    }
    said(
        &g,
        "a blast 4 m off",
        s,
        ok && v > 0.1,
        format!("asleep before {before}; its chassis at {v:.2} m/s the tick after"),
    );

    // a crate thrown at it
    let s = cars.pop().unwrap();
    let before = rest(&mut g, s);
    let (p0, _) = at_of(&g, s);
    let from = beside(&g, s, 9.0) + Vec3::Y * 0.6;
    let obj = g
        .spawn_loose("crate", from, Quat::IDENTITY, &[], true)
        .expect("a crate");
    let body = g.objs[obj].body.expect("its body");
    let way = (p0 - from).with_y(0.0).normalize();
    let _ = g
        .world
        .body_mut(body)
        .unwrap()
        .set_linear_velocity((way * 14.0 + Vec3::Y * 1.5).into());
    let (mut woke_gap, mut hit) = (None, false);
    for _ in 0..90 {
        g.step();
        let gap = (g.body_at(body) - p0).with_y(0.0).length();
        if woke_gap.is_none() && whole(&g, s) {
            woke_gap = Some(gap);
        }
        hit |= speed_of(&g, s) > 0.05;
    }
    let ok = before && woke_gap.is_some_and(|d| d > 2.0) && hit;
    said(
        &g,
        "a crate thrown at it at 14 m/s",
        s,
        ok,
        format!(
            "asleep before {before}; every body awake with the crate still {woke_gap:?} m from its middle; struck {hit}"
        ),
    );

    // a zombie walking into it
    let s = cars.pop().unwrap();
    let feet = beside(&g, s, 6.0).with_y(0.0);
    let stand = beside(&g, s, -6.0).with_y(0.0);
    crate::guns::tests::put(&mut g, stand);
    let before = rest(&mut g, s);
    let floor = g.floor_at(feet.x, feet.z, 2.0);
    g.spawn_zombie(feet.with_y(floor), 0.0).expect("a zombie");
    let (mut woke, mut near) = (None, f32::NAN);
    for t in 1..=1200u32 {
        g.step();
        if woke.is_none() && whole(&g, s) {
            woke = Some(t as f32 * DT);
            let (p, _) = at_of(&g, s);
            near = g.zombies.last().map_or(f32::NAN, |z| {
                z.body
                    .parts
                    .iter()
                    .map(|&b| g.body_at(b).distance(p))
                    .fold(f32::INFINITY, f32::min)
            });
        }
    }
    said(
        &g,
        "a zombie coming at you through it",
        s,
        before && woke.is_some(),
        format!(
            "asleep before {before}; every body awake {woke:?} s after the zombie was made 6 m from its side, the zombie's nearest part {near:.2} m from its middle then"
        ),
    );
    crate::tests::smart::clear(&mut g);

    // the gravity wand's grab, from 6 m
    let s = cars.pop().unwrap();
    let stand = beside(&g, s, 6.0).with_y(0.0);
    crate::guns::tests::put(&mut g, stand);
    g.players[0].gun = None;
    g.give_wand(0, Tool::Beam);
    for _ in 0..30 {
        g.step();
    }
    let before = rest(&mut g, s);
    let (p0, _) = at_of(&g, s);
    super::aim_at(&mut g, p0 + Vec3::Y * 0.1);
    g.players[0].input.grab = true;
    for _ in 0..35 {
        g.step();
    }
    let held = g.players[0].held == Some(g.vehs[s].built.chassis);
    let all = whole(&g, s);
    g.players[0].input.pitch += 0.35;
    for _ in 0..150 {
        g.step();
    }
    let rise = at_of(&g, s).0.y - p0.y;
    g.players[0].input.grab = false;
    for _ in 0..120 {
        g.step();
    }
    said(
        &g,
        "the gravity wand's grab from 6 m",
        s,
        before && held && all && rise > 0.3,
        format!("asleep before {before}; held {held}, every body awake {all}; lifted {rise:.2} m"),
    );

    // the sword
    let s = cars.pop().unwrap();
    let before = rest(&mut g, s);
    let (p0, r0) = at_of(&g, s);
    g.give_wand(0, Tool::Sword);
    // (walked up to it from 6 m in front, as a player comes to one: one standing still wakes
    // nothing, one walking wakes it from `ON_FOOT` m)
    crate::guns::tests::put(&mut g, (p0 + r0 * Vec3::new(0.0, 0.0, 6.0)).with_y(0.0));
    for _ in 0..20 {
        g.step();
    }
    let still_asleep = g.asleep(s);
    super::aim_at(&mut g, p0 + r0 * Vec3::new(0.0, 0.5, 1.6));
    let mut near = false;
    for _ in 0..120 {
        g.players[0].input.f = 1.0;
        g.step();
        let at = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map_or(Vec3::NAN, |c| Vec3::from(c.position()));
        if (at - p0).with_y(0.0).length() <= 3.3 {
            near = whole(&g, s);
            break;
        }
    }
    g.players[0].input.f = 0.0;
    let near = near && still_asleep;
    super::aim_at(&mut g, p0 + r0 * Vec3::new(0.0, 0.5, 1.6));
    g.events.clear();
    super::wave(&mut g, 0.8, 20);
    let kinds: Vec<String> = g
        .events
        .iter()
        .map(|e| e.to_string().chars().take(60).collect())
        .collect();
    said(
        &g,
        "the sword, from in front of its nose",
        s,
        before && near && !kinds.is_empty(),
        format!(
            "asleep before {before}; asleep with you standing 6 m in front of it, and every body awake with you walked up to 1.4 m from it {near}; the strokes' events {kinds:?}"
        ),
    );
    g.players[0].wand = None;

    // a tyre punctured, and mended
    let s = cars.pop().unwrap();
    let stand = beside(&g, s, 9.0).with_y(0.0);
    crate::guns::tests::put(&mut g, stand);
    for _ in 0..60 {
        g.step();
    }
    let before = rest(&mut g, s);
    // (the corner over the wheel: a point of the chassis above it)
    let corner = |g: &Game| {
        let (p, r) = at_of(g, s);
        let (c, ..) = g.wheel_now(s, 0).expect("its wheel");
        let local = r.inverse() * (c - p);
        (p + r * local.with_y(0.0)).y
    };
    let y0 = corner(&g);
    let (c, ..) = g.wheel_now(s, 0).expect("its wheel");
    let flat = g.puncture(s, 0, "test", c, None);
    g.step();
    let all = whole(&g, s);
    for _ in 0..180 {
        g.step();
    }
    let sank = y0 - corner(&g);
    let again = rest(&mut g, s);
    let fixed = g.fix_tyre(s, 0, None);
    g.step();
    let all2 = whole(&g, s);
    for _ in 0..180 {
        g.step();
    }
    let back = y0 - corner(&g);
    said(
        &g,
        "a tyre punctured, and mended",
        s,
        before && flat && all && sank > 0.02 && again && fixed && all2 && back < sank / 2.0,
        format!(
            "asleep before {before}; flat {flat}, every body awake the next tick {all}, its corner {sank:.3} m lower 3 s on; asleep again {again}; mended {fixed}, awake {all2}, {back:.3} m lower 3 s on"
        ),
    );

    // E at its door: got into, started and driven off; left again (a sedan on the clear floor)
    let s = set_down(&mut g, base + Vec3::new(20.0, 0.05, -20.0));
    let stand = beside(&g, s, 9.0).with_y(0.0);
    crate::guns::tests::put(&mut g, stand);
    for _ in 0..120 {
        g.step();
    }
    let before = rest(&mut g, s);
    let (p0, _) = at_of(&g, s);
    g.enter_running(0, s).expect("in it");
    g.step();
    let all = whole(&g, s);
    let kept = !g.vehs[s].file.chassis.sleeps;
    g.players[0].input.f = 1.0;
    for _ in 0..180 {
        g.step();
    }
    let went = at_of(&g, s).0.distance(p0);
    g.players[0].input.f = -1.0;
    for _ in 0..180 {
        g.step();
    }
    g.players[0].input.f = 0.0;
    g.out_by_door(0);
    let stand = beside(&g, s, 9.0).with_y(0.0);
    crate::guns::tests::put(&mut g, stand);
    let mut again = None;
    for t in 1..=900u32 {
        g.step();
        if again.is_none() && g.asleep(s) {
            again = Some(t as f32 * DT);
        }
    }
    said(
        &g,
        "its driver getting in",
        s,
        before && all && kept && went > 3.0 && again.is_some(),
        format!(
            "asleep before {before}; every body awake the tick after {all}, kept awake {kept}; {went:.1} m in 3 s on W; left again, asleep {again:?} s after"
        ),
    );

    // the ground going from under it: a platform it stands on taken away
    let slot = g.vehs.len();
    let deck = g
        .world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(2.0, 0.4, 4.0)).unwrap(),
            &BodySettings::new_static()
                .position(v3(base + Vec3::Y * 0.4))
                .friction(0.9),
        )
        .unwrap();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    let s = g
        .spawn_vehicle(
            "sedan",
            file,
            slot as u32 + 1,
            base + Vec3::Y * 0.85,
            0.0,
            false,
            None,
        )
        .expect("a sedan");
    for _ in 0..300 {
        g.step();
    }
    let before = g.asleep(s);
    let y0 = at_of(&g, s).0.y;
    g.world.remove_body(deck).expect("the deck gone");
    // (its wheels are looked at every fourth tick, and the look reads what Jolt's last step cast:
    // the step that casts them on nothing, then the look within four ticks more)
    let mut woke = None;
    for t in 1..=5 {
        g.step();
        if woke.is_none() && whole(&g, s) {
            woke = Some(t);
        }
    }
    let all = woke.is_some();
    for _ in 0..90 {
        g.step();
    }
    let fell = y0 - at_of(&g, s).0.y;
    said(
        &g,
        "the deck it stands on taken away",
        s,
        before && all && fell > 0.6,
        format!(
            "asleep before {before}; every body awake {woke:?} ticks after (five at most); it fell {fell:.2} m"
        ),
    );

    // a manhole's lid swung up under it
    if let Some(c) = g.covers.first().map(|c| (c.at, c.shut)) {
        let slot = g.vehs.len();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let floor = g.floor_at(c.0.x, c.0.z, 2.0);
        // (clear of what stands there)
        for o in 0..g.vehs.len() {
            if g.standing(o) && at_of(&g, o).0.distance(c.0) < 8.0 {
                g.despawn_vehicle(o);
            }
        }
        let s = g
            .spawn_vehicle(
                "sedan",
                file,
                slot as u32 + 1,
                c.0.with_y(floor + 0.05),
                0.0,
                false,
                None,
            )
            .expect("a sedan");
        crate::guns::tests::put(&mut g, c.0.with_y(0.0) + Vec3::new(12.0, 0.0, 0.0));
        for _ in 0..300 {
            g.step();
        }
        let before = g.asleep(s);
        g.set_cover(0, !c.1);
        let mut woke = None;
        for t in 1..=240u32 {
            g.step();
            if woke.is_none() && whole(&g, s) {
                woke = Some(t as f32 * DT);
            }
        }
        said(
            &g,
            "a manhole's lid swung under it",
            s,
            before && woke.is_some(),
            format!(
                "asleep before {before}; every body awake {woke:?} s after the lid was told to swing"
            ),
        );
    }
    assert!(bad.is_empty(), "not woken, or not as an awake one: {bad:?}");
}

/// A probe (D-168): why a vehicle at rest is not asleep: its rest's record and its bodies asleep.
#[test]
#[ignore = "a probe: cargo test -p play --release rest_probe -- --ignored --nocapture --test-threads=1"]
fn rest_probe() {
    let mut g = town(0.0);
    let slots: Vec<usize> = std::env::var("SLOTS")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![32, 41]);
    for t in 1..=900u32 {
        g.step();
        if t % 60 != 0 && !(420..426).contains(&t) {
            continue;
        }
        for &s in &slots {
            let v = &g.vehs[s];
            let asleep: Vec<&str> = v
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some() && g.world.body(p.body).is_ok_and(|b| b.is_sleeping()))
                .map(|p| p.id.as_str())
                .collect();
            let (a, n) = awake_of(&g, s);
            let (l, w) = fastest(&g, s);
            println!(
                "REST t {:>5.2} {} slot {s}: {a} of {n} awake, let sleep {}, still {}, at rest {}, why {}, put {}, not before {}, strayed {}; fastest {l:.4} m/s {w:.4} rad/s; asleep with the rest awake: {}; near it last: {:?}; woken {:?} put {}",
                t as f32 * DT,
                v.model,
                v.file.chassis.sleeps,
                v.rest.still,
                v.rest.at_rest.is_some(),
                v.rest.why,
                v.rest.put,
                v.rest.not_before,
                g.strayed_for_test(s),
                asleep.len(),
                g.sleep.near.get(&s),
                g.sleep.woke,
                g.sleep.put
            );
        }
    }
}

/// A probe (D-168): what a trembling vehicle's fastest parts touch. The town's `TREMBLE` (bus,
/// dually, semi) kept awake 8 s; then over a second, each attached body's fastest speed, and for
/// the fastest five what else touched them in a step (the vehicle's own bodies by name, anything
/// else as "the world").
#[test]
#[ignore = "a probe: cargo test -p play --release tremble_probe -- --ignored --nocapture --test-threads=1"]
fn tremble_probe() {
    let models: Vec<String> = std::env::var("TREMBLE")
        .unwrap_or_else(|_| "bus,dually,semi".into())
        .split(',')
        .map(str::to_string)
        .collect();
    let mut g = town(0.0);
    g.sleep.keep_awake = (0..200).collect();
    g.step();
    let slots: Vec<usize> = (0..g.vehs.len())
        .filter(|&s| {
            g.standing(s) && g.vehs[s].ign.parked && models.iter().any(|m| m == g.vehs[s].model)
        })
        .collect();
    g.sleep.keep_awake = slots.clone();
    for _ in 0..480 {
        g.step();
    }
    for &s in &slots {
        let names: Vec<(BodyId, String)> =
            std::iter::once((g.vehs[s].built.chassis, "chassis".to_string()))
                .chain(
                    g.vehs[s]
                        .built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| (p.body, p.id.clone())),
                )
                .collect();
        let mut most = vec![(0.0f32, 0.0f32); names.len()];
        let mut touched: Vec<Vec<String>> = vec![Vec::new(); names.len()];
        let mut ground = vec![false; names.len()];
        for _ in 0..60 {
            g.step();
            for (i, (b, _)) in names.iter().enumerate() {
                if let Ok(x) = g.world.body(*b) {
                    most[i].0 = most[i].0.max(Vec3::from(x.linear_velocity()).length());
                    most[i].1 = most[i].1.max(Vec3::from(x.angular_velocity()).length());
                }
                for (j, (c, name)) in names.iter().enumerate() {
                    if i != j
                        && g.world.were_bodies_in_contact(*b, *c).unwrap_or(false)
                        && !touched[i].contains(name)
                    {
                        touched[i].push(name.clone());
                    }
                }
            }
            // (anything not its own within a hand of it)
            for (i, (b, _)) in names.iter().enumerate() {
                if let Some((lo, hi)) = g.world.body(*b).ok().and_then(|x| x.world_bounds()) {
                    let near = g.world.movable_bounds_in(
                        RVec3::new(lo.x, lo.y, lo.z),
                        RVec3::new(hi.x, hi.y, hi.z),
                    );
                    ground[i] |= near.iter().any(|(o, ..)| {
                        !names.iter().any(|(m, _)| m == o)
                            && g.world.were_bodies_in_contact(*b, *o).unwrap_or(false)
                    });
                }
            }
        }
        let mut order: Vec<usize> = (0..names.len()).collect();
        order.sort_by(|&a, &b| most[b].0.total_cmp(&most[a].0));
        let (cl, ca) = most[0];
        println!(
            "TREMBLE {} (slot {s}): {} bodies; its chassis {cl:.3} m/s {ca:.3} rad/s at most in the second",
            g.vehs[s].model,
            names.len()
        );
        let pairs: Vec<String> = (0..names.len())
            .flat_map(|i| {
                let (names, touched) = (&names, &touched);
                touched[i]
                    .iter()
                    .filter(move |o| names[i].1 < **o)
                    .map(move |o| format!("{} and {}", names[i].1, o))
            })
            .collect();
        let grounded: Vec<&str> = (0..names.len())
            .filter(|&i| ground[i])
            .map(|i| names[i].1.as_str())
            .collect();
        println!(
            "TREMBLE {}   its own bodies that touched each other in the second: {pairs:?}; those that touched something not its own: {grounded:?}",
            g.vehs[s].model
        );
        for &i in order.iter().take(6) {
            let p = g.vehs[s].built.panels.iter().find(|p| p.id == names[i].1);
            let mount = p.map_or("-".to_string(), |p| match p.weld {
                Some(gmat::vehicle::Mount::Weld(_)) => "welded".to_string(),
                Some(gmat::vehicle::Mount::Crush(_)) => "on a crush slider".to_string(),
                Some(gmat::vehicle::Mount::Hinge(_)) => format!(
                    "on a hinge{}",
                    if p.powered.is_some() {
                        " with a motor"
                    } else {
                        ""
                    }
                ),
                Some(gmat::vehicle::Mount::Bend(_)) => "on a bend joint".to_string(),
                Some(gmat::vehicle::Mount::Slide(_)) => "on a slider".to_string(),
                None => "off".to_string(),
            });
            println!(
                "TREMBLE {}   {} ({mount}): {:.3} m/s {:.3} rad/s; touched in a step: {:?}{}",
                g.vehs[s].model,
                names[i].1,
                most[i].0,
                most[i].1,
                touched[i],
                if ground[i] {
                    ", and something not its own"
                } else {
                    ""
                }
            );
        }
    }
}

/// A probe (D-168): why the dead and their pieces never sleep. A zombie dropped dead and another
/// come apart on the far floor, nobody near; 20 s on, each body's parts: cut or not, awake or not,
/// how fast, and how fast at most over the last second.
#[test]
#[ignore = "a probe: cargo test -p play --release pieces_probe -- --ignored --nocapture --test-threads=1"]
fn pieces_probe() {
    let mut g = town(0.0);
    let base = Vec3::new(2000.0, 0.0, 0.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(30.0, 1.0, 30.0)).unwrap(),
            &BodySettings::new_static()
                .position(v3(base - Vec3::Y))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    let mut dead = |g: &mut Game, at: Vec3| {
        g.spawn_zombie_of(0, at, 0.3).expect("a zombie");
        let z = g.zombies.len() - 1;
        if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
            r.stop_motors();
        }
        g.zombies[z].brain = None;
        g.zombies[z].settle = 0;
        z
    };
    let whole = dead(&mut g, base + Vec3::new(-3.0, 0.0, 0.0));
    let gib = dead(&mut g, base + Vec3::new(3.0, 0.0, 0.0));
    for _ in 0..60 {
        g.step();
    }
    let pieces0 = g.pieces.len();
    g.gib_zombie(gib, Vec3::new(0.3, 0.0, 0.2), None).unwrap();
    let _ = whole;
    let secs: usize = std::env::var("PIECES_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let bodies: Vec<(String, h::Body)> = g
        .zombies
        .iter()
        .rev()
        .take(2)
        .map(|z| {
            (
                "a zombie lying dead".to_string(),
                h::Body {
                    id: z.body.id,
                    parts: z.body.parts.clone(),
                    spec: z.body.spec.clone(),
                },
            )
        })
        .chain(g.pieces[pieces0..].iter().map(|b| {
            (
                "a severed piece".to_string(),
                h::Body {
                    id: b.id,
                    parts: b.parts.clone(),
                    spec: b.spec.clone(),
                },
            )
        }))
        .collect();
    let mut most: Vec<Vec<f32>> = bodies
        .iter()
        .map(|(_, b)| vec![0.0; b.parts.len()])
        .collect();
    for t in 0..secs * 60 {
        g.step();
        if t >= secs * 60 - 60 {
            for (k, (_, b)) in bodies.iter().enumerate() {
                for (i, &p) in b.parts.iter().enumerate() {
                    if let Ok(x) = g.world.body(p) {
                        most[k][i] = most[k][i].max(Vec3::from(x.linear_velocity()).length());
                    }
                }
            }
        }
    }
    for (k, (what, b)) in bodies.iter().enumerate() {
        let rows: Vec<String> = b
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, &p)| {
                let x = g.world.body(p).ok()?;
                Some(format!(
                    "{}{} {} {:.3} m/s (most {:.3}) y {:.2}",
                    h::PARTS[i].name,
                    if b.spec.parts[i].cut { " (cut)" } else { "" },
                    if x.is_active() { "awake" } else { "asleep" },
                    Vec3::from(x.linear_velocity()).length(),
                    most[k][i],
                    Vec3::from(x.position()).y
                ))
            })
            .collect();
        println!(
            "PIECES {what} {k}: {} of {} parts awake {secs} s on: {rows:?}",
            b.parts
                .iter()
                .filter(|&&p| g.world.body(p).is_ok_and(|x| x.is_active()))
                .count(),
            b.parts.len()
        );
    }
}

/// How far vehicle `slot` stands from home `home` (m), and how far its heading is off the
/// home's (degrees).
fn off_home(g: &Game, slot: usize, home: usize) -> (f32, f32) {
    let h = &g.city.homes[home];
    let (p, r) = at_of(g, slot);
    let way = Quat::from_rotation_y(h.heading.to_radians()) * Vec3::Z;
    (
        (p - Vec3::from(h.at)).with_y(0.0).length(),
        (r * Vec3::Z)
            .with_y(0.0)
            .normalize_or_zero()
            .dot(way)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees(),
    )
}

/// D-168 (the owner: "tire trucks and trash trucks should sleep until needed", and then: "well, i
/// still want some activity in the city, not just a stagnant abandoned town, so lets keep a trash
/// truck making its rounds"): with nothing lying in the streets the front loader drives its rounds
/// as before, and the rear loader stands in its bay, its engine off, asleep in Jolt, its robot at
/// its wheel; a zombie dead in the south street's lane, the rear loader's engine is started and it
/// goes there by road, the dead is taken in, and it comes home round north of the pad into its bay
/// facing the gate, and sleeps again.
#[test]
fn one_trash_truck_keeps_its_rounds_and_the_other_waits_asleep_until_there_is_a_mess() {
    use crate::trash::{Job, ROUNDS};
    let mut g = crate::tests::trash::town(2.0);
    g.settings.set_for_test(settings::K::DeadLies, 2.0);
    let st = g.city.streets.clone();
    let lane = st[0] + crate::trash::KEEP_RIGHT;
    let (a, b) = (
        Vec3::new(st[0] + 14.0, 0.0, lane),
        Vec3::new(st[2] - 20.0, 0.0, lane),
    );
    crate::tests::trash::clear_street(
        &mut g,
        a - Vec3::X * 10.0,
        b + Vec3::X * 10.0,
        11.0,
        usize::MAX,
    );
    let waiter = 1 - ROUNDS;
    // a minute with nothing to pick up: the one on its rounds goes, the other stows its scoop
    // (about 9 s), rests the wait and sleeps
    let mut slept = None;
    let (mut went, mut was) = (0.0f32, None::<Vec3>);
    let mut round_jobs = std::collections::BTreeSet::new();
    for i in 0..(60.0 / DT) as usize {
        g.step();
        let w = g.trash.trucks[waiter].slot.expect("its truck");
        if slept.is_none() && g.asleep(w) {
            slept = Some(i as f32 * DT);
        }
        let r = g.trash.trucks[ROUNDS].slot.expect("its truck");
        if i % 60 == 0 {
            let p = at_of(&g, r).0;
            went += was.map_or(0.0, |q| q.distance(p));
            was = Some(p);
            let job = format!("{:?}", g.trash.trucks[ROUNDS].job);
            round_jobs.insert(
                job.chars()
                    .take_while(|c| c.is_alphabetic())
                    .collect::<String>(),
            );
        }
    }
    {
        let (r, w) = (
            g.trash.trucks[ROUNDS].slot.unwrap(),
            g.trash.trucks[waiter].slot.unwrap(),
        );
        let (off, turned) = off_home(&g, w, g.trash.trucks[waiter].home);
        println!(
            "SLEEP TRASH a minute with nothing to pick up: the {} on its rounds went {went:.0} m ({round_jobs:?}), engine {:?}, {:.1} km/h then, asleep {}; the {} {:?}, engine {:?}, asleep {} (first {slept:?} s after it was made), its robot at the wheel {}, {off:.2} m and {turned:.1}° off its bay",
            g.vehs[r].model,
            g.vehs[r].ign.run,
            speed_of(&g, r) * 3.6,
            g.asleep(r),
            g.vehs[w].model,
            g.trash.trucks[waiter].job,
            g.vehs[w].ign.run,
            g.asleep(w),
            g.robot_in(w)
        );
        assert!(
            went > 100.0,
            "the one on its rounds went {went} m in a minute"
        );
        assert!(
            !matches!(g.trash.trucks[ROUNDS].job, Job::Wait | Job::Park) && g.vehs[r].ign.running(),
            "the one on its rounds is not on them"
        );
        assert!(
            g.trash.trucks[waiter].job == Job::Wait,
            "the other is not waiting"
        );
        assert!(
            g.vehs[w].ign.run == ignition::Run::Off && g.asleep(w),
            "the other: engine {:?}, asleep {}",
            g.vehs[w].ign.run,
            g.asleep(w)
        );
        assert!(g.robot_in(w), "no robot at its wheel");
        assert!(
            off < 0.5 && turned < 3.0,
            "{off} m and {turned}° off its bay"
        );
    }
    // the ground the loops home go over: level, nothing standing on it, and each loop's way clear
    // as its driver looks along it
    {
        let [dx, dz] = crate::trash::DEPOT;
        let level = g.floor_at(dx, dz, 6.0);
        let (mut off, mut solids) = (0.0f32, 0);
        let mut stands: Vec<String> = Vec::new();
        let (x0, x1, z0, z1) = (dx - 30.0, dx + 36.0, dz - 8.0, dz + 30.0);
        let mut x = x0;
        while x <= x1 {
            let mut z = z0;
            while z <= z1 {
                // (not the bays, where the trucks stand)
                if !(x < dx + 2.0 && x > dx - 12.0 && (z - dz).abs() < 7.0) {
                    let d = (g.floor_at(x, z, 6.0) - level).abs();
                    if d > 0.05 {
                        stands.push(format!("({x:.1}, {z:.1}) {d:.2} m"));
                    }
                    off = off.max(d);
                }
                z += 0.5;
            }
            x += 0.5;
        }
        for p in &g.city.parts {
            let b = match p {
                city::Part::Box { b, .. } => *b,
                city::Part::Rbox { c, h, .. } => [
                    c[0] - h[0],
                    c[1] - h[1],
                    c[2] - h[2],
                    c[0] + h[0],
                    c[1] + h[1],
                    c[2] + h[2],
                ],
                _ => continue,
            };
            if b[4] > 0.2 && b[0] < x1 && b[3] > x0 && b[2] < z1 && b[5] > z0 {
                solids += 1;
            }
        }
        let mut in_the_way: Vec<String> = Vec::new();
        for (n, t) in g.trash.trucks.iter().enumerate() {
            let slot = t.slot.expect("its truck");
            let h = &g.city.homes[t.home];
            let home = Vec3::from(h.at).with_y(0.0);
            let u = Quat::from_rotation_y(h.heading.to_radians()) * Vec3::Z;
            let start = Vec3::new(
                crate::trash::DEPOT[0] + 18.0 + crate::trash::LOOP_FROM,
                0.0,
                dz,
            );
            let pts: Vec<Vec3> = std::iter::once(start)
                .chain(
                    crate::trash::LOOPS[n]
                        .iter()
                        .map(|&[a, c]| home + u * a + Vec3::Z * c),
                )
                .collect();
            let half = g.vehs[slot]
                .bounds
                .1
                .x
                .abs()
                .max(g.vehs[slot].bounds.0.x.abs())
                + 0.5;
            // (the trucks themselves not minded: each in its own bay)
            let own: Vec<BodyId> = g
                .trash
                .trucks
                .iter()
                .filter_map(|t| t.slot)
                .flat_map(|s| {
                    std::iter::once(g.vehs[s].built.chassis)
                        .chain(g.vehs[s].built.panels.iter().map(|p| p.body))
                        .collect::<Vec<_>>()
                })
                .collect();
            for w in pts.windows(2) {
                let d = (w[1] - w[0]).with_y(0.0);
                if let Some(a) = g.look_ahead(
                    slot,
                    w[0].with_y(level + 1.0),
                    d.normalize(),
                    d.length(),
                    half,
                    &own,
                    false,
                    None,
                ) {
                    in_the_way.push(format!(
                        "truck {n}: {:?} {:.1} m along from ({:.0}, {:.0}) to ({:.0}, {:.0})",
                        a.what, a.dist, w[0].x, w[0].z, w[1].x, w[1].z
                    ));
                }
            }
        }
        println!(
            "SLEEP TRASH the ground the loops go over ({x0:.0} to {x1:.0}, {z0:.0} to {z1:.0}): within {off:.3} m of the depot's level on a half-metre grid, {solids} of the town's solids on it; in a loop's way as its driver looks along it: {in_the_way:?}"
        );
        assert!(
            off < 0.05 && solids == 0 && in_the_way.is_empty(),
            "not level and clear: {off} m, {solids} solids; what stands there: {stands:?}; in the way: {in_the_way:?}"
        );
    }
    // a zombie dead in the south street's lane
    let at = a + Vec3::X * 45.0;
    let floor = g.floor_at(at.x, at.z, 2.0);
    g.spawn_zombie_of(0, at.with_y(floor), 0.3)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
        r.stop_motors();
    }
    g.zombies[z].brain = None;
    g.zombies[z].settle = 0;
    let body = crate::trash::ref_part(&g.zombies[z].body);
    let t0 = g.tick;
    let (mut left, mut inside, mut parked) = (None, None, None);
    let mut by = "neither";
    for _ in 0..(600.0 / DT) as usize {
        g.step();
        let secs = (g.tick - t0) as f32 * DT;
        let slot = g.trash.trucks[waiter].slot.unwrap();
        if left.is_none() && g.trash.trucks[waiter].job != Job::Wait {
            left = Some(secs);
        }
        if inside.is_none() && g.world.body(body).is_ok() {
            for (n, t) in g.trash.trucks.iter().enumerate() {
                if t.slot.is_some_and(|s| g.in_truck(s, g.body_at(body))) {
                    inside = Some(secs);
                    by = if n == waiter {
                        "the one that waited"
                    } else {
                        "the one on its rounds"
                    };
                }
            }
        }
        if left.is_some()
            && parked.is_none()
            && secs > left.unwrap() + 5.0
            && g.trash.trucks[waiter].job == Job::Wait
        {
            parked = Some(secs);
        }
        if parked.is_some() && inside.is_some() {
            break;
        }
        if g.tick % 1800 == 0 {
            let t = &g.trash.trucks[waiter];
            let p = g.body_at(g.vehs[slot].built.chassis);
            let job = format!("{:?}", t.job);
            println!(
                "SLEEP TRASH {secs:.0} s: the {} at ({:.1}, {:.1}) {}, blocked {:.1}, stuck {:.1}, ahead {:?}",
                g.vehs[slot].model,
                p.x,
                p.z,
                &job[..job.len().min(8)],
                t.driver.blocked(),
                t.driver.stuck,
                t.driver.ahead.map(|a| (a.what, a.dist))
            );
        }
    }
    // (asleep once it has stood the wait)
    let slot = g.trash.trucks[waiter].slot.unwrap();
    let mut asleep_after = None;
    for i in 0..(60.0 / DT) as usize {
        g.step();
        if g.asleep(slot) {
            asleep_after = Some(i as f32 * DT);
            break;
        }
    }
    let (off, turned) = off_home(&g, slot, g.trash.trucks[waiter].home);
    println!(
        "SLEEP TRASH a zombie dead in the south street: the {} left its depot {left:?} s on, the dead was in a truck {inside:?} s on ({by}), it was parked again {parked:?} s on, {off:.2} m and {turned:.1}° off its bay, engine {:?}, asleep {asleep_after:?} s after it parked",
        g.vehs[slot].model, g.vehs[slot].ign.run
    );
    assert!(left.is_some_and(|t| t < 10.0), "it left {left:?} s on");
    assert!(inside.is_some(), "the dead was not taken in");
    assert!(parked.is_some(), "it did not come home");
    assert!(
        off < 2.5 && turned < 16.0,
        "{off} m and {turned}° off its bay"
    );
    assert!(
        g.vehs[slot].ign.run == ignition::Run::Off && asleep_after.is_some(),
        "not off and asleep"
    );
}

/// D-168 (the owner: "tire trucks and trash trucks should sleep until needed"; he means the tow
/// trucks): with no car to take the tow truck stands at its place in the yard, its engine off,
/// asleep, its robot at its wheel; a sedan wrecked in a street, it sets off once the wreck has lain
/// its half minute, hooks it, brings it to the yard's drop, goes out by the west gate, backs in
/// through it to its place facing as it was made, and sleeps again.
#[test]
fn the_tow_truck_waits_asleep_and_goes_for_a_wreck_and_comes_home() {
    use crate::tests::junk::{AWAY, car_at, wreck, yard_town};
    use crate::tow::Job;
    let mut g = yard_town(1.0, AWAY);
    for _ in 0..900 {
        g.step();
    }
    let slot = g.tow.trucks[0].slot.expect("its truck");
    let home = g.tow.trucks[0].home;
    let (off, turned) = off_home(&g, slot, home);
    println!(
        "SLEEP TOW waiting, 15 s on: {:?}, engine {:?}, asleep {}, its robot at the wheel {}, {off:.2} m and {turned:.1}° off its place",
        g.tow.trucks[0].job,
        g.vehs[slot].ign.run,
        g.asleep(slot),
        g.robot_in(slot)
    );
    assert!(g.tow.trucks[0].job == Job::Wait, "not waiting");
    assert!(g.vehs[slot].ign.run == ignition::Run::Off && g.asleep(slot));
    assert!(g.robot_in(slot), "no robot at its wheel");
    assert!(
        off < 0.5 && turned < 3.0,
        "{off} m and {turned}° off its place"
    );
    let car = car_at(&mut g, "sedan", Vec3::new(80.0, 0.0, 127.0), 90.0);
    wreck(&mut g, car);
    let t0 = g.tick;
    let (mut left, mut hooked, mut dropped, mut parked) = (None, None, None, None);
    for _ in 0..(700.0 / DT) as usize {
        g.step();
        let secs = (g.tick - t0) as f32 * DT;
        let t = &g.tow.trucks[0];
        if left.is_none() && t.job != Job::Wait {
            left = Some(secs);
        }
        if hooked.is_none() && g.tow_hooked(car) {
            hooked = Some(secs);
        }
        if dropped.is_none() && g.junk.dropped.contains(&car) {
            dropped = Some(secs);
        }
        if dropped.is_some() && parked.is_none() && t.job == Job::Wait {
            parked = Some(secs);
            break;
        }
        if g.tick % 1800 == 0 {
            let p = g.body_at(g.vehs[slot].built.chassis);
            println!(
                "SLEEP TOW {secs:.0} s: the truck at ({:.1}, {:.1}) {:?}, blocked {:.1}, stuck {:.1}, left {:.1}",
                p.x,
                p.z,
                t.job,
                t.driver.blocked(),
                t.driver.stuck,
                t.driver.left
            );
        }
    }
    for _ in 0..600 {
        g.step();
    }
    let (off, turned) = off_home(&g, slot, home);
    println!(
        "SLEEP TOW a sedan wrecked in the street: the truck left the yard {left:?} s on, hooked it {hooked:?} s on, dropped it {dropped:?} s on, was parked again {parked:?} s on, {off:.2} m and {turned:.1}° off its place, engine {:?}, asleep 10 s after {}",
        g.vehs[slot].ign.run,
        g.asleep(slot)
    );
    assert!(
        left.is_some_and(|t| t > 25.0 && t < 40.0),
        "it left {left:?} s on"
    );
    assert!(dropped.is_some(), "it did not bring the wreck in");
    assert!(parked.is_some(), "it did not come home");
    assert!(
        off < 3.0 && turned < 20.0,
        "{off} m and {turned}° off its place"
    );
    assert!(
        g.vehs[slot].ign.run == ignition::Run::Off && g.asleep(slot),
        "not off and asleep"
    );
}

/// A probe (D-168): the ground round the trash depot, a metre grid's floor heights as a map (`.`
/// level with the depot, a digit the decimetres over it up to 9, `#` more, `v` under it), and the
/// loops' points.
#[test]
#[ignore = "a probe: cargo test -p play --release depot_ground_probe -- --ignored --nocapture --test-threads=1"]
fn depot_ground_probe() {
    let mut g = crate::tests::trash::town(2.0);
    g.step();
    let [dx, dz] = crate::trash::DEPOT;
    let level = g.floor_at(dx, dz, 3.0);
    println!(
        "DEPOT level {level:.3}; x from {} to {} left to right, z from {} down to {}",
        dx - 40.0,
        dx + 44.0,
        dz + 30.0,
        dz - 30.0
    );
    let mut z = dz + 30.0;
    while z >= dz - 30.0 {
        let mut row = String::new();
        let mut x = dx - 40.0;
        while x <= dx + 44.0 {
            let d = g.floor_at(x, z, 6.0) - level;
            row.push(if d.abs() < 0.05 {
                '.'
            } else if d < 0.0 {
                'v'
            } else if d < 0.95 {
                char::from_digit((d * 10.0).round() as u32, 10).unwrap_or('#')
            } else {
                '#'
            });
            x += 2.0;
        }
        println!("DEPOT z {z:>6.0} {row}");
        z -= 2.0;
    }
    for (n, t) in g.trash.trucks.iter().enumerate() {
        let h = &g.city.homes[t.home];
        let home = Vec3::from(h.at).with_y(0.0);
        let u = Quat::from_rotation_y(h.heading.to_radians()) * Vec3::Z;
        let pts: Vec<String> = crate::trash::LOOPS[n]
            .iter()
            .map(|&[a, c]| {
                let p = home + u * a + Vec3::Z * c;
                format!(
                    "({:.0}, {:.0}) floor {:+.2}",
                    p.x,
                    p.z,
                    g.floor_at(p.x, p.z, 6.0) - level
                )
            })
            .collect();
        println!(
            "DEPOT truck {n}'s bay ({:.0}, {:.0}) facing {:?}, its loop: {pts:?}",
            home.x, home.z, u
        );
    }
    let near: Vec<String> = g
        .world
        .movable_bounds_in(
            RVec3::new(dx - 40.0, level - 0.5, dz - 30.0),
            RVec3::new(dx + 44.0, level + 6.0, dz + 30.0),
        )
        .iter()
        .map(|(_, lo, hi)| format!("({:.0}..{:.0}, {:.0}..{:.0})", lo.x, hi.x, lo.z, hi.z))
        .collect();
    println!(
        "DEPOT bodies that can move there: {} of them: {:?}",
        near.len(),
        &near[..near.len().min(12)]
    );
}

/// A probe (D-168): the stretch limo driven off with a rider standing in its back half: what the
/// rule makes of each half, and how fast the back half's bodies say they go. `PROBE_SIT=1` a
/// third player sat on the back bench by E; `PROBE_DRIVE=1` driven as the limo's own test drives.
#[test]
#[ignore = "a probe: cargo test -p play --release limo_rider_probe -- --ignored --nocapture --test-threads=1"]
fn limo_rider_probe() {
    let on = |k: &str| std::env::var(k).is_ok_and(|v| v == "1");
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..3 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    let (f, r) = g.limo_slots().expect("the limo at home");
    g.despawn_vehicle(r);
    g.despawn_vehicle(f);
    let (f, r) = g
        .limo_into(f, r, Vec3::new(1000.0, 0.0, -1400.0), 0.0)
        .expect("a limo");
    if on("PROBE_AWAKE") {
        g.rouse(f);
        g.rouse(r);
    }
    let say = |g: &Game, what: &str| {
        for s in [f, r] {
            let v = &g.vehs[s];
            let (a, n) = awake_of(g, s);
            let c = g.world.body(v.built.chassis).unwrap();
            println!(
                "LIMO {what} {}: {a} of {n} awake, let sleep {}, why {}, still {}, at rest {}, put {}, parked {}; its chassis {:.2} m/s; put so far {}, woken {:?}",
                v.model,
                v.file.chassis.sleeps,
                v.rest.why,
                v.rest.still,
                v.rest.at_rest.is_some(),
                v.rest.put,
                v.ign.parked,
                Vec3::from(c.linear_velocity()).length(),
                g.sleep.put,
                g.sleep.woke
            );
        }
        let (bp, bq) = at_of(g, r);
        let p = &g.players[1];
        let at = p
            .character
            .and_then(|c| g.world.character(c).ok())
            .map_or(Vec3::NAN, |c| Vec3::from(c.position()));
        let (floor, on_ground) = g.ridden(1);
        println!(
            "LIMO {what} the rider at {:?} in the back half's frame, carried at {:?}, aboard {:?}, on ground {on_ground}, the floor under them {:?}",
            bq.inverse() * (at - bp),
            p.ride_vel,
            p.aboard,
            floor.map(|f| (f.vel, f.spin))
        );
        if let Some(c) = p.character.and_then(|c| g.world.character(c).ok()) {
            let ground = c.ground_body();
            let name = |b: BodyId| {
                g.vehs
                    .iter()
                    .enumerate()
                    .find_map(|(i, v)| {
                        (v.built.chassis == b)
                            .then(|| format!("{} chassis", g.vehs[i].model))
                            .or_else(|| {
                                v.built.panels.iter().find(|q| q.body == b).map(|q| {
                                    format!(
                                        "{} {}{}",
                                        v.model,
                                        q.id,
                                        if q.weld.is_some() { "" } else { " (loose)" }
                                    )
                                })
                            })
                    })
                    .unwrap_or_else(|| format!("{b:?}"))
            };
            let touching: Vec<String> = c
                .active_contacts()
                .iter()
                .map(|k| match k.body {
                    Some(b) => format!(
                        "{} {} {:.3} n {:.2},{:.2},{:.2} v {:.2}",
                        name(b),
                        if g.world.body(b).is_ok_and(|x| x.is_active()) {
                            "awake"
                        } else {
                            "ASLEEP"
                        },
                        k.distance,
                        k.contact_normal.x,
                        k.contact_normal.y,
                        k.contact_normal.z,
                        Vec3::from(k.linear_velocity).length()
                    ),
                    None => format!("a character {:.3}", k.distance),
                })
                .collect();
            println!(
                "LIMO {what} the rider stands on {:?}, its velocity {:?}, touching {touching:?}",
                ground.map(name),
                Vec3::from(c.linear_velocity())
            );
        }
    };
    for _ in 0..120 {
        g.step();
    }
    say(&g, "2 s after it was made");
    g.enter_running(0, f).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    say(&g, "its driver in half a second");
    let (rp, rq) = at_of(&g, r);
    println!("LIMO the back half's chassis at {rp:?} turned {rq:?}");
    for q in &g.vehs[r].built.panels {
        if [
            "bench_l", "seat_r", "seat_r2", "well_l", "floor", "seatback", "roof",
        ]
        .contains(&q.id.as_str())
            && let Ok(b) = g.world.body(q.body)
        {
            println!(
                "LIMO its part {} at {:?} in its frame, turned {:?}, welded {}",
                q.id,
                rq.inverse() * (Vec3::from(b.position()) - rp),
                rq.inverse() * Quat::from(b.rotation()),
                q.weld.is_some()
            );
        }
    }
    if on("PROBE_ROUSE") {
        g.rouse(f);
        g.rouse(r);
    }
    let stand = |g: &mut Game, k: usize, at: Vec3| {
        let cid = g.players[k].character.expect("on their feet");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(at))
            .unwrap();
        g.players[k].vel = Vec3::ZERO;
    };
    let dx: f32 = std::env::var("PROBE_DX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    stand(
        &mut g,
        1,
        rp + rq * Vec3::new(0.4 + dx / 1000.0, 0.05, -0.9),
    );
    if on("PROBE_SIT") {
        stand(&mut g, 2, rp + rq * Vec3::new(-0.2, 0.05, -0.6));
    }
    for _ in 0..30 {
        g.step();
    }
    if on("PROBE_SIT") {
        g.look_at(2, rp + rq * Vec3::new(0.0, 0.62, -1.45));
        crate::seats::tests::press_e(&mut g, 2);
        println!(
            "LIMO the third sat in the back half: {}",
            g.riding(2) == Some(seats::Car::Jolt(r))
        );
    }
    say(&g, "a rider standing in the back");
    for t in 1..=180 {
        if on("PROBE_DRIVE") {
            super::busroll::drive(&mut g, f, 30.0, 0.0);
        } else {
            g.players[0].input.f = 1.0;
            g.step();
        }
        if t % 15 == 0 {
            say(&g, &format!("driven {:.2} s", t as f32 * DT));
        }
    }
}
