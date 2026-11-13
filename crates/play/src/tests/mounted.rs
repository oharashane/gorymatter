//! Mounted guns (D-163): the chain gun on the bonnet and the roof turret, fitted as the station fits
//! them, on the fishtail pad: their rate of fire, their aim, their heat, and what they do to a zombie
//! standing 20 and 50 m off; a passenger in the turret's seat aiming and firing.
//!
//! `cargo test -p play --release mounted_measured -- --ignored --nocapture --test-threads=1` prints
//! every measure.

use super::fishtail::Rig;
use super::*;

/// A car on the fishtail pad, player 0 at its wheel, with `kits` fitted.
fn rig(model: &'static str, kits: &[&str]) -> Rig {
    let mut r = Rig::new(model);
    let ids: Vec<String> = kits.iter().map(|s| s.to_string()).collect();
    r.g.refit(r.slot, None, Some(ids)).unwrap();
    for _ in 0..60 {
        r.g.step();
    }
    r
}

/// The way gun `i`'s barrel points, against its car (yaw left, pitch up, rad).
fn barrel(g: &Game, i: usize) -> [f32; 2] {
    let m = &g.mounteds[i];
    let v = &g.vehs[m.car];
    let b = v
        .built
        .panels
        .iter()
        .find(|p| p.id == m.spec.pitch)
        .unwrap();
    let (_, br) = pose(&g.world, b.body).unwrap();
    let (_, cr) = pose(&g.world, v.built.chassis).unwrap();
    let d = cr.inverse() * (br * Vec3::Z);
    [d.x.atan2(d.z), d.y.asin()]
}

/// `secs` of ticks with gun `i` forced to fire (or not) at `aim`.
fn hold(g: &mut Game, i: usize, fire: bool, aim: [f32; 2], secs: f32) {
    g.mounteds[i].forced = Some((fire, aim));
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// The zombies on the pad (far east of the town).
fn on_pad(g: &Game) -> Vec<usize> {
    (0..g.zombies.len())
        .filter(|&z| {
            pose(&g.world, g.zombies[z].body.parts[h::PELVIS]).is_some_and(|(p, _)| p.x > 2400.0)
        })
        .collect()
}

/// The chain gun on a sedan: its rate of fire held 3 s from cold, its aim 0.5 rad to the left and
/// 0.2 up, and how many rounds it fires held before it overheats and how long it takes to cool.
fn rate_measure() -> String {
    let mut r = rig("sedan", &["chaingun"]);
    let g = &mut r.g;
    assert_eq!(g.mounteds.len(), 1);
    hold(g, 0, true, [0.0, 0.0], 3.0);
    let n3 = g.mounteds[0].rounds;
    hold(g, 0, false, [0.0, 0.0], 0.0);
    let before = g.mounteds[0].rounds;
    hold(g, 0, true, [0.0, 0.0], 1.0);
    let per_sec = g.mounteds[0].rounds - before;
    hold(g, 0, false, [0.5, 0.2], 1.5);
    let aimed = barrel(g, 0);
    hold(g, 0, false, [0.0, 0.0], 30.0);
    // held from cold until it stops
    let start = g.mounteds[0].rounds;
    let mut ticks = 0;
    g.mounteds[0].forced = Some((true, [0.0, 0.0]));
    while !g.mounteds[0].hot && ticks < 3600 {
        g.step();
        ticks += 1;
    }
    let to_hot = g.mounteds[0].rounds - start;
    // (let go as it stops)
    g.mounteds[0].forced = Some((false, [0.0, 0.0]));
    let mut cool = 0;
    while g.mounteds[0].hot && cool < 3600 {
        g.step();
        cool += 1;
    }
    format!(
        "CHAIN GUN rate: {n3} rounds in its first 3 s held (spin-up {:.1} s), {per_sec} in a second \
         spun up; asked 0.50 rad left and 0.20 up it stood at {:.3} and {:.3}; held from cold it fired \
         {to_hot} rounds in {:.2} s before it overheated, and let go it could fire again {:.2} s later\n",
        g.mounteds[0].spec.spin_up,
        aimed[0],
        aimed[1],
        ticks as f32 * DT,
        cool as f32 * DT
    )
}

/// A zombie standing `ahead` m in front of a parked car's chain gun (or turret, on its own), and
/// the gun fired at it 2 s: rounds, those that struck what lives, and what was left of the zombie.
fn at_range(model: &'static str, kit: &str, ahead: f32) -> String {
    let mut r = rig(model, &[kit]);
    let i = 0;
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let left = Vec3::new(heading.cos(), 0.0, -heading.sin());
    // (in line with the muzzle across the car)
    let m = &r.g.mounteds[i];
    let muzzle_x = {
        let v = &r.g.vehs[m.car];
        let b = v
            .built
            .panels
            .iter()
            .find(|p| p.id == m.spec.pitch)
            .unwrap();
        let (cp, cr) = pose(&r.g.world, v.built.chassis).unwrap();
        (cr.inverse() * (pose(&r.g.world, b.body).unwrap().0 - cp)).x
    };
    let spot = at + fwd * ahead + left * muzzle_x;
    let z0 = r.g.zombies.len();
    let _ =
        r.g.spawn_zombie(spot.with_y(0.0), heading + std::f32::consts::PI);
    for _ in 0..30 {
        r.g.step();
    }
    // aimed at its chest: the pitch from the muzzle's height to 1.3 m up there
    let muzzle_y = {
        let m = &r.g.mounteds[i];
        let v = &r.g.vehs[m.car];
        let b = v
            .built
            .panels
            .iter()
            .find(|p| p.id == m.spec.pitch)
            .unwrap();
        pose(&r.g.world, b.body).unwrap().0.y
    };
    let pitch = ((1.2 - muzzle_y) / ahead).atan();
    let (rounds0, struck0) = (r.g.mounteds[i].rounds, r.g.mounteds[i].struck);
    let spin = r.g.mounteds[i].spec.spin_up;
    hold(&mut r.g, i, true, [0.0, pitch], 2.0 + spin);
    hold(&mut r.g, i, false, [0.0, pitch], 1.0);
    let rounds = r.g.mounteds[i].rounds - rounds0;
    let struck = r.g.mounteds[i].struck - struck0;
    let (alive, cut) = match r.g.zombies.get(z0) {
        Some(z) if on_pad(&r.g).contains(&z0) => (
            r.g.zombie_alive(z0),
            (0..h::PART_COUNT)
                .filter(|&p| z.body.spec.parts[p].cut)
                .map(|p| h::PARTS[p].name)
                .collect::<Vec<_>>(),
        ),
        _ => (false, vec!["(taken apart)"]),
    };
    format!(
        "{} at {ahead:.0} m on the {model}: {rounds} rounds in 2 s spun up, {struck} struck flesh; \
         the zombie alive after: {alive}, lost {cut:?}\n",
        kit.to_uppercase()
    )
}

/// The turret on a pickup: player 1 into its seat by E's way (no driver needed), looking at a zombie
/// 15 m off its left side, firing 2 s: the turret's turn, the rounds, those that struck.
fn turret_measure() -> (String, bool, u32) {
    let mut r = rig("pickup", &["turret"]);
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    r.g.join(tx);
    for _ in 0..10 {
        r.g.step();
    }
    let slot = r.slot;
    let n = r.g.turret_seat(slot, "seat_r7").expect("its seat");
    assert!(r.g.is_turret_seat(slot, n));
    r.g.ride_shotgun_in(1, seats::Car::Jolt(slot), n).unwrap();
    for _ in 0..10 {
        r.g.step();
    }
    let seated = r.g.in_turret(1);
    let (at, heading, _) = r.pose();
    let left = Vec3::new(heading.cos(), 0.0, -heading.sin());
    let spot = at + left * 15.0;
    let z0 = r.g.zombies.len();
    let _ =
        r.g.spawn_zombie(spot.with_y(0.0), heading - std::f32::consts::FRAC_PI_2);
    for _ in 0..20 {
        r.g.step();
    }
    // the gunner looks at its chest (a world yaw as the page sends: 0 looks along -z)
    let eye = r.g.hand_eye(1).unwrap();
    let to = spot.with_y(1.2) - eye;
    r.g.players[1].input.yaw = (-to.x).atan2(-to.z);
    r.g.players[1].input.pitch = (to.y / to.with_y(0.0).length()).atan();
    for _ in 0..90 {
        r.g.step();
    }
    let turned = barrel(&r.g, 0);
    let (r0, s0) = (r.g.mounteds[0].rounds, r.g.mounteds[0].struck);
    r.g.players[1].input.fire = true;
    for _ in 0..(2.4 / DT) as usize {
        r.g.step();
    }
    r.g.players[1].input.fire = false;
    for _ in 0..60 {
        r.g.step();
    }
    let rounds = r.g.mounteds[0].rounds - r0;
    let struck = r.g.mounteds[0].struck - s0;
    let alive = on_pad(&r.g).contains(&z0) && r.g.zombie_alive(z0);
    (
        format!(
            "TURRET on the pickup: player 1 seated in it {seated}, nobody at the wheel; looking at a \
             zombie 15 m off its left the turret turned to {:.2} rad ({:.2} asked) and {:.2} up; held \
             2.4 s it fired {rounds} rounds, {struck} struck flesh; the zombie alive after: {alive}\n",
            turned[0],
            std::f32::consts::FRAC_PI_2,
            turned[1]
        ),
        seated,
        struck,
    )
}

/// Every measure (`--ignored --nocapture`).
#[test]
#[ignore]
fn mounted_measured() {
    let mut out = rate_measure();
    for d in [20.0, 50.0] {
        out += &at_range("sedan", "chaingun", d);
    }
    for d in [20.0, 50.0] {
        out += &at_range("pickup", "turret", d);
    }
    out += &turret_measure().0;
    println!("{out}");
}

/// D-163: the chain gun fires at its rate, aims where it is asked and overheats.
#[test]
fn the_chain_gun_fires_aims_and_overheats() {
    let line = rate_measure();
    println!("{line}");
    let mut r = rig("sedan", &["chaingun"]);
    hold(&mut r.g, 0, true, [0.0, 0.0], 1.5);
    let per = r.g.mounteds[0].rounds;
    assert!(per >= 15, "{per} rounds");
    hold(&mut r.g, 0, false, [0.5, 0.2], 1.5);
    let a = barrel(&r.g, 0);
    assert!(
        (a[0] - 0.5).abs() < 0.05 && (a[1] - 0.2).abs() < 0.05,
        "{a:?}"
    );
}

/// D-163: a passenger takes the turret's seat with nobody driving, and its rounds strike a zombie
/// they look at.
#[test]
fn a_passenger_works_the_turret() {
    let (line, seated, struck) = turret_measure();
    println!("{line}");
    assert!(seated && struck > 0, "{line}");
}

/// D-163, the owner: "zombies should only die when they are gibbed or head removed, just want to make
/// sure that still applies to chain gun", and "body shot to the zombie could knock it down, just
/// shouldn't kill it". A zombie standing 10 m off in the chain gun's line, a burst at its hips: what
/// struck, how low its pelvis went, what came off; it is still a zombie, its head on, and 4 s on still.
#[test]
fn body_hits_knock_a_zombie_down_but_do_not_kill_it() {
    let mut r = rig("sedan", &["chaingun"]);
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let left = Vec3::new(heading.cos(), 0.0, -heading.sin());
    let (muzzle, x) = {
        let m = &r.g.mounteds[0];
        let v = &r.g.vehs[m.car];
        let b = v
            .built
            .panels
            .iter()
            .find(|p| p.id == m.spec.pitch)
            .unwrap();
        let (cp, cr) = pose(&r.g.world, v.built.chassis).unwrap();
        let bp = pose(&r.g.world, b.body).unwrap().0;
        (bp, (cr.inverse() * (bp - cp)).x)
    };
    let spot = at + fwd * 10.0 + left * x;
    let z = r.g.zombies.len();
    r.g.spawn_zombie(spot.with_y(0.0), heading + std::f32::consts::PI)
        .unwrap();
    for _ in 0..30 {
        r.g.step();
    }
    let pelvis =
        |g: &Game| pose(&g.world, g.zombies[z].body.parts[h::PELVIS]).map_or(f32::NAN, |p| p.0.y);
    let stood = pelvis(&r.g);
    // its hips: the pitch from the muzzle to 0.9 m up there
    let pitch = ((0.9 - muzzle.y) / 10.0).atan();
    let spin = r.g.mounteds[0].spec.spin_up;
    let s0 = r.g.mounteds[0].struck;
    let mut lowest = stood;
    r.g.mounteds[0].forced = Some((true, [0.0, pitch]));
    for _ in 0..((spin + 0.5) / DT) as usize {
        r.g.step();
        lowest = lowest.min(pelvis(&r.g));
    }
    r.g.mounteds[0].forced = Some((false, [0.0, pitch]));
    let struck = r.g.mounteds[0].struck - s0;
    for _ in 0..(1.0 / DT) as usize {
        r.g.step();
        lowest = lowest.min(pelvis(&r.g));
    }
    let after = (
        r.g.zombie_alive(z),
        r.g.zombies[z].body.spec.parts[h::HEAD].cut,
    );
    for _ in 0..(4.0 / DT) as usize {
        r.g.step();
    }
    let later = r.g.zombie_alive(z);
    let cut: Vec<&str> = (0..h::PART_COUNT)
        .filter(|&p| r.g.zombies[z].body.spec.parts[p].cut)
        .map(|p| h::PARTS[p].name)
        .collect();
    println!(
        "BODY HITS: {struck} rounds struck a zombie at its hips; its pelvis {stood:.2} m up standing, \
         {lowest:.2} m at its lowest; alive after {}, its head off {}; alive 4 s later {later}, \
         {:.2} m up; off it {cut:?}",
        after.0,
        after.1,
        pelvis(&r.g)
    );
    assert!(struck > 0, "nothing struck");
    assert!(after.0 && !after.1 && later, "a body hit killed it");
}

/// D-154's addition with D-163: the chain gun's and the turret's rounds strike a robot as a pistol's
/// do (`wounds::End::Robot`, `rounds_on_robots`): a robot set on its post 12 m before each gun, the
/// gun forced to aim at its torso and fire 1.5 s (its spin-up in it).
#[test]
fn the_mounted_guns_strike_a_robot_as_a_pistol_does() {
    let mut out = String::new();
    for (model, kit) in [("sedan", "chaingun"), ("pickup", "turret")] {
        let mut r = rig(model, &[kit]);
        let (at, heading, _) = r.pose();
        let ahead = Vec3::new(heading.sin(), 0.0, heading.cos());
        let spot = at + ahead * 12.0;
        let feet = spot.with_y(r.g.floor_at(spot.x, spot.z, 3.0));
        // (facing the gun)
        let i = r.g.window_robot(feet, heading + std::f32::consts::PI);
        let (eye, rot) = r.g.robot_frame(i).unwrap();
        let torso = eye + rot * crate::robot::TORSO[0];
        let m = &r.g.mounteds[0];
        let v = &r.g.vehs[m.car];
        let pitch = v
            .built
            .panels
            .iter()
            .find(|p| p.id == m.spec.pitch)
            .unwrap()
            .body;
        let (muzzle, _) = pose(&r.g.world, pitch).unwrap();
        let (_, cr) = pose(&r.g.world, v.built.chassis).unwrap();
        let d = cr.inverse() * (torso - muzzle).normalize();
        let aim = [d.x.atan2(d.z), d.y.clamp(-1.0, 1.0).asin()];
        hold(&mut r.g, 0, false, aim, 1.5);
        r.g.events.clear();
        let r0 = r.g.mounteds[0].rounds;
        let mut hits = 0;
        r.g.mounteds[0].forced = Some((true, aim));
        for _ in 0..(1.5 / DT) as usize {
            r.g.step();
            hits += r.g.events.iter().filter(|e| e["k"] == "robot_hit").count();
            r.g.events.clear();
        }
        r.g.mounteds[0].forced = Some((false, aim));
        let rounds = r.g.mounteds[0].rounds - r0;
        let hurt = r.g.robots.list[i].hurt;
        out += &format!(
            "{kit} on the {model}: {rounds} rounds in 1.5 s at a robot 12 m off, {hits} struck it, its hurt {hurt:.2}; "
        );
        assert!(hits >= 1, "{kit}: no round struck the robot");
        assert!(hurt > 0.0);
    }
    println!("MOUNTED AT A ROBOT: {out}");
}
