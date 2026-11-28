//! The spider (D-29; the owner, 2026-11-01: "time to train the spider as well for
//! introduction back into the game"). D-19 designs it: a car-sized hunter that climbs anything,
//! hates light and strings webs. This is its body for Jolt and the environment that teaches
//! it to walk, from scratch, the way MuJoCo's Ant learns: no capture to follow, a command (a
//! direction and a speed) to keep to, upright, for little effort.
//!
//! The body takes gmgof's spider for its proportions (`defs/bodies/spider.json`: a foot's reach
//! of about 4.3 m across, a cephalothorax and an abdomen, eight legs held out sideways) and
//! builds it of Jolt bodies: the two body masses welded together, and each leg three capsules
//! (coxa, femur, tibia) on three motorised hinges: the hip turning about the vertical (the
//! leg swinging forward and back), the hip lifting the femur, the knee folding the tibia. A
//! policy sets every hinge's target angle each decision, as the humanoid's does.
//!
//! The legs, front to back on each side: their hips along the cephalothorax's sides, splayed
//! 55, 20, -15 and -45 degrees from straight out; the femur rising 35 degrees, the tibia
//! coming down 61 degrees to the ground, so the body stands 0.69 m up with its feet 1.85 m
//! out from the hips.

//! Two builds of it (`Build`): spider3's, the one it learned its scramble on
//! (`Build::SPIDER3`), and the one gmgof's walk runs on (`Build::GAIT`, D-48: `spider_gait`),
//! its joints narrowed to what that walk uses and its weight moved from the legs to the body.
//!
//! A leg can be cut through at any of its joints (`Spider::sever`, D-57: the game's sword and
//! cars) and made whole again (`Spider::mend`); a policy is told of the joints it lost what
//! `StandIn` says (`Spider::stand_in`).

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, BodySettings, CollisionGroup, ConstraintId, FixedConstraintSettings,
    GroupFilterTableBuilder, HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState,
    PhysicsWorld, RVec3, Shape, SpringSettings,
};

use crate::env::Step;
use crate::policy::{Mode, Policy};
use crate::replay::{Kind, Recorder, colour};
use crate::spider_gait::{GAIT_OBS, Gait, steer};
use crate::world::{DT, block, env_world, floor};

pub const LEGS: usize = 8;
pub const JOINTS: usize = LEGS * 3;
pub const ACT_LEN: usize = JOINTS;
/// Height; gravity in the body's frame; velocity and spin in it; each joint's angle (as a
/// share of its limit) and speed; the command in the body's frame and its speed; each foot's
/// height; the last decision.
pub const OBS_LEN: usize = 1 + 3 + 3 + 3 + JOINTS + JOINTS + 3 + LEGS + JOINTS;
/// A policy correcting gmgof's walk reads that and the walk's own numbers (`Gait::extend`).
pub const TRACK_OBS_LEN: usize = OBS_LEN + GAIT_OBS;

pub const CEPH_HALF: Vec3 = Vec3::new(0.33, 0.16, 0.38);
pub const ABD_HALF: Vec3 = Vec3::new(0.38, 0.28, 0.48);
const ABD_AT: Vec3 = Vec3::new(0.0, 0.08, -0.86);
const HIP_X: f32 = 0.33;
const HIP_Z: [f32; 4] = [0.30, 0.12, -0.06, -0.24];
/// The command's speed at 1, m/s.
pub const TOP_SPEED: f32 = 3.0;
/// Its fangs (D-182): each from under its eyes at the front of the cephalothorax, down and ahead,
/// as (root, tip) in the cephalothorax's frame, this thick.
pub const FANG_RADIUS: f32 = 0.035;
pub fn fangs() -> [(Vec3, Vec3); 2] {
    [1.0f32, -1.0].map(|side| {
        let root = Vec3::new(side * 0.11, -CEPH_HALF.y * 0.55, CEPH_HALF.z - 0.04);
        let way = Vec3::new(-side * 0.1, -0.45, 0.89).normalize();
        (root, root + way * 0.32)
    })
}

/// The cephalothorax's shape: its box, and its fangs with it in a build that has them solid.
pub fn torso_shape(build: &Build) -> Result<Shape, Box<dyn std::error::Error>> {
    let body = Shape::new_box(CEPH_HALF.into())?;
    if !build.fangs {
        return Ok(body);
    }
    let fangs: Vec<(Shape, Vec3, Quat)> = fangs()
        .into_iter()
        .map(|(root, tip)| {
            let d = tip - root;
            let half = (d.length() / 2.0 - FANG_RADIUS).max(0.01);
            Ok((
                Shape::new_capsule(half, FANG_RADIUS)?,
                (root + tip) / 2.0,
                Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            ))
        })
        .collect::<Result<_, Box<dyn std::error::Error>>>()?;
    let mut children = vec![oxijolt::CompoundChild {
        shape: &body,
        position: Vec3::ZERO.into(),
        rotation: Quat::IDENTITY.into(),
        user_data: 0,
    }];
    for (shape, at, rot) in &fangs {
        children.push(oxijolt::CompoundChild {
            shape,
            position: (*at).into(),
            rotation: (*rot).into(),
            user_data: 0,
        });
    }
    Ok(Shape::new_compound(&children)?)
}
/// The hinges' travel a spider squeezing by needs (degrees: the swing, the lift, the knee):
/// its legs all the way in at every phase, effort and turn of its walk came to ±23, -30 to -8
/// and 23 to 57 (`spider_gait`'s `a_tuck_stays_within_the_hinges_and_narrows_the_stance`), and
/// a couple more (D-182).
pub const SQUEEZE_FOLD: [(f32, f32); 3] = [(-25.0, 25.0), (-33.0, 20.0), (-34.0, 60.0)];
/// How far the town's hips lower a femur (degrees, `Build::reaching`).
pub const REACH_LIFT: f32 = 45.0;
/// A dead spider's legs curled (`Spider::curl`): its motors at this share of their strength, the
/// lift raised and the knee folded this far (degrees).
const CURL: f32 = 0.15;
const CURL_LIFT: f32 = -30.0;
const CURL_KNEE: f32 = 55.0;
/// An episode's length in decisions, and a command's hold in ticks (give or take).
const EPISODE: u32 = 600;
const HOLD: u32 = 180;
const HOLD_JITTER: u32 = 120;

/// A spider's build: what its body and legs weigh, how its legs are shaped and how far and
/// how hard their joints turn. The shapes of the cephalothorax and abdomen and where the hips
/// sit are the same for every build.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// Its name in a policy file (`Policy::body`).
    pub name: &'static str,
    pub ceph_mass: f32,
    pub abd_mass: f32,
    /// Each rank's way out from its hip at rest, degrees from straight out, forward positive.
    pub splay: [f32; 4],
    /// Each segment: length, radius, mass.
    pub coxa: (f32, f32, f32),
    pub femur: (f32, f32, f32),
    pub tibia: (f32, f32, f32),
    /// At rest the femur rises this far from level and the tibia comes down this far
    /// (degrees), and the body stands this high.
    pub femur_up: f32,
    pub tibia_down: f32,
    pub rest_height: f32,
    /// Each hinge's travel from rest (degrees, least and most): the hip's swing, the hip's
    /// lift, the knee. (A hinge turns by the right hand about its axis: the swing's, up, takes
    /// the leg back on the +x side and forward on the other; the lift's and the knee's,
    /// up × out, lower the femur and fold the tibia down.)
    pub limits: [(f32, f32); 3],
    /// How far each hinge turns in the body (degrees, least and most), the limits Jolt holds:
    /// the travel above for a build as trained; wider for the town's, whose legs pull in to
    /// squeeze by past what its walk uses (`squeezing`, D-182). The units a policy reads and
    /// sets stay `limits`.
    pub fold: [(f32, f32); 3],
    /// Each hinge's motor: torque at most (N·m), and a spring this stiff (N·m/rad) and damped
    /// (N·m·s/rad), as the humanoid's muscles are (a spring given in Hz is scaled by a leg's
    /// own light inertia, not the body it carries: at 6 Hz spider3's body sank to 0.18 m).
    pub torques: [f32; 3],
    pub stiff: [f32; 3],
    pub damp: [f32; 3],
    /// The solver's velocity and position iterations for the spider's island, at least (0
    /// the world's, `world::solver_steps`): its hinges ask Jolt for them.
    pub steps: (u32, u32),
    /// Whether its fangs are solid, part of its cephalothorax's shape (`fangs`; the town's, D-182);
    /// a build as trained has none.
    pub fangs: bool,
}

impl Build {
    /// spider3's (D-29), gmgof's proportions: hips splayed 55, 20, -15 and -45 degrees, the
    /// femur rising 35 degrees and the tibia coming down 61 to the ground, so the body stands
    /// 0.69 m up with its feet 1.85 m out from the hips. The body light and the legs heavy for
    /// a spider, 80 kg against 160: Jolt's solver goes soft carrying a heavy body on light
    /// links, and at 115 kg on 80 the legs bent at their hinges' held axes until the body sat
    /// at half its height. The hip's lift carries about 450 N·m standing: 9 kN·m/rad gives
    /// about 0.05 rad.
    pub const SPIDER3: Build = Build {
        name: "spider",
        ceph_mass: 40.0,
        abd_mass: 40.0,
        splay: [55.0, 20.0, -15.0, -45.0],
        coxa: (0.25, 0.07, 6.0),
        femur: (1.1, 0.065, 9.0),
        tibia: (1.45, 0.05, 5.0),
        femur_up: 35.0,
        tibia_down: 61.0,
        rest_height: 0.69,
        limits: [(-40.0, 40.0), (-45.0, 45.0), (-50.0, 50.0)],
        fold: [(-40.0, 40.0), (-45.0, 45.0), (-50.0, 50.0)],
        torques: [500.0, 1500.0, 1200.0],
        stiff: [3000.0, 9000.0, 6000.0],
        damp: [250.0, 700.0, 450.0],
        steps: (0, 0),
        fangs: false,
    };

    /// The build gmgof's walk runs on (D-48): spider3's legs splayed to that walk's fan
    /// (`spider_gait::FAN`), 10 kg a leg under a 120 kg body (spider3's were 20 under 80), the
    /// lift and the knee narrowed to what the walk uses (its every phase, effort and turn:
    /// swing 14.2, lift -13.8 to 12.1 and knee -25.9 to 21.3 degrees) and about 8 more, the
    /// motors stiff enough to carry it on four feet (on spider3's the body sank 10 cm onto
    /// them, deeper than the walk lifts a foot), and Jolt given 120 and 24 iterations for its
    /// island (at the world's 20 and 4 these legs bent up to 85 degrees off their hinges).
    pub const GAIT: Build = Build {
        name: "spider-gait",
        ceph_mass: 60.0,
        abd_mass: 60.0,
        splay: [
            crate::spider_gait::FAN[0].to_degrees(),
            crate::spider_gait::FAN[1].to_degrees(),
            crate::spider_gait::FAN[2].to_degrees(),
            crate::spider_gait::FAN[3].to_degrees(),
        ],
        coxa: (0.25, 0.07, 3.0),
        femur: (1.1, 0.065, 4.5),
        tibia: (1.45, 0.05, 2.5),
        femur_up: 35.0,
        tibia_down: 61.0,
        rest_height: 0.69,
        limits: [(-22.0, 22.0), (-22.0, 20.0), (-34.0, 30.0)],
        fold: [(-22.0, 22.0), (-22.0, 20.0), (-34.0, 30.0)],
        torques: [1000.0, 3000.0, 2000.0],
        stiff: [30000.0, 30000.0, 20000.0],
        damp: [500.0, 1500.0, 1000.0],
        steps: (120, 24),
        fangs: false,
    };

    /// The town's spider (D-51, D-182): `GAIT` ten times as heavy and as strong, its hinges free to
    /// pull its legs in, its fangs solid; named `spider-town`, the build the climb is trained on
    /// (D-187's addition, `spider_wall`).
    pub fn town() -> Build {
        let mut b = Build::GAIT.heavier(10.0).squeezing().fanged().reaching();
        b.name = "spider-town";
        b
    }

    /// The build a policy file names: spider3's for `spider` (or nothing), else by name.
    pub fn from_name(name: &str) -> Option<Build> {
        match name {
            "" | "spider" => Some(Build::SPIDER3),
            "spider-gait" => Some(Build::GAIT),
            "spider-town" => Some(Build::town()),
            _ => None,
        }
    }

    /// The build for this process: `LAB_SPIDER_BODY` (a training run's), else spider3's.
    pub fn from_env() -> Build {
        std::env::var("LAB_SPIDER_BODY")
            .ok()
            .and_then(|n| Build::from_name(n.trim()))
            .unwrap_or(Build::SPIDER3)
    }

    /// A hinge's middle and half its travel (radians), hinge kind `k` (swing, lift, knee).
    fn span(&self, k: usize) -> (f32, f32) {
        let (lo, hi) = (self.limits[k].0.to_radians(), self.limits[k].1.to_radians());
        ((lo + hi) * 0.5, (hi - lo) * 0.5)
    }

    /// An angle (radians from rest) in the action's units: -1 at the hinge's least, 1 at its
    /// most.
    pub fn share_of(&self, k: usize, radians: f32) -> f32 {
        let (mid, half) = self.span(k);
        ((radians - mid) / half).clamp(-1.0, 1.0)
    }

    /// The action's units back to radians from rest.
    pub fn angle_of(&self, k: usize, share: f32) -> f32 {
        let (mid, half) = self.span(k);
        mid + share * half
    }

    /// The rest pose in the action's units (all zeros for a hinge whose travel is even).
    pub fn rest_pose(&self) -> [f32; JOINTS] {
        std::array::from_fn(|j| self.share_of(j % 3, 0.0))
    }

    /// Leg `k`'s hip in the body's frame (the cephalothorax's centre at rest, +z ahead).
    pub fn hip(&self, leg: usize) -> Vec3 {
        let side = if leg < 4 { 1.0 } else { -1.0 };
        Vec3::new(side * HIP_X, 0.0, HIP_Z[leg % 4])
    }

    /// Leg `k`'s foot at rest, in the body's frame.
    pub fn rest_foot(&self, leg: usize) -> Vec3 {
        let side = if leg < 4 { 1.0 } else { -1.0 };
        let splay = self.splay[leg % 4].to_radians();
        let (up, down) = (self.femur_up.to_radians(), self.tibia_down.to_radians());
        let reach = self.coxa.0 + self.femur.0 * up.cos() + self.tibia.0 * down.cos();
        let rise = self.femur.0 * up.sin() - self.tibia.0 * down.sin();
        self.hip(leg) + Vec3::new(side * splay.cos() * reach, rise, splay.sin() * reach)
    }

    /// Leg `leg`'s foot in the body's frame with its hinges at `q` (radians from rest: the
    /// swing, the lift, the knee; `spider_gait::foot_angles` the other way).
    pub fn foot_at(&self, leg: usize, q: [f32; 3]) -> Vec3 {
        let side = if leg < 4 { 1.0 } else { -1.0 };
        let splay = self.splay[leg % 4].to_radians();
        let way = splay - side * q[0];
        let out = Vec3::new(side * way.cos(), 0.0, way.sin());
        let femur = self.femur_up.to_radians() - q[1];
        let tibia = -self.tibia_down.to_radians() - q[1] - q[2];
        let reach = self.coxa.0 + self.femur.0 * femur.cos() + self.tibia.0 * tibia.cos();
        let rise = self.femur.0 * femur.sin() + self.tibia.0 * tibia.sin();
        self.hip(leg) + out * reach + Vec3::Y * rise
    }

    /// Its whole mass, kg.
    pub fn mass(&self) -> f32 {
        self.ceph_mass + self.abd_mass + LEGS as f32 * (self.coxa.2 + self.femur.2 + self.tibia.2)
    }

    /// The same spider with its hinges free to turn as far as its legs pulled all the way in
    /// need (`spider_gait::TUCK_MOST`: the swing, the lift and the knee to `SQUEEZE_FOLD`), and its
    /// hips' swing as strong as their lift, for a wall, as the town's is (D-182). Its walk and a
    /// policy's units are as they were.
    pub fn squeezing(mut self) -> Build {
        for k in 0..3 {
            self.fold[k] = (
                self.fold[k].0.min(SQUEEZE_FOLD[k].0),
                self.fold[k].1.max(SQUEEZE_FOLD[k].1),
            );
        }
        // (on a wall its weight comes across the hips' swing, which on the floor carries little: as
        // strong there as its lift, D-182; the town's measures were made so, and without it the
        // wall and the squeeze measured as well)
        self.torques[0] = self.torques[0].max(self.torques[1]);
        self
    }

    /// The same spider with its hips free to lower its femurs to `REACH_LIFT` degrees, so a foot
    /// reaches down over an outside edge onto a roof (D-187's fourth addition; the owner, 2026-11-24:
    /// "more bend is fine, and wider knee fine"): lying on a wall's face its feet reached the top
    /// about 0.5 m in from the edge with the lift's 20 degrees, about 0.95 m with 45, and turned over
    /// the edge about it, the front pair's hold 0.6 m in and the second pair's on the face under the
    /// edge stay in reach all the way over (worked out from `foot_angles`; a wider knee alone reaches
    /// no further). The town's spider (`town`). Its walk and a policy's units are as they were.
    pub fn reaching(mut self) -> Build {
        self.fold[1].1 = self.fold[1].1.max(REACH_LIFT);
        self
    }

    /// The same spider with its fangs solid, part of its cephalothorax (`fangs`): what reaches into
    /// a car through a broken window and bites whoever it touches there, as the town's does
    /// (D-182; the owner, 2026-11-15: "it should break the glass with its legs and actually reach its
    /// pinchers into the car to get the player").
    pub fn fanged(mut self) -> Build {
        self.fangs = true;
        self
    }

    /// Hinge kind `k`'s half travel in the action's units (radians).
    pub fn half(&self, k: usize) -> f32 {
        self.span(k).1
    }

    /// The same spider `k` times as heavy, every part of it, and every motor `k` times as
    /// strong (its spring, its damping and its torque): under gravity every acceleration of it
    /// is as before, so it walks as it did (a policy sees the same), and whatever meets it
    /// meets `k` times the mass (D-51, the town's spider).
    pub fn heavier(mut self, k: f32) -> Build {
        self.ceph_mass *= k;
        self.abd_mass *= k;
        self.coxa.2 *= k;
        self.femur.2 *= k;
        self.tibia.2 *= k;
        for j in 0..3 {
            self.torques[j] *= k;
            self.stiff[j] *= k;
            self.damp[j] *= k;
        }
        self
    }
}

struct Joint {
    id: ConstraintId<HingeConstraint>,
    parent: BodyId,
    child: BodyId,
    /// The hinge's axis in the parent's frame and in the child's, its middle and half its
    /// travel (radians).
    axis: Vec3,
    child_axis: Vec3,
    mid: f32,
    half: f32,
    /// Where the hinge is and its normal, in the parent's frame (to make it again, `mend`),
    /// and whether it was cut through.
    anchor: Vec3,
    normal: Vec3,
    gone: bool,
}

/// A hinge of kind `k` (swing, lift, knee) of `build` at `at` about `axis` (`normal` square to
/// it), its motor holding its rest angle.
#[allow(clippy::too_many_arguments)]
fn hinge(
    world: &mut PhysicsWorld,
    build: &Build,
    k: usize,
    parent: BodyId,
    child: BodyId,
    at: Vec3,
    axis: Vec3,
    normal: Vec3,
) -> Result<ConstraintId<HingeConstraint>, Box<dyn std::error::Error>> {
    let (lo, hi) = (build.fold[k].0.to_radians(), build.fold[k].1.to_radians());
    let id = world.create_constraint(
        parent,
        child,
        &HingeConstraintSettings::new(v3(at), axis.into(), normal.into())
            .limits(lo, hi)
            .solver_steps(build.steps.0, build.steps.1)
            .motor(
                MotorSettings::default()
                    .spring(SpringSettings::StiffnessAndDamping {
                        stiffness: build.stiff[k],
                        damping: build.damp[k],
                    })
                    .torque_limits(-build.torques[k], build.torques[k]),
            ),
    )?;
    if let Ok(mut c) = world.constraint_mut(id) {
        c.set_motor_state(MotorState::Position);
        let _ = c.set_target_angle(0.0);
    }
    Ok(id)
}

/// What a policy reads for the joints and the foot of a leg that is gone (D-57): Jolt's numbers
/// there are a loose part's, not a leg's. The policy itself runs as trained (D-08); only what it
/// is told about a leg it no longer has is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandIn {
    /// Each joint at the middle of its travel and still, the foot on the ground.
    Zeros,
    /// Each joint where the walk asks it to be, moving as the walk moves it, the foot where the
    /// walk puts it against the body as the body is (a correction on the walk only; otherwise
    /// as `Zeros`).
    Walk,
    /// Each joint as it was when the leg came off and still, the foot where that leg would hold
    /// it against the body as the body is.
    Last,
}

/// Where in a spider's observation each joint's angle, each joint's speed and each foot's
/// height begin (`observation`).
const OBS_ANGLES: usize = 10;
const OBS_SPEEDS: usize = OBS_ANGLES + JOINTS;
const OBS_FEET: usize = OBS_SPEEDS + JOINTS + 3;

pub struct Spider {
    pub torso: BodyId,
    pub abdomen: BodyId,
    /// Per leg: coxa, femur, tibia.
    pub segments: Vec<BodyId>,
    pub build: Build,
    joints: Vec<Joint>,
    /// Where each leg was cut through (D-57): the joint its hinge let go at (0 the hip's
    /// swing, the coxa and all below it off; 1 the femur's root; 2 the knee, the tibia off),
    /// none while it is whole; and each joint's angle (the action's units) as it came off.
    pub cut: [Option<usize>; LEGS],
    cut_pose: [f32; JOINTS],
    /// How far its front pair's hips may swing in past their travel toward its middle line now
    /// (degrees; 0, the build's travel, unless a move has asked: play's D-209, so both front feet
    /// meet on one body; the walk and the climb never ask).
    pub front_in: f32,
}

fn v3(v: Vec3) -> RVec3 {
    RVec3::new(v.x, v.y, v.z)
}

impl Spider {
    /// A spider of `build` standing at `at` (its feet on the ground there), facing `yaw` (0 is
    /// +z).
    pub fn spawn(
        world: &mut PhysicsWorld,
        at: Vec3,
        yaw: f32,
        group: u32,
        build: &Build,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let table = GroupFilterTableBuilder::new(1)?.build();
        let collision = CollisionGroup::new(&table, group, 0)?;
        let turn = Quat::from_rotation_y(yaw);
        let centre = at + Vec3::Y * build.rest_height;
        let place = |local: Vec3| centre + turn * local;
        let body = |world: &mut PhysicsWorld,
                    shape: &Shape,
                    pos: Vec3,
                    rot: Quat,
                    mass: f32|
         -> Result<BodyId, Box<dyn std::error::Error>> {
            Ok(world.create_body(
                shape,
                &BodySettings::new_dynamic()
                    .position(v3(pos))
                    .rotation(rot.into())
                    .mass(mass)
                    .friction(1.0)
                    .allow_sleeping(false)
                    .collision_group(collision.clone()),
            )?)
        };
        let torso = body(world, &torso_shape(build)?, centre, turn, build.ceph_mass)?;
        let abdomen = body(
            world,
            &Shape::new_box(ABD_HALF.into())?,
            place(ABD_AT),
            turn,
            build.abd_mass,
        )?;
        let weld = place(Vec3::new(0.0, 0.04, -CEPH_HALF.z));
        world.create_constraint(
            torso,
            abdomen,
            &FixedConstraintSettings::new(
                v3(weld),
                (turn * Vec3::X).normalize().into(),
                (turn * Vec3::Y).normalize().into(),
            ),
        )?;
        let mut segments = Vec::with_capacity(JOINTS);
        let mut joints = Vec::with_capacity(JOINTS);
        for leg in 0..LEGS {
            let side = if leg < 4 { 1.0 } else { -1.0 };
            let k = leg % 4;
            let splay = build.splay[k].to_radians();
            // the leg's way out, in the body's frame
            let out = Vec3::new(side * splay.cos(), 0.0, splay.sin());
            let across = Vec3::Y.cross(out).normalize();
            let hip = Vec3::new(side * HIP_X, 0.0, HIP_Z[k]);
            let up = build.femur_up.to_radians();
            let down = build.tibia_down.to_radians();
            let dirs = [
                out,
                out * up.cos() + Vec3::Y * up.sin(),
                out * down.cos() - Vec3::Y * down.sin(),
            ];
            let segs = [build.coxa, build.femur, build.tibia];
            let mut from = hip;
            let mut parent = torso;
            for (j, ((len, radius, mass), dir)) in segs.iter().zip(dirs).enumerate() {
                let mid = from + dir * (len / 2.0);
                let rot = turn * Quat::from_rotation_arc(Vec3::Y, dir);
                let seg = body(
                    world,
                    &Shape::new_capsule(len / 2.0, *radius)?,
                    place(mid),
                    rot,
                    *mass,
                )?;
                // the hip's swing about the vertical, then the lift and the knee about the
                // leg's across
                let axis_body = if j == 0 { Vec3::Y } else { across };
                // (normalised: turned by a random heading in f32 an axis came out a hair off
                // unit for some seeds, and Jolt refused the joint, ending a training run)
                let axis = (turn * axis_body).normalize();
                let normal = (turn * out).normalize();
                let normal = (normal - axis * normal.dot(axis)).normalize();
                let (lo, hi) = (
                    build.limits[j].0.to_radians(),
                    build.limits[j].1.to_radians(),
                );
                let id = hinge(world, build, j, parent, seg, place(from), axis, normal)?;
                // its axis in the parent's own frame, for the joint's speed later
                let parent_at = world
                    .body(parent)
                    .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))
                    .unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                let parent_rot = parent_at.1;
                let child_rot = world
                    .body(seg)
                    .map(|b| Quat::from(b.rotation()))
                    .unwrap_or(Quat::IDENTITY);
                joints.push(Joint {
                    id,
                    parent,
                    child: seg,
                    axis: parent_rot.inverse() * axis,
                    child_axis: child_rot.inverse() * axis,
                    mid: (lo + hi) * 0.5,
                    half: (hi - lo) * 0.5,
                    anchor: parent_rot.inverse() * (place(from) - parent_at.0),
                    normal: parent_rot.inverse() * normal,
                    gone: false,
                });
                segments.push(seg);
                from += dir * *len;
                parent = seg;
            }
        }
        Ok(Self {
            torso,
            abdomen,
            segments,
            build: *build,
            joints,
            cut: [None; LEGS],
            cut_pose: [0.0; JOINTS],
            front_in: 0.0,
        })
    }

    /// Every joint's target, from a decision in [-1, 1] (-1 the hinge's least, 1 its most).
    pub fn set_targets(&self, world: &mut PhysicsWorld, act: &[f32]) {
        for (j, a) in self.joints.iter().zip(act) {
            let a = if a.is_finite() {
                a.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            if let Ok(mut c) = world.constraint_mut(j.id) {
                let _ = c.set_target_angle(j.mid + a * j.half);
            }
        }
    }

    /// Joint `k`'s travel now (degrees): the build's (`Build::fold`), the front pair's hip swing
    /// widened in toward its middle line by `front_in`.
    pub fn travel(&self, k: usize) -> (f32, f32) {
        let (lo, hi) = self.build.fold[k % 3];
        match (k % 3, k / 3) {
            (0, 0) => (lo.min(-self.front_in), hi),
            (0, 4) => (lo, hi.max(self.front_in)),
            _ => (lo, hi),
        }
    }

    /// The front pair's hip swing let in `deg` degrees past its travel toward its middle line (0
    /// the build's travel again): Jolt's hinge limits and the targets' clamp both.
    pub fn set_front_in(&mut self, world: &mut PhysicsWorld, deg: f32) {
        if (deg - self.front_in).abs() < 1e-3 {
            return;
        }
        self.front_in = deg.max(0.0);
        for leg in [0, 4] {
            let k = leg * 3;
            let (lo, hi) = self.travel(k);
            if let Some(j) = self.joints.get(k)
                && let Ok(mut c) = world.constraint_mut(j.id)
            {
                let _ = c.set_limits(lo.to_radians(), hi.to_radians());
            }
        }
    }

    /// Leg `leg`'s lift and knee motors' damping set to `share` of the build's (1 the build's):
    /// a muscle let loose for a throw (play's D-209), its strength and stiffness as they are.
    pub fn set_leg_damping(&self, world: &mut PhysicsWorld, leg: usize, share: f32) {
        self.set_leg_motors(world, leg, share, 1.0);
    }

    /// Leg `leg`'s lift and knee motors: damping at `damp` of the build's and torque at most `torque`
    /// of the build's (1 and 1 the build's), the spring's stiffness as built: a muscle let loose and
    /// strained for a throw (play's D-209), set back to 1 and 1 when the throw lets go.
    pub fn set_leg_motors(&self, world: &mut PhysicsWorld, leg: usize, damp: f32, torque: f32) {
        for kind in 1..3 {
            let k = leg * 3 + kind;
            if let Some(j) = self.joints.get(k)
                && let Ok(mut c) = world.constraint_mut(j.id)
            {
                let b = &self.build;
                let _ = c.set_motor_settings(
                    MotorSettings::default()
                        .spring(SpringSettings::StiffnessAndDamping {
                            stiffness: b.stiff[kind],
                            damping: b.damp[kind] * damp,
                        })
                        .torque_limits(-b.torques[kind] * torque, b.torques[kind] * torque),
                );
            }
        }
    }

    /// Every joint's target in radians from rest (a squeeze or a climb past the action's units,
    /// D-182), held to the hinges' travel (`travel`).
    pub fn set_angles(&self, world: &mut PhysicsWorld, q: &[f32]) {
        for (k, (j, a)) in self.joints.iter().zip(q).enumerate() {
            let (lo, hi) = self.travel(k);
            let a = if a.is_finite() {
                a.clamp(lo.to_radians(), hi.to_radians())
            } else {
                j.mid
            };
            if let Ok(mut c) = world.constraint_mut(j.id) {
                let _ = c.set_target_angle(a);
            }
        }
    }

    /// Every motor off: the legs fold where its weight and what they lie on put them (dead,
    /// D-51).
    pub fn go_limp(&self, world: &mut PhysicsWorld) {
        for j in &self.joints {
            if let Ok(mut c) = world.constraint_mut(j.id) {
                c.set_motor_state(MotorState::Off);
            }
        }
    }

    /// Dead (D-182): a build whose hinges turn only as far as trained goes limp (`go_limp`), as
    /// before; one free to turn as far as a squeeze needs (`squeezing`) curls its legs up under it,
    /// as a dead spider's do: limp, those legs fell into their pulled-in shape, the tibias upright
    /// under it, and held its body as high as it stands (0.66 m over what was under it, against
    /// 0.24 m with the hinges as trained). Each joint's motor is held at `CURL` of its strength at
    /// the lift raised and the knee folded, so its body comes down onto its legs.
    pub fn curl(&self, world: &mut PhysicsWorld) {
        if self.build.fold == self.build.limits {
            self.go_limp(world);
            return;
        }
        let b = &self.build;
        for (k, j) in self.joints.iter().enumerate() {
            if j.gone {
                continue;
            }
            let kind = k % 3;
            let target = match kind {
                1 => CURL_LIFT.to_radians(),
                2 => CURL_KNEE.to_radians(),
                _ => 0.0,
            };
            if let Ok(mut c) = world.constraint_mut(j.id) {
                let _ = c.set_motor_settings(
                    MotorSettings::default()
                        .spring(SpringSettings::StiffnessAndDamping {
                            stiffness: b.stiff[kind] * CURL,
                            damping: b.damp[kind] * CURL,
                        })
                        .torque_limits(-b.torques[kind] * CURL, b.torques[kind] * CURL),
                );
                c.set_motor_state(MotorState::Position);
                let _ = c.set_target_angle(target);
            }
        }
    }

    /// Every motor on again, as strong as built (after `go_limp` or `curl`).
    pub fn wake(&self, world: &mut PhysicsWorld) {
        let b = &self.build;
        for (k, j) in self.joints.iter().enumerate() {
            let kind = k % 3;
            if let Ok(mut c) = world.constraint_mut(j.id) {
                let _ = c.set_motor_settings(
                    MotorSettings::default()
                        .spring(SpringSettings::StiffnessAndDamping {
                            stiffness: b.stiff[kind],
                            damping: b.damp[kind],
                        })
                        .torque_limits(-b.torques[kind], b.torques[kind]),
                );
                c.set_motor_state(MotorState::Position);
            }
        }
    }

    /// Leg `leg` cut through at joint `at` (0 the hip, 1 the femur's root, 2 the knee; D-57):
    /// that hinge is gone and what hung from it is loose, its own joints limp. The bodies that
    /// came off, none if the leg was already off there or nearer its root.
    pub fn sever(&mut self, world: &mut PhysicsWorld, leg: usize, at: usize) -> Vec<BodyId> {
        if leg >= LEGS || at > 2 || self.cut[leg].is_some_and(|c| c <= at) {
            return Vec::new();
        }
        let first = leg * 3 + at;
        let end = leg * 3 + self.cut[leg].unwrap_or(3);
        let pose = self.joints(world);
        for j in first..end {
            self.cut_pose[j] = pose[j].0;
        }
        let _ = world.remove_constraint(self.joints[first].id);
        self.joints[first].gone = true;
        for j in first + 1..end {
            if let Ok(mut c) = world.constraint_mut(self.joints[j].id) {
                c.set_motor_state(MotorState::Off);
            }
        }
        self.cut[leg] = Some(at);
        self.segments[first..end].to_vec()
    }

    /// Whether joint `j` is there (its leg not cut at it or nearer its root).
    pub fn has_joint(&self, j: usize) -> bool {
        self.cut[j / 3].is_none_or(|c| j % 3 < c)
    }

    /// Whether `body` is a part of a leg that came off.
    pub fn is_off(&self, body: BodyId) -> bool {
        self.segments
            .iter()
            .position(|&b| b == body)
            .is_some_and(|j| !self.has_joint(j))
    }

    /// The legs cut, as (leg, the joint it let go at).
    pub fn legs_off(&self) -> Vec<(usize, usize)> {
        (0..LEGS)
            .filter_map(|l| self.cut[l].map(|c| (l, c)))
            .collect()
    }

    /// Every leg whole again: each hinge that let go made again where it was against its
    /// parent, its motor on. Its parts must first stand as they stood at rest against their
    /// parents (the game puts every body back in its standing pose before this).
    pub fn mend(&mut self, world: &mut PhysicsWorld) -> Result<(), Box<dyn std::error::Error>> {
        for leg in 0..LEGS {
            if self.cut[leg].is_none() {
                continue;
            }
            for j in leg * 3..leg * 3 + 3 {
                if self.joints[j].gone {
                    let (p, q) = world
                        .body(self.joints[j].parent)
                        .map(|b| (Vec3::from(b.position()), Quat::from(b.rotation())))?;
                    let joint = &self.joints[j];
                    let axis = (q * joint.axis).normalize();
                    let normal = q * joint.normal;
                    let normal = (normal - axis * normal.dot(axis)).normalize();
                    let id = hinge(
                        world,
                        &self.build,
                        j % 3,
                        joint.parent,
                        joint.child,
                        p + q * joint.anchor,
                        axis,
                        normal,
                    )?;
                    self.joints[j].id = id;
                    self.joints[j].gone = false;
                } else if let Ok(mut c) = world.constraint_mut(self.joints[j].id) {
                    c.set_motor_state(MotorState::Position);
                }
            }
            self.cut[leg] = None;
        }
        Ok(())
    }

    /// What a policy reads for the legs that are gone, put into `obs` (its `observation`, the
    /// ground under it at `ground`) in place of what Jolt says of those parts: each missing
    /// joint's angle and speed and each missing foot's height, as `how` says (`StandIn`).
    /// `gait` is the walk it corrects, if it does.
    pub fn stand_in(
        &self,
        world: &PhysicsWorld,
        obs: &mut [f32],
        how: StandIn,
        gait: Option<&Gait>,
        ground: f32,
    ) {
        if self.cut.iter().all(Option::is_none) || obs.len() < OBS_FEET + LEGS {
            return;
        }
        let b = &self.build;
        let how = match (how, gait) {
            (StandIn::Walk, None) => StandIn::Zeros,
            (h, _) => h,
        };
        let (pos, rot, _, _) = self.torso_state(world);
        let walk = gait.map(|g| {
            let mut next = g.clone();
            next.advance(DT);
            (g.angles(b), next.angles(b))
        });
        for leg in 0..LEGS {
            let Some(at) = self.cut[leg] else { continue };
            // each joint the leg has, its angle (radians from rest) for the foot
            let mut q = [0.0f32; 3];
            for k in 0..3 {
                let j = leg * 3 + k;
                if k < at {
                    q[k] = b.angle_of(k, obs[OBS_ANGLES + j]);
                    continue;
                }
                let (angle, speed) = match (how, walk) {
                    (StandIn::Walk, Some((now, next))) => {
                        (now[j], ((next[j] - now[j]) / DT * 0.1).clamp(-5.0, 5.0))
                    }
                    (StandIn::Last, _) => (b.angle_of(k, self.cut_pose[j]), 0.0),
                    _ => (b.angle_of(k, 0.0), 0.0),
                };
                q[k] = angle;
                obs[OBS_ANGLES + j] = b.share_of(k, angle);
                obs[OBS_SPEEDS + j] = speed;
            }
            obs[OBS_FEET + leg] = match how {
                StandIn::Zeros => 0.0,
                _ => {
                    let foot = pos + rot * b.foot_at(leg, q);
                    if foot.is_finite() {
                        (foot.y - ground).clamp(-0.5, 1.5)
                    } else {
                        0.0
                    }
                }
            };
        }
    }

    /// Each joint's angle in the action's units, and its speed (rad/s).
    pub fn joints(&self, world: &PhysicsWorld) -> Vec<(f32, f32)> {
        self.joints
            .iter()
            .map(|j| {
                let angle = world.constraint(j.id).map_or(0.0, |c| c.current_angle());
                let spin = |b: BodyId| {
                    world.body(b).map_or((Vec3::ZERO, Quat::IDENTITY), |b| {
                        (Vec3::from(b.angular_velocity()), Quat::from(b.rotation()))
                    })
                };
                let (wp, rp) = spin(j.parent);
                let (wc, _) = spin(j.child);
                ((angle - j.mid) / j.half, (wc - wp).dot(rp * j.axis))
            })
            .collect()
    }

    /// How far the legs bend off their hinges' axes (degrees, the most of any joint): what a
    /// solver gone soft under a heavy body on light links shows (spider3's build note).
    pub fn bend(&self, world: &PhysicsWorld) -> f32 {
        let rot = |b: BodyId| {
            world
                .body(b)
                .map_or(Quat::IDENTITY, |b| Quat::from(b.rotation()))
        };
        self.joints
            .iter()
            .map(|j| {
                let a = rot(j.parent) * j.axis;
                let b = rot(j.child) * j.child_axis;
                a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
            })
            .fold(0.0, f32::max)
    }

    /// Each joint's angle, radians from rest.
    pub fn angles(&self, world: &PhysicsWorld) -> Vec<f32> {
        self.joints
            .iter()
            .map(|j| world.constraint(j.id).map_or(0.0, |c| c.current_angle()))
            .collect()
    }

    /// Each foot's point (the tibia's far end), in the world.
    pub fn feet(&self, world: &PhysicsWorld) -> Vec<Vec3> {
        let half = self.build.tibia.0 / 2.0;
        (0..LEGS)
            .map(|leg| {
                let tibia = self.segments[leg * 3 + 2];
                world.body(tibia).map_or(Vec3::NAN, |b| {
                    Vec3::from(b.position()) + Quat::from(b.rotation()) * Vec3::Y * half
                })
            })
            .collect()
    }

    /// Each foot's point and its velocity, in the world.
    pub fn feet_motion(&self, world: &PhysicsWorld) -> Vec<(Vec3, Vec3)> {
        let half = self.build.tibia.0 / 2.0;
        (0..LEGS)
            .map(|leg| {
                let tibia = self.segments[leg * 3 + 2];
                world.body(tibia).map_or((Vec3::NAN, Vec3::ZERO), |b| {
                    let arm = Quat::from(b.rotation()) * Vec3::Y * half;
                    let v = Vec3::from(b.linear_velocity())
                        + Vec3::from(b.angular_velocity()).cross(arm);
                    (Vec3::from(b.position()) + arm, v)
                })
            })
            .collect()
    }

    /// The body's centre, rotation, velocity and spin.
    pub fn torso_state(&self, world: &PhysicsWorld) -> (Vec3, Quat, Vec3, Vec3) {
        world
            .body(self.torso)
            .map_or((Vec3::NAN, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO), |b| {
                (
                    Vec3::from(b.position()),
                    Quat::from(b.rotation()),
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            })
    }

    /// Its parts into a recorder, near-black with red in the joints, as gmgof's was.
    pub fn record(&self, rec: &mut Recorder) {
        rec.rigid(self.torso, Kind::Box, CEPH_HALF.into(), colour::BOOTS);
        rec.rigid(self.abdomen, Kind::Box, ABD_HALF.into(), colour::BOOTS);
        let b = &self.build;
        for (i, &seg) in self.segments.iter().enumerate() {
            let (len, radius, _) = [b.coxa, b.femur, b.tibia][i % 3];
            let c = if i % 3 == 0 {
                colour::RUST
            } else {
                colour::BOOTS
            };
            rec.rigid(seg, Kind::Capsule, [len / 2.0, radius, 0.0], c);
        }
    }
}

/// One tick of gmgof's walk on a spider, before the world steps: the walk steered from the way
/// the body faces toward `dir` at `speed` (a share of `TOP_SPEED`), and its pose plus `share`
/// of the policy's correction `delta` (`combine`) set as every joint's target. The caller
/// advances the walk (`Gait::advance`) once the world has stepped. The training environment
/// and the game both drive a spider through this.
pub fn drive(
    world: &mut PhysicsWorld,
    spider: &Spider,
    gait: &mut Gait,
    dir: Vec3,
    speed: f32,
    delta: &[f32],
    share: f32,
) {
    let rot = spider.torso_state(world).1;
    let (fwd, turn) = steer(rot * Vec3::Z, dir, speed);
    gait.command(fwd, turn);
    // (its legs pulled in or backing away, D-182: the walk's angles outright, past the units a
    // policy reads where they must be, its correction on them in radians)
    if gait.tuck > 0.0 || gait.back > 0.0 {
        let b = &spider.build;
        let q = gait.angles(b);
        let q: Vec<f32> = q
            .iter()
            .enumerate()
            .map(|(j, a)| {
                let d = delta
                    .get(j)
                    .copied()
                    .filter(|d| d.is_finite())
                    .unwrap_or(0.0);
                a + share * d.clamp(-1.0, 1.0) * b.half(j % 3)
            })
            .collect();
        spider.set_angles(world, &q);
        return;
    }
    let targets = combine(&gait.pose(&spider.build), delta, share);
    spider.set_targets(world, &targets);
}

/// The targets for a policy correcting the walk: the walk's pose turned by `share` of each
/// correction, in the action's units (D-10's `reference + share × delta`; nothing else
/// between the policy and the motors, D-08).
pub fn combine(reference: &[f32], delta: &[f32], share: f32) -> Vec<f32> {
    reference
        .iter()
        .zip(delta.iter().chain(std::iter::repeat(&0.0)))
        .map(|(r, d)| {
            let d = if d.is_finite() {
                d.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            (r + share * d).clamp(-1.0, 1.0)
        })
        .collect()
}

/// The spider's training environment: a spider on a floor (some episodes with low bumps
/// scattered, `LAB_SPIDER_BUMPS` of them), told a direction and a speed (up to `TOP_SPEED`)
/// that change every few seconds; paid for keeping to them, upright, facing its way, for
/// little effort; an episode ends when it rolls over or its body hits the ground, or after
/// `EPISODE` decisions.
///
/// In `Mode::Targets` (spider3's) a decision is every joint's target outright. In
/// `Mode::Track` (D-48) the targets are gmgof's walk (`spider_gait`), steered toward the way it
/// is told, plus `share` of the decision (`combine`): the walk is recomputed every tick and the
/// correction held for the decision's ticks. The observation adds the walk's clock, how much of
/// it shows, and what it was told; half the pay is staying near the walk's pose.
pub struct SpiderEnv {
    world: PhysicsWorld,
    spider: Spider,
    repeat: u32,
    rng: u64,
    decisions: u32,
    dir: Vec3,
    speed: f32,
    hold: u32,
    last: Vec<f32>,
    mode: Mode,
    share: f32,
    gait: Gait,
}

/// The share of episodes with bumps on the floor (`LAB_SPIDER_BUMPS`, 0 by default).
pub fn bump_share() -> f32 {
    std::env::var("LAB_SPIDER_BUMPS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0f32)
        .clamp(0.0, 1.0)
}

/// Track mode's pay for nearness to the walk: `exp(-POSE_K × mean squared error)`, radians
/// over the 24 hinges, worth `POSE_PAY`.
const POSE_K: f32 = 40.0;
const POSE_PAY: f32 = 0.6;
/// Track mode's pay for the body level and steady: a bell on its tilt from upright (radians,
/// this wide), worth `LEVEL_PAY`; a bell on its height about `WALK_HEIGHT` (the walk alone on
/// the `spider-gait` build carried it at 0.62 to 0.67 m), this wide, worth `HEIGHT_PAY`; its
/// bob charged by the square of its vertical speed. (spider6's first run paid 0.2 × the cosine
/// of the tilt and a bell 0.15 m wide about the rest height, and learned to carry its body up
/// to 0.1 m high, tilted 3 to 5 degrees.)
const LEVEL_WIDTH: f32 = 0.05;
const LEVEL_PAY: f32 = 0.3;
const WALK_HEIGHT: f32 = 0.65;
const HEIGHT_WIDTH: f32 = 0.06;
const HEIGHT_PAY: f32 = 0.3;
const BOB: f32 = 0.3;
/// Track mode's charge for each m/s the feet on the floor slide, on average (the first run's
/// planted feet slid 0.6 to 1.2 m/s, the walk alone's 0.1 to 0.6).
const SLIP: f32 = 0.15;

impl SpiderEnv {
    /// spider3's environment: its build, targets outright.
    pub fn new(seed: u64, repeat: u32) -> Self {
        Self::with(seed, repeat, Build::SPIDER3, Mode::Targets, 0.0)
    }

    /// A spider of `build`, its decisions read as `mode` says (`Track`: corrections of
    /// `share` on the walk; anything else: targets outright).
    pub fn with(seed: u64, repeat: u32, build: Build, mode: Mode, share: f32) -> Self {
        let (world, spider, rng) = Self::build(seed, &build).expect("a spider's world");
        let mode = if mode == Mode::Track {
            Mode::Track
        } else {
            Mode::Targets
        };
        let mut e = Self {
            world,
            spider,
            repeat: repeat.max(1),
            rng,
            decisions: 0,
            dir: Vec3::Z,
            speed: 0.0,
            hold: 0,
            last: vec![0.0; ACT_LEN],
            mode,
            share: share.clamp(0.0, 1.0),
            gait: Gait::new(&build),
        };
        e.command();
        e
    }

    fn build(
        seed: u64,
        build: &Build,
    ) -> Result<(PhysicsWorld, Spider, u64), Box<dyn std::error::Error>> {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut world = env_world()?;
        floor(&mut world)?;
        if unit(&mut rng) < bump_share() {
            for _ in 0..14 {
                let half = Vec3::new(
                    0.3 + 0.9 * unit(&mut rng),
                    0.03 + 0.09 * unit(&mut rng),
                    0.3 + 0.9 * unit(&mut rng),
                );
                let (x, z) = ((unit(&mut rng) - 0.5) * 24.0, (unit(&mut rng) - 0.5) * 24.0);
                if x.hypot(z) > 2.5 {
                    block(&mut world, half, x, z)?;
                }
            }
        }
        let yaw = (unit(&mut rng) - 0.5) * std::f32::consts::TAU;
        let spider = Spider::spawn(&mut world, Vec3::ZERO, yaw, 1, build)?;
        Ok((world, spider, rng))
    }

    fn command(&mut self) {
        let yaw = (unit(&mut self.rng) - 0.5) * std::f32::consts::TAU;
        self.dir = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        self.speed = if unit(&mut self.rng) < 0.15 {
            0.0
        } else {
            0.2 + 0.8 * unit(&mut self.rng)
        };
        self.hold = HOLD + (unit(&mut self.rng) * HOLD_JITTER as f32) as u32;
    }

    pub fn reset(&mut self, seed: u64) -> Vec<f32> {
        let build = self.spider.build;
        let (world, spider, rng) = Self::build(seed, &build).expect("a spider's world");
        self.world = world;
        self.spider = spider;
        self.rng = rng;
        self.decisions = 0;
        self.last = vec![0.0; ACT_LEN];
        self.gait = Gait::new(&build);
        self.command();
        self.observe()
    }

    /// The command, for a scene that drives it.
    pub fn set_command(&mut self, dir: Vec3, speed: f32) {
        self.dir = dir.with_y(0.0).normalize_or(Vec3::Z);
        self.speed = speed.clamp(0.0, 1.0);
        self.hold = u32::MAX;
    }

    pub fn world(&self) -> &PhysicsWorld {
        &self.world
    }

    pub fn spider(&self) -> &Spider {
        &self.spider
    }

    pub fn gait(&self) -> &Gait {
        &self.gait
    }

    pub fn observe(&self) -> Vec<f32> {
        let mut o = observation(
            &self.world,
            &self.spider,
            self.dir,
            self.speed,
            &self.last,
            0.0,
        );
        if self.mode == Mode::Track {
            self.gait.extend(&mut o);
        }
        o
    }

    pub fn step(&mut self, act: &[f32]) -> Step {
        let act: Vec<f32> = act
            .iter()
            .map(|a| {
                if a.is_finite() {
                    a.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        if self.mode == Mode::Track {
            for _ in 0..self.repeat {
                drive(
                    &mut self.world,
                    &self.spider,
                    &mut self.gait,
                    self.dir,
                    self.speed,
                    &act,
                    self.share,
                );
                let _ = self.world.step(DT);
                self.gait.advance(DT);
            }
        } else {
            self.spider.set_targets(&mut self.world, &act);
            for _ in 0..self.repeat {
                let _ = self.world.step(DT);
            }
        }
        self.decisions += 1;
        self.hold = self.hold.saturating_sub(self.repeat);
        if self.hold == 0 {
            self.command();
        }
        let (pos, rot, vel, spin) = self.spider.torso_state(&self.world);
        let want = self.dir * self.speed * TOP_SPEED;
        let flat = vel.with_y(0.0);
        let track = (-(flat - want).length_squared() / 1.5).exp();
        // progress the way it was told, paid in a straight line up to the speed asked (the
        // bell above alone gave standing nearly what trying did, and spider2 learned to stand)
        let target = self.speed * TOP_SPEED;
        let along = flat.dot(self.dir);
        let side = (flat - self.dir * along).length();
        let pace = if target > 0.1 {
            (along / target).clamp(-0.5, 1.0)
        } else {
            -flat.length().min(1.0)
        };
        let up = (rot * Vec3::Y).y;
        let face = if self.speed > 0.15 {
            (rot * Vec3::Z)
                .with_y(0.0)
                .normalize_or_zero()
                .dot(self.dir)
        } else {
            0.0
        };
        let n = act.len().max(1) as f32;
        let effort = act.iter().map(|a| a * a).sum::<f32>() / n;
        let jerk = act
            .iter()
            .zip(&self.last)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / n;
        let wobble = spin.x * spin.x + spin.z * spin.z;
        let low = if pos.y < 0.35 { 0.3 } else { 0.0 };
        let reward = if self.mode == Mode::Track {
            // the walk's pose, kept near; the body at its standing height. Told to move,
            // standing still forgoes the pace (0.8) and most of the pose (the walk's legs
            // swing), so it pays clearly less than walking: spider2 and spider4 stood because
            // standing paid nearly what trying did.
            let pose = (-POSE_K * self.pose_error().powi(2)).exp();
            let tilt = up.clamp(-1.0, 1.0).acos();
            let level = (-(tilt / LEVEL_WIDTH).powi(2)).exp();
            let height = (-((pos.y - WALK_HEIGHT) / HEIGHT_WIDTH).powi(2)).exp();
            let foot_r = self.spider.build.tibia.1;
            let (mut slid, mut planted) = (0.0, 0);
            for (p, v) in self.spider.feet_motion(&self.world) {
                if p.y < foot_r + 0.01 {
                    slid += v.with_y(0.0).length();
                    planted += 1;
                }
            }
            let slip = if planted > 0 {
                slid / planted as f32
            } else {
                0.0
            };
            POSE_PAY * pose + track + 0.8 * pace - 0.2 * side.min(2.0)
                + LEVEL_PAY * level
                + HEIGHT_PAY * height
                + 0.15 * face
                + 0.1
                - 0.05 * effort
                - 0.05 * jerk
                - 0.01 * wobble
                - BOB * vel.y * vel.y
                - SLIP * slip.min(2.0)
                - low
        } else {
            track + 0.8 * pace - 0.2 * side.min(2.0) + 0.25 * up + 0.15 * face + 0.1
                - 0.02 * effort
                - 0.05 * jerk
                - 0.01 * wobble
                - low
        };
        self.last = act;
        let fallen = !pos.y.is_finite() || up < 0.2 || pos.y < 0.12;
        let done = fallen || self.decisions >= EPISODE;
        Step {
            obs: self.observe(),
            reward: if reward.is_finite() { reward } else { -1.0 },
            done,
        }
    }

    /// How far the joints are from the walk's pose now: radians, root mean square over the 24
    /// hinges.
    pub fn pose_error(&self) -> f32 {
        let q = self.spider.angles(&self.world);
        let r = self.gait.angles(&self.spider.build);
        (q.iter()
            .zip(r.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / JOINTS as f32)
            .sqrt()
    }
}

/// What a spider's policy sees: its height, gravity, velocity and spin in its frame, each
/// joint's angle and speed, the command (`dir` in its frame, `speed` a share of `TOP_SPEED`),
/// each foot's height and its last decision. Heights are over `ground` (0 in its training
/// world, whose floor is at 0; in the game, the ground under it). A policy correcting the walk
/// reads the walk's numbers after these (`Gait::extend`).
pub fn observation(
    world: &PhysicsWorld,
    spider: &Spider,
    dir: Vec3,
    speed: f32,
    last: &[f32],
    ground: f32,
) -> Vec<f32> {
    let (pos, rot, vel, spin) = spider.torso_state(world);
    let inv = rot.inverse();
    let mut o = Vec::with_capacity(TRACK_OBS_LEN);
    o.push(pos.y - ground);
    o.extend((inv * Vec3::NEG_Y).to_array());
    o.extend((inv * vel).to_array());
    o.extend((inv * spin * 0.25).to_array());
    let joints = spider.joints(world);
    o.extend(joints.iter().map(|j| j.0));
    o.extend(joints.iter().map(|j| (j.1 * 0.1).clamp(-5.0, 5.0)));
    let d = inv * dir;
    o.push(d.x);
    o.push(d.z);
    o.push(speed);
    o.extend(
        spider
            .feet(world)
            .iter()
            .map(|f| (f.y - ground).clamp(-0.5, 1.5)),
    );
    o.extend(last.iter().copied());
    for x in o.iter_mut() {
        if !x.is_finite() {
            *x = 0.0;
        }
    }
    o
}

fn unit(rng: &mut u64) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 40) as f32 / (1u64 << 24) as f32
}

/// What walks a spider in a scene.
#[derive(Clone, Copy)]
pub enum Walker<'a> {
    /// A policy: spider3's targets, or a correction on the walk; its file says which, its
    /// share and its build.
    Policy(&'a Policy),
    /// gmgof's walk alone on a build: no correction, no learning.
    Gait(Build),
}

impl Walker<'_> {
    /// Its environment, seeded.
    pub fn env(&self, seed: u64) -> SpiderEnv {
        match self {
            Walker::Policy(p) => SpiderEnv::with(
                seed,
                p.repeat.max(1),
                Build::from_name(&p.body).unwrap_or(Build::SPIDER3),
                p.mode,
                p.share,
            ),
            Walker::Gait(b) => SpiderEnv::with(seed, 2, *b, Mode::Track, 0.0),
        }
    }

    /// Its decision on an observation.
    pub fn act(&self, obs: &[f32]) -> Vec<f32> {
        match self {
            Walker::Policy(p) => p.act(obs),
            Walker::Gait(_) => vec![0.0; ACT_LEN],
        }
    }
}

/// One leg of the course: what it was told, how fast it went that way and across it (m/s).
#[derive(Clone, Debug)]
pub struct CourseLeg {
    pub text: &'static str,
    pub asked: f32,
    pub went: f32,
    pub across: f32,
    /// The joints from gmgof's walk (radians, root mean square over the leg; for a walker
    /// that tracks it, else NaN).
    pub pose_err: f32,
}

/// A spider walking a set course, recorded: straight ahead at three speeds, turning back,
/// standing, walking off sideways. Returns the recorder, how far it went and each leg's
/// speeds (fewer legs if it fell).
pub fn replay(walker: Walker, seed: u64) -> (Recorder, f32, Vec<CourseLeg>) {
    let mut env = walker.env(seed);
    let mut rec = Recorder::new(DT * env.repeat as f32, 0.002);
    env.spider.record(&mut rec);
    let course: [(f32, f32, f32, &str); 6] = [
        (0.0, 0.5, 4.0, "walking at 1.5 m/s"),
        (0.0, 1.0, 4.0, "at its top, 3 m/s"),
        (std::f32::consts::FRAC_PI_2, 0.7, 4.0, "told to go left"),
        (std::f32::consts::PI, 0.7, 4.0, "and back"),
        (0.0, 0.0, 3.0, "told to stand"),
        (
            -std::f32::consts::FRAC_PI_2,
            1.0,
            4.0,
            "and off to the right at its top",
        ),
    ];
    let start = env.spider.torso_state(&env.world).0;
    let (_, rot0, _, _) = env.spider.torso_state(&env.world);
    let facing = (rot0 * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    let mut t = 0.0;
    let mut obs = env.observe();
    let mut legs = Vec::new();
    rec.capture(&env.world);
    for (turn, speed, secs, text) in course {
        rec.caption(t, text);
        env.set_command(Quat::from_rotation_y(turn) * facing, speed);
        let steps = (secs / (DT * env.repeat as f32)) as usize;
        let from = env.spider.torso_state(&env.world).0;
        let leg_t = t;
        let mut err = 0.0;
        for _ in 0..steps {
            let act = walker.act(&obs);
            let s = env.step(&act);
            obs = s.obs;
            err += env.pose_error().powi(2);
            rec.capture(&env.world);
            t += DT * env.repeat as f32;
            if s.done && env.decisions < EPISODE {
                rec.caption(t, "it fell");
                println!("spider-leg: {text:<34} it fell");
                let end = env.spider.torso_state(&env.world).0;
                return (rec, (end - start).with_y(0.0).length(), legs);
            }
            if env.decisions >= EPISODE {
                env.decisions = 0;
            }
        }
        // how fast it went the way it was told, for each leg of the course
        let moved = (env.spider.torso_state(&env.world).0 - from).with_y(0.0);
        let dir = (Quat::from_rotation_y(turn) * facing)
            .with_y(0.0)
            .normalize_or(Vec3::Z);
        let secs = (t - leg_t).max(1e-3);
        let leg = CourseLeg {
            text,
            asked: speed * TOP_SPEED,
            went: moved.dot(dir) / secs,
            across: (moved - dir * moved.dot(dir)).length() / secs,
            pose_err: if env.mode == Mode::Track {
                (err / steps.max(1) as f32).sqrt()
            } else {
                f32::NAN
            },
        };
        println!(
            "spider-leg: {text:<34} asked {:.2} m/s, went {:.2} m/s its way, {:.2} across{}",
            leg.asked,
            leg.went,
            leg.across,
            if leg.pose_err.is_finite() {
                format!(", {:.3} rad from the walk", leg.pose_err)
            } else {
                String::new()
            }
        );
        legs.push(leg);
    }
    let end = env.spider.torso_state(&env.world).0;
    (rec, (end - start).with_y(0.0).length(), legs)
}

/// What a walk did told one speed straight ahead on a bare floor (`trial`).
#[derive(Clone, Debug, Default)]
pub struct Trial {
    /// Asked and went (m/s, the way it was told and across it), after the warm-up.
    pub asked: f32,
    pub went: f32,
    pub across: f32,
    /// The body's height (m): mean and least; its tilt from upright (degrees): mean and most.
    pub height: f32,
    pub lowest: f32,
    pub tilt: f32,
    pub tilt_most: f32,
    /// Feet on the floor, on average; how fast the feet on the floor that the walk has in its
    /// stance slid (m/s, mean; every foot on the floor for a walker with no walk), and the
    /// share of them sliding faster than 0.25 m/s.
    pub planted: f32,
    pub slip: f32,
    pub sliding: f32,
    /// The joints from the walk's pose: radians, root mean square, over all and by kind
    /// (swing, lift, knee).
    pub pose_err: f32,
    pub pose_kind: [f32; 3],
    /// The most any joint bent off its hinge's axis (degrees).
    pub bend: f32,
    /// When it fell (s from the start), if it did.
    pub fell: Option<f32>,
}

/// gmgof's walk alone (or a policy on it) told `speed` (a share of `TOP_SPEED`) straight
/// ahead on a bare floor for `warm` s, then measured over `secs` s.
pub fn trial(walker: Walker, seed: u64, speed: f32, warm: f32, secs: f32) -> Trial {
    let mut env = walker.env(seed);
    let rot0 = env.spider.torso_state(&env.world).1;
    let facing = (rot0 * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    env.set_command(facing, speed);
    let tick = DT * env.repeat as f32;
    let mut obs = env.observe();
    let mut out = Trial {
        asked: speed * TOP_SPEED,
        lowest: f32::MAX,
        ..Trial::default()
    };
    let foot_r = env.spider.build.tibia.1;
    let (mut n, mut feet_n, mut slid_n, mut slipping) = (0usize, 0usize, 0usize, 0usize);
    let mut from = None;
    let total = ((warm + secs) / tick) as usize;
    for i in 0..total {
        let before = env.spider.feet(&env.world);
        let body_before = env.spider.torso_state(&env.world).0;
        // the feet the walk has on the floor through this step (all, with no walk)
        let b = env.spider.build;
        let stance: Vec<bool> = (0..LEGS)
            .map(|k| {
                env.mode != Mode::Track
                    || (env.gait.foot(&b, k).y <= b.rest_foot(k).y + 1e-6 && env.gait.amp > 0.5)
            })
            .collect();
        let s = env.step(&walker.act(&obs));
        obs = s.obs;
        let fell = s.done && env.decisions < EPISODE;
        if env.decisions >= EPISODE {
            env.decisions = 0;
        }
        let (pos, rot, _, _) = env.spider.torso_state(&env.world);
        if fell {
            out.fell = Some((i + 1) as f32 * tick);
            break;
        }
        if (i as f32 + 0.5) * tick < warm {
            continue;
        }
        from.get_or_insert(body_before);
        let after = env.spider.feet(&env.world);
        n += 1;
        out.height += pos.y;
        out.lowest = out.lowest.min(pos.y);
        let tilt = (rot * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees();
        out.tilt += tilt;
        out.tilt_most = out.tilt_most.max(tilt);
        out.pose_err += env.pose_error().powi(2);
        let q = env.spider.angles(&env.world);
        let r = env.gait.angles(&env.spider.build);
        for (j, (a, b)) in q.iter().zip(r.iter()).enumerate() {
            out.pose_kind[j % 3] += (a - b) * (a - b) / LEGS as f32;
        }
        out.bend = out.bend.max(env.spider.bend(&env.world));
        for ((a, b), stands) in before.iter().zip(&after).zip(&stance) {
            if a.y < foot_r + 0.01 && b.y < foot_r + 0.01 {
                feet_n += 1;
                if !stands {
                    continue;
                }
                let v = (*b - *a).with_y(0.0).length() / tick;
                out.slip += v;
                slid_n += 1;
                if v > 0.25 {
                    slipping += 1;
                }
            }
        }
    }
    if let Some(start) = from {
        let end = env.spider.torso_state(&env.world).0;
        let moved = (end - start).with_y(0.0);
        let secs = n as f32 * tick;
        out.went = moved.dot(facing) / secs.max(1e-3);
        out.across = (moved - facing * moved.dot(facing)).length() / secs.max(1e-3);
    }
    let n = n.max(1) as f32;
    out.height /= n;
    out.tilt /= n;
    out.pose_err = (out.pose_err / n).sqrt();
    for k in out.pose_kind.iter_mut() {
        *k = (*k / n).sqrt();
    }
    out.planted = feet_n as f32 / n;
    out.slip /= slid_n.max(1) as f32;
    out.sliding = slipping as f32 / slid_n.max(1) as f32;
    if out.lowest == f32::MAX {
        out.lowest = 0.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spider_stands_on_its_motors() {
        // its joints held at rest for 5 s: it stays up, level, where it was
        let mut env = SpiderEnv::new(7, 2);
        let start = env.spider.torso_state(&env.world).0;
        let zero = vec![0.0; ACT_LEN];
        for _ in 0..150 {
            env.step(&zero);
        }
        let (pos, rot, _, _) = env.spider.torso_state(&env.world);
        let up = (rot * Vec3::Y).y;
        let drift = (pos - start).with_y(0.0).length();
        let feet = env.spider.feet(&env.world);
        let js = env.spider.joints(&env.world);
        eprintln!(
            "  joints (share of limit): {:?}",
            js.iter()
                .take(6)
                .map(|j| (j.0 * 100.0).round() / 100.0)
                .collect::<Vec<_>>()
        );
        let low = feet.iter().map(|f| f.y).fold(f32::MAX, f32::min);
        let high = feet.iter().map(|f| f.y).fold(f32::MIN, f32::max);
        eprintln!(
            "SPIDER standing 5 s: body at {:.2} m (rest {}), up {up:.3}, drifted {drift:.2} m, feet {low:.2} to {high:.2} m; obs {OBS_LEN}, act {ACT_LEN}",
            pos.y,
            Build::SPIDER3.rest_height
        );
        assert!(pos.y > 0.45 && up > 0.95 && drift < 0.3);
    }

    #[test]
    fn the_gait_build_stands_and_walks_gmgofs_walk_alone() {
        // D-48: the build gmgof's walk runs on, standing 5 s on its motors at rest, then the
        // walk alone (no correction) told 1.5 m/s straight ahead
        let b = Build::GAIT;
        let mut env = SpiderEnv::with(7, 2, b, Mode::Targets, 0.0);
        let rest = b.rest_pose().to_vec();
        for _ in 0..150 {
            env.step(&rest);
        }
        let (pos, rot, _, _) = env.spider.torso_state(&env.world);
        let up = (rot * Vec3::Y).y;
        let t = trial(Walker::Gait(b), 5, 0.5, 2.0, 6.0);
        eprintln!(
            "SPIDER gait build ({:.0} kg) standing 5 s: body at {:.2} m, up {up:.3}; the walk \
             alone asked {:.2} m/s: went {:.2}, body {:.2} m (least {:.2}), tilt {:.1} (most \
             {:.1}), stance feet sliding {:.2} m/s, joints {:.3} rad from the walk, bent {:.1} \
             degrees off their hinges at most, fell {:?}",
            b.mass(),
            pos.y,
            t.asked,
            t.went,
            t.height,
            t.lowest,
            t.tilt,
            t.tilt_most,
            t.slip,
            t.pose_err,
            t.bend,
            t.fell
        );
        assert!(pos.y > 0.6 && up > 0.99);
        assert!(t.fell.is_none() && t.went > 1.0 && t.tilt_most < 5.0 && t.lowest > 0.5);
    }

    #[test]
    fn a_tracking_spider_runs() {
        // random corrections on the walk for 20 s of episodes: the environment keeps answering
        let mut env = SpiderEnv::with(3, 2, Build::GAIT, Mode::Track, 0.25);
        let mut rng = 99u64;
        let (mut episodes, mut total) = (0, 0.0);
        assert_eq!(env.observe().len(), TRACK_OBS_LEN);
        for _ in 0..600 {
            let act: Vec<f32> = (0..ACT_LEN).map(|_| unit(&mut rng) * 2.0 - 1.0).collect();
            let s = env.step(&act);
            assert_eq!(s.obs.len(), TRACK_OBS_LEN);
            assert!(s.reward.is_finite());
            total += s.reward;
            if s.done {
                episodes += 1;
                env.reset(episodes as u64 + 11);
            }
        }
        eprintln!(
            "SPIDER tracking, random corrections: 600 decisions, {episodes} episodes ended, mean \
             reward {:.3}",
            total / 600.0
        );
    }

    #[test]
    fn spider3s_build_is_its_own() {
        // spider3's policy reads its build by its name and nothing about it moved (D-48)
        assert_eq!(Build::from_name("spider"), Some(Build::SPIDER3));
        assert_eq!(Build::from_name(""), Some(Build::SPIDER3));
        assert_eq!(Build::from_name("spider-gait"), Some(Build::GAIT));
        assert!(Build::SPIDER3.rest_pose().iter().all(|a| *a == 0.0));
        assert_eq!(Build::SPIDER3.mass(), 240.0);
        let b = Build::GAIT;
        assert_eq!(b.mass(), 200.0);
        // its rest height is where its legs put it
        let foot = b.rest_foot(0).y - b.tibia.1;
        assert!(
            (b.rest_height + foot).abs() < 0.01,
            "{}",
            b.rest_height + foot
        );
    }

    #[test]
    fn a_heavier_build_is_the_same_spider_scaled() {
        // D-51: the town's spider, ten times the build gmgof's walk runs on, every motor as
        // many times as strong; its shape and travel as they were
        assert_eq!(Build::GAIT.heavier(1.0), Build::GAIT);
        let (a, b) = (Build::GAIT, Build::GAIT.heavier(10.0));
        assert!((b.mass() - 10.0 * a.mass()).abs() < 1e-3);
        assert_eq!(
            (b.name, b.limits, b.splay, b.steps),
            (a.name, a.limits, a.splay, a.steps)
        );
        for j in 0..3 {
            assert!((b.torques[j] - 10.0 * a.torques[j]).abs() < 1e-3);
            assert!((b.stiff[j] - 10.0 * a.stiff[j]).abs() < 1e-2);
            assert!((b.damp[j] - 10.0 * a.damp[j]).abs() < 1e-3);
        }
        assert_eq!(b.rest_foot(0), a.rest_foot(0));
    }

    #[test]
    fn a_legs_foot_from_its_angles() {
        // D-57: `Build::foot_at` is `spider_gait::foot_angles` the other way: at rest the rest
        // foot, and the walk's feet over two cycles back from their angles
        let b = Build::GAIT;
        for leg in 0..LEGS {
            assert!((b.foot_at(leg, [0.0; 3]) - b.rest_foot(leg)).length() < 1e-4);
        }
        let mut g = Gait::new(&b);
        g.command(1.0, 0.3);
        let mut worst = 0.0f32;
        for _ in 0..240 {
            g.advance(DT);
            for leg in 0..LEGS {
                let p = g.foot(&b, leg);
                let q = crate::spider_gait::foot_angles(&b, leg, p);
                worst = worst.max((b.foot_at(leg, q) - p).length());
            }
        }
        assert!(
            worst < 1e-3,
            "a foot {worst} m from where its angles put it"
        );
    }

    #[test]
    fn a_leg_cut_off_comes_away_and_mends() {
        // D-57: the walk's build standing at rest; its first left leg cut at the knee, then at
        // the hip: what came off falls away and it stands on seven; every part then put back
        // where it stood against the body and mended, the leg holds again as it did
        let b = Build::GAIT;
        let mut env = SpiderEnv::with(7, 2, b, Mode::Targets, 0.0);
        let rest = b.rest_pose();
        for _ in 0..30 {
            env.step(&rest);
        }
        let (c, r, _, _) = env.spider.torso_state(&env.world);
        let all: Vec<BodyId> = [env.spider.torso, env.spider.abdomen]
            .into_iter()
            .chain(env.spider.segments.iter().copied())
            .collect();
        let placed: Vec<(Vec3, Quat)> = all
            .iter()
            .map(|&id| {
                let body = env.world.body(id).unwrap();
                let (p, q) = (Vec3::from(body.position()), Quat::from(body.rotation()));
                (r.inverse() * (p - c), r.inverse() * q)
            })
            .collect();
        let tibia = env.spider.sever(&mut env.world, 0, 2);
        assert_eq!(tibia, vec![env.spider.segments[2]]);
        assert!(
            env.spider.sever(&mut env.world, 0, 2).is_empty(),
            "cut twice"
        );
        let rest_of = env.spider.sever(&mut env.world, 0, 0);
        assert_eq!(rest_of, env.spider.segments[0..2].to_vec());
        assert_eq!(env.spider.legs_off(), vec![(0, 0)]);
        assert!((0..3).all(|j| !env.spider.has_joint(j)) && env.spider.has_joint(3));
        assert!(
            env.spider.segments[..3]
                .iter()
                .all(|&s| env.spider.is_off(s))
        );
        for _ in 0..90 {
            env.step(&rest);
        }
        let (c2, r2, _, _) = env.spider.torso_state(&env.world);
        let coxa = Vec3::from(env.world.body(env.spider.segments[0]).unwrap().position());
        let from_hip = (r2.inverse() * (coxa - c2) - b.hip(0)).length();
        eprintln!(
            "SEVER: on seven legs 3 s on, its body {:.2} m up, up {:.3}; the coxa that came off \
             {from_hip:.2} m from its hip",
            c2.y,
            (r2 * Vec3::Y).y
        );
        assert!(
            c2.y > 0.45 && (r2 * Vec3::Y).y > 0.95,
            "it does not stand on seven"
        );
        assert!(from_hip > 0.3, "what came off is still at its hip");
        // put back where each part stood against the body, mended
        for (&id, &(p, q)) in all.iter().zip(&placed) {
            let mut body = env.world.body_mut(id).unwrap();
            body.set_position_and_rotation(
                v3(c2 + r2 * p),
                (r2 * q).into(),
                oxijolt::Activation::Activate,
            )
            .unwrap();
            body.set_linear_velocity(oxijolt::Vec3::ZERO).unwrap();
            body.set_angular_velocity(oxijolt::Vec3::ZERO).unwrap();
        }
        env.spider.mend(&mut env.world).expect("mended");
        assert!(env.spider.legs_off().is_empty() && (0..JOINTS).all(|j| env.spider.has_joint(j)));
        for _ in 0..90 {
            env.step(&rest);
        }
        let (c3, r3, _, _) = env.spider.torso_state(&env.world);
        let foot = r3.inverse() * (env.spider.feet(&env.world)[0] - c3);
        let off = (foot - b.rest_foot(0)).length();
        let bend = env.spider.bend(&env.world);
        eprintln!(
            "MENDED: 3 s on its body {:.2} m up, the first left foot {off:.3} m from its rest \
             place, bent {bend:.1} degrees at most",
            c3.y
        );
        assert!(off < 0.15 && bend < 10.0, "the mended leg does not hold");
    }

    #[test]
    fn a_random_spider_runs() {
        // random decisions for 20 s of episodes: the environment keeps answering
        let mut env = SpiderEnv::new(3, 2);
        let mut rng = 99u64;
        let (mut episodes, mut total) = (0, 0.0);
        for _ in 0..600 {
            let act: Vec<f32> = (0..ACT_LEN).map(|_| unit(&mut rng) * 2.0 - 1.0).collect();
            let s = env.step(&act);
            assert_eq!(s.obs.len(), OBS_LEN);
            assert!(s.reward.is_finite());
            total += s.reward;
            if s.done {
                episodes += 1;
                env.reset(episodes as u64 + 11);
            }
        }
        eprintln!(
            "SPIDER random: 600 decisions, {episodes} episodes ended, mean reward {:.3}",
            total / 600.0
        );
    }
}
