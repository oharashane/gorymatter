//! The car factory's assembly line (D-149; the owner, 2026-11-10: "let's make a real auto factory
//! that created cars on an assembly line, customize colors and engines and settings, and get a car
//! delivered to race track or dealership instead of it magically appearing", "the factory needs to
//! be big and used for building other contraptions", "real industrial stuff that does real physics
//! things", "i mainly want the pit stop and garages closer to the factory that creates cars").
//!
//! - **The line** runs north up the factory's floor along `LINE_X`, from the hoist at its south
//!   end to the north-west door, through which a finished car drives straight into the garage's
//!   third bay. A **carrier** (a steel skid, `CARRIER`, a body) rides a slider joint to the floor
//!   (`SliderConstraint`) whose motor is the line's drive: it pushes the carrier from station to
//!   station with no more than `CARRIER_PUSH` newtons, easing off and on (`CARRIER_ACCEL`). A car on
//!   it is held by the skid's locating pins (a fixed joint, as an assembly line's skid holds a body
//!   by its pins), from the hoist to the end, so it rides as the skid moves it.
//! - **The stations** (`STATIONS`, the carrier's middle at each):
//!   1. *The hoist*: the rolling chassis (the vehicle file's chassis and wheels, no panels) is made
//!      hanging from the hoist's spreader (`SPREADER_UNDER` under it), and the spreader, on a
//!      slider of its own whose motor pays out no faster than `HOIST_SPEED`, lowers it onto the
//!      skid; set down, it is let go and pinned.
//!   2. *The body*: two welding robots work along it, and its panels go on in primer (`PRIMER`).
//!      The vehicle files' panels are welded only when a vehicle is built
//!      (`gmat::vehicle::spawn`), so this is a swap: the car is built again where it stands with
//!      its panels, and pinned again (`swap`); measured in `tests::factory`.
//!   3. *The paint booth*: it is painted (another swap, as the auto shop's painting is, D-128).
//!   4. *The check*: its engine is started; then the pins are drawn, the door ahead opens, and it
//!      drives off the end of the skid down the ramp by its own wheels.
//! - **Delivery** (`Run`): the finished car drives itself, empty, on the road-following driver
//!   (`autodrive`, D-143) to where it was ordered for: the factory's door (it stops inside it), the
//!   pit garage (its east bay, behind the east box; by the factory until D-140's fifth addition) or
//!   a pit box (both through the pit garage's gate under the bridge, which it opens and shuts as it
//!   passes), or the dealership's showroom (its pad), by the
//!   roads the driver knows (`roads`): the town's streets and spurs out to these places. Arrived,
//!   it is parked: its engine off, its hand brake on, the key in it.
//! - **Orders** (`Job`) come from the order console by the line, the dealership's terminal and the
//!   pit garage's (`shop::order`, "factory"): a model of the build lists, a paint, and a small set of
//!   the vehicle file's numbers (`Spec`: the engine's torque, the final drive, the springs), for
//!   nothing. They wait in turn (`QUEUE_MOST`). The beam jeeps, the 18-wheeler and the motorbike are
//!   not built on the line (`pad_only`): the dealership's and the pit garage's terminals build those
//!   on their pads as before.
//!
//! Made at the first step after everything else (`make_factory`, after the works yard's machines),
//! so every body made before is made as it was. A test's game makes none unless it sets
//! `factory.on` before the first step, as the trash trucks.

use super::*;
use crate::autodrive::{Driver, Goal, Roads};
use oxijolt::{MotorSettings, MotorState, SliderConstraint, SliderConstraintSettings};

/// The line's middle along the floor (x), and the carrier's middle at each station (z): the hoist,
/// the body, the paint booth and the check, 9 m apart, south to north.
pub(crate) const LINE_X: f32 = 97.0;
pub(crate) const STATIONS: [f32; 4] = [205.5, 214.5, 223.5, 232.5];
/// The carrier: its half sizes (m), its deck's top over the floor, its mass (kg); the most its
/// drive pushes (N), its speed between stations and back empty (m/s), and how fast it eases on and
/// off (m/s²).
pub(crate) const CARRIER: [f32; 3] = [1.45, 0.1, 3.2];
pub(crate) const DECK: f32 = 0.32;
const CARRIER_MASS: f32 = 1200.0;
const CARRIER_PUSH: f32 = 30_000.0;
const CARRIER_SPEED: f32 = 0.8;
const CARRIER_BACK: f32 = 1.6;
const CARRIER_ACCEL: f32 = 0.35;
/// The ramp off the end of the skid at the last station: its length (m) down to the floor.
const RAMP_LONG: f32 = 2.4;
/// The hoist: its spreader's middle at rest over the floor (m), the chassis's middle under it, how
/// fast it pays out (m/s) and the most it holds (N); the spreader's mass (kg); how long a chassis
/// set down rests on its wheels before it is let go (s).
const HOIST_TOP: f32 = 4.2;
const SPREADER_UNDER: f32 = 0.8;
const HOIST_SPEED: f32 = 0.4;
const HOIST_PUSH: f32 = 90_000.0;
const SPREADER_MASS: f32 = 300.0;
const SET_DOWN: f32 = 1.0;
/// The time at each station (s), and when in it the swap is made.
const BODY_SECS: f32 = 9.0;
const BODY_SWAP: f32 = 3.5;
const PAINT_SECS: f32 = 10.0;
const PAINT_SWAP: f32 = 5.0;
const CHECK_SECS: f32 = 5.0;
const CRANK_AT: f32 = 1.0;
/// A car in primer, as it comes out of the body station.
pub(crate) const PRIMER: &str = "#8d9196";
/// Orders waiting at most, and a player's at most among them.
pub(crate) const QUEUE_MOST: usize = 6;
const EACH_MOST: usize = 2;
/// The cars it has built that it keeps: building another takes away the oldest nobody is in.
const KEPT_MOST: usize = 6;
/// The driver's speed out of the factory, and on the roads (m/s), and how far right of a road's
/// middle it keeps (m).
const OUT_CRUISE: f32 = 2.5;
const ROAD_CRUISE: f32 = 8.0;
const KEEP: f32 = 1.5;
/// A delivery given up: stuck this long (s), or under way this long (s).
const STUCK_MOST: f32 = 40.0;
const DELIVERY_MOST: f32 = 300.0;
/// Where a car ordered for the factory's door stops, inside it (z), and where its rear axle stands
/// when one for elsewhere has driven on north out of the door (z: its nose 6 m short of the fence
/// under the deck, what its driver stops short of; through the garage's third bay until the
/// garage moved inside the track's gates, D-140's fifth addition).
const DOOR_STOP: f32 = 239.6;
const BAY_FRONT: f32 = 262.0;
/// The parts printer west of the line between the hoist and the body station: its middle (x, z)
/// and half sizes; a part printed every `PRINT_EVERY` s down its chute onto the parts table, and
/// at most `PARTS_MOST` a car.
pub(crate) const PRINTER: [f32; 2] = [89.6, 211.5];
const PRINTER_HALF: [f32; 3] = [0.7, 1.0, 0.7];
const PRINT_EVERY: f32 = 2.5;
const PARTS_MOST: usize = 6;
/// The parts table: x0, x1, z0, z1 and its top.
const TABLE: [f32; 5] = [91.6, 93.4, 210.2, 212.8, 0.9];
/// The order console by the line: its screen's middle (it faces -x, to whoever walks up from the
/// west).
pub(crate) const CONSOLE: [f32; 3] = [LINE_X - 4.6, 1.1, STATIONS[0] + 2.0];

/// What the engine, the gearing and the springs can be: an id, what the console calls it, and
/// what it multiplies (the engine's torque, and an electric motor's power; the final drive; the
/// springs' frequency).
pub(crate) const ENGINES: [(&str, &str, f32); 4] = [
    ("economy", "economy, a fifth less torque", 0.8),
    ("stock", "stock", 1.0),
    ("sport", "sport, a quarter more torque", 1.25),
    ("race", "race, half again the torque", 1.5),
];
pub(crate) const GEARING: [(&str, &str, f32); 3] = [
    ("short", "short: quicker, lower top speed", 1.2),
    ("stock", "stock", 1.0),
    ("tall", "tall: slower away, higher top speed", 0.85),
];
pub(crate) const SPRINGS: [(&str, &str, f32); 3] = [
    ("soft", "soft", 0.8),
    ("stock", "stock", 1.0),
    ("stiff", "stiff", 1.25),
];

/// The ride height (its springs' longest, m more or less: a spring's natural length is its
/// longest in Jolt's wheels, so the car stands that much lower or higher on the same springs),
/// the tyres (their grip across, front and back, times) and the power unit (D-149's addition, the
/// factory's console alone): as it comes, a turbo diesel (its file's torque times
/// `DIESEL_TORQUE` on the dually's curve, little below its boost, its red line and shift points
/// times `DIESEL_REVS`, a flywheel `DIESEL_INERTIA` times as heavy) or an electric motor (geared
/// straight to the wheels, `electrify`).
pub(crate) const RIDE: [(&str, &str, f32); 3] = [
    ("low", "lowered 5 cm", -0.05),
    ("stock", "stock", 0.0),
    ("high", "raised 6 cm", 0.06),
];
pub(crate) const TYRES: [(&str, &str, f32); 3] = [
    ("hard", "hard: a tenth less grip", 0.9),
    ("stock", "stock", 1.0),
    ("soft", "soft: an eighth more grip", 1.12),
];
pub(crate) const POWER: [(&str, &str); 3] = [
    ("stock", "as it comes"),
    ("diesel", "turbo diesel"),
    ("electric", "electric motor"),
];
/// `POWER`'s electric motor's index.
pub(crate) fn electric_power() -> usize {
    POWER.iter().position(|p| p.0 == "electric").unwrap_or(2)
}
const DIESEL_TORQUE: f32 = 1.4;
const DIESEL_REVS: f32 = 0.65;
const DIESEL_INERTIA: f32 = 1.5;
const DIESEL_CURVE: [[f32; 2]; 5] = [[0.0, 0.3], [0.2, 0.3], [0.5, 0.8], [0.66, 1.0], [1.0, 0.8]];
/// An electric motor put in: its top rpm, its pull from a standstill against the engine's at the
/// wheels in first, and its power against the engine's at its red line (both after the game's
/// tune).
const ELECTRIC_TOP: f32 = 10_000.0;
const ELECTRIC_PULL: f32 = 0.9;
const ELECTRIC_POWER: f32 = 1.1;

/// A car's numbers as ordered: an index into each of `ENGINES`, `GEARING`, `SPRINGS`, `RIDE`,
/// `TYRES` and `POWER`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spec {
    pub(crate) engine: usize,
    pub(crate) gearing: usize,
    pub(crate) springs: usize,
    pub(crate) ride: usize,
    pub(crate) tyres: usize,
    pub(crate) power: usize,
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            engine: 1,
            gearing: 1,
            springs: 1,
            ride: 1,
            tyres: 1,
            power: 0,
        }
    }
}

/// An engine's file made an electric motor's (`POWER`'s "electric"), after the game's tune: geared
/// straight to the wheels through one reduction that gives the old top gear's speed at its red
/// line at the motor's top rpm, pulling from a standstill `ELECTRIC_PULL` of what the engine
/// pulled in first, its power `ELECTRIC_POWER` of the engine's at its red line.
pub(crate) fn electrify(file: &mut VehicleFile) {
    if file.engine.electric {
        return;
    }
    let e = &file.engine;
    let g = &file.gearbox;
    let (first, last) = (
        g.ratios.first().copied().unwrap_or(1.0),
        g.ratios.last().copied().unwrap_or(1.0),
    );
    let red = e.rpm[1].max(1000.0);
    let reduction = ELECTRIC_TOP * last * g.final_ratio / red;
    let torque = ELECTRIC_PULL * e.torque * first * g.final_ratio / reduction;
    let power = ELECTRIC_POWER * e.torque * red * std::f32::consts::TAU / 60.0 / 1000.0;
    let f = file;
    f.engine.electric = true;
    f.engine.torque = torque;
    f.engine.power = power;
    f.engine.rpm = [0.0, ELECTRIC_TOP];
    f.engine.inertia = 0.1;
    f.engine.curve.clear();
    f.engine.over_rev = 1.0;
    f.gearbox.ratios = vec![1.0];
    f.gearbox.reverse = vec![-1.0];
    f.gearbox.final_ratio = reduction;
}

impl Spec {
    /// The spec named by the console's ids (each unknown one stock).
    pub(crate) fn named(
        engine: Option<&str>,
        gearing: Option<&str>,
        springs: Option<&str>,
    ) -> Spec {
        let find = |ids: &[&str], name: Option<&str>| {
            name.and_then(|n| ids.iter().position(|i| *i == n))
                .unwrap_or(1)
        };
        Spec {
            engine: find(&ENGINES.map(|e| e.0), engine),
            gearing: find(&GEARING.map(|e| e.0), gearing),
            springs: find(&SPRINGS.map(|e| e.0), springs),
            ..Spec::default()
        }
    }

    /// This spec with the factory console's ride height, tyres and power unit named (each unknown
    /// one stock).
    pub(crate) fn with(self, ride: Option<&str>, tyres: Option<&str>, power: Option<&str>) -> Spec {
        let find = |ids: &[&str], name: Option<&str>, stock: usize| {
            name.and_then(|n| ids.iter().position(|i| *i == n))
                .unwrap_or(stock)
        };
        Spec {
            ride: find(&RIDE.map(|e| e.0), ride, 1),
            tyres: find(&TYRES.map(|e| e.0), tyres, 1),
            power: find(&POWER.map(|e| e.0), power, 0),
            ..self
        }
    }

    /// The numbers only the factory's console offers taken back to stock (an order at the
    /// dealership or the pit garage: a model and its paint).
    pub(crate) fn plain() -> Spec {
        Spec::default()
    }

    /// Its numbers on a vehicle's file (after the game's `tune`).
    pub(crate) fn apply(&self, file: &mut VehicleFile) {
        // (the power unit first, the torque's multiple on whichever it is)
        match POWER[self.power.min(POWER.len() - 1)].0 {
            "diesel" if !file.engine.electric => {
                file.engine.torque *= DIESEL_TORQUE;
                file.engine.rpm[1] *= DIESEL_REVS;
                file.engine.rpm[0] = file.engine.rpm[0].min(file.engine.rpm[1] * 0.25);
                file.engine.shift = file.engine.shift.map(|r| r * DIESEL_REVS);
                file.engine.inertia *= DIESEL_INERTIA;
                file.engine.curve = DIESEL_CURVE.to_vec();
            }
            "electric" => electrify(file),
            _ => {}
        }
        let r = RIDE[self.ride.min(RIDE.len() - 1)].2;
        let w = &mut file.wheels;
        w.suspension[1] = (w.suspension[1] + r).max(w.suspension[0] + 0.03);
        let t = TYRES[self.tyres.min(TYRES.len() - 1)].2;
        file.wheels.grip *= t;
        file.wheels.rear_grip *= t;
        let e = ENGINES[self.engine.min(ENGINES.len() - 1)].2;
        file.engine.torque *= e;
        if file.engine.electric {
            file.engine.power *= e;
        }
        file.gearbox.final_ratio *= GEARING[self.gearing.min(GEARING.len() - 1)].2;
        let s = SPRINGS[self.springs.min(SPRINGS.len() - 1)].2;
        file.wheels.frequency *= s;
        if let Some(f) = file.wheels.front_frequency.as_mut() {
            *f *= s;
        }
    }

    /// What its dash must show against the model's own (D-153's addition, the owner, of a gold
    /// electric track car from the factory: "the track car dash [was] stick shift ice, not battery
    /// electric. so looks like the factory should also reprogram the dash's boards for custom
    /// cars"): an electric motor put in (a battery and a speedometer, no rev counter), the red line
    /// as a share of the engine's (a diesel's), and the speed at that red line in its top gear as
    /// a share of the stock car's (the gearing's and a diesel's); None when its dash is the
    /// model's. `electric`: the model's own file drives an electric motor.
    pub(crate) fn dash(&self, electric: bool) -> Option<(bool, f32, f32)> {
        let power = POWER[self.power.min(POWER.len() - 1)].0;
        let ev = power == "electric" && !electric;
        let red = if power == "diesel" && !electric {
            DIESEL_REVS
        } else {
            1.0
        };
        let top = red / GEARING[self.gearing.min(GEARING.len() - 1)].2;
        (ev || (red - 1.0).abs() > 1e-3 || (top - 1.0).abs() > 1e-3).then_some((ev, red, top))
    }

    /// Whether every one is stock.
    pub(crate) fn stock(&self) -> bool {
        *self == Spec::default()
    }

    /// How a player is told it: "a sport engine, short gearing, stiff springs", the stock ones
    /// left out.
    pub(crate) fn said(&self) -> String {
        let mut out = Vec::new();
        if self.engine != 1 {
            out.push(format!("a {} engine", ENGINES[self.engine].0));
        }
        if self.gearing != 1 {
            out.push(format!("{} gearing", GEARING[self.gearing].0));
        }
        if self.springs != 1 {
            out.push(format!("{} springs", SPRINGS[self.springs].0));
        }
        if self.ride != 1 {
            out.push(RIDE[self.ride].1.to_string());
        }
        if self.tyres != 1 {
            out.push(format!("{} tyres", TYRES[self.tyres].0));
        }
        if self.power != 0 {
            out.push(format!("its {} fitted", POWER[self.power].1));
        }
        out.join(", ")
    }
}

/// Where a car goes once it is built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place {
    /// It stops inside the factory's north-west door.
    Factory,
    /// The pit garage's east bay, inside the track's gates (by the factory until D-140's fifth
    /// addition).
    Garage,
    /// The east pit box in the pit lane under the bridge.
    Pits,
    /// The dealership's showroom, on its pad.
    Dealer,
}

/// The places as the console has them: an id, what it calls it.
pub(crate) const PLACES: [(Place, &str, &str); 4] = [
    (Place::Factory, "factory", "the factory's door"),
    (Place::Garage, "garage", "the pit garage"),
    (Place::Pits, "pits", "a pit box"),
    (Place::Dealer, "dealer", "the dealership"),
];

impl Place {
    pub(crate) fn id(self) -> &'static str {
        PLACES
            .iter()
            .find(|p| p.0 == self)
            .map_or("factory", |p| p.1)
    }
    pub(crate) fn name(self) -> &'static str {
        PLACES.iter().find(|p| p.0 == self).map_or("", |p| p.2)
    }
    pub(crate) fn named(id: &str) -> Option<Place> {
        PLACES.iter().find(|p| p.1 == id).map(|p| p.0)
    }
}

/// An order: who, what, in what paint, with what numbers, for where, and when it was placed.
#[derive(Clone, Debug)]
pub(crate) struct Job {
    pub(crate) by: u32,
    pub(crate) model: &'static str,
    pub(crate) name: &'static str,
    pub(crate) paint: Option<String>,
    pub(crate) spec: Spec,
    pub(crate) to: Place,
    pub(crate) placed: u64,
}

/// Where the line is with the car on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stage {
    /// Nothing on it, the carrier at the hoist.
    Idle,
    /// The chassis hung on the hoist and coming down onto the skid.
    Hoist,
    /// The carrier moving to station `n`.
    To(usize),
    Body,
    Paint,
    Check,
    /// Its pins drawn, the car driving off the end.
    Off,
    /// The carrier going back to the hoist empty.
    Back,
}

/// The line as made.
pub(crate) struct Line {
    pub(crate) carrier: BodyId,
    pub(crate) slide: ConstraintId<SliderConstraint>,
    pub(crate) ramp: BodyId,
    pub(crate) spreader: BodyId,
    pub(crate) hoist: ConstraintId<SliderConstraint>,
    clamp: Option<ConstraintId<FixedConstraint>>,
    pin: Option<ConstraintId<FixedConstraint>>,
    /// The robots' parts: each robot's objects (its upper arm, its forearm and torch) and where its
    /// shoulder stands, and which side of the line it stands (1 east, -1 west).
    robots: Vec<([usize; 2], Vec3, f32)>,
    /// The stack light at the check: its three lamps' objects (red, amber, green).
    lamps: [usize; 3],
    pub(crate) stage: Stage,
    /// Seconds in this stage.
    pub(crate) t: f32,
    pub(crate) job: Option<Job>,
    pub(crate) slot: Option<usize>,
    /// The tick the job came onto the line, and its hoist's drop (m) for this chassis.
    began: u64,
    drop: f32,
    /// The carrier's drive as last asked (m/s), and its spreader's.
    v: f32,
    hv: f32,
    /// Whether this stage's swap is made, and whether the car is set down on the skid.
    swapped: bool,
    set: Option<f32>,
    /// The last progress sent to the page (percent), and the tick.
    told: (u32, u64),
    /// The parts printer (D-149's addition): the parts still to print for this car (each one's
    /// half sizes), the parts printed lying on the table (objects), when it last printed (the
    /// stage's clock: s), and its window's glow while it prints (an object).
    to_print: Vec<[f32; 3]>,
    pub(crate) parts: Vec<usize>,
    printed_at: f32,
    glow: usize,
}

/// A car driving itself to where it was ordered for.
pub(crate) struct Run {
    pub(crate) job: Job,
    pub(crate) slot: usize,
    pub(crate) driver: Driver,
    /// Its legs (goals in turn, each with its speed), and which it is on.
    legs: Vec<(Goal, f32)>,
    leg: usize,
    /// The tick it left the line; seconds stuck.
    pub(crate) left: u64,
    /// The gates it opened, to shut once it is past (`gates` index, and where it must get past).
    opened: Vec<usize>,
}

/// What a finished job did, for the tests and the log: the model, where to, the ticks it was
/// placed, came onto the line, rolled off it, and arrived (none: given up or taken).
#[derive(Clone, Debug)]
pub(crate) struct Done {
    pub(crate) model: &'static str,
    pub(crate) to: Place,
    pub(crate) placed: u64,
    pub(crate) began: u64,
    pub(crate) rolled: u64,
    pub(crate) arrived: Option<u64>,
    pub(crate) slot: usize,
}

/// The factory: its line, its orders, its deliveries, the cars it has built.
#[derive(Default)]
pub(crate) struct Factory {
    /// Whether the game makes it at all: a server does; a test's game only if it sets this.
    pub(crate) on: bool,
    pub(crate) line: Option<Line>,
    pub(crate) queue: VecDeque<Job>,
    pub(crate) runs: Vec<Run>,
    pub(crate) roads: Roads,
    pub(crate) kept: Vec<usize>,
    pub(crate) done: Vec<Done>,
    /// The console's static body.
    pub(crate) console: Option<BodyId>,
    /// The job rolling off now, for `done` (its began and rolled ticks).
    pub(crate) rolling: Option<(u64, u64)>,
}

/// What the dealership's and the pit garage's terminals still build on their pads at once, not the
/// line: the beam jeeps (their beam frames are not a vehicle file's panels to put on), the
/// 18-wheeler (22 m long with its trailer) and the motorbike (a rider alone keeps it up: off the
/// skid it falls over, and it cannot ride itself anywhere).
pub(crate) fn pad_only(model: &str) -> bool {
    // (and the stretch limo, two vehicles welded at the middle, D-155: made whole on the pad)
    crate::beamcar::BEAM_MODELS.contains(&model)
        || model == "semi"
        || model == "motorbike"
        || model == crate::limo::FRONT
}

/// The models the line builds: the dealership's list and the pit garage's (`shop`), but those
/// built on the pads (`pad_only`), each once.
pub(crate) fn line_models() -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&str, &str)> = Vec::new();
    for &(m, name) in crate::shop::PIT_MODELS
        .iter()
        .chain(crate::shop::SHOP_MODELS.iter())
    {
        if pad_only(m) {
            continue;
        }
        if !out.iter().any(|o| o.0 == m) {
            out.push((m, name));
        }
    }
    out
}

/// Whether a car of `model` can drive itself to a place: not a bike, which a rider alone keeps up.
pub(crate) fn delivers(file: &VehicleFile) -> bool {
    file.kind != "bike"
}

/// The roads a delivery knows: the town's streets; a spur from the junction of the north-east
/// main street and the town's last street north up that street to the band before the bridge, east
/// along it to the pit garage's gate and on toward the factory's door, and from the gate north to
/// the pit lane and west along it to the east box (and the pit garage behind it); and a spur
/// from the junction of the north-west main street and the town's last street north to the
/// dealership's showroom's door.
pub(crate) fn roads(c: &city::City) -> Roads {
    let mut r = Roads::town(c);
    let n = c.streets.len();
    if n < 4 {
        return r;
    }
    let half = city::STREET / 2.0;
    let last = c.streets[n - 1];
    let node = |i: usize, j: usize| i * n + j;
    // (the band's middle between the garage's front and the fence under the deck)
    let band = BAND_Z;
    let ne = node(2, n - 1);
    let up = r.spur(ne, &[Vec3::new(c.streets[2], 0.0, band)], half);
    let pad = r.spur(up, &[Vec3::new(PIT_GATE_X, 0.0, band)], 4.9);
    r.spur(pad, &[Vec3::new(LINE_X + 1.5, 0.0, band)], 4.9);
    let lane = r.spur(pad, &[Vec3::new(PIT_GATE_X, 0.0, PIT_LANE_Z)], 6.0);
    r.spur(lane, &[Vec3::new(PIT_LANE_WEST, 0.0, PIT_LANE_Z)], 6.0);
    let nw = node(1, n - 1);
    let _ = last;
    let door = r.spur(nw, &[Vec3::new(c.streets[1], 0.0, DEALER_Z)], half);
    r.spur(door, &[Vec3::new(DEALER_DOOR_X, 0.0, DEALER_Z)], 3.5);
    r
}

/// The band before the bridge (z), the pit garage's gate (x), the pit lane's middle (z) and where
/// a delivery turns off it into the east box (x), the box's middle; the dealership's door's middle
/// (z) and its forecourt (x), and the pad inside.
const BAND_Z: f32 = 267.9;
const PIT_GATE_X: f32 = 79.0;
const PIT_LANE_Z: f32 = 301.0;
const PIT_LANE_WEST: f32 = 30.0;
const PIT_BOX: [f32; 2] = [18.5, 292.5];
/// Where in the pit garage's east bay a car ordered for the garage stops, its rear axle (x, z; it
/// drives in nose first from the lane, its nose 5 m short of the bay's back wall): the garage
/// behind the boxes inside the track's gates since D-140's fifth addition, come into from the pit
/// lane past the east box (it stood by the factory, its third bay reached from the factory's door).
const GARAGE_BAY: [f32; 2] = [15.8, 287.0];
const DEALER_Z: f32 = 152.0;
const DEALER_DOOR_X: f32 = -54.0;
const DEALER_PAD: [f32; 2] = [-66.0, 152.0];

impl Game {
    // ------------------------------------------------------------ making it
    /// The line and the console (see the module's note), at the first step after everything else.
    pub(crate) fn make_factory(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_FACTORY=1` leaves it out, for comparing what it costs)
        if std::env::var_os("PLAY_NO_FACTORY").is_some()
            || !self.factory.on
            || self.city.outskirts.is_none()
            || self.city.pits.is_none()
        {
            return Ok(());
        }
        self.factory.roads = roads(&self.city);
        let x = LINE_X;
        let [s0, s1, s2, s3] = STATIONS;
        let floor = 0.0;
        let steel = json!({"s": "metal"});
        let hazard = json!({"s": "hazard"});
        let dark = json!({"hex": "#2b2e33"});
        // the rails it rides on, and the walkway's lines either side (drawn: a skid's rails stand
        // proud of the floor by a few centimetres)
        let (rz0, rz1) = (s0 - CARRIER[2] - 0.6, s3 + CARRIER[2] + 0.2);
        let mut rails = Vec::new();
        for side in [-1.0f32, 1.0] {
            rails.push(Vis {
                kind: "box",
                dims: [0.08, 0.06, (rz1 - rz0) / 2.0],
                at: Vec3::new(side * 1.05, 0.06, 0.0),
                rot: Quat::IDENTITY,
                colour: steel.clone(),
            });
            rails.push(Vis {
                kind: "box",
                dims: [0.05, 0.006, (rz1 - rz0 + 3.0) / 2.0],
                at: Vec3::new(side * 3.7, 0.026, 1.0),
                rot: Quat::IDENTITY,
                colour: hazard.clone(),
            });
        }
        let mut z = rz0 + 0.4;
        while z < rz1 {
            rails.push(Vis {
                kind: "box",
                dims: [1.25, 0.025, 0.1],
                at: Vec3::new(0.0, 0.025, z - (rz0 + rz1) / 2.0),
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            });
            z += 1.5;
        }
        let id = self.add_obj(None, None, rails);
        self.objs[id].fixed = Some((Vec3::new(x, floor, (rz0 + rz1) / 2.0), Quat::IDENTITY));
        // the carrier on its slider, its drive the slider's motor
        let carrier_at = Vec3::new(x, DECK - CARRIER[1], s0);
        let carrier = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::from(CARRIER))?,
            &BodySettings::new_dynamic()
                .position(v3(carrier_at))
                .mass(CARRIER_MASS)
                .friction(0.9)
                .allow_sleeping(false),
        )?;
        let mut deck = vec![Vis {
            kind: "box",
            dims: CARRIER,
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: dark.clone(),
        }];
        for side in [-1.0f32, 1.0] {
            deck.push(Vis {
                kind: "box",
                dims: [0.1, CARRIER[1] + 0.005, CARRIER[2]],
                at: Vec3::new(side * (CARRIER[0] - 0.1), 0.0, 0.0),
                rot: Quat::IDENTITY,
                colour: hazard.clone(),
            });
            for end in [-1.0f32, 1.0] {
                // (its locating pins' blocks)
                deck.push(Vis {
                    kind: "box",
                    dims: [0.12, 0.06, 0.12],
                    at: Vec3::new(side * 0.6, CARRIER[1] + 0.06, end * 1.2),
                    rot: Quat::IDENTITY,
                    colour: steel.clone(),
                });
            }
        }
        let obj = self.add_obj(Some(carrier), None, deck);
        self.objs[obj].mat = "metal";
        let along = s3 - s0;
        let slide = self.world.create_constraint(
            self.ground,
            carrier,
            &SliderConstraintSettings::new(v3(carrier_at), Vec3::Z.into(), Vec3::Y.into())
                .limits(-0.05, along + 0.05),
        )?;
        if let Ok(mut s) = self.world.constraint_mut(slide) {
            let _ = s.set_motor_settings(
                MotorSettings::default().force_limits(-CARRIER_PUSH, CARRIER_PUSH),
            );
            let _ = s.set_target_velocity(0.0);
            s.set_motor_state(MotorState::Velocity);
        }
        // the ramp off the skid's end at the last station, down to the floor
        let ramp_z = s3 + CARRIER[2] + 0.05;
        let hx = CARRIER[0];
        let side = [[0.0, DECK], [RAMP_LONG, 0.0], [0.0, 0.0]];
        let points: Vec<oxijolt::Vec3> = side
            .iter()
            .flat_map(|&[z, y]| [Vec3::new(hx, y, z), Vec3::new(-hx, y, z)])
            .map(Into::into)
            .collect();
        let ramp = self.world.create_body(
            &Shape::new_convex_hull(&points)?,
            &BodySettings::new_static()
                .position(RVec3::new(x, floor, ramp_z))
                .friction(0.9),
        )?;
        let a = (DECK / RAMP_LONG).atan();
        let len = (DECK * DECK + RAMP_LONG * RAMP_LONG).sqrt();
        let id = self.add_obj(
            None,
            None,
            vec![Vis {
                kind: "box",
                dims: [hx, 0.04, len / 2.0],
                at: Vec3::new(0.0, DECK / 2.0 - 0.04, RAMP_LONG / 2.0),
                rot: Quat::from_rotation_x(a),
                colour: steel.clone(),
            }],
        );
        self.objs[id].fixed = Some((Vec3::new(x, floor, ramp_z), Quat::IDENTITY));
        // the hoist: a portal frame over the first station, its spreader on a slider under the beam
        let beam_y = HOIST_TOP + 1.3;
        let frame = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(3.6, 0.2, 0.25))?,
            &BodySettings::new_static()
                .position(RVec3::new(x, beam_y, s0))
                .friction(0.6),
        )?;
        for side in [-1.0f32, 1.0] {
            self.world.create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.18, beam_y / 2.0, 0.18))?,
                &BodySettings::new_static()
                    .position(RVec3::new(x + side * 3.4, beam_y / 2.0, s0))
                    .friction(0.6),
            )?;
        }
        let yellow = json!({"hex": "#e0a41c"});
        let mut portal = vec![Vis {
            kind: "box",
            dims: [3.6, 0.2, 0.25],
            at: Vec3::new(0.0, beam_y, 0.0),
            rot: Quat::IDENTITY,
            colour: yellow.clone(),
        }];
        for side in [-1.0f32, 1.0] {
            portal.push(Vis {
                kind: "box",
                dims: [0.18, beam_y / 2.0, 0.18],
                at: Vec3::new(side * 3.4, beam_y / 2.0, 0.0),
                rot: Quat::IDENTITY,
                colour: yellow.clone(),
            });
        }
        // (its winch's drum on the beam)
        portal.push(Vis {
            kind: "cyl",
            dims: [0.5, 0.3, 0.0],
            at: Vec3::new(0.0, beam_y + 0.45, 0.0),
            rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            colour: dark.clone(),
        });
        let id = self.add_obj(None, None, portal);
        self.objs[id].fixed = Some((Vec3::new(x, floor, s0), Quat::IDENTITY));
        self.objs[id].mat = "metal";
        let spread_at = Vec3::new(x, HOIST_TOP, s0);
        let spreader = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.9, 0.08, 1.6))?,
            &BodySettings::new_dynamic()
                .position(v3(spread_at))
                .mass(SPREADER_MASS)
                .sensor(true)
                .allow_sleeping(false),
        )?;
        let mut sp = vec![Vis {
            kind: "box",
            dims: [0.9, 0.08, 1.6],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: yellow,
        }];
        // (its cable up to the drum, and its four chains down to the chassis)
        sp.push(Vis {
            kind: "cyl",
            dims: [1.6, 0.03, 0.0],
            at: Vec3::new(0.0, 1.6, 0.0),
            rot: Quat::IDENTITY,
            colour: dark.clone(),
        });
        for (cx, cz) in [(0.7, 1.3), (-0.7, 1.3), (0.7, -1.3), (-0.7, -1.3)] {
            sp.push(Vis {
                kind: "cyl",
                dims: [0.32, 0.02, 0.0],
                at: Vec3::new(cx, -0.4, cz),
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            });
        }
        let obj = self.add_obj(Some(spreader), None, sp);
        self.objs[obj].mat = "metal";
        let hoist = self.world.create_constraint(
            frame,
            spreader,
            &SliderConstraintSettings::new(v3(spread_at), Vec3::NEG_Y.into(), Vec3::Z.into())
                .limits(-0.02, HOIST_TOP - 0.3),
        )?;
        if let Ok(mut s) = self.world.constraint_mut(hoist) {
            let _ = s
                .set_motor_settings(MotorSettings::default().force_limits(-HOIST_PUSH, HOIST_PUSH));
            let _ = s.set_target_velocity(0.0);
            s.set_motor_state(MotorState::Velocity);
        }
        // the body station's two welding robots, a base on the floor each side, their arms drawn
        let mut robots = Vec::new();
        for side in [-1.0f32, 1.0] {
            let base = Vec3::new(x + side * 3.0, floor, s1);
            self.world.create_body(
                &Shape::new_cylinder(0.5, 0.35)?,
                &BodySettings::new_static()
                    .position(v3(base + Vec3::Y * 0.5))
                    .friction(0.6),
            )?;
            let orange = json!({"hex": "#e8601c"});
            let id = self.add_obj(
                None,
                None,
                vec![
                    Vis {
                        kind: "cyl",
                        dims: [0.5, 0.35, 0.0],
                        at: Vec3::new(0.0, 0.5, 0.0),
                        rot: Quat::IDENTITY,
                        colour: dark.clone(),
                    },
                    Vis {
                        kind: "box",
                        dims: [0.22, 0.25, 0.22],
                        at: Vec3::new(0.0, 1.2, 0.0),
                        rot: Quat::IDENTITY,
                        colour: orange.clone(),
                    },
                ],
            );
            self.objs[id].fixed = Some((base, Quat::IDENTITY));
            let upper = self.add_obj(
                None,
                None,
                vec![Vis {
                    kind: "box",
                    dims: [0.12, 0.12, 0.6],
                    at: Vec3::new(0.0, 0.0, 0.6),
                    rot: Quat::IDENTITY,
                    colour: orange.clone(),
                }],
            );
            let fore = self.add_obj(
                None,
                None,
                vec![
                    Vis {
                        kind: "box",
                        dims: [0.09, 0.09, 0.5],
                        at: Vec3::new(0.0, 0.0, 0.5),
                        rot: Quat::IDENTITY,
                        colour: orange,
                    },
                    Vis {
                        kind: "cyl",
                        dims: [0.12, 0.04, 0.0],
                        at: Vec3::new(0.0, 0.0, 1.05),
                        rot: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                        colour: json!({"glow": "#9fd8ff"}),
                    },
                ],
            );
            robots.push(([upper, fore], base + Vec3::Y * 1.45, side));
        }
        // the paint booth round the third station: two walls and a roof, white, lit inside
        let (bz0, bz1) = (s2 - 4.0, s2 + 4.0);
        let (inner, thick, high) = (2.0, 0.2, 3.8);
        let white = json!({"hex": "#dfe3e6"});
        let mut booth = Vec::new();
        for side in [-1.0f32, 1.0] {
            let cx = side * (inner + thick / 2.0);
            self.world.create_body(
                &Shape::new_box(oxijolt::Vec3::new(
                    thick / 2.0,
                    high / 2.0,
                    (bz1 - bz0) / 2.0,
                ))?,
                &BodySettings::new_static()
                    .position(RVec3::new(x + cx, high / 2.0, s2))
                    .friction(0.6),
            )?;
            booth.push(Vis {
                kind: "box",
                dims: [thick / 2.0, high / 2.0, (bz1 - bz0) / 2.0],
                at: Vec3::new(cx, high / 2.0, 0.0),
                rot: Quat::IDENTITY,
                colour: white.clone(),
            });
            // (a window along each wall, and a lamp strip inside it under the roof)
            booth.push(Vis {
                kind: "box",
                dims: [thick / 2.0 + 0.01, 0.35, (bz1 - bz0) / 2.0 - 1.0],
                at: Vec3::new(cx, 1.6, 0.0),
                rot: Quat::IDENTITY,
                colour: json!({"glass": true}),
            });
            booth.push(Vis {
                kind: "box",
                dims: [0.06, 0.04, (bz1 - bz0) / 2.0 - 0.4],
                at: Vec3::new(side * (inner - 0.1), high - 0.15, 0.0),
                rot: Quat::IDENTITY,
                colour: json!({"glow": "#f4f8ff"}),
            });
        }
        self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(inner + thick, 0.08, (bz1 - bz0) / 2.0))?,
            &BodySettings::new_static()
                .position(RVec3::new(x, high + 0.08, s2))
                .friction(0.6),
        )?;
        booth.push(Vis {
            kind: "box",
            dims: [inner + thick, 0.08, (bz1 - bz0) / 2.0],
            at: Vec3::new(0.0, high + 0.08, 0.0),
            rot: Quat::IDENTITY,
            colour: white,
        });
        let id = self.add_obj(None, None, booth);
        self.objs[id].fixed = Some((Vec3::new(x, floor, s2), Quat::IDENTITY));
        self.objs[id].mat = "metal";
        // the check's stack light on its post east of the line: red, amber, green
        let post_at = Vec3::new(x + 2.9, floor, s3 + 1.5);
        self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.06, 1.2, 0.06))?,
            &BodySettings::new_static()
                .position(v3(post_at + Vec3::Y * 1.2))
                .friction(0.6),
        )?;
        let id = self.add_obj(
            None,
            None,
            vec![Vis {
                kind: "box",
                dims: [0.06, 1.2, 0.06],
                at: Vec3::new(0.0, 1.2, 0.0),
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            }],
        );
        self.objs[id].fixed = Some((post_at, Quat::IDENTITY));
        let mut lamps = [0usize; 3];
        for (k, l) in lamps.iter_mut().enumerate() {
            *l = self.add_obj(None, None, lamp_vis(k, false));
            self.objs[*l].fixed = Some((
                post_at + Vec3::Y * (2.55 + 0.22 * (2 - k) as f32),
                Quat::IDENTITY,
            ));
        }
        // the lamps' hangers up to the trusses (their lamps are the town's lights)
        let mut hangers = Vec::new();
        for (lx, y, lz, _, _) in crate::factory::lamps() {
            let top = city::TRUSS_FOOT;
            hangers.push(Vis {
                kind: "box",
                dims: [0.03, (top - y - 0.12) / 2.0, 0.03],
                at: Vec3::new(lx, (top + y + 0.12) / 2.0, lz),
                rot: Quat::IDENTITY,
                colour: steel.clone(),
            });
            hangers.push(Vis {
                kind: "box",
                dims: [0.55, 0.05, 0.25],
                at: Vec3::new(lx, y + 0.17, lz),
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            });
        }
        let id = self.add_obj(None, None, hangers);
        self.objs[id].fixed = Some((Vec3::ZERO, Quat::IDENTITY));
        // the parts printer (D-149's addition; the owner: "see if you can simulate a supply shelf
        // full of parts that the assembly line uses to assemble the cars instead of just appearing
        // (could be a box that 3d prints parts based on orders from the line)"): a cabinet west of
        // the line, a chute from its hatch down to the parts table by the body station
        let glow = self.make_printer()?;
        // the order console by the line's start, its screen to the west
        let c = Vec3::from(CONSOLE);
        let foot = Vec3::new(c.x, floor, c.z);
        let console = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.12, 0.55, 0.3))?,
            &BodySettings::new_static()
                .position(v3(foot + Vec3::Y * 0.55))
                .friction(0.6),
        )?;
        let tilt = Quat::from_rotation_z(0.45);
        let id = self.add_obj(
            None,
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: [0.12, 0.55, 0.3],
                    at: Vec3::new(0.0, 0.55, 0.0),
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                },
                Vis {
                    kind: "box",
                    dims: [0.06, 0.24, 0.38],
                    at: Vec3::new(0.0, 1.15, 0.0),
                    rot: tilt,
                    colour: dark,
                },
                Vis {
                    kind: "box",
                    dims: [0.01, 0.2, 0.33],
                    at: Vec3::new(-0.065, 1.15, 0.0),
                    rot: tilt,
                    colour: json!({"glow": "#5fd0ff"}),
                },
            ],
        );
        self.objs[id].fixed = Some((foot, Quat::IDENTITY));
        self.factory.console = Some(console);
        self.factory.line = Some(Line {
            carrier,
            slide,
            ramp,
            spreader,
            hoist,
            clamp: None,
            pin: None,
            robots,
            lamps,
            stage: Stage::Idle,
            t: 0.0,
            job: None,
            slot: None,
            began: 0,
            drop: 0.0,
            v: 0.0,
            hv: 0.0,
            swapped: false,
            set: None,
            told: (u32::MAX, 0),
            to_print: Vec::new(),
            parts: Vec::new(),
            printed_at: f32::NEG_INFINITY,
            glow,
        });
        self.pose_robots(0.0, false);
        println!("play: the factory's line, its hoist, its booth and its console made");
        Ok(())
    }

    /// The parts printer, its chute and the parts table (static bodies, drawn): its window's glow.
    fn make_printer(&mut self) -> Result<usize, Box<dyn std::error::Error>> {
        let [px, pz] = PRINTER;
        let [hx, hy, hz] = PRINTER_HALF;
        let dark = json!({"hex": "#2b2e33"});
        let white = json!({"hex": "#d8dde2"});
        self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(hx, hy, hz))?,
            &BodySettings::new_static()
                .position(RVec3::new(px, hy, pz))
                .friction(0.6),
        )?;
        let id = self.add_obj(
            None,
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: [hx, hy, hz],
                    at: Vec3::new(0.0, hy, 0.0),
                    rot: Quat::IDENTITY,
                    colour: white.clone(),
                },
                // (its hatch on the east face, its window above it, its feed hoppers on top)
                Vis {
                    kind: "box",
                    dims: [0.02, 0.18, 0.5],
                    at: Vec3::new(hx + 0.01, 1.55, 0.0),
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                },
                Vis {
                    kind: "box",
                    dims: [0.02, 0.22, 0.45],
                    at: Vec3::new(hx + 0.01, 1.95, 0.0),
                    rot: Quat::IDENTITY,
                    colour: json!({"glass": true}),
                },
                Vis {
                    kind: "cyl",
                    dims: [0.3, 0.2, 0.0],
                    at: Vec3::new(-0.3, 2.3, -0.3),
                    rot: Quat::IDENTITY,
                    colour: json!({"hex": "#e0a41c"}),
                },
                Vis {
                    kind: "cyl",
                    dims: [0.3, 0.2, 0.0],
                    at: Vec3::new(-0.3, 2.3, 0.3),
                    rot: Quat::IDENTITY,
                    colour: json!({"hex": "#1f5fbf"}),
                },
            ],
        );
        self.objs[id].fixed = Some((Vec3::new(px, 0.0, pz), Quat::IDENTITY));
        self.objs[id].mat = "metal";
        let glow = self.add_obj(
            None,
            None,
            vec![Vis {
                kind: "box",
                dims: [0.015, 0.2, 0.42],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"glow": "#ffb23a"}),
            }],
        );
        self.objs[glow].fixed = Some((Vec3::splat(f32::NAN), Quat::IDENTITY));
        // the chute from the hatch down onto the table, slick steel, with low sides
        let [tx0, tx1, tz0, tz1, top] = TABLE;
        let (a, b) = (
            Vec3::new(px + hx, 1.45, pz),
            Vec3::new(tx0 + 0.05, top + 0.02, pz),
        );
        let d = b - a;
        let tilt = Quat::from_rotation_z(d.y.atan2(d.x));
        let mid = (a + b) / 2.0;
        let half = [d.length() / 2.0, 0.03, 0.5];
        self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::from(half))?,
            &BodySettings::new_static()
                .position(v3(mid))
                .rotation(tilt.into())
                .friction(0.05),
        )?;
        let mut chute = vec![Vis {
            kind: "box",
            dims: half,
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({"s": "metal"}),
        }];
        for side in [-1.0f32, 1.0] {
            chute.push(Vis {
                kind: "box",
                dims: [half[0], 0.08, 0.02],
                at: Vec3::new(0.0, 0.08, side * 0.5),
                rot: Quat::IDENTITY,
                colour: json!({"s": "metal"}),
            });
        }
        let id = self.add_obj(None, None, chute);
        self.objs[id].fixed = Some((mid, tilt));
        // the table: its top on four legs, a lip round its far sides
        let (cx, cz) = ((tx0 + tx1) / 2.0, (tz0 + tz1) / 2.0);
        let (thx, thz) = ((tx1 - tx0) / 2.0, (tz1 - tz0) / 2.0);
        self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(thx, top / 2.0, thz))?,
            &BodySettings::new_static()
                .position(RVec3::new(cx, top / 2.0, cz))
                .friction(0.6),
        )?;
        let mut table = vec![Vis {
            kind: "box",
            dims: [thx, 0.04, thz],
            at: Vec3::new(0.0, top - 0.04, 0.0),
            rot: Quat::IDENTITY,
            colour: dark.clone(),
        }];
        for (lx, lz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            table.push(Vis {
                kind: "box",
                dims: [0.04, (top - 0.08) / 2.0, 0.04],
                at: Vec3::new(lx * (thx - 0.06), (top - 0.08) / 2.0, lz * (thz - 0.06)),
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            });
        }
        let lips = [
            ([0.03, 0.08, thz], Vec3::new(thx - 0.03, top + 0.08, 0.0)),
            ([thx, 0.08, 0.03], Vec3::new(0.0, top + 0.08, -thz + 0.03)),
            ([thx, 0.08, 0.03], Vec3::new(0.0, top + 0.08, thz - 0.03)),
        ];
        for (h, at) in lips {
            self.world.create_body(
                &Shape::new_box(oxijolt::Vec3::from(h))?,
                &BodySettings::new_static()
                    .position(v3(Vec3::new(cx, 0.0, cz) + at))
                    .friction(0.6),
            )?;
            table.push(Vis {
                kind: "box",
                dims: h,
                at,
                rot: Quat::IDENTITY,
                colour: json!({"hex": "#e0a41c"}),
            });
        }
        let id = self.add_obj(None, None, table);
        self.objs[id].fixed = Some((Vec3::new(cx, 0.0, cz), Quat::IDENTITY));
        Ok(glow)
    }

    /// The parts a car of `file` takes off the printer: its biggest panels, plates of their size
    /// (the two longest sides, no longer than the chute takes), `PARTS_MOST` at most.
    fn parts_of(file: &VehicleFile) -> Vec<[f32; 3]> {
        let mut sizes: Vec<[f32; 2]> = file
            .panels
            .iter()
            .map(|p| {
                let mut d = p.size;
                d.sort_by(|a, b| b.total_cmp(a));
                [d[0], d[1]]
            })
            .collect();
        sizes.sort_by(|a, b| (b[0] * b[1]).total_cmp(&(a[0] * a[1])));
        sizes
            .into_iter()
            .take(PARTS_MOST)
            .map(|[a, b]| [a.clamp(0.3, 1.4) / 2.0, 0.025, b.clamp(0.2, 0.85) / 2.0])
            .collect()
    }

    /// The printer at work: the next part out of its hatch every `PRINT_EVERY` s while the car
    /// comes onto the line, down the chute onto the table (a body: it slides as a steel plate
    /// does); its window lit while it prints.
    fn printer_tick(&mut self) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let printing = matches!(l.stage, Stage::Hoist | Stage::To(1)) && !l.to_print.is_empty();
        let glow = l.glow;
        let at_glow = Vec3::new(PRINTER[0] + PRINTER_HALF[0] + 0.03, 1.95, PRINTER[1]);
        if let Some(o) = self.objs.get_mut(glow) {
            o.fixed = Some(if printing {
                (at_glow, Quat::IDENTITY)
            } else {
                (Vec3::splat(f32::NAN), Quat::IDENTITY)
            });
        }
        let now = self.tick as f32 * DT;
        if !printing || now - l.printed_at < PRINT_EVERY {
            return;
        }
        let half = self.factory.line.as_mut().unwrap().to_print.remove(0);
        let at = Vec3::new(
            PRINTER[0] + PRINTER_HALF[0] + half[0] + 0.02,
            1.62,
            PRINTER[1],
        );
        let made = Shape::new_box(oxijolt::Vec3::from(half)).and_then(|shape| {
            Ok(self.world.create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .linear_velocity(oxijolt::Vec3::new(0.6, 0.0, 0.0))
                    .mass(6.0)
                    .friction(0.3),
            ))
        });
        match made {
            Ok(Ok(body)) => {
                let id = self.add_obj(
                    Some(body),
                    None,
                    vec![Vis {
                        kind: "box",
                        dims: half,
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"hex": PRIMER}),
                    }],
                );
                self.objs[id].mat = "metal";
                let l = self.factory.line.as_mut().unwrap();
                l.parts.push(id);
                l.printed_at = now;
                self.event("repair", at, json!({"veh": null}));
            }
            Ok(Err(e)) => eprintln!("play: the factory's printer: {e}"),
            Err(e) => eprintln!("play: the factory's printer: {e}"),
        }
    }

    /// One printed part taken off the table and used (a weld's sparks where it lay): whether any
    /// was left.
    fn use_part(&mut self) -> bool {
        let Some(l) = self.factory.line.as_mut() else {
            return false;
        };
        if l.parts.is_empty() {
            return false;
        }
        let id = l.parts.remove(0);
        let at = self.objs[id].body.map(|b| self.body_at(b));
        self.remove_obj(id);
        if let Some(at) = at {
            self.event("repair", at, json!({"veh": null}));
        }
        true
    }

    // ------------------------------------------------------------ orders
    /// An order placed at a console by player `id`: queued, or why not.
    pub(crate) fn factory_order(&mut self, id: u32, job: Job) -> Result<String, String> {
        if self.factory.line.is_none() {
            return Err("The factory's line isn't running.".into());
        }
        if self.factory.queue.len() >= QUEUE_MOST {
            return Err("The line has six orders waiting: try again in a few minutes.".into());
        }
        let mine = self.factory.queue.iter().filter(|j| j.by == id).count()
            + self
                .factory
                .line
                .as_ref()
                .and_then(|l| l.job.as_ref())
                .map_or(0, |j| (j.by == id) as usize);
        if mine >= EACH_MOST {
            return Err("You've two cars on order already: wait for one.".into());
        }
        let ahead = self.factory.queue.len()
            + self
                .factory
                .line
                .as_ref()
                .is_some_and(|l| l.stage != Stage::Idle) as usize;
        let what = if job.spec.stock() {
            String::new()
        } else {
            format!(" with {}", job.spec.said())
        };
        let to = job.to;
        let name = job.name;
        self.factory.queue.push_back(job);
        println!(
            "play: player {id} ordered a {name}{what} for {} ({ahead} ahead)",
            to.name()
        );
        Ok(if ahead == 0 {
            format!(
                "Your {name}{what} is going on the line now. About a minute and a half, then it drives to {}.",
                to.name()
            )
        } else {
            format!(
                "Your {name}{what} is ordered: {ahead} ahead of it on the line. It goes to {} when it's built.",
                to.name()
            )
        })
    }

    /// The line's state in a line of text, for the console.
    pub(crate) fn line_status(&self) -> String {
        let Some(l) = &self.factory.line else {
            return String::new();
        };
        let waiting = self.factory.queue.len();
        let now = match (&l.job, l.stage) {
            (Some(j), _) => format!(
                "ON THE LINE: A {} ({}%)",
                j.name.to_uppercase(),
                self.progress()
            ),
            _ => "THE LINE IS FREE".to_string(),
        };
        let out = self.factory.runs.len();
        format!("{now} · {waiting} WAITING · {out} ON THE WAY")
    }

    /// How far along the car on the line is (percent): to rolling off, 90.
    pub(crate) fn progress(&self) -> u32 {
        let Some(l) = &self.factory.line else {
            return 0;
        };
        let pos = self
            .world
            .constraint(l.slide)
            .map_or(0.0, |s| s.current_position());
        let along = (pos / (STATIONS[3] - STATIONS[0])).clamp(0.0, 1.0);
        let k = match l.stage {
            Stage::Idle | Stage::Back => return 0,
            Stage::Hoist => 0.1 * (l.t / 7.0).min(1.0),
            Stage::To(_) => 0.1 + 0.6 * along,
            Stage::Body => 0.1 + 0.6 / 3.0 + 0.08 * (l.t / BODY_SECS).min(1.0),
            Stage::Paint => 0.1 + 0.4 + 0.08 * (l.t / PAINT_SECS).min(1.0),
            Stage::Check => 0.78 + 0.07 * (l.t / CHECK_SECS).min(1.0),
            Stage::Off => 0.88,
        };
        (k * 100.0).round() as u32
    }

    // ------------------------------------------------------------ the line at work
    /// Each tick: the line's stage, its carrier and hoist driven, its robots posed; the deliveries
    /// driven.
    pub(crate) fn factory_tick(&mut self) {
        if self.factory.line.is_none() {
            return;
        }
        let dt = DT;
        let stage = self.factory.line.as_ref().map_or(Stage::Idle, |l| l.stage);
        if let Some(l) = self.factory.line.as_mut() {
            l.t += dt;
        }
        let t = self.factory.line.as_ref().map_or(0.0, |l| l.t);
        match stage {
            Stage::Idle => {
                self.carrier_to(0, CARRIER_BACK);
                self.hoist_to(0.0);
                if !self.factory.queue.is_empty() && self.carrier_at(0) {
                    self.begin_job();
                }
            }
            Stage::Hoist => self.hoist_tick(),
            Stage::To(n) => {
                if self.carrier_to(n, CARRIER_SPEED) {
                    let next = match n {
                        1 => Stage::Body,
                        2 => Stage::Paint,
                        _ => Stage::Check,
                    };
                    self.stage(next);
                }
            }
            Stage::Body => {
                self.carrier_to(1, CARRIER_SPEED);
                // (the printed parts taken off the table one by one as the robots weld, the rest
                // at the swap: the panels are the parts)
                if t < BODY_SWAP && self.tick % 30 == 15 {
                    self.use_part();
                }
                if t >= BODY_SWAP && !self.swapped() {
                    // (and any not printed yet, printed now: a car is never short of parts)
                    while self.use_part() {}
                    self.line_swap(true);
                }
                if (self.tick % 30) == 0 && t < BODY_SECS - 1.0 {
                    self.weld_sparks();
                }
                if t >= BODY_SECS {
                    self.stage(Stage::To(2));
                }
            }
            Stage::Paint => {
                self.carrier_to(2, CARRIER_SPEED);
                if (self.tick % 12) == 0 && t > 1.0 && t < PAINT_SECS - 1.5 {
                    self.paint_mist();
                }
                if t >= PAINT_SWAP && !self.swapped() {
                    self.line_swap(false);
                }
                if t >= PAINT_SECS {
                    self.stage(Stage::To(3));
                }
            }
            Stage::Check => {
                self.carrier_to(3, CARRIER_SPEED);
                self.check_tick(t);
            }
            Stage::Off => {
                self.carrier_to(3, CARRIER_SPEED);
                self.off_tick();
            }
            Stage::Back => {
                if self.carrier_to(0, CARRIER_BACK) {
                    self.stage(Stage::Idle);
                }
            }
        }
        self.printer_tick();
        let welding = stage == Stage::Body;
        self.pose_robots(t, welding);
        self.stack_light();
        self.tell_progress();
        self.deliveries();
    }

    /// The stage set, its clock from naught.
    fn stage(&mut self, s: Stage) {
        if let Some(l) = self.factory.line.as_mut() {
            l.stage = s;
            l.t = 0.0;
            l.swapped = false;
        }
        if s == Stage::Idle {
            self.factory_event("", Vec3::ZERO);
        }
    }

    fn swapped(&self) -> bool {
        self.factory.line.as_ref().is_some_and(|l| l.swapped)
    }

    /// The carrier driven toward station `n` at no more than `most` m/s, easing on and off: whether
    /// it stands there.
    fn carrier_to(&mut self, n: usize, most: f32) -> bool {
        let Some(l) = self.factory.line.as_mut() else {
            return false;
        };
        let target = STATIONS[n] - STATIONS[0];
        let Ok(s) = self.world.constraint(l.slide) else {
            return false;
        };
        let pos = s.current_position();
        let d = target - pos;
        let mut want = d.signum() * most.min((2.0 * CARRIER_ACCEL * d.abs()).sqrt());
        if d.abs() < 0.02 {
            want = d * 2.0;
        }
        let step = CARRIER_ACCEL * DT;
        let v = want.clamp(l.v - step, l.v + step);
        l.v = v;
        if let Ok(mut s) = self.world.constraint_mut(l.slide) {
            let _ = s.set_target_velocity(v);
        }
        let speed = self
            .world
            .body(l.carrier)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        d.abs() < 0.02 && speed < 0.03
    }

    /// Whether the carrier stands at station `n`.
    fn carrier_at(&self, n: usize) -> bool {
        self.factory.line.as_ref().is_some_and(|l| {
            self.world
                .constraint(l.slide)
                .is_ok_and(|s| (s.current_position() - (STATIONS[n] - STATIONS[0])).abs() < 0.03)
        })
    }

    /// The spreader driven toward `down` m under its rest, at no more than `HOIST_SPEED`: whether
    /// it is there.
    fn hoist_to(&mut self, down: f32) -> bool {
        let Some(l) = self.factory.line.as_mut() else {
            return false;
        };
        let Ok(s) = self.world.constraint(l.hoist) else {
            return false;
        };
        let pos = s.current_position();
        let d = down - pos;
        let mut want = d.signum() * HOIST_SPEED.min((2.0 * 0.5 * d.abs()).sqrt());
        if d.abs() < 0.01 {
            want = d * 2.0;
        }
        let step = 0.8 * DT;
        let v = want.clamp(l.hv - step, l.hv + step);
        l.hv = v;
        if let Ok(mut s) = self.world.constraint_mut(l.hoist) {
            let _ = s.set_target_velocity(v);
        }
        d.abs() < 0.01
    }

    /// The next order onto the line: its rolling chassis made hanging on the hoist.
    fn begin_job(&mut self) {
        let Some(job) = self.factory.queue.pop_front() else {
            return;
        };
        match self.make_chassis(&job) {
            Ok((slot, drop)) => {
                let tick = self.tick;
                let parts = self
                    .line_file(job.model, job.spec, true)
                    .map(|f| Self::parts_of(&f))
                    .unwrap_or_default();
                let l = self.factory.line.as_mut().unwrap();
                l.to_print = parts;
                l.printed_at = f32::NEG_INFINITY;
                l.job = Some(job.clone());
                l.slot = Some(slot);
                l.began = tick;
                l.drop = drop;
                l.set = None;
                self.stage(Stage::Hoist);
                println!(
                    "play: the factory's line began player {}'s {} (slot {slot})",
                    job.by, job.model
                );
                self.tell(
                    job.by,
                    &format!(
                        "Your {} is on the line: its chassis is on the hoist.",
                        job.name
                    ),
                );
            }
            Err(e) => {
                eprintln!("play: the factory's line, a {}: {e}", job.model);
                self.tell(job.by, "The line couldn't build that one.");
            }
        }
    }

    /// A vehicle file of `model` as the line builds it: the game's tune, the order's numbers, with
    /// its panels or its chassis and wheels alone.
    fn line_file(&self, model: &str, spec: Spec, panels: bool) -> Result<VehicleFile, String> {
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        spec.apply(&mut file);
        if !panels {
            file.panels.clear();
            file.sheets.clear();
        }
        Ok(file)
    }

    /// Job `job`'s rolling chassis made hanging from the hoist's spreader, clamped to it: its slot
    /// and how far the hoist lowers it to stand it on the skid.
    fn make_chassis(&mut self, job: &Job) -> Result<(usize, f32), Box<dyn std::error::Error>> {
        let file = self.line_file(job.model, job.spec, false)?;
        let rise = rise_of(&file);
        // a slot: a new one, or the oldest it kept nobody is in once it keeps `KEPT_MOST`
        let slot = self.factory_slot();
        let l = self.factory.line.as_ref().ok_or("no line")?;
        let spread = pose(&self.world, l.spreader).ok_or("no spreader")?.0;
        let centre = spread - Vec3::Y * SPREADER_UNDER;
        let slot = self.spawn_vehicle(
            job.model,
            file,
            slot as u32 + 1,
            centre - Vec3::Y * rise,
            0.0,
            false,
            Some(PRIMER.to_string()),
        )?;
        self.vehs[slot].spec = Some(job.spec);
        let chassis = self.vehs[slot].built.chassis;
        let spreader = self.factory.line.as_ref().unwrap().spreader;
        let clamp = self.world.create_constraint(
            spreader,
            chassis,
            &FixedConstraintSettings::new(v3(centre), Vec3::X.into(), Vec3::Y.into()),
        )?;
        self.factory.line.as_mut().unwrap().clamp = Some(clamp);
        if !self.factory.kept.contains(&slot) {
            self.factory.kept.push(slot);
        }
        // (its wheels' bottoms over the deck: lowered that far, they stand on it)
        let drop = (centre.y - rise) - DECK;
        Ok((slot, drop))
    }

    /// A slot for the next car: a new one while it keeps fewer than `KEPT_MOST`, else the oldest it
    /// kept that nobody is in and is not on the line or under way (taken out of the world).
    fn factory_slot(&mut self) -> usize {
        if self.factory.kept.len() >= KEPT_MOST {
            let busy: Vec<usize> = self
                .factory
                .runs
                .iter()
                .map(|r| r.slot)
                .chain(self.factory.line.as_ref().and_then(|l| l.slot))
                .collect();
            let free = self.factory.kept.iter().copied().find(|&s| {
                !busy.contains(&s)
                    && s < self.vehs.len()
                    && self.vehs[s].driver.is_none()
                    && !self.players.iter().any(|p| match p.mode {
                        Mode::Drive { veh } => veh == s,
                        Mode::Ride { car } => car == seats::Car::Jolt(s),
                        _ => false,
                    })
            });
            if let Some(s) = free {
                self.despawn_vehicle(s);
                self.repairing.remove(&s);
                self.factory.kept.retain(|&k| k != s);
                return s;
            }
        }
        self.vehs.len()
    }

    /// The hoist at work: lowering the chassis until its wheels stand on the skid, resting it there
    /// a moment, then letting it go and pinning it to the skid; the spreader back up.
    fn hoist_tick(&mut self) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let (drop, set, t) = (l.drop, l.set, l.t);
        match set {
            None => {
                // (a few centimetres past touching, so the springs take its weight)
                if self.hoist_to(drop + 0.04) {
                    let line = self.factory.line.as_mut().unwrap();
                    line.set = Some(t);
                }
            }
            Some(at) => {
                if t - at < SET_DOWN {
                    self.hoist_to(drop + 0.04);
                    return;
                }
                if let Some(c) = self.factory.line.as_mut().unwrap().clamp.take() {
                    let _ = self.world.remove_constraint(c);
                    if let Some(slot) = self.factory.line.as_ref().unwrap().slot {
                        if let Err(e) = self.pin(slot) {
                            eprintln!("play: the factory's pins: {e}");
                        }
                    }
                }
                let up = self.hoist_to(0.0);
                if up || t - at > SET_DOWN + 0.8 {
                    self.stage(Stage::To(1));
                }
            }
        }
    }

    /// Vehicle `slot` pinned to the skid where it stands (a fixed joint).
    fn pin(&mut self, slot: usize) -> Result<(), Box<dyn std::error::Error>> {
        let carrier = self.factory.line.as_ref().ok_or("no line")?.carrier;
        let chassis = self.vehs[slot].built.chassis;
        let (p, _) = pose(&self.world, chassis).ok_or("no chassis")?;
        let pin = self.world.create_constraint(
            carrier,
            chassis,
            &FixedConstraintSettings::new(v3(p), Vec3::X.into(), Vec3::Y.into()),
        )?;
        self.factory.line.as_mut().unwrap().pin = Some(pin);
        Ok(())
    }

    /// The skid's pins drawn.
    fn unpin(&mut self) {
        if let Some(p) = self.factory.line.as_mut().and_then(|l| l.pin.take()) {
            let _ = self.world.remove_constraint(p);
        }
    }

    /// The car on the line built again where it stands (`panels`: with its panels, in primer; else
    /// in its paint), pinned again: the body station's and the paint booth's swaps.
    fn line_swap(&mut self, panels: bool) {
        let Some(l) = self.factory.line.as_mut() else {
            return;
        };
        l.swapped = true;
        let (Some(job), Some(slot)) = (l.job.clone(), l.slot) else {
            return;
        };
        let paint = if panels {
            Some(PRIMER.to_string())
        } else {
            job.paint
                .clone()
                .or_else(|| crate::fastcars::paint_of(job.model))
        };
        match self.rebuild_on_line(slot, &job, paint) {
            Ok(moved) => {
                println!(
                    "play: the factory's {} {} (moved {:.3} m in the swap)",
                    job.model,
                    if panels {
                        "got its panels, in primer"
                    } else {
                        "painted"
                    },
                    moved
                );
                let at = self.body_at(self.vehs[slot].built.chassis) + Vec3::Y * 0.8;
                self.event("repaired", at, json!({"veh": null}));
            }
            Err(e) => eprintln!("play: the factory's swap: {e}"),
        }
    }

    /// Vehicle `slot` on the skid built again with its panels in `paint`, where it stands: how far
    /// its chassis's middle moved.
    fn rebuild_on_line(
        &mut self,
        slot: usize,
        job: &Job,
        paint: Option<String>,
    ) -> Result<f32, Box<dyn std::error::Error>> {
        let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).ok_or("no chassis")?;
        let fwd = r * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z).to_degrees();
        let file = self.line_file(job.model, job.spec, true)?;
        let rise = rise_of(&file);
        self.unpin();
        self.despawn_vehicle(slot);
        self.spawn_vehicle(
            job.model,
            file,
            slot as u32 + 1,
            p - Vec3::Y * rise,
            heading,
            false,
            paint,
        )?;
        self.vehs[slot].spec = Some(job.spec);
        if job.model == "police" {
            self.vehs[slot].siren = false;
        }
        self.pin(slot)?;
        let now = pose(&self.world, self.vehs[slot].built.chassis)
            .ok_or("no chassis")?
            .0;
        Ok(now.distance(p))
    }

    /// The check: the engine started; then, the way off the line clear, the pins drawn, the door
    /// ahead opened, and the car on its way.
    fn check_tick(&mut self, t: f32) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let (Some(job), Some(slot)) = (l.job.clone(), l.slot) else {
            self.stage(Stage::Back);
            return;
        };
        if t >= CRANK_AT && !self.swapped() {
            self.factory.line.as_mut().unwrap().swapped = true;
            let v = &mut self.vehs[slot];
            v.ign.parked = false;
            // (out of gear for its start; an electric, with no neutral, stays in drive and its
            // motor holds it on the skid, D-167)
            self.set_gear(slot, 0);
            self.crank(seats::Car::Jolt(slot), None);
            // (the door ahead opened for it now: a car that stops inside it stops with its nose
            // in the doorway, short of the leaves' swing)
            self.factory_door(true);
        }
        if t < CHECK_SECS {
            return;
        }
        // the way off clear: nothing standing between the ramp and the door
        let x = LINE_X;
        let clear = !(0..self.vehs.len()).any(|s| {
            s != slot
                && self.vehs[s].objs.iter().any(|&o| self.objs[o].alive)
                && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| {
                    (p.x - x).abs() < 3.0 && p.z > STATIONS[3] + CARRIER[2] && p.z < 243.5
                })
        });
        if !clear {
            if (t as u64) % 10 == 0 && self.tick % 60 == 0 {
                let at = Vec3::new(x, 2.5, STATIONS[3]);
                self.factory_event("THE WAY OFF THE LINE IS BLOCKED", at);
            }
            return;
        }
        self.unpin();
        let mut legs = Vec::new();
        let out = |z: f32| Vec3::new(x, 0.0, z);
        let file_delivers = delivers(&self.vehs[slot].file);
        let to = if file_delivers {
            job.to
        } else {
            Place::Factory
        };
        match to {
            Place::Factory => legs.push((
                Goal::Follow {
                    points: vec![out(STATIONS[3]), out(DOOR_STOP)],
                    reverse: false,
                },
                1.5,
            )),
            Place::Garage | Place::Pits | Place::Dealer => {
                legs.push((
                    Goal::Follow {
                        points: vec![out(STATIONS[3]), out(243.0), out(BAY_FRONT)],
                        reverse: false,
                    },
                    OUT_CRUISE,
                ));
                let end = if to == Place::Pits {
                    Vec3::from([PIT_BOX[0], 0.0, PIT_BOX[1]])
                } else if to == Place::Garage {
                    Vec3::from([GARAGE_BAY[0], 0.0, GARAGE_BAY[1]])
                } else {
                    // (a car made bigger than its file's lengths, carscale: its rear axle short of
                    // the pad by what its nose grew, so its nose stops where its file's size's
                    // does, the showroom's roadster ahead; the wagon made 1.1 times its size
                    // stopped its gap behind the roadster 0.72 m short of the pad, never there)
                    let v = &self.vehs[slot];
                    let w = &v.file.wheels;
                    let nose = v.bounds.1.z - (-w.wheelbase.max(0.5) / 2.0 + w.offset);
                    let grew = nose * (1.0 - 1.0 / v.file.made_at());
                    Vec3::new(DEALER_PAD[0] + grew, 0.0, DEALER_PAD[1])
                };
                legs.push((Goal::To(end), ROAD_CRUISE));
            }
        }
        let mut driver = Driver::new(legs[0].0.clone(), legs[0].1, KEEP, slot as u32 + 11);
        let l = self.factory.line.as_ref().unwrap();
        driver.ignore = vec![l.carrier, l.ramp];
        let began = l.began;
        self.factory.rolling = Some((began, self.tick));
        self.set_gear(slot, 1);
        self.factory.runs.push(Run {
            job: Job { to, ..job.clone() },
            slot,
            driver,
            legs,
            leg: 0,
            left: self.tick,
            opened: Vec::new(),
        });
        // (a robot at its wheel as it drives itself out, D-154: E at its door and it blinks away)
        if crate::robot::sits_in(&self.vehs[slot]) {
            self.valet(slot, None);
        }
        println!(
            "play: the factory's {} rolled off the line {:.1} s after it came onto it, for {}",
            job.model,
            (self.tick - began) as f32 * DT,
            to.name()
        );
        let msg = if file_delivers {
            format!(
                "Your {} is built and on its way to {}.",
                job.name,
                to.name()
            )
        } else {
            format!(
                "Your {} is built: it waits at the factory's door (it can't ride itself anywhere).",
                job.name
            )
        };
        self.tell(job.by, &msg);
        self.stage(Stage::Off);
    }

    /// Driving off: once the car is clear of the skid's end (or gone), the carrier goes back.
    fn off_tick(&mut self) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let slot = l.slot;
        let t = l.t;
        let clear = slot
            .and_then(|s| pose(&self.world, self.vehs[s].built.chassis))
            .is_none_or(|(p, _)| p.z > STATIONS[3] + CARRIER[2] + 2.5 || p.y < 0.0);
        if clear || t > 30.0 {
            let l = self.factory.line.as_mut().unwrap();
            l.job = None;
            l.slot = None;
            self.stage(Stage::Back);
        }
    }

    /// The factory's north-west door opened or shut.
    fn factory_door(&mut self, open: bool) {
        if let Some(i) = self
            .gates
            .iter()
            .position(|g| g.name == "factory's north-west")
            && self.gates[i].open != open
        {
            self.set_gate(i, open);
        }
    }

    // ------------------------------------------------------------ deliveries
    /// Each delivery driven a tick; arrived, parked; taken by a player, or stuck, let go.
    fn deliveries(&mut self) {
        let mut i = 0;
        while i < self.factory.runs.len() {
            let slot = self.factory.runs[i].slot;
            let gone = slot >= self.vehs.len()
                || self.world.body(self.vehs[slot].built.chassis).is_err()
                || !self.vehs[slot].objs.iter().any(|&o| self.objs[o].alive);
            let taken = !gone && self.vehs[slot].driver.is_some();
            let run = &self.factory.runs[i];
            let secs = (self.tick - run.left) as f32 * DT;
            let stuck = run.driver.stuck > STUCK_MOST || secs > DELIVERY_MOST;
            if gone || taken || stuck {
                let run = self.factory.runs.remove(i);
                self.shut_gates(&run.opened);
                let why = if gone {
                    "is gone"
                } else if taken {
                    "was taken by someone"
                } else {
                    "is stuck on its way: it waits where it stands"
                };
                println!(
                    "play: the factory's {} for {} {why} after {secs:.1} s",
                    run.job.model,
                    run.job.to.name()
                );
                self.tell(run.job.by, &format!("Your {} {why}.", run.job.name));
                self.record_done(&run, None);
                if !gone && !taken {
                    self.park(slot);
                }
                self.after_door(slot);
                continue;
            }
            self.delivery_gates(i);
            let mut d = std::mem::replace(
                &mut self.factory.runs[i].driver,
                Driver::new(Goal::Halt, 0.0, 0.0, 1),
            );
            let roads = std::mem::take(&mut self.factory.roads);
            let c = self.auto_drive(slot, &mut d, &roads);
            self.factory.roads = roads;
            let arrived = d.arrived;
            self.factory.runs[i].driver = d;
            self.auto_command(slot, c);
            self.after_door(slot);
            if arrived {
                let run = &mut self.factory.runs[i];
                if run.leg + 1 < run.legs.len() {
                    run.leg += 1;
                    let (goal, cruise) = run.legs[run.leg].clone();
                    run.driver.cruise = cruise;
                    run.driver.set(goal);
                    run.driver.replan();
                } else {
                    let run = self.factory.runs.remove(i);
                    self.shut_gates(&run.opened);
                    self.park(slot);
                    let secs = (self.tick - run.left) as f32 * DT;
                    println!(
                        "play: the factory's {} arrived at {} {secs:.1} s after it left the line",
                        run.job.model,
                        run.job.to.name()
                    );
                    self.tell(
                        run.job.by,
                        &format!(
                            "Your {} is waiting at {}, the key in it.",
                            run.job.name,
                            run.job.to.name()
                        ),
                    );
                    let at = self.body_at(self.vehs[slot].built.chassis) + Vec3::Y * 1.6;
                    self.event(
                        "say",
                        at,
                        json!({"text": format!("Delivered: {}", run.job.name)}),
                    );
                    self.record_done(&run, Some(self.tick));
                    continue;
                }
            }
            i += 1;
        }
    }

    /// The factory's north-west door shut behind a car once it is through and past its leaves.
    fn after_door(&mut self, slot: usize) {
        let open = self
            .gates
            .iter()
            .any(|g| g.name == "factory's north-west" && g.open);
        if !open {
            return;
        }
        // (none of its cars still to go through, nor on the check about to)
        let to_go = self.factory.runs.iter().any(|r| {
            pose(&self.world, self.vehs[r.slot].built.chassis)
                .is_some_and(|(p, _)| p.z < 251.5 && (p.x - LINE_X).abs() < 6.0)
        }) || self
            .factory
            .line
            .as_ref()
            .is_some_and(|l| l.stage == Stage::Check && l.swapped);
        let _ = slot;
        if !to_go {
            self.factory_door(false);
        }
    }

    /// Delivery `i`'s gates: the pit garage's opened as it comes up to it on its way to the pits,
    /// shut once it is past.
    fn delivery_gates(&mut self, i: usize) {
        let run = &self.factory.runs[i];
        // (to the pits, and to the pit garage behind them since D-140's fifth addition)
        if !matches!(run.job.to, Place::Pits | Place::Garage) {
            return;
        }
        let opened = run.opened.clone();
        let Some(p) = pose(&self.world, self.vehs[run.slot].built.chassis).map(|(p, _)| p) else {
            return;
        };
        let Some(g) = self.gates.iter().position(|g| g.name == "pit garage") else {
            return;
        };
        let mid = self.gates[g].mid;
        let near = (p - mid).with_y(0.0).length() < 22.0 && p.z < mid.z;
        if near && !self.gates[g].open && !opened.contains(&g) {
            self.set_gate(g, true);
            self.factory.runs[i].opened.push(g);
        }
        if opened.contains(&g) && p.z > mid.z + 12.0 {
            self.set_gate(g, false);
            self.factory.runs[i].opened.retain(|&k| k != g);
        }
    }

    fn shut_gates(&mut self, opened: &[usize]) {
        for &g in opened {
            self.set_gate(g, false);
        }
    }

    /// Vehicle `slot` parked where it stands: its engine off, in first, its hand brake on, left to
    /// the world as a parked car is.
    fn park(&mut self, slot: usize) {
        self.auto.remove(&slot);
        let v = &mut self.vehs[slot];
        v.ign.run = ignition::Run::Off;
        v.ign.parked = true;
        self.set_gear(slot, 1);
        let v = &mut self.vehs[slot];
        v.built.set_input(
            &mut self.world,
            DriverInput {
                hand_brake: 1.0,
                ..DriverInput::default()
            },
        );
    }

    fn record_done(&mut self, run: &Run, arrived: Option<u64>) {
        let (began, rolled) = self.factory.rolling.take().unwrap_or((run.left, run.left));
        self.factory.done.push(Done {
            model: run.job.model,
            to: run.job.to,
            placed: run.job.placed,
            began,
            rolled,
            arrived,
            slot: run.slot,
        });
    }

    /// Whether vehicle `slot` is on the line (not to be got into until it is off it).
    pub(crate) fn on_line(&self, slot: usize) -> bool {
        self.factory
            .line
            .as_ref()
            .is_some_and(|l| l.slot == Some(slot) && l.stage != Stage::Off)
    }

    // ------------------------------------------------------------ for the page
    /// The progress over the line, for everyone: a panel the page draws over the station, its text
    /// (empty: none).
    fn factory_event(&mut self, text: &str, at: Vec3) {
        self.event("factory", at, json!({"text": text}));
    }

    /// Every second (or when the stage changes), what the line is doing over it.
    fn tell_progress(&mut self) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let k = self.progress();
        let (last, at_tick) = l.told;
        // (once a second, and when the share moves after half a second)
        let due = self.tick >= at_tick + 60 || (k != last && self.tick >= at_tick + 30);
        if !due {
            return;
        }
        let what = match l.stage {
            Stage::Hoist => "THE CHASSIS ON THE HOIST",
            Stage::To(_) => "MOVING UP THE LINE",
            Stage::Body => "THE BODY GOING ON",
            Stage::Paint => "IN THE PAINT BOOTH",
            Stage::Check => "THE CHECK: ENGINE ON",
            Stage::Off => "DRIVING OFF THE LINE",
            _ => "",
        };
        let text = l.job.as_ref().map_or(String::new(), |j| {
            format!("{} · {what} · {k}%", j.name.to_uppercase())
        });
        let job = l
            .job
            .as_ref()
            .map_or(Value::Null, |j| json!([j.by, j.name, k, what, j.to.name()]));
        let at = pose(&self.world, l.carrier).map_or(Vec3::ZERO, |(p, _)| p) + Vec3::Y * 4.6;
        let tick = self.tick;
        self.factory.line.as_mut().unwrap().told = (k, tick);
        // what the consoles show beside their feed of the line (D-149's addition, the owner: "73s
        // is ok if there is a camera feed showing progress, your place in queue, and overall
        // status"): the car on the line, the orders waiting in turn, the cars on their way
        let q: Vec<Value> = self
            .factory
            .queue
            .iter()
            .map(|j| json!([j.by, j.name, j.to.name()]))
            .collect();
        let runs: Vec<Value> = self
            .factory
            .runs
            .iter()
            .map(|r| json!([r.job.by, r.job.name, r.job.to.name()]))
            .collect();
        let status = self.line_status();
        self.event(
            "factory",
            at,
            json!({"text": text, "job": job, "q": q, "runs": runs, "status": status}),
        );
    }

    /// The robots posed: at rest, folded up; welding, their torches working along the car's side.
    fn pose_robots(&mut self, t: f32, welding: bool) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let robots = l.robots.clone();
        for ([upper, fore], shoulder, side) in robots {
            // (the arm swings out toward the line, its yaw sweeping along it while welding)
            let (yaw, lift, bend) = if welding {
                let s = (t * 1.3 + side).sin();
                (
                    0.7 * s,
                    -0.25 + 0.1 * (t * 3.1).sin(),
                    1.1 + 0.15 * (t * 2.3).cos(),
                )
            } else {
                (0.0, 0.9, 2.2)
            };
            let face = Quat::from_rotation_y(-side * std::f32::consts::FRAC_PI_2 + yaw);
            let r1 = face * Quat::from_rotation_x(-lift);
            let elbow = shoulder + r1 * Vec3::new(0.0, 0.0, 1.2);
            let r2 = r1 * Quat::from_rotation_x(bend);
            if let Some(o) = self.objs.get_mut(upper) {
                o.fixed = Some((shoulder, r1));
            }
            if let Some(o) = self.objs.get_mut(fore) {
                o.fixed = Some((elbow, r2));
            }
        }
    }

    /// Sparks off the torches' tips while the body goes on.
    fn weld_sparks(&mut self) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let tips: Vec<Vec3> = l
            .robots
            .iter()
            .filter_map(|r| self.objs.get(r.0[1]).and_then(|o| o.fixed))
            .map(|(p, q)| p + q * Vec3::new(0.0, 0.0, 1.1))
            .collect();
        for tip in tips {
            self.event("repair", tip, json!({"veh": null}));
        }
    }

    /// The paint's mist in the booth, in the car's paint.
    fn paint_mist(&mut self) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let paint = l
            .job
            .as_ref()
            .and_then(|j| j.paint.clone())
            .unwrap_or_else(|| "#c8ccd0".into());
        let k = (self.tick / 12) % 4;
        let at = Vec3::new(
            LINE_X + if k % 2 == 0 { 1.6 } else { -1.6 },
            1.4 + 0.5 * (k / 2) as f32,
            STATIONS[2] - 1.5 + 1.0 * k as f32,
        );
        self.event("paint", at, json!({"c": paint}));
    }

    /// The stack light: green while the line is free, amber while it works, red while the way off
    /// is blocked or a car drives off.
    fn stack_light(&mut self) {
        let Some(l) = self.factory.line.as_ref() else {
            return;
        };
        let lit = match l.stage {
            Stage::Idle | Stage::Back => 2,
            Stage::Off => 0,
            Stage::Check if l.t >= CHECK_SECS => 0,
            _ => 1,
        };
        let lamps = l.lamps;
        // (only when it changes: the objects made again)
        for (k, &o) in lamps.iter().enumerate() {
            let on = k == lit;
            let was = self
                .objs
                .get(o)
                .and_then(|ob| ob.parts.first())
                .is_some_and(|p| p.colour.get("glow").is_some());
            if on != was {
                let fixed = self.objs[o].fixed;
                self.remove_obj(o);
                let id = self.add_obj(None, None, lamp_vis(k, on));
                self.objs[id].fixed = fixed;
                if let Some(l) = self.factory.line.as_mut() {
                    l.lamps[k] = id;
                }
            }
        }
    }

    /// For pictures, `PLAY_FACTORY_DEMO=model[:place[:paint]],...`: those orders placed at the
    /// start, as if by nobody (a paint `gold` or `silver` the metal paints).
    pub(crate) fn factory_demo(&mut self) {
        if self.tick != 2 {
            return;
        }
        let Ok(v) = std::env::var("PLAY_FACTORY_DEMO") else {
            return;
        };
        let models = line_models();
        for item in v.split(',') {
            let mut it = item.split(':');
            let model = it.next().unwrap_or("sedan");
            let to = it.next().and_then(Place::named).unwrap_or(Place::Garage);
            // (`gold` and `silver` the metal paints, D-164)
            let paint = it
                .next()
                .map(|p| match p {
                    "gold" | "silver" => format!("metal:{p}"),
                    _ => p.to_string(),
                })
                .and_then(|p| crate::shop::factory_paint(&p));
            let Some(&(m, name)) = models.iter().find(|(m, _)| *m == model) else {
                continue;
            };
            self.factory.queue.push_back(Job {
                by: 0,
                model: m,
                name,
                paint,
                spec: Spec::default(),
                to,
                placed: self.tick,
            });
        }
    }
}

/// The factory's lamps over the line and the build bay (the town's lights, `Gen::factory_lights`):
/// each one's middle (x, its height, z), its reach (m) and its strength: one over each of the
/// line's stations, six over the bay in two rows, dimmer (six together washed its floor out).
pub(crate) fn lamps() -> Vec<(f32, f32, f32, f32, f32)> {
    let [bx0, bz0, bx1, bz1] = crate::crane::BAY;
    let mut at: Vec<(f32, f32, f32, f32, f32)> = STATIONS
        .iter()
        .map(|&z| (LINE_X, 6.6, z, 18.0, 1.6))
        .collect();
    let (cx, cz) = ((bx0 + bx1) / 2.0, (bz0 + bz1) / 2.0);
    for kx in [-1.0f32, 0.0, 1.0] {
        for kz in [-1.0f32, 1.0] {
            at.push((cx + kx * 17.0, 6.4, cz + kz * 11.0, 20.0, 1.0));
        }
    }
    at
}

/// A stack light's lamp `k` (red, amber, green), lit or not.
fn lamp_vis(k: usize, on: bool) -> Vec<Vis> {
    let colour = ["#ff3030", "#ffb020", "#30ff60"][k];
    let dim = ["#4a1414", "#4a3a10", "#103a18"][k];
    vec![Vis {
        kind: "cyl",
        dims: [0.1, 0.09, 0.0],
        at: Vec3::ZERO,
        rot: Quat::IDENTITY,
        colour: if on {
            json!({"glow": colour})
        } else {
            json!({"hex": dim})
        },
    }]
}

/// How far a vehicle's chassis's middle stands over the ground it is built on (`vehicle::spawn`).
pub(crate) fn rise_of(file: &VehicleFile) -> f32 {
    let w = &file.wheels;
    w.radius + w.suspension[1] - w.attach + 0.02
}
