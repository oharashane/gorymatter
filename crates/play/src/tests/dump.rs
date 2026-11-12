//! The dump truck (D-133): its weight and springs, empty and loaded; its bed tipped and lowered by
//! its hoist (how far, how long, the most it lifts); a load of the dead and a crate tipped out; how
//! it drives empty and loaded; its turning circle; its home and its coming back; what it costs. The
//! measures are ignored and print (`DUMP ...`); the tests below them assert.

use super::busroll::{Watch, at_the_wheel, look, show, up_to};
use super::*;
use crate::dump::{BED, TAILGATE};

/// The truck's weight and springs standing: its mass, its centre's height, the frame's middle's,
/// each wheel's spring and whether it is on its stop, and what the springs carry.
pub(super) struct Weight {
    pub mass: f32,
    pub centre: f32,
    pub frame_up: f32,
    pub springs: Vec<(f32, bool)>,
    pub carried: f32,
}

pub(super) fn weight_of(g: &Game, slot: usize) -> Weight {
    let v = &g.vehs[slot];
    let (cp, cr) = pose(&g.world, v.built.chassis).unwrap();
    let cm = g.world.body(v.built.chassis).unwrap().mass().unwrap();
    let mut parts: Vec<(f32, Vec3)> =
        vec![(cm, cp + cr * Vec3::from(v.file.chassis.centre_of_mass))];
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
        frame_up: cp.y,
        springs,
        carried,
    }
}

fn springs(w: &Weight) -> String {
    w.springs
        .iter()
        .map(|(l, stop)| format!("{l:.3}{}", if *stop { " STOP" } else { "" }))
        .collect::<Vec<_>>()
        .join(", ")
}

fn steps(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// The bed's floor's middle and turn.
fn bed_frame(g: &Game, slot: usize) -> (Vec3, Quat) {
    let b = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == BED)
        .unwrap()
        .body;
    pose(&g.world, b).unwrap()
}

/// A point `l` in the bed's floor's frame (x its left, y up from the floor's middle, z its front).
fn on_bed(g: &Game, slot: usize, l: Vec3) -> Vec3 {
    let (p, r) = bed_frame(g, slot);
    p + r * l
}

/// Whether `at` is inside the bed: within its sides, its headboard and its tailgate, from its
/// floor to a little over its sides.
fn in_bed(g: &Game, slot: usize, at: Vec3) -> bool {
    let (p, r) = bed_frame(g, slot);
    let l = r.inverse() * (at - p);
    l.x.abs() < 1.2 && l.y > -0.1 && l.y < 1.4 && l.z > -1.9 && l.z < 1.85
}

/// The tailgate's angle on its hinge (degrees).
fn gate_angle(g: &mut Game, slot: usize) -> f32 {
    let world = &g.world;
    g.vehs[slot]
        .built
        .powered(TAILGATE)
        .and_then(|p| p.angle(world))
        .map_or(f32::NAN, f32::to_degrees)
}

/// The angle the bed's floor stands at to level ground, its front up (degrees): its hinge's turn
/// and the frame's pitch together.
fn bed_to_ground(g: &Game, slot: usize) -> f32 {
    let (_, r) = bed_frame(g, slot);
    let along = r * Vec3::Z;
    along.y.asin().to_degrees()
}

/// Crates of `mass` kg each, a metre on a side, set on the bed's floor: two across, `rows` along
/// from its front. Their bodies.
fn load_crates(g: &mut Game, slot: usize, rows: usize, mass: f32) -> Vec<BodyId> {
    let mut out = Vec::new();
    for r in 0..rows {
        for x in [-0.56f32, 0.56] {
            let z = 1.2 - r as f32 * 1.15;
            let at = on_bed(g, slot, Vec3::new(x, 0.56, z));
            out.push(super::smart::crate_at(g, at, mass));
        }
    }
    out
}

/// `n` zombies set standing in the bed, two across and along it, and dropped dead there (their
/// motors stopped, no brains): their indices in `zombies`.
fn load_dead(g: &mut Game, slot: usize, n: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let along = n.div_ceil(2).max(1);
    for i in 0..n {
        let (row, col) = (i / 2, i % 2);
        let x = if col == 0 { 0.5 } else { -0.5 };
        let z = 1.3 - 2.9 * (row as f32 + 0.5) / along as f32;
        let feet = on_bed(g, slot, Vec3::new(x, 0.08, z));
        g.spawn_zombie_of(0, feet, i as f32 * 0.9)
            .expect("a zombie");
        let zi = g.zombies.len() - 1;
        if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[zi].body.id) {
            r.stop_motors();
        }
        g.zombies[zi].brain = None;
        g.zombies[zi].settle = 0;
        out.push(zi);
    }
    out
}

/// The middles of the dead (their pelvises), as remains or as zombies still.
fn dead_at(g: &Game, first: usize) -> Vec<Vec3> {
    let mut v: Vec<Vec3> = g.zombies[first.min(g.zombies.len())..]
        .iter()
        .map(|z| State::read(&g.world, &z.body).pos[h::PELVIS])
        .collect();
    v.extend(
        g.pieces
            .iter()
            .map(|b| State::read(&g.world, b).pos[h::PELVIS]),
    );
    v
}

/// The far floor at the wheel of a dump truck (busroll's `at_the_wheel`), the town's horde and its
/// zombie sources left as they are (1 km off).
fn in_dump() -> (Game, usize) {
    at_the_wheel("dump")
}

// ------------------------------------------------------------------------------- weight, springs

/// Its weight and springs, empty, with six crates of a tonne (6 t) and with eight of the dead;
/// `DUMP_BED_SCALED=1` meets the dead as D-93 meets flesh (a comparison).
#[test]
#[ignore = "a measure: cargo test -p play --release dump_weight -- --ignored --nocapture"]
fn dump_weight() {
    let show = |what: &str, g: &Game, slot: usize, load: f32| {
        let w = weight_of(g, slot);
        println!(
            "DUMP WEIGHT {what}: {:.0} kg and {load:.0} kg in the bed; its centre {:.3} m up (the load's not counted), the frame's middle {:.3} m up; springs {} (of 0.10 to 0.40); they carry {:.1} kN of {:.1} kN",
            w.mass,
            w.centre,
            w.frame_up,
            springs(&w),
            w.carried / 1000.0,
            (w.mass + load) * GRAVITY / 1000.0
        );
    };
    let (mut g, slot) = in_dump();
    steps(&mut g, 1.0);
    show("empty", &g, slot, 0.0);
    load_crates(&mut g, slot, 3, 1000.0);
    steps(&mut g, 3.0);
    show("six crates of 1,000 kg", &g, slot, 6000.0);
    let (mut g, slot) = in_dump();
    let first = g.zombies.len();
    let dead = load_dead(&mut g, slot, 8);
    steps(&mut g, 4.0);
    let mass: f32 = dead
        .iter()
        .map(|&z| {
            g.zombies[z]
                .body
                .parts
                .iter()
                .filter_map(|&b| g.world.body(b).ok().and_then(|b| b.mass()))
                .sum::<f32>()
        })
        .sum();
    let inside = dead_at(&g, first)
        .iter()
        .filter(|p| in_bed(&g, slot, **p))
        .count();
    show(
        &format!("eight of the dead ({inside} in the bed)"),
        &g,
        slot,
        mass,
    );
}

/// The magazine's figures read off the truck as it stands empty on the floor: its length, width
/// and height over its bodies (and with its mirrors, and to its stack), its wheels' places (the
/// wheelbase, the tracks), the bed's inside (its floor's length and width inside its headboard,
/// tailgate and sides, its sides' height over its floor) and what it holds level, the frame's height,
/// and its engine's most power along its curve as the game drives it.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_specs -- --ignored --nocapture"]
fn dump_specs() {
    let (mut g, slot) = in_dump();
    steps(&mut g, 1.0);
    let v = &g.vehs[slot];
    let (cp, cr) = pose(&g.world, v.built.chassis).unwrap();
    let ground = g.floor_at(cp.x, cp.z, cp.y);
    let local = |w: Vec3| cr.inverse() * (w - cp);
    let corners = |at: Vec3, rot: Quat, half: Vec3| -> Vec<Vec3> {
        let mut out = Vec::new();
        for sx in [-1.0f32, 1.0] {
            for sy in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    out.push(at + rot * (half * Vec3::new(sx, sy, sz)));
                }
            }
        }
        out
    };
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut lo_nm = Vec3::splat(f32::MAX);
    let mut hi_nm = Vec3::splat(f32::MIN);
    let half_of = |id: &str| -> Vec3 {
        if id == "chassis" {
            Vec3::from(v.file.chassis.size) / 2.0
        } else {
            Vec3::from(v.file.panels.iter().find(|p| p.id == id).unwrap().size) / 2.0
        }
    };
    let mut bodies = vec![("chassis".to_string(), v.built.chassis)];
    bodies.extend(v.built.panels.iter().map(|p| (p.id.clone(), p.body)));
    for (id, b) in &bodies {
        let (p, r) = pose(&g.world, *b).unwrap();
        for c in corners(p, r, half_of(id)) {
            let l = local(c);
            lo = lo.min(l);
            hi = hi.max(l);
            if !id.starts_with("mirror") {
                lo_nm = lo_nm.min(l);
                hi_nm = hi_nm.max(l);
            }
        }
    }
    // the wheels: where Jolt has them, in the chassis's frame, and their tyres' outer faces
    let mut wheels = Vec::new();
    if let Ride::Car(id) = v.built.vehicle
        && let Ok(c) = g.world.vehicle(id)
    {
        for i in 0..c.wheel_count() as u32 {
            if let Some((p, _)) = c.wheel_world_transform(i) {
                wheels.push(local(Vec3::new(p.x as f32, p.y as f32, p.z as f32)));
            }
        }
    }
    let wz: Vec<f32> = wheels.iter().map(|w| w.z).collect();
    let front_z = wz.iter().cloned().fold(f32::MIN, f32::max);
    let rear_z = wz.iter().cloned().fold(f32::MAX, f32::min);
    let xs = |near: f32| -> Vec<f32> {
        let mut x: Vec<f32> = wheels
            .iter()
            .filter(|w| (w.z - near).abs() < 0.3)
            .map(|w| w.x)
            .collect();
        x.sort_by(|a, b| a.total_cmp(b));
        x
    };
    let (fx, rx) = (xs(front_z), xs(rear_z));
    let tyre_w = v.file.wheels.width;
    let over_tyres = rx.last().unwrap() - rx.first().unwrap() + tyre_w;
    // the bed's inside, from its panels as they stand
    let size = |id: &str| Vec3::from(v.file.panels.iter().find(|p| p.id == id).unwrap().size);
    let at = |id: &str| {
        let b = v.built.panels.iter().find(|p| p.id == id).unwrap().body;
        local(pose(&g.world, b).unwrap().0)
    };
    let inside_len =
        (at("bed_front").z - size("bed_front").z / 2.0) - (at(TAILGATE).z + size(TAILGATE).z / 2.0);
    let inside_w =
        (at("bed_l").x - size("bed_l").x / 2.0) - (at("bed_r").x + size("bed_r").x / 2.0);
    let floor_top = at(BED).y + size(BED).y / 2.0;
    let side_top = at("bed_l").y + size("bed_l").y / 2.0;
    let sides = side_top - floor_top;
    let e = &v.file.engine;
    let file = vehicle::load(&repo_root().join(vehicle::model_path("dump"))).unwrap();
    let mut most = (0.0f32, 0.0f32);
    for k in 0..=100 {
        let share = k as f32 / 100.0;
        let rpm = e.rpm[1] * share;
        let pull = e
            .curve
            .windows(2)
            .find(|w| share >= w[0][0] && share <= w[1][0])
            .map(|w| w[0][1] + (w[1][1] - w[0][1]) * (share - w[0][0]) / (w[1][0] - w[0][0]))
            .unwrap_or(1.0);
        let kw = e.torque * pull * rpm * std::f32::consts::TAU / 60.0 / 1000.0;
        if kw > most.0 {
            most = (kw, rpm);
        }
    }
    println!(
        "DUMP SPECS: {:.2} m long, {:.2} m wide over its body ({:.2} m over its mirrors, {:.2} m over its back tyres), {:.2} m high to its roof (its body's top over the ground); wheelbase {:.3} m, front track {:.3} m, back tracks {:.3} and {:.3} m; the frame's middle {:.3} m up; the bed inside {:.2} m long, {:.2} m wide, its sides {:.2} m over its floor: {:.2} m³ level; its floor {:.2} m over the ground; the engine {:.0} N·m as the game drives it, its most power along its curve {:.0} kW at {:.0} rpm; its file's {:.0} N·m, {:.0} kW",
        hi.z - lo.z,
        hi_nm.x - lo_nm.x,
        hi.x - lo.x,
        over_tyres,
        hi.y - (ground - cp.y),
        front_z - rear_z,
        fx.last().unwrap() - fx.first().unwrap(),
        rx[rx.len() / 2] - rx[rx.len() / 2 - 1],
        rx.last().unwrap() - rx.first().unwrap(),
        cp.y - ground,
        inside_len,
        inside_w,
        sides,
        inside_len * inside_w * sides,
        floor_top + cp.y - ground,
        e.torque,
        most.0,
        most.1,
        file.engine.torque,
        most.0 * file.engine.torque / e.torque
    );
}

// ------------------------------------------------------------------------------- the bed tipped

/// Empty, L raises the bed and L lowers it: how long to 49 and 50 degrees on its hinge and to the
/// ground, and back down; the tailgate's swing; the hoist's torque at the top.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_tip -- --ignored --nocapture"]
fn dump_tip() {
    let (mut g, slot) = in_dump();
    steps(&mut g, 1.0);
    let level = bed_to_ground(&g, slot);
    g.players[0].input.siren += 1;
    let (mut t49, mut t50, mut gate_most) = (f32::NAN, f32::NAN, 0.0f32);
    for t in 1..=1200 {
        g.step();
        let a = g.bed_angle(slot).unwrap();
        gate_most = gate_most.max(gate_angle(&mut g, slot));
        if t49.is_nan() && a >= 49.0 {
            t49 = t as f32 * DT;
        }
        if t50.is_nan() && a >= 49.9 {
            t50 = t as f32 * DT;
        }
    }
    let top = g.bed_angle(slot).unwrap();
    let ground = bed_to_ground(&g, slot);
    let torque = {
        let world = &g.world;
        g.vehs[slot].built.powered(BED).unwrap().torque(world, DT)
    };
    let front_up = on_bed(&g, slot, Vec3::new(0.0, 0.05, 1.8)).y;
    g.players[0].input.siren += 1;
    let (mut d1, mut d0) = (f32::NAN, f32::NAN);
    let mut latched = f32::NAN;
    for t in 1..=1200 {
        g.step();
        let a = g.bed_angle(slot).unwrap();
        if d1.is_nan() && a <= 1.0 {
            d1 = t as f32 * DT;
        }
        if d0.is_nan() && a <= 0.1 {
            d0 = t as f32 * DT;
        }
        let gate = gate_angle(&mut g, slot);
        if latched.is_nan() && !d1.is_nan() && gate.abs() < 0.5 {
            latched = t as f32 * DT;
        }
    }
    println!(
        "DUMP TIP: up to 49° in {t49:.2} s, 50° in {t50:.2} s; at the top {top:.2}° on its hinge, its floor {ground:.2}° to the ground (level {level:.2}°), the headboard's foot {front_up:.2} m up; the hoist's torque there {:.1} kN·m; the tailgate swung to {gate_most:.1}° on its hinge; down to 1° in {d1:.2} s, to 0.1° in {d0:.2} s, the tailgate shut {latched:.2} s after L",
        torque / 1000.0
    );
}

/// The heaviest load spread over the floor (six crates, two across, three along) that the hoist
/// lifts to the top, to 50 kg, at the hoist as the settings have it; and the torque that took.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_lifts -- --ignored --nocapture"]
fn dump_lifts() {
    // (whether it lifts six crates of `each` kg off the stop and on past 30 degrees in 20 s; the
    // most torque the hoist gave)
    let tries = |each: f32| -> (bool, f32, f32) {
        let (mut g, slot) = in_dump();
        load_crates(&mut g, slot, 3, each);
        steps(&mut g, 2.0);
        g.dump_bed(slot, true);
        let (mut most, mut torque) = (0.0f32, 0.0f32);
        for _ in 0..1200 {
            g.step();
            most = most.max(g.bed_angle(slot).unwrap());
            let world = &g.world;
            torque = torque.max(g.vehs[slot].built.powered(BED).unwrap().torque(world, DT));
        }
        (most >= 30.0, most, torque)
    };
    let (mut lo, mut hi) = (500.0f32, 4000.0f32);
    let mut rows = Vec::new();
    for each in [lo, hi] {
        let (ok, most, t) = tries(each);
        rows.push(format!(
            "{:.0} kg: {most:.1}°, {:.1} kN·m",
            6.0 * each,
            t / 1000.0
        ));
        assert!(ok == (each == lo), "the bracket");
    }
    while (hi - lo) * 6.0 > 50.0 {
        let mid = (lo + hi) / 2.0;
        let (ok, most, t) = tries(mid);
        rows.push(format!(
            "{:.0} kg: {most:.1}°, {:.1} kN·m",
            6.0 * mid,
            t / 1000.0
        ));
        if ok {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    println!(
        "DUMP LIFTS: lifted {:.0} kg to the top, not {:.0} kg; tries: {}",
        6.0 * lo,
        6.0 * hi,
        rows.join("; ")
    );
}

/// Eight of the dead in the bed, tipped: each second its angle, how many are still in it and how
/// far behind the tailgate the furthest lies; then lowered, how many are left in it.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_dead -- --ignored --nocapture"]
fn dump_dead() {
    let n: usize = std::env::var("DUMP_DEAD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let (mut g, slot) = in_dump();
    let first = g.zombies.len();
    load_dead(&mut g, slot, n);
    steps(&mut g, 4.0);
    let count = |g: &Game| {
        dead_at(g, first)
            .iter()
            .filter(|p| in_bed(g, slot, **p))
            .count()
    };
    let start = count(&g);
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let back = |g: &Game| {
        dead_at(g, first)
            .iter()
            .map(|p| -(cr.inverse() * (*p - cp)).z - 3.88)
            .fold(f32::MIN, f32::max)
    };
    g.players[0].input.siren += 1;
    let mut rows = Vec::new();
    let mut first_out = (f32::NAN, f32::NAN);
    let mut empty = f32::NAN;
    for t in 1..=1200 {
        g.step();
        let left = count(&g);
        if first_out.0.is_nan() && left < start {
            first_out = (t as f32 * DT, g.bed_angle(slot).unwrap());
        }
        if empty.is_nan() && left == 0 {
            empty = t as f32 * DT;
        }
        if t % 60 == 0 {
            rows.push(format!(
                "{}s {:.1}° {left} in, gate {:.0}°",
                t / 60,
                g.bed_angle(slot).unwrap(),
                gate_angle(&mut g, slot)
            ));
        }
    }
    let furthest = back(&g);
    let after_up = count(&g);
    g.players[0].input.siren += 1;
    steps(&mut g, 14.0);
    println!(
        "DUMP DEAD: {n} dropped dead in the bed, {start} in it after 4 s; L: the first out at {:.2} s ({:.1}°), all out at {empty:.2} s; {after_up} left at the top 20 s on; the furthest {furthest:.2} m behind the tailgate's line; lowered, {} in it, the bed at {:.2}°, the tailgate {:.1}°; {}",
        first_out.0,
        first_out.1,
        count(&g),
        g.bed_angle(slot).unwrap(),
        gate_angle(&mut g, slot),
        rows.join("; ")
    );
}

/// A crate in the middle of the bed (a town crate: 30 kg, a metre on a side), and one of a tonne,
/// tipped: the angle at which it begins to slide (5 cm along the floor), the one at which it goes
/// over the back, and where it comes to rest behind the truck.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_crate -- --ignored --nocapture"]
fn dump_crate() {
    for mass in [30.0f32, 1000.0] {
        let (mut g, slot) = in_dump();
        let c = load_crates(&mut g, slot, 1, mass)[0];
        steps(&mut g, 2.0);
        let local = |g: &Game| {
            let (p, r) = bed_frame(g, slot);
            r.inverse() * (pose(&g.world, c).unwrap().0 - p)
        };
        let l0 = local(&g);
        g.players[0].input.siren += 1;
        let (mut slides, mut leaves, mut left_at) = (f32::NAN, f32::NAN, f32::NAN);
        for t in 1..=1500 {
            g.step();
            let a = g.bed_angle(slot).unwrap();
            let at = pose(&g.world, c).unwrap().0;
            if slides.is_nan() && (local(&g) - l0).length() > 0.05 {
                slides = a;
            }
            if leaves.is_nan() && !in_bed(&g, slot, at) {
                leaves = a;
                left_at = t as f32 * DT;
            }
        }
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let rest = cr.inverse() * (pose(&g.world, c).unwrap().0 - cp);
        println!(
            "DUMP CRATE {mass:.0} kg: slides at {slides:.1}° on the hinge, out over the back at {leaves:.1}° ({left_at:.2} s after L), at rest {:.2} m behind the tailgate's line, {:.2} m off the middle, its middle {:.2} m up",
            -rest.z - 3.88,
            rest.x,
            pose(&g.world, c).unwrap().0.y
        );
    }
}

/// A player standing in the middle of the bed (a second one, joined and set down there) while it
/// tips: at what angle their feet begin to slide (0.2 m along the floor), whether and when they go
/// out over the back, and where they end, on their feet or not.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_rider -- --ignored --nocapture"]
fn dump_rider() {
    let (mut g, slot) = in_dump();
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    let k = g.players.len() - 1;
    for _ in 0..30 {
        g.step();
    }
    let at = on_bed(&g, slot, Vec3::new(0.0, 0.1, 0.0));
    let cid = g.players[k].character.expect("on foot");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(at))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
    steps(&mut g, 2.0);
    let feet = |g: &Game| -> Option<Vec3> {
        g.players[k]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
    };
    let local = |g: &Game, p: Vec3| {
        let (bp, br) = bed_frame(g, slot);
        br.inverse() * (p - bp)
    };
    let f0 = feet(&g).unwrap();
    let l0 = local(&g, f0);
    let stood = in_bed(&g, slot, f0 + Vec3::Y * 0.3);
    g.players[0].input.siren += 1;
    let (mut slides, mut out, mut out_t) = (f32::NAN, f32::NAN, f32::NAN);
    for t in 1..=1500 {
        g.step();
        let Some(f) = feet(&g) else {
            break;
        };
        let a = g.bed_angle(slot).unwrap();
        if slides.is_nan() && (local(&g, f) - l0).length() > 0.2 {
            slides = a;
        }
        if out.is_nan() && !in_bed(&g, slot, f + Vec3::Y * 0.3) {
            out = a;
            out_t = t as f32 * DT;
        }
    }
    let end = feet(&g);
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let behind = end.map_or(f32::NAN, |e| -(cr.inverse() * (e - cp)).z - 3.88);
    println!(
        "DUMP RIDER: standing in the bed {stood}; L: their feet slide at {slides:.1}° on the hinge, out over the back at {out:.1}° ({out_t:.2} s after L); at the end {behind:.2} m behind the tailgate's line, on foot {}, their feet {:.2} m up",
        matches!(g.players[k].mode, Mode::Walk),
        end.map_or(f32::NAN, |e| e.y)
    );
}

// ---------------------------------------------------------------------------------- driving

/// Throttle to hold `kmh`, and a paddle up at 90% of the red line (smallcars' way).
pub(super) fn hold(g: &mut Game, slot: usize, kmh: f32, wait: &mut u32) {
    let v = &g.vehs[slot];
    let speed = g
        .world
        .body(v.built.chassis)
        .map(|b| Vec3::from(b.linear_velocity()).length())
        .unwrap_or(0.0);
    let red = v.file.engine.rpm[1];
    let top = v.file.gearbox.ratios.len() as i32;
    let f = ((kmh / 3.6 - speed) * 0.6).clamp(-1.0, 1.0);
    g.players[0].input.f = f;
    *wait = wait.saturating_sub(1);
    if v.revs > 0.9 * red && v.gear < top && *wait == 0 && f > 0.0 {
        g.players[0].input.f = 0.0;
        g.players[0].input.ups += 1;
        *wait = 30;
    }
}

pub(super) fn speed_of(g: &Game, slot: usize) -> f32 {
    g.world
        .body(g.vehs[slot].built.chassis)
        .map(|b| Vec3::from(b.linear_velocity()).length())
        .unwrap_or(0.0)
}

/// From a standstill, W held and a paddle up at 90% of the red line: 0 to 30, 60, 80 and 100 km/h,
/// the most in 75 s (the floor is 3 km long: 120 s at the top ran off its end); then from 50 km/h,
/// S held, to a stop.
pub(super) fn pace(g: &mut Game, slot: usize) -> String {
    let marks = [30.0f32, 60.0, 80.0, 100.0];
    let mut at = [f32::NAN; 4];
    let mut top = 0.0f32;
    let mut wait = 0;
    for t in 1..=4500 {
        hold(g, slot, 200.0, &mut wait);
        g.step();
        let kmh = speed_of(g, slot) * 3.6;
        top = top.max(kmh);
        for (i, m) in marks.iter().enumerate() {
            if at[i].is_nan() && kmh >= *m {
                at[i] = t as f32 * DT;
            }
        }
    }
    // (down to 50 and held there, then S)
    for _ in 0..1800 {
        hold(g, slot, 50.0, &mut wait);
        g.step();
    }
    let from = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    let v0 = speed_of(g, slot) * 3.6;
    g.players[0].input.f = -1.0;
    let mut secs = f32::NAN;
    for t in 1..=1200 {
        g.step();
        if speed_of(g, slot) < 0.3 {
            secs = t as f32 * DT;
            break;
        }
    }
    let metres = (pose(&g.world, g.vehs[slot].built.chassis).unwrap().0 - from)
        .with_y(0.0)
        .length();
    g.players[0].input.f = 0.0;
    format!(
        "0-30 {:.2} s, 0-60 {:.2} s, 0-80 {:.2} s, 0-100 {:.2} s, the most in 75 s {top:.1} km/h; from {v0:.1} km/h stopped in {metres:.2} m, {secs:.2} s",
        at[0], at[1], at[2], at[3]
    )
}

/// Its pace empty, with six crates of a tonne and with eight of the dead, on the 3 km floor; and how
/// many of the load were still in the bed after.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_pace -- --ignored --nocapture"]
fn dump_pace() {
    let (mut g, slot) = in_dump();
    println!("DUMP PACE empty: {}", pace(&mut g, slot));
    let (mut g, slot) = in_dump();
    let crates = load_crates(&mut g, slot, 3, 1000.0);
    steps(&mut g, 2.0);
    let p = pace(&mut g, slot);
    let kept = crates
        .iter()
        .filter(|c| in_bed(&g, slot, pose(&g.world, **c).unwrap().0))
        .count();
    println!("DUMP PACE six crates of 1,000 kg: {p}; {kept} of 6 still in the bed");
    let (mut g, slot) = in_dump();
    let first = g.zombies.len();
    load_dead(&mut g, slot, 8);
    steps(&mut g, 4.0);
    let p = pace(&mut g, slot);
    let kept = dead_at(&g, first)
        .iter()
        .filter(|q| in_bed(&g, slot, **q))
        .count();
    println!("DUMP PACE eight of the dead: {p}; {kept} of 8 still in the bed");
}

/// The wheel held over at a walk (8 km/h held, the keys' whole lock): the circle the outer front
/// tyre's middle and its outer edge trace (kerb to kerb), and the one the outermost corner of the
/// truck traces (wall to wall); and the same at 20 km/h.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_circle -- --ignored --nocapture"]
fn dump_circle() {
    for kmh in [8.0f32, 20.0] {
        for side in [1.0f32, -1.0] {
            let (mut g, slot) = in_dump();
            let mut wait = 0;
            for _ in 0..600 {
                hold(&mut g, slot, kmh, &mut wait);
                g.step();
            }
            let f = &g.vehs[slot].file;
            let (half, z) = (f.wheels.track / 2.0, f.wheels.wheelbase / 2.0 + 0.1);
            let width = f.wheels.width;
            // (the outer front wheel is on the side away from the turn: D (side 1) turns right)
            let outer = side;
            let probes = [
                Vec3::new(outer * half, -0.95, z),
                Vec3::new(outer * (half + width / 2.0), -0.95, z),
                Vec3::new(outer * 1.15, 0.0, 3.71),
            ];
            let mut seen: Vec<Vec<Vec3>> = vec![Vec::new(); 3];
            let mut turned = 0.0f32;
            let mut last = pose(&g.world, g.vehs[slot].built.chassis).unwrap().1;
            for _ in 0..7200 {
                g.players[0].input.s = side;
                hold(&mut g, slot, kmh, &mut wait);
                g.step();
                let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                turned += (r * last.inverse()).to_axis_angle().1.abs();
                last = r;
                if turned > std::f32::consts::TAU * 0.25 {
                    for (i, q) in probes.iter().enumerate() {
                        seen[i].push((p + r * *q).with_y(0.0));
                    }
                }
                if turned > std::f32::consts::TAU * 1.3 {
                    break;
                }
            }
            let across = |pts: &[Vec3]| {
                let mut most = 0.0f32;
                for a in pts.iter().step_by(4) {
                    for b in pts.iter().step_by(4) {
                        most = most.max(a.distance(*b));
                    }
                }
                most
            };
            println!(
                "DUMP CIRCLE at {kmh} km/h, {}: the outer front tyre's middle {:.2} m across, its outer edge {:.2} m (kerb to kerb), the outer front corner {:.2} m (wall to wall), at {:.1} km/h",
                if side > 0.0 { "right" } else { "left" },
                across(&seen[0]),
                across(&seen[1]),
                across(&seen[2]),
                speed_of(&g, slot) * 3.6
            );
        }
    }
}

/// Six crates of a tonne, then eight of the dead, driven at 40 km/h: the wheel held at 0.3 of its
/// lock for 6 s, straight again, at 0.6 for 6 s, straight again, then S held to a stop: how many of
/// the load stay in the bed after each, and the most the truck leaned.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_load_rides -- --ignored --nocapture"]
fn dump_load_rides() {
    for what in ["crates", "dead"] {
        let (mut g, slot) = in_dump();
        let first = g.zombies.len();
        let crates = if what == "crates" {
            load_crates(&mut g, slot, 3, 1000.0)
        } else {
            load_dead(&mut g, slot, 8);
            Vec::new()
        };
        steps(&mut g, 4.0);
        let count = |g: &Game| {
            if crates.is_empty() {
                dead_at(g, first)
                    .iter()
                    .filter(|p| in_bed(g, slot, **p))
                    .count()
            } else {
                crates
                    .iter()
                    .filter(|c| in_bed(g, slot, pose(&g.world, **c).unwrap().0))
                    .count()
            }
        };
        let n0 = count(&g);
        let mut wait = 0;
        for _ in 0..1800 {
            hold(&mut g, slot, 40.0, &mut wait);
            g.step();
        }
        let mut lean = 0.0f32;
        let mut rows = Vec::new();
        for share in [0.3f32, 0.6] {
            let kmh = speed_of(&g, slot) * 3.6;
            for _ in 0..360 {
                g.players[0].input.s = share;
                hold(&mut g, slot, 40.0, &mut wait);
                g.step();
                let r = pose(&g.world, g.vehs[slot].built.chassis).unwrap().1;
                lean = lean.max((r * Vec3::Y).angle_between(Vec3::Y).to_degrees());
            }
            g.players[0].input.s = 0.0;
            rows.push(format!(
                "held at {share} of the lock from {kmh:.1} km/h, {} in",
                count(&g)
            ));
            for _ in 0..600 {
                hold(&mut g, slot, 40.0, &mut wait);
                g.step();
            }
        }
        let kmh = speed_of(&g, slot) * 3.6;
        g.players[0].input.f = -1.0;
        steps(&mut g, 5.0);
        println!(
            "DUMP RIDES {what}: {n0} in the bed; {}; S held from {kmh:.1} km/h: {} in; it leaned {lean:.1}° at most",
            rows.join("; "),
            count(&g)
        );
    }
}

/// Its turns as busroll measures the bus's (D-111's addition), empty, with six crates of a tonne
/// and with eight of the dead: a keyboard's D held 6 s at 20, 30 and 40 km/h, and the steady turn's
/// threshold (the wheel at 0.3, the speed asked for rising a km/h a second to 70); how many of the
/// load were still in the bed after each.
#[test]
#[ignore = "a measure: cargo test -p play --release dump_turns -- --ignored --nocapture"]
fn dump_turns() {
    for what in ["empty", "crates", "dead"] {
        let loaded = |what: &str| -> (Game, usize, Box<dyn Fn(&Game, usize) -> usize>) {
            let (mut g, slot) = in_dump();
            let first = g.zombies.len();
            match what {
                "crates" => {
                    let c = load_crates(&mut g, slot, 3, 1000.0);
                    steps(&mut g, 3.0);
                    (
                        g,
                        slot,
                        Box::new(move |g: &Game, slot| {
                            c.iter()
                                .filter(|b| in_bed(g, slot, pose(&g.world, **b).unwrap().0))
                                .count()
                        }),
                    )
                }
                "dead" => {
                    load_dead(&mut g, slot, 8);
                    steps(&mut g, 4.0);
                    (
                        g,
                        slot,
                        Box::new(move |g: &Game, slot| {
                            dead_at(g, first)
                                .iter()
                                .filter(|p| in_bed(g, slot, **p))
                                .count()
                        }),
                    )
                }
                _ => (g, slot, Box::new(|_: &Game, _| 0)),
            }
        };
        let mut rows = Vec::new();
        for kmh in [20.0f32, 30.0, 40.0] {
            let (mut g, slot, count) = loaded(what);
            up_to(&mut g, slot, kmh);
            let mut w = Watch::default();
            for _ in 0..(6.0 / DT) as usize {
                super::busroll::drive(&mut g, slot, kmh, 1.0);
                w.see(look(&g, slot));
            }
            rows.push(format!(
                "D at {kmh}: {}, {} in the bed",
                show(&w.run),
                count(&g, slot)
            ));
        }
        let (mut g, slot, count) = loaded(what);
        up_to(&mut g, slot, 10.0);
        let mut w = Watch::default();
        for k in 0..((60.0 + 10.0) / DT) as usize {
            let kmh = (10.0 + k as f32 * DT).min(70.0);
            super::busroll::drive(&mut g, slot, kmh, 0.3);
            w.see(look(&g, slot));
            if w.run.rolled.is_some() {
                break;
            }
        }
        rows.push(format!(
            "the wheel at 0.3, rising: {}, {} in the bed",
            show(&w.run),
            count(&g, slot)
        ));
        println!("DUMP TURNS {what}: {}", rows.join("; "));
    }
}

// ------------------------------------------------------------------------------------- cost

/// What it costs: the town as the game runs it (seed 1987, one player), the player at the wheel of
/// the dump truck at its home with eight of the dead in its bed, driving 10 s, stopping and tipping
/// them out over 10 s: the step's wall clock and the process's CPU over those 1,200 steps (play's
/// `step_time` is the town with the player standing).
#[test]
#[ignore = "a measure: cargo test -p play --release dump_step_time -- --ignored --nocapture"]
fn dump_step_time() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    for _ in 0..120 {
        g.step();
    }
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "dump")
        .expect("the dump truck");
    g.enter_running(0, slot).expect("at its wheel");
    let first = g.zombies.len();
    load_dead(&mut g, slot, 8);
    for _ in 0..240 {
        g.step();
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
    let (t0, c0) = (Instant::now(), cpu());
    let mut wait = 0;
    for _ in 0..600 {
        hold(&mut g, slot, 25.0, &mut wait);
        g.step();
    }
    g.players[0].input.f = -1.0;
    for _ in 0..60 {
        g.step();
    }
    g.players[0].input.f = 0.0;
    g.players[0].input.siren += 1;
    for _ in 0..540 {
        g.step();
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0 / 1200.0;
    let c1 = cpu();
    let (user, sys) = ((c1.0 - c0.0) / 1200.0, (c1.1 - c0.1) / 1200.0);
    let out = dead_at(&g, first)
        .iter()
        .filter(|p| !in_bed(&g, slot, **p))
        .count();
    eprintln!(
        "DUMP STEP: {ms:.2} ms a step ({user:.2} ms of CPU in the process, {sys:.2} in the kernel), {} bodies, the bed at {:.1}°, {out} of 8 tipped out",
        g.world.body_count(),
        g.bed_angle(slot).unwrap_or(f32::NAN)
    );
}

/// A trace of the run-up: each second the gear, the revs, the speed and the throttle.
#[test]
#[ignore = "a trace: cargo test -p play --release dump_run_trace -- --ignored --nocapture"]
fn dump_run_trace() {
    let (mut g, slot) = in_dump();
    let mut wait = 0;
    for t in 1..=3600 {
        hold(&mut g, slot, 200.0, &mut wait);
        let f = g.players[0].input.f;
        g.step();
        if t % 120 == 0 {
            let v = &g.vehs[slot];
            println!(
                "DUMP TRACE {}s: gear {} want {}, revs {:.0}, {:.1} km/h, f {f:.2}, engine {:.2}",
                t / 60,
                v.gear,
                v.want,
                v.revs,
                speed_of(&g, slot) * 3.6,
                v.engine,
            );
        }
    }
}

// ------------------------------------------------------------------------------------ the tests

/// L at the wheel raises the bed to its 50 degrees, the tailgate let go and fallen open; L again
/// brings it down onto its stop and the tailgate is latched shut again.
#[test]
fn the_dump_bed_tips_on_l_and_comes_down() {
    let (mut g, slot) = in_dump();
    steps(&mut g, 1.0);
    assert!(g.bed_angle(slot).unwrap().abs() < 0.5, "down to start");
    g.players[0].input.siren += 1;
    steps(&mut g, 12.0);
    let up = g.bed_angle(slot).unwrap();
    let gate_up = gate_angle(&mut g, slot);
    let free = g.vehs[slot]
        .built
        .powered(TAILGATE)
        .is_some_and(|p| p.target().is_none());
    g.players[0].input.siren += 1;
    steps(&mut g, 12.0);
    let down = g.bed_angle(slot).unwrap();
    steps(&mut g, 4.0);
    let gate_down = gate_angle(&mut g, slot);
    let latched = g.vehs[slot]
        .built
        .powered(TAILGATE)
        .is_some_and(|p| p.target() == Some(0.0));
    println!(
        "DUMP KEY: L: the bed at {up:.2}° after 12 s, the tailgate free {free} at {gate_up:.1}°; L again: {down:.2}° after 12 s, the tailgate latched {latched} at {gate_down:.2}° 4 s on"
    );
    assert!(up > 49.5 && free && gate_up > 60.0, "raised");
    assert!(
        down.abs() < 0.5 && latched && gate_down.abs() < 1.0,
        "lowered"
    );
}

/// Six of the dead in the bed slide out when it tips, and so does a town crate (on friction alone:
/// nothing here touches them).
#[test]
fn the_dump_truck_tips_out_the_dead_and_a_crate() {
    let (mut g, slot) = in_dump();
    let first = g.zombies.len();
    load_dead(&mut g, slot, 6);
    steps(&mut g, 4.0);
    let count = |g: &Game| {
        dead_at(g, first)
            .iter()
            .filter(|p| in_bed(g, slot, **p))
            .count()
    };
    let before = count(&g);
    g.dump_bed(slot, true);
    steps(&mut g, 16.0);
    let after = count(&g);
    g.dump_bed(slot, false);
    steps(&mut g, 14.0);
    let c = load_crates(&mut g, slot, 1, 30.0)[0];
    steps(&mut g, 2.0);
    let crate_in = in_bed(&g, slot, pose(&g.world, c).unwrap().0);
    g.dump_bed(slot, true);
    steps(&mut g, 16.0);
    let crate_out = !in_bed(&g, slot, pose(&g.world, c).unwrap().0);
    println!(
        "DUMP OUT: {before} of 6 dead in the bed, {after} after it tipped 16 s; a crate in {crate_in}, out {crate_out}"
    );
    assert_eq!(before, 6, "loaded");
    assert_eq!(after, 0, "tipped out");
    assert!(crate_in && crate_out, "the crate");
}

/// Empty and with six tonnes in its bed, every wheel stands on its spring, none on its stop.
#[test]
fn the_dump_truck_stands_on_its_springs() {
    let (mut g, slot) = in_dump();
    steps(&mut g, 1.0);
    let empty = weight_of(&g, slot);
    load_crates(&mut g, slot, 3, 1000.0);
    steps(&mut g, 3.0);
    let loaded = weight_of(&g, slot);
    println!(
        "DUMP SPRINGS: empty {}; six tonnes in the bed {}",
        springs(&empty),
        springs(&loaded)
    );
    assert!(empty.springs.len() == 6 && empty.springs.iter().all(|s| !s.1));
    assert!(loaded.springs.iter().all(|s| !s.1));
}

/// It waits in the freight yard at its home, parked, between the sheds; taken more than 5 m from
/// it, a fresh one stands there a minute after.
#[test]
fn the_dump_truck_waits_in_the_yard_and_comes_home() {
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
        .position(|h| h.model == "dump")
        .expect("its home");
    let h = g.city.homes[i].clone();
    assert_eq!(h.kind, city::HomeKind::Dump);
    let slot = g.home_cars[i].expect("made at its home");
    // (last of the town's until the helicopter, made after it, D-134; the race track's car park's
    // cars after that, D-136's addition)
    let heli = g
        .vehs
        .iter()
        .position(|v| v.model == crate::heli::MODEL)
        .expect("the helicopter");
    assert_eq!(slot, heli - 1, "made last but the helicopter");
    // (and the sedan that left the car park for the fountain where players start, made in the
    // turn it had there, D-140)
    let parked = g.city.pits.as_ref().map_or(0, |p| p.parked.len()) + g.city.start_cars.len();
    // (and the lowrider after them, D-141, then the works yard's machines, D-142, then the pit
    // garage's ready cars, D-156, then the stretch limo's two halves, D-155, then the junk yard's
    // second monster truck, D-147, then the roadster, the last of all, D-145; a test's game makes no
    // trash truck, D-143, nor tow truck)
    let ready = crate::ready::SPOTS.len();
    let yard = g
        .city
        .homes
        .iter()
        .filter(|h| h.kind == city::HomeKind::Yard)
        .count();
    assert_eq!(
        g.vehs.len() - heli - 1,
        parked + 1 + city::WORKS.len() + ready + 2 + yard + 1,
        "the car park's after it, then the lowrider, the works yard's machines, the ready cars, the limo, the junk yard's and the roadster"
    );
    assert_eq!(
        g.vehs[g.vehs.len() - 1 - city::WORKS.len() - ready - 2 - yard - 1].model,
        crate::lowrider::MODEL
    );
    assert_eq!(
        g.vehs[g.vehs.len() - 2 - yard - 1].model,
        crate::limo::FRONT
    );
    assert_eq!(g.vehs[g.vehs.len() - 1].model, crate::roadster::MODEL);
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let off = (p - Vec3::from(h.at)).with_y(0.0).length();
    let f = r * Vec3::Z;
    let turned = f.x.atan2(f.z).to_degrees() - h.heading;
    let turned = (turned + 540.0).rem_euclid(360.0) - 180.0;
    let y = city::YARD;
    let in_yard = p.x > y[0] && p.x < y[2] && p.z > y[1] && p.z < y[3];
    let v = &g.vehs[slot];
    let parked = v.ign.run == ignition::Run::Off && v.gear == 1;
    let down = g.bed_angle(slot).unwrap();
    // taken: driven off its place onto the far floor
    let c = g
        .comebacks
        .iter()
        .position(|c| {
            c.kind == crate::comeback::Kind::Car
                && c.at.distance(Vec3::from(h.at).with_y(c.at.y)) < 0.5
        })
        .expect("its home watched");
    let made0 = g.comebacks[c].made;
    g.enter_running(0, slot).unwrap();
    let mut wait = 0;
    for _ in 0..(8.0 / DT) as usize {
        hold(&mut g, slot, 12.0, &mut wait);
        g.step();
    }
    g.players[0].input.f = -1.0;
    steps(&mut g, 3.0);
    g.players[0].input.f = 0.0;
    let away = (pose(&g.world, g.vehs[slot].built.chassis).unwrap().0 - Vec3::from(h.at))
        .with_y(0.0)
        .length();
    g.out_by_door(0);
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
    let fresh_off = (fp - Vec3::from(h.at)).with_y(0.0).length();
    println!(
        "DUMP HOME: at ({:.1}, {:.1}) facing {:.0}°, {off:.3} m and {turned:.2}° off its place, in the yard {in_yard}, parked {parked}, the bed at {down:.2}°; driven {away:.1} m off; a fresh one at home {back:?} s after, {fresh_off:.3} m from its place, the bed of slot {fresh}",
        h.at[0], h.at[2], h.heading
    );
    assert!(in_yard && off < 0.1 && turned.abs() < 1.0 && parked && down.abs() < 0.5);
    assert!(away > crate::comeback::AWAY && back.is_some() && fresh_off < 0.1);
}
