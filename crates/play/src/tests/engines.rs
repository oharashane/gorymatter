//! Engines on and off (D-96), measured on a Jolt car (the sedan), a beam car (the v4 jeep), the
//! motorbike and the cyber truck, each alone on a floor of its own: getting in with E at the
//! door, the key, out by the door and by Q; the roll after Q in neutral; the dead engine's hold
//! in gear on a slope; and each thing that stalls it. The cyber truck has no neutral since D-167
//! (the owner, 2026-11-14: "i don't think electric cars should have neutral, just drive and
//! reverse"): left by Q rolling it rolls on in drive until it stops, then its motor holds it;
//! off on a slope it holds in drive and in reverse.

use super::*;
use crate::ignition::{CUT_TILT, Run};
use crate::seats::Car;

/// The four kinds of driven vehicle.
const FOUR: [&str; 4] = ["sedan", "jeep4", "motorbike", "cyber"];

/// A game with player 0 on foot and a fresh `model` alone on a floor of its own (the town's
/// friction) that slopes `deg` degrees down toward +z, the vehicle facing +z (its nose
/// downhill) `along` m from the floor's middle, parked as the lot leaves one: off, in first, its
/// hand brake on; settled 1.5 s. The floor is 3 km long when level, 300 m when not.
fn alone_on(model: &'static str, deg: f32, along: f32) -> (Game, Car) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    // (the motor's battery the largest the setting allows, as play's motor tests have it: these
    // measure the key, not the battery, D-74)
    g.settings_cmd(Some(settings::Change::Set(vec![(
        settings::K::Battery,
        50.0,
    )])));
    let half = if deg == 0.0 { 1500.0 } else { 150.0 };
    let q = Quat::from_rotation_x(deg.to_radians());
    let centre = Vec3::new(1000.0, -1.0, 0.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, half)).unwrap(),
            &BodySettings::new_static()
                .position(v3(centre))
                .rotation(q.into())
                .friction(0.9),
        )
        .unwrap();
    let at = centre + q * Vec3::new(0.0, 1.0, along);
    let car = if let Some(c) = g.beams.iter().position(|b| b.model == model) {
        g.reset_beam(c, at + Vec3::Y * 0.05, 0.0);
        Car::Beam(c)
    } else {
        let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, at + Vec3::Y * 0.1, 0.0, false, None)
            .unwrap();
        Car::Jolt(slot)
    };
    for _ in 0..90 {
        g.step();
    }
    (g, car)
}

fn alone(model: &'static str) -> (Game, Car) {
    alone_on(model, 0.0, -1400.0)
}

/// Its speed along its nose, m/s.
fn forward(g: &Game, car: Car) -> f32 {
    match car {
        Car::Jolt(slot) => {
            let c = g.vehs[slot].built.chassis;
            pose(&g.world, c)
                .zip(g.world.body(c).ok())
                .map_or(0.0, |((_, r), b)| {
                    Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
                })
        }
        Car::Beam(c) => g.beams[c].body.forward_speed(),
    }
}

fn at(g: &Game, car: Car) -> Vec3 {
    g.car_pose(car).map_or(Vec3::NAN, |p| p.0)
}

fn gear_of(g: &Game, car: Car) -> i32 {
    match car {
        Car::Jolt(slot) => g.vehs[slot].gear,
        Car::Beam(c) => g.beams[c].body.gear,
    }
}

/// Player 0 into it as the game has it: on foot beside its driver's door (its left, 1.8 m
/// from its middle), E looking at the door (D-115).
fn in_by_the_door(g: &mut Game, car: Car) {
    // (out of the last along a path walked to its end first, D-193)
    g.settle_transits();
    let (p, r) = g.car_pose(car).unwrap();
    let side = p + r * Vec3::new(1.8, 0.0, 0.0);
    let cid = g.players[0].character.expect("on foot");
    let y = g.floor_at(side.x, side.z, side.y + 1.5);
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(side.x, y + 0.05, side.z))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    for _ in 0..10 {
        g.step();
    }
    // (looking at its driver's door, D-115; a shut door opened by E, E again in, D-172)
    let door = g.door_at(car, None);
    g.look_at(0, door);
    crate::seats::tests::in_by_e(g, 0);
}

/// One tick with W (`f` 1, S -1) and, off the gas, a paddle up when the engine nears its
/// shift-up revs, until gear `upto`.
fn tick_up(g: &mut Game, car: Car, f: f32, upto: i32) {
    let (_, rpm, gear, _) = g.car_dials(car);
    let shift = match car {
        Car::Jolt(slot) => g.vehs[slot].file.engine.shift[0],
        Car::Beam(c) => g.beams[c].body.drive.shift[0],
    };
    let up = f > 0.0 && gear >= 1 && gear < upto && rpm > shift && gear_of(g, car) == gear;
    g.players[0].input.f = if up { 0.0 } else { f };
    if up {
        g.players[0].input.ups += 1;
    }
    g.step();
}

/// Up to `kmh` with W, shifting up to `upto`, then off the gas.
fn up_to(g: &mut Game, car: Car, kmh: f32, upto: i32) {
    for _ in 0..(40.0 / DT) as usize {
        if forward(g, car) * 3.6 >= kmh {
            break;
        }
        tick_up(g, car, 1.0, upto);
    }
    g.players[0].input.f = 0.0;
}

/// Paddles off the gas, one a tick, until gear `to`.
fn shift_to(g: &mut Game, car: Car, to: i32) {
    g.players[0].input.f = 0.0;
    for _ in 0..8 {
        let now = gear_of(g, car);
        if now == to {
            break;
        }
        if now < to {
            g.players[0].input.ups += 1;
        } else {
            g.players[0].input.downs += 1;
        }
        g.step();
    }
    // (reverse waits for a crawl: a few more ticks)
    for _ in 0..30 {
        if gear_of(g, car) == to {
            break;
        }
        g.step();
    }
}

/// The last thing the engine did that the server told (`why`, and a stall's cause).
fn last_engine(g: &Game) -> Option<(String, String)> {
    g.events.iter().rev().find(|e| e["k"] == "engine").map(|e| {
        (
            e["why"].as_str().unwrap_or("").to_string(),
            e["cause"].as_str().unwrap_or("").to_string(),
        )
    })
}

/// Turned `deg` about its own length and lifted `up` m (a Jolt car's chassis with its welded
/// panels and seat, a beam car's points), still.
fn roll_by(g: &mut Game, car: Car, deg: f32, up: f32) {
    let (_, r) = g.car_pose(car).unwrap();
    turn_by(
        g,
        car,
        Quat::from_axis_angle(r * Vec3::Z, deg.to_radians()),
        up,
    );
}

/// How far over the ground a car set down on its side or roof is let go at the least (m).
const CLEARANCE: f32 = 0.02;

/// A Jolt car any of whose bodies is in the ground lifted until its lowest is `gap` m over it,
/// still as it was set (D-202's addition); a beam car is left as it is.
fn clear_of_ground(g: &mut Game, car: Car, gap: f32) {
    let Car::Jolt(slot) = car else {
        return;
    };
    let v = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        )
        .chain(v.seat.as_ref().map(|s| s.body))
        .collect();
    let (c, _) = g.car_pose(car).unwrap();
    let ground = g.floor_at(c.x, c.z, c.y + 3.0);
    let lowest = bodies
        .iter()
        .filter_map(|&b| g.world.body(b).ok().and_then(|b| b.world_bounds()))
        .map(|(lo, _)| lo.y)
        .fold(f32::MAX, f32::min);
    let lift = ground + gap - lowest;
    println!(
        "TIP set down: its lowest {:.3} m over the ground, lifted {:.3}",
        lowest - ground,
        lift.max(0.0)
    );
    if lift <= 0.0 {
        return;
    }
    for b in bodies {
        if let Some((p, r)) = pose(&g.world, b)
            && let Ok(mut body) = g.world.body_mut(b)
        {
            let _ = body.set_position_and_rotation(
                v3(p + Vec3::Y * lift),
                r.into(),
                oxijolt::Activation::Activate,
            );
        }
    }
}

/// Back on its wheels: turned so its up is the world's, lifted `up` m, still.
fn right(g: &mut Game, car: Car, up: f32) {
    let (_, r) = g.car_pose(car).unwrap();
    turn_by(g, car, Quat::from_rotation_arc(r * Vec3::Y, Vec3::Y), up);
}

/// Turned by `q` about its middle and lifted `up` m, still.
fn turn_by(g: &mut Game, car: Car, q: Quat, up: f32) {
    let (c, _) = g.car_pose(car).unwrap();
    match car {
        Car::Beam(b) => {
            for n in g.beams[b].body.nodes.iter_mut() {
                n.x = c + Vec3::Y * up + q * (n.x - c);
                n.v = Vec3::ZERO;
            }
        }
        Car::Jolt(slot) => {
            let v = &g.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(
                    v.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .chain(v.seat.as_ref().map(|s| s.body))
                .collect();
            for b in bodies {
                if let Some((p, rb)) = pose(&g.world, b)
                    && let Ok(mut body) = g.world.body_mut(b)
                {
                    let _ = body.set_position_and_rotation(
                        v3(c + Vec3::Y * up + q * (p - c)),
                        (q * rb).into(),
                        oxijolt::Activation::Activate,
                    );
                    let _ = body.set_linear_velocity(oxijolt::Vec3::ZERO);
                    let _ = body.set_angular_velocity(oxijolt::Vec3::ZERO);
                }
            }
        }
    }
}

/// Getting in, the key and out, for one vehicle.
struct Keyed {
    in_mode: bool,
    gear_in: i32,
    off_as_in: bool,
    w_off_moved: f32,
    caught: Option<f32>,
    idle_rpm: f32,
    kmh_2s: f32,
    off_rpm: f32,
    restarted: bool,
    out_side: Option<f32>,
}

fn keyed(model: &'static str) -> Keyed {
    let (mut g, car) = alone(model);
    in_by_the_door(&mut g, car);
    let in_mode = g.aboard(0) == Some(car);
    let gear_in = gear_of(&g, car);
    let off_as_in = g.ign(car).run == Run::Off;
    // (settled: a bike got on is stood up where it lay, and drops onto its wheels)
    for _ in 0..60 {
        g.step();
    }
    // W with it off: nothing
    let start = at(&g, car);
    g.players[0].input.f = 1.0;
    for _ in 0..60 {
        g.step();
    }
    g.players[0].input.f = 0.0;
    let w_off_moved = at(&g, car).distance(start);
    // E: the starter, then it runs
    g.key_press(0);
    let mut caught = None;
    for t in 1..120 {
        if g.ign(car).running() {
            caught = Some(t as f32 * DT);
            break;
        }
        g.step();
    }
    for _ in 0..30 {
        g.step();
    }
    let idle_rpm = g.car_dials(car).1;
    g.players[0].input.f = 1.0;
    for _ in 0..120 {
        g.step();
    }
    let kmh_2s = forward(&g, car) * 3.6;
    g.players[0].input.f = -1.0;
    for _ in 0..240 {
        g.step();
        if forward(&g, car).abs() < 0.2 {
            break;
        }
    }
    g.players[0].input.f = 0.0;
    // E: off, the needle at nothing
    g.key_press(0);
    g.step();
    let off_rpm = g.car_dials(car).1;
    // E looking ahead: it starts again; E: off
    g.key_press(0);
    let restarted = matches!(g.ign(car).run, Run::Cranking { catches: true, .. });
    for _ in 0..45 {
        g.step();
    }
    let restarted = restarted && g.ign(car).running();
    g.key_press(0);
    // E looking at the door: out
    g.players[0].input.look = [1.2, 0.0];
    g.key_press(0);
    g.players[0].input.look = [0.0, 0.0];
    let out_side = (g.players[0].mode == Mode::Walk).then(|| {
        let (p, r) = g.car_pose(car).unwrap();
        let feet = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .unwrap();
        (r.inverse() * (feet - p)).x
    });
    Keyed {
        in_mode,
        gear_in,
        off_as_in,
        w_off_moved,
        caught,
        idle_rpm,
        kmh_2s,
        off_rpm,
        restarted,
        out_side,
    }
}

/// E at the door gets you in with the engine as it was (a parked one off, in first); W does
/// nothing until E starts it; E stops it, the needle at nothing; E looking ahead starts it
/// again; off, E looking at your door gets you out on that side.
#[test]
fn the_key_starts_and_stops_and_the_door_lets_you_out() {
    for model in FOUR {
        let k = keyed(model);
        println!(
            "KEY {model}: in by E {} (gear {}, off {}); W with it off moved it {:.3} m; E: running after {:?} s, idling at {:.0} rpm; 2 s of W {:.1} km/h; E: the needle {:.0} rpm; E looking ahead started it again {}; E looking at the door: out at {:?} m across (its left +)",
            k.in_mode,
            k.gear_in,
            k.off_as_in,
            k.w_off_moved,
            k.caught,
            k.idle_rpm,
            k.kmh_2s,
            k.off_rpm,
            k.restarted,
            k.out_side
        );
        assert!(
            k.in_mode && k.gear_in == 1 && k.off_as_in,
            "{model}: in, in first, off"
        );
        assert!(
            k.w_off_moved < 0.05,
            "{model}: W moved it with the engine off"
        );
        assert!(
            k.caught.is_some_and(|t| t < 1.0),
            "{model}: it did not start"
        );
        assert!(k.kmh_2s > 10.0, "{model}: it did not drive");
        assert_eq!(k.off_rpm, 0.0, "{model}: the needle stayed up");
        assert!(
            k.restarted,
            "{model}: E looking ahead did not start it again"
        );
        assert!(
            k.out_side.is_some_and(|x| x > 0.5),
            "{model}: not out by its door"
        );
    }
}

/// Q out at speed in neutral: the vehicle rolls on with its engine running (the motorbike,
/// riderless, falls). The distance and time it rolls on from 40 km/h; and, for the sedan, what
/// nobody pressing anything does in gear (third from 50 km/h, first from 15). The cyber truck
/// has no neutral (D-167): left by Q in drive, its motor running, it rolls on as the others do
/// out of gear (the owner: "ditching a car with q should leave it in drive, and so should keep
/// driving (although no further gas push)"), in drive all the way, and once it has stopped its
/// motor holds it.
#[test]
fn q_out_in_neutral_rolls_on() {
    for model in FOUR {
        let (mut g, car) = alone(model);
        match car {
            Car::Jolt(s) => g.enter_running(0, s).unwrap(),
            Car::Beam(c) => g.enter_beam_running(0, c),
        }
        up_to(&mut g, car, 40.0, 3);
        if model != "cyber" {
            shift_to(&mut g, car, 0);
        }
        let kmh = forward(&g, car) * 3.6;
        g.players[0].input.quits += 1;
        g.step();
        // (out of a car at speed by Q you tumble out as fast as it went, D-171's bail: thrown, and
        // up again once you come to rest; off the bike and out of a beam car, on your feet)
        let thrown = matches!(g.players[0].mode, Mode::Thrown { .. });
        let out = (g.players[0].mode == Mode::Walk || thrown) && g.ign(car).running();
        let from = at(&g, car);
        let (mut at10, mut at30, mut slow) = (0.0, 0.0, None);
        let mut gears = std::collections::BTreeSet::new();
        for t in 1..=(120.0 / DT) as usize {
            g.step();
            gears.insert(gear_of(&g, car));
            let v = forward(&g, car).abs() * 3.6;
            if t == 600 {
                at10 = (at(&g, car) - from).with_y(0.0).length();
            }
            if t == 1800 {
                at30 = (at(&g, car) - from).with_y(0.0).length();
            }
            if v < 1.0 && t > 60 {
                slow = Some((t as f32 * DT, (at(&g, car) - from).with_y(0.0).length()));
                break;
            }
        }
        let rolled = (at(&g, car) - from).with_y(0.0).length();
        let up = g.players[0].mode == Mode::Walk;
        println!(
            "Q {model}: out at {kmh:.1} km/h in {}, its engine running {out} (its driver thrown {thrown}, on foot at the end {up}); rolled {at10:.1} m in 10 s, {at30:.1} m in 30 s; under 1 km/h {slow:?} (s, m); {rolled:.1} m at the end, {:.1} km/h, its engine {:?}, gears {gears:?}",
            if model == "cyber" { "drive" } else { "neutral" },
            forward(&g, car) * 3.6,
            g.ign(car).run
        );
        assert!(out, "{model}: Q did not leave it running");
        assert!(up, "{model}: its driver not up again");
        assert!(rolled > 10.0, "{model}: it did not roll on");
        if model == "cyber" {
            // (in drive all the way; stopped, its motor holds it there)
            assert!(gears.iter().all(|&n| n == 1), "{model}: in {gears:?}");
            assert!(slow.is_some(), "{model}: it never stopped");
            let rest = at(&g, car);
            for _ in 0..(10.0 / DT) as usize {
                g.step();
            }
            let crept = (at(&g, car) - rest).with_y(0.0).length();
            println!(
                "Q {model}: stopped, 10 s more: {crept:.3} m, gear {}, its motor {:?}",
                gear_of(&g, car),
                g.ign(car).run
            );
            assert!(crept < 0.3, "{model}: stopped, it went {crept} m more");
            assert!(g.ign(car).running() && gear_of(&g, car) == 1);
        }
    }
    // nobody pressing anything in gear (the sedan)
    for (gear, kmh) in [(3, 50.0), (1, 15.0)] {
        let (mut g, car) = alone("sedan");
        let Car::Jolt(slot) = car else { unreachable!() };
        g.enter_running(0, slot).unwrap();
        up_to(&mut g, car, kmh, gear);
        shift_to(&mut g, car, gear);
        let was = forward(&g, car) * 3.6;
        g.players[0].input.quits += 1;
        g.step();
        let mut speeds = Vec::new();
        for t in 1..=(15.0 / DT) as usize {
            g.step();
            if t % 300 == 0 {
                speeds.push((forward(&g, car) * 36.0).round() / 10.0);
            }
        }
        println!(
            "Q sedan in gear {gear} from {was:.1} km/h, nobody pressing anything: km/h every 5 s {speeds:?}, the revs {:.0}, its engine {:?}",
            g.car_dials(car).1,
            g.ign(car).run
        );
        assert!(g.ign(car).running(), "it stalled with nobody in it");
    }
}

/// Off in gear it holds on a slope, as a stalled manual does; off in neutral it rolls. On a
/// 10° slope, nose downhill, for 5 s after getting in: how far it went in first, in third and
/// in neutral; and, beside them, parked as the town leaves it (its hand brake on, a beam car's
/// brakes too), nobody in it. The cyber truck has no neutral (D-167): in drive and in reverse,
/// and both hold.
#[test]
fn off_in_gear_it_holds_on_a_slope() {
    for model in FOUR {
        let mut row = Vec::new();
        let gears: &[i32] = if model == "cyber" {
            &[1, -1]
        } else {
            &[1, 3, 0]
        };
        for &gear in gears.iter().chain(&[9]) {
            let (mut g, car) = alone_on(model, 10.0, 0.0);
            // (9: parked, nobody in it)
            if gear != 9 {
                match car {
                    Car::Jolt(s) => g.enter_vehicle(0, s).unwrap(),
                    Car::Beam(c) => g.enter_beam(0, c),
                }
                shift_to(&mut g, car, gear);
            }
            let from = at(&g, car);
            for _ in 0..300 {
                g.step();
            }
            let went = at(&g, car).distance(from);
            assert_eq!(g.ign(car).run, Run::Off);
            // (the gear it is in, where one was asked for)
            let gear = if gear == 9 { 9 } else { gear_of(&g, car) };
            row.push((gear, (went * 1000.0).round() / 1000.0));
        }
        println!("HOLD {model} on 10°, off, 5 s (gear, m; 9 parked): {row:?}");
        let first = row[0].1;
        let parked = row[row.len() - 1].1;
        assert!(
            first < 0.3_f32.max(1.5 * parked),
            "{model}: off in first it did not hold ({first} m; parked {parked} m)"
        );
        if model == "cyber" {
            // (no neutral to roll in, D-167: reverse holds as drive does)
            assert_eq!((row[0].0, row[1].0), (1, -1), "{model}: its gears {row:?}");
            let reverse = row[1].1;
            assert!(
                reverse < 0.3_f32.max(1.5 * parked),
                "{model}: off in reverse it did not hold ({reverse} m; parked {parked} m)"
            );
            continue;
        }
        let neutral = row[row.len() - 2].1;
        assert!(
            neutral > 3.0,
            "{model}: off in neutral it did not roll ({neutral} m)"
        );
    }
}

/// A running electric left by Q on a 10° slope (D-167), nose downhill: standing, it stays (its
/// motor holds it); rolling downhill at about 15 km/h in drive, it rolls on down, faster; backing
/// uphill in reverse at about 8 km/h, it rolls on up until the slope stops it, and its motor
/// holds it there: it does not roll back down.
#[test]
fn a_running_electric_left_on_a_slope() {
    // standing
    let (mut g, car) = alone_on("cyber", 10.0, 0.0);
    let Car::Jolt(slot) = car else { unreachable!() };
    g.enter_running(0, slot).unwrap();
    for _ in 0..60 {
        g.step();
    }
    g.players[0].input.quits += 1;
    g.step();
    let from = at(&g, car);
    for _ in 0..300 {
        g.step();
    }
    let stood = at(&g, car).distance(from);
    let stood_running = g.ign(car).running();
    drop(g);
    // rolling downhill in drive
    let (mut g, car) = alone_on("cyber", 10.0, -100.0);
    let Car::Jolt(slot) = car else { unreachable!() };
    g.enter_running(0, slot).unwrap();
    g.players[0].input.f = 0.3;
    for _ in 0..600 {
        if forward(&g, car) * 3.6 >= 15.0 {
            break;
        }
        g.step();
    }
    g.players[0].input.f = 0.0;
    let down_at = forward(&g, car) * 3.6;
    g.players[0].input.quits += 1;
    g.step();
    let from = at(&g, car);
    for _ in 0..300 {
        g.step();
    }
    let (down, down_after) = (at(&g, car).distance(from), forward(&g, car) * 3.6);
    let down_gear = gear_of(&g, car);
    drop(g);
    // backing uphill in reverse
    let (mut g, car) = alone_on("cyber", 10.0, 100.0);
    let Car::Jolt(slot) = car else { unreachable!() };
    g.enter_running(0, slot).unwrap();
    shift_to(&mut g, car, -1);
    g.players[0].input.f = 1.0;
    for _ in 0..600 {
        if forward(&g, car) * 3.6 <= -8.0 {
            break;
        }
        g.step();
    }
    g.players[0].input.f = 0.0;
    let up_at = forward(&g, car) * 3.6;
    g.players[0].input.quits += 1;
    g.step();
    let from = at(&g, car);
    let mut stopped = None;
    for t in 1..=600 {
        g.step();
        if stopped.is_none() && forward(&g, car).abs() < 0.3 {
            stopped = Some((t as f32 * DT, at(&g, car).distance(from)));
        }
    }
    let up = at(&g, car).distance(from);
    let back = stopped.map_or(f32::NAN, |(_, d)| (up - d).abs());
    println!(
        "SLOPE cyber on 10°, running, left by Q: standing, {stood:.3} m in 5 s (running {stood_running}); rolling down in drive at {down_at:.1} km/h, {down:.1} m in 5 s and then {down_after:.1} km/h, gear {down_gear}; backing up in reverse at {up_at:.1} km/h, stopped {stopped:?} (s, m up), 10 s after it was left {up:.2} m up ({back:.3} m from where it stopped), gear {}, running {}",
        gear_of(&g, car),
        g.ign(car).running()
    );
    assert!(stood < 0.3 && stood_running, "standing it went {stood} m");
    assert!(
        down_gear == 1 && down_after > down_at && down > down_at / 3.6 * 5.0,
        "it did not roll on down: {down} m, {down_after} km/h"
    );
    assert!(stopped.is_some(), "backing up, it never stopped");
    assert!(back < 0.3, "it rolled {back} m back down");
    assert!(g.ign(car).running() && gear_of(&g, car) == -1);
}

/// In third, braked to a stop without going to neutral, the engine lugs and stalls: the speed
/// and the revs the wheels turned it at as it stalled. In first it idles at the stop.
#[test]
fn braked_to_a_stop_in_third_it_stalls() {
    for model in ["sedan", "jeep4", "motorbike"] {
        let mut row = Vec::new();
        for gear in [3, 1] {
            let (mut g, car) = alone(model);
            match car {
                Car::Jolt(s) => g.enter_running(0, s).unwrap(),
                Car::Beam(c) => g.enter_beam_running(0, c),
            }
            up_to(&mut g, car, if gear == 3 { 40.0 } else { 15.0 }, gear);
            shift_to(&mut g, car, gear);
            g.players[0].input.f = -1.0;
            let mut stalled = None;
            for _ in 0..(8.0 / DT) as usize {
                let (kmh, revs) = (forward(&g, car) * 3.6, g.turned_revs(car, gear));
                g.step();
                if g.ign(car).run == Run::Stalled && stalled.is_none() {
                    stalled = Some((kmh, revs, last_engine(&g)));
                }
            }
            row.push((gear, stalled.clone(), g.ign(car).run));
        }
        let (idle, _, _) = {
            let (g, car) = alone(model);
            g.engine_of(car)
        };
        println!(
            "LUG {model} (idle {idle:.0} rpm), braked to a stop (gear, stalled at km/h and the revs the wheels and road held it to, then): {row:?}"
        );
        let third = row[0].1.clone().expect("third did not stall");
        assert_eq!(
            third.2.as_ref().map(|e| e.1.clone()),
            Some("lug".to_string())
        );
        assert!(
            third.1 < 0.5 * idle + 1.0 && third.0 > 1.0,
            "{model}: stalled at {third:?}"
        );
        assert_eq!(row[1].2, Run::On, "{model}: first stalled at a stop");
    }
}

/// Pulling away from a standstill: third stalls in every engine; second only with the torque
/// for it (the police car and the dually) or rolling downhill; first always.
#[test]
fn pulling_away_in_a_high_gear_stalls() {
    let mut rows = Vec::new();
    for (model, gear) in [
        ("sedan", 1),
        ("sedan", 2),
        ("sedan", 3),
        ("police", 2),
        ("police", 3),
        ("dually", 2),
        ("dually", 3),
        ("jeep4", 2),
        ("jeep4", 3),
        ("motorbike", 2),
        ("motorbike", 3),
    ] {
        let (mut g, car) = alone(model);
        match car {
            Car::Jolt(s) => g.enter_running(0, s).unwrap(),
            Car::Beam(c) => g.enter_beam_running(0, c),
        }
        shift_to(&mut g, car, gear);
        let from = at(&g, car);
        g.players[0].input.f = 1.0;
        let mut stalled = None;
        for t in 1..=(3.0 / DT) as usize {
            g.step();
            if stalled.is_none() && g.ign(car).run == Run::Stalled {
                stalled = Some(t as f32 * DT);
            }
        }
        let went = (at(&g, car) - from).length();
        let kmh = forward(&g, car) * 3.6;
        println!(
            "PULL {model} in {gear}: stalled after {stalled:?} s; went {went:.2} m, {kmh:.1} km/h at 3 s"
        );
        rows.push((model, gear, stalled, kmh));
    }
    for (model, gear, stalled, kmh) in rows {
        let strong = matches!(model, "police" | "dually");
        if gear == 1 || (gear == 2 && strong) {
            assert!(
                stalled.is_none() && kmh > 5.0,
                "{model} did not pull away in {gear}"
            );
        } else {
            assert!(stalled.is_some(), "{model} pulled away in {gear}");
        }
    }
    // second, the sedan rolling downhill on a 6° slope (let go in neutral to 1.5 m/s) and
    // from a standstill on it
    for rolling in [true, false] {
        let (mut g, car) = alone_on("sedan", 6.0, -60.0);
        let Car::Jolt(slot) = car else { unreachable!() };
        g.enter_running(0, slot).unwrap();
        if rolling {
            shift_to(&mut g, car, 0);
            for _ in 0..600 {
                if forward(&g, car) > 1.5 {
                    break;
                }
                g.step();
            }
            shift_to(&mut g, car, 2);
        } else {
            g.players[0].input.f = -1.0;
            shift_to(&mut g, car, 2);
            g.players[0].input.f = -1.0;
            for _ in 0..60 {
                g.step();
            }
        }
        let was = forward(&g, car) * 3.6;
        g.players[0].input.f = 1.0;
        let mut stalled = false;
        for _ in 0..180 {
            g.step();
            stalled |= g.ign(car).run == Run::Stalled;
        }
        println!(
            "PULL sedan in 2 on 6° downhill, {} ({was:.1} km/h): stalled {stalled}, {:.1} km/h at 3 s",
            if rolling {
                "rolling"
            } else {
                "from a standstill"
            },
            forward(&g, car) * 3.6
        );
        assert_eq!(stalled, !rolling);
    }
}

/// A hard crash stalls it: each into a wall in neutral at 10 to 40 km/h, the most speed it lost
/// within a quarter second and whether the engine ran on. (The cyber truck has no neutral,
/// D-167: in drive, its driver's foot just on the gas, so its regeneration does not slow it on
/// the way to the wall.)
#[test]
fn a_hard_crash_stalls_it() {
    for model in FOUR {
        let mut row = Vec::new();
        for kmh in [10.0, 20.0, 30.0, 40.0] {
            let (mut g, car) = alone(model);
            match car {
                Car::Jolt(s) => g.enter_running(0, s).unwrap(),
                Car::Beam(c) => g.enter_beam_running(0, c),
            }
            if model == "cyber" {
                g.players[0].input.f = 0.02;
            } else {
                shift_to(&mut g, car, 0);
            }
            let (p, r) = g.car_pose(car).unwrap();
            let wall = p + r * Vec3::new(0.0, 0.0, 8.0);
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(4.0, 2.0, 0.5)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(wall.with_y(2.0)))
                        .rotation(r.into()),
                )
                .unwrap();
            let v = r * Vec3::Z * kmh / 3.6;
            match car {
                Car::Jolt(slot) => {
                    let ids: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
                        .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
                        .chain(g.vehs[slot].seat.as_ref().map(|s| s.body))
                        .collect();
                    for b in ids {
                        if let Ok(mut b) = g.world.body_mut(b) {
                            let _ = b.set_linear_velocity(v.into());
                        }
                    }
                }
                Car::Beam(c) => {
                    for n in &mut g.beams[c].body.nodes {
                        n.v = v;
                    }
                    for w in &mut g.beams[c].body.wheels {
                        w.spin = kmh / 3.6 / w.radius;
                    }
                }
            }
            let mut speeds = VecDeque::new();
            let mut lost = 0.0f32;
            for _ in 0..150 {
                g.step();
                let flat = match car {
                    Car::Jolt(slot) => g.world.body(g.vehs[slot].built.chassis).map_or(0.0, |b| {
                        Vec3::from(b.linear_velocity()).with_y(0.0).length()
                    }),
                    Car::Beam(c) => g.beams[c].body.velocity().with_y(0.0).length(),
                };
                speeds.push_back(flat);
                if speeds.len() > RAM_TICKS {
                    speeds.pop_front();
                }
                let was = speeds.iter().copied().fold(0.0, f32::max);
                lost = lost.max(was - flat);
            }
            let cause = last_engine(&g).map(|e| e.1).unwrap_or_default();
            row.push((
                kmh,
                (lost * 36.0).round() / 10.0,
                g.ign(car).run == Run::On,
                cause,
            ));
        }
        println!(
            "CRASH {model} into a wall in neutral (km/h, km/h lost in 0.25 s, still running, why): {row:?}"
        );
        assert!(row[0].2, "{model}: 10 km/h into a wall stalled it");
        assert!(
            !row[3].2 && row[3].3 == "crash",
            "{model}: 40 km/h into a wall did not stall it"
        );
    }
}

/// D-96's addition (the loop's fix): on its side or on its roof, lying still, it cuts out at once,
/// as it always did; sliding along so at speed (as a car round the loop skips off the road for a
/// moment and runs on), only once it has gone on so `TIP_FOR` or slowed under `TIP_STILL`. Rolled
/// 90° and 180°, running, set down still and sent sliding at 20 m/s: when it cut out, how it lay.
#[test]
#[ignore = "owner 2026-11-22: trapped in a wreck is an edge case, later; see D-202"]
fn on_its_side_or_roof_it_cuts_out_after_lying_so() {
    use crate::ignition::{TIP_FOR, TIP_STILL};
    for model in ["sedan", "jeep4", "cyber"] {
        for deg in [90.0f32, 180.0] {
            for sliding in [false, true] {
                let (mut g, car) = alone(model);
                match car {
                    Car::Jolt(s) => g.enter_running(0, s).unwrap(),
                    Car::Beam(c) => g.enter_beam_running(0, c),
                }
                for _ in 0..30 {
                    g.step();
                }
                roll_by(&mut g, car, deg, if sliding { 0.3 } else { 1.2 });
                // (and clear of the ground: turned about its middle and lifted 0.3 m, the sedan on
                // its side was still 0.18 m in the ground, and how the solver pushed it out decided
                // whether it rolled back onto its wheels, D-202's addition)
                clear_of_ground(&mut g, car, CLEARANCE);
                if sliding {
                    let v = Vec3::Z * 20.0;
                    match car {
                        Car::Jolt(slot) => {
                            let ids: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
                                .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
                                .chain(g.vehs[slot].seat.as_ref().map(|s| s.body))
                                .collect();
                            for b in ids {
                                if let Ok(mut b) = g.world.body_mut(b) {
                                    let _ = b.set_linear_velocity(v.into());
                                }
                            }
                        }
                        Car::Beam(c) => {
                            for n in &mut g.beams[c].body.nodes {
                                n.v = v;
                            }
                        }
                    }
                }
                let mut cut = None;
                for t in 1..240 {
                    g.step();
                    if cut.is_none() && g.ign(car).run == Run::Stalled {
                        let speed = match car {
                            Car::Jolt(slot) => g
                                .world
                                .body(g.vehs[slot].built.chassis)
                                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length()),
                            Car::Beam(c) => g.beams[c].body.velocity().length(),
                        };
                        cut = Some((t as f32 * DT, g.tilt(car), speed, last_engine(&g)));
                    }
                }
                println!(
                    "TIP {model} rolled {deg}°, {}: cut out after (s, tilt, m/s) {cut:?}",
                    if sliding {
                        "sliding at 20 m/s"
                    } else {
                        "set down still"
                    }
                );
                let ok = cut.as_ref().is_some_and(|c| {
                    c.1 > CUT_TILT
                        && if sliding {
                            c.0 > 0.3 && (c.0 <= TIP_FOR + 0.05 || c.2 < TIP_STILL)
                        } else {
                            c.0 <= 0.1
                        }
                });
                assert!(ok, "{model} rolled {deg}°, sliding {sliding}: {cut:?}");
            }
        }
    }
}

/// On its side the engine cuts out; it turns over and does not catch until it is back on its
/// wheels. And a dead engine does not start: blown (D-49), or a flat battery (D-74).
#[test]
fn on_its_side_it_cuts_out_and_a_dead_one_will_not_start() {
    for model in FOUR {
        let (mut g, car) = alone(model);
        match car {
            Car::Jolt(s) => g.enter_running(0, s).unwrap(),
            Car::Beam(c) => g.enter_beam_running(0, c),
        }
        for _ in 0..30 {
            g.step();
        }
        roll_by(&mut g, car, 90.0, 1.2);
        let mut cut = None;
        for t in 1..120 {
            g.step();
            if cut.is_none() && g.ign(car).run == Run::Stalled {
                cut = Some((t as f32 * DT, g.tilt(car), last_engine(&g)));
            }
        }
        let tilt = g.tilt(car);
        // (a thrown rider is back on the bike for the key)
        let on = g.aboard(0) == Some(car);
        let tried = if on {
            g.key_press(0);
            for _ in 0..70 {
                g.step();
            }
            Some(g.ign(car).run)
        } else {
            None
        };
        println!(
            "TIP {model}: rolled 90°: cut out after {:?}, lying at {tilt:.0}°; E on its side (aboard {on}): {tried:?}",
            cut
        );
        assert!(
            cut.is_some_and(|c| c.1 > CUT_TILT),
            "{model}: did not cut out on its side"
        );
        if let Some(run) = tried {
            assert_eq!(run, Run::Stalled, "{model}: it started on its side");
        }
    }
    // righted, it starts (the sedan)
    let (mut g, car) = alone("sedan");
    let Car::Jolt(slot) = car else { unreachable!() };
    g.enter_running(0, slot).unwrap();
    roll_by(&mut g, car, 90.0, 1.2);
    for _ in 0..120 {
        g.step();
    }
    let side = g.tilt(car);
    right(&mut g, car, 0.3);
    for _ in 0..90 {
        g.step();
    }
    g.start_up(0);
    println!(
        "TIP sedan righted from {side:.0}° to {:.0}°: E, {:?}",
        g.tilt(car),
        g.ign(car).run
    );
    assert!(g.ign(car).running(), "righted, it did not start");
    // dead engines
    for (model, how) in [
        ("sedan", "blown"),
        ("jeep4", "blown"),
        ("motorbike", "blown"),
        ("cyber", "flat"),
    ] {
        let (mut g, car) = alone(model);
        match car {
            Car::Jolt(s) => g.enter_vehicle(0, s).unwrap(),
            Car::Beam(c) => g.enter_beam(0, c),
        }
        match car {
            Car::Jolt(s) if how == "flat" => g.vehs[s].battery.charge = 0.0,
            Car::Jolt(s) => g.vehs[s].engine = 0.0,
            Car::Beam(c) => g.beams[c].body.blown = true,
        }
        g.key_press(0);
        let cranked = matches!(g.ign(car).run, Run::Cranking { catches: false, .. });
        for _ in 0..70 {
            g.step();
        }
        println!(
            "DEAD {model} ({how}): E turned it over without catching {cranked}, then {:?}",
            g.ign(car).run
        );
        assert!(
            cranked && g.ign(car).run == Run::Stalled,
            "{model} ({how}) started"
        );
    }
}

/// The starter in third at a standstill lurches the car on through the gear and the engine
/// does not catch; in first it starts; rolling in third at 20 km/h it catches (a bump start).
#[test]
fn the_starter_in_gear() {
    for model in ["sedan", "jeep4", "motorbike"] {
        let mut row = Vec::new();
        for (gear, kmh) in [(3, 0.0), (1, 0.0), (3, 20.0)] {
            let (mut g, car) = alone(model);
            match car {
                Car::Jolt(s) => g.enter_running(0, s).unwrap(),
                Car::Beam(c) => g.enter_beam_running(0, c),
            }
            if kmh > 0.0 {
                up_to(&mut g, car, kmh, gear);
            }
            shift_to(&mut g, car, gear);
            g.key_press(0);
            assert_eq!(g.ign(car).run, Run::Off);
            for _ in 0..30 {
                g.step();
            }
            let from = at(&g, car);
            g.key_press(0);
            let mut most = 0.0f32;
            for _ in 0..70 {
                g.step();
                most = most.max(forward(&g, car));
            }
            let went = (at(&g, car) - from).length();
            row.push((
                gear,
                kmh,
                g.ign(car).run,
                (went * 1000.0).round() / 1000.0,
                (most * 100.0).round() / 100.0,
            ));
        }
        println!("STARTER {model} (gear, km/h, then, m moved, fastest m/s): {row:?}");
        assert_eq!(row[0].2, Run::Stalled, "{model}: started in third");
        assert!(
            row[0].3 > 0.01,
            "{model}: the starter did not lurch it in third"
        );
        assert_eq!(row[1].2, Run::On, "{model}: did not start in first");
        assert_eq!(
            row[2].2,
            Run::On,
            "{model}: did not bump start in third at 20 km/h"
        );
    }
}

/// Parked cars, and a fresh one at the lot, are off; Q in a running one leaves it running, and
/// E at its door gets the next driver in with it running.
#[test]
fn parked_cars_are_off_and_one_left_running_stays_running() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    let all_off = g.vehs.iter().all(|v| v.ign.run == Run::Off && v.ign.parked)
        && g.beams
            .iter()
            .all(|b| b.ign.run == Run::Off && b.ign.parked);
    let (mut g, car) = alone("sedan");
    in_by_the_door(&mut g, car);
    g.start_up(0);
    g.players[0].input.quits += 1;
    g.step();
    // (out along a path walked to its end, D-193)
    g.settle_transits();
    let left = g.players[0].mode == Mode::Walk && g.ign(car).running();
    for _ in 0..60 {
        g.step();
    }
    in_by_the_door(&mut g, car);
    let back_in_running = g.aboard(0) == Some(car) && g.ign(car).running();
    println!(
        "PARKED: every vehicle in the town off and parked {all_off} ({} Jolt, {} beam); Q left the sedan running {left}; E at its door, in with it running {back_in_running}",
        g.vehs.len(),
        g.beams.len()
    );
    assert!(all_off && left && back_in_running);
}

/// The motorbike has no door (D-96 addition; the owner, 2026-11-05: "look either side + E"):
/// with its engine off, E looking right gets you off on its right, looking left on its left,
/// and looking ahead starts it. Stopped in neutral, S walks it back ("still no rpm, but slowly
/// back it up"): 3 s of S, how far back, how fast at most, the engine's revs.
#[test]
fn the_bike_is_got_off_either_side_and_walked_back() {
    let (mut g, car) = alone("motorbike");
    in_by_the_door(&mut g, car);
    assert!(
        matches!(g.players[0].mode, Mode::Drive { .. }),
        "on the bike"
    );
    shift_to(&mut g, car, 0);
    let from = at(&g, car);
    let nose = g.car_pose(car).map(|(_, r)| r * Vec3::Z).unwrap();
    let (mut most, mut revs) = (0.0f32, 0.0f32);
    g.players[0].input.f = -1.0;
    for _ in 0..(3.0 / DT) as usize {
        g.step();
        most = most.min(forward(&g, car));
        revs = revs.max(g.car_dials(car).1);
    }
    g.players[0].input.f = 0.0;
    let back = -(at(&g, car) - from).dot(nose);
    let running = g.ign(car).running();
    for _ in 0..(1.0 / DT) as usize {
        g.step();
    }
    let after = forward(&g, car);
    // off on the side looked at
    let mut side_of = |g: &mut Game, look: f32| -> Option<f32> {
        if !matches!(g.players[0].mode, Mode::Drive { .. }) {
            in_by_the_door(g, car);
        }
        let (p, r) = g.car_pose(car)?;
        g.players[0].input.look = [look, 0.0];
        g.key_press(0);
        g.players[0].input.look = [0.0, 0.0];
        g.step();
        let cid = g.players[0].character?;
        let feet = Vec3::from(g.world.character(cid).ok()?.position());
        (g.players[0].mode == Mode::Walk).then(|| (feet - p).dot(r * Vec3::X))
    };
    let right = side_of(&mut g, -1.2);
    let left = side_of(&mut g, 1.2);
    // looking ahead, E starts it rather than getting off
    in_by_the_door(&mut g, car);
    g.players[0].input.look = [0.0, 0.0];
    g.key_press(0);
    for _ in 0..(1.5 / DT) as usize {
        g.step();
    }
    let ahead_on = matches!(g.players[0].mode, Mode::Drive { .. });
    println!(
        "BIKE: S in neutral 3 s: {back:.2} m back, at most {:.2} m/s back, revs at most {revs:.0}, \
         running {running}; 1 s after, {after:.2} m/s; off looking right: {right:?} m across \
         (its left +), looking left: {left:?}; looking ahead E keeps you on: {ahead_on}",
        -most
    );
    assert!(back > 1.2 && back < 2.6, "walked back {back:.2} m in 3 s");
    assert!(
        -most < BIKE_WALK_BACK + 0.15,
        "no faster than a shuffle: {:.2}",
        -most
    );
    assert!(!running && revs < 1.0, "the engine not turned");
    assert!(after.abs() < 0.3, "stops when let go: {after:.2}");
    assert!(
        right.is_some_and(|x| x < -0.5),
        "off on the right: {right:?}"
    );
    assert!(left.is_some_and(|x| x > 0.5), "off on the left: {left:?}");
    assert!(ahead_on, "looking ahead, E starts it");
}
