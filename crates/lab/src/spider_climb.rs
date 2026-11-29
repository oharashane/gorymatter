//! A spider climbing, shared by the game and the climb's training environment as `spider::drive`
//! is (D-187's addition): its sticky feet (D-182), the climbing walk (D-182), the poise that moves
//! its body by its legs alone with its feet held (D-187) and the scripted floor-to-wall mount on it
//! (D-187, `wall`). The game's `spider.rs`, `poise.rs` and `wall.rs` call these; so does
//! `spider_wall` (the climb task). Nothing here prints: the environment server's stdout is the
//! trainer's pipe.
//!
//! - **Sticky feet** (`stick_feet`; the owner, 2026-11-14: "sticky feet at will, climb onto things,
//!   walls, ceilings"): while it chooses to stick, each foot planted on its stroke within the probe's
//!   reach of a surface is pulled into it by `STICK` of the spider's weight and held against sliding
//!   along it (pulled back toward where it took hold, at most `SHEAR` of its weight), the surface
//!   pulled back as hard where it is a body that moves (a car). Forces at the feet, nothing else.
//! - **The climbing walk** (`climbing_angles`): steered in the plane of what it stands on, leaned
//!   toward the way up it wants (a wall seen ahead, else what its stuck feet stand on).
//! - **The poise** (`Poise`, `poise_tick`): each foot held at a point of what it stands on, swung
//!   along a path to a new one, or held up off everything; every hinge aimed to put each foot there
//!   with the body where it means to be next, an aim eased toward a goal.
//! - **The mount** (`mount_begin`, `mount_tick`): its front pair up onto a face ahead, its body
//!   pitched up toward lying on it while its other feet follow.

use glam::{Quat, Vec3};
use oxijolt::{BodyId, PhysicsWorld, QueryFilter, RVec3, Shape};

use crate::spider::{self as sp, Build, Spider};
use crate::spider_gait::{Gait, foot_angles};
use crate::world::DT;

const GRAVITY: f32 = 9.81;

fn v3(v: Vec3) -> RVec3 {
    RVec3::new(v.x, v.y, v.z)
}

fn pose(world: &PhysicsWorld, body: BodyId) -> Option<(Vec3, Quat)> {
    world
        .body(body)
        .ok()
        .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
}

/// Every body of the spider (its legs' segments, then its cephalothorax and abdomen): what its own
/// queries pass over.
pub fn mine(spider: &Spider) -> Vec<BodyId> {
    spider
        .segments
        .iter()
        .copied()
        .chain([spider.torso, spider.abdomen])
        .collect()
}

// ---------------------------------------------------------------- sticky feet

/// Sticky feet (D-182): while it chooses to stick, each foot planted on its stroke (not stepping)
/// within `STICK_GAP` m of a surface is pulled into it by `STICK` of the spider's weight.
pub const STICK: f32 = 0.8;
pub const STICK_GAP: f32 = 0.08;
/// A stuck foot also holds against sliding along its surface, as a spider's claws and hairs do:
/// pulled back toward where it took hold by `SHEAR_K` N/m and `SHEAR_C` N·s/m, at most `SHEAR` of
/// the spider's weight (on a wall its feet slid 0.5 m down the face in half a second on friction
/// alone, the front pair carrying most of it).
pub const SHEAR: f32 = 0.6;
pub const SHEAR_K: f32 = 150_000.0;
pub const SHEAR_C: f32 = 15_000.0;
/// Feet grip (D-187's fourth addition, `StickKnobs::grip`): a stuck foot held to its spot by a ball
/// joint that breaks past this many times the spider's weight; 0 for D-182's pull and capped hold.
/// The one number to tune how hard it is to knock off a wall (the owner, 2026-11-24: "i do want it
/// to be just barely, because i want to be able to knock it off a wall or ceiling. just a balance we
/// can find later"): the least that climbs with a margin, the third night's pick on the lab's 24
/// walls falling 0 times at 2.5, 1 at 2, 11 at 1.5, 14 at 1.
pub const GRIP: f32 = 2.5;
/// A foot lifting to step stays stuck until at least `STICK_KEEP` others are (it peels only when
/// the spider is held).
pub const STICK_KEEP: u32 = 4;

/// A spider climbing (D-182): whether it sticks its feet (its brain's choice, or a test's), how
/// many are stuck now and the mean way up of what they stand on, and the way up it leans toward.
#[derive(Clone, Debug)]
pub struct Climb {
    pub sticky: bool,
    pub held: Option<bool>,
    pub stuck: u32,
    pub below: Vec3,
    pub want: Vec3,
    /// Each foot's surface while stuck (where, its face's way out, what), for a test and the page.
    pub feet: [Option<(Vec3, Vec3, BodyId)>; sp::LEGS],
    /// The last wall seen ahead (its face's way out) and when (a tick).
    pub seen: Option<(Vec3, u64)>,
    /// Each stuck foot's hold: where it took hold, in the frame of what it holds (D-182's shear).
    pub anchor: [Option<Vec3>; sp::LEGS],
    /// Each foot's own choice, held or let go (D-187's second addition, a climbing policy's: the
    /// owner, 2026-11-17, "some voluntary attachment the spider can turn on and off at will per
    /// leg to pull itself up"); `None` for a foot, or for all: as its walk or poise says.
    pub choose: Option<[Option<bool>; sp::LEGS]>,
    /// What each foot means to take hold of, where it chooses (play's D-208 fourth addition: a foot
    /// set on a car's door touches the door and, behind its thin skin, the car's floor pan; among
    /// what it touches it takes that one, the owner's voluntary attachment per leg). `None` for a
    /// foot: what it presses into deepest, as before.
    pub take: [Option<BodyId>; sp::LEGS],
    /// What each stuck foot's hold asked this tick (D-187's fourth addition, for a trace): the share
    /// of its cap the hold against sliding needed (over 1 capped), and whether it was torn from its
    /// hold (dragged more than 0.3 m) or its grip broke.
    pub need: [f32; sp::LEGS],
    pub torn: [bool; sp::LEGS],
    /// Each foot's grip, where feet grip (`StickKnobs::grip`): a ball joint holding the foot to its
    /// spot on what it stands on.
    pub grips: [Option<oxijolt::ConstraintId<oxijolt::PointConstraint>>; sp::LEGS],
}

impl Default for Climb {
    fn default() -> Self {
        Climb {
            sticky: false,
            held: None,
            stuck: 0,
            below: Vec3::Y,
            want: Vec3::Y,
            feet: [None; sp::LEGS],
            seen: None,
            anchor: [None; sp::LEGS],
            choose: None,
            take: [None; sp::LEGS],
            need: [0.0; sp::LEGS],
            torn: [false; sp::LEGS],
            grips: [None; sp::LEGS],
        }
    }
}

impl Climb {
    /// Whether its feet stick now.
    pub fn on(&self) -> bool {
        self.held.unwrap_or(self.sticky)
    }

    /// Nothing stuck (it does not stick now, or it is dead).
    pub fn clear(&mut self) {
        self.stuck = 0;
        self.below = Vec3::Y;
        self.feet = [None; sp::LEGS];
        self.anchor = [None; sp::LEGS];
    }

    /// How many feet are stuck to a face whose way out is within 0.8 (the cosine) of `n`.
    pub fn stuck_on(&self, n: Vec3) -> u32 {
        self.feet
            .iter()
            .flatten()
            .filter(|f| f.1.dot(n) > 0.8)
            .count() as u32
    }
}

/// The sticky feet's numbers (the game's tests turn them, `S2K_*`).
#[derive(Clone, Copy, Debug)]
pub struct StickKnobs {
    pub stick: f32,
    pub keep: f32,
    pub shear: f32,
    pub shear_k: f32,
    pub shear_c: f32,
    /// Feet that grip (D-187's fourth addition; the owner, 2026-11-24: "i don't understand how
    /// individually grippy feet don't solve this? how is falling even possible?"): over 0, a stuck
    /// foot is held to its spot by a ball joint (`grips`) that breaks only past this many times its
    /// weight, and lets go when the foot is lifted on purpose; 0, D-182's pull and capped hold.
    pub grip: f32,
}

impl Default for StickKnobs {
    fn default() -> Self {
        StickKnobs {
            stick: STICK,
            keep: STICK_KEEP as f32,
            shear: SHEAR,
            shear_k: SHEAR_K,
            shear_c: SHEAR_C,
            grip: GRIP,
        }
    }
}

/// The shape a foot feels for a surface with: a ball the tibia's radius and `STICK_GAP` more.
pub fn foot_probe(build: &Build) -> Result<Shape, oxijolt::ShapeError> {
    Shape::new_sphere(build.tibia.1 + STICK_GAP)
}

/// A spider's planted feet stuck to what they stand on (D-182), its feet sticking now (the caller
/// clears `climb` when they do not): each pulled into its surface by `STICK` of its weight, the
/// surface pulled back where it moves; how many stuck and the mean way up of what they stand on
/// noted. Poised, the feet the poise holds stick and the ones it swings do not; `striking`, its
/// front pair do not (they strike at glass).
#[allow(clippy::too_many_arguments)]
pub fn stick_feet(
    world: &mut PhysicsWorld,
    spider: &Spider,
    gait: &Gait,
    poise: Option<&Poise>,
    striking: bool,
    probe: &Shape,
    climb: &mut Climb,
    k: &StickKnobs,
) {
    // (no longer gripping: whatever grips it had let go)
    if k.grip <= 0.0 {
        release_grips(world, climb);
    }
    let pull = k.stick * spider.build.mass() * GRAVITY;
    let feet = spider.feet(world);
    let mine = mine(spider);
    let filter = QueryFilter::new().exclude_bodies(&mine);
    let mut found: [Option<(Vec3, Vec3, BodyId)>; sp::LEGS] = [None; sp::LEGS];
    // (planted feet first, then a foot lifting to step stays stuck while too few others are)
    let was: Vec<bool> = climb.feet.iter().map(Option::is_some).collect();
    let planted_stuck = (0..sp::LEGS).filter(|&l| was[l] && gait.planted(l)).count() as u32;
    for (leg, &foot) in feet.iter().enumerate() {
        let keep = was[leg] && planted_stuck < k.keep as u32;
        let strikes = striking && (leg == 0 || leg == 4);
        // (poised, the feet it holds stick and the ones it swings do not, D-187)
        let planted = match poise {
            Some(p) => p.holds(leg),
            None => (gait.planted(leg) || keep) && !strikes,
        };
        // (its own choice for that foot, where it makes one)
        let planted = climb.choose.and_then(|c| c[leg]).unwrap_or(planted);
        if !spider.has_joint(leg * 3 + 2) || !planted || !foot.is_finite() {
            continue;
        }
        // (a gripping foot holds where it took hold)
        if k.grip > 0.0
            && climb.grips[leg].is_some()
            && let Some((_, n, b)) = climb.feet[leg]
        {
            found[leg] = Some((foot, n, b));
            continue;
        }
        let query = oxijolt::CollideShape::new(probe, v3(foot), Quat::IDENTITY.into())
            .max_separation_distance(0.0);
        let Ok(hits) = world.collide_shape(&query, &filter) else {
            continue;
        };
        let touching = || hits.iter().filter(|h| Vec3::from(h.normal).length() > 0.5);
        // (what it means to take hold of, if it touches it; else what it presses into deepest)
        let chosen = climb.take[leg].and_then(|b| touching().find(|h| h.body == b));
        if let Some(h) = chosen.or_else(|| {
            touching().max_by(|a, b| a.penetration_depth.total_cmp(&b.penetration_depth))
        }) {
            found[leg] = Some((foot, Vec3::from(h.normal).normalize(), h.body));
        }
    }
    let tibias: Vec<BodyId> = (0..sp::LEGS).map(|l| spider.segments[l * 3 + 2]).collect();
    climb.need = [0.0; sp::LEGS];
    climb.torn = [false; sp::LEGS];
    if k.grip > 0.0 {
        grip_feet(world, spider, &tibias, &mut found, climb, k);
        return;
    }
    let shear_most = k.shear * spider.build.mass() * GRAVITY;
    let motion = spider.feet_motion(world);
    let mut anchor = climb.anchor;
    let mut sum = Vec3::ZERO;
    let mut n = 0;
    for (leg, f) in found.iter().enumerate() {
        let Some((at, normal, other)) = *f else {
            anchor[leg] = None;
            continue;
        };
        // (where it took hold, kept in the frame of what it holds: a car moves)
        let (op, oq, ov, ow) =
            world
                .body(other)
                .map_or((Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO), |b| {
                    (
                        Vec3::from(b.position()),
                        Quat::from(b.rotation()),
                        Vec3::from(b.linear_velocity()),
                        Vec3::from(b.angular_velocity()),
                    )
                });
        let hold = op + oq * *anchor[leg].get_or_insert(oq.inverse() * (at - op));
        let off = (at - hold) - normal * (at - hold).dot(normal);
        let surface_v = ov + ow.cross(at - op);
        let slide = motion[leg].1 - surface_v;
        let slide = slide - normal * slide.dot(normal);
        let mut shear = -(off * k.shear_k + slide * k.shear_c);
        climb.need[leg] = shear.length() / shear_most.max(1.0);
        if shear.length() > shear_most {
            shear = shear.normalize() * shear_most;
        }
        // (torn from its hold: it takes hold again where it is)
        if off.length() > 0.3 {
            anchor[leg] = Some(oq.inverse() * (at - op));
            shear = Vec3::ZERO;
            climb.torn[leg] = true;
        }
        let force = -normal * pull + shear;
        if let Ok(mut b) = world.body_mut(tibias[leg]) {
            let _ = b.add_force_at_point(force.into(), v3(at));
        }
        if let Ok(mut b) = world.body_mut(other)
            && b.motion_type() == oxijolt::MotionType::Dynamic
        {
            let _ = b.add_force_at_point((-force).into(), v3(at));
        }
        sum += normal;
        n += 1;
    }
    climb.stuck = n;
    climb.below = if n > 0 {
        sum.normalize_or(Vec3::Y)
    } else {
        Vec3::Y
    };
    climb.feet = found;
    climb.anchor = anchor;
}

/// Feet that grip (`StickKnobs::grip`): each foot to stick (`found`) held to its spot by a ball joint
/// between its tibia and what it touches, made as it takes hold; a joint whose foot is no longer to
/// stick (lifted on purpose) is let go, and one that carried more than `grip` times the spider's
/// weight in the last step breaks (`Climb::torn`). `Climb::need` is the share of that each carried.
pub fn grip_feet(
    world: &mut PhysicsWorld,
    spider: &Spider,
    tibias: &[BodyId],
    found: &mut [Option<(Vec3, Vec3, BodyId)>; sp::LEGS],
    climb: &mut Climb,
    k: &StickKnobs,
) {
    let most = k.grip * spider.build.mass() * GRAVITY;
    let mut sum = Vec3::ZERO;
    let mut n = 0;
    for leg in 0..sp::LEGS {
        // (let go: lifted on purpose, or broken by more than it holds)
        if let Some(j) = climb.grips[leg] {
            let force = world
                .constraint(j)
                .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
            climb.need[leg] = force / most.max(1.0);
            let broke = force > most;
            if found[leg].is_none() || broke {
                let _ = world.remove_constraint(j);
                climb.grips[leg] = None;
                climb.torn[leg] = broke;
                if broke {
                    found[leg] = None;
                }
            }
        }
        // (taking hold: a joint at the foot)
        if climb.grips[leg].is_none()
            && let Some((at, _, other)) = found[leg]
        {
            if let Ok(j) = world.create_constraint(
                tibias[leg],
                other,
                &oxijolt::PointConstraintSettings::new(v3(at)),
            ) {
                climb.grips[leg] = Some(j);
            } else {
                found[leg] = None;
            }
        }
        if let Some((at, normal, other)) = found[leg] {
            // (and pulled into its surface as D-182's feet are, the surface pulled back where it
            // moves: the walk leans on it to hug the face)
            let force = -normal * k.stick * spider.build.mass() * GRAVITY;
            if let Ok(mut b) = world.body_mut(tibias[leg]) {
                let _ = b.add_force_at_point(force.into(), v3(at));
            }
            if let Ok(mut b) = world.body_mut(other)
                && b.motion_type() == oxijolt::MotionType::Dynamic
            {
                let _ = b.add_force_at_point((-force).into(), v3(at));
            }
            sum += normal;
            n += 1;
        }
    }
    climb.stuck = n;
    climb.below = if n > 0 {
        sum.normalize_or(Vec3::Y)
    } else {
        Vec3::Y
    };
    climb.feet = *found;
    climb.anchor = [None; sp::LEGS];
}

/// Every grip let go (the spider no longer sticks, is dead or is gone).
pub fn release_grips(world: &mut PhysicsWorld, climb: &mut Climb) {
    for g in climb.grips.iter_mut() {
        if let Some(j) = g.take() {
            let _ = world.remove_constraint(j);
        }
    }
}

// ---------------------------------------------------------------- the climbing walk

/// Reaching in through a broken window: turned toward the line to them by at most `REACH_LEAN`
/// rad, standing up to `REACH_RISE` m taller (D-182).
pub const REACH_LEAN: f32 = 0.5;
pub const REACH_RISE: f32 = 0.35;
/// Every foot reaches `CLIMB_PRESS` m further than it would stand, so it comes down onto what it
/// climbs on; it leans toward the way up it wants by at most `LEAN_MOST` rad: a wall within
/// `LOOK_AHEAD` m of its middle along its front, steeper than `WALL_STEEP` against what it stands
/// on, else what its stuck feet stand on.
pub const CLIMB_PRESS: f32 = 0.12;
pub const LEAN_MOST: f32 = 0.45;
pub const LOOK_AHEAD: f32 = 2.6;
pub const WALL_STEEP: f32 = 0.7;
/// A wall seen ahead is still leaned to this long after its ray left it (s), or while a foot is
/// stuck to it; within `REAR_FROM` m of its middle the whole body leans to rear up onto it.
pub const WALL_KEEP: f32 = 4.0;
pub const REAR_FROM: f32 = 1.3;

/// The climbing walk's angles this tick (D-182): steered in the plane of what it stands on toward
/// `dir` at `speed`, leaned toward the way up it wants (a wall ahead, or what its feet stand on),
/// and with `reach` (berserk, a window broken) its head aimed through the hole at that point, the
/// body turned toward the line by its feet and standing taller to the hole's height. The walk is
/// told its effort and turn (`Gait::command`); the caller sets the angles (after anything of its
/// own) and advances the walk once the world has stepped. `tick` is the caller's clock (ticks of
/// `DT`), for how long a wall seen is kept.
#[allow(clippy::too_many_arguments)]
pub fn climbing_angles(
    world: &PhysicsWorld,
    spider: &Spider,
    gait: &mut Gait,
    climb: &mut Climb,
    dir: Vec3,
    speed: f32,
    reach: Option<Vec3>,
    tick: u64,
    press: f32,
) -> [f32; sp::JOINTS] {
    let (pos, rot, _, _) = spider.torso_state(world);
    let up = rot * Vec3::Y;
    let fwd = rot * Vec3::Z;
    let mine = mine(spider);
    let filter = QueryFilter::new().exclude_bodies(&mine);
    let ray = oxijolt::RayCast::new(v3(pos), (fwd * LOOK_AHEAD).into());
    let hit = world
        .cast_ray(&ray, &filter)
        .ok()
        .flatten()
        .map(|h| (Vec3::from(h.normal), h.distance))
        .filter(|(n, _)| n.dot(climb.below) < WALL_STEEP && n.dot(fwd) < -0.3);
    let ahead = hit.map(|h| h.0);
    // (near enough to the wall to rear up onto it: the whole body leans; further off only the
    // front pair reach up it as it comes on)
    let close = hit.is_some_and(|h| h.1 <= REAR_FROM);
    // (a foot stuck on a face steeper than what it stands on: on its way up)
    let on_wall = climb
        .seen
        .is_some_and(|(n, _)| climb.feet.iter().flatten().any(|f| f.1.dot(n) > 0.9));
    // (a wall seen ahead is kept wanted a while: leaning, its ray left the wall's face)
    let want = match ahead {
        Some(n) => {
            climb.seen = Some((n, tick));
            n
        }
        None => match climb.seen {
            Some((n, t)) if tick < t + (WALL_KEEP / DT) as u64 || on_wall => n,
            _ => {
                if climb.stuck > 0 {
                    climb.below
                } else {
                    Vec3::Y
                }
            }
        },
    };
    // (the lean about an axis in its own frame, at most `LEAN_MOST`)
    let arc = Quat::from_rotation_arc(up, want.normalize_or(Vec3::Y));
    let (axis, angle) = arc.to_axis_angle();
    let (axis, angle) = if angle.is_finite() && axis.is_finite() && angle > 1e-3 {
        (rot.inverse() * axis, angle.min(LEAN_MOST))
    } else {
        (Vec3::X, 0.0)
    };
    // steered in its own plane: the way it is told, flattened onto it
    let d = dir - up * dir.dot(up);
    let (go, turn) = if speed < 0.01 || d.length() < 1e-3 {
        (0.0, 0.0)
    } else {
        let err = up.dot(fwd.cross(d)).atan2(fwd.dot(d));
        (
            speed * err.cos().max(0.0).powi(2),
            (err / 0.8).clamp(-1.0, 1.0),
        )
    };
    let mut push = if ahead.is_some() && !close {
        0.0
    } else {
        angle
    };
    let (mut axis, mut angle, mut rise) = (axis, angle, 0.0);
    // (berserk, a window broken: its head aimed through the hole at whoever sits there, the body
    // turned toward that line by its feet and standing taller to the hole's height, D-182)
    if let Some(target) = reach {
        let aim = (target - pos).normalize_or(fwd);
        let (a, t) = Quat::from_rotation_arc(fwd, aim).to_axis_angle();
        if a.is_finite() && t.is_finite() && t > 1e-3 {
            axis = rot.inverse() * a;
            angle = t.min(REACH_LEAN);
            push = angle;
        }
        rise = (target.y - pos.y).clamp(0.0, REACH_RISE);
    }
    climb.want = want;
    gait.command(go, turn);
    gait.angles_leaned(&spider.build, axis, push, angle, press, rise)
}

// ---------------------------------------------------------------- the poise

/// A foot: held at a point of what it stands on (`on`, a body that moves, else the world's statics;
/// `at` in that body's frame, or the world's), swinging from where it was (the world) to a point
/// of something, lifted `lift` m at the middle of its path, `t` of `dur` s along; or raised off
/// everything, moved from `from` to `to` in the spider's own frame over `dur` s, by way of `via`
/// at half time unless it is `from` (it sticks to nothing then: a front leg held up out of the
/// way, a leg drawing back).
#[derive(Clone, Copy, Debug)]
pub enum Foot {
    Up {
        from: Vec3,
        via: Vec3,
        to: Vec3,
        t: f32,
        dur: f32,
    },
    Held {
        on: Option<BodyId>,
        at: Vec3,
    },
    Swing {
        from: Vec3,
        on: Option<BodyId>,
        to: Vec3,
        lift: f32,
        t: f32,
        dur: f32,
    },
}

/// A spider poised: its feet, the body pose it aims at now and the goal it eases toward (its
/// cephalothorax's middle and turn), how fast (m/s, rad/s), a pull a leg makes on its own (a point
/// of the spider's frame its foot is drawn toward) and the angles it last set.
#[derive(Clone, Debug)]
pub struct Poise {
    pub feet: [Foot; sp::LEGS],
    pub at: Vec3,
    pub rot: Quat,
    pub goal: (Vec3, Quat),
    pub speed: f32,
    pub turn: f32,
    pub pull: [Option<Vec3>; sp::LEGS],
    pub q: [f32; sp::JOINTS],
    /// Feet re-planted as the body goes (`Restep`), none while a move places them itself.
    pub restep: Option<Restep>,
    /// What the legs aim past the aim to bring the body to it against its weight and what it leans
    /// on: the body's lag behind its aim summed over time (`TRIM_GAIN` a second, at most `TRIM_MOST`
    /// m and `TRIM_TURN` rad), as a muscle tightens on a load it does not lift.
    pub trim: Vec3,
    pub trim_turn: Vec3,
    /// Its down for re-planting (where a foot is brought onto what is under it): the world's when
    /// none, its own on a wall (the mount).
    pub down: Option<Vec3>,
    /// The legs swinging now because the re-planting sent them (`Restep::land` holds only those
    /// where they land).
    pub restepping: [bool; sp::LEGS],
}

/// The trim's gain (a share of the lag a second) and its most (m, rad).
const TRIM_GAIN: f32 = 1.5;
const TRIM_MOST: f32 = 0.25;
const TRIM_TURN: f32 = 0.3;

/// Re-planting as it goes: while no foot swings (a foot held up is not swinging), the held foot
/// farthest from where it would stand under the goal (its build's rest foot drawn in to `out` of
/// its reach, brought down onto what is there) is stepped there, if that is more than `far` m; a
/// held foot dragged more than `lost` m from its hold is stepped there before any other; the legs
/// in `keep` never are.
#[derive(Clone, Copy, Debug)]
pub struct Restep {
    pub far: f32,
    pub out: f32,
    pub keep: [bool; sp::LEGS],
    /// A held foot dragged more than this (m) from its hold has lost it and is re-planted first.
    pub lost: Option<f32>,
    /// Where set (a way up and a height along it), a foot is re-planted only onto a spot within
    /// `LEVEL_TOL` m of that height: going over a wall's top, a back foot is not stepped down past
    /// the edge onto the floor below (D-187's fourth addition).
    pub level: Option<(Vec3, f32)>,
    /// A re-planted foot that lands more than `LAND_OFF` m from its spot (its leg could not reach
    /// it) is held where it landed, on what is under it there, not at the spot it missed: else it
    /// counted as lost at once and was swung at the same spot again and again, and no other foot
    /// was re-planted (bitein, D-208's fifth addition).
    pub land: bool,
    /// Where a spot under the goal has something that moves over it (a car), the foot is set up to
    /// this far further back in its own frame, clear of it, before it is drawn in under the body
    /// (m; 0: drawn in only, as `stance_under` does).
    pub back: f32,
}

/// How far from its spot a re-planted foot may land and still be held at the spot (m, `Restep::land`).
const LAND_OFF: f32 = 0.12;

/// How far from a re-planting's `level` a spot may be (m).
const LEVEL_TOL: f32 = 0.3;

/// A poise's aim goes no further than this ahead of the body (m).
const LEAD: f32 = 0.35;
/// A re-planted foot is lifted this high on its way (m) and takes this long (s).
const STEP_LIFT: f32 = 0.3;
const STEP_TIME: f32 = 0.45;

/// The middle of its fang tips in its cephalothorax's frame (`spider::fangs`): what reaches.
pub fn jaws() -> Vec3 {
    let [a, b] = sp::fangs();
    (a.1 + b.1) / 2.0
}

/// Smooth 0 to 1 over 0 to 1.
fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

impl Poise {
    /// Whether leg `leg`'s foot is held (and so sticks, `stick_feet`).
    pub fn holds(&self, leg: usize) -> bool {
        matches!(self.feet[leg], Foot::Held { .. })
    }

    /// Whether every foot is held (none swinging).
    pub fn planted(&self) -> bool {
        (0..sp::LEGS).all(|l| self.holds(l))
    }

    /// Whether no foot swings (a foot held up out of the way is not stepping).
    pub fn settled(&self) -> bool {
        (0..sp::LEGS).all(|l| !matches!(self.feet[l], Foot::Swing { .. }))
    }
}

/// A point `at` of body `on` (the world's when none) in the world now.
pub fn point_of(world: &PhysicsWorld, on: Option<BodyId>, at: Vec3) -> Vec3 {
    match on.and_then(|b| pose(world, b)) {
        Some((p, q)) => p + q * at,
        None => at,
    }
}

/// A hold at world point `at` of `body`: in its frame if it moves, else the world's.
pub fn hold_on(world: &PhysicsWorld, body: BodyId, at: Vec3) -> (Option<BodyId>, Vec3) {
    match world.body(body) {
        Ok(b) if b.motion_type() == oxijolt::MotionType::Dynamic => {
            let (p, q) = (Vec3::from(b.position()), Quat::from(b.rotation()));
            (Some(body), q.inverse() * (at - p))
        }
        _ => (None, at),
    }
}

/// What `p` stands on within `below` m under it (a ray down), as a hold: a moving body and the
/// point in its frame, or the world's statics and the point; none when nothing is there. The
/// spider's own bodies are passed over.
pub fn hold_under(
    world: &PhysicsWorld,
    spider: &Spider,
    p: Vec3,
    below: f32,
) -> Option<(Option<BodyId>, Vec3)> {
    let mine = mine(spider);
    let ray = oxijolt::RayCast::new(v3(p + Vec3::Y * 0.3), (Vec3::NEG_Y * (below + 0.3)).into());
    let h = world
        .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
        .ok()
        .flatten()?;
    let at = p + Vec3::Y * 0.3 + Vec3::NEG_Y * (below + 0.3) * h.fraction;
    Some(hold_on(world, h.body, at))
}

/// The spider poised where it stands: each foot stuck now held where it is stuck, each other foot
/// swung down onto what is under it (or held where it is, over nothing within 1.5 m), the body
/// aiming at its pose now. The caller makes its feet stick from now (`Climb::held`).
pub fn poise_begin(world: &PhysicsWorld, spider: &Spider, climb: &Climb) -> Poise {
    let (pos, rot, _, _) = spider.torso_state(world);
    let feet = spider.feet(world);
    let stuck = climb.feet;
    let mut held = [Foot::Held {
        on: None,
        at: Vec3::ZERO,
    }; sp::LEGS];
    for leg in 0..sp::LEGS {
        let f = feet[leg];
        held[leg] = match stuck[leg] {
            Some((at, _, body)) => {
                let (on, at) = hold_on(world, body, at);
                Foot::Held { on, at }
            }
            None => match hold_under(world, spider, f, 1.5) {
                Some((on, at)) if (point_of(world, on, at) - f).length() < 0.05 => {
                    Foot::Held { on, at }
                }
                Some((on, at)) => Foot::Swing {
                    from: f,
                    on,
                    to: at,
                    lift: 0.05,
                    t: 0.0,
                    dur: 0.3,
                },
                None => Foot::Held { on: None, at: f },
            },
        };
    }
    let q = spider.angles(world);
    let mut qa = [0.0; sp::JOINTS];
    for (k, a) in q.iter().enumerate().take(sp::JOINTS) {
        qa[k] = *a;
    }
    Poise {
        feet: held,
        at: pos,
        rot,
        goal: (pos, rot),
        speed: 0.4,
        turn: 0.6,
        pull: [None; sp::LEGS],
        q: qa,
        restep: None,
        trim: Vec3::ZERO,
        trim_turn: Vec3::ZERO,
        down: None,
        restepping: [false; sp::LEGS],
    }
}

/// Leg `leg` swung to point `to` of `on` (the world's when none), lifted `lift` m on the way, over
/// `dur` s; it is held there once it lands.
#[allow(clippy::too_many_arguments)]
pub fn poise_step(
    world: &PhysicsWorld,
    spider: &Spider,
    p: &mut Poise,
    leg: usize,
    on: Option<BodyId>,
    to: Vec3,
    lift: f32,
    dur: f32,
) {
    let f = spider.feet(world)[leg];
    p.restepping[leg] = false;
    p.feet[leg] = Foot::Swing {
        from: f,
        on,
        to,
        lift,
        t: 0.0,
        dur: dur.max(DT),
    };
}

/// Where leg `leg` would stand with its body at `at` turned `rot`: its build's rest foot there, its
/// reach drawn in to `out`, brought down onto what is under it (`hold_under`); on the world's
/// statics only, drawn in further (to half its reach at most) while something that moves (a car)
/// is over that place, so the leg is not set down on it or under it.
pub fn stance_under(
    world: &PhysicsWorld,
    spider: &Spider,
    leg: usize,
    at: Vec3,
    rot: Quat,
    out: f32,
) -> Option<(Option<BodyId>, Vec3)> {
    let b = &spider.build;
    let hip = b.hip(leg);
    let rest = b.rest_foot(leg);
    let mut k = out;
    while k >= 0.45 {
        let local = hip + (rest - hip).with_y(0.0) * k + Vec3::Y * rest.y;
        let p = at + rot * local;
        match hold_under(world, spider, p + Vec3::Y * 1.0, 3.0) {
            Some((None, w)) => return Some((None, w)),
            Some(_) => k -= 0.1,
            None => return None,
        }
    }
    None
}

/// As `stance_under`, but where something that moves (a car) is over the spot the foot is first
/// set further back in the spider's own frame, 0.2 m at a time up to `back` m, and only then drawn
/// in: a body standing tall at a car's side cannot put a foot in under itself, so a foot drawn in
/// there landed short every time (bitein, D-208's fifth addition).
pub fn stance_clear(
    world: &PhysicsWorld,
    spider: &Spider,
    leg: usize,
    at: Vec3,
    rot: Quat,
    out: f32,
    back: f32,
) -> Option<(Option<BodyId>, Vec3)> {
    let b = &spider.build;
    let hip = b.hip(leg);
    let rest = b.rest_foot(leg);
    let mut k = out;
    while k >= 0.45 {
        let mut shift = 0.0;
        while shift <= back + 1e-3 {
            let local = hip + (rest - hip).with_y(0.0) * k + Vec3::Y * rest.y - Vec3::Z * shift;
            let p = at + rot * local;
            match hold_under(world, spider, p + Vec3::Y * 1.0, 3.0) {
                Some((None, w)) => return Some((None, w)),
                Some(_) => shift += 0.2,
                None => return None,
            }
        }
        k -= 0.1;
    }
    None
}

/// Where leg `leg` would stand with its body at `at` turned `rot`, its reach drawn in to `out`,
/// brought along `down` onto the nearest thing (static or not) within 2.5 m: on a wall, its own
/// down (the mount).
pub fn stance_along(
    world: &PhysicsWorld,
    spider: &Spider,
    leg: usize,
    at: Vec3,
    rot: Quat,
    out: f32,
    down: Vec3,
) -> Option<(Option<BodyId>, Vec3)> {
    let b = &spider.build;
    let hip = b.hip(leg);
    let rest = b.rest_foot(leg);
    let local = hip + (rest - hip).with_y(0.0) * out + Vec3::Y * rest.y;
    let p = at + rot * local;
    let mine = mine(spider);
    let down = down.normalize_or(Vec3::NEG_Y);
    let from = p - down * 1.0;
    let ray = oxijolt::RayCast::new(v3(from), (down * 3.5).into());
    let h = world
        .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
        .ok()
        .flatten()?;
    Some(hold_on(world, h.body, from + down * 3.5 * h.fraction))
}

/// One tick of a spider poised: its body's aim eased toward its goal, each swinging foot along its
/// path (held once it lands), and every hinge's angle worked out to put each foot where it is held,
/// swung or pulled with the body where it aims (`foot_angles`). The angles are kept in `p.q` and
/// returned; the caller sets them.
pub fn poise_tick(world: &PhysicsWorld, spider: &Spider, p: &mut Poise) -> [f32; sp::JOINTS] {
    // (the aim eased toward the goal along a line, no faster than its speed and turn, and never
    // more than `LEAD` m ahead of where the body is: held, it waits for it)
    let (body, body_rot, _, _) = spider.torso_state(world);
    let d = p.goal.0 - p.at;
    let step = p.speed * DT;
    let next = p.at
        + if d.length() > step {
            d.normalize() * step
        } else {
            d
        };
    if (next - body).length() <= LEAD || (next - body).length() < (p.at - body).length() {
        p.at = next;
    }
    let angle = p.rot.angle_between(p.goal.1);
    let turn = p.turn * DT;
    p.rot = if angle > turn {
        p.rot.slerp(p.goal.1, turn / angle)
    } else {
        p.goal.1
    };
    // (re-planting: the foot farthest from where it would stand under the goal, D-187)
    if let Some(r) = p.restep
        && p.settled()
    {
        let mut worst: Option<(usize, f32, (Option<BodyId>, Vec3))> = None;
        let feet = spider.feet(world);
        for leg in 0..sp::LEGS {
            let Foot::Held { on, at } = p.feet[leg] else {
                continue;
            };
            if r.keep[leg] || !spider.has_joint(leg * 3 + 2) {
                continue;
            }
            let spot = match p.down {
                Some(down) => stance_along(world, spider, leg, p.goal.0, p.goal.1, r.out, down),
                None if r.back > 0.0 => {
                    stance_clear(world, spider, leg, p.goal.0, p.goal.1, r.out, r.back)
                }
                None => stance_under(world, spider, leg, p.goal.0, p.goal.1, r.out),
            };
            let Some(spot) = spot else {
                continue;
            };
            if let Some((way, h)) = r.level
                && (point_of(world, spot.0, spot.1).dot(way) - h).abs() > LEVEL_TOL
            {
                continue;
            }
            let hold = point_of(world, on, at);
            let mut d = (hold - point_of(world, spot.0, spot.1)).length();
            // (a foot dragged off its hold has lost it: re-planted before any other)
            if let Some(lost) = r.lost {
                let gone = (feet[leg] - hold).length();
                if gone > lost {
                    d = d.max(r.far + 0.01) + 100.0 + gone;
                }
            }
            if d > r.far && worst.is_none_or(|w| d > w.1) {
                worst = Some((leg, d, spot));
            }
        }
        if let Some((leg, _, (on, to))) = worst {
            let from = spider.feet(world)[leg];
            p.feet[leg] = Foot::Swing {
                from,
                on,
                to,
                lift: STEP_LIFT,
                t: 0.0,
                dur: STEP_TIME,
            };
            p.restepping[leg] = true;
        }
    }
    // (the trim: the body's lag behind its aim, summed)
    p.trim = (p.trim + (p.at - body) * TRIM_GAIN * DT).clamp_length_max(TRIM_MOST);
    let lag = (p.rot * body_rot.inverse()).to_scaled_axis();
    if lag.is_finite() {
        p.trim_turn = (p.trim_turn + lag * TRIM_GAIN * DT).clamp_length_max(TRIM_TURN);
    }
    let aim_at = p.at + p.trim;
    let aim_rot = Quat::from_scaled_axis(p.trim_turn) * p.rot;
    let build: Build = spider.build;
    let inv = aim_rot.inverse();
    let mut q = p.q;
    let land = p.restep.is_some_and(|r| r.land);
    for leg in 0..sp::LEGS {
        let world_at = match p.feet[leg] {
            Foot::Up {
                from,
                via,
                to,
                t,
                dur,
            } => {
                let t = (t + DT).min(dur);
                p.feet[leg] = Foot::Up {
                    from,
                    via,
                    to,
                    t,
                    dur,
                };
                // (in its own frame: where that is with the body where it aims; by way of `via`
                // in the first half when it is drawn in first)
                let s = t / dur;
                let local = if via == from {
                    from.lerp(to, ease(s))
                } else if s < 0.5 {
                    from.lerp(via, ease(s * 2.0))
                } else {
                    via.lerp(to, ease(s * 2.0 - 1.0))
                };
                aim_at + aim_rot * local
            }
            Foot::Held { on, at } => point_of(world, on, at),
            Foot::Swing {
                from,
                on,
                to,
                lift,
                t,
                dur,
            } => {
                let t = t + DT;
                let s = ease(t / dur);
                let end = point_of(world, on, to);
                let at = from.lerp(end, s) + Vec3::Y * lift * (std::f32::consts::PI * s).sin();
                p.feet[leg] = if t >= dur {
                    // (landed short of its spot: held where it is, on what is under it)
                    let f = spider.feet(world)[leg];
                    let mine = std::mem::take(&mut p.restepping[leg]);
                    if land && mine && (f - end).length() > LAND_OFF {
                        let (on, at) = match hold_under(world, spider, f + Vec3::Y * 0.1, 0.3) {
                            Some((o, a)) => (o, a),
                            None => (None, f),
                        };
                        Foot::Held { on, at }
                    } else {
                        Foot::Held { on, at: to }
                    }
                } else {
                    Foot::Swing {
                        from,
                        on,
                        to,
                        lift,
                        t,
                        dur,
                    }
                };
                at
            }
        };
        let local = p.pull[leg].unwrap_or(inv * (world_at - aim_at));
        let a = foot_angles(&build, leg, local);
        q[leg * 3..leg * 3 + 3].copy_from_slice(&a);
    }
    p.q = q;
    q
}

/// Leg `leg`'s foot now in the frame of the body it aims at (a poise's aim, else its body's), for
/// a pull to start from where the foot is.
pub fn foot_local(
    world: &PhysicsWorld,
    spider: &Spider,
    poise: Option<&Poise>,
    leg: usize,
) -> Vec3 {
    let f = spider.feet(world)[leg];
    match poise {
        Some(p) => p.rot.inverse() * (f - p.at),
        None => {
            let (pos, rot, _, _) = spider.torso_state(world);
            rot.inverse() * (f - pos)
        }
    }
}

/// Leg `leg` raised off what it stands on to `to` in its own frame, over `dur` s, from where its
/// foot is now; it sticks to nothing while raised. With `draw` over 0 the foot is first drawn in
/// level toward its hip by that share of the way, over the first half, then raised to `to`.
pub fn poise_raise(
    world: &PhysicsWorld,
    spider: &Spider,
    p: &mut Poise,
    leg: usize,
    to: Vec3,
    dur: f32,
    draw: f32,
) {
    let from = foot_local(world, spider, Some(p), leg);
    // (drawn in level first, out from under whatever overhangs it, then raised)
    let via = from + (spider.build.hip(leg) - from).with_y(0.0) * draw.clamp(0.0, 1.0);
    p.restepping[leg] = false;
    p.feet[leg] = Foot::Up {
        from,
        via,
        to,
        t: 0.0,
        dur: dur.max(DT),
    };
}

// ---------------------------------------------------------------- the mount

/// At the face: within this of it (m, its middle) it begins (its front feet then reach the face at
/// `PLANT_UP`: a leg reaches 1.8 to 2.4 m out 0.2 m over its hip).
pub const FOOT_FROM: f32 = 2.1;
/// Its front feet set on the face this high over the surface it stands on and this far to each side
/// (m), lifted this much on the way over this long (s).
const PLANT_UP: f32 = 0.95;
const PLANT_WIDE: f32 = 1.2;
const PLANT_LIFT: f32 = 0.3;
const PLANT_TIME: f32 = 0.8;
/// Its body turned up to this first (rad), then to lying on the face; its middle this far up it at
/// the end (m over the surface it stood on) and this far out from it (m); its aim moving this fast.
const MID_PITCH: f32 = 0.8;
const ON_HIGH: f32 = 1.9;
const ON_OUT: f32 = 0.66;
const PITCH_SPEED: f32 = 0.3;
/// It goes on from half way once its aim is there, or after this long (s).
const MID_MOST: f32 = 3.0;
const PITCH_TURN: f32 = 0.5;
/// Feet re-planted as it goes: each farther than this from where it would stand (m), its reach drawn
/// in to this share.
const FOLLOW_FAR: f32 = 0.45;
const FOLLOW_OUT: f32 = 0.8;
/// On: its back within this of the face's way out (the cosine), this many feet stuck to the face.
const ON_UP: f32 = 0.85;
const ON_FEET: u32 = 5;
/// How long it tries before it lets go (s).
pub const WALL_MOST: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MountPhase {
    Plant,
    Mid,
    Lie,
}

/// Getting onto a face: the face (a point of it and its way out), what it stands on now (its way
/// out) and how high over it its feet are, the phase and since when, when it began (ticks).
#[derive(Clone, Copy, Debug)]
pub struct Mount {
    pub face: Vec3,
    pub n: Vec3,
    pub below: Vec3,
    pub floor: f32,
    pub phase: MountPhase,
    pub since: u64,
    pub began: u64,
    /// Lying on: the most feet it has had stuck to the face, and since when (`LIE_STALL`).
    pub best: u32,
    pub best_at: u64,
    /// The draw-in (`DRAW_OUT`): 0 not begun, 1 its back two pairs raised since `draw_at`, 2 they
    /// have been set on the face.
    pub drawn: u8,
    pub draw_at: u64,
}

/// Lying on, still `DRAW_OUT` m or more farther out from the face than the lie's `ON_OUT` after
/// `DRAW_AFTER` s, its front pair stuck to the face (the town's walls: hung 1.8 m out, its back feet
/// propping it off the face from the floor, out of the face's reach): its back two pairs are raised
/// off what they stand on, so its gripping front pairs draw its body in to the lie; after `DRAW_FOR`
/// s, or once within `DRAW_IN` m of the lie's distance, they are set on the face where they would
/// stand. Off unless `LAB_CLIMB_DRAW=1`: measured, it did not shorten the town's waits (the town's
/// 12: up 10, held 3 s 9, down 3, against 12, 10 and 1; the lab's 24: held 3 s 18 against 20).
const DRAW_OUT: f32 = 0.5;
const DRAW_AFTER: f32 = 1.0;
const DRAW_FOR: f32 = 1.5;
const DRAW_IN: f32 = 0.25;
fn draw_in() -> bool {
    static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *C.get_or_init(|| std::env::var("LAB_CLIMB_DRAW").is_ok_and(|v| v.trim() == "1"))
}

/// Lying on, its stuck feet on the face no more for this long (s), it is on with what it has, three
/// or more, its back within `ON_UP` of the face's way out (D-187's fourth addition: on four of the
/// town's twelve walls it hung 1.8 m out from the face for 8 s, its back feet out of the face's
/// reach, waiting for five until `WALL_MOST`). Off unless `LAB_CLIMB_LIE_STALL=1`: measured, it took
/// one wall's wait away and left others at the foot longer (the town's 12: up 11, held 3 s 9, down 2,
/// against 12, 10 and 1; the lab's 24: held 3 s 16, down 6, against 20 and 3).
pub const LIE_STALL: f32 = 1.5;
const LIE_STALL_FEET: u32 = 3;
fn lie_stall() -> bool {
    static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *C.get_or_init(|| std::env::var("LAB_CLIMB_LIE_STALL").is_ok_and(|v| v.trim() == "1"))
}

/// What a tick of the mount came to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mounted {
    /// Still getting on.
    Going,
    /// On the face (its back the face's way out, feet stuck to it): after this many seconds, its
    /// middle this high over what it stood on.
    On { secs: f32, up: f32 },
    /// Not on within `WALL_MOST` s.
    GaveUp,
}

/// The face ahead of the spider (within `reach` m along its front, steeper than 0.7 against what
/// it stands on): a point of it and its way out.
pub fn face_ahead(
    world: &PhysicsWorld,
    spider: &Spider,
    climb: &Climb,
    reach: f32,
) -> Option<(Vec3, Vec3)> {
    let (pos, rot, _, _) = spider.torso_state(world);
    let mine = mine(spider);
    let below = if climb.stuck > 0 {
        climb.below
    } else {
        rot * Vec3::Y
    };
    let fwd = rot * Vec3::Z;
    let ray = oxijolt::RayCast::new(v3(pos), (fwd * reach).into());
    let h = world
        .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
        .ok()
        .flatten()?;
    let n = Vec3::from(h.normal).normalize_or_zero();
    (n.dot(below) < 0.7 && n.dot(fwd) < -0.3).then_some((pos + fwd * reach * h.fraction, n))
}

/// The spider begins to get onto the face at `face` (its way out `n`) from what it stands on, at
/// tick `tick`: poised (`poise_begin`; the caller makes its feet stick), its front pair swung up onto
/// the face.
pub fn mount_begin(
    world: &PhysicsWorld,
    spider: &Spider,
    climb: &Climb,
    face: Vec3,
    n: Vec3,
    tick: u64,
) -> (Mount, Poise) {
    let (pos, rot, _, _) = spider.torso_state(world);
    let below = if climb.stuck > 0 {
        climb.below
    } else {
        rot * Vec3::Y
    };
    // (how high over what it stands on: its middle's height above it, less its standing height)
    let floor = pos.dot(below) - spider.build.rest_height;
    let mut p = poise_begin(world, spider, climb);
    let m = Mount {
        face,
        n,
        below,
        floor,
        phase: MountPhase::Plant,
        since: tick,
        began: tick,
        best: 0,
        best_at: tick,
        drawn: 0,
        draw_at: tick,
    };
    // the front pair up onto the face, either side of where its front meets it
    let across = below.cross(n).normalize_or(rot * Vec3::X);
    let base = face - below * (face.dot(below) - floor) + below * PLANT_UP;
    let side = |leg: usize| if leg < 4 { 1.0 } else { -1.0 };
    for leg in [0usize, 4] {
        // (its own left is +x; the face's across as the spider sees it)
        let left = if (rot * Vec3::X).dot(across) >= 0.0 {
            across
        } else {
            -across
        };
        let at = base + left * side(leg) * PLANT_WIDE + n * 0.02;
        poise_step(world, spider, &mut p, leg, None, at, PLANT_LIFT, PLANT_TIME);
    }
    p.goal = (pos, rot);
    (m, p)
}

/// The pose lying on mount `m`'s face (its back the face's way out, its front the way up it) and
/// where its middle is then: what the mount ends at.
pub fn mount_lie(m: &Mount) -> (Vec3, Quat) {
    let up_face = (m.below - m.n * m.below.dot(m.n)).normalize_or(Vec3::Y);
    let lie_rot = Quat::from_mat3(&glam::Mat3::from_cols(m.n.cross(up_face), m.n, up_face));
    let foot_of_face = m.face - m.below * (m.face.dot(m.below) - m.floor);
    (foot_of_face + m.below * ON_HIGH + m.n * ON_OUT, lie_rot)
}

/// One tick of the spider getting onto a face (D-187) at tick `tick`: its phase's aim and its feet
/// following, set on `m` and `p`; whether it is on (the caller ends the poise, keeps its feet stuck
/// and lets its climbing walk take over, the face kept as the way it wants) or has given up (the
/// caller ends the poise).
pub fn mount_tick(
    world: &PhysicsWorld,
    spider: &Spider,
    climb: &Climb,
    m: &mut Mount,
    p: &mut Poise,
    tick: u64,
) -> Mounted {
    let (pos, rot, _, _) = spider.torso_state(world);
    let (lie_at, lie_rot) = mount_lie(m);
    let stuck_on_face = climb
        .feet
        .iter()
        .flatten()
        .filter(|f| f.1.dot(m.n) > 0.8)
        .count() as u32;
    let (phase, since) = (m.phase, m.since);
    let elapsed = (tick - since) as f32 * DT;
    let mut next = None;
    match phase {
        MountPhase::Plant => {
            if p.planted() && elapsed > PLANT_TIME {
                next = Some(MountPhase::Mid);
                // (half way: standing square to the face turned up `MID_PITCH`, part way there)
                let f = (-m.n - m.below * (-m.n).dot(m.below)).normalize_or(rot * Vec3::Z);
                let stand = Quat::from_mat3(&glam::Mat3::from_cols(m.below.cross(f), m.below, f));
                let mid = stand.slerp(lie_rot, MID_PITCH / std::f32::consts::FRAC_PI_2);
                let mid_at = pos.lerp(lie_at, 0.45);
                p.goal = (mid_at, mid);
                p.speed = PITCH_SPEED;
                p.turn = PITCH_TURN;
                p.restep = Some(Restep {
                    far: FOLLOW_FAR,
                    out: FOLLOW_OUT,
                    keep: [false; sp::LEGS],
                    lost: None,
                    level: None,
                    land: false,
                    back: 0.0,
                });
                p.down = Some(-(mid * Vec3::Y));
            }
        }
        MountPhase::Mid => {
            let reached = (p.at - p.goal.0).length() < 0.05 && p.rot.angle_between(p.goal.1) < 0.1;
            if (reached && elapsed > 1.0) || elapsed > MID_MOST {
                next = Some(MountPhase::Lie);
                p.goal = (lie_at, lie_rot);
                p.restep = Some(Restep {
                    far: FOLLOW_FAR,
                    out: FOLLOW_OUT,
                    keep: [false; sp::LEGS],
                    lost: None,
                    level: None,
                    land: false,
                    back: 0.0,
                });
                p.down = Some(-m.n);
            }
        }
        MountPhase::Lie => {
            let up = (rot * Vec3::Y).dot(m.n);
            // (hung out from the face on its front pair: drawn in, then its back feet on the face)
            let out = (pos - m.face).dot(m.n);
            let front = [0usize, 4]
                .iter()
                .all(|&l| climb.feet[l].is_some_and(|f| f.1.dot(m.n) > 0.8));
            if draw_in() && m.drawn == 0 && elapsed > DRAW_AFTER && out > ON_OUT + DRAW_OUT && front
            {
                let b = spider.build;
                for leg in [2usize, 3, 6, 7] {
                    if spider.has_joint(leg * 3 + 2) {
                        let side = if leg < 4 { 1.0 } else { -1.0 };
                        let to = b.hip(leg) + Vec3::new(side * 1.1, -0.2, 0.0);
                        poise_raise(world, spider, p, leg, to, 0.4, 0.0);
                    }
                }
                m.drawn = 1;
                m.draw_at = tick;
            } else if m.drawn == 1
                && (tick >= m.draw_at + (DRAW_FOR / DT) as u64 || out < ON_OUT + DRAW_IN)
            {
                for leg in [2usize, 3, 6, 7] {
                    if !matches!(p.feet[leg], Foot::Up { .. }) {
                        continue;
                    }
                    let spot =
                        stance_along(world, spider, leg, p.goal.0, p.goal.1, FOLLOW_OUT, -m.n);
                    if let Some((on, to)) = spot {
                        poise_step(world, spider, p, leg, on, to, 0.2, STEP_TIME);
                    }
                }
                m.drawn = 2;
            }
            if stuck_on_face > m.best {
                m.best = stuck_on_face;
                m.best_at = tick;
            }
            let stalled = lie_stall()
                && stuck_on_face >= LIE_STALL_FEET
                && tick >= m.best_at + (LIE_STALL / DT) as u64;
            if up > ON_UP && (stuck_on_face >= ON_FEET || stalled) && p.planted() {
                return Mounted::On {
                    secs: (tick - m.began) as f32 * DT,
                    up: pos.dot(m.below) - m.floor,
                };
            }
        }
    }
    if let Some(ph) = next {
        m.phase = ph;
        m.since = tick;
    }
    if tick > m.began + (WALL_MOST / DT) as u64 {
        return Mounted::GaveUp;
    }
    Mounted::Going
}

// ---------------------------------------------------------------- over the top

/// Over a face's top onto what lies beyond it (D-187's fourth addition: the learned climb came up a
/// lab wall to its top in 2 to 3 s and hung there, its middle 0.2 to 0.3 m under the edge, its back
/// to the face, five to seven feet stuck to it, for 10 s and more; the climbing walk keeps the body
/// square to the face it is on, and its front feet stepped into the air over the edge).
///
/// Its legs bend over a square edge very little: the town's build's lifts turn −33 to 20 degrees and
/// its knees −34 to 60, its hips swing 25 degrees either way of their splay, so lying on the face a
/// foot reaches the top no more than about 0.15 m in from the edge, and only from a few places (the
/// front pair with its middle 0.6 m or more under the edge; worked out from `foot_angles` and the
/// folds). Turned over the edge with its holds kept, a hold 0.15 m in stays within reach of the
/// front pair 0.9 m out to their side and of the second pair 1.5 m out only along one way: its
/// middle from 0.6 m under the edge's height to 0.6 m over it as its body turns from lying on the
/// face to lying on the top. So, on the poise, as the mount is:
///
/// - **Rise**: its middle brought to `CREST_FROM` m under the edge's height, lying on the face,
///   every foot not stuck set on the face.
/// - **Hook**: the front pair, then the second pair, swung out over the edge (`CREST_CLEAR` m over
///   it) and down onto the top `CREST_IN` m in from it, `CREST_LAT` m out to each side of its
///   middle line.
/// - **Pitch**: its body turned over the edge to lying on the top while its middle rises to
///   `CREST_TO` m over the edge's height (both at once: its turn's speed set to arrive with its
///   middle), pulled by the four feet stuck on the top; the back pairs kept where they are.
/// - **Lie**: lying on the top, its middle `CREST_OVER` m in from the edge, every foot re-planted
///   onto the top as it goes (never down past the edge, `Restep::level`).
///
/// On: its back within `CREST_UP` of the top's way out and `CREST_FEET` feet stuck to the top; not
/// on within `CREST_MOST` s, it lets go. It sets out only with `CREST_HOLD` feet other than the
/// front pair stuck to the face, and when the face runs out within `CREST_SEE` m over its middle and
/// rays down from over the edge at `CREST_DEEP` in from the face meet a surface facing the way up
/// the face at the same height (a wall half a metre thick is no top to lie on).
pub const CREST_SEE: f32 = 0.8;
const CREST_DEEP: [f32; 2] = [0.8, 2.2];
const CREST_HOLD: u32 = 4;
const CREST_FROM: f32 = 0.3;
const CREST_TO: f32 = 0.6;
const CREST_CLEAR: f32 = 0.12;
/// The front pair's holds and the second pair's on the top: this far in from the edge (m) and out
/// to each side of its middle line (m).
const CREST_IN: [f32; 2] = [0.9, 0.6];
const CREST_LAT: [f32; 2] = [1.2, 1.5];
/// The front pair set down on the top once it has turned this far over (rad).
const CREST_FRONT: f32 = 0.15;
/// Turned this far, the front pair set again this much farther in (m), one foot then the other.
const CREST_FRONT_AGAIN: f32 = 0.4;
const CREST_FRONT_DEEPER: f32 = 0.5;
/// The front pair held up out of the way meanwhile, in its own frame from its hips (m).
const CREST_FRONT_UP: Vec3 = Vec3::new(1.1, 0.0, 0.9);
/// Turning over, a foot on the face dragged this far (m) from its hold is re-planted first.
const CREST_LOST: f32 = 0.25;
/// A held foot stuck farther than this (m) from its hold is held where it is.
const CREST_REHOLD: f32 = 0.1;
/// The second pair swung over the edge this many times at most before it lets go of the move.
const CREST_TRIES: u32 = 3;
/// The second pair holds the face this far under the edge (m).
const CREST_LIP: f32 = 0.4;
const CREST_OVER: f32 = 1.8;
const CREST_LIE: f32 = 0.66;
const CREST_UP: f32 = 0.85;
const CREST_FEET: u32 = 4;
/// A hook's swing out over the edge and its swing down (s); the pitch's speed (m/s); each phase
/// goes on once its aim is there, or after `CREST_PHASE_MOST` s.
const CREST_SWING: f32 = 0.5;
const CREST_SPEED: f32 = 0.3;
/// Turning over, its aim waits while its body lags it by this (rad); the back pair are raised out of
/// the way as it begins, the third pair once it has turned `CREST_LET` rad (worked out from
/// `foot_angles` and the folds: along the pitch a hold on the face goes out of the back pair's reach
/// by 20 degrees and of the third pair's by 40); raised to `CREST_TUCK` out from their hips.
const CREST_LAG: f32 = 0.35;
const CREST_LET: f32 = 0.7;
/// (`LAB_CREST_LET=rad` another, for a measure)
fn crest_let() -> f32 {
    static C: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *C.get_or_init(|| {
        std::env::var("LAB_CREST_LET")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(CREST_LET)
    })
}
const CREST_LET_BACK: f32 = 0.35;
/// The finish (`LAB_CREST_RELEASE`, rad; 0 none): turned this far with the front four on
/// the top, the back two pairs let go and it lies on the top by the front four.
const CREST_RELEASE: f32 = 0.4;
fn crest_release() -> f32 {
    static C: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *C.get_or_init(|| {
        std::env::var("LAB_CREST_RELEASE")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(CREST_RELEASE)
    })
}
/// The back pairs' push turning over (m, `LAB_CREST_PUSH`; 0 lets them go as before).
const CREST_PUSH: f32 = 0.4;
fn crest_push() -> f32 {
    static C: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *C.get_or_init(|| {
        std::env::var("LAB_CREST_PUSH")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(CREST_PUSH)
    })
}
/// Turning over, its aim leads its body by this (rad) along the turn; turned this far (rad) it lies
/// on the top.
const CREST_LEAD: f32 = 0.3;
const CREST_DONE: f32 = 0.95;
/// Its body not turned `CREST_LET` rad over this long (s) into the pitch, it gives the move up.
const CREST_TURN_BY: f32 = 4.0;
const CREST_TUCK: Vec3 = Vec3::new(1.2, -0.3, 0.0);
const CREST_PHASE_MOST: f32 = 3.0;
pub const CREST_MOST: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrestPhase {
    Rise,
    Hook,
    Pitch,
    Lie,
}

/// Going over a face's top: the edge (a point of it), the face's way out, the top's way out (the
/// way up the face), how far out from the face its middle is, the phase and since when, when it
/// began (ticks), and how far the hooks have gone (each pair out over the edge, then down).
#[derive(Clone, Copy, Debug)]
pub struct Crest {
    pub edge: Vec3,
    pub n: Vec3,
    pub top: Vec3,
    pub out: f32,
    pub phase: CrestPhase,
    pub since: u64,
    pub began: u64,
    pub hooked: u8,
    /// Its pose lying on the face (its own turn on it kept) and lying on the top (that turned over
    /// the edge's line).
    pub on_face: Quat,
    pub on_top: Quat,
    /// The pitch's turn (rad/s), held back while its body lags its aim by `CREST_LAG` rad or more.
    pub turn: f32,
    /// The edge's line, the way about which turning takes `on_face` to `on_top`, and where its
    /// middle was from the edge as the turn began: turned over, its middle goes round the edge.
    pub axis: Vec3,
    pub pivot_from: Vec3,
    /// How often a held foot was found stuck away from its hold and held where it was (a trace's).
    pub reheld: u32,
    /// How many times the second pair has been swung over and missed the top.
    pub tries: u32,
}

/// Its own left along the edge (the across that points the way its +x does).
fn crest_left(c: &Crest, rot: Quat) -> Vec3 {
    let across = c.top.cross(c.n).normalize_or(rot * Vec3::X);
    if (rot * Vec3::X).dot(across) >= 0.0 {
        across
    } else {
        -across
    }
}

/// Where leg `leg` (of the front two pairs) hooks over the edge: `CREST_LAT` m out to its side of
/// its middle line (its aim's), `CREST_IN` m in from the edge on the top; `over`, out over the edge
/// on its way there instead.
fn crest_spot(p: &Poise, c: &Crest, left: Vec3, leg: usize, over: bool) -> Vec3 {
    let side = if leg < 4 { 1.0 } else { -1.0 };
    let rank = (leg % 4).min(1);
    let along = (p.at - c.edge).dot(left) + side * CREST_LAT[rank];
    let base = c.edge + left * along;
    if over {
        base + c.top * CREST_CLEAR + c.n * 0.2
    } else {
        base - c.n * CREST_IN[rank] + c.top * 0.02
    }
}

/// The top of the face whose way out is `n` that the spider is on, when it holds on with
/// `CREST_HOLD` feet besides its front pair, the face runs out within `CREST_SEE` m over its middle
/// and a top at least `CREST_DEEP`'s last deep lies beyond it: a point of the edge and the top's way
/// out.
/// Why `crest_ahead` found no top (`LAB_CREST_WHY=1`, a trace's).
fn crest_why(what: &str) {
    if std::env::var("LAB_CREST_WHY").is_ok() {
        eprintln!("crest_ahead: none, {what}");
    }
}

pub fn crest_ahead(
    world: &PhysicsWorld,
    spider: &Spider,
    climb: &Climb,
    n: Vec3,
) -> Option<(Vec3, Vec3)> {
    let (pos, rot, _, _) = spider.torso_state(world);
    let held = (0..sp::LEGS)
        .filter(|&l| l != 0 && l != 4)
        .filter(|&l| climb.feet[l].is_some_and(|f| f.1.dot(n) > 0.8))
        .count() as u32;
    if (rot * Vec3::Y).dot(n) < 0.7 || held < CREST_HOLD {
        crest_why("exit 1");
        return None;
    }
    let fwd = rot * Vec3::Z;
    let u = (fwd - n * fwd.dot(n)).normalize_or_zero();
    if u.length() < 0.5 {
        crest_why("exit 2");
        return None;
    }
    let mine = mine(spider);
    let filter = QueryFilter::new().exclude_bodies(&mine);
    let cast = |from: Vec3, d: Vec3| {
        world
            .cast_ray(&oxijolt::RayCast::new(v3(from), d.into()), &filter)
            .ok()
            .flatten()
            .map(|h| {
                (
                    from + d * h.fraction,
                    Vec3::from(h.normal).normalize_or_zero(),
                )
            })
    };
    // (the face under its middle, or under its front if its middle is already up past the edge, as a
    // quick climb brings it in the town: the face's ray from its middle went over the roof; and none
    // over it within `CREST_SEE`)
    let Some((at, m)) = [0.0f32, 0.6, 1.2]
        .iter()
        .find_map(|d| cast(pos - u * *d, -n * 2.0))
    else {
        crest_why("exit 3 (no hit)");
        return None;
    };
    if m.dot(n) < 0.8 {
        crest_why("exit 4");
        return None;
    }
    let out = (pos - at).dot(n);
    if cast(pos + u * CREST_SEE, -n * (out + 0.5)).is_some_and(|(_, m)| m.dot(n) > 0.8) {
        crest_why("exit 5");
        return None;
    }
    // (the top, from over it, at both depths and the same height)
    let mut tops = Vec::new();
    for deep in CREST_DEEP {
        let from = pos + u * (CREST_SEE + 0.6) - n * (out + deep);
        let (hit, m) = match cast(from, -u * (CREST_SEE + 2.0)) {
            Some(v) => v,
            None => {
                crest_why("exit 6 (no hit)");
                return None;
            }
        };
        if m.dot(u) < 0.8 {
            crest_why("exit 7");
            return None;
        }
        tops.push((hit, m));
    }
    let (h0, m0) = tops[0];
    // (one top at both depths, and over its middle as far as the face ran out: not the floor behind
    // a thin wall)
    let high = (h0 - pos).dot(u);
    if ((tops[1].0 - h0).dot(u)).abs() > 0.2 || !(-1.4..=CREST_SEE + 0.3).contains(&high) {
        crest_why("exit 8");
        return None;
    }
    let edge = h0 + n * ((at - h0).dot(n));
    Some((edge, m0))
}

/// Leg `leg` raised out of the way going over the top: to `CREST_TUCK` out from its hip.
fn crest_tuck(world: &PhysicsWorld, spider: &Spider, p: &mut Poise, leg: usize) {
    let side = if leg < 4 { 1.0 } else { -1.0 };
    let to = spider.build.hip(leg) + Vec3::new(side * CREST_TUCK.x, CREST_TUCK.y, CREST_TUCK.z);
    poise_raise(world, spider, p, leg, to, 0.6, 0.0);
}

/// Whether the face whose way out is `n` that the spider is on (its back within 0.7 of `n`) runs
/// out within `CREST_SEE` m over its middle (a ray at the face from there meets nothing of it): it
/// is at the top (D-187's fourth addition).
pub fn at_top(world: &PhysicsWorld, spider: &Spider, n: Vec3) -> bool {
    let (pos, rot, _, _) = spider.torso_state(world);
    if (rot * Vec3::Y).dot(n) < 0.7 {
        return false;
    }
    let fwd = rot * Vec3::Z;
    let u = (fwd - n * fwd.dot(n)).normalize_or_zero();
    if u.length() < 0.5 {
        return false;
    }
    let mine = mine(spider);
    let filter = QueryFilter::new().exclude_bodies(&mine);
    let face = |from: Vec3| {
        world
            .cast_ray(&oxijolt::RayCast::new(v3(from), (-n * 2.0).into()), &filter)
            .ok()
            .flatten()
            .is_some_and(|h| Vec3::from(h.normal).dot(n) > 0.8)
    };
    face(pos) && !face(pos + u * CREST_SEE)
}

/// The pose lying on a face whose way out is `n`, its front the way `up`.
fn lying(n: Vec3, up: Vec3) -> Quat {
    let up = (up - n * up.dot(n)).normalize_or(Vec3::Y);
    Quat::from_mat3(&glam::Mat3::from_cols(n.cross(up), n, up))
}

/// The spider begins to go over the top at `edge` (the top's way out `top`) of the face whose way
/// out is `n`: poised, its middle brought to `CREST_FROM` under the edge, its loose feet set on the
/// face. The caller makes its feet stick from now (`Climb::held`).
pub fn crest_begin(
    world: &PhysicsWorld,
    spider: &Spider,
    climb: &Climb,
    edge: Vec3,
    n: Vec3,
    top: Vec3,
    tick: u64,
) -> (Crest, Poise) {
    let (pos, rot, _, _) = spider.torso_state(world);
    let mut p = poise_begin(world, spider, climb);
    let out = (pos - edge).dot(n).clamp(0.4, 0.9);
    // (lying on the face square to the edge, and that turned over the edge's line onto the top: turned
    // on the face, the second pair's hold on one side was out of its swing's reach)
    let _ = rot;
    let on_face = lying(n, top);
    let line = n.cross(top).normalize_or(Vec3::X);
    let over = Quat::from_axis_angle(line, std::f32::consts::FRAC_PI_2);
    let axis = if ((over * on_face) * Vec3::Y).dot(top) > 0.0 {
        line
    } else {
        -line
    };
    let on_top = Quat::from_axis_angle(axis, std::f32::consts::FRAC_PI_2) * on_face;
    let c = Crest {
        edge,
        n,
        top,
        out,
        phase: CrestPhase::Rise,
        since: tick,
        began: tick,
        hooked: 0,
        on_face,
        on_top,
        turn: PITCH_TURN,
        axis,
        pivot_from: pos - edge,
        reheld: 0,
        tries: 0,
    };
    let goal_rot = on_face;
    let goal_at = pos + top * ((edge - pos).dot(top) - CREST_FROM);
    for leg in 0..sp::LEGS {
        if climb.feet[leg].is_some() || !spider.has_joint(leg * 3 + 2) {
            continue;
        }
        if let Some((on, to)) = stance_along(world, spider, leg, goal_at, goal_rot, FOLLOW_OUT, -n)
        {
            poise_step(world, spider, &mut p, leg, on, to, 0.15, STEP_TIME);
        }
    }
    p.goal = (goal_at, goal_rot);
    p.speed = CREST_SPEED;
    p.turn = PITCH_TURN;
    p.restep = Some(Restep {
        far: FOLLOW_FAR,
        out: FOLLOW_OUT,
        keep: [false; sp::LEGS],
        lost: None,
        level: None,
        land: false,
        back: 0.0,
    });
    p.down = Some(-n);
    (c, p)
}

/// One tick of the spider going over the top (above): its phase's aim and its feet; whether it is
/// on the top (the caller ends the poise, keeps its feet stuck, and its climbing walk takes over,
/// the top kept as the way it wants) or has given up (the caller ends the poise).
pub fn crest_tick(
    world: &PhysicsWorld,
    spider: &Spider,
    climb: &Climb,
    c: &mut Crest,
    p: &mut Poise,
    tick: u64,
) -> Mounted {
    let (pos, rot, _, _) = spider.torso_state(world);
    let elapsed = (tick - c.since) as f32 * DT;
    let reached = (p.at - p.goal.0).length() < 0.05 && p.rot.angle_between(p.goal.1) < 0.1;
    let top_rot = c.on_top;
    // (a held foot stuck somewhere other than where it was swung to is held where it is stuck: a swing
    // that fell short left the legs aimed for a foot where none was, and the body as far from its aim)
    let feet = spider.feet(world);
    for leg in 0..sp::LEGS {
        if let (Foot::Held { on, at }, Some((_, _, body))) = (p.feet[leg], climb.feet[leg])
            && (point_of(world, on, at) - feet[leg]).length() > CREST_REHOLD
        {
            let (on, at) = hold_on(world, body, feet[leg]);
            p.feet[leg] = Foot::Held { on, at };
            c.reheld += 1;
        }
    }
    let mut next = None;
    match c.phase {
        CrestPhase::Rise => {
            if p.settled() && ((reached && elapsed > 0.3) || elapsed > CREST_PHASE_MOST) {
                next = Some(CrestPhase::Hook);
                p.restep = None;
            }
        }
        CrestPhase::Hook => {
            // (the second pair out over the edge, then down on the top; the front pair held up)
            let pair = [1usize, 5];
            if p.holds(pair[0]) && p.holds(pair[1]) {
                if c.hooked < 2 {
                    let left = crest_left(c, rot);
                    let over = c.hooked == 0;
                    for leg in pair {
                        let to = crest_spot(p, c, left, leg, over);
                        poise_step(world, spider, p, leg, None, to, 0.1, CREST_SWING);
                    }
                    c.hooked += 1;
                } else if p.settled() {
                    // (the second pair not both stuck to the top: swung over again, a few times, then
                    // it lets go of the move)
                    let on_top = |leg: usize| climb.feet[leg].is_some_and(|f| f.1.dot(c.top) > 0.8);
                    if !(on_top(1) && on_top(5)) {
                        if c.tries + 1 >= CREST_TRIES {
                            return Mounted::GaveUp;
                        }
                        c.tries += 1;
                        c.hooked = 0;
                        return Mounted::Going;
                    }
                    // (turned over the edge, its middle going round it)
                    next = Some(CrestPhase::Pitch);
                    c.pivot_from = pos - c.edge;
                    p.speed = 2.0 * CREST_SPEED;
                    p.turn = 2.0 * PITCH_TURN;
                    // (the back two pairs re-planted on the face as it turns, a foot dragged off its
                    // hold first; the front two pairs kept where they hold)
                    let mut keep = [false; sp::LEGS];
                    for leg in [0usize, 1, 4, 5] {
                        keep[leg] = true;
                    }
                    let _ = keep;
                    p.restep = None;
                    p.down = Some(-c.n);
                    // (the front pair held up out of the way until it has turned far enough to set
                    // them on the top: left where they were, past their hinges' reach, they bore on
                    // the turn)
                    let b = spider.build;
                    for (leg, side) in [(0usize, 1.0f32), (4, -1.0)] {
                        let to = b.hip(leg)
                            + Vec3::new(
                                side * CREST_FRONT_UP.x,
                                CREST_FRONT_UP.y,
                                CREST_FRONT_UP.z,
                            );
                        poise_raise(world, spider, p, leg, to, CREST_SWING, 0.0);
                    }
                }
            }
        }
        CrestPhase::Pitch => {
            // (its aim `CREST_LEAD` ahead of its body along the turn round the edge; the third pair
            // let go once it has turned far enough)
            // (how far over: its back from the face's way out toward the top's, whatever its turn
            // about its back)
            let back = rot * Vec3::Y;
            let turned = back.dot(c.top).atan2(back.dot(c.n)).max(0.0);
            let aim = (turned + CREST_LEAD).min(std::f32::consts::FRAC_PI_2);
            let q = Quat::from_axis_angle(c.axis, aim);
            p.goal = (c.edge + q * c.pivot_from, q * c.on_face);
            if crest_push() <= 0.0 && turned > crest_let() && p.holds(2) && p.holds(6) {
                for leg in [2usize, 6] {
                    crest_tuck(world, spider, p, leg);
                }
            }
            // (the owner's push, 2026-11-26: "it needs to be able to extend its rear legs pushing the
            // back of the body away from the wall, which will give the front legs more reach and
            // leverage to grip the actual roof surface": its back two pairs, gripping the face, each
            // drawn toward a point `crest_push` m farther toward the face than its foot in its own
            // frame, so they straighten against it and lever its back end out; let go once out of
            // their reach, as before)
            let push = crest_push();
            if push > 0.0 {
                for leg in [2usize, 3, 6, 7] {
                    let on_face = climb.feet[leg].is_some_and(|f| f.1.dot(c.n) > 0.8);
                    p.pull[leg] = (on_face && p.holds(leg))
                        .then(|| foot_local(world, spider, Some(p), leg) + Vec3::NEG_Y * push);
                }
            }
            if push <= 0.0 && turned > CREST_LET_BACK && p.holds(3) && p.holds(7) {
                for leg in [3usize, 7] {
                    crest_tuck(world, spider, p, leg);
                }
            }
            // (turned far enough over, the front pair down on the top)
            if turned > CREST_FRONT && c.hooked == 2 {
                let left = crest_left(c, rot);
                for leg in [0usize, 4] {
                    let to = crest_spot(p, c, left, leg, false);
                    poise_step(world, spider, p, leg, None, to, 0.3, CREST_SWING);
                }
                c.hooked = 3;
            }
            // (turned further, the front pair set farther in, one at a time: its hold where it first
            // took it left its hips' swing at their stops, and the turn stalled at about 0.55 rad)
            if turned > CREST_FRONT_AGAIN && (c.hooked == 3 || c.hooked == 4) && p.settled() {
                let leg = if c.hooked == 3 { 0usize } else { 4 };
                let left = crest_left(c, rot);
                let to = crest_spot(p, c, left, leg, false) - c.n * CREST_FRONT_DEEPER;
                poise_step(world, spider, p, leg, None, to, 0.3, CREST_SWING);
                c.hooked += 1;
            }
            // (its body not turning over: it lets go of the move)
            if elapsed > CREST_TURN_BY && turned < CREST_LET_BACK {
                return Mounted::GaveUp;
            }
            // (the owner's finish, 2026-11-26: "it can let go grip from the back legs and just pull
            // from the front four to get the rest of the way up": the front four stuck to the top and
            // turned `CREST_RELEASE` rad, the back two pairs let go and are raised, and it lies on
            // the top by the front four's pull)
            let front_four = [0usize, 1, 4, 5]
                .iter()
                .all(|&l| climb.feet[l].is_some_and(|f| f.1.dot(c.top) > 0.8));
            let release = crest_release() > 0.0 && front_four && turned > crest_release();
            if release {
                for leg in [2usize, 3, 6, 7] {
                    crest_tuck(world, spider, p, leg);
                }
            }
            if turned > CREST_DONE || release {
                next = Some(CrestPhase::Lie);
                p.pull = [None; sp::LEGS];
                p.goal = (c.edge + c.top * CREST_LIE - c.n * CREST_OVER, top_rot);
                p.speed = CREST_SPEED;
                p.turn = PITCH_TURN;
                p.restep = Some(Restep {
                    far: FOLLOW_FAR,
                    out: FOLLOW_OUT,
                    keep: [false; sp::LEGS],
                    lost: None,
                    level: Some((c.top, c.edge.dot(c.top))),
                    land: false,
                    back: 0.0,
                });
                p.down = Some(-c.top);
            }
        }
        CrestPhase::Lie => {
            // (a raised foot set on the top where it would stand, once there is a spot there)
            if p.settled() {
                for leg in [2usize, 3, 6, 7] {
                    if !matches!(p.feet[leg], Foot::Up { t, dur, .. } if t >= dur) {
                        continue;
                    }
                    let spot =
                        stance_along(world, spider, leg, p.goal.0, p.goal.1, FOLLOW_OUT, -c.top);
                    if let Some((on, to)) = spot
                        && (point_of(world, on, to).dot(c.top) - c.edge.dot(c.top)).abs() < 0.3
                    {
                        poise_step(world, spider, p, leg, on, to, 0.3, STEP_TIME);
                        break;
                    }
                }
            }
            let on_top = climb
                .feet
                .iter()
                .flatten()
                .filter(|f| f.1.dot(c.top) > 0.8)
                .count() as u32;
            if (rot * Vec3::Y).dot(c.top) > CREST_UP && on_top >= CREST_FEET && p.planted() {
                return Mounted::On {
                    secs: (tick - c.began) as f32 * DT,
                    up: (pos - c.edge).dot(c.top),
                };
            }
        }
    }
    if let Some(ph) = next {
        c.phase = ph;
        c.since = tick;
    }
    if tick > c.began + (CREST_MOST / DT) as u64 {
        return Mounted::GaveUp;
    }
    Mounted::Going
}
