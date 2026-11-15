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
/// Round a circle of `radius` m on the pad, its fans on or off, the speed asked of it rising 1 km/h
/// a second from 30: the fastest it held the circle (within 1.5 m of it, averaged over a second),
/// km/h, and what that is toward the middle, g; with the downforce its fans made then, N.
pub(super) fn skidpad(fans: bool, radius: f32) -> (f32, f32, f32) {
    let mut r = rig();
    let slot = r.slot;
    r.g.vehs[slot].air.fans = fans;
    r.up_to(30.0, 10.0);
    let (at, h, _) = r.pose();
    // (the circle's middle on its left: turning left)
    let centre = at + Vec3::new(h.cos(), 0.0, -h.sin()) * radius;
    let mut best = (0.0f32, 0.0f32, 0.0f32);
    let mut window: Vec<(f32, f32, bool)> = Vec::new();
    let per = (1.0 / DT) as usize;
    let mut asked = 30.0f32;
    let mut off = 0.0f32;
    for _ in 0..(120.0 / DT) as usize {
        let (at, h, vel) = r.pose();
        let rel = (at - centre).with_y(0.0);
        // (a point on the circle 8 m ahead, anticlockwise seen from above: turning left)
        let ang = rel.x.atan2(rel.z) + 8.0 / radius;
        let target = centre + Vec3::new(ang.sin(), 0.0, ang.cos()) * radius;
        let to = (target - at).with_y(0.0);
        let mut alpha = to.x.atan2(to.z) - h;
        while alpha > std::f32::consts::PI {
            alpha -= std::f32::consts::TAU;
        }
        while alpha < -std::f32::consts::PI {
            alpha += std::f32::consts::TAU;
        }
        let kmh = vel.with_y(0.0).length() * 3.6;
        let f = ((asked - kmh) * 0.3).clamp(-1.0, 1.0);
        r.step(f, (-alpha * 2.5).clamp(-1.0, 1.0));
        asked += DT;
        let err = rel.length() - radius;
        off = off.max(err.abs());
        let v = vel.with_y(0.0).length();
        window.push((v, v * v / rel.length().max(1.0), err.abs() < 1.5));
        if window.len() > per {
            window.remove(0);
        }
        if window.len() == per && window.iter().all(|w| w.2) {
            let g = window.iter().map(|w| w.1).sum::<f32>() / per as f32 / 9.81;
            if g > best.1 {
                let kmh = window.iter().map(|w| w.0).sum::<f32>() / per as f32 * 3.6;
                best = (kmh, g, r.g.vehs[slot].air.downforce);
            }
        }
        if err.abs() > 6.0 {
            break;
        }
    }
    best
}

/// Its fans standing (the force they make through its floor and the battery they draw), and lifted
/// clear of the road: next to nothing.
#[test]
fn the_fans_suck_it_down_and_let_go_off_the_road() {
    let mut r = rig();
    let slot = r.slot;
    for _ in 0..60 {
        r.step(0.0, 0.0);
    }
    let y0 = r.pose().0.y;
    let charge0 = r.g.vehs[slot].battery.charge;
    // B pressed (the switch), let go, and pressed again 3 s later: on, then off
    r.g.players[0].input.hyd = crate::roadster::FANS_KEY;
    r.step(0.0, 0.0);
    r.g.players[0].input.hyd = 0;
    assert!(r.g.vehs[slot].air.fans, "B switched them on");
    for _ in 0..(3.0 / DT) as usize {
        r.step(0.0, 0.0);
    }
    let a = &r.g.vehs[slot].air;
    let (pull, dp, spin, gap) = (a.downforce, a.suction, a.fan_spin, a.skirt_gap);
    let squat = y0 - r.pose().0.y;
    let kwh = a.fan_kwh;
    let used =
        (charge0 - r.g.vehs[slot].battery.charge) * crate::battery::capacity(&r.g.settings, MODEL);
    r.g.players[0].input.hyd = crate::roadster::FANS_KEY;
    r.step(0.0, 0.0);
    r.g.players[0].input.hyd = 0;
    let off = !r.g.vehs[slot].air.fans;
    for _ in 0..(2.0 / DT) as usize {
        r.step(0.0, 0.0);
    }
    let after = r.g.vehs[slot].air.downforce;
    // with the road a hand's width below the skirts all round (lifted 0.1 m), and 0.3 m: what
    // they pull at full (as `suck` works it out from the gaps)
    let area = 4.0 * crate::roadster::SKIRT_HALF[0] * crate::roadster::SKIRT_HALF[1];
    let at = |gap: f32| {
        crate::roadster::fan_pressure(crate::roadster::skirt_leak(gap + 0.015), 1.0) * area
    };
    let (hand, lifted) = (at(0.1), at(0.3));
    println!(
        "ROADSTER fans standing: {pull:.0} N down ({dp:.0} Pa under it, spun to {spin:.2}, the skirts' gap {:.1} mm), squatting {:.1} cm, {kwh:.4} kWh drawn in 3 s ({used:.4} kWh from its battery); switched off {off}, {after:.0} N 2 s later; lifted 0.1 m, {hand:.0} N, 0.3 m, {lifted:.0} N",
        gap * 1000.0,
        squat * 100.0
    );
    let weight = 1690.0 * 9.81;
    assert!(
        pull > weight,
        "standing, they pull more than its weight: {pull:.0} N"
    );
    assert!(squat > 0.01, "it squats on its springs: {squat}");
    assert!(
        (kwh - crate::roadster::FAN_KW * 2.4 / 3600.0).abs() < 0.03,
        "about 80 kW once spun up: {kwh}"
    );
    assert!(
        used >= kwh * 0.99,
        "drawn from its battery: {used} against {kwh}"
    );
    assert!(off && after == 0.0, "B again switched them off");
    assert!(
        lifted < weight * 0.1,
        "lifted clear, next to nothing: {lifted:.0} N"
    );
}

/// Round a 30 m circle on the pad with its fans on, faster than with them off: pressed onto its
/// tyres harder, they grip harder.
#[test]
fn the_fans_take_it_round_a_corner_faster() {
    let (a_kmh, a_g, _) = skidpad(false, 30.0);
    let (b_kmh, b_g, b_down) = skidpad(true, 30.0);
    println!(
        "ROADSTER skidpad 30 m: fans off {a_kmh:.1} km/h, {a_g:.2} g; fans on {b_kmh:.1} km/h, {b_g:.2} g ({b_down:.0} N down)"
    );
    assert!(a_g > 0.8, "off, it holds the circle at all: {a_g}");
    assert!(
        b_g > a_g * 1.3,
        "on, faster round: {b_g:.2} g against {a_g:.2}"
    );
}

/// The owner: "that can self drive, but you can override". At its wheel on a street, T hands it
/// to its own driver and it drives itself round the town; the brake takes it over (it stops and
/// stays stopped as you hold it), and T hands it back and it drives on.
#[test]
fn the_roadster_drives_itself_until_you_take_it_over() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let slot = g.roadster_slot().expect("made");
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let st = g.city.streets.clone();
    let at = Vec3::new(st[0], 0.0, (st[0] + st[1]) / 2.0);
    let at = at.with_y(g.floor_at(at.x, at.z, 3.0));
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(MODEL))).unwrap();
    tune(&mut file);
    let slot = g
        .spawn_vehicle(MODEL, file, group, at, 0.0, false, None)
        .unwrap();
    for _ in 0..120 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    let steps = |g: &mut Game, secs: f32| {
        for _ in 0..(secs / DT) as usize {
            g.step();
        }
    };
    steps(&mut g, 0.5);
    let before = g.self_driving(slot);
    let p0 = g.body_at(g.vehs[slot].built.chassis);
    // T: its own driver
    g.players[0].input.autos += 1;
    steps(&mut g, 0.2);
    let handed = g.self_driving(slot);
    // (its path, as far as it went along it in 25 s, and its most speed)
    let (mut went, mut last, mut most) = (0.0f32, p0, 0.0f32);
    for _ in 0..(25.0 / DT) as usize {
        g.step();
        let p = g.body_at(g.vehs[slot].built.chassis);
        went += (p - last).with_y(0.0).length();
        most = most.max((p - last).length() / DT);
        last = p;
    }
    let still = g.self_driving(slot);
    // S held, the hand brake: taken over, stopped
    g.players[0].input.f = -1.0;
    g.players[0].input.hb = true;
    steps(&mut g, 0.2);
    let taken = !g.self_driving(slot);
    steps(&mut g, 4.0);
    let b = g.body_at(g.vehs[slot].built.chassis);
    steps(&mut g, 3.0);
    let held = (g.body_at(g.vehs[slot].built.chassis) - b)
        .with_y(0.0)
        .length();
    g.players[0].input.f = 0.0;
    g.players[0].input.hb = false;
    // T again: handed back
    g.players[0].input.autos += 1;
    steps(&mut g, 0.2);
    let back = g.self_driving(slot);
    let c = g.body_at(g.vehs[slot].built.chassis);
    steps(&mut g, 10.0);
    let on = (g.body_at(g.vehs[slot].built.chassis) - c)
        .with_y(0.0)
        .length();
    println!(
        "ROADSTER self-drive: before T {before}; handed over {handed}, {went:.0} m along its way in 25 s (at most {:.0} km/h), still itself {still}; taken over {taken}, held {held:.2} m in 3 s; handed back {back}, on {on:.0} m in 10 s",
        most * 3.6
    );
    assert!(!before, "it waits for T");
    assert!(handed && still, "T handed it over and it kept it");
    assert!(went > 100.0, "it drove itself {went:.0} m");
    assert!(taken && held < 0.3, "the brake took it over: {held:.2} m");
    assert!(back && on > 20.0, "T handed it back: {on:.0} m");
}

/// A run at the loop (`coaster.rs`): what it came in at (km/h at its foot), the highest it got
/// (m over its foot), its speed at the top if it got there (km/h), whether it came round onto the
/// lane out on its wheels, and the least its springs carried going over the top (N, all four).
#[derive(Debug)]
pub(super) struct LoopRun {
    pub entry: f32,
    pub highest: f32,
    pub top_kmh: f32,
    pub round: bool,
    pub over_top: f32,
}

/// At the wheel of a roadster on the loop's run-up 50 m short of its foot, its fans on or off,
/// driven up to `kmh` and held at it all the way round as a cruise control holds a speed, 30 s.
pub(super) fn loop_run(fans: bool, kmh: f32) -> LoopRun {
    use crate::coaster::{RUN_UP, frame, shift, size};
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let slot = g.roadster_slot().expect("made");
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let (p, h) = g.loop_start(RUN_UP - 10.0);
    let at = p.with_y(g.floor_at(p.x, p.z, 3.0));
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(MODEL))).unwrap();
    tune(&mut file);
    let slot = g
        .spawn_vehicle(MODEL, file, group, at, h, false, None)
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    g.vehs[slot].air.fans = fans;
    let floor = g.floor_at(p.x, p.z, 3.0);
    let (base, turn) = frame(floor);
    let top_y = size().0;
    let mut run = LoopRun {
        entry: f32::NAN,
        highest: 0.0,
        top_kmh: f32::NAN,
        round: false,
        over_top: f32::INFINITY,
    };
    for _ in 0..(30.0 / DT) as usize {
        let chassis = g.vehs[slot].built.chassis;
        let (at, r) = pose(&g.world, chassis).unwrap();
        let vel = Vec3::from(g.world.body(chassis).unwrap().linear_velocity());
        let speed = vel.dot(r * Vec3::Z);
        let local = turn.inverse() * (at - base);
        if run.entry.is_nan() && local.z > 0.0 {
            run.entry = speed * 3.6;
        }
        run.highest = run.highest.max(local.y);
        let upside_down = (r * Vec3::Y).y < -0.8;
        if local.y > top_y - 3.0 && upside_down {
            run.top_kmh = speed * 3.6;
            if let Ride::Car(id) = g.vehs[slot].built.vehicle {
                let c = g.world.vehicle(id).unwrap();
                let carried: f32 = (0..4)
                    .map(|i| c.wheel(i).map_or(0.0, |w| w.suspension_lambda / DT))
                    .sum();
                run.over_top = run.over_top.min(carried);
            }
        }
        if run.over_top > 0.0
            && run.over_top.is_finite()
            && local.z > 12.0
            && local.x < -shift() / 2.0
            && local.y < 1.5
            && (r * Vec3::Y).y > 0.9
        {
            run.round = true;
            break;
        }
        // (on the loop, the wheel kept to the road's middle and no brake: off the gas when it
        // runs faster than asked)
        let on_loop = local.z > 0.0 && local.y > 0.6;
        let (_, _, steer) = crate::coaster::keep_to_middle(local, turn.inverse() * (r * Vec3::Z));
        g.players[0].input.s = if local.z > -2.0 { steer } else { 0.0 };
        g.players[0].input.f =
            ((kmh / 3.6 - speed) * 0.5).clamp(if on_loop { 0.0 } else { -1.0 }, 1.0);
        g.step();
    }
    run
}

/// The owner: "then we need a vertical roller coaster-like loop to try it out on". In at 70 km/h
/// (55 on the 12 m loop; the 18 m loop's window is 60 to 80, D-145's loop fix) and held at it (kept
/// to the road's middle, off the gas but never braking on the loop), the roadster with its fans on
/// comes over the top on its wheels and round onto the lane out; with them off, at the same speed,
/// the road lets it go at the top and it falls.
#[test]
fn the_fans_take_it_round_the_loop_and_without_them_it_falls() {
    let on = loop_run(true, 70.0);
    let off = loop_run(false, 70.0);
    println!("ROADSTER loop at 70 km/h: fans on {on:?}; fans off {off:?}");
    let high = crate::coaster::size().0;
    assert!(on.round, "fans on, round: {on:?}");
    assert!(
        on.over_top > 1690.0 * 9.81 * 0.3,
        "pressed onto the road at the top: {on:?}"
    );
    assert!(!off.round, "fans off, not round: {off:?}");
    assert!(
        off.entry > 65.0 && on.entry > 65.0,
        "both came in at 70 km/h"
    );
    assert!(
        off.highest < high - 1.0 || off.top_kmh.is_nan() || off.over_top < 1.0,
        "it fell: {off:?}"
    );
}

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
    if on("fans") {
        for radius in [20.0f32, 30.0, 50.0] {
            for fans in [false, true] {
                let (kmh, g, down) = skidpad(fans, radius);
                println!(
                    "SPECS skidpad {radius} m, fans {fans}: {kmh:.1} km/h, {g:.2} g toward the middle, {down:.0} N down"
                );
            }
        }
        for fans in [false, true] {
            let mut r = rig();
            r.g.vehs[r.slot].air.fans = fans;
            for _ in 0..60 {
                r.step(0.0, 0.0);
            }
            let (mut to100, mut t) = (f32::NAN, 0.0);
            for _ in 0..(8.0 / DT) as usize {
                t += DT;
                if r.step(1.0, 0.0).kmh >= 100.0 && to100.is_nan() {
                    to100 = t;
                }
            }
            println!("SPECS launch, fans {fans}: 0 to 100 km/h {to100:.2} s");
        }
    }
    if on("loop") {
        // (`ROADSTER_LOOP_RS`: the loop built round other top radii, m, for the measure)
        let speeds = std::env::var("ROADSTER_LOOP_KMH").unwrap_or("40,55,70".into());
        let radii = std::env::var("ROADSTER_LOOP_RS").unwrap_or("12".into());
        for r in radii.split(',') {
            unsafe { std::env::set_var("LOOP_R", r) };
            for kmh in speeds.split(',').filter_map(|s| s.parse::<f32>().ok()) {
                for fans in [true, false] {
                    let run = loop_run(fans, kmh);
                    println!("SPECS loop round {r} m at {kmh} km/h, fans {fans}: {run:?}");
                }
            }
        }
        unsafe { std::env::remove_var("LOOP_R") };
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

/// A run at the loop as the owner drives it (D-145's loop fix): the roadster as it stands at its
/// home (`standing`: its standing spec, stiff springs and sticky tyres, `ready::standing_spec`) or
/// as it comes, at the wheel `aim` m left of the run-up's middle 50 m short of the foot, its fans on
/// or off, sent along at `kmh` as if driven up to it from far off, then held at it round the loop
/// as a cruise control would (kept `aim` m left of the road's middle, off the gas but never braking
/// on the loop), 30 s.
#[derive(Debug, Default)]
pub(super) struct LoopTry {
    /// Its speed as it met the foot (km/h), the highest it got (m over the foot).
    pub entry: f32,
    pub highest: f32,
    /// Over the top upside down on three wheels or more, and onto the lane out on its wheels.
    pub round: bool,
    /// Its driver still at the wheel at the end, and its motor running as it reached the lane out.
    pub aboard: bool,
    pub running_out: bool,
    /// The longest it was tipped past `CUT_TILT` with fewer than three wheels on the road, s, and
    /// the slowest it moved so tipped (m/s).
    pub tipped_most: f32,
    pub tipped_slowest: f32,
    /// Where it blew up, its driver died, was thrown or its motor stopped: (m along the way in
    /// from the foot, m up, km/h).
    pub blew: Option<(f32, f32, f32)>,
    pub died: Option<(f32, f32, f32)>,
    pub thrown: Option<(f32, f32, f32)>,
    pub stalled: Option<(f32, f32, f32)>,
    /// Its driver died at the wheel (by the crash rule, not thrown first) on its way up.
    pub died_climbing: bool,
    /// The hardest its speed changed in a tick within 4 m of the foot (m/s) and the most its
    /// springs carried there (N, all four).
    pub foot_dv: f32,
    pub foot_load: f32,
    /// What tore off it, where (m along, m up).
    pub tears: Vec<(String, f32, f32)>,
    /// The first blow (its speed changing by more than 2 m/s in a tick): (m along, m left, m up,
    /// the change, m/s); and the most of a speed over 100 km/h it lost in a quarter second, judged
    /// over the ground and by `crash_speed`, with where (m along, m up).
    pub first_blow: Option<(f32, f32, f32, f32)>,
    pub lost_flat: (f32, f32, f32),
    pub lost_floor: (f32, f32, f32),
}

pub(super) fn loop_try(fans: bool, kmh: f32, standing: bool, aim: f32) -> LoopTry {
    loop_try_at(fans, kmh, standing, aim, 0.0, 0.0)
}

/// `loop_try` coming in `angle` degrees off the run-up's line (to the right, from its left; the
/// wheel held straight), its path crossing `aim` m left of the road's middle `cross` m along the way
/// in from the foot.
pub(super) fn loop_try_at(
    fans: bool,
    kmh: f32,
    standing: bool,
    aim: f32,
    angle: f32,
    cross: f32,
) -> LoopTry {
    use crate::coaster::{RUN_UP, frame, shift, size};
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let slot = g.roadster_slot().expect("made");
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let (_, h) = g.loop_start(RUN_UP - 10.0);
    let (foot, turn0) = frame(0.0);
    let way = turn0 * Vec3::new(-angle.to_radians().sin(), 0.0, angle.to_radians().cos());
    let p = foot + turn0 * Vec3::new(aim, 0.0, cross) - way * (RUN_UP - 10.0 + cross);
    let h = h - angle;
    let at = p.with_y(g.floor_at(p.x, p.z, 3.0));
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(MODEL))).unwrap();
    tune(&mut file);
    let spec = if standing {
        crate::ready::standing_spec(MODEL)
    } else {
        None
    };
    if let Some(s) = spec {
        s.apply(&mut file);
    }
    let slot = g
        .spawn_vehicle(MODEL, file, group, at, h, false, None)
        .unwrap();
    g.vehs[slot].spec = spec;
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    g.vehs[slot].air.fans = fans;
    for _ in 0..40 {
        g.step();
    }
    let (base, turn) = frame(g.floor_at(p.x, p.z, 3.0));
    let top_y = size().0;
    {
        let veh = &g.vehs[slot];
        let v = way * kmh / 3.6;
        let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
            .chain(veh.built.panels.iter().map(|p| p.body))
            .chain(veh.seat.as_ref().map(|s| s.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity(v.into());
            }
        }
    }
    let mut run = LoopTry {
        entry: f32::NAN,
        ..Default::default()
    };
    let chassis = g.vehs[slot].built.chassis;
    let mut last_v = Vec3::from(g.world.body(chassis).unwrap().linear_velocity());
    let mut welded: Vec<bool> = g.vehs[slot]
        .built
        .panels
        .iter()
        .map(|p| p.weld.is_some())
        .collect();
    let (mut over_top, mut climbing, mut tipped) = (false, true, 0.0f32);
    let (mut flats, mut floors) = (VecDeque::new(), VecDeque::new());
    for _ in 0..(30.0 / DT) as usize {
        let (at, r) = pose(&g.world, chassis).unwrap();
        let vel = Vec3::from(g.world.body(chassis).unwrap().linear_velocity());
        let speed = vel.dot(r * Vec3::Z);
        let local = turn.inverse() * (at - base);
        let here = (local.z, local.y, speed * 3.6);
        let dv = (vel - last_v).length();
        last_v = vel;
        if run.first_blow.is_none() && dv > 2.0 {
            run.first_blow = Some((local.z, local.x, local.y, dv));
        }
        for (q, now, worst) in [
            (&mut flats, vel.with_y(0.0).length(), &mut run.lost_flat),
            (
                &mut floors,
                crate::ignition::crash_speed(vel, r),
                &mut run.lost_floor,
            ),
        ] {
            q.push_back(now);
            if q.len() > 15 {
                q.pop_front();
            }
            let was = q.iter().copied().fold(0.0f32, f32::max);
            if was > 100.0 / 3.6 && 1.0 - now / was > worst.0 {
                *worst = (1.0 - now / was, local.z, local.y);
            }
        }
        let (wheels, carried) = match g.vehs[slot].built.vehicle {
            Ride::Car(id) => {
                let c = g.world.vehicle(id).unwrap();
                (
                    (0..4)
                        .filter(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                        .count(),
                    (0..4)
                        .map(|i| c.wheel(i).map_or(0.0, |w| w.suspension_lambda / DT))
                        .sum::<f32>(),
                )
            }
            _ => (0, 0.0),
        };
        if local.z.abs() < 4.0 && local.y < 1.0 {
            run.foot_dv = run.foot_dv.max(dv);
            run.foot_load = run.foot_load.max(carried);
        }
        if run.entry.is_nan() && local.z > 0.0 {
            run.entry = speed * 3.6;
        }
        // (on its way up until it first stops rising)
        if local.y + 0.5 < run.highest {
            climbing = false;
        }
        run.highest = run.highest.max(local.y);
        for (j, p) in g.vehs[slot].built.panels.iter().enumerate() {
            if welded.get(j).copied().unwrap_or(false) && p.weld.is_none() {
                welded[j] = false;
                run.tears.push((
                    p.id.clone(),
                    (local.z * 10.0).round() / 10.0,
                    (local.y * 10.0).round() / 10.0,
                ));
            }
        }
        if run.blew.is_none() && g.vehs[slot].burning {
            run.blew = Some(here);
        }
        if run.thrown.is_none() && matches!(g.players[0].mode, Mode::Thrown { .. }) {
            run.thrown = Some(here);
        }
        if run.died.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            run.died = Some(here);
            run.died_climbing = climbing && run.thrown.is_none();
        }
        if run.stalled.is_none() && !g.vehs[slot].ign.running() {
            run.stalled = Some(here);
        }
        let tilt = (r * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees();
        tipped = if tilt > crate::ignition::CUT_TILT && wheels < 3 {
            tipped + DT
        } else {
            0.0
        };
        run.tipped_most = run.tipped_most.max(tipped);
        if tipped > 0.0 && (run.tipped_slowest == 0.0 || vel.length() < run.tipped_slowest) {
            run.tipped_slowest = vel.length();
        }
        if (r * Vec3::Y).y < -0.8 && local.y > top_y - 3.0 && wheels >= 3 {
            over_top = true;
        }
        if over_top
            && local.z > 12.0
            && local.x < -shift() / 2.0
            && local.y < 1.5
            && (r * Vec3::Y).y > 0.9
        {
            run.round = true;
            run.running_out = g.vehs[slot].ign.running();
            break;
        }
        let on_loop = local.z > 0.0 && local.y > 0.6;
        let (_, _, steer) = crate::coaster::keep_to_middle(local, turn.inverse() * (r * Vec3::Z));
        g.players[0].input.s = if angle == 0.0 {
            (steer - 0.35 * aim).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        g.players[0].input.f =
            ((kmh / 3.6 - speed) * 0.5).clamp(if on_loop { 0.0 } else { -1.0 }, 1.0);
        g.step();
    }
    run.aboard = matches!(g.players[0].mode, Mode::Drive { .. });
    run
}

/// The owner, 2026-11-14: "aw i couldnt get the roadster to do the loop (thats what ive been
/// waiting to try). maybe the roadster got lowered? it hits the ramp and immediately explodes lol".
/// The roadster as it stands at its home (its standing spec), its fans on, in at 60, 65 and 70 km/h,
/// inside the 18 m loop's window: over the top on its wheels and round onto the lane out, its
/// driver at the wheel all the way, nothing blown up, and its motor still running on the lane out
/// (a moment's skip off the road is not lying on its side, D-96's addition).
#[test]
fn the_standing_roadster_comes_round_the_loop_on_its_fans() {
    for kmh in [60.0f32, 65.0, 70.0] {
        let run = loop_try(true, kmh, true, 0.0);
        println!("ROADSTER standing spec, fans on, {kmh} km/h: {run:?}");
        assert!(run.entry > kmh - 5.0, "in at {kmh}: {run:?}");
        assert!(run.round && run.aboard, "round with its driver: {run:?}");
        assert!(
            run.running_out,
            "its motor running on the lane out: {run:?}"
        );
        assert!(
            run.blew.is_none() && run.died.is_none() && run.thrown.is_none(),
            "{run:?}"
        );
    }
}

/// Into the loop at 130 km/h, twice its window: the loop's wall is no ram and no crash (D-30's ram
/// and D-77's crash judged on `ignition::crash_speed`). Before, the speed over the ground fell away
/// as it turned upward and it blew up on the wall; now whatever happens to it there is physics (its
/// springs on their stops, its body dragging on the road, its driver thrown by a blow), and it never
/// blows up, nor does its driver die at the wheel on the way up.
#[test]
fn into_the_loop_at_130_it_does_not_blow_up() {
    for fans in [true, false] {
        let run = loop_try(fans, 130.0, true, 0.0);
        println!("ROADSTER standing spec, fans {fans}, 130 km/h: {run:?}");
        assert!(run.entry > 120.0, "in at 130: {run:?}");
        assert!(run.blew.is_none(), "blew up: {run:?}");
        assert!(
            !run.died_climbing,
            "died at the wheel on the way up: {run:?}"
        );
    }
}

/// The owner, of the 12 m loop: "i barely got in the loop at all when it exploded, i was like 5-10
/// degrees off flat, barely anything". There, 10 to 12 m along, the loop's own lane out runs 1.5 m to
/// the right of the way up with its edge at a car's height (on the 18 m loop, 18 to 20 m along; 6 m
/// to the right since D-145's addition widened the gap): a car coming in 30° off the run-up's line
/// drives into it. That is a real crash, not the loop's
/// wall read as one: it loses most of its speed along its floor in a quarter second and blows up as
/// any car rammed so does (D-30). Straight in it does not (`into_the_loop_at_130_it_does_not_blow_up`).
#[test]
fn into_the_loops_lane_out_from_the_side_is_a_real_crash() {
    let run = loop_try_at(true, 130.0, true, 0.0, 30.0, 0.0);
    println!("ROADSTER 30° off the run-up at 130 km/h, fans on: {run:?}");
    let blow = run.first_blow.expect("it struck something");
    assert!(
        blow.1 < -crate::coaster::WIDTH / 2.0 - 1.0,
        "it struck the lane out, beside the way up: {run:?}"
    );
    assert!(
        run.blew.is_some() && run.lost_floor.0 > 0.5,
        "a real crash blows it up: {run:?}"
    );
}

/// `cargo test -p play --release loop_window -- --ignored --nocapture`: `loop_try` over speeds
/// (`LOOP_KMH`, km/h, commas), fans (`LOOP_FANS`, 1 and 0), aims (`LOOP_AIM`, m) and the standing
/// spec or none (`LOOP_STAND`, 1 and 0); `LOOP_R` makes the loop that size round its top.
#[test]
#[ignore = "a measure"]
fn loop_window() {
    let list = |k: &str, or: &str| -> Vec<String> {
        std::env::var(k)
            .unwrap_or(or.into())
            .split(',')
            .map(String::from)
            .collect()
    };
    for stand in list("LOOP_STAND", "1") {
        for aim in list("LOOP_AIM", "0") {
            for fans in list("LOOP_FANS", "1,0") {
                for kmh in list("LOOP_KMH", "40,55,70,90,110,130") {
                    let (fans, kmh, aim) =
                        (fans == "1", kmh.parse().unwrap(), aim.parse().unwrap());
                    let num = |k: &str| std::env::var(k).ok().and_then(|s| s.parse().ok());
                    let (angle, cross) = (
                        num("LOOP_ANGLE").unwrap_or(0.0),
                        num("LOOP_CROSS").unwrap_or(0.0),
                    );
                    let r = loop_try_at(fans, kmh, stand == "1", aim, angle, cross);
                    println!("LOOP standing {stand} aim {aim} fans {fans} kmh {kmh}: {r:?}");
                }
            }
        }
    }
}

/// The loop's site (D-145's loop fix, run with `PLAY_NO_LOOP=1`): rays down over its footprint, its
/// run-up and its lane out and the gantry's columns, nothing met above the ground; and how far its
/// corners are inside the highway's inner edge.
#[test]
#[ignore = "a measure: PLAY_NO_LOOP=1 cargo test -p play --release loop_site -- --ignored --nocapture"]
fn loop_site() {
    use crate::coaster::{RUN_OUT, RUN_UP, WIDTH, shift, size};
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    let (base, turn) = crate::coaster::frame(0.0);
    let h0 = g.city.half + city::HW_VERGE;
    let (_, _, top_z) = size();
    let end = 2.0 * top_z + RUN_OUT;
    let (mut met, mut highest) = (Vec::new(), 0.0f32);
    // (across from 1 m outside the gantry's column past the lane out to 8 m left of the middle)
    let right = -(shift() + WIDTH / 2.0 + 3.0).ceil() as i32;
    for iz in (-RUN_UP as i32 - 2)..=(end as i32 + 1) {
        for ix in right..=8 {
            let q = base + turn * Vec3::new(ix as f32, 0.0, iz as f32);
            let ray = oxijolt::RayCast::new(
                RVec3::new(q.x, 45.0, q.z),
                oxijolt::Vec3::new(0.0, -50.0, 0.0),
            );
            let Some(hit) = g.world.cast_ray(&ray, &QueryFilter::new()).ok().flatten() else {
                continue;
            };
            let y = 45.0 - 50.0 * hit.fraction;
            highest = highest.max(y);
            if y > 0.08 {
                met.push(format!("({ix},{iz}) {y:.2}"));
            }
        }
    }
    let corners = [
        (WIDTH / 2.0, -RUN_UP),
        (-shift() - WIDTH / 2.0, end),
        (-shift() - WIDTH / 2.0 - 2.1, top_z),
    ];
    let inside: Vec<String> = corners
        .iter()
        .map(|&(x, z)| {
            let q = base + turn * Vec3::new(x, 0.0, z);
            format!("({x:.1},{z:.1}) {:.1}", -city::out_of(q, h0))
        })
        .collect();
    println!(
        "LOOP SITE foot {base}, lane out ends {end:.1} m on; the ground at most {highest:.3} m; inside the highway's inner edge by {inside:?}; met above the ground: {} {:?}",
        met.len(),
        met
    );
    assert!(met.is_empty());
}

/// A sedan driven at `kmh` into a wall, nose first (`heading` 0) or sliding sideways into it (90):
/// whether it blew up and whether its driver died (D-30, D-77; `CRASH_FLAT=1` judges them on the
/// speed over the ground alone, as before D-145's loop fix).
fn wall_crash(kmh: f32, heading: f32) -> (bool, bool) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(6.0, 1.5, 0.5)).unwrap(),
            &BodySettings::new_static().position(RVec3::new(1000.0, 1.5, -300.0)),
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
        Vec3::new(1000.0, 0.0, -310.0),
        heading,
        false,
        None,
    )
    .unwrap();
    g.enter_running(0, slot).expect("in");
    for _ in 0..20 {
        g.step();
    }
    let v = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .chain(v.seat.as_ref().map(|s| s.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
        }
    }
    for _ in 0..120 {
        g.step();
    }
    (
        g.vehs[slot].burning,
        matches!(g.players[0].mode, Mode::Dead { .. }),
    )
}

#[test]
#[ignore = "a measure: cargo test -p play --release wall_crashes -- --ignored --nocapture"]
fn wall_crashes() {
    for heading in [0.0f32, 90.0] {
        for kmh in [40.0f32, 60.0, 80.0, 100.0, 130.0] {
            let (blew, dead) = wall_crash(kmh, heading);
            println!("WALL heading {heading} at {kmh} km/h: blew up {blew}, driver dead {dead}");
        }
    }
}

/// The owner: "maybe the roadster got lowered?". The roadster at rest on the loop's run-up, as it
/// comes and with its standing spec, its fans off and on: its floor pan's underside over the road
/// (m) and its springs' least length (m).
#[test]
#[ignore = "a measure: cargo test -p play --release roadster_ride_height -- --ignored --nocapture"]
fn roadster_ride_height() {
    for standing in [false, true] {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.step();
        let slot = g.roadster_slot().expect("made");
        let group = g.vehs[slot].group;
        g.despawn_vehicle(slot);
        let (p, h) = g.loop_start(crate::coaster::RUN_UP - 10.0);
        let floor = g.floor_at(p.x, p.z, 3.0);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(MODEL))).unwrap();
        tune(&mut file);
        let spec = standing
            .then(|| crate::ready::standing_spec(MODEL))
            .flatten();
        if let Some(s) = spec {
            s.apply(&mut file);
        }
        let half = file.chassis.size[1] / 2.0;
        let slot = g
            .spawn_vehicle(MODEL, file, group, p.with_y(floor), h, false, None)
            .unwrap();
        g.enter_running(0, slot).expect("in it");
        for fans in [false, true] {
            g.vehs[slot].air.fans = fans;
            for _ in 0..180 {
                g.step();
            }
            let (at, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let least = match g.vehs[slot].built.vehicle {
                Ride::Car(id) => {
                    let c = g.world.vehicle(id).unwrap();
                    (0..4)
                        .map(|i| c.wheel(i).map_or(1.0, |w| w.suspension_length))
                        .fold(1.0f32, f32::min)
                }
                _ => 0.0,
            };
            println!(
                "RIDE standing spec {standing}, fans {fans}: floor pan's underside {:.3} m over the road, springs at least {least:.3} m",
                at.y - half - floor
            );
        }
    }
}
