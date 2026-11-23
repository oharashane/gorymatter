//! A helicopter (D-134; the owner said "sure" to it among the sandbox plan's vehicles, D-124; the
//! plan's words: "Climb and descend on W and S, tilt with the mouse, turn on A and D; the rotor is a
//! real spinning part that chops zombies and breaks on walls. Lift and tail-rotor forces on a rigid
//! body each tick; Jolt has no helicopter built in.").
//!
//! - **The rotor is a body on a joint, driven by a motor.** It is one of the vehicle's panels (its
//!   `[rotor] panel`): a box from tip to tip, both blades and the hub in one rigid body, its middle
//!   on the mast, hung on a hinge about the mast with no limits. The hinge's motor
//!   (`crate::powered`, asked to `spin`) is its engine through a governor: it asks for the rotor's
//!   speed with at most the engine's torque (its power over its speed, less as the air thins, a
//!   piston engine's), and while the rotor is under nine tenths of its speed with the torque its
//!   clutch passes (`spin_up`). Off, the motor is free and the rotor runs down on its own drag and
//!   its transmission's (`friction`); slow enough, with nobody flying it or its skids down, its
//!   brake stops it. The rotor's turning is Jolt's: what slows it, the air and anything it hits,
//!   slows it, and what the motor gives, the hinge gives back to the airframe (its torque, which the
//!   tail rotor holds). One body, not three: a blade welded to a hub turning 40 degrees a tick
//!   would leave its weld on every tick, its centre going on along a straight line while the hub
//!   turned.
//! - **Its lift is a force each tick** (`Built::fly`): blade element and momentum theory at the
//!   rotor's own speed, the collective's pitch, the air's density at its height and the hub's
//!   velocity through the air (its climb against its thrust and its speed across the disc), the
//!   thrust along the disc's axis at the hub, on the airframe. The disc is the mast's axis tilted
//!   by the cyclic, lagging the airframe's own pitch and roll (`lock`) and blown back by its speed
//!   across it; a hingeless rotor's hub also turns the airframe toward its tilt (`hub`). The power
//!   it takes (induced, climbing and its blades' drag) is a torque on the rotor, which the motor
//!   must give. Near the ground the thrust grows (Cheeseman and Bennett's ground effect).
//! - **The tail rotor** is a panel too, drawn turning; while it is on, its thrust (the same theory,
//!   its pitch from the pedals, its speed the main rotor's through its gearing) pushes the tail
//!   sideways. Torn off, nothing holds the main rotor's torque.
//! - **The airframe's drag** (its front, side and top as flat plates, the fin and the stabiliser at
//!   the tail) is a force at its middle and at the tail.
//! - **The blades break by their material** (`Built::after_flight`): what the rotor lost of its
//!   spin through the step that neither the motor, the air nor its friction took is what it struck;
//!   that over the step is the moment at a blade's root, averaged over the panel's weld window, and
//!   past its root's strength (`blade_root`) the struck blade comes off. A one-bladed rotor flings
//!   its remaining blade round: past the mast's strength (the rotor panel's `twist`) at its base
//!   the mast goes too. The mast also tears as any panel's hinge does (`breaks`, `twist`). A
//!   machine that has lost a blade has half its lift; one that has lost its rotor has none.
//! - **The assist** (`Pilot`, the game's `heli_assist`): what the keys and the mouse ask for, met
//!   through the same controls. Off, W and S move the collective lever, the mouse tilts the disc
//!   and A and D are the pedals, as a pilot's hands and feet.

use std::collections::VecDeque;

use glam::{Quat, Vec3};
use oxijolt::{
    Activation, BodyId, BodySettings, HingeConstraintSettings, PhysicsWorld, QueryFilter, RVec3,
    RayCast, Shape,
};
use serde::Deserialize;

use crate::powered::Motor;
use crate::vehicle::{Built, ChassisPart, Engine, Gearbox, Mount, PANEL, VehicleFile, Wheels};
use lab::world::DT;

/// The air at sea level, kg/m³, and standard gravity.
pub const RHO0: f32 = 1.225;
pub const G: f32 = 9.81;

/// The air's density at `height` m (the International Standard Atmosphere's troposphere; the
/// town's ground is sea level).
pub fn density(height: f32) -> f32 {
    RHO0 * (1.0 - 2.25577e-5 * height.max(0.0)).max(0.05).powf(4.25588)
}

/// A helicopter's skids: two tubes under it, `track` m apart (centre to centre), each `length` m
/// long, their middles `ahead` m along from the chassis's centre, their bottoms `bottom` m under
/// it (negative), `tube` m thick. They are boxes of the chassis's own body (`complete`).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Skids {
    pub track: f32,
    pub length: f32,
    #[serde(default)]
    pub ahead: f32,
    pub bottom: f32,
    pub tube: f32,
}

/// The main rotor (see the module's note). Lengths in metres, angles in degrees.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct RotorSpec {
    /// The panel that is the rotor: a box from tip to tip along its x, hung on a hinge about the
    /// mast whose limits are a whole turn.
    pub panel: String,
    /// Its blades (two: the panel's halves) and their chord.
    pub blades: u32,
    pub chord: f32,
    /// Its radius, to the blades' tips.
    pub radius: f32,
    /// Its speed, governed, rpm.
    pub rpm: f32,
    /// The blades' lift per radian (a thin aerofoil's 2π, less for a real one), their drag
    /// (profile) coefficient, and the share by which the induced power exceeds the ideal.
    #[serde(default = "lift_slope")]
    pub lift_slope: f32,
    #[serde(default = "blade_drag")]
    pub drag: f32,
    #[serde(default = "induced")]
    pub induced: f32,
    /// The thrust coefficient over the solidity past which the blades stall.
    #[serde(default = "stall")]
    pub stall: f32,
    /// The collective's pitch at three quarters of the radius, its lever down and up.
    pub pitch: [f32; 2],
    /// The most the cyclic tilts the disc from the mast.
    pub tilt: f32,
    /// Its Lock number (the blades' air forces over their inertia): the disc lags the airframe's
    /// pitch and roll by 16/(Lock × speed) seconds of it.
    pub lock: f32,
    /// A hingeless hub's moment on the airframe for each degree the disc tilts from the mast, N·m.
    #[serde(default)]
    pub hub: f32,
    /// The engine's most power at the rotor (kW, at sea level; a piston engine's, falling with the
    /// air's density), the torque its clutch passes while the rotor spins up (N·m), the
    /// transmission's and the hub's drag (N·m), the rotor brake's torque (N·m) and the share of
    /// its speed under which the brake is used.
    pub power: f32,
    pub spin_up: f32,
    pub friction: f32,
    pub brake: f32,
    #[serde(default = "brake_below")]
    pub brake_below: f32,
    /// What a blade's root holds in bending in the rotor's plane (N·m: its section's modulus times
    /// its metal's strength), and the mast's length from the gearbox to the hub (m), for a lost
    /// blade's fling.
    pub blade_root: f32,
    pub mast: f32,
}

fn lift_slope() -> f32 {
    5.7
}
fn blade_drag() -> f32 {
    0.010
}
fn induced() -> f32 {
    1.15
}
fn stall() -> f32 {
    0.14
}
fn brake_below() -> f32 {
    0.4
}

impl RotorSpec {
    /// Its governed speed, rad/s.
    pub fn omega(&self) -> f32 {
        self.rpm * std::f32::consts::TAU / 60.0
    }

    /// Its engine as a motor on its hinge: the most torque at its speed, its speed in degrees a
    /// second.
    pub fn motor(&self) -> Motor {
        Motor {
            torque: self.power * 1000.0 / self.omega(),
            speed: self.rpm * 6.0,
            steps: None,
        }
    }

    /// Its solidity with `blades` of them on.
    pub fn solidity(&self, blades: f32) -> f32 {
        blades * self.chord / (std::f32::consts::PI * self.radius)
    }
}

/// The tail rotor: the panel it is, its hub against the chassis's centre and the way its thrust
/// pushes the tail at a pitch above 0 (a unit vector in the chassis's frame), its radius, blades
/// and chord, its speed over the main rotor's, its pitch at the pedals' ends (degrees).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct TailSpec {
    pub panel: String,
    pub at: [f32; 3],
    pub axis: [f32; 3],
    pub radius: f32,
    pub blades: u32,
    pub chord: f32,
    pub gear: f32,
    pub pitch: [f32; 2],
    #[serde(default = "lift_slope")]
    pub lift_slope: f32,
    #[serde(default = "blade_drag")]
    pub drag: f32,
}

/// The airframe's drag: flat-plate areas (m², drag coefficient times area) flying forward,
/// sideways and up or down, of which the fin's (side) and the stabiliser's (top) are at the tail,
/// `fin_at` and `stab_at` m along from the chassis's centre. And its cargo hook (`hook`, against
/// the chassis's centre), under its belly, where a sling's rope will tie (D-14; not yet: see
/// `Built::hook_point`).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Airframe {
    pub front: f32,
    pub side: f32,
    pub top: f32,
    pub fin: f32,
    pub fin_at: f32,
    pub stab: f32,
    pub stab_at: f32,
    #[serde(default)]
    pub hook: Option<[f32; 3]>,
}

/// A helicopter's file made whole for `load` (D-134): its skids' tubes as boxes of its chassis,
/// and the wheels, engine and gearbox Jolt's vehicle needs (`hidden_wheels`). What is wrong with
/// it, if anything.
pub fn complete(v: &mut VehicleFile) -> Vec<String> {
    let mut errors = Vec::new();
    let (Some(sk), Some(r)) = (v.skids.clone(), v.rotor.clone()) else {
        errors.push("a helicopter needs [skids] and [rotor]".into());
        return errors;
    };
    if v.airframe.is_none() {
        errors.push("a helicopter needs [airframe]".into());
    }
    if !(sk.track > 0.0 && sk.length > 0.0 && sk.tube > 0.0 && sk.bottom < 0.0) {
        errors.push("skids: track, length and tube above 0, bottom under the chassis".into());
    }
    if r.blades != 2 {
        errors.push("rotor.blades: two, the panel's halves".into());
    }
    let positive = [
        ("rotor.radius", r.radius),
        ("rotor.chord", r.chord),
        ("rotor.rpm", r.rpm),
        ("rotor.lift_slope", r.lift_slope),
        ("rotor.drag", r.drag),
        ("rotor.induced", r.induced),
        ("rotor.stall", r.stall),
        ("rotor.lock", r.lock),
        ("rotor.power", r.power),
        ("rotor.spin_up", r.spin_up),
        ("rotor.brake", r.brake),
        ("rotor.blade_root", r.blade_root),
        ("rotor.mast", r.mast),
    ];
    for (name, x) in positive {
        if !(x > 0.0 && x.is_finite()) {
            errors.push(format!("{name} must be positive, not {x}"));
        }
    }
    if !(r.pitch[1] > r.pitch[0] && r.tilt > 0.0 && r.tilt <= 20.0) {
        errors.push("rotor.pitch [down, up] rising; rotor.tilt above 0 to 20 degrees".into());
    }
    if r.omega() * 1.06 > oxijolt::limits::MAX_ANGULAR_VELOCITY {
        errors.push(format!(
            "rotor.rpm: Jolt turns a body no faster than {:.0} rpm, and the airframe turns too",
            oxijolt::limits::MAX_ANGULAR_VELOCITY * 60.0 / std::f32::consts::TAU / 1.06
        ));
    }
    match v.panels.iter().find(|p| p.id == r.panel) {
        Some(p) => match &p.hinge {
            Some(h) if h.limits[1] - h.limits[0] >= 360.0 && h.motor.is_none() => {
                if (p.size[0] / 2.0 - r.radius).abs() > 0.01 {
                    errors.push(format!(
                        "panel {}: its length is the rotor's diameter, {:.2} m",
                        p.id,
                        2.0 * r.radius
                    ));
                }
            }
            _ => errors.push(format!(
                "panel {}: the rotor hangs on a hinge whose limits are a whole turn, with no motor of its own (its engine is its [rotor]'s)",
                p.id
            )),
        },
        None => errors.push(format!("rotor.panel {:?}: no panel of that id", r.panel)),
    }
    if let Some(t) = &v.tail_rotor {
        if !v.panels.iter().any(|p| p.id == t.panel) {
            errors.push(format!(
                "tail_rotor.panel {:?}: no panel of that id",
                t.panel
            ));
        }
        if Vec3::from(t.axis).length() < 1e-3
            || !(t.radius > 0.0 && t.chord > 0.0 && t.gear > 0.0 && t.blades > 0)
            || !(t.pitch[1] > t.pitch[0])
        {
            errors.push(
                "tail_rotor: an axis, radius, chord, gear and blades above 0, pitch rising".into(),
            );
        }
    }
    // the skids' tubes, boxes of the chassis's own body
    for x in [sk.track / 2.0, -sk.track / 2.0] {
        v.chassis.parts.push(ChassisPart {
            at: [x, sk.bottom + sk.tube / 2.0, sk.ahead],
            size: [sk.tube, sk.tube, sk.length],
        });
    }
    let (w, e, g) = hidden_wheels(&sk);
    v.wheels = w;
    v.engine = e;
    v.gearbox = g;
    errors
}

/// What Jolt's vehicle needs and a helicopter does not use: four small wheels inside its skids'
/// tubes near their ends, whose casts end 3 cm over the tubes' bottoms, so they never reach the
/// ground the skids stand on; an engine and a gearbox nothing ever puts in gear (`drive = none`,
/// the trailer's, D-112).
pub fn hidden_wheels(sk: &Skids) -> (Wheels, Engine, Gearbox) {
    let wheels = Wheels {
        radius: 0.02,
        width: 0.02,
        track: sk.track,
        wheelbase: sk.length * 0.6,
        offset: sk.ahead,
        attach: sk.bottom + sk.tube + 0.06,
        suspension: [0.0, 0.01],
        steer: 0.0,
        drive: "none".into(),
        brake: 1.0,
        hand_brake: 1.0,
        ..Wheels::default()
    };
    let engine = Engine {
        torque: 1.0,
        rpm: [600.0, 1000.0],
        shift: [900.0, 700.0],
        ..Engine::default()
    };
    let gearbox = Gearbox {
        ratios: vec![1.0],
        reverse: vec![-1.0],
        final_ratio: 1.0,
        ..Gearbox::default()
    };
    (wheels, engine, gearbox)
}

/// What the pilot's hands and feet (or the assist) ask of it this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    /// The collective lever, 0 (down) to 1 (up).
    pub collective: f32,
    /// The cyclic: the disc tilted forward (positive) and to the right (positive), each −1 to 1
    /// of `RotorSpec::tilt`.
    pub cyclic: [f32; 2],
    /// The pedals, −1 to 1 of the tail rotor's pitch from its least to its most: more pitch turns
    /// the nose to the left.
    pub pedal: f32,
    /// Its engine running (the rotor driven), and its rotor brake allowed.
    pub engine: bool,
    pub brake: bool,
}

/// What it did last tick, for the page, the assist and the measures.
#[derive(Debug, Clone, Copy, Default)]
pub struct Flight {
    /// The rotor's speed against the airframe, rad/s; its thrust (N), the power it took (W) and
    /// the engine's most at this height (W); the tail rotor's thrust (N).
    pub omega: f32,
    pub thrust: f32,
    pub power: f32,
    pub engine_most: f32,
    pub tail_thrust: f32,
    /// The ground effect's share on the thrust, and how far the hub stands over what is under it
    /// (m; none within twice its radius).
    pub ground: f32,
    pub hub_height: Option<f32>,
    /// The skids' bottoms over what is under them (m, from the hub's height; none, high up).
    pub clearance: Option<f32>,
    /// The collective's pitch (degrees), the induced inflow's share of the tip speed.
    pub pitch: f32,
    pub inflow: f32,
    /// What it was asked.
    pub controls: Controls,
    /// The vehicle's own mass (its chassis and the panels still on it), kg.
    pub mass: f32,
}

/// A helicopter's flight as it goes (`Built::heli`).
#[derive(Debug, Clone)]
pub struct Heli {
    /// The rotor's panel and the tail rotor's, by index.
    pub rotor: usize,
    pub tail: Option<usize>,
    /// Which of its blades are on: the one at the panel's +x end, the one at its −x end.
    pub blades: [bool; 2],
    /// The rotor's spin before the step about its axis (N·m·s) and what the air and its friction
    /// put on it through the step (N·m·s), for what it struck.
    before: Option<(f32, f32)>,
    /// The moment at a blade's root each tick (N·m) and the mast's bending from strikes (N·m),
    /// the panel's weld window long.
    roots: VecDeque<f32>,
    masts: VecDeque<f32>,
    window: usize,
    /// The rotor's pose at the end of the last tick, for its blades' sweep through this one.
    last: Option<(Vec3, Quat)>,
    /// What its blades struck this tick: the body, the point, the impulse on it (N·s), the
    /// blade's speed there (m/s); play reads it for its sounds and its strikes.
    pub struck: Vec<Strike>,
    /// The rotor's pose at the last tick's end and at this one's, for play's sweep through flesh;
    /// none while its rotor is off its mast.
    pub swept: Option<((Vec3, Quat), (Vec3, Quat))>,
    /// What play's sweep struck lately (a body, ticks left before it may be struck again).
    pub recent: Vec<(BodyId, u32)>,
    /// Its rotor off its mast and made again as a loose body (`Built::free_rotor`).
    pub freed: bool,
    /// The induced inflow last tick, main and tail (warm starts).
    inflow: f32,
    tail_inflow: f32,
    /// What it did last tick.
    pub out: Flight,
    /// The assist's state.
    pub pilot: Pilot,
}

/// Something solid a blade's sweep met (`Built::after_flight`): the body, the blade (0: the
/// panel's +x end), the point, the impulse it was given (N·s), and the blade's speed against it
/// there (m/s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    pub body: BodyId,
    pub blade: usize,
    pub at: Vec3,
    pub impulse: Vec3,
    pub speed: f32,
}

/// The friction between a blade and what it strikes; and the blade's line is traced from the hub
/// to its tip at every `SWEEP_STEP` radians of its turn through a tick (at most `SWEEP_MOST`
/// lines a blade): a head 0.24 m across 3 m out is 0.08 radians of the turn.
pub const STRIKE_FRICTION: f32 = 0.5;
pub const SWEEP_STEP: f32 = 0.05;
pub const SWEEP_MOST: usize = 24;

/// The blade lines of a sweep from pose `last` to pose `now` of a rotor reaching `reach` from its
/// hub along its own x: for each step through the turn, its hub and each blade's tip (+x, −x).
pub fn blade_lines(last: (Vec3, Quat), now: (Vec3, Quat), reach: f32) -> Vec<(Vec3, [Vec3; 2])> {
    let turn = (last.1.inverse() * now.1).normalize();
    let angle = 2.0 * turn.w.clamp(-1.0, 1.0).acos();
    let angle = if angle > std::f32::consts::PI {
        std::f32::consts::TAU - angle
    } else {
        angle
    };
    let n = ((angle / SWEEP_STEP).ceil() as usize).clamp(1, SWEEP_MOST);
    (1..=n)
        .map(|k| {
            let s = k as f32 / n as f32;
            let (hub, rot) = (last.0.lerp(now.0, s), last.1.slerp(now.1, s));
            (
                hub,
                [hub + rot * Vec3::X * reach, hub - rot * Vec3::X * reach],
            )
        })
        .collect()
}

/// What came of a tick's strikes (`Built::after_flight`).
#[derive(Debug, Clone, PartialEq)]
pub enum Broke {
    /// A blade came off (0: the panel's +x end, 1: its −x end), at this root moment (N·m),
    /// flying as this body; and whether the mast went too.
    Blade {
        side: usize,
        moment: f32,
        body: BodyId,
        mast: bool,
    },
}

impl Heli {
    /// The flight of a helicopter just built, if its file has a rotor whose panel was made.
    pub fn new(file: &VehicleFile, built: &Built) -> Option<Heli> {
        let r = file.rotor.as_ref()?;
        let rotor = built.panels.iter().position(|p| p.id == r.panel)?;
        let tail = file
            .tail_rotor
            .as_ref()
            .and_then(|t| built.panels.iter().position(|p| p.id == t.panel));
        let window = ((file.weld_window / DT).round() as usize).max(1);
        Some(Heli {
            rotor,
            tail,
            blades: [true, true],
            before: None,
            roots: VecDeque::new(),
            masts: VecDeque::new(),
            window,
            last: None,
            struck: Vec::new(),
            swept: None,
            recent: Vec::new(),
            freed: false,
            inflow: 0.05,
            tail_inflow: 0.05,
            out: Flight::default(),
            pilot: Pilot::default(),
        })
    }

    /// Its blades still on.
    pub fn blades_on(&self) -> usize {
        self.blades.iter().filter(|b| **b).count()
    }
}

/// One rotor's thrust coefficient and induced inflow (both over its tip speed), by blade element
/// theory (uniform inflow, its pitch at three quarters of the radius) and momentum theory with
/// Glauert's forward flight: `sigma` its solidity, `a` its lift slope, `theta` its pitch (rad),
/// `mu` its speed across the disc and `lc` its speed along its thrust (over the tip speed),
/// `most` the thrust coefficient where its blades stall, `li` last tick's inflow. In a steep
/// descent momentum theory has no answer (the vortex ring), and the inflow is held to at least
/// twice the hover's for that thrust.
pub fn bem(sigma: f32, a: f32, theta: f32, mu: f32, lc: f32, most: f32, li: f32) -> (f32, f32) {
    let mut li = if li.is_finite() { li } else { 0.05 };
    let ct_of = |li: f32| {
        let lam = lc + li;
        (sigma * a / 2.0 * (theta / 3.0 * (1.0 + 1.5 * mu * mu) - lam / 2.0))
            .clamp(-0.3 * most, most)
    };
    for _ in 0..12 {
        let ct = ct_of(li);
        let lam = lc + li;
        let floor = 0.5 * (ct.abs() / 2.0).sqrt();
        let denom = (mu * mu + lam * lam).sqrt().max(floor).max(1e-3);
        li = 0.5 * li + 0.5 * ct / (2.0 * denom);
    }
    (ct_of(li), li)
}

impl Built {
    /// Its bodies, for a query that must not see them.
    pub fn own_bodies(&self) -> Vec<BodyId> {
        std::iter::once(self.chassis)
            .chain(self.panels.iter().map(|p| p.body))
            .collect()
    }

    /// A helicopter's tick before the step (D-134): its engine and brake on its rotor's motor, and
    /// the main rotor's thrust and torque, the tail rotor's thrust and the airframe's drag as
    /// forces. Nothing if it is not a helicopter.
    pub fn fly(&mut self, world: &mut PhysicsWorld, file: &VehicleFile, c: &Controls) {
        let (Some(spec), Some(air)) = (file.rotor.as_ref(), file.airframe.as_ref()) else {
            return;
        };
        let own = self.own_bodies();
        let chassis = self.chassis;
        let mass = std::iter::once(chassis)
            .chain(
                self.panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .filter_map(|b| world.body(b).ok().and_then(|b| b.mass()))
            .sum::<f32>();
        let Some(h) = self.heli.as_mut() else {
            return;
        };
        let Ok(cb) = world.body(chassis) else {
            return;
        };
        let (cp, cr) = (Vec3::from(cb.position()), Quat::from(cb.rotation()));
        let (cv, cw) = (
            Vec3::from(cb.linear_velocity()),
            Vec3::from(cb.angular_velocity()),
        );
        let com = cp + cr * Vec3::from(file.chassis.centre_of_mass);
        let vel_at = |x: Vec3| cv + cw.cross(x - com);
        let mast = cr * Vec3::Y;
        let (attached, rotor, rp_at) = {
            let rp = &self.panels[h.rotor];
            (rp.weld.is_some(), rp.body, rp.at)
        };
        let (rpos, rw) = match world.body(rotor) {
            Ok(b) => (Vec3::from(b.position()), Vec3::from(b.angular_velocity())),
            Err(_) => (cp + cr * rp_at, cw),
        };
        let omega = if attached { (rw - cw).dot(mast) } else { 0.0 };
        let rho = density(rpos.y);
        let omega_n = spec.omega();
        let engine_most = spec.power * 1000.0 * rho / RHO0;
        // the engine and the brake on the rotor's motor
        if let Some(m) = self.panels[h.rotor].powered.as_mut() {
            if c.engine && attached {
                let most = engine_most / omega_n;
                let q = if omega < 0.9 * omega_n {
                    spec.spin_up.min(most)
                } else {
                    most
                };
                m.spin(omega_n, q);
            } else if c.brake && attached && omega.abs() < spec.brake_below * omega_n {
                m.spin(0.0, spec.brake);
            } else {
                m.free();
            }
        }
        // what is under the hub: the ground effect, and the skids' clearance
        let reach = 2.0 * spec.radius;
        let down = world
            .cast_ray(
                &RayCast::new(
                    RVec3::new(rpos.x, rpos.y, rpos.z),
                    oxijolt::Vec3::new(0.0, -reach, 0.0),
                ),
                &QueryFilter::new().exclude_bodies(&own),
            )
            .ok()
            .flatten()
            .map(|hit| hit.fraction * reach);
        let skid_drop = file
            .skids
            .as_ref()
            .map_or(0.0, |sk| (rp_at.y - sk.bottom).max(0.0));
        let clearance = down.map(|z| z - skid_drop * mast.y.max(0.2));
        let blades = h.blades_on() as f32;
        let theta = (spec.pitch[0]
            + c.collective.clamp(0.0, 1.0) * (spec.pitch[1] - spec.pitch[0]))
            .to_radians();
        let (mut thrust, mut torque, mut power, mut ge) = (0.0, 0.0, 0.0, 1.0);
        let r = spec.radius;
        let area = std::f32::consts::PI * r * r;
        let tip = omega.abs() * r;
        let sigma = spec.solidity(blades);
        let mut forces: Vec<(Vec3, Vec3)> = Vec::new();
        let mut hub_moment = Vec3::ZERO;
        if attached && blades > 0.0 && tip > 5.0 {
            // the disc: the mast tilted by the cyclic, lagging the airframe's pitch and roll
            let tilt = spec.tilt.to_radians();
            let lag = 16.0 / (spec.lock * omega.abs());
            let (left, fwd) = (cr * Vec3::X, cr * Vec3::Z);
            let lon = c.cyclic[0].clamp(-1.0, 1.0) * tilt - lag * cw.dot(left);
            let lat = c.cyclic[1].clamp(-1.0, 1.0) * tilt - lag * cw.dot(fwd);
            let n0 = cr * (Quat::from_rotation_z(lat) * Quat::from_rotation_x(lon) * Vec3::Y);
            let v = vel_at(rpos);
            let vn = v.dot(n0);
            let vp = v - n0 * vn;
            let mu = (vp.length() / tip).min(0.6);
            let lc = vn / tip;
            let (ct, li) = bem(
                sigma,
                spec.lift_slope,
                theta,
                mu,
                lc,
                spec.stall * sigma,
                h.inflow,
            );
            h.inflow = li;
            // blown back by its speed across it (the disc's flapback)
            let lam = lc + li;
            let back =
                (2.0 * mu * (4.0 * theta / 3.0 - lam) / (1.0 - 0.5 * mu * mu)).clamp(-0.2, 0.2);
            let n = (n0 - vp.normalize_or_zero() * back).normalize();
            ge = match down {
                Some(z) if z > 0.25 * r => (1.0 / (1.0 - (r / (4.0 * z)).powi(2))).min(1.3),
                Some(_) => 1.3,
                None => 1.0,
            };
            thrust = ct * rho * area * tip * tip * ge;
            power = thrust * tip * (spec.induced * li + lc)
                + sigma * spec.drag / 8.0 * (1.0 + 4.65 * mu * mu) * rho * area * tip.powi(3);
            torque = power / omega.abs();
            forces.push((n * thrust, rpos));
            // a hingeless hub turns the airframe toward the disc's tilt
            if spec.hub > 0.0 {
                hub_moment = mast.cross(n) * spec.hub * 180.0 / std::f32::consts::PI;
            }
        } else if attached && omega.abs() > 0.1 {
            // turning slowly: its blades' drag alone
            torque = sigma * spec.drag / 8.0 * rho * area * omega * omega * r.powi(3);
        }
        // the tail rotor, while it is on
        let mut tail_thrust = 0.0;
        let mut tail_load = 0.0;
        if let (Some(t), Some(ti)) = (file.tail_rotor.as_ref(), h.tail) {
            let tp = &self.panels[ti];
            if tp.weld.is_some() && tip > 5.0 {
                let at = cp + cr * Vec3::from(t.at);
                let s = (cr * Vec3::from(t.axis)).normalize();
                let tt = omega.abs() * t.gear * t.radius;
                let v = vel_at(at);
                let vn = v.dot(s);
                let mu = ((v - s * vn).length() / tt).min(0.6);
                let tsig = t.blades as f32 * t.chord / (std::f32::consts::PI * t.radius);
                let th = (t.pitch[0]
                    + (c.pedal.clamp(-1.0, 1.0) + 1.0) / 2.0 * (t.pitch[1] - t.pitch[0]))
                    .to_radians();
                let (ct, li) = bem(
                    tsig,
                    t.lift_slope,
                    th,
                    mu,
                    vn / tt,
                    spec.stall * tsig,
                    h.tail_inflow,
                );
                h.tail_inflow = li;
                let ta = std::f32::consts::PI * t.radius * t.radius;
                tail_thrust = ct * rho * ta * tt * tt;
                let tpow = tail_thrust * tt * (spec.induced * li + vn / tt)
                    + tsig * t.drag / 8.0 * (1.0 + 4.65 * mu * mu) * rho * ta * tt.powi(3);
                tail_load = tpow.max(0.0) / omega.abs();
                forces.push((s * tail_thrust, at));
                power += tpow.max(0.0);
            }
        }
        // the airframe's drag, at its middle and at the tail
        let body_v = cr.inverse() * cv;
        let q = 0.5 * rho * body_v.length();
        let mut drag = Vec3::new(
            -(air.side - air.fin) * body_v.x,
            -(air.top - air.stab) * body_v.y,
            -air.front * body_v.z,
        ) * q;
        drag = cr * drag;
        forces.push((drag, com));
        for (area, at, axis) in [
            (air.fin, air.fin_at, Vec3::X),
            (air.stab, air.stab_at, Vec3::Y),
        ] {
            let p = com + cr * Vec3::new(0.0, 0.0, at - file.chassis.centre_of_mass[2]);
            let v = cr.inverse() * vel_at(p);
            let f = -0.5 * rho * v.length() * area * v.dot(axis);
            forces.push((cr * axis * f, p));
        }
        // the forces and torques
        let spin = omega.signum();
        let friction = spec.friction * (omega.abs() / 0.5).min(1.0);
        let on_rotor = -(torque + tail_load + friction) * spin;
        if let Ok(mut b) = world.body_mut(chassis) {
            for (f, at) in &forces {
                if f.is_finite() && at.is_finite() && f.length_squared() > 0.0 {
                    let _ = b.add_force_at_point((*f).into(), RVec3::new(at.x, at.y, at.z));
                }
            }
            // (the tail rotor's power goes down its shaft from the gearbox, not through the
            // mast: the motor's reaction for it is handed back to the airframe)
            let back = mast * tail_load * spin + hub_moment;
            if back.is_finite() && back.length_squared() > 0.0 {
                let _ = b.add_torque(back.into());
            }
        }
        if attached {
            if let Ok(mut b) = world.body_mut(rotor) {
                if on_rotor.is_finite() && on_rotor != 0.0 {
                    let _ = b.add_torque((mast * on_rotor).into());
                }
            }
        }
        h.before = attached.then(|| {
            let i = rotor_inertia(file, h);
            (i * rw.dot(mast), on_rotor * DT)
        });
        h.out = Flight {
            omega,
            thrust,
            power,
            engine_most,
            tail_thrust,
            ground: ge,
            hub_height: down,
            clearance,
            pitch: theta.to_degrees(),
            inflow: h.inflow,
            controls: *c,
            mass,
        };
    }

    /// A helicopter's tick after the step (D-134): what its rotor struck, a blade's root judged by
    /// it, and a blade lost past its strength (and the mast, past its, from the blade left). What
    /// broke.
    pub fn after_flight(&mut self, world: &mut PhysicsWorld, file: &VehicleFile) -> Vec<Broke> {
        let Some(spec) = file.rotor.as_ref() else {
            return Vec::new();
        };
        let chassis = self.chassis;
        let Some(h) = self.heli.as_mut() else {
            return Vec::new();
        };
        h.struck.clear();
        h.swept = None;
        let Some((l0, applied)) = h.before.take() else {
            h.roots.clear();
            h.masts.clear();
            h.last = None;
            return Vec::new();
        };
        let rp = &self.panels[h.rotor];
        let rotor = rp.body;
        let (Some(Mount::Hinge(joint)), Ok(rb), Ok(cb)) =
            (rp.weld, world.body(rp.body), world.body(chassis))
        else {
            h.last = None;
            return Vec::new();
        };
        let mast = Quat::from(cb.rotation()) * Vec3::Y;
        let i = rotor_inertia(file, h);
        let l1 = i * Vec3::from(rb.angular_velocity()).dot(mast);
        let now = (Vec3::from(rb.position()), Quat::from(rb.rotation()));
        // the motor's angular impulse on the rotor through the step, about the hinge's axis
        let motor = world
            .constraint(joint)
            .map_or(0.0, |c| c.total_lambda_motor());
        let struck = (l1 - l0) - motor - applied;
        // (what slowed it in Jolt's own contacts, against its spin)
        let lost = (-struck * l0.signum()).max(0.0);
        if lost > 50.0 && std::env::var_os("HELI_TRACE").is_some() {
            println!(
                "HELI_TRACE spin: before {l0:.0} after {l1:.0} motor {motor:.1} air {applied:.1} lost {lost:.0} N·m·s"
            );
        }
        // what its blades' sweep met through the tick, struck by them
        let (spin_lost, bend, snapped) = self.sweep_solids(world, file, now);
        let Some(h) = self.heli.as_mut() else {
            return Vec::new();
        };
        h.swept = h.last.map(|l| (l, now));
        h.last = Some(now);
        h.roots.push_back((lost + spin_lost) / DT);
        h.masts.push_back(bend / DT);
        while h.roots.len() > h.window {
            h.roots.pop_front();
        }
        while h.masts.len() > h.window {
            h.masts.pop_front();
        }
        let moment = h.roots.iter().sum::<f32>() / h.window as f32;
        let bending = h.masts.iter().sum::<f32>() / h.window as f32;
        let mut out = Vec::new();
        // (the mast bent past its strength by what the blades struck: the rotor comes away)
        if bending > self.panels[h.rotor].twist {
            h.masts.clear();
            self.panels[h.rotor].detach(world);
            let _ = rotor;
            return out;
        }
        if (moment <= spec.blade_root && snapped.is_none()) || h.blades_on() == 0 {
            return out;
        }
        h.roots.clear();
        let side = snapped.or_else(|| self.struck_blade(world)).unwrap_or(0);
        let moment = moment.max(spec.blade_root);
        if let Some((body, mast)) = self.lose_blade(world, file, side) {
            out.push(Broke::Blade {
                side,
                moment,
                body,
                mast,
            });
        }
        out
    }

    /// The blades' sweep from their pose at the last tick's end to this one's (`now`), as the
    /// sword's is swept (D-78): each blade's line from the hub to its tip at every `SWEEP_STEP`
    /// radians of its turn (`blade_lines`), a ray against everything but its own vehicle and flesh
    /// (play strikes flesh by its own rules). Where one enters something solid, the blade's point and it exchange the impulse
    /// that stops their coming together there, with friction along it, up to what the blade's
    /// root has left to carry in the window (`blade_root` times the window, less what it has
    /// carried there already): a strike that needs more is given that much, and the blade snaps.
    /// The rotor takes its spin's share, the airframe the push and the mast's bending, the thing
    /// struck the rest. What the rotor's spin lost (N·m·s), the mast's bending (N·m·s), and the
    /// blade that snapped.
    fn sweep_solids(
        &mut self,
        world: &mut PhysicsWorld,
        file: &VehicleFile,
        now: (Vec3, Quat),
    ) -> (f32, f32, Option<usize>) {
        let own = self.own_bodies();
        let chassis = self.chassis;
        let blade_root = file.rotor.as_ref().map_or(f32::INFINITY, |r| r.blade_root);
        let Some(h) = self.heli.as_mut() else {
            return (0.0, 0.0, None);
        };
        let Some(last) = h.last else {
            return (0.0, 0.0, None);
        };
        let carried: f32 = h.roots.iter().map(|m| m * DT).sum();
        let mut left = (blade_root * h.window as f32 * DT - carried).max(0.0);
        let rp = &self.panels[h.rotor];
        let reach = rp.half.x;
        let (Ok(rb), Ok(cb)) = (world.body(rp.body), world.body(chassis)) else {
            return (0.0, 0.0, None);
        };
        let (rv, rw) = (
            Vec3::from(rb.linear_velocity()),
            Vec3::from(rb.angular_velocity()),
        );
        let mast = Quat::from(cb.rotation()) * Vec3::Y;
        let inertia = rotor_inertia(file, h);
        let total: f32 = own
            .iter()
            .filter_map(|b| world.body(*b).ok().and_then(|b| b.mass()))
            .sum();
        let layers = [
            oxijolt::ObjectLayer::new(0),
            oxijolt::ObjectLayer::new(1),
            crate::vehicle::PANEL,
            crate::vehicle::CABIN,
            crate::vehicle::BLADE,
        ];
        let filter = QueryFilter::new()
            .exclude_bodies(&own)
            .object_layers(&layers);
        let mut hits: Vec<(usize, BodyId, Vec3, Vec3, f32)> = Vec::new();
        let lines = blade_lines(last, now, reach);
        for side in 0..2usize {
            if !h.blades[side] {
                continue;
            }
            // the first line through the turn that meets something, where it first does
            for (hub, tips) in &lines {
                let d = tips[side] - *hub;
                if let Ok(Some(hit)) = world.cast_ray(
                    &RayCast::new(RVec3::new(hub.x, hub.y, hub.z), d.into()),
                    &filter,
                ) {
                    let kind = world.body(hit.body).map(|b| b.motion_type()).ok();
                    if kind == Some(oxijolt::MotionType::Kinematic) {
                        continue;
                    }
                    let at = *hub + d * hit.fraction;
                    hits.push((
                        side,
                        hit.body,
                        at,
                        Vec3::from(hit.normal),
                        hit.fraction * reach,
                    ));
                    break;
                }
            }
        }
        let (mut spin_lost, mut bend) = (0.0f32, 0.0f32);
        let mut snapped = None;
        let hub = now.0;
        for (side, body, at, n, _) in hits {
            let (m_other, v_other, dynamic) = match world.body(body) {
                Ok(b) if b.motion_type() == oxijolt::MotionType::Dynamic => (
                    b.mass().unwrap_or(1.0),
                    Vec3::from(b.linear_velocity()),
                    true,
                ),
                _ => (f32::INFINITY, Vec3::ZERO, false),
            };
            let rho = at - hub;
            let v_blade = rv + rw.cross(rho);
            let rel = v_blade - v_other;
            let closing = -rel.dot(n);
            if closing <= 0.0 {
                continue;
            }
            // the blade's point's mass along a way `u`: the whole machine's for the push, the
            // rotor's inertia about its axis for the turn
            let inv = |u: Vec3| 1.0 / total.max(1.0) + rho.cross(u).dot(mast).powi(2) / inertia;
            let inv_other = if dynamic { 1.0 / m_other } else { 0.0 };
            let jn = closing / (inv(n) + inv_other);
            let vt = rel + n * closing;
            let jt = if vt.length() > 1e-4 {
                let u = -vt.normalize();
                let most = vt.length() / (inv(u) + inv_other);
                u * most.min(STRIKE_FRICTION * jn)
            } else {
                Vec3::ZERO
            };
            let mut j = n * jn + jt; // on the blade
            // (no more than its root carries: past that it snaps, and passes no more)
            let need = rho.cross(j).dot(mast).abs();
            if need > left {
                j *= left / need;
                snapped = snapped.or(Some(side));
            }
            left -= rho.cross(j).dot(mast).abs();
            let moment = rho.cross(j);
            let about = moment.dot(mast);
            let across = moment - mast * about;
            spin_lost += (-about * rw.dot(mast).signum()).max(0.0);
            bend += across.length();
            if let Ok(mut b) = world.body_mut(self.panels[h.rotor].body) {
                let _ = b.add_angular_impulse((mast * about).into());
            }
            if let Ok(mut c) = world.body_mut(chassis) {
                let _ = c.add_impulse(j.into());
                let _ = c.add_angular_impulse(across.into());
            }
            if dynamic {
                if let Ok(mut b) = world.body_mut(body) {
                    b.activate();
                    let _ = b.add_impulse_at_point((-j).into(), RVec3::new(at.x, at.y, at.z));
                }
            }
            h.struck.push(Strike {
                body,
                blade: side,
                at,
                impulse: -j,
                speed: rel.length(),
            });
        }
        (spin_lost, bend, snapped)
    }

    /// Where its cargo hook is in the world, if its file has one: the place for the helicopter sling
    /// (D-14), a rope (`crate::rope`) from it to what it lifts, whose anchor is the chassis at this
    /// point (`rope::Anchor::On(chassis, hook)`). Nothing ties to it yet.
    pub fn hook_point(&self, world: &PhysicsWorld, file: &VehicleFile) -> Option<Vec3> {
        let hook = Vec3::from(file.airframe.as_ref()?.hook?);
        let c = world.body(self.chassis).ok()?;
        Some(Vec3::from(c.position()) + Quat::from(c.rotation()) * hook)
    }

    /// Its rotor, once off its mast, made again on the panels' layer where it is, as it moves (as
    /// loose as any torn panel: the rotor's own layer meets nothing in Jolt, `vehicle::BLADE`). The
    /// body it was and the body it is, once.
    pub fn free_rotor(&mut self, world: &mut PhysicsWorld) -> Option<(BodyId, BodyId)> {
        let collision = self.collision.clone();
        let h = self.heli.as_mut()?;
        if h.freed || self.panels[h.rotor].weld.is_some() {
            return None;
        }
        h.freed = true;
        let p = &mut self.panels[h.rotor];
        let old = p.body;
        let (pos, rot, v, w, mass) = {
            let b = world.body(old).ok()?;
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
                b.mass().unwrap_or(1.0),
            )
        };
        let half = p.half;
        let piece = Vec3::new(half.x / 2.0, half.y, half.z);
        let boxed = |half: Vec3| Shape::new_box(half.into()).ok();
        let shape = match h.blades {
            [true, true] => boxed(half)?,
            [a, b] if a != b => {
                let x = if a { half.x / 2.0 } else { -half.x / 2.0 };
                Shape::new_compound(&[oxijolt::CompoundChild {
                    shape: &boxed(piece)?,
                    position: oxijolt::Vec3::new(x, 0.0, 0.0),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                }])
                .ok()?
            }
            _ => boxed(Vec3::new(0.15, half.y.max(0.05), 0.15))?,
        };
        let new = world
            .create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(pos.x, pos.y, pos.z))
                    .rotation(rot.into())
                    .mass(mass)
                    .friction(0.5)
                    .object_layer(PANEL)
                    .linear_velocity(
                        v.clamp_length_max(oxijolt::limits::MAX_LINEAR_VELOCITY * 0.9)
                            .into(),
                    )
                    .angular_velocity(
                        w.clamp_length_max(oxijolt::limits::MAX_ANGULAR_VELOCITY * 0.95)
                            .into(),
                    )
                    .collision_group(collision),
            )
            .ok()?;
        let _ = world.remove_body(old);
        p.body = new;
        Some((old, new))
    }

    /// A moment of `moment` N·m·s at a blade's root this tick from outside the step (play's
    /// strikes through flesh, which the rotor's body never meets in Jolt), for its judging.
    pub fn rotor_struck(&mut self, impulse: f32) {
        if let Some(h) = self.heli.as_mut() {
            if let Some(last) = h.roots.back_mut() {
                *last += impulse.abs() / DT;
            }
        }
    }

    /// Which blade met something solid: a ray along each from the hub to its tip, and over the
    /// tip's way through the step, against everything but its own vehicle.
    fn struck_blade(&self, world: &PhysicsWorld) -> Option<usize> {
        let h = self.heli.as_ref()?;
        let rp = &self.panels[h.rotor];
        let b = world.body(rp.body).ok()?;
        let (p, r, w) = (
            Vec3::from(b.position()),
            Quat::from(b.rotation()),
            Vec3::from(b.angular_velocity()),
        );
        let own = self.own_bodies();
        let reach = rp.half.x;
        let filter = QueryFilter::new().exclude_bodies(&own);
        let mut best: Option<(usize, f32)> = None;
        for (side, sign) in [(0usize, 1.0f32), (1, -1.0)] {
            if !h.blades[side] {
                continue;
            }
            for back in [0.0f32, 0.5, 1.0] {
                // (the blade now, and where it was half and a whole step ago)
                let turn = Quat::from_scaled_axis(-w * DT * back);
                let along = turn * (r * Vec3::X * sign * reach);
                if let Ok(Some(hit)) = world.cast_ray(
                    &RayCast::new(RVec3::new(p.x, p.y, p.z), along.into()),
                    &filter,
                ) {
                    if best.is_none_or(|q| hit.fraction > q.1) {
                        best = Some((side, hit.fraction));
                    }
                }
            }
        }
        best.map(|b| b.0)
    }

    /// Blade `side` of the rotor comes off as a body of its own, and the rotor goes on with the
    /// other; past the mast's strength the fling of the blade left takes the mast too, and the
    /// rotor comes away whole. The flying blade, and whether the mast went.
    pub fn lose_blade(
        &mut self,
        world: &mut PhysicsWorld,
        file: &VehicleFile,
        side: usize,
    ) -> Option<(BodyId, bool)> {
        let spec = file.rotor.as_ref()?;
        let chassis = self.chassis;
        let collision = self.collision.clone();
        let h = self.heli.as_mut()?;
        if !h.blades[side] {
            return None;
        }
        let ri = h.rotor;
        let p = &mut self.panels[ri];
        let (pos, rot, v, w, mass) = {
            let b = world.body(p.body).ok()?;
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
                b.mass().unwrap_or(1.0),
            )
        };
        let half = p.half;
        let others = h.blades_on();
        let blade_mass = mass / others as f32;
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let piece = Vec3::new(half.x / 2.0, half.y, half.z);
        // the blade off: its half of the box, as it moved
        let at = pos + rot * Vec3::new(sign * half.x / 2.0, 0.0, 0.0);
        let fly = world
            .create_body(
                &Shape::new_box(piece.into()).ok()?,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(at.x, at.y, at.z))
                    .rotation(rot.into())
                    .mass(blade_mass)
                    .friction(0.5)
                    .object_layer(PANEL)
                    .linear_velocity(
                        (v + w.cross(at - pos))
                            .clamp_length_max(oxijolt::limits::MAX_LINEAR_VELOCITY * 0.9)
                            .into(),
                    )
                    .angular_velocity(
                        w.clamp_length_max(oxijolt::limits::MAX_ANGULAR_VELOCITY * 0.95)
                            .into(),
                    )
                    .collision_group(collision),
            )
            .ok()?;
        h.blades[side] = false;
        h.roots.clear();
        let left = h.blades_on();
        // the blade left flung round its mast: its pull at the mast's top over the mast's length
        let omega = world
            .body(chassis)
            .map(|c| (w - Vec3::from(c.angular_velocity())).dot(Quat::from(c.rotation()) * Vec3::Y))
            .unwrap_or(0.0);
        let fling = if left > 0 {
            blade_mass * omega * omega * half.x / 2.0 * spec.mast
        } else {
            0.0
        };
        let mast_goes = fling > p.twist;
        // the rotor's body: what is left of it, its middle where it was
        let joint = match p.weld {
            Some(Mount::Hinge(j)) => Some(j),
            _ => None,
        };
        let hinge = joint.and_then(|j| {
            let c = world.constraint(j).ok()?;
            let _ = c;
            Some(j)
        });
        if mast_goes {
            p.detach(world);
        } else if let Some(j) = hinge {
            let _ = world.remove_constraint(j);
            p.weld = None;
        }
        if left > 0 {
            let rest = -sign * half.x / 2.0;
            if let (Ok(boxed), Ok(mut b)) = (Shape::new_box(piece.into()), world.body_mut(p.body)) {
                b.reset_forces();
                if let Ok(compound) = Shape::new_compound(&[oxijolt::CompoundChild {
                    shape: &boxed,
                    position: oxijolt::Vec3::new(rest, 0.0, 0.0),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                }]) {
                    let _ = b.set_shape(&compound, Some(mass - blade_mass), Activation::Activate);
                }
            }
        }
        // the mast held: the rotor back on its hinge where it stands
        if !mast_goes && hinge.is_some() {
            if let Ok(c) = world.body(chassis) {
                let axis = Quat::from(c.rotation()) * Vec3::Y;
                let settings = HingeConstraintSettings::new(
                    RVec3::new(pos.x, pos.y, pos.z),
                    axis.into(),
                    axis.any_orthonormal_vector().into(),
                )
                .limits(-std::f32::consts::PI, std::f32::consts::PI);
                if let Ok(j) = world.create_constraint(chassis, p.body, &settings) {
                    p.weld = Some(Mount::Hinge(j));
                    if let Some(m) = p.powered.as_mut() {
                        let mut fresh = crate::powered::PoweredHinge::new(j, m.motor);
                        fresh.free();
                        *m = fresh;
                    }
                }
            }
        }
        Some((fly, mast_goes))
    }
}

/// The rotor's inertia about its axis (kg·m²): its panel's box (both blades) or the half left (one
/// blade, turning about its end).
pub fn rotor_inertia(file: &VehicleFile, h: &Heli) -> f32 {
    let Some(p) = file
        .rotor
        .as_ref()
        .and_then(|r| file.panels.iter().find(|p| p.id == r.panel))
    else {
        return 1.0;
    };
    let (l, c) = (p.size[0], p.size[2]);
    match h.blades_on() {
        2 => p.mass * (l * l + c * c) / 12.0,
        1 => {
            let (m, lh) = (p.mass / 2.0, l / 2.0);
            m * (lh * lh + c * c) / 12.0 + m * (lh / 2.0) * (lh / 2.0)
        }
        _ => 1.0,
    }
}

/// The assist (D-134; the game's `heli_assist`): the keys and the mouse ask for a climb, a tilt and
/// a turn, and it works the collective, the cyclic and the pedals to get them, through the same
/// controls a pilot's hands would.
///
/// - **W and S** ask for a climb of `CLIMB` m/s and a descent of `SINK` m/s, nothing pressed for
///   none (it holds its height): the collective is the lever that would hold its weight at the
///   rotor's speed and the air's density (blade element theory turned round), and as much again
///   for the climb it lacks and has lacked (a gain and an integral); but with its rotor under
///   `KEEP` of its speed (the engine giving all it has) the lever comes down, never further up. Within `NEAR` m of the
///   ground the descent asked eases to `TOUCH` m/s; on its skids with nothing or S pressed, the
///   lever goes down. It does not raise the lever before the rotor is up to `READY` of its speed.
/// - **The mouse** asks for a tilt, forward and to the right, up to `ATT_MOST` degrees each, and
///   the cyclic tilts the disc to bring the airframe there and hold it (a gain on the tilt still to
///   go, a damping on its pitch and roll rate). With the mouse at the middle it asks for level,
///   leaned against its drift (`DRIFT` degrees for each m/s, and `DRIFT_SUM` for each m/s·s it
///   has drifted, at most `DRIFT_MOST` in all), so it slows to a hover and stays there, its tail
///   rotor's push sideways held by a lean.
/// - **A and D** ask for a turn of `YAW_MOST` degrees a second; let go, the heading it had then
///   (a turn of `K_HEADING` for each radian off it): the pedals hold that turn against the main
///   rotor's torque (a gain and an integral).
#[derive(Debug, Clone, Copy, Default)]
pub struct Pilot {
    /// The collective lever where the hands left it (off) or the assist's integral (on).
    pub lever: f32,
    climb_sum: f32,
    yaw_sum: f32,
    /// The lean against the drift it has kept up (forward, right; rad): the tail rotor's push
    /// sideways is held only by a steady lean.
    drift_sum: [f32; 2],
    /// The heading it holds while A and D are let go (rad), none while it turns.
    heading: Option<f32>,
    /// For a measure, the climb W asks for (m/s) and the most tilt the mouse asks for (degrees)
    /// in place of `CLIMB` and `ATT_MOST`: the machine's best climb and its speed at full power.
    pub ask_climb: Option<f32>,
    pub ask_tilt: Option<f32>,
}

/// What the keys and the mouse give the assist: W/S (−1 to 1), A/D (−1 to 1, D positive), and the
/// mouse's place (right, forward), each −1 to 1.
#[derive(Debug, Clone, Copy, Default)]
pub struct Keys {
    pub f: f32,
    pub s: f32,
    pub stick: [f32; 2],
}

pub const CLIMB: f32 = 4.0;
pub const SINK: f32 = 3.0;
pub const NEAR: f32 = 4.0;
pub const TOUCH: f32 = 0.5;
pub const READY: f32 = 0.95;
/// Flying, its rotor kept over this share of its speed: under it the lever comes down `K_DROOP`
/// of its travel a second for each share of the speed lost.
pub const KEEP: f32 = 0.97;
const K_DROOP: f32 = 10.0;
pub const ATT_MOST: f32 = 15.0;
pub const DRIFT: f32 = 1.5;
pub const DRIFT_MOST: f32 = 6.0;
/// The lean against the drift kept up, degrees for each m/s·s of drift at the mouse's middle.
pub const DRIFT_SUM: f32 = 0.6;
pub const YAW_MOST: f32 = 45.0;
/// The collective lever moved by hand (assist off), its travel a second.
pub const LEVER_RATE: f32 = 0.35;
/// The assist's gains: the collective for each m/s of climb lacking, and each m/s·s; the tilt asked
/// of the disc for each radian of tilt still to go, and each rad/s of pitch or roll; the pedals
/// for each rad/s of turn lacking, and each rad.
const K_CLIMB: f32 = 0.06;
const K_CLIMB_SUM: f32 = 0.05;
const K_TILT: f32 = 0.6;
const K_RATE: f32 = 0.25;
const K_YAW: f32 = 1.2;
const K_YAW_SUM: f32 = 1.5;
/// The turn asked for each radian off the heading held (rad/s).
const K_HEADING: f32 = 1.5;

impl Pilot {
    /// This tick's controls for `keys`, through the assist (`assist`) or by hand; `engine` its
    /// engine running, `aboard` someone flying it.
    pub fn controls(
        &mut self,
        world: &PhysicsWorld,
        built: &Built,
        file: &VehicleFile,
        keys: Keys,
        assist: bool,
        engine: bool,
    ) -> Controls {
        let base = Controls {
            engine,
            brake: false,
            ..Controls::default()
        };
        let (Some(spec), Some(h), Ok(cb)) = (
            file.rotor.as_ref(),
            built.heli.as_ref(),
            world.body(built.chassis),
        ) else {
            return base;
        };
        let out = h.out;
        let on_ground = out.clearance.is_some_and(|c| c < 0.08);
        if !assist {
            self.lever = (self.lever + keys.f.clamp(-1.0, 1.0) * LEVER_RATE * DT).clamp(0.0, 1.0);
            return Controls {
                collective: self.lever,
                cyclic: [keys.stick[1], keys.stick[0]],
                pedal: -keys.s,
                brake: on_ground,
                ..base
            };
        }
        let (cr, cv, cw) = (
            Quat::from(cb.rotation()),
            Vec3::from(cb.linear_velocity()),
            Vec3::from(cb.angular_velocity()),
        );
        let (left, fwd, up) = (cr * Vec3::X, cr * Vec3::Z, cr * Vec3::Y);
        // the collective
        let ready = out.omega >= READY * spec.omega();
        let mut ask = if keys.f > 0.0 {
            keys.f * self.ask_climb.unwrap_or(CLIMB)
        } else {
            keys.f * SINK
        };
        if let Some(c) = out.clearance {
            if c < NEAR && ask < 0.0 {
                ask = ask.max(-(TOUCH + (SINK - TOUCH) * c / NEAR));
            }
        }
        let settled = on_ground && keys.f <= 0.0;
        let collective = if !ready || settled {
            self.climb_sum = 0.0;
            (out.controls.collective - 0.5 * DT).max(0.0)
        } else {
            let weight = (out.mass + EXTRA_MASS) * G / up.y.max(0.5);
            let hold = lever_for(spec, h, weight, out);
            let lack = ask - cv.y;
            self.climb_sum = (self.climb_sum + K_CLIMB_SUM * lack * DT).clamp(-0.3, 0.3);
            let want = (hold + K_CLIMB * lack + self.climb_sum).clamp(0.0, 1.0);
            // (its rotor kept at its speed: under `KEEP` of it the engine has no more to give, and
            // the lever comes down, as a pilot's does, rather than pitch the blades further)
            let droop = (KEEP - out.omega / spec.omega()).max(0.0);
            if droop > 0.0 {
                self.climb_sum = self.climb_sum.min(want - hold - K_CLIMB * lack);
                want.min(out.controls.collective - K_DROOP * droop * DT)
            } else {
                want
            }
        };
        // the cyclic: a tilt asked for, level and leaned against its drift at the middle
        let yaw = fwd.x.atan2(fwd.z);
        let (hf, hl) = (
            Vec3::new(yaw.sin(), 0.0, yaw.cos()),
            Vec3::new(yaw.cos(), 0.0, -yaw.sin()),
        );
        let most = self.ask_tilt.unwrap_or(ATT_MOST).to_radians();
        let middle = (1.0 - keys.stick[0].abs().max(keys.stick[1].abs()) / 0.25).clamp(0.0, 1.0);
        let (vf, vl) = (cv.dot(hf), cv.dot(hl));
        let drift_most = DRIFT_MOST.to_radians();
        if middle > 0.0 && !on_ground {
            self.drift_sum[0] = (self.drift_sum[0] - DRIFT_SUM.to_radians() * vf * DT * middle)
                .clamp(-drift_most, drift_most);
            self.drift_sum[1] = (self.drift_sum[1] + DRIFT_SUM.to_radians() * vl * DT * middle)
                .clamp(-drift_most, drift_most);
        }
        let lean = |v: f32, sum: f32| {
            ((DRIFT * v).to_radians() + sum).clamp(-drift_most, drift_most) * middle
        };
        let want_pitch = keys.stick[1].clamp(-1.0, 1.0) * most + lean(-vf, self.drift_sum[0]);
        let want_roll = keys.stick[0].clamp(-1.0, 1.0) * most + lean(vl, self.drift_sum[1]);
        let pitch = (-fwd.y).clamp(-1.0, 1.0).asin();
        let roll = left.y.clamp(-1.0, 1.0).asin();
        let tilt = spec.tilt.to_radians();
        let (cyclic, pedal) = if on_ground && collective < 0.2 {
            self.yaw_sum = 0.0;
            self.heading = None;
            ([0.0, 0.0], 0.0)
        } else {
            let lon = (K_TILT * (want_pitch - pitch) - K_RATE * cw.dot(left)) / tilt;
            let lat = (K_TILT * (want_roll - roll) - K_RATE * cw.dot(fwd)) / tilt;
            // the pedals: a turn asked for, held against the torque; let go, the heading held
            let most = YAW_MOST.to_radians();
            let want_yaw = if keys.s != 0.0 {
                self.heading = None;
                -keys.s.clamp(-1.0, 1.0) * most
            } else {
                let held = *self.heading.get_or_insert(yaw);
                let mut off = held - yaw;
                off -= (off / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                (K_HEADING * off).clamp(-most, most)
            };
            let lack = want_yaw - cw.dot(up);
            self.yaw_sum = (self.yaw_sum + K_YAW_SUM * lack * DT).clamp(-1.0, 1.0);
            (
                [lon.clamp(-1.0, 1.0), lat.clamp(-1.0, 1.0)],
                (self.yaw_sum + K_YAW * lack).clamp(-1.0, 1.0),
            )
        };
        self.lever = collective;
        Controls {
            collective,
            cyclic,
            pedal,
            brake: on_ground,
            ..base
        }
    }
}

/// The weight the assist allows for besides the vehicle's own (kg): its pilot, whose seat is the
/// game's body welded in (play's `DRIVER_MASS`).
pub const EXTRA_MASS: f32 = 75.0;

/// The collective lever that would hold `weight` N at the rotor's speed, the air and the ground
/// effect of last tick (blade element theory turned round, with the hover's inflow).
fn lever_for(spec: &RotorSpec, h: &Heli, weight: f32, out: Flight) -> f32 {
    let tip = out.omega.abs().max(1.0) * spec.radius;
    let rho = density(0.0) * (out.engine_most / (spec.power * 1000.0)).max(0.05);
    let area = std::f32::consts::PI * spec.radius * spec.radius;
    let sigma = spec.solidity(h.blades_on() as f32).max(1e-4);
    let ct = weight / (rho * area * tip * tip * out.ground.max(1.0));
    let li = (ct.max(0.0) / 2.0).sqrt();
    let theta = 3.0 * (ct / (sigma * spec.lift_slope / 2.0) + li / 2.0);
    ((theta.to_degrees() - spec.pitch[0]) / (spec.pitch[1] - spec.pitch[0])).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::{load, model_path, new_world, spawn};
    use lab::replay::Recorder;
    use oxijolt::DriverInput;

    /// A bare world: a floor 400 m across, and the helicopter on it at the origin facing +Z.
    pub(crate) fn bare() -> (PhysicsWorld, Built, VehicleFile) {
        let root = lab::motion::repo_root();
        let file = load(&root.join(model_path("heli"))).expect("the file");
        let mut world = new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.8),
            )
            .unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, true).unwrap();
        b.set_input(
            &mut world,
            DriverInput {
                hand_brake: 1.0,
                ..DriverInput::default()
            },
        );
        (world, b, file)
    }

    /// One tick: the keys through the assist (or by hand), the forces, the motors, the step, the
    /// strikes and the welds.
    pub(crate) fn tick(
        world: &mut PhysicsWorld,
        b: &mut Built,
        file: &VehicleFile,
        keys: Keys,
        assist: bool,
    ) -> Vec<Broke> {
        let mut pilot = b.heli.as_ref().unwrap().pilot;
        let c = pilot.controls(world, b, file, keys, assist, true);
        b.heli.as_mut().unwrap().pilot = pilot;
        b.fly(world, file, &c);
        b.tend_motors(world);
        world.step(DT).unwrap();
        let broke = b.after_flight(world, file);
        b.break_welds(world);
        broke
    }

    fn up(world: &PhysicsWorld, b: &Built) -> (Vec3, Vec3, Quat) {
        let c = world.body(b.chassis).unwrap();
        (
            Vec3::from(c.position()),
            Vec3::from(c.linear_velocity()),
            Quat::from(c.rotation()),
        )
    }

    #[test]
    #[ignore]
    fn heli_probe() {
        let (mut world, mut b, file) = bare();
        let mut t = 0.0;
        let none = Keys::default();
        for i in 0..(80.0 / DT) as usize {
            let keys = if t > 15.0 && t < 20.0 {
                Keys { f: 1.0, ..none }
            } else if t > 30.0 && t < 50.0 {
                Keys {
                    stick: [0.0, 1.0],
                    ..none
                }
            } else if t > 60.0 && t < 66.0 {
                Keys { s: -1.0, ..none }
            } else {
                none
            };
            tick(&mut world, &mut b, &file, keys, true);
            t += DT;
            if i % 60 == 0 {
                let (p, v, r) = up(&world, &b);
                let o = b.heli.as_ref().unwrap().out;
                let (yaw, pitch, roll) = r.to_euler(glam::EulerRot::YXZ);
                println!(
                    "t {t:5.2} rpm {:5.0} thrust {:6.0} N power {:5.1} kW pitch {:4.1} lever {:.2} y {:6.2} vy {:5.2} vxz {:5.2} yaw {:6.1} p {:5.1} r {:5.1} pedal {:5.2} tail {:5.0} clear {:?}",
                    o.omega * 60.0 / std::f32::consts::TAU,
                    o.thrust,
                    o.power / 1000.0,
                    o.pitch,
                    o.controls.collective,
                    p.y,
                    v.y,
                    v.with_y(0.0).length(),
                    yaw.to_degrees(),
                    pitch.to_degrees(),
                    roll.to_degrees(),
                    o.controls.pedal,
                    o.tail_thrust,
                    o.clearance
                );
            }
        }
    }
}

#[cfg(test)]
mod strike_probe {
    use super::tests::{bare, tick};
    use super::*;

    #[test]
    #[ignore]
    fn heli_wall_probe() {
        let (mut world, mut b, file) = bare();
        // a wall 10 m high to the right (−X), its face at x = −8
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.15, 10.0, 10.0)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(-8.15, 10.0, 0.0)),
            )
            .unwrap();
        let none = Keys::default();
        let mut t = 0.0f32;
        for i in 0..(45.0 / DT) as usize {
            let keys = if t > 14.0 && t < 15.5 {
                Keys { f: 1.0, ..none }
            } else if t > 20.0 {
                Keys {
                    stick: [0.25, 0.0],
                    ..none
                }
            } else {
                none
            };
            let broke = tick(&mut world, &mut b, &file, keys, true);
            t += DT;
            let h = b.heli.as_ref().unwrap();
            let c = world.body(b.chassis).unwrap();
            let p = Vec3::from(c.position());
            if !broke.is_empty() {
                println!("t {t:5.2} BROKE {broke:?} x {:.2} y {:.2}", p.x, p.y);
            }
            for s in &h.struck {
                println!(
                    "t {t:5.2} struck blade {} at {:.2?} impulse {:.0} N·s speed {:.0} m/s, x {:.2}",
                    s.blade,
                    s.at,
                    s.impulse.length(),
                    s.speed,
                    p.x
                );
            }
            let rotor_on = b.panels[h.rotor].weld.is_some();
            if i % 30 == 0 || !broke.is_empty() {
                println!(
                    "t {t:5.2} x {:6.2} y {:5.2} vx {:5.2} rpm {:5.0} thrust {:6.0} blades {:?} rotor on {rotor_on}",
                    p.x,
                    p.y,
                    Vec3::from(c.linear_velocity()).x,
                    h.out.omega * 60.0 / std::f32::consts::TAU,
                    h.out.thrust,
                    h.blades
                );
            }
        }
    }
}

#[cfg(test)]
mod flight {
    use super::tests::{bare, tick};
    use super::*;

    #[test]
    fn a_helicopter_hovers_on_its_rotor_and_a_blade_breaks_on_a_wall() {
        // (D-134) its file checks; its rotor spun up by its engine through its hinge's motor;
        // the assist lifts it and holds its height; slid sideways into a wall, a blade breaks at
        // the disc's edge, the mast with it, and it has no lift
        let (mut world, mut b, file) = bare();
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.15, 10.0, 10.0)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(-12.15, 10.0, 0.0)),
            )
            .unwrap();
        let none = Keys::default();
        let run = |world: &mut PhysicsWorld, b: &mut Built, keys: Keys, secs: f32| {
            let mut broke = Vec::new();
            for _ in 0..(secs / DT).round() as usize {
                broke.extend(tick(world, b, &file, keys, true));
            }
            broke
        };
        run(&mut world, &mut b, none, 14.0);
        let omega = b.heli.as_ref().unwrap().out.omega;
        run(&mut world, &mut b, Keys { f: 1.0, ..none }, 1.5);
        run(&mut world, &mut b, none, 5.0);
        let y = |w: &PhysicsWorld, b: &Built| w.body(b.chassis).unwrap().position().y as f32;
        let y0 = y(&world, &b);
        run(&mut world, &mut b, none, 4.0);
        let y1 = y(&world, &b);
        let x0 = world.body(b.chassis).unwrap().position().x as f32;
        let broke = run(
            &mut world,
            &mut b,
            Keys {
                stick: [0.3, 0.0],
                ..none
            },
            15.0,
        );
        let thrust = b.heli.as_ref().unwrap().out.thrust;
        println!(
            "FLIGHT: spun up to {:.0} rpm; hovering {y0:.2} then {y1:.2} m; slid from x {x0:.2}: {broke:?}; thrust after {thrust:.0} N",
            omega * 60.0 / std::f32::consts::TAU
        );
        assert!(
            (omega - file.rotor.as_ref().unwrap().omega()).abs() < 0.5,
            "at its speed"
        );
        assert!(y0 > 3.0 && (y1 - y0).abs() < 0.3, "holds its height");
        assert!(
            matches!(broke.first(), Some(Broke::Blade { mast: true, .. })),
            "a blade broke, and the mast"
        );
        assert_eq!(thrust, 0.0, "no lift");
    }
}

#[cfg(test)]
mod ceiling {
    use super::tests::{bare, tick};
    use super::*;
    use oxijolt::FixedConstraintSettings;

    /// HELI ceiling (D-134): the helicopter with a pilot's 75 kg welded at its seat (play's driver
    /// body), W held through the assist from the floor until its climb has stopped (under 1 m over
    /// 10 s), the air thinning and its engine's power with it.
    #[test]
    #[ignore]
    fn heli_ceiling() {
        let (mut world, mut b, file) = bare();
        let (cp, cr) = {
            let c = world.body(b.chassis).unwrap();
            (Vec3::from(c.position()), Quat::from(c.rotation()))
        };
        let seat = file.panels.iter().find(|p| p.id == "seat_l").unwrap();
        let at = cp + cr * (Vec3::from(seat.at) + Vec3::Y * (seat.size[1] / 2.0 + 0.35));
        let pilot = world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.2, 0.35, 0.15)).unwrap(),
                &BodySettings::new_dynamic()
                    .position(RVec3::new(at.x, at.y, at.z))
                    .mass(75.0)
                    .collision_group(b.collision.clone()),
            )
            .unwrap();
        world
            .create_constraint(
                b.chassis,
                pilot,
                &FixedConstraintSettings::new(
                    RVec3::new(at.x, at.y, at.z),
                    oxijolt::Vec3::new(1.0, 0.0, 0.0),
                    oxijolt::Vec3::new(0.0, 1.0, 0.0),
                ),
            )
            .unwrap();
        for _ in 0..(14.0 / DT) as usize {
            tick(&mut world, &mut b, &file, Keys::default(), true);
        }
        let mut ys: Vec<f32> = Vec::new();
        let mut marks = vec![500.0f32, 1000.0, 1500.0, 2000.0, 2500.0, 3000.0, 3500.0];
        let mut t = 0.0;
        while t < 4000.0 {
            for _ in 0..60 {
                tick(
                    &mut world,
                    &mut b,
                    &file,
                    Keys {
                        f: 1.0,
                        ..Keys::default()
                    },
                    true,
                );
            }
            t += 1.0;
            let c = world.body(b.chassis).unwrap();
            let (y, vy) = (c.position().y as f32, Vec3::from(c.linear_velocity()).y);
            let o = b.heli.as_ref().unwrap().out;
            ys.push(y);
            if marks.first().is_some_and(|m| y >= *m) {
                marks.remove(0);
                println!(
                    "HELI ceiling: {y:.0} m after {t:.0} s, climbing {vy:.2} m/s, its rotor at {:.0} rpm, its engine's most {:.1} kW",
                    o.omega * 60.0 / std::f32::consts::TAU,
                    o.engine_most / 1000.0
                );
            }
            if ys.len() > 10 && ys[ys.len() - 1] - ys[ys.len() - 11] < 1.0 {
                println!(
                    "HELI ceiling: its climb stopped at {y:.0} m, {t:.0} s after W; its rotor at {:.0} rpm, its collective {:.1} degrees, the air {:.3} kg/m³, its engine's most {:.1} kW",
                    o.omega * 60.0 / std::f32::consts::TAU,
                    o.pitch,
                    density(y),
                    o.engine_most / 1000.0
                );
                break;
            }
        }
    }
}
