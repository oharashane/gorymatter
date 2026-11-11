//! The monster truck (D-132): its springs standing, its pace, its turns and where it rolls, and
//! what it does to a parked sedan it drives onto.

use super::busroll::drive;
use super::semi::forward;
use super::*;

/// Where every measure here starts: on a floor of its own, 400 m wide and 3 km long, facing +z.
const START: Vec3 = Vec3::new(1000.0, 0.0, -1400.0);

/// The monster truck's file as the game tunes it (`MONSTER_FILE`: another file in its place).
pub(super) fn monster_file() -> VehicleFile {
    let path = std::env::var("MONSTER_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| repo_root().join(vehicle::model_path("monster")));
    let mut file = vehicle::load(&path).unwrap();
    // (`MONSTER_CASTS=0`: its wheels' casts as every other car's, through panels, for a comparison)
    if std::env::var("MONSTER_CASTS").is_ok_and(|v| v == "0") {
        file.wheels.over_panels = false;
    }
    tune(&mut file);
    file
}

/// A game on a floor of its own (the town's friction), its first step taken, with `players`
/// joined.
fn floor(players: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..players {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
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
    g
}

/// `model` made fresh at `at` facing `heading` (degrees), parked: its slot. The monster truck from
/// `monster_file`; the town's one of it taken away first if there is one.
pub(super) fn place(g: &mut Game, model: &'static str, at: Vec3, heading: f32) -> usize {
    let file = if model == "monster" {
        monster_file()
    } else {
        let mut f = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut f);
        f
    };
    let slot = g.vehs.len();
    g.spawn_vehicle(model, file, slot as u32 + 1, at, heading, false, None)
        .unwrap()
}

/// A game with player 0 at the wheel of a fresh monster truck at `START`, its engine running,
/// settled 2 s: the game and its slot.
pub(super) fn at_the_wheel() -> (Game, usize) {
    let mut g = floor(1);
    let slot = place(&mut g, "monster", START, 0.0);
    for _ in 0..120 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    (g, slot)
}

/// Each wheel's suspension length and whether it is on its stop, the chassis's height over the
/// floor, the whole truck's centre of mass's height and its mass.
fn standing(g: &Game, slot: usize) -> String {
    let v = &g.vehs[slot];
    let mut lens = Vec::new();
    let mut loads = Vec::new();
    if let Ride::Car(id) = v.built.vehicle
        && let Ok(c) = g.world.vehicle(id)
    {
        for i in 0..c.wheel_count() {
            if let Some(w) = c.wheel(i) {
                lens.push(format!(
                    "{:.3}{}",
                    w.suspension_length,
                    if w.contact.is_none() { " (off)" } else { "" }
                ));
                loads.push(w.suspension_lambda / DT);
            }
        }
    }
    let front = if loads.len() == 4 {
        (loads[0] + loads[1]) / loads.iter().sum::<f32>()
    } else {
        f32::NAN
    };
    let (p, r) = pose(&g.world, v.built.chassis).unwrap();
    // (the chassis's centre of mass where its file puts it, each panel's at its middle)
    let mut m = v.file.chassis.mass;
    let mut my = m * (p + r * Vec3::from(v.file.chassis.centre_of_mass)).y;
    for (panel, file) in v.built.panels.iter().zip(&v.file.panels) {
        if let Some((q, _)) = pose(&g.world, panel.body) {
            m += file.mass;
            my += file.mass * q.y;
        }
    }
    format!(
        "springs {lens:?}, the frame's middle {:.3} m up, the centre of mass {:.3} m up, {m:.0} kg, {front:.3} of it on the front wheels",
        p.y,
        my / m
    )
}

/// How it stands: each spring, the frame's height, the centre of mass's.
#[test]
#[ignore = "a measure: cargo test -p play --release monster_weight -- --ignored --nocapture"]
fn monster_weight() {
    let mut g = floor(0);
    let slot = place(&mut g, "monster", START, 0.0);
    for _ in 0..240 {
        g.step();
    }
    println!("MONSTER standing: {}", standing(&g, slot));
}

/// What a parked sedan was left like by the monster truck (`crush`).
#[derive(Debug, Clone, Default)]
pub(super) struct Crush {
    /// Its pieces torn off, each with the second it went.
    pub off: Vec<(String, f32)>,
    /// Its roof's middle's height over the floor before, and the lowest it went.
    pub roof: (f32, f32),
    /// The truck's frame's highest middle over the floor (m) and its most tilt (deg).
    pub top: f32,
    pub tilt: f32,
    /// Whether the truck was past the sedan at the end, and how far the sedan slid (m).
    pub past: bool,
    pub slid: f32,
    /// The sedan's fastest piece and its speed (m/s).
    pub fastest: (String, f32),
}

impl std::fmt::Display for Crush {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let off: Vec<String> = self
            .off
            .iter()
            .map(|(id, t)| format!("{id} {t:.2}"))
            .collect();
        write!(
            f,
            "torn off the sedan (s): {off:?}; its roof's middle down to {:.2} m from {:.2}; the truck's frame up to {:.2} m, tilted {:.1}° at most, {}; the sedan slid {:.2} m; its fastest piece {} at {:.1} m/s",
            self.roof.1,
            self.roof.0,
            self.top,
            self.tilt,
            if self.past { "past it" } else { "not past it" },
            self.slid,
            self.fastest.0,
            self.fastest.1,
        )
    }
}

/// A sedan parked 18 m ahead of the monster truck, broadside (or nose on, facing it), its middle
/// `aside` m to the truck's left of its line; the truck driven at it at `kmh` and on for `secs`:
/// what the sedan was left like.
pub(super) fn crush(kmh: f32, secs: f32, nose: bool, aside: f32) -> Crush {
    let (mut g, slot) = at_the_wheel();
    let ahead = 18.0;
    let car = place(
        &mut g,
        "sedan",
        START + Vec3::Z * ahead + Vec3::X * aside,
        if nose { 180.0 } else { 90.0 },
    );
    for _ in 0..60 {
        g.step();
    }
    let roof_of = |g: &Game| {
        g.vehs[car]
            .built
            .panels
            .iter()
            .find(|p| p.id == "roof")
            .and_then(|p| pose(&g.world, p.body))
            .map_or(f32::NAN, |p| p.0.y)
    };
    let roof0 = roof_of(&g);
    let car0 = g.body_at(g.vehs[car].built.chassis);
    let mut c = Crush {
        roof: (roof0, roof0),
        ..Crush::default()
    };
    let trace = std::env::var("MONSTER_TRACE").is_ok();
    for k in 0..(secs / DT) as usize {
        drive(&mut g, slot, kmh, 0.0);
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        c.top = c.top.max(p.y);
        c.tilt = c
            .tilt
            .max((r * Vec3::Y).angle_between(Vec3::Y).to_degrees());
        c.roof.1 = c.roof.1.min(roof_of(&g));
        for p in &g.vehs[car].built.panels {
            if p.weld.is_none() && !c.off.iter().any(|(id, _)| id == &p.id) {
                c.off.push((p.id.clone(), k as f32 * DT));
            }
            // (how fast a piece of it is sent: a light one under a tyre's whole load)
            if let Ok(b) = g.world.body(p.body) {
                let v = Vec3::from(b.linear_velocity()).length();
                if v > c.fastest.1 {
                    c.fastest = (p.id.clone(), v);
                }
            }
        }
        if trace && k % 6 == 0 {
            println!(
                "  trace {:.2} s: the truck at z {:.2} y {:.2} tilt {:.1}°, {:.1} km/h; the roof at y {:.2}",
                k as f32 * DT,
                p.z - START.z,
                p.y,
                (r * Vec3::Y).angle_between(Vec3::Y).to_degrees(),
                forward(&g, slot) * 3.6,
                roof_of(&g)
            );
        }
    }
    c.past = g.body_at(g.vehs[slot].built.chassis).z - START.z > ahead + 4.0;
    c.slid = (g.body_at(g.vehs[car].built.chassis) - car0)
        .with_y(0.0)
        .length();
    c
}

/// The monster truck at a parked sedan at each speed (`MONSTER_KMH`): broadside, nose on with the
/// sedan in the middle of its way (its tyres either side), and nose on with the sedan under its
/// left tyres. `MONSTER_CASTS=0` for its wheels' casts as every other car's (through panels).
#[test]
#[ignore = "a measure: cargo test -p play --release monster_crush -- --ignored --nocapture"]
fn monster_crush() {
    let speeds: Vec<f32> = std::env::var("MONSTER_KMH")
        .unwrap_or("10,15,20,30,40".into())
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect();
    for (what, nose, aside) in [
        ("broadside", false, 0.0),
        ("nose on, between its tyres", true, 0.0),
        ("nose on, under its left tyres", true, 1.45),
    ] {
        for &kmh in &speeds {
            println!(
                "CRUSH {what} at {kmh} km/h: {}",
                crush(kmh, 10.0, nose, aside)
            );
        }
    }
}

/// A keyboard's hard turn: up to `kmh` straight, then the wheel at `s` (A or D held is 1) for
/// `secs`, the speed asked for held with the gas: what busroll's watch saw.
pub(super) fn tip_turn(kmh: f32, s: f32, secs: f32) -> super::busroll::Run {
    let (mut g, slot) = at_the_wheel();
    super::busroll::up_to(&mut g, slot, kmh);
    let mut w = super::busroll::Watch::default();
    for _ in 0..(secs / DT) as usize {
        drive(&mut g, slot, kmh, s);
        w.see(super::busroll::look(&g, slot));
    }
    w.run
}

/// A swerve: up to `kmh`, the wheel at `s` for `secs`, at -`s` for `secs`, then straight 3 s.
pub(super) fn tip_swerve(kmh: f32, s: f32, secs: f32) -> super::busroll::Run {
    let (mut g, slot) = at_the_wheel();
    super::busroll::up_to(&mut g, slot, kmh);
    let mut w = super::busroll::Watch::default();
    for k in 0..((2.0 * secs + 3.0) / DT) as usize {
        let t = k as f32 * DT;
        let steer = if t < secs {
            s
        } else if t < 2.0 * secs {
            -s
        } else {
            0.0
        };
        drive(&mut g, slot, kmh, steer);
        w.see(super::busroll::look(&g, slot));
    }
    w.run
}

/// W held flat with the whole lock from `kmh`, `secs`: what busroll's watch saw.
pub(super) fn tip_flat(kmh: f32, s: f32, secs: f32) -> super::busroll::Run {
    let (mut g, slot) = at_the_wheel();
    super::busroll::up_to(&mut g, slot, kmh);
    let mut w = super::busroll::Watch::default();
    for _ in 0..(secs / DT) as usize {
        g.players[0].input.f = 1.0;
        g.players[0].input.s = s;
        g.step();
        w.see(super::busroll::look(&g, slot));
    }
    w.run
}

/// The hand brake pulled with the whole lock at `kmh`, held 1.5 s, then let go and the wheel
/// straight 3 s: what busroll's watch saw, and how far it turned (deg).
pub(super) fn tip_hand_brake(kmh: f32) -> (super::busroll::Run, f32) {
    let (mut g, slot) = at_the_wheel();
    super::busroll::up_to(&mut g, slot, kmh);
    let face = |g: &Game| {
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let f = r * Vec3::Z;
        f.x.atan2(f.z)
    };
    let h0 = face(&g);
    let mut w = super::busroll::Watch::default();
    let mut most = 0.0f32;
    for k in 0..(4.5 / DT) as usize {
        let on = (k as f32) * DT < 1.5;
        let p = &mut g.players[0];
        p.input.f = 0.0;
        p.input.s = if on { 1.0 } else { 0.0 };
        p.input.hb = on;
        g.step();
        w.see(super::busroll::look(&g, slot));
        let mut d = face(&g) - h0;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        most = most.max(d.abs().to_degrees());
    }
    g.players[0].input.hb = false;
    (w.run, most)
}

/// Sliding sideways at `kmh` (nobody's foot on anything, its hand brake off) into a sedan parked
/// along its way 3 m off its left side: the most it tilted (deg), whether it rolled past 45°, the
/// longest a wheel was off (s), and what came off the sedan.
pub(super) fn tip_into_car(kmh: f32) -> (f32, bool, f32, usize) {
    let (mut g, slot) = at_the_wheel();
    let half = g.vehs[slot].bounds.1.x.max(1.88);
    let car = place(&mut g, "sedan", START + Vec3::X * (half + 3.0 + 0.85), 0.0);
    for _ in 0..30 {
        g.step();
    }
    let built = &g.vehs[slot].built;
    let ids: Vec<BodyId> = std::iter::once(built.chassis)
        .chain(
            built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        )
        .collect();
    for id in ids {
        if let Ok(mut b) = g.world.body_mut(id) {
            b.activate();
            let _ = b.set_linear_velocity((Vec3::X * kmh / 3.6).into());
        }
    }
    let (mut most, mut rolled, mut off, mut run) = (0.0f32, false, 0.0f32, 0u32);
    for _ in 0..(5.0 / DT) as usize {
        let p = &mut g.players[0];
        p.input.f = 0.0;
        p.input.s = 0.0;
        g.step();
        let l = super::busroll::look(&g, slot);
        most = most.max(l.tilt);
        rolled |= l.tilt > 45.0;
        let any_off = match g.vehs[slot].built.vehicle {
            Ride::Car(id) => g.world.vehicle(id).is_ok_and(|c| {
                (0..c.wheel_count()).any(|i| c.wheel(i).is_some_and(|w| w.contact.is_none()))
            }),
            _ => false,
        };
        run = if any_off { run + 1 } else { 0 };
        off = off.max(run as f32 * DT);
    }
    let torn = g.vehs[car]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none())
        .count();
    (most, rolled, off, torn)
}

/// Where it rolls (`MONSTER_KMH` the speeds): the whole lock held 6 s with the speed held; W held
/// flat with the whole lock 6 s; a swerve of the whole lock 0.6 s each way; the hand brake with
/// the whole lock; and a town kerb (15 cm) met sideways sliding and driven at.
#[test]
#[ignore = "a measure: cargo test -p play --release monster_tip -- --ignored --nocapture"]
fn monster_tip() {
    let speeds: Vec<f32> = std::env::var("MONSTER_KMH")
        .unwrap_or("20,30,40,50,60,70,80,90,100".into())
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect();
    let what = std::env::var("MONSTER_TIP").unwrap_or("turn,flat,swerve,brake,car,kerb".into());
    let show = super::busroll::show;
    for &kmh in &speeds {
        if what.contains("turn") {
            println!(
                "TIP the whole lock at {kmh} km/h: {}",
                show(&tip_turn(kmh, 1.0, 6.0))
            );
        }
        if what.contains("flat") {
            println!(
                "TIP W held flat with the whole lock from {kmh} km/h: {}",
                show(&tip_flat(kmh, 1.0, 6.0))
            );
        }
        if what.contains("swerve") {
            println!(
                "TIP a swerve at {kmh} km/h: {}",
                show(&tip_swerve(kmh, 1.0, 0.6))
            );
        }
        if what.contains("brake") {
            let (r, turned) = tip_hand_brake(kmh);
            println!(
                "TIP the hand brake with the whole lock at {kmh} km/h: turned {turned:.0}°, {}",
                show(&r)
            );
        }
        if what.contains("car") {
            let (most, rolled, off, torn) = tip_into_car(kmh);
            println!(
                "TIP slid sideways into a parked sedan at {kmh} km/h: tilted {most:.1}° at most, a wheel off {off:.2} s at most, rolled {rolled}, {torn} pieces off the sedan"
            );
        }
        if what.contains("kerb") {
            let (most, rolled, off) = super::busroll::kerb_strike("monster", kmh, 90.0, true);
            println!(
                "TIP slid sideways into a kerb at {kmh} km/h: tilted {most:.1}° at most, a wheel off {off:.2} s at most, rolled {rolled}"
            );
        }
    }
}

/// The home of the town's monster truck, and its slot.
fn home_monster(g: &Game) -> (city::Home, usize) {
    let i = g
        .city
        .homes
        .iter()
        .position(|h| h.model == "monster")
        .expect("a home");
    (g.city.homes[i].clone(), g.home_cars[i].expect("its truck"))
}

#[test]
fn the_monster_truck_waits_by_the_track_and_comes_home() {
    // the race track's grass inside its north gate, west of the gate's road (since D-136 the start
    // line is at the gate and the grid east of it: the truck waits past the line, between the
    // leaderboard and the footbridge's stair); parked
    // and asleep, as the lot's are; driven off and left, a fresh one at home a minute after
    let mut g = floor(1);
    for _ in 0..180 {
        g.step();
    }
    let (h, slot) = home_monster(&g);
    let track = g.city.track.clone().expect("a track");
    let north = track
        .gates
        .iter()
        .find(|gt| gt.side == 1)
        .expect("a north gate");
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let off = (p - Vec3::from(h.at)).with_y(0.0).length();
    let upright = (r * Vec3::Y).y;
    // inside the gate (outside the sound wall, short of the track), west of its road, clear of the
    // leaderboard and of the footbridge's stair, facing the race's way
    let out = p.z - north.mid.z;
    let board = g
        .city
        .lap_boards
        .iter()
        .find(|b| b.kind == city::Thing::LapBoard)
        .map_or(0.0, |b| b.anchor.x);
    let stair = g.city.pits.as_ref().map_or(f32::MIN, |p| p.bridge[2] + 9.5);
    let f = r * Vec3::Z;
    let v = &g.vehs[slot];
    let parked = v.ign.run == ignition::Run::Off && v.gear == 1;
    let asleep = g.world.body(v.built.chassis).is_ok_and(|b| !b.is_active());
    println!(
        "MONSTER at home ({:.1}, {:.1}): {off:.2} m from its place, upright {upright:.3}, {out:.1} m out of the gate's middle, {:.1} m west of its middle, the leaderboard {:.1} m east of it, the footbridge's stair {:.1} m west, facing ({:.2}, {:.2}), parked {parked}, asleep {asleep}",
        h.at[0],
        h.at[2],
        north.mid.x - p.x,
        board - p.x,
        p.x - stair,
        f.x,
        f.z
    );
    assert!(off < 0.3 && upright > 0.99 && parked && asleep, "at home");
    assert!(out > 2.0 && out < 12.0, "on the grass: {out:.1} m out");
    assert!(
        // (the leaderboard west of it since the start moved past the footbridge, D-136's second
        // addition; east of it before)
        north.mid.x - p.x > 7.0 + 3.0 && (board - p.x).abs() > 3.0 + 1.0 && p.x - stair > 3.0 + 1.0,
        "west of the gate's road, clear of the leaderboard and the footbridge"
    );
    assert!(f.x < -0.99, "facing the race's way");
    // nothing else stands there: no body but its own in its footprint from 0.2 m over the grass to
    // over its roof, its bumpers and tyres and half a metre more all round
    let floor_y = g.floor_at(h.at[0], h.at[2], 3.0);
    let q = Quat::from_rotation_y(h.heading.to_radians());
    let probe_shape = Shape::new_box(oxijolt::Vec3::new(1.88 + 0.5, 1.7, 2.95 + 0.5)).unwrap();
    let probe = oxijolt::CollideShape::new(
        &probe_shape,
        v3(Vec3::from(h.at).with_y(floor_y + 0.2 + 1.7)),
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
    println!("MONSTER its place: {} other bodies in it", others.len());
    assert!(others.is_empty(), "something else at its place: {others:?}");
    // driven off 10 m and left: a fresh one at home a minute after it went 5 m off
    g.enter_running(0, slot).unwrap();
    let mut k = 0;
    while (g.body_at(g.vehs[slot].built.chassis) - p)
        .with_y(0.0)
        .length()
        < 10.0
        && k < 900
    {
        drive(&mut g, slot, 15.0, 0.0);
        k += 1;
    }
    g.players[0].input.f = 0.0;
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
        "MONSTER driven {:.1} m off; a fresh one at home {back:?} s after, {:.2} m from its place, {} monster trucks in the world",
        (g.body_at(g.vehs[slot].built.chassis) - p)
            .with_y(0.0)
            .length(),
        (fp - Vec3::from(h.at)).with_y(0.0).length(),
        (0..g.vehs.len())
            .filter(|&s| g.vehs[s].model == "monster" && g.standing(s))
            .count()
    );
    assert!(back.is_some(), "not made again");
    assert_eq!(
        g.home_cars[g
            .city
            .homes
            .iter()
            .position(|h| h.model == "monster")
            .unwrap()],
        Some(fresh)
    );
}

/// `model` on the fishtail pad (the town about it), shifting by the dash's revs as D-117's cars.
fn pad(model: &'static str) -> super::fishtail::Rig {
    let mut r = super::fishtail::Rig::new(model);
    r.by_revs = true;
    r.t = 0.0;
    r
}

/// A straight run from a standstill, W held until it goes no faster in its top gear over 3 s or
/// 70 s: 0 to 60 and to 100 km/h (s), the most it reached (km/h), and the most body slip past
/// 10 km/h (deg).
fn pace(model: &'static str) -> (f32, f32, f32, f32) {
    let mut r = pad(model);
    let top_gear = r.g.vehs[r.slot].file.gearbox.ratios.len() as i32;
    let (mut to60, mut to100, mut top, mut slip) = (f32::NAN, f32::NAN, 0.0f32, 0.0f32);
    let mut kmhs: Vec<f32> = Vec::new();
    for _ in 0..(70.0 / DT) as usize {
        let t = r.step(1.0, 0.0);
        if t.kmh > 10.0 {
            slip = slip.max(t.beta.abs());
        }
        if to60.is_nan() && t.kmh >= 60.0 {
            to60 = t.t;
        }
        if to100.is_nan() && t.kmh >= 100.0 {
            to100 = t.t;
        }
        top = top.max(t.kmh);
        kmhs.push(t.kmh);
        let n = kmhs.len();
        if t.gear == top_gear && n > 180 && t.kmh - kmhs[n - 181] < 0.2 {
            break;
        }
    }
    (to60, to100, top, slip)
}

/// From `kmh`, S held, straight, to a stop: metres.
fn stop_from(model: &'static str, kmh: f32) -> f32 {
    let mut r = pad(model);
    r.up_to(kmh, 40.0);
    let (a, _, _) = r.pose();
    for _ in 0..(15.0 / DT) as usize {
        if r.step(-1.0, 0.0).kmh < 0.3 {
            break;
        }
    }
    let (b, _, _) = r.pose();
    (b - a).with_y(0.0).length()
}

/// Its turning circle: at a walk (`kmh`) with A held (the whole lock to the left), once it has
/// turned a quarter, the path its outer front tyre's outside edge and its outermost corner trace
/// over the next whole turn: kerb to kerb and wall to wall, each the widest across (m).
fn circle(model: &'static str, kmh: f32) -> (f32, f32) {
    let mut r = pad(model);
    let v = &r.g.vehs[r.slot];
    let w = &v.file.wheels;
    let tyre = Vec3::new(
        -(w.track / 2.0 + w.width / 2.0),
        0.0,
        w.wheelbase / 2.0 + w.offset,
    );
    // (the outermost corner: of its bounds, the right front, and its right front tyre)
    let (lo, hi) = v.bounds;
    let corner = Vec3::new(lo.x.min(tyre.x), 0.0, hi.z);
    r.up_to(kmh, 10.0);
    let (_, h0, _) = r.pose();
    let mut kerb: Vec<Vec3> = Vec::new();
    let mut wall: Vec<Vec3> = Vec::new();
    let mut turned = 0.0f32;
    let mut last = h0;
    for _ in 0..(60.0 / DT) as usize {
        let kmh_now = r.pose().2.length() * 3.6;
        let f = if kmh_now < kmh { 0.5 } else { 0.0 };
        r.step(f, -1.0);
        let (p, h, _) = r.pose();
        let mut d = h - last;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        turned += d.abs();
        last = h;
        if turned < std::f32::consts::FRAC_PI_2 {
            continue;
        }
        let q = Quat::from_rotation_y(h);
        kerb.push((p + q * tyre).with_y(0.0));
        wall.push((p + q * corner).with_y(0.0));
        if turned > std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU {
            break;
        }
    }
    let widest = |pts: &[Vec3]| {
        let mut m = 0.0f32;
        for a in pts.iter().step_by(3) {
            for b in pts.iter().step_by(3) {
                m = m.max(a.distance(*b));
            }
        }
        m
    };
    (widest(&kerb), widest(&wall))
}

/// Pace, stopping and the turning circle of each model (`MONSTER_MODELS`).
#[test]
#[ignore = "a measure: cargo test -p play --release monster_pace -- --ignored --nocapture"]
fn monster_pace() {
    let models = std::env::var("MONSTER_MODELS").unwrap_or("monster,dually,pickup,sedan".into());
    for m in models.split(',') {
        let m: &'static str = Box::leak(m.to_string().into_boxed_str());
        let (to60, to100, top, slip) = pace(m);
        let (s50, s100) = (stop_from(m, 50.0), stop_from(m, 100.0));
        let (kerb, wall) = circle(m, 8.0);
        println!(
            "PACE {m}: 0 to 60 km/h {to60:.2} s, to 100 {to100:.2} s, {top:.1} km/h at the top, slip {slip:.1}° on the way; stopped from 50 km/h in {s50:.1} m, from 100 in {s100:.1} m; turning circle {kerb:.1} m kerb to kerb, {wall:.1} m wall to wall"
        );
    }
}

/// Its springs' shortest (m) and how many wheels touched their stops, over `ticks` of driving
/// toward `kmh` with the wheel at `s`.
fn springs_while(g: &mut Game, slot: usize, kmh: f32, s: f32, ticks: usize) -> (f32, usize) {
    let (mut short, mut stops) = (f32::MAX, [false; 4]);
    for _ in 0..ticks {
        drive(g, slot, kmh, s);
        if let Ride::Car(id) = g.vehs[slot].built.vehicle
            && let Ok(c) = g.world.vehicle(id)
        {
            for i in 0..c.wheel_count().min(4) {
                if let Some(w) = c.wheel(i) {
                    short = short.min(w.suspension_length);
                    stops[i as usize] |= w.hit_hard_point;
                }
            }
        }
    }
    (short, stops.iter().filter(|&&b| b).count())
}

/// Its springs standing, straight at 60 km/h and held round the whole lock at 60 (the springs'
/// shortest and the wheels that touched their stops), and the lean there.
#[test]
#[ignore = "a measure: cargo test -p play --release monster_springs -- --ignored --nocapture"]
fn monster_springs() {
    let mut g = floor(0);
    let slot = place(&mut g, "monster", START, 0.0);
    for _ in 0..240 {
        g.step();
    }
    println!("SPRINGS standing: {}", standing(&g, slot));
    let (mut g, slot) = at_the_wheel();
    super::busroll::up_to(&mut g, slot, 60.0);
    let (short, stops) = springs_while(&mut g, slot, 60.0, 0.0, 180);
    println!(
        "SPRINGS straight at 60 km/h 3 s: the shortest {short:.3} m, {stops} of 4 touched their stops"
    );
    let (mut g, slot) = at_the_wheel();
    super::busroll::up_to(&mut g, slot, 60.0);
    let (short, stops) = springs_while(&mut g, slot, 60.0, 1.0, 360);
    let lean = super::busroll::show(&tip_turn(60.0, 1.0, 6.0));
    println!(
        "SPRINGS the whole lock at 60 km/h 6 s: the shortest {short:.3} m, {stops} of 4 touched their stops; {lean}"
    );
}

#[test]
fn the_monster_truck_by_the_look() {
    // high as its cab is, E from the ground looking up at its driver's door gets you in, and out by
    // the door you stand on the ground beside it; a second player rides shotgun by the other door
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..2 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    // (settled on its springs, as it stands when anyone comes to it)
    for _ in 0..180 {
        g.step();
    }
    let (_, slot) = home_monster(&g);
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let (lo, hi) = g.vehs[slot].bounds;
    crate::seats::tests::put(&mut g, 0, p + r * Vec3::new(hi.x + 0.9, 0.0, 0.0));
    crate::seats::tests::put(&mut g, 1, p + r * Vec3::new(lo.x - 0.9, 0.0, 0.0));
    for _ in 0..10 {
        g.step();
    }
    let door = g.door_at(crate::seats::Car::Jolt(slot), None);
    let eye = g.look_of(0).map(|l| l.0).expect("an eye");
    let under_door = g.floor_at(eye.x, eye.z, eye.y);
    g.look_at(0, door);
    crate::seats::tests::press_e(&mut g, 0);
    let driving = matches!(g.players[0].mode, Mode::Drive { veh } if veh == slot);
    let door_r = g.door_at(crate::seats::Car::Jolt(slot), Some(0));
    g.look_at(1, door_r);
    crate::seats::tests::press_e(&mut g, 1);
    let shotgun = g.riding(1) == Some(crate::seats::Car::Jolt(slot));
    g.out_by_door(0);
    for _ in 0..60 {
        g.step();
    }
    let walking = matches!(g.players[0].mode, Mode::Walk);
    let feet = g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .unwrap();
    let ground = g.floor_at(feet.x, feet.z, feet.y + 0.5);
    println!(
        "LOOK monster: its door {:.2} m over the ground you stand on, {:.2} m from the eye; E: driving {driving}, a second rides shotgun {shotgun}; out by the door, walking {walking}, the feet {:.2} m over the ground there, {:.2} m from its middle",
        door.y - under_door,
        door.distance(eye),
        feet.y - ground,
        (feet - p).with_y(0.0).length()
    );
    assert!(driving, "in by its door");
    assert!(shotgun, "riding shotgun");
    assert!(
        walking && (feet.y - ground).abs() < 0.3,
        "out on the ground"
    );
}

#[test]
fn the_monster_truck_flattens_a_parked_sedans_roof() {
    // "drives over cars and flattens their roofs": at 15 km/h at a sedan parked broadside, its tyres
    // stand on the sedan's body, its roof tears off by its weld's rating and goes down, and the truck
    // climbs over it and on, upright; nose on with the sedan under its left tyres, the same
    let broadside = crush(15.0, 10.0, false, 0.0);
    let nose = crush(15.0, 10.0, true, 1.45);
    println!("CRUSH broadside at 15 km/h: {broadside}");
    println!("CRUSH nose on under its left tyres at 15 km/h: {nose}");
    for (what, c) in [("broadside", &broadside), ("nose on", &nose)] {
        assert!(
            c.off.iter().any(|(id, _)| id == "roof") && c.roof.0 - c.roof.1 > 0.8,
            "{what}: the roof"
        );
        assert!(c.past && c.tilt < 30.0, "{what}: over it, upright");
    }
}

#[test]
fn the_monster_truck_keeps_its_wheels_down_in_hard_turns() {
    // "wide enough not to tip": the whole lock held at 60 km/h, and a swerve of the whole lock at
    // 80, no wheel leaves the road and it does not roll
    let turn = tip_turn(60.0, 1.0, 6.0);
    let swerve = tip_swerve(80.0, 1.0, 0.6);
    println!(
        "TIP the whole lock at 60 km/h: {}",
        super::busroll::show(&turn)
    );
    println!("TIP a swerve at 80 km/h: {}", super::busroll::show(&swerve));
    for (what, r) in [("turn", &turn), ("swerve", &swerve)] {
        assert!(
            r.rolled.is_none() && r.lift.is_none() && r.lean < 15.0,
            "{what}: {r:?}"
        );
    }
}

#[test]
fn the_monster_truck_stands_on_its_springs() {
    // long springs, well into their travel standing and straight at 60 km/h, none on its stops
    let mut g = floor(0);
    let slot = place(&mut g, "monster", START, 0.0);
    for _ in 0..240 {
        g.step();
    }
    let lens: Vec<(f32, bool)> = match g.vehs[slot].built.vehicle {
        Ride::Car(id) => g
            .world
            .vehicle(id)
            .unwrap()
            .wheels()
            .iter()
            .map(|w| (w.suspension_length, w.hit_hard_point))
            .collect(),
        Ride::Bike(_) => vec![],
        Ride::Tracked(_) => vec![],
    };
    let (mut g, slot) = at_the_wheel();
    super::busroll::up_to(&mut g, slot, 60.0);
    let (short, stops) = springs_while(&mut g, slot, 60.0, 0.0, 180);
    println!(
        "SPRINGS standing {lens:?}; straight at 60 km/h the shortest {short:.3} m, {stops} on their stops"
    );
    let [lo, hi] = monster_file().wheels.suspension;
    assert!(
        lens.len() == 4
            && lens
                .iter()
                .all(|&(l, stop)| !stop && l > lo + 0.3 * (hi - lo) && l < hi - 0.15 * (hi - lo))
    );
    assert!(stops == 0 && short > lo + 0.1);
}

#[test]
fn the_monster_truck_kills_a_zombie_under_its_tyre() {
    // its casts never meet flesh (D-93): a tyre's weight on a zombie lying in its way kills it, as
    // every car's does, and the truck rides on level
    let o = super::roadkill::over("monster", 10.0, super::roadkill::Target::Lying);
    println!(
        "ZOMBIE the monster truck at 10 km/h over one lying: dead {}, gibbed {}, {:.0} N on its {}",
        o.dead, o.gibbed, o.load, o.part
    );
    assert!(o.dead, "{o:?}");
}

/// The server's step with `STEP_MODEL` (the monster truck unless set) driven on the pad, the town
/// and its horde about it: 2 s settled, then 1,200 steps (20 s) of W held flat and the wheel swung
/// from lock to lock every 4 s; the wall clock and the process's CPU a step (all its threads,
/// /proc/self/stat), and the world's bodies.
#[test]
#[ignore = "a measure: STEP_MODEL=monster cargo test -p play --release drive_step -- --ignored --nocapture"]
fn drive_step() {
    let model: &'static str = Box::leak(
        std::env::var("STEP_MODEL")
            .unwrap_or("monster".into())
            .into_boxed_str(),
    );
    let mut r = super::fishtail::Rig::new(model);
    for _ in 0..120 {
        r.step(0.0, 0.0);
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
    let (t0, c0) = (std::time::Instant::now(), cpu());
    for k in 0..1200 {
        let s = (k as f32 * DT * std::f32::consts::TAU / 4.0).sin();
        r.step(1.0, s);
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0 / 1200.0;
    let c1 = cpu();
    println!(
        "DRIVESTEP {model}: {ms:.2} ms a step ({:.2} ms of CPU in the process, {:.2} in the kernel), {} bodies",
        (c1.0 - c0.0) / 1200.0,
        (c1.1 - c0.1) / 1200.0,
        r.g.world.body_count()
    );
}

/// Full throttle from a standstill in first, held 6 s (D-137: "the monster truck should be
/// incredibly over powered in first gear, enough to do a wheelie"): the most its nose rose (its
/// pitch, degrees), how long both front wheels were off the ground together and the most their
/// cast's gap under them, how high its front axle rose, and the speed and revs at the end, in first.
pub(super) fn launch() -> (f32, f32, f32, f32, f32, f32) {
    let (mut g, slot) = at_the_wheel();
    let (p0, r0) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let front0 = (p0 + r0 * Vec3::new(0.0, 0.0, 1.7)).y;
    let (mut pitch, mut up, mut rise) = (0.0f32, 0u32, 0.0f32);
    let mut most_up = 0u32;
    for _ in 0..(6.0 / DT) as usize {
        g.players[0].input.f = 1.0;
        g.step();
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let fwd = r * Vec3::Z;
        pitch = pitch.max(fwd.y.asin().to_degrees());
        rise = rise.max((p + r * Vec3::new(0.0, 0.0, 1.7)).y - front0);
        let mut off = 0;
        if let Ride::Car(id) = g.vehs[slot].built.vehicle
            && let Ok(c) = g.world.vehicle(id)
        {
            for i in 0..2 {
                if c.wheel(i).is_some_and(|w| w.contact.is_none()) {
                    off += 1;
                }
            }
        }
        up = if off == 2 { up + 1 } else { 0 };
        most_up = most_up.max(up);
    }
    let kmh = forward(&g, slot) * 3.6;
    (
        pitch,
        most_up as f32 * DT,
        rise,
        kmh,
        g.vehs[slot].revs,
        g.vehs[slot].gear as f32,
    )
}

#[test]
#[ignore = "a measure: cargo test -p play --release monster_launch -- --ignored --nocapture"]
fn monster_launch() {
    let (pitch, up, rise, kmh, revs, gear) = launch();
    println!(
        "LAUNCH monster: its nose up {pitch:.1}° at most, both front wheels off the ground {up:.2} s at the longest, its front axle {rise:.2} m up at most; after 6 s {kmh:.1} km/h at {revs:.0} rpm in gear {gear}"
    );
}

/// A trace of the launch's first 2 s: each 0.1 s the speed, its gain over the 0.1 s (g), the
/// revs, the pitch and each wheel's slip along and its spin.
#[test]
#[ignore = "a trace: cargo test -p play --release monster_launch_trace -- --ignored --nocapture"]
fn monster_launch_trace() {
    let (mut g, slot) = at_the_wheel();
    let mut last = 0.0f32;
    for t in 1..=120 {
        g.players[0].input.f = 1.0;
        g.step();
        if t % 6 == 0 {
            let v = forward(&g, slot);
            let r = pose(&g.world, g.vehs[slot].built.chassis).unwrap().1;
            let mut w = Vec::new();
            if let Ride::Car(id) = g.vehs[slot].built.vehicle
                && let Ok(c) = g.world.vehicle(id)
            {
                for i in 0..4 {
                    if let Some(x) = c.wheel(i) {
                        w.push(format!(
                            "{:.0}rad/s {}",
                            x.angular_velocity,
                            if x.contact.is_some() { "on" } else { "off" }
                        ));
                    }
                }
            }
            println!(
                "TRACE {:.1}s: {:.1} km/h, {:.2} g, {:.0} rpm, pitch {:.1}°, wheels {:?}",
                t as f32 * DT,
                v * 3.6,
                (v - last) / 0.1 / GRAVITY,
                g.vehs[slot].revs,
                (r * Vec3::Z).y.asin().to_degrees(),
                w
            );
            last = v;
        }
    }
}

/// Where each home is (for pictures).
#[test]
#[ignore = "a print: cargo test -p play --release homes_print -- --ignored --nocapture"]
fn homes_print() {
    let g = Game::new(1987, &repo_root()).expect("a game");
    for h in &g.city.homes {
        println!(
            "HOME {} {:?} at ({:.1}, {:.1}) heading {:.0}",
            h.model, h.kind, h.at[0], h.at[2], h.heading
        );
    }
}

/// D-137 (the owner: "the monster truck should be incredibly over powered in first gear, enough to
/// do a wheelie"): W held from a standstill in first lifts both its front wheels off the ground
/// half a second or more, its nose up 15° or more, and it does not go over.
#[test]
fn the_monster_truck_wheelies_in_first() {
    let (pitch, up, rise, kmh, _, gear) = launch();
    println!(
        "WHEELIE: its nose up {pitch:.1}°, both front wheels off {up:.2} s, its front axle {rise:.2} m up; {kmh:.1} km/h in gear {gear} after 6 s"
    );
    assert!(up >= 0.5 && pitch >= 15.0, "a wheelie");
    assert!(pitch < 60.0, "not over backwards");
}
