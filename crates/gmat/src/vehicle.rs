//! Vehicles as data (D-14): a TOML file in `vehicles/` gives the chassis, the wheels, the
//! engine and gearbox, and the panels, which are bodies of their own welded to the chassis
//! and torn off when the weld carries more than they are rated for (the one breakage rule).
//! The drive is Jolt's wheeled vehicle: each wheel finds the ground by a cast, and the
//! engine, brakes and tyres act through the constraint. Nothing holds the vehicle upright;
//! it rolls when the physics says so.
//!
//! A bike is Jolt's motorcycle with its lean controller and its pitch and roll limit off:
//! nothing but its rider keeps it up. The rider holds the bars and steers into a fall, the
//! way a rider balances; it can only do that moving, and only while it is still on the bike.

use std::path::Path;

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, BodySettings, BroadPhaseLayer, CollisionGroup, CollisionLayers, ConstraintId,
    DriverInput, FixedConstraint, FixedConstraintSettings, GroupFilterTableBuilder,
    HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState, Motorcycle,
    MotorcycleSettings, ObjectLayer, PhysicsWorld, PointConstraint, PointConstraintSettings, RVec3,
    Shape, SixDofAxis, SixDofConstraint, SixDofConstraintAxis, SixDofConstraintSettings,
    SliderConstraint, SliderConstraintSettings, SpringSettings, SwingType, TrackedDriverInput,
    TrackedVehicle, TrackedVehicleSettings, TrackedWheelSettings, VehicleAntiRollBar,
    VehicleCollisionTester, VehicleDifferentialSettings, VehicleEngineSettings, VehicleId,
    VehicleTrackSettings, VehicleTransmissionSettings, WheelSettings, WheeledVehicleSettings,
    WorldSettings,
};
use serde::Deserialize;

use lab::replay::{Kind, Recorder};
use lab::world::{DT, solver_steps};

/// The layers of a world with vehicles: the two every world has, then a panel's, which
/// collides with everything but which the wheels' casts never meet (a wheel would rest its
/// suspension on its own fender), the wheels' casts' own, which has no bodies, and flesh's
/// (D-93: the game's zombies, their pieces and the dead), which collides with everything but
/// the wheels' casts too: a wheel stood on a cut leg as on a rigid step, Jolt's suspension
/// pressing a 10 kg part into the road at many times the wheel's load and flinging it, and the
/// game puts a tyre's soft press on flesh in its place.
pub const PANEL: ObjectLayer = ObjectLayer::new(2);
pub const WHEEL_CAST: ObjectLayer = ObjectLayer::new(3);
pub const FLESH: ObjectLayer = ObjectLayer::new(4);
/// The casts of a vehicle whose wheels stand on panels too (D-132, `Wheels::over_panels`, the
/// monster truck): they meet what every wheel's cast meets and the panels, never flesh. No body is
/// on it.
pub const OVER_CAST: ObjectLayer = ObjectLayer::new(5);
/// A helicopter's rotor on its mast (D-134, `heli`): in Jolt it meets nothing. What its blades meet,
/// their sweep strikes (`heli::Built::after_flight`, and play's sweep through flesh), the impulse no
/// more than a blade's root carries: a blade turning 40 degrees a tick passes through a limb or a
/// car's pillar between ticks, and Jolt's own contact took the rotor's whole spin in one tick, eight
/// times what its blade could pass (a car's panel), or broke a blade with the spin it had already
/// taken (a wall). Off its mast, it is made again on the panels' layer (`heli::Built::free_rotor`).
pub const BLADE: ObjectLayer = ObjectLayer::new(6);
/// A cage car's cabin panels (D-202 step two): they meet what moves, the panels, flesh and a
/// monster truck's wheels, never the static world or another cabin's panels (the cage's own points
/// meet those, and other vehicles' parts: the game's contact listener keeps those off the panels).
pub const CABIN: ObjectLayer = ObjectLayer::new(7);

/// The sub groups of a vehicle's collision group (D-171): its panels (and whatever is welded on in
/// their group: kits, sheets), whoever sits in it, and its chassis. Its panels meet neither each
/// other nor its chassis, as before (a sub group never meets itself, and the table keeps the panels
/// from the chassis); whoever sits in it meets its panels (the seats, the glass, the doors, the
/// roof) and not its chassis, whose box the cabin's floor sits in: a body in a seat stays in the car
/// unless something of the car gives way, and leaves through the glass only by breaking it.
pub const PANELS: u32 = 0;
pub const OCCUPANT: u32 = 1;
pub const CHASSIS: u32 = 2;
/// A cage car's (D-202 step two, round eight): whoever sits in it, held in their seat, and its
/// cabin's panels on the cage. The seated meet the cage's panels and whoever is loose in the car,
/// nothing else of it (its seats they rest on, its chassis); the cage's panels meet the seated and
/// the loose, as its other panels do, and neither its other panels nor its chassis. So the door and
/// roof coming in push those sitting there, and a body let go of is never inside them.
pub const SEATED: u32 = 3;
pub const CAGED: u32 = 4;

/// A vehicle's own table: `PANELS`, `OCCUPANT` and `CHASSIS`, the chassis meeting neither of the
/// others; a cage car's `SEATED` and `CAGED`.
pub fn vehicle_table() -> Result<oxijolt::GroupFilterTable, Box<dyn std::error::Error>> {
    let mut table = GroupFilterTableBuilder::new(5)?;
    table.disable_collision(PANELS, CHASSIS)?;
    table.disable_collision(OCCUPANT, CHASSIS)?;
    table.disable_collision(SEATED, PANELS)?;
    table.disable_collision(SEATED, CHASSIS)?;
    table.disable_collision(CAGED, PANELS)?;
    table.disable_collision(CAGED, CHASSIS)?;
    Ok(table.build())
}

/// A world for scenarios: `lab::world::new_world`'s settings with the vehicle layers.
pub fn new_world(workers: u32) -> Result<PhysicsWorld, oxijolt::WorldError> {
    let mut layers = CollisionLayers::new(2);
    let non_moving = layers.add_object_layer(BroadPhaseLayer::NON_MOVING);
    let moving = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let panel = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let cast = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let flesh = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let over = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let blade = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let cabin = layers.add_object_layer(BroadPhaseLayer::MOVING);
    debug_assert_eq!(
        (panel, cast, flesh, over, blade, cabin),
        (PANEL, WHEEL_CAST, FLESH, OVER_CAST, BLADE, CABIN)
    );
    layers
        .enable_collision(moving, non_moving)
        .enable_collision(moving, moving)
        .enable_collision(panel, non_moving)
        .enable_collision(panel, moving)
        .enable_collision(panel, panel)
        .enable_collision(cast, non_moving)
        .enable_collision(cast, moving)
        .enable_collision(flesh, non_moving)
        .enable_collision(flesh, moving)
        .enable_collision(flesh, panel)
        .enable_collision(flesh, flesh)
        .enable_collision(over, non_moving)
        .enable_collision(over, moving)
        .enable_collision(over, panel)
        .enable_collision(cabin, moving)
        .enable_collision(cabin, panel)
        .enable_collision(cabin, flesh)
        .enable_collision(over, cabin);
    // (the rotor's layer meets nothing in Jolt, D-134: see `BLADE`)
    let _ = blade;
    let (velocity_steps, position_steps) = solver_steps();
    PhysicsWorld::new(
        lab::world::with_workers(WorldSettings::default(), workers)
            .layers(layers)
            .max_bodies(20_000)
            .max_body_pairs(1 << 17)
            .max_contact_constraints(1 << 16)
            .temp_allocator_size(64 * 1024 * 1024)
            .velocity_steps(velocity_steps)
            .position_steps(position_steps),
    )
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleFile {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// `car` (four wheels, the default), `bike` (two, one behind the other), `heli` (D-134: a
    /// helicopter on skids, its rotor a panel spun by its engine, `crate::heli`) or `tracked`
    /// (D-142: two tracks, `tracks`).
    #[serde(default = "car")]
    pub kind: String,
    pub chassis: Chassis,
    /// A helicopter's file has none of these three: Jolt's vehicle needs wheels, an engine and a
    /// gearbox, so `load` gives it four wheels that never reach the ground (its skids stand on it)
    /// and an engine never in gear (`heli::hidden_wheels`); its own engine is its rotor's.
    #[serde(default)]
    pub wheels: Wheels,
    #[serde(default)]
    pub engine: Engine,
    #[serde(default)]
    pub gearbox: Gearbox,
    /// Seconds a weld's force is averaged over before it is judged against its rating. A
    /// rigid frame stops against a wall within one tick, a spike real metal, which bends
    /// over about a tenth of a second, never carries.
    #[serde(default = "weld_window")]
    pub weld_window: f32,
    #[serde(default, rename = "panel")]
    pub panels: Vec<Panel>,
    #[serde(default)]
    pub rider: Option<RiderSpec>,
    #[serde(default, rename = "sheet")]
    pub sheets: Vec<SheetSpec>,
    /// A helicopter's skids, rotor, tail rotor and airframe (D-134, `crate::heli`).
    #[serde(default)]
    pub skids: Option<crate::heli::Skids>,
    #[serde(default)]
    pub rotor: Option<crate::heli::RotorSpec>,
    #[serde(default)]
    pub tail_rotor: Option<crate::heli::TailSpec>,
    #[serde(default)]
    pub airframe: Option<crate::heli::Airframe>,
    /// A tracked vehicle's tracks (D-142, `kind = "tracked"`).
    #[serde(default)]
    pub tracks: Option<Tracks>,
    /// A hydraulic ram under each wheel's spring (D-141, the lowrider, `crate::powered::Ram`): its
    /// pump drives it out, its seat and the spring's natural length with it, and its dump valve
    /// lets it back in. None, the default: every other file's springs sit on the chassis.
    #[serde(default)]
    pub hydraulics: Option<crate::powered::RamSpec>,
    /// Its own keys while you drive it, beyond the ones every vehicle has (WASD, the mouse, E, Q,
    /// the gears, Space): `[["L", "the siren on, off"]]`. The game lists them, with its kits', in
    /// the reminder you see as you get in (D-162).
    #[serde(default)]
    pub keys: Vec<[String; 2]>,
    /// Where its petrol tank is and what guards it (D-188's addition, play's `fire`); none, and
    /// the game puts one under the rear of its floor, torn by a hard enough crash.
    #[serde(default)]
    pub tank: Option<TankSpec>,
    /// Whoever rides it sits in the open air (fire2: the wind of its speed reaches them, play's
    /// `fire`): an open-top or open-sided car. A bike is open whatever this says; a car whose roof
    /// panels have all come off is open too.
    #[serde(default)]
    pub open: bool,
    /// Its cabin's cage (D-202 step two, play's `cagecar`): how strong, as a share of the softcar
    /// lab's cage's metal. None: no cage. Only behind play's `PLAY_CAGE` so far.
    #[serde(default)]
    pub cage: Option<CageSpec>,
    /// The size it is made at against its file's lengths (the owner, 2026-11-26, of the legs
    /// through the floor: "the 1.10 sedan is fine"): every length times this as it loads
    /// (`VehicleFile::scale`); 1 if not given.
    #[serde(default)]
    pub scale: Option<f32>,
}

/// A cabin cage's spec (D-202 step two): its beams' bending and breaking forces as a share of the
/// lab cage's (a heavier, sturdier car a harder cage; the owner, 2026-11-21: "cage strength maybe
/// should depend on the car").
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct CageSpec {
    pub strength: f32,
    /// The pillars' and rails' own strength, where it is not `strength` (softcar2-on, D-202: the
    /// sedan family's cages at half, their A posts at three quarters, so a door's hinge reaches its
    /// rating before the post it hangs on bends).
    #[serde(default)]
    pub pillars: Option<f32>,
    /// Whether it carries its cage by default (D-202: the owner's "cabin frame start with sedan";
    /// the sedan, the police car and the wagon on, the rest of the family's cages kept for when
    /// asked for, `PLAY_CAGE_ONLY`).
    #[serde(default = "cage_on")]
    pub on: bool,
}

fn cage_on() -> bool {
    true
}

/// A vehicle's petrol tank (D-188's addition): what it holds full (litres), its middle against the
/// chassis's centre (m), and `guard`: how far a crumple panel round it and no higher than it (its
/// middle within `TANK_NEAR` of the tank's) may be pushed in before it reaches the tank and tears
/// it.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct TankSpec {
    pub litres: f32,
    pub at: [f32; 3],
    pub guard: f32,
}

/// A crumple panel whose middle is this near a tank's (m) guards it (`TankSpec::guard`).
pub const TANK_NEAR: f32 = 0.6;

/// A panel of sheet metal (D-32, `sheet.rs`): a grid of `points` (across, along) over `x`
/// across and `z` along at height `y` (against the chassis's centre, as a panel's `at`),
/// crowned `crown` (across, along) m at its middle, `mass` kg. Its back edge (at `z[0]`) is
/// held by `back` and its front edge (at `z[1]`) by `front`: a panel's id, or "chassis";
/// either edge free if not given, and let go when the panel holding it comes off. `bend`,
/// how easily it folds (Jolt's dihedral compliance; 0 the stiffest).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct SheetSpec {
    pub id: String,
    pub x: [f32; 2],
    pub z: [f32; 2],
    pub y: f32,
    #[serde(default)]
    pub crown: [f32; 2],
    pub points: [usize; 2],
    pub mass: f32,
    #[serde(default)]
    pub back: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub bend: f32,
    /// Its ribs' give (m/N), as a bonnet's inner frame: none if not given.
    #[serde(default)]
    pub rib: Option<f32>,
    /// The air on it (D-45): each triangle of it a plate in the wind, as a panel's `air`.
    #[serde(default)]
    pub air: f32,
    /// What its holds carry before they let go, N (D-45), as a panel's `breaks`: held until
    /// the panels holding it come off if not given. Judged on the force they carry, averaged
    /// over the vehicle's `weld_window`.
    #[serde(default)]
    pub breaks: Option<f32>,
    /// Its holds once it has been folded up, as a panel's `sprung` (D-45).
    #[serde(default)]
    pub sprung: Option<[f32; 2]>,
    #[serde(default = "olive")]
    pub colour: String,
}

/// A vehicle's sheet: made once the vehicle has settled (`SHEET_AFTER` ticks: a nose that
/// a rigid bonnet pressed back moves about 16 mm when it is gone, enough to pull a crowned
/// sheet flat), then tended each tick.
pub struct SheetBody {
    pub spec: SheetSpec,
    pub sheet: Option<crate::sheet::Sheet>,
    made: bool,
    /// Its points as made, in the chassis's frame, and how far it has been folded up from
    /// that (m: the most any point of the shape it was last set in stands above where it was
    /// made), which weakens its holds (`spec.sprung`).
    built: Vec<Vec3>,
    pub rise: f32,
    /// Its free points' momentum just before the step (kg·m/s) and their mass, to read what
    /// its holds carried through the step; the last forces read, newest last.
    before: Option<(Vec3, f32)>,
    recent: std::collections::VecDeque<f32>,
    window: usize,
    /// The air's push on its free points this step (N), and the last pulls on its holds.
    pub air_now: Vec3,
    pulls: std::collections::VecDeque<f32>,
}

impl SheetBody {
    /// What its holds carried over the last weld window, averaged (N), and the air's pull on
    /// them (N, D-45).
    pub fn load(&self) -> (f32, f32) {
        let n = self.window.max(1) as f32;
        (
            self.recent.iter().sum::<f32>() / n,
            self.pulls.iter().sum::<f32>() / n,
        )
    }
}

/// Air's density at sea level, kg/m³.
pub const AIR: f32 = 1.225;

/// A hold's rating once its panel has been folded up `rise` m (D-45): `breaks` whole;
/// `sprung = [at, held]` from `at` m up; between, falling by the same share for each
/// centimetre (geometrically from `breaks` to `held`).
pub fn sprung_hold(breaks: f32, sprung: Option<[f32; 2]>, rise: f32) -> f32 {
    match sprung {
        Some([at, held]) if rise > 0.0 && at > 0.0 && held < breaks => {
            breaks * (held / breaks).powf((rise / at).min(1.0))
        }
        _ => breaks,
    }
}

/// The air on a plate (D-45): `area` m² square to `normal` (unit), moving at `vel` m/s
/// through still air, pushed square to itself by the dynamic pressure times `cd` times the
/// share of its face square to the wind (N).
pub fn plate_force(normal: Vec3, area: f32, vel: Vec3, cd: f32) -> Vec3 {
    let wind = -vel;
    let speed = wind.length();
    if speed < 1e-3 {
        return Vec3::ZERO;
    }
    0.5 * AIR * cd * area * speed * normal.dot(wind) * normal
}

/// The air on a sheet (D-45): each triangle a plate in the wind of its points' motion, its
/// push shared among its three points; a held point's share is its holder's, not added.
fn blow_sheet(world: &mut PhysicsWorld, sheet: &crate::sheet::Sheet, cd: f32, dt: f32) -> Vec3 {
    let Ok(sb) = world.soft_body(sheet.body) else {
        return Vec3::ZERO;
    };
    let vs = sb.vertices();
    drop(sb);
    let at = |i: u32| {
        let p = vs[i as usize].position;
        Vec3::new(p.x as f32, p.y as f32, p.z as f32)
    };
    let mut dv = vec![Vec3::ZERO; vs.len()];
    let mut on_free = Vec3::ZERO;
    for f in &sheet.faces {
        let (a, b, c) = (at(f[0]), at(f[1]), at(f[2]));
        let cross = (b - a).cross(c - a);
        let area = 0.5 * cross.length();
        if area < 1e-6 {
            continue;
        }
        let vel = f
            .iter()
            .map(|&i| Vec3::from(vs[i as usize].velocity))
            .sum::<Vec3>()
            / 3.0;
        let push = plate_force(cross / (2.0 * area), area, vel, cd) / 3.0;
        for &i in f {
            dv[i as usize] += push * vs[i as usize].inverse_mass * dt;
            if vs[i as usize].inverse_mass > 0.0 {
                on_free += push;
            }
        }
    }
    if let Ok(mut sm) = world.soft_body_mut(sheet.body) {
        for (i, (d, v)) in dv.iter().zip(&vs).enumerate() {
            if v.inverse_mass > 0.0 && *d != Vec3::ZERO {
                let _ = sm.set_vertex_velocity(i as u32, (Vec3::from(v.velocity) + *d).into());
            }
        }
    }
    on_free
}

/// A sheet's free points' momentum (kg·m/s) and mass (kg); none when nothing holds it.
fn free_momentum(world: &PhysicsWorld, sheet: &crate::sheet::Sheet) -> Option<(Vec3, f32)> {
    if sheet.held.is_empty() {
        return None;
    }
    let sb = world.soft_body(sheet.body).ok()?;
    let (mut p, mut m) = (Vec3::ZERO, 0.0);
    for v in sb.vertices().iter().filter(|v| v.inverse_mass > 0.0) {
        p += Vec3::from(v.velocity) / v.inverse_mass;
        m += 1.0 / v.inverse_mass;
    }
    Some((p, m))
}

/// Its sheets are made once it has stood still (chassis slower than 0.05 m/s and 0.05 rad/s)
/// for `SHEET_AFTER` ticks running: made as it landed from its spawn, the grille's bounce
/// flapped them. (By `SHEET_LATEST` ticks old whatever it is doing.)
pub const SHEET_AFTER: u32 = 30;
pub const SHEET_LATEST: u32 = 600;
/// A sheet bent out of its shape by more than this (m), the same at two looks, and moving
/// against the car slower than `SHEET_STILL` m/s is set in the shape it lies in (5 cm: jeep2
/// landing at 3 m/s bottoms its springs, 17 g in a tick, and crushes its grille 2.7 cm,
/// leaving the sheet 3.5 cm off, a buckle held by the crushed nose, not a fold); one further off than `SHEET_LOST`
/// has come apart from its car in a way metal does not, and is put back as it was.
pub const SHEET_YIELD: f32 = 0.05;
pub const SHEET_STILL: f32 = 0.4;
pub const SHEET_LOST: f32 = 2.5;

/// A bike's rider: the panels that are its body (welded on like any panel, so a crash can
/// throw it off), and the most it leans the bike into a turn, degrees. It steers while the
/// first of its panels is still on.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiderSpec {
    pub panels: Vec<String>,
    #[serde(default = "max_lean")]
    pub max_lean: f32,
}

/// The chassis: a box of `size` (full extents, metres) and `mass` kg, its centre of mass
/// moved by `centre_of_mass` from the box's centre (down, for a car that sits low).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chassis {
    pub size: [f32; 3],
    pub mass: f32,
    #[serde(default)]
    pub centre_of_mass: [f32; 3],
    #[serde(default = "dark")]
    pub colour: String,
    /// A body of one piece instead of the box (D-52, a steel unibody): its side view, a convex
    /// outline of `[along, up]` points (z, y against the chassis's centre, as a panel's `at`),
    /// carried straight across the chassis's width (`size[0]`). Jolt's convex hull; its
    /// centre of mass is put at `centre_of_mass` from the chassis's centre. None by default.
    #[serde(default)]
    pub hull: Option<Vec<[f32; 2]>>,
    /// How much it bounces off what it hits, chassis and panels (Jolt's restitution, 0 to 0.95;
    /// D-203, a field dark magic may change). None: Jolt's 0, as every vehicle before it.
    #[serde(default)]
    pub restitution: Option<f32>,
    /// How the air and the road hold it back: the linear damping of the chassis and its panels,
    /// per second (Jolt takes `c × dt` of their speed off each step). None keeps Jolt's 0.05,
    /// as every car before the 18-wheeler (D-112) has it: on 35 tonnes that is 23 kN at 47 km/h,
    /// more than the diesel pulls.
    #[serde(default)]
    pub drag: Option<f32>,
    /// Whether it may fall asleep in Jolt while nobody rides it, its panels too (D-119, the
    /// e-bike in its rack): still, its island sleeps and costs nothing a step. Off by default,
    /// as every vehicle before it has it: a sleeping vehicle wakes to a touch, not to its
    /// driver's input, so whatever drives it wakes it.
    #[serde(default)]
    pub sleeps: bool,
    /// Boxes added to the chassis's own body, a compound of its box and these (D-132, the monster
    /// truck's tyres): everything else meets them, its own wheels' casts never do (Jolt's tester
    /// skips its vehicle's chassis), and they turn and weigh with the chassis (its `mass`, its
    /// centre of mass where `centre_of_mass` puts it). Jolt's wheels are casts, not bodies: a car
    /// or a zombie passes through a tyre that has nothing in it. None by default.
    #[serde(default)]
    pub parts: Vec<ChassisPart>,
    /// Doorways cut out of a hull (D-172's addition, the cyber truck's front doors): boxes (as a
    /// panel's `at` and `size`) each reaching one of its sides, all over the same length and height,
    /// taken out of its one piece, so a door panel over one is all that closes it. The hull is then
    /// a compound of the convex pieces round them (`doorway_pieces`): below them, above them, ahead,
    /// behind, and the core between them. None by default.
    #[serde(default)]
    pub doorways: Vec<ChassisPart>,
}

/// A box of the chassis's own body (`Chassis::parts`): its middle against the chassis's centre
/// and its full size, metres, as a panel's `at` and `size`.
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct ChassisPart {
    pub at: [f32; 3],
    pub size: [f32; 3],
}

/// The middle of a side view's outline (`Chassis::hull`), `[along, up]`: where a body of that
/// outline carried across has its centre of mass (the area's centroid). Its area too, m²
/// (positive with the points running from the nose up and back over the top).
pub fn outline_centroid(outline: &[[f32; 2]]) -> ([f32; 2], f32) {
    let (mut a, mut cz, mut cy) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..outline.len() {
        let [z0, y0] = outline[i].map(f64::from);
        let [z1, y1] = outline[(i + 1) % outline.len()].map(f64::from);
        let cross = z0 * y1 - z1 * y0;
        a += cross;
        cz += (z0 + z1) * cross;
        cy += (y0 + y1) * cross;
    }
    let area = a / 2.0;
    if area.abs() < 1e-9 {
        return ([0.0, 0.0], 0.0);
    }
    (
        [(cz / (6.0 * area)) as f32, (cy / (6.0 * area)) as f32],
        area as f32,
    )
}

/// A side view's outline (`[along, up]`) cut by a line: what of it lies on `keep`'s side of
/// `[along, up][axis] = at` (keep: 1 above or ahead, -1 below or behind).
fn clip_outline(poly: &[[f32; 2]], axis: usize, at: f32, keep: f32) -> Vec<[f32; 2]> {
    let inside = |p: &[f32; 2]| (p[axis] - at) * keep >= 0.0;
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if inside(&a) {
            out.push(a);
        }
        if inside(&a) != inside(&b) {
            let t = (at - a[axis]) / (b[axis] - a[axis]);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// A hull's convex pieces round its doorways (`Chassis::doorways`), each an outline and the width
/// it is carried across (`[x from, x to]`): below the doorways and above them, the whole width;
/// between their heights, ahead of them and behind them, the whole width; and between their
/// heights and along them, the core between the doorways (from a doorway's inner face to the
/// other's, or to the side that has none). Pieces with nothing in them are left out.
pub fn doorway_pieces(
    outline: &[[f32; 2]],
    half: f32,
    doorways: &[ChassisPart],
) -> Vec<(Vec<[f32; 2]>, [f32; 2])> {
    let Some(d) = doorways.first() else {
        return vec![(outline.to_vec(), [-half, half])];
    };
    let (y0, y1) = (d.at[1] - d.size[1] / 2.0, d.at[1] + d.size[1] / 2.0);
    let (z0, z1) = (d.at[2] - d.size[2] / 2.0, d.at[2] + d.size[2] / 2.0);
    let mut x = [-half, half];
    for d in doorways {
        let (lo, hi) = (d.at[0] - d.size[0] / 2.0, d.at[0] + d.size[0] / 2.0);
        if d.at[0] > 0.0 {
            x[1] = x[1].min(lo);
        } else {
            x[0] = x[0].max(hi);
        }
    }
    let band = clip_outline(&clip_outline(outline, 1, y0, 1.0), 1, y1, -1.0);
    let whole = [-half, half];
    [
        (clip_outline(outline, 1, y0, -1.0), whole),
        (clip_outline(outline, 1, y1, 1.0), whole),
        (clip_outline(&band, 0, z1, 1.0), whole),
        (clip_outline(&band, 0, z0, -1.0), whole),
        (
            clip_outline(&clip_outline(&band, 0, z0, 1.0), 0, z1, -1.0),
            x,
        ),
    ]
    .into_iter()
    .filter(|(p, w)| p.len() >= 3 && outline_centroid(p).1.abs() > 1e-4 && w[1] > w[0])
    .collect()
}

/// Whether a side view's outline is convex: three points or more, every turn the same way.
fn convex(outline: &[[f32; 2]]) -> bool {
    let n = outline.len();
    if n < 3 || outline.iter().flatten().any(|v| !v.is_finite()) {
        return false;
    }
    let turns: Vec<f32> = (0..n)
        .map(|i| {
            let [a, b, c] = [outline[i], outline[(i + 1) % n], outline[(i + 2) % n]];
            (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
        })
        .collect();
    turns.iter().all(|t| *t > 1e-6) || turns.iter().all(|t| *t < -1e-6)
}

/// An electric motor's torque, as Jolt reads a curve (D-52): its share of the most torque
/// against its share of the top rpm. All of it from a standstill up to the base speed, where
/// the torque times the speed reaches its `power` (kW); past that the torque falls as the
/// speed grows, the power held; from `ELECTRIC_FADE` of the top rpm it fades to nothing at
/// the top, which is how fast it can go.
pub fn electric_curve(torque: f32, power: f32, top_rpm: f32) -> Vec<(f32, f32)> {
    let base_rpm = power * 1000.0 / torque * 60.0 / std::f32::consts::TAU;
    let base = (base_rpm / top_rpm).clamp(0.01, ELECTRIC_FADE - 0.05);
    let mut curve = vec![(0.0, 1.0), (base, 1.0)];
    const STEPS: usize = 12;
    for k in 1..=STEPS {
        let x = base + (ELECTRIC_FADE - base) * k as f32 / STEPS as f32;
        curve.push((x, base / x));
    }
    curve.push((1.0, 0.0));
    curve
}

/// From this share of an electric motor's top rpm its torque fades to nothing at the top.
pub const ELECTRIC_FADE: f32 = 0.96;
/// An electric motor is geared straight to its wheels: no clutch. Jolt couples its engine to
/// the wheels through one anyway; this makes it stiff, kg·m²/s (Jolt's 10 by default, at
/// which the motor turned some 1,000 rpm ahead of its wheels pulling away).
pub const ELECTRIC_CLUTCH: f32 = 50.0;

/// What a wheel's sweep is reckoned to reach further down than its file's longest suspension (m,
/// `VehicleFile::panels_in_sweeps`): the game lengthens every car's by 0.05 (play's `tune`).
pub const SWEEP_SPARE: f32 = 0.1;

/// Four wheels, two axles (a bike's two, one behind the other, have no `track`; a dually's
/// rear axle has two each side, six in all). `track` is centre to centre across (the rear's
/// `rear_track` if it differs), `wheelbase` front axle to rear, `attach` the height where the
/// suspension meets the chassis against the chassis box's centre, `suspension` its shortest
/// and longest, metres; `rake` tilts a bike's fork back, degrees.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wheels {
    pub radius: f32,
    pub width: f32,
    #[serde(default)]
    pub track: f32,
    /// The rear axle's track, centre to centre across (`track` if not given).
    #[serde(default)]
    pub rear_track: Option<f32>,
    /// Dual rear wheels (D-53): a second wheel outside each rear one, its centre this far out
    /// from the first's, m (0, the default, for none). Jolt's wheels 4 and 5, steered, braked,
    /// sprung and driven as the rear ones are.
    #[serde(default)]
    pub dual: f32,
    /// A second rear axle this far behind the first, m (0, the default, for none): a truck's
    /// tandem (D-112). Jolt's wheels 6 and 7 (left, right), and with `dual` its outer pair 8
    /// and 9, sprung, braked, gripping and driven as the first rear axle's.
    #[serde(default)]
    pub tandem: f32,
    /// Dual wheels on the front axle too (D-112: a trailer's first axle; it does not steer),
    /// `dual` out from the inner pair: Jolt's wheels after all the rear ones, left then right.
    #[serde(default)]
    pub front_dual: bool,
    /// The axles moved along the vehicle, m (0, the default: the front axle `wheelbase` / 2
    /// ahead of the chassis's centre and the rear as far behind): a tractor's frame runs on
    /// past its drive axles, a trailer's axles are at its tail (D-112).
    #[serde(default)]
    pub offset: f32,
    /// The wheels at the front (D-109): 2, the default, or 1, a three-wheeler's one front wheel
    /// in the middle (Jolt's wheel 0, steered), its rear pair then wheels 1 (left) and 2
    /// (right). Not with `dual`, and not a bike's. Or 0 (D-155, the limo's back half): no front
    /// axle at all, the rear pair alone at `-wheelbase / 2 + offset`, Jolt's wheels 0 (left) and 1
    /// (right), driving nothing (`drive = "none"`) and steered as far as `steer` (0: not at all) by
    /// whatever steers it: a section held up at its front by a joint to another vehicle.
    #[serde(default = "two")]
    pub front_wheels: u32,
    pub wheelbase: f32,
    #[serde(default)]
    pub rake: f32,
    #[serde(default)]
    pub attach: f32,
    pub suspension: [f32; 2],
    /// The suspension's spring, Hz, and its damping ratio.
    #[serde(default = "spring_hz")]
    pub frequency: f32,
    /// The front springs' Hz, when they differ (`frequency` if not given): a plow truck's
    /// heavier front springs (D-53), under the plow's weight at the end of the nose.
    #[serde(default)]
    pub front_frequency: Option<f32>,
    #[serde(default = "half")]
    pub damping: f32,
    /// The front wheels' steering lock, degrees.
    pub steer: f32,
    /// Which axle the engine drives: front, rear, all, or none (a trailer, D-112: its wheels
    /// roll free and brake; Jolt is given a differential on the rear pair, never in gear).
    pub drive: String,
    /// Each wheel's brake, N·m; the hand brake, on the rear wheels.
    pub brake: f32,
    pub hand_brake: f32,
    /// The rear wheels' brakes as a share of the front's (1 by default: the same). Under
    /// braking the weight goes forward and rear wheels braked as hard lock first.
    #[serde(default = "one")]
    pub rear_brake: f32,
    /// The rear tyres' grip across as a share of Jolt's curve (1 by default). Above 1 the
    /// front lets go first in a turn (understeer), as cars are set up; at 1 a sedan's tail
    /// stepped out when it slowed in a turn (D-26).
    #[serde(default = "one")]
    pub rear_grip: f32,
    /// Every tyre's grip across as a share of Jolt's curve (1 by default; the rear's is this
    /// times `rear_grip`): a motorbike's leaned tyres grip more (D-27).
    #[serde(default = "one")]
    pub grip: f32,
    /// A locked or spinning tyre's grip shared out along its slide (oxijolt's
    /// `set_sliding_tyres`), not held across as a rolling tyre's: the 18-wheeler's, so its
    /// locked drive axles let its tail come round in a jackknife (D-112). Off by default, as
    /// every car before it.
    #[serde(default)]
    pub sliding: bool,
    /// Every tyre's grip along (driving and braking) as a share of Jolt's curve (1 by default):
    /// a track car's sticky tyres (D-110). `grip` is across alone.
    #[serde(default = "one")]
    pub grip_along: f32,
    /// The anti-roll bars' stiffness, N·m/rad (0 for none).
    #[serde(default = "anti_roll")]
    pub anti_roll: f32,
    /// Each wheel's turning parts, kg·m² (Jolt's 0.9 by default, a car's wheel). A big wheel
    /// and tyre is heavier (D-52: at 0.9 the cyber truck's 35-inch wheels spun up and caught
    /// again tick by tick under its motor's torque).
    #[serde(default = "wheel_inertia")]
    pub inertia: f32,
    /// Each tyre's grip shared between along and across, as a real tyre's is (D-110, a friction
    /// circle): spinning or locked it grips little across, sliding across little along. False by
    /// default, Jolt's own: each direction its whole grip whatever the other does, so a wheel
    /// spinning under too much torque still holds its line.
    #[serde(default)]
    pub shared_grip: bool,
    /// The slip ratio along at which a tyre grips most (Jolt's 0.06 if not given), falling to its
    /// slide's grip at 10/3 of that: a bias-ply tyre's soft carcass peaks later (D-110's
    /// addition). A tyre that shares its grip reads it too.
    #[serde(default)]
    pub peak_along: Option<f32>,
    /// The tyre it shares its grip on when the game has every car's tyres share theirs (D-110's
    /// 2026-11-06 addition, play's `shared_grip` setting; `VehicleFile::share_grip`): a tyre of its
    /// kind's slip at its most grip along, in place of `peak_along`. Read only then: none, the
    /// default, shares on the file's own tyre.
    #[serde(default)]
    pub shared_tyre: Option<SharedTyre>,
    /// Its wheels stand on other vehicles' panels as on their chassis (D-132, the monster
    /// truck): its casts are on a layer of their own (`OVER_CAST`) that meets every panel, where
    /// every other vehicle's (`WHEEL_CAST`) passes through panels to the chassis or the road; as
    /// theirs, never flesh (D-93). Jolt's tester skips its own chassis but not its own panels, so
    /// none of its panels may reach into a wheel's sweep (`gmat check` says if one does). False by
    /// default.
    #[serde(default)]
    pub over_panels: bool,
    /// The front wheels' radius and width when they differ from the rest (D-142: the roller's wide
    /// drum in two halves; `radius` and `width` if not given). A front wheel hangs from
    /// its attachment point as much lower as it is smaller, so the chassis stands as it would on
    /// wheels all alike. A car's alone.
    #[serde(default)]
    pub front_radius: Option<f32>,
    #[serde(default)]
    pub front_width: Option<f32>,
    /// Its tyres never go flat to debris (D-165: the owner, "trash trucks, tow trucks and monster
    /// trucks should be immune to broken glass and debris"); a round or a blade still punctures
    /// them. False by default.
    #[serde(default)]
    pub debris_proof: bool,
    /// Each tyre's push on the chassis (its spring's, and its grip's) acts at the middle of its
    /// tread as it stands at mid travel (Jolt's suspension force point, fixed to the chassis), not
    /// at the point Jolt's cylinder cast finds (D-168's additions). On level ground a level tyre's
    /// whole tread touches, and the cast's point jumps from one edge of it to the other as the
    /// chassis rolls by a hair either way, so the spring's push swings across the tyre's width each
    /// tick: the chassis rocks on its own wheels for good, every vehicle a little and the big ones
    /// enough never to sleep. False by default, as every vehicle before it.
    #[serde(default)]
    pub tread_middle: bool,
    /// The front axle's anti-roll bar, when it differs from the rest (`anti_roll`'s units; D-168's
    /// additions: the 18-wheeler's tractor, its tyres pushing at their treads' middles). None: the
    /// same as every other axle's.
    #[serde(default)]
    pub front_anti_roll: Option<f32>,
}

/// A tyre of a car's kind, for when its grip is shared (`Wheels::shared_tyre`).
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct SharedTyre {
    /// The slip ratio along at which it grips most (Jolt's road tyre 0.06; a bias-ply's 0.15).
    pub peak_along: f32,
    /// Its grip along as a share of Jolt's curve, if not the file's `grip_along`.
    #[serde(default)]
    pub grip_along: Option<f32>,
}

/// A tracked vehicle's two tracks (D-142, `kind = "tracked"`: Jolt's tracked vehicle). Each runs
/// over road wheels at the same places along both sides, `[wheels] track` apart (centre to
/// centre), each `[wheels] radius` and `width`, sprung by `[wheels] suspension`, `frequency` and
/// `damping` and braked by `brake`; the engine turns the track by its driven wheel (its sprocket),
/// every other wheel at the track's speed. The driver's steering is the two tracks' speeds
/// against each other: straight ahead both at the drivetrain's, the inside one slower in a turn,
/// turning back the other way at the steering's end (a pivot).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Tracks {
    /// Each road wheel's place along (z, m, against the chassis's centre), front to back.
    pub along: Vec<f32>,
    /// Which of them the engine drives, an index into `along` (the same on both sides).
    pub driven: usize,
    /// The track's grip on the ground along it and across it (Jolt's 4 and 2 if not given),
    /// against the ground's own friction as a tyre's is.
    #[serde(default = "track_friction")]
    pub friction: [f32; 2],
    /// The track's and its wheels' turning parts about the driven wheel's axle, kg·m² (Jolt's 10).
    #[serde(default = "track_inertia")]
    pub inertia: f32,
    /// How fast the track's own drag slows it, per second (Jolt's 0.5).
    #[serde(default = "half")]
    pub damping: f32,
}

fn track_friction() -> [f32; 2] {
    [4.0, 2.0]
}

fn track_inertia() -> f32 {
    10.0
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Engine {
    /// Peak torque, N·m.
    pub torque: f32,
    /// Idle and redline.
    pub rpm: [f32; 2],
    /// The engine's turning parts, kg·m² (Jolt's 0.5 by default, a car's flywheel; a
    /// bike's is a fifth of that). Through first gear it weighs like hundreds of kg.
    #[serde(default = "engine_inertia")]
    pub inertia: f32,
    /// Where the gearbox shifts up and down, rpm (Jolt's 4000 and 2000 by default).
    #[serde(default = "shift_rpm")]
    pub shift: [f32; 2],
    /// How far past its redline the wheels can turn it, as a share of the redline (1: not at
    /// all, Jolt holds it at the redline). Past 1 its throttle is cut at the redline, as a
    /// limiter does, and Jolt holds it at this share instead: a gear down at speed over-revs
    /// it (the game's, D-47; the files leave it at 1).
    #[serde(default = "one")]
    pub over_rev: f32,
    /// An electric motor, not an engine (D-52): its `torque` (N·m, at the motor) from a
    /// standstill, its `power` (kW) held above the speed where they meet, nothing past its top
    /// rpm (`rpm[1]`; `rpm[0]` is 0, it does not idle). No redline, so no `over_rev`; it is
    /// geared straight to its wheels (`ELECTRIC_CLUTCH`). False by default.
    #[serde(default)]
    pub electric: bool,
    /// An electric motor's power, kW.
    #[serde(default)]
    pub power: f32,
    /// Its torque against its revs, `[share of the redline, share of torque]` points from 0 to
    /// 1 (D-69: a turbo diesel's, little below its boost). Empty, the default: Jolt's own,
    /// 0.8 at a standstill, all of it at two thirds of the redline, 0.8 there.
    #[serde(default)]
    pub curve: Vec<[f32; 2]>,
    /// A road-speed governor, km/h: the gas eased shut over the last `GOVERNOR_BAND` km/h
    /// under it, as a truck's engine computer does (D-112: geared for 121 km/h at the red line
    /// in tenth, the tractor alone held its red line there and blew, D-49). None by default.
    #[serde(default)]
    pub governor: Option<f32>,
    /// A diesel's speed governor, rpm (D-142, the works yard's machines): the gas eased shut from
    /// this, its rated speed, to `RATED_DROOP` over it, its high idle, so it runs at its rated speed
    /// all day under any load and never reaches its red line by itself (only the road can drive it
    /// there, a gear down too low). None by default.
    #[serde(default)]
    pub rated: Option<f32>,
}

/// A governed engine's gas eases shut over this many km/h under its `governor`.
pub const GOVERNOR_BAND: f32 = 3.0;
/// A rated engine's gas eases shut over this share of its `rated` speed above it (D-142).
pub const RATED_DROOP: f32 = 0.05;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gearbox {
    pub ratios: Vec<f32>,
    pub reverse: Vec<f32>,
    /// The differential's ratio.
    #[serde(rename = "final")]
    pub final_ratio: f32,
    /// The clutch's strength, Jolt's: N·m it passes for each rad/s the engine turns faster
    /// than the gearbox (Jolt's 10 by default). A big diesel's torque through Jolt's clutch
    /// slips it hundreds of rpm, and the engine sits on its limiter instead of pulling (D-53).
    #[serde(default = "clutch")]
    pub clutch: f32,
    /// The gears it pulls away in from a standstill and idles in at a stop, the clutch dipped
    /// (D-96: first and second, the default 2): all of them but the last always, the last with
    /// a strong engine or rolling downhill; higher, falling to a crawl stalls it. An 18-speed's
    /// first four (D-112 addition).
    #[serde(default = "two")]
    pub pulls_away: u32,
    /// Each differential's limit on the faster wheel against the slower, Jolt's ratio above which
    /// all the torque goes to the slower (1.4 if not given, a limited slip). 0 for an open
    /// differential (D-110's addition): the torque split half and half whatever the wheels do, so
    /// an unloaded wheel spins alone and the other keeps its grip.
    #[serde(default)]
    pub limited_slip: Option<f32>,
    /// The most torque at the drive axles the engine's controller lets through in any gear, N·m
    /// (none, the default: no limit): a heavy truck's low-gear torque limit, which protects its
    /// driveline and keeps its drive tyres from spinning in the deepest gears (D-112's
    /// 2026-11-06 addition). The game cuts the gas to it: in a gear whose ratio would give more
    /// from the engine's whole torque, the share that gives this much.
    #[serde(default)]
    pub axle_torque: Option<f32>,
    /// The share of the engine's torque its controller lets through in each forward gear, first
    /// first (none, the default: all of it in every gear): an engine map by gear, as a drag
    /// racer's boost by gear (D-137: the monster truck's whole engine in first, a third of it
    /// above). The game cuts the gas to it, as to `axle_torque`; reverse takes the last gear's.
    #[serde(default)]
    pub gear_torque: Option<Vec<f32>>,
}

/// A section left out of a file (a helicopter's, D-134): every number 0, which `load` names for
/// any vehicle but a helicopter, whose `load` puts its own in their place.
impl Default for Wheels {
    fn default() -> Self {
        Wheels {
            radius: 0.0,
            width: 0.0,
            track: 0.0,
            rear_track: None,
            dual: 0.0,
            tandem: 0.0,
            front_dual: false,
            offset: 0.0,
            front_wheels: two(),
            wheelbase: 0.0,
            rake: 0.0,
            attach: 0.0,
            suspension: [0.0, 0.0],
            frequency: spring_hz(),
            front_frequency: None,
            damping: half(),
            steer: 0.0,
            drive: "none".into(),
            brake: 0.0,
            hand_brake: 0.0,
            rear_brake: one(),
            rear_grip: one(),
            grip: one(),
            sliding: false,
            grip_along: one(),
            anti_roll: 0.0,
            inertia: wheel_inertia(),
            shared_grip: false,
            peak_along: None,
            shared_tyre: None,
            over_panels: false,
            front_radius: None,
            front_width: None,
            debris_proof: false,
            tread_middle: false,
            front_anti_roll: None,
        }
    }
}

impl Default for Engine {
    fn default() -> Self {
        Engine {
            torque: 0.0,
            rpm: [0.0, 0.0],
            inertia: engine_inertia(),
            shift: shift_rpm(),
            over_rev: one(),
            electric: false,
            power: 0.0,
            curve: Vec::new(),
            governor: None,
            rated: None,
        }
    }
}

impl Default for Gearbox {
    fn default() -> Self {
        Gearbox {
            ratios: Vec::new(),
            reverse: Vec::new(),
            final_ratio: 0.0,
            clutch: clutch(),
            pulls_away: two(),
            limited_slip: None,
            axle_torque: None,
            gear_torque: None,
        }
    }
}

/// A panel: a box at `at` (its centre against the chassis box's centre), welded to the
/// chassis; the weld lets go above `breaks` N, or `twist` N·m (a third of `breaks` by
/// default). A panel with `crush = [travel, force]` is mounted instead on a slider along the
/// vehicle's length: pushed back with more than `force` N it gives, up to `travel` metres,
/// and stays where it was pushed (a crash box crushing at a steady force); its mount tears
/// off as a weld does, from the force across it or at the end of its travel. A panel `on`
/// another is welded to that one instead of the chassis, and leaves with it.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub id: String,
    pub at: [f32; 3],
    pub size: [f32; 3],
    pub mass: f32,
    /// What its weld carries before it lets go (N); worked out from its `seam` when it has one.
    #[serde(default)]
    pub breaks: f32,
    #[serde(default)]
    pub twist: Option<f32>,
    /// Welded all round its edge by a seam of this metal (`SEAMS`, D-187: a roof), its `breaks` and
    /// `twist` worked out from the metal and its size (`seam_rating`), not given.
    #[serde(default)]
    pub seam: Option<String>,
    /// Its `twist` as a share of its `breaks` (m), set from a seam (`seam_rating`); none for a panel
    /// whose twist is given or a third of its breaks.
    #[serde(skip)]
    pub twist_arm: Option<f32>,
    #[serde(default)]
    pub crush: Option<[f32; 2]>,
    /// The way a crush panel gives, in the chassis's frame (softcar lab, D-202): a door carrier
    /// pushed in, a roof pushed down. Along the vehicle's length toward its middle if none (every
    /// file's).
    #[serde(default)]
    pub crush_way: Option<[f32; 3]>,
    /// A crush piece welded until a blow along its way passes its rating, while its car moves
    /// too, and welded again where a crush stops (softcar lab, D-202). Every file's slide while
    /// their car moves (D-32's addition), where the solver's corrections of position slid a light
    /// piece past its friction: a 10 kg bumper carrier rated 90 kN crushed 3 cm at 3 mph.
    #[serde(default)]
    pub crush_held: bool,
    /// More holds than its mount (softcar lab, D-202): plastic joints to earlier panels or the
    /// chassis, closing a frame's loops (a roof on four pillars).
    #[serde(default)]
    pub joints: Vec<Joint>,
    #[serde(default)]
    pub on: Option<String>,
    /// Turned from the chassis's own frame, degrees about x, then y, then z (a crowned
    /// bonnet's halves; 0 by default).
    #[serde(default)]
    pub tilt: [f32; 3],
    /// Hung on a hinge instead of a weld (`Hinge`).
    #[serde(default)]
    pub hinge: Option<Hinge>,
    /// A point of it pinned to an earlier panel as well, closing a loop (a bonnet's front
    /// edge to the grille, so the grille pushed back folds the bonnet).
    #[serde(default)]
    pub pin: Option<Pin>,
    /// Held by a joint that bends instead of a weld (`Bend`): a frame's end.
    #[serde(default)]
    pub bend: Option<Bend>,
    /// Run in and out on a powered slide instead of a weld (`Slide`): a telescoping arm.
    #[serde(default)]
    pub slide: Option<Slide>,
    /// The share of the force along the vehicle's up that its mount does not count (0 by
    /// default): a rider's legs take a landing, so it is thrown by a crash, not a jump (D-30).
    #[serde(default)]
    pub soak: f32,
    /// The air on it (D-45): its broadest face a plate in the wind of its own motion, pushed
    /// square to itself by the dynamic pressure times this coefficient (a flat plate's drag
    /// face on) times the share of its face square to the wind, at a quarter of its chord
    /// ahead of its middle when the wind runs along it. On or torn off. None if 0 (the
    /// default).
    #[serde(default)]
    pub air: f32,
    /// Its hold once folded up (D-45): `[rise, newtons]`. Folded up `rise` m or more above
    /// where it was built (its latch sprung, its hinges bent), the air's pull on what hangs
    /// on its mount tears it off past `newtons`; less folded, past a hold between that and its
    /// `breaks`, the same share less for each centimetre. Its weight and a crash's blow are
    /// judged against its `breaks` as before. The fold is read when it lies still against its
    /// car. None by default.
    #[serde(default)]
    pub sprung: Option<[f32; 2]>,
    /// Its surface's friction, Jolt's (0.6 by default, every panel's before D-53): a plow's
    /// blade is slicker, so what it meets slides along it and off to the side.
    #[serde(default = "panel_friction")]
    pub friction: f32,
    #[serde(default = "olive")]
    pub colour: String,
}

/// A panel's hinge: a line through `at` (against the chassis's centre, as a panel's `at`)
/// along `axis`, to the chassis or the panel it is `on`. It turns no further than `limits`
/// (degrees from where it starts, either way), and only under more than `bends` N·m, where
/// it stays when the push stops (Jolt's hinge friction: sheet metal that folds and stays
/// folded). A `latch` (newtons) holds it shut as a weld does until that much pulls on it;
/// then it swings. The hinge itself tears off as a weld does, at the panel's `breaks` and
/// `twist`.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Hinge {
    pub at: [f32; 3],
    pub axis: [f32; 3],
    pub limits: [f32; 2],
    #[serde(default)]
    pub bends: f32,
    #[serde(default)]
    pub latch: Option<f32>,
    /// A spring pushing it open toward its far limit, N·m (a boot lid's gas struts; once
    /// unlatched it lifts). 0 by default.
    #[serde(default)]
    pub opens: f32,
    /// A motor that turns it (D-133, `crate::powered`): `{ torque, speed }`, N·m and degrees a
    /// second. It holds the hinge where it was built until the game asks it for another angle
    /// (the dump truck's bed, tipped by its driver's key). Not with a latch or a spring.
    #[serde(default)]
    pub motor: Option<crate::powered::Motor>,
}

/// A panel's powered slide (D-143's second addition, `crate::powered::PoweredSlide`): a slider
/// through its centre (or `at`) along `axis` (in the chassis's frame, as built), to the chassis or the panel
/// it is `on`, running from `limits[0]` to `limits[1]` m of where it was built (at most 0, at least
/// 0), driven by its `motor` (`{ force, speed }`, N and m/s), which holds it where it was built
/// until the game asks it for another place (the front loader's arms drawn in as they lift). It
/// tears off as a weld does, from the force across it or at its stops.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Slide {
    /// A point of its line (against the chassis's centre, as a panel's `at`); its centre if none.
    #[serde(default)]
    pub at: Option<[f32; 3]>,
    pub axis: [f32; 3],
    pub limits: [f32; 2],
    pub motor: crate::powered::SlideMotor,
}

/// Turns a hinge's motor into a spring of `opens` N·m toward the limit that is not 0.
fn spring_open(
    world: &mut PhysicsWorld,
    id: ConstraintId<HingeConstraint>,
    limits: [f32; 2],
    opens: f32,
) {
    if opens <= 0.0 {
        return;
    }
    if let Ok(mut c) = world.constraint_mut(id) {
        let _ = c.set_motor_settings(MotorSettings::default().torque_limits(-opens, opens));
        let way = if limits[1] > 0.0 { 1.0 } else { -1.0 };
        let _ = c.set_target_angular_velocity(way * 3.0);
        c.set_motor_state(MotorState::Velocity);
    }
}

/// A panel held at `at` (against the chassis's centre) to the chassis or the panel it is `on`
/// by a joint that does not slide but turns, about the vehicle's length (`limits[0]`, degrees
/// either way), up and down (`limits[1]`) and side to side (`limits[2]`), each only under more
/// than `bends` N·m, and stays where it was turned (Jolt's friction on a six-axis joint): a
/// frame rail that bends in a crash and stays bent (D-27). It tears off as a weld does.
/// `steps` (velocity and position iterations) has the solver work its vehicle's island that
/// much harder while it bends, and only then (D-110's addition): at the world's 20 and 4 a
/// crash pushed the track car's light front end on past its stops.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Bend {
    pub at: [f32; 3],
    pub limits: [f32; 3],
    pub bends: f32,
    #[serde(default)]
    pub steps: Option<[u32; 2]>,
}

/// A point `at` (against the chassis's centre) of a panel held to the earlier panel `to`,
/// free to turn about it, until `breaks` newtons pull on it; `sprung` as a panel's, by how far
/// its panel has been folded up (a bonnet's latch).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub to: String,
    pub at: [f32; 3],
    pub breaks: f32,
    #[serde(default)]
    pub sprung: Option<[f32; 2]>,
}

/// A plastic joint (softcar lab, D-202): a point `at` (against the chassis's centre) of a panel
/// held to the earlier panel or the chassis `to`, welded until the torque on it passes `bends`
/// N·m, then turning under that much friction within `limits` (degrees about the length, up and
/// down, side to side, as a `Bend`) and welded again where it stops; it tears past `breaks` N.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Joint {
    pub to: String,
    pub at: [f32; 3],
    pub limits: [f32; 3],
    pub bends: f32,
    pub breaks: f32,
}

fn car() -> String {
    "car".into()
}
fn two() -> u32 {
    2
}

fn one() -> f32 {
    1.0
}
fn engine_inertia() -> f32 {
    0.5
}
fn shift_rpm() -> [f32; 2] {
    [4000.0, 2000.0]
}
fn max_lean() -> f32 {
    40.0
}
fn dark() -> String {
    "dark".into()
}
fn olive() -> String {
    "olive".into()
}
fn spring_hz() -> f32 {
    1.5
}
fn half() -> f32 {
    0.5
}
/// The seams a panel can be welded all round by (D-187; the owner, 2026-11-15: "i don't think any car
/// should be safe (maybe cyber truck though), perhaps the spider could rip the roof off? that could
/// work for any car"): each metal's sheet (its thickness, m, and its tensile strength, Pa) and what a
/// metre of its seam carries before it parts (N/m). A roof is pressed sheet spot-welded along its
/// edges to the body's rails; a seam is as strong as the sheet it joins, so it scales with the
/// sheet's thickness times its strength; `SEAM_SHARE` of that is what a metre of seam carries pulled
/// off square to the sheet (spot welds every few centimetres peel one by one: what holds is the weld
/// at the edge of what is pulled), one share for every metal, set so the sedan's roof holds what it
/// held before (8 kN in its file, D-25: its crashes as they were); every other roof follows from its
/// metal and its size.
pub const SEAMS: [(&str, f32, f32); 3] = [
    // pressed mild steel, the everyday car's roof skin
    ("steel", 0.00075, 3.0e8),
    // a work truck's, a van's and a bus's heavier gauge
    ("truck", 0.0011, 3.0e8),
    // the cyber truck's cold-rolled stainless body, 3 mm (D-52)
    ("stainless", 0.003, 1.1e9),
];
pub const SEAM_SHARE: f32 = 0.00545;

/// What a metre of a seam of `metal` carries (N/m), none for a metal not in `SEAMS`.
pub fn seam_strength(metal: &str) -> Option<f32> {
    SEAMS
        .iter()
        .find(|m| m.0 == metal)
        .map(|m| m.1 * m.2 * SEAM_SHARE)
}

/// A panel of `size` welded all round its broadest face's edge by a seam of `metal` (D-187): what it
/// carries pulled straight off (N: the seam's strength along its whole edge) and its twist as a share
/// of that (m: the torque the seam carries turning about the middle of its shorter side, the weld at
/// each end of that side at its strength and the rest in proportion, over its pull: for an edge `l`
/// long and `w` across, `(l w + w² / 3) / (2 (l + w))`). None for a metal not in `SEAMS`.
pub fn seam_rating(metal: &str, size: [f32; 3]) -> Option<(f32, f32)> {
    let q = seam_strength(metal)?;
    let mut d = size;
    d.sort_by(|a, b| b.total_cmp(a));
    let (l, w) = (d[0], d[1]);
    let edge = 2.0 * (l + w);
    Some((q * edge, (l * w + w * w / 3.0) / edge))
}

fn weld_window() -> f32 {
    0.1
}
fn anti_roll() -> f32 {
    1000.0
}
fn wheel_inertia() -> f32 {
    0.9
}
fn panel_friction() -> f32 {
    0.6
}
fn clutch() -> f32 {
    10.0
}

impl VehicleFile {
    /// How many wheels it stands on: a bike's two, a car's four, a dually's six (D-53); a
    /// truck's tandem adds a rear axle's (D-112), a trailer's front duals two more.
    pub fn wheel_count(&self) -> usize {
        if self.kind == "bike" {
            return 2;
        }
        // (a tracked vehicle's road wheels, the left track's then the right's, D-142)
        if let Some(t) = self.tracked() {
            return 2 * t.along.len();
        }
        if self.single_front() {
            return 3;
        }
        // (a single axle at the back, D-155)
        if self.no_front() {
            return 2;
        }
        let duals = self.wheels.dual > 0.0;
        let per_rear = if duals { 4 } else { 2 };
        let tandem = if self.wheels.tandem > 0.0 {
            per_rear
        } else {
            0
        };
        let front = if duals && self.wheels.front_dual {
            2
        } else {
            0
        };
        2 + per_rear + tandem + front
    }

    /// The rear wheels by Jolt's index: 2 and 3, a dually's outer 4 and 5 (D-53), a tandem's 6
    /// and 7 and its outer 8 and 9 (D-112).
    pub fn rear_wheels(&self) -> Vec<u32> {
        // (a tracked vehicle's: its driven wheels, D-142)
        if self.tracked().is_some() {
            return self.driven_wheels();
        }
        // (a single axle, D-155: its only pair)
        if self.no_front() {
            return vec![0, 1];
        }
        let duals = self.wheels.dual > 0.0;
        let mut rear: Vec<u32> = if duals { vec![2, 3, 4, 5] } else { vec![2, 3] };
        if self.wheels.tandem > 0.0 {
            let n = rear.len() as u32;
            rear.extend((0..n).map(|i| 2 + n + i));
        }
        rear
    }

    /// Its tyres made to share their grip between along and across (D-110's 2026-11-06
    /// addition): `shared_grip` on, on its `shared_tyre` if it names one; the sliding tyre, the
    /// other tyre callback, given up (the friction circle takes a locked tyre's grip across as
    /// well). A bike's stay as they are.
    pub fn share_grip(&mut self) {
        if self.kind == "bike" || self.kind == "tracked" {
            return;
        }
        let w = &mut self.wheels;
        w.shared_grip = true;
        w.sliding = false;
        if let Some(t) = w.shared_tyre {
            w.peak_along = Some(t.peak_along);
            if let Some(g) = t.grip_along {
                w.grip_along = g;
            }
        }
    }

    /// Wheel `i`'s radius and width (Jolt's index): a front wheel's as `front_radius` and
    /// `front_width` give them, if they do (D-142).
    pub fn wheel_size(&self, i: usize) -> (f32, f32) {
        let w = &self.wheels;
        let n = self.wheel_count();
        let front = self.kind == "car"
            && (i < if self.single_front() {
                1
            } else if self.no_front() {
                0
            } else {
                2
            } || (w.dual > 0.0 && w.front_dual && i + 2 >= n));
        if front {
            (
                w.front_radius.unwrap_or(w.radius),
                w.front_width.unwrap_or(w.width),
            )
        } else {
            (w.radius, w.width)
        }
    }

    /// Its tracks, if it is a tracked vehicle (D-142).
    pub fn tracked(&self) -> Option<&Tracks> {
        self.tracks.as_ref().filter(|_| self.kind == "tracked")
    }

    /// Whether it is a three-wheeler, one wheel at the front (D-109).
    pub fn single_front(&self) -> bool {
        self.kind == "car" && self.wheels.front_wheels == 1
    }

    /// Whether it stands on one axle at the back and none at the front (D-155, the limo's back
    /// half): Jolt's wheels 0 (left) and 1 (right).
    pub fn no_front(&self) -> bool {
        self.kind == "car" && self.wheels.front_wheels == 0
    }

    /// A four-wheeled car's panels that reach into a wheel's sweep (D-132's `over_panels`), each
    /// with the wheel's Jolt index: the box a wheel's cylinder sweeps from its attachment point
    /// down its suspension's longest (and the game's `SWEEP_SPARE` more), a front wheel's turned
    /// either way to its lock, against each panel's box as it stands (tilted).
    pub fn panels_in_sweeps(&self) -> Vec<(String, usize)> {
        let w = &self.wheels;
        let (r, hw) = (w.radius, w.width / 2.0);
        // (the front pair's own size, D-142: its attachment as much lower as it is smaller)
        let (rf, hwf) = (
            w.front_radius.unwrap_or(w.radius),
            w.front_width.unwrap_or(w.width) / 2.0,
        );
        let (xf, xr) = (w.track / 2.0, w.rear_track.unwrap_or(w.track) / 2.0);
        let (zf, zr) = (w.wheelbase / 2.0 + w.offset, -w.wheelbase / 2.0 + w.offset);
        let lock = w.steer.to_radians();
        // (a cylinder across x turned about y by up to `lock`: its half extents across and along)
        let (fx, fz) = (
            (0..=8)
                .map(|k| {
                    let a = lock * k as f32 / 8.0;
                    hwf * a.cos() + rf * a.sin()
                })
                .fold(hwf, f32::max),
            (0..=8)
                .map(|k| {
                    let a = lock * k as f32 / 8.0;
                    rf * a.cos() + hwf * a.sin()
                })
                .fold(rf, f32::max),
        );
        // (each wheel's box across and along, and up: from its attachment point and its radius
        // over it down its longest suspension, its radius and the spare under it)
        let span = |attach: f32, r: f32| (attach + r, attach - w.suspension[1] - SWEEP_SPARE - r);
        let front = span(w.attach - (r - rf), rf);
        let rear = span(w.attach, r);
        let all = [
            (Vec3::new(xf, 0.0, zf), fx, fz, front),
            (Vec3::new(-xf, 0.0, zf), fx, fz, front),
            (Vec3::new(xr, 0.0, zr), hw, r, rear),
            (Vec3::new(-xr, 0.0, zr), hw, r, rear),
        ];
        // (a single axle at the back is wheels 0 and 1, D-155)
        let wheels = if self.no_front() { &all[2..] } else { &all[..] };
        let mut hits = Vec::new();
        for p in &self.panels {
            let [tx, ty, tz] = p.tilt.map(f32::to_radians);
            let m = glam::Mat3::from_quat(Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz));
            let half = Vec3::from(p.size) / 2.0;
            let ext = Vec3::new(
                m.row(0).abs().dot(half),
                m.row(1).abs().dot(half),
                m.row(2).abs().dot(half),
            );
            let (lo, hi) = (Vec3::from(p.at) - ext, Vec3::from(p.at) + ext);
            for (i, (c, ax, az, (top, bottom))) in wheels.iter().enumerate() {
                if lo.x < c.x + ax
                    && hi.x > c.x - ax
                    && lo.z < c.z + az
                    && hi.z > c.z - az
                    && lo.y < *top
                    && hi.y > *bottom
                {
                    hits.push((p.id.clone(), i));
                }
            }
        }
        hits
    }

    /// The wheels its engine drives, by Jolt's index: the front pair 0 and 1, the rear 2 and
    /// 3, a dually's outer rear 4 and 5 (D-53), a tandem's 6 to 9 (D-112); a bike's rear wheel
    /// is 1; a three-wheeler's front wheel 0 and its rear pair 1 and 2 (D-109); none for a
    /// trailer.
    pub fn driven_wheels(&self) -> Vec<u32> {
        if self.kind == "bike" {
            return vec![1];
        }
        // (a tracked vehicle's sprockets, one a side, D-142)
        if let Some(t) = self.tracked() {
            return vec![t.driven as u32, (t.along.len() + t.driven) as u32];
        }
        if self.no_front() {
            return Vec::new();
        }
        if self.single_front() {
            return match self.wheels.drive.as_str() {
                "front" => vec![0],
                "rear" => vec![1, 2],
                _ => vec![0, 1, 2],
            };
        }
        let rear = self.rear_wheels();
        match self.wheels.drive.as_str() {
            "none" => Vec::new(),
            "front" => vec![0, 1],
            "rear" => rear,
            _ => [0, 1].into_iter().chain(rear).collect(),
        }
    }

    /// Whether it carries a reversing camera (D-150, the owner: "only cars/trucks, not bikes"):
    /// a car standing on four wheels or more; not a bike, a three-wheeler or the helicopter.
    pub fn rear_view(&self) -> bool {
        self.kind == "car" && self.wheel_count() >= 4
    }

    /// Where its reversing camera sits, in the chassis's frame (D-150), if it has one: at the
    /// back of its body as built (`rear_camera_at` over the corners of its chassis's box or
    /// outline, its chassis's parts and its panels, each as it stands tilted), its tools left out
    /// (a panel on a powered hinge and those on it).
    pub fn rear_camera(&self) -> Option<Vec3> {
        if !self.rear_view() {
            return None;
        }
        Some(self.back_camera())
    }

    /// Where a reversing camera would sit at the back of its body as built, whether it carries
    /// one or not (`rear_camera`'s place): the limo's front half carries its back half's while
    /// the two are joined (D-155).
    pub fn back_camera(&self) -> Vec3 {
        let mut pts = Vec::new();
        let boxes = |at: Vec3, size: [f32; 3], tilt: [f32; 3], pts: &mut Vec<Vec3>| {
            let [tx, ty, tz] = tilt.map(f32::to_radians);
            let q = Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
            let h = Vec3::from(size) / 2.0;
            for k in 0..8 {
                let c = Vec3::new(
                    if k & 1 == 0 { -h.x } else { h.x },
                    if k & 2 == 0 { -h.y } else { h.y },
                    if k & 4 == 0 { -h.z } else { h.z },
                );
                pts.push(at + q * c);
            }
        };
        let c = &self.chassis;
        match &c.hull {
            Some(outline) => {
                for &[z, y] in outline {
                    pts.push(Vec3::new(c.size[0] / 2.0, y, z));
                    pts.push(Vec3::new(-c.size[0] / 2.0, y, z));
                }
            }
            None => boxes(Vec3::ZERO, c.size, [0.0; 3], &mut pts),
        }
        for p in &c.parts {
            boxes(Vec3::from(p.at), p.size, [0.0; 3], &mut pts);
        }
        // (its body, not its tools: a panel on a powered hinge, and what hangs on it, moves, as
        // the trash truck's scoop lying on the road behind it does)
        let mut tools: Vec<&str> = Vec::new();
        for p in &self.panels {
            let powered = p.hinge.as_ref().is_some_and(|h| h.motor.is_some()) || p.slide.is_some();
            if powered || p.on.as_deref().is_some_and(|o| tools.contains(&o)) {
                tools.push(&p.id);
                continue;
            }
            boxes(Vec3::from(p.at), p.size, p.tilt, &mut pts);
        }
        rear_camera_at(&pts)
    }
}

/// How deep the back of a vehicle is taken to be when its reversing camera is placed (m).
pub const REAR_ZONE: f32 = 0.3;
/// What reaches less than this into that depth is not at the back (m): the jeep v2's wing, over
/// its cab, reached 0.01 m into it and stood the camera 0.4 m over its spare (D-150's addition).
pub const REAR_SLIVER: f32 = 0.02;

/// A reversing camera's place among a vehicle's points in its own frame (+Z forward, D-150):
/// on its middle line, just behind its rearmost point and just under the top of what stands
/// `REAR_SLIVER` or more within `REAR_ZONE` of it (a boot lid's edge, a tailgate's top, a van's
/// back doors, a bus's roof), as a real one sits over the number plate or up by the roof.
pub fn rear_camera_at(points: &[Vec3]) -> Vec3 {
    let back = points.iter().map(|p| p.z).fold(f32::INFINITY, f32::min);
    let top = points
        .iter()
        .filter(|p| p.z < back + REAR_ZONE - REAR_SLIVER)
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max);
    Vec3::new(0.0, top - 0.08, back - 0.04)
}

/// The viewer's palette by name.
pub const COLOURS: &[(&str, u8)] = &[
    ("concrete", 1),
    ("rust", 2),
    ("skin", 3),
    ("teal", 4),
    ("dark", 5),
    ("black", 6),
    ("cyan", 7),
    ("yellow", 8),
    ("steel", 9),
    ("brick", 10),
    ("purple", 12),
    ("brown", 13),
    ("olive", 14),
    ("maroon", 15),
    ("navy", 16),
];

pub fn colour(name: &str) -> u8 {
    COLOURS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
        .unwrap_or(9)
}

/// The vehicle file a model names: `vehicles/<model>.toml`, or the path itself.
pub fn model_path(model: &str) -> String {
    if model.ends_with(".toml") {
        model.to_string()
    } else {
        format!("vehicles/{model}.toml")
    }
}

/// Reads and checks a vehicle file, returning every problem found.
pub fn load(path: &Path) -> Result<VehicleFile, Vec<String>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| vec![format!("{}: cannot read: {e}", path.display())])?;
    parse(&text).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| format!("{}: {e}", path.display()))
            .collect()
    })
}

/// A vehicle file's text, parsed and checked as `load` does (every problem listed).
pub fn parse(text: &str) -> Result<VehicleFile, Vec<String>> {
    let mut v: VehicleFile = toml::from_str(text).map_err(|e| vec![e.to_string()])?;
    // (carscale, a measure for the owner's review, not in the game: `PLAY_CAR_SCALE`)
    // (its file's scale; `PLAY_CAR_SCALE` over it, a measure)
    if let Some(s) = car_scale(&v.name)
        .or(v.scale)
        .filter(|s| (s - 1.0).abs() > 1e-6)
    {
        v.scale(s);
        // (the size it was made at, whichever said it: `VehicleFile::made_at`)
        v.scale = Some(s);
    } else {
        v.scale = None;
    }
    let mut errors = Vec::new();
    if let Some(c) = v.cage
        && (!(c.strength.is_finite() && c.strength > 0.0)
            || c.pillars.is_some_and(|p| !(p.is_finite() && p > 0.0)))
    {
        errors.push(format!(
            "cage: strength {} and pillars {:?} must be positive",
            c.strength, c.pillars
        ));
    }
    // (a panel welded all round by a seam: its rating from its metal and its size, D-187)
    for p in v.panels.iter_mut() {
        let Some(metal) = p.seam.clone() else {
            continue;
        };
        if p.breaks != 0.0 || p.twist.is_some() {
            errors.push(format!(
                "panel {}: a seam's breaks and twist are worked out, not given",
                p.id
            ));
        }
        match seam_rating(&metal, p.size) {
            Some((breaks, arm)) => {
                p.breaks = breaks;
                p.twist_arm = Some(arm);
            }
            None => errors.push(format!(
                "panel {}.seam: {metal:?} is not one of {:?}",
                p.id,
                SEAMS.iter().map(|m| m.0).collect::<Vec<_>>()
            )),
        }
    }
    // (a helicopter's hidden wheels, idle engine and gearbox, and its skids' tubes, D-134)
    if v.kind == "heli" {
        errors.extend(crate::heli::complete(&mut v));
    }
    let positive = |name: &str, x: f32, errors: &mut Vec<String>| {
        if !(x > 0.0 && x.is_finite()) {
            errors.push(format!("{name} must be positive, not {x}"));
        }
    };
    for (i, s) in v.chassis.size.iter().enumerate() {
        positive(&format!("chassis.size[{i}]"), *s, &mut errors);
    }
    positive("chassis.mass", v.chassis.mass, &mut errors);
    let w = &v.wheels;
    positive("wheels.radius", w.radius, &mut errors);
    positive("wheels.width", w.width, &mut errors);
    positive("wheels.inertia", w.inertia, &mut errors);
    positive("wheels.grip", w.grip, &mut errors);
    positive("wheels.grip_along", w.grip_along, &mut errors);
    if let Some(p) = w.peak_along {
        positive("wheels.peak_along", p, &mut errors);
    }
    if let Some(t) = w.shared_tyre {
        positive("wheels.shared_tyre.peak_along", t.peak_along, &mut errors);
        if let Some(g) = t.grip_along {
            positive("wheels.shared_tyre.grip_along", g, &mut errors);
        }
    }
    if v.kind != "car" && (w.front_radius.is_some() || w.front_width.is_some()) {
        errors.push("wheels.front_radius and front_width are a car's".into());
    }
    if let Some(r) = w.front_radius {
        positive("wheels.front_radius", r, &mut errors);
    }
    if let Some(x) = w.front_width {
        positive("wheels.front_width", x, &mut errors);
    }
    match v.kind.as_str() {
        "car" => {
            positive("wheels.track", w.track, &mut errors);
            if let Some(t) = w.rear_track {
                positive("wheels.rear_track", t, &mut errors);
            }
            if let Some(f) = w.front_frequency {
                positive("wheels.front_frequency", f, &mut errors);
            }
            if !(w.dual == 0.0 || (w.dual >= w.width && w.dual.is_finite())) {
                errors.push("wheels.dual: 0 for none, or at least the wheels' width".into());
            }
            if !(w.tandem == 0.0 || (w.tandem > 2.0 * w.radius && w.tandem.is_finite())) {
                errors.push("wheels.tandem: 0 for none, or more than a wheel's diameter".into());
            }
            if w.front_dual && w.dual == 0.0 {
                errors.push("wheels.front_dual needs wheels.dual".into());
            }
            if !w.offset.is_finite() {
                errors.push("wheels.offset must be a number".into());
            }
            if !matches!(w.front_wheels, 0..=2) {
                errors.push(
                    "wheels.front_wheels: 2, 1 for a three-wheeler, or 0 for a single axle at the back"
                        .into(),
                );
            } else if w.front_wheels == 1 && (w.dual != 0.0 || w.tandem != 0.0) {
                errors.push(
                    "a three-wheeler (wheels.front_wheels 1) has no wheels.dual or wheels.tandem"
                        .into(),
                );
            } else if w.front_wheels == 0
                && (w.dual != 0.0
                    || w.tandem != 0.0
                    || w.front_dual
                    || w.drive != "none"
                    || w.front_radius.is_some()
                    || w.front_width.is_some()
                    || w.front_frequency.is_some())
            {
                errors.push(
                    "a single axle (wheels.front_wheels 0) drives nothing (drive \"none\") and has no dual, tandem or front wheel sizes"
                        .into(),
                );
            }
        }
        "bike"
            if w.dual != 0.0
                || w.rear_track.is_some()
                || w.front_wheels != 2
                || w.tandem != 0.0
                || w.front_dual
                || w.sliding =>
        {
            errors.push("a bike has no wheels.dual, wheels.rear_track, wheels.front_wheels, wheels.tandem, wheels.front_dual or wheels.sliding".into());
        }
        "bike" => {
            if w.drive != "rear" {
                errors.push("a bike's wheels.drive is rear".into());
            }
            if !(0.0..=45.0).contains(&w.rake) {
                errors.push("wheels.rake: degrees, 0 to 45".into());
            }
        }
        // (its wheels are `heli::complete`'s, never on the ground; its own checks are there)
        "heli" => {}
        // (two tracks over road wheels, D-142)
        "tracked" => match &v.tracks {
            None => errors.push("a tracked vehicle needs [tracks]".into()),
            Some(t) => {
                positive("wheels.track", w.track, &mut errors);
                if t.along.len() < 2 || t.along.windows(2).any(|p| !(p[0] > p[1])) {
                    errors.push("tracks.along: two or more places, front to back".into());
                }
                if t.driven >= t.along.len() {
                    errors.push("tracks.driven: an index into tracks.along".into());
                }
                for (k, f) in t.friction.iter().enumerate() {
                    if !(*f >= 0.0 && *f <= 10.0) {
                        errors.push(format!("tracks.friction[{k}]: 0 to 10"));
                    }
                }
                positive("tracks.inertia", t.inertia, &mut errors);
                if !(t.damping >= 0.0 && t.damping.is_finite()) {
                    errors.push("tracks.damping: 0 or more".into());
                }
                if w.dual != 0.0
                    || w.tandem != 0.0
                    || w.front_wheels != 2
                    || w.rear_track.is_some()
                    || w.shared_grip
                    || w.sliding
                    || w.over_panels
                {
                    errors.push("a tracked vehicle has no wheels.dual, tandem, front_wheels, rear_track, shared_grip, sliding or over_panels".into());
                }
            }
        },
        k => errors.push(format!("kind {k:?}: car, bike, heli or tracked")),
    }
    if v.tracks.is_some() && v.kind != "tracked" {
        errors.push("[tracks] is a tracked vehicle's (kind = \"tracked\")".into());
    }
    if let Some(r) = &v.rider {
        if v.kind != "bike" {
            errors.push("a rider is a bike's".into());
        }
        if r.panels.is_empty() {
            errors.push("rider.panels: one or more panel ids".into());
        }
        for id in &r.panels {
            if !v.panels.iter().any(|p| &p.id == id) {
                errors.push(format!("rider.panels: no panel {id:?}"));
            }
        }
        if !(r.max_lean > 0.0 && r.max_lean <= 60.0) {
            errors.push("rider.max_lean: degrees, above 0 to 60".into());
        }
    }
    positive("wheels.wheelbase", w.wheelbase, &mut errors);
    if !(w.suspension[0] >= 0.0 && w.suspension[1] > w.suspension[0]) {
        errors.push("wheels.suspension: [shortest, longest], longest above shortest".into());
    }
    if !["front", "rear", "all", "none"].contains(&w.drive.as_str()) {
        errors.push(format!(
            "wheels.drive {:?}: front, rear, all or none",
            w.drive
        ));
    }
    if !(0.0..=60.0).contains(&w.steer) {
        errors.push("wheels.steer: degrees, 0 to 60".into());
    }
    positive("engine.torque", v.engine.torque, &mut errors);
    positive("engine.inertia", v.engine.inertia, &mut errors);
    let [up, down] = v.engine.shift;
    if !(down > 0.0 && up > down && up <= v.engine.rpm[1]) {
        errors.push("engine.shift: [up, down] rpm, up above down, up to the redline".into());
    }
    if v.engine.electric {
        if !(v.engine.rpm[0] == 0.0 && v.engine.rpm[1] > 0.0) {
            errors.push("engine.rpm: an electric motor's [0, top rpm]".into());
        }
        positive("engine.power (kW)", v.engine.power, &mut errors);
        if v.engine.over_rev != 1.0 {
            errors.push("engine.over_rev: an electric motor has no redline to pass".into());
        }
    } else if !(v.engine.rpm[0] > 0.0 && v.engine.rpm[1] > v.engine.rpm[0]) {
        errors.push("engine.rpm: [idle, redline], redline above idle".into());
    } else if v.engine.power != 0.0 {
        errors.push("engine.power: an electric motor's (electric = true)".into());
    }
    let c = &v.engine.curve;
    if !c.is_empty()
        && (v.engine.electric
            || c.len() < 2
            || c[0][0] != 0.0
            || c[c.len() - 1][0] != 1.0
            || c.windows(2).any(|w| w[1][0] <= w[0][0])
            || c.iter().any(|p| !(p[1] > 0.0 && p[1] <= 2.0)))
    {
        errors.push(
            "engine.curve: [share of the redline, share of torque] from 0 to 1, rising, shares above 0 up to 2; not an electric motor's".into(),
        );
    }
    if let Some(outline) = &v.chassis.hull {
        if !convex(outline) {
            errors
                .push("chassis.hull: a convex outline of three [along, up] points or more".into());
        }
    }
    if w.sliding && w.shared_grip {
        errors.push(
            "wheels.sliding and wheels.shared_grip are each a tyre of their own: one or the other"
                .into(),
        );
    }
    if let Some(r) = v.engine.rated
        && !(r > v.engine.rpm[0]
            && r * (1.0 + RATED_DROOP) < v.engine.rpm[1] * (1.0 - LIMITER_BAND))
    {
        errors.push(
            "engine.rated: rpm over its idle, its high idle under its red line's limiter".into(),
        );
    }
    if let Some(g) = v.engine.governor {
        if !(g > GOVERNOR_BAND && g < 400.0) {
            errors.push("engine.governor: km/h, above 3 and below 400".into());
        }
    }
    if let Some(d) = v.chassis.drag {
        if !(d >= 0.0 && d <= 1.0) {
            errors.push("chassis.drag: a linear damping per second, 0 to 1".into());
        }
    }
    if !v.chassis.parts.is_empty() && v.chassis.hull.is_some() {
        errors.push("chassis.parts: a box chassis's, not a hull's".into());
    }
    if !v.chassis.doorways.is_empty() {
        let half = v.chassis.size[0] / 2.0;
        let first = v.chassis.doorways[0];
        let span =
            |d: &ChassisPart, k: usize| [d.at[k] - d.size[k] / 2.0, d.at[k] + d.size[k] / 2.0];
        let sided = v.chassis.doorways.iter().all(|d| {
            let [lo, hi] = span(d, 0);
            (hi - half).abs() < 0.01 || (lo + half).abs() < 0.01
        });
        let alike = v
            .chassis
            .doorways
            .iter()
            .all(|d| span(d, 1) == span(&first, 1) && span(d, 2) == span(&first, 2));
        if v.chassis.hull.is_none() || !sided || !alike {
            errors.push(
                "chassis.doorways: a hull's, each reaching one of its sides, all over the same length and height"
                    .into(),
            );
        }
    }
    for (i, p) in v.chassis.parts.iter().enumerate() {
        for (k, s) in p.size.iter().enumerate() {
            positive(&format!("chassis.parts[{i}].size[{k}]"), *s, &mut errors);
        }
        if p.at.iter().any(|a| !a.is_finite()) {
            errors.push(format!("chassis.parts[{i}].at must be numbers"));
        }
    }
    if let Some(h) = &v.hydraulics {
        if let Some(e) = h.problems() {
            errors.push(format!("hydraulics: {e}"));
        }
        if v.kind != "car" || w.dual != 0.0 || w.tandem != 0.0 || v.single_front() {
            errors.push("hydraulics: a four-wheeled car's".into());
        }
    }
    if w.over_panels {
        if v.kind != "car" || w.dual != 0.0 || w.tandem != 0.0 || v.single_front() {
            errors.push("wheels.over_panels: a four-wheeled car's".into());
        } else {
            for (id, wheel) in v.panels_in_sweeps() {
                errors.push(format!(
                    "panel {id} reaches into wheel {wheel}'s sweep: with wheels.over_panels its own wheel would stand on it"
                ));
            }
        }
    }
    if !(v.weld_window >= 0.0 && v.weld_window <= 1.0) {
        errors.push("weld_window: seconds, 0 to 1".into());
    }
    if let Some(g) = &v.gearbox.gear_torque
        && (g.len() != v.gearbox.ratios.len() || g.iter().any(|s| !(*s > 0.0 && *s <= 1.0)))
    {
        errors.push("gearbox.gear_torque: a share above 0 and at most 1 for each gear".into());
    }
    if v.gearbox.axle_torque.is_some_and(|t| !(t > 0.0)) {
        errors.push("gearbox.axle_torque: N·m, more than 0".into());
    }
    if !(v.gearbox.pulls_away >= 1
        && v.gearbox.pulls_away as usize <= v.gearbox.ratios.len().max(2))
    {
        errors.push("gearbox.pulls_away: from 1 up to its forward gears".into());
    }
    if v.gearbox.ratios.is_empty() || v.gearbox.ratios.iter().any(|r| *r <= 0.0) {
        errors.push("gearbox.ratios: one or more, each positive".into());
    }
    if v.gearbox.reverse.iter().any(|r| *r >= 0.0) {
        errors.push("gearbox.reverse: each negative".into());
    }
    positive("gearbox.final", v.gearbox.final_ratio, &mut errors);
    positive("gearbox.clutch", v.gearbox.clutch, &mut errors);
    errors.extend(panel_problems(&v.panels));
    for sh in &v.sheets {
        if !(sh.air >= 0.0 && sh.air <= 3.0) {
            errors.push(format!("sheet {}.air: a coefficient, 0 to 3", sh.id));
        }
        match (sh.breaks, sh.sprung) {
            (Some(b), _) if !(b > 0.0) => {
                errors.push(format!("sheet {}.breaks must be positive", sh.id));
            }
            (None, Some(_)) => {
                errors.push(format!("sheet {}.sprung: needs its breaks", sh.id));
            }
            (Some(b), Some([rise, held]))
                if !(rise > 0.0 && rise <= 1.0 && held > 0.0 && held < b) =>
            {
                errors.push(format!(
                    "sheet {}.sprung: [rise 0 to 1 m, newtons above 0 and below its breaks]",
                    sh.id
                ));
            }
            _ => {}
        }
    }
    // (every field a spell may change inside its range, D-203)
    let values: Vec<(&str, f32)> = crate::cast::vehicle_fields(&v)
        .iter()
        .filter_map(|f| crate::cast::vehicle_get(&v, f.key).map(|x| (f.key, x)))
        .collect();
    errors.extend(crate::cast::range_problems(
        crate::cast::Format::Vehicle,
        &values,
    ));
    if errors.is_empty() {
        Ok(v)
    } else {
        Err(errors)
    }
}

/// What is wrong with a list of panels (a vehicle file's, or a kit's added to one, D-158): each
/// problem found.
pub fn panel_problems(panels: &[Panel]) -> Vec<String> {
    let mut errors = Vec::new();
    let positive = |name: &str, x: f32, errors: &mut Vec<String>| {
        if !(x > 0.0 && x.is_finite()) {
            errors.push(format!("{name} must be positive, not {x}"));
        }
    };
    let mut ids = std::collections::HashSet::new();
    for p in panels {
        if !ids.insert(&p.id) {
            errors.push(format!("panel {:?} twice", p.id));
        }
        for (i, s) in p.size.iter().enumerate() {
            positive(&format!("panel {}.size[{i}]", p.id), *s, &mut errors);
        }
        positive(&format!("panel {}.mass", p.id), p.mass, &mut errors);
        if p.seam.is_none() {
            positive(&format!("panel {}.breaks", p.id), p.breaks, &mut errors);
        }
        if let Some(on) = &p.on {
            let earlier = panels.iter().take_while(|q| q.id != p.id);
            if !earlier.clone().any(|q| &q.id == on) {
                errors.push(format!(
                    "panel {}.on {on:?}: no panel of that id before it",
                    p.id
                ));
            }
            let _ = on;
        }
        if let Some(h) = &p.hinge {
            if p.crush.is_some() {
                errors.push(format!("panel {}: a hinge or crush, not both", p.id));
            }
            if Vec3::from(h.axis).length() < 1e-3 {
                errors.push(format!("panel {}.hinge.axis: a direction", p.id));
            }
            if !(h.limits[0] <= 0.0 && h.limits[1] >= 0.0 && h.limits[1] - h.limits[0] <= 360.0) {
                errors.push(format!(
                    "panel {}.hinge.limits: [at most 0, at least 0] degrees",
                    p.id
                ));
            }
            if !(h.bends >= 0.0) || h.latch.is_some_and(|l| !(l > 0.0)) {
                errors.push(format!(
                    "panel {}.hinge: bends at least 0, latch above 0",
                    p.id
                ));
            }
            if let Some(m) = &h.motor {
                if let Some(e) = m.problems() {
                    errors.push(format!("panel {}.hinge.motor: {e}", p.id));
                }
                if h.latch.is_some() || h.opens > 0.0 {
                    errors.push(format!(
                        "panel {}.hinge: a motor, or a latch and a spring, not both",
                        p.id
                    ));
                }
            }
        }
        if let Some(sl) = &p.slide {
            // (a slide with a crush behind it is a sprung bumper: softcar lab, D-202)
            if p.hinge.is_some() || p.bend.is_some() {
                errors.push(format!(
                    "panel {}: a slide, bend, hinge or crush, one only",
                    p.id
                ));
            }
            if Vec3::from(sl.axis).length() < 1e-3 {
                errors.push(format!("panel {}.slide.axis: a direction", p.id));
            }
            if !(sl.limits[0] <= 0.0 && sl.limits[1] >= 0.0 && sl.limits[1] - sl.limits[0] > 0.0) {
                errors.push(format!(
                    "panel {}.slide.limits: [at most 0, at least 0] m, apart",
                    p.id
                ));
            }
            if let Some(e) = sl.motor.problems() {
                errors.push(format!("panel {}.slide.motor: {e}", p.id));
            }
        }
        if let Some(b) = &p.bend {
            if p.hinge.is_some() || p.crush.is_some() {
                errors.push(format!("panel {}: a bend, hinge or crush, one only", p.id));
            }
            if b.limits.iter().any(|l| !(*l >= 0.0 && *l <= 90.0)) || !(b.bends >= 0.0) {
                errors.push(format!(
                    "panel {}.bend: limits 0 to 90 degrees each, bends at least 0",
                    p.id
                ));
            }
            if b.steps
                .is_some_and(|[v, q]| !(1..=400).contains(&v) || q > 100)
            {
                errors.push(format!(
                    "panel {}.bend.steps: velocity 1 to 400, position 0 to 100",
                    p.id
                ));
            }
        }
        if let Some(pin) = &p.pin {
            let earlier = panels.iter().take_while(|q| q.id != p.id);
            if !earlier.clone().any(|q| q.id == pin.to) {
                errors.push(format!(
                    "panel {}.pin.to {:?}: no panel of that id before it",
                    p.id, pin.to
                ));
            }
            positive(
                &format!("panel {}.pin.breaks", p.id),
                pin.breaks,
                &mut errors,
            );
        }
        if !(p.air >= 0.0 && p.air <= 3.0) {
            errors.push(format!("panel {}.air: a coefficient, 0 to 3", p.id));
        }
        if !(p.friction >= 0.0 && p.friction <= 2.0) {
            errors.push(format!("panel {}.friction: 0 to 2", p.id));
        }

        let sprung = |what: &str, s: Option<[f32; 2]>, breaks: f32, errors: &mut Vec<String>| {
            if let Some([rise, held]) = s {
                if !(rise > 0.0 && rise <= 1.0 && held > 0.0 && held < breaks) {
                    errors.push(format!(
                        "{what}.sprung: [rise 0 to 1 m, newtons above 0 and below its breaks]"
                    ));
                }
            }
        };
        sprung(&format!("panel {}", p.id), p.sprung, p.breaks, &mut errors);
        if let Some(pin) = &p.pin {
            sprung(
                &format!("panel {}.pin", p.id),
                pin.sprung,
                pin.breaks,
                &mut errors,
            );
        }
        if let Some([travel, force]) = p.crush {
            if !(travel > 0.0 && travel <= 1.0 && force > 0.0) {
                errors.push(format!(
                    "panel {}.crush: [travel 0 to 1 m, force N above 0]",
                    p.id
                ));
            }
        }
        if !COLOURS.iter().any(|(n, _)| *n == p.colour) {
            errors.push(format!(
                "panel {}.colour {:?}: one of {}",
                p.id,
                p.colour,
                COLOURS
                    .iter()
                    .map(|(n, _)| *n)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    errors
}

/// How a panel is held: welded, or on a crush slider.
#[derive(Clone, Copy)]
pub enum Mount {
    Weld(ConstraintId<FixedConstraint>),
    Crush(ConstraintId<SliderConstraint>),
    Hinge(ConstraintId<HingeConstraint>),
    Bend(ConstraintId<SixDofConstraint>),
    /// A powered slide (D-143's second addition).
    Slide(ConstraintId<SliderConstraint>),
}

/// A hold besides a panel's mount (a hinge's latch, a pin), what it holds the panel to, its
/// rating and its last forces.
pub struct Hold<C> {
    pub joint: ConstraintId<C>,
    pub to: BodyId,
    breaks: f32,
    recent: std::collections::VecDeque<f32>,
}

/// A latched panel: welded shut until the weld carries more than `breaks` (its pull, and the
/// torque against it as a force at the panel's far edge, `reach` m from the hinge: where a
/// latch sits); then the weld goes and the hinge, which was waiting, takes it.
#[derive(Clone)]
pub struct Latched {
    breaks: f32,
    reach: f32,
    recent: std::collections::VecDeque<f32>,
    base: BodyId,
    /// The hinge's point and axis in `base`'s frame, its limits (radians) and friction.
    at: Vec3,
    axis: Vec3,
    limits: [f32; 2],
    bends: f32,
    opens: f32,
    /// Bent in its frame (D-196): a door's latch that has carried `JAM_SHARE` of its rating and
    /// held. It no longer lets go by hand (`open_latch`); force or blows still spring it.
    jammed: bool,
}

/// A door's latch that carries this share of its rating, averaged over its window as its rating
/// is judged, and holds, is bent in its frame: jammed (D-196). Measured on the sedan rolled: a
/// gentle roll onto its side and back loaded its latches 16% and 35%; flips onto its roof 62% to
/// 93%.
pub const JAM_SHARE: f32 = 0.6;

impl<C> Hold<C> {
    /// Averages `now` (N) in over `window` ticks; whether it has passed its rating.
    fn gives(&mut self, now: f32, window: usize) -> bool {
        self.recent.push_back(now);
        if self.recent.len() > window {
            self.recent.pop_front();
        }
        self.recent.iter().sum::<f32>() / window as f32 > self.breaks
    }
}

pub struct PanelBody {
    pub id: String,
    pub body: BodyId,
    /// Where the weld holds it: its centre in the chassis's frame.
    pub at: Vec3,
    /// The mount's last forces and torques, newest last, `window` long.
    recent: std::collections::VecDeque<(f32, f32)>,
    window: usize,
    pub weld: Option<Mount>,
    pub breaks: f32,
    pub twist: f32,
    soak: f32,
    /// What it is held to (the chassis or a panel) and how it sat against it when built.
    pub base: BodyId,
    pub rest: Quat,
    /// A hinged panel's latch, while it holds (its mount a weld until then); a pin to
    /// another panel, while it holds.
    pub latch: Option<Latched>,
    /// A latch let go by hand (D-172: a car's door opened by E), kept to latch it again when it
    /// is swung shut (`relatch`); a latch a crash sprang is not kept.
    pub shut: Option<Latched>,
    /// A hinge with a motor (D-133): what turns it, tended before each step (`tend_motors`).
    pub powered: Option<crate::powered::PoweredHinge>,
    /// A powered slide (D-143's second addition): what runs it, tended with the hinges.
    pub slide: Option<crate::powered::PoweredSlide>,
    pub pin: Option<Hold<PointConstraint>>,
    /// A crush mount (D-32: crushed metal stays crushed), welded while its car is parked: when
    /// the car moves (`CRUSH_MOVING`) or a blow pushes it past its rating (`crush_force`, N
    /// along `crush_axis`), the weld gives way to a slider with the travel it has left
    /// (`crush_limits`, from where it was last set), and parked again and still it is welded
    /// where it stopped. Its way and normal are in the frame of what holds it;
    /// `crush_base` is how far it had crushed when last welded, and `crush_still` the ticks
    /// it has been still while sliding.
    pub crush_limits: (f32, f32),
    pub crush_axis: Vec3,
    pub crush_normal: Vec3,
    pub crush_force: f32,
    pub crush_base: f32,
    pub crush_still: u32,
    /// Crushed in fast since its slider was last set (a crash, not a creep).
    pub crush_fast: bool,
    /// Welded between crushes whether its car moves or not (`Panel::crush_held`).
    pub crush_held: bool,
    /// A bending mount (a frame's end): welded until the torque on it passes its rating,
    /// then bending under friction, welded again where it stopped (D-32).
    pub bend_hold: Option<BendHold>,
    /// Its plastic joints besides its mount (softcar lab, D-202).
    pub joints: Vec<JointHold>,
    /// Its outward way in the frame of what holds it, when it bears on that (D-202 step two, a
    /// cage car's cabin panel): pushed in, it presses on its frame, so only what pulls it out or
    /// along is a load on its weld or its latch.
    pub bears: Option<Vec3>,
    /// It bears on what holds it both ways along `bears` (D-202 step two, round nine: a cage
    /// car's roof, pushed out by the car's own people as pushed in, its turn a load as a pushed-in
    /// panel's is; off while a hand pries it, D-196).
    pub bears_both: bool,
    /// Its speed as the last step began, when it is carried by what holds it (D-202 step two: a
    /// cage car's cabin panel on its frame): what its weld pushed to keep it going with that is
    /// not a load on it, only what met it is.
    pub carried: Option<(Vec3, Vec3)>,
    /// Its box's half extents, and the air on it (D-45): its `air`, and its broadest face in
    /// its own frame (the normal, the two ways along it, their half lengths).
    pub half: Vec3,
    pub air: f32,
    plate: (Vec3, [Vec3; 2], [f32; 2]),
    /// How far it has been folded up (m: the most a corner stands above where it was built,
    /// in the chassis's frame, read once it has lain still against its car for `FOLD_SETTLES`
    /// ticks; it only grows), its corners as built in that frame, and its mount's and pin's
    /// holds once sprung (D-45). Empty corners when it has no sprung hold.
    pub rise: f32,
    built: Vec<Vec3>,
    rise_still: u32,
    sprung: Option<[f32; 2]>,
    pin_sprung: Option<[f32; 2]>,
    /// The air's push on it this step (N), and the air's pull on its mount's and its pin's
    /// sprung holds over the weld window, newest last (D-45).
    pub air_now: Vec3,
    pulls: std::collections::VecDeque<f32>,
    pin_pulls: std::collections::VecDeque<f32>,
}

/// A panel with a sprung hold (D-45) moving against its car slower than this (m/s, and rad/s
/// turning) for `FOLD_SETTLES` ticks has its fold read: what a crash left, not a flap.
const FOLD_STILL: f32 = 0.05;
const FOLD_SETTLES: u32 = 10;

/// A box's eight corners about its middle.
fn corners(half: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|k| {
        Vec3::new(
            if k & 1 == 0 { -half.x } else { half.x },
            if k & 2 == 0 { -half.y } else { half.y },
            if k & 4 == 0 { -half.z } else { half.z },
        )
    })
}

/// A box's broadest face: its normal (the box's thinnest way), the two ways along it and their
/// half lengths.
fn plate_of(half: Vec3) -> (Vec3, [Vec3; 2], [f32; 2]) {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let h = half.to_array();
    let thin = (0..3).min_by(|&a, &b| h[a].total_cmp(&h[b])).unwrap_or(1);
    let (a, b) = ((thin + 1) % 3, (thin + 2) % 3);
    (axes[thin], [axes[a], axes[b]], [h[a], h[b]])
}

/// A bend held rigid between bends. Held only by its friction, a frame's end crept with
/// every knock (Jolt's friction holds against speed, not the solver's corrections of
/// position): jeep2's front end bent 3.5 degrees settling onto its wheels and 9 landing a
/// jump at 3 m/s, where it was rated to bend only under 32 kN·m.
#[derive(Clone, Copy, Debug)]
pub struct BendHold {
    /// The joint's place and its way along and up, in the frame of what holds it.
    at: Vec3,
    along: Vec3,
    up: Vec3,
    /// Its limits as built (radians: twist, side to side, up and down) and its rating.
    limits: [f32; 3],
    bends: f32,
    /// The solver's iterations for its island while it bends (`Bend::steps`; 0, the world's).
    steps: (u32, u32),
    /// Ticks it has been still while bending.
    still: u32,
}

/// A plastic joint's state (softcar lab, D-202): what it holds to, its bend's settings, how its
/// panel sat against that body as built, what it is now (welded or bending), its rating, its
/// last loads, and how often it has given.
pub struct JointHold {
    pub to: BodyId,
    hold: BendHold,
    rest: Quat,
    pub weld: Option<ConstraintId<FixedConstraint>>,
    pub bend: Option<ConstraintId<SixDofConstraint>>,
    breaks: f32,
    recent: std::collections::VecDeque<(f32, f32)>,
    pub gives: u32,
}

/// Bending, still (slower than this against what holds it, rad/s) for `BEND_SETTLES`
/// ticks: welded where it is.
const BEND_STILL: f32 = 0.05;
const BEND_SETTLES: u32 = 10;

/// The friction joint a bend bends on, at the pose it is in now, its limits what is left of
/// them from where it was built.
fn bend_joint(
    world: &PhysicsWorld,
    base: BodyId,
    body: BodyId,
    rest: Quat,
    h: &BendHold,
) -> Option<SixDofConstraintSettings> {
    let b = world.body(base).ok()?;
    let (bp, br) = (Vec3::from(b.position()), Quat::from(b.rotation()));
    let own = Quat::from(world.body(body).ok()?.rotation());
    let bent = (br.inverse() * own * rest.inverse()).to_scaled_axis();
    let across = h.along.cross(h.up);
    let now = [bent.dot(h.along), bent.dot(h.up), bent.dot(across)];
    let at = bp + br * h.at;
    // (a pyramid swing: its limits are what is left of them from where it stands, uneven once it
    // has turned at all, which a cone's refuse: until D-110's addition every bend was refused and
    // its weld stayed, overpowered in a crash and springing back)
    let mut j = SixDofConstraintSettings::new(
        RVec3::new(at.x, at.y, at.z),
        (br * h.along).into(),
        (br * h.up).into(),
    )
    .swing_type(SwingType::Pyramid)
    .solver_steps(h.steps.0, h.steps.1);
    for a in [
        SixDofConstraintAxis::TranslationX,
        SixDofConstraintAxis::TranslationY,
        SixDofConstraintAxis::TranslationZ,
    ] {
        j = j.axis(a, SixDofAxis::Fixed);
    }
    // twist about the length, swing about up (side to side), about across (up and down)
    for (a, lim, cur) in [
        (SixDofConstraintAxis::RotationX, h.limits[0], now[0]),
        (SixDofConstraintAxis::RotationY, h.limits[2], now[1]),
        (SixDofConstraintAxis::RotationZ, h.limits[1], now[2]),
    ] {
        j = j
            .axis(
                a,
                SixDofAxis::Limited {
                    min: (-lim - cur).min(-1e-3),
                    max: (lim - cur).max(1e-3),
                },
            )
            .max_friction(a, h.bends);
    }
    Some(j)
}

/// What a weld's push on its panel (`f`, N·s) loads it with, a panel that bears on what holds it
/// (`PanelBody::bears`) pressed in on it: the push outward is that press, not a load.
fn carried_part(world: &PhysicsWorld, body: BodyId, was: Option<(Vec3, Vec3)>) -> (Vec3, Vec3) {
    let (Some((v0, w0)), Ok(b)) = (was, world.body(body)) else {
        return (Vec3::ZERO, Vec3::ZERO);
    };
    let m = b.mass().unwrap_or(0.0);
    let lin = m * (Vec3::from(b.linear_velocity()) - v0) - m * Vec3::new(0.0, -9.81, 0.0) * DT;
    // (its turn gained, through its inertia in the world's frame)
    let ang = match (b.inverse_inertia_diagonal(), b.inertia_rotation()) {
        (Some(inv), Some(ax)) => {
            let r = Quat::from(b.rotation()) * Quat::from(ax);
            let d = r.inverse() * (Vec3::from(b.angular_velocity()) - w0);
            let i = Vec3::new(inv.x, inv.y, inv.z);
            r * Vec3::new(
                if i.x > 0.0 { d.x / i.x } else { 0.0 },
                if i.y > 0.0 { d.y / i.y } else { 0.0 },
                if i.z > 0.0 { d.z / i.z } else { 0.0 },
            )
        }
        _ => Vec3::ZERO,
    };
    (lin, ang)
}

fn borne(world: &PhysicsWorld, base: BodyId, bears: Option<Vec3>, both: bool, f: Vec3) -> Vec3 {
    let Some(out) = bears else {
        return f;
    };
    let out = world
        .body(base)
        .map_or(out, |b| Quat::from(b.rotation()) * out);
    if both {
        return f - out * f.dot(out);
    }
    f - out * f.dot(out).max(0.0)
}

/// A crushing piece moving along its slider slower than `CRUSH_STILL` m/s for
/// `CRUSH_SETTLES` ticks is welded again where it stands, with the travel left: it cannot come
/// back out, nor creep. The slider's friction alone let a piece slide back as freely as in
/// (jeep2's grille, landing from a jump, crushed 3.5 cm and came back out 3, flapping the
/// sheet bonnet held on it), and let a parked car's nose creep in under the solver's position
/// corrections (jeep2's radiator 1.8 cm in 5 minutes standing on a floor; ratcheted where it
/// crept, 3.2 cm, and in the town 8 cm, its engine's health falling with it).
pub const CRUSH_STILL: f32 = 0.05;
pub const CRUSH_SETTLES: u32 = 10;
/// A car faster than this along the ground (m/s) has its crush pieces on their sliders: welded, the first
/// tick of a crash carried the whole blow into the car before the piece could give (jeep2's
/// bumper 112 kN into a wall at 30 km/h, against its 35 kN), and the nose crushed a third as
/// far. Sliding, a piece that crushed in faster than `CRUSH_FAST` m/s, more than `CRUSH_GIVE`
/// m, and has stopped (slower than `CRUSH_STOPPED`) is locked where it is, its slider set
/// again with the travel left; slower creep is not locked in.
pub const CRUSH_MOVING: f32 = 1.0;
pub const CRUSH_FAST: f32 = 0.5;
pub const CRUSH_GIVE: f32 = 0.003;
pub const CRUSH_STOPPED: f32 = 0.1;
/// How fast a sprung bumper creeps back out once its car has stood still a moment (m/s, D-202's
/// addition): it takes a knock and does not give it back. (0.05 at first; 20 cm out at 0.10 is two
/// seconds.)
pub const BUMPER_CREEP: f32 = 0.10;
/// A sprung bumper pushed across its slide past this share of its crush's rating gives way to its
/// crush where it stands (D-202's addition): its mounts give sideways too.
pub const BUMPER_SIDE: f32 = 1.0;
/// The solver's velocity and position steps for a sprung bumper's slider and so its car's island
/// while awake (D-202's addition): at the world's 20 and 4 the sedan's bumper was 14 cm in at a
/// 10 mph post whatever its force (147 or 294 kN), at 80 and 8 it held with none kept; at 30 the
/// hatch and the muscle car still kept 14 and 10 cm; at 60 the pickup lost its lamps in a 31 mph
/// wall (its welds felt the harder stop); 40 and 4 hold both.
pub const BUMPER_STEPS: (u32, u32) = (40, 4);

/// `BUMPER_STEPS`, or `GMAT_BUMPER_STEPS=v,p` for a measure.
pub fn bumper_steps() -> (u32, u32) {
    std::env::var("GMAT_BUMPER_STEPS")
        .ok()
        .and_then(|s| {
            let (v, p) = s.split_once(',')?;
            Some((v.trim().parse().ok()?, p.trim().parse().ok()?))
        })
        .unwrap_or(BUMPER_STEPS)
}

/// A crush piece's slider from where it stands now, with the travel it has left.
fn crush_slider(world: &mut PhysicsWorld, p: &PanelBody) -> Option<ConstraintId<SliderConstraint>> {
    let br = Quat::from(world.body(p.base).ok()?.rotation());
    let at = Vec3::from(world.body(p.body).ok()?.position());
    let settings = SliderConstraintSettings::new(
        RVec3::new(at.x, at.y, at.z),
        (br * p.crush_axis).into(),
        (br * p.crush_normal).into(),
    )
    .limits(p.crush_limits.0, p.crush_limits.1)
    .max_friction_force(p.crush_force);
    world.create_constraint(p.base, p.body, &settings).ok()
}

impl PanelBody {
    /// Its body's mass (kg).
    pub fn mass_of(&self, world: &PhysicsWorld) -> f32 {
        world
            .body(self.body)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(0.0)
    }

    /// Lets it go: its mount, latch and pin all come off.
    pub fn detach(&mut self, world: &mut PhysicsWorld) {
        let _ = match self.weld.take() {
            Some(Mount::Weld(c)) => world.remove_constraint(c),
            Some(Mount::Crush(c)) => world.remove_constraint(c),
            Some(Mount::Hinge(c)) => world.remove_constraint(c),
            Some(Mount::Bend(c)) => world.remove_constraint(c),
            Some(Mount::Slide(c)) => world.remove_constraint(c),
            None => Ok(()),
        };
        self.latch = None;
        if let Some(p) = self.pin.take() {
            let _ = world.remove_constraint(p.joint);
        }
        for j in self.joints.drain(..) {
            if let Some(w) = j.weld {
                let _ = world.remove_constraint(w);
            }
            if let Some(b) = j.bend {
                let _ = world.remove_constraint(b);
            }
        }
        // (and awake, with what it hung on: taking a weld away wakes nothing in Jolt, and a
        // panel let go of a sleeping car would hang where it was, D-168)
        for b in [self.body, self.base] {
            if let Ok(mut b) = world.body_mut(b) {
                b.activate();
            }
        }
    }

    /// Its latch let go (a hinged panel latched shut, D-111: the bus's emergency door opened by
    /// hand as a crash springs it): the weld that held it shut gives way to the hinge that waited
    /// for it, sprung open if it has `opens`. Whether it was latched.
    pub fn unlatch(&mut self, world: &mut PhysicsWorld) -> bool {
        let (Some(l), Some(Mount::Weld(weld))) = (self.latch.as_ref(), self.weld) else {
            return false;
        };
        let hinge = world
            .body(l.base)
            .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
            .ok()
            .map(|(bp, br)| {
                let at = bp + br * l.at;
                let axis = br * l.axis;
                HingeConstraintSettings::new(
                    RVec3::new(at.x, at.y, at.z),
                    axis.into(),
                    axis.any_orthonormal_vector().into(),
                )
                .limits(l.limits[0], l.limits[1])
                .max_friction_torque(l.bends)
            });
        let (base, limits, opens) = (l.base, l.limits, l.opens);
        let _ = world.remove_constraint(weld);
        self.weld = hinge
            .and_then(|h| world.create_constraint(base, self.body, &h).ok())
            .map(Mount::Hinge);
        if let Some(Mount::Hinge(h)) = self.weld {
            spring_open(world, h, limits, opens);
        }
        self.latch = None;
        self.recent.clear();
        // (and awake, with what it hangs on, D-168: a door let go of a sleeping car springs open)
        for b in [self.body, base] {
            if let Ok(mut b) = world.body_mut(b) {
                b.activate();
            }
        }
        true
    }

    /// Its latch let go by hand (D-172, a car's door opened by E): as `unlatch`, the latch kept
    /// (`shut`) to be latched again where it is swung shut. Whether it was latched.
    pub fn open_latch(&mut self, world: &mut PhysicsWorld) -> bool {
        // (jammed, it does not let go by hand, D-196)
        if self.jammed() {
            return false;
        }
        let kept = self.latch.clone();
        if !self.unlatch(world) {
            return false;
        }
        self.shut = kept.map(|mut l| {
            l.recent.clear();
            l
        });
        true
    }

    /// A door opened by hand latched again (D-172): welded where it stands to what its hinge
    /// holds it to, as it was welded shut when built, its latch as it was; its hinge, and any
    /// motor on it, gone. Whether it latched (not opened by hand, or its hinge gone: no).
    pub fn relatch(&mut self, world: &mut PhysicsWorld) -> bool {
        let (Some(base), Some(Mount::Hinge(hinge))) =
            (self.shut.as_ref().map(|l| l.base), self.weld)
        else {
            return false;
        };
        let Ok((pos, rot)) = world
            .body(self.body)
            .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
        else {
            return false;
        };
        let weld = FixedConstraintSettings::new(
            RVec3::new(pos.x, pos.y, pos.z),
            (rot * Vec3::X).into(),
            (rot * Vec3::Y).into(),
        );
        let Ok(weld) = world.create_constraint(base, self.body, &weld) else {
            return false;
        };
        let _ = world.remove_constraint(hinge);
        self.weld = Some(Mount::Weld(weld));
        self.latch = self.shut.take();
        self.powered = None;
        self.recent.clear();
        for b in [self.body, base] {
            if let Ok(mut b) = world.body_mut(b) {
                b.activate();
            }
        }
        true
    }

    /// Its mount and its latch moved onto `base` where both stand now (D-202's addition, the cage
    /// car: a cabin panel held by a frame body the cabin's cage poses, no longer by the chassis).
    /// Only a panel welded (or latched shut) to what holds it, with no crush, bend, pin or plastic
    /// joint: whether it was moved. Its latch's hinge line and its rest are carried into the new
    /// base's frame, so it opens, latches and reads its bend as before.
    pub fn rebase(&mut self, world: &mut PhysicsWorld, base: BodyId) -> bool {
        let Some(Mount::Weld(weld)) = self.weld else {
            return false;
        };
        if self.crush_force > 0.0
            || self.bend_hold.is_some()
            || self.pin.is_some()
            || !self.joints.is_empty()
            || self.shut.is_some()
        {
            return false;
        }
        let at = |b: BodyId| {
            world
                .body(b)
                .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
                .ok()
        };
        let (Some((op, or)), Some((np, nr)), Some((pp, pr))) =
            (at(self.base), at(base), at(self.body))
        else {
            return false;
        };
        let weld_new = FixedConstraintSettings::new(
            RVec3::new(pp.x, pp.y, pp.z),
            (pr * Vec3::X).into(),
            (pr * Vec3::Y).into(),
        );
        let Ok(made) = world.create_constraint(base, self.body, &weld_new) else {
            return false;
        };
        let _ = world.remove_constraint(weld);
        self.weld = Some(Mount::Weld(made));
        let turn = nr.inverse() * or;
        if let Some(l) = self.latch.as_mut() {
            l.at = nr.inverse() * (op + or * l.at - np);
            l.axis = turn * l.axis;
            l.base = base;
        }
        self.crush_axis = turn * self.crush_axis;
        self.crush_normal = turn * self.crush_normal;
        self.rest = nr.inverse() * pr;
        self.base = base;
        self.recent.clear();
        true
    }

    /// Its latch's hinge line in the world, while it is latched (or was opened by hand): the
    /// point and the axis.
    pub fn latch_line(&self, world: &PhysicsWorld) -> Option<(Vec3, Vec3)> {
        let l = self.latch.as_ref().or(self.shut.as_ref())?;
        let b = world.body(l.base).ok()?;
        let (bp, br) = (Vec3::from(b.position()), Quat::from(b.rotation()));
        Some((bp + br * l.at, br * l.axis))
    }

    /// Whether its latch is jammed (D-196).
    pub fn jammed(&self) -> bool {
        self.latch.as_ref().is_some_and(|l| l.jammed)
    }

    /// Its latch jammed (D-196; for tests and pictures: a crash jams one by its load).
    pub fn jam(&mut self) {
        if let Some(l) = self.latch.as_mut() {
            l.jammed = true;
        }
    }

    /// A welded panel's weld made a latch of `breaks` N (its torque counted at `reach` m) on a
    /// hinge that waits for it (D-196: a roof pried at, its seam torn along the edges nearer the
    /// pull and holding along the far one): a line through `at` along `axis` (both in the frame of
    /// what holds it), turning `limits` radians either way under more than `bends` N·m. When the
    /// latch gives, the hinge takes the panel as a door's takes it. Whether it was welded so.
    #[allow(clippy::too_many_arguments)]
    pub fn hinge_waiting(
        &mut self,
        at: Vec3,
        axis: Vec3,
        limits: [f32; 2],
        bends: f32,
        breaks: f32,
        reach: f32,
    ) -> bool {
        if self.latch.is_some() || !matches!(self.weld, Some(Mount::Weld(_))) {
            return false;
        }
        self.latch = Some(Latched {
            breaks,
            reach: reach.max(0.1),
            recent: std::collections::VecDeque::new(),
            base: self.base,
            at,
            axis: axis.normalize_or(Vec3::X),
            limits,
            bends,
            opens: 0.0,
            jammed: false,
        });
        self.recent.clear();
        true
    }

    /// Its latch's load as `break_welds` judges it (N: the force over the weld window, its torque
    /// counted at the panel's far edge) and its rating, while it is latched (D-196).
    pub fn latch_load(&self) -> Option<(f32, f32)> {
        let l = self.latch.as_ref()?;
        Some((
            l.recent.iter().sum::<f32>() / self.window.max(1) as f32,
            l.breaks,
        ))
    }

    /// The angle its hinge stands at (rad, 0 as it was built), while it hangs on one.
    pub fn hinge_angle(&self, world: &PhysicsWorld) -> Option<f32> {
        match self.weld {
            Some(Mount::Hinge(h)) => world.constraint(h).ok().map(|c| c.current_angle()),
            _ => None,
        }
    }

    /// How far its crush mount has given, metres (0 for any other mount, or off).
    pub fn crushed(&self, world: &PhysicsWorld) -> f32 {
        match self.weld {
            Some(Mount::Crush(c)) => {
                self.crush_base
                    + world
                        .constraint(c)
                        .map_or(0.0, |c| c.current_position().abs())
            }
            Some(Mount::Weld(_)) if self.crush_force > 0.0 => self.crush_base,
            _ => 0.0,
        }
    }

    /// How it has turned against what holds it since it was built, in that thing's frame
    /// (none once it is off).
    pub fn bent(&self, world: &PhysicsWorld) -> Option<Quat> {
        self.weld?;
        let base = Quat::from(world.body(self.base).ok()?.rotation());
        let own = Quat::from(world.body(self.body).ok()?.rotation());
        Some(base.inverse() * own * self.rest.inverse())
    }

    /// What its mount carried over the last weld window, averaged (force N, torque N·m), its
    /// pin's force (N), and the air's pull on its sprung holds (N, the more pulled of its
    /// mount and pin), as `break_welds` judges them.
    pub fn load(&self) -> (f32, f32, f32, f32) {
        let n = self.window.max(1) as f32;
        (
            self.recent.iter().map(|r| r.0).sum::<f32>() / n,
            self.recent.iter().map(|r| r.1).sum::<f32>() / n,
            self.pin
                .as_ref()
                .map_or(0.0, |h| h.recent.iter().sum::<f32>() / n),
            (self.pulls.iter().sum::<f32>() / n).max(self.pin_pulls.iter().sum::<f32>() / n),
        )
    }

    /// What its mount (and its pin) hold against the air's pull now, by how far it has been
    /// folded (N, D-45; its `breaks` when it has no sprung hold).
    pub fn sprung_holds(&self) -> (f32, f32) {
        (
            sprung_hold(self.breaks, self.sprung, self.rise),
            self.pin.as_ref().map_or(f32::INFINITY, |h| {
                sprung_hold(h.breaks, self.pin_sprung, self.rise)
            }),
        )
    }

    /// How far its hinge has turned from where it started, radians (0 for any other mount).
    pub fn turned(&self, world: &PhysicsWorld) -> f32 {
        match self.weld {
            Some(Mount::Hinge(c)) => world.constraint(c).map_or(0.0, |c| c.current_angle()),
            _ => 0.0,
        }
    }
}

/// Jolt's handle on a vehicle of either kind.
#[derive(Clone, Copy)]
pub enum Ride {
    Car(VehicleId),
    Bike(VehicleId<Motorcycle>),
    /// A tracked vehicle (D-142).
    Tracked(VehicleId<TrackedVehicle>),
}

impl Ride {
    /// Jolt's handle on it, whichever kind.
    pub fn any(&self) -> oxijolt::AnyVehicleId {
        match *self {
            Ride::Car(id) => id.into(),
            Ride::Bike(id) => id.into(),
            Ride::Tracked(id) => id.into(),
        }
    }
}

/// How far the inside track's speed falls for the whole steering: to half the other's, backwards.
pub const TRACK_TURN_BACK: f32 = 1.5;

/// The two tracks' speeds against the drivetrain's for a steering of `right` (−1 fully left to 1
/// fully right, D-142): straight ahead both at 1; turning, the inside one slower, stopped at two
/// thirds of the steering and turning back at half the outside one's speed at its end (a pivot
/// near the middle). Jolt takes no ratio nearer nought than a ten-thousandth, so a stopped track
/// is a thousandth.
pub fn track_ratios(right: f32) -> (f32, f32) {
    let s = right.clamp(-1.0, 1.0);
    let inside = 1.0 - TRACK_TURN_BACK * s.abs();
    let inside = if inside.abs() < 1e-3 {
        1e-3_f32.copysign(inside)
    } else {
        inside
    };
    // (Jolt's left track is at +X, the vehicle's left: a turn to the right slows the right one)
    if s >= 0.0 {
        (1.0, inside)
    } else {
        (inside, 1.0)
    }
}

/// Reads a vehicle of either kind: `$v` is its `VehicleRef` in `$body`; `None` when gone.
macro_rules! read {
    ($world:expr, $ride:expr, |$v:ident| $body:expr) => {
        match $ride {
            Ride::Car(id) => $world.vehicle(id).ok().map(|$v| $body),
            Ride::Bike(id) => $world.vehicle(id).ok().map(|$v| $body),
            Ride::Tracked(id) => $world.vehicle(id).ok().map(|$v| $body),
        }
    };
}

/// A bike's rider: what it was asked for, and its hands on the bars.
pub struct Rider {
    /// The asked-for lean, -1 (fully left) to 1 (fully right) of `max_lean`.
    pub wish: f32,
    max_lean: f32,
    /// The panel that is the rider's body: off the bike, it steers no more.
    seat: usize,
    /// The bars where its hands have them, -1 to 1.
    bars: f32,
    /// What it has learned this ride about how much more or less to steer for the lean it
    /// wants: the lean error, summed over time.
    trim: f32,
    wheelbase: f32,
    max_steer: f32,
}

impl Rider {
    /// Where its hands have the bars, -1 (fully left) to 1 (fully right) of the most steer.
    pub fn bars(&self) -> f32 {
        self.bars
    }
}

/// How the rider steers (see `Built::ride`): the lean error's weight, the lean rate's, and
/// how fast its hands move the bars, a time constant in seconds.
const RIDER_LEAN: f32 = 1.5;
const RIDER_RATE: f32 = 1.0;
const RIDER_RATE_AT: f32 = 25.0;
const RIDER_HANDS: f32 = 0.06;
/// How fast it makes up a lean it keeps missing (per second), and the most it makes up.
const RIDER_TRIM: f32 = 1.0;
const RIDER_TRIM_MOST: f32 = 0.3;
/// The rider's feet (D-85; the owner: "when you first get on, your feet should keep it up
/// right instead of instant tipping"). Stopped or at a walk they are on the ground and push
/// the bike back up against its lean and its falling, as a rider's legs do, at most
/// `FEET_MOST` N·m and only within `FEET_REACH` (radians) of upright: all of it below
/// `FEET_DOWN` m/s, less and less to nothing at `FEET_UP`, where they come up. While they are
/// down its hands turn the bars as the keys ask, as at a walk, not to balance it.
pub const FEET_DOWN: f32 = 1.0;
pub const FEET_UP: f32 = 2.0;
const FEET_STIFF: f32 = 5000.0;
const FEET_DAMP: f32 = 900.0;
const FEET_MOST: f32 = 900.0;
const FEET_REACH: f32 = 0.4;

/// How much of the feet (`FEET_DOWN`, `FEET_UP`) are down at `speed` m/s: 1 to 0.
pub fn feet_down(speed: f32) -> f32 {
    ((FEET_UP - speed.abs()) / (FEET_UP - FEET_DOWN)).clamp(0.0, 1.0)
}

/// An engine that can turn past its redline has its throttle eased shut over this last
/// share of it (D-47).
pub const LIMITER_BAND: f32 = 0.03;

/// A vehicle in a world.
pub struct Built {
    pub chassis: BodyId,
    pub vehicle: Ride,
    pub rider: Option<Rider>,
    pub panels: Vec<PanelBody>,
    /// The recorder's handles for the wheels, when recorded.
    pub wheels: Vec<usize>,
    pub input: DriverInput,
    /// A speed the driver holds, m/s, by the throttle and the brake.
    pub cruise: Option<f32>,
    /// The redline its throttle is cut at, when its engine can turn past it (D-47).
    pub limiter: Option<f32>,
    /// Its mass as built, chassis and panels (kg): what a sprung bumper stops (D-202's addition).
    pub mass: f32,
    pub start: Vec3,
    pub start_rot: Quat,
    /// Its sheets of metal (D-32), its collision group (the sheets' too), its age in ticks.
    pub sheets: Vec<SheetBody>,
    pub collision: CollisionGroup,
    pub age: u32,
    pub still: u32,
    /// Each sprung hold (a panel, and whether its pin) and the panels that would come away
    /// if it let go, worked out for the links its panels had then (D-45): again when they
    /// change.
    hanging: (Vec<(usize, bool)>, Vec<((usize, bool), Vec<usize>)>),
    /// A helicopter's rotor and flight (D-134, `crate::heli`).
    pub heli: Option<crate::heli::Heli>,
    /// Its rams, one a wheel in wheel order (D-141, the file's `[hydraulics]`; none for every
    /// other vehicle), and its wheels' shortest and longest suspension with the rams in.
    pub rams: Vec<crate::powered::Ram>,
    pub ram_base: [f32; 2],
    /// Each wheel's tyre, in wheel order (D-165): whole, flat or off its rim; and each one's tyre
    /// as built, read from Jolt the first time it changes (`set_tyre`).
    pub tyres: Vec<TyreState>,
    tyres_built: Vec<Option<oxijolt::Tyre>>,
}

/// A tyre (D-165): whole, flat (punctured: it stands on its rim through the squashed carcass), or
/// off its rim (the carcass come away at speed: the bare rim on the road); or the whole wheel
/// knocked off its hub (D-200), the corner down on the hub itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TyreState {
    #[default]
    Whole,
    Flat,
    Rim,
    Off,
}

/// A flat tyre's rolling radius as a share of its radius: the rim (a 16-inch rim in a car's
/// 0.33 m tyre is 0.62 of it) with the carcass folded under it, two sidewalls' thickness (D-165).
pub const FLAT_RADIUS: f32 = 0.7;
/// A flat tyre's grip across and along as shares of its own: a carcass with no air in it folds
/// over sideways under a turn's load and creeps round its rim under the engine's and the
/// brakes' (D-165).
pub const FLAT_GRIP: f32 = 0.4;
pub const FLAT_ALONG: f32 = 0.6;
/// A flat tyre's rolling resistance, as a share of the weight on it at `FLAT_AT` m/s, by the
/// wheel's angular damping (Jolt's, proportional to its spin, so the drag goes with the speed): a
/// good tyre's is about a hundredth, a flat's sidewalls folding under it many times that. At 0.1
/// the sedan with its front left flat pulled right, not left: its lower corner alone turned it
/// 0.92 degrees right over 4 s at 60 km/h and the drag alone 0.65 left (D-165).
pub const FLAT_ROLLING: f32 = 0.25;
pub const FLAT_AT: f32 = 10.0;
/// A bare rim's rolling radius as a share of the tyre's, and its grip both ways: steel on the road
/// on a contact a few centimetres wide (D-165).
pub const RIM_RADIUS: f32 = 0.62;
pub const RIM_GRIP: f32 = 0.25;
pub const RIM_ROLLING: f32 = 0.06;
/// A wheel knocked off (D-200): the corner comes down on its hub (the brake disc and the knuckle
/// round it, a car's about 0.4 of its tyre's radius), steel on the road gripping a little and
/// dragging hard as it grinds: Jolt's wheel made that small, that slippery and that draggy (its
/// rolling resistance a share of the weight on it at `FLAT_AT` m/s, as a flat's).
pub const HUB_RADIUS: f32 = 0.4;
pub const HUB_GRIP: f32 = 0.3;
pub const HUB_ROLLING: f32 = 0.6;

/// Puts the vehicle on the ground at `at` (the point under the chassis's centre), facing
/// `heading` degrees (0 is +Z, 90 is +X). `group` keeps the chassis and its panels from
/// colliding with each other: a group id of its own per vehicle. A bike without its `rider`
/// leaves the rider's panels off.
pub fn spawn(
    world: &mut PhysicsWorld,
    rec: &mut Recorder,
    file: &VehicleFile,
    group: u32,
    at: Vec3,
    heading: f32,
    rider: bool,
) -> Result<Built, Box<dyn std::error::Error>> {
    let bike = file.kind == "bike";
    let rider_spec = file.rider.as_ref().filter(|_| rider);
    // (asleep while still, if its file says so, D-119: whoever rides it keeps it awake)
    let sleeps = file.chassis.sleeps;
    let rot = Quat::from_rotation_y(heading.to_radians());
    let w = &file.wheels;
    // The chassis's centre over the ground, the suspension near its longest: it settles. (A
    // helicopter's skids on the ground, its hidden wheels short of it, D-134.)
    let rise = match &file.skids {
        Some(sk) if file.kind == "heli" => -sk.bottom + 0.02,
        _ => w.radius + w.suspension[1] - w.attach + 0.02,
    };
    let centre = at + Vec3::Y * rise;
    // (one table for the vehicle: its panels in one sub group, its chassis in another that meets
    // none of its own, whoever sits in it in a third that meets its panels, D-171)
    let table = vehicle_table()?;
    let collision = CollisionGroup::new(&table, group, PANELS)?;
    let chassis_group = CollisionGroup::new(&table, group, CHASSIS)?;
    let half = Vec3::from(file.chassis.size) / 2.0;
    let com = Vec3::from(file.chassis.centre_of_mass);
    let shape = match &file.chassis.hull {
        // one piece, its side view carried across its width (D-52); Jolt puts a hull's centre
        // of mass at its middle, moved from there to where the file has it
        Some(outline) if file.chassis.doorways.is_empty() => {
            let points: Vec<oxijolt::Vec3> = outline
                .iter()
                .flat_map(|&[z, y]| [Vec3::new(half.x, y, z), Vec3::new(-half.x, y, z)])
                .map(Into::into)
                .collect();
            let hull = Shape::new_convex_hull(&points)?;
            let ([cz, cy], _) = outline_centroid(outline);
            Shape::new_offset_center_of_mass(&hull, (com - Vec3::new(0.0, cy, cz)).into())?
        }
        // with doorways cut out of it (D-172's addition): its convex pieces round them, one
        // compound, its centre of mass moved from their middle by volume to where the file has it
        Some(outline) => {
            let pieces = doorway_pieces(outline, half.x, &file.chassis.doorways);
            let mut hulls = Vec::new();
            let (mut mid, mut all) = (Vec3::ZERO, 0.0f32);
            for (poly, [x0, x1]) in &pieces {
                let points: Vec<oxijolt::Vec3> = poly
                    .iter()
                    .flat_map(|&[z, y]| [Vec3::new(*x1, y, z), Vec3::new(*x0, y, z)])
                    .map(Into::into)
                    .collect();
                let ([cz, cy], area) = outline_centroid(poly);
                let volume = area.abs() * (x1 - x0);
                mid += Vec3::new((x0 + x1) / 2.0, cy, cz) * volume;
                all += volume;
                hulls.push(Shape::new_convex_hull(&points)?);
            }
            let mid = mid / all.max(1e-6);
            let children: Vec<oxijolt::CompoundChild> = hulls
                .iter()
                .map(|s| oxijolt::CompoundChild {
                    shape: s,
                    position: Vec3::ZERO.into(),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                })
                .collect();
            let compound = Shape::new_compound(&children)?;
            Shape::new_offset_center_of_mass(&compound, (com - mid).into())?
        }
        // its box and its parts, one compound (D-132); Jolt puts a compound's centre of mass at
        // its children's middle by volume, moved from there to where the file has it
        None if !file.chassis.parts.is_empty() => {
            let mut shapes = vec![(Shape::new_box(half.into())?, Vec3::ZERO)];
            for p in &file.chassis.parts {
                shapes.push((
                    Shape::new_box((Vec3::from(p.size) / 2.0).into())?,
                    Vec3::from(p.at),
                ));
            }
            let volume = |s: Vec3| s.x * s.y * s.z;
            let mut mid = half * 0.0;
            let mut all = 0.0;
            for (k, (_, at)) in shapes.iter().enumerate() {
                let size = if k == 0 {
                    half * 2.0
                } else {
                    Vec3::from(file.chassis.parts[k - 1].size)
                };
                mid += *at * volume(size);
                all += volume(size);
            }
            let mid = mid / all;
            let children: Vec<oxijolt::CompoundChild> = shapes
                .iter()
                .map(|(s, at)| oxijolt::CompoundChild {
                    shape: s,
                    position: (*at).into(),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                })
                .collect();
            let compound = Shape::new_compound(&children)?;
            Shape::new_offset_center_of_mass(&compound, (com - mid).into())?
        }
        None => Shape::new_offset_center_of_mass(&Shape::new_box(half.into())?, com.into())?,
    };
    let chassis = world.create_body(
        &shape,
        &BodySettings::new_dynamic()
            .position(RVec3::new(centre.x, centre.y, centre.z))
            .rotation(rot.into())
            .mass(file.chassis.mass)
            .friction(0.6)
            .restitution(file.chassis.restitution.unwrap_or(0.0))
            .linear_damping(file.chassis.drag.unwrap_or(0.05))
            .allow_sleeping(sleeps)
            .collision_group(chassis_group),
    )?;
    rec.rigid(
        chassis,
        Kind::Box,
        half.into(),
        colour(&file.chassis.colour),
    );
    // Jolt's wheel order and sides: up +Y, forward +Z, left +X. (The axles moved along it by
    // `offset`, D-112; 0 for every vehicle before it.)
    let (x, z) = (w.track / 2.0, w.wheelbase / 2.0);
    let (zf, zr) = (z + w.offset, -z + w.offset);
    let rx = w.rear_track.unwrap_or(w.track) / 2.0;
    let duals = !bike && w.dual > 0.0;
    // (a three-wheeler, D-109: one front wheel in the middle, wheel 0; its rear pair 1 and 2)
    let single = file.single_front();
    let tag = file.no_front();
    let spring = SpringSettings::FrequencyAndDamping {
        frequency: w.frequency,
        damping: w.damping,
    };
    let front_spring = SpringSettings::FrequencyAndDamping {
        frequency: w.front_frequency.unwrap_or(w.frequency),
        damping: w.damping,
    };
    // (a front wheel of its own size hangs as much lower as it is smaller, D-142)
    let (front_radius, front_width) = (
        w.front_radius.unwrap_or(w.radius),
        w.front_width.unwrap_or(w.width),
    );
    let wheel = |x: f32, z: f32, front: bool| {
        let (radius, width, attach) = if front {
            (
                front_radius,
                front_width,
                w.attach - (w.radius - front_radius),
            )
        } else {
            (w.radius, w.width, w.attach)
        };
        let settings = WheelSettings::new(oxijolt::Vec3::new(x, attach, z));
        // (the middle of its tread at mid travel, D-168's additions)
        let tread = w.tread_middle.then(|| {
            oxijolt::Vec3::new(
                x,
                attach - (w.suspension[0] + w.suspension[1]) / 2.0 - radius,
                z,
            )
        });
        settings
            .suspension_force_point(tread)
            .radius(radius)
            .width(width)
            .inertia(w.inertia)
            .suspension_min_length(w.suspension[0])
            .suspension_max_length(w.suspension[1])
            .suspension_spring(if front { front_spring } else { spring })
            // (a single axle at the back steers by its own `steer` if it has one, D-155: the
            // limo's tag axle)
            .max_steer_angle(if front || tag {
                w.steer.to_radians()
            } else {
                0.0
            })
            .max_brake_torque(if front {
                w.brake
            } else {
                w.brake * w.rear_brake
            })
            .longitudinal_friction(
                WheelSettings::DEFAULT_LONGITUDINAL_FRICTION
                    .iter()
                    .map(|&(s, f)| (s * w.peak_along.unwrap_or(0.06) / 0.06, f * w.grip_along))
                    .collect(),
            )
            .lateral_friction(
                WheelSettings::DEFAULT_LATERAL_FRICTION
                    .iter()
                    .map(|&(a, f)| (a, w.grip * if front { f } else { f * w.rear_grip }))
                    .collect(),
            )
            .max_hand_brake_torque(if front { 0.0 } else { w.hand_brake })
    };
    let wheels = if bike {
        // The fork raked back: the front wheel's suspension slides down and forward along
        // it, and it steers about it.
        let rake = w.rake.to_radians();
        let (s, c) = rake.sin_cos();
        vec![
            wheel(0.0, z, true)
                .suspension_direction(oxijolt::Vec3::new(0.0, -c, s))
                .steering_axis(oxijolt::Vec3::new(0.0, c, -s)),
            wheel(0.0, -z, false),
        ]
    } else if single {
        vec![
            wheel(0.0, zf, true),
            wheel(rx, zr, false),
            wheel(-rx, zr, false),
        ]
    } else if file.no_front() {
        // (a single axle at the back, D-155: wheels 0 and 1)
        vec![wheel(rx, zr, false), wheel(-rx, zr, false)]
    } else {
        let mut four = vec![
            wheel(x, zf, true),
            wheel(-x, zf, true),
            wheel(rx, zr, false),
            wheel(-rx, zr, false),
        ];
        // (a dually's outer rear wheels, D-53: 4 on the left, 5 on the right)
        if duals {
            four.push(wheel(rx + w.dual, zr, false));
            four.push(wheel(-rx - w.dual, zr, false));
        }
        // (a tandem's, D-112: the second rear axle's inner pair, then its outer)
        if w.tandem > 0.0 {
            let zt = zr - w.tandem;
            four.push(wheel(rx, zt, false));
            four.push(wheel(-rx, zt, false));
            if duals {
                four.push(wheel(rx + w.dual, zt, false));
                four.push(wheel(-rx - w.dual, zt, false));
            }
        }
        // (a trailer's front duals, D-112: as its front pair, outside it)
        if duals && w.front_dual {
            four.push(wheel(x + w.dual, zf, true));
            four.push(wheel(-x - w.dual, zf, true));
        }
        four
    };
    let axle = |l: u32, r: u32, share: f32| {
        let d = VehicleDifferentialSettings::new(Some(l), Some(r))
            .differential_ratio(file.gearbox.final_ratio)
            .engine_torque_ratio(share);
        match file.gearbox.limited_slip {
            Some(x) if x > 1.0 => d.limited_slip_ratio(x),
            Some(_) => d.limited_slip_ratio(f32::MAX),
            None => d,
        }
    };
    // (a tandem's second rear axle shares the rear's half, D-112)
    let tandem = !bike && w.tandem > 0.0;
    let rear_axles: Vec<(u32, u32)> = {
        let mut a = vec![(2, 3)];
        if duals {
            a.push((4, 5));
        }
        if tandem {
            let n = a.len() as u32 * 2;
            for k in 0..a.len() as u32 {
                a.push((2 + n + 2 * k, 3 + n + 2 * k));
            }
        }
        a
    };
    let differentials = match w.drive.as_str() {
        _ if bike => vec![
            VehicleDifferentialSettings::new(None, Some(1))
                .differential_ratio(file.gearbox.final_ratio),
        ],
        // (a trailer, D-112: Jolt's wheeled vehicle needs a differential, so its rear pair has
        // one, but nothing ever puts its gearbox in gear: its wheels roll free)
        "none" if file.no_front() => vec![axle(0, 1, 1.0)],
        "none" => vec![axle(2, 3, 1.0)],
        "rear" if tandem => {
            let share = 1.0 / rear_axles.len() as f32;
            rear_axles.iter().map(|&(l, r)| axle(l, r, share)).collect()
        }
        _ if tandem => {
            let share = 0.5 / rear_axles.len() as f32;
            std::iter::once(axle(0, 1, 0.5))
                .chain(rear_axles.iter().map(|&(l, r)| axle(l, r, share)))
                .collect()
        }
        // (a three-wheeler's one front wheel takes a differential to itself, as a bike's rear)
        "front" if single => vec![
            VehicleDifferentialSettings::new(None, Some(0))
                .differential_ratio(file.gearbox.final_ratio),
        ],
        "rear" if single => vec![axle(1, 2, 1.0)],
        _ if single => vec![
            VehicleDifferentialSettings::new(None, Some(0))
                .differential_ratio(file.gearbox.final_ratio)
                .engine_torque_ratio(0.5),
            axle(1, 2, 0.5),
        ],
        "front" => vec![axle(0, 1, 1.0)],
        // (a dually's rear axle drives its inner and its outer pair alike, D-53)
        "rear" if duals => vec![axle(2, 3, 0.5), axle(4, 5, 0.5)],
        "rear" => vec![axle(2, 3, 1.0)],
        _ if duals => vec![axle(0, 1, 0.5), axle(2, 3, 0.25), axle(4, 5, 0.25)],
        _ => vec![axle(0, 1, 0.5), axle(2, 3, 0.5)],
    };
    let engine = {
        let e = &file.engine;
        let engine = VehicleEngineSettings::default()
            .max_torque(e.torque)
            .min_rpm(e.rpm[0])
            .max_rpm(e.rpm[1] * if e.electric { 1.0 } else { e.over_rev.max(1.0) })
            .inertia(e.inertia);
        if e.electric {
            engine.normalized_torque(electric_curve(e.torque, e.power, e.rpm[1]))
        } else if e.over_rev > 1.0 || !e.curve.is_empty() {
            // Jolt reads its torque curve over its top rpm: the file's curve (or Jolt's own)
            // squeezed under the redline, so the engine pulls as it did below it, and flat past
            // it (where the limiter has the throttle shut)
            let base: Vec<(f32, f32)> = if e.curve.is_empty() {
                VehicleEngineSettings::DEFAULT_NORMALIZED_TORQUE.to_vec()
            } else {
                e.curve.iter().map(|&[x, y]| (x, y)).collect()
            };
            let s = 1.0 / e.over_rev.max(1.0);
            let last = base.last().map_or(0.8, |p| p.1);
            let curve = base
                .iter()
                .map(|&(x, y)| (x * s, y))
                .chain((s < 1.0).then_some((1.0, last)))
                .collect();
            engine.normalized_torque(curve)
        } else {
            engine
        }
    };
    let transmission = {
        let t = VehicleTransmissionSettings::default()
            .gear_ratios(file.gearbox.ratios.clone())
            .reverse_gear_ratios(file.gearbox.reverse.clone())
            .shift_up_rpm(file.engine.shift[0])
            .shift_down_rpm(file.engine.shift[1])
            .clutch_strength(if file.engine.electric {
                ELECTRIC_CLUTCH
            } else {
                file.gearbox.clutch
            });
        t
    };
    let mut settings = WheeledVehicleSettings::new(
        wheels,
        differentials,
        // A bike's tyres are round across, as a real one's are: Jolt's cylinder with its
        // edge rounded by half the width. A square edge would be a stand of its own, holding
        // the bike up at small leans with nobody on it.
        // (the monster truck's stand on other vehicles' panels too, D-132: its casts meet every
        // panel, its own among them, which its file keeps out of its sweeps, and never flesh)
        VehicleCollisionTester::CastCylinder {
            object_layer: if w.over_panels { OVER_CAST } else { WHEEL_CAST },
            convex_radius_fraction: if bike { 1.0 } else { 0.1 },
        },
    )
    .engine(engine.clone())
    .transmission(transmission.clone());
    if w.anti_roll > 0.0 && single {
        // (a three-wheeler's one bar, across its rear pair)
        settings =
            settings.anti_roll_bars(vec![VehicleAntiRollBar::new(1, 2).stiffness(w.anti_roll)]);
    } else if w.anti_roll > 0.0 && file.no_front() {
        // (a single axle's one bar, D-155)
        settings =
            settings.anti_roll_bars(vec![VehicleAntiRollBar::new(0, 1).stiffness(w.anti_roll)]);
    } else if (w.anti_roll > 0.0 || w.front_anti_roll.is_some_and(|a| a > 0.0)) && !bike {
        // (the front axle's bar its own stiffness if given; a bar of none left out, so a front
        // bar alone is the only bar, D-168's and D-111's 2026-11-15 additions)
        let mut bars = vec![
            VehicleAntiRollBar::new(0, 1).stiffness(w.front_anti_roll.unwrap_or(w.anti_roll)),
            VehicleAntiRollBar::new(2, 3).stiffness(w.anti_roll),
        ];
        if duals {
            bars.push(VehicleAntiRollBar::new(4, 5).stiffness(w.anti_roll));
        }
        // (a tandem's axles and a trailer's front duals, each a bar of its own, D-112)
        for &(l, r) in rear_axles.iter().skip(if duals { 2 } else { 1 }) {
            bars.push(VehicleAntiRollBar::new(l, r).stiffness(w.anti_roll));
        }
        if duals && w.front_dual {
            let n = file.wheel_count() as u32;
            bars.push(VehicleAntiRollBar::new(n - 2, n - 1).stiffness(w.anti_roll));
        }
        let stiff: Vec<f32> = std::iter::once(w.front_anti_roll.unwrap_or(w.anti_roll))
            .chain(std::iter::repeat(w.anti_roll))
            .take(bars.len())
            .collect();
        let bars: Vec<VehicleAntiRollBar> = bars
            .into_iter()
            .zip(stiff)
            .filter(|(_, k)| *k > 0.0)
            .map(|(b, _)| b)
            .collect();
        settings = settings.anti_roll_bars(bars);
    }
    let vehicle = if let Some(t) = file.tracked() {
        // (two tracks over road wheels, D-142: the left at +X, Jolt's track 0, then the right)
        let track = |x: f32| {
            let wheels = t
                .along
                .iter()
                .map(|&z| {
                    TrackedWheelSettings::new(oxijolt::Vec3::new(x, w.attach, z))
                        .radius(w.radius)
                        .width(w.width)
                        .suspension_min_length(w.suspension[0])
                        .suspension_max_length(w.suspension[1])
                        .suspension_spring(spring)
                        .longitudinal_friction(t.friction[0])
                        .lateral_friction(t.friction[1])
                })
                .collect();
            VehicleTrackSettings::new(wheels, t.driven as u32)
                .inertia(t.inertia)
                .angular_damping(t.damping)
                .max_brake_torque(w.brake)
                .differential_ratio(file.gearbox.final_ratio)
        };
        let settings = TrackedVehicleSettings::new(
            track(x),
            track(-x),
            VehicleCollisionTester::CastCylinder {
                object_layer: WHEEL_CAST,
                convex_radius_fraction: 0.1,
            },
        )
        .engine(engine)
        .transmission(transmission);
        Ride::Tracked(world.create_tracked_vehicle(chassis, &settings)?)
    } else if bike {
        // No lean controller, no lean spring, no steering limit by lean, and (the settings'
        // default) no pitch and roll limit: Jolt adds nothing that holds it up.
        Ride::Bike(
            world.create_motorcycle(
                chassis,
                &MotorcycleSettings::new(settings)
                    .lean_controller(false)
                    .lean_steering_limit(false)
                    .lean_spring_constant(0.0)
                    .lean_spring_damping(0.0),
            )?,
        )
    } else {
        let id = world.create_wheeled_vehicle(chassis, &settings)?;
        // (a tyre callback of oxijolt's, one a vehicle: the muscle car's friction circle, D-110,
        // or the 18-wheeler's sliding tyres, D-112; `load` lets a file ask for one)
        if w.shared_grip {
            world
                .vehicle_mut(id)?
                .share_tire_grip(w.peak_along.unwrap_or(0.06));
        } else if w.sliding {
            world.vehicle_mut(id)?.set_sliding_tyres()?;
        }
        Ride::Car(id)
    };
    let mut panels = Vec::new();
    for p in &file.panels {
        if !rider
            && file
                .rider
                .as_ref()
                .is_some_and(|r| r.panels.contains(&p.id))
        {
            continue;
        }
        let half = Vec3::from(p.size) / 2.0;
        let pos = centre + rot * Vec3::from(p.at);
        let [tx, ty, tz] = p.tilt.map(f32::to_radians);
        let own = rot * Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
        // (a helicopter's rotor, D-134: on a layer of its own, which never meets flesh, and with
        // no damping of Jolt's, which at its 0.05 a second would take 2 rad/s² off its spin)
        let rotor = file.rotor.as_ref().is_some_and(|r| r.panel == p.id);
        let body = world.create_body(
            &Shape::new_box(half.into())?,
            &BodySettings::new_dynamic()
                .position(RVec3::new(pos.x, pos.y, pos.z))
                .rotation(own.into())
                .mass(p.mass)
                .friction(p.friction)
                .restitution(file.chassis.restitution.unwrap_or(0.0))
                .linear_damping(if rotor {
                    0.0
                } else {
                    file.chassis.drag.unwrap_or(0.05)
                })
                .angular_damping(if rotor { 0.0 } else { 0.05 })
                .object_layer(if rotor { BLADE } else { PANEL })
                .allow_sleeping(sleeps)
                .collision_group(collision.clone()),
        )?;
        let point = RVec3::new(pos.x, pos.y, pos.z);
        let base =
            p.on.as_ref()
                .and_then(|on| panels.iter().find(|q: &&PanelBody| &q.id == on))
                .map_or(chassis, |q| q.body);
        let fixed =
            || FixedConstraintSettings::new(point, (rot * Vec3::X).into(), (rot * Vec3::Y).into());
        // (a weld to a small panel far from this one's middle is refused for its lever arm, a
        // softcar lab roof on a pillar, D-202: then it holds at that panel's middle; every file's
        // welds are made as before)
        let base_point = world.body(base).map(|b| b.position()).unwrap_or(point);
        let weld_to = |world: &mut PhysicsWorld| {
            world.create_constraint(base, body, &fixed()).or_else(|_| {
                world.create_constraint(
                    base,
                    body,
                    &FixedConstraintSettings::new(
                        base_point,
                        (rot * Vec3::X).into(),
                        (rot * Vec3::Y).into(),
                    ),
                )
            })
        };
        let latched = p.hinge.as_ref().is_some_and(|h| h.latch.is_some());
        let mut powered = None;
        let mut slide = None;
        let weld = match (&p.hinge, p.crush) {
            // a bend: welded until it bends (see `BendHold`)
            _ if p.bend.is_some() => Mount::Weld(weld_to(world)?),
            // a powered slide (D-143's second addition) through its centre
            _ if p.slide.is_some() => {
                let sl = p.slide.as_ref().expect("a slide");
                let axis = rot * Vec3::from(sl.axis).normalize();
                let at = sl.at.map_or(pos, |a| centre + rot * Vec3::from(a));
                let id = world.create_constraint(
                    base,
                    body,
                    &SliderConstraintSettings::new(
                        RVec3::new(at.x, at.y, at.z),
                        axis.into(),
                        axis.any_orthonormal_vector().into(),
                    )
                    .limits(sl.limits[0], sl.limits[1]),
                )?;
                let mut ps = crate::powered::PoweredSlide::new(id, sl.motor);
                // (a sprung bumper takes a knock and creeps back out, D-202's addition)
                if p.crush.is_some() {
                    ps.creep = Some(BUMPER_CREEP);
                    ps.stroke = sl.limits[0].abs().max(sl.limits[1].abs());
                }
                slide = Some(ps);
                Mount::Slide(id)
            }
            (Some(_), _) if latched => {
                Mount::Weld(world.create_constraint(base, body, &fixed())?)
            }
            (Some(h), _) => {
                let at = centre + rot * Vec3::from(h.at);
                let axis = rot * Vec3::from(h.axis).normalize();
                // (a whole turn either way is no limit at all, Jolt's ±π exactly: a rotor, D-134)
                let limits = if h.limits[1] - h.limits[0] >= 360.0 {
                    [-std::f32::consts::PI, std::f32::consts::PI]
                } else {
                    [h.limits[0].to_radians(), h.limits[1].to_radians()]
                };
                let id = world.create_constraint(
                    base,
                    body,
                    &HingeConstraintSettings::new(
                        RVec3::new(at.x, at.y, at.z),
                        axis.into(),
                        axis.any_orthonormal_vector().into(),
                    )
                    .limits(limits[0], limits[1])
                    .max_friction_torque(h.bends)
                    .solver_steps(
                        h.motor.and_then(|m| m.steps).map_or(0, |s| s[0]),
                        h.motor.and_then(|m| m.steps).map_or(0, |s| s[1]),
                    ),
                )?;
                spring_open(world, id, limits, h.opens);
                if let Some(m) = h.motor {
                    powered = Some(crate::powered::PoweredHinge::new(id, m));
                }
                // (a rotor's motor is its engine, made from its `[rotor]` and free until the
                // engine turns it, D-134)
                if let (true, Some(r)) = (rotor, file.rotor.as_ref()) {
                    let mut m = crate::powered::PoweredHinge::new(id, r.motor());
                    m.free();
                    powered = Some(m);
                }
                Mount::Hinge(id)
            }
            (None, None) => Mount::Weld(weld_to(world)?),
            // A nose gives backwards, a tail forwards (toward the middle either way): welded
            // until a crash pushes it past its rating, then sliding (see `crush_limits`).
            (None, Some(_)) => Mount::Weld(world.create_constraint(base, body, &fixed())?),
        };
        let latch = match &p.hinge {
            Some(
                h @ Hinge {
                    latch: Some(rating),
                    ..
                },
            ) => {
                // the far edge: twice the panel's centre's distance from the hinge's line
                let axis = Vec3::from(h.axis).normalize();
                let off = Vec3::from(p.at) - Vec3::from(h.at);
                let reach = (2.0 * (off - axis * off.dot(axis)).length()).max(0.1);
                let (bp, br) = world
                    .body(base)
                    .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))?;
                let at = centre + rot * Vec3::from(h.at);
                Some(Latched {
                    breaks: *rating,
                    reach,
                    recent: std::collections::VecDeque::new(),
                    base,
                    at: br.inverse() * (at - bp),
                    axis: br.inverse() * (rot * axis),
                    limits: [h.limits[0].to_radians(), h.limits[1].to_radians()],
                    bends: h.bends,
                    opens: h.opens,
                    jammed: false,
                })
            }
            _ => None,
        };
        let pin = match &p.pin {
            Some(pin) => {
                let to = panels
                    .iter()
                    .find(|q: &&PanelBody| q.id == pin.to)
                    .map_or(chassis, |q| q.body);
                let at = centre + rot * Vec3::from(pin.at);
                Some(Hold {
                    joint: world.create_constraint(
                        to,
                        body,
                        &PointConstraintSettings::new(RVec3::new(at.x, at.y, at.z)),
                    )?,
                    to,
                    breaks: pin.breaks,
                    recent: std::collections::VecDeque::new(),
                })
            }
            None => None,
        };
        rec.rigid(body, Kind::Box, half.into(), colour(&p.colour));
        // (the length's way, X its normal, for every file's crush piece; a lab's own way else)
        let crush_way = p
            .crush_way
            .map_or(Vec3::Z, |w| Vec3::from(w).normalize_or(Vec3::Z));
        let crush_normal = if p.crush_way.is_some() {
            crush_way.any_orthonormal_vector()
        } else {
            Vec3::X
        };
        let mut joints = Vec::new();
        for j in &p.joints {
            let to = match j.to.as_str() {
                "chassis" => chassis,
                id => match panels.iter().find(|q: &&PanelBody| q.id == id) {
                    Some(q) => q.body,
                    None => continue,
                },
            };
            let at = centre + rot * Vec3::from(j.at);
            let (tp, tr) = {
                let b = world.body(to)?;
                (Vec3::from(b.position()), Quat::from(b.rotation()))
            };
            let weld = world.create_constraint(
                to,
                body,
                &FixedConstraintSettings::new(
                    RVec3::new(at.x, at.y, at.z),
                    (rot * Vec3::X).into(),
                    (rot * Vec3::Y).into(),
                ),
            )?;
            joints.push(JointHold {
                to,
                hold: BendHold {
                    at: tr.inverse() * (at - tp),
                    along: tr.inverse() * (rot * Vec3::Z),
                    up: tr.inverse() * (rot * Vec3::Y),
                    limits: j.limits.map(|d| d.to_radians().max(1e-3)),
                    bends: j.bends,
                    steps: (0, 0),
                    still: 0,
                },
                rest: tr.inverse() * own,
                weld: Some(weld),
                bend: None,
                breaks: j.breaks,
                recent: std::collections::VecDeque::new(),
                gives: 0,
            });
        }
        panels.push(PanelBody {
            id: p.id.clone(),
            body,
            at: Vec3::from(p.at),
            recent: std::collections::VecDeque::new(),
            window: ((file.weld_window / DT).round() as usize).max(1),
            weld: Some(weld),
            breaks: p.breaks,
            // (a seam's twist its share of its breaks, D-187)
            twist: match p.twist_arm {
                Some(arm) => p.breaks * arm,
                None => p.twist.unwrap_or(p.breaks / 3.0),
            },
            soak: p.soak.clamp(0.0, 1.0),
            base,
            rest: world
                .body(base)
                .map(|b| Quat::from(b.rotation()).inverse() * own)
                .unwrap_or(Quat::IDENTITY),
            latch,
            shut: None,
            powered,
            slide,
            pin,
            crush_limits: match p.crush {
                Some([travel, _]) if p.crush_way.is_some() => (0.0, travel),
                Some([travel, _]) if p.at[2] >= 0.0 => (-travel, 0.0),
                Some([travel, _]) => (0.0, travel),
                None => (0.0, 0.0),
            },
            crush_axis: world
                .body(base)
                .map(|b| Quat::from(b.rotation()).inverse() * (rot * crush_way))
                .unwrap_or(crush_way),
            crush_normal: world
                .body(base)
                .map(|b| Quat::from(b.rotation()).inverse() * (rot * crush_normal))
                .unwrap_or(Vec3::X),
            joints,
            bears: None,
            bears_both: false,
            carried: None,
            crush_force: p.crush.map_or(0.0, |c| c[1]),
            crush_base: 0.0,
            crush_still: 0,
            crush_fast: false,
            crush_held: p.crush_held,
            bend_hold: p.bend.as_ref().and_then(|b| {
                let br = Quat::from(world.body(base).ok()?.rotation());
                let bp = Vec3::from(world.body(base).ok()?.position());
                let at = centre + rot * Vec3::from(b.at);
                Some(BendHold {
                    at: br.inverse() * (at - bp),
                    along: br.inverse() * (rot * Vec3::Z),
                    up: br.inverse() * (rot * Vec3::Y),
                    limits: b.limits.map(|d| d.to_radians().max(1e-3)),
                    bends: b.bends,
                    steps: b.steps.map_or((0, 0), |[v, q]| (v, q)),
                    still: 0,
                })
            }),
            half,
            air: p.air,
            plate: plate_of(half),
            rise: 0.0,
            built: if p.sprung.is_some() || p.pin.as_ref().is_some_and(|q| q.sprung.is_some()) {
                let tilt = Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
                corners(half)
                    .iter()
                    .map(|&c| Vec3::from(p.at) + tilt * c)
                    .collect()
            } else {
                Vec::new()
            },
            rise_still: 0,
            sprung: p.sprung,
            pin_sprung: p.pin.as_ref().and_then(|q| q.sprung),
            air_now: Vec3::ZERO,
            pulls: std::collections::VecDeque::new(),
            pin_pulls: std::collections::VecDeque::new(),
        });
    }
    let wheel_handles = (0..file.wheel_count())
        .map(|i| {
            let (r, width) = file.wheel_size(i);
            rec.posed(Kind::Cylinder, [width / 2.0, r, 0.0], 6)
        })
        .collect();
    let rider = rider_spec.map(|r| Rider {
        wish: 0.0,
        max_lean: r.max_lean.to_radians(),
        seat: panels
            .iter()
            .position(|p: &PanelBody| p.id == r.panels[0])
            .unwrap_or(usize::MAX),
        bars: 0.0,
        trim: 0.0,
        wheelbase: w.wheelbase,
        max_steer: w.steer.to_radians(),
    });
    let mass = file.chassis.mass
        + panels
            .iter()
            .map(|q: &PanelBody| q.mass_of(world))
            .sum::<f32>();
    Ok(Built {
        mass,
        chassis,
        vehicle,
        rider,
        panels,
        wheels: wheel_handles,
        input: DriverInput::default(),
        cruise: None,
        limiter: (file.engine.over_rev > 1.0 && !file.engine.electric)
            .then_some(file.engine.rpm[1]),
        start: centre,
        start_rot: rot,
        sheets: file
            .sheets
            .iter()
            .map(|spec| SheetBody {
                spec: spec.clone(),
                sheet: None,
                made: false,
                built: Vec::new(),
                rise: 0.0,
                before: None,
                recent: std::collections::VecDeque::new(),
                window: ((file.weld_window / DT).round() as usize).max(1),
                air_now: Vec3::ZERO,
                pulls: std::collections::VecDeque::new(),
            })
            .collect(),
        collision,
        age: 0,
        still: 0,
        hanging: (Vec::new(), Vec::new()),
        heli: None,
        rams: file.hydraulics.as_ref().map_or(Vec::new(), |h| {
            (0..file.wheel_count())
                .map(|i| crate::powered::Ram::new(h, i < 2))
                .collect()
        }),
        ram_base: file.wheels.suspension,
        tyres: vec![TyreState::Whole; file.wheel_count()],
        tyres_built: vec![None; file.wheel_count()],
    })
    .map(|mut b| {
        // (a helicopter's flight, D-134)
        if file.kind == "heli" {
            b.heli = crate::heli::Heli::new(file, &b);
        }
        b
    })
}

impl Built {
    /// Its hinges with motors (D-133), each tick before the step: each motor asked for the speed
    /// its angle still to go calls for (`powered::PoweredHinge::tend`); one torn off, nothing.
    pub fn tend_motors(&mut self, world: &mut PhysicsWorld) {
        for p in self.panels.iter_mut() {
            let mut asked = false;
            if let (Some(m), Some(Mount::Hinge(_))) = (p.powered.as_mut(), p.weld) {
                asked |= m.tend(world);
            }
            if let (Some(m), Some(Mount::Slide(_))) = (p.slide.as_mut(), p.weld) {
                asked |= m.tend(world);
            }
            // (a motor asked for something new wakes what it turns, D-168: Jolt does not wake a
            // body to its joint's motor)
            if asked {
                for b in [p.body, p.base] {
                    // (only one asleep: waking an awake one starts its wait for sleep again, and
                    // a door's motor holding it shut asks a little differently every few ticks)
                    if world.body(b).is_ok_and(|b| b.is_sleeping())
                        && let Ok(mut b) = world.body_mut(b)
                    {
                        b.activate();
                    }
                }
            }
        }
        self.tend_rams(world);
    }

    /// Wheel `i`'s tyre made `state` (D-165): its radius, its grip along and across and its
    /// rolling resistance (Jolt's wheel settings, read every step) as built for `Whole`, else a
    /// flat's (`FLAT_RADIUS`, `FLAT_GRIP`, `FLAT_ALONG`, `FLAT_ROLLING`), a bare rim's (`RIM_*`)
    /// or, the wheel knocked off, its hub's (`HUB_*`, D-200). A smaller radius lowers that corner
    /// by as much: the wheel's cast reaches its longest suspension plus its radius. `file` is the
    /// vehicle's, for the weight on each wheel.
    /// False for a tracked vehicle's (no tyres) or no such wheel.
    pub fn set_tyre(
        &mut self,
        world: &mut PhysicsWorld,
        file: &VehicleFile,
        i: usize,
        state: TyreState,
    ) -> bool {
        if i >= self.tyres.len() || matches!(self.vehicle, Ride::Tracked(_)) {
            return false;
        }
        macro_rules! with {
            (|$v:ident| $body:expr) => {
                match self.vehicle {
                    Ride::Car(id) => world.vehicle_mut(id).ok().map(|mut $v| $body),
                    Ride::Bike(id) => world.vehicle_mut(id).ok().map(|mut $v| $body),
                    Ride::Tracked(_) => None,
                }
            };
        }
        if self.tyres_built[i].is_none() {
            self.tyres_built[i] = self.tyre_now(world, i);
        }
        let Some(built) = self.tyres_built[i].clone() else {
            return false;
        };
        let tyre = match state {
            TyreState::Whole => built,
            TyreState::Flat | TyreState::Rim | TyreState::Off => {
                let (radius, across, along, rolling) = match state {
                    TyreState::Rim => (RIM_RADIUS, RIM_GRIP, RIM_GRIP, RIM_ROLLING),
                    TyreState::Off => (HUB_RADIUS, HUB_GRIP, HUB_GRIP, HUB_ROLLING),
                    _ => (FLAT_RADIUS, FLAT_GRIP, FLAT_ALONG, FLAT_ROLLING),
                };
                let r = built.radius * radius;
                // (the drag Jolt's damping gives is the wheel's inertia times its spin times the
                // damping over its radius: at `FLAT_AT` m/s, `rolling` of the weight on it)
                let mass = file.chassis.mass + file.panels.iter().map(|p| p.mass).sum::<f32>();
                let load = mass * 9.81 / self.tyres.len().max(1) as f32;
                let damping = rolling * load * r * r / (file.wheels.inertia.max(0.05) * FLAT_AT);
                oxijolt::Tyre {
                    radius: r,
                    along: built.along.iter().map(|&(x, f)| (x, f * along)).collect(),
                    across: built.across.iter().map(|&(x, f)| (x, f * across)).collect(),
                    angular_damping: built.angular_damping + damping,
                }
            }
        };
        let done = with!(|v| v.set_tyre(i as u32, &tyre).is_ok()).unwrap_or(false);
        if done {
            self.tyres[i] = state;
            // (a sleeping car's corner sinks onto its flat, or rises on a mended tyre, D-168)
            if let Ok(mut b) = world.body_mut(self.chassis) {
                b.activate();
            }
        }
        done
    }

    /// The tyre wheel `i` stands on now, as Jolt has it (D-165), for a test or a measure.
    pub fn tyre_now(&self, world: &mut PhysicsWorld, i: usize) -> Option<oxijolt::Tyre> {
        match self.vehicle {
            Ride::Car(id) => world.vehicle_mut(id).ok()?.tyre(i as u32),
            Ride::Bike(id) => world.vehicle_mut(id).ok()?.tyre(i as u32),
            Ride::Tracked(_) => None,
        }
    }

    /// Its rams (D-141), each tick before the step: each pumped, held or dumped by its valve
    /// against its spring's push over the last step (`powered::Ram::tend`), and its wheel's longest
    /// suspension set to the file's plus how far out it is wherever that moved.
    pub fn tend_rams(&mut self, world: &mut PhysicsWorld) {
        let Ride::Car(id) = self.vehicle else {
            return;
        };
        if self.rams.is_empty() {
            return;
        }
        let Ok(loads) = world.vehicle(id).map(|v| {
            v.wheels()
                .iter()
                .map(|w| {
                    if w.contact.is_some() {
                        w.suspension_lambda.max(0.0) / lab::world::DT
                    } else {
                        0.0
                    }
                })
                .collect::<Vec<f32>>()
        }) else {
            return;
        };
        let [min, max] = self.ram_base;
        let Ok(mut v) = world.vehicle_mut(id) else {
            return;
        };
        let mut moved = false;
        for (i, ram) in self.rams.iter_mut().enumerate() {
            let load = loads.get(i).copied().unwrap_or(0.0);
            if ram.tend(load, lab::world::DT) {
                let _ = v.set_suspension_lengths(i as u32, min, max + ram.out);
                moved = true;
            }
        }
        // (a ram moved under a car asleep wakes it: Jolt steps no sleeping body)
        if moved && let Ok(mut b) = world.body_mut(self.chassis) {
            b.activate();
        }
    }

    /// Sets the valve of each ram whose wheel is in `wheels` (D-141).
    pub fn set_valves(&mut self, wheels: &[usize], valve: crate::powered::Valve) {
        for &i in wheels {
            if let Some(r) = self.rams.get_mut(i) {
                r.valve = valve;
            }
        }
    }

    /// Panel `id`'s powered hinge, while it hangs on it.
    pub fn powered(&mut self, id: &str) -> Option<&mut crate::powered::PoweredHinge> {
        self.panels
            .iter_mut()
            .find(|p| p.id == id && matches!(p.weld, Some(Mount::Hinge(_))))
            .and_then(|p| p.powered.as_mut())
    }

    /// Panel `id`'s powered slide (D-143's second addition), while it is on it.
    pub fn slide(&mut self, id: &str) -> Option<&mut crate::powered::PoweredSlide> {
        self.panels
            .iter_mut()
            .find(|p| p.id == id && matches!(p.weld, Some(Mount::Slide(_))))
            .and_then(|p| p.slide.as_mut())
    }

    /// Its sheets, each tick before the step: made once it has settled; each edge let go
    /// when the panel holding it has come off; held points moved with their bodies; every
    /// tenth tick, set in the shape it is bent to, or put back if it has come apart.
    pub fn tend_sheets(&mut self, world: &mut PhysicsWorld, dt: f32) {
        self.age = self.age.saturating_add(1);
        if self.sheets.is_empty() {
            return;
        }
        let calm = world.body(self.chassis).is_ok_and(|b| {
            Vec3::from(b.linear_velocity()).length() < 0.05
                && Vec3::from(b.angular_velocity()).length() < 0.05
        });
        self.still = if calm { self.still + 1 } else { 0 };
        let due = self.still >= SHEET_AFTER || self.age >= SHEET_LATEST;
        if due && self.sheets.iter().any(|s| s.sheet.is_none() && !s.made) {
            for s in self.sheets.iter_mut() {
                s.made = true;
            }
            let made: Vec<Option<crate::sheet::Sheet>> = self
                .sheets
                .iter()
                .map(|s| self.make_sheet(world, &s.spec))
                .collect();
            let frame = world
                .body(self.chassis)
                .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())));
            for (s, m) in self.sheets.iter_mut().zip(made) {
                if let (Some(sh), Ok((cp, cr))) = (&m, frame) {
                    s.built = sh
                        .points(world)
                        .iter()
                        .map(|&q| cr.inverse() * (q - cp))
                        .collect();
                }
                s.sheet = m;
            }
        }
        let gone: Vec<BodyId> = self
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .map(|p| p.body)
            .collect();
        let tick = self.age;
        let frame = world
            .body(self.chassis)
            .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
            .ok();
        for s in self.sheets.iter_mut() {
            let Some(sheet) = s.sheet.as_mut() else {
                continue;
            };
            for &b in &gone {
                sheet.release(world, b);
            }
            sheet.follow(world, dt);
            if tick % 10 == 0 && !sheet.held.is_empty() {
                let (off, _) = sheet.strain(world);
                if !off.is_finite() || off > SHEET_LOST {
                    sheet.reset(world);
                } else if sheet.settle(world, SHEET_YIELD, SHEET_STILL) {
                    // set in a new shape: how far that stands above the shape it was made in
                    if let Some((cp, cr)) = frame {
                        let pts = sheet.points(world);
                        if pts.len() == s.built.len() {
                            let up = pts
                                .iter()
                                .zip(&s.built)
                                .map(|(&q, b)| (cr.inverse() * (q - cp)).y - b.y)
                                .fold(0.0, f32::max);
                            s.rise = s.rise.max(up);
                        }
                    }
                }
            }
            s.air_now = if s.spec.air > 0.0 {
                blow_sheet(world, sheet, s.spec.air, dt)
            } else {
                Vec3::ZERO
            };
            s.before = free_momentum(world, sheet);
        }
    }

    /// The air on the panels that feel it (D-45), before a step: each one's broadest face a
    /// plate in the wind of its own motion through still air, pushed square to itself at a
    /// quarter of its chord ahead of its middle as far as the wind runs along it (so a plate
    /// let go tumbles, as a flat thing thrown does), by the wind there.
    pub fn blow(&mut self, world: &mut PhysicsWorld) {
        for p in self.panels.iter_mut().filter(|p| p.air > 0.0) {
            p.air_now = Vec3::ZERO;
            let Ok(b) = world.body(p.body) else {
                continue;
            };
            let (pos, rot) = (Vec3::from(b.position()), Quat::from(b.rotation()));
            let (v, w) = (
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            );
            let speed = v.length();
            if speed < 0.5 {
                continue;
            }
            let (n, ways, halves) = p.plate;
            let n = rot * n;
            let along = -v - n * n.dot(-v);
            let lead = if along.length() > 1e-3 * speed {
                let e = -along.normalize();
                let chord = 2.0
                    * (e.dot(rot * ways[0]).abs() * halves[0]
                        + e.dot(rot * ways[1]).abs() * halves[1]);
                e * 0.25 * chord * (along.length() / speed)
            } else {
                Vec3::ZERO
            };
            let f = plate_force(n, 4.0 * halves[0] * halves[1], v + w.cross(lead), p.air);
            let at = pos + lead;
            if let Ok(mut b) = world.body_mut(p.body) {
                if b.add_force_at_point(f.into(), RVec3::new(at.x, at.y, at.z))
                    .is_ok()
                {
                    p.air_now = f;
                }
            }
        }
    }

    fn make_sheet(
        &self,
        world: &mut PhysicsWorld,
        spec: &SheetSpec,
    ) -> Option<crate::sheet::Sheet> {
        let (cp, cr) = {
            let b = world.body(self.chassis).ok()?;
            (Vec3::from(b.position()), Quat::from(b.rotation()))
        };
        let [nu, nv] = spec.points;
        if nu < 2 || nv < 2 {
            return None;
        }
        let mut pts = Vec::with_capacity(nu * nv);
        for j in 0..nv {
            for i in 0..nu {
                let (u, v) = (i as f32 / (nu - 1) as f32, j as f32 / (nv - 1) as f32);
                let crown = spec.crown[0] * (1.0 - (2.0 * u - 1.0).powi(2))
                    + spec.crown[1] * (1.0 - (2.0 * v - 1.0).powi(2));
                let local = Vec3::new(
                    spec.x[0] + (spec.x[1] - spec.x[0]) * u,
                    spec.y + crown,
                    spec.z[0] + (spec.z[1] - spec.z[0]) * v,
                );
                pts.push(cp + cr * local);
            }
        }
        let body_of = |name: &Option<String>| -> Option<BodyId> {
            match name.as_deref()? {
                "chassis" => Some(self.chassis),
                id => self
                    .panels
                    .iter()
                    .find(|p| p.id == id && p.weld.is_some())
                    .map(|p| p.body),
            }
        };
        let mut holds = Vec::new();
        if let Some(b) = body_of(&spec.back) {
            holds.extend((0..nu).map(|i| (i as u32, b)));
        }
        if let Some(b) = body_of(&spec.front) {
            holds.extend((0..nu).map(|i| (((nv - 1) * nu + i) as u32, b)));
        }
        crate::sheet::Sheet::new(
            world,
            &pts,
            nu,
            nv,
            &holds,
            spec.mass,
            crate::sheet::Stiffness {
                edge: 1e-7,
                shear: 1e-7,
                bend: spec.bend,
                rib: spec.rib.unwrap_or(f32::INFINITY),
            },
            Some(self.collision.clone()),
            PANEL,
        )
        .ok()
    }

    /// Which of its panels are still held to it: joined to the chassis through mounts and
    /// pins, either way along each (a bonnet half whose hinge tore, still hinged to the other
    /// half and that pinned to the grille, is on; both halves loose together are off).
    pub fn on_car(&self) -> Vec<bool> {
        let held = self.reach(None);
        self.panels.iter().map(|p| held.contains(&p.body)).collect()
    }

    /// Its panels' links to what holds them: (panel, a pin rather than its mount, the two
    /// bodies).
    fn links(&self) -> Vec<(usize, bool, BodyId, BodyId)> {
        self.panels
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                let mount = p.weld.map(|_| (i, false, p.body, p.base));
                let pin = p.pin.as_ref().map(|h| (i, true, p.body, h.to));
                mount.into_iter().chain(pin)
            })
            .collect()
    }

    /// The bodies joined to the chassis through its panels' links, either way along each,
    /// leaving out the link `skip` (a panel and whether its pin).
    fn reach(&self, skip: Option<(usize, bool)>) -> Vec<BodyId> {
        let links: Vec<(BodyId, BodyId)> = self
            .links()
            .into_iter()
            .filter(|&(i, pin, ..)| skip != Some((i, pin)))
            .map(|(.., a, b)| (a, b))
            .collect();
        let mut held = vec![self.chassis];
        loop {
            let more: Vec<BodyId> = links
                .iter()
                .filter_map(|&(a, b)| match (held.contains(&a), held.contains(&b)) {
                    (true, false) => Some(b),
                    (false, true) => Some(a),
                    _ => None,
                })
                .collect();
            if more.is_empty() {
                break;
            }
            held.extend(more);
        }
        held
    }

    /// The air on panel `i` and on the panels still on it, and on theirs (N, D-45).
    fn carried(&self, i: usize) -> Vec3 {
        let body = self.panels[i].body;
        self.panels[i].air_now
            + (i + 1..self.panels.len())
                .filter(|&j| self.panels[j].weld.is_some() && self.panels[j].base == body)
                .map(|j| self.carried(j))
                .sum::<Vec3>()
    }

    /// What hangs on each sprung hold (D-45): the panels that would come away if it let go,
    /// worked out again only when its panels' links have changed.
    fn hanging(&mut self) -> &[((usize, bool), Vec<usize>)] {
        let present: Vec<(usize, bool)> =
            self.links().iter().map(|&(i, pin, ..)| (i, pin)).collect();
        if present != self.hanging.0 {
            let on = self.reach(None);
            let sets = present
                .iter()
                .copied()
                .filter(|&(i, pin)| {
                    let p = &self.panels[i];
                    if pin {
                        p.pin_sprung.is_some()
                    } else {
                        p.sprung.is_some()
                    }
                })
                .map(|hold| {
                    let without = self.reach(Some(hold));
                    let off = (0..self.panels.len())
                        .filter(|&j| {
                            let b = self.panels[j].body;
                            on.contains(&b) && !without.contains(&b)
                        })
                        .collect();
                    (hold, off)
                })
                .collect();
            self.hanging = (present, sets);
        }
        &self.hanging.1
    }

    /// Takes its sheets out of the world.
    pub fn remove_sheets(&mut self, world: &mut PhysicsWorld) {
        for s in self.sheets.iter_mut() {
            if let Some(sheet) = s.sheet.take() {
                sheet.remove(world);
            }
        }
    }

    /// Lets every sheet go of its car (it blew up): they fall where they are.
    pub fn free_sheets(&mut self, world: &mut PhysicsWorld) {
        let holders: Vec<BodyId> = std::iter::once(self.chassis)
            .chain(self.panels.iter().map(|p| p.body))
            .collect();
        for s in self.sheets.iter_mut() {
            if let Some(sheet) = s.sheet.as_mut() {
                for &b in &holders {
                    sheet.release(world, b);
                }
            }
        }
    }

    /// The driver's controls from now on. A rider takes the steering as the lean it is asked
    /// for, and steers itself.
    pub fn set_input(&mut self, world: &mut PhysicsWorld, input: DriverInput) {
        // (other controls than it had wake it, D-168: a sleeping car whose hand brake is let off
        // on a slope rolls; Jolt does not wake a vehicle to its driver's input)
        if input != self.input && world.body(self.chassis).is_ok_and(|b| b.is_sleeping()) {
            if let Ok(mut b) = world.body_mut(self.chassis) {
                b.activate();
            }
        }
        self.input = input;
        let mut sent = input;
        if let Some(r) = &mut self.rider {
            r.wish = input.right;
            sent.right = r.bars;
        }
        self.send(world, sent);
    }

    fn send(&self, world: &mut PhysicsWorld, mut input: DriverInput) {
        // the limiter (D-47): the throttle eases shut over the last `LIMITER_BAND` of the
        // redline, as Jolt's own hold at its top rpm did before the engine could pass it
        // (not a tracked vehicle's: Jolt reads its engine's revs from its tracks' own speed, which
        // slips past the ground's and back each tick under a crawler's torque; the game governs
        // its engine by the ground's, D-142)
        if let (Some(red), false) = (self.limiter, matches!(self.vehicle, Ride::Tracked(_))) {
            let rpm = read!(world, self.vehicle, |v| v.engine_rpm()).unwrap_or(0.0);
            input.forward *= ((red - rpm) / (LIMITER_BAND * red)).clamp(0.0, 1.0);
        }
        let _ = match self.vehicle {
            Ride::Car(id) => world.vehicle_mut(id).map(|mut v| v.set_driver_input(input)),
            Ride::Bike(id) => world.vehicle_mut(id).map(|mut v| v.set_driver_input(input)),
            // (the steering is the tracks' speeds against each other, the hand brake both
            // tracks' brakes, D-142)
            Ride::Tracked(id) => world.vehicle_mut(id).map(|mut v| {
                let (left_ratio, right_ratio) = track_ratios(input.right);
                v.set_driver_input(TrackedDriverInput {
                    forward: input.forward.clamp(-1.0, 1.0),
                    left_ratio,
                    right_ratio,
                    brake: input.brake.max(input.hand_brake).clamp(0.0, 1.0),
                })
            }),
        };
    }

    /// Whether a rider is on and steering.
    pub fn ridden(&self) -> bool {
        self.rider
            .as_ref()
            .is_some_and(|r| self.panels.get(r.seat).is_some_and(|p| p.weld.is_some()))
    }

    /// The bike's lean, radians, positive to the right, and how fast it is leaning further.
    pub fn lean(&self, world: &PhysicsWorld) -> (f32, f32) {
        let Ok(b) = world.body(self.chassis) else {
            return (f32::NAN, f32::NAN);
        };
        let rot = Quat::from(b.rotation());
        // Jolt's frame: left is +X, so the bike's right side drops as it leans right.
        let right = rot * Vec3::NEG_X;
        let forward = rot * Vec3::Z;
        (
            (-right.y).clamp(-1.0, 1.0).asin(),
            Vec3::from(b.angular_velocity()).dot(forward),
        )
    }

    /// Before a step: the air on its panels (`blow`, D-45); the driver holds its speed, if
    /// it was given one, and a bike's rider steers. The speed by throttle in proportion to how far under it the vehicle is, and
    /// by brake once it is well over. The steering into the lean, as much as holds the bike up in a
    /// turn at that lean (the sideways pull of the turn, v²/R, against gravity's g·tan lean),
    /// plus more for leaning past the lean it wants and for falling further, and less for
    /// the reverse; a turn of radius R takes a steer of about the wheelbase over R. To lean
    /// in, it first steers out (counter-steering falls out of the same rule). A lean it keeps
    /// missing it makes up over a second or so, as a rider feels the bike out. Its hands
    /// move the bars in a few hundredths of a second, no faster.
    pub fn ride(&mut self, world: &mut PhysicsWorld) {
        // (the air on its panels, D-45: before every step, as this is)
        self.blow(world);
        // (the limiter reads the engine every step: what it was last given, again)
        if self.limiter.is_some() && self.rider.is_none() && self.cruise.is_none() {
            self.send(world, self.input);
        }
        if self.rider.is_some() && !self.ridden() {
            // Thrown off: its hands are off the bars and the throttle snaps shut.
            self.send(world, DriverInput::default());
            return;
        }
        let speed = world
            .body(self.chassis)
            .map(|b| Vec3::from(b.linear_velocity()).dot(Quat::from(b.rotation()) * Vec3::Z))
            .unwrap_or(0.0);
        if let Some(target) = self.cruise {
            let under = target - speed;
            self.input.forward = (0.25 * under).clamp(0.0, 1.0);
            self.input.brake = (0.15 * (-under - 0.5)).clamp(0.0, 1.0);
            if self.rider.is_none() {
                self.send(world, self.input);
            }
        }
        let (lean, rate) = self.lean(world);
        let Some(r) = &mut self.rider else { return };
        if !lean.is_finite() {
            return;
        }
        // its feet, stopped or at a walk (D-85): on the ground, pushing it back up
        let feet = feet_down(speed);
        if feet > 0.0 && lean.abs() < FEET_REACH {
            let push =
                (-(FEET_STIFF * lean + FEET_DAMP * rate) * feet).clamp(-FEET_MOST, FEET_MOST);
            if let Ok(mut b) = world.body_mut(self.chassis) {
                let along = Quat::from(b.rotation()) * Vec3::Z;
                let _ = b.add_torque((along * push).into());
            }
        }
        let want = r.wish * r.max_lean;
        r.trim = (r.trim + RIDER_TRIM * (lean - want) * DT)
            .clamp(-RIDER_TRIM_MOST, RIDER_TRIM_MOST)
            * (1.0 - feet);
        // (the lean rate's weight grows with speed to `RIDER_RATE` at `RIDER_RATE_AT` m/s: at
        // 110 km/h on the old half of it a bike held full over weaved and fell, D-27)
        let damp = RIDER_RATE * (0.5 + 0.5 * (speed.abs() / RIDER_RATE_AT).min(1.0));
        let pull = 9.81 * (lean.tan() + RIDER_LEAN * (lean - want) + damp * rate + r.trim);
        let v = speed.max(1.0);
        let steer = (pull * r.wheelbase / (v * v)).atan();
        // (with its feet down its hands steer as the keys ask, as at a walk)
        let target =
            (steer / r.max_steer).clamp(-1.0, 1.0) * (1.0 - feet) + r.wish.clamp(-1.0, 1.0) * feet;
        r.bars += (target - r.bars) * (DT / RIDER_HANDS).min(1.0);
        let mut input = self.input;
        input.right = r.bars;
        self.send(world, input);
    }

    /// Tears off every panel whose weld carried more than it is rated for in the last step;
    /// returns each torn panel's id and the force or torque that did it.
    /// The panels' plastic joints (softcar lab, D-202), each tick: one to a panel that has come
    /// off goes; welded, past its rating in torque it bends on its friction joint; bending and
    /// still, it is welded again where it is; past its `breaks` it tears.
    fn tend_joints(&mut self, world: &mut PhysicsWorld) {
        if self.panels.iter().all(|p| p.joints.is_empty()) {
            return;
        }
        let gone: Vec<BodyId> = self
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .map(|p| p.body)
            .collect();
        for p in self.panels.iter_mut() {
            if p.weld.is_none() {
                continue;
            }
            let window = p.window;
            let body = p.body;
            p.joints.retain_mut(|j| {
                let remove = |world: &mut PhysicsWorld, j: &mut JointHold| {
                    if let Some(w) = j.weld.take() {
                        let _ = world.remove_constraint(w);
                    }
                    if let Some(b) = j.bend.take() {
                        let _ = world.remove_constraint(b);
                    }
                };
                if gone.contains(&j.to) {
                    remove(world, j);
                    return false;
                }
                let now = if let Some(w) = j.weld {
                    world.constraint(w).map_or((0.0, 0.0), |c| {
                        (
                            glam::Vec3::from(c.total_lambda_position()).length() / DT,
                            glam::Vec3::from(c.total_lambda_rotation()).length() / DT,
                        )
                    })
                } else if let Some(b) = j.bend {
                    world.constraint(b).map_or((0.0, 0.0), |c| {
                        (
                            glam::Vec3::from(c.total_lambda_position()).length() / DT,
                            glam::Vec3::from(c.total_lambda_rotation()).length() / DT,
                        )
                    })
                } else {
                    return false;
                };
                j.recent.push_back(now);
                if j.recent.len() > window {
                    j.recent.pop_front();
                }
                let n = window as f32;
                let force = j.recent.iter().map(|r| r.0).sum::<f32>() / n;
                let torque = j.recent.iter().map(|r| r.1).sum::<f32>() / n;
                if force > j.breaks {
                    remove(world, j);
                    if let Ok(mut b) = world.body_mut(body) {
                        b.activate();
                    }
                    return false;
                }
                if let Some(w) = j.weld {
                    if torque > j.hold.bends {
                        if let Some(s) = bend_joint(world, j.to, body, j.rest, &j.hold) {
                            if let Ok(c) = world.create_constraint(j.to, body, &s) {
                                let _ = world.remove_constraint(w);
                                j.weld = None;
                                j.bend = Some(c);
                                j.hold.still = 0;
                                j.gives += 1;
                                j.recent.clear();
                            }
                        }
                    }
                } else if let Some(b) = j.bend {
                    let spin = match (world.body(j.to), world.body(body)) {
                        (Ok(a), Ok(c)) => (Vec3::from(c.angular_velocity())
                            - Vec3::from(a.angular_velocity()))
                        .length(),
                        _ => f32::MAX,
                    };
                    j.hold.still = if spin < BEND_STILL {
                        j.hold.still + 1
                    } else {
                        0
                    };
                    if j.hold.still >= BEND_SETTLES {
                        let (tp, tr) = world
                            .body(j.to)
                            .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
                            .unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                        let at = tp + tr * j.hold.at;
                        let w = FixedConstraintSettings::new(
                            RVec3::new(at.x, at.y, at.z),
                            (tr * j.hold.along.cross(j.hold.up)).into(),
                            (tr * j.hold.up).into(),
                        );
                        if let Ok(weld) = world.create_constraint(j.to, body, &w) {
                            let _ = world.remove_constraint(b);
                            j.weld = Some(weld);
                            j.bend = None;
                            j.hold.still = 0;
                            j.recent.clear();
                        }
                    }
                }
                true
            });
        }
    }

    pub fn break_welds(&mut self, world: &mut PhysicsWorld) -> Vec<(String, String)> {
        // crushed metal stays crushed, and a parked car's does not creep: a crush piece slides
        // on its slider while its car moves, locked where it stopped after each crush; once
        // the car has stopped and the piece is still it is welded where it stands
        // (along the ground: a car dropped onto its wheels where it spawns is not moving)
        let moving = world
            .body(self.chassis)
            .is_ok_and(|b| Vec3::from(b.linear_velocity()).with_y(0.0).length() > CRUSH_MOVING);
        for p in self.panels.iter_mut() {
            if p.crush_force <= 0.0 {
                continue;
            }
            match p.weld {
                Some(Mount::Weld(weld)) if moving && !p.crush_held => {
                    if let Some(c) = crush_slider(world, p) {
                        let _ = world.remove_constraint(weld);
                        p.weld = Some(Mount::Crush(c));
                        p.crush_still = 0;
                        p.crush_fast = false;
                        p.recent.clear();
                    }
                }
                Some(Mount::Crush(c)) => {
                    let Ok(pos) = world.constraint(c).map(|c| c.current_position()) else {
                        continue;
                    };
                    let (Ok(base), Ok(own)) = (world.body(p.base), world.body(p.body)) else {
                        continue;
                    };
                    let br = Quat::from(base.rotation());
                    let along = (Vec3::from(own.linear_velocity())
                        - Vec3::from(base.linear_velocity()))
                    .dot(br * p.crush_axis);
                    // (only crushed in: a nose's slider runs negative, a tail's positive)
                    let nose = p.crush_limits.0 < 0.0;
                    let (inward, speed_in) = if nose { (-pos, -along) } else { (pos, along) };
                    if speed_in > CRUSH_FAST {
                        if std::env::var("CRUSH_TRACE").is_ok() && !p.crush_fast {
                            eprintln!("  crush {} fast in {:.2} m/s at {:.4}", p.id, speed_in, pos);
                        }
                        p.crush_fast = true;
                    }
                    p.crush_still = if along.abs() < CRUSH_STILL {
                        p.crush_still + 1
                    } else {
                        0
                    };
                    let settle = !moving && p.crush_still >= CRUSH_SETTLES;
                    let lock = p.crush_fast && inward > CRUSH_GIVE && along.abs() < CRUSH_STOPPED;
                    if !settle && !lock {
                        continue;
                    }
                    let mount = if settle || p.crush_held {
                        let at = Vec3::from(own.position());
                        world
                            .create_constraint(
                                p.base,
                                p.body,
                                &FixedConstraintSettings::new(
                                    RVec3::new(at.x, at.y, at.z),
                                    (br * p.crush_normal).into(),
                                    (br * p.crush_axis.cross(p.crush_normal)).into(),
                                ),
                            )
                            .ok()
                            .map(Mount::Weld)
                    } else {
                        None
                    };
                    let (lo, hi) = p.crush_limits;
                    let left = if nose {
                        ((lo - pos).min(-0.001), 0.0)
                    } else {
                        (0.0, (hi - pos).max(0.001))
                    };
                    let was = (p.crush_limits, p.crush_base);
                    p.crush_limits = left;
                    p.crush_base += inward.max(0.0);
                    let mount = mount.or_else(|| crush_slider(world, p).map(Mount::Crush));
                    let Some(mount) = mount else {
                        (p.crush_limits, p.crush_base) = was;
                        continue;
                    };
                    if std::env::var("CRUSH_TRACE").is_ok() {
                        eprintln!(
                            "  crush {} {} at {:.3} (base {:.3})",
                            p.id,
                            if settle { "welds" } else { "locks" },
                            pos,
                            p.crush_base
                        );
                    }
                    let _ = world.remove_constraint(c);
                    p.weld = Some(mount);
                    p.crush_still = 0;
                    p.crush_fast = false;
                    p.recent.clear();
                }
                _ => {}
            }
        }
        self.tend_joints(world);
        // how far each panel with a sprung hold has been folded up (D-45), read while it lies
        // still against its car: what a crash left, not the crash's own flap
        if let Ok(c) = world.body(self.chassis) {
            let (cp, cr) = (Vec3::from(c.position()), Quat::from(c.rotation()));
            let (cv, cw) = (
                Vec3::from(c.linear_velocity()),
                Vec3::from(c.angular_velocity()),
            );
            for p in self
                .panels
                .iter_mut()
                .filter(|p| !p.built.is_empty() && p.weld.is_some())
            {
                let Ok(b) = world.body(p.body) else {
                    continue;
                };
                let (pp, pr) = (Vec3::from(b.position()), Quat::from(b.rotation()));
                let slide = Vec3::from(b.linear_velocity()) - (cv + cw.cross(pp - cp));
                let spin = Vec3::from(b.angular_velocity()) - cw;
                p.rise_still = if slide.length() < FOLD_STILL && spin.length() < FOLD_STILL {
                    p.rise_still + 1
                } else {
                    0
                };
                if p.rise_still >= FOLD_SETTLES {
                    let up = corners(p.half)
                        .iter()
                        .zip(&p.built)
                        .map(|(&k, b)| (cr.inverse() * (pp + pr * k - cp)).y - b.y)
                        .fold(0.0, f32::max);
                    p.rise = p.rise.max(up);
                }
            }
        }
        // the air's pull on each sprung hold, its mount's and its pin's (D-45): on all that
        // would come away if it let go; when nothing would (a bonnet's hinge and its latch
        // share its load in a loop), on its panel and the panels that carries
        let mut pulls = vec![(0.0f32, 0.0f32); self.panels.len()];
        if self.panels.iter().any(|p| p.air_now != Vec3::ZERO) {
            let hanging = self.hanging().to_vec();
            for ((i, pin), off) in hanging {
                let pull = if off.is_empty() {
                    self.carried(i).length()
                } else {
                    off.iter()
                        .map(|&j| self.panels[j].air_now)
                        .sum::<Vec3>()
                        .length()
                };
                if pin {
                    pulls[i].1 = pull;
                } else {
                    pulls[i].0 = pull;
                }
            }
        }
        let mut torn = Vec::new();
        let car_mass = self.mass;
        let up = world
            .body(self.chassis)
            .map_or(Vec3::Y, |b| Quat::from(b.rotation()) * Vec3::Y);
        for (i, p) in self.panels.iter_mut().enumerate() {
            let Some(mount) = p.weld else { continue };
            // folded up, its latch sprung and its hinges bent (D-45): they hold what the
            // panel weighs and what a crash puts through them as before (its `breaks`), but
            // the wind getting under it pulls it away once its pull, averaged over the window,
            // passes what they still hold
            let average = |recent: &mut std::collections::VecDeque<f32>, now: f32| {
                recent.push_back(now);
                if recent.len() > p.window {
                    recent.pop_front();
                }
                recent.iter().sum::<f32>() / p.window as f32
            };
            let pulled = if p.sprung.is_some() {
                average(&mut p.pulls, pulls[i].0)
            } else {
                0.0
            };
            let pin_pulled = if p.pin_sprung.is_some() {
                average(&mut p.pin_pulls, pulls[i].1)
            } else {
                0.0
            };
            // a latch that gives lets its panel swing on the hinge that waited for it; a pin
            // that gives lets its point go
            if let (Some(l), Some(Mount::Weld(weld))) = (p.latch.as_mut(), p.weld) {
                let (base, bears, both) = (p.base, p.bears, p.bears_both);
                let held = carried_part(world, p.body, p.carried);
                let now = world.constraint(weld).map_or(0.0, |c| {
                    let f = glam::Vec3::from(c.total_lambda_position()) - held.0;
                    let f = borne(world, base, bears, both, f);
                    let t = glam::Vec3::from(c.total_lambda_rotation()) - held.1;
                    (f.length() + t.length() / l.reach) / DT
                });
                l.recent.push_back(now);
                if l.recent.len() > p.window {
                    l.recent.pop_front();
                }
                let load = l.recent.iter().sum::<f32>() / p.window as f32;
                // (a door's latch loaded near its rating and holding is bent in its frame, D-196)
                if load > JAM_SHARE * l.breaks && load <= l.breaks && p.id.starts_with("door") {
                    l.jammed = true;
                }
                if load > l.breaks {
                    p.unlatch(world);
                    torn.push((format!("{}:latch", p.id), format!("{:.1} kN", now / 1000.0)));
                    if p.weld.is_none() {
                        p.detach(world);
                        torn.push((p.id.clone(), "its hinge".into()));
                    }
                    continue;
                }
            }
            if let Some(h) = p.pin.as_mut() {
                let now = world.constraint(h.joint).map_or(0.0, |c| {
                    glam::Vec3::from(c.total_lambda_position()).length() / DT
                });
                let blown = p.pin_sprung.is_some()
                    && pin_pulled > sprung_hold(h.breaks, p.pin_sprung, p.rise);
                if h.gives(now, p.window) || blown {
                    let _ = world.remove_constraint(h.joint);
                    p.pin = None;
                    let why = if blown {
                        format!("the air's {pin_pulled:.0} N, sprung")
                    } else {
                        format!("{:.1} kN", now / 1000.0)
                    };
                    torn.push((format!("{}:pin", p.id), why));
                }
            }
            // a sprung bumper (softcar lab, D-202): a powered slide (its spring back) with a crush
            // behind it; its stop carrying more than the crush's rating, the slide gives way to the
            // crush, from where it stands, and it is a crush piece from then on
            if let (Mount::Slide(sl), true) = (mount, p.crush_force > 0.0) {
                let at_stop = world
                    .constraint(sl)
                    .map_or(0.0, |c| c.total_lambda_position_limits().abs() / DT);
                // (or about to reach its stop within the tick, still going in: a slider's stop is
                // met only once it is passed, a tick late, D-202's addition)
                let reaching = match (world.constraint(sl), world.body(p.base), world.body(p.body))
                {
                    (Ok(c), Ok(base), Ok(own)) => {
                        let axis = Quat::from(base.rotation()) * p.crush_axis;
                        let rel =
                            Vec3::from(own.linear_velocity()) - Vec3::from(base.linear_velocity());
                        let pos = c.current_position();
                        let (lo, hi) = c.limits().unwrap_or((0.0, 0.0));
                        let v = rel.dot(axis);
                        // (a nose's stop is its low limit, a tail's its high)
                        let (room, inward) = if p.crush_limits.0 < 0.0 {
                            (pos - lo, -v)
                        } else {
                            (hi - pos, v)
                        };
                        // (it reaches its stop if the spring, at its force, cannot stop the car in
                        // the room it has left, and the stop comes within the tick)
                        // (what it holds with on average from here to its stop)
                        let force = p
                            .slide
                            .as_ref()
                            .map_or(f32::MAX, |s| (s.held_at(pos) + s.motor.force) / 2.0);
                        let stops_in = inward * inward * car_mass / (2.0 * force);
                        inward > CRUSH_FAST && room <= inward * DT && stops_in > room
                    }
                    _ => false,
                };
                if std::env::var_os("CRUSH_TRACE").is_some() {
                    if let Ok(c) = world.constraint(sl) {
                        eprintln!(
                            "  sprung {} at {:.3} stop load {:.0} N reaching {reaching}",
                            p.id,
                            c.current_position(),
                            at_stop
                        );
                    }
                }
                // (or pushed across its slide past its crush's rating: a real bumper's mounts give
                // sideways as well as back, and from there it is a crush piece, where the knock
                // left it, as every file's crush piece is under a moving car, D-32's addition)
                let across = world.constraint(sl).map_or(0.0, |c| {
                    let [a, b] = c.total_lambda_position();
                    (a * a + b * b).sqrt() / DT
                });
                if std::env::var_os("CRUSH_TRACE").is_some() && across > 0.3 * p.crush_force {
                    eprintln!("  sprung {} across {:.0} N", p.id, across);
                }
                if at_stop > p.crush_force || reaching || across > BUMPER_SIDE * p.crush_force {
                    // (it is in by its spring's travel already: counted in its crush)
                    let sprung = world
                        .constraint(sl)
                        .map_or(0.0, |c| c.current_position().abs());
                    if let Some(c) = crush_slider(world, p) {
                        p.crush_base = sprung;
                        let _ = world.remove_constraint(sl);
                        p.weld = Some(Mount::Crush(c));
                        p.slide = None;
                        p.crush_still = 0;
                        p.crush_fast = false;
                        p.recent.clear();
                        continue;
                    }
                }
            }
            // a crush piece welded between crushes: pushed along its way past its rating, it
            // slides from where it is, on the travel it has left
            if let (Mount::Weld(weld), true) = (mount, p.crush_force > 0.0) {
                let axis = world
                    .body(p.base)
                    .map_or(Vec3::Z, |b| Quat::from(b.rotation()) * p.crush_axis);
                let along = world.constraint(weld).map_or(0.0, |c| {
                    glam::Vec3::from(c.total_lambda_position()).dot(axis).abs() / DT
                });
                let travel = p.crush_limits.1 - p.crush_limits.0;
                if along > p.crush_force && travel > 0.0015 {
                    if let Some(c) = crush_slider(world, p) {
                        let _ = world.remove_constraint(weld);
                        p.weld = Some(Mount::Crush(c));
                        p.crush_still = 0;
                        p.crush_fast = false;
                        p.recent.clear();
                        continue;
                    }
                }
            }
            let now = match mount {
                Mount::Weld(weld) => match world.constraint(weld) {
                    Ok(c) => {
                        let held = carried_part(world, p.body, p.carried);
                        let f = glam::Vec3::from(c.total_lambda_position()) - held.0;
                        let f = borne(world, p.base, p.bears, p.bears_both, f);
                        let f = f - up * f.dot(up) * p.soak;
                        // (a crush piece's push along its way is its crush, not a load on
                        // the weld, while it has travel left)
                        let f = if p.crush_force > 0.0
                            && p.crush_limits.1 - p.crush_limits.0 > 0.0015
                        {
                            let axis = world
                                .body(p.base)
                                .map_or(Vec3::Z, |b| Quat::from(b.rotation()) * p.crush_axis);
                            f - axis * f.dot(axis)
                        } else {
                            f
                        };
                        (
                            f.length() / DT,
                            (glam::Vec3::from(c.total_lambda_rotation()) - held.1).length() / DT,
                        )
                    }
                    Err(_) => continue,
                },
                // Across the slider, and along it once it has run out of travel; its giving
                // along the way is the crush, not a load on the mount (a powered slide's
                // running is its motor's, not a load either).
                Mount::Crush(slider) | Mount::Slide(slider) => match world.constraint(slider) {
                    Ok(c) => {
                        let [a, b] = c.total_lambda_position();
                        let limit = c.total_lambda_position_limits();
                        (
                            (a * a + b * b + limit * limit).sqrt() / DT,
                            glam::Vec3::from(c.total_lambda_rotation()).length() / DT,
                        )
                    }
                    Err(_) => continue,
                },
                // The bend: the force across its held translations, the torque at its stops
                // (its turning under friction is the bending, not a load on it).
                Mount::Bend(joint) => match world.constraint(joint) {
                    Ok(c) => (
                        glam::Vec3::from(c.total_lambda_position()).length() / DT,
                        glam::Vec3::from(c.total_lambda_rotation()).length() / DT,
                    ),
                    Err(_) => continue,
                },
                // Across the hinge, and the torque against its two held turns and its stops;
                // its turning under friction is the fold, not a load on the mount.
                Mount::Hinge(hinge) => match world.constraint(hinge) {
                    Ok(c) => {
                        let [a, b] = c.total_lambda_rotation();
                        let stop = c.total_lambda_rotation_limits();
                        // (a cage car's cabin panel on its frame, D-202 step two: what its hinge
                        // pushed to carry it along is not a load; and its frame, posed, never gives,
                        // so its turn held at the hinge is the frame's to bear, not the hinge's: it
                        // tears by force alone. Against a frame that never gives, a door pushed to
                        // its stop by its own driver getting in tore at 11 kN·m)
                        let held = carried_part(world, p.body, p.carried);
                        let f = glam::Vec3::from(c.total_lambda_position()) - held.0;
                        let t = if p.carried.is_some() || p.bears.is_some() {
                            0.0
                        } else {
                            (a * a + b * b + stop * stop).sqrt() / DT
                        };
                        (f.length() / DT, t)
                    }
                    Err(_) => continue,
                },
            };
            p.recent.push_back(now);
            if p.recent.len() > p.window {
                p.recent.pop_front();
            }
            // Averaged over the window (a fresh weld's missing ticks count as zero).
            let n = p.window as f32;
            let force = p.recent.iter().map(|r| r.0).sum::<f32>() / n;
            let torque = p.recent.iter().map(|r| r.1).sum::<f32>() / n;
            // a bend welded between bends: past its rating it gives, and bends on its friction
            // joint; bending and still, it is welded again where it is
            if let Some(h) = p.bend_hold.as_mut() {
                match mount {
                    Mount::Weld(weld) if torque > h.bends && force <= p.breaks => {
                        if let Some(j) = bend_joint(world, p.base, p.body, p.rest, h) {
                            if let Ok(bend) = world.create_constraint(p.base, p.body, &j) {
                                let _ = world.remove_constraint(weld);
                                p.weld = Some(Mount::Bend(bend));
                                h.still = 0;
                                p.recent.clear();
                                continue;
                            }
                        }
                    }
                    Mount::Bend(joint) => {
                        let spin = match (world.body(p.base), world.body(p.body)) {
                            (Ok(a), Ok(b)) => (Vec3::from(b.angular_velocity())
                                - Vec3::from(a.angular_velocity()))
                            .length(),
                            _ => f32::MAX,
                        };
                        h.still = if spin < BEND_STILL { h.still + 1 } else { 0 };
                        if h.still >= BEND_SETTLES {
                            let at = world
                                .body(p.base)
                                .map(|b| Vec3::from(b.position()) + Quat::from(b.rotation()) * h.at)
                                .unwrap_or(Vec3::ZERO);
                            let br = world
                                .body(p.base)
                                .map(|b| Quat::from(b.rotation()))
                                .unwrap_or(Quat::IDENTITY);
                            let w = FixedConstraintSettings::new(
                                RVec3::new(at.x, at.y, at.z),
                                (br * h.along.cross(h.up)).into(),
                                (br * h.up).into(),
                            );
                            if let Ok(weld) = world.create_constraint(p.base, p.body, &w) {
                                let _ = world.remove_constraint(joint);
                                p.weld = Some(Mount::Weld(weld));
                                h.still = 0;
                                p.recent.clear();
                                continue;
                            }
                        }
                    }
                    _ => {}
                }
            }
            if p.sprung.is_some() && pulled > sprung_hold(p.breaks, p.sprung, p.rise) {
                p.detach(world);
                torn.push((p.id.clone(), format!("the air's {pulled:.0} N, sprung")));
                continue;
            }
            if force > p.breaks || torque > p.twist {
                p.detach(world);
                let why = if force > p.breaks {
                    format!("{:.1} kN", force / 1000.0)
                } else {
                    format!("{:.1} kN·m", torque / 1000.0)
                };
                torn.push((p.id.clone(), why));
            }
        }
        // a sheet's holds (D-45): what they carried through the step is its free points'
        // change of momentum less their weight; past their hold, averaged over the window,
        // they let go and it comes away whole
        let gravity = Vec3::from(world.gravity());
        for s in self.sheets.iter_mut() {
            let (Some(sheet), Some(breaks)) = (s.sheet.as_mut(), s.spec.breaks) else {
                continue;
            };
            let Some((p0, m)) = s.before.take() else {
                continue;
            };
            let Some((p1, _)) = free_momentum(world, sheet) else {
                continue;
            };
            let carried = ((p1 - p0) / DT - gravity * m).length();
            s.recent.push_back(carried);
            if s.recent.len() > s.window {
                s.recent.pop_front();
            }
            let force = s.recent.iter().sum::<f32>() / s.window as f32;
            s.pulls.push_back(s.air_now.length());
            if s.pulls.len() > s.window {
                s.pulls.pop_front();
            }
            let pulled = s.pulls.iter().sum::<f32>() / s.window as f32;
            let blown =
                s.spec.sprung.is_some() && pulled > sprung_hold(breaks, s.spec.sprung, s.rise);
            if force > breaks || blown {
                let holders: Vec<BodyId> = sheet.held.iter().map(|h| h.body).collect();
                for b in holders {
                    sheet.release(world, b);
                }
                s.recent.clear();
                let why = if blown {
                    format!("the air's {pulled:.0} N, sprung")
                } else {
                    format!("{:.1} kN", force / 1000.0)
                };
                torn.push((s.spec.id.clone(), why));
            }
        }
        torn
    }

    /// The wheels' poses into the recorder, for the next capture.
    pub fn pose_wheels(&self, world: &PhysicsWorld, rec: &mut Recorder) {
        for (i, h) in self.wheels.iter().enumerate() {
            if let Some(Some((p, r))) =
                read!(world, self.vehicle, |v| v.wheel_world_transform(i as u32))
            {
                rec.set_pose(*h, Vec3::new(p.x, p.y, p.z), Quat::from(r));
            }
        }
    }

    /// A measured quantity (see `expr`).
    pub fn get(&self, world: &PhysicsWorld, q: &str) -> f32 {
        let Ok(b) = world.body(self.chassis) else {
            return f32::NAN;
        };
        let p = Vec3::from(b.position());
        let rot = Quat::from(b.rotation());
        let vel = Vec3::from(b.linear_velocity());
        match q {
            "x" => p.x,
            "y" => p.y,
            "z" => p.z,
            "speed" => vel.length(),
            "kmh" => vel.length() * 3.6,
            "forward" => vel.dot(rot * Vec3::Z),
            "travelled" => (p - self.start).with_y(0.0).length(),
            "up" => (rot * Vec3::Y).y,
            "roll" => (rot * Vec3::Y).angle_between(Vec3::Y).to_degrees(),
            "turned" => {
                let f = rot * Vec3::Z;
                let s = self.start_rot * Vec3::Z;
                f.with_y(0.0)
                    .normalize_or_zero()
                    .angle_between(s.with_y(0.0).normalize_or_zero())
                    .to_degrees()
            }
            "panels" => self.panels.iter().filter(|p| p.weld.is_some()).count() as f32,
            "crushed" => self
                .panels
                .iter()
                .map(|p| p.crushed(world))
                .fold(0.0, f32::max),
            "drift" => self
                .panels
                .iter()
                .filter(|p| matches!(p.weld, Some(Mount::Weld(_))) && p.crush_base == 0.0)
                .filter_map(|p| world.body(p.body).ok().map(|b| (p, b)))
                .map(|(p, b)| {
                    (Vec3::from(b.position()) - (pos_of(world, self.chassis) + rot * p.at)).length()
                })
                .fold(0.0, f32::max),
            "lost" => self.panels.iter().filter(|p| p.weld.is_none()).count() as f32,
            "rpm" => read!(world, self.vehicle, |v| v.engine_rpm()).unwrap_or(f32::NAN),
            "gear" => read!(world, self.vehicle, |v| v.current_gear() as f32).unwrap_or(f32::NAN),
            "wheels_down" => read!(world, self.vehicle, |v| v
                .wheels()
                .iter()
                .filter(|w| w.contact.is_some())
                .count() as f32)
            .unwrap_or(f32::NAN),
            "lean" => self.lean(world).0.to_degrees(),
            "steer" => read!(world, self.vehicle, |v| v
                .wheels()
                .first()
                .map(|w| -w.steer_angle.to_degrees()))
            .flatten()
            .unwrap_or(f32::NAN),
            "ridden" => self.ridden() as u8 as f32,
            _ => f32::NAN,
        }
    }
}

fn pos_of(world: &PhysicsWorld, id: BodyId) -> Vec3 {
    world
        .body(id)
        .map(|b| Vec3::from(b.position()))
        .unwrap_or(Vec3::NAN)
}

pub const VEHICLE_QUANTITIES: &[&str] = &[
    "x",
    "y",
    "z",
    "speed",
    "kmh",
    "forward",
    "travelled",
    "up",
    "roll",
    "turned",
    "panels",
    "drift",
    "crushed",
    "lost",
    "rpm",
    "gear",
    "wheels_down",
    "lean",
    "steer",
    "ridden",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_air_on_a_plate() {
        // (D-45) face on, the dynamic pressure times the coefficient times the area, pushed
        // back; edge on, nothing; turned partway, square to itself by the share facing the wind
        let v = 40.0 * 0.44704;
        let q = 0.5 * AIR * v * v;
        let face = plate_force(Vec3::Z, 2.0, Vec3::Z * v, 1.2);
        assert!((face.length() - q * 1.2 * 2.0).abs() < 1e-3 * q, "{face}");
        assert!(face.z < 0.0 && face.x == 0.0 && face.y == 0.0);
        assert!(plate_force(Vec3::Y, 2.0, Vec3::Z * v, 1.2).length() < 1e-3);
        let n = Quat::from_rotation_x(0.3) * Vec3::Y;
        let tilted = plate_force(n, 2.0, Vec3::Z * v, 1.2);
        let share = n.dot(Vec3::Z).abs();
        assert!((tilted.length() - q * 1.2 * 2.0 * share).abs() < 1e-3 * q);
        assert!(
            tilted.normalize().cross(n).length() < 1e-4,
            "not square to the plate"
        );
        assert_eq!(plate_force(Vec3::Z, 2.0, Vec3::ZERO, 1.2), Vec3::ZERO);
    }

    /// D-150: a reversing camera on every file that is a car on four wheels or more, none on a
    /// bike, a three-wheeler or the helicopter, each behind its body's back and over its floor.
    #[test]
    fn the_reversing_cameras_go_on_cars_and_trucks() {
        let dir = lab::motion::repo_root().join("vehicles");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| {
                let p = e.unwrap().path();
                (p.extension()? == "toml").then(|| p.file_stem().unwrap().to_string_lossy().into())
            })
            .collect();
        names.sort();
        let (mut with, mut without) = (Vec::new(), Vec::new());
        for n in &names {
            let f = load(&dir.join(format!("{n}.toml"))).unwrap();
            match f.rear_camera() {
                Some(at) => {
                    assert!(at.z < -f.chassis.size[2] / 2.0 + 0.01, "{n}: {at}");
                    assert!(at.y > -0.2 && at.y < 4.0, "{n}: {at}");
                    println!("{n}: {} wheels, camera at {at:.2}", f.wheel_count());
                    with.push(n.as_str());
                }
                None => without.push(n.as_str()),
            }
        }
        println!("with: {with:?}\nwithout: {without:?}");
        for n in ["motorbike", "ebike", "tuktuk", "heli"] {
            assert!(without.contains(&n), "{n}");
        }
        for n in [
            "sedan", "pickup", "van", "bus", "semi", "dump", "lowrider", "monster",
        ] {
            assert!(with.contains(&n), "{n}");
        }
    }

    /// Each vehicle file's numbers on a floor of its own: 4 s of full throttle in Jolt's own
    /// gearbox (km/h then), 1.5 s braking (km/h then), and where its chassis stands (m up
    /// and along).
    fn floor_numbers(model: &str) -> [f32; 4] {
        let root = lab::motion::repo_root();
        let file = load(&root.join(model_path(model))).expect("the file");
        let mut world = new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = spawn(
            &mut world,
            &mut rec,
            &file,
            1,
            Vec3::new(0.0, 0.0, -350.0),
            0.0,
            true,
        )
        .expect("spawned");
        let drive = |world: &mut PhysicsWorld, b: &mut Built, input: DriverInput, s: f32| {
            for _ in 0..(s / DT).round() as u32 {
                b.set_input(world, input);
                b.ride(world);
                // (as the game does before each step: a sprung bumper's motor holds it, D-202)
                b.tend_motors(world);
                let _ = world.step(DT).unwrap();
                b.break_welds(world);
            }
        };
        drive(&mut world, &mut b, DriverInput::default(), 0.5);
        let gas = DriverInput {
            forward: 1.0,
            ..DriverInput::default()
        };
        drive(&mut world, &mut b, gas, 4.0);
        let kmh = |world: &PhysicsWorld, b: &Built| {
            Vec3::from(world.body(b.chassis).unwrap().linear_velocity()).length() * 3.6
        };
        let fast = kmh(&world, &b);
        let brake = DriverInput {
            brake: 1.0,
            ..DriverInput::default()
        };
        drive(&mut world, &mut b, brake, 1.5);
        let p = pos_of(&world, b.chassis);
        [fast, kmh(&world, &b), p.y, p.z]
    }

    #[test]
    fn the_files_drive_as_they_did() {
        // (D-52: the hull and the electric motor added to the code must change nothing for a
        // vehicle that has neither) each file's numbers as measured before them, 2026-11-03
        let before = [
            // (the sedan and the police car measured again on 88fb6c9, before D-109's
            // three-wheeler went into the code: their files had changed since, D-101's glass, and
            // these two lines no longer held there; they were [35.30079, 0.0010750485,
            // 0.3999719, -324.79938] and [47.22225, 2.293148, 0.4209058, -313.24597]. D-109
            // changed nothing for any of the five)
            // (the four measured again for D-144's retro look, their bodies reshaped and added to,
            // each weighing what it did, balanced where it was; they were [34.949196,
            // 0.00013995396, 0.3999223, -325.20035], [47.440777, 2.3082464, 0.42020097,
            // -313.86548], [32.53628, 1.0694882, 0.5733124, -324.10376] and [34.068306,
            // 6.9813743, 0.55993956, -321.84662])
            // (all five taken again for D-160: Jolt now built here from source, GCC 13.3, with
            // the change that orders bodies by when they were made, not by id; no file changed.
            // They were [34.681778, 0.0005895198, 0.3999932, -325.59863], [47.215157,
            // 2.3032978, 0.4201057, -313.94412], [32.4868, 1.0568004, 0.57455134, -324.1425],
            // [34.12755, 7.0535297, 0.55997187, -321.76468] and [74.309814, 36.712856,
            // 0.5123943, -284.42047])
            // (the sedan, the police car and jeep2 taken again for D-204: springs that carry their
            // whole weight (on the files' own numbers here, not the game's tune: the sedan stands
            // at 0.372 m on them) and their tyres pushing at their treads' middles; they were
            // [35.70166, 0.0011166926, 0.39996797, -324.65778], [46.950443, 2.230425, 0.41983804,
            // -314.0381] and [34.039257, 6.9151525, 0.5599149, -322.0032])
            // (the sedan taken again on D-204's springs with D-202's 20 cm sprung bumpers, the two
            // merged; it was [35.43241, 0.05799357, 0.3718185, -324.74573] on the springs alone)
            // (and again with its bumpers 1.70 m across, inside its wings; it was [35.725716,
            // 0.05853788, 0.37183347, -324.84003])
            // (taken again for carscale: its file made 1.1 times its lengths and geared to drive as
            // its file, the owner, 2026-11-26: "the 1.10 sedan is fine"; it was [35.84335, 0.06303649, 0.3719012, -324.3394])
            ("sedan", [35.248062, 0.05186416, 0.4202548, -324.8943]),
            // (the police car the same; it was [48.235363, 3.0736961, 0.38398746, -312.31366])
            // (taken again for carscale, its file made 1.1 times its lengths and geared to drive as its file; it was [47.893875,
            // 2.8338218, 0.38394558, -312.62805])
            ("police", [48.522762, 3.2178705, 0.4301764, -311.93985]),
            // (the jeep measured again for D-153, its targa roof taken off and its 8 kg put back on
            // its chassis, balanced where it was; it was [32.4868, 1.0568004, 0.57455134, -324.1425])
            // (and both jeeps taken again for D-160 on this build, after D-153's; they were
            // [32.43522, 1.093316, 0.5711639, -324.2265] and [34.037262, 7.026391, 0.55993336,
            // -321.92517])
            ("jeep", [32.427776, 1.0570263, 0.5697343, -324.54617]),
            // (the v2 measured again for D-153, its targa roof taken off; it was [34.12755,
            // 7.0535297, 0.55997187, -321.76468])
            ("jeep2", [34.18688, 6.1069636, 0.5086538, -322.00598]),
            // (D-85: its rider's feet hold it up below 2 m/s, and its hands steer as asked
            // there; it was [74.72274, 36.61647, 0.5129311, -284.28226])
            ("motorbike", [74.60145, 36.772507, 0.51246387, -284.39218]),
        ];
        for model in ["sedan", "police", "jeep", "jeep2", "motorbike"] {
            let now = floor_numbers(model);
            println!(
                "FILES {model}: 4 s of W {:.2} km/h, 1.5 s braked {:.2} km/h, chassis {:.3} m up, at z {:.2} ({now:?})",
                now[0], now[1], now[2], now[3]
            );
            if let Some((_, was)) = before.iter().find(|(m, _)| *m == model) {
                assert_eq!(&now, was, "{model}");
            }
        }
    }

    /// The bulldozer's file on a floor of its own (D-142): driven and steered by hand, what it does.
    fn dozer_run(steps: &[(DriverInput, f32, i32)]) -> Vec<[f32; 5]> {
        let root = lab::motion::repo_root();
        let file = load(&root.join(model_path("dozer"))).expect("the file");
        let mut world = new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, true).expect("spawned");
        let mut out = Vec::new();
        for &(input, s, gear) in steps {
            if let Ride::Tracked(id) = b.vehicle {
                let _ = world.vehicle_mut(id).map(|mut c| c.set_gear(gear, 1.0));
            }
            for _ in 0..(s / DT).round() as u32 {
                b.set_input(&mut world, input);
                b.ride(&mut world);
                b.tend_motors(&mut world);
                let _ = world.step(DT).unwrap();
                b.break_welds(&mut world);
            }
            let body = world.body(b.chassis).unwrap();
            let p = Vec3::from(body.position());
            let r = Quat::from(body.rotation());
            let f = r * Vec3::Z;
            out.push([
                p.x,
                p.z,
                Vec3::from(body.linear_velocity()).length() * 3.6,
                f.x.atan2(f.z).to_degrees(),
                p.y,
            ]);
        }
        out
    }

    #[test]
    fn a_tracked_vehicle_drives_and_turns_on_the_spot() {
        // (D-142) the bulldozer in first: straight ahead, then the steering held over at a
        // standstill with the throttle (a pivot), then braked
        let gas = |forward: f32, right: f32| DriverInput {
            forward,
            right,
            ..DriverInput::default()
        };
        let brake = DriverInput {
            brake: 1.0,
            ..DriverInput::default()
        };
        let r = dozer_run(&[
            (DriverInput::default(), 1.0, 1),
            (gas(1.0, 0.0), 6.0, 1),
            (brake, 2.0, 1),
            (gas(1.0, 1.0), 4.0, 1),
            (brake, 2.0, 1),
        ]);
        println!("DOZER {r:?}");
        let [x0, z0, _, h0, y0] = r[0];
        let [x1, z1, kmh1, h1, _] = r[1];
        assert!(y0 > 0.7 && y0 < 1.0, "standing at {y0}");
        assert!(z1 - z0 > 3.0 && (x1 - x0).abs() < 0.3, "ahead: {r:?}");
        assert!(kmh1 > 2.0 && kmh1 < 6.0, "first gear {kmh1} km/h");
        assert!((h1 - h0).abs() < 2.0, "straight: {h0} {h1}");
        let [x2, z2, kmh2, h2, _] = r[2];
        assert!(kmh2 < 0.3, "braked to {kmh2}");
        let [x3, z3, _, h3, _] = r[3];
        let turned = (h3 - h2 + 540.0) % 360.0 - 180.0;
        assert!(turned < -20.0, "turned right {turned}: {r:?}");
        assert!(
            ((x3 - x2).powi(2) + (z3 - z2).powi(2)).sqrt() < 1.0,
            "on the spot: {r:?}"
        );
    }

    #[test]
    fn an_electric_motor_and_a_body_of_one_piece() {
        // (D-52) the motor: all its torque from a standstill to where it meets its power, the
        // power held past that, nothing at its top
        let (torque, power, top) = (1250.0, 520.0, 10_300.0);
        let curve = electric_curve(torque, power, top);
        let at = |x: f32| {
            curve
                .windows(2)
                .find(|w| x >= w[0].0 && x <= w[1].0)
                .map(|w| w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0))
                .unwrap()
        };
        let watts = |x: f32| torque * at(x) * x * top * std::f32::consts::TAU / 60.0;
        assert_eq!(at(0.0), 1.0);
        let base = power * 1000.0 / torque * 60.0 / std::f32::consts::TAU / top;
        assert_eq!(at(base * 0.99), 1.0);
        for x in [0.5, 0.7, 0.9] {
            assert!(
                (watts(x) / 1000.0 - power).abs() < 0.02 * power,
                "at {x}: {}",
                watts(x)
            );
        }
        assert_eq!(at(1.0), 0.0);
        // the body: an outline's middle (a square's is its centre, a triangle's a third up)
        let ([z, y], area) = outline_centroid(&[[1.0, 0.0], [1.0, 2.0], [-1.0, 2.0], [-1.0, 0.0]]);
        assert!(z.abs() < 1e-6 && (y - 1.0).abs() < 1e-6 && (area.abs() - 4.0).abs() < 1e-6);
        let ([_, y], _) = outline_centroid(&[[1.0, 0.0], [0.0, 3.0], [-1.0, 0.0]]);
        assert!((y - 1.0).abs() < 1e-6);
        assert!(!convex(&[[1.0, 0.0], [0.0, 0.2], [-1.0, 0.0], [0.0, 1.0]]));
        // the cyber truck's file: it checks, and on a floor of its own, as filed, pulling away
        // in Jolt's own gearbox (one gear), every wheel pushes
        let root = lab::motion::repo_root();
        let file = load(&root.join(model_path("cyber"))).expect("the cyber truck's file");
        assert!(file.engine.electric && file.chassis.hull.is_some() && file.wheels.drive == "all");
        let mut world = new_world(1).unwrap();
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = spawn(
            &mut world,
            &mut rec,
            &file,
            1,
            Vec3::new(0.0, 0.0, -30.0),
            0.0,
            false,
        )
        .unwrap();
        for _ in 0..60 {
            let _ = world.step(DT).unwrap();
        }
        let stands = pos_of(&world, b.chassis).y;
        let mut push = [0.0f32; 4];
        for _ in 0..30 {
            b.set_input(
                &mut world,
                DriverInput {
                    forward: 1.0,
                    ..DriverInput::default()
                },
            );
            let _ = world.step(DT).unwrap();
            if let Ride::Car(id) = b.vehicle {
                let c = world.vehicle(id).unwrap();
                for (k, p) in push.iter_mut().enumerate() {
                    *p += c.wheel(k as u32).map_or(0.0, |w| w.longitudinal_lambda) / 0.5;
                }
            }
        }
        println!(
            "ELECTRIC: the cyber truck's frame stands {stands:.3} m over the floor; each wheel's push over the first half second, as filed: {push:.0?} N"
        );
        assert!(stands.abs() < 0.05, "its frame's centre is on the ground");
        assert!(
            push.iter().all(|&p| p > 1000.0),
            "every wheel pushes: {push:?}"
        );
    }

    #[test]
    fn a_hold_sprung_by_folding() {
        // (D-45) whole, its rating; folded its `rise` or more, what it is left; between, the
        // same share for each centimetre
        let s = Some([0.2, 100.0]);
        assert_eq!(sprung_hold(10_000.0, s, 0.0), 10_000.0);
        assert!((sprung_hold(10_000.0, s, 0.2) - 100.0).abs() < 0.01);
        assert!((sprung_hold(10_000.0, s, 0.5) - 100.0).abs() < 0.01);
        assert!((sprung_hold(10_000.0, s, 0.1) - 1000.0).abs() < 0.5);
        assert_eq!(sprung_hold(10_000.0, None, 0.3), 10_000.0);
    }

    /// A vehicle file as it is (not as the game tunes it) on a floor: full throttle through
    /// Jolt's own gearbox for 8 s, then the brakes 3 s. The speed (m/s) after 4 s and 8 s, how
    /// far it went (m), the speed after braking and how far it went braking, its rpm at 8 s.
    fn drives(path: &str) -> [f32; 6] {
        let mut world = new_world(1).unwrap();
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 1000.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let file = load(&lab::motion::repo_root().join(path)).unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = spawn(
            &mut world,
            &mut rec,
            &file,
            1,
            Vec3::new(0.0, 0.0, -900.0),
            0.0,
            true,
        )
        .unwrap();
        let z = |world: &PhysicsWorld, b: &Built| b.get(world, "z");
        let tick = |world: &mut PhysicsWorld, b: &mut Built, input: DriverInput| {
            b.set_input(world, input);
            b.ride(world);
            b.tend_motors(world);
            let _ = world.step(DT).unwrap();
            b.break_welds(world);
        };
        for _ in 0..30 {
            tick(&mut world, &mut b, DriverInput::default());
        }
        let z0 = z(&world, &b);
        let gas = DriverInput {
            forward: 1.0,
            ..DriverInput::default()
        };
        for _ in 0..240 {
            tick(&mut world, &mut b, gas);
        }
        let at4 = b.get(&world, "forward");
        for _ in 0..240 {
            tick(&mut world, &mut b, gas);
        }
        let (at8, rpm) = (b.get(&world, "forward"), b.get(&world, "rpm"));
        let z8 = z(&world, &b);
        let brake = DriverInput {
            brake: 1.0,
            ..DriverInput::default()
        };
        for _ in 0..180 {
            tick(&mut world, &mut b, brake);
        }
        [
            at4,
            at8,
            z8 - z0,
            b.get(&world, "forward"),
            z(&world, &b) - z8,
            rpm,
        ]
    }

    #[test]
    fn the_files_drive_as_they_did_on_six_wheels_code() {
        // (D-53: the dually's six wheels went into the code every vehicle is built by; each
        // file's car drives exactly as it did before them, measured on 92441f5)
        // (speed after 4 and 8 s, metres, speed after braking, metres braking, rpm at 8 s)
        // (the jeeps, the sedan and the police car measured again for D-144's retro look; they
        // were [9.028044, 14.292605, 66.102844, -3.175709e-9, 15.341309, 3607.6714], [9.493065,
        // 15.504873, 72.79541, -0.042203635, 17.936218, 3052.9026], [9.883992, 17.782742,
        // 75.911804, -5.8648183e-8, 17.382507, 4516.763] and [13.268793, 22.108595, 101.53479,
        // 0.0033121703, 26.035034, 3769.1582]: at 8 s the police car is now at the red line in
        // the gear below the one it had changed up into by then before)
        // (all five taken again for D-160: Jolt now built here from source, GCC 13.3, with the
        // change that orders bodies by when they were made, not by id; no file changed. They were
        // [9.062982, 14.298233, 66.08307, 2.974529e-11, 15.364868, 3609.089]; [9.488898,
        // 15.504793, 72.8089, -0.00018351796, 17.457153, 3059.1052]; [9.612135, 17.5107, 74.52246,
        // -4.2182037e-8, 16.895874, 4530.6724]; [13.139968, 23.758017, 103.447876, 0.003658395,
        // 29.68811, 5484.945]; [20.68824, 31.045937, 149.54077, 7.8269763, 57.922607, 7838.5415])
        for (path, was) in [
            (
                // (the jeep measured again for D-153, its targa roof taken off; it was [9.062982,
                // 14.298233, 66.08307, 2.974529e-11, 15.364868, 3609.089])
                // (taken again for D-160 on this build; it was [9.046427, 14.285158, 65.9892,
                // -1.9750017e-9, 15.123352, 3606.3823])
                "vehicles/jeep.toml",
                [
                    9.057752,
                    14.295513,
                    66.14661,
                    8.966927e-11,
                    15.188965,
                    3608.37,
                ],
            ),
            (
                // (the v2 measured again for D-153, its targa roof taken off; it was [9.488898,
                // 15.504793, 72.8089, -0.00018351796, 17.457153, 3059.1052])
                // (taken again for D-160 on this build; it was [9.50643, 15.510188, 72.79065,
                // -0.00021224751, 17.597778, 3048.9324])
                // (taken again for D-204, its springs carrying its whole weight and its tyres
                // pushing at their treads' middles; it was [9.47527, 15.510704, 72.773254,
                // -0.00031097664, 17.484497, 3049.45])
                "vehicles/jeep2.toml",
                [
                    9.478294,
                    15.542954,
                    73.095825,
                    -0.0036226334,
                    17.553223,
                    3049.0063,
                ],
            ),
            (
                // (the sedan and the police car measured again on 88fb6c9, before D-109: their
                // files had changed since, D-101's glass; they were [10.05491, 18.064835,
                // 77.298645, -2.5613002e-7, 17.977966, 4532.347] and [13.207279, 22.338829,
                // 101.89575, 0.0033662685, 26.431824, 3765.4585])
                // (taken again for D-204; it was [9.7919655, 17.880861, 75.31848, -5.0251003e-09,
                // 17.688293, 4367.5146])
                "vehicles/sedan.toml",
                // (taken again for D-202: its 20 cm sprung bumpers, solved at 40 steps always, as the game tends them; it was [9.7919655, 17.880861, 75.31848, -5.0251003e-9, 17.688293, 4367.5146])
                // (and on D-204's springs with D-202's bumpers, merged; it was [9.856671, 17.971817,
                // 76.3103, -0.0009275208, 17.60608, 4433.5605] on the springs alone)
                // (and again with its bumpers 1.70 m across; it was [9.950659, 17.646519, 75.82904,
                // -0.00082133635, 17.298584, 4545.4053])
                // (taken again for carscale, its file made 1.1 times its lengths and geared to drive as its file; it was [9.788873,
                // 17.663414, 75.638245, -0.00085213775, 17.300842, 4591.409])
                [
                    9.974338,
                    18.082716,
                    77.27606,
                    -0.0012104311,
                    17.735474,
                    4453.245,
                ],
            ),
            (
                // (taken again for D-204; it was [13.23177, 23.630907, 103.92023, 0.0043956023,
                // 29.437988, 5461.156])
                "vehicles/police.toml",
                // (taken again for D-202: its 20 cm sprung bumpers, solved at 40 steps always, as the game tends them; it was [13.23177, 23.630907, 103.92023, 0.0043956023, 29.437988, 5461.156])
                // (and on D-204's springs with D-202's bumpers, merged; it was [13.398149, 23.734255,
                // 104.798645, 0.006067879, 29.6875, 5500.0] on the springs alone)
                // (taken again for carscale, its file made 1.1 times its lengths and geared to drive as its file; it was
                // [13.335024, 22.496918, 104.210205, 0.000551091, 26.107788, 4672.541])
                [
                    13.43919,
                    21.921745,
                    100.06842,
                    0.0014638094,
                    25.47705,
                    3714.153,
                ],
            ),
            (
                // (D-85: its rider's feet below 2 m/s; it was [20.6705, 31.04745, 149.4679,
                // 7.758654, 57.926025, 7838.837])
                "vehicles/motorbike.toml",
                [
                    20.631887, 31.138264, 149.53796, 7.853147, 58.00769, 7966.3105,
                ],
            ),
        ] {
            let d = drives(path);
            println!("DRIVES {path}: {d:?}");
            for (now, then) in d.iter().zip(was) {
                assert!(
                    (now - then).abs() <= 1e-4 * then.abs().max(1.0),
                    "{path}: {d:?}, was {was:?}"
                );
            }
        }
    }

    /// oxijolt's sliding tyre (`wheels.sliding`, D-112): rolling, or slipping up to the end of
    /// Jolt's longitudinal curve, its limits are Jolt's; locked, its sliding friction is shared
    /// along and across as it slides.
    #[test]
    fn a_rolling_tyre_is_jolts_and_a_locked_one_slides() {
        use oxijolt::{SLIDE_FROM, sliding_limits};
        let rolling = sliding_limits(100.0, 1.2, 1.1, 0.0, 0.05);
        let at_the_curves_end = sliding_limits(100.0, 1.0, 1.1, SLIDE_FROM, 0.05);
        let straight = sliding_limits(100.0, 1.0, 1.1, 1.0, 0.05);
        let sideways = sliding_limits(100.0, 1.0, 1.0, 1.0, 60f32.to_radians());
        println!(
            "TYRE limits (along, across) for an impulse of 100: rolling {rolling:?}, slipping 0.2 {at_the_curves_end:?}, locked sliding straight {straight:?}, locked sliding at 60° {sideways:?}"
        );
        let near =
            |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
        assert!(near(rolling, (120.0, 110.0)) && near(at_the_curves_end, (100.0, 110.0)));
        assert!(straight.0 > 99.0 && straight.1 < 6.0);
        assert!((sideways.0 - 50.0).abs() < 1.0 && (sideways.1 - 86.6).abs() < 1.0);
    }

    #[test]
    fn the_files_wheels_are_as_before_tandems() {
        // D-112 added a tandem rear axle, front duals, an offset and a drive of none to every
        // vehicle's code: each file before it builds the same wheels in the same places, driven
        // as before (the layout D-53 left: front pair, rear pair, a dually's outer rear pair)
        for name in [
            "jeep",
            "jeep2",
            "sedan",
            "police",
            "motorbike",
            "dually",
            "cyber",
            // (and the cars that came beside it, D-109 and D-110)
            "wagon",
            "hatch",
            "mini",
            "muscle",
            "trackcar",
        ] {
            let file =
                load(&lab::motion::repo_root().join(format!("vehicles/{name}.toml"))).unwrap();
            let w = &file.wheels;
            let bike = file.kind == "bike";
            let (x, z) = (w.track / 2.0, w.wheelbase / 2.0);
            let rx = w.rear_track.unwrap_or(w.track) / 2.0;
            let mut was: Vec<(f32, f32)> = if bike {
                vec![(0.0, z), (0.0, -z)]
            } else {
                vec![(x, z), (-x, z), (rx, -z), (-rx, -z)]
            };
            if !bike && w.dual > 0.0 {
                was.extend([(rx + w.dual, -z), (-rx - w.dual, -z)]);
            }
            let driven_was: Vec<u32> = match (bike, w.dual > 0.0, w.drive.as_str()) {
                (true, ..) => vec![1],
                (_, _, "front") => vec![0, 1],
                (_, true, "rear") => vec![2, 3, 4, 5],
                (_, false, "rear") => vec![2, 3],
                (_, true, _) => vec![0, 1, 2, 3, 4, 5],
                _ => vec![0, 1, 2, 3],
            };
            assert_eq!(file.wheel_count(), was.len(), "{name}");
            assert_eq!(file.driven_wheels(), driven_was, "{name}");
            let mut world = new_world(1).unwrap();
            let mut rec = Recorder::new(DT, 0.002);
            let b = spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, true).unwrap();
            let built: Vec<(f32, f32)> = (0..was.len() as u32)
                .map(|i| {
                    let g = match b.vehicle {
                        Ride::Car(id) => {
                            world.vehicle_mut(id).ok().and_then(|c| c.wheel_geometry(i))
                        }
                        Ride::Bike(id) => {
                            world.vehicle_mut(id).ok().and_then(|c| c.wheel_geometry(i))
                        }
                        Ride::Tracked(id) => {
                            world.vehicle_mut(id).ok().and_then(|c| c.wheel_geometry(i))
                        }
                    };
                    g.map_or((f32::NAN, f32::NAN), |(p, _, _)| (p.x, p.z))
                })
                .collect();
            println!("WHEELS {name}: {built:?}");
            for (a, b) in built.iter().zip(&was) {
                assert!(
                    (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6,
                    "{name}: {built:?}, was {was:?}"
                );
            }
        }
    }

    #[test]
    fn a_dually_stands_on_six_wheels_and_drives_all_six() {
        // D-53, the owner: "a big lifted dualie with big tires"; the owner wants his trucks
        // 4WD. Two tyres each side of its rear axle, all six on the ground at rest, and full
        // throttle in first puts the engine's torque through every one of them.
        let file = load(&lab::motion::repo_root().join("vehicles/dually.toml")).unwrap();
        assert_eq!(file.wheel_count(), 6);
        assert_eq!(file.driven_wheels(), [0, 1, 2, 3, 4, 5]);
        let sedan = load(&lab::motion::repo_root().join("vehicles/sedan.toml")).unwrap();
        assert_eq!(
            (sedan.wheel_count(), sedan.driven_wheels()),
            (4, vec![2, 3])
        );
        let mut world = new_world(1).unwrap();
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, false).unwrap();
        assert_eq!(b.wheels.len(), 6, "a wheel drawn for each");
        for _ in 0..90 {
            b.set_input(&mut world, DriverInput::default());
            b.ride(&mut world);
            let _ = world.step(DT).unwrap();
        }
        let down = b.get(&world, "wheels_down");
        let (cp, cr) = (pos_of(&world, b.chassis), {
            let q = world.body(b.chassis).unwrap().rotation();
            Quat::from(q)
        });
        // where each wheel stands across the truck, m (+ left)
        let across: Vec<f32> = (0..6)
            .map(|i| {
                read!(world, b.vehicle, |v| v.wheel_world_transform(i))
                    .flatten()
                    .map_or(f32::NAN, |(p, _)| {
                        (cr.inverse() * (Vec3::new(p.x as f32, p.y as f32, p.z as f32) - cp)).x
                    })
            })
            .collect();
        let radius = file.wheels.radius;
        let mut torque = [0.0f32; 6];
        let gas = DriverInput {
            forward: 1.0,
            ..DriverInput::default()
        };
        for t in 0..30 {
            b.set_input(&mut world, gas);
            b.ride(&mut world);
            let _ = world.step(DT).unwrap();
            if t >= 20 {
                let wheels = read!(world, b.vehicle, |v| v.wheels()).unwrap_or_default();
                for (i, w) in wheels.iter().enumerate().take(6) {
                    torque[i] += w.longitudinal_lambda / DT * radius / 10.0;
                }
            }
        }
        println!(
            "DUALLY: {down} wheels down at rest, across {across:?} m; in first at full throttle, N·m at the road each wheel {:?}",
            torque.map(|t| t.round())
        );
        assert_eq!(down, 6.0, "all six on the ground");
        assert!(
            (across[4] - across[2] - file.wheels.dual).abs() < 0.01
                && (across[3] - across[5] - file.wheels.dual).abs() < 0.01,
            "the outer pair outside the inner"
        );
        let most = torque.iter().copied().fold(0.0f32, f32::max);
        assert!(
            torque.iter().all(|t| *t > 0.2 * most),
            "every wheel driven: {torque:?}"
        );
    }

    #[test]
    fn a_monster_trucks_tyres_stand_on_panels_and_are_felt() {
        // (D-132) its file checks; a panel of its own lowered into a wheel's sweep is a problem
        let root = lab::motion::repo_root();
        let file = load(&root.join(model_path("monster"))).expect("the file");
        assert!(file.wheels.over_panels && file.chassis.parts.len() == 4);
        assert!(file.panels_in_sweeps().is_empty());
        let mut low = load(&root.join(model_path("monster"))).expect("the file");
        let wing = low.panels.iter_mut().find(|p| p.id == "wing_l").unwrap();
        wing.at[1] = 1.0;
        assert_eq!(low.panels_in_sweeps(), vec![("wing_l".to_string(), 0)]);
        // standing on a plank of a panel's layer under its front left tyre (and the floor), its
        // wheel's cast meets the plank; with every other car's casts it passes through to the floor,
        // and through a plank of flesh's layer either way (D-93)
        for (over, layer) in [(true, PANEL), (false, PANEL), (true, FLESH)] {
            let mut file = load(&root.join(model_path("monster"))).expect("the file");
            file.wheels.over_panels = over;
            let mut world = new_world(1).expect("a world");
            let floor = world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(0.0, -1.0, 0.0))
                        .friction(0.9),
                )
                .unwrap();
            let plank = world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(0.6, 0.15, 0.6)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(1.45, 0.15, 1.7))
                        .object_layer(layer),
                )
                .unwrap();
            let mut rec = Recorder::new(DT, 0.002);
            let mut b = spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, true).unwrap();
            for _ in 0..120 {
                b.set_input(&mut world, DriverInput::default());
                let _ = world.step(DT).unwrap();
                b.break_welds(&mut world);
            }
            let Ride::Car(id) = b.vehicle else {
                panic!("a car")
            };
            let under: Vec<Option<BodyId>> = world
                .vehicle(id)
                .unwrap()
                .wheels()
                .iter()
                .map(|w| w.contact.as_ref().map(|c| c.body))
                .collect();
            let on_plank = over && layer == PANEL;
            println!(
                "MONSTER over panels {over}, the plank on layer {}: its front left wheel on the plank {}",
                layer.get(),
                under[0] == Some(plank)
            );
            assert_eq!(
                under[0],
                Some(if on_plank { plank } else { floor }),
                "over {over}"
            );
            assert!(under[1..].iter().all(|u| *u == Some(floor)), "over {over}");
        }
        // its tyres are felt: flesh (a zombie's layer, which no wheel's cast meets) slid at its front
        // left tyre from beside it stops at the tyre's outer face, where without its parts it slides
        // on in under the truck to its frame
        for parts in [true, false] {
            let mut file = load(&root.join(model_path("monster"))).expect("the file");
            if !parts {
                file.chassis.parts.clear();
            }
            let mut world = new_world(1).expect("a world");
            world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(0.0, -1.0, 0.0))
                        .friction(0.0),
                )
                .unwrap();
            let mut rec = Recorder::new(DT, 0.002);
            let mut b = spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, true).unwrap();
            for _ in 0..90 {
                b.set_input(&mut world, DriverInput::default());
                let _ = world.step(DT).unwrap();
            }
            // (floating at the tyre's middle's height)
            let crate_ = world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(0.2, 0.2, 0.2)).unwrap(),
                    &BodySettings::new_dynamic()
                        .object_layer(FLESH)
                        .position(RVec3::new(4.0, 1.0, 1.7))
                        .linear_velocity(oxijolt::Vec3::new(-4.0, 0.0, 0.0))
                        .gravity_factor(0.0)
                        .friction(0.0)
                        .mass(20.0),
                )
                .unwrap();
            let mut least = f32::MAX;
            for _ in 0..90 {
                b.set_input(&mut world, DriverInput::default());
                let _ = world.step(DT).unwrap();
                least = least.min(world.body(crate_).unwrap().position().x as f32);
            }
            println!(
                "MONSTER flesh slid at its tyre, its parts {parts}: its middle as near as x {least:.2}"
            );
            assert_eq!(least > 1.88, parts, "parts {parts}: {least:.2}");
        }
    }

    #[test]
    fn a_three_wheeler_stands_on_three_and_steers_its_front_one() {
        // D-109, the owner: "a tuk tuk: half motor cycle, half taxi". One wheel at the front in
        // the middle (Jolt's 0), steered; two at the back (1 left, 2 right), driven. Every file
        // with four wheels or six is built as before (`the_files_drive_as_they_did` and
        // `the_files_drive_as_they_did_on_six_wheels_code` hold their numbers to the digit).
        let root = lab::motion::repo_root();
        let file = load(&root.join("vehicles/tuktuk.toml")).unwrap();
        assert!(file.single_front());
        assert_eq!((file.wheel_count(), file.driven_wheels()), (3, vec![1, 2]));
        for model in [
            "sedan", "police", "jeep", "jeep2", "cyber", "dually", "wagon", "hatch", "mini",
        ] {
            let f = load(&root.join(model_path(model))).unwrap();
            assert!(!f.single_front() && f.wheel_count() >= 4, "{model}");
        }
        // (one front wheel and a dual rear, or on a bike: refused)
        let text = std::fs::read_to_string(root.join("vehicles/sedan.toml")).unwrap();
        let three = text.replace("wheelbase = 2.7", "front_wheels = 3\nwheelbase = 2.7");
        let dir = std::env::temp_dir().join(format!("gmat-three-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("three.toml");
        std::fs::write(&bad, three).unwrap();
        assert!(load(&bad).is_err(), "front_wheels 3");
        let mut world = new_world(1).unwrap();
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 100.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, false).unwrap();
        assert_eq!(b.wheels.len(), 3, "a wheel drawn for each");
        for _ in 0..90 {
            b.set_input(&mut world, DriverInput::default());
            b.ride(&mut world);
            let _ = world.step(DT).unwrap();
        }
        let down = b.get(&world, "wheels_down");
        let cp = pos_of(&world, b.chassis);
        let cr = Quat::from(world.body(b.chassis).unwrap().rotation());
        let place = |world: &PhysicsWorld, i: u32| {
            read!(world, b.vehicle, |v| v.wheel_world_transform(i))
                .flatten()
                .map_or(Vec3::NAN, |(p, _)| {
                    cr.inverse() * (Vec3::new(p.x as f32, p.y as f32, p.z as f32) - cp)
                })
        };
        let at: Vec<Vec3> = (0..3).map(|i| place(&world, i)).collect();
        // full right lock and the gas in first: the front wheel turns, the rear pair pushes
        let go = DriverInput {
            forward: 1.0,
            right: 1.0,
            ..DriverInput::default()
        };
        let mut torque = [0.0f32; 3];
        for t in 0..30 {
            b.set_input(&mut world, go);
            b.ride(&mut world);
            let _ = world.step(DT).unwrap();
            if t >= 20 {
                let wheels = read!(world, b.vehicle, |v| v.wheels()).unwrap_or_default();
                for (i, w) in wheels.iter().enumerate().take(3) {
                    torque[i] += w.longitudinal_lambda / DT * file.wheels.radius / 10.0;
                }
            }
        }
        let steer: Vec<f32> = read!(world, b.vehicle, |v| v.wheels())
            .unwrap_or_default()
            .iter()
            .map(|w| w.steer_angle.to_degrees())
            .collect();
        println!(
            "THREE: {down} wheels down at rest, at {at:?}; at full right lock the wheels steer {steer:?}°; in first, N·m at the road {:?}",
            torque.map(|t| t.round())
        );
        assert_eq!(down, 3.0, "all three on the ground");
        assert!(
            at[0].x.abs() < 0.01 && at[0].z > 0.9,
            "the front wheel in the middle"
        );
        assert!(at[1].x > 0.5 && at[2].x < -0.5 && at[1].z < -0.9 && at[2].z < -0.9);
        assert!(
            steer[0] < -30.0 && steer[1] == 0.0 && steer[2] == 0.0,
            "{steer:?}"
        );
        assert!(torque[0].abs() < 0.05 * torque[1] && torque[1] > 0.0 && torque[2] > 0.0);
    }
}

#[cfg(test)]
mod seam_tests {
    use super::*;

    /// D-187: a roof's seam rated from its metal and its size; the sedan's as it held before, the
    /// cyber truck's stainless many times a car's steel.
    #[test]
    fn a_roofs_seam_is_rated_from_its_metal() {
        let (sedan, arm) = seam_rating("steel", [1.56, 0.06, 1.7]).unwrap();
        println!(
            "SEAM sedan's roof {sedan:.0} N, its twist {:.0} N·m",
            sedan * arm
        );
        assert!((sedan - 8000.0).abs() < 50.0, "the sedan's roof {sedan}");
        let per = |m| seam_strength(m).unwrap();
        println!(
            "SEAM a metre: steel {:.0} N, truck {:.0} N, stainless {:.0} N",
            per("steel"),
            per("truck"),
            per("stainless")
        );
        assert!(per("stainless") > 10.0 * per("steel"));
        assert!(seam_rating("gold", [1.0, 0.1, 1.0]).is_none());
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let file = load(&root.join("vehicles/sedan.toml")).unwrap();
        let roof = file.panels.iter().find(|p| p.id == "roof").unwrap();
        // (its file's roof rated from its metal at the size it was made at, carscale: the sedan's
        // file says 1.1, so its seam's edge, and the twist's arm, are 1.1 times as long)
        let (made, made_arm) = seam_rating("steel", roof.size).unwrap();
        println!(
            "SEAM the sedan's file's roof, made at {}: {made:.0} N, its twist {:.0} N·m",
            file.made_at(),
            made * made_arm
        );
        assert!((made - sedan * file.made_at()).abs() < 1.0);
        assert_eq!(roof.breaks, made);
        assert_eq!(roof.twist_arm, Some(made_arm));
    }
}

/// Every file's `scale` left out, as `PLAY_CAR_SCALE='*=1'` (`sizes_off`).
static SIZES_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// From now every vehicle file is made at its own lengths, its `scale` left out (play's
/// `car_size` setting off, a triage switch, D-214: set once by the server before any file is
/// read; never in a test). `PLAY_CAR_SCALE`, when set, still wins.
pub fn sizes_off() {
    SIZES_OFF.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Carscale (a measure for the owner's review of the legs through the floor, never on by default):
/// `PLAY_CAR_SCALE`, `name=scale` pairs comma separated (`sedan=1.24,police=1.24`; `*=1.1` for
/// every file), the scale a file named so is made at.
pub fn car_scale(name: &str) -> Option<f32> {
    let Ok(spec) = std::env::var("PLAY_CAR_SCALE") else {
        // (play's `car_size` setting off, D-214: every file at its own lengths)
        return SIZES_OFF
            .load(std::sync::atomic::Ordering::Relaxed)
            .then_some(1.0);
    };
    spec.split(',').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        let k = k.trim();
        (k == name || k == "*")
            .then(|| v.trim().parse::<f32>().ok())
            .flatten()
            .filter(|s| s.is_finite() && *s > 0.0)
    })
}

impl VehicleFile {
    /// The size it was made at against its file's lengths (its `scale`, or `PLAY_CAR_SCALE`'s
    /// over it): what's drawn or placed from numbers written for its file's lengths goes times
    /// this.
    pub fn made_at(&self) -> f32 {
        self.scale.unwrap_or(1.0)
    }

    /// The vehicle made `s` times its size, every length of it (places, sizes, wheels, travel);
    /// its masses, strengths, engine and springs' frequencies as they were, its gearing, brakes and
    /// wheels' inertia so that it drives as its file (carscale: a bigger body, the same car).
    pub fn scale(&mut self, s: f32) {
        let v3 = |a: &mut [f32; 3]| a.iter_mut().for_each(|x| *x *= s);
        let c = &mut self.chassis;
        v3(&mut c.size);
        v3(&mut c.centre_of_mass);
        if let Some(h) = c.hull.as_mut() {
            for p in h.iter_mut() {
                p[0] *= s;
                p[1] *= s;
            }
        }
        for p in c.parts.iter_mut().chain(c.doorways.iter_mut()) {
            v3(&mut p.at);
            v3(&mut p.size);
        }
        let w = &mut self.wheels;
        for x in [
            &mut w.radius,
            &mut w.width,
            &mut w.track,
            &mut w.dual,
            &mut w.tandem,
            &mut w.offset,
            &mut w.wheelbase,
            &mut w.attach,
        ] {
            *x *= s;
        }
        w.suspension.iter_mut().for_each(|x| *x *= s);
        // (and it drives as its file: its wheels s times the radius push the road as hard and as
        // fast for the same engine, the same brakes and the same spin up, by a final drive, brakes
        // and an axle limit s times theirs and wheels s² times as hard to turn; the muscle car made
        // 1.21 times its size, geared as its file, no longer stepped its tail out on W in third)
        w.brake *= s;
        w.hand_brake *= s;
        w.inertia *= s * s;
        self.gearbox.final_ratio *= s;
        if let Some(a) = self.gearbox.axle_torque.as_mut() {
            *a *= s;
        }
        for x in [&mut w.rear_track, &mut w.front_radius, &mut w.front_width]
            .into_iter()
            .flatten()
        {
            *x *= s;
        }
        for p in self.panels.iter_mut() {
            v3(&mut p.at);
            v3(&mut p.size);
            if let Some(c) = p.crush.as_mut() {
                c[0] *= s;
            }
            // (what turns it is held by torques that grow with its arm, so a part s times the size
            // is held as today's under the same blow: its twist, its joints', its hinge's, its bend's)
            match p.twist.as_mut() {
                Some(t) => *t *= s,
                // (a third of its breaks if not given, D-25's: that over the longer arm)
                None if p.seam.is_none() && p.breaks > 0.0 => p.twist = Some(p.breaks / 3.0 * s),
                None => {}
            }
            for j in p.joints.iter_mut() {
                v3(&mut j.at);
                j.bends *= s;
            }
            if let Some(h) = p.hinge.as_mut() {
                v3(&mut h.at);
                h.bends *= s;
            }
            if let Some(q) = p.pin.as_mut() {
                v3(&mut q.at);
            }
            if let Some(b) = p.bend.as_mut() {
                v3(&mut b.at);
                b.bends *= s;
            }
            if let Some(l) = p.slide.as_mut() {
                if let Some(a) = l.at.as_mut() {
                    v3(a);
                }
                l.limits.iter_mut().for_each(|x| *x *= s);
            }
        }
        for sh in self.sheets.iter_mut() {
            sh.x.iter_mut().for_each(|x| *x *= s);
            sh.z.iter_mut().for_each(|x| *x *= s);
            sh.y *= s;
            sh.crown.iter_mut().for_each(|x| *x *= s);
        }
        if let Some(t) = self.tank.as_mut() {
            v3(&mut t.at);
        }
    }
}
