//! The cybercabs (D-148): the road driver over the whole town, the seated self-drive hook, the cab
//! itself and its rides. The measures are ignored and print (`CAB ...`); the tests assert.

use super::*;

/// The town's floor seen from above (from 30 m) and from under the bridge's deck (from 3.5 m),
/// and what moves, every metre over the world, written for `train/runs/cabs/map.py`
/// (`CAB_MAP=path`, default the scratch folder's `cab-map.bin`).
#[test]
#[ignore = "a measure: cargo test -p play --release cab_map -- --ignored --nocapture"]
fn cab_map() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    for _ in 0..30 {
        g.step();
    }
    let (x0, z0, n, cell) = (-350.0f32, -350.0f32, 700usize, 1.0f32);
    let mut out: Vec<u8> = Vec::new();
    for &(a, b) in &[(n as f32, n as f32), (x0, z0), (cell, 0.0)] {
        out.extend(a.to_le_bytes());
        out.extend(b.to_le_bytes());
    }
    let moving = [oxijolt::ObjectLayer::MOVING];
    for from in [30.0f32, 3.5] {
        for j in 0..n {
            for i in 0..n {
                let (x, z) = (x0 + (i as f32 + 0.5) * cell, z0 + (j as f32 + 0.5) * cell);
                out.extend(g.floor_at(x, z, from).to_le_bytes());
            }
        }
    }
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (x0 + (i as f32 + 0.5) * cell, z0 + (j as f32 + 0.5) * cell);
            let ray = oxijolt::RayCast::new(
                oxijolt::RVec3::new(x, 30.0, z),
                oxijolt::Vec3::new(0.0, -35.0, 0.0),
            );
            let hit = g
                .world
                .cast_ray(&ray, &QueryFilter::new().object_layers(&moving))
                .ok()
                .flatten()
                .is_some();
            out.push(hit as u8);
        }
    }
    let path = std::env::var("CAB_MAP").unwrap_or_else(|_| "cab-map.bin".into());
    std::fs::write(&path, out).expect("the map written");
    println!(
        "CAB MAP {path}: streets {:?}, half {}, start {:?}, spawn {:?}",
        g.city.streets, g.city.half, g.city.start, g.city.spawn
    );
}

/// Where the places a cab goes to are, as the town has them (for choosing its stops).
#[test]
#[ignore = "a measure: cargo test -p play --release cab_places -- --ignored --nocapture"]
fn cab_places() {
    let c = city::generate(1987);
    let h = c.hospital.as_ref().unwrap();
    println!(
        "CAB hospital doors {:?} facing {} apron {:?} bay {:?}",
        h.doors, h.facing, h.apron, h.bay
    );
    let d = c.dealer.as_ref().unwrap();
    println!(
        "CAB dealer ground {:?} showroom {:?} pad {:?} heading {}",
        d.ground, d.showroom, d.pad, d.heading
    );
    if let Some(p) = c.pits.as_ref() {
        println!("CAB pits garage {:?} behind {}", p.garage, p.behind);
    }
    for (i, hm) in c.homes.iter().enumerate() {
        println!(
            "CAB home {i} {:?} {} at {:?} heading {}",
            hm.kind, hm.model, hm.at, hm.heading
        );
    }
    if let Some(o) = c.outskirts.as_ref() {
        println!("CAB outskirts gates {}", o.gates.len());
    }
    println!(
        "CAB start {:?} spawn {:?} chargers {}",
        c.start,
        c.spawn,
        c.chargers.len()
    );
    for ch in &c.chargers {
        println!("CAB charger {:?}", ch.at);
    }
}

/// The town of 1987 with the cybercabs on (`n` of them, at their ranks), one player at the start,
/// the horde taken away and the spiders told to stand; stepped once (the cabs made).
pub(crate) fn town(n: f32) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.cabs.on = true;
    g.settings.set_for_test(settings::K::Cabs, n);
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

fn steps(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// Cab `n` sent to place `i` as told (no rider), from where it stands: whether it got there and in
/// how long (s), how far from the place it stopped (m) and how far from the kerb's line, the most it
/// went (km/h), and its path.
pub(crate) fn ride(
    g: &mut Game,
    n: usize,
    i: usize,
    most: f32,
) -> (bool, f32, f32, f32, f32, Vec<Vec3>) {
    let slot = g.cabs.cabs[n].slot.expect("a cab");
    // (where it stands in this town, D-180's stage 4)
    let (p_at, p_way) = crate::cab::place_at(&g.city, i);
    g.cabs.cabs[n].job = crate::cab::Job::Told;
    g.cabs.cabs[n].driver.set(crate::cab::stop(p_at, p_way));
    let mut t = 0.0;
    let mut top: f32 = 0.0;
    let mut path = Vec::new();
    while t < most {
        g.step();
        t += DT;
        let (pos, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let v = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        top = top.max(v * 3.6);
        if g.tick % 30 == 0 {
            path.push(pos);
        }
        if g.cabs.cabs[n].driver.arrived {
            break;
        }
    }
    let (pos, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let at = Vec3::from(p_at);
    let way = Vec3::from(p_way);
    let off = (pos - at).with_y(0.0);
    let across = off.dot(crate::autodrive::right_of(way));
    (
        g.cabs.cabs[n].driver.arrived,
        t,
        off.length(),
        across,
        top,
        path,
    )
}

/// The roads the cabs know and a cab's ride from each of the two first ranks to every place, each
/// in a fresh town, the cab set down at its rank (`CAB_ONLY=i` one place): whether it got there, how long it took, how
/// far it stopped from the place and from its kerb, the most it went; and the rides from the
/// fountain's rank written for the map (`CAB_GRAPH=path`).
#[test]
#[ignore = "a measure: cargo test -p play --release cab_routes -- --ignored --nocapture"]
fn cab_routes() {
    let only: Option<usize> = std::env::var("CAB_ONLY").ok().and_then(|v| v.parse().ok());
    let ranks: usize = std::env::var("CAB_RANKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2);
    let mut paths = Vec::new();
    let mut g = town(1.0);
    let (mut ok_n, mut all, mut secs) = (0, 0, 0.0);
    for r in 0..ranks {
        for i in 0..crate::cab::PLACES.len() {
            if only.is_some_and(|o| o != i) {
                continue;
            }
            // (each ride in the town as it is made: what one ride pushed about is not in the next's
            // way)
            if all > 0 {
                g = town(1.0);
            }
            let (at, way) = crate::cab::ranks(&g.city)[r];
            g.place_cab(0, Vec3::from(at), way[0].atan2(way[2]).to_degrees())
                .expect("a cab");
            steps(&mut g, 1.0);
            let (ok, t, off, across, top, path) = ride(&mut g, 0, i, 400.0);
            println!(
                "CAB ROUTE from rank {r} to {}: arrived {ok} in {t:.1} s, {off:.2} m from the stop ({across:.2} across), top {top:.1} km/h",
                crate::cab::PLACES[i].name
            );
            all += 1;
            if ok {
                ok_n += 1;
                secs += t;
            }
            if r == 0 {
                paths.push(path);
            }
        }
    }
    println!(
        "CAB ROUTES: {ok_n} of {all} arrived, {:.1} s on average",
        secs / ok_n.max(1) as f32
    );
    let r = &g.cabs.roads;
    let nodes: Vec<Value> = r.nodes.iter().map(|p| json!([p.x, p.y, p.z])).collect();
    let places: Vec<Value> = crate::cab::PLACES
        .iter()
        .map(|p| json!([p.name, p.at]))
        .chain(crate::cab::RANKS.iter().map(|r| json!(["rank", r.0])))
        .collect();
    let paths: Vec<Value> = paths
        .iter()
        .map(|p| Value::Array(p.iter().map(|q| json!([q.x, q.y, q.z])).collect()))
        .collect();
    let out = json!({"nodes": nodes, "edges": r.edges, "places": places, "paths": paths});
    let path = std::env::var("CAB_GRAPH").unwrap_or_else(|_| "cab-graph.json".into());
    std::fs::write(&path, out.to_string()).unwrap();
}

/// The cab as the game drives it: its weight, its centre's height and the share on its front
/// wheels, its springs standing; 0 to 60 and 100 km/h, its top speed, its stops from 50 and 100 and
/// its turning circle (the measures D-144 took of the everyday cars, `monster_pace`'s).
#[test]
#[ignore = "a measure: cargo test -p play --release cab_specs -- --ignored --nocapture"]
fn cab_specs() {
    let (mut g, slot) = super::busroll::at_the_wheel_of(crate::cab::MODEL, None);
    for _ in 0..120 {
        g.step();
    }
    let w = super::dump::weight_of(&g, slot);
    let loads: Vec<f32> = match g.vehs[slot].built.vehicle {
        Ride::Car(id) => {
            let c = g.world.vehicle(id).unwrap();
            (0..c.wheel_count())
                .filter_map(|i| c.wheel(i).map(|w| w.suspension_lambda / DT))
                .collect()
        }
        _ => Vec::new(),
    };
    let front = (loads[0] + loads[1]) / loads.iter().sum::<f32>();
    let (lo, hi) = g.vehs[slot].bounds;
    println!(
        "CAB WEIGHT: {:.1} kg, its centre {:.3} m up, the frame's middle {:.3} m up, {:.1}% on the front wheels; springs {:?}; {:.2} m long, {:.2} wide",
        w.mass,
        w.centre,
        w.frame_up,
        front * 100.0,
        w.springs,
        hi.z - lo.z,
        hi.x - lo.x
    );
    let m = crate::cab::MODEL;
    let (to60, to100, top, slip) = super::monster::pace(m);
    let (s50, s100) = (
        super::monster::stop_from(m, 50.0),
        super::monster::stop_from(m, 100.0),
    );
    let (kerb, wall) = super::monster::circle(m, 8.0);
    println!(
        "CAB PACE: 0 to 60 km/h {to60:.2} s, to 100 {to100:.2} s, {top:.1} km/h at the top, slip {slip:.1}°; stopped from 50 km/h in {s50:.1} m, from 100 in {s100:.1} m; turning circle {kerb:.1} m kerb to kerb, {wall:.1} m wall to wall"
    );
}

/// Cab `n`'s slot, its chassis's place and its speed (m/s).
fn cab_at(g: &Game, n: usize) -> (usize, Vec3, f32) {
    let slot = g.cabs.cabs[n].slot.expect("a cab");
    let (p, _) = pose(&g.world, g.vehs[slot].built.chassis).expect("standing");
    let v = g
        .world
        .body(g.vehs[slot].built.chassis)
        .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
    (slot, p, v)
}

/// Steps until `done` or `most` s: the seconds it took (`most` if never).
fn until(g: &mut Game, most: f32, done: impl Fn(&Game) -> bool) -> f32 {
    let mut t = 0.0;
    while t < most {
        if done(g) {
            return t;
        }
        g.step();
        t += DT;
    }
    most
}

/// E pressed by player `k`.
fn press_e(g: &mut Game, k: usize) {
    g.players[k].input.act += 1;
    g.step();
    // (a way in or out along a path walked to its end, D-193)
    g.settle_transits();
}

/// The owner: "self driving tesla cybercabs that can take you places on command (menu) (no
/// steering wheel)". In at its rank by the fountain: the keys move nothing (no wheel, no pedals);
/// the dealership picked, it drives there by road and stops at its kerb; E gets you out; empty, it
/// goes off cruising for a fare (D-148's third addition).
#[test]
fn a_cab_takes_its_rider_to_the_dealership_and_drives_off_for_hire() {
    let mut g = town(1.0);
    let (slot, p0, _) = cab_at(&g, 0);
    // (the fountain's rank where the hospital's site has it, D-180's stage 4b addition)
    let rank = Vec3::from(crate::cab::ranks(&g.city)[0].0);
    let out = g.city.sites.hospital.way(Vec3::new(3.2, 0.0, 0.0));
    crate::tests::smart::put(&mut g, rank + out);
    steps(&mut g, 0.5);
    g.enter_vehicle(0, slot).expect("in");
    steps(&mut g, 1.0);
    assert!(g.self_driving(slot), "it drives itself with a rider in it");
    // (the keys of a car: nothing to touch)
    g.players[0].input.f = 1.0;
    g.players[0].input.s = 1.0;
    steps(&mut g, 2.0);
    g.players[0].input.f = 0.0;
    g.players[0].input.s = 0.0;
    let crept = (cab_at(&g, 0).1 - p0).with_y(0.0).length();
    assert!(g.self_driving(slot), "still driving itself");
    g.cab_pick(0, "3");
    let t = until(&mut g, 90.0, |g| {
        matches!(g.cabs.cabs[0].job, crate::cab::Job::Wait(Some(2)))
    });
    let (_, at, v) = cab_at(&g, 0);
    let p = &crate::cab::PLACES[2];
    let off = (at - Vec3::from(p.at)).with_y(0.0);
    let across = off.dot(crate::autodrive::right_of(Vec3::from(p.way)));
    let rows = g.cab_rows(0, slot);
    // E: out
    press_e(&mut g, 0);
    steps(&mut g, 0.5);
    let out = g.players[0].mode == Mode::Walk;
    crate::tests::smart::put(&mut g, Vec3::from(p.at) + Vec3::new(-6.0, 0.0, 0.0));
    // (looking away from it, so as not to hail it again)
    g.players[0].input.yaw = std::f32::consts::FRAC_PI_2;
    let off_for_hire = until(&mut g, 20.0, |g| {
        g.cabs.cabs[0].job == crate::cab::Job::Cruise
    });
    steps(&mut g, 15.0);
    let (_, gone, _) = cab_at(&g, 0);
    let away = (gone - at).with_y(0.0).length();
    println!(
        "CAB RIDE: the keys crept it {crept:.2} m; at the dealership in {t:.1} s, {:.2} m from its stop, {across:.2} m across, {v:.2} m/s; out {out}; off cruising {off_for_hire:.1} s on, {away:.1} m away 15 s after; its battery {:.2}; the screen {:?}",
        off.length(),
        g.vehs[slot].battery.charge,
        rows.iter().map(|r| r.1.as_str()).collect::<Vec<_>>()
    );
    assert!(crept < 0.3, "the keys moved it {crept:.2} m");
    assert!(t < 60.0, "not at the dealership in {t:.1} s");
    assert!(
        off.length() < 1.0 && across.abs() < 0.4,
        "stopped {off:?} from its stop"
    );
    assert!(rows[4].1.contains("DEALERSHIP") && rows[4].0 == crate::screen::ink::YELLOW);
    assert!(out, "E did not get them out");
    assert!(
        off_for_hire < 10.0,
        "not off cruising in {off_for_hire:.1} s"
    );
    assert!(away > 20.0, "only {away:.1} m on 15 s after");
    assert!(g.vehs[slot].battery.charge > 0.99, "its battery ran down");
    let _ = rank;
}

/// Whether cab `n`'s bodies are all asleep in Jolt (its chassis and every panel), and how many of
/// them are awake.
fn cab_awake(g: &Game, n: usize) -> usize {
    let slot = g.cabs.cabs[n].slot.expect("a cab");
    let v = &g.vehs[slot];
    std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .filter(|&b| g.world.body(b).is_ok_and(|b| b.is_active()))
        .count()
}

/// D-166's second round (the owner: "either sleeping vehicles, or sleeping sections"): a cab
/// resting at its rank, held and empty, falls asleep in Jolt, chassis and panels, as the lot's parked
/// cars do (its 37 bodies were awake every tick); hailed from the sidewalk it wakes, comes to the kerb
/// beside you and waits; its rank's wait over, another wakes and drives off for hire.
#[test]
fn a_resting_cab_sleeps_and_wakes_to_a_hail_and_to_drive_off() {
    let mut g = town(2.0);
    let bodies = {
        let slot = g.cabs.cabs[0].slot.expect("a cab");
        1 + g.vehs[slot].built.panels.len()
    };
    // (held at their ranks a while)
    for c in g.cabs.cabs.iter_mut() {
        c.job = crate::cab::Job::Rank(u64::MAX);
    }
    let asleep = until(&mut g, 6.0, |g| {
        cab_awake(g, 0) == 0 && cab_awake(g, 1) == 0
    });
    let (_, p0, _) = cab_at(&g, 0);
    steps(&mut g, 3.0);
    let (_, p1, v1) = cab_at(&g, 0);
    let crept = (p1 - p0).length();
    let still_asleep = cab_awake(&g, 0) + cab_awake(&g, 1);
    // hailed from 40 m down the street (as `looking_at_a_cab_...`): it wakes and comes
    // (40 m down the street from the fountain's rank, where the hospital's site has it)
    let stand = g.city.sites.hospital.point(Vec3::new(-31.0, 0.0, 147.0));
    crate::tests::smart::put(&mut g, stand);
    steps(&mut g, 0.3);
    look_at_cab(&mut g, 0);
    let hailed = until(&mut g, 3.0, |g| {
        matches!(g.cabs.cabs[0].job, crate::cab::Job::Fetch(..))
    });
    g.players[0].input.yaw = 0.0;
    steps(&mut g, 0.5);
    let woke = cab_awake(&g, 0);
    let there = until(&mut g, 60.0, |g| {
        matches!(g.cabs.cabs[0].job, crate::cab::Job::Greet(..))
    });
    let (_, at, _) = cab_at(&g, 0);
    let came = (at - p1).with_y(0.0).length();
    // the other's wait over: off for hire
    let tick = g.tick;
    g.cabs.cabs[1].job = crate::cab::Job::Rank(tick);
    let (_, q0, _) = cab_at(&g, 1);
    steps(&mut g, 8.0);
    let (_, q1, _) = cab_at(&g, 1);
    let off = (q1 - q0).with_y(0.0).length();
    let woke1 = cab_awake(&g, 1);
    println!(
        "CAB SLEEP: {bodies} bodies a cab; both asleep {asleep:.1} s on, then {still_asleep} awake 3 s later, crept {crept:.4} m at {v1:.3} m/s; hailed {hailed:.1} s, {woke} awake 0.5 s on, beside you {there:.1} s on, {came:.1} m from its rank; the other off for hire, {off:.1} m in 8 s, {woke1} awake",
    );
    assert!(asleep < 6.0, "not asleep in 6 s");
    assert_eq!(still_asleep, 0, "woke at rest");
    assert!(crept < 0.005, "crept {crept:.4} m asleep");
    assert!(hailed < 1.5, "not hailed in {hailed:.1} s");
    assert!(woke > 0, "still asleep when hailed");
    assert!(
        there < 40.0 && came > 10.0,
        "came {came:.1} m in {there:.1} s"
    );
    assert!(off > 20.0, "only {off:.1} m off its rank in 8 s");
    assert!(woke1 > 0, "asleep while driving off");
}

/// Player 0 at `stand` on foot looking at cab `n`'s middle: the yaw and pitch set.
fn look_at_cab(g: &mut Game, n: usize) {
    let slot = g.cabs.cabs[n].slot.expect("a cab");
    let at = cab_at_slot(g, slot).0 + Vec3::Y * 0.4;
    let (eye, _) = g.look_of(0).expect("looking");
    let d = at - eye;
    g.players[0].input.yaw = (-d.x).atan2(-d.z);
    g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

/// The owner (2026-11-12): "you should be able to stand on a sidewalk or road and look in the
/// direction of a cyber cab to hail it". Standing on the sidewalk 40 m down the street from a cab
/// at its rank, looking at it: it is hailed after a second (not before), says so, comes to the
/// kerb beside you and waits; E gets you in, and the screen's places take you on as before.
#[test]
fn looking_at_a_cab_from_the_sidewalk_hails_it_and_it_pulls_over_beside_you() {
    let mut g = town(1.0);
    let (slot, _, _) = cab_at(&g, 0);
    // (40 m down the street from the fountain's rank, where the hospital's site has it)
    let stand = g.city.sites.hospital.point(Vec3::new(-31.0, 0.0, 147.0));
    crate::tests::smart::put(&mut g, stand);
    steps(&mut g, 0.3);
    look_at_cab(&mut g, 0);
    steps(&mut g, 0.6);
    let early = g.cabs.cabs[0].job;
    let hailed = 0.9
        + until(&mut g, 3.0, |g| {
            matches!(g.cabs.cabs[0].job, crate::cab::Job::Fetch(..))
        });
    let said = g.events.iter().any(|e| e["k"] == "cabhail");
    g.players[0].input.yaw = 0.0;
    let there = until(&mut g, 60.0, |g| {
        matches!(g.cabs.cabs[0].job, crate::cab::Job::Greet(..))
    });
    steps(&mut g, 1.0);
    let (at, v) = cab_at_slot(&g, slot);
    let feet = g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .unwrap();
    let beside = (at - feet).with_y(0.0).length();
    let rows = g.cab_rows(0, slot);
    g.enter_vehicle(0, slot).expect("in");
    steps(&mut g, 1.0);
    let waiting = g.cabs.cabs[0].job;
    g.cab_pick(0, "1");
    steps(&mut g, 1.0);
    println!(
        "CAB HAIL: {early:?} after 0.9 s of looking; hailed at {hailed:.1} s, the event {said}; beside you {there:.1} s on, {beside:.1} m from your feet at {v:.2} m/s, its screen {:?}; in, {waiting:?}, then {:?}",
        rows[rows.len() - 2].1,
        g.cabs.cabs[0].job
    );
    assert!(
        matches!(early, crate::cab::Job::Rank(_)),
        "hailed early: {early:?}"
    );
    assert!(hailed < 1.5, "not hailed in {hailed:.1} s");
    assert!(said, "no hail event");
    assert!(there < 40.0, "not beside them in {there:.1} s");
    assert!(
        beside < 8.0 && v < 0.5,
        "{beside:.1} m from them at {v:.2} m/s"
    );
    assert!(rows[rows.len() - 2].1.contains("E TO GET IN"));
    assert_eq!(waiting, crate::cab::Job::Wait(None));
    assert_eq!(g.cabs.cabs[0].job, crate::cab::Job::Ride(0));
}

/// Hailing at different places (`cab_hail_times`): a cab set down cruising at `from` facing
/// `heading`, a player at `stand` looking at it until hailed: the seconds from the hail to its stop
/// beside them, and how far from their feet it stopped.
fn hail_once(from: Vec3, heading: f32, stand: Vec3) -> (bool, f32, f32) {
    let mut g = town(1.0);
    g.place_cab(0, from, heading).expect("a cab");
    g.cab_cruise(0);
    crate::tests::smart::put(&mut g, stand);
    steps(&mut g, 0.3);
    let mut hailed = None;
    for _ in 0..(5.0 / DT) as usize {
        look_at_cab(&mut g, 0);
        g.step();
        if matches!(g.cabs.cabs[0].job, crate::cab::Job::Fetch(..)) {
            hailed = Some(g.tick);
            break;
        }
    }
    let Some(_) = hailed else {
        return (false, 0.0, 0.0);
    };
    g.players[0].input.yaw += std::f32::consts::PI;
    let t = until(&mut g, 120.0, |g| {
        matches!(g.cabs.cabs[0].job, crate::cab::Job::Greet(..))
    });
    let slot = g.cabs.cabs[0].slot.unwrap();
    let at = cab_at_slot(&g, slot).0;
    let feet = g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .unwrap();
    (t < 120.0, t, (at - feet).with_y(0.0).length())
}

/// From the hail to the pick-up at six places: on the cab's kerb ahead of it, across the street
/// ahead, behind it, on the road, round a corner, and downtown across the main street.
#[test]
#[ignore = "a measure: cargo test -p play --release cab_hail_times -- --ignored --nocapture"]
fn cab_hail_times() {
    let spots: [(&str, Vec3, f32, Vec3); 6] = [
        (
            "its kerb ahead",
            Vec3::new(-37.0, 0.0, 186.0),
            180.0,
            Vec3::new(-31.0, 0.0, 150.0),
        ),
        (
            "across ahead",
            Vec3::new(-37.0, 0.0, 186.0),
            180.0,
            Vec3::new(-51.0, 0.0, 150.0),
        ),
        (
            "behind it",
            Vec3::new(-37.0, 0.0, 160.0),
            180.0,
            Vec3::new(-31.0, 0.0, 190.0),
        ),
        (
            "on the road",
            Vec3::new(-37.0, 0.0, 186.0),
            180.0,
            Vec3::new(-40.0, 0.0, 140.0),
        ),
        (
            "round a corner",
            Vec3::new(-37.0, 0.0, 100.0),
            180.0,
            Vec3::new(-20.0, 0.0, 128.0),
        ),
        (
            "downtown across",
            Vec3::new(10.0, 0.0, -38.0),
            90.0,
            Vec3::new(-5.0, 0.0, -50.0),
        ),
    ];
    let mut times = Vec::new();
    for (name, from, heading, stand) in spots {
        let (ok, t, off) = hail_once(from, heading, stand);
        println!(
            "CAB HAIL {name}: picked up {ok} {t:.1} s after the hail, {off:.1} m from their feet"
        );
        if ok {
            times.push(t);
        }
    }
    println!(
        "CAB HAILS: {} of {} picked up, {:.1} s on average",
        times.len(),
        spots.len(),
        times.iter().sum::<f32>() / times.len().max(1) as f32
    );
}

/// A pick on the way plans again from where it is; X pulls it over at the kerb ahead; E in a moving
/// cab has it pull over and lets the rider out once it stops.
#[test]
fn a_new_pick_on_the_way_plans_again_and_x_pulls_over() {
    let mut g = town(1.0);
    let (slot, _, _) = cab_at(&g, 0);
    // (the fountain's rank where the hospital's site has it, D-180's stage 4b addition)
    let rank = Vec3::from(crate::cab::ranks(&g.city)[0].0);
    let out = g.city.sites.hospital.way(Vec3::new(3.2, 0.0, 0.0));
    crate::tests::smart::put(&mut g, rank + out);
    steps(&mut g, 0.5);
    g.enter_vehicle(0, slot).expect("in");
    g.cab_pick(0, "8");
    steps(&mut g, 8.0);
    let (_, a, v_a) = cab_at(&g, 0);
    g.cab_pick(0, "1");
    let t = until(&mut g, 120.0, |g| {
        matches!(g.cabs.cabs[0].job, crate::cab::Job::Wait(Some(0)))
    });
    let (_, at, _) = cab_at(&g, 0);
    let off = (at - Vec3::from(crate::cab::place_at(&g.city, 0).0))
        .with_y(0.0)
        .length();
    // downtown again, and X on the way (in the town and running along a street, not turning a
    // corner, wherever the hospital's site sent it from, D-180's stage 4b addition)
    g.cab_pick(0, "8");
    steps(&mut g, 10.0);
    let h = g.city.half - 10.0;
    let moved = !g.city.sites.hospital.is_home();
    let st = g.city.streets.clone();
    until(&mut g, 60.0, |g| {
        let (_, p, v) = cab_at(g, 0);
        // (from a moved hospital, mid-block too: well clear of the crossings, where it pulls in
        // at a kerb ahead and not round a corner)
        let clear = !moved
            || st.iter().all(|&x| {
                st.iter()
                    .all(|&z| p.with_y(0.0).distance(Vec3::new(x, 0.0, z)) > 30.0)
            });
        p.x.abs() < h && p.z.abs() < h && v > 9.0 && clear
    });
    let (_, b, v_b) = cab_at(&g, 0);
    g.cab_pick(0, "stop");
    let over = until(&mut g, 30.0, |g| {
        matches!(g.cabs.cabs[0].job, crate::cab::Job::Wait(None))
    });
    let (_, c, _) = cab_at(&g, 0);
    let kerb = g.cabs.roads.on_road(c).map_or(f32::NAN, |(e, _, across)| {
        g.cabs.roads.half[e] - across.abs()
    });
    // on again, and E while it moves: it pulls over and lets them out
    g.cab_pick(0, "8");
    steps(&mut g, 6.0);
    let v_c = cab_at(&g, 0).2;
    press_e(&mut g, 0);
    let still_in = g.players[0].mode != Mode::Walk;
    let out = until(&mut g, 30.0, |g| g.players[0].mode == Mode::Walk);
    println!(
        "CAB PICKS: {v_a:.1} m/s at ({:.0}, {:.0}) when the hospital was picked; there in {t:.1} s more, {off:.2} m from its stop; {v_b:.1} m/s at ({:.0}, {:.0}) when X was pressed, stopped in {over:.1} s, its side's middle {kerb:.2} m from the kerb; {v_c:.1} m/s at E, out {out:.1} s after",
        a.x, a.z, b.x, b.z
    );
    assert!(v_a > 3.0 && v_b > 3.0 && v_c > 3.0, "it was not on its way");
    assert!(t < 90.0 && off < 1.0, "the new pick: {t:.1} s, {off:.2} m");
    assert!(over < 20.0, "it did not pull over in {over:.1} s");
    assert!(kerb < 2.5, "pulled over {kerb:.2} m from the kerb");
    assert!(still_in, "out of a moving cab");
    assert!(out < 20.0, "not let out in {out:.1} s");
}

/// The seated self-drive hook on a car with controls: a sedan with a driver of its own drives
/// itself with a player at its wheel; W takes it over (its own driver's inputs no longer used);
/// T hands it back and it drives on.
#[test]
fn a_seated_driver_takes_over_and_hands_back() {
    use crate::autodrive::{Driver, Goal, Roads};
    let (mut g, slot) = super::busroll::at_the_wheel_of("sedan", None);
    for _ in 0..60 {
        g.step();
    }
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let f = (r * Vec3::Z).with_y(0.0).normalize();
    let mut d = Driver::whole(
        Goal::Follow {
            points: vec![p, p + f * 400.0],
            reverse: false,
        },
        8.0,
        8.0,
        4.0,
        crate::cab::CORNER,
        3,
    );
    let roads = Roads::default();
    g.allow_self_drive(slot, true);
    let drive = |g: &mut Game, d: &mut Driver, secs: f32| {
        for _ in 0..(secs / DT) as usize {
            if g.may_auto_drive(slot) {
                let c = g.auto_drive(slot, d, &roads);
                g.auto_command(slot, c);
            }
            g.step();
        }
    };
    drive(&mut g, &mut d, 6.0);
    let a = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    let itself = (a - p).with_y(0.0).length();
    // W, then the brake held: the player's
    g.players[0].input.f = 1.0;
    drive(&mut g, &mut d, 0.2);
    let taken = !g.self_driving(slot);
    g.players[0].input.f = -1.0;
    g.players[0].input.hb = true;
    drive(&mut g, &mut d, 4.0);
    let b = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    drive(&mut g, &mut d, 3.0);
    let held = (pose(&g.world, g.vehs[slot].built.chassis).unwrap().0 - b)
        .with_y(0.0)
        .length();
    g.players[0].input.f = 0.0;
    g.players[0].input.hb = false;
    // T: handed back
    g.players[0].input.autos += 1;
    drive(&mut g, &mut d, 0.2);
    let back = g.self_driving(slot);
    let c = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    drive(&mut g, &mut d, 6.0);
    let on = (pose(&g.world, g.vehs[slot].built.chassis).unwrap().0 - c)
        .with_y(0.0)
        .length();
    println!(
        "CAB HOOK: by itself {itself:.1} m in 6 s; taken over {taken}, held {held:.2} m in 3 s; handed back {back}, on {on:.1} m in 6 s"
    );
    assert!(itself > 15.0, "it drove itself {itself:.1} m");
    assert!(taken, "W did not take it over");
    assert!(held < 0.3, "its own driver moved it {held:.2} m");
    assert!(back, "T did not hand it back");
    assert!(on > 15.0, "handed back, it went {on:.1} m");
}

/// The setting: at 0 none; at 2 the fountain's and downtown's; back at 0, none (nobody near).
#[test]
fn no_cabs_with_the_setting_at_0() {
    let cabs = |g: &Game| {
        (0..g.vehs.len())
            .filter(|&s| g.vehs[s].model == crate::cab::MODEL && g.standing(s))
            .map(|s| pose(&g.world, g.vehs[s].built.chassis).unwrap().0)
            .collect::<Vec<_>>()
    };
    let mut g = town(0.0);
    let none = cabs(&g).len();
    g.settings.set_for_test(settings::K::Cabs, 2.0);
    steps(&mut g, 2.0);
    let two = cabs(&g);
    // (away from them)
    crate::tests::smart::put(&mut g, Vec3::new(-123.0, 0.0, -200.0));
    g.settings.set_for_test(settings::K::Cabs, 0.0);
    steps(&mut g, 2.0);
    let after = cabs(&g).len();
    let fresh_game = {
        let mut h = Game::new(1987, &repo_root()).expect("a game");
        h.step();
        cabs(&h).len()
    };
    println!(
        "CAB COUNT: {none}, then {:?}, then {after}; a test's game {fresh_game}",
        two
    );
    assert_eq!(none, 0);
    assert_eq!(two.len(), 2);
    for (k, p) in two.iter().enumerate() {
        let r = Vec3::from(crate::cab::ranks(&g.city)[k].0);
        assert!((*p - r).with_y(0.0).length() < 0.5, "cab {k} at {p:?}");
    }
    assert_eq!(after, 0);
    assert_eq!(fresh_game, 0);
}

/// Wrecked, with nobody near, a fresh one stands at its rank a minute on.
#[test]
fn a_wrecked_cab_is_replaced_at_its_rank() {
    let mut g = town(1.0);
    crate::tests::smart::put(&mut g, Vec3::new(-123.0, 0.0, -200.0));
    let (slot, _, _) = cab_at(&g, 0);
    g.blow_up_vehicle(slot, None);
    steps(&mut g, 2.0);
    let wrecked = g.wrecked(slot) || g.vehs[slot].burning;
    let t = 2.0 + until(&mut g, 80.0, |g| g.cabs.cabs[0].fresh > 0);
    steps(&mut g, 1.0);
    let (_, p, _) = cab_at(&g, 0);
    let r = Vec3::from(crate::cab::ranks(&g.city)[0].0);
    println!(
        "CAB WRECKED: {wrecked}; a fresh one {t:.1} s on, {:.2} m from its rank's place",
        (p - r).with_y(0.0).length()
    );
    assert!(wrecked);
    assert!(t > 59.0 && t < 70.0, "a fresh one at {t:.1} s");
    assert!((p - r).with_y(0.0).length() < 0.5);
    assert!(!g.wrecked(cab_at(&g, 0).0), "the fresh one is whole");
}

/// The whole town's roads: the highway's ring closed round at its heights (the bridge 7 m up), none
/// of it on the race track, every place's and rank's stop beside a street that runs the way it
/// comes, and a way there from each rank's street.
#[test]
fn the_whole_towns_roads_reach_every_place() {
    let c = city::generate(1987);
    let r = crate::autodrive::Roads::whole(&c, crate::cab::HIGHWAY);
    let h0 = c.half + city::HW_VERGE;
    let ring: Vec<usize> = (0..r.edges.len())
        .filter(|&e| r.speed[e].is_some())
        .collect();
    let mut up = 0.0f32;
    for &e in &ring {
        for n in r.edges[e] {
            let p = r.nodes[n];
            let out = city::out_of(p, h0);
            assert!(
                (out - city::HW_WIDTH / 2.0).abs() < 0.01,
                "a ring node {out:.2} m out"
            );
            assert!((p.y - c.road_y(p)).abs() < 1e-4);
            up = up.max(p.y);
        }
    }
    // (each ring node on two ring edges: closed)
    for &e in &ring {
        for n in r.edges[e] {
            let k = ring.iter().filter(|&&f| r.edges[f].contains(&n)).count();
            assert_eq!(k, 2, "ring node {n} on {k} ring edges");
        }
    }
    // (no node out past the highway's outer edge)
    for p in &r.nodes {
        assert!(
            city::out_of(*p, h0) <= city::HW_WIDTH,
            "a node at {p:?} out past the highway"
        );
    }
    let stops: Vec<([f32; 3], [f32; 3])> = crate::cab::PLACES
        .iter()
        .map(|p| (p.at, p.way))
        .chain(crate::cab::RANKS.iter().copied())
        .collect();
    for (at, way) in &stops {
        let (a, _) = r
            .beside(Vec3::from(*at), Vec3::from(*way))
            .expect("beside a street");
        for (rank, _) in crate::cab::RANKS {
            let s = r.nearest(Vec3::from(rank));
            assert!(r.route(s, a).is_some(), "no way from {rank:?} to {at:?}");
        }
    }
    println!(
        "CAB ROADS: {} nodes, {} edges ({} the highway's), the highest {up:.2} m",
        r.nodes.len(),
        r.edges.len(),
        ring.len()
    );
    assert!((up - city::BRIDGE_UP).abs() < 0.01);
}

/// Every place's stop and every rank's place is clear for a cab: on the road (not a sidewalk), no
/// vehicle the town parks, no solid, no source's manhole within its footprint and a margin.
#[test]
fn the_stops_and_ranks_stand_clear() {
    let mut g = town(0.0);
    steps(&mut g, 1.0);
    // (where they stand in this town, D-180's stage 4: the town's places' on their sites)
    let ranks = crate::cab::ranks(&g.city);
    let stops: Vec<(&str, [f32; 3], [f32; 3])> = crate::cab::PLACES
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (at, way) = crate::cab::place_at(&g.city, i);
            (p.name, at, way)
        })
        .chain(ranks.iter().map(|r| ("a rank", r.0, r.1)))
        .collect();
    let mut bad = Vec::new();
    for (name, at, way) in stops {
        let (at, u) = (Vec3::from(at), Vec3::from(way));
        let side = crate::autodrive::right_of(u);
        // (the cab 4.45 m by 1.8, a metre more each way)
        for i in -6..=6 {
            for j in -3..=3 {
                let p = at + u * (i as f32 * 0.55) + side * (j as f32 * 0.45);
                // (over the town's ground, where it has hills, D-186)
                let floor = g.floor_at(p.x, p.z, 4.0) - g.ground_at(p.x, p.z);
                // (on the road, not up on a sidewalk: they are 0.15 m up)
                if floor > 0.05 {
                    bad.push(format!(
                        "{name}: something {floor:.2} m high at ({:.1}, {:.1})",
                        p.x, p.z
                    ));
                }
            }
        }
        for (s, v) in g.vehs.iter().enumerate() {
            if let Some((p, _)) = pose(&g.world, v.built.chassis)
                && (p - at).with_y(0.0).length() < 5.0
            {
                bad.push(format!(
                    "{name}: the {} (slot {s}) at ({:.1}, {:.1})",
                    v.model, p.x, p.z
                ));
            }
        }
        // (no lamp post at the sidewalk's edge in the last 8 m of its way in or the 4 m on: its
        // driver, looking toward the kerb as it pulls in, takes one for something in its way and
        // stops short, 4 m off its kerb, as it did 2 m past the post in front of the court house)
        for post in &g.city.posts {
            let rel = (post.base - at).with_y(0.0);
            let (along, across) = (rel.dot(u), rel.dot(side));
            if (-8.0..4.0).contains(&along) && across.abs() < 2.6 {
                bad.push(format!(
                    "{name}: a lamp post {along:.1} m along, {across:.1} m across"
                ));
            }
        }
        for src in &g.sources {
            if (*src - at).with_y(0.0).length() < 4.0 {
                bad.push(format!("{name}: a source at ({:.1}, {:.1})", src.x, src.z));
            }
        }
    }
    // (and none where the factory's deliveries leave a street for the garage, the pits or the
    // showroom, D-149: 12 m and more from each stretch of their roads off a street's middle)
    let roads = crate::factory::roads(&g.city);
    let on_street = |p: Vec3, q: Vec3| {
        g.city.streets.iter().any(|&s| {
            ((p.x - s).abs() < 0.01 && (q.x - s).abs() < 0.01)
                || ((p.z - s).abs() < 0.01 && (q.z - s).abs() < 0.01)
        })
    };
    for &[a, b] in &roads.edges {
        let (p, q) = (roads.nodes[a].with_y(0.0), roads.nodes[b].with_y(0.0));
        if on_street(p, q) {
            continue;
        }
        // (where they stand in this town, D-180's stage 4)
        let ranks = crate::cab::ranks(&g.city);
        for (name, at) in crate::cab::PLACES
            .iter()
            .enumerate()
            .map(|(i, p)| (p.name, crate::cab::place_at(&g.city, i).0))
            .chain(ranks.iter().map(|r| ("a rank", r.0)))
        {
            let at = Vec3::from(at).with_y(0.0);
            let d = q - p;
            let t = ((at - p).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let off = (p + d * t).distance(at);
            if off < 12.0 {
                bad.push(format!(
                    "{name}: {off:.1} m from a delivery's way ({:.1}, {:.1}) to ({:.1}, {:.1})",
                    p.x, p.z, q.x, q.z
                ));
            }
        }
    }
    bad.sort();
    bad.dedup();
    println!("CAB STOPS: {bad:?}");
    assert!(bad.is_empty(), "{bad:?}");
}

/// What the cabs cost (`trash_step_time`'s way): the town as the game runs it with one player at the
/// start, 1,200 steps after 120, with `CAB_STEP` cabs (2) and with none, then a minute on with the
/// first two out on rides to the junk yard and the works yard.
#[test]
#[ignore = "a measure: cargo test -p play --release cab_step_time -- --ignored --nocapture --test-threads=1"]
fn cab_step_time() {
    let n: f32 = std::env::var("CAB_STEP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0);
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
    let measure = |g: &mut Game, what: &str| {
        let (t0, c0) = (std::time::Instant::now(), cpu());
        for _ in 0..1200 {
            g.step();
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 1200.0;
        let c1 = cpu();
        let (user, sys) = ((c1.0 - c0.0) / 1200.0, (c1.1 - c0.1) / 1200.0);
        eprintln!(
            "CAB STEP {what}: {ms:.2} ms a step ({user:.2} ms of CPU in the process, {sys:.2} in the kernel), {} bodies, {} awake",
            g.world.body_count(),
            g.world.active_body_poses().len()
        );
    };
    // (held at their ranks for the measure; with resting cabs kept awake as before D-166's second
    // round, and asleep)
    for (cabs, awake) in [(n, true), (n, false), (0.0, false)] {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.cabs.on = true;
        g.cabs.no_sleep = awake;
        g.settings.set_for_test(settings::K::Cabs, cabs);
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        g.step();
        for c in g.cabs.cabs.iter_mut() {
            c.job = crate::cab::Job::Rank(u64::MAX);
        }
        for _ in 0..119 {
            g.step();
        }
        let how = if awake { "kept awake" } else { "let sleep" };
        measure(&mut g, &format!("{cabs} cabs at their ranks, {how}"));
        if cabs > 1.0 && !awake {
            for (k, i) in [(0usize, 9usize), (1, 5)] {
                let (p_at, p_way) = crate::cab::place_at(&g.city, i);
                g.cabs.cabs[k].job = crate::cab::Job::Told;
                g.cabs.cabs[k].driver.set(crate::cab::stop(p_at, p_way));
            }
            measure(&mut g, &format!("{cabs} cabs, two on rides"));
        }
    }
}

/// D-166's second round, a measure only (the owner's call, not made): what the step would save if the
/// town's parked vehicles nobody has driven slept in Jolt as the lot's cars do (`park_asleep`). Two
/// games of the same seed stepped alike, in one every vehicle the world parked and nobody drives let
/// sleep from the first tick; the CPU a step and the bodies awake in each over the same 20 s.
#[test]
#[ignore = "a measure: cargo test -p play --release parked_step_time -- --ignored --nocapture --test-threads=1"]
fn parked_step_time() {
    let cpu = || {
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
    };
    for sleep in [false, true] {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        g.step();
        let mut parked = 0;
        if sleep {
            for slot in 0..g.vehs.len() {
                if g.vehs[slot].ign.parked
                    && g.vehs[slot].driver.is_none()
                    && !g.vehs[slot].file.chassis.sleeps
                {
                    g.park_asleep(slot);
                    parked += 1;
                }
            }
        }
        for _ in 0..119 {
            g.step();
        }
        let c0 = cpu();
        let mut awake = 0;
        for k in 0..1200 {
            g.step();
            if k % 60 == 0 {
                awake += g.world.active_body_poses().len();
            }
        }
        eprintln!(
            "PARKED STEP {}: {:.2} ms of CPU a step, {} bodies, {} awake on average ({parked} vehicles let sleep)",
            if sleep {
                "parked vehicles asleep"
            } else {
                "as it is"
            },
            (cpu() - c0) / 1200.0,
            g.world.body_count(),
            awake / 20
        );
    }
}

/// D-148's addition (the owner: "i think the self driving cars should watch for cars and other big
/// debris but not players, and certainly not zombies, that sounds fun"): a cab told north up the
/// east main street past the hospital drives on through a zombie standing in its lane and a player
/// standing in it, and stops for a sedan parked across its lane further on, short of it and not
/// touching it, before going round it.
#[test]
fn a_cab_drives_through_a_zombie_and_a_player_and_stops_for_a_parked_car() {
    let mut g = town(1.0);
    let slot = g
        .place_cab(0, Vec3::new(38.0, 0.0, 128.0), 0.0)
        .expect("a cab");
    steps(&mut g, 1.0);
    let zombie_at = Vec3::new(38.0, 0.0, 150.0);
    let floor = g.floor_at(zombie_at.x, zombie_at.z, 2.0);
    g.spawn_zombie_of(0, zombie_at.with_y(floor), std::f32::consts::PI)
        .expect("a zombie");
    let stand = Vec3::new(38.0, 0.0, 172.0);
    crate::tests::smart::put(&mut g, stand);
    let car = g
        .park_across("sedan", Vec3::new(38.0, 0.0, 225.0), 90.0)
        .expect("a sedan");
    steps(&mut g, 1.0);
    let car0 = cab_at_slot(&g, car).0;
    let p = &crate::cab::PLACES[3];
    g.cabs.cabs[0].job = crate::cab::Job::Told;
    g.cabs.cabs[0].driver.set(crate::cab::stop(p.at, p.way));
    let hi_z = g.vehs[slot].bounds.1.z;
    let (mut slowest_flesh, mut gap, mut slowest_car, mut past) =
        (f32::MAX, f32::MAX, f32::MAX, 0.0f32);
    let (mut clearance, mut by_end) = (f32::MAX, None::<(f32, f32)>);
    for _ in 0..(90.0 / DT) as usize {
        g.step();
        let (pos, v) = cab_at_slot(&g, slot);
        let front = pos.z + hi_z;
        if front > zombie_at.z - 15.0 && pos.z < stand.z + 3.0 {
            slowest_flesh = slowest_flesh.min(v);
        }
        past = past.max(pos.z);
        // (in its lane short of the sedan, its near side 1 m before its middle)
        if (pos.x - 38.0).abs() < 1.5 && front < 225.0 {
            gap = gap.min(224.0 - front);
            if front > 200.0 {
                slowest_car = slowest_car.min(v);
            }
        }
        // (the clearance between the cab's footprint and the sedan's, their bounds as they stand,
        // while it is about the sedan; and how far out of its lane and how turned it is as its
        // tail goes by the sedan's middle, D-201's addition)
        if (pos.z - car0.z).abs() < 8.0 {
            clearance = clearance.min(footprint_gap(&g, slot, car));
            let tail = pos.z + g.vehs[slot].bounds.0.z;
            if by_end.is_none() && tail > car0.z {
                let (_, q) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                let fq = q * Vec3::Z;
                by_end = Some((pos.x - 38.0, fq.x.atan2(fq.z).to_degrees()));
            }
        }
        // (`CAB_TRACE=1`: the sedan's going off its place and the cab's place, while it moves)
        if std::env::var("CAB_TRACE").is_ok_and(|v| v == "1") {
            let (cp, cv) = cab_at_slot(&g, car);
            let off = (cp - car0).with_y(0.0).length();
            if cv > 0.02 || g.tick % 30 == 0 {
                let (_, cq) = pose(&g.world, g.vehs[car].built.chassis).unwrap();
                let (_, q) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                println!(
                    "CABTRACE tick {} cab at ({:.2}, {:.2}) heading {:.1}° {v:.2} m/s | sedan off {off:.3} m, {cv:.3} m/s, at ({:.3}, {:.3}, {:.3}) yaw {:.2}° asleep {}",
                    g.tick,
                    pos.x,
                    pos.z,
                    (q * Vec3::Z).x.atan2((q * Vec3::Z).z).to_degrees(),
                    cp.x,
                    cp.y,
                    cp.z,
                    (cq * Vec3::Z).x.atan2((cq * Vec3::Z).z).to_degrees(),
                    g.world
                        .body(g.vehs[car].built.chassis)
                        .is_ok_and(|b| b.is_sleeping())
                );
            }
        }
        if g.cabs.cabs[0].driver.arrived {
            break;
        }
    }
    let moved = (cab_at_slot(&g, car).0 - car0).with_y(0.0).length();
    let (out, turned) = by_end.unwrap_or((f32::NAN, f32::NAN));
    let (end_at, _) = cab_at_slot(&g, slot);
    println!(
        "CAB THROUGH: {:.1} m/s at the least from 15 m short of the zombie to past the player; {slowest_car:.2} m/s at the least in its lane short of the sedan, {gap:.2} m from it at the nearest; the sedan moved {moved:.2} m; on to z {past:.0}, arrived {}",
        slowest_flesh, g.cabs.cabs[0].driver.arrived
    );
    println!(
        "CAB PASS: {clearance:.2} m between the cab's footprint and the sedan's at the nearest; its tail by the sedan's middle {out:.2} m out of its lane, turned {turned:.1} deg; stopped at ({:.2}, {:.2}), its stop ({:.2}, {:.2})",
        end_at.x, end_at.z, p.at[0], p.at[2]
    );
    assert!(
        slowest_flesh > 3.0,
        "it slowed to {slowest_flesh:.2} m/s for flesh"
    );
    assert!(past > stand.z + 5.0, "it did not drive on past the player");
    assert!(
        slowest_car < 0.5,
        "it did not stop for the sedan ({slowest_car:.2} m/s)"
    );
    assert!(gap > 2.0, "it came within {gap:.2} m of the sedan");
    assert!(moved < 0.2, "the sedan was moved {moved:.2} m");
}

/// The gap (m) between vehicles `a`'s and `b`'s footprints on the ground (each its bounds about its
/// chassis as it stands); 0 where they overlap.
fn footprint_gap(g: &Game, a: usize, b: usize) -> f32 {
    let corners = |slot: usize| -> [Vec3; 4] {
        let (p, q) = pose(&g.world, g.vehs[slot].built.chassis).expect("standing");
        let (lo, hi) = g.vehs[slot].bounds;
        [(lo.x, lo.z), (hi.x, lo.z), (hi.x, hi.z), (lo.x, hi.z)]
            .map(|(x, z)| (p + q * Vec3::new(x, 0.0, z)).with_y(0.0))
    };
    let (ca, cb) = (corners(a), corners(b));
    // (separated on some edge's normal, the boxes do not overlap)
    let apart = [ca, cb].iter().any(|c| {
        (0..4).any(|i| {
            let e = c[(i + 1) % 4] - c[i];
            let n = Vec3::new(-e.z, 0.0, e.x);
            let (amin, amax) = ca
                .iter()
                .map(|p| p.dot(n))
                .fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d), m.1.max(d)));
            let (bmin, bmax) = cb
                .iter()
                .map(|p| p.dot(n))
                .fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d), m.1.max(d)));
            amax < bmin || bmax < amin
        })
    });
    if !apart {
        return 0.0;
    }
    let to_edge = |p: Vec3, a0: Vec3, a1: Vec3| {
        let ab = a1 - a0;
        let t = ((p - a0).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (a0 + ab * t).distance(p)
    };
    let mut best = f32::MAX;
    for (x, y) in [(ca, cb), (cb, ca)] {
        for p in x {
            for i in 0..4 {
                best = best.min(to_edge(p, y[i], y[(i + 1) % 4]));
            }
        }
    }
    best
}

/// Vehicle `slot`'s chassis's place and speed (m/s).
fn cab_at_slot(g: &Game, slot: usize) -> (Vec3, f32) {
    let (p, _) = pose(&g.world, g.vehs[slot].built.chassis).expect("standing");
    let v = g
        .world
        .body(g.vehs[slot].built.chassis)
        .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
    (p, v)
}

/// D-168's additions (the owner, 2026-11-14: "maybe the cabs should sleep to the side until it
/// senses players in the city needing a ride"): the town with its two cabs and nobody in it. The
/// cabs at their ranks doze there, asleep; one sent cruising pulls over at the kerb ahead, out of its
/// lane, and dozes. A player come into the town on foot at the hospital's back doors (put outside
/// it first) is sent the dozing cab nearest them, which comes to the kerb beside them and offers a
/// ride; the other dozes on. How long it takes from asleep is the measure; `cab_doze_measure` has more places.
#[test]
fn cabs_doze_at_a_kerb_with_nobody_in_town_and_one_comes_to_a_player() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.cabs.on = true;
    g.settings.set_for_test(settings::K::Cabs, 2.0);
    crate::tests::smart::clear(&mut g);
    g.step();
    let both = until(&mut g, 30.0, |g| {
        g.cabs
            .cabs
            .iter()
            .filter(|c| c.slot.is_some())
            .all(|c| c.job == crate::cab::Job::Doze)
            && cab_awake(g, 0) == 0
            && cab_awake(g, 1) == 0
    });
    // one sent cruising: it pulls over and dozes
    g.cab_cruise(0);
    let parked = until(&mut g, 60.0, |g| {
        g.cabs.cabs[0].job == crate::cab::Job::Doze && cab_awake(g, 0) == 0
    });
    let (_, at, _) = cab_at(&g, 0);
    let across = g.cabs.roads.on_road(at).map(|r| r.2.abs());
    let jobs_before: Vec<crate::cab::Job> = g
        .cabs
        .cabs
        .iter()
        .filter(|c| c.slot.is_some())
        .map(|c| c.job)
        .collect();
    // a player comes into the town on foot: out of it first (on the race track south of the highway),
    // then on the sidewalk at the hospital's back doors
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::put(&mut g, Vec3::new(0.0, 0.0, -315.0));
    g.step();
    steps(&mut g, 1.0);
    let out_of_town = g.cabs.summons.len();
    let (p_at, p_way) = crate::cab::place_at(&g.city, 0);
    crate::tests::smart::put(
        &mut g,
        Vec3::from(p_at) + crate::autodrive::right_of(Vec3::from(p_way)) * 4.0,
    );
    g.step();
    let feet = crate::tests::smart::feet(&g).expect("standing");
    let sent: Vec<usize> = g.cabs.summons.iter().map(|s| s.1).collect();
    // (the nearest by road, as the cabs reckon it: how far it would drive to the kerb beside
    // them; the hospital's site may set its stop far round from one and near the other, D-180's
    // stage 4b addition)
    let by_road = |g: &Game, n: usize| -> f32 {
        let (slot, p, _) = cab_at(g, n);
        let straight = (p - feet).with_y(0.0).length();
        if straight < crate::cab::GREET_HERE {
            return straight;
        }
        let c = &g.cabs.cabs[n];
        let Some(goal) = g.kerb_beside(feet, c.driver.kerb_in) else {
            return f32::MAX;
        };
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        c.driver.way_to(&g.cabs.roads, p, f, goal)
    };
    let near = (0..2)
        .min_by(|&a, &b| by_road(&g, a).total_cmp(&by_road(&g, b)))
        .unwrap();
    let (_, from, _) = cab_at(&g, near);
    let off = from.distance(feet);
    let kerb = match g.kerb_beside(feet, g.cabs.cabs[near].driver.kerb_in) {
        Some(crate::autodrive::Goal::Stop { at, .. } | crate::autodrive::Goal::Park { at, .. }) => {
            at
        }
        _ => feet,
    };
    let there = until(&mut g, 90.0, |g| {
        matches!(g.cabs.cabs[near].job, crate::cab::Job::Greet(..))
    });
    let (_, came_to, v) = cab_at(&g, near);
    let beside = (came_to - feet).with_y(0.0).length();
    let to_kerb = (came_to - kerb).with_y(0.0).length();
    let came = (came_to - from).with_y(0.0).length();
    let other = 1 - near;
    let other_job = g.cabs.cabs[other].job;
    let other_awake = cab_awake(&g, other);
    let kerb_off = (kerb - feet).with_y(0.0).length();
    println!(
        "CAB DOZE: both dozing {both:.1} s on; one sent cruising dozed again {parked:.1} s on, {across:?} m from its street's middle (the lane 3 m), jobs {jobs_before:?}; a player joined {off:.0} m from the nearest (cab {near}): sent {sent:?}, at the kerb beside them {there:.1} s on ({came:.1} m from where it dozed, {to_kerb:.1} m from that kerb's stop, {beside:.1} m from their feet, the kerb nearest them {:.1} m off) at {v:.2} m/s; the other {other_job:?}, {other_awake} bodies awake",
        kerb_off
    );
    assert!(both < 30.0, "not both dozing and asleep in 30 s");
    assert!(parked < 60.0, "the cruising one never dozed");
    assert!(
        across.is_some_and(|a| a > 6.0),
        "dozing in its lane: {across:?} m across"
    );
    assert_eq!(out_of_town, 0, "a cab sent to a player out of the town");
    assert_eq!(sent, vec![near], "the nearest was not the one sent");
    assert!(there < 90.0, "not beside them in 90 s");
    assert!(
        to_kerb < 3.0 && came > 5.0 && v < 0.5,
        "{to_kerb:.1} m from the kerb's stop, {came:.1} m from where it dozed, at {v:.2} m/s"
    );
    assert_eq!(other_job, crate::cab::Job::Doze, "the other woke");
}

/// A measure (D-168's additions): how long a dozing cab takes to reach a player who comes into the
/// empty town on foot. The town with its two cabs dozing at their ranks; the player out of the town
/// (on the race track) and then at a place's sidewalk (`CAB_DOZE_PLACES`, indices into `PLACES`):
/// which cab was sent, how far it was, the seconds to the kerb beside them, and how far it drove.
#[test]
#[ignore = "a measure: cargo test -p play --release cab_doze_measure -- --ignored --nocapture"]
fn cab_doze_measure() {
    let places: Vec<usize> = crate::tests::smart::list("CAB_DOZE_PLACES", "0,3,4,5,7,8,9");
    let out = crate::tests::smart::pool(&places, |&i| {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.cabs.on = true;
        g.settings.set_for_test(settings::K::Cabs, 2.0);
        crate::tests::smart::clear(&mut g);
        g.step();
        steps(&mut g, 10.0);
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        crate::tests::smart::put(&mut g, Vec3::new(0.0, 0.0, -315.0));
        g.step();
        steps(&mut g, 1.0);
        let p = &crate::cab::PLACES[i];
        let (p_at, p_way) = crate::cab::place_at(&g.city, i);
        let stand = Vec3::from(p_at) + crate::autodrive::right_of(Vec3::from(p_way)) * 4.0;
        crate::tests::smart::put(&mut g, stand);
        g.step();
        let Some(&(_, n, _)) = g.cabs.summons.first() else {
            return format!("{}: none sent", p.name);
        };
        let (_, from, _) = cab_at(&g, n);
        let feet = crate::tests::smart::feet(&g).unwrap_or(stand);
        let mut path = 0.0f32;
        let mut was = from;
        let mut t = 0.0f32;
        while t < 150.0 && !matches!(g.cabs.cabs[n].job, crate::cab::Job::Greet(..)) {
            g.step();
            t += DT;
            let (_, at, _) = cab_at(&g, n);
            path += at.distance(was);
            was = at;
        }
        format!(
            "{}: cab {n} sent from {:.0} m off; beside them {} after {t:.1} s, {path:.0} m driven, {:.1} m from their feet",
            p.name,
            from.distance(feet),
            matches!(g.cabs.cabs[n].job, crate::cab::Job::Greet(..)),
            (was - feet).with_y(0.0).length()
        )
    });
    for line in out {
        println!("CAB DOZE MEASURE {line}");
    }
}

/// A probe for the picture (D-168's additions): the empty town's cabs dozing; a player set down at
/// `WALK_FROM` (x,z; under the bridge's deck at the north-west street's gate, out of the town)
/// walks along `WALK_YAW` (0: south, -z) `WALK_SECS` s: each second where they are, whether in the
/// town, the cab sent and where it is, its job.
#[test]
#[ignore = "a probe: cargo test -p play --release cab_walk_in_probe -- --ignored --nocapture"]
fn cab_walk_in_probe() {
    let from: Vec<f32> = crate::tests::smart::list("WALK_FROM", "-41,282");
    let yaw: f32 = crate::tests::smart::list("WALK_YAW", "0")[0];
    let secs: usize = crate::tests::smart::list("WALK_SECS", "60")[0];
    let walk: usize = crate::tests::smart::list("WALK_FOR", "4")[0];
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.cabs.on = true;
    g.settings.set_for_test(settings::K::Cabs, 2.0);
    crate::tests::smart::clear(&mut g);
    g.step();
    steps(&mut g, 10.0);
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::put(&mut g, Vec3::new(from[0], 0.0, from[1]));
    g.players[0].input.yaw = yaw;
    for s in 0..secs {
        g.players[0].input.f = if s < walk { 1.0 } else { 0.0 };
        steps(&mut g, 1.0);
        let feet = crate::tests::smart::feet(&g).unwrap_or(Vec3::NAN);
        let cabs: Vec<String> = (0..g.cabs.cabs.len())
            .filter(|&n| g.cabs.cabs[n].slot.is_some())
            .map(|n| {
                let (_, at, v) = cab_at(&g, n);
                format!(
                    "cab {n} at ({:.0}, {:.0}) {:.1} m/s {:?} {} awake",
                    at.x,
                    at.z,
                    v,
                    g.cabs.cabs[n].job,
                    cab_awake(&g, n)
                )
            })
            .collect();
        println!(
            "WALK IN {s} s: at ({:.1}, {:.2}, {:.1}), in the town {}, sent {:?}; {cabs:?}",
            feet.x,
            feet.y,
            feet.z,
            g.in_town(feet),
            g.cabs.summons
        );
    }
}

/// D-201's phase 3: the cabs over five minutes of the town, each sent on to the next place (in
/// turn, a different one each) as it arrives or once it has spent 120 s on a ride: rides arrived,
/// how long they took, the times a cab stood stuck 6 s (wanting to go, nothing in its way), turned
/// round, backed into a gap at a kerb, and the most it was held up. `PLAY_CAB_PLANS=0` for the
/// cabs as before. `CAB_STUCK_SECS` the minutes' seconds (300), `CAB_STUCK_N` the cabs (4).
#[test]
#[ignore = "a measure: cargo test -p play --release cab_stuck_measured -- --ignored --nocapture"]
fn cab_stuck_measured() {
    let secs: f32 = std::env::var("CAB_STUCK_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300.0);
    let n: usize = std::env::var("CAB_STUCK_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4)
        .min(crate::cab::RANKS.len());
    let mut g = town(n as f32);
    steps(&mut g, 2.0);
    let cabs = g.cabs.cabs.len().min(n);
    let places = crate::cab::PLACES.len();
    let mut next = vec![0usize; cabs];
    let mut began = vec![0u64; cabs];
    let mut was_stuck = vec![false; cabs];
    let (mut arrived, mut gave_up, mut ride_secs) = (0u32, 0u32, 0.0f32);
    let (mut stuck, mut rounds, mut gaps) = (0u32, 0u32, 0u32);
    let mut held_most: f32 = 0.0;
    let send = |g: &mut Game, k: usize, i: usize| {
        let (p_at, p_way) = crate::cab::place_at(&g.city, i % places);
        g.cabs.cabs[k].job = crate::cab::Job::Told;
        g.cabs.cabs[k].driver.set(crate::cab::stop(p_at, p_way));
    };
    for k in 0..cabs {
        next[k] = (k * 3) % places;
        send(&mut g, k, next[k]);
        began[k] = g.tick;
    }
    let t0 = std::time::Instant::now();
    let tick0 = g.tick;
    let mut was_round = vec![false; cabs];
    let mut was_gap = vec![false; cabs];
    while ((g.tick - tick0) as f32) * DT < secs {
        g.step();
        for k in 0..cabs {
            let d = &g.cabs.cabs[k].driver;
            let s = d.stuck > 6.0;
            if s && !was_stuck[k] {
                stuck += 1;
            }
            was_stuck[k] = s;
            let r = matches!(d.goal, crate::autodrive::Goal::Round { .. });
            if r && !was_round[k] {
                rounds += 1;
            }
            was_round[k] = r;
            let gp = d.park_gap == Some(true);
            if gp && !was_gap[k] {
                gaps += 1;
            }
            was_gap[k] = gp;
            held_most = held_most.max(d.blocked());
            let took = (g.tick - began[k]) as f32 * DT;
            if d.arrived || took > 120.0 {
                if d.arrived {
                    arrived += 1;
                    ride_secs += took;
                } else {
                    gave_up += 1;
                }
                next[k] += 1;
                began[k] = g.tick;
                send(&mut g, k, next[k]);
            }
        }
    }
    let ticks = g.tick - tick0;
    println!(
        "CAB STUCK: {cabs} cabs, {secs:.0} s, planning {}: {arrived} rides arrived ({:.1} s on average), {gave_up} given up at 120 s; stuck 6 s {stuck} times, turned round {rounds}, backed into a gap {gaps}; held up {held_most:.1} s at most; {:.2} ms a step",
        g.cabs.cabs.first().is_some_and(|c| c.driver.plans),
        ride_secs / arrived.max(1) as f32,
        t0.elapsed().as_secs_f32() * 1000.0 / ticks.max(1) as f32
    );
}
