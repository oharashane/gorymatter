//! The step-up's hand-over (D-108). The owner, on the smart zombies (D-89): "some zombies that are
//! dumb and trip over obvious stuff is funny, but to keep a challenge other zombies should see that
//! and find new routes, perhaps climb"; and on who climbs (2026-11-06): "dumb zombies should still
//! be able to climb and step, but smart zombies will use that skill more intelligently / tripping
//! is funny, and that will continue to happen anyway".
//!
//! - **Seeing a step.** A zombie walking looks along its wish every `EVERY` ticks: rays down the
//!   static layer from `HEADROOM` over the ground under it, every `STRIDE` m from `FROM` m out. The
//!   first place the ground stands `RISE` over its own is a face; it is a step when the ground just
//!   before it is level with its own, its top is level for `DEPTH` m past it and stands `LOW` to
//!   `HIGH` m up (a roof or a wall reads as high as the rays start, so neither is a step), and the
//!   face is there `ASIDE` m to either side too, where both feet will go.
//! - **The hand-over.** A step seen `NEAR` to `AT` m ahead (the training's start was 1.2 to 2.0 m)
//!   with the body walking at it (`FACING`) hands the body from its walk to the step-up
//!   (`Brain::step_up`), which plays its clip once with the wish its way up; up on the step,
//!   upright, or the clip played out, the walk takes it back. A step under `LOW` stays the walk's,
//!   as the kerb is; one over `HIGH` (it was trained to 0.6 m) is not tried.
//! - **Who** (`Climbers`, a world setting): every zombie by default, or only the smart ones, or
//!   none. A dumb one climbs what it walks into, at whatever angle it comes at it. A smart one
//!   plans routes over raised places up to `smart::CLIMB` (its map's step limit for climbers), and
//!   comes at a step square: from `SQUARE_FAR` m off it turns its wish to the step's way up.
//!
//! The body is moved only by the policies (D-03): nothing here places, lifts or turns it.

use super::*;
use gmat::brain::Step;

/// A step at least this high (m) is the step-up's; one under it stays the walk's.
pub(crate) const LOW: f32 = 0.25;
/// The highest step it tries (m): it was trained on 0.25 to 0.6.
pub(crate) const HIGH: f32 = 0.62;
/// It hands over when the face is this near (m)...
pub(crate) const AT: f32 = 1.7;
/// ...and no nearer than this: closer than its training ever started, the walk keeps it.
pub(crate) const NEAR: f32 = 1.1;
/// A smart one squares up to a step from this far off its face (m).
pub(crate) const SQUARE_FAR: f32 = 3.5;
/// A smart one reaches for whoever it is after from the step's foot, rather than stepping up, when
/// they stand no farther than this onto the step's top past its face (m), and no farther than
/// `REACH_ACROSS` along it from where its way meets the face (D-116's addition: at the town's
/// metre-deep stoops and planters, a zombie that walked to the face took you from there more
/// often than one that stepped up onto a top you stood on).
pub(crate) const REACH_PAST: f32 = 1.0;
pub(crate) const REACH_ACROSS: f32 = 1.0;
/// A smart one keeps squaring up this many ticks after it last saw the step askew.
pub(crate) const SQUARE_HOLD: u64 = 30;
/// It looks every this many ticks (each zombie on its own tick of them).
pub(crate) const EVERY: u64 = 4;
/// Its rays: from this far out, this far apart (m).
const FROM: f32 = 0.8;
const STRIDE: f32 = 0.1;
/// The ground this much over its own (m) is a face; within `FLAT` of a height is level with it.
const RISE: f32 = 0.1;
const FLAT: f32 = 0.05;
/// The top level this far past the face (m), and the face there this far to either side.
const DEPTH: f32 = 0.5;
const ASIDE: f32 = 0.3;
/// The rays start this high over the ground under it (m): over a zombie's head.
const HEADROOM: f32 = 1.9;
/// Walking at it: its heading within this (a cosine, 60°) of its wish. A walk sways: the 104_02
/// walker's heading swings 30° and more either side of its wish (its training's hand-overs took
/// it as it came).
const FACING: f32 = 0.5;
/// A smart one turns its wish to a step's way up when they are more than this apart (a cosine,
/// about 10°).
const SKEW: f32 = 0.985;

/// Who steps up, by the world setting: 0 none, 1 the smart ones, 2 every zombie.
pub(crate) fn climbs(setting: f32, smart: bool) -> bool {
    match setting.round() as i32 {
        i32::MIN..=0 => false,
        1 => smart,
        _ => true,
    }
}

/// A step seen ahead.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    /// How far ahead its face is (m, along the way looked).
    pub(crate) dist: f32,
    /// How high its top stands over the ground under the zombie (m).
    pub(crate) rise: f32,
    /// The way up it, square to its face, level, of unit length.
    pub(crate) up: Vec3,
    /// What it hands the brain.
    pub(crate) step: Step,
}

/// The ground under `p` over `floor` (m), looked for down the static layer from `HEADROOM` over
/// `floor`, and what it is; starting in something solid, as high as the ray starts.
fn ground(world: &PhysicsWorld, floor: f32, p: Vec3) -> (f32, Option<BodyId>) {
    let from = floor + HEADROOM;
    let statics = [oxijolt::ObjectLayer::NON_MOVING];
    let filter = QueryFilter::new().object_layers(&statics);
    let ray = oxijolt::RayCast::new(
        RVec3::new(p.x, from, p.z),
        oxijolt::Vec3::new(0.0, -(HEADROOM + 1.0), 0.0),
    );
    match world.cast_ray(&ray, &filter).ok().flatten() {
        Some(hit) => (from - hit.distance - floor, Some(hit.body)),
        None => (-1.0, None),
    }
}

/// The first face along the line from `p` (m out from it, the step before it), looking from `a`
/// to `b` m, or none.
fn face_on(world: &PhysicsWorld, floor: f32, p: Vec3, dir: Vec3, a: f32, b: f32) -> Option<f32> {
    let mut d = a;
    let mut before = ground(world, floor, p + dir * d).0;
    if before > RISE {
        return None;
    }
    while d < b {
        d += STRIDE;
        let g = ground(world, floor, p + dir * d).0;
        if g > RISE {
            if before.abs() > FLAT {
                return None;
            }
            // (found to a centimetre or so, halving: how a face lies across the way is read
            // from it to either side)
            let (mut lo, mut hi) = (d - STRIDE, d);
            for _ in 0..3 {
                let mid = (lo + hi) / 2.0;
                if ground(world, floor, p + dir * mid).0 > RISE {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return Some((lo + hi) / 2.0);
        }
        before = g;
    }
    None
}

/// A step ahead of the body along `wish`, its face no farther than `far` m: what `state`'s body
/// would step up onto (`LOW` to `HIGH` m, a sharp face, a level top, room for both feet).
pub(crate) fn look(world: &PhysicsWorld, state: &State, wish: Vec3, far: f32) -> Option<Seen> {
    let dir = wish.with_y(0.0).normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }
    let heading = (control::heading(state) * Vec3::Z)
        .with_y(0.0)
        .normalize_or_zero();
    if heading.dot(dir) < FACING {
        return None;
    }
    let p = state.pos[h::PELVIS].with_y(0.0);
    // (the floor under it, and what it is)
    let (floor, under) = {
        let y = state.pos[h::PELVIS].y;
        let (g, b) = ground(world, y - HEADROOM, p);
        (y - HEADROOM + g, b)
    };
    let dist = face_on(world, floor, p, dir, FROM, far)?;
    // the top: level for `DEPTH` m past the face, and what it is
    let (rise, body) = ground(world, floor, p + dir * (dist + 0.15));
    if !(LOW..=HIGH).contains(&rise) {
        return None;
    }
    for k in [0.35, DEPTH + 0.15] {
        if (ground(world, floor, p + dir * (dist + k)).0 - rise).abs() > FLAT {
            return None;
        }
    }
    // the face to either side, where the feet go: how it lies across the way
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let mut at = [0.0f32; 2];
    for (i, s) in [-ASIDE, ASIDE].into_iter().enumerate() {
        let q = p + side * s;
        let d = face_on(world, floor, q, dir, (dist - 0.6).max(0.2), dist + 0.6)?;
        if (ground(world, floor, q + dir * (d + 0.15)).0 - rise).abs() > FLAT {
            return None;
        }
        at[i] = d;
    }
    let along = dir * (at[1] - at[0]) + side * (2.0 * ASIDE);
    let mut up = Vec3::new(along.z, 0.0, -along.x).normalize_or_zero();
    if up.dot(dir) < 0.0 {
        up = -up;
    }
    Some(Seen {
        dist,
        rise,
        up,
        step: Step {
            dir,
            face: (p + dir * dist).with_y(floor),
            top: floor + rise,
            body,
            floor: under,
        },
    })
}

/// Whether whoever is at `target` (on the ground plane: only across matters) stands within reach of
/// `seen`'s foot: before its face, or onto its top no farther than `REACH_PAST`, and within
/// `REACH_ACROSS` of where the way met the face. A smart one reaches from the foot then
/// (D-116's addition); a dumb one climbs what it walks into regardless.
pub(crate) fn reach_from_foot(seen: &Seen, target: Vec3) -> bool {
    let d = (target - seen.step.face).with_y(0.0);
    let side = Vec3::new(-seen.up.z, 0.0, seen.up.x);
    d.dot(seen.up) <= REACH_PAST && d.dot(side).abs() <= REACH_ACROSS
}

/// A smart one's wish coming at a step seen within `SQUARE_FAR` m and beyond the hand-over: its
/// way up when the wish is more than `SKEW` off it (turned at the smart ones' pace by the caller).
pub(crate) fn square(seen: &Seen, wish: Vec3) -> Option<Vec3> {
    let dir = wish.with_y(0.0).normalize_or_zero();
    (seen.dist > AT && seen.up.dot(dir) < SKEW).then_some(seen.up)
}

#[cfg(test)]
thread_local! {
    /// What the hand-over's looking took on this thread's CPU (ns), and how many looks.
    static COST: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

/// Counts `ns` of looking (tests).
#[cfg(test)]
pub(crate) fn add_cost(ns: u64) {
    COST.with(|c| {
        let (all, n) = c.get();
        c.set((all + ns, n + 1));
    });
}

/// The CPU the looks took since last asked (ns) and how many there were, and starts again.
#[cfg(test)]
pub(crate) fn cost_taken() -> (u64, u64) {
    COST.with(|c| c.replace((0, 0)))
}
