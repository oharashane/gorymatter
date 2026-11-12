//! The junk yard (D-147; the owner, 2026-11-10: "by the factory should be a junk yard where the
//! crashed or abandoned cars are taken to, and that's where a couple monster trucks sit, and a
//! dirt course for demolition derby" / "the junk yard should be mostly but not completely full,
//! and yes fully demolished or excess cars can get crushed and destroyed" / "real industrial stuff
//! that does real physics things"). On the plot the north district kept for it (D-140,
//! `city::JUNK_YARD`), east of the factory, its south fence on the street that runs east out of
//! town.
//!
//! - **The yard** (`YARD`): a corrugated steel fence round it, two gates in its south fence hung as
//!   the race track's are (`track::hang_gate`: E opens and shuts them; a tow truck opens them as
//!   it comes and they shut behind it), a lane inside along the fence between them where the tow
//!   truck drops what it brings (`DROP`), and rows of wrecks (`slots`): stocked at the start with
//!   `STOCK` of `SLOTS` places taken, hulks of the town's cars stood two high where a row allows.
//!   Its lamps are town lights (`city::Gen::junk_lights`), on masts made with it.
//! - **A hulk** (`Hulk`) is a wreck as one body: a town car's panels as its file has them, some
//!   missing, the rest knocked about and rusted, on one convex hull of its mass. The stock are
//!   hulks; a car the tow truck brings is the car itself until the press bears on it.
//! - **The gantry crane** (`Crane`): a portal on rails along the yard (a slider on the ground,
//!   driven by its motor), its trolley along its bridge (another), and under the trolley a rigid
//!   telescoping mast (a third, up and down) with an electromagnet at its foot. Lowered onto a
//!   wreck it takes hold of its frame (a weld rated at `MAGNET_HOLDS`, the magnet's pull), lifts
//!   it, carries it and sets it down where the yard wants it. Why a gantry and a rigid mast (D-147):
//!   a load on a cable swings at every stop, and setting a car on a stack or on the press's table
//!   meant waiting out the swing; a rigid mast, as a steel mill's coil cranes have, puts it where
//!   it is asked. Every move is the motors' force on bodies (D-03).
//! - **The press** (`Press`): a portal of four columns, a platen of `PLATEN_KG` hanging in it on a
//!   slider driven down by its motor with up to `PRESS_FORCE`, and a pusher plate on another that
//!   shoves what the crane sets on the table beside it in under the platen. Pressed past its
//!   rating, a car gives (`crush_rating`): the car becomes one block of its own mass (as D-142's
//!   flatten makes a body slabs, past a measured press), which grows shorter under the platen as
//!   long as the platen bears more than it holds, to `BLOCK` high. Crushed, it is destroyed: it
//!   fades from the pages and its bodies go (`destroy`).
//! - **Full** (`full`): a wreck comes in and every place is taken, or it is all but destroyed
//!   (`DEMOLISHED`): the oldest wreck the crane can reach (nothing on it) goes to the press first.
//!   A car that still runs (`Game::wrecked` false) goes to the runners' row by the derby's gate
//!   (`RUNNERS`), to be driven into the arena.
//! - **The derby course** (`ARENA`) north of the yard: packed loose dirt (the off-road ground's
//!   "loose", D-54's grip) inside concrete barriers, tyre walls along its long sides, earth berms
//!   in its corners and a tyre island in its middle; its way in is from the yard. The monster
//!   trucks wait at its west end (`city::HomeKind::Monster`, the first moved here from the race
//!   track's grass, and a second).
//!
//! Everything here is made at the first step after everything else (`make_junk`, after the works
//! yard's machines), so every body made before is made as it was; `PLAY_NO_JUNK=1` leaves it out.

use super::*;
use oxijolt::{
    Activation, CollisionGroup, ConstraintId, FixedConstraint, FixedConstraintSettings,
    GroupFilterTableBuilder, MotorSettings, MotorState, SliderConstraint, SliderConstraintSettings,
};

/// The yard's fence (x0, z0, x1, z1), its north-east corner cut across to keep it clear of the
/// highway's corner (from `YARD_CUT[0]` on its east side to `YARD_CUT[1]` on its north side), its
/// height, and its gates in the south fence (each its middle's x and its opening's width): the east
/// one the tow truck comes in by, the west one it leaves by. Since the owner's word on the first
/// pictures (2026-11-11: "seems like the junk yard would need to be a lot bigger") it reaches east
/// past the plot kept for it onto the open ground to the highway's corner: 6,688 m² inside its fence
/// against the first's 3,360.
pub(crate) const YARD: [f32; 4] = [170.0, 136.0, 262.0, 210.0];
pub(crate) const YARD_CUT: [[f32; 2]; 2] = [[262.0, 190.0], [250.0, 210.0]];
pub(crate) const FENCE_HIGH: f32 = 2.6;
pub(crate) const GATE_IN: f32 = 250.0;
pub(crate) const GATE_OUT: f32 = 180.0;
pub(crate) const GATE_WIDE: f32 = 10.0;
/// The gap in the north fence to the derby course (x0, x1).
pub(crate) const DERBY_GAP: [f32; 2] = [196.0, 206.0];
/// The lane inside the south fence: its middle (z); the tow truck drops what it tows with the
/// car's middle at the first free of `DROPS`, side by side across the lane, so one dropped waits
/// there for the crane while the next truck drives in past it to the other.
pub(crate) const LANE: f32 = 141.5;
pub(crate) const DROPS: [[f32; 2]; 2] = [[230.0, 143.6], [230.0, 139.4]];
/// The rows of wrecks: their places' middles along x and z (each a car long along x), how many
/// rows have a second car on the middle two, and the runners' row by the derby's gap.
const COLS: [f32; 6] = [184.0, 190.5, 197.0, 203.5, 210.0, 216.5];
const ROW0: f32 = 151.5;
const ROW_STEP: f32 = 2.7;
const ROWS: usize = 13;
const ROWS_TWO_HIGH: usize = 10;
/// The columns with a second level (indices into `COLS`).
const TWO_HIGH: [usize; 2] = [2, 3];
pub(crate) const RUNNERS: [[f32; 2]; 6] = [
    [184.0, 196.0],
    [190.5, 196.0],
    [197.0, 196.0],
    [203.5, 196.0],
    [210.0, 196.0],
    [216.5, 196.0],
];
/// Places in all, and taken at the start: mostly but not completely full (the owner's words).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const SLOTS: usize = COLS.len() * ROWS + TWO_HIGH.len() * ROWS_TWO_HIGH;
pub(crate) const STOCK: usize = 78;
/// The derby course (x0, z0, x1, z1) north of the yard, its way in from the yard's gap.
pub(crate) const ARENA: [f32; 4] = [172.0, 216.0, 216.0, 250.0];
/// Its ground's grip: the off-road ground's loose dirt (`city::grip("loose")`, D-54).
const ARENA_GRIP: &str = "loose";
/// The lamps' masts (x, z): round the yard and the arena; their lights are the town's.
pub(crate) const LAMPS: [[f32; 2]; 12] = [
    [171.0, 137.0],
    [216.0, 137.0],
    [261.0, 137.0],
    [171.0, 173.0],
    [261.0, 166.0],
    [171.0, 209.0],
    [212.0, 209.0],
    [249.0, 209.0],
    [171.0, 215.0],
    [217.0, 215.0],
    [171.0, 251.0],
    [217.0, 251.0],
];
pub(crate) const LAMP_UP: f32 = 10.0;
/// The monster trucks' places in the arena's west end (x, z, heading).
pub(crate) const MONSTERS: [[f32; 3]; 2] = [[179.0, 226.0, 90.0], [179.0, 240.0, 90.0]];
/// The tow trucks' places: along the yard's west fence, west of the crane's way, facing south to
/// the west gate.
pub(crate) const TOW_HOMES: [[f32; 3]; 2] = [[174.8, 166.0, 180.0], [174.8, 178.0, 180.0]];

/// The crane: its rails' lines (z, the bridge's legs), how far along x the portal travels, the
/// bridge's ends (z: an outreach south over the lane) and its girder's height; how far the trolley
/// travels; the magnet's lowest and highest (its face over the ground), and carried this high.
const RAIL_Z: [f32; 2] = [147.0, 204.0];
pub(crate) const GANTRY_X: [f32; 2] = [181.5, 249.0];
const BRIDGE_Z: [f32; 2] = [136.5, 205.5];
const GIRDER_Y: f32 = 12.0;
/// Each leg's two posts this far either side of the bridge's middle (m).
const LEG_APART: f32 = 3.6;
const TROLLEY_Z: [f32; 2] = [138.5, 202.5];
const MAGNET_LOW: f32 = 0.0;
const MAGNET_HIGH: f32 = 7.5;
const CARRY: f32 = 6.2;
/// The crane parks here (x, z): its legs clear of the tow truck's way in from the east gate (it
/// stopped for one there) and of the derby's gap.
const PARK: [f32; 2] = [230.0, 175.0];
/// Its masses (kg), its motors' most force (N) and fastest (m/s): the portal, the trolley, the
/// mast; and how much less the mast pushes down than up (it lowers onto a car on its own weight
/// and a little).
const GANTRY_KG: f32 = 42000.0;
const TROLLEY_KG: f32 = 6000.0;
const MAGNET_KG: f32 = 1000.0;
const GANTRY_FORCE: f32 = 300_000.0;
const TROLLEY_FORCE: f32 = 120_000.0;
const MAST_FORCE: f32 = 160_000.0;
const MAST_DOWN: f32 = 2_000.0;
const GANTRY_SPEED: f32 = 1.6;
const TROLLEY_SPEED: f32 = 1.3;
const MAST_SPEED: f32 = 0.8;
/// The angle still to go (m) times this is the speed asked (m/s), up to its fastest.
const GAIN: f32 = 1.2;
/// The magnet's pull: what its hold carries before it lets go (N, averaged over `HOLD_TICKS`), and
/// how near a wreck's top its face must be to take hold (m).
pub(crate) const MAGNET_HOLDS: f32 = 60_000.0;
const HOLD_TICKS: usize = 30;
const MAGNET_REACH: f32 = 0.35;
/// The magnet's half size (a square plate, its half height).
const MAGNET_HALF: [f32; 2] = [0.8, 0.25];

/// The press: the table's middle and the bed's (x, z; cars lie along x), the platen's size (x, y,
/// z, m) and mass, its highest (its underside over the bed), its motor's most force (N) and its
/// speeds (m/s) coming down free and pressing; the pusher's stroke (m), force (N) and speed (m/s).
pub(crate) const TABLE: [f32; 2] = [236.0, 155.5];
pub(crate) const BED: [f32; 2] = [236.0, 160.0];
const PLATEN: [f32; 3] = [6.2, 0.7, 3.4];
pub(crate) const PLATEN_KG: f32 = 9000.0;
const PLATEN_UP: f32 = 2.7;
pub(crate) const PRESS_FORCE: f32 = 1_200_000.0;
const PLATEN_FREE: f32 = 0.35;
pub(crate) const PLATEN_PRESS: f32 = 0.12;
const PUSH_STROKE: f32 = 5.0;
const PUSH_FORCE: f32 = 90_000.0;
const PUSH_SPEED: f32 = 0.6;
/// A crushed block's height (m), and a car's rating against the platen at its first height and at
/// that one, in its own weights: a car's roof holds three times its weight (as a crush test asks),
/// and crushed flat it is twelve.
pub(crate) const BLOCK: f32 = 0.5;
const RATING_FIRST: f32 = 3.0;
const RATING_FLAT: f32 = 12.0;
/// A wreck this far gone is crushed whether the yard is full or not: blown up, or three quarters of
/// its panels off.
const DEMOLISHED: f32 = 0.75;
/// The crane and the press share a collision group (their own pieces never meet each other).
const GROUP: u32 = 0x7fff_0200;

/// Faded paints and rust for the hulks.
const PAINTS: [&str; 10] = [
    "#52231b", "#2f3740", "#423f2d", "#1c2c22", "#4a453e", "#361c25", "#5d523f", "#232c3d",
    "#615e58", "#362a20",
];
const RUSTS: [&str; 3] = ["#492c19", "#402514", "#52361f"];
/// The town's cars the hulks are made from.
const HULK_MODELS: [&str; 8] = [
    "sedan", "wagon", "hatch", "mini", "pickup", "van", "police", "saloon",
];

/// A wreck in the yard: a hulk (its index in `hulks`) or a vehicle (its slot).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Wreck {
    Hulk(usize),
    Veh(usize),
}

/// A place for a wreck: where its middle stands (x, z), on the ground or on the place `under`, what
/// stands there and since when (ticks; the stock older than the world).
#[derive(Clone, Debug)]
pub(crate) struct Slot {
    pub(crate) at: [f32; 2],
    pub(crate) under: Option<usize>,
    pub(crate) holds: Option<(Wreck, i64)>,
}

/// A wreck as one body (see the module's note).
pub(crate) struct Hulk {
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) model: &'static str,
    /// Its parts as drawn, in its frame (its origin the middle of its underside), whole.
    parts: Vec<Vis>,
    /// Its half length (x) and half width (z) in its frame, its height whole and now (m), its mass.
    pub(crate) half: [f32; 2],
    pub(crate) high0: f32,
    pub(crate) high: f32,
    pub(crate) mass: f32,
    /// Under the platen: a box now, as it crushes.
    pub(crate) boxed: bool,
    pub(crate) gone: bool,
}

/// One of the crane's or the press's motored sliders: what it is, its fastest, its target
/// (its position along its axis) and what was last asked of Jolt.
#[derive(Clone, Debug)]
pub(crate) struct Axis {
    pub(crate) joint: ConstraintId<SliderConstraint>,
    speed: f32,
    pub(crate) target: f32,
    asked: f32,
    /// Pushing at its own speed regardless of where it stands (the platen pressing).
    pub(crate) drive: Option<f32>,
}

impl Axis {
    fn new(joint: ConstraintId<SliderConstraint>, speed: f32) -> Axis {
        Axis {
            joint,
            speed,
            target: 0.0,
            asked: f32::NAN,
            drive: None,
        }
    }

    /// Where it stands along its axis (m).
    pub(crate) fn at(&self, world: &PhysicsWorld) -> f32 {
        world
            .constraint(self.joint)
            .map_or(0.0, |c| c.current_position())
    }

    /// The force its motor gave last step (N, along its axis).
    pub(crate) fn force(&self, world: &PhysicsWorld) -> f32 {
        world
            .constraint(self.joint)
            .map_or(0.0, |c| c.total_lambda_motor() / DT)
    }

    /// Whether it stands within `within` m of its target.
    fn there(&self, world: &PhysicsWorld, within: f32) -> bool {
        (self.at(world) - self.target).abs() < within
    }

    /// Each tick before the step: the speed toward its target (at most its fastest, easing onto
    /// it), asked of Jolt only when it changed.
    fn tend(&mut self, world: &mut PhysicsWorld, bodies: &[BodyId]) {
        let v = match self.drive {
            Some(v) => v,
            None => ((self.target - self.at(world)) * GAIN).clamp(-self.speed, self.speed),
        };
        if (v - self.asked).abs() > 1e-3 || self.asked.is_nan() {
            self.asked = v;
            if let Ok(mut c) = world.constraint_mut(self.joint) {
                let _ = c.set_target_velocity(v);
                c.set_motor_state(MotorState::Velocity);
            }
            for &b in bodies {
                if let Ok(mut b) = world.body_mut(b) {
                    b.activate();
                }
            }
        }
    }
}

/// What the crane is doing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Idle,
    /// Over the wreck, the magnet up.
    Over,
    /// Lowering onto it, since the tick.
    Lower(u64),
    /// Resting on it, eased off a little, about to take hold of the body (since the tick).
    Grab(u64, BodyId),
    /// Holding it, lifting.
    Lift,
    /// Carrying it over where it goes.
    Carry,
    /// Setting it down, since the tick.
    Set(u64),
    /// Let go, the magnet going up.
    Up,
}

/// Where a load goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Dest {
    Slot(usize),
    Runner(usize),
    Press,
}

/// A move: what, from where it lies now, to where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Move {
    pub(crate) what: Wreck,
    pub(crate) to: Dest,
}

pub(crate) struct Crane {
    pub(crate) gantry: BodyId,
    pub(crate) trolley: BodyId,
    pub(crate) magnet: BodyId,
    pub(crate) x: Axis,
    pub(crate) z: Axis,
    pub(crate) y: Axis,
    pub(crate) step: Step,
    pub(crate) job: Option<Move>,
    /// The magnet's hold, the body it holds and its recent pulls (N).
    pub(crate) hold: Option<(ConstraintId<FixedConstraint>, BodyId)>,
    pulls: VecDeque<f32>,
    /// Where the magnet's face stood last tick, and ticks it has stood still lowering.
    last_y: f32,
    still: u32,
    pub(crate) moves: u32,
}

/// What the press is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PressStep {
    Open,
    /// The pusher out, since the tick.
    Push(u64),
    /// The pusher back.
    Back(u64),
    /// The platen coming down and pressing, since the tick.
    Press(u64),
    /// Down on the block, held a moment.
    Hold(u64),
    /// Going up.
    Up(u64),
}

pub(crate) struct Press {
    pub(crate) frame: BodyId,
    pub(crate) platen: BodyId,
    pub(crate) pusher: BodyId,
    pub(crate) down: Axis,
    pub(crate) push: Axis,
    pub(crate) step: PressStep,
    /// On the table waiting, and in the bed being crushed (a hulk once the platen bears on it).
    pub(crate) table: Option<Wreck>,
    pub(crate) bed: Option<Wreck>,
    /// The most the platen bore on what it pressed (N), and the press's record: cars crushed,
    /// seconds each from the platen starting down to the block flat.
    pub(crate) most: f32,
    pub(crate) crushed: u32,
    pub(crate) times: Vec<f32>,
    pub(crate) forces: Vec<f32>,
}

/// What the junk yard keeps.
#[derive(Default)]
pub(crate) struct Junk {
    pub(crate) made: bool,
    pub(crate) hulks: Vec<Hulk>,
    pub(crate) slots: Vec<Slot>,
    pub(crate) runners: [Option<usize>; 6],
    pub(crate) crane: Option<Crane>,
    pub(crate) press: Option<Press>,
    /// Its gates (indices in `Game::gates`): in, out.
    pub(crate) gates: Vec<usize>,
    /// Brought in and waiting at the drop (a vehicle's slot), and every vehicle the yard holds.
    pub(crate) dropped: Vec<usize>,
    pub(crate) held: Vec<usize>,
    /// Fading out, crushed: their objects and the tick they go.
    pub(crate) leaving: Vec<(usize, u64)>,
    pub(crate) rng: u32,
}

/// Whether `p` lies inside the yard's fence (or the arena), `margin` m in from it.
pub(crate) fn in_yard(p: Vec3, margin: f32) -> bool {
    let inside = |r: [f32; 4]| {
        p.x > r[0] + margin && p.x < r[2] - margin && p.z > r[1] + margin && p.z < r[3] - margin
    };
    inside(YARD) || inside(ARENA)
}

/// A car's rating against the platen (N) at height `h` of its first `h0`, its weight `w` (N): from
/// `RATING_FIRST` weights at its first height to `RATING_FLAT` at `BLOCK`.
pub(crate) fn crush_rating(w: f32, h0: f32, h: f32) -> f32 {
    let t = ((h0 - h) / (h0 - BLOCK).max(0.1)).clamp(0.0, 1.0);
    w * (RATING_FIRST + (RATING_FLAT - RATING_FIRST) * t)
}

impl Junk {
    fn rand(&mut self) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The places, in a fixed order: the ground's row by row, then the second level's.
    fn lay_out() -> Vec<Slot> {
        let mut out = Vec::new();
        for r in 0..ROWS {
            for &x in &COLS {
                out.push(Slot {
                    at: [x, ROW0 + r as f32 * ROW_STEP],
                    under: None,
                    holds: None,
                });
            }
        }
        for r in 0..ROWS_TWO_HIGH {
            for c in TWO_HIGH {
                let i = r * COLS.len() + c;
                out.push(Slot {
                    at: out[i].at,
                    under: Some(i),
                    holds: None,
                });
            }
        }
        out
    }

    /// Whether slot `i` has a wreck standing on it.
    fn covered(&self, i: usize) -> bool {
        self.slots
            .iter()
            .any(|s| s.under == Some(i) && s.holds.is_some())
    }

    /// A free place: on the ground first, then on top of a wreck.
    fn free_slot(&self) -> Option<usize> {
        (0..self.slots.len()).find(|&i| {
            self.slots[i].holds.is_none()
                && self.slots[i]
                    .under
                    .is_none_or(|u| self.slots[u].holds.is_some())
        })
    }

    /// The oldest wreck with nothing on it.
    fn oldest(&self) -> Option<usize> {
        (0..self.slots.len())
            .filter(|&i| self.slots[i].holds.is_some() && !self.covered(i))
            .min_by_key(|&i| self.slots[i].holds.map_or(i64::MAX, |h| h.1))
    }

    /// How many places are taken.
    pub(crate) fn taken(&self) -> usize {
        self.slots.iter().filter(|s| s.holds.is_some()).count()
    }
}

impl Game {
    /// The junk yard, its crane and press, its stock, the derby course and the second monster
    /// truck, at the first step after everything else (see the module's note).
    pub(crate) fn make_junk(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_JUNK").is_some() || self.city.outskirts.is_none() {
            return Ok(());
        }
        self.junk.made = true;
        self.junk.rng = 0x5eed_0147;
        self.make_yard_fence()?;
        self.make_yard_gates()?;
        self.make_arena()?;
        for [x, z] in LAMPS {
            self.make_lamp_mast(Vec3::new(x, 0.0, z))?;
        }
        self.make_press()?;
        self.make_yard_crane()?;
        self.junk.slots = Junk::lay_out();
        self.stock_yard()?;
        // (the second monster truck, D-147: its home after every other)
        for i in 0..self.city.homes.len() {
            if self.city.homes[i].kind == city::HomeKind::Yard
                && std::env::var_os("PLAY_NO_MONSTER").is_none()
            {
                self.make_home_car(i)?;
            }
        }
        println!(
            "play: the junk yard: {} of {} places taken, {} hulks",
            self.junk.taken(),
            self.junk.slots.len(),
            self.junk.hulks.len()
        );
        Ok(())
    }

    /// Static boxes as one body drawn as one fixed object: each (middle, half size, turn, colour).
    pub(crate) fn junk_static(
        &mut self,
        boxes: &[(Vec3, [f32; 3], Quat, Value)],
        friction: f32,
        mat: &'static str,
        solid: bool,
    ) -> Result<Option<BodyId>, Box<dyn std::error::Error>> {
        if boxes.is_empty() {
            return Ok(None);
        }
        let o = boxes.iter().fold(Vec3::ZERO, |a, b| a + b.0) / boxes.len() as f32;
        let o = o.with_y(0.0);
        let body = if solid {
            let shapes: Vec<Shape> = boxes
                .iter()
                .map(|b| Shape::new_box(Vec3::from(b.1).into()))
                .collect::<Result<_, _>>()?;
            let children: Vec<oxijolt::CompoundChild> = boxes
                .iter()
                .zip(shapes.iter())
                .map(|(b, s)| oxijolt::CompoundChild {
                    shape: s,
                    position: (b.0 - o).into(),
                    rotation: b.2.into(),
                    user_data: 0,
                })
                .collect();
            Some(
                self.world.create_body(
                    &Shape::new_compound(&children)?,
                    &BodySettings::new_static()
                        .position(v3(o))
                        .friction(friction),
                )?,
            )
        } else {
            None
        };
        let parts = boxes
            .iter()
            .map(|b| Vis {
                kind: "box",
                dims: b.1,
                at: b.0 - o,
                rot: b.2,
                colour: b.3.clone(),
            })
            .collect();
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((o, Quat::IDENTITY));
        self.objs[id].mat = mat;
        Ok(body)
    }

    /// The yard's fence: corrugated steel sheets on posts, its gates' and the derby's openings left.
    fn make_yard_fence(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let [x0, z0, x1, z1] = YARD;
        let h = FENCE_HIGH;
        let sheet = json!({"hex": "#6e6a62"});
        let sheet2 = json!({"hex": "#5f5b54"});
        let post = json!({"hex": "#3a3a3a"});
        // each run: from, to (points on the ground), and the openings along it
        let gates = [
            (GATE_OUT - GATE_WIDE / 2.0, GATE_OUT + GATE_WIDE / 2.0),
            (GATE_IN - GATE_WIDE / 2.0, GATE_IN + GATE_WIDE / 2.0),
        ];
        let runs: Vec<(Vec3, Vec3)> = {
            let mut r = Vec::new();
            // south, west to east round the gates (and their posts' room)
            let mut x = x0;
            for (a, b) in gates {
                r.push((Vec3::new(x, 0.0, z0), Vec3::new(a - 0.45, 0.0, z0)));
                x = b + 0.45;
            }
            r.push((Vec3::new(x, 0.0, z0), Vec3::new(x1, 0.0, z0)));
            let [[cx, cz], [nx, _]] = YARD_CUT;
            r.push((Vec3::new(x1, 0.0, z0), Vec3::new(cx, 0.0, cz)));
            r.push((Vec3::new(cx, 0.0, cz), Vec3::new(nx, 0.0, z1)));
            r.push((Vec3::new(nx, 0.0, z1), Vec3::new(DERBY_GAP[1], 0.0, z1)));
            r.push((Vec3::new(DERBY_GAP[0], 0.0, z1), Vec3::new(x0, 0.0, z1)));
            r.push((Vec3::new(x0, 0.0, z1), Vec3::new(x0, 0.0, z0)));
            r
        };
        for (a, b) in runs {
            let d = b - a;
            let len = d.length();
            if len < 0.5 {
                continue;
            }
            let u = d / len;
            let turn = Quat::from_rotation_arc(Vec3::X, u);
            let mut boxes = Vec::new();
            let n = (len / 3.0).ceil().max(1.0) as usize;
            let step = len / n as f32;
            for k in 0..n {
                let mid = a + u * (step * (k as f32 + 0.5)) + Vec3::Y * (h / 2.0 + 0.05);
                let c = if k % 2 == 0 { &sheet } else { &sheet2 };
                boxes.push((mid, [step / 2.0, h / 2.0, 0.04], turn, c.clone()));
            }
            for k in 0..=n {
                let at = a + u * (step * k as f32) + Vec3::Y * (h / 2.0 + 0.1);
                boxes.push((
                    at,
                    [0.06, h / 2.0 + 0.1, 0.06],
                    Quat::IDENTITY,
                    post.clone(),
                ));
            }
            self.junk_static(&boxes, 0.6, "metal", true)?;
        }
        Ok(())
    }

    /// The yard's two gates, hung as the race track's are (`hang_gate`), swinging out over the
    /// pavement, shut.
    fn make_yard_gates(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let z0 = YARD[1];
        for (name, x) in [
            ("junk yard's east", GATE_IN),
            ("junk yard's west", GATE_OUT),
        ] {
            let g = city::Gate {
                side: 0,
                name,
                mid: Vec3::new(x, 0.0, z0),
                out: Vec3::NEG_Z,
                along: Vec3::X,
                wide: GATE_WIDE,
                leaf: [GATE_WIDE / 2.0 - 0.05, 2.0, 0.08],
                mass: 180.0 * (GATE_WIDE / 2.0) / 5.0,
                post: [0.2, 1.4, 0.2],
            };
            let i = self.gates.len();
            self.hang_gate(i, &g)?;
            self.junk.gates.push(i);
        }
        Ok(())
    }

    /// A lamp's mast as the works yard's (`make_mast`), at the yard's height.
    fn make_lamp_mast(&mut self, at: Vec3) -> Result<(), Box<dyn std::error::Error>> {
        let up = LAMP_UP;
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let base = at.with_y(floor);
        self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.14, up / 2.0, 0.14))?,
            &BodySettings::new_static()
                .position(RVec3::new(base.x, base.y + up / 2.0, base.z))
                .friction(0.6),
        )?;
        let steel = json!({"p": 9});
        let parts = vec![
            Vis {
                kind: "box",
                dims: [0.14, up / 2.0, 0.14],
                at: Vec3::new(0.0, up / 2.0, 0.0),
                rot: Quat::IDENTITY,
                colour: steel.clone(),
            },
            Vis {
                kind: "box",
                dims: [0.45, 0.1, 0.3],
                at: Vec3::new(0.0, up + 0.1, 0.0),
                rot: Quat::IDENTITY,
                colour: steel,
            },
        ];
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((base, Quat::IDENTITY));
        self.objs[id].mat = "metal";
        Ok(())
    }

    /// The derby course: its loose dirt, its barriers, tyre walls, berms and tyre island (see the
    /// module's note), and the yard's own ground drawn.
    fn make_arena(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let [ax0, az0, ax1, az1] = ARENA;
        let [yx0, yz0, yx1, yz1] = YARD;
        // the yard's packed gravel and the arena's dirt, drawn; the arena's a body of its grip
        let gravel = json!({"hex": "#4e4840"});
        let dirt = json!({"hex": "#4a3622"});
        self.junk_static(
            &[(
                Vec3::new((yx0 + yx1) / 2.0, 0.012, (yz0 + yz1) / 2.0),
                [(yx1 - yx0) / 2.0, 0.01, (yz1 - yz0) / 2.0],
                Quat::IDENTITY,
                gravel.clone(),
            )],
            0.9,
            "concrete",
            false,
        )?;
        let grip = city::grip(ARENA_GRIP).unwrap_or(0.45);
        self.junk_static(
            &[
                (
                    Vec3::new((ax0 + ax1) / 2.0, 0.0, (az0 + az1) / 2.0),
                    [(ax1 - ax0) / 2.0, 0.02, (az1 - az0) / 2.0],
                    Quat::IDENTITY,
                    dirt.clone(),
                ),
                // (the way in from the yard, between the two)
                (
                    Vec3::new((DERBY_GAP[0] + DERBY_GAP[1]) / 2.0, 0.0, (yz1 + az0) / 2.0),
                    [
                        (DERBY_GAP[1] - DERBY_GAP[0]) / 2.0,
                        0.02,
                        (az0 - yz1) / 2.0 + 0.3,
                    ],
                    Quat::IDENTITY,
                    dirt.clone(),
                ),
            ],
            grip,
            "concrete",
            true,
        )?;
        // concrete barriers round it, the way in left
        let concrete = json!({"hex": "#a9a59c"});
        let mut walls = Vec::new();
        let (bh, bt) = (0.45, 0.35);
        walls.push((
            Vec3::new((ax0 + ax1) / 2.0, bh, az1),
            [(ax1 - ax0) / 2.0 + bt, bh, bt],
            Quat::IDENTITY,
            concrete.clone(),
        ));
        for (a, b) in [(ax0, DERBY_GAP[0]), (DERBY_GAP[1], ax1)] {
            walls.push((
                Vec3::new((a + b) / 2.0, bh, az0),
                [(b - a) / 2.0 + bt, bh, bt],
                Quat::IDENTITY,
                concrete.clone(),
            ));
        }
        for x in [ax0, ax1] {
            walls.push((
                Vec3::new(x, bh, (az0 + az1) / 2.0),
                [bt, bh, (az1 - az0) / 2.0],
                Quat::IDENTITY,
                concrete.clone(),
            ));
        }
        // the passage's sides from the yard's fence to the arena
        for x in DERBY_GAP {
            walls.push((
                Vec3::new(x, bh, (yz1 + az0) / 2.0),
                [bt, bh, (az0 - yz1) / 2.0],
                Quat::IDENTITY,
                concrete.clone(),
            ));
        }
        self.junk_static(&walls, 0.7, "concrete", true)?;
        // tyre walls inside the long sides: stacks of three, one solid wall each
        let tyre = json!({"hex": "#1c1c1e"});
        for z in [az0 + 1.1, az1 - 1.1] {
            let (x0, x1) = (ax0 + 6.0, ax1 - 6.0);
            let mut boxes = Vec::new();
            let mut x = x0;
            while x < x1 {
                for k in 0..3 {
                    boxes.push((
                        Vec3::new(x, 0.15 + k as f32 * 0.27, z),
                        [0.13, 0.36, 0.0],
                        Quat::IDENTITY,
                        tyre.clone(),
                    ));
                }
                x += 0.74;
            }
            // (solid as one wall; drawn as tyres)
            self.world.create_body(
                &Shape::new_box(oxijolt::Vec3::new((x1 - x0) / 2.0 + 0.37, 0.42, 0.37))?,
                &BodySettings::new_static()
                    .position(RVec3::new((x0 + x1) / 2.0, 0.42, z))
                    .friction(0.9)
                    .restitution(0.3),
            )?;
            self.junk_tyres(&boxes)?;
        }
        // the tyre island in the middle: a ring of stacks
        let (cx, cz) = ((ax0 + ax1) / 2.0, (az0 + az1) / 2.0);
        let mut ring = Vec::new();
        for k in 0..14 {
            let a = k as f32 / 14.0 * std::f32::consts::TAU;
            let (x, z) = (cx + 3.2 * a.cos(), cz + 3.2 * a.sin());
            for j in 0..3 {
                ring.push((
                    Vec3::new(x, 0.15 + j as f32 * 0.27, z),
                    [0.13, 0.36, 0.0],
                    Quat::IDENTITY,
                    tyre.clone(),
                ));
            }
        }
        self.world.create_body(
            &Shape::new_cylinder(0.42, 3.55)?,
            &BodySettings::new_static()
                .position(RVec3::new(cx, 0.42, cz))
                .friction(0.9),
        )?;
        self.junk_tyres(&ring)?;
        // earth berms across the corners
        let earth = json!({"hex": "#4d3b28"});
        for (x, z, yaw) in [
            (ax0 + 4.0, az0 + 4.0, 45.0f32),
            (ax1 - 4.0, az0 + 4.0, -45.0),
            (ax0 + 4.0, az1 - 4.0, -45.0),
            (ax1 - 4.0, az1 - 4.0, 45.0),
        ] {
            self.make_berm(Vec3::new(x, 0.0, z), yaw, &earth)?;
        }
        Ok(())
    }

    /// Tyres drawn (cylinders on their sides, each `[half height, radius]`), never a body.
    fn junk_tyres(
        &mut self,
        tyres: &[(Vec3, [f32; 3], Quat, Value)],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if tyres.is_empty() {
            return Ok(());
        }
        let o = tyres.iter().fold(Vec3::ZERO, |a, b| a + b.0) / tyres.len() as f32;
        let o = o.with_y(0.0);
        let parts = tyres
            .iter()
            .map(|t| Vis {
                kind: "cyl",
                dims: [t.1[0], t.1[1], 0.0],
                at: t.0 - o,
                rot: t.2,
                colour: t.3.clone(),
            })
            .collect();
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((o, Quat::IDENTITY));
        self.objs[id].mat = "wood";
        Ok(())
    }

    /// An earth berm 9 m long, 3 m deep and 1.2 m high, its long way turned `yaw` degrees.
    fn make_berm(
        &mut self,
        at: Vec3,
        yaw: f32,
        colour: &Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (l, d, h) = (4.5, 1.5, 1.2);
        let pts: Vec<oxijolt::Vec3> = [
            [-l, 0.0, -d],
            [l, 0.0, -d],
            [-l, 0.0, d],
            [l, 0.0, d],
            [-l + 1.5, h, -0.3],
            [l - 1.5, h, -0.3],
            [-l + 1.5, h, 0.3],
            [l - 1.5, h, 0.3],
        ]
        .iter()
        .map(|p| Vec3::from(*p).into())
        .collect();
        let turn = Quat::from_rotation_y(yaw.to_radians());
        self.world.create_body(
            &Shape::new_convex_hull(&pts)?,
            &BodySettings::new_static()
                .position(v3(at))
                .rotation(turn.into())
                .friction(0.7),
        )?;
        // (drawn as a low box and a ridge, sloped)
        let slope = (h / (d - 0.3)).atan();
        let parts = vec![
            Vis {
                kind: "box",
                dims: [l - 0.75, h / 2.0, 0.3],
                at: Vec3::new(0.0, h / 2.0, 0.0),
                rot: Quat::IDENTITY,
                colour: colour.clone(),
            },
            Vis {
                kind: "box",
                dims: [l - 0.75, 0.15, ((d - 0.3).powi(2) + h * h).sqrt() / 2.0],
                at: Vec3::new(0.0, h / 2.0 - 0.1, (d + 0.3) / 2.0),
                rot: Quat::from_rotation_x(slope),
                colour: colour.clone(),
            },
            Vis {
                kind: "box",
                dims: [l - 0.75, 0.15, ((d - 0.3).powi(2) + h * h).sqrt() / 2.0],
                at: Vec3::new(0.0, h / 2.0 - 0.1, -(d + 0.3) / 2.0),
                rot: Quat::from_rotation_x(-slope),
                colour: colour.clone(),
            },
        ];
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((at, turn));
        self.objs[id].mat = "concrete";
        Ok(())
    }

    // ------------------------------------------------------------------------- the hulks

    /// The yard stocked (see the module's note): `STOCK` hulks over the places, the ground's
    /// first and then the second level's, a few left; each older than the last.
    fn stock_yard(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // which places: every ground place but a few, then the second level's
        let n = self.junk.slots.len();
        let ground = COLS.len() * ROWS;
        let mut leave: Vec<usize> = Vec::new();
        // (a few gaps in the ground's rows, and the second level's last)
        while leave.len() < 4 {
            let i = (self.junk.rand() * ground as f32) as usize % ground;
            // (not under the second level's places)
            let under_two = self.junk.slots[ground..].iter().any(|s| s.under == Some(i));
            if !leave.contains(&i) && !under_two {
                leave.push(i);
            }
        }
        let mut stocked = 0;
        for i in 0..n {
            if stocked >= STOCK {
                break;
            }
            if leave.contains(&i) {
                continue;
            }
            if let Some(u) = self.junk.slots[i].under
                && self.junk.slots[u].holds.is_none()
            {
                continue;
            }
            let model = HULK_MODELS
                [(self.junk.rand() * HULK_MODELS.len() as f32) as usize % HULK_MODELS.len()];
            let [x, z] = self.junk.slots[i].at;
            let base = match self.junk.slots[i].under {
                Some(u) => self.wreck_top(self.junk.slots[u].holds.map(|h| h.0)),
                None => self.floor_at(x, z, 3.0),
            };
            let yaw =
                if self.junk.rand() < 0.5 { 90.0 } else { -90.0 } + (self.junk.rand() - 0.5) * 6.0;
            let h = self.make_hulk(model, Vec3::new(x, base + 0.02, z), yaw)?;
            let age = -((STOCK - stocked) as i64) * 60 * 60;
            self.junk.slots[i].holds = Some((Wreck::Hulk(h), age));
            stocked += 1;
        }
        Ok(())
    }

    /// The height of a wreck's top over the ground, or the ground's.
    fn wreck_top(&self, w: Option<Wreck>) -> f32 {
        match w {
            Some(Wreck::Hulk(h)) => {
                let hk = &self.junk.hulks[h];
                self.body_at(hk.body).y + hk.high
            }
            Some(Wreck::Veh(s)) => {
                let (lo, hi) = self.vehs[s].bounds;
                pose(&self.world, self.vehs[s].built.chassis).map_or(0.0, |(p, r)| {
                    (p + r * Vec3::new(0.0, hi.y, 0.0)).y + 0.0 * lo.y
                })
            }
            None => 0.0,
        }
    }

    /// A hulk of `model` with the middle of its underside at `at`, its length along its heading
    /// `yaw` degrees (see the module's note): its index.
    pub(crate) fn make_hulk(
        &mut self,
        model: &'static str,
        at: Vec3,
        yaw: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        let paint = PAINTS[(self.junk.rand() * PAINTS.len() as f32) as usize % PAINTS.len()];
        let w = &file.wheels;
        // the ground under the chassis's centre as it stands on its wheels: its wheels' feet
        let ground = w.attach - (w.suspension[0] + w.suspension[1]) / 2.0 - w.radius;
        let wheels_on = self.junk.rand() < 0.55;
        // (with no wheels it sits on its floor)
        let floor = -file.chassis.size[1] / 2.0;
        let bottom = if wheels_on { ground } else { floor - 0.02 };
        let mut parts: Vec<Vis> = Vec::new();
        let mut mass = file.chassis.mass;
        // the crumpled end: its nose or its tail pushed in up to 0.45 m
        let (crumple, front) = (self.junk.rand() * 0.45, self.junk.rand() < 0.6);
        let sag = 0.05 + self.junk.rand() * 0.25;
        let half_len = file.chassis.size[2] / 2.0;
        let mut pts: Vec<Vec3> = Vec::new();
        let mut add_box = |parts: &mut Vec<Vis>,
                           pts: &mut Vec<Vec3>,
                           at: Vec3,
                           half: Vec3,
                           rot: Quat,
                           colour: Value| {
            for k in 0..8 {
                let c = Vec3::new(
                    if k & 1 == 0 { -half.x } else { half.x },
                    if k & 2 == 0 { -half.y } else { half.y },
                    if k & 4 == 0 { -half.z } else { half.z },
                );
                pts.push(at + rot * c);
            }
            let mut colour = colour;
            colour["dent"] = json!(true);
            parts.push(Vis {
                kind: "box",
                dims: half.to_array(),
                at,
                rot,
                colour,
            });
        };
        let up = Vec3::Y * -bottom;
        add_box(
            &mut parts,
            &mut pts,
            up,
            Vec3::from(file.chassis.size) / 2.0,
            Quat::IDENTITY,
            json!({"hex": RUSTS[0]}),
        );
        for p in &file.panels {
            let id = p.id.as_str();
            let r = self.junk.rand();
            let keep = if id.starts_with("door") {
                r < 0.7
            } else if id.contains("windscreen") {
                r < 0.35
            } else if id.contains("bonnet") || id == "hood" {
                r < 0.75
            } else if id.contains("light") || id.contains("mirror") || id.contains("bumper") {
                r < 0.5
            } else if id.contains("tyre") {
                wheels_on
            } else {
                r < 0.95
            };
            if !keep {
                continue;
            }
            let mut c = Vec3::from(p.at);
            let mut half = Vec3::from(p.size) / 2.0;
            let mut rot = Quat::from_euler(
                glam::EulerRot::XYZ,
                p.tilt[0].to_radians(),
                p.tilt[1].to_radians(),
                p.tilt[2].to_radians(),
            );
            // (the crumpled end pushed in toward the middle, raised and turned a little)
            let end = if front {
                c.z - half_len * 0.6
            } else {
                -half_len * 0.6 - c.z
            };
            if end > 0.0 && crumple > 0.0 {
                let k = (end / (half_len * 0.4)).min(1.0);
                c.z -= (if front { 1.0 } else { -1.0 }) * crumple * k;
                c.y += crumple * 0.25 * k;
                half.z *= 1.0 - 0.3 * k * crumple;
                rot = Quat::from_rotation_x((if front { -1.0 } else { 1.0 }) * crumple * 0.5 * k)
                    * rot;
            }
            // (the roof and what is up there sagged)
            if c.y > 0.9 {
                c.y -= sag * ((c.y - 0.9) / 0.5).clamp(0.0, 1.0);
                rot = Quat::from_rotation_z((self.junk.rand() - 0.5) * 0.12) * rot;
            }
            // (every panel knocked a little)
            rot = Quat::from_euler(
                glam::EulerRot::XYZ,
                (self.junk.rand() - 0.5) * 0.1,
                (self.junk.rand() - 0.5) * 0.08,
                (self.junk.rand() - 0.5) * 0.1,
            ) * rot;
            let colour = if id.contains("windscreen") {
                json!({"p": 9, "glass": "tinted"})
            } else if !matches!(
                p.colour.as_str(),
                "black" | "dark" | "steel" | "concrete" | "brown" | "cyan"
            ) {
                if self.junk.rand() < 0.25 {
                    json!({"hex": RUSTS[(self.junk.rand() * 3.0) as usize % 3]})
                } else {
                    json!({"hex": paint})
                }
            } else {
                json!({"p": vehicle::colour(&p.colour)})
            };
            mass += p.mass;
            add_box(&mut parts, &mut pts, c + up, half, rot, colour);
        }
        // its wheels, if it kept them: cylinders on their sides at their feet
        if wheels_on {
            let base = w.wheelbase / 2.0;
            for (sx, sz) in [(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                let c = Vec3::new(sx * w.track / 2.0, ground + w.radius, sz * base + w.offset);
                parts.push(Vis {
                    kind: "cyl",
                    dims: [w.width / 2.0, w.radius, 0.0],
                    at: c + up,
                    rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    colour: json!({"p": 6}),
                });
                for k in 0..8 {
                    let a = k as f32 / 8.0 * std::f32::consts::TAU;
                    pts.push(c + up + Vec3::new(0.0, a.sin() * w.radius, a.cos() * w.radius));
                }
            }
        }
        // its body: one convex hull of all it kept, its mass
        let lo = pts.iter().fold(Vec3::splat(f32::MAX), |a, p| a.min(*p));
        let hi = pts.iter().fold(Vec3::splat(f32::MIN), |a, p| a.max(*p));
        // (its underside at its origin's height)
        let lift = Vec3::Y * -lo.y;
        for p in parts.iter_mut() {
            p.at += lift;
        }
        let hull: Vec<oxijolt::Vec3> = pts.iter().map(|p| (*p + lift).into()).collect();
        let turn = Quat::from_rotation_y(yaw.to_radians());
        let body = self.world.create_body(
            &Shape::new_convex_hull(&hull)?,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(turn.into())
                .mass(mass)
                .friction(0.7),
        )?;
        let obj = self.add_obj(Some(body), None, parts.clone());
        self.objs[obj].mat = "metal";
        let half = [(hi.x - lo.x) / 2.0, (hi.z - lo.z) / 2.0];
        self.junk.hulks.push(Hulk {
            body,
            obj,
            model,
            parts,
            half: [half[1].max(half[0]), half[0].min(half[1])],
            high0: hi.y - lo.y,
            high: hi.y - lo.y,
            mass,
            boxed: false,
            gone: false,
        });
        Ok(self.junk.hulks.len() - 1)
    }

    /// Vehicle `slot` made one block where it stands (the press bears on it): every part of it
    /// within the press's bed, its panels on it or shed, drawn as they stood in the block's frame,
    /// on one box of their mass from the bed to the platen; the vehicle taken out of the world as
    /// the tidying clears a wreck. The hulk's index.
    pub(crate) fn hulk_of_vehicle(&mut self, slot: usize) -> Option<usize> {
        let (cp, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        // its frame: on the bed under the chassis, turned as it is about up
        let f = (cr * Vec3::Z).with_y(0.0).normalize_or_zero();
        let yaw = f.x.atan2(f.z);
        let turn = Quat::from_rotation_y(yaw);
        let floor = self.floor_at(cp.x, cp.z, cp.y + 0.5);
        let origin = cp.with_y(floor);
        let inv = turn.inverse();
        let mut parts: Vec<Vis> = Vec::new();
        let mut mass = 0.0;
        let near = |p: Vec3| {
            let q = inv * (p - origin);
            q.x.abs() < 3.6 && q.z.abs() < 3.6 && q.y < 4.0
        };
        let objs = self.vehs[slot].objs.clone();
        for id in objs {
            let o = &self.objs[id];
            if !o.alive {
                continue;
            }
            let (p, r) = match (o.body, o.wheel) {
                (Some(b), _) => {
                    let Some(pr) = pose(&self.world, b) else {
                        continue;
                    };
                    if let Ok(bd) = self.world.body(b) {
                        if near(pr.0) {
                            mass += bd.mass().unwrap_or(0.0);
                        }
                    }
                    pr
                }
                (None, Some((_, i))) => {
                    // a wheel: where Jolt has it
                    let Some(g) = self.wheel_pose(slot, i) else {
                        continue;
                    };
                    g
                }
                _ => continue,
            };
            if !near(p) {
                continue;
            }
            for v in &o.parts {
                if v.colour.get("hidden").is_some() || v.colour.get("lamp").is_some() {
                    continue;
                }
                let mut colour = v.colour.clone();
                colour["dent"] = json!(true);
                parts.push(Vis {
                    kind: v.kind,
                    dims: v.dims,
                    at: inv * (p + r * v.at - origin),
                    rot: inv * r * v.rot,
                    colour,
                });
            }
        }
        let model = self.vehs[slot].model;
        // (the vehicle out of the world, as the tidying clears a wreck)
        self.despawn_vehicle(slot);
        self.vehs[slot].ign = ignition::Ignition::parked();
        self.repairing.remove(&slot);
        let (lo, hi) = parts.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), v| {
                let e = vis_extent(v);
                (lo.min(v.at - e), hi.max(v.at + e))
            },
        );
        if parts.is_empty() || mass <= 0.0 {
            return None;
        }
        let lift = Vec3::Y * -lo.y.min(0.0);
        for p in parts.iter_mut() {
            p.at += lift;
        }
        let high = (hi.y - lo.y.min(0.0)).max(0.6);
        let half = [
            ((hi.z - lo.z) / 2.0).clamp(1.0, 3.2),
            ((hi.x - lo.x) / 2.0).clamp(0.6, 1.5),
        ];
        let mid = Vec3::new((hi.x + lo.x) / 2.0, 0.0, (hi.z + lo.z) / 2.0);
        // (its box centred under its parts)
        for p in parts.iter_mut() {
            p.at -= mid;
        }
        let at = origin + turn * mid;
        let body = self
            .world
            .create_body(
                &crush_box(half, high).ok()?,
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .rotation(turn.into())
                    .mass(mass)
                    .friction(0.7),
            )
            .ok()?;
        let obj = self.add_obj(Some(body), None, parts.clone());
        self.objs[obj].mat = "metal";
        println!(
            "play: the press bears on a {model} (slot {slot}): one block of {mass:.0} kg, {high:.2} m high"
        );
        self.junk.hulks.push(Hulk {
            body,
            obj,
            model,
            parts,
            half,
            high0: high,
            high,
            mass,
            boxed: true,
            gone: false,
        });
        Some(self.junk.hulks.len() - 1)
    }

    /// Where Jolt has wheel `i` of vehicle `slot`: its middle and its turn.
    fn wheel_pose(&self, slot: usize, i: usize) -> Option<(Vec3, Quat)> {
        let v = &self.vehs[slot];
        let id = match v.built.vehicle {
            Ride::Car(id) => id,
            _ => return None,
        };
        let c = self.world.vehicle(id).ok()?;
        let (p, r) = c.wheel_world_transform(i as u32)?;
        Some((Vec3::from(p), Quat::from(r)))
    }

    /// Hulk `h` crushed to `high` m (its box from the bed up, its parts drawn squashed down to it).
    fn squash_hulk(&mut self, h: usize, high: f32) {
        let hk = &mut self.junk.hulks[h];
        let s = (high / hk.high0).clamp(0.05, 1.0);
        hk.high = high;
        let (half, mass, body, obj) = (hk.half, hk.mass, hk.body, hk.obj);
        let parts: Vec<Vis> = hk.parts.iter().map(|v| squashed(v, s)).collect();
        if !hk.boxed {
            hk.boxed = true;
        }
        if let Ok(shape) = crush_box(half, high)
            && let Ok(mut b) = self.world.body_mut(body)
        {
            b.reset_forces();
            let _ = b.set_shape(&shape, Some(mass), Activation::Activate);
        }
        self.objs[obj].parts = parts;
        self.added.push(obj);
    }

    /// Hulk `h` destroyed: it fades from the pages and its body goes after the same seconds.
    fn destroy_hulk(&mut self, h: usize) {
        if self.junk.hulks[h].gone {
            return;
        }
        self.junk.hulks[h].gone = true;
        let obj = self.junk.hulks[h].obj;
        let at = self.body_at(self.junk.hulks[h].body);
        let secs = tidy::FADE_SECS;
        self.event(
            "fade",
            at,
            json!({"objs": [obj], "secs": secs, "left": secs}),
        );
        let until = self.tick + (secs / DT).round() as u64;
        self.junk.leaving.push((obj, until));
        println!(
            "play: a crushed {} destroyed at ({:.0}, {:.0})",
            self.junk.hulks[h].model, at.x, at.z
        );
    }

    // ------------------------------------------------------------------------- the press

    fn junk_group(&self) -> Result<CollisionGroup, Box<dyn std::error::Error>> {
        let table = GroupFilterTableBuilder::new(1)?.build();
        Ok(CollisionGroup::new(&table, GROUP, 0)?)
    }

    /// The press (see the module's note): its frame (static), its platen and its pusher.
    fn make_press(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let [bx, bz] = BED;
        let floor = self.floor_at(bx, bz, 2.0);
        let group = self.junk_group()?;
        let steel = json!({"hex": "#c9a227"});
        let dark = json!({"hex": "#3b3b3b"});
        // the frame: four columns and two beams over them, a back wall the pusher pushes toward
        let (cx, cz) = (3.6, 2.15);
        let top = PLATEN_UP + PLATEN[1] + 1.6;
        let mut boxes = Vec::new();
        for sx in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                boxes.push((
                    Vec3::new(bx + sx * cx, floor + top / 2.0, bz + sz * cz),
                    [0.3, top / 2.0, 0.3],
                    Quat::IDENTITY,
                    steel.clone(),
                ));
            }
            boxes.push((
                Vec3::new(bx + sx * cx, floor + top + 0.3, bz),
                [0.35, 0.3, cz + 0.3],
                Quat::IDENTITY,
                steel.clone(),
            ));
        }
        for sz in [-1.0, 1.0] {
            boxes.push((
                Vec3::new(bx, floor + top + 0.3, bz + sz * cz),
                [cx + 0.35, 0.3, 0.3],
                Quat::IDENTITY,
                steel.clone(),
            ));
        }
        // (the back wall behind the bed, to the press's far columns)
        boxes.push((
            Vec3::new(bx, floor + 0.6, bz + cz + 0.1),
            [cx - 0.3, 0.6, 0.12],
            Quat::IDENTITY,
            dark.clone(),
        ));
        // (the pusher's housing behind the table)
        let ram_z = TABLE[1] - 1.6;
        boxes.push((
            Vec3::new(bx, floor + 0.7, ram_z - 0.9),
            [2.6, 0.7, 0.5],
            Quat::IDENTITY,
            dark.clone(),
        ));
        let o = Vec3::new(bx, floor, bz);
        let shapes: Vec<Shape> = boxes
            .iter()
            .map(|b| Shape::new_box(Vec3::from(b.1).into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = boxes
            .iter()
            .zip(shapes.iter())
            .map(|(b, s)| oxijolt::CompoundChild {
                shape: s,
                position: (b.0 - o).into(),
                rotation: b.2.into(),
                user_data: 0,
            })
            .collect();
        let frame = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(v3(o))
                .friction(0.6)
                .collision_group(group.clone()),
        )?;
        let parts: Vec<Vis> = boxes
            .iter()
            .map(|b| Vis {
                kind: "box",
                dims: b.1,
                at: b.0 - o,
                rot: b.2,
                colour: b.3.clone(),
            })
            .collect();
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((o, Quat::IDENTITY));
        self.objs[id].mat = "metal";
        // the platen, hanging at its highest on its slider, held there by its motor
        let ph = Vec3::from(PLATEN) / 2.0;
        let p_at = Vec3::new(bx, floor + PLATEN_UP + ph.y, bz);
        let platen = self.world.create_body(
            &Shape::new_box(ph.into())?,
            &BodySettings::new_dynamic()
                .position(v3(p_at))
                .mass(PLATEN_KG)
                .friction(0.6)
                .allow_sleeping(false)
                .collision_group(group.clone()),
        )?;
        let mut pv = vec![Vis {
            kind: "box",
            dims: ph.to_array(),
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: dark.clone(),
        }];
        // (its rams up into the beams, drawn)
        for sx in [-1.0, 1.0] {
            pv.push(Vis {
                kind: "cyl",
                dims: [1.6, 0.22, 0.0],
                at: Vec3::new(sx * 1.8, ph.y + 1.6, 0.0),
                rot: Quat::IDENTITY,
                colour: json!({"hex": "#d9d9d9"}),
            });
        }
        let pid = self.add_obj(Some(platen), None, pv);
        self.objs[pid].mat = "metal";
        let slider = SliderConstraintSettings::new(v3(p_at), Vec3::Y.into(), Vec3::X.into())
            .limits(-(PLATEN_UP - 0.1), 0.0)
            .motor(MotorSettings::default().force_limits(-PRESS_FORCE, PRESS_FORCE));
        let down = self.world.create_constraint(frame, platen, &slider)?;
        // the pusher, back behind the table, on its slider toward the bed
        let push_half = Vec3::new(2.4, 0.55, 0.15);
        let r_at = Vec3::new(bx, floor + 0.6, ram_z);
        let pusher = self.world.create_body(
            &Shape::new_box(push_half.into())?,
            &BodySettings::new_dynamic()
                .position(v3(r_at))
                .mass(1500.0)
                .friction(0.4)
                .allow_sleeping(false)
                .gravity_factor(0.0)
                .collision_group(group.clone()),
        )?;
        let rid = self.add_obj(
            Some(pusher),
            None,
            vec![Vis {
                kind: "box",
                dims: push_half.to_array(),
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: steel.clone(),
            }],
        );
        self.objs[rid].mat = "metal";
        let ps = SliderConstraintSettings::new(v3(r_at), Vec3::Z.into(), Vec3::Y.into())
            .limits(0.0, PUSH_STROKE)
            .motor(MotorSettings::default().force_limits(-PUSH_FORCE, PUSH_FORCE));
        let push = self.world.create_constraint(frame, pusher, &ps)?;
        self.junk.press = Some(Press {
            frame,
            platen,
            pusher,
            down: Axis::new(down, PLATEN_FREE),
            push: Axis::new(push, PUSH_SPEED),
            step: PressStep::Open,
            table: None,
            bed: None,
            most: 0.0,
            crushed: 0,
            times: Vec::new(),
            forces: Vec::new(),
        });
        Ok(())
    }

    // ------------------------------------------------------------------------- the crane

    /// The gantry crane (see the module's note), parked.
    fn make_yard_crane(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let group = self.junk_group()?;
        let yellow = json!({"hex": "#e0a81e"});
        let dark = json!({"hex": "#2e2e30"});
        let [px, pz] = PARK;
        let zc = (BRIDGE_Z[0] + BRIDGE_Z[1]) / 2.0;
        let o = Vec3::new(px, 0.0, zc);
        // the portal: a leg on each rail, its bogie under it, the girder over them
        let mut boxes: Vec<(Vec3, [f32; 3], Quat, Value)> = Vec::new();
        // (each leg a portal of two posts either side of the trolley's way, so what it carries
        // passes between them; joined over by a beam under the girder)
        for z in RAIL_Z {
            for sx in [-1.0f32, 1.0] {
                boxes.push((
                    Vec3::new(sx * LEG_APART, (GIRDER_Y - 0.5) / 2.0 + 0.6, z - zc),
                    [0.4, (GIRDER_Y - 0.5) / 2.0 - 0.3, 0.4],
                    Quat::IDENTITY,
                    yellow.clone(),
                ));
            }
            boxes.push((
                Vec3::new(0.0, GIRDER_Y - 0.25, z - zc),
                [LEG_APART + 0.4, 0.35, 0.45],
                Quat::IDENTITY,
                yellow.clone(),
            ));
            boxes.push((
                Vec3::new(0.0, 0.5, z - zc),
                [LEG_APART + 0.8, 0.35, 0.5],
                Quat::IDENTITY,
                dark.clone(),
            ));
        }
        boxes.push((
            Vec3::new(0.0, GIRDER_Y + 0.6, 0.0),
            [0.7, 0.6, (BRIDGE_Z[1] - BRIDGE_Z[0]) / 2.0],
            Quat::IDENTITY,
            yellow.clone(),
        ));
        let shapes: Vec<Shape> = boxes
            .iter()
            .map(|b| Shape::new_box(Vec3::from(b.1).into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = boxes
            .iter()
            .zip(shapes.iter())
            .map(|(b, s)| oxijolt::CompoundChild {
                shape: s,
                position: b.0.into(),
                rotation: b.2.into(),
                user_data: 0,
            })
            .collect();
        let gantry = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_dynamic()
                .position(v3(o))
                .mass(GANTRY_KG)
                .allow_sleeping(false)
                .collision_group(group.clone()),
        )?;
        let mut gv: Vec<Vis> = boxes
            .iter()
            .map(|b| Vis {
                kind: "box",
                dims: b.1,
                at: b.0,
                rot: b.2,
                colour: b.3.clone(),
            })
            .collect();
        // (the portals' knee braces, drawn)
        for z in RAIL_Z {
            for sx in [-1.0f32, 1.0] {
                gv.push(Vis {
                    kind: "box",
                    dims: [0.12, 1.2, 0.12],
                    at: Vec3::new(sx * (LEG_APART - 0.8), GIRDER_Y - 1.2, z - zc),
                    rot: Quat::from_rotation_z(sx * 0.7),
                    colour: yellow.clone(),
                });
            }
        }
        let gid = self.add_obj(Some(gantry), None, gv);
        self.objs[gid].mat = "metal";
        // the rails, drawn on the ground, and an anchor under it for the portal's slider
        let steel = json!({"hex": "#8c8c8c"});
        let rails: Vec<(Vec3, [f32; 3], Quat, Value)> = RAIL_Z
            .iter()
            .map(|&z| {
                (
                    Vec3::new((GANTRY_X[0] + GANTRY_X[1]) / 2.0, 0.03, z),
                    [(GANTRY_X[1] - GANTRY_X[0]) / 2.0 + 3.0, 0.03, 0.12],
                    Quat::IDENTITY,
                    steel.clone(),
                )
            })
            .collect();
        self.junk_static(&rails, 0.6, "metal", false)?;
        let anchor = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5))?,
            &BodySettings::new_static()
                .position(RVec3::new(px, -5.0, zc))
                .collision_group(group.clone()),
        )?;
        let xs = SliderConstraintSettings::new(v3(o), Vec3::X.into(), Vec3::Y.into())
            .limits(GANTRY_X[0] - px, GANTRY_X[1] - px)
            .motor(MotorSettings::default().force_limits(-GANTRY_FORCE, GANTRY_FORCE));
        let xj = self.world.create_constraint(anchor, gantry, &xs)?;
        // the trolley under the girder
        let t_at = Vec3::new(px, GIRDER_Y - 0.5, pz);
        let t_half = Vec3::new(1.4, 0.5, 1.4);
        let trolley = self.world.create_body(
            &Shape::new_box(t_half.into())?,
            &BodySettings::new_dynamic()
                .position(v3(t_at))
                .mass(TROLLEY_KG)
                .allow_sleeping(false)
                .collision_group(group.clone()),
        )?;
        let tv = vec![
            Vis {
                kind: "box",
                dims: t_half.to_array(),
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            },
            // (the mast's sleeve hanging under it)
            Vis {
                kind: "box",
                dims: [0.32, 2.4, 0.32],
                at: Vec3::new(0.0, -2.9, 0.0),
                rot: Quat::IDENTITY,
                colour: yellow.clone(),
            },
        ];
        let tid = self.add_obj(Some(trolley), None, tv);
        self.objs[tid].mat = "metal";
        let zs = SliderConstraintSettings::new(v3(t_at), Vec3::Z.into(), Vec3::Y.into())
            .limits(TROLLEY_Z[0] - pz, TROLLEY_Z[1] - pz)
            .motor(MotorSettings::default().force_limits(-TROLLEY_FORCE, TROLLEY_FORCE));
        let zj = self.world.create_constraint(gantry, trolley, &zs)?;
        // the magnet on its mast, at its highest
        let floor = self.floor_at(px, pz, 2.0);
        let m_at = Vec3::new(px, floor + MAGNET_HIGH + MAGNET_HALF[1], pz);
        let m_half = Vec3::new(MAGNET_HALF[0], MAGNET_HALF[1], MAGNET_HALF[0]);
        let magnet = self.world.create_body(
            &Shape::new_box(m_half.into())?,
            &BodySettings::new_dynamic()
                .position(v3(m_at))
                .mass(MAGNET_KG)
                .friction(0.8)
                .allow_sleeping(false)
                .collision_group(group.clone()),
        )?;
        let mv = vec![
            Vis {
                kind: "cyl",
                dims: [MAGNET_HALF[1], MAGNET_HALF[0], 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            },
            Vis {
                kind: "box",
                dims: [0.22, 2.6, 0.22],
                at: Vec3::new(0.0, MAGNET_HALF[1] + 2.6, 0.0),
                rot: Quat::IDENTITY,
                colour: json!({"hex": "#cfcfcf"}),
            },
        ];
        let mid = self.add_obj(Some(magnet), None, mv);
        self.objs[mid].mat = "metal";
        let ys = SliderConstraintSettings::new(v3(m_at), Vec3::Y.into(), Vec3::X.into())
            .limits(MAGNET_LOW - MAGNET_HIGH, 0.0)
            .motor(MotorSettings::default().force_limits(-MAST_DOWN, MAST_FORCE));
        let yj = self.world.create_constraint(trolley, magnet, &ys)?;
        let mut crane = Crane {
            gantry,
            trolley,
            magnet,
            x: Axis::new(xj, GANTRY_SPEED),
            z: Axis::new(zj, TROLLEY_SPEED),
            y: Axis::new(yj, MAST_SPEED),
            step: Step::Idle,
            job: None,
            hold: None,
            pulls: VecDeque::new(),
            last_y: 0.0,
            still: 0,
            moves: 0,
        };
        // (its sliders count from where each was made: the park, the magnet at its highest)
        crane.x.target = 0.0;
        crane.z.target = 0.0;
        crane.y.target = 0.0;
        self.junk.crane = Some(crane);
        // its operator, a robot on its post on the south portal's foot beside the leg, riding the
        // crane along its rails, facing along the bridge (D-154; the owner: "crane")
        self.robot_on(
            gantry,
            Vec3::new(
                LEG_APART - 1.0,
                0.85 + crate::robot::WINDOW_EYE,
                RAIL_Z[0] - zc,
            ),
            0.0,
        );
        Ok(())
    }

    /// The magnet's face's height over the ground at the park (m).
    fn magnet_face(&self) -> f32 {
        let Some(c) = &self.junk.crane else {
            return 0.0;
        };
        self.body_at(c.magnet).y - MAGNET_HALF[1]
    }

    /// The crane's targets for its magnet over (x, z) with its face at `y` over the ground.
    fn crane_aim(&mut self, x: f32, z: f32, y: Option<f32>) {
        let [px, pz] = PARK;
        let floor = self.floor_at(px, pz, 2.0);
        let Some(c) = self.junk.crane.as_mut() else {
            return;
        };
        c.x.target = (x - px).clamp(GANTRY_X[0] - px, GANTRY_X[1] - px);
        c.z.target = (z - pz).clamp(TROLLEY_Z[0] - pz, TROLLEY_Z[1] - pz);
        if let Some(y) = y {
            c.y.target = (y - floor - MAGNET_HIGH).clamp(MAGNET_LOW - MAGNET_HIGH, 0.0);
        }
    }

    /// Where a wreck lies now (its middle), its top's height, and the body the magnet takes.
    fn wreck_place(&self, w: Wreck) -> Option<(Vec3, f32, BodyId)> {
        match w {
            Wreck::Hulk(h) => {
                let hk = self.junk.hulks.get(h)?;
                if hk.gone {
                    return None;
                }
                let (p, _) = pose(&self.world, hk.body)?;
                Some((p, p.y + hk.high, hk.body))
            }
            Wreck::Veh(s) => {
                let v = self.vehs.get(s)?;
                let (p, r) = pose(&self.world, v.built.chassis)?;
                let (lo, hi) = v.bounds;
                let mid = p + r * Vec3::new((lo.x + hi.x) / 2.0, 0.0, (lo.z + hi.z) / 2.0);
                // (its roof's top: the highest panel still on it over its middle)
                let top = self
                    .roof_of(s)
                    .unwrap_or((p + r * Vec3::new(0.0, hi.y, 0.0)).y);
                Some((mid.with_y(p.y), top, v.built.chassis))
            }
        }
    }

    /// The top of vehicle `s`'s highest panel still on it within a metre of its middle (m).
    fn roof_of(&self, s: usize) -> Option<f32> {
        let v = &self.vehs[s];
        let (cp, _) = pose(&self.world, v.built.chassis)?;
        let mut top: Option<f32> = None;
        for p in v.built.panels.iter().filter(|p| p.weld.is_some()) {
            let Some((at, r)) = pose(&self.world, p.body) else {
                continue;
            };
            if (at - cp).with_y(0.0).length() > 1.2 {
                continue;
            }
            let e = (r * p.half).abs().y.max(p.half.y);
            let t = at.y + e;
            top = Some(top.map_or(t, |a: f32| a.max(t)));
        }
        top
    }

    /// Where a destination is (x, z) and the top of what a load sets down on there.
    fn dest_place(&self, d: Dest) -> (f32, f32, f32) {
        match d {
            Dest::Slot(i) => {
                let s = &self.junk.slots[i];
                let base = match s.under {
                    Some(u) => self.wreck_top(self.junk.slots[u].holds.map(|h| h.0)),
                    None => self.floor_at(s.at[0], s.at[1], 3.0),
                };
                (s.at[0], s.at[1], base)
            }
            Dest::Runner(i) => {
                let [x, z] = RUNNERS[i];
                (x, z, self.floor_at(x, z, 3.0))
            }
            Dest::Press => {
                let [x, z] = TABLE;
                (x, z, self.floor_at(x, z, 2.0))
            }
        }
    }

    /// Each tick before the step: the crane's job and its sliders, the press's, the magnet's hold
    /// judged; every second the yard's business (`yard_tick`).
    pub(crate) fn junk_tick(&mut self) {
        if !self.junk.made {
            return;
        }
        if self.tick % 60 == 0 {
            self.yard_tick();
        }
        self.yard_crane_tick();
        self.press_tick();
        self.junk_gates_tick();
        // (crushed blocks faded out: gone)
        let tick = self.tick;
        let due: Vec<usize> = self
            .junk
            .leaving
            .iter()
            .filter(|(_, t)| tick >= *t)
            .map(|(o, _)| *o)
            .collect();
        self.junk.leaving.retain(|(_, t)| tick < *t);
        for o in due {
            self.remove_obj(o);
        }
        if let Some(c) = self.junk.crane.as_mut() {
            let bodies = [c.gantry, c.trolley, c.magnet];
            c.x.tend(&mut self.world, &bodies);
            c.z.tend(&mut self.world, &bodies);
            c.y.tend(&mut self.world, &bodies);
        }
        if let Some(p) = self.junk.press.as_mut() {
            let bodies = [p.platen, p.pusher];
            p.down.tend(&mut self.world, &bodies);
            p.push.tend(&mut self.world, &bodies);
        }
    }

    /// The yard's gates: open while a tow truck is near either (it comes in by one and leaves by
    /// the other), shut once none is and nothing stands in them; E on them as on any gate.
    fn junk_gates_tick(&mut self) {
        if self.tick % 30 != 0 {
            return;
        }
        let gates = self.junk.gates.clone();
        for (k, &i) in gates.iter().enumerate() {
            let x = if k == 0 { GATE_IN } else { GATE_OUT };
            let mid = Vec3::new(x, 0.0, YARD[1]);
            let near = self.tow_near(mid, 22.0);
            let open = self.gates.get(i).is_some_and(|g| g.open);
            if near && !open {
                self.set_gate(i, true);
                self.tow.opened.push(i);
            } else if !near && open && self.tow.opened.contains(&i) && !self.gate_blocked(mid) {
                self.set_gate(i, false);
                self.tow.opened.retain(|&g| g != i);
            }
        }
    }

    /// Whether a vehicle or a player stands in a gate's opening at `mid`.
    fn gate_blocked(&self, mid: Vec3) -> bool {
        let inside =
            |p: Vec3| (p.x - mid.x).abs() < GATE_WIDE / 2.0 + 1.0 && (p.z - mid.z).abs() < 6.5;
        self.vehs
            .iter()
            .any(|v| pose(&self.world, v.built.chassis).is_some_and(|(p, _)| inside(p)))
            || self.players.iter().any(|p| {
                p.character
                    .and_then(|c| self.world.character(c).ok())
                    .is_some_and(|c| inside(Vec3::from(c.position())))
            })
    }

    /// Every second: what came in is given a place (or the press), a wreck in a place gone or
    /// driven off is forgotten, and the crane given its next move.
    fn yard_tick(&mut self) {
        // places whose wreck went (erased, cleared, crushed) or drove off: free
        for i in 0..self.junk.slots.len() {
            if let Some((w, _)) = self.junk.slots[i].holds {
                let here = self.junk.slots[i].at;
                let ok = match w {
                    Wreck::Hulk(h) => !self.junk.hulks[h].gone,
                    Wreck::Veh(s) => {
                        self.standing(s)
                            && pose(&self.world, self.vehs[s].built.chassis).is_some_and(
                                |(p, _)| {
                                    (p.with_y(0.0) - Vec3::new(here[0], 0.0, here[1])).length()
                                        < 4.0
                                },
                            )
                    }
                };
                let moving = self
                    .junk
                    .crane
                    .as_ref()
                    .and_then(|c| c.job)
                    .is_some_and(|m| m.what == w);
                if !ok && !moving {
                    self.junk.slots[i].holds = None;
                }
            }
        }
        for r in 0..RUNNERS.len() {
            if let Some(s) = self.junk.runners[r] {
                let [x, z] = RUNNERS[r];
                let here = self.standing(s)
                    && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| {
                        (p.with_y(0.0) - Vec3::new(x, 0.0, z)).length() < 4.0
                    });
                let moving = self
                    .junk
                    .crane
                    .as_ref()
                    .and_then(|c| c.job)
                    .is_some_and(|m| m.what == Wreck::Veh(s));
                if !here && !moving {
                    self.junk.runners[r] = None;
                }
            }
        }
        self.junk.held.retain(|&s| s < self.vehs.len());
        let busy = self
            .junk
            .crane
            .as_ref()
            .is_none_or(|c| c.job.is_some() || c.step != Step::Idle);
        if busy {
            return;
        }
        // the next move: what waits at the drop first
        self.junk.dropped.retain(|&s| s < self.vehs.len());
        let dropped = self.junk.dropped.clone();
        for s in dropped {
            if !self.standing(s) || self.occupied(s) {
                self.junk.dropped.retain(|&d| d != s);
                continue;
            }
            // (still hooked behind a truck: not yet)
            if self.tow_hooked(s) {
                continue;
            }
            let lost = {
                let v = &self.vehs[s];
                v.built.panels.iter().filter(|p| p.weld.is_none()).count() as f32
                    / v.built.panels.len().max(1) as f32
            };
            let demolished = self.vehs[s].burning || lost >= DEMOLISHED;
            let to = if demolished {
                self.press_free().then_some(Dest::Press)
            } else if !self.wrecked(s) {
                match (0..RUNNERS.len()).find(|&r| self.junk.runners[r].is_none()) {
                    Some(r) => Some(Dest::Runner(r)),
                    None => self.place_or_press(),
                }
            } else {
                self.place_or_press()
            };
            match to {
                Some(Dest::Press) if !demolished && self.junk.free_slot().is_none() => {
                    // full: the oldest to the press, then this to its place
                    if let Some(i) = self.junk.oldest()
                        && let Some((w, _)) = self.junk.slots[i].holds
                    {
                        println!("play: the junk yard is full: its oldest wreck to the press");
                        self.crane_start(Move {
                            what: w,
                            to: Dest::Press,
                        });
                    }
                    return;
                }
                Some(d) => {
                    self.junk.dropped.retain(|&x| x != s);
                    self.crane_start(Move {
                        what: Wreck::Veh(s),
                        to: d,
                    });
                    return;
                }
                None => {}
            }
        }
        // nothing waiting: park
        if let Some(c) = self.junk.crane.as_ref()
            && c.step == Step::Idle
        {
            let [px, pz] = PARK;
            self.crane_aim(px, pz, Some(MAGNET_HIGH));
        }
    }

    /// A free place, or the press when the yard is full (and the press free).
    fn place_or_press(&self) -> Option<Dest> {
        match self.junk.free_slot() {
            Some(i) => Some(Dest::Slot(i)),
            None => self.press_free().then_some(Dest::Press),
        }
    }

    /// Whether the press's table is free and it is open.
    fn press_free(&self) -> bool {
        self.junk
            .press
            .as_ref()
            .is_some_and(|p| p.table.is_none() && p.step == PressStep::Open)
    }

    /// The crane set to move `m`.
    pub(crate) fn crane_start(&mut self, m: Move) {
        let Some((at, _, _)) = self.wreck_place(m.what) else {
            return;
        };
        self.crane_aim(at.x, at.z, Some(CARRY.max(self.magnet_face())));
        if let Some(c) = self.junk.crane.as_mut() {
            c.job = Some(m);
            c.step = Step::Over;
        }
        // (its place taken before it gets there, so nothing else is sent to it)
        match m.to {
            Dest::Slot(i) => self.junk.slots[i].holds = Some((m.what, self.tick as i64)),
            Dest::Runner(r) => {
                if let Wreck::Veh(s) = m.what {
                    self.junk.runners[r] = Some(s);
                }
            }
            Dest::Press => {
                if let Some(p) = self.junk.press.as_mut() {
                    p.table = Some(m.what);
                }
            }
        }
        // (and freed where it was)
        for i in 0..self.junk.slots.len() {
            if self.junk.slots[i].holds.is_some_and(|h| h.0 == m.what) && m.to != Dest::Slot(i) {
                self.junk.slots[i].holds = None;
            }
        }
        if let Wreck::Veh(s) = m.what {
            for r in 0..RUNNERS.len() {
                if self.junk.runners[r] == Some(s) && m.to != Dest::Runner(r) {
                    self.junk.runners[r] = None;
                }
            }
            if !self.junk.held.contains(&s) {
                self.junk.held.push(s);
            }
        }
        println!("play: the junk yard's crane: {:?} to {:?}", m.what, m.to);
    }

    /// The crane's job each tick.
    fn yard_crane_tick(&mut self) {
        let Some(c) = self.junk.crane.as_ref() else {
            return;
        };
        let (step, job) = (c.step.clone(), c.job);
        let tick = self.tick;
        let face = self.magnet_face();
        let near = |c: &Crane, w: &PhysicsWorld| c.x.there(w, 0.08) && c.z.there(w, 0.08);
        // the hold's pull judged
        if let Some((hold, _)) = self.junk.crane.as_ref().and_then(|c| c.hold) {
            let pull = self
                .world
                .constraint(hold)
                .map_or(0.0, |h| Vec3::from(h.total_lambda_position()).length() / DT);
            let c = self.junk.crane.as_mut().unwrap();
            c.pulls.push_back(pull);
            if c.pulls.len() > HOLD_TICKS {
                c.pulls.pop_front();
            }
            let mean = c.pulls.iter().sum::<f32>() / c.pulls.len() as f32;
            if std::env::var_os("JUNK_TRACE").is_some() && tick % 10 == 0 {
                println!(
                    "play: the crane's hold pulls {:.1} kN (mean {:.1}), {:?}, face {face:.2}",
                    pull / 1000.0,
                    mean / 1000.0,
                    c.step
                );
            }
            if c.pulls.len() == HOLD_TICKS && mean > MAGNET_HOLDS {
                println!(
                    "play: the crane's magnet let go its load ({:.0} kN)",
                    mean / 1000.0
                );
                self.magnet_off();
            }
        }
        let Some(m) = job else {
            return;
        };
        match step {
            Step::Idle => {}
            Step::Over => {
                // follow it (it may still roll a little), then down
                if let Some((at, _, _)) = self.wreck_place(m.what) {
                    self.crane_aim(at.x, at.z, None);
                }
                let c = self.junk.crane.as_ref().unwrap();
                if near(c, &self.world) && c.y.there(&self.world, 0.1) {
                    let top = self.wreck_place(m.what).map_or(0.0, |w| w.1);
                    // (down to a little under its top: the magnet stops on it)
                    self.junk.crane.as_mut().unwrap().y.target -= 0.0;
                    let [px, pz] = PARK;
                    let floor = self.floor_at(px, pz, 2.0);
                    let c = self.junk.crane.as_mut().unwrap();
                    c.y.target =
                        (top - 0.3 - floor - MAGNET_HIGH).clamp(MAGNET_LOW - MAGNET_HIGH, 0.0);
                    c.step = Step::Lower(tick);
                    c.still = 0;
                    c.last_y = face;
                }
                if self.wreck_place(m.what).is_none() {
                    self.crane_drop_job();
                }
            }
            Step::Lower(t0) => {
                let c = self.junk.crane.as_mut().unwrap();
                if (face - c.last_y).abs() < 0.002 {
                    c.still += 1;
                } else {
                    c.still = 0;
                }
                c.last_y = face;
                let stopped = c.still > 12 || c.y.there(&self.world, 0.02);
                if stopped {
                    let Some((_, top, body)) = self.wreck_place(m.what) else {
                        self.crane_drop_job();
                        return;
                    };
                    if (face - top).abs() < MAGNET_REACH + 0.25 {
                        // (eased off what it rests on a moment, so its hold takes the load as it
                        // hangs and not the press of the magnet's weight on the roof)
                        self.crane_aim_up(face + 0.03);
                        let c = self.junk.crane.as_mut().unwrap();
                        c.step = Step::Grab(tick, body);
                    } else if (tick - t0) as f32 * DT > 20.0 {
                        println!(
                            "play: the crane could not reach its load (face {face:.2}, top {top:.2})"
                        );
                        self.crane_aim_up(CARRY);
                        self.crane_drop_job();
                    }
                }
            }
            Step::Grab(t1, body) => {
                if (tick - t1) as f32 * DT > 0.3 {
                    self.magnet_on(body);
                    self.crane_aim_up(CARRY);
                    self.junk.crane.as_mut().unwrap().step = Step::Lift;
                }
            }
            Step::Lift => {
                if self.junk.crane.as_ref().unwrap().hold.is_none() {
                    self.crane_aim_up(CARRY);
                    self.crane_drop_job();
                    return;
                }
                let c = self.junk.crane.as_ref().unwrap();
                if c.y.there(&self.world, 0.1) {
                    let (x, z, _) = self.dest_place(m.to);
                    self.crane_aim(x, z, None);
                    self.junk.crane.as_mut().unwrap().step = Step::Carry;
                }
            }
            Step::Carry => {
                if self.junk.crane.as_ref().unwrap().hold.is_none() {
                    self.crane_aim_up(CARRY);
                    self.crane_drop_job();
                    return;
                }
                let c = self.junk.crane.as_ref().unwrap();
                if near(c, &self.world) {
                    // down until what it carries sits on what is under it
                    let (_, _, base) = self.dest_place(m.to);
                    let below = self.load_below_face(m.what);
                    let want = base + below - 0.25;
                    self.crane_aim_up(want);
                    let c = self.junk.crane.as_mut().unwrap();
                    c.step = Step::Set(tick);
                    c.still = 0;
                    c.last_y = face;
                }
            }
            Step::Set(t0) => {
                let c = self.junk.crane.as_mut().unwrap();
                if (face - c.last_y).abs() < 0.002 {
                    c.still += 1;
                } else {
                    c.still = 0;
                }
                c.last_y = face;
                if c.still > 15 || c.y.there(&self.world, 0.02) || (tick - t0) as f32 * DT > 20.0 {
                    self.magnet_off();
                    self.crane_aim_up(CARRY);
                    self.junk.crane.as_mut().unwrap().step = Step::Up;
                    self.crane_set_down(m);
                }
            }
            Step::Up => {
                let c = self.junk.crane.as_mut().unwrap();
                if c.y.there(&self.world, 0.15) {
                    c.step = Step::Idle;
                    c.job = None;
                    c.moves += 1;
                }
            }
        }
    }

    /// The magnet's face this far over what it carries' underside (m, from how it hangs now).
    fn load_below_face(&self, w: Wreck) -> f32 {
        let face = self.magnet_face();
        let low = match w {
            Wreck::Hulk(h) => self
                .junk
                .hulks
                .get(h)
                .map_or(face, |hk| self.body_at(hk.body).y),
            Wreck::Veh(s) => {
                let v = &self.vehs[s];
                pose(&self.world, v.built.chassis).map_or(face, |(p, _)| {
                    // (its wheels' feet: its chassis's centre less its ride height)
                    let w = &v.file.wheels;
                    p.y + w.attach - w.suspension[1] - w.radius
                })
            }
        };
        (face - low).max(0.3)
    }

    fn crane_aim_up(&mut self, face: f32) {
        let [px, pz] = PARK;
        let floor = self.floor_at(px, pz, 2.0);
        if let Some(c) = self.junk.crane.as_mut() {
            c.y.target = (face - floor - MAGNET_HIGH).clamp(MAGNET_LOW - MAGNET_HIGH, 0.0);
        }
    }

    /// The job given up (its load gone, or not reached): its places put back as they stand.
    fn crane_drop_job(&mut self) {
        if let Some(c) = self.junk.crane.as_mut() {
            c.job = None;
            c.step = Step::Up;
        }
        if let Some(p) = self.junk.press.as_mut()
            && p.step == PressStep::Open
        {
            p.table = None;
        }
    }

    /// The magnet takes hold of `body` where it touches it.
    fn magnet_on(&mut self, body: BodyId) {
        let Some(c) = self.junk.crane.as_ref() else {
            return;
        };
        let magnet = c.magnet;
        let at = self.body_at(magnet);
        let settings = FixedConstraintSettings::new(v3(at), Vec3::X.into(), Vec3::Y.into())
            .auto_detect_point(true);
        if let Ok(j) = self.world.create_constraint(magnet, body, &settings) {
            let c = self.junk.crane.as_mut().unwrap();
            c.hold = Some((j, body));
            c.pulls.clear();
            if let Ok(mut b) = self.world.body_mut(body) {
                b.activate();
            }
            // (a car lifted: its hand brake off is no matter; it hangs)
            self.event("knock", at, json!({"m": "metal"}));
        }
    }

    fn magnet_off(&mut self) {
        let Some(c) = self.junk.crane.as_mut() else {
            return;
        };
        if let Some((j, b)) = c.hold.take() {
            let _ = self.world.remove_constraint(j);
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
            }
        }
    }

    /// A load set down where its move took it: on the press's table it waits for the pusher; a
    /// car left parked, braked.
    fn crane_set_down(&mut self, m: Move) {
        if let Wreck::Veh(s) = m.what
            && s < self.vehs.len()
            && self.standing(s)
        {
            let v = &mut self.vehs[s];
            v.ign.parked = true;
            v.built.set_input(
                &mut self.world,
                DriverInput {
                    hand_brake: 1.0,
                    ..DriverInput::default()
                },
            );
        }
        if m.to == Dest::Press
            && let Some(p) = self.junk.press.as_mut()
        {
            p.table = Some(m.what);
            p.step = PressStep::Push(self.tick);
            p.push.target = PUSH_STROKE;
        }
    }

    // ------------------------------------------------------------------------- the press at work

    /// The press each tick: push in, back, down and pressing, held, up; destroyed what it crushed.
    fn press_tick(&mut self) {
        let Some(p) = self.junk.press.as_ref() else {
            return;
        };
        let tick = self.tick;
        let secs = |t0: u64| (tick - t0) as f32 * DT;
        match p.step {
            PressStep::Open => {}
            PressStep::Push(t0) => {
                if p.push.there(&self.world, 0.1) || secs(t0) > 14.0 {
                    let p = self.junk.press.as_mut().unwrap();
                    p.push.target = 0.0;
                    p.bed = p.table.take();
                    p.step = PressStep::Back(tick);
                }
            }
            PressStep::Back(t0) => {
                if p.push.there(&self.world, 0.1) || secs(t0) > 14.0 {
                    let p = self.junk.press.as_mut().unwrap();
                    p.step = PressStep::Press(tick);
                    p.down.drive = Some(-PLATEN_FREE);
                    p.most = 0.0;
                    println!("play: the press comes down on {:?}", p.bed);
                }
            }
            PressStep::Press(t0) => self.pressing(t0),
            PressStep::Hold(t0) => {
                if secs(t0) > 1.5 {
                    let p = self.junk.press.as_mut().unwrap();
                    p.down.drive = None;
                    p.down.target = 0.0;
                    p.step = PressStep::Up(tick);
                }
            }
            PressStep::Up(t0) => {
                // (up, and the block left lying a few seconds before it goes)
                if (p.down.there(&self.world, 0.1) && secs(t0) > 6.0) || secs(t0) > 20.0 {
                    let bed = self.junk.press.as_mut().unwrap().bed.take();
                    if let Some(Wreck::Hulk(h)) = bed {
                        self.destroy_hulk(h);
                    }
                    self.junk.press.as_mut().unwrap().step = PressStep::Open;
                }
            }
        }
    }

    /// The platen coming down: free until it bears on what is in the bed, then pressing; what it
    /// presses past its rating gives (`crush_rating`), and flat, it holds.
    fn pressing(&mut self, t0: u64) {
        let tick = self.tick;
        let p = self.junk.press.as_ref().unwrap();
        let platen = p.platen;
        let force_motor = p.down.force(&self.world);
        // (the motor holds the platen's weight up; what it pushes down past that bears on the car)
        let weight = PLATEN_KG * 9.81;
        let bears = (weight - force_motor).max(0.0);
        let bottom = self.body_at(platen).y - PLATEN[1] / 2.0;
        let [bx, bz] = BED;
        let floor = self.floor_at(bx, bz, 2.0);
        let gap = bottom - floor;
        let bed = p.bed;
        // (slowed to its pressing speed 0.3 m short of what lies in the bed: coming down free onto
        // it, the platen's own stop was the most it bore, 9 t at 0.35 m/s in a tick)
        let top = match bed {
            Some(w) => self.wreck_place(w).map(|q| q.1),
            None => None,
        };
        if let Some(top) = top
            && bottom - top < 0.3
        {
            self.junk.press.as_mut().unwrap().down.drive = Some(-PLATEN_PRESS);
        }
        let p = self.junk.press.as_ref().unwrap();
        // a car in the bed: one block once the platen bears on it
        if let Some(Wreck::Veh(s)) = bed
            && bears > 5_000.0
        {
            let h = if self.standing(s) {
                self.hulk_of_vehicle(s)
            } else {
                None
            };
            let p = self.junk.press.as_mut().unwrap();
            p.bed = h.map(Wreck::Hulk);
            self.junk.held.retain(|&x| x != s);
            return;
        }
        let p = self.junk.press.as_mut().unwrap();
        // (what it bears on what lies in the bed: once on it, not its own start)
        if top.is_some_and(|t| bottom - t < 0.05) {
            p.most = p.most.max(bears);
        }
        let Some(Wreck::Hulk(h)) = bed else {
            // (nothing in the bed: down to the block's height and up)
            if gap < BLOCK + 0.05 || (tick - t0) as f32 * DT > 30.0 {
                p.step = PressStep::Hold(tick);
            }
            return;
        };
        if bears > 1_000.0 {
            p.down.drive = Some(-PLATEN_PRESS);
        }
        let hk = &self.junk.hulks[h];
        let w = hk.mass * 9.81;
        let rating = crush_rating(w, hk.high0, hk.high);
        if bears > rating && hk.high > BLOCK + 0.005 {
            // it gives: as far as the platen comes this tick, no further than flat
            let high = (hk.high - PLATEN_PRESS * DT * 1.5)
                .max(BLOCK)
                .min(gap.max(BLOCK));
            if !hk.boxed || (hk.high - high) > 0.0 {
                self.squash_hulk_quiet(h, high);
            }
        }
        let hk = &self.junk.hulks[h];
        if hk.high <= BLOCK + 0.005 || (tick - t0) as f32 * DT > 60.0 {
            let secs = (tick - t0) as f32 * DT;
            let p = self.junk.press.as_mut().unwrap();
            p.crushed += 1;
            p.times.push(secs);
            p.forces.push(p.most);
            p.step = PressStep::Hold(tick);
            let model = self.junk.hulks[h].model;
            println!(
                "play: the press crushed a {model} flat in {secs:.1} s, bearing at most {:.0} kN",
                self.junk.press.as_ref().unwrap().most / 1000.0
            );
            self.squash_hulk(h, self.junk.hulks[h].high);
            self.event("crash", Vec3::new(bx, floor + 1.0, bz), json!({"v": 6.0}));
        }
    }

    /// `squash_hulk`, its drawing sent again only every 4 cm.
    fn squash_hulk_quiet(&mut self, h: usize, high: f32) {
        let hk = &self.junk.hulks[h];
        let drawn = self.objs[hk.obj]
            .parts
            .first()
            .zip(hk.parts.first())
            .map_or(1.0, |(a, b)| {
                if b.dims[1] > 0.0 {
                    a.dims[1] / b.dims[1]
                } else {
                    1.0
                }
            });
        let s_now = high / hk.high0;
        let (mass, half, body) = (hk.mass, hk.half, hk.body);
        self.junk.hulks[h].high = high;
        self.junk.hulks[h].boxed = true;
        if let Ok(shape) = crush_box(half, high)
            && let Ok(mut b) = self.world.body_mut(body)
        {
            b.reset_forces();
            let _ = b.set_shape(&shape, Some(mass), Activation::Activate);
        }
        if (drawn - s_now).abs() * self.junk.hulks[h].high0 > 0.04 {
            self.squash_hulk(h, high);
        }
    }

    /// Whether a tow truck is within `r` m of `p`.
    fn tow_near(&self, p: Vec3, r: f32) -> bool {
        self.tow.trucks.iter().any(|t| {
            t.slot
                .and_then(|s| pose(&self.world, self.vehs.get(s)?.built.chassis))
                .is_some_and(|(q, _)| q.with_y(0.0).distance(p.with_y(0.0)) < r)
        })
    }

    /// Whether the junk yard keeps vehicle `s` from the tidying (D-130 as a backstop only): one in
    /// the yard or brought in, one hooked behind a tow truck, or one a tow truck is on its way to.
    pub(crate) fn junk_keeps(&self, s: usize) -> bool {
        if self.junk.held.contains(&s) || self.junk.dropped.contains(&s) || self.tow_hooked(s) {
            return true;
        }
        if self.tow.trucks.iter().any(|t| t.target == Some(s)) {
            return true;
        }
        self.junk.made
            && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| in_yard(p, 0.0))
    }
}

/// A crushed block's shape: a box `high` m tall from its origin up.
fn crush_box(half: [f32; 2], high: f32) -> Result<Shape, Box<dyn std::error::Error>> {
    let b = Shape::new_box(oxijolt::Vec3::new(half[1], high / 2.0, half[0]))?;
    let child = oxijolt::CompoundChild {
        shape: &b,
        position: oxijolt::Vec3::new(0.0, high / 2.0, 0.0),
        rotation: Quat::IDENTITY.into(),
        user_data: 0,
    };
    Ok(Shape::new_compound(&[child])?)
}

/// How far a drawn part reaches each way from its middle in its parent's frame (a box's turned
/// half sizes; a cylinder's along its axis and round it).
fn vis_extent(v: &Vis) -> Vec3 {
    let m = glam::Mat3::from_quat(v.rot);
    let h = match v.kind {
        "cyl" => Vec3::new(v.dims[1], v.dims[0], v.dims[1]),
        _ => Vec3::from(v.dims),
    };
    Vec3::new(
        m.x_axis.x.abs() * h.x + m.y_axis.x.abs() * h.y + m.z_axis.x.abs() * h.z,
        m.x_axis.y.abs() * h.x + m.y_axis.y.abs() * h.y + m.z_axis.y.abs() * h.z,
        m.x_axis.z.abs() * h.x + m.y_axis.z.abs() * h.y + m.z_axis.z.abs() * h.z,
    )
}

/// A part squashed down toward its frame's floor to `s` of its height: its middle's height and
/// its size up and down scaled, each of its own axes by how far it stands up.
fn squashed(v: &Vis, s: f32) -> Vis {
    let m = glam::Mat3::from_quat(v.rot);
    let k = |axis: Vec3| 1.0 - (1.0 - s) * axis.y.abs();
    let mut dims = v.dims;
    match v.kind {
        "cyl" => {
            dims[1] *= k(Vec3::Y).max(s);
        }
        _ => {
            dims[0] *= k(m.x_axis);
            dims[1] *= k(m.y_axis);
            dims[2] *= k(m.z_axis);
        }
    }
    let mut out = Vis {
        kind: v.kind,
        dims,
        at: Vec3::new(v.at.x, v.at.y * s, v.at.z),
        rot: v.rot,
        colour: v.colour.clone(),
    };
    // (spread a little as it flattens)
    out.at.x *= 1.0 + (1.0 - s) * 0.08;
    out.at.z *= 1.0 + (1.0 - s) * 0.04;
    out
}

impl Game {
    /// For pictures: `PLAY_JUNK_DEMO=at,again` sends the crane, `at` s in and every `again` s
    /// after, with the oldest wreck it can reach to the press; `PLAY_TOW_DEMO=x,z,heading[,model]`
    /// (several split by `;`) sets a wrecked sedan (or that model) down in the street there at the
    /// first step for a tow truck to take.
    pub(crate) fn junk_demo(&mut self) {
        if !self.junk.made {
            return;
        }
        if self.tick == 2
            && let Ok(v) = std::env::var("PLAY_TOW_DEMO")
        {
            // (`x,z,heading[,model]`, several split by `;`)
            for one in v.split(';') {
                let parts: Vec<&str> = one.split(',').collect();
                let n: Vec<f32> = parts
                    .iter()
                    .take(3)
                    .filter_map(|s| s.parse().ok())
                    .collect();
                let model: &'static str = match parts.get(3).copied() {
                    Some("wagon") => "wagon",
                    Some("hatch") => "hatch",
                    Some("mini") => "mini",
                    Some("pickup") => "pickup",
                    _ => "sedan",
                };
                if let [x, z, heading] = n[..]
                    && let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(model)))
                {
                    tune(&mut file);
                    let floor = self.floor_at(x, z, 3.0);
                    let group = self.vehs.len() as u32 + 1;
                    if let Ok(s) = self.spawn_vehicle(
                        model,
                        file,
                        group,
                        Vec3::new(x, floor, z),
                        heading,
                        false,
                        None,
                    ) {
                        if let Some(p) = self.vehs[s]
                            .built
                            .panels
                            .iter_mut()
                            .find(|p| p.id == "engine")
                        {
                            p.detach(&mut self.world);
                        }
                        println!(
                            "play: PLAY_TOW_DEMO: a wrecked {model} at ({x:.0}, {z:.0}), slot {s}"
                        );
                    }
                }
            }
        }
        let Ok(v) = std::env::var("PLAY_JUNK_DEMO") else {
            return;
        };
        let n: Vec<f32> = v.split(',').filter_map(|s| s.parse().ok()).collect();
        let (at, again) = (
            n.first().copied().unwrap_or(30.0),
            n.get(1).copied().unwrap_or(0.0),
        );
        let t = self.tick as f32 * DT;
        let due = if again > 0.0 && t >= at {
            ((t - at) / again).fract() * again < DT * 0.5
        } else {
            (t - at).abs() < DT * 0.5
        };
        if due
            && self.press_free()
            && self.junk.crane.as_ref().is_some_and(|c| c.job.is_none())
            && let Some(i) = self.junk.oldest()
            && let Some((w, _)) = self.junk.slots[i].holds
        {
            println!("play: PLAY_JUNK_DEMO: the oldest wreck to the press");
            self.crane_start(Move {
                what: w,
                to: Dest::Press,
            });
        }
    }
}
