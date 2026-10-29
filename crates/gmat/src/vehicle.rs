//! Vehicles as data (D-14): a TOML file in `vehicles/` gives the chassis, the wheels, the
//! engine and gearbox, and the panels, which are bodies of their own welded to the chassis
//! and torn off when the weld carries more than they are rated for (the one breakage rule).
//! The drive is Jolt's wheeled vehicle: each wheel finds the ground by a cast, and the
//! engine, brakes and tyres act through the constraint. Nothing holds the vehicle upright;
//! it rolls when the physics says so.

use std::path::Path;

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, BodySettings, BroadPhaseLayer, CollisionGroup, CollisionLayers, ConstraintId,
    DriverInput, FixedConstraint, FixedConstraintSettings, GroupFilterTableBuilder, ObjectLayer,
    PhysicsWorld, RVec3, Shape, SliderConstraint, SliderConstraintSettings, SpringSettings,
    VehicleAntiRollBar, VehicleCollisionTester, VehicleDifferentialSettings, VehicleEngineSettings,
    VehicleId, VehicleTransmissionSettings, WheelSettings, WheeledVehicleSettings, WorldSettings,
};
use serde::Deserialize;

use lab::replay::{Kind, Recorder};
use lab::world::{DT, solver_steps};

/// The layers of a world with vehicles: the two every world has, then a panel's, which
/// collides with everything but which the wheels' casts never meet (a wheel would rest its
/// suspension on its own fender), and the wheels' casts' own, which has no bodies.
pub const PANEL: ObjectLayer = ObjectLayer::new(2);
pub const WHEEL_CAST: ObjectLayer = ObjectLayer::new(3);

/// A world for scenarios: `lab::world::new_world`'s settings with the vehicle layers.
pub fn new_world(workers: u32) -> Result<PhysicsWorld, oxijolt::WorldError> {
    let mut layers = CollisionLayers::new(2);
    let non_moving = layers.add_object_layer(BroadPhaseLayer::NON_MOVING);
    let moving = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let panel = layers.add_object_layer(BroadPhaseLayer::MOVING);
    let cast = layers.add_object_layer(BroadPhaseLayer::MOVING);
    debug_assert_eq!((panel, cast), (PANEL, WHEEL_CAST));
    layers
        .enable_collision(moving, non_moving)
        .enable_collision(moving, moving)
        .enable_collision(panel, non_moving)
        .enable_collision(panel, moving)
        .enable_collision(panel, panel)
        .enable_collision(cast, non_moving)
        .enable_collision(cast, moving);
    let (velocity_steps, position_steps) = solver_steps();
    PhysicsWorld::new(
        WorldSettings::default()
            .layers(layers)
            .worker_threads(workers)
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
    pub chassis: Chassis,
    pub wheels: Wheels,
    pub engine: Engine,
    pub gearbox: Gearbox,
    /// Seconds a weld's force is averaged over before it is judged against its rating. A
    /// rigid frame stops against a wall within one tick, a spike real metal, which bends
    /// over about a tenth of a second, never carries.
    #[serde(default = "weld_window")]
    pub weld_window: f32,
    #[serde(default, rename = "panel")]
    pub panels: Vec<Panel>,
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
}

/// Four wheels, two axles. `track` is centre to centre across, `wheelbase` front axle to
/// rear, `attach` the height where the suspension meets the chassis against the chassis
/// box's centre, `suspension` its shortest and longest, metres.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wheels {
    pub radius: f32,
    pub width: f32,
    pub track: f32,
    pub wheelbase: f32,
    #[serde(default)]
    pub attach: f32,
    pub suspension: [f32; 2],
    /// The suspension's spring, Hz, and its damping ratio.
    #[serde(default = "spring_hz")]
    pub frequency: f32,
    #[serde(default = "half")]
    pub damping: f32,
    /// The front wheels' steering lock, degrees.
    pub steer: f32,
    /// Which axle the engine drives: front, rear or all.
    pub drive: String,
    /// Each wheel's brake, N·m; the hand brake, on the rear wheels.
    pub brake: f32,
    pub hand_brake: f32,
    /// The anti-roll bars' stiffness, N·m/rad (0 for none).
    #[serde(default = "anti_roll")]
    pub anti_roll: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Engine {
    /// Peak torque, N·m.
    pub torque: f32,
    /// Idle and redline.
    pub rpm: [f32; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gearbox {
    pub ratios: Vec<f32>,
    pub reverse: Vec<f32>,
    /// The differential's ratio.
    #[serde(rename = "final")]
    pub final_ratio: f32,
}

/// A panel: a box at `at` (its centre against the chassis box's centre), welded to the
/// chassis; the weld lets go above `breaks` N, or `twist` N·m (a third of `breaks` by
/// default). A panel with `crush = [travel, force]` is mounted instead on a slider along the
/// vehicle's length: pushed back with more than `force` N it gives, up to `travel` metres,
/// and stays where it was pushed (a crash box crushing at a steady force); its mount tears
/// off as a weld does, from the force across it or at the end of its travel.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub id: String,
    pub at: [f32; 3],
    pub size: [f32; 3],
    pub mass: f32,
    pub breaks: f32,
    #[serde(default)]
    pub twist: Option<f32>,
    #[serde(default)]
    pub crush: Option<[f32; 2]>,
    #[serde(default = "olive")]
    pub colour: String,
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
fn weld_window() -> f32 {
    0.1
}
fn anti_roll() -> f32 {
    1000.0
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

fn colour(name: &str) -> u8 {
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
    let v: VehicleFile =
        toml::from_str(&text).map_err(|e| vec![format!("{}: {e}", path.display())])?;
    let mut errors = Vec::new();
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
    positive("wheels.track", w.track, &mut errors);
    positive("wheels.wheelbase", w.wheelbase, &mut errors);
    if !(w.suspension[0] >= 0.0 && w.suspension[1] > w.suspension[0]) {
        errors.push("wheels.suspension: [shortest, longest], longest above shortest".into());
    }
    if !["front", "rear", "all"].contains(&w.drive.as_str()) {
        errors.push(format!("wheels.drive {:?}: front, rear or all", w.drive));
    }
    if !(0.0..=60.0).contains(&w.steer) {
        errors.push("wheels.steer: degrees, 0 to 60".into());
    }
    positive("engine.torque", v.engine.torque, &mut errors);
    if !(v.engine.rpm[0] > 0.0 && v.engine.rpm[1] > v.engine.rpm[0]) {
        errors.push("engine.rpm: [idle, redline], redline above idle".into());
    }
    if !(v.weld_window >= 0.0 && v.weld_window <= 1.0) {
        errors.push("weld_window: seconds, 0 to 1".into());
    }
    if v.gearbox.ratios.is_empty() || v.gearbox.ratios.iter().any(|r| *r <= 0.0) {
        errors.push("gearbox.ratios: one or more, each positive".into());
    }
    if v.gearbox.reverse.iter().any(|r| *r >= 0.0) {
        errors.push("gearbox.reverse: each negative".into());
    }
    positive("gearbox.final", v.gearbox.final_ratio, &mut errors);
    let mut ids = std::collections::HashSet::new();
    for p in &v.panels {
        if !ids.insert(&p.id) {
            errors.push(format!("panel {:?} twice", p.id));
        }
        for (i, s) in p.size.iter().enumerate() {
            positive(&format!("panel {}.size[{i}]", p.id), *s, &mut errors);
        }
        positive(&format!("panel {}.mass", p.id), p.mass, &mut errors);
        positive(&format!("panel {}.breaks", p.id), p.breaks, &mut errors);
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
    if errors.is_empty() {
        Ok(v)
    } else {
        Err(errors
            .into_iter()
            .map(|e| format!("{}: {e}", path.display()))
            .collect())
    }
}

/// How a panel is held: welded, or on a crush slider.
#[derive(Clone, Copy)]
pub enum Mount {
    Weld(ConstraintId<FixedConstraint>),
    Crush(ConstraintId<SliderConstraint>),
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
}

/// A vehicle in a world.
pub struct Built {
    pub chassis: BodyId,
    pub vehicle: VehicleId,
    pub panels: Vec<PanelBody>,
    /// The recorder's handles for the wheels, when recorded.
    pub wheels: Vec<usize>,
    pub input: DriverInput,
    pub start: Vec3,
    pub start_rot: Quat,
}

/// Puts the vehicle on the ground at `at` (the point under the chassis's centre), facing
/// `heading` degrees (0 is +Z, 90 is +X). `group` keeps the chassis and its panels from
/// colliding with each other: a group id of its own per vehicle.
pub fn spawn(
    world: &mut PhysicsWorld,
    rec: &mut Recorder,
    file: &VehicleFile,
    group: u32,
    at: Vec3,
    heading: f32,
) -> Result<Built, Box<dyn std::error::Error>> {
    let rot = Quat::from_rotation_y(heading.to_radians());
    let w = &file.wheels;
    // The chassis's centre over the ground, the suspension near its longest: it settles.
    let rise = w.radius + w.suspension[1] - w.attach + 0.02;
    let centre = at + Vec3::Y * rise;
    let table = GroupFilterTableBuilder::new(1)?.build();
    let collision = CollisionGroup::new(&table, group, 0)?;
    let half = Vec3::from(file.chassis.size) / 2.0;
    let hull = Shape::new_box(half.into())?;
    let shape =
        Shape::new_offset_center_of_mass(&hull, Vec3::from(file.chassis.centre_of_mass).into())?;
    let chassis = world.create_body(
        &shape,
        &BodySettings::new_dynamic()
            .position(RVec3::new(centre.x, centre.y, centre.z))
            .rotation(rot.into())
            .mass(file.chassis.mass)
            .friction(0.6)
            .allow_sleeping(false)
            .collision_group(collision.clone()),
    )?;
    rec.rigid(
        chassis,
        Kind::Box,
        half.into(),
        colour(&file.chassis.colour),
    );
    // Jolt's wheel order and sides: up +Y, forward +Z, left +X.
    let (x, z) = (w.track / 2.0, w.wheelbase / 2.0);
    let spring = SpringSettings::FrequencyAndDamping {
        frequency: w.frequency,
        damping: w.damping,
    };
    let wheel = |x: f32, z: f32, front: bool| {
        WheelSettings::new(oxijolt::Vec3::new(x, w.attach, z))
            .radius(w.radius)
            .width(w.width)
            .suspension_min_length(w.suspension[0])
            .suspension_max_length(w.suspension[1])
            .suspension_spring(spring)
            .max_steer_angle(if front { w.steer.to_radians() } else { 0.0 })
            .max_brake_torque(w.brake)
            .max_hand_brake_torque(if front { 0.0 } else { w.hand_brake })
    };
    let wheels = vec![
        wheel(x, z, true),
        wheel(-x, z, true),
        wheel(x, -z, false),
        wheel(-x, -z, false),
    ];
    let axle = |l: u32, r: u32, share: f32| {
        VehicleDifferentialSettings::new(Some(l), Some(r))
            .differential_ratio(file.gearbox.final_ratio)
            .engine_torque_ratio(share)
    };
    let differentials = match w.drive.as_str() {
        "front" => vec![axle(0, 1, 1.0)],
        "rear" => vec![axle(2, 3, 1.0)],
        _ => vec![axle(0, 1, 0.5), axle(2, 3, 0.5)],
    };
    let mut settings = WheeledVehicleSettings::new(
        wheels,
        differentials,
        VehicleCollisionTester::cast_cylinder(WHEEL_CAST),
    )
    .engine(
        VehicleEngineSettings::default()
            .max_torque(file.engine.torque)
            .min_rpm(file.engine.rpm[0])
            .max_rpm(file.engine.rpm[1]),
    )
    .transmission(
        VehicleTransmissionSettings::default()
            .gear_ratios(file.gearbox.ratios.clone())
            .reverse_gear_ratios(file.gearbox.reverse.clone()),
    );
    if w.anti_roll > 0.0 {
        settings = settings.anti_roll_bars(vec![
            VehicleAntiRollBar::new(0, 1).stiffness(w.anti_roll),
            VehicleAntiRollBar::new(2, 3).stiffness(w.anti_roll),
        ]);
    }
    let vehicle = world.create_wheeled_vehicle(chassis, &settings)?;
    let mut panels = Vec::new();
    for p in &file.panels {
        let half = Vec3::from(p.size) / 2.0;
        let pos = centre + rot * Vec3::from(p.at);
        let body = world.create_body(
            &Shape::new_box(half.into())?,
            &BodySettings::new_dynamic()
                .position(RVec3::new(pos.x, pos.y, pos.z))
                .rotation(rot.into())
                .mass(p.mass)
                .friction(0.6)
                .object_layer(PANEL)
                .allow_sleeping(false)
                .collision_group(collision.clone()),
        )?;
        let point = RVec3::new(pos.x, pos.y, pos.z);
        let weld = match p.crush {
            None => Mount::Weld(world.create_constraint(
                chassis,
                body,
                &FixedConstraintSettings::new(
                    point,
                    (rot * Vec3::X).into(),
                    (rot * Vec3::Y).into(),
                ),
            )?),
            Some([travel, force]) => Mount::Crush(
                world.create_constraint(
                    chassis,
                    body,
                    &SliderConstraintSettings::new(
                        point,
                        (rot * Vec3::Z).into(),
                        (rot * Vec3::X).into(),
                    )
                    .limits(-travel, 0.0)
                    .max_friction_force(force),
                )?,
            ),
        };
        rec.rigid(body, Kind::Box, half.into(), colour(&p.colour));
        panels.push(PanelBody {
            id: p.id.clone(),
            body,
            at: Vec3::from(p.at),
            recent: std::collections::VecDeque::new(),
            window: ((file.weld_window / DT).round() as usize).max(1),
            weld: Some(weld),
            breaks: p.breaks,
            twist: p.twist.unwrap_or(p.breaks / 3.0),
        });
    }
    let wheel_handles = (0..4)
        .map(|_| rec.posed(Kind::Cylinder, [w.width / 2.0, w.radius, 0.0], 6))
        .collect();
    Ok(Built {
        chassis,
        vehicle,
        panels,
        wheels: wheel_handles,
        input: DriverInput::default(),
        start: centre,
        start_rot: rot,
    })
}

impl Built {
    /// The driver's controls from now on.
    pub fn set_input(&mut self, world: &mut PhysicsWorld, input: DriverInput) {
        self.input = input;
        if let Ok(mut v) = world.vehicle_mut(self.vehicle) {
            let _ = v.set_driver_input(input);
        }
    }

    /// Tears off every panel whose weld carried more than it is rated for in the last step;
    /// returns each torn panel's id and the force or torque that did it.
    pub fn break_welds(&mut self, world: &mut PhysicsWorld) -> Vec<(String, String)> {
        let mut torn = Vec::new();
        for p in self.panels.iter_mut() {
            let Some(mount) = p.weld else { continue };
            let now = match mount {
                Mount::Weld(weld) => match world.constraint(weld) {
                    Ok(c) => (
                        glam::Vec3::from(c.total_lambda_position()).length() / DT,
                        glam::Vec3::from(c.total_lambda_rotation()).length() / DT,
                    ),
                    Err(_) => continue,
                },
                // Across the slider, and along it once it has run out of travel; its giving
                // along the way is the crush, not a load on the mount.
                Mount::Crush(slider) => match world.constraint(slider) {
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
            };
            p.recent.push_back(now);
            if p.recent.len() > p.window {
                p.recent.pop_front();
            }
            // Averaged over the window (a fresh weld's missing ticks count as zero).
            let n = p.window as f32;
            let force = p.recent.iter().map(|r| r.0).sum::<f32>() / n;
            let torque = p.recent.iter().map(|r| r.1).sum::<f32>() / n;
            if force > p.breaks || torque > p.twist {
                let _ = match mount {
                    Mount::Weld(weld) => world.remove_constraint(weld),
                    Mount::Crush(slider) => world.remove_constraint(slider),
                };
                p.weld = None;
                let why = if force > p.breaks {
                    format!("{:.1} kN", force / 1000.0)
                } else {
                    format!("{:.1} kN·m", torque / 1000.0)
                };
                torn.push((p.id.clone(), why));
            }
        }
        torn
    }

    /// The wheels' poses into the recorder, for the next capture.
    pub fn pose_wheels(&self, world: &PhysicsWorld, rec: &mut Recorder) {
        let Ok(v) = world.vehicle(self.vehicle) else {
            return;
        };
        for (i, h) in self.wheels.iter().enumerate() {
            if let Some((p, r)) = v.wheel_world_transform(i as u32) {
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
                .filter_map(|p| match p.weld {
                    Some(Mount::Crush(c)) => {
                        world.constraint(c).ok().map(|c| -c.current_position())
                    }
                    _ => None,
                })
                .fold(0.0, f32::max),
            "drift" => self
                .panels
                .iter()
                .filter(|p| matches!(p.weld, Some(Mount::Weld(_))))
                .filter_map(|p| world.body(p.body).ok().map(|b| (p, b)))
                .map(|(p, b)| {
                    (Vec3::from(b.position()) - (pos_of(world, self.chassis) + rot * p.at)).length()
                })
                .fold(0.0, f32::max),
            "lost" => self.panels.iter().filter(|p| p.weld.is_none()).count() as f32,
            "rpm" => world
                .vehicle(self.vehicle)
                .map(|v| v.engine_rpm())
                .unwrap_or(f32::NAN),
            "gear" => world
                .vehicle(self.vehicle)
                .map(|v| v.current_gear() as f32)
                .unwrap_or(f32::NAN),
            "wheels_down" => world
                .vehicle(self.vehicle)
                .map(|v| v.wheels().iter().filter(|w| w.contact.is_some()).count() as f32)
                .unwrap_or(f32::NAN),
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
];
