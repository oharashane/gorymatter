//! The trash trucks (D-143): the truck (its weight, its springs, its scoop and its packer); its
//! driver on the town's streets (a street followed, a stop for a player, a pass of a car); picking
//! up the dead; a player taking it over and handing it back; the setting. The measures are ignored
//! and print (`TRASH ...`); the tests below them assert.

use super::*;
use crate::autodrive::Goal;
use crate::tests::smart::{clear, put};
use crate::trash::{Arm, Job, PACK_UP, PACKER, SCOOP, SCOOP_UP};

/// The far floor, as the vehicles' measures use it.
const START: Vec3 = Vec3::new(1000.0, 0.0, -1400.0);
/// The trucks by their bays: the front loader first, the rear loader second (D-143's addition).
const FRONT: usize = 0;
const REAR: usize = 1;

/// Every truck but `n` held where it stands, doing nothing.
pub(crate) fn only(g: &mut Game, n: usize) {
    for k in 0..g.trash.trucks.len() {
        if k != n {
            g.trash.trucks[k].job = Job::Told;
            g.trash.trucks[k].driver.set(Goal::Halt);
        }
    }
}

/// The town of 1987 with the trash trucks on (`n` of them, at their depot), one player at the
/// spawn, the horde taken away and the spiders told to stand; stepped once (the trucks made).
pub(crate) fn town(n: f32) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.trash.on = true;
    g.settings.set_for_test(settings::K::TrashTrucks, n);
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    clear(&mut g);
    g.step();
    g
}

/// A game with the far floor under `START` and truck `n` set down on it facing +z, the other held.
fn far_truck(n: usize) -> (Game, usize) {
    let mut g = town(2.0);
    only(&mut g, n);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(START.x, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let slot = g.place_truck(n, START, 0.0).expect("a truck");
    g.trash.trucks[n].driver.set(Goal::Halt);
    (g, slot)
}

pub(crate) fn steps(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// Truck `slot`'s chassis's place and turn.
pub(crate) fn frame(g: &Game, slot: usize) -> (Vec3, Quat) {
    pose(&g.world, g.vehs[slot].built.chassis).unwrap()
}

/// Panel `id`'s body on vehicle `slot`.
fn panel(g: &Game, slot: usize, id: &str) -> BodyId {
    g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == id)
        .unwrap()
        .body
}

/// A zombie dropped dead at `feet` (its motors stopped, no brain, as the dump truck's tests drop
/// them): its index in `zombies`.
fn dead_at(g: &mut Game, feet: Vec3, heading: f32) -> usize {
    let floor = g.floor_at(feet.x, feet.z, feet.y + 2.0);
    g.spawn_zombie_of(0, feet.with_y(floor), heading)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
        r.stop_motors();
    }
    g.zombies[z].brain = None;
    g.zombies[z].settle = 0;
    z
}

/// The scoop's plate's lowest point over the ground under it (m).
fn plate_up(g: &Game, slot: usize) -> f32 {
    let (p, r) = pose(&g.world, panel(g, slot, "scoop_plate")).unwrap();
    let mut low = f32::MAX;
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                let c = p + r * Vec3::new(sx * 1.1, sy * 0.02, sz * 0.6);
                low = low.min(c.y - g.floor_at(c.x, c.z, c.y + 0.5));
            }
        }
    }
    low
}

#[test]
#[ignore = "a measure: cargo test -p play --release trash_probe -- --ignored --nocapture"]
fn trash_probe() {
    let (mut g, slot) = far_truck(REAR);
    // (built with its scoop down: up it goes, and packs)
    steps(&mut g, 0.5);
    let w = super::dump::weight_of(&g, slot);
    println!(
        "TRASH WEIGHT: {:.0} kg, its centre {:.3} m up, the frame's middle {:.3} m up; springs {:?}",
        w.mass, w.centre, w.frame_up, w.springs
    );
    for i in 0..20 {
        steps(&mut g, 0.5);
        println!(
            "TRASH t={:.1} scoop {:.1}° packer {:.1}° arm {:?} plate {:.3} m up",
            0.5 * (i + 2) as f32,
            g.trash_angle(slot, SCOOP).unwrap_or(f32::NAN),
            g.trash_angle(slot, PACKER).unwrap_or(f32::NAN),
            g.trash.trucks[REAR].arm,
            plate_up(&g, slot)
        );
    }
    g.trash_arm(REAR, true);
    for i in 0..10 {
        steps(&mut g, 0.5);
        println!(
            "TRASH down t={:.1} scoop {:.1}° plate {:.3} m up",
            0.5 * (i + 1) as f32,
            g.trash_angle(slot, SCOOP).unwrap_or(f32::NAN),
            plate_up(&g, slot)
        );
    }
    let w = super::dump::weight_of(&g, slot);
    println!(
        "TRASH DOWN: the frame's middle {:.3} m up; springs {:?}; bounds {:?}",
        w.frame_up, w.springs, g.vehs[slot].bounds
    );
}

/// Prints truck `slot`'s way each second for `secs` s: where, how fast, its gear, what is ahead.
fn trace(g: &mut Game, slot: usize, secs: f32) {
    for i in 0..secs as usize {
        steps(g, 1.0);
        let (p, r) = frame(g, slot);
        let f = r * Vec3::Z;
        let v = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let t = g
            .trash
            .trucks
            .iter()
            .find(|t| t.slot == Some(slot))
            .unwrap();
        println!(
            "TRASH {:>3}s at ({:7.1}, {:7.1}) facing ({:5.2}, {:5.2}) {:5.1} km/h gear {} job {:?} arm {:?} ahead {:?} left {:.1}",
            i + 1,
            p.x,
            p.z,
            f.x,
            f.z,
            v.dot(f) * 3.6,
            g.vehs[slot].gear,
            std::mem::discriminant(&t.job),
            t.arm,
            t.driver
                .ahead
                .map(|a| (a.what, (a.dist * 10.0).round() / 10.0)),
            t.driver.left
        );
    }
}

/// Truck 0 told to drive to `to` (its driver's `Goal::To`), looking for nothing on the way.
fn tell(g: &mut Game, n: usize, to: Vec3) {
    let t = &mut g.trash.trucks[n];
    t.job = Job::Told;
    t.driver.set(Goal::To(to));
}

/// Every vehicle but `keep` whose middle stands within `half` m of the line from `a` to `b`
/// taken away (the town's cars left in its lanes), and the town's burnt-out wrecks there counted.
pub(crate) fn clear_street(g: &mut Game, a: Vec3, b: Vec3, half: f32, keep: usize) -> usize {
    let d = (b - a).with_y(0.0);
    let near = |p: Vec3| {
        let t = ((p - a).with_y(0.0).dot(d) / d.length_squared()).clamp(0.0, 1.0);
        (a + d * t - p).with_y(0.0).length() < half
    };
    for k in 0..g.vehs.len() {
        if k != keep
            && let Some((p, _)) = pose(&g.world, g.vehs[k].built.chassis)
            && near(p)
        {
            g.despawn_vehicle(k);
        }
    }
    g.city.wrecks.iter().filter(|(p, _)| near(*p)).count()
}

#[test]
#[ignore = "a probe: cargo test -p play --release trash_drive_probe -- --ignored --nocapture"]
fn trash_drive_probe() {
    let mut g = town(1.0);
    let s = g.city.streets.clone();
    let (a, b) = (
        Vec3::new(s[0] + 14.0, 0.0, s[0] + 4.0),
        Vec3::new(s[2] - 20.0, 0.0, s[0] + 4.0),
    );
    let slot = g.trash.trucks[FRONT].slot.unwrap();
    let wrecks = clear_street(&mut g, a - Vec3::X * 10.0, b, 11.0, slot);
    let slot = g.place_truck(FRONT, a, 90.0).unwrap();
    tell(&mut g, FRONT, b);
    println!("TRASH wrecks in the street: {wrecks}");
    trace(&mut g, slot, 40.0);
    // then round the town on patrol
    g.trash.trucks[FRONT].job = Job::Patrol;
    trace(&mut g, slot, 90.0);
}

/// The first street along x (the town's south side), cleared of the town's cars from 14 m past its
/// west junction to 20 m short of the third street: the truck set down at its start facing east in
/// its lane (4 m right of the middle), its slot; and the lane's line's two ends.
pub(crate) fn on_south_street(g: &mut Game, n: usize) -> (usize, Vec3, Vec3) {
    let s = g.city.streets.clone();
    let lane = s[0] + crate::trash::KEEP_RIGHT;
    // (the same street of the town where its turn has it, D-180's stage 4b: the town as made,
    // turned)
    let town = g.city.sites.town_site();
    let (a, b) = (
        town.point(Vec3::new(s[0] + 14.0, 0.0, lane)),
        town.point(Vec3::new(s[2] - 20.0, 0.0, lane)),
    );
    let along = town.way(Vec3::X);
    let slot = g.trash.trucks[n].slot.unwrap_or(usize::MAX);
    let wrecks = clear_street(g, a - along * 10.0, b + along * 10.0, 11.0, slot);
    assert_eq!(wrecks, 0, "a burnt-out wreck in the street");
    let slot = g.place_truck(n, a, town.heading(90.0)).unwrap();
    (slot, a, b)
}

/// Truck `slot`'s front bumper's middle on the ground.
fn bumper(g: &Game, slot: usize) -> Vec3 {
    let (p, r) = frame(g, slot);
    let front = g.vehs[slot].bounds.1.z;
    (p + r * Vec3::new(0.0, 0.0, front)).with_y(0.0)
}

/// A way in the town's frame set down where its turn has it (D-180's stage 4b: the streets the
/// tests use turned with the town).
pub(crate) fn tw(g: &Game, v: Vec3) -> Vec3 {
    g.city.sites.town_site().way(v)
}

/// Truck `slot`'s speed along the ground (m/s).
pub(crate) fn speed(g: &Game, slot: usize) -> f32 {
    g.world.body(g.vehs[slot].built.chassis).map_or(0.0, |b| {
        Vec3::from(b.linear_velocity()).with_y(0.0).length()
    })
}

/// The road driver (D-143) along a street, keeping its lane; and since D-148's addition (the owner:
/// "i think the self driving cars should watch for cars and other big debris but not players, and
/// certainly not zombies, that sounds fun") a player standing in its lane does not stop it: it
/// drives on through, and stops at the end of its way.
#[test]
fn a_trash_truck_follows_a_street_and_drives_through_a_player() {
    let mut g = town(1.0);
    let (slot, a, b) = on_south_street(&mut g, FRONT);
    let (ax, az) = (tw(&g, Vec3::X), tw(&g, Vec3::Z));
    // a player standing in its lane 70 m on
    let stand = a + ax * 70.0;
    put(&mut g, stand);
    tell(&mut g, FRONT, b);
    let (mut off, mut fastest, mut slowest) = (0.0f32, 0.0f32, f32::MAX);
    let mut passed = false;
    for _ in 0..(60.0 / DT) as usize {
        g.step();
        let (p, _) = frame(&g, slot);
        off = off.max((p - a).dot(az).abs());
        fastest = fastest.max(speed(&g, slot));
        let front = (bumper(&g, slot) - a).dot(ax);
        // (its speed over the 20 m up to where the player stood)
        if front > 70.0 - 20.0 && front < 70.0 && !passed {
            slowest = slowest.min(speed(&g, slot));
        }
        passed |= front > 70.0 + 2.0;
        if g.trash.trucks[FRONT].driver.arrived {
            break;
        }
    }
    let (p, _) = frame(&g, slot);
    let rear_axle = p + frame(&g, slot).1 * Vec3::new(0.0, 0.0, -2.0);
    let short = (b - rear_axle).with_y(0.0).length();
    println!(
        "TRASH THROUGH: its lane kept within {off:.2} m, at most {:.1} km/h, {:.1} km/h at the least over the 20 m up to the player, past them {passed}; it stopped {short:.2} m from the end of its way",
        fastest * 3.6,
        slowest * 3.6
    );
    assert!(off < 1.0, "off its lane by {off:.2} m");
    assert!(
        fastest * 3.6 > 15.0,
        "it drove at {:.1} km/h",
        fastest * 3.6
    );
    assert!(passed, "it did not drive on past the player");
    assert!(
        slowest > 2.0,
        "it slowed to {slowest:.2} m/s for the player"
    );
    assert!(g.trash.trucks[FRONT].driver.arrived, "it did not arrive");
    assert!(short < 1.5, "{short:.2} m from where it was told");
}

#[test]
fn a_trash_truck_picks_up_a_body_and_gibs_from_the_road() {
    let mut g = town(2.0);
    only(&mut g, REAR);
    g.settings.set_for_test(settings::K::DeadLies, 2.0);
    let (slot, a, _) = on_south_street(&mut g, REAR);
    let (ax, az) = (tw(&g, Vec3::X), tw(&g, Vec3::Z));
    let yaw = |y: f32| g.city.sites.town_site().yaw(y);
    let (h0, h1) = (yaw(0.3), yaw(1.2));
    // a zombie dead in its lane 45 m on, and another come apart beside it (its head, arms and legs
    // off: the gibs)
    let at = a + ax * 45.0;
    let body = dead_at(&mut g, at, h0);
    let gib = dead_at(&mut g, at + ax * 0.6 + az * 0.5, h1);
    let pieces0 = g.pieces.len();
    g.gib_zombie(gib, ax * 0.3 + az * 0.2, None).unwrap();
    let mut mess: Vec<BodyId> = vec![
        crate::trash::ref_part(&g.zombies[body].body),
        crate::trash::ref_part(&g.zombies[gib].body),
    ];
    mess.extend(g.pieces[pieces0..].iter().map(crate::trash::ref_part));
    let n = mess.len();
    // each one's first second in the truck's body or hopper
    let mut inside: Vec<Option<f32>> = vec![None; n];
    let mut last = 0.0f32;
    let fades = std::cell::Cell::new(0);
    for i in 0..(150.0 / DT) as usize {
        g.step();
        fades.set(fades.get() + g.events.iter().filter(|e| e["k"] == "fade").count());
        g.events.clear();
        let t = i as f32 * DT;
        // (a severed piece made one solid body followed to it, D-168's additions)
        for b in mess.iter_mut() {
            *b = g.follow(*b);
        }
        for (k, &b) in mess.iter().enumerate() {
            if inside[k].is_none() && g.world.body(b).is_ok() && g.in_truck(slot, g.body_at(b)) {
                inside[k] = Some(t);
                last = t;
            }
        }
        // (done once nothing more has gone in for a while and it patrols on)
        if inside[0].is_some() && t > last + 30.0 && g.trash.trucks[REAR].job == Job::Patrol {
            break;
        }
    }
    let most = inside.iter().filter(|t| t.is_some()).count();
    let firsts: Vec<String> = inside
        .iter()
        .map(|t| t.map_or("-".into(), |t| format!("{t:.1}")))
        .collect();
    println!(
        "TRASH TAKEN: {most} of the {n} (a body, a trunk and its {} pieces) went in, at {} s",
        n - 2,
        firsts.join(", ")
    );
    assert!(most >= 3, "only {most} of {n} went in");
    // after `KEEP` s inside they fade (8 s) and are gone, their blood told to go with them
    for _ in 0..((crate::trash::KEEP + 12.0) / DT) as usize {
        g.step();
        fades.set(fades.get() + g.events.iter().filter(|e| e["k"] == "fade").count());
        g.events.clear();
    }
    let left = mess
        .iter()
        .zip(&inside)
        .filter(|(b, t)| {
            t.is_some() && g.world.body(**b).is_ok() && g.in_truck(slot, g.body_at(**b))
        })
        .count();
    println!(
        "TRASH REMOVED: {} removed, {left} of the {n} still in the truck, {} fades told",
        g.trash.removed,
        fades.get()
    );
    assert!(
        g.trash.removed as usize >= most,
        "removed {}",
        g.trash.removed
    );
    assert!(fades.get() >= 1, "no fade told to the pages");
    // (what stayed in the truck is gone; what bounced back out is the road's again)
    assert_eq!(left, 0, "{left} of those taken in still in the truck");
}

#[test]
fn a_player_takes_a_trash_truck_over_and_hands_it_back() {
    let mut g = town(1.0);
    let (slot, a, _) = on_south_street(&mut g, FRONT);
    g.trash.trucks[FRONT].job = Job::Patrol;
    steps(&mut g, 5.0);
    let rolling = speed(&g, slot);
    // in at its wheel: its own driver lets go; the hand brake held, it stops and stays
    let by = frame(&g, slot).0 + Vec3::new(0.0, 0.0, 3.0);
    put(&mut g, by);
    g.enter_running(0, slot).expect("at its wheel");
    g.players[0].input.hb = true;
    g.players[0].input.f = -1.0;
    steps(&mut g, 4.0);
    // (stopped in a high gear its engine may lug and stall, as a player's would: its key again,
    // in first)
    g.set_gear(slot, 1);
    if !g.vehs[slot].ign.running() {
        g.crank(seats::Car::Jolt(slot), Some(g.players[0].id));
        steps(&mut g, 2.0);
    }
    let held = frame(&g, slot).0;
    steps(&mut g, 3.0);
    let crept = (frame(&g, slot).0 - held).with_y(0.0).length();
    assert!(g.trash.trucks[FRONT].manned);
    // driven by the player's W
    g.players[0].input.hb = false;
    g.players[0].input.f = 1.0;
    steps(&mut g, 3.0);
    let driven = (frame(&g, slot).0 - held).with_y(0.0).length();
    g.players[0].input.f = -1.0;
    steps(&mut g, 3.0);
    g.players[0].input.f = 0.0;
    // out: its driver takes over and drives on
    g.out_by_door(0);
    let left_at = frame(&g, slot).0;
    put(&mut g, a + Vec3::new(0.0, 0.0, 9.0));
    steps(&mut g, 12.0);
    let after = (frame(&g, slot).0 - left_at).with_y(0.0).length();
    println!(
        "TRASH TAKEN OVER: {:.1} km/h on patrol; held {crept:.2} m in 3 s, driven {driven:.1} m; handed back, on {after:.1} m in 12 s at {:.1} km/h",
        rolling * 3.6,
        speed(&g, slot) * 3.6
    );
    assert!(rolling > 3.0, "it was not driving itself");
    assert!(crept < 0.3, "its own driver drove it {crept:.2} m");
    assert!(driven > 3.0, "the player drove it {driven:.1} m");
    assert!(!g.trash.trucks[FRONT].manned && g.vehs[slot].driver.is_none());
    assert!(after > 20.0, "after the player it went {after:.1} m");
}

#[test]
fn no_trash_trucks_with_the_setting_at_0() {
    let trucks = |g: &Game| {
        (0..g.vehs.len())
            .filter(|&s| crate::trash::is_truck(g.vehs[s].model) && g.standing(s))
            .count()
    };
    let models = |g: &Game| {
        let mut m: Vec<&str> = (0..g.vehs.len())
            .filter(|&s| crate::trash::is_truck(g.vehs[s].model) && g.standing(s))
            .map(|s| g.vehs[s].model)
            .collect();
        m.sort();
        m.join(" and ")
    };
    let mut g = town(0.0);
    steps(&mut g, 3.0);
    let none = trucks(&g);
    // turned up to 1: the front loader (D-143's addition); to 2: one of each, at the depot
    g.settings.set_for_test(settings::K::TrashTrucks, 1.0);
    steps(&mut g, 2.0);
    let one = models(&g);
    g.settings.set_for_test(settings::K::TrashTrucks, 2.0);
    steps(&mut g, 2.0);
    let two = trucks(&g);
    let both = models(&g);
    let homes: Vec<Vec3> = g
        .city
        .homes
        .iter()
        .filter(|h| h.kind == city::HomeKind::Trash)
        .map(|h| Vec3::from(h.at))
        .collect();
    let at_home = (0..g.vehs.len())
        .filter(|&s| crate::trash::is_truck(g.vehs[s].model) && g.standing(s))
        .filter(|&s| {
            homes
                .iter()
                .any(|h| (frame(&g, s).0 - *h).with_y(0.0).length() < 25.0)
        })
        .count();
    // down to 0: none, nobody near them
    g.settings.set_for_test(settings::K::TrashTrucks, 0.0);
    steps(&mut g, 2.0);
    let after = trucks(&g);
    // and a test's game makes none unless it asks
    let mut quiet = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    quiet.join(tx);
    steps(&mut quiet, 1.0);
    let unasked = trucks(&quiet);
    println!(
        "TRASH SETTING: at 0 {none}; at 1 the {one}; at 2 {two}, the {both} ({at_home} near the depot); at 0 again {after}; a test's game {unasked}"
    );
    assert_eq!(none, 0);
    assert_eq!(one, "loader");
    assert_eq!(two, 2);
    assert_eq!(both, "loader and trash");
    assert_eq!(at_home, 2);
    assert_eq!(after, 0);
    assert_eq!(unasked, 0);
}

#[test]
#[ignore = "a probe: cargo test -p play --release trash_pick_probe -- --ignored --nocapture"]
fn trash_pick_probe() {
    let mut g = town(2.0);
    only(&mut g, REAR);
    g.settings.set_for_test(settings::K::DeadLies, 2.0);
    let (slot, a, _) = on_south_street(&mut g, REAR);
    let at = a + Vec3::X * 45.0;
    let body = dead_at(&mut g, at, 0.3);
    let b0 = crate::trash::ref_part(&g.zombies[body].body);
    let mut mess = vec![b0];
    if std::env::var_os("GIBS").is_some() {
        let gib = dead_at(&mut g, at + Vec3::new(0.6, 0.0, 0.5), 1.2);
        let pieces0 = g.pieces.len();
        g.gib_zombie(gib, Vec3::new(0.3, 0.0, 0.2), None).unwrap();
        mess.push(crate::trash::ref_part(&g.zombies[gib].body));
        mess.extend(g.pieces[pieces0..].iter().map(crate::trash::ref_part));
        steps(&mut g, 0.5);
        for &m in &mess {
            println!("TRASH mess at {:?}", g.body_at(m));
        }
    }
    for i in 0..120 {
        let inside = mess
            .iter()
            .filter(|&&b| g.in_truck(slot, g.body_at(b)))
            .count();
        if i % 5 == 0 {
            println!(
                "TRASH inside {inside} of {}; target {:?}",
                mess.len(),
                match &g.trash.trucks[REAR].job {
                    Job::Pass(t) | Job::Lower(t) | Job::Back(t) => Some((t.at, t.with.len())),
                    _ => None,
                }
            );
        }
        steps(&mut g, 1.0);
        let (p, r) = frame(&g, slot);
        let q = r.inverse() * (g.body_at(b0) - p);
        let scoop = g.trash_angle(slot, SCOOP).unwrap_or(0.0);
        let t = &g.trash.trucks[REAR];
        println!(
            "TRASH {:>3}s truck ({:.1}, {:.1}) {:.1} km/h gear {} job {:?} arm {:?} scoop {:.0}° body at ({:.1}, {:.2}, {:.1}) in the truck's frame ({:.2}, {:.2}, {:.2}) ahead {:?} left {:.1}",
            i + 1,
            p.x,
            p.z,
            speed(&g, slot) * 3.6,
            g.vehs[slot].gear,
            match &t.job {
                Job::Patrol => "patrol",
                Job::Pass(_) => "pass",
                Job::Lower(_) => "lower",
                Job::Back(_) => "back",
                Job::Cycle(_) => "cycle",
                Job::Told => "told",
                Job::Park => "park",
                Job::Wait => "wait",
            },
            t.arm,
            scoop,
            g.body_at(b0).x,
            g.body_at(b0).y,
            g.body_at(b0).z,
            q.x,
            q.y,
            q.z,
            t.driver
                .ahead
                .map(|a| (a.what, (a.dist * 10.0).round() / 10.0)),
            t.driver.left
        );
    }
}

#[test]
#[ignore = "a probe: cargo test -p play --release trash_lift_probe -- --ignored --nocapture"]
fn trash_lift_probe() {
    let (mut g, slot) = far_truck(REAR);
    steps(&mut g, 10.0);
    g.trash_arm(REAR, true);
    steps(&mut g, 5.0);
    println!(
        "TRASH plate {:.3} m up, scoop {:.1}°",
        plate_up(&g, slot),
        g.trash_angle(slot, SCOOP).unwrap()
    );
    let (p, r) = frame(&g, slot);
    // one dead dropped on the plate, one lying 2 m behind its edge
    let on = dead_at(&mut g, p + r * Vec3::new(0.0, 0.3, -5.0), 1.57);
    let behind = dead_at(&mut g, p + r * Vec3::new(0.3, 0.0, -7.6), 0.3);
    let (b_on, b_behind) = (
        crate::trash::ref_part(&g.zombies[on].body),
        crate::trash::ref_part(&g.zombies[behind].body),
    );
    steps(&mut g, 3.0);
    let q = |g: &Game, b: BodyId| {
        let (p, r) = frame(g, slot);
        r.inverse() * (g.body_at(b) - p)
    };
    println!(
        "TRASH on the plate at {:?}, behind at {:?}",
        q(&g, b_on),
        q(&g, b_behind)
    );
    // backed up at a crawl by a player at its wheel, the scoop down
    let by = p + r * Vec3::new(2.0, 0.0, 2.0);
    put(&mut g, by);
    g.enter_running(0, slot).expect("in");
    steps(&mut g, 2.0);
    g.set_gear(slot, -1);
    let crawl: f32 = std::env::var("CRAWL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.5);
    for i in 0..(10.0 / DT) as usize {
        let v = speed(&g, slot);
        g.players[0].input.f = if v < crawl {
            0.25
        } else if v > crawl + 0.3 {
            -0.3
        } else {
            0.0
        };
        g.step();
        if i % 60 == 59 {
            println!(
                "TRASH backing: plate {:.3} m up, behind at {:?}, {:.2} m/s",
                plate_up(&g, slot),
                q(&g, b_behind),
                speed(&g, slot)
            );
        }
    }
    let parts = g
        .zombies
        .iter()
        .map(|z| &z.body)
        .chain(g.pieces.iter())
        .find(|b| b.parts.contains(&b_behind))
        .unwrap()
        .parts
        .clone();
    for (i, &b) in parts.iter().enumerate() {
        let (p, r) = frame(&g, slot);
        let qq = r.inverse() * (g.body_at(b) - p);
        println!(
            "TRASH part {} {:?}: ({:.2}, {:.3}, {:.2})",
            i,
            h::PARTS[i].name,
            qq.x,
            qq.y + 1.07,
            qq.z
        );
    }
    g.players[0].input.f = -1.0;
    steps(&mut g, 1.0);
    g.trash.trucks[REAR].driver.set(Goal::Halt);
    g.trash_arm(REAR, false);
    steps(&mut g, 12.0);
    println!(
        "TRASH after the cycle: in it {} and {}; at {:?} and {:?}",
        g.in_truck(slot, g.body_at(b_on)),
        g.in_truck(slot, g.body_at(b_behind)),
        q(&g, b_on),
        q(&g, b_behind)
    );
}

/// The truck's figures for its page (D-143): its weight and springs, its size with its scoop shut,
/// its body inside, its scoop's and packer's times, its pace and its turning circle.
#[test]
#[ignore = "a measure: cargo test -p play --release trash_specs -- --ignored --nocapture"]
fn trash_specs() {
    let (mut g, slot) = far_truck(REAR);
    steps(&mut g, 12.0);
    let w = super::dump::weight_of(&g, slot);
    println!(
        "TRASH SPECS weight: {:.0} kg, its centre of mass {:.3} m up, the frame's middle {:.3} m up; springs (of 0.10 to 0.40 m) {}",
        w.mass,
        w.centre,
        w.frame_up,
        w.springs
            .iter()
            .map(|(l, s)| format!("{l:.3}{}", if *s { " STOP" } else { "" }))
            .collect::<Vec<_>>()
            .join(", ")
    );
    // its size, the scoop shut: every body's corners in the chassis's frame (the mirrors apart)
    let v = &g.vehs[slot];
    let (cp, cr) = frame(&g, slot);
    let ground = g.floor_at(cp.x, cp.z, cp.y);
    let local = |p: Vec3| cr.inverse() * (p - cp);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut parts = vec![(
        "chassis".to_string(),
        v.built.chassis,
        Vec3::from(v.file.chassis.size) / 2.0,
    )];
    for p in &v.built.panels {
        let half = Vec3::from(v.file.panels.iter().find(|q| q.id == p.id).unwrap().size) / 2.0;
        parts.push((p.id.clone(), p.body, half));
    }
    let mut at = std::collections::HashMap::new();
    for (id, b, half) in &parts {
        let (p, r) = pose(&g.world, *b).unwrap();
        at.insert(id.clone(), (local(p), cr.inverse() * r, *half));
        if id.starts_with("mirror") {
            continue;
        }
        for sx in [-1.0f32, 1.0] {
            for sy in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    let c = local(p + r * (*half * Vec3::new(sx, sy, sz)));
                    lo = lo.min(c);
                    hi = hi.max(c);
                }
            }
        }
    }
    let up = cp.y - ground;
    println!(
        "TRASH SPECS size: {:.2} m long, {:.2} m wide, {:.2} m high (the scoop shut)",
        hi.z - lo.z,
        hi.x - lo.x,
        hi.y + up
    );
    // the body inside: its sides' inner faces, its floor's top to its roof's underside, its front's
    // inner face to its mouth (the packer's hinge)
    let face = |id: &str, axis: usize, sign: f32| {
        let (p, _, h) = at[id];
        p[axis] + sign * h[axis]
    };
    let inside = (
        face("body_l", 0, -1.0) - face("body_r", 0, 1.0),
        face("body_roof", 1, -1.0) - face("body_floor", 1, 1.0),
        face("body_front", 2, -1.0) - face("hopper_l", 2, 1.0),
    );
    println!(
        "TRASH SPECS body inside: {:.2} m wide, {:.2} m high, {:.2} m long: {:.1} m³; its floor {:.2} m up",
        inside.0,
        inside.1,
        inside.2,
        inside.0 * inside.1 * inside.2,
        face("body_floor", 1, 1.0) + up
    );
    // the scoop down, up and shut; the packer up and down
    let time = |g: &mut Game, done: &dyn Fn(&mut Game) -> bool| {
        for t in 1..1200 {
            g.step();
            if done(g) {
                return t as f32 * DT;
            }
        }
        f32::NAN
    };
    g.trash_arm(REAR, true);
    let down = time(&mut g, &|g| g.trash_angle(slot, SCOOP).unwrap() < 1.0);
    steps(&mut g, 1.0);
    let plate = plate_up(&g, slot);
    let reach = {
        let (p, r) = pose(&g.world, panel(&g, slot, "scoop_lip")).unwrap();
        local(p + r * Vec3::new(0.0, 0.0, -0.15)).z
    };
    g.trash_arm(REAR, false);
    let lift = time(&mut g, &|g| {
        g.trash_angle(slot, SCOOP).unwrap() > SCOOP_UP - 1.0
    });
    let pack_from = g.tick;
    let pack_up = time(&mut g, &|g| {
        g.trash_angle(slot, PACKER).unwrap() > PACK_UP - 6.0
    });
    let pack_down = time(&mut g, &|g| g.trash.trucks[REAR].arm == Arm::Stowed);
    println!(
        "TRASH SPECS scoop: down in {down:.2} s (its plate's lowest corner {plate:.3} m from the road, its lip's edge {:.2} m behind the frame's middle), up and shut in {lift:.2} s; the packer up in {pack_up:.2} s, back down {pack_down:.2} s on ({:.2} s from the scoop shut)",
        -reach,
        (g.tick - pack_from) as f32 * DT
    );
    // its pace and its stop, a player at its wheel
    let (mut g, slot) = far_truck(REAR);
    steps(&mut g, 12.0);
    g.enter_running(0, slot).expect("at its wheel");
    steps(&mut g, 1.0);
    println!("TRASH SPECS pace: {}", super::dump::pace(&mut g, slot));
    // its turning circle at a walk, the keys' whole lock
    for side in [1.0f32, -1.0] {
        let (mut g, slot) = far_truck(REAR);
        steps(&mut g, 12.0);
        g.enter_running(0, slot).expect("at its wheel");
        let mut wait = 0;
        for _ in 0..600 {
            super::dump::hold(&mut g, slot, 8.0, &mut wait);
            g.step();
        }
        let f = &g.vehs[slot].file;
        let (half, z) = (
            f.wheels.track / 2.0,
            f.wheels.wheelbase / 2.0 + f.wheels.offset,
        );
        let width = f.wheels.width;
        let probes = [
            Vec3::new(side * (half + width / 2.0), -0.9, z),
            Vec3::new(side * 1.15, 0.0, hi.z),
        ];
        let mut seen: Vec<Vec<Vec3>> = vec![Vec::new(); 2];
        let mut turned = 0.0f32;
        let mut last = frame(&g, slot).1;
        for _ in 0..7200 {
            g.players[0].input.s = side;
            super::dump::hold(&mut g, slot, 8.0, &mut wait);
            g.step();
            let (p, r) = frame(&g, slot);
            turned += (r * last.inverse()).to_axis_angle().1.abs();
            last = r;
            if turned > std::f32::consts::TAU * 0.25 {
                for (i, q) in probes.iter().enumerate() {
                    seen[i].push((p + r * *q).with_y(0.0));
                }
            }
            if turned > std::f32::consts::TAU * 1.3 {
                break;
            }
        }
        let across = |pts: &[Vec3]| {
            let mut most = 0.0f32;
            for a in pts.iter().step_by(4) {
                for b in pts.iter().step_by(4) {
                    most = most.max(a.distance(*b));
                }
            }
            most
        };
        println!(
            "TRASH SPECS circle {}: the outer front tyre's outer edge {:.2} m across (kerb to kerb), the outer front corner {:.2} m (wall to wall), at {:.1} km/h",
            if side > 0.0 { "right" } else { "left" },
            across(&seen[0]),
            across(&seen[1]),
            super::dump::speed_of(&g, slot) * 3.6
        );
    }
}

/// The step's cost with the trucks on patrol (D-143): play's `step_time`, the town as the game runs
/// it with one player standing, 1,200 steps after 120, with `TRASH_STEP` trucks (2 unless set; 0
/// for the same game without them); and after a minute more, with them out in the streets.
#[test]
#[ignore = "a measure: TRASH_STEP=2 cargo test -p play --release trash_step_time -- --ignored --nocapture"]
fn trash_step_time() {
    let n: f32 = std::env::var("TRASH_STEP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0);
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.trash.on = true;
    g.settings.set_for_test(settings::K::TrashTrucks, n);
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    for _ in 0..120 {
        g.step();
    }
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
    let mut measure = |g: &mut Game, what: &str| {
        let (t0, c0) = (std::time::Instant::now(), cpu());
        for _ in 0..1200 {
            g.step();
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 1200.0;
        let c1 = cpu();
        let (user, sys) = ((c1.0 - c0.0) / 1200.0, (c1.1 - c0.1) / 1200.0);
        let out: Vec<String> = g
            .trash
            .trucks
            .iter()
            .filter_map(|t| t.slot)
            .filter(|&s| g.standing(s))
            .map(|s| {
                let p = frame(g, s).0;
                format!("({:.0}, {:.0})", p.x, p.z)
            })
            .collect();
        eprintln!(
            "TRASH STEP {n} trucks, {what}: {ms:.2} ms a step ({user:.2} ms of CPU in the process, {sys:.2} in the kernel), {} bodies; the trucks at {}",
            g.world.body_count(),
            out.join(" ")
        );
    };
    measure(&mut g, "the first 20 s");
    for _ in 0..3600 {
        g.step();
    }
    measure(&mut g, "a minute on");
}

/// The front loader's bucket's lowest point over the ground under it (m).
fn bucket_up(g: &Game, slot: usize) -> f32 {
    let (p, r) = pose(&g.world, panel(g, slot, "bucket_lip")).unwrap();
    let mut low = f32::MAX;
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            let c = p + r * Vec3::new(sx * 1.2, -0.0075, sz * 0.15);
            low = low.min(c.y - g.floor_at(c.x, c.z, c.y + 0.5));
        }
    }
    low
}

#[test]
#[ignore = "a probe: cargo test -p play --release loader_probe -- --ignored --nocapture"]
fn loader_probe() {
    let (mut g, slot) = far_truck(FRONT);
    let w = super::dump::weight_of(&g, slot);
    println!(
        "TRASH LOADER: {:.0} kg, its centre {:.3} m up, the frame's middle {:.3} m up; springs {:?}",
        w.mass, w.centre, w.frame_up, w.springs
    );
    for i in 0..8 {
        steps(&mut g, 0.5);
        println!(
            "TRASH LOADER t={:.1} arms {:.1}° arm {:?} lip {:.3} m up",
            0.5 * (i + 1) as f32,
            g.loader_arms(slot).unwrap_or(f32::NAN),
            g.trash.trucks[FRONT].arm,
            bucket_up(&g, slot)
        );
    }
    g.trash_arm(FRONT, true);
    for i in 0..6 {
        steps(&mut g, 0.5);
        println!(
            "TRASH LOADER down t={:.1} arms {:.1}° lip {:.3} m up",
            0.5 * (i + 1) as f32,
            g.loader_arms(slot).unwrap_or(f32::NAN),
            bucket_up(&g, slot)
        );
    }
    let (p, r) = frame(&g, slot);
    let dead = dead_at(&mut g, p + r * Vec3::new(0.0, 0.3, 4.5), 1.57);
    let b = crate::trash::ref_part(&g.zombies[dead].body);
    steps(&mut g, 2.0);
    g.trash_arm(FRONT, false);
    for i in 0..24 {
        steps(&mut g, 0.5);
        if i == 15 && std::env::var_os("TRASH_PARTS").is_some() {
            let (bp, br) = pose(&g.world, panel(&g, slot, "bucket_back")).unwrap();
            for &part in &g.zombies[dead].body.parts {
                let q = br.inverse() * (g.body_at(part) - bp);
                println!(
                    "TRASH PART in the bucket's frame ({:.2}, {:.2}, {:.2})",
                    q.x, q.y, q.z
                );
            }
            for p in &g.vehs[slot].built.panels {
                if [
                    "broom_hood",
                    "broom",
                    "bucket_floor",
                    "bucket_lip",
                    "arm_tube",
                    "arm_l_in",
                ]
                .contains(&p.id.as_str())
                {
                    let q = br.inverse() * (g.body_at(p.body) - bp);
                    println!(
                        "TRASH PANEL {} in the bucket's frame ({:.2}, {:.2}, {:.2})",
                        p.id, q.x, q.y, q.z
                    );
                }
            }
        }
        let (p, r) = frame(&g, slot);
        let q = r.inverse() * (g.body_at(b) - p);
        println!(
            "TRASH LOADER lift t={:.1} arms {:.1}° arm {:?} the dead at ({:.2}, {:.2}, {:.2}) in it {}",
            0.5 * (i + 1) as f32,
            g.loader_arms(slot).unwrap_or(f32::NAN),
            g.trash.trucks[FRONT].arm,
            q.x,
            q.y,
            q.z,
            g.in_truck(slot, g.body_at(b))
        );
    }
}

/// A zombie dead 45 m ahead of truck `n` in its lane on the south street and another come apart
/// beside it: the bodies (each by its reference part), the whole one first.
fn dead_ahead(g: &mut Game, a: Vec3) -> Vec<BodyId> {
    // (in the town's frame where its turn has it, D-180's stage 4b)
    let (ax, az) = (tw(g, Vec3::X), tw(g, Vec3::Z));
    let town = g.city.sites.town_site();
    let at = a + ax * 45.0;
    let body = dead_at(g, at, town.yaw(0.3));
    let gib = dead_at(g, at + ax * 0.6 + az * 0.5, town.yaw(1.2));
    let pieces0 = g.pieces.len();
    g.gib_zombie(gib, ax * 0.3 + az * 0.2, None).unwrap();
    let mut mess: Vec<BodyId> = vec![
        crate::trash::ref_part(&g.zombies[body].body),
        crate::trash::ref_part(&g.zombies[gib].body),
    ];
    mess.extend(g.pieces[pieces0..].iter().map(crate::trash::ref_part));
    mess
}

/// Steps up to `secs` s, noting the second each of `mess` was first in truck `slot`, until nothing
/// more has gone in for 30 s and truck `n` patrols on: those seconds, and the fades told.
fn watch_in(
    g: &mut Game,
    n: usize,
    slot: usize,
    mess: &mut [BodyId],
    secs: f32,
) -> (Vec<Option<f32>>, usize) {
    let mut inside: Vec<Option<f32>> = vec![None; mess.len()];
    let (mut last, mut fades) = (0.0f32, 0);
    for i in 0..(secs / DT) as usize {
        g.step();
        fades += g.events.iter().filter(|e| e["k"] == "fade").count();
        g.events.clear();
        let t = i as f32 * DT;
        // (a severed piece made one solid body followed to it, D-168's additions)
        for b in mess.iter_mut() {
            *b = g.follow(*b);
        }
        for (k, &b) in mess.iter().enumerate() {
            if inside[k].is_none() && g.world.body(b).is_ok() && g.in_truck(slot, g.body_at(b)) {
                inside[k] = Some(t);
                last = t;
            }
        }
        if inside.iter().any(|x| x.is_some())
            && t > last + 30.0
            && g.trash.trucks[n].job == Job::Patrol
        {
            break;
        }
    }
    (inside, fades)
}

#[test]
fn the_front_loader_picks_up_the_dead_ahead() {
    let mut g = town(1.0);
    g.settings.set_for_test(settings::K::DeadLies, 2.0);
    let (slot, a, _) = on_south_street(&mut g, FRONT);
    assert_eq!(g.vehs[slot].model, crate::trash::LOADER);
    let mut mess = dead_ahead(&mut g, a);
    let n = mess.len();
    let (inside, _) = watch_in(&mut g, FRONT, slot, &mut mess, 150.0);
    let went: Vec<String> = inside
        .iter()
        .map(|t| t.map_or("-".into(), |t| format!("{t:.1}")))
        .collect();
    let most = inside.iter().filter(|t| t.is_some()).count();
    steps(&mut g, crate::trash::KEEP + 12.0);
    let left = mess
        .iter()
        .zip(&inside)
        .filter(|(b, t)| {
            t.is_some() && g.world.body(**b).is_ok() && g.in_truck(slot, g.body_at(**b))
        })
        .count();
    println!(
        "TRASH FRONT: {most} of the {n} went in (a body, a trunk and its {} pieces), at {} s; {} removed, {left} of those still in the truck",
        n - 2,
        went.join(", "),
        g.trash.removed
    );
    assert!(most >= 3, "only {most} of {n} went in");
    // (what stayed in the truck is gone; what bounced back out is the road's again)
    assert_eq!(left, 0, "{left} of those taken in still in the truck");
}

/// A sedan of the town's set down whole at `at` facing `heading` (degrees), settled: its slot.
fn sedan_at(g: &mut Game, at: Vec3, heading: f32) -> usize {
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&g.root.join(vehicle::model_path(m))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let floor = g.floor_at(at.x, at.z, 3.0);
    let slot = g
        .spawn_vehicle(m, file, group, at.with_y(floor), heading, false, None)
        .unwrap();
    steps(g, 0.5);
    slot
}

/// The spotting rule for debris (D-143's addition): a panel torn off a car someone sits in is not
/// debris however long it lies beside it; out of the car, it is.
#[test]
fn debris_by_a_car_in_use_is_left_alone() {
    let mut g = town(1.0);
    only(&mut g, 99);
    g.trash.trucks[FRONT].job = Job::Told;
    g.trash.trucks[FRONT].driver.set(Goal::Halt);
    let s = g.city.streets.clone();
    let at = Vec3::new(s[0] + 40.0, 0.0, s[0] + 4.0);
    let slot = g.trash.trucks[FRONT].slot.unwrap();
    clear_street(&mut g, at - Vec3::X * 20.0, at + Vec3::X * 20.0, 11.0, slot);
    let car = sedan_at(&mut g, at, 90.0);
    let by = at + Vec3::new(0.0, 0.0, 3.0);
    put(&mut g, by);
    g.enter_running(0, car).expect("in the sedan");
    // its boot lid torn off: it falls beside the car
    let k = g.vehs[car]
        .built
        .panels
        .iter()
        .position(|p| p.id == "trunk_rear")
        .expect("a boot lid");
    g.vehs[car].built.panels[k].detach(&mut g.world);
    let lid = g.vehs[car].built.panels[k].body;
    if let Ok(mut b) = g.world.body_mut(lid) {
        b.activate();
    }
    steps(&mut g, crate::trash::DEBRIS_LIES + 5.0);
    let state = |g: &Game| {
        g.trash
            .debris
            .iter()
            .find(|d| d.body == lid)
            .map(|d| d.ready)
    };
    let in_use = state(&g);
    let off = (g.body_at(lid) - g.body_at(g.vehs[car].built.chassis)).length();
    g.out_by_door(0);
    put(&mut g, by + Vec3::new(0.0, 0.0, 6.0));
    steps(&mut g, 2.0);
    let left = state(&g);
    println!(
        "TRASH DEBRIS RULE: a boot lid torn off, {off:.2} m from its car's middle: ready {in_use:?} with the player in the car {:.0} s, ready {left:?} 2 s after they got out",
        crate::trash::DEBRIS_LIES + 5.0
    );
    assert_eq!(in_use, Some(false), "taken from a car in use");
    assert_eq!(left, Some(true), "not debris once the car was left");
}

/// Both trucks pick up debris (D-143's addition): a sedan blown up on the street 50 m ahead of the
/// front loader, its torn panels left 25 s to lie (`DEBRIS_LIES`), then the truck on patrol.
#[test]
fn the_front_loader_picks_up_a_wrecks_debris() {
    let mut g = town(1.0);
    let (slot, a, _) = on_south_street(&mut g, FRONT);
    g.trash.trucks[FRONT].job = Job::Told;
    g.trash.trucks[FRONT].driver.set(Goal::Halt);
    let (ax, az) = (tw(&g, Vec3::X), tw(&g, Vec3::Z));
    let heading = g.city.sites.town_site().heading(90.0);
    let car = sedan_at(&mut g, a + ax * 55.0 + az * 1.5, heading);
    g.blow_up_vehicle(car, None);
    steps(&mut g, crate::trash::DEBRIS_LIES + 5.0);
    let torn: Vec<BodyId> = g.vehs[car]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none() && g.world.body(p.body).is_ok())
        .map(|p| p.body)
        .collect();
    let mut ready: Vec<BodyId> = g
        .trash
        .debris
        .iter()
        .filter(|d| d.ready && torn.contains(&d.body))
        .map(|d| d.body)
        .collect();
    g.trash.trucks[FRONT].job = Job::Patrol;
    let (inside, fades) = watch_in(&mut g, FRONT, slot, &mut ready, 150.0);
    let most = inside.iter().filter(|t| t.is_some()).count();
    println!(
        "TRASH DEBRIS: {} panels torn off, {} of them debris on the road after {:.0} s; {most} went in; {fades} fades told",
        torn.len(),
        ready.len(),
        crate::trash::DEBRIS_LIES + 5.0
    );
    assert!(!ready.is_empty(), "no debris on the road");
    assert!(most >= 1, "none of the debris went in");
}

/// The front loader's figures (D-143's addition): its weight and springs carrying its bucket, its
/// size so, and its arms' times: down onto the road, up and over until the bucket has tipped and
/// held, and back to carry.
#[test]
#[ignore = "a measure: cargo test -p play --release loader_specs -- --ignored --nocapture"]
fn loader_specs() {
    let (mut g, slot) = far_truck(FRONT);
    steps(&mut g, 6.0);
    let w = super::dump::weight_of(&g, slot);
    let v = &g.vehs[slot];
    let (cp, cr) = frame(&g, slot);
    let ground = g.floor_at(cp.x, cp.z, cp.y);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &v.built.panels {
        if p.id.starts_with("mirror") {
            continue;
        }
        let half = Vec3::from(v.file.panels.iter().find(|q| q.id == p.id).unwrap().size) / 2.0;
        let (at, r) = pose(&g.world, p.body).unwrap();
        for sx in [-1.0f32, 1.0] {
            for sy in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    let c = cr.inverse() * (at + r * (half * Vec3::new(sx, sy, sz)) - cp);
                    lo = lo.min(c);
                    hi = hi.max(c);
                }
            }
        }
    }
    println!(
        "TRASH LOADER SPECS: {:.0} kg, its centre of mass {:.3} m up, the frame's middle {:.3} m up; springs {}; {:.2} m long, {:.2} m wide, {:.2} m high, its bucket carried",
        w.mass,
        w.centre,
        w.frame_up,
        w.springs
            .iter()
            .map(|(l, s)| format!("{l:.3}{}", if *s { " STOP" } else { "" }))
            .collect::<Vec<_>>()
            .join(", "),
        hi.z - lo.z,
        hi.x - lo.x,
        hi.y + cp.y - ground
    );
    let time = |g: &mut Game, done: &dyn Fn(&mut Game) -> bool| {
        for t in 1..1800 {
            g.step();
            if done(g) {
                return t as f32 * DT;
            }
        }
        f32::NAN
    };
    g.trash_arm(FRONT, true);
    let down = time(&mut g, &|g| g.loader_arms(slot).unwrap() < 1.0);
    steps(&mut g, 1.0);
    let lip = bucket_up(&g, slot);
    g.trash_arm(FRONT, false);
    let over = time(&mut g, &|g| {
        g.loader_arms(slot).unwrap() > crate::trash::ARMS_TIP - 2.0
    });
    let back = time(&mut g, &|g| g.trash.trucks[FRONT].arm == Arm::Stowed);
    let top = {
        let (p, r) = pose(&g.world, panel(&g, slot, "bucket_back")).unwrap();
        let _ = r;
        p.y
    };
    println!(
        "TRASH LOADER SPECS arms: down from carry in {down:.2} s (the lip's lowest corner {lip:.3} m from the road); up and over to {:.0}° in {over:.2} s; held and back to carry {back:.2} s later; the bucket's back {top:.2} m up at carry",
        crate::trash::ARMS_TIP
    );
}

/// The debris scene (the sedan blown up 55 m ahead on the south street, its panels left 25 s) for
/// truck `n` (`TRASH_TRUCK`, the front loader unless 1): each piece of debris (its panel, mass,
/// size, how far from the street's middle), and how many of them have been in the truck by 150 s
/// and by 300 s. `TRASH_TRACE=1` prints why each run and approach ended.
#[test]
#[ignore = "a probe: TRASH_TRUCK=0 cargo test -p play --release debris_probe -- --ignored --nocapture"]
fn debris_probe() {
    let n: usize = std::env::var("TRASH_TRUCK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(FRONT);
    let secs: f32 = std::env::var("TRASH_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300.0);
    let (g, slot, ready, _) = debris_scene(n);
    let mut g = g;
    for &b in &ready {
        let v = g
            .vehs
            .iter()
            .find(|v| v.built.panels.iter().any(|p| p.body == b));
        let id = v
            .and_then(|v| v.built.panels.iter().find(|p| p.body == b))
            .map_or("?".to_string(), |p| p.id.clone());
        let size = v
            .and_then(|v| v.file.panels.iter().find(|p| p.id == id))
            .map(|p| p.size)
            .unwrap_or_default();
        let at = g.body_at(b);
        let across = g.trash.roads.on_road(at).map_or(f32::NAN, |r| r.2);
        println!(
            "TRASH PIECE {id}: {:.0} kg, {:.2} x {:.2} x {:.2} m, at ({:.1}, {:.1}), {across:.1} m off the middle",
            g.world.body(b).ok().and_then(|b| b.mass()).unwrap_or(0.0),
            size[0],
            size[1],
            size[2],
            at.x,
            at.z
        );
    }
    let mut first: Vec<Option<f32>> = vec![None; ready.len()];
    for i in 0..(secs / DT) as usize {
        g.step();
        let t = i as f32 * DT;
        for (k, &b) in ready.iter().enumerate() {
            if first[k].is_none() && g.world.body(b).is_ok() && g.in_truck(slot, g.body_at(b)) {
                first[k] = Some(t);
            }
        }
    }
    let by = |s: f32| first.iter().filter(|t| t.is_some_and(|t| t <= s)).count();
    println!(
        "TRASH DEBRIS PROBE truck {n} ({}): of {} pieces, {} in by 150 s, {} by 300 s",
        g.vehs[slot].model,
        ready.len(),
        by(150.0),
        by(300.0)
    );
}

/// The debris scene for truck `n`, the other held: the game, the truck's slot, the debris ready,
/// and where the truck stood on the street.
fn debris_scene(n: usize) -> (Game, usize, Vec<BodyId>, Vec3) {
    let mut g = town(2.0);
    only(&mut g, n);
    let (slot, a, _) = on_south_street(&mut g, n);
    g.trash.trucks[n].job = Job::Told;
    g.trash.trucks[n].driver.set(Goal::Halt);
    let (ax, az) = (tw(&g, Vec3::X), tw(&g, Vec3::Z));
    let heading = g.city.sites.town_site().heading(90.0);
    let car = sedan_at(&mut g, a + ax * 55.0 + az * 1.5, heading);
    g.blow_up_vehicle(car, None);
    steps(&mut g, crate::trash::DEBRIS_LIES + 5.0);
    let torn: Vec<BodyId> = g.vehs[car]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none() && g.world.body(p.body).is_ok())
        .map(|p| p.body)
        .collect();
    let ready: Vec<BodyId> = g
        .trash
        .debris
        .iter()
        .filter(|d| d.ready && torn.contains(&d.body))
        .map(|d| d.body)
        .collect();
    g.trash.trucks[n].job = Job::Patrol;
    (g, slot, ready, a)
}

/// The wreck scene (D-143's second addition, the broom and the telescoping arms): the debris
/// scene, and the dead ahead (`dead_ahead`, 10 m short of the wreck) laid as the debris is ready,
/// the dead left lying 2 s. For truck `n` (`TRASH_TRUCK`, the front loader unless 1), over
/// `TRASH_SECS` (300): how many pieces of debris and of the dead have been in the truck by 150 s and
/// by 300 s; the highest each of them was over the road while it went in (the drop into the body),
/// and the front loader's bucket's back wall's top over the road at each tip.
#[test]
#[ignore = "a probe: TRASH_TRUCK=0 cargo test -p play --release wreck_probe -- --ignored --nocapture"]
fn wreck_probe() {
    let n: usize = std::env::var("TRASH_TRUCK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(FRONT);
    let secs: f32 = std::env::var("TRASH_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300.0);
    let (mut g, slot, debris, a) = debris_scene(n);
    g.settings.set_for_test(settings::K::DeadLies, 2.0);
    let dead = dead_ahead(&mut g, a);
    let mut all: Vec<BodyId> = debris.iter().chain(&dead).copied().collect();
    let mut first: Vec<Option<f32>> = vec![None; all.len()];
    let mut high = vec![0.0f32; all.len()];
    let start: Vec<Vec3> = all.iter().map(|&b| g.body_at(b)).collect();
    let mut tips: Vec<f32> = Vec::new();
    let mut tip = 0.0f32;
    let mut tipping = false;
    // (the seconds spent in each job and each arm's state)
    let mut phases: std::collections::BTreeMap<String, f32> = Default::default();
    for i in 0..(secs / DT) as usize {
        g.step();
        let t = i as f32 * DT;
        let job = format!("{:?}", g.trash.trucks[n].job);
        let job = job.split('(').next().unwrap_or("").to_string();
        let arm = format!("{:?}", g.trash.trucks[n].arm);
        let arm = arm.split('(').next().unwrap_or("").to_string();
        *phases.entry(format!("job {job}")).or_default() += DT;
        *phases.entry(format!("arm {arm}")).or_default() += DT;
        for b in all.iter_mut() {
            *b = g.follow(*b);
        }
        for (k, &b) in all.iter().enumerate() {
            if g.world.body(b).is_err() {
                continue;
            }
            let at = g.body_at(b);
            if first[k].is_none() {
                high[k] = high[k].max(at.y - g.floor_at(at.x, at.z, at.y - 0.3));
                if g.in_truck(slot, at) {
                    first[k] = Some(t);
                }
            }
        }
        if n == FRONT {
            let up = matches!(g.trash.trucks[n].arm, Arm::PackUp(_));
            if up {
                let (p, r) = pose(&g.world, panel(&g, slot, "bucket_back")).unwrap();
                let mut top = f32::MIN;
                for sx in [-1.0f32, 1.0] {
                    for sy in [-1.0f32, 1.0] {
                        let c = p + r * Vec3::new(sx * 1.2, sy * 0.5, 0.0);
                        top = top.max(c.y - g.floor_at(c.x, c.z, c.y - 2.0));
                    }
                }
                tip = tip.max(top);
            } else if tipping {
                tips.push(tip);
                tip = 0.0;
            }
            tipping = up;
        }
    }
    let by = |from: usize, to: usize, s: f32| {
        first[from..to]
            .iter()
            .filter(|t| t.is_some_and(|t| t <= s))
            .count()
    };
    let (nd, nk) = (debris.len(), all.len());
    let drops: Vec<String> = (0..nk)
        .filter(|&k| first[k].is_some())
        .map(|k| format!("{:.1}", high[k]))
        .collect();
    println!(
        "TRASH WRECK PROBE truck {n} ({}): of {nd} pieces of debris, {} in by 150 s, {} by 300 s; of {} of the dead, {} in by 150 s, {} by 300 s",
        g.vehs[slot].model,
        by(0, nd, 150.0),
        by(0, nd, 300.0),
        nk - nd,
        by(nd, nk, 150.0),
        by(nd, nk, 300.0)
    );
    for (k, &b) in all.iter().enumerate() {
        let end = if g.world.body(b).is_ok() {
            g.body_at(b)
        } else {
            Vec3::NAN
        };
        println!(
            "TRASH WRECK PIECE {} {k}: lay at ({:.1}, {:.1}), in at {}, now at ({:.1}, {:.1})",
            if k < nd { "debris" } else { "dead" },
            start[k].x,
            start[k].z,
            first[k].map_or("-".into(), |t| format!("{t:.0} s")),
            end.x,
            end.z
        );
    }
    println!(
        "TRASH WRECK PROBE time: {}",
        phases
            .iter()
            .map(|(k, v)| format!("{k} {v:.0} s"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "TRASH WRECK PROBE highest over the road going in (m): {}; the bucket's back wall's top at each tip (m): {}",
        drops.join(", "),
        tips.iter()
            .map(|t| format!("{t:.2}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// A sedan's panel (`PANEL`, the front bonnet unless given) torn off and laid flat 8 m ahead of the
/// front loader on the far floor (across its way, or along it with `ALONG=1`), and the loader driven
/// at it at `SPEED` m/s, its bucket down, then swung over: where the panel ends.
#[test]
#[ignore = "a probe: SPEED=2.5 PANEL=bonnet_front cargo test -p play --release panel_push_probe -- --ignored --nocapture"]
fn panel_push_probe() {
    let speed: f32 = std::env::var("SPEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.5);
    let id = std::env::var("PANEL").unwrap_or("bonnet_front".into());
    let n: usize = std::env::var("TRASH_TRUCK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(FRONT);
    let (mut g, slot) = far_truck(n);
    let car = sedan_at(&mut g, START + Vec3::new(30.0, 0.0, 0.0), 0.0);
    steps(&mut g, 3.0);
    let k = g.vehs[car]
        .built
        .panels
        .iter()
        .position(|p| p.id == id)
        .expect("the panel");
    g.vehs[car].built.panels[k].detach(&mut g.world);
    let b = g.vehs[car].built.panels[k].body;
    let size = Vec3::from(
        g.vehs[car]
            .file
            .panels
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .size,
    );
    let (p, r) = frame(&g, slot);
    let along = std::env::var_os("ALONG").is_some();
    // (its broadest face down, its long side across the truck's way unless along)
    let mut dims = [size.x, size.y, size.z];
    let thin = (0..3).min_by(|&a, &c| dims[a].total_cmp(&dims[c])).unwrap();
    let lie = match thin {
        0 => Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        2 => Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        _ => Quat::IDENTITY,
    };
    dims.swap(thin, 1);
    let turn = if along {
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    let ahead = if n == FRONT { 8.0 } else { -8.5 };
    let at = p + r * Vec3::new(0.0, 0.0, ahead);
    let at = at.with_y(g.floor_at(at.x, at.z, 2.0) + dims[1] / 2.0 + 0.01);
    if let Ok(mut bm) = g.world.body_mut(b) {
        let _ = bm.set_position_and_rotation(
            v3(at),
            (r * turn * lie).into(),
            oxijolt::Activation::Activate,
        );
        let _ = bm.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
        let _ = bm.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
    }
    g.trash_arm(n, true);
    steps(&mut g, 3.0);
    let q = |g: &Game| {
        let (p, r) = frame(g, slot);
        r.inverse() * (g.body_at(b) - p)
    };
    let f = r * Vec3::Z * if n == FRONT { 1.0 } else { -1.0 };
    let rear = p + r * Vec3::new(0.0, 0.0, -2.0);
    g.trash.trucks[n].job = Job::Told;
    let d = &mut g.trash.trucks[n].driver;
    d.cruise = speed;
    d.back = speed;
    d.through_dead = true;
    d.ignore = vec![b];
    d.set(Goal::Follow {
        points: vec![rear, rear + f * 14.0],
        reverse: n != FRONT,
    });
    let start = g.body_at(b);
    let mut deep = false;
    let broom = std::env::var_os("TRASH_BROOM").is_some();
    for i in 0..(12.0 / DT) as usize {
        g.step();
        let qq = q(&g);
        if broom && i % 15 == 0 {
            let spin = g.vehs[slot]
                .built
                .panels
                .iter()
                .find(|p| p.id == crate::trash::BROOM)
                .and_then(|p| g.world.body(p.body).ok())
                .map(|b| (r.inverse() * Vec3::from(b.angular_velocity())).x);
            println!(
                "TRASH BROOM t={:.2} panel at ({:.2}, {:.2}, {:.2}) broom {:?} rad/s truck {:.2} m/s",
                i as f32 * DT,
                qq.x,
                qq.y,
                qq.z,
                spin,
                super::trash::speed(&g, slot)
            );
        }
        if (n == FRONT && qq.z < 4.6 && qq.z > 3.9) || (n != FRONT && qq.z > -5.15 && qq.z < -4.4) {
            deep = true;
            break;
        }
    }
    let at_end = q(&g);
    let moved = (g.body_at(b) - start).with_y(0.0).length();
    g.trash.trucks[n].driver.set(Goal::Halt);
    steps(&mut g, 1.0);
    g.trash_arm(n, false);
    for i in 0..28 {
        steps(&mut g, 0.5);
        if broom {
            let qq = q(&g);
            println!(
                "TRASH SWING t={:.1} arms {:.1}° panel at ({:.2}, {:.2}, {:.2})",
                0.5 * (i + 1) as f32,
                g.loader_arms(slot).unwrap_or(f32::NAN),
                qq.x,
                qq.y,
                qq.z
            );
        }
    }
    println!(
        "TRASH PANEL {id} ({:.2} x {:.2} m, {}) at {speed} m/s: well on {deep}, at ({:.2}, {:.2}, {:.2}) in the truck's frame, moved {moved:.2} m; in the truck after the swing {}",
        dims[0],
        dims[2],
        if along { "along" } else { "across" },
        at_end.x,
        at_end.y,
        at_end.z,
        g.in_truck(slot, g.body_at(b))
    );
}

/// The depot's pad, its bays and its drive to the first street stand on open ground: no solid of the
/// town's (taller than a kerb) within them (checked again when the north district moved the town).
#[test]
fn the_depot_stands_on_open_ground() {
    let g = town(0.0);
    let [dx, dz] = crate::trash::DEPOT;
    let x0 = g.city.streets[0] - city::STREET / 2.0;
    let areas = [
        [dx - 14.0, dz - 10.0, dx + 14.0, dz + 10.0],
        [dx + 14.0, dz - 5.0, x0, dz + 5.0],
    ];
    let mut hits = Vec::new();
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
        if b[4] <= 0.2 {
            continue;
        }
        if areas
            .iter()
            .any(|a| b[0] < a[2] && b[3] > a[0] && b[2] < a[3] && b[5] > a[1])
        {
            hits.push(b);
        }
    }
    println!(
        "TRASH DEPOT: {} solids on the depot or its drive",
        hits.len()
    );
    assert!(hits.is_empty(), "{hits:?}");
}

/// D-202's addition: a trash truck stopped past a junction, its line turning across the end of a car
/// parked on the corner (where the town of 1987 parks a police car, and where a truck on its round
/// stood for good), pulls straight on, then turns, never touching the car: the car set down at
/// five places over ±0.5 m and turned two ways.
#[test]
fn a_trash_truck_pulls_on_past_a_car_parked_on_its_corner() {
    // (the place as the truck on its round met it: the car north-south at its corner, the truck
    // beside it facing north, its line the lanes it had then, north to the corner and west)
    const CAR: Vec3 = Vec3::new(-39.0, 0.0, -42.3);
    const TRUCK: Vec3 = Vec3::new(-35.15, 0.0, -42.6);
    // (`CAR`, `TRUCK` and the line in the town's frame, set down where its turn has them, D-180's
    // stage 4b: the town as made, turned)
    const LINE: [Vec3; 3] = [
        Vec3::new(-45.0, 0.0, -123.0),
        Vec3::new(-45.0, 0.0, -45.0),
        Vec3::new(-119.0, 0.0, -45.0),
    ];
    // (how near two footprints come, m: a corner of either inside the other is 0)
    let footprint = |g: &Game, k: usize| {
        let (p, q) = pose(&g.world, g.vehs[k].built.chassis).unwrap();
        let (lo, hi) = g.vehs[k].bounds;
        (p.with_y(0.0), q, lo, hi)
    };
    let gap = |a: (Vec3, Quat, Vec3, Vec3), b: (Vec3, Quat, Vec3, Vec3)| {
        let corners = |(p, q, lo, hi): (Vec3, Quat, Vec3, Vec3)| {
            [(lo.x, lo.z), (lo.x, hi.z), (hi.x, lo.z), (hi.x, hi.z)]
                .map(|(x, z)| (p + q * Vec3::new(x, 0.0, z)).with_y(0.0))
        };
        let to = |c: Vec3, (p, q, lo, hi): (Vec3, Quat, Vec3, Vec3)| {
            let l = q.inverse() * (c - p);
            let dx = (lo.x - l.x).max(l.x - hi.x).max(0.0);
            let dz = (lo.z - l.z).max(l.z - hi.z).max(0.0);
            (dx * dx + dz * dz).sqrt()
        };
        let ab = corners(a)
            .iter()
            .map(|&c| to(c, b))
            .fold(f32::MAX, f32::min);
        let ba = corners(b)
            .iter()
            .map(|&c| to(c, a))
            .fold(f32::MAX, f32::min);
        ab.min(ba)
    };
    let mut fails = Vec::new();
    for turn in [0.0f32, 12.0] {
        for (dx, dz) in [
            (-0.5, -0.5),
            (-0.25, 0.25),
            (0.0, 0.0),
            (0.25, -0.25),
            (0.5, 0.5),
        ] {
            let mut g = town(1.0);
            only(&mut g, FRONT);
            let town = g.city.sites.town_site();
            let undo = town.undo();
            let line: Vec<Vec3> = LINE.map(|p| town.point(p)).to_vec();
            let car = (0..g.vehs.len())
                .find(|&k| {
                    pose(&g.world, g.vehs[k].built.chassis)
                        .is_some_and(|(p, _)| p.with_y(0.0).distance(town.point(CAR)) < 2.0)
                })
                .expect("the car parked on the corner");
            let (model, group) = (g.vehs[car].model, g.vehs[car].group);
            let file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            let at = town.point(CAR + Vec3::new(dx, 0.0, dz));
            let y = g.floor_at(at.x, at.z, 3.0);
            let car = g
                .spawn_vehicle(
                    model,
                    file,
                    group,
                    at.with_y(y),
                    town.heading(turn),
                    false,
                    None,
                )
                .unwrap();
            let slot = g
                .place_truck(FRONT, town.point(TRUCK), town.heading(10.0))
                .unwrap();
            // (held where it is set down while the car settles)
            g.trash.trucks[FRONT].job = Job::Told;
            g.trash.trucks[FRONT].driver.set(Goal::Halt);
            steps(&mut g, 2.0);
            g.trash.trucks[FRONT].driver.set(Goal::Follow {
                points: line.clone(),
                reverse: false,
            });
            let (mut nearest, mut past) = (f32::MAX, None);
            for i in 0..(60.0 / DT) as usize {
                g.step();
                nearest = nearest.min(gap(footprint(&g, slot), footprint(&g, car)));
                let (p, _) = frame(&g, slot);
                if undo.point(p).x < CAR.x - 12.0 {
                    past = Some(i as f32 * DT);
                    break;
                }
            }
            let (p, _) = frame(&g, slot);
            let p = undo.point(p);
            println!(
                "TRASH CORNER car {dx:+.2}/{dz:+.2} m turned {turn:.0}°: past it {past:?} s, the truck at ({:.1}, {:.1}); the footprints came within {nearest:.2} m",
                p.x, p.z
            );
            if past.is_none() || nearest <= 0.0 {
                fails.push(format!("{dx:+.2}/{dz:+.2} {turn:.0}°"));
            }
        }
    }
    assert!(fails.is_empty(), "not past the car untouched: {fails:?}");
}
