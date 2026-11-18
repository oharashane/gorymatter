//! The real player in every seat (D-192; the owner, 2026-11-18: "the third person view of the
//! motorcycle showed the old box shaped driver, we'll need to replace that with the actual player
//! model. / and review for other gaps like that, [we] should always see the real player, and what the
//! player is doing (steering, looking around, holding whatever in their hands, etc) as general
//! rule").
//!
//! - **On a bike** (`astride_body`): the motorbike's and the e-bike's rider is still the three panels
//!   welded on (D-14, D-30: their mass keeps the bike up and a crash throws them off as one), but
//!   nobody sees them now: the player's own body is drawn astride, posed from the bike's frame
//!   (`Astride`): the hips on the saddle, the knees round the tank or down to the pedals, the trunk
//!   leaned to the bars, both hands on the grips turning with them (`arms::bars_of`), leaning as the
//!   bike leans, the feet put down as the bike's own feet come down (`vehicle::feet_down`, D-85).
//!   Thrown, the panels tumble and the body is drawn curled on them, as a body thrown from a car is.
//! - **Looking around** (`look_head`): the head turns where the player looks, everywhere it is
//!   drawn: on foot (up and down), at a wheel or on a bike (the look the page sends against the
//!   vehicle's nose), riding (the look against the car's nose); past the neck's reach the chest
//!   turns with it.

use super::*;
use lab::motion::{slot, unspan};

/// The neck's own most turn (rad, the head's joint bound about its up axis), and its most nod up
/// or down (its bound about its side axis): the look past the turn goes to the chest, within
/// `CHEST_TURN`.
const NECK_TURN: f32 = 0.8;
const NECK_NOD: f32 = 0.6;
const CHEST_TURN: f32 = 0.35;

/// A joint axis of `pose` set to `radians`, within its bounds.
fn set(pose: &mut [f32], part: usize, axis: usize, radians: f32) {
    let (at, kind) = slot(part);
    let bounds = match kind {
        h::JointKind::Hinge { min, max, .. } => (min, max),
        h::JointKind::Free { bounds } => bounds[axis],
    };
    if let Some(v) = pose.get_mut(at + axis) {
        *v = unspan(radians.clamp(bounds.0, bounds.1), bounds);
    }
}

/// A posed body's head turned to a look `yaw` to the left of the way `base` faces (the body's
/// facing on foot, the vehicle's turn seated) and `pitch` up (rad), from where it looked as posed:
/// the neck turns first and the chest takes what is past it (the chest, the head and the arms
/// turned about the waist), the head nods within its reach. Each about its joint (the middle
/// between the two parts' centres).
pub(crate) fn look_head(posed: &mut [(Vec3, Quat)], base: Quat, yaw: f32, pitch: f32) {
    if posed.len() <= h::FOREARM_R || !yaw.is_finite() || !pitch.is_finite() {
        return;
    }
    let yaw = (yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let neck = yaw.clamp(-NECK_TURN, NECK_TURN);
    let chest = (yaw - neck).clamp(-CHEST_TURN, CHEST_TURN);
    if chest != 0.0 {
        let q = Quat::from_axis_angle(base * Vec3::Y, chest);
        let pivot = (posed[h::ABDOMEN].0 + posed[h::CHEST].0) / 2.0;
        for part in [
            h::CHEST,
            h::HEAD,
            h::UPPER_ARM_L,
            h::FOREARM_L,
            h::UPPER_ARM_R,
            h::FOREARM_R,
        ] {
            let (c, r) = posed[part];
            posed[part] = (pivot + q * (c - pivot), q * r);
        }
    }
    let (c, r) = posed[h::HEAD];
    let was = r * Vec3::Z;
    let d = base.inverse() * was;
    let (y0, p0) = (d.x.atan2(d.z), d.y.clamp(-1.0, 1.0).asin());
    let (y1, p1) = (
        y0 + neck,
        (p0 + pitch.clamp(-NECK_NOD, NECK_NOD)).clamp(-1.4, 1.4),
    );
    let to = base * Vec3::new(y1.sin() * p1.cos(), p1.sin(), y1.cos() * p1.cos());
    let q = Quat::from_rotation_arc(was.normalize(), to.normalize());
    let pivot = (posed[h::CHEST].0 + c) / 2.0;
    posed[h::HEAD] = (pivot + q * (c - pivot), q * r);
}

/// How a bike's rider sits on it (in the bike's frame: x its left, y up, z its nose): where the hips
/// are, how far the thighs swing forward and spread round the tank, how far the knees bend, and how
/// far the trunk leans to the bars (rad); and the legs with the feet down at a stop. `hips` is the
/// pelvis's middle; `down_hips` moves it with the feet down (off the e-bike's high saddle, standing
/// over its low frame).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Astride {
    pub hips: Vec3,
    pub thigh: f32,
    pub spread: f32,
    pub knee: f32,
    pub lean: f32,
    pub down_thigh: f32,
    pub down_spread: f32,
    pub down_knee: f32,
    pub down_hips: Vec3,
}

/// The bikes' riders (`vehicles/motorbike.toml`, `vehicles/ebike.toml`): the hips 12 cm over the
/// saddle's top (as a seat's are, `seats::seated_body`), behind the motorbike's tank, the feet back on
/// its pegs and the trunk leaned to its low bars; the e-bike's rider upright on its high saddle, the
/// feet down to its pedals, and at a stop forward off it, standing over its step-through frame.
pub(crate) fn astride(model: &str) -> Option<Astride> {
    Some(match model {
        "motorbike" => Astride {
            hips: Vec3::new(0.0, 0.40, -0.18),
            thigh: -1.15,
            spread: 0.22,
            knee: -1.9,
            lean: 0.7,
            down_thigh: -0.45,
            down_spread: 0.35,
            down_knee: -0.35,
            down_hips: Vec3::ZERO,
        },
        "ebike" => Astride {
            hips: Vec3::new(0.0, 0.67, -0.28),
            thigh: -1.05,
            spread: 0.06,
            knee: -1.25,
            lean: 0.3,
            down_thigh: -0.15,
            down_spread: 0.25,
            down_knee: -0.1,
            down_hips: Vec3::new(0.0, -0.17, 0.14),
        },
        _ => return None,
    })
}

/// Pedalling (D-192): how far a thigh swings either way of its sitting (rad), how much more a knee
/// bends at the top of the stroke than at the bottom, and the crank's turns a second for a metre a
/// second along (a city bike's gearing: about 75 turns a minute at 20 km/h), at most `PEDAL_MOST`.
pub(crate) const PEDAL_THIGH: f32 = 0.28;
pub(crate) const PEDAL_KNEE: f32 = 0.55;
pub(crate) const PEDAL_RATE: f32 = 0.22;
pub(crate) const PEDAL_MOST: f32 = 1.6;
/// The feet come up and go down over about this long (s): eased toward the bike's own feet
/// (`vehicle::feet_down`) at this time constant.
pub(crate) const FEET_EASE: f32 = 0.15;

/// A body astride a `model` bike posed `bike` (its chassis's centre and turn): its parts' poses,
/// the feet down by `feet` (0 up on the pegs or pedals, 1 down at a stop), pedalling at the crank's
/// `pedal` phase (rad) if it pedals, the head turned to `look`
/// (yaw left and pitch up against the bike's nose). The arms reach the bars after (`arms`).
pub(crate) fn astride_body(
    spec: &h::Spec,
    stand: &[f32],
    bike: (Vec3, Quat),
    model: &str,
    feet: f32,
    pedal: Option<f32>,
    look: (f32, f32),
) -> Option<Vec<(Vec3, Quat)>> {
    let a = astride(model)?;
    let (c, r) = bike;
    let f = feet.clamp(0.0, 1.0);
    let mix = |up: f32, down: f32| up + (down - up) * f;
    let mut pose = seated(stand);
    for (thigh, shin, out, half) in [
        (h::THIGH_L, h::SHIN_L, 1.0f32, 0.0f32),
        (h::THIGH_R, h::SHIN_R, -1.0, std::f32::consts::PI),
    ] {
        // (pedalling: each foot round the crank, half a turn from the other, the knee most bent at
        // the top of the stroke; none with the feet down)
        let (lift, bend) = match pedal {
            Some(phase) => {
                let p = phase + half;
                let k = 1.0 - f;
                (
                    PEDAL_THIGH * p.sin() * k,
                    PEDAL_KNEE * (0.5 + 0.5 * p.sin()) * k,
                )
            }
            None => (0.0, 0.0),
        };
        set(&mut pose, thigh, 0, mix(a.thigh, a.down_thigh) - lift);
        set(&mut pose, thigh, 2, out * mix(a.spread, a.down_spread));
        set(&mut pose, shin, 0, mix(a.knee, a.down_knee) - bend);
    }
    // (the lean to the bars from the waist, the abdomen most)
    set(&mut pose, h::ABDOMEN, 0, a.lean * 0.6);
    set(&mut pose, h::CHEST, 0, a.lean * 0.4);
    // (`hips` is where the pelvis's middle goes: the root under it by the body's own place of it)
    let root = c + r * (a.hips + a.down_hips * f) - r * spec.parts[h::PELVIS].centre;
    let mut posed = puppet_pose(spec, root, r, &pose, false);
    look_head(&mut posed, r, look.0, look.1);
    Some(posed)
}

/// A look's yaw against the nose of a vehicle turned `car`: the way `yaw` (the game's, 0 down -z,
/// left positive) faces, measured in the vehicle's frame (left positive).
pub(crate) fn yaw_in(car: Quat, yaw: f32) -> f32 {
    let d = car.inverse() * Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    d.x.atan2(d.z)
}
