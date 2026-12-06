//! Ordinary driving over bumps (the owner, 2026-12-04, on dev: "the cars don't drive well anymore,
//! keep flying out when hitting the smallest bumps", and asked whether the seat or the car: "thrown
//! out of the car constantly"). A player drives a car down a course of the town's ordinary bumps
//! at a steady speed, and each tick the seat's weld is read as `check_seat` reads it (its force and
//! torque over three ticks, D-171's `SEAT_BREAKS` 9 kN and `SEAT_TWIST` 3 kN·m); what moved the
//! seat body is read beside it: its own change of speed, the wheels' suspension impulses and hard
//! stops.
//!
//! The course, on the far floor (its top at 0), straight ahead from the car, one bump every 30 m:
//! a flush seam onto another slab (the road's own joins), a plate 2 cm up for 3 m, a drain cover 60
//! cm square 2 cm proud under the left wheels, the town's kerb (0.15 m up a `KERB_SLOPE` slope) up
//! onto a 6 m pavement and off it, the same pavement across the way at 30°, a loose piece of debris
//! (12 kg) under the left wheels, a gentle ramp 0.3 m up over 4 m and down again, a headless body lying
//! across the left wheels' line, a zombie standing in the car's way (set down 25 m ahead of it,
//! facing it). And `BUMPS_TOWN=1`
//! drives the town's longest street end to end on its hills (`PLAY_HILLS`).
//!
//!     cargo test -p play --release bumps_table -- --ignored --nocapture

use super::*;

/// Where the course is: the far floor east of the town.
const AT: Vec3 = Vec3::new(1000.0, 0.0, 0.0);
/// The first bump, how far apart they are (m).
const FIRST: f32 = 40.0;
const APART: f32 = 30.0;
/// The bumps in the order met.
const BUMPS: [&str; 9] = [
    "seam", "plate2cm", "drain", "kerb", "kerb30", "debris", "ramp", "body", "zombie",
];

/// Lays the course's bumps ahead of `AT` (`left` m to the car's left for what lies under the left
/// wheels).
fn lay_course(g: &mut Game, left: f32) {
    let stat = |g: &mut Game, shape: Shape, at: Vec3, rot: Quat| {
        g.world
            .create_body(
                &shape,
                &BodySettings::new_static()
                    .position(v3(at))
                    .rotation(rot.into())
                    .friction(0.9),
            )
            .unwrap();
    };
    let z = |i: usize| AT.z + FIRST + APART * i as f32;
    // a prism along x (half `wide`), its cross-section in (z, y) given
    let prism = |sec: &[(f32, f32)], wide: f32| {
        let pts: Vec<oxijolt::Vec3> = sec
            .iter()
            .flat_map(|&(z, y)| {
                [
                    oxijolt::Vec3::new(-wide, y, z),
                    oxijolt::Vec3::new(wide, y, z),
                ]
            })
            .collect();
        Shape::new_convex_hull(&pts).unwrap()
    };
    // the seam: a slab of its own, its top flush with the floor's, 10 m long
    stat(
        g,
        Shape::new_box(oxijolt::Vec3::new(8.0, 0.5, 5.0)).unwrap(),
        Vec3::new(AT.x, -0.5, z(0) + 5.0),
        Quat::IDENTITY,
    );
    // a plate 2 cm up, 3 m long
    stat(
        g,
        Shape::new_box(oxijolt::Vec3::new(8.0, 0.01, 1.5)).unwrap(),
        Vec3::new(AT.x, 0.01, z(1) + 1.5),
        Quat::IDENTITY,
    );
    // a drain cover under the left wheels
    stat(
        g,
        Shape::new_box(oxijolt::Vec3::new(0.3, 0.01, 0.3)).unwrap(),
        Vec3::new(AT.x + left, 0.01, z(2)),
        Quat::IDENTITY,
    );
    // the town's kerb, up onto a pavement 6 m long and off it, square on; and at 30°
    let (h, w) = (city::KERB_HEIGHT, city::KERB_SLOPE);
    let pavement = [(0.0, 0.0), (w, h), (w + 6.0, h), (2.0 * w + 6.0, 0.0)];
    stat(
        g,
        prism(&pavement, 8.0),
        Vec3::new(AT.x, 0.0, z(3)),
        Quat::IDENTITY,
    );
    let across = [(-w - 2.0, 0.0), (-2.0, h), (2.0, h), (w + 2.0, 0.0)];
    stat(
        g,
        prism(&across, 12.0),
        Vec3::new(AT.x, 0.0, z(4) + 4.0),
        Quat::from_rotation_y(30f32.to_radians()),
    );
    // a loose piece of debris under the left wheels (a crate's board, 12 kg)
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.25, 0.06, 0.18)).unwrap(),
            &BodySettings::new_dynamic()
                .position(v3(Vec3::new(AT.x + left, 0.06, z(5))))
                .mass(12.0)
                .friction(0.6),
        )
        .unwrap();
    // a gentle ramp: 0.3 m up over 4 m, 2 m level, down over 4 m
    let ramp = [(0.0, 0.0), (4.0, 0.3), (6.0, 0.3), (10.0, 0.0)];
    stat(
        g,
        prism(&ramp, 8.0),
        Vec3::new(AT.x, 0.0, z(6)),
        Quat::IDENTITY,
    );
    // a headless body across the left wheels' line (made beside the course and left to lie, then
    // carried there whole, as roadkill's `bump`)
    let aside = Vec3::new(AT.x + 40.0, 0.0, z(7));
    g.spawn_zombie(aside, 0.0).expect("a zombie");
    for _ in 0..60 {
        g.step();
    }
    let k = g.zombies.len() - 1;
    g.cut_zombie(k, h::HEAD).expect("its head");
    let parts = g.zombies[k].body.parts.clone();
    for _ in 0..180 {
        g.step();
    }
    let mut parts: Vec<BodyId> = parts.iter().map(|&p| g.follow(p)).collect();
    parts.dedup();
    let pts: Vec<Vec3> = parts
        .iter()
        .copied()
        .filter(|&p| g.world.body(p).is_ok_and(|b| !b.is_sensor()))
        .filter_map(|p| pose(&g.world, p).map(|q| q.0))
        .collect();
    let mid = pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32;
    let spot = Vec3::new(AT.x + left, mid.y, z(7));
    for &p in &parts {
        let Some((at, rot)) = pose(&g.world, p) else {
            continue;
        };
        if let Ok(mut b) = g.world.body_mut(p) {
            let _ = b.set_position_and_rotation(
                v3(at - mid + spot),
                rot.into(),
                oxijolt::Activation::Activate,
            );
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
            let _ = b.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
        }
    }
}

/// Which bump a car at `z` is meeting (from 5 m before it).
fn bump_at(z: f32) -> Option<&'static str> {
    let i = ((z - AT.z - FIRST + 5.0) / APART).floor();
    (i >= 0.0 && (i as usize) < BUMPS.len()).then(|| BUMPS[i as usize])
}

/// The most the seat's weld carried at one bump (3-tick averages, as `check_seat`), and what was
/// going on then.
#[derive(Clone, Debug, Default)]
pub(super) struct Peak {
    pub kn: f32,
    pub knm: f32,
    /// What the seat body's own change of speed asks of the weld at that tick (kN, 3-tick average):
    /// 75 kg times its acceleration less gravity.
    pub body_kn: f32,
    /// The weld's force over the three ticks along the car's up (kN): the cushion pushing the body
    /// up (or the belt holding it down), against the rest, across the car.
    pub up_kn: f32,
    pub across_kn: f32,
    /// What of it would take the sitter off the seat as `check_seat` judges it now (`seat_pull`:
    /// all but the push up into the seat; kN over the three ticks), and the most of it at this bump.
    pub pull_kn: f32,
    /// The chassis's acceleration at that tick (g, 3-tick average, gravity taken out) and its
    /// speed (km/h).
    pub car_g: f32,
    pub kmh: f32,
    /// The wheels on their hard stops in the three ticks, and the most suspension impulse any wheel
    /// gave in a tick (N·s).
    pub hard: u32,
    pub susp: f32,
}

/// One drive: each bump's peak, and whether the driver was really thrown (a run with the game's own
/// bars) and where.
#[derive(Clone, Debug, Default)]
pub(super) struct Drive {
    pub peaks: Vec<(&'static str, Peak)>,
    pub thrown: Option<&'static str>,
    /// Each time the seat went over a bar (its rising edge): where the car was, how fast (km/h),
    /// the force and torque (kN, kN·m), the force along the car's up and across it, and the
    /// nearest body moving that is not the car's (m) and what it is.
    pub over: Vec<(Vec3, f32, f32, f32, f32, f32, f32, String)>,
}

/// The seat weld's force and torque this tick (N, N·m), as `check_seat` reads them.
fn weld_now(g: &Game, slot: usize) -> Option<(f32, f32, Vec3)> {
    let s = g.vehs[slot].seat.as_ref()?;
    let c = g.world.constraint(s.weld).ok()?;
    let f = Vec3::from(c.total_lambda_position()) / DT;
    Some((
        f.length(),
        Vec3::from(c.total_lambda_rotation()).length() / DT,
        f,
    ))
}

/// The wheels on their hard stops and the most suspension impulse of a wheel, this tick.
fn wheels_now(g: &Game, slot: usize) -> (u32, f32) {
    let ws = match g.vehs[slot].built.vehicle {
        Ride::Car(id) => g.world.vehicle(id).map(|c| c.wheels()),
        Ride::Bike(id) => g.world.vehicle(id).map(|c| c.wheels()),
        Ride::Tracked(id) => g.world.vehicle(id).map(|c| c.wheels()),
    }
    .unwrap_or_default();
    (
        ws.iter().filter(|w| w.hit_hard_point).count() as u32,
        ws.iter().map(|w| w.suspension_lambda).fold(0.0, f32::max),
    )
}

/// A game with a fresh `model` at `start` facing +z (the horde and the spiders sent away), player 0
/// at its wheel with its engine running, settled; its slot.
fn car_at(g: Game, model: &str, start: Vec3) -> (Game, usize) {
    car_at_as(g, model, start, true)
}

/// `car_at`, the horde cleared only if `clear`.
fn car_at_as(mut g: Game, model: &str, start: Vec3, clear: bool) -> (Game, usize) {
    if clear {
        crate::tests::smart::clear(&mut g);
    }
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == model)
        .or_else(|| g.roadster_slot())
        .expect("a slot");
    let model: &'static str = match g.vehs.iter().position(|v| v.model == model) {
        Some(s) => g.vehs[s].model,
        None => Box::leak(model.to_string().into_boxed_str()),
    };
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle(model, file, group, start, 0.0, false, None)
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(0, slot).expect("at the wheel");
    for _ in 0..40 {
        g.step();
    }
    (g, slot)
}

/// The gear a driver would be in at `kmh` (the lowest under 90% of its redline, as `crash_run`).
fn gear_for(g: &Game, slot: usize, kmh: f32) -> Option<i32> {
    let file = &g.vehs[slot].file;
    if file.engine.electric {
        return None;
    }
    let top = file.gearbox.ratios.len() as i32;
    let rpm = |n: i32| {
        kmh / 3.6 / file.wheels.radius
            * file.gearbox.ratios[(n - 1) as usize]
            * file.gearbox.final_ratio
            * 60.0
            / std::f32::consts::TAU
    };
    Some(
        (1..=top)
            .find(|&n| rpm(n) < 0.9 * file.engine.rpm[1])
            .unwrap_or(top),
    )
}

/// Drives car `slot` (player 0 at its wheel) at `kmh` along the line `x = line` toward +z until
/// `until` (z) or `secs`, each tick's seat read into the peak of whatever `label` names for its
/// place. Launched at the speed.
#[allow(clippy::too_many_arguments)]
fn drive(
    g: &mut Game,
    slot: usize,
    kmh: f32,
    line: f32,
    until: f32,
    secs: f32,
    label: &dyn Fn(Vec3) -> Option<&'static str>,
    each: &mut dyn FnMut(&mut Game, Vec3),
) -> Drive {
    let mut pilot = |_: &Game, p: Vec3, r: Quat, _: f32| {
        let fwd = r * Vec3::Z;
        (p.z <= until).then(|| (kmh, (0.3 * (p.x - line) + 2.0 * fwd.x).clamp(-1.0, 1.0)))
    };
    drive_by(g, slot, kmh, secs, label, each, &mut pilot)
}

/// What is nearest the seat body of car `slot` that moves and is not the car's (m, what).
fn nearest_mover(g: &Game, slot: usize) -> (f32, String) {
    let Some(at) = g.vehs[slot]
        .seat
        .as_ref()
        .and_then(|s| pose(&g.world, s.body))
        .map(|p| p.0)
    else {
        return (f32::INFINITY, String::new());
    };
    let mut best = (f32::INFINITY, String::new());
    for (z, zb) in g.zombies.iter().enumerate() {
        for &part in &zb.body.parts {
            if let Some((p, _)) = pose(&g.world, part) {
                let d = p.distance(at);
                if d < best.0 {
                    best = (d, format!("zombie {z}"));
                }
            }
        }
    }
    for pc in &g.pieces {
        for &part in &pc.parts {
            if let Some((p, _)) = pose(&g.world, part) {
                let d = p.distance(at);
                if d < best.0 {
                    best = (d, "a severed piece".into());
                }
            }
        }
    }
    for (k, v) in g.vehs.iter().enumerate() {
        if k == slot {
            continue;
        }
        if let Some((p, _)) = pose(&g.world, v.built.chassis) {
            let d = p.distance(at) - 2.0;
            if d < best.0 {
                best = (d.max(0.0), format!("the {}", v.model));
            }
        }
    }
    best
}

/// `drive` with its driver given: `pilot` says each tick the speed to hold (km/h) and the wheel
/// (right +), or none to stop.
fn drive_by(
    g: &mut Game,
    slot: usize,
    kmh: f32,
    secs: f32,
    label: &dyn Fn(Vec3) -> Option<&'static str>,
    each: &mut dyn FnMut(&mut Game, Vec3),
    pilot: &mut dyn FnMut(&Game, Vec3, Quat, f32) -> Option<(f32, f32)>,
) -> Drive {
    if let Some(n) = gear_for(g, slot, kmh) {
        g.set_gear(slot, n);
    }
    crate::tests::crash::launch(g, slot, Vec3::Z * kmh / 3.6);
    let chassis = g.vehs[slot].built.chassis;
    let mut out = Drive::default();
    let mut recent: VecDeque<(f32, f32, f32, f32, u32, f32)> = VecDeque::new();
    let mut vecs: VecDeque<Vec3> = VecDeque::new();
    let (mut body_v, mut car_v): (Option<Vec3>, Option<Vec3>) = (None, None);
    let trace = std::env::var_os("BUMPS_TRACE").is_some();
    let mut was_over = false;
    for i in 0..(secs / DT) as usize {
        let Some((p, r, v)) = g.world.body(chassis).ok().map(|b| {
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
            )
        }) else {
            break;
        };
        let fwd = r * Vec3::Z;
        let speed = v.dot(fwd) * 3.6;
        if trace && i % 10 == 0 {
            println!(
                "BUMPSPATH t {:.2} at {:.2?} up {:.2?} fwd {:.2?} {:.0} km/h",
                i as f32 * DT,
                p,
                r * Vec3::Y,
                fwd,
                speed
            );
        }
        let Some((want, steer)) = pilot(g, p, r, speed) else {
            break;
        };
        each(g, p);
        // the driver: the pedal toward the speed, the wheel as the pilot says (right is +)
        g.players[0].input.f = ((want - speed) * 0.2).clamp(-1.0, 1.0);
        g.players[0].input.s = steer;
        g.step();
        if out.thrown.is_none() && matches!(g.players[0].mode, Mode::Thrown { .. }) {
            out.thrown = Some(label(p).unwrap_or("between"));
        }
        let Some((f, t, fv)) = weld_now(g, slot) else {
            body_v = None;
            continue;
        };
        let seat = g.vehs[slot].seat.as_ref().map(|s| s.body);
        let bv = seat
            .and_then(|b| g.world.body(b).ok())
            .map(|b| Vec3::from(b.linear_velocity()));
        let cv = g
            .world
            .body(chassis)
            .ok()
            .map(|b| Vec3::from(b.linear_velocity()));
        let up = Vec3::Y * GRAVITY;
        let body_f = match (body_v, bv) {
            (Some(a), Some(b)) => DRIVER_MASS * ((b - a) / DT + up).length(),
            _ => 0.0,
        };
        let car_a = match (car_v, cv) {
            (Some(a), Some(b)) => ((b - a) / DT + up).length() / GRAVITY - 1.0,
            _ => 0.0,
        };
        body_v = bv;
        car_v = cv;
        let (hard, susp) = wheels_now(g, slot);
        let car_up = g
            .world
            .body(chassis)
            .map_or(Vec3::Y, |b| Quat::from(b.rotation()) * Vec3::Y);
        recent.push_back((f, t, body_f, car_a, hard, seat_pull(fv, car_up)));
        if recent.len() > 3 {
            recent.pop_front();
        }
        vecs.push_back(fv);
        if vecs.len() > 3 {
            vecs.pop_front();
        }
        let mean = vecs.iter().copied().sum::<Vec3>() / vecs.len() as f32;
        let up_n = mean.dot(car_up).abs();
        let across_n = (mean - car_up * mean.dot(car_up)).length();
        let n = recent.len() as f32;
        let avg = |k: usize| {
            recent
                .iter()
                .map(|e| [e.0, e.1, e.2, e.3, e.5][k])
                .sum::<f32>()
                / n
        };
        let (kn, knm) = (avg(0) / 1000.0, avg(1) / 1000.0);
        let pull = avg(4) / 1000.0;
        let over_now = pull * 1000.0 > SEAT_BREAKS || knm * 1000.0 > SEAT_TWIST;
        if over_now && !was_over {
            let (d, what) = nearest_mover(g, slot);
            out.over.push((
                p,
                speed,
                pull,
                knm,
                up_n / 1000.0,
                across_n / 1000.0,
                d,
                what,
            ));
        }
        was_over = over_now;
        if trace && kn > 3.0 {
            println!(
                "BUMPSTRACE t {:.3} z {:.2} {:?} weld {:.1} kN {:.2} kN·m (this tick {:.1}); body asks {:.1} kN; car {:.1} g; hard {hard}, susp {susp:.0} N·s, {:.0} km/h",
                i as f32 * DT,
                p.z,
                label(p),
                kn,
                knm,
                f / 1000.0,
                body_f / 1000.0,
                car_a,
                speed
            );
        }
        let Some(at) = label(p) else {
            continue;
        };
        if !out.peaks.iter().any(|(b, _)| *b == at) {
            out.peaks.push((at, Peak::default()));
        }
        let pk = &mut out.peaks.iter_mut().find(|(b, _)| *b == at).unwrap().1;
        if kn > pk.kn {
            *pk = Peak {
                kn,
                knm: knm.max(pk.knm),
                body_kn: avg(2) / 1000.0,
                up_kn: up_n / 1000.0,
                across_kn: across_n / 1000.0,
                pull_kn: pk.pull_kn.max(pull),
                car_g: avg(3),
                kmh: speed,
                hard: recent.iter().map(|e| e.4).sum(),
                susp,
            };
        }
        pk.knm = pk.knm.max(knm);
        pk.pull_kn = pk.pull_kn.max(pull);
    }
    out
}

/// `model` driven over the course at `kmh`.
pub(super) fn course(model: &str, kmh: f32) -> Drive {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    let start = AT + Vec3::Z * 5.0;
    let (mut g, slot) = car_at(g, model, start);
    // (`BUMPS_RESEAT=1`: thrown from the seat at a standstill first (the bar let down to 500 N for
    // a moment), sat up in it again as the game does, then driven: the seat as it is after a throw)
    if std::env::var_os("BUMPS_RESEAT").is_some() {
        let was = std::env::var("PLAY_SEAT_BREAKS").ok();
        unsafe { std::env::set_var("PLAY_SEAT_BREAKS", "500") };
        for _ in 0..60 {
            g.step();
            if matches!(g.players[0].mode, Mode::Thrown { .. }) {
                break;
            }
        }
        match was {
            Some(v) => unsafe { std::env::set_var("PLAY_SEAT_BREAKS", v) },
            None => unsafe { std::env::remove_var("PLAY_SEAT_BREAKS") },
        }
        let thrown = matches!(g.players[0].mode, Mode::Thrown { .. });
        let mut back = None;
        for i in 0..900 {
            g.step();
            if matches!(g.players[0].mode, Mode::Drive { .. }) {
                back = Some(i);
                break;
            }
        }
        for _ in 0..120 {
            g.step();
        }
        println!("BUMPS RESEAT {model}: thrown {thrown}, back in the seat after {back:?} ticks");
    }
    if std::env::var_os("BUMPS_REST").is_some() {
        g.step();
        println!(
            "BUMPS REST {model}: the seat weld at rest {:?} N",
            weld_now(&g, slot).map(|w| w.2)
        );
    }
    let track = g.vehs[slot].file.wheels.track;
    lay_course(&mut g, track / 2.0);
    let end = AT.z + FIRST + APART * BUMPS.len() as f32;
    // (the zombie set down 25 m ahead of the car as it comes to its place, facing it)
    let zombie_at = AT.z + FIRST + APART * 8.0;
    let mut set = false;
    let mut each = |g: &mut Game, p: Vec3| {
        if !set && p.z > zombie_at - 25.0 {
            set = true;
            let _ = g.spawn_zombie(Vec3::new(AT.x, 0.0, zombie_at), std::f32::consts::PI);
        }
    };
    drive(
        &mut g,
        slot,
        kmh,
        AT.x,
        end,
        60.0,
        &|p| bump_at(p.z),
        &mut each,
    )
}

/// `model` driven at `kmh` down the town's longest street along z, in the lane on its right, from
/// one end to the other (its hills `PLAY_HILLS`): the street is one "town" bump.
pub(super) fn town(model: &str, kmh: f32) -> Drive {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    let half = g.city.half;
    let streets = g.city.streets.clone();
    // the street nearest the middle that is not the middle's (where the start stands)
    let x = streets
        .iter()
        .copied()
        .filter(|s| s.abs() > 5.0)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0);
    // (the lane on the right going +z: the -x side)
    let line = x - 2.0;
    let from = -half + 10.0;
    let floor = g.floor_at(line, from, 5.0);
    if std::env::var_os("BUMPS_ROUTE").is_some() {
        let ys: Vec<f32> = (0..((half - 10.0 - from) as i32))
            .map(|k| g.floor_at(line, from + k as f32, 5.0))
            .collect();
        let step = ys
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        println!(
            "BUMPS ROUTE x {line:.1} from z {from:.0} to {:.0}: the floor {:.2} to {:.2} m, the biggest step a metre {step:.3} m",
            half - 10.0,
            ys.iter().copied().fold(f32::MAX, f32::min),
            ys.iter().copied().fold(f32::MIN, f32::max)
        );
    }
    let (mut g, slot) = car_at(g, model, Vec3::new(line, floor, from));
    drive(
        &mut g,
        slot,
        kmh,
        line,
        half - 10.0,
        60.0,
        &|_| Some("town"),
        &mut |_, _| {},
    )
}

/// `model` driven round a block of the town (seed 1987, its hills `PLAY_HILLS`) for `secs`, its
/// horde and traffic as the town has them unless `BUMPS_QUIET=1`: along each street in the lane on
/// its right at `kmh`, slowing to 25 km/h for each corner, turning by the kerbs as a driver does.
pub(super) fn town_loop(model: &str, kmh: f32, secs: f32) -> Drive {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    let quiet = std::env::var_os("BUMPS_QUIET").is_some();
    let streets = g.city.streets.clone();
    let near = |sign: f32| {
        streets
            .iter()
            .copied()
            .filter(|s| s * sign > 5.0)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(40.0 * sign)
    };
    let (x1, x2, z1, z2) = (near(-1.0), near(1.0), near(-1.0), near(1.0));
    // the corners in the order driven, starting up the street at x1 toward +z
    let corners = [
        Vec3::new(x1, 0.0, z2),
        Vec3::new(x2, 0.0, z2),
        Vec3::new(x2, 0.0, z1),
        Vec3::new(x1, 0.0, z1),
    ];
    let lane = |from: Vec3, to: Vec3| {
        let d = (to - from).with_y(0.0).normalize_or(Vec3::Z);
        -Vec3::Y.cross(d) * 2.0
    };
    let start = Vec3::new(x1, 0.0, z1 + 12.0) + lane(corners[3], corners[0]);
    let floor = g.floor_at(start.x, start.z, 5.0);
    let (mut g, slot) = car_at_keep(g, model, start.with_y(floor), quiet);
    let mut leg = 0usize;
    let mut pilot = |_: &Game, p: Vec3, r: Quat, _: f32| {
        let from = corners[(leg + 3) % 4];
        let to = corners[leg % 4];
        let aim = to + lane(from, to);
        if (aim - p).with_y(0.0).length() < 7.0 {
            leg += 1;
        }
        let aim = corners[leg % 4] + lane(corners[(leg + 3) % 4], corners[leg % 4]);
        let to_aim = (aim - p).with_y(0.0);
        let (fwd, left) = (r * Vec3::Z, r * Vec3::X);
        let angle = to_aim.dot(left).atan2(to_aim.dot(fwd));
        let want = if to_aim.length() < 25.0 {
            kmh.min(25.0)
        } else {
            kmh
        };
        Some((want, (-2.0 * angle).clamp(-1.0, 1.0)))
    };
    drive_by(
        &mut g,
        slot,
        kmh,
        secs,
        &|_| Some("loop"),
        &mut |_, _| {},
        &mut pilot,
    )
}

/// `car_at`, the horde and the spiders kept unless `quiet`.
fn car_at_keep(g: Game, model: &str, start: Vec3, quiet: bool) -> (Game, usize) {
    car_at_as(g, model, start, quiet)
}

fn list(k: &str, or: &str) -> Vec<String> {
    std::env::var(k)
        .unwrap_or_else(|_| or.to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// One line per drive: each bump's peak and the drive's throws by the game's bars.
fn line(model: &str, mph: f32, d: &Drive) -> String {
    let whole: Vec<&str> = d
        .peaks
        .iter()
        .filter(|(_, p)| p.kn * 1000.0 > SEAT_BREAKS || p.knm * 1000.0 > SEAT_TWIST)
        .map(|(b, _)| *b)
        .collect();
    let would: Vec<&str> = d
        .peaks
        .iter()
        .filter(|(_, p)| p.pull_kn * 1000.0 > SEAT_BREAKS || p.knm * 1000.0 > SEAT_TWIST)
        .map(|(b, _)| *b)
        .collect();
    let peaks: Vec<String> = d
        .peaks
        .iter()
        .map(|(b, p)| {
            format!(
                "{b} {:.1} kN pulling {:.1} kN {:.2} kN·m (up {:.1} across {:.1}; body {:.1}, car {:.1} g, hard {}, susp {:.0}, {:.0} km/h)",
                p.kn, p.pull_kn, p.knm, p.up_kn, p.across_kn, p.body_kn, p.car_g, p.hard, p.susp, p.kmh
            )
        })
        .collect();
    let overs: Vec<String> = d
        .over
        .iter()
        .map(|(p, kmh, kn, knm, up, across, near, what)| {
            format!(
                "\n  OVER at ({:.1}, {:.2}, {:.1}) {kmh:.0} km/h: {kn:.1} kN {knm:.2} kN·m (up {up:.1} across {across:.1}); nearest mover {near:.1} m {what}",
                p.x, p.y, p.z
            )
        })
        .collect();
    format!(
        "BUMPS {model} {mph:.0} mph: over the bars at {} ({:?}), judged on the whole force {} ({:?}); thrown {:?}; {}{}",
        would.len(),
        would,
        whole.len(),
        whole,
        d.thrown,
        peaks.join("; "),
        overs.join("")
    )
}

/// The table (ignored, a measure): each car (`BUMPS_MODELS`) at each speed (`BUMPS_MPH`) over the
/// course, and with `BUMPS_TOWN=1` down the town's street. A world's settings file
/// (`GORYMATTER_SETTINGS`) is served, as the game's server serves its own, so the triage switches
/// read from it. `BUMPS_REAL=1` keeps the game's bars (a throw ends the drive's seat readings);
/// otherwise the seat is never let go and the bars are judged on its readings.
#[test]
#[ignore]
fn bumps_table() {
    if let Some(p) = settings::path_from_env() {
        settings::serving();
        let _ = settings::Live::open(Some(p));
        if settings::at_start(settings::K::CarSize) < 0.5 {
            gmat::vehicle::sizes_off();
        }
    }
    if std::env::var_os("BUMPS_REAL").is_none() {
        unsafe {
            std::env::set_var("PLAY_SEAT_BREAKS", "1e9");
            std::env::set_var("PLAY_SEAT_TWIST", "1e9");
        }
    }
    let town_too = std::env::var_os("BUMPS_TOWN").is_some();
    let loop_secs: Option<f32> = std::env::var("BUMPS_LOOP")
        .ok()
        .and_then(|v| v.parse().ok());
    let course_too = std::env::var_os("BUMPS_NO_COURSE").is_none();
    for model in list(
        "BUMPS_MODELS",
        "sedan,police,wagon,hatch,jeep,cyber,trackcar",
    ) {
        for mph in list("BUMPS_MPH", "20,35,50") {
            let mph: f32 = mph.parse().unwrap();
            let kmh = mph * 1.609_344;
            if course_too {
                println!("{}", line(&model, mph, &course(&model, kmh)));
            }
            if town_too {
                println!("{}", line(&model, mph, &town(&model, kmh)));
            }
            if let Some(secs) = loop_secs {
                println!("{}", line(&model, mph, &town_loop(&model, kmh, secs)));
            }
        }
    }
}

/// The thrown branch's fix (D-171's addition): a bump under a wheel no longer throws the driver
/// from the seat, a crash still does. Over the course at 50 mph the sedan, and at 60 mph the jeep,
/// whose seat over the town's kerb read 10.2 kN with the push up into the seat counted (thrown,
/// before), stay in their seats; the sedan and the cyber truck into a wall at 40 km/h are thrown, as
/// D-171 has it.
#[test]
fn a_bump_does_not_throw_the_driver_a_crash_does() {
    use crate::tests::crash::{What, crash_run};
    let walls: Vec<(&str, Option<f32>)> = ["sedan", "cyber"]
        .into_iter()
        .map(|m| (m, crash_run(m, 40.0, What::Wall, false, 3.0).driver.thrown))
        .collect();
    let rides: Vec<(&str, f32, Drive)> = [("sedan", 50.0), ("jeep", 60.0)]
        .into_iter()
        .map(|(m, mph)| (m, mph, course(m, mph * 1.609_344)))
        .collect();
    println!("THROWN into a wall at 40 km/h: {walls:?}");
    for (m, mph, d) in &rides {
        println!("{}", line(m, *mph, d));
    }
    for (m, t) in &walls {
        assert!(t.is_some(), "the wall did not throw the {m}'s driver");
    }
    for (m, _, d) in &rides {
        assert!(
            d.thrown.is_none(),
            "the {m} threw its driver at {:?}",
            d.thrown
        );
    }
}
