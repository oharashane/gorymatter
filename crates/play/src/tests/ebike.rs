//! The city e-bike (D-119), measured against the motorbike on a floor of its own, and its racks
//! in the town.

use super::*;

/// The floor's middle: far from the town, 3 km long along z.
const FLOOR: Vec3 = Vec3::new(1000.0, 0.0, 0.0);
const HALF: f32 = 1500.0;

/// A game with player 0 on a fresh `model` ("ebike" or "motorbike") at the near end of a floor of
/// its own (tilted `deg` down along +z), facing along it, settled; its slot.
pub(super) fn riding(model: &'static str, deg: f32) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    // (the racks and their bikes are made at the first step)
    g.step();
    let tilt = Quat::from_rotation_x(deg.to_radians());
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, HALF)).unwrap(),
            &BodySettings::new_static()
                .position(v3(FLOOR + tilt * Vec3::new(0.0, -1.0, 0.0)))
                .rotation(tilt.into())
                .friction(0.9),
        )
        .unwrap();
    let start = FLOOR + tilt * Vec3::new(0.0, 0.0, -HALF + 40.0);
    let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle(model, file, group, start, 0.0, false, None)
        .unwrap();
    for _ in 0..30 {
        g.step();
    }
    if model == "ebike" {
        g.enter_vehicle(0, slot).expect("on it");
    } else {
        g.enter_running(0, slot).expect("on it");
    }
    for _ in 0..30 {
        g.step();
    }
    (g, slot)
}

/// Its speed along its nose (km/h), its heading (rad), its lean (deg), its place.
pub(super) fn state(g: &Game, slot: usize) -> (f32, f32, f32, Vec3) {
    let c = g.vehs[slot].built.chassis;
    let (p, r) = pose(&g.world, c).expect("its frame");
    let v = g
        .world
        .body(c)
        .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
    let nose = r * Vec3::Z;
    (
        v.dot(nose) * 3.6,
        nose.x.atan2(nose.z),
        g.vehs[slot].built.lean(&g.world).0.to_degrees(),
        p,
    )
}

/// One tick with W/S at `f` and A/D at `s`; the motorbike's rider shifts up at its shift revs
/// (off the gas for the press, D-85).
pub(super) fn tick(g: &mut Game, slot: usize, f: f32, s: f32) {
    g.players[0].input.f = f;
    g.players[0].input.s = s;
    if g.vehs[slot].model == "motorbike" {
        let rpm = match g.vehs[slot].built.vehicle {
            Ride::Bike(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
            Ride::Tracked(id) => g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
            Ride::Car(_) => 0.0,
        };
        let top = g.vehs[slot].file.gearbox.ratios.len() as i32;
        if f > 0.0
            && rpm > g.vehs[slot].file.engine.shift[0]
            && g.vehs[slot].gear == g.vehs[slot].want
            && g.vehs[slot].gear < top
        {
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
        }
    }
    g.step();
}

/// Whether it is down: leaning past a fallen bike's lean, or its rider thrown off.
fn down(g: &Game, slot: usize) -> bool {
    g.vehs[slot].built.lean(&g.world).0.abs() > FALLEN_LEAN || !g.vehs[slot].built.ridden()
}

/// Brought to `kmh` with W, then held there a second (the keys centred).
fn to_speed(g: &mut Game, slot: usize, kmh: f32) {
    for _ in 0..(60.0 / DT) as u32 {
        if state(g, slot).0 >= kmh - 0.5 {
            break;
        }
        tick(g, slot, 1.0, 0.0);
    }
    for _ in 0..(1.0 / DT) as u32 {
        let v = state(g, slot).0;
        tick(g, slot, ((kmh - v) * 0.3).clamp(0.0, 1.0), 0.0);
    }
}

/// W held from a standstill: seconds to 25 and to 40 km/h (none, not in the time), and the speed
/// after `secs`.
pub(super) fn pull(model: &'static str, secs: f32) -> (Option<f32>, Option<f32>, f32) {
    let (mut g, slot) = riding(model, 0.0);
    let (mut t25, mut t40) = (None, None);
    let mut t = 0.0;
    for _ in 0..(secs / DT) as u32 {
        tick(&mut g, slot, 1.0, 0.0);
        t += DT;
        let v = state(&g, slot).0;
        if t25.is_none() && v >= 25.0 {
            t25 = Some(t);
        }
        if t40.is_none() && v >= 40.0 {
            t40 = Some(t);
        }
    }
    (t25, t40, state(&g, slot).0)
}

/// At `kmh`, A held to `s` of the keys' lean for `secs`, the speed held with W: the radius of the
/// turn over its last two seconds (m), the most lean (deg), and whether it went down.
pub(super) fn turn(model: &'static str, kmh: f32, s: f32, secs: f32) -> (f32, f32, bool) {
    let (mut g, slot) = riding(model, 0.0);
    to_speed(&mut g, slot, kmh);
    let (mut most, mut fell) = (0.0f32, false);
    let n = (secs / DT) as u32;
    let mut turned = 0.0f32;
    let mut speeds = 0.0f32;
    let mut counted = 0;
    let mut last = state(&g, slot).1;
    for i in 0..n {
        let v = state(&g, slot).0;
        tick(&mut g, slot, ((kmh - v) * 0.3).clamp(0.0, 1.0), -s);
        let (v, h, lean, _) = state(&g, slot);
        most = most.max(lean.abs());
        fell |= down(&g, slot);
        let mut d = h - last;
        d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        last = h;
        if i >= n - (2.0 / DT) as u32 {
            turned += d.abs();
            speeds += v / 3.6;
            counted += 1;
        }
    }
    let rate = turned / (counted as f32 * DT);
    let v = speeds / counted.max(1) as f32;
    (v / rate.max(1e-4), most, fell)
}

/// At `kmh`, a lane change by the keys: D for `hold` s, A for `hold` s, then the keys centred
/// 3 s, the speed held with W: how far it moved aside (m), the most lean (deg), its heading at
/// the end against where it started (deg), and whether it went down.
pub(super) fn lane(model: &'static str, kmh: f32, hold: f32) -> (f32, f32, f32, bool) {
    let (mut g, slot) = riding(model, 0.0);
    to_speed(&mut g, slot, kmh);
    let (_, h0, _, p0) = state(&g, slot);
    let side = Vec3::new(h0.cos(), 0.0, -h0.sin());
    let (mut most, mut fell) = (0.0f32, false);
    let ticks = ((2.0 * hold + 3.0) / DT) as u32;
    for i in 0..ticks {
        let t = i as f32 * DT;
        let s = if t < hold {
            1.0
        } else if t < 2.0 * hold {
            -1.0
        } else {
            0.0
        };
        let v = state(&g, slot).0;
        tick(&mut g, slot, ((kmh - v) * 0.3).clamp(0.0, 1.0), s);
        let lean = state(&g, slot).2;
        most = most.max(lean.abs());
        fell |= down(&g, slot);
    }
    let (_, h, _, p) = state(&g, slot);
    let mut d = h - h0;
    d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
    ((p - p0).dot(side).abs(), most, d.to_degrees(), fell)
}

/// From `kmh`, S held to a stop: metres, seconds, the most its tail rose (deg of pitch), and
/// whether its rider stayed on.
pub(super) fn stop(model: &'static str, kmh: f32) -> (f32, f32, f32, bool) {
    let (mut g, slot) = riding(model, 0.0);
    to_speed(&mut g, slot, kmh);
    let p0 = state(&g, slot).3;
    let mut t = 0.0;
    let mut pitch = 0.0f32;
    for _ in 0..(10.0 / DT) as u32 {
        tick(&mut g, slot, -1.0, 0.0);
        t += DT;
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("its frame");
        pitch = pitch.max((-(r * Vec3::Z).y).asin().to_degrees());
        if state(&g, slot).0 < 0.5 {
            break;
        }
    }
    let p = state(&g, slot).3;
    (
        (p - p0).with_y(0.0).length(),
        t,
        pitch,
        g.vehs[slot].built.ridden(),
    )
}

/// Down a floor tilted `deg`, W held (`gas`) or coasting, from a standstill: its speed after
/// `secs` (km/h).
pub(super) fn downhill(model: &'static str, deg: f32, gas: bool, secs: f32) -> f32 {
    let (mut g, slot) = riding(model, deg);
    for _ in 0..(secs / DT) as u32 {
        tick(&mut g, slot, if gas { 1.0 } else { 0.0 }, 0.0);
    }
    state(&g, slot).0
}

/// A kerb across its way 30 m ahead, the town's (0.15 m up, its edge a slope `KERB_SLOPE` wide)
/// or a step as high: ridden over at `kmh` straight on, held there until 3 m past the edge:
/// whether it got up onto it, whether its rider stayed on and it stood, the most lean (deg) and
/// the hardest jolt up (m/s², the frame's vertical speed changing in a tick).
pub(super) fn kerb(model: &'static str, kmh: f32, sloped: bool) -> (bool, bool, f32, f32) {
    let (mut g, slot) = riding(model, 0.0);
    let p = state(&g, slot).3;
    let edge = p.z + 30.0;
    let h = city::KERB_HEIGHT;
    // the kerb's top: a box from its edge on; its slope a wedge before it
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(20.0, h / 2.0, 50.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(p.x, h / 2.0, edge + 50.0))
                .friction(0.9),
        )
        .unwrap();
    if sloped {
        let w = city::KERB_SLOPE;
        let pts: Vec<oxijolt::Vec3> = [
            (-20.0, 0.0, -w),
            (20.0, 0.0, -w),
            (-20.0, 0.0, 0.0),
            (20.0, 0.0, 0.0),
            (-20.0, h, 0.0),
            (20.0, h, 0.0),
        ]
        .iter()
        .map(|&(x, y, z)| oxijolt::Vec3::new(x, y, z))
        .collect();
        g.world
            .create_body(
                &Shape::new_convex_hull(&pts).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(p.x, 0.0, edge))
                    .friction(0.9),
            )
            .unwrap();
    }
    let y0 = state(&g, slot).3.y;
    let (mut most, mut jolt) = (0.0f32, 0.0f32);
    let mut vy = 0.0;
    let mut past = 0.0;
    for _ in 0..(30.0 / DT) as u32 {
        let (v, _, lean, at) = state(&g, slot);
        tick(&mut g, slot, ((kmh - v) * 0.3).clamp(0.0, 1.0), 0.0);
        if at.z > edge - 3.0 {
            most = most.max(lean.abs());
            let now = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| b.linear_velocity().y);
            jolt = jolt.max((now - vy) / DT);
            vy = now;
        }
        if at.z > edge + 3.0 {
            past += DT;
            if past > 1.0 {
                break;
            }
        }
    }
    let at = state(&g, slot).3;
    let up = at.y > y0 + 0.7 * h && at.z > edge + 3.0;
    (
        up,
        g.vehs[slot].built.ridden() && !down(&g, slot),
        most,
        jolt,
    )
}

/// Into a wall square on at `kmh`: whether its rider was thrown, what came off the bike, its
/// frame's tilt from upright 6 s on (deg), and whether the rider died.
pub(super) fn wall(model: &'static str, kmh: f32) -> (bool, Vec<String>, f32, bool) {
    let (mut g, slot) = riding(model, 0.0);
    to_speed(&mut g, slot, kmh);
    let p = state(&g, slot).3;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(4.0, 2.0, 0.5)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(p.x, 2.0, p.z + 12.0))
                .friction(0.6),
        )
        .unwrap();
    let (mut thrown, mut died) = (false, false);
    for _ in 0..(6.0 / DT) as u32 {
        let v = state(&g, slot).0;
        let f = if thrown {
            0.0
        } else {
            ((kmh - v) * 0.3).clamp(0.0, 1.0)
        };
        tick(&mut g, slot, f, 0.0);
        thrown |= !g.vehs[slot].built.ridden();
        died |= matches!(g.players[0].mode, Mode::Dead { .. });
    }
    let rider = g.vehs[slot]
        .file
        .rider
        .as_ref()
        .map(|r| r.panels.clone())
        .unwrap_or_default();
    let off: Vec<String> = g.vehs[slot]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none() && !rider.contains(&p.id))
        .map(|p| p.id.clone())
        .collect();
    let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("its frame");
    let tilt = (r * Vec3::Y).angle_between(Vec3::Y).to_degrees();
    (thrown, off, tilt, died)
}

/// Every measure, the e-bike beside the motorbike (run by hand: `cargo test -p play --release
/// ebike_measures -- --ignored --nocapture`).
#[test]
#[ignore]
fn ebike_measures() {
    let what = std::env::var("EBIKE_WHAT").unwrap_or("pull,turn,lane,stop,kerb,down,wall".into());
    let on = |w: &str| what.split(',').any(|x| x == w);
    let models: Vec<&'static str> = if on("bikeonly") {
        vec!["ebike"]
    } else {
        vec!["ebike", "motorbike"]
    };
    for model in models {
        if on("pull") {
            let (t25, t40, top) = pull(model, if model == "ebike" { 60.0 } else { 30.0 });
            eprintln!(
                "EBIKE {model}: W held from a standstill: 25 km/h at {t25:?} s, 40 at {t40:?} s, {top:.1} km/h at the end"
            );
        }
        let turns: Vec<(f32, f32)> = if on("lowturn") {
            vec![
                (5.0, 1.0),
                (7.0, 1.0),
                (9.0, 1.0),
                (11.0, 1.0),
                (13.0, 1.0),
                (15.0, 1.0),
                (17.0, 1.0),
            ]
        } else {
            vec![
                (3.0, 1.0),
                (6.0, 1.0),
                (9.0, 1.0),
                (12.0, 1.0),
                (16.0, 1.0),
                (20.0, 1.0),
                (30.0, 0.5),
                (30.0, 1.0),
            ]
        };
        for (kmh, s) in turns {
            if !on("turn") {
                break;
            }
            let (r, lean, fell) = turn(model, kmh, s, 6.0);
            eprintln!(
                "EBIKE {model}: at {kmh} km/h, A held to {s} for 6 s: radius {r:.2} m, most lean {lean:.1}°, down {fell}"
            );
        }
        for kmh in [20.0, 35.0] {
            if !on("lane") {
                break;
            }
            let (aside, lean, end, fell) = lane(model, kmh, 0.5);
            eprintln!(
                "EBIKE {model}: lane change at {kmh} km/h (D 0.5 s, A 0.5 s): {aside:.2} m aside, most lean {lean:.1}°, heading {end:.1}° off at the end, down {fell}"
            );
        }
        for kmh in [25.0, 40.0] {
            if !on("stop") {
                break;
            }
            let (m, s, pitch, rider) = stop(model, kmh);
            eprintln!(
                "EBIKE {model}: S from {kmh} km/h: {m:.2} m, {s:.2} s, tail up {pitch:.1}°, rider on {rider}"
            );
        }
        for (sloped, kmh) in [(true, 15.0), (true, 30.0), (false, 15.0)] {
            if !on("kerb") {
                break;
            }
            let (up, riding, lean, jolt) = kerb(model, kmh, sloped);
            eprintln!(
                "EBIKE {model}: a kerb ({}) at {kmh} km/h: up it {up}, riding on {riding}, most lean {lean:.1}°, hardest jolt {jolt:.1} m/s²",
                if sloped { "the town's" } else { "a step" }
            );
        }
    }
    for gas in [false, true] {
        if !on("down") {
            break;
        }
        let v = downhill("ebike", 5.0, gas, 40.0);
        eprintln!("EBIKE ebike: down a 5° slope, W {gas}, 40 s: {v:.1} km/h");
    }
    for (model, kmh) in [("ebike", 41.0), ("motorbike", 41.0), ("ebike", 25.0)] {
        if !on("wall") {
            break;
        }
        let (thrown, off, tilt, died) = wall(model, kmh);
        eprintln!(
            "EBIKE {model}: into a wall at {kmh} km/h: rider thrown {thrown}, died {died}, off it {off:?}, its frame {tilt:.0}° from upright 6 s on"
        );
    }
}

/// The town with `n` players, the racks made (the first step) and the bikes settled in them.
fn town(n: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    for _ in 0..(3.0 / DT) as u32 {
        g.step();
    }
    g
}

/// The e-bike locked in rack `i`.
fn racked(g: &Game, i: usize) -> usize {
    g.racks[i].lock.as_ref().expect("a bike in it").slot
}

/// D-119: two racks, a bike locked in each, standing upright on the sidewalk, asleep in Jolt,
/// nobody on it; neither stands in the road nor on anything but the sidewalk.
#[test]
fn two_racks_hold_a_bike_each_asleep() {
    let g = town(0);
    assert_eq!(g.racks.len(), 2);
    for i in 0..2 {
        let s = racked(&g, i);
        let v = &g.vehs[s];
        let lean = v.built.lean(&g.world).0.to_degrees();
        let asleep = !g.world.body(v.built.chassis).unwrap().is_active();
        let panels_asleep = v
            .built
            .panels
            .iter()
            .all(|p| !g.world.body(p.body).unwrap().is_active());
        let at = g.racks[i].at;
        // (over the town's ground, where it has hills, D-186)
        let ground = g.floor_at(at.x, at.z, 1.0) - g.ground_at(at.x, at.z);
        eprintln!(
            "EBIKE rack {i} at ({:.1}, {:.1}), its ground {ground:.3} m up: its bike in slot {s}, leaning {lean:.2}°, asleep {asleep}, its panels asleep {panels_asleep}, ridden {}",
            at.x,
            at.z,
            v.built.ridden()
        );
        assert_eq!(v.model, "ebike");
        assert!(lean.abs() < 2.0, "upright: {lean}");
        assert!(asleep && panels_asleep, "asleep in its rack");
        assert!(!v.built.ridden() && v.driver.is_none());
        // (on the sidewalk, 0.15 m over the road)
        assert!(
            (ground - city::KERB_HEIGHT).abs() < 0.01,
            "on the sidewalk: {ground}"
        );
        // clear of the town's raised places (D-116): a box round the bike and its post on the
        // ground against each place's footprint
        let q = Quat::from_rotation_y(g.racks[i].heading.to_radians());
        let corners: Vec<Vec3> = [(-0.6, -1.0), (0.6, -1.0), (0.6, 1.0), (-0.6, 1.0)]
            .iter()
            .map(|&(x, z)| at + q * Vec3::new(x, 0.0, z))
            .collect();
        let lo = corners.iter().fold(Vec3::splat(f32::MAX), |a, &c| a.min(c));
        let hi = corners.iter().fold(Vec3::splat(f32::MIN), |a, &c| a.max(c));
        let gap = |r: [f32; 4]| {
            let dx = (r[0] - hi.x).max(lo.x - r[2]).max(0.0);
            let dz = (r[1] - hi.z).max(lo.z - r[3]).max(0.0);
            (dx * dx + dz * dz).sqrt()
        };
        let nearest = g
            .city
            .raised
            .iter()
            .map(|m| (gap(m.rect), m.kind.name()))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        eprintln!("EBIKE rack {i}: the nearest raised place {nearest:?} m off");
        assert!(
            nearest.is_none_or(|(d, _)| d > 0.4),
            "clear of the raised places"
        );
    }
}

/// D-119: E looking at a racked bike gets you on it (out of its lock, no key: W rides it at
/// once); ridden more than 5 m off, a fresh one is locked in the rack `RACK_AFTER` s later, and
/// the one taken stays where it is left.
#[test]
fn e_takes_a_bike_and_a_fresh_one_comes_to_the_rack() {
    let mut g = town(1);
    let s = racked(&g, 0);
    let (p, r) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
    // stood beside its saddle on its right, looking at its saddle
    let feet = p + r * Vec3::new(-0.9, -0.3, -0.2);
    crate::seats::tests::put(&mut g, 0, feet);
    for _ in 0..10 {
        g.step();
    }
    let saddle = p + r * Vec3::new(0.0, 0.2, -0.33);
    g.look_at(0, saddle);
    let seen = g.usable(0);
    crate::seats::tests::press_e(&mut g, 0);
    let on = g.players[0].mode == Mode::Drive { veh: s };
    eprintln!(
        "EBIKE E looking at the racked bike's saddle: would use {seen:?}; on it {on}, locked {}, its key {:?}",
        g.locked(s),
        g.vehs[s].ign.run
    );
    assert!(matches!(seen, Some(usable::Use::Drive { slot, .. }) if slot == s));
    assert!(on && !g.locked(s));
    assert_eq!(g.vehs[s].ign.run, ignition::Run::Off);
    // looking ahead, E does nothing (no key)
    g.players[0].input.look = [0.0, 0.0];
    let ahead = g.usable(0);
    crate::seats::tests::press_e(&mut g, 0);
    assert!(ahead.is_none() && g.players[0].mode == Mode::Drive { veh: s });
    // W rides it off its rack, straight out into the road
    let from = g.racks[0].at;
    let mut t_away = None;
    for i in 0..(8.0 / DT) as u32 {
        g.players[0].input.f = 1.0;
        g.step();
        let at = g.body_at(g.vehs[s].built.chassis);
        if t_away.is_none() && (at - from).with_y(0.0).length() > crate::comeback::AWAY {
            t_away = Some(i as f32 * DT);
        }
        if (at - from).with_y(0.0).length() > 12.0 {
            break;
        }
    }
    g.players[0].input.f = 0.0;
    for _ in 0..(1.5 / DT) as u32 {
        g.players[0].input.f = -1.0;
        g.step();
    }
    let left = g.body_at(g.vehs[s].built.chassis);
    // off it, Q, and the bike left where it is
    g.players[0].input.f = 0.0;
    g.quit_vehicle(0);
    let made0 = g.comebacks.iter().map(|c| c.made).sum::<u32>();
    let mut waited = 0.0;
    while g.comebacks.iter().map(|c| c.made).sum::<u32>() == made0
        && waited < crate::ebike::RACK_AFTER + 5.0
    {
        g.step();
        waited += DT;
    }
    let fresh = racked(&g, 0);
    for _ in 0..(2.0 / DT) as u32 {
        g.step();
    }
    let stands = pose(&g.world, g.vehs[s].built.chassis).map(|p| p.0);
    let fresh_at = g.body_at(g.vehs[fresh].built.chassis);
    let taken_asleep = g
        .world
        .body(g.vehs[s].built.chassis)
        .is_ok_and(|b| !b.is_active());
    eprintln!(
        "EBIKE ridden off: past {} m at {t_away:?} s; a fresh one in the rack {waited:.2} s after getting off (slot {fresh}, {:.2} m from the rack), the one taken still {:?} ({:.2} m from where it was left)",
        crate::comeback::AWAY,
        (fresh_at - from).with_y(0.0).length(),
        stands.is_some(),
        stands.map_or(f32::NAN, |p| (p - left).with_y(0.0).length())
    );
    eprintln!("EBIKE the one taken, left lying: asleep {taken_asleep}");
    assert!(taken_asleep, "the one left lying sleeps");
    assert!(fresh != s && g.vehs[fresh].model == "ebike");
    assert!((fresh_at - from).with_y(0.0).length() < 0.2);
    assert!(stands.is_some_and(|p| (p - left).with_y(0.0).length() < 3.0));
}

/// D-119: a car through a rack tears its bike out of the lock (a hard knock), a light push does
/// not.
#[test]
fn a_hard_knock_tears_a_bike_out_of_its_rack() {
    let mut g = town(0);
    let s = racked(&g, 1);
    let c = g.vehs[s].built.chassis;
    // a shove of 20 N·s at its saddle: still locked
    if let Ok(mut b) = g.world.body_mut(c) {
        let _ = b.add_impulse((Vec3::X * 20.0).into());
    }
    for _ in 0..60 {
        g.step();
    }
    let after_shove = g.locked(s);
    // shoved through as a car at 20 km/h shoves it: its frame pushed along at 5.6 m/s for a
    // fifth of a second
    for _ in 0..12 {
        if let Ok(mut b) = g.world.body_mut(c) {
            b.activate();
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 5.6));
        }
        g.step();
    }
    for _ in 0..20 {
        g.step();
    }
    eprintln!(
        "EBIKE rack lock: after a 20 N·s shove locked {after_shove}; shoved along at 5.6 m/s for 0.2 s locked {}",
        g.locked(s)
    );
    assert!(after_shove && !g.locked(s));
}

/// D-119: the battery pays for the motor: W held on the flat drains it, and flat, W gives the
/// rider's legs alone and it rides slower. Its byte reaches the snapshot as the cyber truck's.
#[test]
fn the_battery_runs_down_and_flat_it_is_slower() {
    let (mut g, slot) = riding("ebike", 0.0);
    for _ in 0..(20.0 / DT) as u32 {
        tick(&mut g, slot, 1.0, 0.0);
    }
    let used = 1.0 - g.vehs[slot].battery.charge;
    let full = state(&g, slot).0;
    g.vehs[slot].battery.charge = 0.0;
    for _ in 0..(30.0 / DT) as u32 {
        tick(&mut g, slot, 1.0, 0.0);
    }
    let flat = state(&g, slot).0;
    let drawn = g.vehs[slot].battery.drawn;
    eprintln!(
        "EBIKE battery ({:.0} Wh): 20 s of W from a standstill used {:.1}% of it ({full:.1} km/h), then flat 30 s of W: {flat:.1} km/h, still {:.3} drawn",
        g.settings.get(settings::K::EbikeBattery),
        used * 100.0,
        drawn * 1000.0
    );
    assert!(used > 0.01 && used < 0.5);
    assert!(flat < full - 8.0 && flat > 8.0);
    assert_eq!(g.vehs[slot].battery.byte(), 0);
}

/// D-119: it builds slowly to about 40 km/h on the flat and turns tighter than the motorbike;
/// it stops from 40 km/h in less than 12 m, its rider on.
#[test]
fn it_builds_slowly_to_about_40_and_turns_tight() {
    let (t25, t40, top) = pull("ebike", 45.0);
    let (r_e, _, down_e) = turn("ebike", 3.0, 1.0, 5.0);
    let (r_m, _, down_m) = turn("motorbike", 3.0, 1.0, 5.0);
    let (r_12, _, down_12) = turn("ebike", 12.0, 1.0, 5.0);
    let (m, s, _, on) = stop("ebike", 40.0);
    eprintln!(
        "EBIKE 25 km/h at {t25:?} s, 40 at {t40:?} s, {top:.1} km/h after 45 s; at 3 km/h full over: radius {r_e:.2} m (down {down_e}), the motorbike's {r_m:.2} m (down {down_m}); at 12 km/h {r_12:.2} m (down {down_12}); S from 40: {m:.2} m, {s:.2} s, rider on {on}"
    );
    assert!(t25.is_some_and(|t| t > 4.0 && t < 12.0));
    assert!(top > 38.0 && top < 46.0, "about 40: {top}");
    assert!(!down_e && !down_m && r_e < r_m);
    assert!(!down_12 && r_12 < 8.0);
    assert!(m < 12.0 && on);
}

/// The server's step (ms, the median and the 90th of 600 after 5 s; the town steps too): the
/// town with its two racked bikes asleep; with them kept awake; with neither in the world; and
/// one bike ridden at 30 km/h on a floor of its own against the same game with its rider off.
#[test]
#[ignore = "a measure: cargo test -p play --release ebike_cost -- --ignored --nocapture"]
fn ebike_cost() {
    let steps = |g: &mut Game, each: &mut dyn FnMut(&mut Game)| -> (f32, f32) {
        for _ in 0..300 {
            each(g);
            g.step();
        }
        let mut ms = Vec::new();
        for _ in 0..600 {
            let t = std::time::Instant::now();
            each(g);
            g.step();
            ms.push(t.elapsed().as_secs_f32() * 1000.0);
        }
        ms.sort_by(f32::total_cmp);
        (ms[300], ms[540])
    };
    let mut g = town(1);
    let asleep = steps(&mut g, &mut |_| {});
    let bikes: Vec<usize> = (0..2).map(|i| racked(&g, i)).collect();
    let awake = steps(&mut g, &mut |g: &mut Game| {
        for &s in &bikes {
            let bodies: Vec<BodyId> = std::iter::once(g.vehs[s].built.chassis)
                .chain(g.vehs[s].built.panels.iter().map(|p| p.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                }
            }
        }
    });
    let mut g = town(1);
    for i in 0..2 {
        let s = racked(&g, i);
        g.despawn_vehicle(s);
    }
    // (none comes back while measured: a home's fresh one waits `RACK_AFTER`)
    let none = steps(&mut g, &mut |_| {});
    let (mut g, slot) = riding("ebike", 0.0);
    to_speed(&mut g, slot, 30.0);
    let ridden = steps(&mut g, &mut |g: &mut Game| {
        let v = state(g, slot).0;
        g.players[0].input.f = ((30.0 - v) * 0.3).clamp(0.0, 1.0);
    });
    g.quit_vehicle(0);
    let off = steps(&mut g, &mut |_| {});
    println!(
        "EBIKE COST: a step, median and 90th, ms: the town, its two racked bikes asleep {:.2}, {:.2}; kept awake {:.2}, {:.2}; neither in the world {:.2}, {:.2}; one ridden at 30 km/h on a floor {:.2}, {:.2}; its rider off {:.2}, {:.2}",
        asleep.0, asleep.1, awake.0, awake.1, none.0, none.1, ridden.0, ridden.1, off.0, off.1
    );
}

/// D-119 (D-86): the e-bike is open: a zombie set down beside its rider bites him.
#[test]
fn a_zombie_bites_an_ebike_rider() {
    // (whether it bites within 10 s is a roll of its dice: any body made before it turns them,
    // the dealership's made at the first step among them, D-128. Over twenty rolls,
    // `ebike_bite_dice`, 11 bit with the dealership's bodies in and 11 with them out, the rolls
    // the same but for the test's own and one other. So its spot first, then up to two more of
    // those rolls within 0.3 m of it, and one of the three biting is the claim)
    let mut rolls = Vec::new();
    for k in 0..3 {
        let (mut g, slot) = riding("ebike", 0.0);
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let at = (p + r * Vec3::new(0.9, 0.0, -0.2)).with_y(0.0) + bite_spot(k);
        g.spawn_zombie(at, 0.0).expect("a zombie");
        let mut bitten = None;
        for t in 0..600 {
            g.step();
            if g.injured(0) {
                bitten = Some(t as f32 * DT);
                break;
            }
        }
        rolls.push(bitten);
        if bitten.is_some() {
            break;
        }
    }
    eprintln!("EBIKE a zombie set down beside the rider: bitten, roll by roll, {rolls:?} s on");
    assert!(rolls.iter().any(|b| b.is_some()));
}

/// Where the rider's zombie is set down, roll `k` of twenty (`ebike_bite_dice`): its spot, then
/// nineteen within 0.3 m of it, from numbers of their own.
fn bite_spot(k: usize) -> Vec3 {
    let mut r = 0x2545_f491u32;
    let mut next = || {
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        r as f32 / u32::MAX as f32
    };
    let mut off = Vec3::ZERO;
    for _ in 0..k {
        let (a, d) = (next() * std::f32::consts::TAU, 0.3 * next().sqrt());
        off = Vec3::new(a.cos() * d, 0.0, a.sin() * d);
    }
    off
}

/// The rider's zombie's dice (D-128, as D-125's `lobby_dice`): twenty rolls, each a game of its
/// own, the zombie set down at the test's spot and then at nineteen spots within 0.3 m of it; when
/// each bit, or not in 10 s. Run with the dealership's bodies in and out (`PLAY_NO_DEALER=1`).
#[test]
#[ignore = "a measure: cargo test -p play --release ebike_bite_dice -- --ignored --nocapture"]
fn ebike_bite_dice() {
    let mut rolls = Vec::new();
    for k in 0..20 {
        let off = bite_spot(k);
        let (mut g, slot) = riding("ebike", 0.0);
        let (p, q) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let at = (p + q * Vec3::new(0.9, 0.0, -0.2)).with_y(0.0) + off;
        g.spawn_zombie(at, 0.0).expect("a zombie");
        let mut bitten = None;
        for t in 0..600 {
            g.step();
            if g.injured(0) {
                bitten = Some(t as f32 * DT);
                break;
            }
        }
        rolls.push(bitten);
    }
    let bit: Vec<f32> = rolls.iter().flatten().copied().collect();
    eprintln!(
        "EBIKE DICE (PLAY_NO_DEALER {}): {} of 20 bitten within 10 s, {}; each {:?}",
        std::env::var_os("PLAY_NO_DEALER").is_some(),
        bit.len(),
        if bit.is_empty() {
            String::new()
        } else {
            format!(
                "{:.2} to {:.2} s, mean {:.2}",
                bit.iter().copied().fold(f32::MAX, f32::min),
                bit.iter().copied().fold(0.0, f32::max),
                bit.iter().sum::<f32>() / bit.len() as f32
            )
        },
        rolls
            .iter()
            .map(|b| b.map_or("-".to_string(), |t| format!("{t:.2}")))
            .collect::<Vec<_>>()
    );
}

/// Each wheel's spring, its length (m, of 0.01 to 0.06) and whether it stands on its stop: still
/// with its rider on, riding straight at 20 and at 40 km/h, and in a turn held at 20 km/h (the
/// keys at half), the most and least over 2 s of each (run by hand: `ebike_springs`).
#[test]
#[ignore = "a measure: cargo test -p play --release ebike_springs -- --ignored --nocapture"]
fn ebike_springs() {
    let read = |g: &Game, slot: usize| -> Vec<(f32, bool)> {
        match g.vehs[slot].built.vehicle {
            Ride::Bike(id) => g.world.vehicle(id).map_or(Vec::new(), |c| {
                c.wheels()
                    .iter()
                    .map(|w| (w.suspension_length, w.hit_hard_point && w.contact.is_some()))
                    .collect()
            }),
            Ride::Tracked(id) => g.world.vehicle(id).map_or(Vec::new(), |c| {
                c.wheels()
                    .iter()
                    .map(|w| (w.suspension_length, w.hit_hard_point && w.contact.is_some()))
                    .collect()
            }),
            Ride::Car(_) => Vec::new(),
        }
    };
    let span = |g: &mut Game, slot: usize, kmh: f32, s: f32| -> String {
        let (mut lo, mut hi, mut stops) = ([f32::MAX; 2], [f32::MIN; 2], [0u32; 2]);
        for _ in 0..(2.0 / DT) as u32 {
            let v = state(g, slot).0;
            let f = if kmh > 0.0 {
                ((kmh - v) * 0.3).clamp(0.0, 1.0)
            } else {
                0.0
            };
            tick(g, slot, f, -s);
            for (i, (len, stop)) in read(g, slot).into_iter().enumerate().take(2) {
                lo[i] = lo[i].min(len);
                hi[i] = hi[i].max(len);
                stops[i] += stop as u32;
            }
        }
        format!(
            "front {:.3}..{:.3} m ({} ticks on its stop), back {:.3}..{:.3} m ({})",
            lo[0], hi[0], stops[0], lo[1], hi[1], stops[1]
        )
    };
    let (mut g, slot) = riding("ebike", 0.0);
    eprintln!(
        "EBIKE springs, still with its rider: {}",
        span(&mut g, slot, 0.0, 0.0)
    );
    to_speed(&mut g, slot, 20.0);
    eprintln!(
        "EBIKE springs, straight at 20 km/h: {}",
        span(&mut g, slot, 20.0, 0.0)
    );
    eprintln!(
        "EBIKE springs, turning at 20 km/h (keys at half): {}",
        span(&mut g, slot, 20.0, 0.5)
    );
    let (mut g, slot) = riding("ebike", 0.0);
    to_speed(&mut g, slot, 40.0);
    eprintln!(
        "EBIKE springs, straight at 40 km/h: {}",
        span(&mut g, slot, 40.0, 0.0)
    );
}

/// What e-bikes cost Jolt alone, apart from the town's noise: a world of its own with a floor and
/// twenty bikes, each locked to a post as in a rack (µs a step, the median of 600 after 2 s):
/// asleep; kept awake; and one of them ridden at about 25 km/h by its rider, the others asleep.
#[test]
#[ignore = "a measure: cargo test -p play --release ebike_world_cost -- --ignored --nocapture"]
fn ebike_world_cost() {
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("ebike"))).unwrap();
    tune(&mut file);
    let mut world = vehicle::new_world(1).expect("a world");
    world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let mut rec = Recorder::new(DT, 0.002);
    let mut bikes = Vec::new();
    for i in 0..20 {
        let at = Vec3::new(-20.0 + 2.0 * i as f32, -0.035, 0.0);
        let b = vehicle::spawn(&mut world, &mut rec, &file, 10 + i, at, 0.0, false).unwrap();
        let post = world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.06, 0.45, 0.06)).unwrap(),
                &BodySettings::new_static().position(v3(at + Vec3::new(0.47, 0.45, 0.42))),
            )
            .unwrap();
        let c = pose(&world, b.chassis).unwrap().0 + Vec3::new(0.0, 0.25, 0.42);
        world
            .create_constraint(
                post,
                b.chassis,
                &FixedConstraintSettings::new(v3(c), Vec3::X.into(), Vec3::Y.into()),
            )
            .unwrap();
        bikes.push(b);
    }
    let rider = vehicle::spawn(
        &mut world,
        &mut rec,
        &file,
        40,
        Vec3::new(0.0, 0.0, -150.0),
        0.0,
        true,
    )
    .unwrap();
    let time = |world: &mut PhysicsWorld, bikes: &mut Vec<Built>, rider: &mut Built, mode: u8| {
        let mut us = Vec::new();
        for i in 0..720 {
            let t = std::time::Instant::now();
            if mode == 1 {
                for b in bikes.iter() {
                    let bodies: Vec<BodyId> = std::iter::once(b.chassis)
                        .chain(b.panels.iter().map(|p| p.body))
                        .collect();
                    for id in bodies {
                        if let Ok(mut b) = world.body_mut(id) {
                            b.activate();
                        }
                    }
                }
            }
            if mode == 2 {
                let speed = world
                    .body(rider.chassis)
                    .map_or(0.0, |b| b.linear_velocity().z);
                rider.set_input(
                    world,
                    DriverInput {
                        forward: ((7.0 - speed) * 0.5).clamp(0.0, 1.0),
                        ..DriverInput::default()
                    },
                );
                rider.ride(world);
            }
            let _ = world.step(DT).unwrap();
            if i >= 120 {
                us.push(t.elapsed().as_secs_f32() * 1e6);
            }
        }
        us.sort_by(f32::total_cmp);
        us[300]
    };
    // (the ridden one parked first: asleep it is not, its rider's welds keep it so)
    let mut rider = rider;
    let floor_only = {
        let mut w2 = vehicle::new_world(1).expect("a world");
        w2.create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
        let mut us = Vec::new();
        for i in 0..720 {
            let t = std::time::Instant::now();
            let _ = w2.step(DT).unwrap();
            if i >= 120 {
                us.push(t.elapsed().as_secs_f32() * 1e6);
            }
        }
        us.sort_by(f32::total_cmp);
        us[300]
    };
    let ridden = time(&mut world, &mut bikes, &mut rider, 2);
    let asleep_n = bikes
        .iter()
        .filter(|b| world.body(b.chassis).is_ok_and(|x| !x.is_active()))
        .count();
    // the rider taken out of that world: the twenty alone
    let _ = world.remove_vehicle(match rider.vehicle {
        Ride::Bike(id) => id,
        Ride::Car(_) | Ride::Tracked(_) => unreachable!(),
    });
    for p in rider.panels.iter_mut() {
        p.detach(&mut world);
    }
    let _ = world.remove_body(rider.chassis);
    let asleep = time(&mut world, &mut bikes, &mut rider, 0);
    let awake = time(&mut world, &mut bikes, &mut rider, 1);
    println!(
        "EBIKE WORLD COST: a step, the median, µs: the floor alone {floor_only:.0}; twenty racked bikes asleep {asleep:.0} ({asleep_n} of 20 asleep); kept awake {awake:.0}; with one more ridden at about 25 km/h {ridden:.0}"
    );
}
