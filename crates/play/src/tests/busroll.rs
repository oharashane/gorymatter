//! The school bus rolling over (D-111's addition; the owner: "oh for the bus, not sure if it's the
//! soft body stuff but it tops over way too easily, can't drive it at all / and it's too heavy to
//! flip back / so the bus is useless at the moment"). Where its weight is; the turn's pull at
//! which its inside wheels lift and at which it rolls, beside the sedan, the dually and the
//! 18-wheeler; a keyboard driver's turns (A and D are the whole lock); a lane change; what still
//! rolls it.

use super::semi::forward;
use super::*;

/// Where every measure here starts: on a floor of its own, 400 m wide and 3 km long, facing +z.
const START: Vec3 = Vec3::new(1000.0, 0.0, -1400.0);

/// `model`'s file as the game tunes it, the bus's with the measures' knobs (`BUSROLL_NO_SHEET`:
/// no bonnet sheet; `BUSROLL_ANTI_ROLL`: its bars, N/m as the file has them; `BUSROLL_FREQ`: its
/// springs; `BUSROLL_COM_Y`: its chassis's centre of mass's height).
fn file_of(model: &str) -> VehicleFile {
    // (`BUSROLL_FILE`: the bus's file from elsewhere, as it was before a change)
    let path = match std::env::var("BUSROLL_FILE") {
        Ok(f) if model == "bus" => std::path::PathBuf::from(f),
        _ => repo_root().join(vehicle::model_path(model)),
    };
    let mut file = vehicle::load(&path).unwrap();
    if model == "bus" {
        if std::env::var("BUSROLL_NO_SHEET").is_ok() {
            file.sheets.clear();
        }
        if let Some(a) = std::env::var("BUSROLL_ANTI_ROLL")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            file.wheels.anti_roll = a;
        }
        // (BUSROLL_FREQ=rear,front: its springs, Hz as the file has them)
        if let Some(f) = std::env::var("BUSROLL_FREQ").ok().map(|v| {
            v.split(',')
                .filter_map(|x| x.parse::<f32>().ok())
                .collect::<Vec<_>>()
        }) && f.len() == 2
        {
            file.wheels.frequency = f[0];
            file.wheels.front_frequency = Some(f[1]);
        }
        if let Some(w) = std::env::var("BUSROLL_CHASSIS_W")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            file.chassis.size[0] = w;
        }
        if let Some(m) = std::env::var("BUSROLL_CHASSIS_KG")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            file.chassis.mass = m;
        }
        if let Some(c) = std::env::var("BUSROLL_COM_Y")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            file.chassis.centre_of_mass[1] = c;
        }
    }
    tune(&mut file);
    file
}

/// A game with player 0 at the wheel of a fresh `model` ("rig": the 18-wheeler hitched; "semi"
/// its tractor alone), its engine running, at `START` on a floor of its own with the town's
/// friction, settled 2 s; its slot (the tractor's).
pub(super) fn at_the_wheel(model: &str) -> (Game, usize) {
    at_the_wheel_of(model, None)
}

/// `at_the_wheel`, a Jolt car made from `file` (as the game tunes it) in place of its own (D-109's
/// 2026-11-06 addition: master's wagon against the one on its springs).
pub(super) fn at_the_wheel_of(model: &str, file: Option<VehicleFile>) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    // (and a cybercab at its rank, asked for and let go so the player drives it, D-148)
    g.cabs.on = model == crate::cab::MODEL;
    // (the lot's bus and D-110's cars are made at the first step)
    g.step();
    g.cabs.cabs.clear();
    let find = |g: &Game, m: &str| g.vehs.iter().position(|v| v.model == m).expect(m);
    let slot = if model == "rig" {
        let (t, r) = (find(&g, "semi"), find(&g, "trailer"));
        g.despawn_vehicle(r);
        g.despawn_vehicle(t);
        g.respawn_rig_at(t, r, START, 0.0).0
    } else {
        let slot = find(&g, model);
        let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
        if m == "semi" {
            let r = find(&g, "trailer");
            g.despawn_vehicle(r);
        }
        g.despawn_vehicle(slot);
        let file = file.unwrap_or_else(|| file_of(m));
        // (`BUSROLL_NUDGE`, m: set down that far aside, for a sweep, D-111's 2026-11-15 addition)
        let nudge = std::env::var("BUSROLL_NUDGE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0);
        g.spawn_vehicle(m, file, group, START + Vec3::X * nudge, 0.0, false, None)
            .unwrap()
    };
    for _ in 0..120 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    (g, slot)
}

/// One tick of player 0 driving `slot` toward `kmh` with the wheel at `s`: the gas (or S) by how
/// far the speed is off, a paddle up off the gas when the road turns the engine past its shift-up
/// revs, down past its shift-down revs, as a driver shifts (D-85).
pub(super) fn drive(g: &mut Game, slot: usize, kmh: f32, s: f32) {
    let speed = forward(g, slot);
    let road = g.turned_revs(seats::Car::Jolt(slot), g.vehs[slot].gear);
    let v = &g.vehs[slot];
    let top = v.file.gearbox.ratios.len() as i32;
    let [up_at, down_at] = v.file.engine.shift;
    let mut f = ((kmh / 3.6 - speed) * 2.0).clamp(-1.0, 1.0);
    let settled = v.gear == v.want;
    let up = f > 0.0 && v.gear >= 1 && v.gear < top && road > up_at && settled;
    let down = !up && v.gear > 1 && road < down_at && settled;
    if up || down {
        f = 0.0;
    }
    // (`BUSROLL_STEER_FADE`, m/s, for a measure of an option: the wheel's lock halved at that
    // speed rather than the game's `STEER_FADE`, as a driver's hands would give it)
    let s = match std::env::var("BUSROLL_STEER_FADE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        Some(fade) => {
            (s * (1.0 + speed.abs() / STEER_FADE) / (1.0 + speed.abs() / fade)).clamp(-1.0, 1.0)
        }
        None => s,
    };
    let p = &mut g.players[0];
    p.input.f = f;
    p.input.s = s;
    if up {
        p.input.ups += 1;
    } else if down {
        p.input.downs += 1;
    }
    g.step();
}

/// How a vehicle is at a tick: its speed along the ground (km/h), the turn's pull (its speed times
/// its turn rate, g), its lean against the ground (degrees, toward the outside of the turn
/// positive), its tilt from upright (degrees), and how many of its wheels on the inside of the
/// turn are off the ground, of how many.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Look {
    kmh: f32,
    pull: f32,
    lean: f32,
    pub tilt: f32,
    off: usize,
    inside: usize,
    spin: Vec3,
}

pub(super) fn look(g: &Game, slot: usize) -> Look {
    let v = &g.vehs[slot];
    let b = g.world.body(v.built.chassis).unwrap();
    let r = Quat::from(b.rotation());
    let vel = Vec3::from(b.linear_velocity()).with_y(0.0);
    let w = Vec3::from(b.angular_velocity()).y;
    // (turning left, w > 0, the inside is its left, +x: Jolt's even wheels)
    let left_inside = w > 0.0;
    let (mut off, mut inside) = (0, 0);
    if let Ride::Car(id) = v.built.vehicle
        && let Ok(c) = g.world.vehicle(id)
    {
        for i in 0..c.wheel_count() {
            if (i % 2 == 0) == left_inside {
                inside += 1;
                if c.wheel(i).is_some_and(|w| w.contact.is_none()) {
                    off += 1;
                }
            }
        }
    }
    // (its left's height against level: its left up is leaning right, to the outside of a left
    // turn)
    let left_up = (r * Vec3::X).y.clamp(-1.0, 1.0).asin().to_degrees();
    Look {
        kmh: vel.length() * 3.6,
        pull: vel.length() * w.abs() / GRAVITY,
        lean: if left_inside { left_up } else { -left_up },
        tilt: (r * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees(),
        off,
        inside,
        spin: Vec3::from(b.angular_velocity()),
    }
}

/// What a run of looks shows: the most it pulled (g) and at what speed, the most it leaned, the
/// pull when an inside wheel had first been off the ground 0.1 s together and when all the inside
/// wheels had, the longest any was off (s), and the pull when it rolled past 45° (each the turn's
/// pull over the 0.25 s before).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Run {
    pub most: f32,
    pub most_kmh: f32,
    pub lean: f32,
    pub lift: Option<(f32, f32)>,
    pub all_up: Option<(f32, f32)>,
    pub longest_off: f32,
    pub rolled: Option<(f32, f32)>,
    /// Ticks its spin jumped by more than 0.4 rad/s (D-112's kick).
    pub kicks: u32,
}

#[derive(Default)]
pub(super) struct Watch {
    pub run: Run,
    pulls: std::collections::VecDeque<f32>,
    one: u32,
    all: u32,
    off_run: u32,
    spin: Option<Vec3>,
}

impl Watch {
    pub(super) fn see(&mut self, l: Look) {
        if self.run.rolled.is_some() {
            return;
        }
        self.pulls.push_back(l.pull);
        if self.pulls.len() > 15 {
            self.pulls.pop_front();
        }
        let pull = self.pulls.iter().sum::<f32>() / self.pulls.len() as f32;
        if self.spin.is_some_and(|w| (l.spin - w).length() > 0.4) {
            self.run.kicks += 1;
        }
        self.spin = Some(l.spin);
        if l.tilt > 45.0 {
            self.run.rolled = Some((l.kmh, self.run.most.max(pull)));
            return;
        }
        if pull > self.run.most {
            self.run.most = pull;
            self.run.most_kmh = l.kmh;
        }
        self.run.lean = self.run.lean.max(l.lean);
        self.one = if l.off > 0 { self.one + 1 } else { 0 };
        self.all = if l.off == l.inside && l.inside > 0 {
            self.all + 1
        } else {
            0
        };
        self.off_run = if l.off > 0 { self.off_run + 1 } else { 0 };
        self.run.longest_off = self.run.longest_off.max(self.off_run as f32 * DT);
        if self.one == 6 && self.run.lift.is_none() {
            self.run.lift = Some((l.kmh, pull));
        }
        if self.all == 6 && self.run.all_up.is_none() {
            self.run.all_up = Some((l.kmh, pull));
        }
    }
}

/// Up to `kmh` straight, held 2 s.
pub(super) fn up_to(g: &mut Game, slot: usize, kmh: f32) {
    let mut steady = 0;
    for _ in 0..(90.0 / DT) as usize {
        drive(g, slot, kmh, 0.0);
        steady = if (forward(g, slot) * 3.6 - kmh).abs() < 1.5 {
            steady + 1
        } else {
            0
        };
        if steady >= 120 {
            break;
        }
    }
}

/// The steady turn's threshold: from 10 km/h with the wheel held at `s`, the speed asked for
/// rising 1 km/h a second to `top`, then held 10 s.
pub(super) fn ramp(model: &str, s: f32, top: f32) -> Run {
    let (mut g, slot) = at_the_wheel(model);
    up_to(&mut g, slot, 10.0);
    let mut w = Watch::default();
    let ticks = ((top - 10.0) / DT + 10.0 / DT) as usize;
    for k in 0..ticks {
        let kmh = (10.0 + k as f32 * DT).min(top);
        drive(&mut g, slot, kmh, s);
        w.see(look(&g, slot));
        if w.run.rolled.is_some() {
            break;
        }
    }
    w.run
}

/// A keyboard's turn: up to `kmh`, then the wheel at `s` (A or D held is 1) `secs` with the speed
/// asked for held.
pub(super) fn turn(model: &str, kmh: f32, s: f32, secs: f32) -> Run {
    let (mut g, slot) = at_the_wheel(model);
    up_to(&mut g, slot, kmh);
    let mut w = Watch::default();
    for _ in 0..(secs / DT) as usize {
        drive(&mut g, slot, kmh, s);
        w.see(look(&g, slot));
    }
    w.run
}

/// A lane change: up to `kmh`, the wheel at `s` for `secs`, at -`s` for `secs`, then straight 4 s;
/// and how far it moved across (m).
pub(super) fn lane_change(model: &str, kmh: f32, s: f32, secs: f32) -> (Run, f32) {
    let (mut g, slot) = at_the_wheel(model);
    up_to(&mut g, slot, kmh);
    let x0 = g.body_at(g.vehs[slot].built.chassis).x;
    let mut w = Watch::default();
    let mut across = 0.0f32;
    for k in 0..((2.0 * secs + 4.0) / DT) as usize {
        let t = k as f32 * DT;
        let steer = if t < secs {
            s
        } else if t < 2.0 * secs {
            -s
        } else {
            0.0
        };
        drive(&mut g, slot, kmh, steer);
        w.see(look(&g, slot));
        across = across.max((g.body_at(g.vehs[slot].built.chassis).x - x0).abs());
    }
    (w.run, across)
}

pub(super) fn show(r: &Run) -> String {
    let at = |x: Option<(f32, f32)>| {
        x.map_or("no".to_string(), |(k, p)| {
            format!("{p:.2} g at {k:.1} km/h")
        })
    };
    format!(
        "pulled {:.2} g at most (at {:.1} km/h), leaned {:.1}°, an inside wheel up {}, all up {}, longest off {:.2} s, {} kicks, rolled {}",
        r.most,
        r.most_kmh,
        r.lean,
        at(r.lift),
        at(r.all_up),
        r.longest_off,
        r.kicks,
        at(r.rolled)
    )
}

fn models() -> Vec<String> {
    std::env::var("BUSROLL_MODELS")
        .unwrap_or("bus,sedan,dually,semi,rig".into())
        .split(',')
        .map(String::from)
        .collect()
}

/// Where the bus's weight is: each part's mass and its centre's height above the ground, standing,
/// the chassis's (the frame and all that hangs from it) against the panels'; the load on each
/// wheel.
#[test]
#[ignore = "a measure: cargo test -p play --release bus_weight -- --ignored --nocapture"]
fn bus_weight() {
    let (g, slot) = at_the_wheel("bus");
    let v = &g.vehs[slot];
    let ground = 0.0;
    let (cp, cr) = pose(&g.world, v.built.chassis).unwrap();
    let cm = g.world.body(v.built.chassis).unwrap().mass().unwrap();
    let chassis_com = cp + cr * Vec3::from(v.file.chassis.centre_of_mass);
    let mut parts: Vec<(String, f32, Vec3)> = vec![("chassis".into(), cm, chassis_com)];
    for p in v.built.panels.iter().filter(|p| p.weld.is_some()) {
        let Ok(b) = g.world.body(p.body) else {
            continue;
        };
        let (Some(m), at) = (b.mass(), Vec3::from(b.position())) else {
            continue;
        };
        parts.push((p.id.clone(), m, at));
    }
    for s in &v.built.sheets {
        if let Some(sh) = &s.sheet {
            let pts = sh.points(&g.world);
            let mid = pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32;
            parts.push((s.spec.id.clone(), s.spec.mass, mid));
        }
    }
    let group = |id: &str| -> &'static str {
        match id {
            "chassis" => "the chassis (frame, axles, wheels, tank)",
            "engine" | "frame_front" | "front_bumper" | "grille" | "headlight_l"
            | "headlight_r" | "wing_l" | "wing_r" | "cowl" | "bonnet" => "the nose",
            x if x.starts_with("under_") || x.starts_with("tyre_") => "under the floor",
            x if x.starts_with("floor") || x.starts_with("step_") => "the floor and steps",
            x if x.starts_with("bench") || x.starts_with("seat") || x.starts_with("barrier") => {
                "the seats"
            }
            x if x.starts_with("side_") => "the walls below the windows",
            x if x.starts_with("windscreen") || x.starts_with("mirror") => "the glass",
            x if x.starts_with("band_") || x == "door_header" => "above the windows",
            x if x.starts_with("roof") => "the roof",
            _ => "the back and the doors",
        }
    };
    let mut groups: Vec<(&str, f32, f32)> = Vec::new();
    for (id, m, at) in &parts {
        let k = group(id);
        match groups.iter_mut().find(|g| g.0 == k) {
            Some(e) => {
                e.1 += m;
                e.2 += m * (at.y - ground);
            }
            None => groups.push((k, *m, m * (at.y - ground))),
        }
    }
    let total: f32 = parts.iter().map(|p| p.1).sum();
    let high: f32 = parts.iter().map(|p| p.1 * (p.2.y - ground)).sum::<f32>() / total;
    let panels: f32 = parts.iter().skip(1).map(|p| p.1).sum();
    let panels_high: f32 = parts
        .iter()
        .skip(1)
        .map(|p| p.1 * (p.2.y - ground))
        .sum::<f32>()
        / panels;
    for (k, m, mh) in &groups {
        println!("WEIGHT {k}: {m:.0} kg, its centre {:.2} m up", mh / m);
    }
    // what of it reaches the road, standing: each panel's lowest corner
    let low: Vec<String> = v
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_some())
        .filter_map(|p| {
            let spec = v.file.panels.iter().find(|s| s.id == p.id)?;
            let (at, r) = pose(&g.world, p.body)?;
            let h = Vec3::from(spec.size) / 2.0;
            let lowest = (0..8)
                .map(|i| {
                    let c = Vec3::new(
                        if i & 1 == 0 { -h.x } else { h.x },
                        if i & 2 == 0 { -h.y } else { h.y },
                        if i & 4 == 0 { -h.z } else { h.z },
                    );
                    (at + r * c).y
                })
                .fold(f32::MAX, f32::min);
            (lowest < 0.2).then(|| format!("{} {:.3} m", p.id, lowest - ground))
        })
        .collect();
    println!("WEIGHT its lowest panels (bottom above the road): {low:?}");
    println!(
        "WEIGHT all: {total:.0} kg, its centre {high:.3} m up; the chassis {cm:.0} kg at {:.3} m; the panels {panels:.0} kg at {panels_high:.3} m; the frame's middle {:.3} m up",
        chassis_com.y - ground,
        cp.y - ground
    );
    if let Ride::Car(id) = v.built.vehicle
        && let Ok(c) = g.world.vehicle(id)
    {
        let loads: Vec<String> = (0..c.wheel_count())
            .filter_map(|i| c.wheel(i))
            .map(|w| {
                format!(
                    "{:.1} kN (spring {:.3} m{})",
                    w.suspension_lambda / DT / 1000.0,
                    w.suspension_length,
                    if w.hit_hard_point {
                        ", on its stop"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        let sum: f32 = (0..c.wheel_count())
            .filter_map(|i| c.wheel(i))
            .map(|w| w.suspension_lambda / DT)
            .sum();
        println!(
            "WEIGHT on the wheels: {loads:?}; all {:.1} kN against its weight {:.1} kN",
            sum / 1000.0,
            total * GRAVITY / 1000.0
        );
    }
}

/// The steady turn's threshold for each model (`BUSROLL_MODELS`), the wheel held at 0.3 and at
/// the whole lock while the speed asked for rises.
#[test]
#[ignore = "a measure: cargo test -p play --release busroll_threshold -- --ignored --nocapture"]
fn busroll_threshold() {
    let steers: Vec<f32> = std::env::var("BUSROLL_STEERS").map_or(vec![0.3, 1.0], |s| {
        s.split(',').filter_map(|x| x.parse().ok()).collect()
    });
    for m in models() {
        let top = match m.as_str() {
            "bus" => 70.0,
            "rig" | "semi" | "dually" => 100.0,
            _ => 130.0,
        };
        for &s in &steers {
            println!(
                "THRESHOLD {m}, the wheel at {s}: {}",
                show(&ramp(&m, s, top))
            );
        }
    }
}

/// A keyboard driver's turns for each model: A or D held 6 s at 20, 30 and 40 km/h (and
/// `BUSROLL_KMH`), and a lane change at 50 km/h (`BUSROLL_LANE_KMH`; D, then A, 0.25 s and 0.5 s
/// each, or `BUSROLL_TAPS`).
#[test]
#[ignore = "a measure: cargo test -p play --release busroll_keyboard -- --ignored --nocapture"]
fn busroll_keyboard() {
    let speeds: Vec<f32> = std::env::var("BUSROLL_KMH").map_or(vec![20.0, 30.0, 40.0], |s| {
        s.split(',').filter_map(|x| x.parse().ok()).collect()
    });
    for m in models() {
        for &kmh in &speeds {
            println!(
                "KEYS {m}, D held 6 s at {kmh} km/h: {}",
                show(&turn(&m, kmh, 1.0, 6.0))
            );
        }
        let taps: Vec<f32> = std::env::var("BUSROLL_TAPS").map_or(vec![0.25, 0.5], |s| {
            s.split(',').filter_map(|x| x.parse().ok()).collect()
        });
        let lanes: Vec<f32> = std::env::var("BUSROLL_LANE_KMH").map_or(vec![50.0], |s| {
            s.split(',').filter_map(|x| x.parse().ok()).collect()
        });
        for &kmh in &lanes {
            for &secs in &taps {
                let (r, across) = lane_change(&m, kmh, 1.0, secs);
                println!(
                    "LANE {m} at {kmh} km/h, D {secs} s then A {secs} s: {across:.2} m across, {}",
                    show(&r)
                );
            }
        }
    }
}

/// A trace of `BUSROLL_TRACE` (bus unless set) held at `BUSROLL_TRACE_KMH` (40) with the wheel at
/// `BUSROLL_TRACE_S` (1), every 0.25 s: the speed, the pull, its left's height (degrees), and
/// each wheel's spring and load.
#[test]
#[ignore = "a trace: cargo test -p play --release busroll_trace -- --ignored --nocapture"]
fn busroll_trace() {
    let model = std::env::var("BUSROLL_TRACE").unwrap_or("bus".into());
    let num = |k: &str, or: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(or)
    };
    let (kmh, s) = (num("BUSROLL_TRACE_KMH", 40.0), num("BUSROLL_TRACE_S", 1.0));
    let (mut g, slot) = at_the_wheel(&model);
    up_to(&mut g, slot, kmh);
    for k in 0..(num("BUSROLL_TRACE_SECS", 6.0) / DT) as usize {
        drive(&mut g, slot, kmh, s);
        if k % 15 != 0 {
            continue;
        }
        let l = look(&g, slot);
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let left_up = (r * Vec3::X).y.asin().to_degrees();
        let wheels: Vec<String> = match g.vehs[slot].built.vehicle {
            Ride::Car(id) => g.world.vehicle(id).map_or(vec![], |c| {
                (0..c.wheel_count())
                    .filter_map(|i| c.wheel(i))
                    .map(|w| {
                        format!(
                            "{}{:.2}/{:.0}",
                            if w.contact.is_none() {
                                "UP "
                            } else if w.hit_hard_point {
                                "STOP "
                            } else {
                                ""
                            },
                            w.suspension_length,
                            w.suspension_lambda / DT / 1000.0
                        )
                    })
                    .collect()
            }),
            _ => vec![],
        };
        println!(
            "TRACE {:.2} s {:.1} km/h gear {} pull {:.2} g, left up {left_up:.2}°, tilt {:.1}°, wheels {wheels:?}",
            k as f32 * DT,
            l.kmh,
            g.vehs[slot].gear,
            l.pull,
            l.tilt
        );
    }
}

/// In the town (`BUSROLL_TOWN_MODEL`, the bus unless set): set down in the street west of the car
/// lot facing north, `BUSROLL_TOWN_BACK` m (110) short of the crossing north of the lot, up to
/// `BUSROLL_TOWN_KMH` (30), and at the crossing D (or A, `BUSROLL_TOWN_S` -1) held
/// `BUSROLL_TOWN_SECS` (3) s, then straight 4 s: what it did, every 0.25 s.
#[test]
#[ignore = "a trace: cargo test -p play --release busroll_town -- --ignored --nocapture"]
fn busroll_town() {
    let num = |k: &str, or: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(or)
    };
    let model = std::env::var("BUSROLL_TOWN_MODEL").unwrap_or("bus".into());
    let (kmh, s, secs) = (
        num("BUSROLL_TOWN_KMH", 30.0),
        num("BUSROLL_TOWN_S", 1.0),
        num("BUSROLL_TOWN_SECS", 3.0),
    );
    let clear = std::env::var_os("BUSROLL_TOWN_CLEAR").is_some();
    let (r, p) = town_corner(
        &model,
        kmh,
        s,
        secs,
        num("BUSROLL_TOWN_X", 0.0),
        clear,
        true,
    );
    println!(
        "TOWN {model} at {kmh} km/h, the wheel {s} for {secs} s: {}; {p:?}",
        show(&r)
    );
}

/// What a vehicle's tyres did to the flesh under them in `town_corner` (D-111's 2026-11-15
/// addition): the bodies flattened under them from the turn on, and the longest any body not yet
/// flattened held one of them up harder than `roadkill::FLATTEN` (ticks), and how hard at most
/// (N).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pinch {
    pub flattened: usize,
    pub held: u32,
    pub most: f32,
}

/// `busroll_town`'s drive: the vehicle set down `x` m right of the street's middle, the horde
/// taken away first if `clear` (`trace`: every 0.25 s from the turn printed).
fn town_corner(
    model: &str,
    kmh: f32,
    s: f32,
    secs: f32,
    x: f32,
    clear: bool,
    trace: bool,
) -> (Run, Pinch) {
    town_corner_laid(model, kmh, s, secs, x, clear, trace, None)
}

/// `town_corner`, the horde's first zombie knocked down and laid with its chest at `lay` (m
/// across from the street's middle and along from the cross street's) before the vehicle sets
/// off.
#[allow(clippy::too_many_arguments)]
fn town_corner_laid(
    model: &str,
    kmh: f32,
    s: f32,
    secs: f32,
    x: f32,
    clear: bool,
    trace: bool,
    lay: Option<Vec3>,
) -> (Run, Pinch) {
    let num = |k: &str, or: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(or)
    };
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    if clear {
        crate::tests::smart::clear(&mut g);
    }
    g.step();
    let street = g.city.streets[1];
    let cross = g.city.streets[2];
    let slot = g.vehs.iter().position(|v| v.model == model).unwrap();
    let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
    g.despawn_vehicle(slot);
    let at = Vec3::new(street + x, 0.0, cross - num("BUSROLL_TOWN_BACK", 110.0));
    let at = at.with_y(g.floor_at(at.x, at.z, 3.0));
    let slot = g
        .spawn_vehicle(m, file_of(m), group, at, 0.0, false, None)
        .unwrap();
    for _ in 0..120 {
        g.step();
    }
    if let Some(o) = lay {
        let spot = Vec3::new(street + o.x, 0.0, cross + o.z);
        g.stun_zombie(0, 100_000);
        for _ in 0..180 {
            g.step();
        }
        let parts = g.zombies[0].body.parts.clone();
        let chest = g.body_at(parts[h::CHEST]);
        crate::tests::roadkill::carry(
            &mut g,
            &parts,
            chest,
            spot.with_y(chest.y) - chest,
            Quat::IDENTITY,
        );
    }
    g.enter_running(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    let mut w = Watch::default();
    let mut pinch = Pinch::default();
    let mut holding: HashMap<BodyId, u32> = HashMap::new();
    let mut turning = None;
    for k in 0..(60.0 / DT) as usize {
        let p = g.body_at(g.vehs[slot].built.chassis);
        if turning.is_none() && p.z > cross - 11.0 - num("BUSROLL_TOWN_EARLY", 0.0) {
            turning = Some(k);
            if trace {
                println!("TOWN the wheel over at {:.1} km/h", forward(&g, slot) * 3.6);
            }
        }
        let steer = match turning {
            Some(t0) if ((k - t0) as f32) < secs / DT => s,
            _ => 0.0,
        };
        drive(&mut g, slot, kmh, steer);
        let l = look(&g, slot);
        w.see(l);
        // (what its tyres bore down on harder than the flattening bar, not a flattened part)
        if turning.is_some() {
            let flat: HashSet<BodyId> = g
                .flats
                .iter()
                .flat_map(|f| f.bodies.iter().copied())
                .collect();
            let mut now: HashMap<BodyId, f32> = HashMap::new();
            for (l, wh) in g.tyres.loads.iter().zip(&g.tyres.wheels) {
                if wh.0 == slot && l.1 > crate::roadkill::FLATTEN && !flat.contains(&l.0) {
                    let n = now.entry(l.0).or_default();
                    *n = n.max(l.1);
                }
            }
            holding.retain(|b, _| now.contains_key(b));
            for (b, n) in now {
                let t = holding.entry(b).or_default();
                *t += 1;
                if *t == 1 {
                    pinch.flattened += 1;
                }
                pinch.held = pinch.held.max(*t);
                pinch.most = pinch.most.max(n);
            }
        }
        // (`BUSROLL_TOWN_WHEELS=1`: whenever its tyres press flesh, which and how hard)
        if std::env::var_os("BUSROLL_TOWN_WHEELS").is_some() {
            let pressed: Vec<String> = g
                .tyres
                .loads
                .iter()
                .zip(&g.tyres.wheels)
                .filter(|(_, w)| w.0 == slot)
                .map(|(l, w)| {
                    let b = l.0;
                    let kind = if let Some(z) = g.zombies.iter().find(|z| z.body.parts.contains(&b))
                    {
                        if z.gibbed {
                            "zg"
                        } else if z.brain.is_some() {
                            "z"
                        } else {
                            "zd"
                        }
                    } else if g.pieces.iter().any(|p| p.parts.contains(&b)) {
                        "p"
                    } else if g.flats.iter().any(|f| f.bodies.contains(&b)) {
                        "f"
                    } else if g.corpses.iter().any(|p| p.parts.contains(&b)) {
                        "c"
                    } else {
                        "?"
                    };
                    format!("w{} {:.1} kN {kind}{}", w.1, l.1 / 1000.0, b.index())
                })
                .collect();
            if !pressed.is_empty() {
                println!(
                    "PRESS {:+.2} s from the turn: {pressed:?}",
                    turning.map_or(-(k as f32) * DT, |t0| (k as f32 - t0 as f32) * DT)
                );
            }
        }
        // (`BUSROLL_TOWN_WHEELS=1`: every third tick from 1.25 s to 2.75 s after the turn, each
        // wheel's spring and its push up, across and along, D-111's 2026-11-15 addition)
        if let Some(t0) = turning
            && std::env::var_os("BUSROLL_TOWN_WHEELS").is_some()
            && (75..165).contains(&(k - t0))
            && ((k - t0) % 3 == 0 || std::env::var_os("BUSROLL_TOWN_EVERY").is_some())
            && let Ride::Car(id) = g.vehs[slot].built.vehicle
            && let Ok(c) = g.world.vehicle(id)
        {
            let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let b = g.world.body(g.vehs[slot].built.chassis).unwrap();
            let w = r.inverse() * Vec3::from(b.angular_velocity());
            let ws: Vec<String> = (0..c.wheel_count())
                .filter_map(|i| c.wheel(i))
                .map(|w| match w.contact {
                    None => "  up".to_string(),
                    Some(c) => format!(
                        "{:.3}/{:.0}/{:.0}/{:.0}@{:.3}b{}{}",
                        w.suspension_length,
                        w.suspension_lambda,
                        w.lateral_lambda,
                        w.longitudinal_lambda,
                        c.position.y,
                        c.body.index(),
                        if c.normal.y < 0.999 {
                            format!("n{:.3}", c.normal.y)
                        } else {
                            String::new()
                        }
                    ),
                })
                .collect();
            for i in 0..c.wheel_count() {
                if let Some(ct) = c.wheel(i).and_then(|w| w.contact)
                    && ct.body.index() != 0
                {
                    let at = pose(&g.world, ct.body).map(|q| q.0);
                    let obj = g
                        .objs
                        .iter()
                        .find(|o| o.alive && o.body == Some(ct.body))
                        .map(|o| (o.mat, o.parts.first().map(|v| (v.kind, v.dims))));
                    println!("CONTACT w{i} b{} at {at:?} obj {obj:?}", ct.body.index());
                }
            }
            println!(
                "WHEELS +{:.2} s {:.1} km/h pull {:.2} g, left up {:.2}°, roll rate {:+.3} rad/s, gear {}, f {:.2}: {}",
                (k - t0) as f32 * DT,
                l.kmh,
                l.pull,
                (r * Vec3::X).y.asin().to_degrees(),
                w.z,
                g.vehs[slot].gear,
                g.players[0].input.f,
                ws.join(" ")
            );
        }
        if let Some(t0) = turning {
            if trace && (k - t0) % 15 == 0 {
                let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                let hard = match g.vehs[slot].built.vehicle {
                    Ride::Car(id) => g.world.vehicle(id).map_or(String::new(), |c| {
                        (0..c.wheel_count())
                            .filter_map(|i| c.wheel(i))
                            .map(|w| {
                                if w.contact.is_none() {
                                    'u'
                                } else if w.hit_hard_point {
                                    'S'
                                } else {
                                    '.'
                                }
                            })
                            .collect()
                    }),
                    _ => String::new(),
                };
                let near = g
                    .zombies
                    .iter()
                    .flat_map(|z| z.body.parts.iter().map(|&b| g.body_at(b).distance(p)))
                    .fold(f32::INFINITY, f32::min);
                println!("TOWN   the nearest zombie part {near:.1} m from its middle");
                // (what of the bus touches a zombie: its chassis or which panel, and the part)
                let v = &g.vehs[slot];
                let mine: Vec<(BodyId, String)> =
                    std::iter::once((v.built.chassis, "chassis".to_string()))
                        .chain(
                            v.built
                                .panels
                                .iter()
                                .filter(|p| p.weld.is_some())
                                .map(|p| (p.body, p.id.clone())),
                        )
                        .collect();
                let mut touch = Vec::new();
                for (zi, z) in g.zombies.iter().enumerate() {
                    for (pi, &zb) in z.body.parts.iter().enumerate() {
                        for (b, name) in &mine {
                            if g.world.were_bodies_in_contact(*b, zb).unwrap_or(false) {
                                let zp = g.body_at(zb);
                                touch.push(format!(
                                    "zombie {zi} ({}, brain {}) {} at y {:.2} touches {name}",
                                    if z.brain.is_some() { "alive" } else { "dead" },
                                    z.brain.as_ref().map_or(-1.0, |b| b.code()),
                                    h::PARTS[pi].name,
                                    zp.y
                                ));
                            }
                        }
                    }
                }
                if !touch.is_empty() {
                    println!("TOWN   {touch:?}");
                }
                println!(
                    "TOWN +{:.2} s at ({:.1}, {:.1}) {:.1} km/h pull {:.2} g, left up {:.1}°, tilt {:.1}°, wheels {hard}",
                    (k - t0) as f32 * DT,
                    p.x,
                    p.z,
                    l.kmh,
                    l.pull,
                    (r * Vec3::X).y.asin().to_degrees(),
                    l.tilt
                );
            }
            if (k - t0) as f32 * DT > secs + 4.0 {
                break;
            }
        }
    }
    (w.run, pinch)
}

/// Where the corner's runs set the bus down: as laid, and 1 and 2 mm either way (m; D-111's
/// 2026-11-15 addition: as laid the bus stayed upright at the corner, nudged 2 mm it rolled).
const NUDGES: [f32; 5] = [0.0, 0.001, -0.001, 0.002, -0.002];

/// In the town, the corner north of the car lot taken with D held 3 s at 30 km/h and A at 40, as
/// a keyboard driver takes it: before D-111's addition it went over at 30 on the far kerb and
/// at 40 off a kerb it ran up; now it rides them. The horde taken away (this measures the bus;
/// `the_bus_runs_zombies_over_at_the_lots_corner` keeps it), each set down as laid and nudged
/// (`NUDGES`), three at a time.
#[test]
fn the_bus_takes_the_corner_by_the_lot() {
    let jobs: Vec<(&str, f32, f32, f32)> =
        [("D at 30 km/h", 30.0, 1.0), ("A at 40 km/h", 40.0, -1.0)]
            .into_iter()
            .flat_map(|(what, kmh, s)| NUDGES.map(|x| (what, kmh, s, x)))
            .collect();
    let runs = crate::tests::smart::pool(&jobs, |&(_, kmh, s, x)| {
        town_corner("bus", kmh, s, 3.0, x, true, false).0
    });
    for ((what, _, _, x), r) in jobs.iter().zip(&runs) {
        println!("TOWN bus, {what}, {:+.0} mm: {}", x * 1000.0, show(r));
    }
    for ((what, _, _, x), r) in jobs.iter().zip(&runs) {
        assert!(
            r.rolled.is_none() && r.lean < 20.0,
            "{what}, {:+.0} mm: {r:?}",
            x * 1000.0
        );
    }
}

/// The same corner with the horde left in, D at 30 km/h and A at 40, each as laid and nudged
/// (D-111's 2026-11-15 addition). A at 40 runs zombies over in the turn. Before, a body under a
/// tyre held it up with up to the tyre's whole share of the bus's weight, as a rock would: with
/// master merged, A at 40 lifted an inside wheel in 4 of the 5 starts and rolled in 1 (2 mm
/// left). Under its inside middle and rear tyres lay what was left of zombies that had come
/// apart, three and four at once, each pressing 8 to 18 kN for 0.12 s, their grip gone. Now flesh
/// a heavy tyre bears down on past `roadkill::FLATTEN` is flattened the tick it does, whatever
/// is left of it, and a flattened part holds a tyre up with `roadkill::FLAT_HOLDS` at most:
/// upright every time, nothing holding a tyre up past the bar beyond that tick; as laid at 40 it
/// flattens at least one in the turn (nudged 1 mm right, none comes under a tyre so hard).
/// Where the zombie lies for the run as laid at 40 (`town_corner_laid`): on the bus's inside rear
/// tyres' line 1.3 s into the turn. The owner, asked whether its zombies could be moved so one
/// really goes under a tyre, the bar the same: "Yes, move the zombies".
const LAID_AT_40: Vec3 = Vec3::new(2.4, 0.0, -3.3);

#[test]
fn the_bus_runs_zombies_over_at_the_lots_corner() {
    let jobs: Vec<(&str, f32, f32, f32)> =
        [("D at 30 km/h", 30.0, 1.0), ("A at 40 km/h", 40.0, -1.0)]
            .into_iter()
            .flat_map(|(what, kmh, s)| NUDGES.map(|x| (what, kmh, s, x)))
            .collect();
    // (as laid at 40, the horde's first zombie lies across the inside rear tyres' line in the
    // turn: the zombies the bus came near walk clear of it now that only a touch gibs, and it had
    // flattened what was left of two it never touched, rpmgib)
    let runs = crate::tests::smart::pool(&jobs, |&(_, kmh, s, x)| {
        let lay = (kmh == 40.0 && x == 0.0).then_some(LAID_AT_40);
        town_corner_laid("bus", kmh, s, 3.0, x, false, false, lay)
    });
    for ((what, _, _, x), (r, p)) in jobs.iter().zip(&runs) {
        println!(
            "TOWN bus over the horde, {what}, {:+.0} mm: {}; {p:?}",
            x * 1000.0,
            show(r)
        );
    }
    for ((what, _, _, x), (r, p)) in jobs.iter().zip(&runs) {
        assert!(
            r.rolled.is_none() && r.lean < 20.0 && p.held <= 1,
            "{what}, {:+.0} mm: {r:?} {p:?}",
            x * 1000.0
        );
    }
    let laid = jobs
        .iter()
        .position(|j| j.1 == 40.0 && j.3 == 0.0)
        .expect("as laid at 40");
    assert!(runs[laid].1.flattened >= 1, "{:?}", runs[laid]);
}

/// The bus set down and left standing: every 0.1 s for 3 s, its frame's height, tilt, the pieces
/// off it and each wheel's spring.
#[test]
#[ignore = "a trace: cargo test -p play --release bus_settle -- --ignored --nocapture"]
fn bus_settle() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    let slot = g.vehs.iter().position(|v| v.model == "bus").unwrap();
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle("bus", file_of("bus"), group, START, 0.0, false, None)
        .unwrap();
    for k in 0..180 {
        g.step();
        if k % 6 != 0 {
            continue;
        }
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let off = g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .count();
        let wheels: Vec<String> = match g.vehs[slot].built.vehicle {
            Ride::Car(id) => g.world.vehicle(id).map_or(vec![], |c| {
                (0..c.wheel_count())
                    .filter_map(|i| c.wheel(i))
                    .map(|w| {
                        format!(
                            "{}{:.2}/{:.0}",
                            if w.contact.is_none() {
                                "UP "
                            } else if w.hit_hard_point {
                                "STOP "
                            } else {
                                ""
                            },
                            w.suspension_length,
                            w.suspension_lambda / DT / 1000.0
                        )
                    })
                    .collect()
            }),
            _ => vec![],
        };
        println!(
            "SETTLE {:.1} s frame {:.3} m up, tilt {:.2}°, {off} off, wheels {wheels:?}",
            (k + 1) as f32 * DT,
            p.y,
            (r * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees()
        );
    }
}

/// A kerb struck: on the floor a sidewalk as the town's (15 cm up, its edge a slope 0.4 m wide)
/// along +z from 4 m to the right of `START`; `model` sent at `kmh` toward it at `angle` degrees
/// from its line, facing that way (driven on, the speed held by the gas) or, `slide`, facing
/// along the kerb and sliding sideways into it (nobody's foot on anything); 5 s after: the
/// most it tilted (deg), whether it rolled past 45°, and the longest any wheel was off (s).
pub(super) fn kerb_strike(model: &str, kmh: f32, angle: f32, slide: bool) -> (f32, bool, f32) {
    kerb_strike_of(model, None, kmh, angle, slide)
}

/// `kerb_strike`, a Jolt car made from `file` in place of its own.
pub(super) fn kerb_strike_of(
    model: &str,
    file: Option<VehicleFile>,
    kmh: f32,
    angle: f32,
    slide: bool,
) -> (f32, bool, f32) {
    let (mut g, slot) = at_the_wheel_of(model, file);
    let (h, w) = (city::KERB_HEIGHT, city::KERB_SLOPE);
    let edge = START.x - 4.0;
    // the flat top, 6 m wide, and the slope up to it from the road (rising toward -x)
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(3.0, h / 2.0, 200.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(edge - w - 3.0, h / 2.0, START.z + 150.0))
                .friction(0.9),
        )
        .unwrap();
    let theta = h.atan2(w);
    let t = 0.1;
    let n = -Vec3::X;
    let along = n * theta.cos() + Vec3::Y * theta.sin();
    let normal = Vec3::Y * theta.cos() - n * theta.sin();
    let q = Quat::from_mat3(&glam::Mat3::from_cols(along, normal, along.cross(normal)));
    let mid =
        Vec3::new(edge, 0.0, START.z + 150.0) + n * (w / 2.0) + Vec3::Y * (h / 2.0) - normal * t;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(w.hypot(h) / 2.0, t, 200.0)).unwrap(),
            &BodySettings::new_static()
                .position(v3(mid))
                .rotation(q.into())
                .friction(0.9),
        )
        .unwrap();
    // facing and sent
    let a = angle.to_radians();
    let way = Vec3::new(-a.sin(), 0.0, a.cos());
    let face = if slide { Vec3::Z } else { way };
    let heading = face.x.atan2(face.z);
    let built = &g.vehs[slot].built;
    let (c0, _) = pose(&g.world, built.chassis).unwrap();
    let turn = Quat::from_rotation_y(heading);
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
        if let Some((p, r)) = pose(&g.world, id)
            && let Ok(mut b) = g.world.body_mut(id)
        {
            let _ = b.set_position_and_rotation(
                v3(c0 + turn * (p - c0)),
                (turn * r).into(),
                oxijolt::Activation::Activate,
            );
            let _ = b.set_linear_velocity((way * kmh / 3.6).into());
        }
    }
    // (in the gear the road wants, off the hand brake, as it was driven at that speed)
    let v = &mut g.vehs[slot];
    let ratios = v.file.gearbox.ratios.clone();
    let fin = v.file.gearbox.final_ratio;
    let radius = v.file.wheels.radius;
    let up_at = v.file.engine.shift[0];
    let gear = (1..=ratios.len())
        .find(|&n| kmh / 3.6 / radius * ratios[n - 1] * fin * 60.0 / std::f32::consts::TAU < up_at)
        .unwrap_or(ratios.len()) as i32;
    if !slide {
        v.gear = gear;
        v.want = gear;
        if let Ride::Car(id) = v.built.vehicle
            && let Ok(mut c) = g.world.vehicle_mut(id)
        {
            c.set_gear(gear, 1.0);
        }
    }
    let (mut most, mut rolled, mut off, mut run) = (0.0f32, false, 0.0f32, 0u32);
    for _ in 0..(5.0 / DT) as usize {
        if slide {
            let p = &mut g.players[0];
            p.input.f = 0.0;
            p.input.s = 0.0;
            g.step();
        } else {
            drive(&mut g, slot, kmh, 0.0);
        }
        let l = look(&g, slot);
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
    (most, rolled, off)
}

/// Kerbs struck (`kerb_strike`) by each model (`BUSROLL_MODELS`): driven at it at 50 km/h at 15°
/// and 30°, and slid sideways into it at 10, 20 and 30 km/h.
#[test]
#[ignore = "a measure: cargo test -p play --release busroll_kerbs -- --ignored --nocapture"]
fn busroll_kerbs() {
    for m in models() {
        for (kmh, angle, slide) in [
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

/// A rolled bus away from home, by D-113's rule: the lot's bus set down on the far floor and laid
/// on its side, nobody near; when a fresh one stands in its bay; then the fresh one taken too,
/// when the rolled one goes.
#[test]
#[ignore = "a measure: cargo test -p play --release a_rolled_bus_comes_home -- --ignored --nocapture"]
fn a_rolled_bus_comes_home() {
    use crate::comeback::Kind;
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    let i = g
        .comebacks
        .iter()
        .position(|c| c.kind == Kind::Bus)
        .unwrap();
    let to_floor = |g: &mut Game, s: usize, z: f32| {
        g.despawn_vehicle(s);
        let bay = city::Bay {
            model: "bus",
            name: "bus",
            at: [1000.0, 0.0, z],
            heading: 0.0,
            spot: [1000.0, 0.0, z],
            lines: None,
        };
        g.lot_vehicle(&bay, s).expect("set down");
    };
    let rolled = g.comebacks[i].home[0];
    to_floor(&mut g, rolled, -1400.0);
    for _ in 0..60 {
        g.step();
    }
    // laid on its side
    let built = &g.vehs[rolled].built;
    let (c0, _) = pose(&g.world, built.chassis).unwrap();
    let turn = Quat::from_rotation_z(90f32.to_radians());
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
        if let Some((p, r)) = pose(&g.world, id)
            && let Ok(mut b) = g.world.body_mut(id)
        {
            let _ = b.set_position_and_rotation(
                v3(c0 + Vec3::Y * 1.0 + turn * (p - c0)),
                (turn * r).into(),
                oxijolt::Activation::Activate,
            );
        }
    }
    let up = |g: &Game, s: usize| {
        pose(&g.world, g.vehs[s].built.chassis).map_or(f32::NAN, |(_, r)| (r * Vec3::Y).y)
    };
    let standing = |g: &Game| {
        g.vehs
            .iter()
            .filter(|v| v.model == "bus" && pose(&g.world, v.built.chassis).is_some())
            .count()
    };
    let until = |g: &mut Game, made: u32, limit: f32| {
        for t in 1..=(limit / DT) as u32 {
            g.step();
            if g.comebacks[i].made >= made {
                return t as f32 * DT;
            }
        }
        f32::NAN
    };
    let first = until(&mut g, 1, 90.0);
    let fresh = g.comebacks[i].home[0];
    println!(
        "COMEBACK rolled: the rolled one's up {:.2}; a fresh one in the bay {:.2} s after it was taken, {} buses standing, the rolled one still there {}",
        up(&g, rolled),
        first + 1.0,
        standing(&g),
        pose(&g.world, g.vehs[rolled].built.chassis).is_some() && rolled != fresh
    );
    to_floor(&mut g, fresh, -1300.0);
    let second = until(&mut g, 2, 90.0);
    let gone = !g.comebacks[i].taken.iter().any(|grp| grp.contains(&rolled))
        && g.comebacks[i].home[0] != fresh;
    println!(
        "COMEBACK rolled: the fresh one taken too; a third in the bay {second:.2} s later, {} buses standing, the rolled one taken away {gone}",
        standing(&g)
    );
    assert!(first > 58.0 && first < 61.0 && second > 59.0 && second < 62.0);
}

/// Standing, the bus is on its springs: every wheel down, none on its stop, each spring within
/// its travel, and between them they carry its weight, the left as the right.
#[test]
fn the_bus_stands_on_its_springs() {
    let (g, slot) = at_the_wheel("bus");
    let v = &g.vehs[slot];
    let Ride::Car(id) = v.built.vehicle else {
        panic!("a car");
    };
    let c = g.world.vehicle(id).unwrap();
    let wheels: Vec<_> = (0..c.wheel_count()).filter_map(|i| c.wheel(i)).collect();
    let mass: f32 = std::iter::once(v.built.chassis)
        .chain(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        )
        .filter_map(|b| g.world.body(b).ok().and_then(|b| b.mass()))
        .sum::<f32>()
        + v.built.sheets.iter().map(|s| s.spec.mass).sum::<f32>();
    let load: Vec<f32> = wheels.iter().map(|w| w.suspension_lambda / DT).collect();
    let (left, right): (f32, f32) = (
        load.iter().step_by(2).sum(),
        load.iter().skip(1).step_by(2).sum(),
    );
    let springs: Vec<f32> = wheels.iter().map(|w| w.suspension_length).collect();
    println!(
        "SPRINGS: {springs:.3?} m (of {:.2} to {:.2}), on a stop {}; loads {:.1?} kN, all {:.1} kN of its weight {:.1} kN, left {:.1} right {:.1}",
        v.file.wheels.suspension[0],
        v.file.wheels.suspension[1],
        wheels.iter().filter(|w| w.hit_hard_point).count(),
        load.iter().map(|l| l / 1000.0).collect::<Vec<_>>(),
        (left + right) / 1000.0,
        mass * GRAVITY / 1000.0,
        left / 1000.0,
        right / 1000.0
    );
    assert!(
        wheels
            .iter()
            .all(|w| w.contact.is_some() && !w.hit_hard_point)
    );
    let travel = v.file.wheels.suspension;
    assert!(
        springs
            .iter()
            .all(|s| *s > travel[0] + 0.08 && *s < travel[1] - 0.08),
        "{springs:?}"
    );
    assert!(((left + right) / (mass * GRAVITY) - 1.0).abs() < 0.05);
    assert!((left / right - 1.0).abs() < 0.15, "{left} {right}");
}

/// A keyboard's whole lock at 30 and 40 km/h, held 6 s, and a lane change at 50 (D then A,
/// half a second each): the bus leans and keeps every wheel down (before D-111's addition it sat
/// on its stops and did not lean at all).
#[test]
fn keyboard_turns_keep_the_bus_on_its_wheels() {
    let runs = [
        ("D held at 30 km/h", turn("bus", 30.0, 1.0, 6.0)),
        ("D held at 40 km/h", turn("bus", 40.0, 1.0, 6.0)),
        (
            "a lane change at 50 km/h",
            lane_change("bus", 50.0, 1.0, 0.5).0,
        ),
    ];
    for (what, r) in &runs {
        println!("KEYS bus, {what}: {}", show(r));
    }
    for (what, r) in &runs {
        assert!(r.rolled.is_none() && r.lift.is_none(), "{what}: {r:?}");
        assert!(r.lean > 1.0 && r.lean < 10.0, "{what}: {r:?}");
    }
}

/// Driven at a kerb at 50 km/h at 15°: before D-111's addition it went over; now it rides up
/// onto it.
#[test]
fn a_kerb_at_50_does_not_roll_the_bus() {
    let (most, rolled, off) = kerb_strike("bus", 50.0, 15.0, false);
    println!(
        "KERB bus driven at it at 50 km/h at 15°: tilted {most:.1}° at most, a wheel off {off:.2} s at most, rolled {rolled}"
    );
    assert!(!rolled && most < 15.0);
}

/// A measure (D-111's 2026-11-15 addition): the keyboard's turns the other way, A held 6 s at 20,
/// 30 and 40 km/h on the floor (`BUSROLL_MODELS`, the bus unless set), as the corner north of the
/// lot is taken with A; each run started 0, 1 and 2 mm aside (`BUSROLL_LEFT_NUDGES`).
#[test]
#[ignore = "a measure: cargo test -p play --release busroll_left -- --ignored --nocapture"]
fn busroll_left() {
    let models: Vec<String> = std::env::var("BUSROLL_MODELS")
        .unwrap_or("bus".into())
        .split(',')
        .map(String::from)
        .collect();
    for m in models {
        for kmh in [20.0f32, 30.0, 40.0] {
            println!(
                "LEFT {m}, A held 6 s at {kmh} km/h: {}",
                show(&turn(&m, kmh, -1.0, 6.0))
            );
        }
    }
}

/// A probe (D-111's 2026-11-15 addition): each vehicle the town makes, its weight (the chassis and
/// every panel on it) and the share of it each of its wheels carries as the tyres' press on flesh
/// reckons it (`roadkill`'s `share`, kN), heaviest first: which a body under its tyre flattens at
/// `roadkill::FLATTEN`.
#[test]
#[ignore = "a probe: cargo test -p play --release tyre_shares_probe -- --ignored --nocapture"]
fn tyre_shares_probe() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    let mut rows: Vec<(f32, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for v in &g.vehs {
        if !seen.insert(v.model) {
            continue;
        }
        let n = v.file.wheel_count().max(1);
        let m = g.struck_mass_for_test(v.built.chassis);
        let share = m * 9.81 / n as f32 / 1000.0;
        rows.push((
            share,
            format!(
                "{}: {m:.0} kg on {n} wheels, {share:.1} kN a wheel",
                v.model
            ),
        ));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, r) in rows {
        println!("SHARE {r}");
    }
}
