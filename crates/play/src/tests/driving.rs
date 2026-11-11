//! Driving feel from the owner's playtest (D-85): the motorbike's rider's feet at a standstill,
//! how soon it answers its steering, a gear changed only off the gas, and the v4 jeep's needle
//! after a crash.

use super::*;

/// A game with player 0 on the motorbike, stood up at rest on a floor of its own (400 m
/// square, the town's friction), facing +z; its slot.
fn on_the_bike() -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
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
    (g, slot)
}

/// The bike's speed along the ground (m/s), its lean and lean rate (rad, rad/s; right
/// positive), its yaw rate (rad/s, left positive) and its heading (rad).
fn bike_state(g: &Game, slot: usize) -> (f32, f32, f32, f32, f32) {
    let c = g.vehs[slot].built.chassis;
    let b = g.world.body(c).unwrap();
    let v = Vec3::from(b.linear_velocity()).with_y(0.0).length();
    let yaw = Vec3::from(b.angular_velocity()).y;
    let (lean, rate) = g.vehs[slot].built.lean(&g.world);
    let (_, r) = pose(&g.world, c).unwrap();
    let f = r * Vec3::Z;
    (v, lean, rate, yaw, f.x.atan2(f.z))
}

/// One tick on the bike with W (`f`, 0 or 1) and the steering keys (`s`): a paddle up off the
/// gas at its own shift-up revs, as a rider shifts (D-85: never on the gas).
fn bike_tick(g: &mut Game, slot: usize, f: f32, s: f32) {
    let rpm = match g.vehs[slot].built.vehicle {
        Ride::Bike(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
        Ride::Tracked(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
        Ride::Car(_) => 0.0,
    };
    let v = &g.vehs[slot];
    let shift = rpm > v.file.engine.shift[0]
        && v.gear == v.want
        && (v.gear as usize) < v.file.gearbox.ratios.len();
    let p = &mut g.players[0];
    p.input.s = s;
    p.input.f = if shift { 0.0 } else { f };
    if shift {
        p.input.ups += 1;
    }
    g.step();
}

/// Got on at rest, no keys, for `secs`, given at 0.5 s a sideways push of `nudge` N·s at the
/// rider's shoulder (a metre over its frame: a kerb, a bump, a hand) and held `s` on the
/// steering throughout (the mouse's, off its middle): the seconds until it had fallen
/// (leaned past `FALLEN_LEAN`), and its lean (degrees) at 1, 2, 5 and the end.
fn stood(secs: f32, nudge: f32, s: f32) -> (Option<f32>, Vec<f32>) {
    let (mut g, slot) = on_the_bike();
    let (mut fell, mut leans) = (None, Vec::new());
    for t in 1..=(secs / DT) as u32 {
        if t == 30 && nudge != 0.0 {
            let c = g.vehs[slot].built.chassis;
            let (p, r) = pose(&g.world, c).unwrap();
            let mut b = g.world.body_mut(c).unwrap();
            let _ =
                b.add_impulse_at_point((r * Vec3::NEG_X * nudge).into(), v3(p + r * Vec3::Y * 1.0));
        }
        bike_tick(&mut g, slot, 0.0, s);
        let lean = bike_state(&g, slot).1;
        if fell.is_none() && lean.abs() > FALLEN_LEAN {
            fell = Some(t as f32 * DT);
        }
        if [60, 120, 300, (secs / DT) as u32].contains(&t) {
            leans.push((lean.to_degrees() * 10.0).round() / 10.0);
        }
    }
    (fell, leans)
}

/// Held at `kmh` (W on under it, off over it), then D held from t = 0 for `secs`, or tapped
/// for `tap` s: every tick's (t, lean deg, yaw rate deg/s toward the turn, heading turned deg).
fn steer_from(kmh: f32, secs: f32, tap: f32) -> Vec<(f32, f32, f32, f32)> {
    let (mut g, slot) = on_the_bike();
    let target = kmh / 3.6;
    for _ in 0..(40.0 / DT) as u32 {
        let v = bike_state(&g, slot).0;
        if v >= target {
            break;
        }
        bike_tick(&mut g, slot, 1.0, 0.0);
    }
    // settle at the speed, straight, 2 s
    for _ in 0..(2.0 / DT) as u32 {
        let v = bike_state(&g, slot).0;
        bike_tick(&mut g, slot, if v < target { 1.0 } else { 0.0 }, 0.0);
    }
    let h0 = bike_state(&g, slot).4;
    let mut out = Vec::new();
    for i in 0..(secs / DT) as u32 {
        let t = i as f32 * DT;
        let v = bike_state(&g, slot).0;
        let s = if tap > 0.0 && t >= tap { 0.0 } else { 1.0 };
        bike_tick(&mut g, slot, if v < target { 1.0 } else { 0.0 }, s);
        let (_, lean, _, yaw, h) = bike_state(&g, slot);
        let mut d = h - h0;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        // (D is a turn to the right: lean positive, yaw rate and heading negative)
        out.push((
            t + DT,
            lean.to_degrees(),
            -yaw.to_degrees(),
            -d.to_degrees(),
        ));
    }
    out
}

/// How soon the bike answers D held at `kmh`: seconds to lean 5° and 20°, to turn at 10 and
/// 30 deg/s, its lean and yaw rate at 0.5 s and 1 s, the most it leaned the wrong way (the
/// counter-steer's), and for a 0.25 s tap the heading it had turned 2 s on.
fn steer_delays(kmh: f32) -> String {
    let run = steer_from(kmh, 3.0, 0.0);
    let first = |f: &dyn Fn(&(f32, f32, f32, f32)) -> bool| {
        run.iter()
            .find(|x| f(x))
            .map_or("none".to_string(), |x| format!("{:.2}", x.0))
    };
    let at = |t: f32| {
        run.iter()
            .find(|x| x.0 >= t - 1e-4)
            .map_or((f32::NAN, f32::NAN), |x| (x.1, x.2))
    };
    let wrong = run.iter().map(|x| x.1).fold(0.0f32, f32::min);
    let tap = steer_from(kmh, 2.0, 0.25);
    let turned = tap.last().map_or(f32::NAN, |x| x.3);
    let (l5, y5) = at(0.5);
    let (l1, y1) = at(1.0);
    format!(
        "{kmh} km/h: lean 5° at {} s, 20° at {} s; turning 10 deg/s at {} s, 30 at {} s; at 0.5 s lean {l5:.1}° yaw {y5:.1} deg/s, at 1 s {l1:.1}° {y1:.1} deg/s; leaned the wrong way {:.1}°; a 0.25 s tap turned it {turned:.1}° by 2 s",
        first(&|x| x.1 >= 5.0),
        first(&|x| x.1 >= 20.0),
        first(&|x| x.2 >= 10.0),
        first(&|x| x.2 >= 30.0),
        -wrong
    )
}

#[test]
#[ignore = "a measure: cargo test --release -p play bike_feel -- --ignored --nocapture"]
fn bike_feel() {
    for (nudge, s) in [(0.0, 0.0), (10.0, 0.0), (30.0, 0.0), (0.0, 0.3)] {
        let (fell, leans) = stood(10.0, nudge, s);
        println!(
            "BIKE stood 10 s, pushed {nudge} N·s, steering {s}: fell at {fell:?} s; lean at 1, 2, 5, 10 s {leans:?}"
        );
    }
    for kmh in [30.0, 60.0, 100.0] {
        println!("BIKE steer {}", steer_delays(kmh));
    }
}

/// A beam car's engine (`jeep4`) after its driven wheels lose the road: on its roof, W held
/// 3 s then let go 5 s, and (`torn`) one driven wheel's hub torn off its axle, W held 3 s on the
/// ground then let go. Its needle each half second.
fn jeep4_needle(torn: bool) -> Vec<(f32, f32, f32)> {
    let mut r = fishtail::Rig::new("jeep4");
    let car = r.beam_index().expect("a beam car");
    if torn {
        let b = &mut r.g.beams[car].body;
        let i = b
            .wheels
            .iter()
            .position(|w| w.driven)
            .expect("a driven wheel");
        let (a, o) = (b.wheels[i].inner, b.wheels[i].outer);
        for beam in b.beams.iter_mut() {
            if beam.a == a || beam.b == a || beam.a == o || beam.b == o {
                beam.broken = true;
            }
        }
    } else {
        // over onto its roof, 0.5 m up
        let b = &mut r.g.beams[car].body;
        let (c, rot) = b.frame();
        let turn = Quat::from_axis_angle(rot * Vec3::Z, std::f32::consts::PI);
        for n in b.nodes.iter_mut() {
            n.x = c + turn * (n.x - c) + Vec3::Y * 1.2;
            n.v = Vec3::ZERO;
        }
    }
    // (into first, off the gas)
    r.g.players[0].input.f = 0.0;
    while r.g.beams[car].body.gear < 1 {
        r.g.players[0].input.ups += 1;
        r.g.step();
    }
    let mut out = Vec::new();
    for i in 1..=(8.0 / DT) as u32 {
        let f = if i as f32 * DT <= 3.0 { 1.0 } else { 0.0 };
        r.g.players[0].input.f = f;
        r.g.players[0].input.s = 0.0;
        r.g.step();
        if i % 30 == 0 {
            let (kmh, rpm, gear, _) = r.g.beam_dials(car);
            out.push((i as f32 * DT, rpm.round(), (kmh * 10.0).round() / 10.0));
            let _ = gear;
        }
    }
    out
}

#[test]
#[ignore = "a measure: cargo test --release -p play jeep4_needle_after -- --ignored --nocapture"]
fn jeep4_needle_after() {
    for torn in [false, true] {
        println!(
            "JEEP4 {}: (s, rpm, km/h) {:?}",
            if torn {
                "a driven wheel torn off"
            } else {
                "on its roof"
            },
            jeep4_needle(torn)
        );
    }
}

/// A Jolt car `model` (the sedan) over onto its roof 1.2 m up, in first with player 0 in it,
/// W held 3 s then let go 5 s: its needle each half second (s, rpm, km/h).
fn car_needle_on_its_roof(model: &'static str) -> Vec<(f32, f32, f32)> {
    let r = fishtail::Rig::new(model);
    let mut g = r.g;
    let slot = match g.players[0].mode {
        Mode::Drive { veh } => veh,
        _ => panic!("not driving"),
    };
    // (into first, off the gas)
    g.players[0].input.f = 0.0;
    while g.vehs[slot].gear < 1 {
        g.players[0].input.ups += 1;
        g.step();
    }
    let v = &g.vehs[slot];
    let (c, rot) = pose(&g.world, v.built.chassis).unwrap();
    let turn = Quat::from_axis_angle(rot * Vec3::Z, std::f32::consts::PI);
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        let Some((p, q)) = pose(&g.world, b) else {
            continue;
        };
        let mut body = g.world.body_mut(b).unwrap();
        let _ = body.set_position(
            v3(c + turn * (p - c) + Vec3::Y * 1.2),
            oxijolt::Activation::Activate,
        );
        let _ = body.set_rotation((turn * q).into(), oxijolt::Activation::Activate);
        let _ = body.set_linear_velocity(Vec3::ZERO.into());
        let _ = body.set_angular_velocity(Vec3::ZERO.into());
    }
    let mut out = Vec::new();
    for i in 1..=(8.0 / DT) as u32 {
        g.players[0].input.f = if i as f32 * DT <= 3.0 { 1.0 } else { 0.0 };
        g.step();
        if i % 30 == 0 {
            let (speed, rpm) = speed_and_rpm(&g, slot);
            out.push((i as f32 * DT, rpm.round(), (speed * 36.0).round() / 10.0));
        }
    }
    out
}

#[test]
#[ignore = "a measure: cargo test --release -p play car_needle_after -- --ignored --nocapture"]
fn car_needle_after() {
    println!(
        "SEDAN on its roof: (s, rpm, km/h) {:?}",
        car_needle_on_its_roof("sedan")
    );
}

/// From a standstill, W held: the speed (km/h) where its feet came up (`feet_down` reached 0),
/// the most it leaned (degrees) in the first 4 s, and whether it fell.
fn pull_away() -> (f32, f32, bool) {
    let (mut g, slot) = on_the_bike();
    let (mut up, mut most, mut fell) = (f32::NAN, 0.0f32, false);
    for _ in 0..(4.0 / DT) as u32 {
        bike_tick(&mut g, slot, 1.0, 0.0);
        let (v, lean, ..) = bike_state(&g, slot);
        if up.is_nan() && gmat::vehicle::feet_down(v) == 0.0 {
            up = v * 3.6;
        }
        most = most.max(lean.abs().to_degrees());
        fell |= lean.abs() > FALLEN_LEAN;
    }
    (up, most, fell)
}

#[test]
fn the_riders_feet_hold_the_bike_up() {
    // the owner: "when you first get on, your feet should keep it up right instead of instant
    // tipping". Got on at rest and pushed at the shoulder, or steered with the mouse off its
    // middle, it stays up; pulling away its feet come up at a walk, and it does not fall.
    for (nudge, s) in [(10.0, 0.0), (30.0, 0.0), (0.0, 0.3)] {
        let (fell, leans) = stood(10.0, nudge, s);
        println!("BIKE stood, pushed {nudge} N·s, steering {s}: fell {fell:?}, leans {leans:?}");
        assert!(fell.is_none(), "it stood: pushed {nudge}, steering {s}");
        assert!(
            leans.iter().all(|l| l.abs() < 10.0),
            "it stood near upright: {leans:?}"
        );
    }
    let (up, most, fell) = pull_away();
    println!("BIKE pulling away: its feet up at {up:.1} km/h, most lean {most:.1}°, fell {fell}");
    assert!(!fell, "it rode away");
    assert!(up > 3.0 && up < 10.0, "its feet came up at {up} km/h");
}

#[test]
fn a_gear_changes_only_off_the_gas() {
    // the owner: "you need to be off the gas at least to change gears, or you get a crunch
    // sound and no gear change. rpm doesn't have to be low, but at least off of the W key"
    // (D-85), and "the gear crunch i can't hear, and it should have a bigger effect, maybe drop
    // into neutral, if you miss gears?" (D-93). In each car with a gearbox by hand, the Jolt
    // cars, a beam car and the motorbike: a paddle up with W held grinds and drops it into
    // neutral, where it stays with W held, a second paddle on the gas grinding again; let go of
    // W, a paddle up puts it in the gear above the one it fell out of.
    for model in ["sedan", "jeep4", "motorbike"] {
        let mut r = fishtail::Rig::new(model);
        let gear = |r: &fishtail::Rig| r.gear();
        let count = |r: &fishtail::Rig, k: &str| r.g.events.iter().filter(|e| e["k"] == k).count();
        // (in first, rolling)
        for _ in 0..60 {
            r.g.players[0].input.f = 1.0;
            r.g.step();
        }
        let first = gear(&r);
        r.g.events.clear();
        r.g.players[0].input.f = 1.0;
        r.g.players[0].input.ups += 1;
        r.g.step();
        let held = gear(&r);
        let (grinds, shifts) = (count(&r, "grind"), count(&r, "shift"));
        // (W still held half a second, then a paddle up on the gas again)
        for _ in 0..30 {
            r.g.step();
        }
        let still = gear(&r);
        r.g.events.clear();
        r.g.players[0].input.ups += 1;
        r.g.step();
        let again = (gear(&r), count(&r, "grind"));
        r.g.events.clear();
        r.g.players[0].input.f = 0.0;
        r.g.players[0].input.ups += 1;
        r.g.step();
        let off = gear(&r);
        let shifts_off = count(&r, "shift");
        println!(
            "SHIFT {model}: in {first}; up on the gas: {held} ({grinds} grind, {shifts} shift); W held 0.5 s: {still}; up on the gas again: {} ({} grind); up off it: {off} ({shifts_off} shift)",
            again.0, again.1
        );
        assert_eq!(held, 0, "{model}: a missed gear drops it into neutral");
        assert_eq!((grinds, shifts), (1, 0), "{model}: a grind, not a shift");
        assert_eq!(still, 0, "{model}: it stays in neutral on the gas");
        assert_eq!(again, (0, 1), "{model}: on the gas again, it grinds again");
        assert_eq!(
            off,
            first + 1,
            "{model}: off the gas, the gear above the one it fell out of"
        );
        assert_eq!(shifts_off, 1, "{model}: a shift");
    }
}

#[test]
fn a_spinning_engine_slows_off_the_gas() {
    // the owner: "when i damage the jeep4 sometimes the rpm gets pegged to max". On its roof
    // its driven wheels spun free under the gas, as an engine with no load revs; now its engine
    // cuts out there, tipped past 70° (D-96), the needle at nothing.
    // With a wheel torn loose, let go, its drag brings the wheels and the needle down, though
    // the car is not moving.
    let roof = jeep4_needle(false);
    let torn = jeep4_needle(true);
    let sedan = car_needle_on_its_roof("sedan");
    println!(
        "JEEP4 on its roof {roof:?}\nJEEP4 a wheel torn off {torn:?}\nSEDAN on its roof {sedan:?}"
    );
    assert!(
        roof.iter().all(|x| x.1 == 0.0),
        "jeep4 on its roof: the engine ran on: {roof:?}"
    );
    for (name, run, idle) in [("jeep4 torn", &torn, 750.0)] {
        let held = run
            .iter()
            .find(|x| (x.0 - 3.0).abs() < 0.01)
            .expect("at 3 s")
            .1;
        let after = run
            .iter()
            .find(|x| (x.0 - 5.0).abs() < 0.01)
            .expect("at 5 s")
            .1;
        assert!(
            after < 1.5 * idle && after < held,
            "{name}: the needle at {after} rpm 2 s off the gas (from {held})"
        );
    }
}

/// At `kmh`, D and A in turn, 0.5 s each, three times: the most it leaned (degrees) and
/// whether it fell.
fn slalom(kmh: f32) -> (f32, bool) {
    let (mut g, slot) = on_the_bike();
    let target = kmh / 3.6;
    for _ in 0..(40.0 / DT) as u32 {
        if bike_state(&g, slot).0 >= target {
            break;
        }
        bike_tick(&mut g, slot, 1.0, 0.0);
    }
    let (mut most, mut fell) = (0.0f32, false);
    for i in 0..(5.0 / DT) as u32 {
        let t = i as f32 * DT;
        let s = if t < 3.0 {
            if (t / 0.5) as u32 % 2 == 0 { 1.0 } else { -1.0 }
        } else {
            0.0
        };
        let v = bike_state(&g, slot).0;
        bike_tick(&mut g, slot, if v < target { 1.0 } else { 0.0 }, s);
        let lean = bike_state(&g, slot).1;
        most = most.max(lean.abs().to_degrees());
        fell |= lean.abs() > FALLEN_LEAN;
    }
    (most, fell)
}

#[test]
fn the_bike_answers_its_steering() {
    // the owner: "i also feel like the steering adjustment is too delayed? i want it to feel
    // real". D held at 30, 60 and 100 km/h: it leans 5° within 0.35 s and 20° within 0.6 s
    // (D-27's took 0.50 to 0.55 s and 1.00 to 1.12 s); a 0.25 s tap turns it; quick turns
    // left and right at 60 and 100 km/h do not put it down.
    for kmh in [30.0, 60.0, 100.0] {
        let run = steer_from(kmh, 1.5, 0.0);
        let at = |deg: f32| {
            run.iter()
                .find(|x| x.1 >= deg)
                .map_or(f32::INFINITY, |x| x.0)
        };
        let tap = steer_from(kmh, 2.0, 0.25).last().map_or(0.0, |x| x.3);
        println!(
            "BIKE at {kmh} km/h: 5° at {:.2} s, 20° at {:.2} s; a 0.25 s tap turned it {tap:.1}°",
            at(5.0),
            at(20.0)
        );
        assert!(
            at(5.0) <= 0.35 && at(20.0) <= 0.6,
            "{kmh} km/h: it leans soon"
        );
        assert!(tap > 1.5, "{kmh} km/h: a tap turns it ({tap:.1}°)");
    }
    for kmh in [60.0, 100.0] {
        let (most, fell) = slalom(kmh);
        println!("BIKE slalom at {kmh} km/h: most lean {most:.1}°, fell {fell}");
        assert!(!fell, "{kmh} km/h: left and right, it stays up");
    }
}
