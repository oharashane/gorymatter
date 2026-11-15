//! The track car's frame that bends and stays bent (D-110's addition; the owner, 2026-11-06:
//! "track car can bend the frame but only if it doesn't effect the cars stability"). Its front
//! end into a wall at 30 and 50 km/h, square on and half on, before and after: the bend once it
//! has settled, what came off, and 10 s standing (does anything creep or shake); then driven on
//! the fishtail pad (`fishtail::Rig`, player 0's keys) fresh and after a hit, before and after:
//! straight at 80 km/h with the wheel centred, a lane change, a held turn, braking from 50, the
//! top speed and full lock at rising speeds.
//!
//! "Before" is the frame as master had it: its bend mounts never gave (the binding refused the
//! joint every time, D-110's addition), which a rating nothing reaches does the same way.

use super::fishtail::{Move, Rig, Verdict, judge};
use super::*;

/// The track car's file as the game tunes it; `before`, its frame as it was.
fn trackcar(before: bool) -> VehicleFile {
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("trackcar"))).unwrap();
    tune(&mut file);
    if before {
        as_before(&mut file);
    }
    file
}

/// Master's frame: bend mounts that never give, the front one's settings as they were.
fn as_before(file: &mut VehicleFile) {
    for p in file.panels.iter_mut() {
        if let Some(b) = p.bend.as_mut() {
            b.bends = f32::MAX;
            if p.id == "frame_front" {
                b.limits = [10.0, 25.0, 25.0];
                b.steps = None;
            }
        }
    }
}

/// What a wall did to the car, and how it lay after.
#[derive(Debug, Default, Clone)]
struct Hit {
    /// the hardest the chassis slowed (g, over 3 ticks)
    g: f32,
    lost: Vec<String>,
    /// the nose's crush (m)
    nose: f32,
    /// the most the front end's mount carried, averaged as it is judged (N·m)
    torque: f32,
    /// the front end's most turn in the hit, and once settled (deg): all of it, up (+) and
    /// to the side (left +)
    peak: f32,
    left: f32,
    up: f32,
    side: f32,
    /// the back end's, settled (deg)
    rear: f32,
    /// times a bend mount gave in the hit
    gives: u32,
    /// standing braked 10 s after settling: the front end's turn's change (deg), the
    /// chassis's travel (m) and turn (deg), the most any piece turned against the chassis
    /// (deg) and the fastest it turned (deg/s), with that piece's name, and the times a bend
    /// mount gave
    rest_turn: f32,
    rest_move: f32,
    rest_rot: f32,
    rest_piece: (f32, String),
    rest_spin: (f32, String),
    rest_gives: u32,
    /// the mean step of its world while a bend mount bent, and over the 10 s standing (ms),
    /// and the ticks it bent
    ms_bending: f64,
    ms_standing: f64,
    bend_ticks: u32,
}

/// A frame end's turn against the floor (deg): all of it, up, to the side (left +).
fn turn_of(world: &PhysicsWorld, built: &Built, id: &str) -> (f32, f32, f32) {
    built
        .panels
        .iter()
        .find(|p| p.id == id)
        .and_then(|p| p.bent(world))
        .map_or((f32::NAN, f32::NAN, f32::NAN), |q| {
            let (y, x, _) = q.to_euler(glam::EulerRot::YXZ);
            (
                q.angle_between(Quat::IDENTITY).to_degrees(),
                -x.to_degrees(),
                y.to_degrees(),
            )
        })
}

/// How many of a car's bend mounts are bending (not welded) now.
fn bending(built: &Built) -> u32 {
    built
        .panels
        .iter()
        .filter(|p| matches!(p.weld, Some(vehicle::Mount::Bend(_))))
        .count() as u32
}

/// `file` at `kmh` into a wall (as play's `into_a_wall`: 3 m high, square on, or `offset` its
/// edge across the car), facing `heading` degrees from it; free 1 s, braked 4 s; then 10 s
/// standing braked.
fn hit(file: &VehicleFile, kmh: f32, offset: f32, heading: f32) -> Hit {
    let mut world = vehicle::new_world(1).expect("a world");
    world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(100.0, 1.0, 100.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let wx = if offset == 0.0 { 0.0 } else { offset - 4.0 };
    world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 1.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(wx, 1.5, 1.0))
                .friction(0.8),
        )
        .unwrap();
    let mut rec = Recorder::new(DT, 0.002);
    let start = Vec3::new(0.0, 0.0, -2.3 - (kmh / 3.6) * 0.15);
    let mut built = vehicle::spawn(&mut world, &mut rec, file, 1, start, heading, false).unwrap();
    for _ in 0..30 {
        built.ride(&mut world);
        let _ = world.step(DT).unwrap();
    }
    let bodies: Vec<BodyId> = std::iter::once(built.chassis)
        .chain(built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
        }
    }
    let mut h = Hit::default();
    let mut speeds = VecDeque::new();
    let mut was = 0;
    let braked = DriverInput {
        brake: 1.0,
        hand_brake: 1.0,
        ..Default::default()
    };
    for t in 0..(5.0 / DT) as u32 {
        built.set_input(
            &mut world,
            if t < 60 {
                DriverInput::default()
            } else {
                braked
            },
        );
        built.ride(&mut world);
        let clock = std::time::Instant::now();
        let _ = world.step(DT).unwrap();
        if was > 0 {
            h.ms_bending += clock.elapsed().as_secs_f64() * 1000.0;
            h.bend_ticks += 1;
        }
        for (id, _) in built.break_welds(&mut world) {
            if !id.contains(':') {
                h.lost.push(id);
            }
        }
        let now = bending(&built);
        h.gives += now.saturating_sub(was);
        was = now;
        let v = Vec3::from(world.body(built.chassis).unwrap().linear_velocity()).z;
        speeds.push_back(v);
        if speeds.len() > 4 {
            speeds.pop_front();
            h.g = h.g.max((speeds[0] - speeds[3]) / (3.0 * DT) / 9.81);
        }
        for p in &built.panels {
            match p.id.as_str() {
                "nose" => h.nose = h.nose.max(p.crushed(&world)),
                "frame_front" => h.torque = h.torque.max(p.load().1),
                _ => {}
            }
        }
        h.peak = h.peak.max(turn_of(&world, &built, "frame_front").0);
    }
    (h.left, h.up, h.side) = turn_of(&world, &built, "frame_front");
    h.rear = turn_of(&world, &built, "frame_rear").0;
    // standing
    let (p0, r0) = pose(&world, built.chassis).unwrap();
    let rel = |world: &PhysicsWorld, built: &Built| -> Vec<Option<Quat>> {
        let (_, cr) = pose(world, built.chassis).unwrap();
        built
            .panels
            .iter()
            .map(|p| {
                p.weld?;
                pose(world, p.body).map(|(_, r)| cr.inverse() * r)
            })
            .collect()
    };
    let at0 = rel(&world, &built);
    if h.bend_ticks > 0 {
        h.ms_bending /= h.bend_ticks as f64;
    }
    for _ in 0..(10.0 / DT) as u32 {
        built.set_input(&mut world, braked);
        built.ride(&mut world);
        let clock = std::time::Instant::now();
        let _ = world.step(DT).unwrap();
        h.ms_standing += clock.elapsed().as_secs_f64() * 1000.0 / (10.0 / DT) as f64;
        for (id, _) in built.break_welds(&mut world) {
            if !id.contains(':') {
                h.lost.push(format!("{id} (standing)"));
            }
        }
        let now = bending(&built);
        h.rest_gives += now.saturating_sub(was);
        was = now;
        let w = Vec3::from(world.body(built.chassis).unwrap().angular_velocity());
        for (i, (p, q)) in built.panels.iter().zip(rel(&world, &built)).enumerate() {
            let (Some(q), Some(q0)) = (q, at0[i]) else {
                continue;
            };
            let moved = q.angle_between(q0).to_degrees();
            if moved > h.rest_piece.0 {
                h.rest_piece = (moved, p.id.clone());
            }
            if let Ok(b) = world.body(p.body) {
                let spin = (Vec3::from(b.angular_velocity()) - w).length().to_degrees();
                if spin > h.rest_spin.0 {
                    h.rest_spin = (spin, p.id.clone());
                }
            }
        }
    }
    let (p1, r1) = pose(&world, built.chassis).unwrap();
    h.rest_move = (p1 - p0).length();
    h.rest_rot = r1.angle_between(r0).to_degrees();
    h.rest_turn = (turn_of(&world, &built, "frame_front").0 - h.left).abs();
    h
}

fn fmt_hit(h: &Hit) -> String {
    format!(
        "{:.1} g; lost {:?}; nose {:.2} m; front end's mount {:.1} kN·m; front end most {:.1}°, left {:.1}° (up {:.1}, side {:.1}), back end {:.1}°, gave {} | standing 10 s: front end {:.3}°, chassis {:.4} m {:.3}°, pieces {:.3}° ({}), fastest {:.2}°/s ({}), gave {} | a step {:.3} ms bending ({} ticks), {:.3} standing",
        h.g,
        h.lost,
        h.nose,
        h.torque / 1000.0,
        h.peak,
        h.left,
        h.up,
        h.side,
        h.rear,
        h.gives,
        h.rest_turn,
        h.rest_move,
        h.rest_rot,
        h.rest_piece.0,
        h.rest_piece.1,
        h.rest_spin.0,
        h.rest_spin.1,
        h.rest_gives,
        h.ms_bending,
        h.bend_ticks,
        h.ms_standing
    )
}

/// The walls, before and after (`cargo test --release -p play trackbend_walls -- --ignored
/// --nocapture`): 30 and 50 km/h square on and half on, the speeds from 10 to 70 square on,
/// and backing in at 20 and 30.
#[test]
#[ignore = "a measure: cargo test --release -p play trackbend_walls -- --ignored --nocapture"]
fn trackbend_walls() {
    let mut cases: Vec<(f32, f32, f32)> = vec![
        (30.0, 0.0, 0.0),
        (50.0, 0.0, 0.0),
        (30.0, 0.05, 0.0),
        (50.0, 0.05, 0.0),
    ];
    for k in [10.0, 15.0, 20.0, 25.0, 40.0, 60.0, 70.0] {
        cases.push((k, 0.0, 0.0));
    }
    cases.push((20.0, 0.0, 180.0));
    cases.push((30.0, 0.0, 180.0));
    for (kmh, offset, heading) in cases {
        for before in [true, false] {
            let h = hit(&trackcar(before), kmh, offset, heading);
            println!(
                "TRACKBEND {} {kmh} km/h{}{}: {}",
                if before { "before" } else { "after " },
                if offset != 0.0 { " half on" } else { "" },
                if heading != 0.0 { " backing" } else { "" },
                fmt_hit(&h)
            );
        }
    }
    // the front end as it is but solved at the world's iterations while it bends
    for (kmh, offset) in [(30.0, 0.0), (50.0, 0.0), (30.0, 0.05), (50.0, 0.05)] {
        let mut file = trackcar(false);
        for p in file.panels.iter_mut().filter(|p| p.id == "frame_front") {
            if let Some(b) = p.bend.as_mut() {
                b.steps = None;
            }
        }
        let h = hit(&file, kmh, offset, 0.0);
        println!(
            "TRACKBEND no steps {kmh} km/h{}: {}",
            if offset != 0.0 { " half on" } else { "" },
            fmt_hit(&h)
        );
    }
    // the other cars on bend mounts, whose bends the binding refused too
    for model in [
        "sedan", "police", "muscle", "wagon", "hatch", "mini", "jeep2",
    ] {
        for (kmh, offset) in [(30.0, 0.0), (50.0, 0.0), (30.0, 0.05), (50.0, 0.05)] {
            for before in [true, false] {
                let mut file =
                    vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
                tune(&mut file);
                if before {
                    for p in file.panels.iter_mut() {
                        if let Some(b) = p.bend.as_mut() {
                            b.bends = f32::MAX;
                        }
                    }
                }
                let h = hit(&file, kmh, offset, 0.0);
                println!(
                    "OTHERBEND {model} {} {kmh} km/h{}: front end most {:.1}°, left {:.1}° (side {:.1}), back end {:.1}°, gave {}; lost {:?} | standing: front end {:.3}°, chassis {:.4} m, gave {}",
                    if before { "before" } else { "after " },
                    if offset != 0.0 { " half on" } else { "" },
                    h.peak,
                    h.left,
                    h.side,
                    h.rear,
                    h.gives,
                    h.lost,
                    h.rest_turn,
                    h.rest_move,
                    h.rest_gives
                );
            }
        }
    }
}

/// The walls in the game (on the fishtail pad, `rig`), before and after (`cargo test --release
/// -p play trackbend_game_walls -- --ignored --nocapture`).
#[test]
#[ignore = "a measure: cargo test --release -p play trackbend_game_walls -- --ignored --nocapture"]
fn trackbend_game_walls() {
    let mut cases: Vec<(f32, f32)> = vec![(30.0, 0.0), (50.0, 0.0), (30.0, 0.05), (50.0, 0.05)];
    for k in [10.0, 15.0, 20.0, 25.0, 40.0, 60.0, 70.0] {
        cases.push((k, 0.0));
    }
    for (kmh, offset) in cases {
        for before in [true, false] {
            let (mut r, c) = rig(before, Some((kmh, offset)));
            // standing 10 s, S held, its driver in it and its engine idling
            let (p0, _, _) = r.pose();
            let (_, q0) = pose(&r.g.world, r.g.vehs[r.slot].built.chassis).expect("a chassis");
            let mut gave = 0;
            for _ in 0..(10.0 / DT) as u32 {
                r.step(-1.0, 0.0);
                gave = gave.max(bending(&r.g.vehs[r.slot].built));
            }
            let (p1, _, _) = r.pose();
            let (_, q1) = pose(&r.g.world, r.g.vehs[r.slot].built.chassis).expect("a chassis");
            println!(
                "TRACKGAME {} {kmh} km/h{}: front end most {:.1}°, left {:.1}°; its mount at most {:.1} kN·m; lost {:?} | standing 10 s: front end {:.3}°, chassis {:.4} m {:.3}°, bent again {gave}",
                if before { "before" } else { "after " },
                if offset != 0.0 { " half on" } else { "" },
                c.peak,
                c.left,
                c.torque / 1000.0,
                c.lost,
                (frame_left(&r) - c.left).abs(),
                (p1 - p0).length(),
                q1.angle_between(q0).to_degrees()
            );
        }
    }
}

/// The track car on the pad, fresh, or (`crash`, km/h and `hit`'s offset) after a hit into a
/// wall set up ahead of it there, nobody in it, 5 s; the wall taken away, its driver back in
/// with its engine running, a gear down to first. What the hit did.
fn rig(before: bool, crash: Option<(f32, f32)>) -> (Rig, Crash) {
    let mut c = Crash::default();
    let mut r = Rig::with_file("trackcar", |f| {
        if before {
            as_before(f)
        }
    });
    if let Some((kmh, offset)) = crash {
        let (p, heading, _) = r.pose();
        assert!(heading.abs() < 0.01, "facing +z");
        let reach = 2.3 + (kmh / 3.6) * 0.15;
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
        // D-77; back in after, its engine running, as `enter_running` does)
        let slot = r.slot;
        r.g.exit_vehicle(0);
        let v = &r.g.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = r.g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
            }
        }
        let ids: Vec<String> = r.g.vehs[slot]
            .built
            .panels
            .iter()
            .map(|p| p.id.clone())
            .collect();
        for _ in 0..300 {
            r.g.step();
            c.peak = c.peak.max(frame_left(&r));
            c.torque = c.torque.max(mount_torque(&r));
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
        assert!(
            matches!(r.g.vehs[r.slot].ign.run, ignition::Run::On) && r.gear() == 1,
            "running again in first: {:?}, gear {}",
            r.g.vehs[r.slot].ign.run,
            r.gear()
        );
    }
    c.left = frame_left(&r);
    (_, c.up, c.side) = turn_of(&r.g.world, &r.g.vehs[r.slot].built, "frame_front");
    r.t = 0.0;
    (r, c)
}

/// What a hit on the pad did: its front end's most turn in it and once settled (deg; up and to
/// the side, left +), the most its mount carried (N·m) and the pieces it lost.
#[derive(Debug, Default, Clone)]
struct Crash {
    peak: f32,
    left: f32,
    up: f32,
    side: f32,
    torque: f32,
    lost: Vec<String>,
}

/// Its front and rear wheels' turn against how they were built (deg, left +; the mean of each
/// pair): what its frame's bend has done to them (D-27, D-110's 2026-11-06 addition).
fn toe(r: &mut Rig) -> (f32, f32) {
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

/// Its front end's turn against the floor now (deg).
fn frame_left(r: &Rig) -> f32 {
    turn_of(&r.g.world, &r.g.vehs[r.slot].built, "frame_front").0
}

/// What its front end's mount carries now, averaged as judged (N·m).
fn mount_torque(r: &Rig) -> f32 {
    r.g.vehs[r.slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "frame_front")
        .map_or(0.0, |p| p.load().1)
}

/// The gas (or a little brake) that holds `kmh`.
fn cruise(r: &Rig, kmh: f32) -> f32 {
    ((kmh - r.forward() * 3.6) * 0.3).clamp(-0.3, 1.0)
}

/// Brought to `kmh` (S to slow down, W to speed up) and held there 2 s, the wheel centred.
fn to_speed(r: &mut Rig, kmh: f32, watch: &mut f32) {
    for _ in 0..(30.0 / DT) as u32 {
        let now = r.forward() * 3.6;
        if (now - kmh).abs() < 1.0 {
            break;
        }
        r.step(if now > kmh { -1.0 } else { 1.0 }, 0.0);
        *watch = watch.max(mount_torque(r));
    }
    for _ in 0..(2.0 / DT) as u32 {
        let f = cruise(r, kmh);
        r.step(f, 0.0);
        *watch = watch.max(mount_torque(r));
    }
}

/// Straight at 80 km/h with the wheel centred, held there by the gas 6 s: how far it drifted
/// aside (m, left +) and turned (deg, left +) over those 6 s, and its fastest yaw (deg/s).
fn straight(r: &mut Rig, watch: &mut f32) -> (f32, f32, f32) {
    to_speed(r, 80.0, watch);
    let (p0, h0, _) = r.pose();
    let left = Vec3::new(h0.cos(), 0.0, -h0.sin());
    let mut yaw = 0.0f32;
    for _ in 0..(6.0 / DT) as u32 {
        let f = cruise(r, 80.0);
        let t = r.step(f, 0.0);
        yaw = yaw.max(t.yaw.abs());
        *watch = watch.max(mount_torque(r));
    }
    let (p1, h1, _) = r.pose();
    ((p1 - p0).dot(left), (h1 - h0).to_degrees(), yaw)
}

/// From `kmh`, the gas holding it: the wheel at `s` (D right) as the manoeuvre's keys have it
/// (a lane change: D, then A, as long; a held turn: D for 3 s), then centred, judged as
/// fishtail judges it.
fn manoeuvre(r: &mut Rig, kmh: f32, m: Move, s: f32, watch: &mut f32) -> Verdict {
    to_speed(r, kmh, watch);
    let mut ticks = Vec::new();
    for i in 0..(m.length() / DT).round() as u32 {
        let (_, keys) = m.keys(i as f32 * DT);
        let f = cruise(r, kmh);
        ticks.push(r.step(f, keys * s));
        *watch = watch.max(mount_torque(r));
    }
    judge(m, &ticks)
}

/// From 50 km/h, S held to a stop: metres.
fn stop_from_50(r: &mut Rig, watch: &mut f32) -> f32 {
    to_speed(r, 50.0, watch);
    let (a, _, _) = r.pose();
    for _ in 0..(10.0 / DT) as usize {
        let t = r.step(-1.0, 0.0);
        *watch = watch.max(mount_torque(r));
        if t.kmh < 0.3 {
            break;
        }
    }
    let (b, _, _) = r.pose();
    (b - a).with_y(0.0).length()
}

/// W held 60 s from where it is: the most it reached (km/h).
fn top(r: &mut Rig, watch: &mut f32) -> f32 {
    let mut most = 0.0f32;
    for _ in 0..(60.0 / DT) as u32 {
        most = most.max(r.step(1.0, 0.0).kmh);
        *watch = watch.max(mount_torque(r));
    }
    most
}

/// Full lock to the right from `kmh`, the gas holding that speed, 4 s: the most it rolled
/// (deg), whether it went over (past 60°) and the most it slid (deg of body slip).
fn full_lock(r: &mut Rig, kmh: f32, watch: &mut f32) -> (f32, bool, f32) {
    to_speed(r, kmh, watch);
    let (mut roll, mut slip) = (0.0f32, 0.0f32);
    for _ in 0..(4.0 / DT) as u32 {
        let f = cruise(r, kmh).max(0.0);
        let t = r.step(f, 1.0);
        let (_, cr) = pose(&r.g.world, r.g.vehs[r.slot].built.chassis).expect("a chassis");
        roll = roll.max((cr * Vec3::Y).angle_between(Vec3::Y).to_degrees());
        if t.kmh > 10.0 {
            slip = slip.max(t.beta.abs());
        }
        *watch = watch.max(mount_torque(r));
    }
    (roll, roll > 60.0, slip)
}

/// The speeds full lock is tried from.
const LOCKS: [f32; 5] = [40.0, 60.0, 80.0, 100.0, 120.0];

/// What one car does on the pad.
#[derive(Debug, Default, Clone)]
struct Drive {
    bent: f32,
    /// its front end's bend up and to the side (deg, left +), and its wheels' toe after the hit
    /// and at the end, front and rear (deg, left +)
    up: f32,
    side: f32,
    toe: (f32, f32),
    toe_end: (f32, f32),
    straight: (f32, f32, f32),
    lane: Verdict,
    held: Verdict,
    stop: f32,
    top: f32,
    locks: Vec<(f32, f32, bool, f32)>,
    /// the most its front end's mount carried while it was driven (N·m)
    torque: f32,
}

fn drive(before: bool, crash: Option<(f32, f32)>, full: bool) -> Drive {
    let mut d = Drive::default();
    let (mut r, c) = rig(before, crash);
    (d.bent, d.up, d.side) = (c.left, c.up, c.side);
    // (six seconds after the hit: `damage` turns the wheels every six ticks)
    d.toe = toe(&mut r);
    let mut watch = 0.0f32;
    d.straight = straight(&mut r, &mut watch);
    d.lane = manoeuvre(&mut r, 80.0, Move::Lane(0.25), 1.0, &mut watch);
    d.held = manoeuvre(&mut r, 60.0, Move::Held, 0.3, &mut watch);
    d.stop = stop_from_50(&mut r, &mut watch);
    d.toe_end = toe(&mut r);
    if full {
        let (mut r, _) = rig(before, crash);
        d.top = top(&mut r, &mut watch);
        for k in LOCKS {
            let (mut r, _) = rig(before, crash);
            let (roll, over, slip) = full_lock(&mut r, k, &mut watch);
            d.locks.push((k, roll, over, slip));
        }
    }
    d.torque = watch;
    d
}

fn fmt_drive(d: &Drive) -> String {
    let v = |v: &Verdict| {
        format!(
            "yaw {:.1}°/s, slip {:.1}°, over {:.0}%, swings {}, settles {}",
            v.peak_yaw,
            v.peak_beta,
            v.over * 100.0,
            v.swings,
            if v.settle.is_finite() {
                format!("{:.2} s", v.settle)
            } else {
                ">5 s".into()
            }
        )
    };
    format!(
        "front end {:.1}° (up {:+.1}, aside {:+.2}); wheels turned front {:+.2}° rear {:+.2}° (at the end {:+.2}°, {:+.2}°) | straight at 80: aside {:+.3} m, turned {:+.2}°, yaw at most {:.2}°/s | lane change: {} | held turn: {} | stopped from 50 in {:.2} m | top {:.1} km/h | full lock {} | front end's mount at most {:.2} kN·m",
        d.bent,
        d.up,
        d.side,
        d.toe.0,
        d.toe.1,
        d.toe_end.0,
        d.toe_end.1,
        d.straight.0,
        d.straight.1,
        d.straight.2,
        v(&d.lane),
        v(&d.held),
        d.stop,
        d.top,
        d.locks
            .iter()
            .map(|(k, roll, over, slip)| format!(
                "{k:.0}: roll {roll:.1}° slip {slip:.1}°{}",
                if *over { " OVER" } else { "" }
            ))
            .collect::<Vec<_>>()
            .join(", "),
        d.torque / 1000.0
    )
}

/// Driving, fresh and after a hit at 30 and 50 km/h square on and half on, before
/// (master's frame, which never bent) and after (`cargo test --release -p play trackbend_driving
/// -- --ignored --nocapture`). Since D-110's 2026-11-06 addition a bent front end turns the
/// front wheels as the sedan's does (D-27).
#[test]
#[ignore = "a measure: cargo test --release -p play trackbend_driving -- --ignored --nocapture"]
fn trackbend_driving() {
    for crash in [
        None,
        Some((30.0, 0.0)),
        Some((30.0, 0.05)),
        Some((50.0, 0.0)),
        Some((50.0, 0.05)),
    ] {
        for before in [true, false] {
            let d = drive(before, crash, true);
            println!(
                "TRACKDRIVE {} {}: {}",
                if before { "before" } else { "after " },
                match crash {
                    None => "fresh".to_string(),
                    Some((k, o)) =>
                        format!("after {k} km/h{}", if o != 0.0 { " half on" } else { "" }),
                },
                fmt_drive(&d)
            );
        }
    }
}

/// D-110's addition: into a wall at 30 and 50 km/h, square on and half on, the track car's front
/// end is left bent in most (a hit is chaotic: in the game's own world a square 50 km/h hit
/// stopped the car on the frame's face, a straight push, and left it straight) and every bend
/// stays, standing 10 s without creeping or shaking; a 10 km/h knock leaves it straight (only its
/// nose crushes); on master's frame every one sprang back.
#[test]
fn the_track_car_frame_stays_bent() {
    let mut bent = 0;
    for (kmh, offset) in [(30.0, 0.0), (50.0, 0.0), (30.0, 0.05), (50.0, 0.05)] {
        let after = hit(&trackcar(false), kmh, offset, 0.0);
        let before = hit(&trackcar(true), kmh, offset, 0.0);
        println!("TRACKBEND after  {kmh} km/h {offset}: {}", fmt_hit(&after));
        println!("TRACKBEND before {kmh} km/h {offset}: {}", fmt_hit(&before));
        if after.left > 8.0 {
            bent += 1;
            assert!(
                after.left < 25.0,
                "{kmh} km/h: left bent {:.1}°",
                after.left
            );
        }
        assert!(
            before.left < 1.0,
            "master's sprang back: {:.1}°",
            before.left
        );
        for h in [&after, &before] {
            assert!(
                h.rest_turn < 0.2
                    && h.rest_move < 0.01
                    && h.rest_rot < 0.2
                    && h.rest_piece.0 < 0.5
                    && h.rest_gives == 0,
                "{kmh} km/h standing: {}",
                fmt_hit(h)
            );
        }
    }
    assert!(bent >= 3, "{bent} of 4 left bent");
    let knock = hit(&trackcar(false), 10.0, 0.0, 0.0);
    println!("TRACKBEND after  10 km/h: {}", fmt_hit(&knock));
    assert!(knock.left < 1.0 && knock.gives == 0, "{}", fmt_hit(&knock));
}

/// D-110's 2026-11-06 addition (the owner: "i didn't mean the car should drive perfectly after
/// being bent. i only meant what ever changes you make to the car, make sure an unfinished car
/// still drives really well on the track", unfinished being undamaged): a front end bent to the
/// side turns the front wheels by `FRAME_TOE` of its bend, as the sedan's does (D-27), so a bent
/// track car pulls the way its bend says; a fresh one's wheels are never touched, and it drives
/// as it did before the trackbend merge and on master (straight at 80, the lane change, the held
/// turn and the stop from 50, `trackbend_driving`'s fresh row, within a hair of it).
#[test]
fn the_bent_track_car_steers_as_its_frame_is_bent() {
    let fresh = drive(false, None, false);
    let bent = drive(false, Some((30.0, 0.05)), false);
    let was = drive(true, Some((30.0, 0.05)), false);
    for (what, d) in [
        ("fresh", &fresh),
        ("bent", &bent),
        ("master's after the hit", &was),
    ] {
        println!("TRACKDRIVE {what}: {}", fmt_drive(d));
    }
    // fresh: nothing comes near bending it, nothing turns its wheels, and it drives as it did
    // (master and the tree before the trackbend merge alike: aside 0.454 m and turned 0.36° at
    // 80, the lane change's most yaw 35.8°/s, the held turn's 45.9°/s, stopped in 7.04 m; taken
    // again for D-160, Jolt built from source with the stamp change: aside 0.485 m, turned
    // 0.25°, 36.1 and 45.1°/s, stopped in 7.15 m)
    assert!(
        fresh.bent < 0.5 && fresh.torque < 3000.0,
        "fresh: {}",
        fmt_drive(&fresh)
    );
    assert!(
        fresh.toe == (0.0, 0.0) && fresh.toe_end == (0.0, 0.0),
        "fresh, its wheels turned: {:?} {:?}",
        fresh.toe,
        fresh.toe_end
    );
    assert!(
        (fresh.straight.0 - 0.485).abs() < 0.05
            && (fresh.straight.1 - 0.25).abs() < 0.1
            && (fresh.lane.peak_yaw - 36.1).abs() < 1.0
            && fresh.lane.swings == 0
            && (fresh.held.peak_yaw - 45.1).abs() < 1.0
            && fresh.held.swings == 0
            && (fresh.stop - 7.15).abs() < 0.1,
        "fresh: {}",
        fmt_drive(&fresh)
    );
    // bent: its front wheels turned by the share of its bend aside, to a thirtieth of a degree,
    // and it pulls that way at 80 with the wheel centred, more than master's frame, which
    // sprang back straight, after the same hit
    assert!(
        bent.bent > 8.0 && was.bent < 1.0,
        "{:.1}° / {:.1}°",
        bent.bent,
        was.bent
    );
    let want = FRAME_TOE * bent.side;
    assert!(
        (bent.toe.0 - want).abs() < 0.04 && (bent.toe_end.0 - want).abs() < 0.04,
        "bent {:.2}° aside, its front wheels {:.2}° (want {want:.2})",
        bent.side,
        bent.toe.0
    );
    if bent.toe.0.abs() > 0.1 {
        assert!(
            bent.straight.1 * bent.toe.0 > 0.0 && bent.straight.1.abs() > was.straight.1.abs(),
            "at 80 bent turned {:+.2}°, its wheels {:+.2}°; master's {:+.2}°",
            bent.straight.1,
            bent.toe.0,
            was.straight.1
        );
    }
    // still a car: the lane change and the held turn do not spin it
    assert!(
        !bent.lane.spun && !bent.held.spun,
        "bent: {}",
        fmt_drive(&bent)
    );
}
