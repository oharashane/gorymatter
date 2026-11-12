//! Fishtailing at speed (D-60; the owner, 2026-11-03: "it seems like driving cars, at least the
//! jeep 4, maybe others, seem to fish tail a lot when getting fast"). Every drivable car on a
//! pad of its own, driven through player 0's keys as the page sends them (W 1 or 0, A and D -1,
//! 0 or +1, a paddle up at 90% of the redline), so the steering's ramp and fade (D-22) and the
//! game's tune are in it: straight, taps, lane changes and a held turn at 60, 100 and near the
//! top, and lifting off or braking in a turn.

use super::*;

/// One car on the pad, and what is read of it each tick.
pub(super) struct Rig {
    pub g: Game,
    pub beam: Option<usize>,
    pub slot: usize,
    redline: f32,
    top_gear: i32,
    electric: bool,
    wait: u32,
    last: f32,
    pub t: f32,
    /// Shift up by the engine's revs, as a player reads them on the dash, not by what the gear
    /// makes of the speed (D-110's addition: a tyre that slips more turns the engine past the
    /// road's revs, and the road's never reached 90% of the redline).
    pub by_revs: bool,
}

/// A tick of it: its speed (km/h along its nose), its yaw rate (deg/s, positive to the
/// left), its body slip (deg: the travel's angle from the nose, positive to the left), its
/// heading (rad), gear and place.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Tick {
    pub t: f32,
    pub s: f32,
    pub f: f32,
    pub kmh: f32,
    pub yaw: f32,
    pub beta: f32,
    pub heading: f32,
    pub gear: i32,
    pub at: Vec3,
}

/// The pad: 3 km square, the town's ground friction (0.9), well away from the town.
const PAD: Vec3 = Vec3::new(4000.0, 0.0, 0.0);

impl Rig {
    pub fn new(model: &'static str) -> Rig {
        Rig::with_file(model, |_| {})
    }

    /// `new`, its file (a Jolt car's, as the game tunes it) changed by `edit` before it is made.
    pub fn with_file(model: &'static str, edit: impl FnOnce(&mut VehicleFile)) -> Rig {
        Rig::with_settings(model, &[], edit)
    }

    /// `with_file`, the world's `settings` set before it is made (D-110's addition: the shared
    /// grip, which a car takes as it is made). The 18-wheeler is made with its trailer, coupled,
    /// as the game has it.
    pub fn with_settings(
        model: &'static str,
        settings: &[(crate::settings::K, f32)],
        edit: impl FnOnce(&mut VehicleFile),
    ) -> Rig {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        // (the cyber truck's battery the largest the setting allows: these measure handling,
        // D-74)
        g.settings_cmd(Some(crate::settings::Change::Set(vec![(
            crate::settings::K::Battery,
            50.0,
        )])));
        // (and the roadster's, D-145)
        g.settings
            .set_for_test(crate::settings::K::RoadsterBattery, 50.0);
        for &(k, v) in settings {
            g.settings.set_for_test(k, v);
        }
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(1500.0, 1.0, 1500.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(PAD.x, -1.0, PAD.z))
                    .friction(0.9),
            )
            .unwrap();
        let start = PAD + Vec3::new(0.0, 0.0, -1450.0);
        // (a test's game makes a cybercab only when asked, D-148: made at its rank at the first
        // step and let go, so the player drives it)
        g.cabs.on = model == crate::cab::MODEL;
        // (the muscle car and the track car are made at the first step, D-110)
        if !g.vehs.iter().any(|v| v.model == model) && !g.beams.iter().any(|b| b.model == model) {
            g.step();
        }
        g.cabs.cabs.clear();
        let beam = g.beams.iter().position(|b| b.model == model);
        let mut slot = 0;
        if let Some(c) = beam {
            g.reset_beam(c, start, 0.0);
        } else if model == "semi" {
            let t = g.vehs.iter().position(|v| v.model == "semi").expect("one");
            let r = g
                .vehs
                .iter()
                .position(|v| v.model == "trailer")
                .expect("a trailer");
            g.despawn_vehicle(r);
            g.despawn_vehicle(t);
            g.respawn_rig_at(t, r, start, 0.0);
            slot = t;
        } else if model == crate::limo::FRONT {
            // (the stretch limo with its back half welded on, D-155)
            let (f, r) = g.limo_slots().expect("the limo");
            g.despawn_vehicle(r);
            g.despawn_vehicle(f);
            g.limo_into(f, r, start, 0.0).expect("a limo");
            slot = f;
        } else {
            slot = g.vehs.iter().position(|v| v.model == model).expect("one");
            let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            edit(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(model, file, group, start, 0.0, false, None)
                .unwrap();
        }
        for _ in 0..30 {
            g.step();
        }
        if let Some(c) = beam {
            g.enter_beam_running(0, c);
        } else {
            let slot0 = g.vehs.iter().position(|v| v.model == model).expect("one");
            g.enter_running(0, slot0).expect("in it");
            slot = match g.players[0].mode {
                Mode::Drive { veh } => veh,
                _ => panic!("not driving"),
            };
        }
        for _ in 0..30 {
            g.step();
        }
        let (redline, top_gear, electric) = match beam {
            Some(c) => (
                g.beams[c].body.drive.redline,
                g.beams[c].body.drive.ratios.len() as i32,
                false,
            ),
            None => {
                let f = &g.vehs[slot].file;
                (
                    f.engine.rpm[1],
                    f.gearbox.ratios.len() as i32,
                    f.engine.electric,
                )
            }
        };
        let mut rig = Rig {
            g,
            beam,
            slot,
            redline,
            top_gear,
            electric,
            wait: 0,
            last: 0.0,
            t: 0.0,
            by_revs: false,
        };
        rig.last = rig.pose().1;
        rig
    }

    /// Its frame's place, heading (rad) and velocity.
    pub fn pose(&self) -> (Vec3, f32, Vec3) {
        let (p, r, v) = match self.beam {
            Some(c) => {
                let b = &self.g.beams[c].body;
                let (p, r) = b.frame();
                (p, r, b.velocity())
            }
            None => {
                let c = self.g.vehs[self.slot].built.chassis;
                let (p, r) = pose(&self.g.world, c).expect("a chassis");
                let v = self
                    .g
                    .world
                    .body(c)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                (p, r, v)
            }
        };
        let nose = r * Vec3::Z;
        (p, nose.x.atan2(nose.z), v.with_y(0.0) + Vec3::Y * v.y)
    }

    /// The beam car it drives, if it is one.
    pub fn beam_index(&self) -> Option<usize> {
        self.beam
    }

    pub fn gear(&self) -> i32 {
        match self.beam {
            Some(c) => self.g.beams[c].body.gear,
            None => self.g.vehs[self.slot].gear,
        }
    }

    /// What the gear makes of its speed, rpm.
    fn road(&self, kmh: f32) -> f32 {
        match self.beam {
            Some(c) => self.g.beams[c].body.road_rpm(self.gear()),
            None => {
                let f = &self.g.vehs[self.slot].file;
                let ratio = match self.gear() {
                    n if n > 0 => f.gearbox.ratios[(n - 1) as usize],
                    _ => 0.0,
                };
                kmh / 3.6 / f.wheels.radius * ratio * f.gearbox.final_ratio * 60.0
                    / std::f32::consts::TAU
            }
        }
    }

    /// One tick with W (`f`, 1 or 0, or -1 for S) and the steering keys (`s`), the paddle up
    /// at 90% of the redline as a player shifts.
    pub fn step(&mut self, f: f32, s: f32) -> Tick {
        self.g.players[0].input.f = f;
        self.g.players[0].input.s = s;
        let kmh0 = self.forward() * 3.6;
        self.wait = self.wait.saturating_sub(1);
        if !self.electric
            && self.wait == 0
            && self.gear() > 0
            && self.gear() < self.top_gear
            && (if self.by_revs {
                // (and the gear's road revs past 0.6 of it: not up a gear at a crawl, wheels
                // spinning)
                self.engine_rpm().min(self.road(kmh0) * 1.5)
            } else {
                self.road(kmh0)
            }) > 0.9 * self.redline
        {
            // (off the gas for the shift, D-85)
            self.g.players[0].input.f = f.min(0.0);
            self.g.players[0].input.ups += 1;
            self.wait = 30;
        }
        self.g.step();
        self.t += DT;
        let (at, heading, vel) = self.pose();
        let mut d = heading - self.last;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        self.last = heading;
        let flat = vel.with_y(0.0);
        let beta = if flat.length() > 1.0 {
            let mut b = flat.x.atan2(flat.z) - heading;
            while b > std::f32::consts::PI {
                b -= std::f32::consts::TAU;
            }
            while b < -std::f32::consts::PI {
                b += std::f32::consts::TAU;
            }
            b.to_degrees()
        } else {
            0.0
        };
        // (a beam car's yaw rate is its points' about their middle, mass-weighted: its frame's
        // four points shiver)
        let yaw = match self.beam {
            Some(c) => {
                let b = &self.g.beams[c].body;
                let m: f32 = b.nodes.iter().map(|n| n.m).sum();
                let com = b.nodes.iter().map(|n| n.x * n.m).sum::<Vec3>() / m;
                let vc = b.nodes.iter().map(|n| n.v * n.m).sum::<Vec3>() / m;
                let (mut l, mut i) = (0.0f32, 0.0f32);
                for n in &b.nodes {
                    let (r, v) = (n.x - com, n.v - vc);
                    l += n.m * (r.z * v.x - r.x * v.z);
                    i += n.m * (r.x * r.x + r.z * r.z);
                }
                l / i
            }
            None => d / DT,
        };
        Tick {
            t: self.t,
            s,
            f,
            kmh: self.forward() * 3.6,
            yaw: yaw.to_degrees(),
            beta,
            heading,
            gear: self.gear(),
            at,
        }
    }

    /// Its engine's revs (a Jolt car's; a beam car's what its gear makes of its wheels).
    pub fn engine_rpm(&self) -> f32 {
        match self.beam {
            Some(c) => self.g.beams[c].body.rpm,
            None => match self.g.vehs[self.slot].built.vehicle {
                Ride::Car(id) => self.g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Bike(id) => self.g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Tracked(id) => self.g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
            },
        }
    }

    pub fn forward(&self) -> f32 {
        let (_, h, v) = self.pose();
        v.dot(Vec3::new(h.sin(), 0.0, h.cos()))
    }

    /// W held from where it is until `kmh`, or `secs` have gone; the most it reached.
    pub fn up_to(&mut self, kmh: f32, secs: f32) -> f32 {
        let mut most = 0.0f32;
        for _ in 0..(secs / DT) as u32 {
            let t = self.step(1.0, 0.0);
            most = most.max(t.kmh);
            if t.kmh >= kmh {
                break;
            }
        }
        most
    }

    /// The driven wheels' and the steered wheels' state, for reading what each axle does: for
    /// each wheel, its lateral slip angle (deg), its load (N), its longitudinal slip.
    pub fn wheels(&self) -> Vec<(f32, f32, f32)> {
        match self.beam {
            Some(c) => {
                let b = &self.g.beams[c].body;
                (0..b.wheels.len())
                    .map(|i| {
                        let (_, _, fwd) = b.wheel_axes(i);
                        let w = &b.wheels[i];
                        let v = (b.nodes[w.inner as usize].v + b.nodes[w.outer as usize].v) * 0.5;
                        let lat = v.dot(Vec3::Y.cross(fwd).normalize_or_zero());
                        let lon = v.dot(fwd);
                        (lat.atan2(lon.abs()).to_degrees(), w.load, w.slip)
                    })
                    .collect()
            }
            None => {
                let v = &self.g.vehs[self.slot];
                let f = &v.file;
                let Ok(b) = self.g.world.body(v.built.chassis) else {
                    return vec![];
                };
                let (p, r) = (Vec3::from(b.position()), Quat::from(b.rotation()));
                let com = p + r * Vec3::from(f.chassis.centre_of_mass);
                let (lin, ang) = (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                );
                let states = match v.built.vehicle {
                    Ride::Car(id) => self.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
                    Ride::Bike(id) => self.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
                    Ride::Tracked(id) => self.g.world.vehicle(id).map_or(vec![], |c| c.wheels()),
                };
                states
                    .iter()
                    .enumerate()
                    .map(|(i, w)| {
                        let Some(c) = w.contact else {
                            return (0.0, 0.0, 0.0);
                        };
                        let at = Vec3::from(c.position);
                        let rel = lin + ang.cross(at - com) - Vec3::from(c.point_velocity);
                        let (lon, lat) = (
                            rel.dot(Vec3::from(c.longitudinal)),
                            rel.dot(Vec3::from(c.lateral)),
                        );
                        let radius = f.wheels.radius;
                        let _ = i;
                        (
                            lat.atan2(lon.abs()).to_degrees(),
                            w.suspension_lambda / DT,
                            (w.angular_velocity * radius - lon) / lon.abs().max(0.1),
                        )
                    })
                    .collect()
            }
        }
    }
}

/// A manoeuvre: the keys over time from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Move {
    /// nothing pressed (W held), 5 s
    Straight,
    /// D for this many seconds, then nothing
    Tap(f32),
    /// D for this many seconds, A as long, then nothing
    Lane(f32),
    /// D held 3 s, then let go
    Held,
    /// as `Tap`, with W let go the whole time
    Coast(f32),
    /// D held, and at 1.5 s W let go (still turning)
    Lift,
    /// D held, and at 1.5 s S held (still turning)
    Brake,
}

impl Move {
    /// The keys at `t` s into it: (W/S, A/D); and when the steering ends.
    pub fn keys(self, t: f32) -> (f32, f32) {
        match self {
            Move::Straight => (1.0, 0.0),
            Move::Tap(d) => (1.0, if t < d { 1.0 } else { 0.0 }),
            Move::Coast(d) => (0.0, if t < d { 1.0 } else { 0.0 }),
            Move::Lane(d) => (
                1.0,
                if t < d {
                    1.0
                } else if t < 2.0 * d {
                    -1.0
                } else {
                    0.0
                },
            ),
            Move::Held => (1.0, if t < 3.0 { 1.0 } else { 0.0 }),
            Move::Lift => (if t < 1.5 { 1.0 } else { 0.0 }, 1.0),
            Move::Brake => (if t < 1.5 { 1.0 } else { -1.0 }, 1.0),
        }
    }

    /// When its steering lets go (s into it).
    pub fn release(self) -> f32 {
        match self {
            Move::Straight => 0.0,
            Move::Tap(d) | Move::Coast(d) => d,
            Move::Lane(d) => 2.0 * d,
            Move::Held => 3.0,
            Move::Lift | Move::Brake => 1.5,
        }
    }

    pub fn length(self) -> f32 {
        match self {
            Move::Lift | Move::Brake => 3.5,
            _ => self.release() + 5.0,
        }
    }

    pub fn name(self) -> String {
        match self {
            Move::Straight => "straight".into(),
            Move::Tap(d) => format!("tap {d:.2} s"),
            Move::Coast(d) => format!("coasting tap {d:.2} s"),
            Move::Lane(d) => format!("lane change {d:.2}+{d:.2} s"),
            Move::Held => "held 3 s".into(),
            Move::Lift => "lift mid-turn".into(),
            Move::Brake => "brake mid-turn".into(),
        }
    }
}

/// What a manoeuvre did: the most yaw rate (deg/s) and body slip (deg); after the keys let go,
/// the yaw rate's swings (local peaks past `SWING` deg/s, counted each time it changes side),
/// the most yaw rate on the other side of the steer's own as a share of the most (a held turn:
/// the most over the last half second of the hold), and seconds until the yaw rate stays under
/// `SWING` and the slip under `SETTLED` deg; whether it spun (slip past `SPUN` deg).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Verdict {
    pub kmh: f32,
    pub peak_yaw: f32,
    pub peak_beta: f32,
    pub over: f32,
    pub swings: u32,
    pub settle: f32,
    pub spun: bool,
    /// (lift and brake) the most slip before the change and after it
    pub beta_before: f32,
    pub beta_after: f32,
    pub kmh_end: f32,
}

pub(super) const SWING: f32 = 2.0;
pub(super) const SETTLED: f32 = 1.0;
pub(super) const SPUN: f32 = 45.0;
pub(super) const SLIP_FROM: f32 = 20.0;

pub(super) fn judge(m: Move, ticks: &[Tick]) -> Verdict {
    let rel = m.release();
    let mut v = Verdict {
        kmh: ticks.first().map_or(0.0, |t| t.kmh),
        kmh_end: ticks.last().map_or(0.0, |t| t.kmh),
        ..Default::default()
    };
    let t0 = ticks.first().map_or(0.0, |t| t.t - DT);
    // (the body slip counts above `SLIP_FROM` km/h: a car braked to a stop in a turn is still
    // turning as it stops, and its travel's angle there means nothing)
    for t in ticks {
        v.peak_yaw = v.peak_yaw.max(t.yaw.abs());
        if t.kmh > SLIP_FROM {
            v.peak_beta = v.peak_beta.max(t.beta.abs());
        }
    }
    v.spun = v.peak_beta > SPUN;
    // (smoothed over 3 ticks: a beam car's frame shivers)
    let yaw: Vec<(f32, f32, f32)> = (0..ticks.len())
        .map(|i| {
            let lo = i.saturating_sub(1);
            let hi = (i + 1).min(ticks.len() - 1);
            let y = ticks[lo..=hi].iter().map(|t| t.yaw).sum::<f32>() / (hi - lo + 1) as f32;
            (ticks[i].t - t0, y, ticks[i].beta)
        })
        .collect();
    // the steer's own side: the sign of the yaw rate at its most while steering (D, right: a
    // negative yaw rate)
    let own = -1.0f32;
    match m {
        Move::Held => {
            let hold: Vec<f32> = yaw
                .iter()
                .filter(|(t, _, _)| *t <= rel)
                .map(|y| y.1)
                .collect();
            let peak = hold.iter().map(|y| y * own).fold(0.0f32, f32::max);
            let n = (0.5 / DT) as usize;
            let steady = hold.iter().rev().take(n).map(|y| y * own).sum::<f32>() / n as f32;
            v.over = if steady > 1.0 {
                peak / steady - 1.0
            } else {
                f32::NAN
            };
        }
        Move::Lift | Move::Brake => {
            v.beta_before = yaw
                .iter()
                .filter(|(t, _, _)| *t <= rel)
                .map(|y| y.2.abs())
                .fold(0.0, f32::max);
            v.beta_after = yaw
                .iter()
                .zip(ticks)
                .filter(|((t, _, _), k)| *t > rel && k.kmh > SLIP_FROM)
                .map(|(y, _)| y.2.abs())
                .fold(0.0, f32::max);
        }
        _ => {
            // past straight after letting go: the yaw rate on the other side of the last key's
            // (a tap's D, a lane change's A), as a share of the most
            let last = if matches!(m, Move::Lane(_)) {
                -own
            } else {
                own
            };
            let peak = yaw.iter().map(|y| y.1.abs()).fold(0.0f32, f32::max);
            let other = yaw
                .iter()
                .filter(|(t, _, _)| *t > rel)
                .map(|y| -y.1 * last)
                .fold(0.0f32, f32::max);
            v.over = if peak > SWING { other / peak } else { 0.0 };
        }
    }
    if !matches!(m, Move::Lift | Move::Brake) {
        // swings after letting go: the local extremes past SWING, counted as they change side
        let after: Vec<(f32, f32, f32)> = yaw.iter().copied().filter(|y| y.0 > rel).collect();
        let mut side = 0.0f32;
        let mut swings = 0;
        for w in after.windows(3) {
            let (a, b, c) = (w[0].1, w[1].1, w[2].1);
            let extreme = (b >= a && b >= c) || (b <= a && b <= c);
            if extreme && b.abs() > SWING {
                let s = b.signum();
                if side != 0.0 && s != side {
                    swings += 1;
                }
                side = s;
            }
        }
        v.swings = swings;
        let last = after
            .iter()
            .filter(|y| y.1.abs() > SWING || y.2.abs() > SETTLED)
            .map(|y| y.0)
            .fold(rel, f32::max);
        v.settle = last - rel;
        if after
            .last()
            .is_some_and(|y| y.1.abs() > SWING || y.2.abs() > SETTLED)
        {
            v.settle = f32::INFINITY;
        }
    }
    v
}

/// The models measured, and whether each is a beam car.
pub(super) const CARS: [&str; 7] = [
    "sedan",
    "police",
    "motorbike",
    "jeep",
    "jeep4",
    "dually",
    "cyber",
];

/// Its top: W held 60 s from a standstill, a paddle up at 90% of the redline.
pub(super) fn top_of(model: &'static str) -> f32 {
    let mut r = Rig::new(model);
    r.up_to(400.0, 60.0)
}

/// Runs `m` on a fresh `model` brought up to `kmh` with W held.
pub(super) fn run(model: &'static str, kmh: f32, m: Move) -> (Verdict, Vec<Tick>) {
    let mut r = Rig::new(model);
    r.up_to(kmh, 90.0);
    r.t = 0.0;
    let mut ticks = Vec::new();
    for i in 0..(m.length() / DT).round() as u32 {
        let (f, s) = m.keys(i as f32 * DT);
        ticks.push(r.step(f, s));
    }
    (judge(m, &ticks), ticks)
}

pub(super) fn fmt_v(m: Move, v: &Verdict) -> String {
    let settle = if v.settle.is_finite() {
        format!("{:.2}", v.settle)
    } else {
        ">5".into()
    };
    match m {
        Move::Lift | Move::Brake => format!(
            "{:>22} | from {:5.1} km/h to {:5.1} | yaw {:5.1} deg/s | slip {:5.1} deg before, {:5.1} after{}",
            m.name(),
            v.kmh,
            v.kmh_end,
            v.peak_yaw,
            v.beta_before,
            v.beta_after,
            if v.spun { " | SPUN" } else { "" }
        ),
        _ => format!(
            "{:>22} | {:5.1} km/h | yaw {:5.1} deg/s | slip {:5.1} deg | over {:5.0}% | swings {} | settles {} s{}",
            m.name(),
            v.kmh,
            v.peak_yaw,
            v.peak_beta,
            v.over * 100.0,
            v.swings,
            settle,
            if v.spun { " | SPUN" } else { "" }
        ),
    }
}

pub(super) const MOVES: [Move; 8] = [
    Move::Straight,
    Move::Tap(0.1),
    Move::Tap(0.25),
    Move::Lane(0.25),
    Move::Lane(0.5),
    Move::Held,
    Move::Lift,
    Move::Brake,
];

/// The whole table for one car (a diagnostic: `cargo test -p play --release fishtail_table --
/// --ignored --nocapture`).
fn table(model: &'static str) {
    let top = top_of(model);
    let near = ((top * 0.9) / 5.0).round() * 5.0;
    let mut speeds = vec![60.0, 100.0];
    if near > 105.0 {
        speeds.push(near);
    }
    speeds.retain(|&s| s < top - 2.0);
    let mut out = format!("FISHTAIL {model}: top {top:.1} km/h\n");
    for &kmh in &speeds {
        for m in MOVES {
            let (v, _) = run(model, kmh, m);
            out += &format!("FISHTAIL {model} @{kmh:.0}: {}\n", fmt_v(m, &v));
        }
    }
    print!("{out}");
}

#[test]
#[ignore]
fn fishtail_table_sedan() {
    table("sedan");
}
#[test]
#[ignore]
fn fishtail_table_police() {
    table("police");
}
#[test]
#[ignore]
fn fishtail_table_motorbike() {
    table("motorbike");
}
#[test]
#[ignore]
fn fishtail_table_jeep() {
    table("jeep");
}
#[test]
#[ignore]
fn fishtail_table_jeep4() {
    table("jeep4");
}
#[test]
#[ignore]
fn fishtail_table_jeep3() {
    table("jeep3");
}
#[test]
#[ignore]
fn fishtail_table_dually() {
    table("dually");
}
#[test]
#[ignore]
fn fishtail_table_cyber() {
    table("cyber");
}

/// A trace of one run, a line every few ticks (`FISHTAIL_MODEL`, `FISHTAIL_KMH`,
/// `FISHTAIL_MOVE` = straight, tap, tap25, lane, lane5, held, lift, brake).
#[test]
#[ignore]
fn fishtail_trace() {
    let model = model_from_env();
    let kmh: f32 = std::env::var("FISHTAIL_KMH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(100.0);
    let m = match std::env::var("FISHTAIL_MOVE").as_deref() {
        Ok("straight") => Move::Straight,
        Ok("tap") => Move::Tap(0.1),
        Ok("tap25") => Move::Tap(0.25),
        Ok("coast25") => Move::Coast(0.25),
        Ok("lane5") => Move::Lane(0.5),
        Ok("held") => Move::Held,
        Ok("lift") => Move::Lift,
        Ok("brake") => Move::Brake,
        _ => Move::Lane(0.25),
    };
    let mut r = Rig::new(model);
    r.up_to(kmh, 90.0);
    r.t = 0.0;
    let mut ticks = Vec::new();
    for i in 0..(m.length() / DT).round() as u32 {
        let (f, s) = m.keys(i as f32 * DT);
        let t = r.step(f, s);
        if i % 3 == 0 {
            // a beam car's axles: each one's turn against the frame (deg, positive left) and
            // how far it stands aside (mm), from its outer hubs; and the frame's roll (deg)
            let axles = r.beam.map_or(String::new(), |c| {
                let b = &r.g.beams[c].body;
                let pts = b.local_points();
                let mut out = String::new();
                for a in ["f", "r"] {
                    let (l, rr) = (
                        pts[b.names[&format!("ho{a}l")] as usize],
                        pts[b.names[&format!("ho{a}r")] as usize],
                    );
                    let d = l - rr;
                    let (l0, r0) = (
                        b.shape[b.names[&format!("ho{a}l")] as usize],
                        b.shape[b.names[&format!("ho{a}r")] as usize],
                    );
                    let aside = ((l + rr) - (l0 + r0)).x * 0.5 * 1000.0;
                    out += &format!(" {a}{:+.2}/{aside:+.0}", (-d.z).atan2(d.x).to_degrees());
                }
                let (_, rot) = b.frame();
                let roll = (rot * Vec3::X).y.asin().to_degrees();
                out + &format!(" roll {roll:+.1}")
            });
            let w: Vec<String> = r
                .wheels()
                .iter()
                .map(|(a, l, sl)| format!("{a:+5.1}/{:4.0}/{sl:+.2}", l))
                .collect();
            println!(
                "TRACE t {:5.2} s {:+.0} f {:+.0} kmh {:5.1} g{} yaw {:+6.1} beta {:+6.1} |{axles} | {}",
                t.t,
                t.s,
                t.f,
                t.kmh,
                t.gear,
                t.yaw,
                t.beta,
                w.join(" ")
            );
        }
        ticks.push(t);
    }
    println!("{}", fmt_v(m, &judge(m, &ticks)));
}

/// The beam car's wheels' toe (deg, each wheel's rolling direction against the frame's nose
/// in the ground plane, positive toward the car's left) and slip angle, as it gathers speed
/// in a straight line with W held.
#[test]
#[ignore]
fn fishtail_toe() {
    let model = model_from_env();
    let mut r = Rig::new(model);
    let c = r.beam.expect("a beam car");
    let toe = |r: &Rig| -> Vec<f32> {
        let b = &r.g.beams[c].body;
        let (_, rot) = b.frame();
        let nose = rot * Vec3::Z;
        (0..b.wheels.len())
            .map(|i| {
                let (_, _, fwd) = b.wheel_axes(i);
                let (a, n) = (fwd.with_y(0.0), nose.with_y(0.0));
                (n.cross(a).y).atan2(n.dot(a)).to_degrees()
            })
            .collect()
    };
    println!("TOE standing: {:?}", toe(&r));
    let mut next = 10.0;
    for _ in 0..(60.0 / DT) as u32 {
        let t = r.step(1.0, 0.0);
        if t.kmh >= next {
            let slips: Vec<String> = r.wheels().iter().map(|w| format!("{:+.1}", w.0)).collect();
            let toes: Vec<String> = toe(&r).iter().map(|x| format!("{x:+.2}")).collect();
            println!(
                "TOE {:5.1} km/h g{}: toe {} | slip {} | steered {:+.3} rad",
                t.kmh,
                t.gear,
                toes.join(" "),
                slips.join(" "),
                r.g.beams[c].body.steered
            );
            next += 10.0;
        }
    }
}

/// Where the beam car's hub points stand against where they were built, in its frame (mm).
#[test]
#[ignore]
fn fishtail_hubs() {
    let model = model_from_env();
    let r = Rig::new(model);
    let c = r.beam.expect("a beam car");
    let b = &r.g.beams[c].body;
    let now = b.local_points();
    for name in [
        "hofl", "hifl", "hofr", "hifr", "horl", "hirl", "horr", "hirr", "daf", "dbf", "dar", "dbr",
    ] {
        let i = b.names[name] as usize;
        let d = (now[i] - b.shape[i]) * 1000.0;
        println!(
            "HUB {name}: built {:+.3} {:+.3} {:+.3}, moved {:+.1} {:+.1} {:+.1} mm",
            b.shape[i].x, b.shape[i].y, b.shape[i].z, d.x, d.y, d.z
        );
    }
    println!("HUB bent {:.4}", b.bent());
    for bm in &b.beams {
        let na: Vec<&String> = b
            .names
            .iter()
            .filter(|(_, v)| **v == bm.a)
            .map(|(k, _)| k)
            .collect();
        let nb: Vec<&String> = b
            .names
            .iter()
            .filter(|(_, v)| **v == bm.b)
            .map(|(k, _)| k)
            .collect();
        let (Some(na), Some(nb)) = (na.first(), nb.first()) else {
            continue;
        };
        if !(na.starts_with("daf") || nb.starts_with("daf")) {
            continue;
        }
        let len = b.nodes[bm.a as usize].x.distance(b.nodes[bm.b as usize].x);
        println!(
            "HUB beam {na}-{nb}: rest0 {:.4} rest {:.4} len {:.4} k {:.2e} broken {}",
            bm.rest0, bm.rest, len, bm.k, bm.broken
        );
    }
    let soft: Vec<String> = b
        .beams
        .iter()
        .filter(|bm| {
            let names: Vec<&String> = b
                .names
                .iter()
                .filter(|(_, v)| **v == bm.a || **v == bm.b)
                .map(|(k, _)| k)
                .collect();
            names
                .iter()
                .any(|n| n.starts_with("db") || n.starts_with("da"))
        })
        .map(|bm| format!("{:.2e}", bm.k))
        .collect();
    println!("HUB beams at the axles' middles, k: {}", soft.join(" "));
}

/// A shorter table for comparing fixes on one car (`FISHTAIL_MODEL`): 60, 100 and 145 km/h
/// (or `FISHTAIL_SPEEDS`), the 0.25 s tap, the 0.5 s lane change, the held turn, lifting off and
/// braking in the turn.
#[test]
#[ignore]
fn fishtail_short() {
    let model = model_from_env();
    let speeds: Vec<f32> = std::env::var("FISHTAIL_SPEEDS")
        .ok()
        .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or(vec![60.0, 100.0, 145.0]);
    let tag = std::env::var("FISHTAIL_TAG").unwrap_or_default();
    let moves = [
        Move::Tap(0.1),
        Move::Tap(0.25),
        Move::Lane(0.5),
        Move::Held,
        Move::Lift,
        Move::Brake,
    ];
    let mut out = String::new();
    for &kmh in &speeds {
        for m in moves {
            let (v, _) = run(model, kmh, m);
            out += &format!("SHORT {tag} {model} @{kmh:.0}: {}\n", fmt_v(m, &v));
        }
    }
    print!("{out}");
}

/// The gas that holds `kmh` (a measurement's cruise: the page sends W whole or nothing), S once
/// well over it.
fn cruise(kmh_now: f32, kmh: f32) -> f32 {
    let under = (kmh - kmh_now) / 3.6;
    if under < -1.0 {
        (under * 0.3).max(-1.0)
    } else {
        (under * 0.5).clamp(0.0, 1.0)
    }
}

/// Low speed (D-60: the fix must not dull it): the turning radius at full lock (D held at
/// 10 km/h, held there, its radius from the speed over the yaw rate, the last 2 of 5 s), and a
/// slalom at 30 km/h (D and A in turn, 0.6 s each, five times, held at 30): the path's swing
/// across (m, peak to peak), the most yaw rate and body slip, and the heading it ends on.
pub(super) fn low_speed(model: &'static str) -> String {
    let mut r = Rig::new(model);
    for _ in 0..(10.0 / DT) as u32 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, 10.0), 0.0);
    }
    let (mut sum_r, mut n) = (0.0f32, 0);
    let mut kmh = 0.0;
    for i in 0..(5.0 / DT) as u32 {
        let k = r.forward() * 3.6;
        let t = r.step(cruise(k, 10.0), 1.0);
        if i as f32 * DT > 3.0 {
            sum_r += (t.kmh / 3.6) / t.yaw.to_radians().abs().max(1e-3);
            n += 1;
            kmh = t.kmh;
        }
    }
    let radius = sum_r / n.max(1) as f32;
    let mut r = Rig::new(model);
    for _ in 0..(20.0 / DT) as u32 {
        let k = r.forward() * 3.6;
        let t = r.step(cruise(k, 30.0), 0.0);
        if t.kmh > 29.5 && r.t > 4.0 {
            break;
        }
    }
    let (p0, h0, _) = r.pose();
    let side = Vec3::new(h0.cos(), 0.0, -h0.sin());
    let (mut lo, mut hi, mut yaw, mut beta) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut last = Tick::default();
    for i in 0..(7.0 / DT) as u32 {
        let t_in = i as f32 * DT;
        let s = if t_in < 6.0 {
            if ((t_in / 0.6) as u32).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            }
        } else {
            0.0
        };
        let k = r.forward() * 3.6;
        let t = r.step(cruise(k, 30.0), s);
        let across = (t.at - p0).dot(side);
        if t_in > 1.2 {
            lo = lo.min(across);
            hi = hi.max(across);
        }
        yaw = yaw.max(t.yaw.abs());
        beta = beta.max(t.beta.abs());
        last = t;
    }
    let mut turned = (last.heading - h0).to_degrees();
    while turned > 180.0 {
        turned -= 360.0;
    }
    while turned < -180.0 {
        turned += 360.0;
    }
    format!(
        "LOW {model}: turning radius at full lock {radius:.2} m (at {kmh:.1} km/h); slalom at 30 km/h: swing {:.2} m, yaw {yaw:.1} deg/s, slip {beta:.1} deg, ends {turned:+.1} deg off",
        hi - lo
    )
}

#[test]
#[ignore]
fn fishtail_low() {
    let model = model_from_env();
    println!("{}", low_speed(model));
}

/// Where it starts: the 0.25 s tap and the 0.5 s lane change at each 10 km/h from 30 to
/// `FISHTAIL_TOP` (140), on `FISHTAIL_MODEL`.
#[test]
#[ignore]
fn fishtail_sweep() {
    let model = model_from_env();
    let top: f32 = std::env::var("FISHTAIL_TOP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(140.0);
    let tag = std::env::var("FISHTAIL_TAG").unwrap_or_default();
    let mut out = String::new();
    let mut kmh = 30.0;
    while kmh <= top {
        for m in [Move::Tap(0.25), Move::Lane(0.5)] {
            let (v, _) = run(model, kmh, m);
            out += &format!("SWEEP {tag} {model} @{kmh:.0}: {}\n", fmt_v(m, &v));
        }
        kmh += 10.0;
    }
    print!("{out}");
}

/// Each car's mass, its centre of mass along it (m ahead of the axles' middle) and height, and
/// its yaw inertia (kg·m²; a Jolt car's chassis and welded panels as boxes, a beam car's
/// points), and the load on each axle standing.
#[test]
#[ignore]
fn fishtail_inertia() {
    for model in CARS.into_iter().chain(["jeep3"]) {
        if model == "motorbike" {
            continue;
        }
        let r = Rig::new(model);
        if let Some(c) = r.beam {
            let b = &r.g.beams[c].body;
            let pts = b.local_points();
            let m: f32 = b.nodes.iter().map(|n| n.m).sum();
            let com = b
                .nodes
                .iter()
                .zip(&pts)
                .map(|(n, p)| *p * n.m)
                .sum::<Vec3>()
                / m;
            let iz: f32 = b
                .nodes
                .iter()
                .zip(&pts)
                .map(|(n, p)| n.m * ((p.x - com.x).powi(2) + (p.z - com.z).powi(2)))
                .sum();
            let loads: Vec<String> = b.wheels.iter().map(|w| format!("{:.0}", w.load)).collect();
            println!(
                "INERTIA {model}: {m:.0} kg, centre of mass at z {:+.3} y {:.3} (frame), yaw inertia {iz:.0} kg m2 ({:.2} m radius of gyration), wheel loads {}",
                com.z,
                com.y,
                (iz / m).sqrt(),
                loads.join(" ")
            );
        } else {
            let v = &r.g.vehs[r.slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(
                    v.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .collect();
            let (cp, cr) = pose(&r.g.world, v.built.chassis).unwrap();
            let f = &v.file;
            let mut parts = vec![(
                f.chassis.mass,
                Vec3::from(f.chassis.centre_of_mass),
                Vec3::from(f.chassis.size),
            )];
            for p in &f.panels {
                if bodies.len() > 1 {
                    parts.push((p.mass, Vec3::from(p.at), Vec3::from(p.size)));
                }
            }
            let _ = (cp, cr);
            let m: f32 = parts.iter().map(|p| p.0).sum();
            let com = parts.iter().map(|p| p.1 * p.0).sum::<Vec3>() / m;
            let iz: f32 = parts
                .iter()
                .map(|(pm, at, size)| {
                    pm * ((at.x - com.x).powi(2)
                        + (at.z - com.z).powi(2)
                        + (size.x * size.x + size.z * size.z) / 12.0)
                })
                .sum();
            let loads: Vec<String> = r.wheels().iter().map(|w| format!("{:.0}", w.1)).collect();
            println!(
                "INERTIA {model}: {m:.0} kg, centre of mass at z {:+.3} y {:.3} (chassis), yaw inertia about {iz:.0} kg m2 ({:.2} m radius of gyration), wheel loads {}",
                com.z,
                com.y,
                (iz / m).sqrt(),
                loads.join(" ")
            );
        }
    }
}

/// The car a diagnostic measures: `FISHTAIL_MODEL` (the v4 jeep if not given).
fn model_from_env() -> &'static str {
    match std::env::var("FISHTAIL_MODEL").as_deref() {
        Ok(m) => CARS
            .into_iter()
            .chain(["jeep3"])
            .find(|c| *c == m)
            .unwrap_or("jeep4"),
        _ => "jeep4",
    }
}

/// D-60: the beam jeeps hold their line at speed. At 100 km/h with W held, a 0.25 s tap of D,
/// and D held with W let go or S pressed 1.5 s into the turn. Before D-60 the v4 jeep's tap left
/// it 15.7° off its line and still turning 5 s on, and lifting off or braking in the turn spun
/// it; the v3 the same.
#[test]
fn the_beam_jeeps_hold_their_line_at_speed() {
    for model in ["jeep4", "jeep3"] {
        let (tap, _) = run(model, 100.0, Move::Tap(0.25));
        let (lift, _) = run(model, 100.0, Move::Lift);
        let (brake, _) = run(model, 100.0, Move::Brake);
        println!(
            "{model} at 100 km/h:\n  {}\n  {}\n  {}",
            fmt_v(Move::Tap(0.25), &tap),
            fmt_v(Move::Lift, &lift),
            fmt_v(Move::Brake, &brake)
        );
        assert!(
            tap.peak_beta < 7.0,
            "{model}: a tap slid it {:.1}°",
            tap.peak_beta
        );
        assert!(tap.settle < 6.0, "{model}: a tap left it turning");
        for (what, v) in [("lifting off", lift), ("braking", brake)] {
            assert!(
                !v.spun && v.beta_after < 12.0,
                "{model}: {what} in a turn slid it {:.1}°",
                v.beta_after
            );
        }
    }
}

// ---------------------------------------------------------------- centres of mass (D-60)

/// A Jolt car's centre of mass as the game builds it, standing on the pad with nobody in it:
/// its height over the ground and its distance ahead of the axles' middle (m), its mass, its
/// track (m, the widest), and track over twice the height (the static stability factor).
pub(super) fn centre_of_mass(model: &'static str) -> (f32, f32, f32, f32, f32) {
    let mut world = gmat::vehicle::new_world(2).expect("a world");
    world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    file.chassis.centre_of_mass[1] -= lowered();
    let mut rec = Recorder::new(DT, 0.002);
    let mut b = vehicle::spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, false).unwrap();
    for _ in 0..120 {
        b.set_input(
            &mut world,
            DriverInput {
                brake: 1.0,
                hand_brake: 1.0,
                ..Default::default()
            },
        );
        b.ride(&mut world);
        let _ = world.step(DT);
        b.break_welds(&mut world);
    }
    let (p, r) = pose(&world, b.chassis).unwrap();
    let mut parts = vec![(
        file.chassis.mass,
        p + r * Vec3::from(file.chassis.centre_of_mass),
    )];
    for pb in &b.panels {
        let mass = file
            .panels
            .iter()
            .find(|f| f.id == pb.id)
            .map_or(0.0, |f| f.mass);
        parts.push((mass, pose(&world, pb.body).unwrap().0));
    }
    let m: f32 = parts.iter().map(|p| p.0).sum();
    let c = parts.iter().map(|p| p.1 * p.0).sum::<Vec3>() / m;
    let w = &file.wheels;
    let track = (w.rear_track.unwrap_or(w.track) + 2.0 * w.dual).max(w.track);
    let ahead = (c - p).dot(r * Vec3::Z);
    (c.y, ahead, m, track, track / (2.0 * c.y))
}

#[test]
#[ignore]
fn fishtail_cog() {
    for model in ["sedan", "police", "jeep", "dually", "cyber"] {
        let (h, ahead, m, track, ssf) = centre_of_mass(model);
        println!(
            "COG {model}: {m:.0} kg, centre of mass {h:.3} m over the ground, {ahead:+.2} m ahead of the chassis's middle; track {track:.2} m; track / twice the height {ssf:.2}"
        );
    }
}

/// The tilt table, as gravity tilted toward the car's right half a degree a second (so it
/// stays near rest): the angle at which its uphill wheels first leave
/// the ground and the angle at which it goes over (its up 30° past the table's), on ground
/// gripping 4.0 so it does not slide first; braked.
pub(super) fn tilt_table(model: &'static str) -> (f32, f32, bool) {
    let mut world = gmat::vehicle::new_world(2).expect("a world");
    world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(4.0),
        )
        .unwrap();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    file.chassis.centre_of_mass[1] -= lowered();
    let mut rec = Recorder::new(DT, 0.002);
    let mut b = vehicle::spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, false).unwrap();
    let held = DriverInput {
        brake: 1.0,
        hand_brake: 1.0,
        ..Default::default()
    };
    let step = |world: &mut PhysicsWorld, b: &mut Built| {
        b.set_input(world, held);
        b.ride(world);
        let _ = world.step(DT);
        b.break_welds(world);
    };
    for _ in 0..120 {
        step(&mut world, &mut b);
    }
    let start = pose(&world, b.chassis).unwrap().0;
    let (mut lift, mut over, mut slid) = (f32::NAN, f32::NAN, false);
    let mut angle = 0.0f32;
    while angle < 70.0 {
        angle += 0.5 * DT;
        let a = angle.to_radians();
        // (Jolt's left is +X: the car's right is -X, downhill)
        let _ = world.set_gravity(oxijolt::Vec3::new(-9.81 * a.sin(), -9.81 * a.cos(), 0.0));
        step(&mut world, &mut b);
        let Some((p, r)) = pose(&world, b.chassis) else {
            break;
        };
        // (the table is the ground: gravity tilts, not it)
        let tilt = (r * Vec3::Y).angle_between(Vec3::Y).to_degrees();
        let uphill_off = match b.vehicle {
            Ride::Car(id) => world.vehicle(id).map_or(false, |c| {
                // the left wheels (0, 2 and the outer rear 4) are uphill
                [0u32, 2]
                    .iter()
                    .chain(if file.wheels.dual > 0.0 {
                        &[4u32][..]
                    } else {
                        &[]
                    })
                    .all(|&i| c.wheel(i).is_some_and(|w| w.contact.is_none()))
            }),
            Ride::Bike(_) => false,
            Ride::Tracked(_) => false,
        };
        if lift.is_nan() && uphill_off {
            lift = angle;
        }
        if !slid && (p - start).with_y(0.0).length() > 0.5 {
            slid = true;
            println!("TILT {model}: slid 0.5 m by {angle:.1}°");
        }
        if tilt > 30.0 {
            over = angle;
            break;
        }
    }
    (lift, over, slid)
}

#[test]
#[ignore]
fn fishtail_tilt() {
    for model in ["sedan", "police", "jeep", "dually", "cyber"] {
        let (lift, over, slid) = tilt_table(model);
        println!(
            "TILT {model}: its uphill wheels off the ground at {lift:.1}°, over at {over:.1}°{}",
            if slid {
                " (it slid more than 0.5 m on the way)"
            } else {
                ""
            }
        );
    }
}

/// How hard it turns before it rolls, driven (the game's own drive, someone in it): held at
/// `kmh` (a measurement's cruise) while the wheel is turned steadily from straight to full over
/// 8 s (as the mouse steers), or a lane change, D then A 0.5 s each with W held. The most
/// lateral g (its speed's change across it, over 5 ticks), the lateral g when a wheel first
/// left the ground (or none), the most roll (deg), and whether it went over (roll past 60°).
pub(super) fn roll_test(model: &'static str, kmh: f32, lane: bool) -> (f32, f32, f32, bool) {
    let mut r = Rig::new(model);
    r.up_to(kmh, 90.0);
    let mut vels: VecDeque<Vec3> = VecDeque::new();
    let (mut most_g, mut lift_g, mut most_roll, mut over) = (0.0f32, f32::NAN, 0.0f32, false);
    let ticks = if lane {
        (3.0 / DT) as u32
    } else {
        (9.0 / DT) as u32
    };
    for i in 0..ticks {
        let t = i as f32 * DT;
        let (f, s) = if lane {
            Move::Lane(0.5).keys(t)
        } else {
            let k = r.forward() * 3.6;
            (cruise(k, kmh), (t / 8.0).min(1.0))
        };
        r.step(f, s);
        let c = r.g.vehs[r.slot].built.chassis;
        let Some((_, rot)) = pose(&r.g.world, c) else {
            break;
        };
        let v =
            r.g.world
                .body(c)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        vels.push_back(v);
        if vels.len() > 6 {
            vels.pop_front();
        }
        let right = (rot * Vec3::NEG_X).with_y(0.0).normalize_or_zero();
        let g = if vels.len() == 6 {
            ((vels[5] - vels[0]) / (5.0 * DT)).dot(right) / 9.81
        } else {
            0.0
        };
        most_g = most_g.max(g.abs());
        let roll = (rot * Vec3::X).y.clamp(-1.0, 1.0).asin().to_degrees();
        most_roll = most_roll.max(roll.abs());
        if std::env::var("FISHTAIL_ROLL_TRACE").is_ok() && i % 30 == 0 {
            let susp: Vec<String> = match r.g.vehs[r.slot].built.vehicle {
                Ride::Car(id) => r.g.world.vehicle(id).map_or(vec![], |c| {
                    c.wheels()
                        .iter()
                        .map(|w| {
                            format!(
                                "{:.3}{}",
                                w.suspension_length,
                                if w.hit_hard_point { "!" } else { "" }
                            )
                        })
                        .collect()
                }),
                Ride::Bike(_) => vec![],
                Ride::Tracked(_) => vec![],
            };
            println!(
                "ROLLTRACE t {t:.1} kmh {:.1} g {g:+.2} roll {roll:+.2} up {:.3} susp {}",
                r.forward() * 3.6,
                (rot * Vec3::Y).y,
                susp.join(" ")
            );
        }
        let off = match r.g.vehs[r.slot].built.vehicle {
            Ride::Car(id) => r.g.world.vehicle(id).map_or(0, |c| {
                c.wheels().iter().filter(|w| w.contact.is_none()).count()
            }),
            Ride::Bike(_) => 0,
            Ride::Tracked(_) => 0,
        };
        if lift_g.is_nan() && off > 0 && r.forward() > 3.0 {
            lift_g = g.abs();
        }
        if (rot * Vec3::Y).y < 0.5 {
            over = true;
        }
    }
    (most_g, lift_g, most_roll, over)
}

#[test]
#[ignore]
fn fishtail_roll() {
    let models: Vec<&'static str> = match std::env::var("FISHTAIL_MODEL") {
        Ok(_) => vec![model_from_env()],
        _ => vec!["dually", "cyber"],
    };
    let mut out = String::new();
    for model in models {
        for kmh in [60.0, 90.0] {
            for lane in [false, true] {
                let (g, lift, roll, over) = roll_test(model, kmh, lane);
                out += &format!(
                    "ROLL {model} @{kmh:.0} {}: most {g:.2} g, a wheel off at {}, rolled {roll:.1}° at most{}\n",
                    if lane {
                        "lane change 0.5+0.5 s"
                    } else {
                        "steer wound to full over 8 s"
                    },
                    if lift.is_nan() {
                        "none".into()
                    } else {
                        format!("{lift:.2} g")
                    },
                    if over { ", WENT OVER" } else { "" }
                );
            }
        }
    }
    print!("{out}");
}

/// Sliding sideways into the town's 15 cm kerb (play's `trip_speed`, 2 to 12 m/s): the
/// slowest that rolls each over, with the centre of mass lowered by `FISHTAIL_LOWER` m more.
#[test]
#[ignore]
fn fishtail_trip() {
    let lower: f32 = std::env::var("FISHTAIL_LOWER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    for model in ["sedan", "jeep", "dually", "cyber"] {
        let trip = super::trip_speed(model, &|f: &mut VehicleFile| {
            f.chassis.centre_of_mass[1] -= lower;
        });
        println!(
            "TRIP {model} (lowered {lower} m): rolls over sliding sideways into the kerb from {trip:?} m/s"
        );
    }
}

/// A trial's lowering of the trucks' centre of mass, m (`FISHTAIL_LOWER`, 0 by default).
fn lowered() -> f32 {
    std::env::var("FISHTAIL_LOWER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0)
}
