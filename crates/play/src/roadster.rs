//! The roadster (D-145; the owner: "and a 2026 tesla roadster 2.0 concept car (search it up, the one
//! with cold air boosters) that can self drive, but you can override", and before, "an electric super
//! car (tesla's roadster 2.0?) as police car"). Its feel is its file's (`vehicles/roadster.toml`): a
//! two-seat electric wedge on two rear motors, driven as every electric car is (`electric.rs`, D-52)
//! from its own battery (`battery.rs`, the world's `roadster_battery`). Here is what is its own:
//!
//! - **Its two motors' torque split between the rear wheels** (`vector`): as a motor at each wheel
//!   would, more to the outside wheel when the car turns less than its wheel asks, and back when it
//!   turns more, by the yaw it lacks. Equal and opposite torques on the two wheels (the vendored
//!   oxijolt's `add_wheel_spin`), so what the motors give together is as the throttle has it.
//! - **Cold-gas thrusters, forces on its chassis** (`Thrusters`, `fire`): air from the vessel in its
//!   tail, released through nozzles, pushes as hard as the air leaving it carries (`EXHAUST`): the
//!   vessel empties by each newton-second over the exhaust's speed. Four nozzles under the light bar
//!   push it forward (**Shift** while you drive it: the launch); four at its corners point down and
//!   lift (**F** in the air: they level it, lifting the low side, and soften the landing); one either
//!   side pushes across (**F** on the road: the outside one presses it round a corner). Its
//!   compressor fills the vessel again while its motor is on and nothing has fired or been asked to
//!   for a moment (`REFILL_WAIT`), from empty in the world's `roadster_refill`. Torn off, the vessel feeds nothing.
//! - **The air on the dash** and the puffs on the page: a `thrust` event with what fires and the air
//!   left, every few ticks while anything fires and now and then while someone is in it.
//!
//! **The police roadster** (`POLICE`, `vehicles/roadcop.toml`; the owner, 2026-11-11: "police
//! roadster should be an ester egg, mostly hidden, a special option you might overlook when selecting
//! a police car maybe? or roadster?") is on no terminal's list and in no help: on the menu of a
//! terminal that builds the roadster (the dealership's, the pits' garage's), the roadster's button
//! carries a tiny dim star in its bottom right corner (the page's `.egg`); a click on the star itself,
//! not the button, picks it (the star lights) and builds the police one (`shop::order` takes
//! `POLICE` where the list has `MODEL`).
//!
//! Its home is the dealership's showroom (`city::homes`, `HomeKind::Roadster`), made at the first
//! step after everything else (`make_roadster`); `PLAY_NO_ROADSTER=1` leaves it out. It comes home as
//! the showroom's cars do (`comeback::Kind::Car`), and the dealership's terminal builds one.

use super::*;
use crate::autodrive::{AutoSeat, Driver, Goal, Roads};
use glam::Vec2;

/// The model, its paint (pearl white, as the real one is shown), its band and its glowing stripe.
pub(crate) const MODEL: &str = "roadster";
/// The police roadster (D-145's addition, `vehicles/roadcop.toml`): the roadster black and white with
/// a light bar, its stripe the police car's glowing cyan (D-144).
pub(crate) const POLICE: &str = "roadcop";
const CYAN: &str = "#19d3e0";

/// Whether `model` is a roadster, the police one too: its thrusters, its torque vectoring, its
/// battery, its look.
pub(crate) fn is_roadster(model: &str) -> bool {
    model == MODEL || model == POLICE
}
pub(crate) const PAINT: &str = "#ecebe6";
const BAND: &str = "#17181c";
const GOLD: &str = "#f2b544";

/// What its battery holds by default, kWh (the world's `roadster_battery`): flat out from a
/// standstill it limps after about a minute and a half (`the_roadster_battery_flat_out`; the owner,
/// 2026-11-11: "and move the cybertruck to more like a 90sec battery (similar for roadster)").
pub(crate) const BATTERY: f32 = 25.0;

/// The air the vessel holds full, kg: 200 litres of nitrogen at 690 bar and 300 K is about 94 kg
/// (the real vessel's volume and pressure, D-145).
pub(crate) const AIR_KG: f32 = 94.0;
/// The speed the air leaves the nozzles at, m/s: a cold-gas nozzle on nitrogen gives about 70 s of
/// specific impulse. A newton-second of push spends 1/700 kg; a full vessel is 66 kN·s.
pub(crate) const EXHAUST: f32 = 700.0;
/// The four rear nozzles together, N: the vessel's 66 kN·s last them 4.1 s (the real car's "about
/// five seconds" a fill, its rear thrusters alone).
pub(crate) const REAR_THRUST: f32 = 16_000.0;
/// Each corner's lift at most, N; each side's push at most, N.
pub(crate) const LIFT_THRUST: f32 = 4_000.0;
pub(crate) const SIDE_THRUST: f32 = 4_000.0;
/// Its compressor fills the vessel from empty in this, s, by default (the world's
/// `roadster_refill`; the real one takes hours from a pump), once nothing has fired for
/// `REFILL_WAIT` s, while its motor is on; it draws `COMPRESSOR_KW` from the battery as it runs.
pub(crate) const REFILL_SECS: f32 = 60.0;
pub(crate) const REFILL_WAIT: f32 = 1.5;
pub(crate) const COMPRESSOR_KW: f32 = 15.0;

/// Where the nozzles are on the chassis (against its centre, as the file's panels): the four rear
/// ones under the light bar, the four lifting corners low at the nose and the tail, the two sides
/// low behind the doors.
pub(crate) const REAR_AT: [[f32; 3]; 4] = [
    [0.62, 0.12, -2.2],
    [0.24, 0.12, -2.2],
    [-0.24, 0.12, -2.2],
    [-0.62, 0.12, -2.2],
];
pub(crate) const LIFT_AT: [[f32; 3]; 4] = [
    [0.8, -0.12, 1.95],
    [-0.8, -0.12, 1.95],
    [0.8, -0.12, -1.95],
    [-0.8, -0.12, -1.95],
];
pub(crate) const SIDE_AT: [[f32; 3]; 2] = [[0.99, -0.02, -1.0], [-0.99, -0.02, -1.0]];

/// The levelling in the air: how hard the lifts turn it back to level per radian off it, and
/// against its turning per rad/s (an angular acceleration asked of it, 1/s² and 1/s), and the car's
/// own resistance to pitching and to rolling, kg·m² (a box of its mass, length and width).
const LEVEL_K: f32 = 30.0;
const LEVEL_D: f32 = 9.0;
const PITCH_I: f32 = 2_700.0;
const ROLL_I: f32 = 700.0;
/// Falling faster than this (m/s) in the air with F held, all four lifts give some of their push
/// to slow it, at full once it falls `CUSHION_FULL` m/s.
const CUSHION_FROM: f32 = 2.0;
const CUSHION_FULL: f32 = 8.0;
/// On the road, the side push is full when the car turns at this much (m/s² toward the turn's
/// middle), none under `PRESS_FROM`, and none under `PRESS_SPEED` m/s.
const PRESS_FULL: f32 = 8.0;
const PRESS_FROM: f32 = 1.0;
const PRESS_SPEED: f32 = 5.0;

/// The torque vectoring: the yaw it asks for per rad/s the car turns short of what its wheel asks
/// (1/s, times its resistance to turning, `YAW_I` kg·m²), the most torque moved from one rear wheel
/// to the other, N·m at the wheels, and the speed under which it does nothing, m/s.
const VECTOR_K: f32 = 4.0;
const YAW_I: f32 = 3_300.0;
const VECTOR_MOST: f32 = 1_500.0;
const VECTOR_FROM: f32 = 3.0;

/// The fans' switch (D-145's second step; the owner, 2026-11-12: "i'd be interested in a button to
/// try the suction fans for the roadster"): the hydraulics' B bit of the keys the page sends while
/// you drive (`input.hyd`), pressed once on, once off. In one place, so a scheme for every car's
/// keys may move it.
pub(crate) const FANS_KEY: u8 = lowrider::BACK;
/// The fans together at full, kW from the battery (four of about 20 kW, a fan car's figure: the
/// Chaparral 2J's two fans had a 34 kW engine of their own).
pub(crate) const FAN_KW: f32 = 80.0;
/// What of their power the fans make into moving air against the pressure (a centrifugal fan's
/// best is about 0.7; ducting and the skirts' leaks take the rest).
const FAN_EFFICIENCY: f32 = 0.5;
/// The most they pull, Pa, with nothing leaking (a stalled fan's pressure), and the most air they
/// move, m³/s, with nothing to pull against: the fans' curve, at full speed.
const FAN_STALL: f32 = 6_000.0;
const FAN_FLOW: f32 = 12.0;
/// From still to full speed, s, and back.
const FAN_SPOOL: f32 = 0.6;
/// The area the skirts close under its floor, between the wheels and round them: 1.6 m across by
/// 2.8 m along (`SKIRT_HALF`), its middle under the chassis's middle at the floor pan's underside
/// (`SKIRT_Y`, against the chassis's centre).
pub(crate) const SKIRT_HALF: [f32; 2] = [0.8, 1.4];
const SKIRT_Y: f32 = -0.09;
/// How far below the floor pan the sliding skirts reach at most, m: they hang on springs to the
/// road, and stand this far below the floor standing on its wheels plus `SKIRT_TRAVEL` (so a bump,
/// a car squatting less, a curving road beneath them still finds them touching). What leaks under
/// a skirt touching the road is as a gap of `SKIRT_SEAL`.
const SKIRT_REACH: f32 = 0.29;
const SKIRT_SEAL: f32 = 0.015;
/// Air: its density (kg/m³), and how much of a gap's area air flows through as through an open
/// one (a sharp edge's discharge coefficient).
const AIR_DENSITY: f32 = 1.2;
const DISCHARGE: f32 = 0.6;

/// While anything fires the pages are told every this many ticks; while someone is in it and the
/// air changes, every `TELL_AIR`.
const TELL_FIRING: u64 = 3;
const TELL_AIR: u64 = 30;

/// What the page is told fires (bits of the `thrust` event's `on`).
pub(crate) const ON_REAR: u8 = 1;
pub(crate) const ON_LIFT: u8 = 2;
pub(crate) const ON_SIDE_L: u8 = 4;
pub(crate) const ON_SIDE_R: u8 = 8;

/// A roadster's thrusters: the air in its vessel (a share of full), what each nozzle pushed last tick
/// (N: the rear four together, each corner, each side), the ticks since any fired, what the pages
/// were last told, and what it has spent.
#[derive(Clone, Debug)]
pub(crate) struct Thrusters {
    pub(crate) air: f32,
    pub(crate) rear: f32,
    pub(crate) lift: [f32; 4],
    pub(crate) side: [f32; 2],
    quiet: u32,
    told: (u64, u8, f32, bool),
    /// The air spent and the impulse given since it was made (kg, N·s).
    pub(crate) spent: f32,
    pub(crate) impulse: f32,
    /// For pictures and measures: the keys held in place of the driver's (Shift, F).
    pub(crate) forced: Option<(bool, bool)>,
    /// The keys the robot at its wheel holds this tick when nobody else is at it (Shift, F, B;
    /// D-173's addition), as a player's hands would hold them.
    pub(crate) robot: Option<(bool, bool, bool)>,
    /// The torque moved to the right rear wheel from the left last tick, N·m at the wheels.
    pub(crate) vectored: f32,
    /// Its torque vectoring at work (off only for a comparison).
    pub(crate) vectoring: bool,
    /// Its fans: switched on (`FANS_KEY`), how fast they spin (a share of full), whether the key
    /// was held last tick, the pressure they pulled under it (Pa) and the force that made (N, down
    /// through its floor) last tick, and the energy they drew (kWh).
    pub(crate) fans: bool,
    pub(crate) fan_spin: f32,
    fans_key: bool,
    pub(crate) suction: f32,
    pub(crate) downforce: f32,
    pub(crate) fan_kwh: f32,
    /// The skirts' gap last tick, m (the mean round them: their leak over their length).
    pub(crate) skirt_gap: f32,
    /// Its own driver while it drives itself (`roadsters_drive`), none while you drive.
    pub(crate) own: Option<Box<Driver>>,
}

impl Default for Thrusters {
    /// A full vessel, as a new car has.
    fn default() -> Self {
        Thrusters {
            air: 1.0,
            rear: 0.0,
            lift: [0.0; 4],
            side: [0.0; 2],
            quiet: u32::MAX / 2,
            told: (0, 0, 1.0, false),
            spent: 0.0,
            impulse: 0.0,
            forced: None,
            robot: None,
            vectored: 0.0,
            vectoring: true,
            fans: false,
            fan_spin: 0.0,
            fans_key: false,
            suction: 0.0,
            downforce: 0.0,
            fan_kwh: 0.0,
            skirt_gap: 0.0,
            own: None,
        }
    }
}

impl Thrusters {
    /// What fires, as the page is told it.
    pub(crate) fn on(&self) -> u8 {
        let mut b = 0;
        if self.rear > 0.0 {
            b |= ON_REAR;
        }
        if self.lift.iter().any(|&f| f > 0.0) {
            b |= ON_LIFT;
        }
        if self.side[0] > 0.0 {
            b |= ON_SIDE_L;
        }
        if self.side[1] > 0.0 {
            b |= ON_SIDE_R;
        }
        b
    }
}

/// The pressure the fans pull under the floor, Pa, spinning at `spin` of full with `leak` m² of gap
/// round the skirts' edges: as much as their power moves the air in through the gaps against
/// (P = Δp·Q, Q = open·√(2Δp/ρ), so Δp^1.5 = P / (open·√(2/ρ))), no more than they move at all,
/// and no more than they pull stalled.
pub(crate) fn fan_pressure(leak: f32, spin: f32) -> f32 {
    let open = (DISCHARGE * leak).max(1e-6);
    let power = FAN_KW * 1000.0 * spin * FAN_EFFICIENCY;
    let by_power = (power / (open * (2.0 / AIR_DENSITY).sqrt())).powf(2.0 / 3.0);
    let by_flow = AIR_DENSITY / 2.0 * (FAN_FLOW * spin / open).powi(2);
    by_power.min(by_flow).min(FAN_STALL * spin * spin)
}

/// The gap round the skirts' edges, m², with each `gap` m high all round.
pub(crate) fn skirt_leak(gap: f32) -> f32 {
    4.0 * (SKIRT_HALF[0] + SKIRT_HALF[1]) * gap
}

/// How the lifts share a turn asked of them (`want` N·m about the chassis's x, pitch, and z, roll):
/// a corner at (x, z) lifting `f` turns it −z·f about x and x·f about z, so each corner gives its
/// share of both by where it stands, and only what lifts (a nozzle pushes one way).
pub(crate) fn share_lifts(want: Vec2, base: f32) -> [f32; 4] {
    let mut out = [0.0; 4];
    for (i, at) in LIFT_AT.iter().enumerate() {
        let (x, z) = (at[0], at[2]);
        let f = base + (-z * want.x) / (4.0 * z * z) + (x * want.y) / (4.0 * x * x);
        out[i] = f.clamp(0.0, LIFT_THRUST);
    }
    out
}

impl Game {
    /// Each roadster driving itself (the owner: "that can self drive, but you can override"),
    /// before the engines are driven: every roadster has a driver of its own, off until whoever
    /// sits at its wheel hands it over (T, D-148's seated hook, `autodrive::seated_auto`) and off
    /// again the moment they touch its wheel, throttle or brake; while it is on, its driver goes
    /// round the town's roads at random, a cab's driver on the cabs' roads and speeds
    /// (`autodrive.rs`). Nobody in it, it is off again, for the next to sit in it.
    pub(crate) fn roadsters_drive(&mut self) {
        for slot in 0..self.vehs.len() {
            if !is_roadster(self.vehs[slot].model) {
                continue;
            }
            let v = &self.vehs[slot];
            if v.auto_seat == AutoSeat::None || (v.driver.is_none() && v.auto_seat == AutoSeat::On)
            {
                self.allow_self_drive(slot, false);
            }
            // (a picture's drive has its own inputs, `roadster_demo`)
            if !(self.self_driving(slot) && self.vehs[slot].driver.is_some())
                || self.vehs[slot].air.forced.is_some()
            {
                self.vehs[slot].air.own = None;
                continue;
            }
            let roads = self
                .roadster_roads
                .take()
                .unwrap_or_else(|| Roads::whole(&self.city, crate::cab::HIGHWAY));
            let mut d = self.vehs[slot].air.own.take().unwrap_or_else(|| {
                Box::new(Driver::whole(
                    Goal::Patrol,
                    crate::cab::CRUISE,
                    crate::cab::TOP,
                    crate::cab::KEEP_RIGHT,
                    crate::cab::CORNER,
                    41 + slot as u32,
                ))
            });
            let cmd = self.auto_drive(slot, &mut d, &roads);
            self.vehs[slot].air.own = Some(d);
            self.roadster_roads = Some(roads);
            self.auto_command(slot, cmd);
        }
    }

    /// Each roadster's motors and thrusters for the next step (before it, as the lowrider's rams
    /// are set): its torque split between its rear wheels, and its nozzles' pushes as forces on its
    /// chassis from what the driver holds, the vessel emptying as they push and filling as its
    /// compressor runs; the pages told.
    pub(crate) fn roadster_tick(&mut self) {
        let refill = self.settings.get(settings::K::RoadsterRefill).max(1.0);
        for slot in 0..self.vehs.len() {
            if !is_roadster(self.vehs[slot].model) {
                continue;
            }
            self.vector(slot);
            let held = self.vehs[slot]
                .driver
                .and_then(|id| self.players.iter().find(|p| p.id == id))
                .map(|p| p.input);
            // (the robot racing at its wheel holds its keys as a player would, D-173's addition)
            let robot = match self.vehs[slot].driver {
                None => self.vehs[slot].air.robot.take(),
                Some(_) => {
                    self.vehs[slot].air.robot = None;
                    None
                }
            };
            let (boost, steady) = self.vehs[slot].air.forced.unwrap_or_else(|| match robot {
                Some((shift, f, _)) => (shift, f),
                None => held.map_or((false, false), |i| (i.run, i.hyd & lowrider::FRONT != 0)),
            });
            self.fire_thrusters(slot, boost, steady);
            // the fans' switch, pressed: on, and pressed again, off
            let key = held.is_some_and(|i| i.hyd & FANS_KEY != 0) || robot.is_some_and(|r| r.2);
            let a = &mut self.vehs[slot].air;
            if key && !a.fans_key {
                a.fans = !a.fans;
                let (on, at) = (a.fans, self.body_at(self.vehs[slot].built.chassis));
                println!("play: a roadster's fans {}", if on { "on" } else { "off" });
                self.event("fans", at, json!({"veh": slot, "on": on}));
            }
            self.vehs[slot].air.fans_key = key;
            self.suck(slot);
            // the compressor, once nothing has fired or been asked to for a moment, the motor on
            // and the vessel on
            let v = &mut self.vehs[slot];
            let attached = v
                .built
                .panels
                .iter()
                .any(|p| p.id == "tank" && p.weld.is_some());
            if v.air.on() == 0 && !boost && !steady {
                v.air.quiet = v.air.quiet.saturating_add(1);
            } else {
                v.air.quiet = 0;
            }
            if attached
                && v.ign.running()
                && v.air.air < 1.0
                && v.air.quiet as f32 * DT >= REFILL_WAIT
            {
                v.air.air = (v.air.air + DT / refill).min(1.0);
                let capacity = battery::capacity(&self.settings, v.model);
                v.battery.charge =
                    (v.battery.charge - COMPRESSOR_KW * DT / 3600.0 / capacity.max(0.01)).max(0.0);
            }
            self.tell_thrust(slot);
        }
    }

    /// Roadster `slot`'s nozzles for the next step: what each pushes, as forces on its chassis at
    /// the nozzle, the air they spend taken from the vessel.
    fn fire_thrusters(&mut self, slot: usize, boost: bool, steady: bool) {
        let v = &self.vehs[slot];
        let chassis = v.built.chassis;
        let attached = v
            .built
            .panels
            .iter()
            .any(|p| p.id == "tank" && p.weld.is_some());
        let mut rear = 0.0;
        let mut lift = [0.0f32; 4];
        let mut side = [0.0f32; 2];
        let Some(((at, r), (vel, spin))) =
            pose(&self.world, chassis).zip(self.world.body(chassis).ok().map(|b| {
                (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            }))
        else {
            return;
        };
        let wheels_down = match v.built.vehicle {
            Ride::Car(id) => self.world.vehicle(id).map_or(0, |c| {
                (0..4)
                    .filter(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                    .count()
            }),
            _ => 0,
        };
        if attached && v.air.air > 0.0 && !v.burning {
            if boost {
                rear = REAR_THRUST;
            }
            if steady && wheels_down == 0 {
                // in the air: level it, the lifts on the low side; and slow a fall
                let up = r * Vec3::Y;
                let off = r.inverse() * up.cross(Vec3::Y);
                let w = r.inverse() * spin;
                let want = Vec2::new(
                    PITCH_I * (LEVEL_K * off.x - LEVEL_D * w.x),
                    ROLL_I * (LEVEL_K * off.z - LEVEL_D * w.z),
                );
                let fall = -vel.y;
                let base = LIFT_THRUST
                    * ((fall - CUSHION_FROM) / (CUSHION_FULL - CUSHION_FROM)).clamp(0.0, 1.0)
                    * up.y.max(0.0);
                lift = share_lifts(want, base);
            } else if steady {
                // on the road: the outside nozzle presses it round the corner
                let local = r.inverse() * vel;
                let toward = local.z * (r.inverse() * spin).y;
                if local.z.abs() > PRESS_SPEED && toward.abs() > PRESS_FROM {
                    let f = SIDE_THRUST * (toward.abs() / PRESS_FULL).min(1.0);
                    // (turning left, toward +x, the right side's nozzle pushes it left)
                    if toward > 0.0 {
                        side[1] = f;
                    } else {
                        side[0] = f;
                    }
                }
            }
        }
        // the air they spend, all of them cut back together if the vessel has less
        let total = rear + lift.iter().sum::<f32>() + side.iter().sum::<f32>();
        let need = total * DT / EXHAUST / AIR_KG;
        let k = if need > v.air.air && need > 0.0 {
            v.air.air / need
        } else {
            1.0
        };
        rear *= k;
        for f in lift.iter_mut().chain(side.iter_mut()) {
            *f *= k;
        }
        let mut pushes: Vec<(Vec3, Vec3)> = Vec::new();
        if rear > 0.0 {
            for p in REAR_AT {
                pushes.push((r * Vec3::Z * (rear / 4.0), at + r * Vec3::from(p)));
            }
        }
        for (i, p) in LIFT_AT.iter().enumerate() {
            if lift[i] > 0.0 {
                pushes.push((r * Vec3::Y * lift[i], at + r * Vec3::from(*p)));
            }
        }
        for (i, p) in SIDE_AT.iter().enumerate() {
            if side[i] > 0.0 {
                // (the left nozzle blows out to the left and pushes the car right)
                let way = if i == 0 { -Vec3::X } else { Vec3::X };
                pushes.push((r * way * side[i], at + r * Vec3::from(*p)));
            }
        }
        if !pushes.is_empty() {
            if let Ok(mut b) = self.world.body_mut(chassis) {
                for (f, p) in &pushes {
                    if f.is_finite() && p.is_finite() {
                        let _ = b.add_force_at_point((*f).into(), RVec3::new(p.x, p.y, p.z));
                    }
                }
            }
            self.wake_vehicle(slot);
        }
        let given = (rear + lift.iter().sum::<f32>() + side.iter().sum::<f32>()) * DT;
        let a = &mut self.vehs[slot].air;
        a.air = (a.air - given / EXHAUST / AIR_KG).max(0.0);
        a.spent += given / EXHAUST;
        a.impulse += given;
        a.rear = rear;
        a.lift = lift;
        a.side = side;
    }

    /// Roadster `slot`'s fans for the next step: spinning up while switched on and its motor on
    /// with charge in its battery, down otherwise; the pressure they pull under its floor from what
    /// leaks in under its skirts, and that pressure over the area they close pressing it down
    /// through its floor, a force on its chassis; their power drawn from its battery.
    ///
    /// The skirts slide down on springs to the road: under each, the gap between its edge and the
    /// solid ground or city below it (looked for along the car's own down, so on a wall or upside
    /// down at the top of a loop it is the road there), less what they reach (`SKIRT_REACH`),
    /// never less than a touching skirt's leak (`SKIRT_SEAL`). The air in through those gaps at the
    /// pressure's speed is what the fans move out: as much pressure as their power moves that air
    /// against (`FAN_EFFICIENCY`), no more than they can move at all (`FAN_FLOW`) and no more than
    /// they pull stalled (`FAN_STALL`). Lifted off the road a hand's width, the air pours in round
    /// the skirts and there is next to nothing.
    fn suck(&mut self, slot: usize) {
        let v = &self.vehs[slot];
        let running = v.ign.running() && v.battery.charge > 0.0 && !v.burning;
        let want = if v.air.fans && running { 1.0 } else { 0.0 };
        let spin = if want > v.air.fan_spin {
            (v.air.fan_spin + DT / FAN_SPOOL).min(1.0)
        } else {
            (v.air.fan_spin - DT / FAN_SPOOL).max(0.0)
        };
        let chassis = v.built.chassis;
        let mut dp = 0.0;
        let mut force = 0.0;
        let mut mean_gap = 0.0;
        if spin > 0.0
            && let Some((at, r)) = pose(&self.world, chassis)
        {
            let [hx, hz] = SKIRT_HALF;
            let down = r * -Vec3::Y;
            let layers = [oxijolt::ObjectLayer::NON_MOVING];
            let filter = QueryFilter::new().object_layers(&layers);
            // (each skirt's gap at its ends and its middle: from half a metre inside the floor,
            // along the car's down)
            let gap = |x: f32, z: f32| -> f32 {
                let from = at + r * Vec3::new(x, SKIRT_Y + 0.5, z);
                let reach = 0.5 + SKIRT_REACH + 1.0;
                let d = self
                    .world
                    .cast_ray(
                        &oxijolt::RayCast::new(v3(from), (down * reach).into()),
                        &filter,
                    )
                    .ok()
                    .flatten()
                    .map_or(reach, |h| h.fraction * reach)
                    - 0.5;
                (d - SKIRT_REACH).max(0.0) + SKIRT_SEAL
            };
            let corners = [gap(hx, hz), gap(-hx, hz), gap(-hx, -hz), gap(hx, -hz)];
            let mids = [gap(0.0, hz), gap(-hx, 0.0), gap(0.0, -hz), gap(hx, 0.0)];
            let lengths = [2.0 * hx, 2.0 * hz, 2.0 * hx, 2.0 * hz];
            let mut leak = 0.0;
            for i in 0..4 {
                let mean = (corners[i] + 2.0 * mids[i] + corners[(i + 1) % 4]) / 4.0;
                leak += lengths[i] * mean;
            }
            dp = fan_pressure(leak, spin);
            mean_gap = leak / skirt_leak(1.0);
            force = dp * 4.0 * hx * hz;
            if force > 0.0 && force.is_finite() {
                let point = at + r * Vec3::new(0.0, SKIRT_Y, 0.0);
                if let Ok(mut b) = self.world.body_mut(chassis) {
                    let _ = b.add_force_at_point(
                        (down * force).into(),
                        RVec3::new(point.x, point.y, point.z),
                    );
                }
                self.wake_vehicle(slot);
            }
        }
        let capacity = battery::capacity(&self.settings, self.vehs[slot].model);
        let v = &mut self.vehs[slot];
        let kwh = FAN_KW * spin * DT / 3600.0;
        v.battery.charge = (v.battery.charge - kwh / capacity.max(0.01)).max(0.0);
        v.air.fan_kwh += kwh;
        v.air.fan_spin = spin;
        v.air.suction = dp;
        v.air.downforce = force;
        v.air.skirt_gap = mean_gap;
    }

    /// Roadster `slot`'s two motors' torque split between its rear wheels for the next step: moved
    /// to the outside wheel by the yaw the car lacks against what its wheel asks (a bicycle's turn
    /// on its wheelbase at its speed), back when it turns more; as much taken from one wheel as is
    /// given the other, so what the motors give together is the throttle's.
    fn vector(&mut self, slot: usize) {
        let v = &self.vehs[slot];
        let Ride::Car(id) = v.built.vehicle else {
            return;
        };
        let chassis = v.built.chassis;
        let Some(((_, r), (vel, spin))) =
            pose(&self.world, chassis).zip(self.world.body(chassis).ok().map(|b| {
                (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            }))
        else {
            return;
        };
        let forward = (r * Vec3::Z).dot(vel);
        let rear_down = self
            .world
            .vehicle(id)
            .is_ok_and(|c| (2..4).all(|i| c.wheel(i).is_some_and(|w| w.contact.is_some())));
        let mut moved = 0.0;
        if v.air.vectoring
            && v.ign.running()
            && v.engine > 0.0
            && forward.abs() > VECTOR_FROM
            && rear_down
        {
            let lock = v.file.wheels.steer.to_radians();
            // (the wheel's turn is to the right, a positive yaw to the left)
            let asked = -forward * (v.steer * lock).tan() / v.file.wheels.wheelbase;
            let yaw = (r * Vec3::Y).dot(spin);
            let wheel_r = v.file.wheels.radius;
            let track = v.file.wheels.track;
            // the yaw moment wanted, and the torque moved to the right wheel that gives it (the
            // right wheel pushing harder turns the car left)
            let moment = YAW_I * VECTOR_K * (asked - yaw);
            moved = (moment * wheel_r / track).clamp(-VECTOR_MOST, VECTOR_MOST);
        }
        let inertia = v.file.wheels.inertia.max(0.1);
        self.vehs[slot].air.vectored = moved;
        if moved != 0.0 {
            let dw = moved * DT / inertia;
            if let Ok(mut c) = self.world.vehicle_mut(id) {
                let _ = c.add_wheel_spin(2, -dw);
                let _ = c.add_wheel_spin(3, dw);
            }
        }
    }

    /// Roadster `slot`'s thrusters told to the pages: what fires and the air left, every
    /// `TELL_FIRING` ticks while anything fires and once when it stops, and every `TELL_AIR` while
    /// someone is in it and the air has changed.
    fn tell_thrust(&mut self, slot: usize) {
        let v = &self.vehs[slot];
        let on = v.air.on();
        let (at_tick, was_on, was_air, was_fans) = v.air.told;
        let aboard = v.driver.is_some();
        let tell = (on != 0 && self.tick >= at_tick + TELL_FIRING)
            || on != was_on
            || v.air.fans != was_fans
            || (aboard && self.tick >= at_tick + TELL_AIR && (v.air.air - was_air).abs() > 0.001)
            || (aboard && at_tick == 0);
        if !tell {
            return;
        }
        let air = (v.air.air * 1000.0).round() / 1000.0;
        let n = on.count_ones();
        let at = pose(&self.world, v.built.chassis).map_or(Vec3::ZERO, |p| p.0);
        let lift: Vec<f32> = v
            .air
            .lift
            .iter()
            .map(|f| (f / LIFT_THRUST * 100.0).round() / 100.0)
            .collect();
        self.event(
            "thrust",
            at,
            json!({"veh": slot, "on": on, "n": n, "air": air, "lift": lift, "fans": v.air.fans}),
        );
        let fans = self.vehs[slot].air.fans;
        self.vehs[slot].air.told = (self.tick.max(1), on, air, fans);
    }

    /// The roadster at its home in the showroom, at the first step after everything else (see the
    /// module's note); none with `PLAY_NO_ROADSTER=1`.
    pub(crate) fn make_roadster(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_ROADSTER").is_some() {
            return Ok(());
        }
        for i in 0..self.city.homes.len() {
            if self.city.homes[i].kind == city::HomeKind::Roadster {
                self.make_home_car(i)?;
            }
        }
        Ok(())
    }

    /// The roadster's slot, if one stands at its home.
    pub(crate) fn roadster_slot(&self) -> Option<usize> {
        let i = self
            .city
            .homes
            .iter()
            .position(|h| h.kind == city::HomeKind::Roadster)?;
        self.home_cars.get(i).copied().flatten()
    }
}

/// What a roadster's part is drawn in, whatever its paint: its band's parts black, its wing black.
pub(crate) fn colour(model: &str, part: &str) -> Option<Value> {
    if !is_roadster(model) {
        return None;
    }
    match part {
        "front_bumper" | "rear_bumper" | "spoiler" | "tail" => Some(json!({ "hex": BAND })),
        _ => None,
    }
}

/// Whether a glass panel of the roadster is gold-tinted: every pane but the windscreen.
pub(crate) fn tinted(model: &str, part: &str) -> bool {
    is_roadster(model) && part != "windscreen"
}

/// What `part` of the roadster (its middle `centre` against the chassis's) is drawn with beyond its
/// box, in the D-144 look: the black band along its sills and the glowing gold stripe over it, the
/// lamps in the blade's slits wrapping round its corners, the light bar across the tail and down its
/// corners, the thrusters' nozzles, the wing's struts, black wheels with a gold ring, intakes behind
/// the doors. Positions against the chassis's centre, but a tilted panel's (`own`), in its own frame.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if !is_roadster(model) {
        return None;
    }
    // (the police one's stripe the police car's glowing cyan, D-144)
    let accent = if model == POLICE { CYAN } else { GOLD };
    let hex = |h: &str| json!({ "hex": h });
    let glow = |h: &str| json!({ "glow": h });
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    let own = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at),
        rot: Quat::IDENTITY,
        colour,
    };
    // a nozzle facing back (or along `way`), its mouth at `at`
    let nozzle = |at: [f32; 3], r: f32, way: Vec3| Vis {
        kind: "cyl",
        dims: [0.03, r, 0.0],
        at: Vec3::from(at) - centre,
        rot: Quat::from_rotation_arc(Vec3::Y, way),
        colour: json!({"hex": "#2a2b30"}),
    };
    let (left, s) = match part.strip_suffix("_r") {
        Some(stem) => (format!("{stem}_l"), -1.0f32),
        _ => (part.to_string(), 1.0),
    };
    // the band along a side at x from z0 to z1, and the stripe over it
    let band = |v: &mut Vec<Vis>, x: f32, z: [f32; 2]| {
        let (mid, len) = ((z[0] + z[1]) / 2.0, (z[1] - z[0]).abs());
        v.push(boxed(
            [s * (x + 0.002), -0.05, mid],
            [0.012, 0.1, len],
            hex(BAND),
        ));
        v.push(boxed(
            [s * (x + 0.003), 0.03, mid],
            [0.012, 0.022, len],
            glow(accent),
        ));
    };
    let mut v = Vec::new();
    match left.as_str() {
        // black wheels with a thin gold ring (the wheel's own frame: the axle along y)
        "wheel" => {
            let w = 0.285 / 2.0;
            for side in [1.0f32, -1.0] {
                v.push(Vis {
                    kind: "cyl",
                    dims: [0.003, 0.255, 0.0],
                    at: Vec3::new(0.0, side * (w + 0.003), 0.0),
                    rot: Quat::IDENTITY,
                    colour: hex(accent),
                });
                v.push(Vis {
                    kind: "cyl",
                    dims: [0.004, 0.24, 0.0],
                    at: Vec3::new(0.0, side * (w + 0.006), 0.0),
                    rot: Quat::IDENTITY,
                    colour: hex("#141518"),
                });
            }
        }
        "side_l" => {
            band(&mut v, 0.99, [-1.4, -0.53]);
            // an intake behind the door
            v.push(boxed(
                [s * 0.993, 0.16, -0.75],
                [0.012, 0.12, 0.42],
                hex(BAND),
            ));
        }
        "door_l" => {
            band(&mut v, 0.99, [-0.53, 0.83]);
            // a door mirror, small and black, on a stalk at the glass's foot
            v.push(boxed([s * 1.03, 0.36, 0.66], [0.1, 0.06, 0.14], hex(BAND)));
        }
        "quarter_l" => band(&mut v, 1.0, [-2.2, -1.34]),
        // the stripe along the sloped wing, in its own frame
        "wing_l" => {
            v.push(own([s * 0.032, -0.12, 0.0], [0.012, 0.1, 1.0], hex(BAND)));
            v.push(own(
                [s * 0.033, -0.04, 0.0],
                [0.012, 0.022, 1.0],
                glow(accent),
            ));
        }
        // the lamps in the blade's slit, wrapping round its corner onto the wing
        "headlight_l" => {
            v.push(boxed(
                [s * 0.95, 0.1, 2.06],
                [0.012, 0.035, 0.22],
                lamp("head"),
            ));
        }
        // the light bar across the tail and round its corners, and the nozzles under it
        "tail" => {
            v.push(boxed([0.0, 0.38, -2.192], [1.8, 0.05, 0.02], lamp("tail")));
            for x in [0.985f32, -0.985] {
                v.push(boxed([x, 0.38, -2.09], [0.012, 0.05, 0.2], lamp("tail")));
            }
            for p in REAR_AT {
                v.push(nozzle([p[0], p[1] + 0.06, -2.2], 0.055, Vec3::Z));
            }
        }
        // the corners' lifting nozzles under the nose and the diffuser
        "front_bumper" => {
            for p in &LIFT_AT[..2] {
                v.push(nozzle([p[0], -0.225, p[2]], 0.05, Vec3::Y));
            }
        }
        "rear_bumper" => {
            for p in &LIFT_AT[2..] {
                v.push(nozzle([p[0], -0.215, p[2]], 0.05, Vec3::Y));
            }
        }
        // the police one's light bar: red over its left half, blue over its right, flashing while
        // its lights are on (D-29, D-137)
        "lightbar" => {
            for (x, tone) in [(0.3f32, "r"), (-0.3, "b")] {
                v.push(boxed(
                    [x, 0.865, -0.06],
                    [0.56, 0.09, 0.27],
                    json!({"flasher": tone, "veh": veh}),
                ));
            }
        }
        // the wing's struts, from the deck up to it, in the wing's own frame
        "spoiler" => {
            for x in [0.5f32, -0.5] {
                v.push(own([x, -0.07, 0.03], [0.03, 0.12, 0.1], hex(BAND)));
            }
        }
        _ => return None,
    }
    Some(v)
}

impl Game {
    /// For pictures, `PLAY_ROADSTER_DEMO=kind@secs[,again]` (D-145): at `secs` s (and every `again`)
    /// the roadster is set down where the picture wants it, its motor on, and driven as a driver
    /// would: `launch` from a standstill on the race track's north straight with Shift held 2.2 s;
    /// `jump` at the ramps behind the dealership, on the thrusters to 100 km/h and over them at
    /// 110 with F held; `jump0` the same without F; `show` set down there, its motor on, still;
    /// `loop` on the loop's run-up (`coaster.rs`) with its fans on, up to `PLAY_ROADSTER_DEMO_KMH`
    /// (70 by default, inside the 18 m loop's window) and held at it round the loop as a cruise
    /// control would, braking on the lane out; `loop0` the same with its fans off. The roadster is
    /// made with its standing spec, as the one at its home is. `PLAY_ROADSTER_DEMO_SEAT=1` sits the first player
    /// at its wheel as it is set down, driving itself (the picture from the driver's seat): its
    /// inputs go to it as its own driver's would. On the loop, `PLAY_ROADSTER_DEMO_BACK` sets it down
    /// that many m short of the foot (50 unless set), and `PLAY_ROADSTER_DEMO_MODEL` sets down an
    /// electric model of the town's (the cyber truck) in its place, as it comes (D-145's addition).
    pub(crate) fn roadster_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_ROADSTER_DEMO") else {
            return;
        };
        let Some((kind, rest)) = v.split_once('@') else {
            return;
        };
        let n: Vec<f32> = rest
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        let Some(&at) = n.first() else {
            return;
        };
        let again = n.get(1).copied().unwrap_or(0.0);
        let Some(slot) = self.roadster_slot() else {
            return;
        };
        let t0 = (at / DT).round() as u64;
        if self.tick < t0 {
            return;
        }
        let every = (again / DT).round() as u64;
        let k = if every > 0 {
            (self.tick - t0) % every
        } else {
            self.tick - t0
        };
        let secs = k as f32 * DT;
        let looping = kind == "loop" || kind == "loop0";
        let (place, heading, run_up) = match kind {
            "jump" | "jump0" => {
                let (p, h) = demo_ramp();
                (p, h, true)
            }
            "loop" | "loop0" => {
                // (`PLAY_ROADSTER_DEMO_BACK`: how far short of the foot it is set down, m)
                let back = std::env::var("PLAY_ROADSTER_DEMO_BACK")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(crate::coaster::RUN_UP - 10.0);
                let (p, h) = self.loop_start(back);
                (p, h, false)
            }
            _ => {
                let (p, h) = self.demo_launch();
                (p, h, false)
            }
        };
        if k == 0 {
            // (`PLAY_ROADSTER_DEMO_POLICE=1`: the police one, D-145's addition)
            let police = std::env::var_os("PLAY_ROADSTER_DEMO_POLICE").is_some();
            // (`PLAY_ROADSTER_DEMO_MODEL`: another electric model in its place on the loop, as it
            // comes, its own paint; D-145's addition, the cyber truck's film)
            let other: Option<&'static str> = std::env::var("PLAY_ROADSTER_DEMO_MODEL")
                .ok()
                .filter(|_| looping)
                .and_then(|m| self.vehs.iter().find(|v| v.model == m).map(|v| v.model));
            let (model, paint) = if let Some(m) = other {
                (m, "")
            } else if police {
                (POLICE, "copblack")
            } else {
                (MODEL, PAINT)
            };
            let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(model))) else {
                return;
            };
            tune(&mut file);
            // (as the one standing at its home is made, D-156's second addition)
            let spec = crate::ready::standing_spec(model).filter(|_| other.is_none());
            if let Some(s) = spec {
                s.apply(&mut file);
            }
            let group = self.vehs[slot].group;
            self.despawn_vehicle(slot);
            let at = place.with_y(self.floor_at(place.x, place.z, 3.0));
            let paint = (!paint.is_empty()).then(|| paint.to_string());
            if self
                .spawn_vehicle(model, file, group, at, heading, false, paint)
                .is_err()
            {
                return;
            }
            self.rouse(slot);
            self.vehs[slot].spec = spec;
            self.vehs[slot].ign.run = ignition::Run::On;
            self.vehs[slot].gear = 1;
            self.vehs[slot].want = 1;
            self.vehs[slot].air.fans = kind == "loop";
            if std::env::var_os("PLAY_ROADSTER_DEMO_SEAT").is_some() && !self.players.is_empty() {
                if self.enter_vehicle(0, slot).is_ok() {
                    self.vehs[slot].ign.run = ignition::Run::On;
                    self.allow_self_drive(slot, true);
                }
            }
            println!(
                "play: the roadster demo: {kind} set down at ({:.1}, {:.1}) facing {heading:.0}",
                at.x, at.z
            );
        }
        // (a second to settle, then the drive)
        let go = secs >= 1.5 && kind != "show";
        let speed = pose(&self.world, self.vehs[slot].built.chassis)
            .zip(self.world.body(self.vehs[slot].built.chassis).ok())
            .map_or(0.0, |((_, r), b)| {
                Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
            });
        // (the launch on the thrusters 2.2 s; the run-up to the ramps on them to 100 km/h)
        let boost = go
            && if run_up {
                speed < 100.0 / 3.6 && secs < 6.0
            } else {
                secs < 3.7
            };
        let steady = kind == "jump" && go;
        self.vehs[slot].air.forced = Some((boost, steady));
        let want = if run_up { 110.0 / 3.6 } else { 400.0 };
        let stop = if run_up { 6.2 } else { 4.8 };
        let input = Input {
            f: if !go {
                0.0
            } else if secs > stop {
                -1.0
            } else if run_up {
                ((want - speed) * 0.5).clamp(-1.0, 1.0)
            } else {
                1.0
            },
            ..Input::default()
        };
        let input = if looping && go {
            self.vehs[slot].air.forced = Some((false, false));
            let kmh: f32 = std::env::var("PLAY_ROADSTER_DEMO_KMH")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(70.0);
            // (on the lane out, past the loop and down on the ground: the brakes)
            let at = self.body_at(self.vehs[slot].built.chassis);
            let (base, turn) = crate::coaster::frame(0.0);
            let local = turn.inverse() * (at - base.with_y(0.0));
            let out = local.z > 12.0 && local.x < -crate::coaster::shift() / 2.0 && local.y < 1.5;
            // (kept to the road's middle round it as a driver steers, and off the gas, not on the
            // brake, while it runs faster than asked on it)
            let r =
                pose(&self.world, self.vehs[slot].built.chassis).map_or(Quat::IDENTITY, |p| p.1);
            let (_, _, steer) =
                crate::coaster::keep_to_middle(local, turn.inverse() * (r * Vec3::Z));
            let on_loop = local.z > 0.0 && local.y > 0.6;
            Input {
                f: if out || secs > 30.0 {
                    -1.0
                } else {
                    ((kmh / 3.6 - speed) * 0.5).clamp(if on_loop { 0.0 } else { -1.0 }, 1.0)
                },
                s: if local.z > -2.0 && !out { steer } else { 0.0 },
                ..Input::default()
            }
        } else {
            input
        };
        if self.vehs[slot].driver.is_some() {
            self.auto.insert(slot, input);
        } else {
            let mut shifted = None;
            self.drive_electric(None, slot, input, &mut shifted);
        }
    }
}

impl Game {
    /// Where the launch picture starts: on the race track's north straight 90 m short of its start
    /// line, in the middle of the track, facing the way the race runs (x, z on the ground) and its
    /// heading; with no track, on the run-up to the ramps.
    fn demo_launch(&self) -> (Vec3, f32) {
        let Some(t) = self.city.track.as_ref() else {
            return demo_ramp();
        };
        let f = t.forward;
        let mid = (t.line[0] + t.line[1]) / 2.0 - f * 90.0;
        (mid.with_y(0.0), f.x.atan2(f.z).to_degrees())
    }
}

/// Where the jump picture starts: behind the showroom on the run-up to the ramps west of the
/// dealership (`city::north`'s first ramp's middle at z 146, rising west), facing west along it.
fn demo_ramp() -> (Vec3, f32) {
    (Vec3::new(-84.0, 0.0, 146.0), 270.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lifts_share_a_turn_and_only_lift() {
        // nose down wanted (positive about x): the front corners give nothing, the back two lift
        let f = share_lifts(Vec2::new(4000.0, 0.0), 0.0);
        assert!(
            f[0] == 0.0 && f[1] == 0.0 && f[2] > 0.0 && f[3] > 0.0,
            "{f:?}"
        );
        // rolled to the left wanted (positive about z): the left corners lift
        let f = share_lifts(Vec2::new(0.0, 2000.0), 0.0);
        assert!(
            f[0] > 0.0 && f[2] > 0.0 && f[1] == 0.0 && f[3] == 0.0,
            "{f:?}"
        );
        // nothing wanted, a base: all four alike, never past the most
        let f = share_lifts(Vec2::ZERO, 1e6);
        assert!(f.iter().all(|&x| x == LIFT_THRUST), "{f:?}");
    }
}
