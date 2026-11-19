//! The work trucks (D-118; the owner: "toyota hilux pickup (not fast, but nearly indestructible)"
//! and "windowless cargo van"), measured as the game drives them against the sedan, the police
//! car and the dually: their weight and springs, their pace, their turns and kerbs, their crashes,
//! zombies at them, the van's doors and riders in its back, and what they cost. The measures are
//! ignored and print; `WORK_MODELS=pickup,van,sedan` picks the models for those that take it.

use super::busroll::{Run, at_the_wheel, kerb_strike, show, turn};
use super::*;

/// The models a measure runs on (`WORK_MODELS`, or `default`).
fn models(default: &str) -> Vec<String> {
    std::env::var("WORK_MODELS")
        .unwrap_or(default.into())
        .split(',')
        .map(String::from)
        .collect()
}

/// Where a vehicle's weight is, standing on a floor of its own as the game tunes it: its mass, its
/// centre's height, the chassis's share, each wheel's spring and whether it is on its stop.
struct Weight {
    mass: f32,
    centre: f32,
    chassis: f32,
    frame_up: f32,
    springs: Vec<(f32, bool)>,
    carried: f32,
}

fn weight_of(g: &Game, slot: usize) -> Weight {
    let v = &g.vehs[slot];
    let (cp, cr) = pose(&g.world, v.built.chassis).unwrap();
    let cm = g.world.body(v.built.chassis).unwrap().mass().unwrap();
    let chassis_com = cp + cr * Vec3::from(v.file.chassis.centre_of_mass);
    let mut parts: Vec<(f32, Vec3)> = vec![(cm, chassis_com)];
    for p in v.built.panels.iter().filter(|p| p.weld.is_some()) {
        let Ok(b) = g.world.body(p.body) else {
            continue;
        };
        if let Some(m) = b.mass() {
            parts.push((m, Vec3::from(b.position())));
        }
    }
    let mass: f32 = parts.iter().map(|p| p.0).sum();
    let centre = parts.iter().map(|p| p.0 * p.1.y).sum::<f32>() / mass;
    let mut springs = Vec::new();
    let mut carried = 0.0;
    if let Ride::Car(id) = v.built.vehicle
        && let Ok(c) = g.world.vehicle(id)
    {
        for i in 0..c.wheel_count() {
            if let Some(w) = c.wheel(i) {
                springs.push((w.suspension_length, w.hit_hard_point));
                carried += w.suspension_lambda / DT;
            }
        }
    }
    Weight {
        mass,
        centre,
        chassis: cm,
        frame_up: cp.y,
        springs,
        carried,
    }
}

/// Each model's weight and springs, standing (`WORK_MODELS`).
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_weight -- --ignored --nocapture"]
fn workcars_weight() {
    for m in models("pickup,van,sedan,dually") {
        let (g, slot) = at_the_wheel(&m);
        let w = weight_of(&g, slot);
        let springs: Vec<String> = w
            .springs
            .iter()
            .map(|(l, stop)| format!("{l:.3}{}", if *stop { " STOP" } else { "" }))
            .collect();
        let f = &g.vehs[slot].file.wheels;
        println!(
            "WEIGHT {m}: {:.0} kg (the chassis {:.0}), its centre {:.3} m up, the frame's middle {:.3} m up; springs {springs:?} of {:.2} to {:.2} m; they carry {:.1} kN of {:.1} kN",
            w.mass,
            w.chassis,
            w.centre,
            w.frame_up,
            f.suspension[0],
            f.suspension[1],
            w.carried / 1000.0,
            w.mass * GRAVITY / 1000.0
        );
    }
}

// ------------------------------------------------------------------------------------- the pace

/// Mass, 0 to 60 and 100 km/h, the top and the stop from 50 km/h of each model as the game drives
/// it on the 3 km floor (smallcars' `run_up`, `stop_from`).
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_pace -- --ignored --nocapture"]
fn workcars_pace() {
    for m in models("pickup,van,sedan,police,dually") {
        let mass = {
            let (g, slot) = at_the_wheel(&m);
            weight_of(&g, slot).mass
        };
        let (t60, t100, top) = super::smallcars::run_up(&m);
        let (stop, secs) = super::smallcars::stop_from(&m, 50.0);
        println!(
            "PACE {m}: {mass:.0} kg; 0-60 km/h {t60:.2} s, 0-100 {t100:.2} s, top {top:.1} km/h; from 50 km/h stopped in {stop:.2} m, {secs:.2} s"
        );
    }
}

// ---------------------------------------------------------------- springs, turns, shared grip

/// D-110's grip table (`grip::measure`) for each model at the shared-grip setting 0 and 2: its
/// wheels on their stops running straight at 60 and the most in the held turn, its tilt there, and
/// every manoeuvre.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_grip -- --ignored --nocapture"]
fn workcars_grip() {
    for m in models("pickup,van,sedan") {
        let m: &'static str = Box::leak(m.into_boxed_str());
        for shared in [false, true] {
            let g = super::grip::measure(m, shared);
            println!(
                "GRIP {m} {}: {}",
                if shared { "2" } else { "0" },
                super::grip::fmt_grip(&g)
            );
        }
    }
}

/// The turns a keyboard driver makes (D held 6 s at 30, 40 and 50 km/h), the lock asked for rising
/// (busroll's `ramp`) at 0.3 and the whole lock, and kerbs struck as the town's: driven at it at
/// 30 and 50 km/h at 15 and 30 degrees, slid sideways into it at 10, 20 and 30.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_tip -- --ignored --nocapture"]
fn workcars_tip() {
    for m in models("van,pickup,sedan") {
        for kmh in [30.0, 40.0, 50.0] {
            let r: Run = turn(&m, kmh, 1.0, 6.0);
            println!("TIP {m} D held 6 s at {kmh} km/h: {}", show(&r));
        }
        for s in [0.3, 1.0] {
            let r = super::busroll::ramp(&m, s, 90.0);
            println!("TIP {m} the wheel at {s}, the speed rising: {}", show(&r));
        }
        for (kmh, angle, slide) in [
            (30.0, 15.0, false),
            (30.0, 30.0, false),
            (50.0, 15.0, false),
            (50.0, 30.0, false),
            (10.0, 90.0, true),
            (20.0, 90.0, true),
            (30.0, 90.0, true),
        ] {
            let (most, rolled, off) = kerb_strike(&m, kmh, angle, slide);
            println!(
                "KERB {m} {} at {kmh} km/h{}: tilted {most:.1}° at most, a wheel off {off:.2} s at most, rolled {rolled}",
                if slide {
                    "slid sideways into it"
                } else {
                    "driven at it"
                },
                if slide {
                    String::new()
                } else {
                    format!(" at {angle}°")
                }
            );
        }
    }
}

// ------------------------------------------------------------------------------------ crashes

/// Into a wall as `into_a_wall` has it (2 s, nobody in it): the hardest slowing, what crushed and
/// how far, its frame ends' bends, what came off and what let go.
fn wall_line(m: &str, kmh: f32, offset: f32) -> String {
    let w = super::into_a_wall(&repo_root().join(vehicle::model_path(m)), kmh, offset, 0.0);
    let crushed: Vec<String> = w
        .crushed
        .iter()
        .filter(|(_, c)| *c > 0.005)
        .map(|(id, c)| format!("{id} {c:.2}"))
        .collect();
    let frame: Vec<String> = w
        .frame
        .iter()
        .map(|(id, d)| format!("{id} {d:.1}°"))
        .collect();
    format!(
        "{:.1} g; crushed {crushed:?}; frame {frame:?}; bonnet up {:.2} m; off {:?}; let go {:?}",
        w.g, w.bonnet, w.lost, w.released
    )
}

/// What a hit into a wall in the game's own world left of how it drives: on the fishtail pad, the
/// wall set up ahead, the car sent into it at `kmh` with nobody in it (the wall's edge `offset` m
/// across it, 0 square on), 5 s; then its driver back in, the engine running, in first, and W held
/// 4 s with the wheel straight.
#[derive(Debug, Default, Clone)]
struct GameHit {
    peak_g: f32,
    lost: Vec<String>,
    /// The engine's power left (play's `damage`), the front and back wheels' turn against how they
    /// were built (deg, left +), its frame's front end's bend (deg: aside, up).
    engine: f32,
    toe: (f32, f32),
    frame: (f32, f32),
    /// W held 4 s from a standstill: how far it went, how far it turned (deg), its speed at the end
    /// (km/h).
    went: f32,
    turned: f32,
    reached: f32,
}

fn game_hit(model: &'static str, kmh: f32, offset: f32) -> GameHit {
    use super::fishtail::Rig;
    let mut r = Rig::new(model);
    let mut c = GameHit::default();
    if kmh > 0.0 {
        let (p, heading, _) = r.pose();
        assert!(heading.abs() < 0.01, "facing +z");
        let nose = r.g.vehs[r.slot].bounds.1.z;
        let reach = nose + (kmh / 3.6) * 0.15;
        let wx = if offset == 0.0 { 0.0 } else { offset - 4.0 };
        let wall =
            r.g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 1.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(p.x + wx, 1.5, p.z + reach + 1.0))
                        .friction(0.8),
                )
                .unwrap();
        // (out of it first: a hit that takes 40 km/h off in a quarter second kills its driver,
        // D-77; back in after, as trackbend's measure does)
        let slot = r.slot;
        r.g.exit_vehicle(0);
        let v = &r.g.vehs[slot];
        let ids: Vec<String> = v.built.panels.iter().map(|p| p.id.clone()).collect();
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = r.g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
            }
        }
        let mut speeds: VecDeque<f32> = VecDeque::new();
        for _ in 0..300 {
            r.g.step();
            let vz =
                r.g.world
                    .body(r.g.vehs[slot].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).z);
            speeds.push_back(vz);
            if speeds.len() > 4 {
                speeds.pop_front();
                c.peak_g = c.peak_g.max((speeds[0] - speeds[3]) / (3.0 * DT) / GRAVITY);
            }
        }
        let on: Vec<String> = r.g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .map(|p| p.id.clone())
            .collect();
        c.lost = ids.into_iter().filter(|id| !on.contains(id)).collect();
        let _ = r.g.world.remove_body(wall);
        r.g.enter_running(0, slot).expect("back in");
        r.slot = match r.g.players[0].mode {
            Mode::Drive { veh } => veh,
            _ => panic!("not driving"),
        };
        let gear = r.gear();
        if gear > 1 {
            r.g.players[0].input.downs += (gear - 1) as u32;
        }
        for _ in 0..60 {
            r.step(0.0, 0.0);
        }
    }
    let v = &r.g.vehs[r.slot];
    c.engine = v.engine;
    if let Some(q) = v
        .built
        .panels
        .iter()
        .find(|p| p.id == "frame_front")
        .and_then(|p| p.bent(&r.g.world))
    {
        let (yaw, pitch, _) = q.to_euler(glam::EulerRot::YXZ);
        c.frame = (yaw.to_degrees(), pitch.to_degrees());
    }
    c.toe = wheels_turned(&mut r);
    let (p0, h0, _) = r.pose();
    for _ in 0..(4.0 / DT) as u32 {
        let t = r.step(1.0, 0.0);
        c.reached = t.kmh;
    }
    let (p1, h1, _) = r.pose();
    c.went = (p1 - p0).with_y(0.0).length();
    let mut d = h1 - h0;
    while d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    while d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    c.turned = d.to_degrees();
    c
}

/// A Jolt car's front and back wheels' turn against how they were built (deg, left +; each pair's
/// mean).
fn wheels_turned(r: &mut super::fishtail::Rig) -> (f32, f32) {
    let v = &r.g.vehs[r.slot];
    let Ride::Car(id) = v.built.vehicle else {
        return (0.0, 0.0);
    };
    let base = v.wheels0.clone();
    let Ok(c) = r.g.world.vehicle_mut(id) else {
        return (0.0, 0.0);
    };
    let (mut front, mut rear) = ((0.0f32, 0), (0.0f32, 0));
    for (i, (p0, f0)) in base.iter().enumerate() {
        let Some((_, f, _)) = c.wheel_geometry(i as u32) else {
            continue;
        };
        let f = Vec3::from(f);
        let a = (f0.cross(f).y).atan2(f0.dot(f)).to_degrees();
        let s = if p0.z > 0.0 { &mut front } else { &mut rear };
        s.0 += a;
        s.1 += 1;
    }
    (
        front.0 / front.1.max(1) as f32,
        rear.0 / rear.1.max(1) as f32,
    )
}

fn fmt_hit(h: &GameHit) -> String {
    format!(
        "{:.1} g, off {:?}; engine {:.0}%, front wheels {:+.2}°, back {:+.2}°, frame aside {:+.1}° up {:+.1}°; W 4 s: {:.1} m, turned {:+.1}°, {:.1} km/h",
        h.peak_g,
        h.lost,
        h.engine * 100.0,
        h.toe.0,
        h.toe.1,
        h.frame.0,
        h.frame.1,
        h.went,
        h.turned,
        h.reached
    )
}

/// Each model into a wall (`WORK_KMH`, 30, 50 and 80 km/h) square on and half on, as
/// `into_a_wall` has it and in the game's world, then driven; and fresh, driven the same.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_walls -- --ignored --nocapture"]
fn workcars_walls() {
    let speeds: Vec<f32> = std::env::var("WORK_KMH").map_or(vec![30.0, 50.0, 80.0], |s| {
        s.split(',').filter_map(|x| x.parse().ok()).collect()
    });
    for m in models("pickup,sedan,police,dually,van") {
        let m: &'static str = Box::leak(m.into_boxed_str());
        println!("WALL {m} fresh: {}", fmt_hit(&game_hit(m, 0.0, 0.0)));
        for &kmh in &speeds {
            for (offset, how) in [(0.0, "square"), (0.01, "half on")] {
                println!(
                    "WALL {m} {kmh} km/h {how}, alone: {}",
                    wall_line(m, kmh, offset)
                );
                println!(
                    "WALL {m} {kmh} km/h {how}, in the game: {}",
                    fmt_hit(&game_hit(m, kmh, offset))
                );
            }
        }
    }
}

/// A car in `target`'s left side: `target` parked broadside on a floor of its own, a sedan sent
/// square into the middle of its left side at `kmh`, nobody in either; 3 s. The target's hardest
/// slowing (three ticks), its most tilt, how far it was shoved, what came off it and what let go,
/// its most turned hinge, and what came off the sedan.
fn side_hit(target: &'static str, kmh: f32) -> String {
    let mut g = crate::windows::tests::far(1);
    g.step();
    let place = |g: &mut Game, model: &str, at: Vec3, heading: f32, skip: Option<usize>| {
        let slot = g
            .vehs
            .iter()
            .enumerate()
            .position(|(i, v)| v.model == model && Some(i) != skip)
            .expect(model);
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, at, heading, false, None)
            .unwrap()
    };
    let t = place(&mut g, target, Vec3::new(1000.0, 0.0, 0.0), 90.0, None);
    let half = g.vehs[t].bounds.1.x;
    let car = place(
        &mut g,
        "sedan",
        Vec3::new(1000.0, 0.0, -half - 2.3 - 1.0),
        0.0,
        Some(t),
    );
    for _ in 0..60 {
        g.step();
    }
    // (the sedan off its hand brake, rolling at the speed)
    let v = &g.vehs[car];
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
        }
    }
    g.vehs[car]
        .built
        .set_input(&mut g.world, DriverInput::default());
    // (`WORK_NOBRAKE`: the target's hand brake off, for a comparison; parked, it is on, D-53)
    if std::env::var("WORK_NOBRAKE").is_ok() {
        g.vehs[t]
            .built
            .set_input(&mut g.world, DriverInput::default());
    }
    let ids_t: Vec<String> = g.vehs[t]
        .built
        .panels
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let ids_c: Vec<String> = g.vehs[car]
        .built
        .panels
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let latched: Vec<String> = g.vehs[t]
        .built
        .panels
        .iter()
        .filter(|p| p.latch.is_some())
        .map(|p| p.id.clone())
        .collect();
    let start = g.body_at(g.vehs[t].built.chassis);
    let (mut peak, mut tilt, mut swung) = (0.0f32, 0.0f32, (String::new(), 0.0f32));
    let mut vels: VecDeque<Vec3> = VecDeque::new();
    for _ in 0..180 {
        g.step();
        let b = g.world.body(g.vehs[t].built.chassis).unwrap();
        let vel = Vec3::from(b.linear_velocity());
        tilt = tilt.max(
            (Quat::from(b.rotation()) * Vec3::Y)
                .angle_between(Vec3::Y)
                .to_degrees(),
        );
        vels.push_back(vel);
        if vels.len() > 4 {
            vels.pop_front();
            peak = peak.max((vels[3] - vels[0]).length() / (3.0 * DT) / GRAVITY);
        }
        for p in &g.vehs[t].built.panels {
            let a = p.turned(&g.world).abs().to_degrees();
            if a > swung.1 {
                swung = (p.id.clone(), a);
            }
        }
        if std::env::var("WORK_TRACE").is_ok() && g.tick % 6 == 0 {
            let (tp, tr) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
            let (cp, cr) = pose(&g.world, g.vehs[car].built.chassis).unwrap();
            // (the target's left is toward the sedan: its left up is rolling away from it)
            let left_up = (tr * Vec3::X).y.asin().to_degrees();
            println!(
                "  trace t {:.2}: target at {:.2?} its left up {left_up:.1}°; the sedan's nose at {:.2?} pitched {:.1}°",
                g.tick as f32 * DT,
                tp,
                cp + cr * Vec3::Z * 2.2,
                (cr * Vec3::Z).y.asin().to_degrees()
            );
        }
    }
    let lost = |g: &Game, slot: usize, ids: &[String]| -> Vec<String> {
        let on: Vec<&str> = g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .map(|p| p.id.as_str())
            .collect();
        ids.iter()
            .filter(|id| !on.contains(&id.as_str()))
            .cloned()
            .collect()
    };
    let let_go: Vec<String> = latched
        .iter()
        .filter(|id| {
            g.vehs[t]
                .built
                .panels
                .iter()
                .any(|p| &p.id == *id && p.latch.is_none())
        })
        .cloned()
        .collect();
    let shoved = (g.body_at(g.vehs[t].built.chassis) - start)
        .with_y(0.0)
        .length();
    format!(
        "{peak:.1} g, tilted {tilt:.1}°, shoved {shoved:.2} m; off it {:?}; let go {let_go:?}; most turned {} {:.0}°; off the sedan {:?}",
        lost(&g, t, &ids_t),
        swung.0,
        swung.1,
        lost(&g, car, &ids_c)
    )
}

/// A sedan into each model's left side at 40 and 60 km/h.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_side -- --ignored --nocapture"]
fn workcars_side() {
    for m in models("pickup,sedan,police,dually,van") {
        let m: &'static str = Box::leak(m.into_boxed_str());
        for kmh in [40.0, 60.0] {
            println!(
                "SIDE a sedan into the {m} at {kmh} km/h: {}",
                side_hit(m, kmh)
            );
        }
    }
}

// ------------------------------------------------------------------------------------- the cost

/// The server's step with each model driven on the pad, full gas and the wheel swinging, 11 s (the
/// first second left out), the town and its horde about it; its bodies and drawn things.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_cost -- --ignored --nocapture"]
fn workcars_cost() {
    for m in models("sedan,pickup,van,sedan") {
        let m: &'static str = Box::leak(m.into_boxed_str());
        let mut rig = super::fishtail::Rig::new(m);
        let mut ms: Vec<f64> = Vec::new();
        for i in 0..660 {
            let s = ((i as f32) * DT * 0.8).sin() * 0.3;
            let now = std::time::Instant::now();
            rig.step(1.0, s);
            if i >= 60 {
                ms.push(now.elapsed().as_secs_f64() * 1000.0);
            }
        }
        ms.sort_by(|a, b| a.total_cmp(b));
        let median = ms[ms.len() / 2];
        let slow = ms[ms.len() * 9 / 10];
        let v = &rig.g.vehs[rig.slot];
        println!(
            "COST {m}: the step's median {median:.2} ms, its 90th {slow:.2} ms; {} bodies, {} drawn things",
            1 + v.built.panels.len(),
            v.objs.len()
        );
    }
}

// ---------------------------------------------------------------------------------- the van

/// The van parked on a floor of its own at x = 1000 facing +z, `n` players on foot: the game and
/// its slot.
fn van_alone(n: usize) -> (Game, usize) {
    alone("van", n)
}

/// `model` parked on a floor of its own at x = 1000 facing +z, `n` players on foot (out of it).
fn alone(model: &str, n: usize) -> (Game, usize) {
    let mut g = crate::windows::tests::far(n);
    g.step();
    let slot = g.vehs.iter().position(|v| v.model == model).expect(model);
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(1000.0, 0.0, 0.0),
            0.0,
            false,
            None,
        )
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    (g, slot)
}

/// A point in vehicle `slot`'s frame, in the world.
fn in_frame(g: &Game, slot: usize, l: Vec3) -> Vec3 {
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    p + r * l
}

/// Player `k` stood at `at` in vehicle `slot`'s frame (feet at `at.y` over its frame's middle),
/// facing its nose.
fn stand_on(g: &mut Game, slot: usize, k: usize, at: Vec3) {
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let feet = p + r * at;
    let cid = g.players[k].character.unwrap();
    let _ = g.world.character_mut(cid).unwrap().set_position(v3(feet));
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    let fwd = r * Vec3::Z;
    g.players[k].input.yaw = (-fwd.x).atan2(-fwd.z);
    g.players[k].vel = Vec3::ZERO;
}

/// Player `k` stood on the ground at `at` (the world's x and z), still.
fn on_ground(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.unwrap();
    let y = g.floor_at(at.x, at.z, 2.0);
    let _ = g
        .world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(at.x, y + 0.05, at.z));
    g.players[k].vel = Vec3::ZERO;
    for _ in 0..10 {
        g.step();
    }
}

/// Player `k`'s feet in vehicle `slot`'s frame.
fn feet_in(g: &Game, slot: usize, k: usize) -> Vec3 {
    let cid = g.players[k].character.unwrap();
    let at = Vec3::from(g.world.character(cid).unwrap().position());
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    r.inverse() * (at - p)
}

/// E pressed by player `k`, then `ticks` steps.
fn press_e(g: &mut Game, k: usize, ticks: u32) {
    g.players[k].input.act += 1;
    g.step();
    // (a way in or out along a path walked to its end, D-193)
    g.settle_transits();
    for _ in 1..ticks {
        g.step();
    }
}

/// The turn of each of van `slot`'s doors' hinges, degrees (the side door, the back pair).
fn door_angles(g: &Game, slot: usize) -> [f32; 3] {
    let a = |id: &str| {
        g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == id)
            .map_or(f32::NAN, |p| p.turned(&g.world).abs().to_degrees())
    };
    [a("side_door"), a("back_door_l"), a("back_door_r")]
}

/// D-118, D-115: E looking at the van's back doors opens the pair, looking at either again shuts
/// them; its side door the same; from inside its box the back doors too, and the bulkhead and the
/// seats behind it nothing; its driver's door is still its driver's, and its walls behind the cab
/// nothing.
#[test]
fn the_van_doors_open_and_shut_by_look() {
    use crate::usable::Use;
    use crate::van::VanDoor;
    let (mut g, slot) = van_alone(1);
    println!("VAN DOORS shut: {:?}", door_angles(&g, slot));
    assert!(
        door_angles(&g, slot).iter().all(|a| *a < 2.0),
        "shut at first"
    );
    // behind it, looking at the back doors
    let at = in_frame(&g, slot, Vec3::new(0.3, 0.0, -4.0));
    on_ground(&mut g, 0, at);
    let look = in_frame(&g, slot, Vec3::new(0.3, 1.0, -2.48));
    g.look_at(0, look);
    assert_eq!(g.usable(0), Some(Use::VanDoor(slot, VanDoor::Back)));
    assert_eq!(
        g.use_json(0, g.usable(0))["k"],
        "part",
        "the glow on its handle"
    );
    press_e(&mut g, 0, 150);
    let open = door_angles(&g, slot);
    println!("VAN DOORS the back pair opened: {open:?}");
    assert!(
        open[1] > 140.0 && open[2] > 140.0 && open[0] < 2.0,
        "{open:?}"
    );
    // the left leaf, folded back along the side, looked at: both shut
    let leaf = g.van_door_box(slot, "back_door_l").unwrap().0;
    g.look_at(0, leaf);
    assert_eq!(g.usable(0), Some(Use::VanDoor(slot, VanDoor::Back)));
    press_e(&mut g, 0, 150);
    let shut = door_angles(&g, slot);
    println!("VAN DOORS the back pair shut: {shut:?}");
    assert!(shut.iter().all(|a| *a < 5.0), "{shut:?}");
    // the side door, from beside it
    let at = in_frame(&g, slot, Vec3::new(-2.6, 0.0, -0.7));
    on_ground(&mut g, 0, at);
    let look = in_frame(&g, slot, Vec3::new(-0.97, 1.1, -0.55));
    g.look_at(0, look);
    assert_eq!(g.usable(0), Some(Use::VanDoor(slot, VanDoor::Side)));
    press_e(&mut g, 0, 150);
    let side = door_angles(&g, slot);
    println!("VAN DOORS the side door opened: {side:?}");
    assert!(side[0] > 80.0 && side[1] < 5.0, "{side:?}");
    let door = g.van_door_box(slot, "side_door").unwrap().0;
    g.look_at(0, door);
    assert_eq!(g.usable(0), Some(Use::VanDoor(slot, VanDoor::Side)));
    press_e(&mut g, 0, 150);
    assert!(
        door_angles(&g, slot)[0] < 5.0,
        "{:?}",
        door_angles(&g, slot)
    );
    // its driver's door
    let at = in_frame(&g, slot, Vec3::new(2.3, 0.0, 1.1));
    on_ground(&mut g, 0, at);
    let look = in_frame(&g, slot, Vec3::new(0.98, 0.6, 1.1));
    g.look_at(0, look);
    // (shut: E opens it, D-172)
    assert!(
        matches!(g.usable(0), Some(Use::CarDoor { slot: s, .. }) if s == slot),
        "{:?}",
        g.usable(0)
    );
    // its left wall behind the cab
    let at = in_frame(&g, slot, Vec3::new(2.3, 0.0, -1.3));
    on_ground(&mut g, 0, at);
    let look = in_frame(&g, slot, Vec3::new(0.99, 1.0, -1.3));
    g.look_at(0, look);
    assert_eq!(g.usable(0), None, "its wall");
    // inside its box: the bulkhead nothing, the back doors the back doors
    stand_on(&mut g, slot, 0, Vec3::new(0.0, 0.16, -1.2));
    for _ in 0..20 {
        g.step();
    }
    let eye = g.look_of(0).unwrap().0;
    assert!(g.in_van_back(slot, eye), "in its box");
    let look = in_frame(&g, slot, Vec3::new(0.45, 0.9, 0.27));
    g.look_at(0, look);
    assert_eq!(g.usable(0), None, "the bulkhead");
    let look = in_frame(&g, slot, Vec3::new(-0.3, 1.0, -2.45));
    g.look_at(0, look);
    assert_eq!(g.usable(0), Some(Use::VanDoor(slot, VanDoor::Back)));
    press_e(&mut g, 0, 150);
    assert!(door_angles(&g, slot)[1] > 140.0, "opened from inside");
}

/// D-118 (riding as D-111's bus): a rider stood in the van's box, its doors shut, while its
/// driver pulls away to 30 km/h at full gas, holds it 8 s and turns at 0.3 of the lock 6 s: still
/// in the box and on their feet (pulling away harder than the floor's footing slides them to the
/// back doors, D-111); a hard stop from 30 throws them forward. And a rider in the pickup's bed
/// the same: still in it.
#[test]
fn riders_stand_in_the_van_and_the_pickup() {
    for (model, at) in [
        ("van", Vec3::new(0.0, 0.16, -1.3)),
        ("pickup", Vec3::new(0.0, 0.36, -1.5)),
    ] {
        let (mut g, slot) = alone(model, 2);
        g.enter_running(0, slot).expect("in it");
        stand_on(&mut g, slot, 1, at);
        for _ in 0..60 {
            g.step();
        }
        let l0 = feet_in(&g, slot, 1);
        let mut most = 0.0f32;
        for i in 0..(18.0 / DT) as u32 {
            let s = if i as f32 * DT > 12.0 { 0.3 } else { 0.0 };
            super::busroll::drive(&mut g, slot, 30.0, s);
            most = most.max((feet_in(&g, slot, 1) - l0).with_y(0.0).length());
        }
        let kmh = super::semi::forward(&g, slot) * 3.6;
        let l1 = feet_in(&g, slot, 1);
        let walking = matches!(g.players[1].mode, Mode::Walk);
        println!(
            "RIDE {model}: stood at {l0:.2?}, at {kmh:.1} km/h after 18 s at {l1:.2?}; moved {most:.2} m at most against its floor; on foot {walking}"
        );
        assert!(walking, "{model}: off their feet");
        if model == "van" {
            let eye = g.look_of(1).unwrap().0;
            assert!(g.in_van_back(slot, eye), "still in its box");
        } else {
            assert!(
                l1.z < -0.6 && l1.z > -2.3 && l1.x.abs() < 0.8,
                "still in its bed: {l1:?}"
            );
        }
        // a hard stop
        for _ in 0..(3.0 / DT) as u32 {
            g.players[0].input.f = -1.0;
            g.players[0].input.s = 0.0;
            g.step();
        }
        let l2 = feet_in(&g, slot, 1);
        println!("RIDE {model}: S held 3 s from {kmh:.1} km/h: the rider at {l2:.2?}");
    }
}

/// D-118, D-101: zombies at the van with a rider standing in its box, its doors shut or its back
/// pair open, the rider in its middle or by the back: a dumb zombie set down behind it or at its
/// left side, 30 s: whether it bit, when; the nearest its head came to the rider; whether it was
/// ever in the box; the blows it struck on any glass.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_van_zombies -- --ignored --nocapture"]
fn workcars_van_zombies() {
    let secs: f32 = std::env::var("WORK_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30.0);
    for open in [false, true] {
        for (rider, rider_z) in [("in its middle", -1.0f32), ("by the back", -2.1)] {
            for (place, at) in [
                ("behind", Vec3::new(0.3, 0.0, -5.0)),
                ("at its left", Vec3::new(3.0, 0.0, -1.2)),
            ] {
                let (mut g, slot) = van_alone(1);
                if open {
                    g.van_doors(slot, crate::van::VanDoor::Back, true);
                    for _ in 0..90 {
                        g.step();
                    }
                }
                stand_on(&mut g, slot, 0, Vec3::new(0.0, 0.16, rider_z));
                g.players[0].input.yaw += std::f32::consts::PI;
                for _ in 0..30 {
                    g.step();
                }
                let z = crate::windows::tests::zombie_by(&mut g, slot, at, 0, false);
                let key = g.zombies[z].body.parts[h::PELVIS];
                let log0 = g.windows.log.len();
                let (mut bit, mut near, mut inside) = (None, f32::MAX, false);
                for t in 0..(secs / DT) as u32 {
                    g.step();
                    let Some(z) = crate::windows::tests::zombie_at(&g, key) else {
                        break;
                    };
                    let st = State::read(&g.world, &g.zombies[z].body);
                    // (bitten and down, the rider is on foot no more)
                    let Some(cid) = g.players[0].character else {
                        bit.get_or_insert(t as f32 * DT);
                        break;
                    };
                    let me = Vec3::from(g.world.character(cid).unwrap().position());
                    near = near.min(st.pos[h::HEAD].distance(me + Vec3::Y * 0.9));
                    inside |= g.in_van_back(slot, st.pos[h::PELVIS]);
                    if bit.is_none() && g.injured(0) {
                        bit = Some(t as f32 * DT);
                    }
                }
                println!(
                    "VAN ZOMBIE doors {} rider {rider}, zombie {place}: bitten {bit:?}; its head {near:.2} m from the rider's middle at nearest; in the box {inside}; blows on glass {}",
                    if open { "open" } else { "shut" },
                    g.windows.log.len() - log0
                );
            }
        }
    }
}

/// D-118: a rider in the van's box with its doors shut is not bitten by a zombie behind it or at
/// its side in 25 s (no glass there to break, D-101; nothing between but its body).
#[test]
fn a_shut_van_keeps_its_riders() {
    for at in [Vec3::new(0.3, 0.0, -5.0), Vec3::new(3.0, 0.0, -1.2)] {
        let (mut g, slot) = van_alone(1);
        stand_on(&mut g, slot, 0, Vec3::new(0.0, 0.16, -1.6));
        for _ in 0..30 {
            g.step();
        }
        crate::windows::tests::zombie_by(&mut g, slot, at, 0, false);
        for _ in 0..(25.0 / DT) as u32 {
            g.step();
        }
        let eye = g.look_of(0).unwrap().0;
        println!(
            "VAN SHUT zombie from {at:?}: the rider bitten {}, still in its box {}",
            g.injured(0),
            g.in_van_back(slot, eye)
        );
        assert!(!g.injured(0), "bitten through a shut van from {at:?}");
    }
}

/// D-118: both work trucks stand on their springs, no wheel on its stop standing or running
/// straight at 60 km/h, as D-110's addition asks of every new car.
#[test]
fn the_work_trucks_stand_on_their_springs() {
    for m in ["pickup", "van"] {
        let (mut g, slot) = at_the_wheel(m);
        let stops = |g: &Game| match g.vehs[slot].built.vehicle {
            Ride::Car(id) => g.world.vehicle(id).map_or(0, |c| {
                c.wheels()
                    .iter()
                    .filter(|w| w.contact.is_some() && w.hit_hard_point)
                    .count()
            }),
            Ride::Bike(_) => 0,
            Ride::Tracked(_) => 0,
        };
        let standing = stops(&g);
        let mut steady = 0;
        for _ in 0..(40.0 / DT) as u32 {
            super::busroll::drive(&mut g, slot, 60.0, 0.0);
            steady = if (super::semi::forward(&g, slot) * 3.6 - 60.0).abs() < 1.5 {
                steady + 1
            } else {
                0
            };
            if steady > 60 {
                break;
            }
        }
        let mut most = 0;
        for _ in 0..120 {
            super::busroll::drive(&mut g, slot, 60.0, 0.0);
            most = most.max(stops(&g));
        }
        println!(
            "SPRINGS {m}: on their stops standing {standing}, straight at 60 km/h {most} at most"
        );
        assert_eq!((standing, most), (0, 0), "{m}");
    }
}

/// D-118, "nearly indestructible": into a wall at 50 km/h (`into_a_wall`), the pickup loses
/// nothing, where the sedan loses its lamps, and its engine crushes less than half as far.
#[test]
fn the_pickup_takes_a_wall() {
    let wall =
        |m: &str| super::into_a_wall(&repo_root().join(vehicle::model_path(m)), 50.0, 0.0, 0.0);
    let (p, s) = (wall("pickup"), wall("sedan"));
    let engine = |w: &super::Wrecked| {
        w.crushed
            .iter()
            .find(|(id, _)| id == "engine")
            .map_or(0.0, |c| c.1)
    };
    println!(
        "TOUGH at 50 km/h: the pickup lost {:?}, its engine crushed {:.2} m; the sedan lost {:?}, {:.2} m",
        p.lost,
        engine(&p),
        s.lost,
        engine(&s)
    );
    assert!(p.lost.is_empty() && !s.lost.is_empty());
    assert!(engine(&p) < engine(&s) * 0.5);
}

// ------------------------------------------------------------------------- the wand, the sword

/// The gravity wand and the sword on the work trucks as on every car (D-62, D-83, D-84): each
/// parked on a floor of its own, held by the middle of its side with the wand's grab from 6 m and
/// the view raised 0.35 rad over half a second, how far the held point rose in 3.5 s (grapple's
/// heavy-car measure's way); and someone in its driver's seat, and a rider stood in the van's box by
/// its left wall, swung at with the lit sword from 1.3 m outside (`sword_swing`): struck or not.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_wand_and_sword -- --ignored --nocapture"]
fn workcars_wand_and_sword() {
    for m in models("sedan,pickup,van") {
        let (mut g, slot) = alone(&m, 1);
        g.give_wand(0, crate::Tool::Beam);
        let side = g.vehs[slot].bounds.1.x;
        let at = in_frame(&g, slot, Vec3::new(side + 6.0, 0.0, 0.0));
        on_ground(&mut g, 0, at);
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let middle = p + r * Vec3::from(g.vehs[slot].file.chassis.centre_of_mass) + Vec3::Y * 0.2;
        g.look_at(0, middle);
        g.step();
        g.players[0].input.grab = true;
        for _ in 0..(crate::wand::TAP as usize + 2) {
            g.step();
        }
        let point = |g: &Game| -> Option<Vec3> {
            let b = g.players[0].held?;
            let (p, r) = pose(&g.world, b)?;
            Some(p + r * g.players[0].pinch)
        };
        let held = point(&g);
        let mut top = 0.0f32;
        if let Some(p0) = held {
            for t in 0..210 {
                if t < 30 {
                    g.players[0].input.pitch += 0.35 / 30.0;
                }
                g.step();
                if let Some(p) = point(&g) {
                    top = top.max(p.y - p0.y);
                }
            }
        }
        println!(
            "WAND {m}: held {}, its held point rose {top:.2} m",
            held.is_some()
        );
        // the sword at its driver
        let (mut g, slot) = alone(&m, 2);
        g.enter_vehicle(1, slot).expect("in");
        for _ in 0..20 {
            g.step();
        }
        let at = in_frame(&g, slot, Vec3::new(side + 1.3, 0.0, 0.0));
        on_ground(&mut g, 0, at);
        let head = g.look_of(1).map_or(p, |l| l.0);
        let driver = sword_swing(&mut g, head - Vec3::Y * 0.25);
        let rider = if m == "van" {
            let (mut g, slot) = van_alone(2);
            stand_on(&mut g, slot, 1, Vec3::new(0.6, 0.16, -1.2));
            let at = in_frame(&g, slot, Vec3::new(side + 1.3, 0.0, -1.2));
            on_ground(&mut g, 0, at);
            for _ in 0..20 {
                g.step();
            }
            let chest = g.look_of(1).unwrap().0 - Vec3::Y * 0.4;
            format!(
                "; a rider stood by its left wall inside: struck {}",
                sword_swing(&mut g, chest)
            )
        } else {
            String::new()
        };
        println!("SWORD {m}: its driver, swung at from beside the door: struck {driver}{rider}");
    }
}

/// Player 0, holding the sword, lights it looking away, then swings it across `at` at 240 degrees a
/// second from 40 degrees to one side to 40 to the other, the look changing every other tick as the
/// page's input comes (saber's measure's way): whether the blade struck player 1.
fn sword_swing(g: &mut Game, at: Vec3) -> bool {
    g.give_wand(0, crate::Tool::Sword);
    g.look_at(0, at);
    let (yaw0, pitch) = (g.players[0].input.yaw, g.players[0].input.pitch);
    g.players[0].input.yaw = yaw0 + 1.5;
    g.players[0].input.grab = true;
    for _ in 0..30 {
        g.step();
    }
    let (half, rate) = (40.0f32, 240.0f32);
    g.players[0].input.yaw = yaw0 + half.to_radians();
    g.players[0].input.pitch = pitch;
    for _ in 0..20 {
        g.step();
    }
    let ticks = (2.0 * half / rate / DT).ceil() as u64;
    let mut hit = false;
    for t in 0..=ticks + 2 {
        if t % 2 == 0 {
            let a = (half - rate * (t.min(ticks) as f32) * DT).max(-half);
            g.players[0].input.yaw = yaw0 + a.to_radians();
        }
        g.events.clear();
        g.step();
        hit |= g.events.iter().any(|e| e["k"] == "blade_hit") || g.injured(1);
    }
    hit
}

/// Getting into the back on foot: a player 3 m behind the van, its back doors open, walking (W
/// held) toward its middle 4 s; 3 m out from its side door, open, the same; 4 m behind the pickup,
/// walking at its bed and jumping 2 m short of its tailgate. Where each ended, in its frame, and
/// whether in the van's box or the pickup's bed.
#[test]
#[ignore = "a measure: cargo test -p play --release workcars_walk_in -- --ignored --nocapture"]
fn workcars_walk_in() {
    use crate::van::VanDoor;
    let walk = |g: &mut Game, slot: usize, from: Vec3, to: Vec3, jump_at: Option<f32>| {
        let at = in_frame(g, slot, from);
        on_ground(g, 0, at);
        let look = in_frame(g, slot, to);
        g.look_at(0, look);
        g.players[0].input.pitch = 0.0;
        let mut jumped = false;
        for _ in 0..(4.0 / DT) as u32 {
            g.players[0].input.f = 1.0;
            if let Some(d) = jump_at
                && !jumped
                && (feet_in(g, slot, 0) - to).with_y(0.0).length() < d
            {
                g.players[0].input.jump += 1;
                jumped = true;
            }
            g.step();
        }
        g.players[0].input.f = 0.0;
        for _ in 0..30 {
            g.step();
        }
        feet_in(g, slot, 0)
    };
    for (which, from) in [
        (VanDoor::Back, Vec3::new(0.0, 0.0, -5.5)),
        (VanDoor::Side, Vec3::new(-3.2, 0.0, -0.35)),
    ] {
        let (mut g, slot) = van_alone(1);
        g.van_doors(slot, which, true);
        for _ in 0..150 {
            g.step();
        }
        let to = Vec3::new(0.0, 0.16, if which == VanDoor::Back { -1.0 } else { -0.35 });
        let l = walk(&mut g, slot, from, to, None);
        let eye = g.look_of(0).unwrap().0;
        println!(
            "WALK IN the van by its {:?} door(s): ended at {l:.2?}, in its box {}",
            which,
            g.in_van_back(slot, eye)
        );
    }
    let (mut g, slot) = alone("pickup", 1);
    let l = walk(
        &mut g,
        slot,
        Vec3::new(0.0, 0.0, -6.5),
        Vec3::new(0.0, 0.36, -1.4),
        Some(3.0),
    );
    let in_bed = l.y > 0.25 && l.z < -0.65 && l.z > -2.3 && l.x.abs() < 0.75;
    println!(
        "WALK IN the pickup's bed, a jump at its tailgate: ended at {l:.2?}, in its bed {in_bed}"
    );
}
