//! Reference motion for the learned body: where the joints want to be, as a person's would,
//! for a policy to balance around. The owner (2026-10-24): standing, walking and stepping
//! need "human-like influence"; "some animation around this is okay", but "fully physical is
//! paramount". So a clip is a pose per moment in the body's own action space, nothing more:
//! the motors are aimed at it (or near it, by a policy's correction), and the body moves
//! only as torque and contact let it. No root is moved, no foot is planted by hand; a clip
//! that the body cannot follow is a body on the floor.
//!
//! The clips here are procedural: a stand (arms hanging, otherwise the bind pose) and a
//! walk, a gait cycle of hip swing, knee flexion in the swing, push-off at the ankle, a
//! counter-swing of the arms and a slight forward lean, with human amplitudes. A recorded
//! clip would slot in behind the same `Clip::pose`.
//!
//! `Tracker` carries a clip through time for one body: the phase, the warm-up from standing
//! (the first `WARMUP` seconds scale the gait in from nothing, so an episode may start at
//! any phase), the policy's last correction, and the combination of the two.

use std::f32::consts::TAU;

use crate::humanoid::{self as h, JointKind};
use crate::learn::{ACT_LEN, OBS_LEN};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Clip {
    #[default]
    Stand,
    Walk,
}

/// How far from the reference a correction may reach, as a share of each joint's range in
/// the action's units.
pub const SHARE: f32 = 0.5;
/// Seconds over which a gait scales in from standing.
pub const WARMUP: f32 = 1.0;
/// What the tracker adds to the observation: the phase as sine and cosine, the gait's
/// amplitude, and the last correction.
pub const EXTRA: usize = 3 + ACT_LEN;
pub const TRACK_OBS_LEN: usize = OBS_LEN + EXTRA;

/// The walk's numbers: cycles a second, hip swing, knee flexion in the swing, push-off and
/// toe clearance at the ankle, arm swing, lean, radians.
const WALK_HZ: f32 = 0.9;
const WALK_SPEED: f32 = 1.0;
const HIP_SWING: f32 = 0.35;
const HIP_BIAS: f32 = 0.1;
const KNEE_SWING: f32 = 1.0;
const KNEE_REST: f32 = 0.08;
const PUSH_OFF: f32 = 0.35;
const TOE_CLEAR: f32 = 0.15;
const ARM_SWING: f32 = 0.35;
const LEAN: f32 = 0.1;
/// Arms hanging: how far down from the T-pose, and the elbow's rest bend.
const ARM_HANG: f32 = 1.4;
const ELBOW_REST: f32 = 0.35;

impl Clip {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Clip::Stand),
            1 => Some(Clip::Walk),
            _ => None,
        }
    }

    /// Gait cycles a second.
    pub fn frequency(self) -> f32 {
        match self {
            Clip::Stand => 0.0,
            Clip::Walk => WALK_HZ,
        }
    }

    /// The forward speed the clip is meant to make, m/s.
    pub fn speed(self) -> f32 {
        match self {
            Clip::Stand => 0.0,
            Clip::Walk => WALK_SPEED,
        }
    }

    /// The pose at `phase` (cycles, any real) with the gait at `amp` of its amplitude, in
    /// the action's units: `ACT_LEN` numbers in [-1, 1], zero the bind pose.
    pub fn pose(self, phase: f32, amp: f32) -> Vec<f32> {
        let amp = match self {
            Clip::Stand => 0.0,
            Clip::Walk => amp.clamp(0.0, 1.0),
        };
        let mut pose = vec![0.0f32; ACT_LEN];
        let mut set = |part: usize, axis: usize, radians: f32| {
            let (at, kind) = slot(part);
            let bounds = match kind {
                JointKind::Hinge { min, max, .. } => (min, max),
                JointKind::Free { bounds } => bounds[axis],
            };
            pose[at + axis] = unspan(radians, bounds);
        };
        // Arms hang; the left's down is a negative turn about the chest's Z, the right's
        // positive (`learn::desired` turns each joint in its parent's frame).
        set(h::UPPER_ARM_L, 2, -ARM_HANG);
        set(h::UPPER_ARM_R, 2, ARM_HANG);
        set(h::FOREARM_L, 0, ELBOW_REST);
        set(h::FOREARM_R, 0, ELBOW_REST);
        if amp <= 0.0 {
            return pose;
        }
        let s = (TAU * phase).sin();
        // Flexion forward is a negative turn about the pelvis's X on both hips; the right
        // leg is half a cycle behind the left.
        let swing = |p: f32| (TAU * p).sin();
        let bump = |p: f32| swing(p).max(0.0).powi(2);
        for (thigh, shin, foot, offset) in [
            (h::THIGH_L, h::SHIN_L, h::FOOT_L, 0.0),
            (h::THIGH_R, h::SHIN_R, h::FOOT_R, 0.5),
        ] {
            let p = phase + offset;
            set(thigh, 0, -amp * (HIP_BIAS + HIP_SWING * swing(p)));
            // The knee bends most mid-swing, a quarter cycle after the hip is furthest back.
            set(shin, 0, -amp * (KNEE_REST + KNEE_SWING * bump(p + 0.25)));
            // Toes down at push-off, up a little through the swing.
            set(
                foot,
                0,
                amp * (PUSH_OFF * bump(p + 0.55) - TOE_CLEAR * bump(p + 0.25)),
            );
        }
        // Each arm swings with the opposite leg: forward is a negative turn about Y on the
        // left and positive on the right, which makes the same number on both.
        set(h::UPPER_ARM_L, 1, amp * ARM_SWING * s);
        set(h::UPPER_ARM_R, 1, amp * ARM_SWING * s);
        // A slight lean into the walk: forward is a positive turn about X for the trunk.
        set(h::ABDOMEN, 0, amp * LEAN);
        pose
    }
}

/// Where `part`'s joint starts in the action, and what kind it is.
pub fn slot(part: usize) -> (usize, JointKind) {
    let mut at = 0;
    for i in 1..h::PART_COUNT {
        let kind = h::joint_kind(i).expect("a jointed part");
        if i == part {
            return (at, kind);
        }
        at += match kind {
            JointKind::Hinge { .. } => 1,
            JointKind::Free { .. } => 3,
        };
    }
    panic!("part {part} has no joint")
}

/// Radians to the action's units on a joint axis with these bounds: the inverse of
/// `learn::desired`'s scaling, clamped to the range.
pub fn unspan(radians: f32, (lo, hi): (f32, f32)) -> f32 {
    let a = if radians >= 0.0 {
        if hi > 0.0 { radians / hi } else { 0.0 }
    } else if lo < 0.0 {
        -(radians / lo)
    } else {
        0.0
    };
    a.clamp(-1.0, 1.0)
}

/// A clip in motion on one body.
#[derive(Clone, Debug)]
pub struct Tracker {
    pub clip: Clip,
    /// Cycles, in [0, 1).
    pub phase: f32,
    /// Seconds since the start, for the warm-up.
    pub time: f32,
    /// The last correction given, in the action's units.
    pub last: Vec<f32>,
}

impl Tracker {
    pub fn new(clip: Clip, phase: f32) -> Self {
        Self {
            clip,
            phase: phase.rem_euclid(1.0),
            time: 0.0,
            last: vec![0.0; ACT_LEN],
        }
    }

    /// The gait's amplitude now: scaled in over `WARMUP`.
    pub fn amp(&self) -> f32 {
        match self.clip {
            Clip::Stand => 0.0,
            Clip::Walk => (self.time / WARMUP).min(1.0),
        }
    }

    /// The reference pose now.
    pub fn reference(&self) -> Vec<f32> {
        self.clip.pose(self.phase, self.amp())
    }

    /// Adds the tracker's numbers to a base observation (`learn::observe`).
    pub fn extend(&self, obs: &mut Vec<f32>) {
        let a = TAU * self.phase;
        obs.push(a.sin());
        obs.push(a.cos());
        obs.push(self.amp());
        obs.extend_from_slice(&self.last);
    }

    /// The targets for the motors: the reference turned by `SHARE` of `delta`, and `delta`
    /// remembered for the next observation.
    pub fn combine(&mut self, delta: &[f32]) -> Vec<f32> {
        self.last.clear();
        self.last
            .extend(delta.iter().take(ACT_LEN).map(|d| d.clamp(-1.0, 1.0)));
        self.last.resize(ACT_LEN, 0.0);
        self.reference()
            .iter()
            .zip(&self.last)
            .map(|(r, d)| (r + SHARE * d).clamp(-1.0, 1.0))
            .collect()
    }

    /// Time passes.
    pub fn advance(&mut self, dt: f32) {
        self.phase = (self.phase + self.clip.frequency() * dt).rem_euclid(1.0);
        self.time += dt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_stay_in_range_and_the_stand_is_still() {
        for clip in [Clip::Stand, Clip::Walk] {
            for k in 0..50 {
                let p = clip.pose(k as f32 / 50.0, 1.0);
                assert_eq!(p.len(), ACT_LEN);
                assert!(p.iter().all(|a| (-1.0..=1.0).contains(a) && a.is_finite()));
            }
        }
        assert_eq!(Clip::Stand.pose(0.3, 1.0), Clip::Stand.pose(0.7, 0.2));
        // The walk at zero amplitude is the stand.
        assert_eq!(Clip::Walk.pose(0.3, 0.0), Clip::Stand.pose(0.0, 0.0));
        // Half a cycle apart, the legs swap: the left thigh at phase p is the right's at p + 0.5.
        let a = Clip::Walk.pose(0.1, 1.0);
        let b = Clip::Walk.pose(0.6, 1.0);
        let (l, _) = slot(h::THIGH_L);
        let (r, _) = slot(h::THIGH_R);
        assert!((a[l] - b[r]).abs() < 1e-5 && (a[r] - b[l]).abs() < 1e-5);
    }

    #[test]
    fn unspan_inverts_the_span() {
        let bounds = (-1.92f32, 0.26f32);
        for x in [-1.5f32, -0.2, 0.0, 0.1, 0.26] {
            let a = unspan(x, bounds);
            let back = if a >= 0.0 {
                a * bounds.1
            } else {
                -a * bounds.0
            };
            assert!((back - x).abs() < 1e-5, "{x} -> {a} -> {back}");
        }
        assert_eq!(unspan(5.0, bounds), 1.0);
        assert_eq!(unspan(-5.0, bounds), -1.0);
    }

    #[test]
    fn the_tracker_walks_the_phase_and_warms_up() {
        let mut t = Tracker::new(Clip::Walk, 0.9);
        assert_eq!(t.amp(), 0.0);
        t.advance(0.5);
        assert!((t.amp() - 0.5).abs() < 1e-6);
        assert!((t.phase - (0.9f32 + 0.45).rem_euclid(1.0)).abs() < 1e-5);
        let out = t.combine(&vec![1.0; ACT_LEN]);
        let r = t.reference();
        for (o, r) in out.iter().zip(&r) {
            assert!((o - (r + SHARE).min(1.0)).abs() < 1e-6);
        }
        let mut obs = vec![0.0; OBS_LEN];
        t.extend(&mut obs);
        assert_eq!(obs.len(), TRACK_OBS_LEN);
    }
}
