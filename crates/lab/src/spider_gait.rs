//! gmgof's spider walk as a target for real legs. The owner, 2026-11-02, on spider3's learned
//! scramble: "it lacks the beautiful walk of the old gmgof spider ... maybe by
//! tightening/restricting what the spider legs are capable of doing, so that they have to stay
//! up right and only walk in that specific motion?"
//!
//! gmgof drew its spider (`push_spider` in its client, the hunter's rig in
//! `defs/bodies/spider.json`): an alternating tetrapod (the first and third legs of one side
//! with the second and fourth of the other, the rest half a cycle behind), each leg a fixed
//! shape with its knee riding high, turned about the vertical through its hip by
//! `sin(w) × 0.22 × 1.45 × √effort` and lifted by
//! `max(cos w, 0) × 0.13 × 1.45 × (0.4 + 0.6 √effort)`, the legs fanned from 0.85 rad ahead of
//! straight out to 0.72 rad more behind each rank, the stride clock running at
//! `0.9 + 2.1 × effort`, the body level at a constant height. Nothing carried it: the drawing
//! moved with the capsule.
//!
//! Here the same walk is what each leg's three motors aim for, with one change the physics
//! asks for. A fixed-shape leg turned about its hip moves its foot on an arc, and on the front
//! and back legs that arc runs mostly sideways: no one body motion fits four such feet, and on
//! stiff real legs the arc went 0.23 m/s asked 1.5 and 0.74 asked 3 (D-48). So each foot
//! strokes in a straight line the way the body goes, as far as gmgof's swing took a foot on
//! average (`stroke`), its hip still turning about the vertical to follow it and its reach
//! taking up the rest; it rises straight up by gmgof's lift on the way forward; the knee stays
//! above the line from hip to foot. The stance is the build's rest shape, on the fan. The legs
//! are the physics (D-03): the motors are springs, the feet push on the floor, and whether the
//! body goes where the drawing went is measured, never assumed.
//!
//! Turning is gmgof's yaw-follows-velocity made physical the simplest way that pushes: the
//! strokes turn about the feet's middle as well as running fore and aft (`turn`), so the feet
//! on the floor sweep the body round (`steer` says how much).

use glam::Vec3;
use std::f32::consts::{PI, TAU};

use crate::spider::{Build, JOINTS, LEGS, TOP_SPEED};

/// gmgof's walk at full effort: each leg's swing either way about its fan (rad), and how far
/// its foot rises (m: the knee's lift of 0.13 × 1.45 m, the foot rising 1.1 times the knee in
/// that drawing's leg).
pub const SWING: f32 = 0.22 * 1.45;
pub const RISE: f32 = 0.13 * 1.45 * 1.1;
/// A slow walk still picks its feet up: the rise never falls below this share of its full.
const RISE_FLOOR: f32 = 0.4;
/// gmgof's stride clock, `0.9 + 2.1 × effort`; its rate per unit is set by the stroke
/// (`Gait::rate`) so that the clock times the stroke comes to the speed asked.
const CADENCE: [f32; 2] = [0.9, 2.1];
/// The fan: each rank's way out at the middle of its stroke, rad from straight out, forward
/// positive (gmgof's `sweep_front` 0.85, less `sweep_step` 0.72 a rank).
pub const FAN: [f32; 4] = [0.85, 0.85 - 0.72, 0.85 - 2.0 * 0.72, 0.85 - 3.0 * 0.72];
/// How long the walk takes to come in when told to move, or to go when told to stand (s).
const EASE: f32 = 0.4;
/// The heading error (rad) at which it turns with all it has.
const TURN_FULL: f32 = 0.8;
/// Legs pulled in (D-182; the owner, 2026-11-14: "get stuck too easily — must squeeze
/// through/by (pull legs in)"): a full tuck draws each foot in toward its hip by this share of
/// its reach out along the ground, the knee folding higher over it, within the build's hinges
/// (`tuck_fits`); a tuck comes in or goes over `TUCK_EASE` s, never at once.
pub const TUCK_MOST: f32 = 0.45;
const TUCK_EASE: f32 = 0.6;

/// How far a foot strokes either way at full throw (m): gmgof's swing times each rank's reach
/// times how square its fan holds it to the way ahead, averaged over the four ranks (the
/// distance gmgof's feet went fore and aft, on average).
pub fn stroke(build: &Build) -> f32 {
    let (l1, l2) = (build.femur.0, build.tibia.0);
    let (up, down) = (build.femur_up.to_radians(), build.tibia_down.to_radians());
    let reach = build.coxa.0 + l1 * up.cos() + l2 * down.cos();
    let square = FAN.iter().map(|a| a.cos()).sum::<f32>() / FAN.len() as f32;
    SWING * reach * square
}

/// The middle of the feet at rest (body frame), what a turn strokes them about, and their mean
/// distance from it.
fn feet_middle(build: &Build) -> (Vec3, f32) {
    let feet: Vec<Vec3> = (0..LEGS).map(|k| build.rest_foot(k)).collect();
    let mid = feet.iter().copied().sum::<Vec3>() / LEGS as f32;
    let mid = mid.with_y(0.0);
    let r = feet
        .iter()
        .map(|f| (*f - mid).with_y(0.0).length())
        .sum::<f32>()
        / LEGS as f32;
    (mid, r)
}

/// The walk in progress: where the stride clock is, what it was told, and how much of it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Gait {
    /// The stride clock, in cycles [0, 1).
    pub phase: f32,
    /// Forward effort, 0 to 1 (a share of `TOP_SPEED`), and the turn, -1 to 1 (positive turns
    /// the body about +y: its front toward its +x side).
    pub fwd: f32,
    pub turn: f32,
    /// How much of the walk shows against the stand, 0 to 1: it eases in when told to move
    /// and out when told to stand (`EASE`).
    pub amp: f32,
    /// Stride cycles a second per unit of the clock (`CADENCE`).
    pub rate: f32,
    /// A foot's stroke either way at full throw (m), the feet's middle and their mean distance
    /// from it.
    pub stroke: f32,
    middle: Vec3,
    spread: f32,
    /// How far its legs are pulled in now and how far it is told to pull them (0 to 1, a share
    /// of `TUCK_MOST`), and how hard it is told to back away (0 to 1, a share of `TOP_SPEED`):
    /// both 0 for the walk as it was (D-182).
    pub tuck: f32,
    pub tuck_want: f32,
    pub back: f32,
}

impl Gait {
    pub fn new(build: &Build) -> Self {
        let stroke = stroke(build);
        let (middle, spread) = feet_middle(build);
        Self {
            phase: 0.0,
            fwd: 0.0,
            turn: 0.0,
            amp: 0.0,
            // a stance foot sweeps back 4 × stroke a cycle at full throw: at full effort that
            // is `TOP_SPEED`
            rate: TOP_SPEED / (4.0 * stroke * (CADENCE[0] + CADENCE[1])),
            stroke,
            middle,
            spread,
            tuck: 0.0,
            tuck_want: 0.0,
            back: 0.0,
        }
    }

    /// Told to pull its legs in this far (0 to 1) and to back away this hard (0 to 1, a share
    /// of its top speed): the tuck eases there (`advance`), backing away is a stroke the other
    /// way (D-182).
    pub fn squeeze(&mut self, tuck: f32, back: f32) {
        self.tuck_want = if tuck.is_finite() {
            tuck.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.back = if back.is_finite() {
            back.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// Told what to do: forward effort and turn (`steer`).
    pub fn command(&mut self, fwd: f32, turn: f32) {
        self.fwd = if fwd.is_finite() {
            fwd.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.turn = if turn.is_finite() {
            turn.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    /// How hard it is working: the clock's effort.
    pub fn effort(&self) -> f32 {
        self.fwd.max(self.turn.abs()).max(self.back).min(1.0)
    }

    /// The stride clock's speed now, cycles a second.
    pub fn cadence(&self) -> f32 {
        self.rate * (CADENCE[0] + CADENCE[1] * self.effort())
    }

    /// Time passes: the clock runs and the walk eases toward moving or standing.
    pub fn advance(&mut self, dt: f32) {
        let want = if self.effort() > 0.01 { 1.0 } else { 0.0 };
        let step = dt / EASE;
        self.amp += (want - self.amp).clamp(-step, step);
        let step = dt / TUCK_EASE;
        self.tuck += (self.tuck_want - self.tuck).clamp(-step, step);
        self.phase = (self.phase + self.cadence() * dt).rem_euclid(1.0);
    }

    /// Whether leg `leg` is on its stroke along the ground now (not lifting to step): what a
    /// climbing spider sticks (D-182).
    pub fn planted(&self, leg: usize) -> bool {
        self.amp < 0.05 || self.step_phase(leg).cos() <= 0.0
    }

    /// Every hinge's target now (radians from the build's rest) with the body leaned toward
    /// another way up (D-182, climbing), about `axis` (the body's own frame): every foot but the
    /// front pair's placed as if the body were turned back by `push` (feet planted ahead push its
    /// front up toward the way it leans), and the front pair's turned by `reach` times
    /// `cos(w - π/3)` of its step's phase `w` (0 at the top of its step): forward, up a wall ahead,
    /// as it comes down (0.87 of it), and back by the end of its stroke, smoothly through the
    /// cycle. Standing (the walk eased out) every foot pushes. A foot stepping and landing reaches
    /// up to `press` m further below the body than it would stand (none by mid-stroke), so it
    /// comes down onto what it climbs on; every foot `rise` m further, the body standing taller.
    pub fn angles_leaned(
        &self,
        build: &Build,
        axis: Vec3,
        push: f32,
        reach: f32,
        press: f32,
        rise: f32,
    ) -> [f32; JOINTS] {
        let mut q = [0.0; JOINTS];
        for leg in 0..LEGS {
            let w = self.step_phase(leg);
            // (only the front pair reach forward with it, by `reach`, as they step; every other
            // foot pushes by `push`)
            let a = if leg % 4 == 0 {
                reach * (self.amp * (w - PI / 3.0).cos() - (1.0 - self.amp))
            } else {
                -push
            };
            let turn = if axis.length_squared() > 0.5 && a.is_finite() {
                glam::Quat::from_axis_angle(axis, a)
            } else {
                glam::Quat::IDENTITY
            };
            // (feeling for the surface as it comes down and lands, not while it holds the body)
            let feel = ((w.cos() + 0.3) / 0.6).clamp(0.0, 1.0) * self.amp;
            let p = turn * (self.foot(build, leg) - Vec3::Y * (press * feel + rise));
            q[leg * 3..leg * 3 + 3].copy_from_slice(&foot_angles(build, leg, p));
        }
        q
    }

    /// Leg `leg`'s step's phase now, radians: 0 at the top of its step, `π/2` as it comes down,
    /// `3π/2` as it lifts.
    pub fn step_phase(&self, leg: usize) -> f32 {
        let side = side_of(leg);
        let rank = leg % 4;
        let off = if (rank + usize::from(side < 0.0)) % 2 == 0 {
            0.0
        } else {
            PI
        };
        TAU * self.phase + off
    }

    /// Leg `k`'s foot now, in the body's frame (`Build::rest_foot` moved by its stroke and
    /// rise). Leg `k`: side `+1` for 0..4, `-1` for 4..8, rank `k % 4` from the front.
    pub fn foot(&self, build: &Build, leg: usize) -> Vec3 {
        let side = side_of(leg);
        let rank = leg % 4;
        // the tetrapod: L1 R2 L3 R4 together, the others half a cycle on
        let off = if (rank + usize::from(side < 0.0)) % 2 == 0 {
            0.0
        } else {
            PI
        };
        let w = TAU * self.phase + off;
        // gmgof's throw (the root of the effort) fore and aft, and the turn; together never
        // more than a full stroke
        let (mut ahead, mut round) = (self.fwd.sqrt() - self.back.sqrt(), self.turn);
        let sum = ahead.abs() + round.abs();
        if sum > 1.0 {
            ahead /= sum;
            round /= sum;
        }
        let rest = self.stance(build, leg);
        let about = Vec3::Y.cross((rest - self.middle).with_y(0.0));
        let way = Vec3::Z * (self.stroke * ahead) + about * (self.stroke / self.spread * round);
        let stroke = way * (w.sin() * self.amp);
        let rise = w.cos().max(0.0)
            * RISE
            * (RISE_FLOOR + (1.0 - RISE_FLOOR) * self.effort().sqrt())
            * self.amp;
        rest + stroke + Vec3::Y * rise
    }

    /// Leg `leg`'s foot standing, its legs pulled in as far as they are now (`tuck`): the
    /// build's rest drawn toward its hip along the ground.
    pub fn stance(&self, build: &Build, leg: usize) -> Vec3 {
        let rest = build.rest_foot(leg);
        if self.tuck <= 0.0 {
            return rest;
        }
        let out = (rest - build.hip(leg)).with_y(0.0);
        rest - out * (TUCK_MOST * self.tuck)
    }

    /// Every hinge's target now, radians from the build's rest (`foot_angles`).
    pub fn angles(&self, build: &Build) -> [f32; JOINTS] {
        let mut q = [0.0; JOINTS];
        for leg in 0..LEGS {
            let p = self.foot(build, leg);
            q[leg * 3..leg * 3 + 3].copy_from_slice(&foot_angles(build, leg, p));
        }
        q
    }

    /// Every hinge's target now in the action's units (`Build::share_of`), what a policy's
    /// correction is added to.
    pub fn pose(&self, build: &Build) -> [f32; JOINTS] {
        let q = self.angles(build);
        std::array::from_fn(|j| build.share_of(j % 3, q[j]))
    }

    /// The numbers a tracking policy reads besides its body's: the clock as sine and cosine,
    /// how much of the walk shows, the forward effort and the turn.
    pub fn extend(&self, obs: &mut Vec<f32>) {
        let a = TAU * self.phase;
        obs.extend([a.sin(), a.cos(), self.amp, self.fwd, self.turn]);
    }
}

/// How many numbers `Gait::extend` adds.
pub const GAIT_OBS: usize = 5;

/// Leg `k`'s side: `+1` for the first four (their hips at +x), `-1` for the rest.
pub fn side_of(leg: usize) -> f32 {
    if leg < 4 { 1.0 } else { -1.0 }
}

/// One leg's three hinge angles (rad from the build's rest) to put its foot at `foot` (body
/// frame): the hip turned about the vertical to face it, then the femur and tibia solved as
/// two links in the leg's upright plane, the knee above the line from hip to foot. Jolt's
/// hinges turn by the right hand about their axes: the hip's (up) swings the leg back on the
/// +x side and forward on the other; the lift's and knee's (up × out) lower the femur and fold
/// the tibia down.
pub fn foot_angles(build: &Build, leg: usize, foot: Vec3) -> [f32; 3] {
    let side = side_of(leg);
    let splay = build.splay[leg % 4].to_radians();
    let h = foot - build.hip(leg);
    let ang = h.z.atan2(side * h.x);
    let yaw = -side * wrap(ang - splay);
    let (l1, l2) = (build.femur.0, build.tibia.0);
    let (e0, d0) = (build.femur_up.to_radians(), build.tibia_down.to_radians());
    // the foot from the femur's root, in the leg's plane: out, and up
    let x = h.with_y(0.0).length() - build.coxa.0;
    let y = h.y;
    let dist = x.hypot(y).clamp((l1 - l2).abs() + 1e-3, l1 + l2 - 1e-3);
    let cos_a = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-1.0, 1.0);
    let femur = y.atan2(x) + cos_a.acos();
    let (kx, ky) = (l1 * femur.cos(), l1 * femur.sin());
    let tibia = (y - ky).atan2(x - kx);
    let lift = -(femur - e0);
    let knee = -((tibia - femur) - (-d0 - e0));
    [yaw, lift, knee]
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// What the walk is told, from the way the body faces, the way it is told and how fast (a
/// share of `TOP_SPEED`): forward effort and turn. It turns toward the way (at full turn from
/// `TURN_FULL` off), and goes forward as far as it faces it (nothing past a right angle).
pub fn steer(facing: Vec3, dir: Vec3, speed: f32) -> (f32, f32) {
    let speed = if speed.is_finite() {
        speed.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if speed < 0.01 {
        return (0.0, 0.0);
    }
    let f = facing.with_y(0.0).normalize_or(Vec3::Z);
    let d = dir.with_y(0.0).normalize_or(f);
    let err = (f.z * d.x - f.x * d.z).atan2(f.dot(d));
    let turn = (err / TURN_FULL).clamp(-1.0, 1.0);
    let fwd = speed * err.cos().max(0.0).powi(2);
    (fwd, turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_foot_solves_to_rest_and_a_rise_lifts_the_knee() {
        for build in [Build::SPIDER3, Build::GAIT] {
            for leg in 0..LEGS {
                let rest = build.rest_foot(leg);
                let q = foot_angles(&build, leg, rest);
                assert!(q.iter().all(|a| a.abs() < 1e-4), "{q:?}");
                // a foot raised: the femur rises (the lift's angle goes negative)
                let q = foot_angles(&build, leg, rest + Vec3::Y * 0.15);
                assert!(q[1] < -0.02, "{q:?}");
                // moved ahead: the +x side's hip turns negative, the other's positive
                let q = foot_angles(&build, leg, rest + Vec3::Z * 0.2);
                assert!(q[0] * side_of(leg) < -0.01, "{q:?}");
            }
        }
    }

    #[test]
    fn the_tetrapod_alternates_and_the_stand_is_rest() {
        let b = Build::GAIT;
        let mut g = Gait::new(&b);
        assert!(
            g.pose(&b)
                .iter()
                .zip(b.rest_pose())
                .all(|(a, r)| (a - r).abs() < 1e-5)
        );
        g.command(1.0, 0.0);
        for _ in 0..60 {
            g.advance(1.0 / 60.0);
        }
        assert!((g.amp - 1.0).abs() < 1e-6);
        // L1 (leg 0) and R2 (leg 5) together; L2 (leg 1) and R1 (leg 4) half a cycle on
        g.phase = 0.0;
        let rise = |g: &Gait, k| g.foot(&b, k).y - b.rest_foot(k).y;
        for k in [0, 2, 5, 7] {
            assert!(rise(&g, k) > 0.1);
        }
        for k in [1, 3, 4, 6] {
            assert!(rise(&g, k).abs() < 1e-6);
        }
        // the feet on the floor (the first tetrapod, at this phase) all stroke the same way,
        // straight back
        g.phase = 0.4;
        let a: Vec<Vec3> = (0..LEGS).map(|k| g.foot(&b, k)).collect();
        g.phase = 0.41;
        for k in [0, 2, 5, 7] {
            let d = g.foot(&b, k) - a[k];
            assert!(d.z < 0.0 && d.x.abs() < 1e-5 && d.y.abs() < 1e-6, "{d:?}");
        }
    }

    #[test]
    fn steering_turns_toward_the_way() {
        // facing +z, told +x: a turn about +y, positive, and nothing forward at a right angle
        let (fwd, turn) = steer(Vec3::Z, Vec3::X, 1.0);
        assert!(turn > 0.99 && fwd < 1e-6);
        let (fwd, turn) = steer(Vec3::Z, Vec3::Z, 0.5);
        assert!((fwd - 0.5).abs() < 1e-6 && turn.abs() < 1e-6);
        assert_eq!(steer(Vec3::Z, Vec3::X, 0.0), (0.0, 0.0));
    }

    /// D-182: pulled in, the walk stays within the town's build's hinges (`Build::fold`) at every
    /// phase, effort and turn, and its feet stand narrower; backing away strokes the feet the other
    /// way.
    #[test]
    fn a_tuck_stays_within_the_hinges_and_narrows_the_stance() {
        // (the town's build: its hinges turn as far as a squeeze needs, `Build::fold`)
        let b = Build::GAIT.squeezing();
        let wide = |g: &Gait| {
            (0..LEGS)
                .map(|k| g.foot(&b, k).x.abs())
                .fold(0.0f32, f32::max)
        };
        let mut g = Gait::new(&b);
        let w0 = wide(&g);
        for tuck in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            g.tuck = tuck;
            let mut most = [-99.0f32; 3];
            let mut span = [(99.0f32, -99.0f32); 3];
            let mut widest = 0.0f32;
            for (fwd, turn) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.3, 0.6), (0.0, -1.0)] {
                g.command(fwd, turn);
                g.amp = 1.0;
                for k in 0..40 {
                    g.phase = k as f32 / 40.0;
                    let q = g.angles(&b);
                    for (j, a) in q.iter().enumerate() {
                        let (lo, hi) = b.fold[j % 3];
                        let deg = a.to_degrees();
                        let over = (deg - hi).max(lo - deg);
                        most[j % 3] = most[j % 3].max(over);
                        span[j % 3] = (span[j % 3].0.min(deg), span[j % 3].1.max(deg));
                    }
                    widest = widest.max(wide(&g));
                }
            }
            println!(
                "tuck {tuck}: degrees past the hinges' limits at most {most:?} (span {span:?}); the \
                 feet out to {widest:.2} m (standing at rest {w0:.2})"
            );
            if std::env::var("TUCK_ALL").is_err() {
                assert!(most.iter().all(|m| *m <= 0.0), "{most:?}");
            }
        }
        g.tuck = 1.0;
        g.command(0.0, 0.0);
        g.amp = 1.0;
        g.phase = 0.0;
        assert!(wide(&g) < w0 * 0.8, "{} {}", wide(&g), w0);
        // backing: the feet on the floor stroke forward (the body goes back)
        g.tuck = 0.0;
        g.command(0.0, 0.0);
        g.squeeze(0.0, 1.0);
        g.phase = 0.4;
        let a: Vec<Vec3> = (0..LEGS).map(|k| g.foot(&b, k)).collect();
        g.phase = 0.41;
        for k in [0, 2, 5, 7] {
            assert!(g.foot(&b, k).z > a[k].z, "{k}");
        }
    }
}
