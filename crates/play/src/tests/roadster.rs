//! The roadster (D-145): its thrusters as forces from the air in its vessel (a launch, the lifts
//! levelling it in the air, the sides pressing it round a corner), the vessel emptying and filling
//! again, its torque split between its rear wheels, its battery, its home in the showroom.
//!
//! `cargo test -p play --release roadster_specs -- --ignored --nocapture` prints the measures.

use super::*;
use crate::roadster::{AIR_KG, EXHAUST, MODEL, REAR_THRUST};

/// The roadster at its wheel on the fishtail pad (3 km square), its motor on, standing: the rig.
fn rig() -> super::fishtail::Rig {
    let mut r = super::fishtail::Rig::new(MODEL);
    r.t = 0.0;
    r
}

/// From a standstill, W held (and Shift with `boost`) 6 s: seconds to 60 and to 100 km/h, the
/// speed at 6 s, and the air spent (kg) and the impulse given (N·s).
fn launch(boost: bool) -> (f32, f32, f32, f32, f32) {
    let mut r = rig();
    let slot = r.slot;
    let (mut to60, mut to100, mut kmh) = (f32::NAN, f32::NAN, 0.0);
    r.g.players[0].input.run = boost;
    for i in 1..=(6.0 / DT) as usize {
        kmh = r.step(1.0, 0.0).kmh;
        let t = i as f32 * DT;
        if to60.is_nan() && kmh >= 60.0 {
            to60 = t;
        }
        if to100.is_nan() && kmh >= 100.0 {
            to100 = t;
        }
    }
    let a = &r.g.vehs[slot].air;
    (to60, to100, kmh, a.spent, a.impulse)
}

/// The owner: "the one with cold air boosters". From a standstill, W held: with Shift held its
/// rear thrusters push it on harder than its tyres alone can, and the air they spend is the push
/// they gave over the exhaust's speed.
#[test]
fn the_roadster_launches_harder_on_its_thrusters() {
    let (a60, a100, a6, a_spent, _) = launch(false);
    let (b60, b100, b6, b_spent, b_imp) = launch(true);
    println!(
        "ROADSTER launch: W alone 60 km/h in {a60:.2} s, 100 in {a100:.2} s, {a6:.1} km/h at 6 s, {a_spent:.2} kg of air; with Shift {b60:.2} s, {b100:.2} s, {b6:.1} km/h, {b_spent:.2} kg of air for {b_imp:.0} N·s"
    );
    assert!(a_spent == 0.0, "no air without Shift");
    assert!(
        b100 < a100 * 0.8,
        "faster on the thrusters: {b100} s against {a100} s"
    );
    assert!((b_spent - b_imp / EXHAUST).abs() < 0.01, "spent as pushed");
    assert!(b_spent <= AIR_KG + 0.01, "no more than the vessel holds");
}

/// Shift held standing on its brakes until the vessel is empty: as long as the vessel's air pushes
/// its four rear nozzles; then, the motor on and nothing firing, full again in the world's
/// `roadster_refill` and its wait.
#[test]
fn the_vessel_empties_and_fills_again() {
    let mut r = rig();
    let slot = r.slot;
    let mut emptied = None;
    for i in 1..=(10.0 / DT) as usize {
        r.g.players[0].input.run = true;
        r.g.players[0].input.hb = true;
        r.step(-1.0, 0.0);
        if emptied.is_none() && r.g.vehs[slot].air.air <= 0.0 {
            emptied = Some(i as f32 * DT);
        }
    }
    r.g.players[0].input.run = false;
    let want = AIR_KG * EXHAUST / REAR_THRUST;
    let mut full = None;
    for i in 1..=(90.0 / DT) as usize {
        r.step(0.0, 0.0);
        if full.is_none() && r.g.vehs[slot].air.air >= 1.0 {
            full = Some(i as f32 * DT);
            break;
        }
    }
    let refill = r.g.settings.get(settings::K::RoadsterRefill);
    println!(
        "ROADSTER vessel: emptied by Shift in {emptied:?} s ({want:.2} s of its rear nozzles' push); full again {full:?} s after (the setting {refill} s and a wait of {} s)",
        crate::roadster::REFILL_WAIT
    );
    let e = emptied.expect("it empties");
    assert!((e - want).abs() < 0.1, "emptied in {e} s");
    let f = full.expect("it fills");
    assert!(
        (f - refill - crate::roadster::REFILL_WAIT).abs() < 0.5,
        "full in {f} s"
    );
}

/// A floor of its own far off with a kicker on it rising along +z from its foot at z 0, the town's
/// ramp's length, width and lip; `twisted`, its lip only `LOW_LIP` high on its right (-x), so it
/// throws a car rolling. The game, its player at the wheel of a fresh roadster `back` m short of
/// it, settled.
fn at_a_kicker(back: f32, twisted: bool) -> (Game, usize, Vec3) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.settings.set_for_test(settings::K::RoadsterBattery, 50.0);
    let o = Vec3::new(3000.0, 0.0, 0.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(40.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(v3(o + Vec3::new(0.0, -1.0, 150.0)))
                .friction(0.9),
        )
        .unwrap();
    let [len, _, lip] = city::RAMP;
    let (x0, x1) = (-city::RAMP_WIDE / 2.0, city::RAMP_WIDE / 2.0);
    let low = if twisted { LOW_LIP } else { lip };
    let pts: Vec<oxijolt::Vec3> = [
        Vec3::new(x0, 0.0, 0.0),
        Vec3::new(x1, 0.0, 0.0),
        Vec3::new(x0, low, len),
        Vec3::new(x1, lip, len),
        Vec3::new(x0, -0.3, len),
        Vec3::new(x1, -0.3, len),
        Vec3::new(x0, -0.3, 0.0),
        Vec3::new(x1, -0.3, 0.0),
    ]
    .iter()
    .map(|p| (*p).into())
    .collect();
    g.world
        .create_body(
            &Shape::new_convex_hull_with_convex_radius(&pts, 0.02).unwrap(),
            &BodySettings::new_static().position(v3(o)).friction(0.8),
        )
        .unwrap();
    g.step();
    let slot = g.vehs.iter().position(|v| v.model == MODEL).expect("one");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(MODEL))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle(
            MODEL,
            file,
            group,
            o + Vec3::new(0.0, 0.3, -back),
            0.0,
            false,
            None,
        )
        .unwrap();
    g.enter_running(0, slot).expect("at its wheel");
    for _ in 0..30 {
        g.step();
    }
    (g, slot, o)
}

/// The twisted kicker's lip on its right, m.
const LOW_LIP: f32 = 0.5;

/// What a jump measured: the speed at the lip (km/h), the time in the air (s), how far it flew from
/// the lip (m), the most it pitched and rolled in the air (deg), its pitch and roll as it touched
/// down (deg), the hardest it came down (the chassis's fall stopped, m/s), the air spent (kg).
#[derive(Debug)]
struct Jump {
    lip: f32,
    air_time: f32,
    far: f32,
    pitch_most: f32,
    roll_most: f32,
    pitch_down: f32,
    roll_down: f32,
    fall: f32,
    spent: f32,
}

/// Over a kicker (`twisted`, or the town's) at `kmh` held, F held in the air with `steady`: the
/// jump.
fn jump(kmh: f32, steady: bool, twisted: bool) -> Jump {
    let (mut g, slot, o) = at_a_kicker(60.0, twisted);
    let ch = g.vehs[slot].built.chassis;
    let len = city::RAMP[0];
    let (mut lip, mut left_at, mut down_at, mut far) = (None, None, None, 0.0);
    let (mut pitch_most, mut roll_most, mut pitch_down, mut roll_down) = (0.0f32, 0.0f32, 0.0, 0.0);
    let mut fall = 0.0f32;
    let mut last_vy = 0.0f32;
    for i in 0..(14.0 / DT) as usize {
        let t = i as f32 * DT;
        let Some((p, r)) = pose(&g.world, ch) else {
            break;
        };
        let vel = Vec3::from(g.world.body(ch).unwrap().linear_velocity());
        let speed = vel.dot(r * Vec3::Z) * 3.6;
        let z = p.z - o.z - len;
        if lip.is_none() && z > 0.0 {
            lip = Some(speed);
        }
        let wheels = match g.vehs[slot].built.vehicle {
            Ride::Car(id) => g.world.vehicle(id).map_or(0, |c| {
                (0..4)
                    .filter(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                    .count()
            }),
            _ => 0,
        };
        let f = r * Vec3::Z;
        let pitch = f.y.asin().to_degrees();
        let roll = (r * Vec3::X).y.asin().to_degrees();
        if lip.is_some() && left_at.is_none() && wheels == 0 && z > 0.0 {
            left_at = Some(t);
        }
        if left_at.is_some() && down_at.is_none() {
            pitch_most = pitch_most.max(pitch.abs());
            roll_most = roll_most.max(roll.abs());
            if wheels > 0 && t > left_at.unwrap() + 0.1 {
                down_at = Some(t);
                far = z;
                pitch_down = pitch;
                roll_down = roll;
            }
        }
        if down_at.is_some_and(|d| t < d + 0.3) {
            fall = fall.max(-last_vy);
        }
        last_vy = vel.y;
        let input = &mut g.players[0].input;
        let err = f.cross(Vec3::Z).y.atan2(f.dot(Vec3::Z)) + (p.x - o.x) * -0.02;
        input.s = if left_at.is_some() {
            0.0
        } else {
            (-err / 0.35).clamp(-1.0, 1.0)
        };
        input.hyd = if steady && left_at.is_some() && down_at.is_none() {
            crate::lowrider::FRONT
        } else {
            0
        };
        input.f = if down_at.is_some() {
            -1.0
        } else {
            ((kmh / 3.6 - vel.dot(r * Vec3::Z)) * 0.5).clamp(-1.0, 1.0)
        };
        g.step();
        if down_at.is_some_and(|d| t > d + 2.0) {
            break;
        }
    }
    let air_time = match (left_at, down_at) {
        (Some(a), Some(b)) => b - a,
        _ => f32::NAN,
    };
    Jump {
        lip: lip.unwrap_or(f32::NAN),
        air_time,
        far,
        pitch_most,
        roll_most,
        pitch_down,
        roll_down,
        fall,
        spent: g.vehs[slot].air.spent,
    }
}

/// The owner: the thrusters "to steady it in the air". Off a kicker higher on its left than its
/// right at 70 km/h it is thrown rolling; F held in the air, the corner lifts on the low side turn it back,
/// and it comes down nearer level than it does without.
#[test]
fn the_lifts_level_it_in_the_air() {
    let without = jump(70.0, false, true);
    let with = jump(70.0, true, true);
    println!("ROADSTER thrown rolling at 70 km/h, F not held: {without:?}");
    println!("ROADSTER the same, F held in the air: {with:?}");
    assert!(without.air_time > 0.3, "it flew");
    assert!(with.spent > 0.0 && without.spent == 0.0);
    assert!(
        with.roll_down.abs() < without.roll_down.abs() * 0.5 && with.roll_down.abs() < 6.0,
        "rolled {} at touchdown with F, {} without",
        with.roll_down,
        without.roll_down
    );
}

/// The roadster in the dealership's showroom: on its floor behind the pad, facing the door,
/// parked and asleep; nothing else in its place; driven off and left, a fresh one at home a minute
/// after. The dealership's terminal lists it.
#[test]
fn the_roadster_waits_in_the_showroom_and_comes_home() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    for _ in 0..180 {
        g.step();
    }
    let i = g
        .city
        .homes
        .iter()
        .position(|h| h.kind == city::HomeKind::Roadster)
        .expect("its home");
    let h = g.city.homes[i].clone();
    assert_eq!(i, g.city.homes.len() - 1, "the last home");
    let slot = g.roadster_slot().expect("made");
    assert_eq!(slot, g.vehs.len() - 1, "the last vehicle made");
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let off = (p - Vec3::from(h.at)).with_y(0.0).length();
    let upright = (r * Vec3::Y).y;
    let f = r * Vec3::Z;
    let [x0, z0, x1, z1] = city::SHOWROOM;
    let v = &g.vehs[slot];
    let parked = v.ign.run == ignition::Run::Off && v.gear == 1;
    let asleep = g.world.body(v.built.chassis).is_ok_and(|b| !b.is_active());
    println!(
        "ROADSTER at home ({:.1}, {:.1}): {off:.2} m from its place, upright {upright:.3}, facing ({:.2}, {:.2}), parked {parked}, asleep {asleep}",
        h.at[0], h.at[2], f.x, f.z
    );
    assert!(off < 0.3 && upright > 0.99 && parked && asleep, "at home");
    assert!(
        p.x > x0 + 2.5 && p.x < x1 - 2.5 && p.z > z0 + 2.5 && p.z < z1 - 2.5,
        "inside the showroom"
    );
    assert!(f.x > 0.99, "facing the door, east");
    // nothing else in its place: no body but its own from 0.15 m over the floor to over its roof,
    // its bumpers and half a metre more all round
    let floor_y = g.floor_at(h.at[0], h.at[2], 3.0);
    let q = Quat::from_rotation_y(h.heading.to_radians());
    let probe_shape = Shape::new_box(oxijolt::Vec3::new(1.0 + 0.5, 0.6, 2.2 + 0.5)).unwrap();
    let probe = oxijolt::CollideShape::new(
        &probe_shape,
        v3(Vec3::from(h.at).with_y(floor_y + 0.15 + 0.6)),
        q.into(),
    );
    let own: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
        .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
        .collect();
    let others: Vec<BodyId> = g
        .world
        .collide_shape(&probe, &QueryFilter::new())
        .unwrap_or_default()
        .iter()
        .map(|hit| hit.body)
        .filter(|b| !own.contains(b))
        .collect();
    println!("ROADSTER its place: {} other bodies in it", others.len());
    assert!(others.is_empty(), "something else at its place: {others:?}");
    // the terminal builds it
    assert!(
        crate::shop::SHOP_MODELS.iter().any(|m| m.0 == MODEL),
        "on the dealership's list"
    );
    // driven off 10 m toward the door and left
    g.enter_running(0, slot).unwrap();
    let mut k = 0;
    while (g.body_at(g.vehs[slot].built.chassis) - p)
        .with_y(0.0)
        .length()
        < 10.0
        && k < 900
    {
        super::busroll::drive(&mut g, slot, 12.0, 0.0);
        k += 1;
    }
    for _ in 0..120 {
        g.players[0].input.f = -1.0;
        g.step();
    }
    g.players[0].input.f = 0.0;
    g.out_by_door(0);
    let c = g
        .comebacks
        .iter()
        .position(|c| {
            c.kind == crate::comeback::Kind::Car
                && c.at.distance(Vec3::from(h.at).with_y(c.at.y)) < 0.5
        })
        .expect("its home watched");
    let made0 = g.comebacks[c].made;
    let mut back = None;
    for t in 0..(75.0 / DT) as usize {
        g.step();
        if g.comebacks[c].made > made0 {
            back = Some(t as f32 * DT);
            break;
        }
    }
    let fresh = g.comebacks[c].home[0];
    let (fp, _) = pose(&g.world, g.vehs[fresh].built.chassis).unwrap();
    println!(
        "ROADSTER driven {:.1} m off; a fresh one at home {back:?} s after, {:.2} m from its place",
        (g.body_at(g.vehs[slot].built.chassis) - p)
            .with_y(0.0)
            .length(),
        (fp - Vec3::from(h.at)).with_y(0.0).length(),
    );
    assert!(back.is_some(), "not made again");
}

/// The owner: "and move the cybertruck to more like a 90sec battery (similar for roadster)". Flat
/// out from a full battery, W held on a straight from a standstill, it limps (`battery::LIMP`) after
/// about a minute and a half.
#[test]
fn the_roadster_battery_lasts_a_minute_and_a_half_flat_out() {
    let r = crate::battery::tests::flat_out(MODEL, false);
    assert!(
        r.limp.0 > 80.0 && r.limp.0 < 100.0,
        "limping after {} s",
        r.limp.0
    );
    assert!(
        r.to100.is_some_and(|t| t < 4.5),
        "0 to 100 km/h in {:?} s",
        r.to100
    );
}

/// The measures for its spec page (D-145), printed: its mass and balance standing (the springs'
/// loads), 0 to 60 and to 100 km/h with and without its thrusters, its top, its stops, its turning
/// circle, its vessel, the torque vectoring's turn, the jumps, its battery flat out.
#[test]
#[ignore = "a measure: cargo test -p play --release roadster_specs -- --ignored --nocapture"]
fn roadster_specs() {
    let what = std::env::var("ROADSTER_SPECS").unwrap_or("all".into());
    let on = |k: &str| what == "all" || what.split(',').any(|w| w == k);
    if on("mass") {
        let mut r = rig();
        for _ in 0..120 {
            r.step(0.0, 0.0);
        }
        let v = &r.g.vehs[r.slot];
        let mass = v.file.chassis.mass + v.file.panels.iter().map(|p| p.mass).sum::<f32>();
        let loads: Vec<f32> = match v.built.vehicle {
            Ride::Car(id) => {
                let c = r.g.world.vehicle(id).unwrap();
                (0..4)
                    .map(|i| c.wheel(i).map_or(0.0, |w| w.suspension_lambda / DT))
                    .collect()
            }
            _ => vec![],
        };
        let front = (loads[0] + loads[1]) / loads.iter().sum::<f32>();
        let (p, _) = pose(&r.g.world, v.built.chassis).unwrap();
        println!(
            "SPECS mass {mass:.1} kg; standing, the springs carry {:.0} N front left, {:.0} front right, {:.0} rear left, {:.0} rear right: {:.1}% on the front; its frame's middle {:.3} m over the pad",
            loads[0],
            loads[1],
            loads[2],
            loads[3],
            front * 100.0,
            p.y
        );
    }
    if on("launch") {
        let (a60, a100, a6, _, _) = launch(false);
        let (b60, b100, b6, spent, imp) = launch(true);
        println!(
            "SPECS launch: W alone 0 to 60 km/h {a60:.2} s, to 100 {a100:.2} s ({a6:.1} km/h at 6 s); with the thrusters {b60:.2} s, {b100:.2} s ({b6:.1} km/h at 6 s, {spent:.2} kg of air, {imp:.0} N·s)"
        );
    }
    if on("vector") {
        // held round half its lock at 60 km/h 6 s, with its torque vectoring and without: the turn
        // it made (deg/s) against what its wheel asks
        for vectoring in [true, false] {
            let mut r = rig();
            let slot = r.slot;
            r.g.vehs[slot].air.vectoring = vectoring;
            r.up_to(60.0, 20.0);
            let (mut yaw, mut n, mut moved) = (0.0, 0, 0.0f32);
            for i in 0..(6.0 / DT) as usize {
                let kmh = r.pose().2.length() * 3.6;
                let f = ((60.0 - kmh) * 0.1).clamp(-1.0, 1.0);
                let t = r.step(f, 0.5);
                if i as f32 * DT > 3.0 {
                    yaw += t.yaw;
                    n += 1;
                    moved = moved.max(r.g.vehs[slot].air.vectored.abs());
                }
            }
            // (what its wheel asks: a bicycle's turn on its wheelbase at the wheel's turn as the
            // game eases it at speed, to the right)
            let v = &r.g.vehs[slot];
            let asked = -(60.0 / 3.6) * (v.steer * v.file.wheels.steer.to_radians()).tan()
                / v.file.wheels.wheelbase;
            println!(
                "SPECS half lock at 60 km/h, vectoring {vectoring}: turning {:.1} deg/s, its wheel asking {:.1}; the most moved between the rear wheels {moved:.0} N·m",
                yaw / n as f32,
                asked.to_degrees()
            );
        }
    }
    if on("press") {
        // the whole lock at 80 km/h 5 s, F held and not: the turn it holds
        for press in [false, true] {
            let mut r = rig();
            let slot = r.slot;
            r.up_to(80.0, 20.0);
            let (mut yaw, mut n) = (0.0, 0);
            for i in 0..(5.0 / DT) as usize {
                r.g.players[0].input.hyd = if press { crate::lowrider::FRONT } else { 0 };
                let kmh = r.pose().2.length() * 3.6;
                let f = ((80.0 - kmh) * 0.1).clamp(-1.0, 1.0);
                let t = r.step(f, 1.0);
                if i as f32 * DT > 2.0 {
                    yaw += t.yaw;
                    n += 1;
                }
            }
            let kmh = r.pose().2.length() * 3.6;
            let yaw = yaw / n as f32;
            println!(
                "SPECS whole lock at 80 km/h, F {press}: turning {yaw:.1} deg/s at {kmh:.1} km/h ({:.1} m/s² toward the turn), {:.2} kg of air",
                yaw.to_radians().abs() * kmh / 3.6,
                r.g.vehs[slot].air.spent
            );
        }
    }
    if on("jump") {
        for kmh in [80.0f32, 110.0] {
            for steady in [false, true] {
                let j = jump(kmh, steady, false);
                println!("SPECS jump at {kmh} km/h, F {steady}: {j:?}");
            }
        }
        for steady in [false, true] {
            let j = jump(70.0, steady, true);
            println!("SPECS jump off a twisted kicker at 70 km/h, F {steady}: {j:?}");
        }
    }
    if on("battery") {
        let models = std::env::var("ROADSTER_BATTERIES").unwrap_or("roadster,cyber".into());
        for model in models.split(',') {
            let model: &'static str = Box::leak(model.to_string().into_boxed_str());
            let r = crate::battery::tests::flat_out(model, false);
            println!("SPECS {model} flat out: limping at {:.1} s", r.limp.0);
        }
    }
}

/// Its motors and tyres as options (D-145, as D-74 measured the cyber truck's): from a standstill,
/// W held, no thrusters: 0 to 100 km/h (s) and how far its rear tyres' rims ran ahead of the road at
/// most (m/s), for each torque (N·m at the motors) and grip along (`ROADSTER_OPTIONS`:
/// "torque:grip_along,...").
#[test]
#[ignore = "a measure: cargo test -p play --release roadster_motor_options -- --ignored --nocapture"]
fn roadster_motor_options() {
    let list = std::env::var("ROADSTER_OPTIONS").unwrap_or("700:1.35".into());
    for o in list.split(',') {
        let mut it = o.split(':').map(|x| x.parse::<f32>().unwrap());
        let (torque, along) = (it.next().unwrap(), it.next().unwrap());
        let mut r = super::fishtail::Rig::with_file(MODEL, |f| {
            f.engine.torque = torque;
            f.wheels.grip_along = along;
        });
        let slot = r.slot;
        let (mut to60, mut to100, mut spin) = (f32::NAN, f32::NAN, 0.0f32);
        for i in 1..=(8.0 / DT) as usize {
            let t = r.step(1.0, 0.0);
            let s = i as f32 * DT;
            if to60.is_nan() && t.kmh >= 60.0 {
                to60 = s;
            }
            if to100.is_nan() && t.kmh >= 100.0 {
                to100 = s;
            }
            if let Ride::Car(id) = r.g.vehs[slot].built.vehicle {
                let c = r.g.world.vehicle(id).unwrap();
                let rim = c.wheel(2).map_or(0.0, |w| w.angular_velocity.abs())
                    * r.g.vehs[slot].file.wheels.radius;
                spin = spin.max(rim - t.kmh / 3.6);
            }
        }
        println!(
            "OPTION {torque} N·m, grip along {along}: 60 km/h {to60:.2} s, 100 {to100:.2} s, a rim at most {spin:.1} m/s ahead of the road"
        );
    }
}

/// The owner: "yes let's see a police roadster, and pit garage can create roadsters". The police
/// roadster made fresh: black, its doors and roof white, its light bar flashing parked (D-137) and
/// its siren off until someone sets off in it (D-30), then L turns it off and on; its thrusters
/// push as the roadster's; the pits' garage builds both.
#[test]
fn the_police_roadster_flashes_wails_and_thrusts() {
    use crate::roadster::POLICE;
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(3000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(POLICE))).unwrap();
    tune(&mut file);
    let paint = crate::fastcars::paint_of(POLICE);
    let group = g.vehs.len() as u32 + 1;
    let slot = g
        .spawn_vehicle(
            POLICE,
            file,
            group,
            Vec3::new(3000.0, 0.0, -300.0),
            0.0,
            false,
            paint,
        )
        .unwrap();
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("at its wheel");
    for _ in 0..10 {
        g.step();
    }
    struct R {
        g: Game,
    }
    impl R {
        fn step(&mut self, f: f32, _s: f32) {
            self.g.players[0].input.f = f;
            self.g.step();
        }
    }
    let mut r = R { g };
    let lights = |g: &Game| {
        g.vehicles_json(true)
            .get(slot)
            .and_then(|v| v["lights"].as_bool())
            .unwrap_or(false)
    };
    assert_eq!(r.g.vehs[slot].model, POLICE);
    assert!(lights(&r.g), "its bar lit");
    assert!(r.g.vehs[slot].siren, "its siren on as it set off");
    r.g.players[0].input.siren += 1;
    r.step(0.0, 0.0);
    assert!(!r.g.vehs[slot].siren, "L: off");
    assert!(lights(&r.g), "its bar still lit");
    r.g.players[0].input.siren += 1;
    r.step(0.0, 0.0);
    assert!(r.g.vehs[slot].siren, "L: on again");
    r.g.players[0].input.run = true;
    for _ in 0..60 {
        r.step(1.0, 0.0);
    }
    let spent = r.g.vehs[slot].air.spent;
    println!("ROADSTER police: lit, siren toggled, {spent:.2} kg of air in 1 s of Shift");
    assert!(spent > 1.0, "its thrusters fire");
    // the pits' garage lists the roadster and not the police one (the owner: "police roadster
    // should be an ester egg, mostly hidden")
    assert!(crate::shop::PIT_MODELS.iter().any(|p| p.0 == MODEL));
    for list in [&crate::shop::PIT_MODELS[..], &crate::shop::SHOP_MODELS[..]] {
        assert!(list.iter().all(|p| p.0 != POLICE), "on no list");
    }
}

/// The police roadster asked for by name at the pits' garage's terminal, which lists the roadster
/// (the page's star in the roadster's corner asks so): one is built.
#[test]
fn the_police_roadster_is_built_when_asked_for_where_the_roadster_is() {
    use crate::roadster::POLICE;
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let id = crate::laps::tests::joined(&mut g, "Ann");
    g.step();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let p = g.city.pits.clone().unwrap();
    super::pits::put(&mut g, k, p.kiosk[0], p.kiosk[2] - 1.0);
    let count = |g: &Game| g.vehs.iter().filter(|v| v.model == POLICE).count();
    assert_eq!(count(&g), 0);
    g.order(
        id,
        crate::shop::Order {
            order: "build".into(),
            model: Some(POLICE.into()),
            paint: None,
        },
    );
    let n = count(&g);
    println!("ROADSTER police at the pits' terminal: {n} built");
    assert_eq!(n, 1, "built");
}

/// With the factory's line (D-149), the dealership's order console takes the roadster, a model of the
/// line's, and the police one asked for by name (the console's corner star), neither on the line's
/// list but the roadster.
#[test]
fn the_order_consoles_take_the_roadster_and_its_hidden_twin() {
    use crate::roadster::POLICE;
    use crate::shop::FactoryOrder;
    let lines = crate::factory::line_models();
    assert!(
        lines.iter().any(|m| m.0 == MODEL),
        "the line builds the roadster"
    );
    assert!(
        lines.iter().all(|m| m.0 != POLICE),
        "the police one on no list"
    );
    let mut g = super::factory::town();
    let id = g.players[0].id;
    let dealer = Vec3::from(g.city.dealer.as_ref().unwrap().kiosk);
    crate::tests::smart::put(&mut g, Vec3::new(dealer.x, 0.1, dealer.z - 1.2));
    for (asked, model) in [(MODEL, MODEL), (POLICE, POLICE)] {
        g.order_factory(
            id,
            FactoryOrder {
                order: "factory".into(),
                model: Some(asked.into()),
                ..FactoryOrder::default()
            },
        );
        let j = g.factory.queue.pop_back().expect("ordered");
        println!(
            "ROADSTER at the dealership's console: {asked} ordered as {}",
            j.model
        );
        assert_eq!(j.model, model);
    }
}
