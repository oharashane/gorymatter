//! The stretch limo (D-155): how it stands, its pace and its circle, the weld at its middle through
//! kerbs, ramps and full-lock turns that never break it, and the blows that do (a truck into its
//! side, a jump landing on its middle, a blast under it); its riders standing and sitting, and each
//! staying with their half; its home outside the court house and its doors.

use super::busroll::drive;
use super::semi::forward;
use super::*;

/// Where every measure here starts: on a floor of its own, 400 m wide and 3 km long, facing +z.
const START: Vec3 = Vec3::new(1000.0, 0.0, -1400.0);

/// A game on a floor of its own (the town's friction), `players` joined, its first step taken, the
/// town's limo moved to `START` facing +z and settled 2 s: the game and its halves' slots.
fn limo_floor(players: usize) -> (Game, usize, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..players {
        let (tx, rx) = mpsc::channel();
        drop(rx);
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
    let (f, r) = g.limo_into(f, r, START, 0.0).expect("a limo");
    for _ in 0..120 {
        g.step();
    }
    (g, f, r)
}

/// `limo_floor` with player 0 at its wheel, its engine running, settled half a second.
fn at_the_wheel(players: usize) -> (Game, usize, usize) {
    let (mut g, f, r) = limo_floor(players.max(1));
    g.enter_running(0, f).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    (g, f, r)
}

/// The weld's most force (kN) and torque (kN·m) since `fresh`, and whether it still holds.
fn weld(g: &Game, f: usize) -> (f32, f32, bool) {
    let l = g.limo_of(f).expect("a limo");
    (l.most / 1000.0, l.most_torque / 1000.0, l.joint.is_some())
}

/// The weld's most torque about each of the front half's axes since `fresh` (kN·m: bending up or
/// down, to a side, twisting).
fn axes(g: &Game, f: usize) -> String {
    let a = g.limo_of(f).expect("a limo").most_axes / 1000.0;
    format!("[up/down {:.0}, side {:.0}, twist {:.0}]", a.x, a.y, a.z)
}

/// The weld's measures started afresh.
fn fresh(g: &mut Game, f: usize) {
    if let Some(l) = g.limos.iter_mut().find(|l| l.front == f) {
        l.most = 0.0;
        l.most_torque = 0.0;
        l.most_axes = Vec3::ZERO;
        // (`LIMO_HOLD=1`: a weld that never lets go, to see what a blow puts on it)
        if std::env::var("LIMO_HOLD").is_ok_and(|v| v == "1") {
            l.holds = (f32::MAX, Vec3::splat(f32::MAX));
        }
    }
}

/// Each wheel's load (N) by axle: the front half's front pair, its middle pair, the back half's.
fn axle_loads(g: &Game, f: usize, r: usize) -> [f32; 3] {
    let load = |slot: usize, wheels: &[u32]| -> f32 {
        match g.vehs[slot].built.vehicle {
            Ride::Car(id) => g.world.vehicle(id).map_or(0.0, |c| {
                wheels
                    .iter()
                    .filter_map(|&i| c.wheel(i))
                    .map(|w| w.suspension_lambda / DT)
                    .sum()
            }),
            _ => 0.0,
        }
    };
    [load(f, &[0, 1]), load(f, &[2, 3]), load(r, &[0, 1])]
}

/// How many of a half's wheels touch the ground.
fn wheels_down(g: &Game, slot: usize) -> usize {
    match g.vehs[slot].built.vehicle {
        Ride::Car(id) => g.world.vehicle(id).map_or(0, |c| {
            (0..c.wheel_count())
                .filter(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                .count()
        }),
        _ => 0,
    }
}

/// The two halves' relative turn (degrees) from how they were welded: the flex at the weld.
fn bend(g: &Game, f: usize, r: usize) -> f32 {
    let (_, a) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let (_, b) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    (a.inverse() * b).angle_between(Quat::IDENTITY).to_degrees()
}

#[test]
fn the_limo_stands_welded_level_on_its_six_wheels() {
    let (mut g, f, r) = limo_floor(0);
    fresh(&mut g, f);
    for _ in 0..120 {
        g.step();
    }
    let loads = axle_loads(&g, f, r);
    let all: f32 = loads.iter().sum();
    let mass = |slot: usize| {
        let v = &g.vehs[slot];
        v.file.chassis.mass + v.file.panels.iter().map(|p| p.mass).sum::<f32>()
    };
    let (fp, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let (rp, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    let (force, torque, whole) = weld(&g, f);
    println!(
        "LIMO STANDS: {:.0} kg (front half {:.0}, back half {:.0}); its axles carry {:.0}, {:.0}, {:.0} N: {:.1}% on the front wheels, {:.1}% the middle, {:.1}% the back; the frames' middles {:.3} and {:.3} m up; the weld carries {force:.1} kN and {torque:.1} kN·m; bent {:.3}°; wheels down {} and {}",
        mass(f) + mass(r),
        mass(f),
        mass(r),
        loads[0],
        loads[1],
        loads[2],
        100.0 * loads[0] / all,
        100.0 * loads[1] / all,
        100.0 * loads[2] / all,
        fp.y,
        rp.y,
        bend(&g, f, r),
        wheels_down(&g, f),
        wheels_down(&g, r)
    );
    assert!(whole, "welded");
    assert_eq!(wheels_down(&g, f), 4);
    assert_eq!(wheels_down(&g, r), 2);
    assert!((fp.y - rp.y).abs() < 0.05, "level");
}

/// Up to `kmh`, then the wheel at `s` `secs` with the speed held: the weld's most (kN, kN·m),
/// whether it holds, the most it bent (degrees) and whether any wheel left the road.
fn turn(kmh: f32, s: f32, secs: f32) -> (f32, f32, bool, f32, bool, String) {
    let (mut g, f, r) = at_the_wheel(1);
    super::busroll::up_to(&mut g, f, kmh);
    fresh(&mut g, f);
    let (mut most_bend, mut off) = (0.0f32, false);
    for _ in 0..(secs / DT) as usize {
        drive(&mut g, f, kmh, s);
        most_bend = most_bend.max(bend(&g, f, r));
        off |= wheels_down(&g, f) < 4 || wheels_down(&g, r) < 2;
    }
    let (force, torque, whole) = weld(&g, f);
    (force, torque, whole, most_bend, off, axes(&g, f))
}

/// A kerb across its way, `angle` degrees from square: up to `kmh`, then driven up onto a raised
/// slab 0.15 m high and 8 m deep set 25 m ahead, and off its far side: the weld's most, whether it
/// holds.
fn kerb(kmh: f32, angle: f32) -> (f32, f32, bool, String) {
    let (mut g, f, r) = at_the_wheel(1);
    super::busroll::up_to(&mut g, f, kmh);
    let h = city::KERB_HEIGHT;
    let (p, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let at = Vec3::new(START.x, h / 2.0, p.z + 25.0 + 4.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, h / 2.0, 4.0)).unwrap(),
            &BodySettings::new_static()
                .position(v3(at))
                .rotation(Quat::from_rotation_y(angle.to_radians()).into())
                .friction(0.9),
        )
        .unwrap();
    fresh(&mut g, f);
    for _ in 0..(30.0 / DT) as usize {
        drive(&mut g, f, kmh, 0.0);
        let (rp, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        if rp.z > at.z + 30.0 {
            break;
        }
    }
    let (a, b, c) = weld(&g, f);
    (a, b, c, axes(&g, f))
}

/// The town's jump ramp (`city::RAMP`, `RAMP_WIDE`): up to `kmh`, then the ramp set 40 m ahead and
/// driven up it, the gas held to the lip, then off: the weld's most, whether it holds, the speed at
/// the lip.
fn jump(kmh: f32) -> (f32, f32, bool, f32, String) {
    let (mut g, f, r) = at_the_wheel(1);
    super::busroll::up_to(&mut g, f, kmh);
    let [len, _, lip] = city::RAMP;
    let w = city::RAMP_WIDE / 2.0;
    let (p0, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let o = Vec3::new(START.x, 0.0, p0.z + 40.0);
    let pts: Vec<oxijolt::Vec3> = [
        Vec3::new(-w, 0.0, 0.0),
        Vec3::new(w, 0.0, 0.0),
        Vec3::new(-w, lip, len),
        Vec3::new(w, lip, len),
        Vec3::new(-w, -0.3, len),
        Vec3::new(w, -0.3, len),
        Vec3::new(-w, -0.3, 0.0),
        Vec3::new(w, -0.3, 0.0),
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
    fresh(&mut g, f);
    let mut at_lip = 0.0;
    for _ in 0..(40.0 / DT) as usize {
        let (p, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
        let before = p.z < o.z + len;
        drive(&mut g, f, if before { kmh } else { 0.0 }, 0.0);
        if before {
            at_lip = forward(&g, f) * 3.6;
        }
        let (rp, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        if rp.z > o.z + len + 60.0 {
            break;
        }
    }
    let (force, torque, whole) = weld(&g, f);
    (force, torque, whole, at_lip, axes(&g, f))
}

/// A vehicle (`model`, as the game tunes it) sent square into the limo's right side at its middle
/// at `kmh`, the limo parked: the weld's most, whether it let go and when (s after the truck was
/// sent), and each half's wheels on the ground 3 s after.
fn tbone(model: &'static str, kmh: f32) -> (f32, f32, Option<f32>, usize, usize, String) {
    let (mut g, f, r) = limo_floor(0);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    let ahead = file
        .panels
        .iter()
        .map(|p| p.at[2] + p.size[2] / 2.0)
        .fold(file.chassis.size[2] / 2.0, f32::max);
    let (fp, fq) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let middle = fp + fq * crate::limo::JOINT_FRONT;
    let side = fq * -Vec3::X;
    let from = (middle + side * (1.1 + ahead + 3.0)).with_y(0.0);
    let heading = (-side).x.atan2((-side).z).to_degrees();
    let slot = g.vehs.len();
    let t = g
        .spawn_vehicle(model, file, slot as u32 + 1, from, heading, false, None)
        .unwrap();
    // (rolling free in neutral, nobody at its wheel: off, in gear, its dead engine holds it)
    g.vehs[t].ign.parked = false;
    g.vehs[t].gear = 0;
    g.vehs[t].want = 0;
    let ids: Vec<BodyId> = std::iter::once(g.vehs[t].built.chassis)
        .chain(
            g.vehs[t]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        )
        .collect();
    for id in ids {
        if let Ok(mut b) = g.world.body_mut(id) {
            let _ = b.set_linear_velocity((-side * kmh / 3.6).into());
        }
    }
    fresh(&mut g, f);
    let t0 = g.tick;
    for _ in 0..(5.0 / DT) as usize {
        g.step();
    }
    let l = g.limo_of(f).unwrap();
    let broke = l.broke.map(|b| (b - t0) as f32 * DT);
    (
        l.most / 1000.0,
        l.most_torque / 1000.0,
        broke,
        wheels_down(&g, f),
        wheels_down(&g, r),
        axes(&g, f),
    )
}

/// The limo let fall from `h` m over a concrete barrier across its way under its middle (the
/// highway's, `city::HW_BARRIER`: 0.4 m wide, 1 m tall), so it lands across it on its middle, its
/// wheels clear of the ground: the weld's most, whether it holds.
fn ledge(h: f32) -> (f32, f32, bool, String) {
    let (mut g, f, r) = limo_floor(0);
    let (w, tall) = city::HW_BARRIER;
    let at = START + Vec3::new(0.0, 0.0, 30.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(4.0, tall / 2.0, w / 2.0)).unwrap(),
            &BodySettings::new_static()
                .position(v3(at + Vec3::Y * (tall / 2.0)))
                .friction(0.9),
        )
        .unwrap();
    g.despawn_vehicle(r);
    g.despawn_vehicle(f);
    // (its frame's underside `h` over the barrier's top, the weld over its middle)
    let ground = at - Vec3::Z * crate::limo::JOINT_FRONT.z + Vec3::Y * (tall + h - 0.5);
    let (f, _) = g.limo_into(f, r, ground, 0.0).expect("a limo");
    fresh(&mut g, f);
    for _ in 0..(3.0 / DT) as usize {
        g.step();
    }
    let (a, b, c) = weld(&g, f);
    (a, b, c, axes(&g, f))
}

/// A blast of `reach` m (a barrel's or a car's) under the limo's middle, `under` m below its
/// frame: the weld's most, whether it let go.
fn blast(reach: f32, under: f32) -> (f32, f32, bool, String) {
    let (mut g, f, _) = limo_floor(0);
    let (fp, fq) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let at = fp + fq * crate::limo::JOINT_FRONT - Vec3::Y * under;
    fresh(&mut g, f);
    g.explode(at, reach, None, Cause::Other);
    for _ in 0..(3.0 / DT) as usize {
        g.step();
    }
    let (a, b, c) = weld(&g, f);
    (a, b, c, axes(&g, f))
}

/// The weld through what it must take, and what breaks it: printed (`LIMO_MEASURE`).
#[test]
#[ignore = "a measure: cargo test -p play --release limo_weld_measured -- --ignored --nocapture"]
fn limo_weld_measured() {
    let what = std::env::var("LIMO_MEASURE").unwrap_or("turns,kerbs,jumps,tbones,blasts".into());
    if what.contains("turns") {
        for kmh in [20.0, 40.0, 60.0] {
            for s in [0.5f32, 1.0] {
                let (fo, to, whole, b, off, ax) = turn(kmh, s, 6.0);
                println!(
                    "WELD turn at {kmh} km/h, the wheel at {s}: {fo:.0} kN, {to:.0} kN·m {ax}, holds {whole}, bent {b:.3}°, a wheel off {off}"
                );
            }
        }
    }
    if what.contains("kerbs") {
        for kmh in [15.0, 30.0, 50.0, 70.0] {
            for angle in [0.0, 30.0, 60.0] {
                let (fo, to, whole, ax) = kerb(kmh, angle);
                println!(
                    "WELD kerb at {kmh} km/h, {angle}° from square: {fo:.0} kN, {to:.0} kN·m {ax}, holds {whole}"
                );
            }
        }
    }
    if what.contains("jumps") {
        for kmh in [20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0] {
            let (fo, to, whole, lip, ax) = jump(kmh);
            println!(
                "WELD jump at {kmh} km/h (the lip at {lip:.1}): {fo:.0} kN, {to:.0} kN·m {ax}, holds {whole}"
            );
        }
    }
    if what.contains("tbones") {
        let trucks = std::env::var("LIMO_TRUCKS").unwrap_or("semi,dually,sedan".into());
        for m in trucks.split(',') {
            let m: &'static str = Box::leak(m.to_string().into_boxed_str());
            for kmh in [20.0, 30.0, 40.0, 50.0, 60.0, 80.0] {
                let (fo, to, broke, wf, wr, ax) = tbone(m, kmh);
                println!(
                    "WELD tbone by a {m} at {kmh} km/h: {fo:.0} kN, {to:.0} kN·m {ax}, broke {broke:?}, wheels down after {wf} of 4 and {wr} of 2"
                );
            }
        }
    }
    if what.contains("ledges") {
        for h in [0.1, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0] {
            let (fo, to, whole, ax) = ledge(h);
            println!(
                "WELD fall across a barrier from {h} m: {fo:.0} kN, {to:.0} kN·m {ax}, holds {whole}"
            );
        }
    }
    if what.contains("blasts") {
        // (a barrel's 9 m, `things/barrel.toml`; a car's)
        for (name, reach) in [("barrel", 9.0), ("car", CAR_BOOM)] {
            for under in [0.3, 1.0] {
                let (fo, to, whole, ax) = blast(reach, under);
                println!(
                    "WELD blast of a {name} ({reach} m) {under} m under its middle: {fo:.0} kN, {to:.0} kN·m {ax}, holds {whole}"
                );
            }
        }
    }
}

/// Player `k` set standing at `at` (on a vehicle's floor: `seats::tests::put` finds the town's).
fn stand(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on their feet");
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(v3(at))
        .expect("moved");
    g.players[k].vel = Vec3::ZERO;
}

/// Where player `k` is, whatever they are doing: on foot, thrown or lying dead; and what.
fn whereabouts(g: &Game, k: usize) -> (Vec3, &'static str) {
    match g.players[k].mode {
        Mode::Walk => (feet(g, k), "on foot"),
        Mode::Thrown { body, .. } => (pose(&g.world, body).map_or(Vec3::NAN, |p| p.0), "thrown"),
        Mode::Dead { obj, .. } => (
            g.objs[obj]
                .body
                .and_then(|b| pose(&g.world, b))
                .map_or(Vec3::NAN, |p| p.0),
            "dead",
        ),
        _ => (Vec3::NAN, "seated"),
    }
}

/// Player `k`'s feet, on foot.
fn feet(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .expect("on their feet")
}

#[test]
fn riders_stand_and_sit_in_the_back_and_stay_with_their_half() {
    // player 0 at the wheel; player 1 standing in the riders' room behind the break, player 2 on
    // the back bench by E; driven to 30 km/h and on 6 s straight, both are carried; then stopped,
    // a truck into the limo's side at its middle breaks it in half, and both are with the back half
    let (mut g, f, r) = at_the_wheel(3);
    let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    // (at 0.4 across, where D-168 found them leaving through its back: the frame's top stood 8 cm
    // through the floor and over it the room was as tall as they are, D-170; D-168 had stood them
    // at 0.21 meanwhile)
    // (`LIMO_RIDER_X`: elsewhere across, for a measure)
    let x = std::env::var("LIMO_RIDER_X")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.4f32);
    stand(&mut g, 1, rp + rq * Vec3::new(x, 0.05, -0.9));
    // (E at the middle seat of the bench, from the room before it)
    stand(&mut g, 2, rp + rq * Vec3::new(-0.2, 0.05, -0.6));
    for _ in 0..30 {
        g.step();
    }
    let seat = rp + rq * Vec3::new(0.0, 0.62, -1.45);
    g.look_at(2, seat);
    let sees = g.usable(2);
    crate::seats::tests::press_e(&mut g, 2);
    let sat = g.riding(2) == Some(seats::Car::Jolt(r));
    let standing = |g: &Game| {
        g.players[1]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()) + Vec3::Y * 1.0)
            .is_some_and(|eye| g.in_limo_room(r, eye))
    };
    let in_before = standing(&g);
    // (`LIMO_TRACE=1`: where the standing rider is against the back half, every half second)
    let trace = std::env::var("LIMO_TRACE").is_ok_and(|v| v == "1");
    let mut in_driving = true;
    for k in 0..(16.0 / DT) as usize {
        drive(&mut g, f, 30.0, 0.0);
        if k > (10.0 / DT) as usize {
            in_driving &= standing(&g);
        }
        if trace && k % 30 == 0 {
            let (p, how) = whereabouts(&g, 1);
            let (bp, bq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
            let (floor, on) = g.ridden(1);
            println!(
                "TRACE {:.1} s {:.1} km/h: the rider {how} at {:?} in the back half's frame, on a floor {} (on ground {on}), aboard {:?}",
                k as f32 * DT,
                forward(&g, f) * 3.6,
                bq.inverse() * (p - bp),
                floor.is_some(),
                g.players[1].aboard
            );
        }
    }
    let kmh = forward(&g, f) * 3.6;
    // (stopped gently, 2 m/s², under a rider's footing: a full stop throws a standing rider along
    // the room, D-111, and since D-170 nothing wedges them over the frame, so they ended at the
    // room's front, in the front half's part of it; `LIMO_HARD_STOP=1` stops as before)
    let hard = std::env::var("LIMO_HARD_STOP").is_ok_and(|v| v == "1");
    for k in 0..(6.0 / DT) as usize {
        let to = if hard {
            0.0
        } else {
            (kmh - 2.0 * 3.6 * k as f32 * DT).max(0.0)
        };
        drive(&mut g, f, to, 0.0);
    }
    let stopped = {
        let (p, _) = whereabouts(&g, 1);
        let (bp, bq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        bq.inverse() * (p - bp)
    };
    // the truck, 45 km/h into its right side at the break
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("semi"))).unwrap();
    tune(&mut file);
    let (fp, fq) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let middle = fp + fq * crate::limo::JOINT_FRONT;
    let side = fq * -Vec3::X;
    let from = (middle + side * 8.0).with_y(0.0);
    let slot = g.vehs.len();
    let t = g
        .spawn_vehicle(
            "semi",
            file,
            slot as u32 + 1,
            from,
            (-side).x.atan2((-side).z).to_degrees(),
            false,
            None,
        )
        .unwrap();
    // (rolling free in neutral, nobody at its wheel: off, in gear, its dead engine holds it)
    g.vehs[t].ign.parked = false;
    g.vehs[t].gear = 0;
    g.vehs[t].want = 0;
    let bodies: Vec<BodyId> = std::iter::once(g.vehs[t].built.chassis)
        .chain(g.vehs[t].built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            let _ = b.set_linear_velocity((-side * 45.0 / 3.6).into());
        }
    }
    // (where the riders are a quarter of a second after it broke: the halves apart, what has
    // happened to each rider since is the blow's)
    let (mut rider, mut how, mut from_rear, mut still_sat) =
        (Vec3::NAN, "", Vec3::splat(f32::NAN), false);
    let mut since: Option<usize> = None;
    for _ in 0..(4.0 / DT) as usize {
        g.step();
        if since.is_none() && g.limo_of(f).is_some_and(|l| l.joint.is_none()) {
            since = Some(0);
        }
        if let Some(n) = since.as_mut() {
            *n += 1;
            if *n == 15 {
                let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
                (rider, how) = whereabouts(&g, 1);
                from_rear = (rq.inverse() * (rider - rp)).with_y(0.0);
                still_sat = g.riding(2) == Some(seats::Car::Jolt(r));
            }
        }
    }
    let _ = rider;
    let broke = g.limo_of(f).is_some_and(|l| l.joint.is_none());
    let (fp2, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let (rp2, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    println!(
        "LIMO RIDERS: E at the bench {sees:?}, sat {sat}; standing in the room {in_before}, in it the whole of 10 to 16 s driven up to 30 km/h {in_driving} (at {kmh:.1}); stopped{}, the standing rider {:.2} m across and {:.2} along the back half; T-boned at 45 km/h broke {broke}, the halves {:.2} m apart; a quarter of a second after it broke the standing rider ({how}) {:.2} m across and {:.2} along the back half from its middle and the sitter on its bench {still_sat}; 4 s after the blow the standing rider in its room {}",
        if hard { " hard" } else { " gently" },
        stopped.x,
        stopped.z,
        (fp2 - rp2).length(),
        from_rear.x,
        from_rear.z,
        standing(&g)
    );
    assert!(sat && in_before && in_driving, "riding");
    assert!(broke, "broken in half");
    assert!(still_sat, "the sitter with the back half");
    assert!(
        // (within the back half's length, its room reaching 2.95 m ahead of its middle)
        from_rear.x.abs() < 1.5 && from_rear.z.abs() < 3.2,
        "the standing rider with the back half"
    );
}

#[test]
fn the_riders_doors_open_and_shut_by_e() {
    // from outside its right side, E at its door opens it and E again shuts it; walked in by it
    // you stand in the riders' room
    let (mut g, _, r) = limo_floor(1);
    let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    let door = |g: &Game| {
        let p = g.vehs[r]
            .built
            .panels
            .iter()
            .find(|p| p.id == "door_rr")
            .unwrap();
        let (_, q) = pose(&g.world, p.body).unwrap();
        (rq.inverse() * q)
            .to_euler(glam::EulerRot::YXZ)
            .0
            .to_degrees()
    };
    crate::seats::tests::put(&mut g, 0, rp + rq * Vec3::new(-2.6, 0.0, 0.9));
    for _ in 0..10 {
        g.step();
    }
    g.look_at(0, rp + rq * Vec3::new(-1.0, 1.0, 1.0));
    let sees = g.usable(0);
    let shut = door(&g);
    crate::seats::tests::press_e(&mut g, 0);
    for _ in 0..90 {
        g.step();
    }
    let open = door(&g);
    // walked in: W held toward the room's middle
    let mut inside = false;
    for _ in 0..(4.0 / DT) as usize {
        let at = feet(&g, 0);
        let to = rp + rq * Vec3::new(0.2, 0.0, 1.2);
        let d = (to - at).with_y(0.0);
        if d.length() < 0.3 {
            break;
        }
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.f = 1.0;
        g.step();
        inside |= g.in_limo_room(r, feet(&g, 0) + Vec3::Y);
    }
    g.players[0].input.f = 0.0;
    // from inside, E at it (standing open out from the side) shuts it
    let (c, _, _) = g.limo_door_box(r, 1).expect("the door");
    g.look_at(0, c);
    let sees_in = g.usable(0);
    crate::seats::tests::press_e(&mut g, 0);
    for _ in 0..90 {
        g.step();
    }
    let again = door(&g);
    println!(
        "LIMO DOORS: E sees {sees:?}; the right door at {shut:.1}°, opened {open:.1}°; walked in {inside}; from inside E sees {sees_in:?}, shut {again:.1}°"
    );
    assert!(matches!(sees, Some(crate::usable::Use::LimoDoor(_, 1))));
    assert!((open - shut).abs() > 60.0, "it opens");
    assert!(inside, "in by it");
    assert!((again - shut).abs() < 10.0, "it shuts");
}

#[test]
fn the_limo_waits_outside_the_court_house_and_comes_home() {
    // at the court house's kerb, welded, parked; taken 30 m away and left, a fresh one at home a
    // minute later, welded too
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.step();
    for _ in 0..120 {
        g.step();
    }
    let i = g
        .city
        .homes
        .iter()
        .position(|h| h.kind == city::HomeKind::Limo)
        .expect("its home");
    let home = Vec3::from(g.city.homes[i].at);
    let (f, r) = g.limo_slots().expect("the limo");
    let (fp, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let (rp, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    let court = city::COURT;
    println!(
        "LIMO HOME: at ({:.1}, {:.1}), its front half {:.2} m from it, its back half's middle at ({:.1}, {:.1}); the court house's front at x {}, from z {} to {}",
        home.x,
        home.z,
        (fp - home).with_y(0.0).length(),
        rp.x,
        rp.z,
        court[2],
        court[1],
        court[3]
    );
    assert!(g.limo_whole(f));
    assert!((fp - home).with_y(0.0).length() < 0.3, "at home");
    assert!(fp.x > court[2] && rp.z > court[1] - 2.0 && fp.z < court[3] + 3.0);
    // taken away
    let away = home + Vec3::new(30.0, 0.0, 0.0);
    g.despawn_vehicle(r);
    g.despawn_vehicle(f);
    let floor = g.floor_at(away.x, away.z, 3.0);
    g.limo_into(f, r, away.with_y(floor), 0.0).unwrap();
    let k = g
        .comebacks
        .iter()
        .position(|c| c.kind == crate::comeback::Kind::Limo)
        .unwrap();
    let mut secs = None;
    for t in 1..=(75.0 / DT) as u32 {
        g.step();
        if g.comebacks[k].made >= 1 {
            secs = Some(t as f32 * DT);
            break;
        }
    }
    let (f2, r2) = g.limo_slots().expect("a fresh one");
    let (fp2, _) = pose(&g.world, g.vehs[f2].built.chassis).unwrap();
    let limos = g.limos.len();
    println!(
        "LIMO HOME: a fresh one at home after {secs:?} s, {:.2} m from its place, welded {}; limos in the world {limos}",
        (fp2 - home).with_y(0.0).length(),
        g.limo_whole(f2)
    );
    assert!(secs.is_some() && g.limo_whole(f2) && limos == 2);
    let _ = r2;
}

#[test]
fn the_weld_holds_through_kerbs_and_turns_and_snaps_falling_across_a_barrier() {
    // a kerb struck square at 50 km/h and the whole lock held at 40 km/h leave it whole, as a fall of
    // half a metre across a barrier under its middle does; from a metre and a half it snaps
    let (kf, kt, kerb_holds, kax) = kerb(50.0, 0.0);
    let (tf, tt, turn_holds, bent, _, tax) = turn(40.0, 1.0, 6.0);
    let (lf, lt, low_holds, lax) = ledge(0.5);
    let (hf, ht, high_holds, hax) = ledge(1.5);
    println!(
        "LIMO WELD: a kerb at 50 km/h {kf:.0} kN, {kt:.0} kN·m {kax}, holds {kerb_holds}; the whole lock at 40 km/h {tf:.0} kN, {tt:.0} kN·m {tax}, bent {bent:.3}°, holds {turn_holds}; a fall of 0.5 m across a barrier {lf:.0} kN, {lt:.0} kN·m {lax}, holds {low_holds}; of 1.5 m {hf:.0} kN, {ht:.0} kN·m {hax}, holds {high_holds}"
    );
    assert!(kerb_holds && turn_holds && low_holds, "whole");
    assert!(bent < 0.5, "stiff");
    assert!(!high_holds, "snapped");
}

/// Where a rider walking to the back of the standing limo's room stops (`LIMO_TRACE`).
#[test]
#[ignore = "a measure: cargo test -p play --release limo_walk_back -- --ignored --nocapture"]
fn limo_walk_back() {
    let (mut g, _, r) = limo_floor(1);
    let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    stand(&mut g, 0, rp + rq * Vec3::new(0.2, 0.05, -0.6));
    let back = rq * -Vec3::Z;
    for k in 0..180 {
        g.players[0].input.yaw = (-back.x).atan2(-back.z);
        g.players[0].input.f = 1.0;
        g.step();
        if k % 15 == 0 {
            let p = feet(&g, 0);
            let (floor, on) = g.ridden(0);
            println!(
                "WALK {:.2} s: at {:?} in the back half's frame, on its floor {} ({on})",
                k as f32 * DT,
                rq.inverse() * (p - rp),
                floor.is_some()
            );
        }
    }
}

/// Out of its place by the court house and round the corner at the next crossing, the whole lock held
/// at a walk once its front is into the crossing: left (east, across the street) or right (west):
/// how far it turned, where its front half's middle ended against the cross street's middle (m,
/// along the street it came up), and whether the weld held.
fn round_the_corner(left: bool) -> (f32, f32, bool) {
    round_the_corner_traced(left, false)
}

fn round_the_corner_traced(left: bool, trace: bool) -> (f32, f32, bool) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.step();
    for _ in 0..60 {
        g.step();
    }
    let (f, _) = g.limo_slots().expect("the limo");
    g.enter_running(0, f).expect("in it");
    let (p0, q0) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    let ahead = q0 * Vec3::Z;
    // (the next street across its way)
    let cross = g
        .city
        .streets
        .iter()
        .copied()
        .filter(|&s| s > p0.z + 3.0)
        .fold(f32::MAX, f32::min);
    let heading = |g: &Game| {
        let (_, q) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
        let n = q * Vec3::Z;
        n.x.atan2(n.z)
    };
    let h0 = heading(&g);
    if trace && let Ok(mut t) = g.flesh_contacts.trace.write() {
        // (every contact of the limo's with another vehicle's part, by name)
        let (b0, b1) = g.limo_slots().expect("the limo");
        for (k, v) in g.vehs.iter().enumerate() {
            let limo = k == b0 || k == b1;
            let tag = if limo { String::new() } else { "~".into() };
            t.insert(v.built.chassis, format!("{tag}{}{k}:chassis", v.model));
            for p in &v.built.panels {
                t.insert(p.body, format!("{tag}{}{k}:{}", v.model, p.id));
            }
        }
    }
    let mut turning = false;
    let mut turned = 0.0f32;
    for _ in 0..(60.0 / DT) as usize {
        let (p, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
        if !turning && (p - p0).dot(ahead) > cross - p0.z - 6.0 {
            turning = true;
        }
        let s = if turning {
            if left { -1.0 } else { 1.0 }
        } else {
            0.0
        };
        drive(&mut g, f, if turning { 8.0 } else { 15.0 }, s);
        if trace {
            // (every cage's touch on the limo's bodies this tick, and the limo's place)
            let (b0, b1) = g.limo_slots().expect("the limo");
            let limo: std::collections::HashSet<BodyId> = [b0, b1]
                .iter()
                .flat_map(|&v| {
                    std::iter::once(g.vehs[v].built.chassis)
                        .chain(g.vehs[v].built.panels.iter().map(|p| p.body))
                })
                .collect();
            if g.tick % 30 == 0 && g.vehs.len() > 24 {
                let (sp, sq) = pose(&g.world, g.vehs[24].built.chassis).unwrap();
                let (lp, lq) = pose(&g.world, g.vehs[b0].built.chassis).unwrap();
                println!(
                    "LIMOPLACE t {:.2} the {} 24 at {sp:.2?} heading {:.1}°, the limo at {lp:.2?} heading {:.1}°",
                    g.tick as f32 * DT,
                    g.vehs[24].model,
                    (sq * Vec3::Z).x.atan2((sq * Vec3::Z).z).to_degrees(),
                    (lq * Vec3::Z).x.atan2((lq * Vec3::Z).z).to_degrees()
                );
            }
            for c in g.cagecars.iter() {
                let (cp, cr) = pose(&g.world, c.chassis).unwrap();
                if c.slot == 24 && g.tick % 30 == 0 {
                    let (lp, _) = pose(&g.world, g.vehs[b0].built.chassis).unwrap();
                    println!(
                        "LIMOTOUCH t {:.2} sedan 24 asleep {} touches {} the limo {:.1} m off",
                        g.tick as f32 * DT,
                        g.world.body(c.chassis).is_ok_and(|b| b.is_sleeping()),
                        c.body.touched().count(),
                        (lp - cp).length()
                    );
                }
                for (a, b, hit, at, imp) in c.body.touched() {
                    if limo.contains(&hit) && imp.length() > 0.5 {
                        println!(
                            "LIMOTOUCH t {:.2} the {} (slot {}) points {a}-{b} at {:.2?} in its frame, {:.0} N",
                            g.tick as f32 * DT,
                            g.vehs[c.slot].model,
                            c.slot,
                            cr.inverse() * (at - cp),
                            imp.length() / DT
                        );
                    }
                }
            }
        }
        let mut d = heading(&g) - h0;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        turned = d.abs().to_degrees();
        if turned > 85.0 {
            break;
        }
    }
    let (p, _) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
    (turned, p.z - cross, g.limo_whole(f))
}

#[test]
fn the_limo_gets_out_of_its_place_and_round_the_corner() {
    // driven out of its place by the court house up the main street, it turns into the next cross
    // street either way, its front half's middle ending in the cross street's carriageway (8 m either
    // side of its middle), welded
    let (lt, lz, lw) = round_the_corner(true);
    let (rt, rz, rw) = round_the_corner(false);
    println!(
        "LIMO CORNER: left (across the street) turned {lt:.0}°, its front half's middle {lz:.1} m from the cross street's middle, welded {lw}; right {rt:.0}°, {rz:.1} m, welded {rw}"
    );
    assert!(lt > 80.0 && lz.abs() < 8.0 && lw, "left");
    assert!(rt > 80.0 && rz.abs() < 8.0 && rw, "right");
}

/// Its turning circle at a walk (`kmh`), the whole lock to the left held over a whole turn: the
/// widest across of the path its outer front tyre's outside edge traces (kerb to kerb) and of the
/// back half's outer back corner's, the weld's most and whether it holds.
fn circle(kmh: f32) -> (f32, f32, f32, f32, bool, String) {
    let (mut g, f, r) = at_the_wheel(1);
    let w = &g.vehs[f].file.wheels;
    let tyre = Vec3::new(
        -(w.track / 2.0 + w.width / 2.0),
        0.0,
        w.wheelbase / 2.0 + w.offset,
    );
    let corner = Vec3::new(-1.19, 0.0, -2.32);
    super::busroll::up_to(&mut g, f, kmh);
    fresh(&mut g, f);
    let (mut kerb, mut wall) = (Vec::new(), Vec::new());
    let heading = |g: &Game| {
        let (_, q) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
        let n = q * Vec3::Z;
        n.x.atan2(n.z)
    };
    let (mut last, mut turned) = (heading(&g), 0.0f32);
    for _ in 0..(90.0 / DT) as usize {
        drive(&mut g, f, kmh, -1.0);
        let h = heading(&g);
        let mut d = h - last;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        last = h;
        turned += d.abs();
        if turned > std::f32::consts::FRAC_PI_2 {
            let (fp, fq) = pose(&g.world, g.vehs[f].built.chassis).unwrap();
            let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
            kerb.push(fp + fq * tyre);
            wall.push(rp + rq * corner);
        }
        if turned > std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU {
            break;
        }
    }
    let widest = |pts: &[Vec3]| {
        let mut m = 0.0f32;
        for a in pts.iter().step_by(5) {
            for b in pts.iter().step_by(5) {
                m = m.max((*a - *b).with_y(0.0).length());
            }
        }
        m
    };
    let (fo, to, whole) = weld(&g, f);
    (widest(&kerb), widest(&wall), fo, to, whole, axes(&g, f))
}

/// The turning circle (`LIMO_KMH`, 8 by default; `LIMO_HOLD=1` for a weld that never lets go).
#[test]
#[ignore = "a measure: cargo test -p play --release limo_circle -- --ignored --nocapture"]
fn limo_circle() {
    let kmh = std::env::var("LIMO_KMH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8.0);
    let (kerb, wall, fo, to, whole, ax) = circle(kmh);
    println!(
        "LIMO CIRCLE at {kmh} km/h: {kerb:.1} m kerb to kerb (its outer front tyre), {wall:.1} m by its back half's outer back corner; the weld {fo:.0} kN, {to:.0} kN·m {ax}, holds {whole}"
    );
}

/// The room's height over its floor: the lowest of the back half's roof over the highest of its
/// floor and its frame (m).
fn room_clear(g: &Game, r: usize) -> f32 {
    let f = &g.vehs[r].file;
    let frame = std::iter::once(f.chassis.size[1] / 2.0)
        .chain(f.chassis.parts.iter().map(|p| p.at[1] + p.size[1] / 2.0))
        .chain(
            f.panels
                .iter()
                .filter(|p| p.id == "floor")
                .map(|p| p.at[1] + p.size[1] / 2.0),
        )
        .fold(f32::MIN, f32::max);
    let roof = f
        .panels
        .iter()
        .filter(|p| p.id == "roof")
        .map(|p| p.at[1] - p.size[1] / 2.0)
        .fold(f32::MAX, f32::min);
    roof - frame
}

#[test]
fn limo_riders_stay_in_its_room_wherever_they_stand() {
    // D-168's limo note fixed (D-170): a rider stood in the back half's room anywhere across it,
    // the limo driven up to 30 km/h and on: in the room the whole 10 s. The frames' tops stood 8 cm
    // through the riders' floor, and over them the room was 1.80 m, a player's height: pressed
    // between the frame and the roof they stuck where they were and the limo drove out from under
    // them, through its seats and out of its back
    let xs = [-0.4, 0.0, 0.19, 0.21, 0.3, 0.4, 0.42];
    let mut out = Vec::new();
    let mut clear = f32::NAN;
    for &x in &xs {
        let (mut g, f, r) = at_the_wheel(2);
        clear = room_clear(&g, r);
        let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        stand(&mut g, 1, rp + rq * Vec3::new(x, 0.05, -0.9));
        for _ in 0..30 {
            g.step();
        }
        let mut inside = true;
        for _ in 0..(10.0 / DT) as usize {
            drive(&mut g, f, 30.0, 0.0);
            inside &= g.players[1]
                .character
                .and_then(|c| g.world.character(c).ok())
                .map(|c| Vec3::from(c.position()) + Vec3::Y * 1.0)
                .is_some_and(|eye| g.in_limo_room(r, eye));
        }
        let (p, how) = whereabouts(&g, 1);
        let (bp, bq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        let l = bq.inverse() * (p - bp);
        out.push((x, inside, how, l, forward(&g, f) * 3.6));
    }
    let said: Vec<String> = out
        .iter()
        .map(|(x, inside, how, l, kmh)| {
            format!(
                "from {x:.2} across: in the room throughout {inside} ({how} at {:.2} across, {:.2} along, {:.1} km/h)",
                l.x, l.z, kmh
            )
        })
        .collect();
    println!(
        "LIMO ROOM: {clear:.3} m clear over the frame and the floor; {}",
        said.join("; ")
    );
    assert!(
        clear >= HEIGHT + 0.04,
        "taller than a player and Jolt's paddings"
    );
    assert!(out.iter().all(|o| o.1), "every rider stayed in");
}

#[test]
fn limo_hard_stop_slides_a_standing_rider_forward_through_its_room() {
    // the finding of D-170 pinned: from 30 km/h with S held a standing rider in the back half is
    // left behind its floor (D-111: it pulls their feet no harder than footing) and slides forward
    // along the open room through the break, on their feet and inside it all the way, to its
    // front, never through anything. (Before D-170 the riders' test passed its hard stop only
    // because its rider was wedged over the frame.)
    let (mut g, f, r) = at_the_wheel(2);
    let footing = g.settings.get(settings::K::Footing);
    let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    stand(&mut g, 1, rp + rq * Vec3::new(0.4, 0.05, -0.9));
    for _ in 0..30 {
        g.step();
    }
    for _ in 0..(10.0 / DT) as usize {
        drive(&mut g, f, 30.0, 0.0);
    }
    let kmh = forward(&g, f) * 3.6;
    let along = |g: &Game| {
        let (bp, bq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        (bq.inverse() * (whereabouts(g, 1).0 - bp)).z
    };
    let fwd = |g: &Game| pose(&g.world, g.vehs[f].built.chassis).unwrap().1 * Vec3::Z;
    let from = along(&g);
    let (v0, c0) = (g.players[1].went.dot(fwd(&g)), forward(&g, f));
    let (mut inside, mut on_foot, mut most_out) = (true, true, 0.0f32);
    let (mut v1, mut c1) = (v0, c0);
    for k in 0..(4.0 / DT) as usize {
        drive(&mut g, f, 0.0, 0.0);
        let eye = whereabouts(&g, 1).0 + Vec3::Y * 1.0;
        inside &= g.in_limo_room(r, eye) || g.in_limo_room(f, eye);
        on_foot &= g.players[1].mode == Mode::Walk;
        let (bp, bq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        most_out = most_out.max((bq.inverse() * (eye - bp)).x.abs());
        if k + 1 == (1.0 / DT) as usize {
            (v1, c1) = (g.players[1].went.dot(fwd(&g)), forward(&g, f));
        }
    }
    let slid = along(&g) - from;
    let (rider_slows, limo_slows) = (v0 - v1, c0 - c1);
    println!(
        "LIMO HARD STOP: from {kmh:.1} km/h with S held, the limo slowed {limo_slows:.2} m/s in its first second and the standing rider {rider_slows:.2} m/s (footing {footing} m/s²); the rider slid {slid:.2} m forward along the room (from {from:.2} to {:.2} along the back half's middle), on their feet throughout {on_foot}, inside the room throughout {inside}, at most {most_out:.2} m across",
        along(&g)
    );
    assert!(
        limo_slows > footing * 1.2,
        "a hard stop, harder than footing"
    );
    assert!(
        rider_slows <= footing * 1.1,
        "slowed by their footing alone"
    );
    assert!(slid > 1.0, "slid forward along the room");
    assert!(
        on_foot && inside,
        "inside the room on their feet: a slide, not a pass-through"
    );
}

/// A probe (D-170): a rider stood in the back half at `LIMO_X` across (0.4: where D-168 found them
/// leaving through its back) and `LIMO_Z` along (-0.9), the limo driven to 30 km/h: where they are
/// and what they touch every quarter second.
#[test]
#[ignore = "a probe: cargo test -p play --release limo_back_probe -- --ignored --nocapture"]
fn limo_back_probe() {
    let x = std::env::var("LIMO_X")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.4f32);
    let z = std::env::var("LIMO_Z")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(-0.9f32);
    let (mut g, f, r) = at_the_wheel(2);
    let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    stand(&mut g, 1, rp + rq * Vec3::new(x, 0.05, z));
    for _ in 0..30 {
        g.step();
    }
    let name = |g: &Game, b: BodyId| {
        g.vehs
            .iter()
            .find_map(|v| {
                (v.built.chassis == b)
                    .then(|| format!("{} chassis", v.model))
                    .or_else(|| {
                        v.built
                            .panels
                            .iter()
                            .find(|q| q.body == b)
                            .map(|q| format!("{} {}", v.model, q.id))
                    })
            })
            .unwrap_or_else(|| format!("{b:?}"))
    };
    let every: usize = std::env::var("LIMO_EVERY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let from: f32 = std::env::var("LIMO_FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let to: f32 = std::env::var("LIMO_TO")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10.0);
    for k in 0..(to / DT) as usize {
        drive(&mut g, f, 30.0, 0.0);
        if k % every == 0 && k as f32 * DT >= from {
            let (p, how) = whereabouts(&g, 1);
            let (bp, bq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
            let l = bq.inverse() * (p - bp);
            let mut touch = vec![format!(
                "vel {:?} carried {:?} went {:?} floor {:?}",
                bq.inverse() * g.players[1].vel,
                bq.inverse() * g.players[1].ride_vel,
                bq.inverse() * g.players[1].went,
                g.ridden(1).0.map(|f| bq.inverse() * f.vel)
            )];
            if let Some(c) = g.players[1]
                .character
                .and_then(|c| g.world.character(c).ok())
            {
                for t in c.active_contacts() {
                    if let Some(b) = t.body {
                        let n = bq.inverse() * Vec3::from(t.contact_normal);
                        touch.push(format!(
                            "{} n({:.2},{:.2},{:.2}) d{:.3}{}{} v{:?}",
                            name(&g, b),
                            n.x,
                            n.y,
                            n.z,
                            t.distance,
                            if t.had_collision { "" } else { " (near)" },
                            if t.was_discarded { " (discarded)" } else { "" },
                            bq.inverse() * Vec3::from(t.linear_velocity)
                        ));
                    }
                }
                println!(
                    "PROBE {:.2} s {:.1} km/h {how} at ({:.3}, {:.3}, {:.3}) {:?}: {}",
                    k as f32 * DT,
                    forward(&g, f) * 3.6,
                    l.x,
                    l.y,
                    l.z,
                    c.ground_state(),
                    touch.join("; ")
                );
            }
        }
    }
}

/// Softcar2-on's probe: the right turn of `the_limo_gets_out_of_its_place_and_round_the_corner`,
/// each cage's touches on the limo printed (`PLAY_CAGE=0` plain).
#[test]
#[ignore = "a measure: cargo test -p play --release limo_corner_touches -- --ignored --nocapture"]
fn limo_corner_touches() {
    let (t, z, w) = round_the_corner_traced(false, true);
    println!("LIMOTOUCH right: turned {t:.0}°, {z:.1} m, welded {w}");
}

/// Softcar2-on's probe: what of the town stands within 15 m of the limo's home, by list.
#[test]
#[ignore = "a measure: cargo test -p play --release limo_neighbours -- --ignored --nocapture"]
fn limo_neighbours() {
    let g = Game::new(1987, &repo_root()).expect("a game");
    let Some(h) = g.city.homes.iter().find(|h| h.kind == city::HomeKind::Limo) else {
        return;
    };
    let at = Vec3::from(h.at);
    println!("LIMONEAR the limo's home at {at:.2?}");
    for (i, o) in g.city.homes.iter().enumerate() {
        let p = Vec3::from(o.at);
        if (p - at).with_y(0.0).length() < 15.0 {
            println!(
                "LIMONEAR home {i} {} ({}) at {p:.2?} heading {}",
                o.model, o.name, o.heading
            );
        }
    }
    for k in &g.city.cars {
        if (k.at.x - at.x).abs() < 8.0 && k.at.z > at.z - 40.0 && k.at.z < at.z + 60.0 {
            println!("LIMONEAR car at {:.2?} yaw {}", k.at, k.yaw);
        }
    }
    if let Some((f, r)) = g.limo_slots() {
        for s in [f, r] {
            let v = &g.vehs[s];
            let (lo, hi) = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .filter_map(|b| g.world.body(b).ok().map(|b| Vec3::from(b.position()).z))
                .fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(z), b.max(z)));
            println!("LIMONEAR limo half {s}: its bodies' places from z {lo:.2} to {hi:.2}");
        }
    }
    for p in &g.city.parked {
        if (p.at - at).with_y(0.0).length() < 15.0 {
            println!("LIMONEAR parked at {:.2?} heading {}", p.at, p.heading);
        }
    }
}
