//! A spider gets from the floor onto a wall, and from a wall onto a ceiling (D-187; the owner,
//! 2026-11-15: "i can imagine spider going from floor to wall would be tricky, i guess learning could
//! work, or scripted programming").
//!
//! D-182's climbing walk holds the spider on a wall it is already on; walking at a wall's foot with
//! its feet stuck it reared up once and fell back. This is a scripted physical controller in its
//! place, on the poise (`poise`: its feet held where they stick, its body moved by its legs' motors
//! alone, nothing put anywhere):
//!
//! - **Front feet up**: at the wall's foot (its middle within `FOOT_FROM` m of the face) its front
//!   pair are swung up onto the face `PLANT_UP` m over what it stands on, `PLANT_WIDE` m to either
//!   side, and stick there.
//! - **Pitch up**: its body's aim turns up toward the face, about its own across, to `MID_PITCH` and
//!   then to lying on the face (its back the face's way out, its front the way up), and rises to
//!   `ON_HIGH` m up the face (its abdomen clear of what it stood on), `PITCH_SPEED` m/s; its legs'
//!   torques do it against its weight, its front feet holding on and its back feet pushing.
//! - **Back feet follow**: as it goes every other foot farther than `FOLLOW_FAR` m from where it
//!   would stand under its aim (its rest foot there, brought onto what is under it along its own
//!   down: the floor at first, the face once it lies on it) is stepped there, one at a time.
//! - **On**: lying on the face, `ON_FEET` feet or more stuck to it: its climbing walk takes over
//!   (D-182). Not on within `WALL_MOST` s, it lets go and tries again from the floor.
//!
//! A wall to a ceiling is the same with the face it climbs as its floor and the ceiling as its wall.

use super::*;
use lab::spider as sp;

/// At the face: within this of it (m, its middle) it begins (its front feet then reach the face at
/// `PLANT_UP`: a leg reaches 1.8 to 2.4 m out 0.2 m over its hip).
pub(crate) const FOOT_FROM: f32 = 2.1;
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
const WALL_MOST: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    Plant,
    Mid,
    Lie,
}

/// Getting onto a face: the face (a point of it and its way out), the way up it wants on the face,
/// what it stands on now (its way out), the phase and since when, when it began.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mount {
    pub(crate) face: Vec3,
    pub(crate) n: Vec3,
    pub(crate) below: Vec3,
    pub(crate) floor: f32,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) began: u64,
}

impl Game {
    /// The face ahead of spider `i` (within `reach` m along its front, steeper than 0.7 against what
    /// it stands on): a point of it and its way out.
    pub(crate) fn face_ahead(&self, i: usize, reach: f32) -> Option<(Vec3, Vec3)> {
        let s = &self.spiders[i];
        let (pos, rot, _, _) = s.spider.torso_state(&self.world);
        let mine: Vec<BodyId> = s
            .spider
            .segments
            .iter()
            .copied()
            .chain([s.spider.torso, s.spider.abdomen])
            .collect();
        let below = if s.climb.stuck > 0 {
            s.climb.below
        } else {
            rot * Vec3::Y
        };
        let fwd = rot * Vec3::Z;
        let ray = oxijolt::RayCast::new(v3(pos), (fwd * reach).into());
        let h = self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
            .ok()
            .flatten()?;
        let n = Vec3::from(h.normal).normalize_or_zero();
        (n.dot(below) < 0.7 && n.dot(fwd) < -0.3).then_some((pos + fwd * reach * h.fraction, n))
    }

    /// Spider `i` begins to get onto the face at `face` (its way out `n`) from what it stands on: poised,
    /// its front pair swung up onto the face.
    pub(crate) fn mount_begin(&mut self, i: usize, face: Vec3, n: Vec3) {
        let (pos, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
        let below = if self.spiders[i].climb.stuck > 0 {
            self.spiders[i].climb.below
        } else {
            rot * Vec3::Y
        };
        // (how high over what it stands on: its middle's height above it, less its standing height)
        let floor = pos.dot(below) - self.spiders[i].spider.build.rest_height;
        self.poise_begin(i);
        let tick = self.tick;
        self.spiders[i].mount = Some(Mount {
            face,
            n,
            below,
            floor,
            phase: Phase::Plant,
            since: tick,
            began: tick,
        });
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
            self.poise_step(i, leg, None, at, PLANT_LIFT, PLANT_TIME);
        }
        if let Some(p) = self.spiders[i].poise.as_mut() {
            p.goal = (pos, rot);
        }
    }

    /// One tick of spider `i` getting onto a face (D-187): its phase's aim, its feet following, and
    /// whether it is on (then its climbing walk takes over) or has given up.
    pub(crate) fn mount_tick(&mut self, i: usize) {
        let Some(m) = self.spiders[i].mount else {
            return;
        };
        let tick = self.tick;
        let (pos, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
        // the pose lying on the face: its back the face's way out, its front the way up it
        let up_face = (m.below - m.n * m.below.dot(m.n)).normalize_or(Vec3::Y);
        let lie_rot = Quat::from_mat3(&glam::Mat3::from_cols(m.n.cross(up_face), m.n, up_face));
        let foot_of_face = m.face - m.below * (m.face.dot(m.below) - m.floor);
        let lie_at = foot_of_face + m.below * ON_HIGH + m.n * ON_OUT;
        let stuck_on_face = self.spiders[i]
            .climb
            .feet
            .iter()
            .flatten()
            .filter(|f| f.1.dot(m.n) > 0.8)
            .count() as u32;
        let (phase, since) = (m.phase, m.since);
        let elapsed = (tick - since) as f32 * DT;
        let mut next = None;
        match phase {
            Phase::Plant => {
                let planted = self.spiders[i].poise.as_ref().is_some_and(|p| p.planted());
                if planted && elapsed > PLANT_TIME {
                    next = Some(Phase::Mid);
                    // (half way: standing square to the face turned up `MID_PITCH`, part way there)
                    let f = (-m.n - m.below * (-m.n).dot(m.below)).normalize_or(rot * Vec3::Z);
                    let stand =
                        Quat::from_mat3(&glam::Mat3::from_cols(m.below.cross(f), m.below, f));
                    let mid = stand.slerp(lie_rot, MID_PITCH / std::f32::consts::FRAC_PI_2);
                    let mid_at = pos.lerp(lie_at, 0.45);
                    let keep = [false; sp::LEGS];
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.goal = (mid_at, mid);
                        p.speed = PITCH_SPEED;
                        p.turn = PITCH_TURN;
                        p.restep = Some(crate::poise::Restep {
                            far: FOLLOW_FAR,
                            out: FOLLOW_OUT,
                            keep,
                        });
                        p.down = Some(-(mid * Vec3::Y));
                    }
                }
            }
            Phase::Mid => {
                let reached = self.spiders[i].poise.as_ref().is_some_and(|p| {
                    (p.at - p.goal.0).length() < 0.05 && p.rot.angle_between(p.goal.1) < 0.1
                });
                if (reached && elapsed > 1.0) || elapsed > MID_MOST {
                    next = Some(Phase::Lie);
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.goal = (lie_at, lie_rot);
                        p.restep = Some(crate::poise::Restep {
                            far: FOLLOW_FAR,
                            out: FOLLOW_OUT,
                            keep: [false; sp::LEGS],
                        });
                        p.down = Some(-m.n);
                    }
                }
            }
            Phase::Lie => {
                let up = (rot * Vec3::Y).dot(m.n);
                let planted = self.spiders[i].poise.as_ref().is_some_and(|p| p.planted());
                if up > ON_UP && stuck_on_face >= ON_FEET && planted {
                    // on: its climbing walk from here, the face kept as the way it wants
                    self.spiders[i].climb.seen = Some((m.n, tick));
                    self.spiders[i].mount = None;
                    self.poise_end(i);
                    self.spiders[i].climb.held = Some(true);
                    self.spiders[i].mounted += 1;
                    println!(
                        "play: a spider got onto a wall in {:.1} s, its middle {:.2} m up",
                        (tick - m.began) as f32 * DT,
                        pos.dot(m.below) - m.floor
                    );
                    return;
                }
            }
        }
        if let Some(ph) = next
            && let Some(mm) = self.spiders[i].mount.as_mut()
        {
            mm.phase = ph;
            mm.since = tick;
        }
        if tick > m.began + (WALL_MOST / DT) as u64 {
            println!("play: a spider could not get onto a wall in {WALL_MOST:.0} s");
            self.spiders[i].mount = None;
            self.spiders[i].mount_failed += 1;
            self.poise_end(i);
        }
    }
}
