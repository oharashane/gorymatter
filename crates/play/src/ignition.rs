//! Engines on and off (D-96; the owner, 2026-11-04: "you shouldn't be able to start from 2nd
//! gear and above. maybe 2nd in some of the powerful engines or on a downhill when moving, but
//! definitely not 3rd+", and "E on the door, gets you in, E while in turns the car on/off, with
//! the car off you can look at the door and open/exit").
//!
//! Every driven vehicle has an engine that is off, running, stalled (stopped by itself with the
//! key still on: its dash lit, its lamp red) or turning on its starter. Parked cars, and cars
//! made fresh, are off. E inside turns it on or off; with it off, E looking at your door (your
//! look more than `DOOR_FROM` to your left, where the driver's door is) gets you out. Q gets you
//! out and leaves it as it is, running or not.
//!
//! - **The starter** turns a dead engine for `CRANK_CATCH` and it runs; in a gear whose clutch
//!   does not dip at a stop (third and higher) it turns the wheels instead: the car lurches on
//!   the starter's torque through the gear for `LURCH` and the engine does not catch
//!   (`CRANK_FAIL`), unless the car rolls fast enough that the gear already turns the engine past
//!   its stall revs (a bump start). A dead engine (blown, D-49; wrecked, D-25), one on its side
//!   or roof, or a flat battery (D-74) turns over and does not catch.
//! - **Off in gear it holds** the car, as a stalled manual does: its compression through the
//!   gear (`ENGINE_HOLD` of its most torque, or its drag at the revs the wheels turn it, the
//!   larger) brakes all four wheels evenly, as every car's engine braking does (D-26). In neutral
//!   it rolls free. An electric has no neutral (D-167): off, its motor always holds it; left by
//!   its driver while it rolls, its motor running, it rolls on in drive until it stops, and its
//!   motor holds it there (`electric.rs`).
//! - **It stalls** when the wheels drag it below `STALL_REVS` of its idle for `STALL_AFTER`: in
//!   third or higher whatever the gas does (braking to a stop without going to neutral); in
//!   second pulling away, unless the engine is strong (`SECOND_FROM` N·m and more) or the car
//!   already rolls downhill. In first and reverse, and in second off the gas, the clutch dips
//!   and it idles at a stop. A crash that takes `STALL_CRASH` off its speed within a quarter
//!   second stalls it, and on its side or roof (tipped past `CUT_TILT`, not on its wheels: at once
//!   if slower than `TIP_STILL`, moving faster after `TIP_FOR`) it cuts out. (Its speed for a crash is along its own floor, and a car on its
//!   wheels is not on its side, however it is tipped: one driven round a loop runs on, D-145's
//!   second step; nor is one skipping off a loop's road for a moment, D-96's addition.)
//! - **Nobody in it**, a running engine is driven as a driver pressing nothing drives it: engine
//!   braking, the clutch dipping in first and second, idling along in a higher gear, and
//!   stalling if something slows it.

use super::*;
use crate::autodrive::AutoSeat;
use seats::Car;

/// The starter turns a dead engine this long before it catches (s); one that will not catch,
/// this long before it gives up.
pub(crate) const CRANK_CATCH: f32 = 0.6;
pub(crate) const CRANK_FAIL: f32 = 1.0;
/// An electric motor is ready this long after the key (s).
pub(crate) const EV_READY: f32 = 0.3;
/// The revs the starter turns an engine at, for its needle (rpm).
pub(crate) const CRANK_RPM: f32 = 250.0;
/// In a gear whose clutch does not dip, the starter pushes the car through the gear for this
/// long (s), with `STARTER` of the engine's most torque at its crankshaft.
pub(crate) const LURCH: f32 = 0.4;
pub(crate) const STARTER: f32 = 0.15;
/// A dead engine in gear holds the car with this share of its most torque at its crankshaft
/// (its compression), or its drag at the revs its wheels turn it at, the larger. At a quarter
/// the v4 jeep (205 N·m, the beam cars' torque not scaled up) slid 4.2 m in 5 s in first on a
/// 10° slope.
pub(crate) const ENGINE_HOLD: f32 = 0.5;
/// Dragged below this share of its idle by its wheels for `STALL_AFTER` seconds, an engine
/// stalls (the world's setting `stall_revs`).
pub(crate) const STALL_REVS: f32 = 0.5;
pub(crate) const STALL_AFTER: f32 = 0.25;
/// A crash that takes this much off a vehicle's flat speed within `RAM_TICKS` stalls its engine,
/// km/h (the world's setting `stall_crash`): D-77 measured braking hard from 100 km/h at 8 to 12
/// km/h a quarter second and a 15 cm kerb at 50 km/h at 2 to 19.
pub(crate) const STALL_CRASH: f32 = 25.0;
/// An engine with at least this much torque, as the game drives it, pulls away in second (N·m,
/// the world's setting `second_from`): the police car (576) and the dually (1,008); the sedan
/// (396), the jeeps (270 to 306; the beam jeeps 190 and 205) and the motorbike (80) do not.
pub(crate) const SECOND_FROM: f32 = 500.0;
/// Tipped further than this from upright (its up more than this from the world's), a running
/// engine cuts out, degrees: unless three of its wheels or more are on something (`on_wheels`),
/// pressed onto a wall or a loop's road as onto the ground.
pub(crate) const CUT_TILT: f32 = 70.0;
/// ... at once if it moves slower than `TIP_STILL` m/s; moving faster, only once it has gone on so
/// this long, s (D-96's addition, the loop's fix: on its side or roof, not a moment's skip off the
/// road round a loop, which is at speed; a car lying on its roof is still and cuts out at once, as
/// the jeep4's needle wants, D-96).
pub(crate) const TIP_FOR: f32 = 1.0;
pub(crate) const TIP_STILL: f32 = 3.0;

/// `TIP_FOR`, or in a test's measure `TIP_FOR` s if it is set.
fn tip_for() -> f32 {
    #[cfg(test)]
    if let Some(s) = std::env::var("TIP_FOR").ok().and_then(|s| s.parse().ok()) {
        return s;
    }
    TIP_FOR
}

/// A Jolt vehicle's speed as a ram (D-30) or a crash that kills its driver (D-77) is judged on it,
/// from its velocity and its turn: its speed over the ground or along its own floor, the more of
/// the two (the loop's fix, D-145's addition). Up a loop's wall its speed over the ground falls
/// away as it turns upward while its speed along its floor holds; tumbling sideways it is the
/// other way round; a crash takes both.
pub(crate) fn crash_speed(v: Vec3, rot: Quat) -> f32 {
    let up = rot * Vec3::Y;
    #[cfg(test)]
    if std::env::var_os("CRASH_FLAT").is_some() {
        return v.with_y(0.0).length();
    }
    let s = v.with_y(0.0).length().max((v - up * v.dot(up)).length());
    if s.is_finite() { s } else { 0.0 }
}
/// Rolling downhill: forward faster than `DOWNHILL_SPEED` m/s with its nose this many degrees or
/// more below level.
pub(crate) const DOWNHILL: f32 = 2.0;
pub(crate) const DOWNHILL_SPEED: f32 = 0.5;
/// Looking at your door: more than this far to your left of the nose (rad, the page's look in
/// the car; the driver's door is on the left).
pub(crate) const DOOR_FROM: f32 = 0.6;

/// A ride with no door (D-96 addition): got off looking to either side, on that side.
pub(crate) fn doorless(model: &str) -> bool {
    // (the track car is stepped into over its side, D-110; the tuk tuk's sides are open, D-109;
    // the e-bike is a bike, D-119)
    matches!(model, "motorbike" | "trackcar" | "tuktuk" | "ebike")
}

/// How an engine is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Run {
    /// Switched off: the key back, nothing lit.
    Off,
    /// Running.
    On,
    /// Stopped by itself (lugged, a crash, tipped over, a starter that did not catch): the key
    /// still on, the dash lit, its lamp red.
    Stalled,
    /// On its starter for `t` s: whether it will catch, and whether it pushes the car through
    /// the gear meanwhile.
    Cranking { t: f32, catches: bool, lurch: bool },
}

/// A vehicle's engine as the key and the road have it.
pub(crate) struct Ignition {
    pub run: Run,
    /// Seconds the wheels have dragged it below its stall revs.
    pub lug: f32,
    /// Its flat speed the last `RAM_TICKS` (m/s), for a crash.
    speeds: VecDeque<f32>,
    /// Seconds it has lain tipped past `CUT_TILT` off its wheels, running.
    pub tipped: f32,
    /// Parked by the world, its hand brake on (D-53), and nobody has driven it since.
    pub parked: bool,
}

impl Ignition {
    /// A parked vehicle's: off, its hand brake on.
    pub(crate) fn parked() -> Self {
        Ignition {
            run: Run::Off,
            lug: 0.0,
            speeds: VecDeque::new(),
            tipped: 0.0,
            parked: true,
        }
    }

    pub(crate) fn running(&self) -> bool {
        self.run == Run::On
    }

    /// What the page is told: 0 off, 1 running, 2 stalled (the key on), 3 on its starter.
    pub(crate) fn code(&self) -> u8 {
        match self.run {
            Run::Off => 0,
            Run::On => 1,
            Run::Stalled => 2,
            Run::Cranking { .. } => 3,
        }
    }

    /// Whether the starter pushes the car through its gear now.
    pub(crate) fn lurching(&self) -> bool {
        matches!(self.run, Run::Cranking { t, lurch: true, .. } if t < LURCH)
    }
}

/// The gears a car pulls away in, as D-96 has them: first and second (a file's
/// `gearbox.pulls_away`; an 18-speed's first four, D-112 addition; a beam car's these).
pub(crate) const PULLS_AWAY: i32 = 2;

/// Whether gear `gear`'s clutch dips at a stop off the gas, so the engine idles there (the owner's
/// "In 1st and 2nd it idles at a stop, as if the clutch were dipped"): reverse, neutral, and the
/// `low` gears it pulls away in (first and second, `PULLS_AWAY`).
pub(crate) fn dips(gear: i32, low: i32) -> bool {
    gear <= low
}

/// Whether gear `gear` may slip its clutch to pull away on the gas: reverse and the `low` gears
/// but the last always, the last (second, `PULLS_AWAY`) with a `strong` engine or rolling
/// `downhill`, never one higher.
pub(crate) fn launches(gear: i32, low: i32, strong: bool, downhill: bool) -> bool {
    gear < low || (gear == low && (strong || downhill))
}

/// Whether the wheels drag a running engine down this tick: in gear, turning it (`road`, rpm
/// through the gear, negative if backwards) below `share` of its `idle`, with a clutch that
/// holds: on the gas one that cannot slip to pull away (`launch`), off it one that does not dip
/// (`low`, as `dips`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn lugged(
    gear: i32,
    low: i32,
    gas: bool,
    road: f32,
    idle: f32,
    launch: bool,
    share: f32,
) -> bool {
    if gear == 0 || road >= share * idle {
        return false;
    }
    if gas { !launch } else { !dips(gear, low) }
}

/// The share of a vehicle's brakes that holds it with a dead engine in gear: `torque` (N·m, the
/// engine's most) times the larger of `ENGINE_HOLD` and its drag at `rpm` of `redline`, through
/// `ratio` (the gear's and the final drive's), over `wheels` brakes of `brake` N·m each.
pub(crate) fn hold(
    torque: f32,
    rpm: f32,
    redline: f32,
    ratio: f32,
    wheels: f32,
    brake: f32,
) -> f32 {
    let share = ENGINE_HOLD.max(ENGINE_DRAG * rpm.abs() / redline.max(1.0));
    (torque * share * ratio.abs() / (wheels * brake).max(1.0)).min(1.0)
}

impl Game {
    pub(crate) fn ign(&self, car: Car) -> &Ignition {
        match car {
            Car::Jolt(slot) => &self.vehs[slot].ign,
            Car::Beam(c) => &self.beams[c].ign,
        }
    }

    pub(crate) fn ign_mut(&mut self, car: Car) -> &mut Ignition {
        match car {
            Car::Jolt(slot) => &mut self.vehs[slot].ign,
            Car::Beam(c) => &mut self.beams[c].ign,
        }
    }

    /// The car player `k` drives.
    fn driving(&self, k: usize) -> Option<Car> {
        match self.players.get(k)?.mode {
            Mode::Drive { veh } => Some(Car::Jolt(veh)),
            Mode::Beam { car } => Some(Car::Beam(car)),
            _ => None,
        }
    }

    /// Whether a car's engine can start: it works, and an electric motor's battery is not flat
    /// (D-74; running, a flat one still limps).
    fn engine_alive(&self, car: Car) -> bool {
        self.engine_works(car)
            && match car {
                Car::Jolt(slot) => {
                    let v = &self.vehs[slot];
                    !v.file.engine.electric || v.battery.charge > 0.0
                }
                Car::Beam(_) => true,
            }
    }

    /// Whether a car's engine works: not blown, wrecked or overheated (D-25, D-30, D-49; D-188's
    /// fourth addition).
    fn engine_works(&self, car: Car) -> bool {
        match car {
            Car::Jolt(slot) => {
                let v = &self.vehs[slot];
                v.engine > 0.0 && !v.burning && !v.heat.failed
            }
            Car::Beam(c) => self.beams[c].body.engine() > 0.0,
        }
    }

    /// Whether a car is on its wheels: three of them or more on something (a four-wheeled Jolt car;
    /// a bike, a tracked vehicle and a beam car never count, as before D-145's second step).
    pub(crate) fn on_wheels(&self, car: Car) -> bool {
        let Car::Jolt(slot) = car else {
            return false;
        };
        let Ride::Car(id) = self.vehs[slot].built.vehicle else {
            return false;
        };
        self.world.vehicle(id).is_ok_and(|c| {
            (0..c.wheel_count())
                .filter(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                .count()
                >= 3
        })
    }

    /// How far a car is tipped from upright: its up against the world's, degrees.
    pub(crate) fn tilt(&self, car: Car) -> f32 {
        self.car_pose(car).map_or(0.0, |(_, r)| {
            (r * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees()
        })
    }

    /// The world's settings for stalls: the stall revs' share of idle, the crash (m/s), and the
    /// torque that pulls away in second.
    pub(crate) fn stall_settings(&self) -> (f32, f32, f32) {
        (
            self.settings.get(settings::K::StallRevs),
            self.settings.get(settings::K::StallCrash) / 3.6,
            self.settings.get(settings::K::SecondFrom),
        )
    }

    /// Whether car `car` rolls downhill now: forward faster than `DOWNHILL_SPEED`, its nose
    /// `DOWNHILL` degrees or more below level.
    pub(crate) fn downhill(&self, car: Car, speed: f32) -> bool {
        speed > DOWNHILL_SPEED
            && self
                .car_pose(car)
                .is_some_and(|(_, r)| (r * Vec3::Z).y < -DOWNHILL.to_radians().sin())
    }

    /// The revs car `car`'s gear `gear` holds its engine to (rpm; negative while turned
    /// backwards, 0 in neutral): the lesser of its driven wheels' spin and its speed over the
    /// ground through the gear. Jolt's engine never bogs (its revs are held at its idle), so on
    /// the gas in third from a standstill its driven tyres spun up at once and the wheels alone
    /// never dragged it down; locked under the brakes, the wheels stop it whatever the speed.
    pub(crate) fn turned_revs(&self, car: Car, gear: i32) -> f32 {
        let (speed, ratio, radius) = match car {
            Car::Jolt(slot) => {
                let v = &self.vehs[slot];
                let speed = pose(&self.world, v.built.chassis)
                    .zip(self.world.body(v.built.chassis).ok())
                    .map_or(0.0, |((_, r), b)| {
                        Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
                    });
                let ratio = match gear {
                    n if n > 0 => v.file.gearbox.ratios[(n - 1) as usize],
                    n if n < 0 => v.file.gearbox.reverse.first().copied().unwrap_or(0.0),
                    _ => 0.0,
                } * v.file.gearbox.final_ratio;
                (speed, ratio, v.file.wheels.radius)
            }
            Car::Beam(c) => {
                let b = &self.beams[c].body;
                let radii: Vec<f32> = b
                    .wheels
                    .iter()
                    .filter(|w| w.driven)
                    .map(|w| w.radius)
                    .collect();
                let r = radii.iter().sum::<f32>() / radii.len().max(1) as f32;
                (b.forward_speed(), b.ratio_of(gear), r)
            }
        };
        let road = speed / radius.max(0.05) * ratio * 60.0 / std::f32::consts::TAU;
        self.wheel_revs(car, gear).min(road)
    }

    /// The revs car `car`'s gear `gear` turns its engine at from its driven wheels' spin (rpm;
    /// negative while they turn it backwards, 0 in neutral).
    pub(crate) fn wheel_revs(&self, car: Car, gear: i32) -> f32 {
        match car {
            Car::Jolt(slot) => {
                let v = &self.vehs[slot];
                let ratio = match gear {
                    n if n > 0 => v.file.gearbox.ratios[(n - 1) as usize],
                    n if n < 0 => v.file.gearbox.reverse.first().copied().unwrap_or(0.0),
                    _ => 0.0,
                } * v.file.gearbox.final_ratio;
                let driven = v.file.driven_wheels();
                let spins: Vec<f32> = match v.built.vehicle {
                    Ride::Car(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                        driven
                            .iter()
                            .filter_map(|&i| c.wheel(i).map(|w| w.angular_velocity))
                            .collect()
                    }),
                    Ride::Bike(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                        driven
                            .iter()
                            .filter_map(|&i| c.wheel(i).map(|w| w.angular_velocity))
                            .collect()
                    }),
                    Ride::Tracked(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                        driven
                            .iter()
                            .filter_map(|&i| c.wheel(i).map(|w| w.angular_velocity))
                            .collect()
                    }),
                };
                let spin = spins.iter().sum::<f32>() / spins.len().max(1) as f32;
                spin * ratio * 60.0 / std::f32::consts::TAU
            }
            Car::Beam(c) => self.beams[c].body.revs_from_wheels(gear),
        }
    }

    /// The idle, the redline and the most torque of car `car`'s engine, as the game drives it.
    pub(crate) fn engine_of(&self, car: Car) -> (f32, f32, f32) {
        match car {
            Car::Jolt(slot) => {
                let e = &self.vehs[slot].file.engine;
                (e.rpm[0], e.rpm[1], e.torque)
            }
            Car::Beam(c) => {
                let d = &self.beams[c].body.drive;
                (d.idle, d.redline, d.torque)
            }
        }
    }

    /// Tells everyone what car `car`'s engine did (`why`) and how it is now.
    fn engine_event(&mut self, car: Car, why: &str, more: Value) {
        let at = self.car_pose(car).map_or(Vec3::ZERO, |p| p.0);
        let veh = self.car_index(car);
        let run = self.ign(car).code();
        let mut e = json!({"veh": veh, "run": run, "why": why});
        if let (Some(e), Value::Object(m)) = (e.as_object_mut(), more) {
            e.extend(m);
        }
        self.event("engine", at, e);
    }

    /// The driver's key (`k`), E inside not looking at a door (`usable`, D-115: the door, the
    /// bus's folding door and a ride with no door are decided there; the owner, 2026-11-05, of
    /// getting off a bike: "look either side + E"): a running engine (or one on its starter)
    /// off; a dead one started.
    pub(crate) fn turn_key(&mut self, k: usize) {
        let Some(car) = self.driving(k) else {
            return;
        };
        let id = self.players[k].id;
        match self.ign(car).run {
            Run::On | Run::Cranking { .. } => self.switch_off(car, Some(id)),
            Run::Off | Run::Stalled => self.crank(car, Some(id)),
        }
    }

    /// Q inside, for the driver (`k`): out, the engine left as it is.
    pub(crate) fn quit_vehicle(&mut self, k: usize) {
        // (out of a car going faster than a walk, you tumble out as fast as it, D-171)
        if self.bail(k) {
            return;
        }
        match self.players[k].mode {
            Mode::Drive { .. } => self.exit_vehicle(k),
            Mode::Beam { .. } => self.exit_beam(k),
            _ => {}
        }
    }

    /// The key turned back: the engine stops, nothing lit.
    pub(crate) fn switch_off(&mut self, car: Car, by: Option<u32>) {
        let i = self.ign_mut(car);
        i.run = Run::Off;
        i.lug = 0.0;
        self.engine_event(car, "off", json!({"by": by}));
    }

    /// The starter: on a live engine, upright, it catches (in a gear whose clutch dips, or
    /// rolling fast enough that the gear already turns it past its stall revs); in a higher gear
    /// at a crawl it pushes the car on through the gear and does not catch; a dead engine turns
    /// over and does not catch.
    pub(crate) fn crank(&mut self, car: Car, by: Option<u32>) {
        let (stall_share, _, _) = self.stall_settings();
        let gear = match car {
            Car::Jolt(slot) => self.vehs[slot].gear,
            Car::Beam(c) => self.beams[c].body.gear,
        };
        let electric = matches!(car, Car::Jolt(slot) if self.vehs[slot].file.engine.electric);
        let alive = self.engine_alive(car) && (self.tilt(car) < CUT_TILT || self.on_wheels(car));
        let (idle, _, _) = self.engine_of(car);
        let rolling = self.turned_revs(car, gear) >= stall_share * idle;
        let low = match car {
            Car::Jolt(slot) => self.vehs[slot].file.gearbox.pulls_away as i32,
            Car::Beam(_) => PULLS_AWAY,
        };
        let catches = alive && (electric || dips(gear, low) || rolling);
        let lurch = alive && !electric && !catches && gear > 0;
        self.ign_mut(car).run = Run::Cranking {
            t: 0.0,
            catches,
            lurch,
        };
        let secs = match (catches, electric) {
            (true, true) => EV_READY,
            (true, false) => CRANK_CATCH,
            _ => CRANK_FAIL,
        };
        self.engine_event(
            car,
            "crank",
            json!({"by": by, "catches": catches, "secs": secs, "ev": electric}),
        );
        // (the key on: a car with a screen in the middle of its dash welcomes its driver, D-178)
        if let (Car::Jolt(slot), true) = (car, catches) {
            self.car_welcome(slot, by);
        }
    }

    /// The engine stops by itself (`why`: "lug", "crash", "tip", "dead"): the key still on.
    pub(crate) fn stall(&mut self, car: Car, why: &str) {
        let i = self.ign_mut(car);
        if matches!(i.run, Run::Off | Run::Stalled) {
            return;
        }
        i.run = Run::Stalled;
        i.lug = 0.0;
        println!("play: a {}'s engine stalled ({why})", self.car_model(car));
        self.engine_event(car, "stall", json!({"cause": why}));
    }

    /// One tick of the lug: whether the engine stalls from it now.
    pub(crate) fn lug_tick(&mut self, car: Car, lugged: bool) -> bool {
        let i = self.ign_mut(car);
        i.lug = if lugged { i.lug + DT } else { 0.0 };
        if i.lug >= STALL_AFTER {
            self.stall(car, "lug");
            return true;
        }
        false
    }

    /// Before the world's step: every vehicle nobody drives that is not parked by the world,
    /// driven as a driver pressing nothing drives it (its engine running or not).
    pub(crate) fn engines_before(&mut self) {
        let blank = Input::default();
        // (inputs for a vehicle someone has got into since are not used, D-143)
        // (but one driving itself with someone in its seat, D-148)
        let mine: Vec<usize> = self.auto.keys().copied().collect();
        for slot in mine {
            if self
                .vehs
                .get(slot)
                .is_none_or(|v| v.driver.is_some() && v.auto_seat != AutoSeat::On)
            {
                self.auto.remove(&slot);
            }
        }
        for slot in 0..self.vehs.len() {
            // (not one taken out of the world, erased and due back, D-95)
            if (self.vehs[slot].driver.is_none() || self.vehs[slot].auto_seat == AutoSeat::On)
                && !self.vehs[slot].ign.parked
                && self.world.body(self.vehs[slot].built.chassis).is_ok()
            {
                let (mut shifted, mut grind) = (None, false);
                // (a driver of its own, D-143: its inputs this tick)
                let own = self.auto.remove(&slot);
                // (at rest and let sleep, D-168: asleep in Jolt it is not driven, its brakes held
                // as last set; awake, touched or with something near, it is driven as ever, and
                // may sleep again)
                let resting = own.is_none() && self.vehs[slot].file.chassis.sleeps;
                #[cfg(test)]
                let resting = resting && !self.sleep.off;
                if resting
                    && self
                        .world
                        .body(self.vehs[slot].built.chassis)
                        .is_ok_and(|b| !b.is_active())
                {
                    continue;
                }
                if own.is_some() {
                    self.vehs[slot].rest.driven = self.tick;
                }
                self.sleep.quiet = own.is_none();
                self.drive_with(None, slot, own.unwrap_or(blank), &mut shifted, &mut grind);
                self.sleep.quiet = false;
            }
        }
        for c in 0..self.beams.len() {
            if self.beams[c].driver.is_none() && !self.beams[c].ign.parked {
                self.drive_beam_with(None, c, blank);
            }
        }
        // (a driver's inputs are for this tick only)
        self.auto.clear();
    }

    /// After the world's step: each starter turning on (it catches, or gives up), and each
    /// running engine stopped by a crash or by lying on its side or roof.
    pub(crate) fn engines_after(&mut self) {
        let (_, crash, _) = self.stall_settings();
        let cars: Vec<Car> = (0..self.vehs.len())
            .map(Car::Jolt)
            .chain((0..self.beams.len()).map(Car::Beam))
            .collect();
        for car in cars {
            // (not a vehicle taken out of the world, erased and due back, D-95)
            if let Car::Jolt(slot) = car
                && self.world.body(self.vehs[slot].built.chassis).is_err()
            {
                continue;
            }
            // (its speed along its own floor, D-145's second step: level, the speed over the
            // ground; round a loop, along the road, as it was over the ground before)
            let flat = match car {
                Car::Jolt(slot) => {
                    let chassis = self.vehs[slot].built.chassis;
                    let up = pose(&self.world, chassis).map_or(Vec3::Y, |(_, r)| r * Vec3::Y);
                    self.world.body(chassis).map_or(0.0, |b| {
                        let v = Vec3::from(b.linear_velocity());
                        (v - up * v.dot(up)).length()
                    })
                }
                Car::Beam(c) => self.beams[c].body.velocity().with_y(0.0).length(),
            };
            let flat = if flat.is_finite() { flat } else { 0.0 };
            let electric = matches!(car, Car::Jolt(slot) if self.vehs[slot].file.engine.electric);
            let tilt = self.tilt(car);
            // (how fast it moves at all: tipped and still it cuts out at once, tipped at speed only
            // after `TIP_FOR`)
            let moving = match car {
                Car::Jolt(slot) => self
                    .world
                    .body(self.vehs[slot].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length()),
                Car::Beam(c) => self.beams[c].body.velocity().length(),
            };
            let works = self.engine_works(car);
            let (was, run) = {
                let i = self.ign_mut(car);
                i.speeds.push_back(flat);
                if i.speeds.len() > RAM_TICKS {
                    i.speeds.pop_front();
                }
                (i.speeds.iter().copied().fold(0.0, f32::max), i.run)
            };
            match run {
                Run::Cranking { t, catches, lurch } => {
                    let t = t + DT;
                    let done = match (catches, electric) {
                        (true, true) => EV_READY,
                        (true, false) => CRANK_CATCH,
                        _ => CRANK_FAIL,
                    };
                    if t < done {
                        self.ign_mut(car).run = Run::Cranking { t, catches, lurch };
                    } else if catches {
                        let i = self.ign_mut(car);
                        i.run = Run::On;
                        i.lug = 0.0;
                        self.engine_event(car, "start", json!({}));
                    } else {
                        self.ign_mut(car).run = Run::Stalled;
                        self.engine_event(car, "stall", json!({"cause": "dead"}));
                    }
                }
                Run::On => {
                    // (blown, or wrecked in a crash: it stops and nothing is lit, D-25, D-30)
                    if !works {
                        let i = self.ign_mut(car);
                        i.run = Run::Off;
                        i.lug = 0.0;
                        self.engine_event(car, "stall", json!({"cause": "dead"}));
                    } else if was - flat >= crash {
                        self.ign_mut(car).speeds.clear();
                        self.stall(car, "crash");
                    } else if tilt > CUT_TILT && !self.on_wheels(car) {
                        // (lying still, at once; at speed, once it has gone on so `TIP_FOR`, not
                        // skipping off a loop's road a moment)
                        let i = self.ign_mut(car);
                        i.tipped += DT;
                        if !(moving >= TIP_STILL) || i.tipped >= tip_for() {
                            i.tipped = 0.0;
                            self.stall(car, "tip");
                        }
                    } else {
                        self.ign_mut(car).tipped = 0.0;
                    }
                }
                Run::Off | Run::Stalled => {}
            }
        }
    }

    /// For the snapshot: each vehicle with its key on and nobody aboard to carry its dials in
    /// a player's record (its dash lit all the same): its number, speed (km/h, tenths), revs,
    /// gear and battery (D-74's byte, 255 for an engine); this section's length last.
    pub(crate) fn engines_sent(&self) -> Vec<u8> {
        let mut rows = Vec::new();
        let aboard: Vec<usize> = (0..self.players.len())
            .filter_map(|k| self.aboard(k))
            .map(|c| self.car_index(c))
            .collect();
        for slot in 0..self.vehs.len() {
            let v = &self.vehs[slot];
            if v.ign.run == Run::Off
                || aboard.contains(&slot)
                || self.world.body(v.built.chassis).is_err()
            {
                continue;
            }
            let kmh = self
                .world
                .body(v.built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
            let rpm = if v.ign.running() { v.revs } else { 0.0 };
            let batt = if v.file.engine.electric {
                v.battery.byte()
            } else {
                255
            };
            rows.push((slot, kmh, rpm, v.gear, batt));
        }
        for c in 0..self.beams.len() {
            let car = &self.beams[c];
            let veh = self.vehs.len() + c;
            if car.ign.run == Run::Off || aboard.contains(&veh) {
                continue;
            }
            let (kmh, rpm, gear, _) = self.beam_dials(c);
            rows.push((veh, kmh, rpm, gear, 255));
        }
        rows.truncate(255);
        let mut out = vec![rows.len() as u8];
        for (veh, kmh, rpm, gear, batt) in rows {
            out.extend((veh as u16).to_le_bytes());
            let kmh = if kmh.is_finite() { kmh } else { 0.0 };
            out.extend(((kmh * 10.0).clamp(0.0, 65535.0) as u16).to_le_bytes());
            out.extend((rpm.clamp(0.0, 65535.0) as u16).to_le_bytes());
            out.push(gear as i8 as u8);
            out.push(batt);
        }
        let n = out.len() as u16;
        out.extend(n.to_le_bytes());
        out
    }
}

#[cfg(test)]
impl Game {
    /// E pressed by player `k`, and a tick.
    pub(crate) fn key_press(&mut self, k: usize) {
        self.players[k].input.act += 1;
        self.step();
        // (a way in or out along a path walked to its end, D-193)
        self.settle_transits();
    }

    /// Steps until nobody is on a way in or out (D-193), at most 8 s: for the tests whose E or Q is a
    /// means and not what they measure.
    pub(crate) fn settle_transits(&mut self) {
        for _ in 0..480 {
            if self.players.iter().all(|p| p.transit.is_none()) {
                return;
            }
            self.step();
        }
    }

    /// The engine of what player `k` drives started by E, its starter waited out.
    pub(crate) fn start_up(&mut self, k: usize) {
        self.key_press(k);
        for _ in 0..((CRANK_CATCH / DT) as usize + 5) {
            self.step();
        }
    }

    /// Driver `k` out by the door: the engine switched off by E if it is on, then E looking at
    /// the door.
    pub(crate) fn out_by_door(&mut self, k: usize) {
        let Some(car) = self.driving(k) else {
            return;
        };
        if !matches!(self.ign(car).run, Run::Off | Run::Stalled) {
            self.key_press(k);
        }
        let look = self.players[k].input.look;
        self.players[k].input.look = [1.2, 0.0];
        self.key_press(k);
        self.players[k].input.look = look;
    }
}
