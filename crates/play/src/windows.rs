//! Zombies at car windows (D-101; the owner, 2026-11-04: "yes a smashed window sounds like a fun
//! way to get the player / i'd even be interested in having zombies bang on the glass to break
//! it").
//!
//! - **Who bangs.** A zombie after someone sitting in a closed car (`CLOSED`: the sedan, the
//!   police car, the dually, the cyber truck) takes one of its windows (`Job`) once it is near
//!   the car: a dumb one when it has reached it (`ENGAGE_DUMB` m from its sides), a smart one
//!   from further off (`ENGAGE_SMART`). A car going faster than `MOVING` m/s, or the one it is
//!   after out of the car, and it lets the window go and hunts as before.
//! - **Which window.** Only a window it can stand at and reach: its stand spot (`STAND` m out
//!   from the glass) not over the car (a windscreen behind a bonnet is out of reach), the glass
//!   within its arms' length of its shoulder (the dually's is over every zombie's head). A dumb
//!   one takes the one nearest where it reached the car, and keeps to it until it is broken
//!   with nobody to reach through it. A smart one takes the one nearest where the one inside
//!   sits, or one already cracked (`CRACKED` m off its score for each blow it has taken) or
//!   broken (`BROKEN` m off), looks again every `CHOOSE_EVERY` s, and walks round the car to it
//!   by its corners.
//! - **Banging.** At the window and facing it, it walks on into the car (pressing against it;
//!   stopped there on its idle it fell more and broke fewer) and both its arms beat on the
//!   glass together: each elbow drawn back and down, then the fist thrown at the glass and on
//!   through it (`THROUGH_GLASS`), low (`STRIKE_BELOW`), one round every `SWING` s, its arms
//!   coming over to it from its skill's over `BANG_IN` s and only while the glass is in their
//!   reach. These are the targets its arm motors are aimed at, on top of what its skill asked
//!   that tick (D-03, as the bite's lean, D-88), along a path, never a step: nothing is put
//!   anywhere, and a blow is as fast as its muscles make it.
//! - **A blow.** A fist (the far end of a forearm) that meets a window's outer face coming at
//!   it faster than `BLOW_SPEED` m/s is a blow, once, until it draws back `REARM` m: any fist,
//!   any window of the car, a walker's swinging arm too. Each blow cracks the glass more where
//!   it struck (drawn on the page, and kept on the glass as drawn for anyone who joins later);
//!   the `pane_blows`th breaks it (`shatter`: it comes off in pieces, gone, and the page
//!   shatters it), as a round now does. The cyber truck's windows are its steel body's (D-52)
//!   and bulletproof (D-86): a blow knocks, sparks, and nothing breaks.
//! - **Reaching in** (`wounds::open_bites`, `reached_in`): at a broken window it leans in over
//!   the sill (`reach_lean`), both arms in at whoever sits there; it takes hold of them, and
//!   bites as in an open jeep (D-86), when its head is within the grab's reach of a point of
//!   them with nothing of the car between, or a fist of its, come in through the gap, is within
//!   `HAND_GRAB` of one. Only an intact pane or the car's body keeps it out (`reach_blocked`);
//!   a part of them drawn through the glass is not out of the car (`reach_clear`).
//! - **Escape**: driving off (it lets go of a moving car), or out on the other side when it is
//!   at your window (`exit_side`).

use super::*;
use crate::seats::Car;

/// The cars with glass between their seats and the street.
pub(crate) const CLOSED: [&str; 27] = [
    "sedan",
    "police",
    "dually",
    "cyber",
    "cybercop", // (the police cyber truck, D-191)
    "muscle",   // (and the small cars, D-109)
    "wagon",
    "hatch",
    "mini", // (and the 18-wheeler's tractor, D-112)
    "semi", // (and the school bus, D-111)
    "bus",  // (and the sports saloon and the rally car, D-117)
    "saloon",
    "rally", // (and the work trucks, D-118)
    "pickup",
    "van", // (and the monster truck, D-132, and the dump truck, D-133)
    "monster",
    "dump", // (and the helicopter's cab, D-134, the lowrider, D-141, and the trash trucks, D-143)
    "heli",
    "lowrider",
    "trash",
    "loader", // (and the stretch limo's two halves, D-155)
    "limo",
    "limo_rear", // (and the tow truck, D-147)
    "tow",
    // (and the cybercab, D-148)
    "cab", // (and the roadster, the police one too, D-145)
    "roadster",
    "roadcop",
];
/// How near a car's sides a dumb zombie's middle comes before it takes a window (it has reached
/// the car), and a smart one's (m).
const ENGAGE_DUMB: f32 = 1.0;
const ENGAGE_SMART: f32 = 4.0;
/// A car moving faster than this (m/s) is no car to bang on.
pub(crate) const MOVING: f32 = 1.5;
/// Where it stands to bang: this far out from the glass, across the ground (m).
const STAND: f32 = 0.45;
/// What it sees past a car: its outline this much wider (m; its stand spots are outside it,
/// and a start beside the car too); its corners as it walks round (m out).
const CLEAR: f32 = 0.15;
const CORNER: f32 = 1.5;
/// At the window: its chest this near the glass across the ground (m), and within this of its
/// ends (m); facing it this well (the cosine between its chest's forward and the way to the
/// glass); it bangs once its arms nearly reach (`ARRIVE`, their length from its shoulders), its
/// fists strike while they reach `STAY` m short at most.
const BANG_NEAR: f32 = 0.9;
const BANG_SIDE: f32 = 0.25;
const FACING: f32 = 0.5;
const STAY: f32 = 0.15;
/// It begins this much short of reaching it (m: its stride carries it on), and steps in again
/// after this long out of reach (s).
const ARRIVE: f32 = 0.35;
/// Its fist strikes with this much of its arm to spare (m).
const ROOM: f32 = 0.05;
const STEP_IN: f32 = 0.8;
/// Pushed back by its own blows this far (m) from where it bangs, it steps in again rather than
/// going round to its spot.
const STEP_BACK: f32 = 0.6;
/// One arm's round, s: drawn back over the first `RAISE` of it, thrown at the glass over the
/// next `STRIKE`, held there the rest.
pub(crate) const SWING: f32 = 1.0;
const RAISE: f32 = 0.5;
const STRIKE: f32 = 0.3;
/// Where in its round it starts, and how long its arms take to come over to the banging from
/// its skill's (s).
const START: f32 = 0.3;
/// The second arm's round this share of a round after the first's: together (by turns, the
/// zombie's chest swung from side to side with each blow and it fell).
const APART: f32 = 0.0;
const BANG_IN: f32 = 0.5;
/// How far past the glass a blow is aimed (m), so the fist is still going when it meets it.
const THROUGH_GLASS: f32 = 0.35;
/// A blow is aimed this far below its shoulder, or the glass's lowest within that (m).
const STRIKE_BELOW: f32 = 0.3;
/// How far back its elbow is drawn before a blow (of its upper arm's way down).
const DRAW: f32 = 0.2;
/// Reaching in through a broken window: how long it takes to lean all the way in (s), how far
/// its chest leans from upright at the most (degrees, the abdomen six tenths of it), and the
/// shares of the way its chest, its abdomen, its face and its arms turn toward the one inside.
const REACH_IN: f32 = 1.5;
const REACH_BEND: f32 = 35.0;
const REACH_CHEST: f32 = 0.6;
const REACH_WAIST: f32 = 0.5;
const REACH_FACE: f32 = 0.8;
const REACH_ARMS: f32 = 0.9;
/// A fist meeting the glass faster than this is a blow (m/s); it counts again once drawn back
/// this far from the glass (m). A fist is met within this of the face (m, past its radius).
pub(crate) const BLOW_SPEED: f32 = 1.5;
const REARM: f32 = 0.12;
const TOUCH: f32 = 0.04;
/// Blows to break a window (the world's `pane_blows`).
pub(crate) const PANE_BLOWS: u32 = 5;
/// A dumb one picks, of the windows whose stand spot is within this of it (m), the one nearest
/// whoever sits there; beyond, by the distance alone, after `DUMB_FAR` (bite5).
const DUMB_NEAR: f32 = 1.6;
const DUMB_FAR: f32 = 10.0;
/// A smart one's choice: metres off a window's score for each blow it has taken, and for being
/// broken; how often it looks again (s), and how much better another must be to change (m).
const CRACKED: f32 = 0.15;
const BROKEN: f32 = 1.5;
const CHOOSE_EVERY: f32 = 1.0;
const CHANGE_FOR: f32 = 0.4;
/// A fist come in through a broken window takes hold of someone this near it (m), and keeps
/// hold while it is this near.
pub(crate) const HAND_GRAB: f32 = 0.3;
pub(crate) const HAND_HOLD: f32 = 0.5;
/// A broken window is worth reaching through with someone this near its middle (m).
const THROUGH: f32 = 1.0;

/// A window: a car's glass panel (its place in `built.panels`), or one of the cyber truck's,
/// which are its body's (`HULL`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Glass {
    Panel(usize),
    Hull(usize),
}

/// The cyber truck's side windows on its body, against its frame (its centre on the ground, x
/// its left, z its nose): the middle and the half lengths along z and up. Its body's sides are
/// straight up at x = ±1 (D-52: the outline carried across), the windows drawn on them from the
/// beltline to under the roof's line, before and behind the black strip over the peak.
const HULL: [([f32; 3], [f32; 2]); 4] = [
    ([1.0, 1.32, 1.18], [0.48, 0.2]),
    ([-1.0, 1.32, 1.18], [0.48, 0.2]),
    ([1.0, 1.36, -0.09], [0.45, 0.2]),
    ([-1.0, 1.36, -0.09], [0.45, 0.2]),
];

/// A window where it is now: its middle, its outward face's normal, its half lengths along
/// (across the ground) and up as vectors, its half thickness; whether it is still there, and
/// the blows it has taken.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pane {
    pub(crate) glass: Glass,
    pub(crate) c: Vec3,
    pub(crate) n: Vec3,
    pub(crate) u: Vec3,
    pub(crate) v: Vec3,
    pub(crate) thick: f32,
    pub(crate) whole: bool,
    pub(crate) blows: u32,
}

impl Pane {
    /// The point of its outer face nearest `p`, kept `inset` m inside its edges.
    pub(crate) fn nearest(&self, p: Vec3, inset: f32) -> Vec3 {
        let (lu, lv) = (self.u.length(), self.v.length());
        let (du, dv) = (self.u / lu.max(1e-6), self.v / lv.max(1e-6));
        let d = p - self.c;
        let a = d
            .dot(du)
            .clamp(-(lu - inset).max(0.0), (lu - inset).max(0.0));
        let b = d
            .dot(dv)
            .clamp(-(lv - inset).max(0.0), (lv - inset).max(0.0));
        self.c + self.n * self.thick + du * a + dv * b
    }

    /// Where a zombie stands to bang on it: `STAND` m out from it across the ground, on the
    /// ground under its middle.
    fn stand(&self) -> Vec3 {
        let out = self.n.with_y(0.0).normalize_or_zero();
        (self.c + out * (self.thick + STAND)).with_y(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    /// Going to its window.
    Go,
    /// At it, banging.
    Bang,
    /// At it broken: leaning in, reaching for whoever sits there.
    Reach,
}

/// One arm's blow so far: whether it can strike (drawn back since the last), and how fast its
/// fist came at the glass over the last ticks (m/s).
#[derive(Clone, Copy, Debug, Default)]
struct Arm {
    ready: bool,
    was: [f32; 3],
    /// Touching a window last tick.
    on: bool,
}

/// What a zombie at a car does: which car and window, since when, its phase, its arms.
#[derive(Clone, Debug)]
pub(crate) struct Job {
    pub(crate) car: usize,
    pub(crate) glass: Glass,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    chose: u64,
    swing: f32,
    arms: [Arm; 2],
    /// How far in it leans through a broken window, 0 to 1; how far its arms have come over
    /// to the banging from what its skill had them doing, 0 to 1.
    pub(crate) reach: f32,
    into: f32,
    /// How long it has stood at it out of reach (s), and how far out of reach it is (m).
    wide: f32,
    short: f32,
    /// What it reaches in for through a broken window: its place in `body_points`.
    aim: Option<usize>,
}

/// A blow, for the tests and the server's log: when, on which car's window, how fast, the
/// blows that window has taken with it, whether it broke.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Blow {
    pub(crate) tick: u64,
    pub(crate) car: usize,
    pub(crate) glass: Glass,
    pub(crate) speed: f32,
    pub(crate) blows: u32,
    pub(crate) broke: bool,
    /// The zombie's pelvis.
    pub(crate) by: BodyId,
}

#[derive(Default)]
pub(crate) struct Windows {
    /// Each zombie at a car, by its pelvis.
    pub(crate) jobs: HashMap<BodyId, Job>,
    /// The blows each glass panel has taken, by its body.
    pub(crate) blows: HashMap<BodyId, u32>,
    /// Every blow (the last `LOG_MOST`).
    pub(crate) log: Vec<Blow>,
    /// Every fist that met a window, blow or not: the tick and how fast (the last `LOG_MOST`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) touches: Vec<(u64, f32)>,
    /// A test's switch: no arms beating (they still go to the window).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) arms_off: bool,
    /// The filming hook's state (`window_demo`): 0 not yet, 1 done, 2 none; its car.
    demo: u8,
    demo_car: Option<usize>,
    /// A test's switch: at the window it stands (its idle) instead of walking on into the car.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) stand: bool,
}

const LOG_MOST: usize = 4096;

/// `want` (a part's wanted world rotation) turned so that its own axis `local` points along
/// `to`, by `share` of the way.
fn turn_toward(want: Quat, local: Vec3, to: Vec3, share: f32) -> Quat {
    let (now, to) = ((want * local).normalize_or_zero(), to.normalize_or_zero());
    if now == Vec3::ZERO || to == Vec3::ZERO || share <= 0.0 {
        return want;
    }
    (Quat::IDENTITY.slerp(Quat::from_rotation_arc(now, to), share.min(1.0)) * want).normalize()
}

/// Where an arm is along its round (`phase`, 0 to 1): 0 raised, 1 at the glass. Eased both ways.
fn swing_share(phase: f32) -> f32 {
    use std::f32::consts::PI;
    if phase < RAISE {
        (1.0 + (PI * phase / RAISE).cos()) / 2.0
    } else if phase < RAISE + STRIKE {
        (1.0 - (PI * (phase - RAISE) / STRIKE).cos()) / 2.0
    } else {
        1.0
    }
}

/// `want` tipped back toward upright, if need be, so that its own axis `local` leans no more
/// than `most` radians from straight up.
fn upright_within(want: Quat, local: Vec3, most: f32) -> Quat {
    let up = (want * local).normalize_or_zero();
    let tilt = up.dot(Vec3::Y).clamp(-1.0, 1.0).acos();
    if up == Vec3::ZERO || tilt <= most {
        return want;
    }
    let back = Quat::from_rotation_arc(up, Vec3::Y);
    (Quat::IDENTITY.slerp(back, (tilt - most) / tilt) * want).normalize()
}

/// A zombie's wanted rotations (`want`, what its skill asked) turned to reach in at `spot`
/// through a window, by `share`: its trunk bending over the sill toward it, its face going in,
/// both arms reaching for it either side. As the bite's lean (D-88), deeper.
fn reach_lean(want: &mut [Quat], s: &State, spec: &h::Spec, spot: Vec3, hole: Vec3, share: f32) {
    let k = share.clamp(0.0, 1.0);
    if k <= 0.0 || want.len() < h::PART_COUNT {
        return;
    }
    // (the trunk bends straight in at the hole, `hole`; toward a spot to one side, the chest
    // turned with its bend and the zombie fell over sideways)
    let local = |part: usize, d: Vec3| (s.rot[part].inverse() * d).normalize_or_zero();
    let up_chest = local(h::CHEST, s.pos[h::HEAD] - s.pos[h::CHEST]);
    want[h::CHEST] = upright_within(
        turn_toward(
            want[h::CHEST],
            up_chest,
            hole - s.pos[h::CHEST],
            REACH_CHEST * k,
        ),
        up_chest,
        REACH_BEND.to_radians(),
    );
    let up_waist = local(h::ABDOMEN, s.pos[h::CHEST] - s.pos[h::ABDOMEN]);
    want[h::ABDOMEN] = upright_within(
        turn_toward(
            want[h::ABDOMEN],
            up_waist,
            hole - s.pos[h::ABDOMEN],
            REACH_WAIST * k,
        ),
        up_waist,
        (REACH_BEND * 0.6).to_radians(),
    );
    want[h::HEAD] = turn_toward(
        want[h::HEAD],
        Vec3::Z,
        spot - s.pos[h::HEAD],
        REACH_FACE * k,
    );
    let left = (s.pos[h::UPPER_ARM_L] - s.pos[h::UPPER_ARM_R]).normalize_or_zero();
    for (upper, fore, side) in [
        (h::UPPER_ARM_L, h::FOREARM_L, 1.0f32),
        (h::UPPER_ARM_R, h::FOREARM_R, -1.0),
    ] {
        if spec.parts[upper].cut || spec.parts[fore].cut {
            continue;
        }
        let a = arm_now(s, spec, upper, fore);
        let grip = spot + left * side * 0.14;
        want[upper] = turn_toward(want[upper], a.upper_axis, grip - a.shoulder, REACH_ARMS * k);
        want[fore] = turn_toward(want[fore], a.fore_axis, grip - a.shoulder, REACH_ARMS * k);
    }
}

/// The long axis of a part's shape in its own frame (a capsule's, or a box's longest).
fn long_axis(g: &h::Geometry) -> (Vec3, f32, f32) {
    match *g {
        h::Geometry::Capsule {
            half_height,
            radius,
        } => (Vec3::Y, half_height + radius, radius),
        h::Geometry::Box(b) => {
            if b.y >= b.x && b.y >= b.z {
                (Vec3::Y, b.y, b.x.min(b.z))
            } else if b.x >= b.z {
                (Vec3::X, b.x, b.y.min(b.z))
            } else {
                (Vec3::Z, b.z, b.x.min(b.y))
            }
        }
    }
}

/// An arm as it is: the shoulder, the elbow, the fist (the forearm's far end), the fist's
/// radius, and each part's own long axis in its frame, pointing out along the arm.
pub(crate) struct ArmNow {
    pub(crate) shoulder: Vec3,
    pub(crate) fist: Vec3,
    radius: f32,
    upper_axis: Vec3,
    fore_axis: Vec3,
}

pub(crate) fn arm_now(s: &State, spec: &h::Spec, upper: usize, fore: usize) -> ArmNow {
    let (ua, ul, _) = long_axis(&spec.parts[upper].geometry);
    let (fa, fl, fr) = long_axis(&spec.parts[fore].geometry);
    // (each axis's sign: out along the arm, the upper arm's toward the forearm, the forearm's
    // away from the upper arm)
    let toward = s.pos[fore] - s.pos[upper];
    let us = if (s.rot[upper] * ua).dot(toward) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let fs = if (s.rot[fore] * fa).dot(toward) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let upper_axis = ua * us;
    let fore_axis = fa * fs;
    ArmNow {
        shoulder: s.pos[upper] - s.rot[upper] * upper_axis * ul,
        fist: s.pos[fore] + s.rot[fore] * fore_axis * fl,
        radius: fr,
        upper_axis,
        fore_axis,
    }
}

/// Whether the segment from `o` along `d` (all of it) meets a box of half extents `b` at the
/// origin.
fn meets_box(o: Vec3, d: Vec3, b: Vec3) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..3 {
        let (oi, di, bi) = (o[i], d[i], b[i]);
        if di.abs() < 1e-9 {
            if oi.abs() > bi {
                return false;
            }
            continue;
        }
        let (a, c) = ((-bi - oi) / di, (bi - oi) / di);
        let (a, c) = if a > c { (c, a) } else { (a, c) };
        t0 = t0.max(a);
        t1 = t1.min(c);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Whether the segment `a`–`b` (across the ground) passes through a rectangle of half extents
/// `hx`, `hz` about the origin (all in the car's frame).
fn crosses(a: Vec3, b: Vec3, hx: f32, hz: f32) -> bool {
    meets_box(
        Vec3::new(a.x, 0.0, a.z),
        Vec3::new(b.x - a.x, 0.0, b.z - a.z),
        Vec3::new(hx, 1.0, hz),
    )
}

impl Game {
    /// Whether car `slot` is one with glass between its seats and the street.
    pub(crate) fn closed_car(&self, slot: usize) -> bool {
        self.vehs
            .get(slot)
            .is_some_and(|v| CLOSED.contains(&v.model))
    }

    /// Car `slot`'s windows as they are now.
    pub(crate) fn panes(&self, slot: usize) -> Vec<Pane> {
        let v = &self.vehs[slot];
        let Some((cp, cr)) = pose(&self.world, v.built.chassis) else {
            return Vec::new();
        };
        if v.file.chassis.hull.is_some() {
            return HULL
                .iter()
                .enumerate()
                .map(|(i, (at, half))| {
                    let side = at[0].signum();
                    Pane {
                        glass: Glass::Hull(i),
                        c: cp + cr * Vec3::new(at[0] - side * 0.01, at[1], at[2]),
                        n: cr * Vec3::X * side,
                        u: cr * Vec3::Z * half[0],
                        v: cr * Vec3::Y * half[1],
                        thick: 0.01,
                        whole: true,
                        blows: 0,
                    }
                })
                .collect();
        }
        let mut out = Vec::new();
        for (i, p) in v.built.panels.iter().enumerate() {
            if !p.id.contains("windscreen") {
                continue;
            }
            let Some(spec) = v.file.panels.iter().find(|s| s.id == p.id) else {
                continue;
            };
            let whole = p.weld.is_some();
            // (a broken one: the hole where it was, in the car's frame)
            let (c, r) = if whole {
                pose(&self.world, p.body).unwrap_or((cp, cr))
            } else {
                let [x, y, z] = spec.tilt.map(f32::to_radians);
                let tilt =
                    Quat::from_rotation_z(z) * Quat::from_rotation_y(y) * Quat::from_rotation_x(x);
                (cp + cr * Vec3::from(spec.at), cr * tilt)
            };
            let half = Vec3::from(spec.size) / 2.0;
            let thin = if half.x <= half.y && half.x <= half.z {
                0
            } else if half.y <= half.z {
                1
            } else {
                2
            };
            let axis = |k: usize| {
                r * Vec3::from([
                    (k == 0) as u8 as f32,
                    (k == 1) as u8 as f32,
                    (k == 2) as u8 as f32,
                ])
            };
            let mut n = axis(thin);
            if n.dot(c - cp) < 0.0 {
                n = -n;
            }
            let (a, b) = match thin {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            // (up is the in-plane axis nearer upright)
            let (ka, kb) = if axis(a).y.abs() >= axis(b).y.abs() {
                (b, a)
            } else {
                (a, b)
            };
            out.push(Pane {
                glass: Glass::Panel(i),
                c,
                n,
                u: axis(ka) * half[ka],
                v: axis(kb) * half[kb],
                thick: half[thin],
                whole,
                blows: self.windows.blows.get(&p.body).copied().unwrap_or(0),
            });
        }
        out
    }

    /// Car `slot`'s outline across the ground: its frame's middle and turn, and half its width
    /// and length (the chassis's and every panel's box as built).
    fn outline(&self, slot: usize) -> Option<(Vec3, Quat, f32, f32)> {
        let v = &self.vehs[slot];
        let (cp, cr) = pose(&self.world, v.built.chassis)?;
        let mut hx = v.file.chassis.size[0] / 2.0;
        let mut hz = v.file.chassis.size[2] / 2.0;
        for p in &v.file.panels {
            hx = hx.max(p.at[0].abs() + p.size[0] / 2.0);
            hz = hz.max(p.at[2].abs() + p.size[2] / 2.0);
        }
        if let Some(hull) = &v.file.chassis.hull {
            for q in hull {
                hz = hz.max(q[0].abs());
            }
        }
        // (its heading only: a car on its side is not walked round)
        let fwd = (cr * Vec3::Z).with_y(0.0).normalize_or_zero();
        let yaw = Quat::from_rotation_y(fwd.x.atan2(fwd.z));
        Some((cp, yaw, hx, hz))
    }

    /// Who sits in Jolt car `slot` (driving or riding), alive.
    pub(crate) fn sitting_in(&self, slot: usize) -> Vec<usize> {
        (0..self.players.len())
            .filter(|&j| self.aboard(j) == Some(Car::Jolt(slot)))
            .collect()
    }

    /// Whether the segment `a`–`b` meets anything of car `slot` still on it: its chassis, a
    /// panel still on (an intact window, a door, the roof, a seat). The bodies standing for
    /// seated people are not its panels.
    pub(crate) fn reach_blocked(&self, slot: usize, a: Vec3, b: Vec3) -> bool {
        let v = &self.vehs[slot];
        let boxes = v
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .filter_map(|p| {
                let spec = v.file.panels.iter().find(|s| s.id == p.id)?;
                Some((p.body, Vec3::from(spec.size) / 2.0))
            })
            .chain(
                v.file
                    .chassis
                    .hull
                    .is_none()
                    .then(|| (v.built.chassis, Vec3::from(v.file.chassis.size) / 2.0)),
            );
        for (body, half) in boxes {
            let Some((p, r)) = pose(&self.world, body) else {
                continue;
            };
            let inv = r.inverse();
            if meets_box(inv * (a - p), inv * (b - a), half) {
                return true;
            }
        }
        false
    }

    /// Where player `j`'s seat is (the body their camera rides), the middle of where they sit.
    fn cabin(&self, j: usize) -> Option<Vec3> {
        let e = self.players[j].eye?;
        let b = self.objs.get(e)?.body?;
        pose(&self.world, b).map(|p| p.0)
    }

    /// Whether `p`, a point of player `j`'s body in car `slot`, can be reached from `from`
    /// outside: nothing of the car between them, nor between it and where they sit (a part
    /// of them drawn through the glass is not out of the car).
    pub(crate) fn reach_clear(&self, slot: usize, j: usize, from: Vec3, p: Vec3) -> bool {
        !self.reach_blocked(slot, from, p)
            && self
                .cabin(j)
                .is_none_or(|c| !self.reach_blocked(slot, p, c))
    }

    /// The zombies' reach into car `slot` at player `j`: each zombie able to bite, the nearest a
    /// point of them is to its head with nothing of the car between (within `grab`), or to a
    /// fist of its come in through a gap (within `HAND_GRAB`, the arm from the shoulder to the
    /// fist clear of the car, as it must be to be in there): whether any is in reach.
    pub(crate) fn reached_in(&self, slot: usize, j: usize, grab: f32, holding: bool) -> bool {
        self.reached_in_by(slot, j, grab, holding, None)
    }

    /// `reached_in`, by the zombies `only` names (their pelvises) when given (bite5: those
    /// attempting the reach, the owner's "attempt reach to bite").
    pub(crate) fn reached_in_by(
        &self,
        slot: usize,
        j: usize,
        grab: f32,
        holding: bool,
        only: Option<&[BodyId]>,
    ) -> bool {
        // (once it has hold, as on foot (D-18, `LET_GO`), it keeps it a little further off:
        // its fist's hold, through a hole at the edge of its reach, came and went, and seldom
        // lasted the bite's 1.2 s)
        let (grab, hand) = if holding {
            (LET_GO, HAND_HOLD)
        } else {
            (grab, HAND_GRAB)
        };
        let pts = self.body_points(j);
        if pts.is_empty() {
            return false;
        }
        let Some((cp, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        for z in &self.zombies {
            if z.settle != 0 || z.brain.is_none() || z.body.spec.parts[h::HEAD].cut {
                continue;
            }
            if only.is_some_and(|o| !o.contains(&z.body.parts[h::PELVIS])) {
                continue;
            }
            let state = State::read(&self.world, &z.body);
            let head = state.pos[h::HEAD];
            if head.distance(cp) > 4.0 {
                continue;
            }
            let by_head = pts
                .iter()
                .any(|p| p.distance(head) < grab && self.reach_clear(slot, j, head, *p));
            if by_head {
                return true;
            }
            for (upper, fore) in [
                (h::UPPER_ARM_L, h::FOREARM_L),
                (h::UPPER_ARM_R, h::FOREARM_R),
            ] {
                if z.body.spec.parts[upper].cut || z.body.spec.parts[fore].cut {
                    continue;
                }
                let a = arm_now(&state, &z.body.spec, upper, fore);
                let near = pts
                    .iter()
                    .any(|p| p.distance(a.fist) < hand && self.reach_clear(slot, j, a.fist, *p));
                if near && !self.reach_blocked(slot, a.shoulder, a.fist) {
                    return true;
                }
            }
        }
        false
    }

    /// The points of whoever sits in car `slot` that a zombie at broken window `pane` can reach
    /// through it (within `THROUGH` of its middle, nothing of the car between): their places in
    /// `body_points` (of the first who sits there with any) and where they are.
    fn reachable(&self, slot: usize, pane: &Pane) -> Vec<(usize, Vec3)> {
        let outside = pane.c + pane.n * (pane.thick + 0.3);
        for j in self.sitting_in(slot) {
            let pts: Vec<(usize, Vec3)> = self
                .body_points(j)
                .into_iter()
                .enumerate()
                .filter(|(_, q)| q.distance(pane.c) < THROUGH)
                .filter(|&(_, q)| self.reach_clear(slot, j, outside, q))
                .collect();
            if !pts.is_empty() {
                return pts;
            }
        }
        Vec::new()
    }

    /// What a zombie at broken window `pane`, its shoulders at `from`, reaches in for: the
    /// point it reached for last (`kept`, its place in `body_points`) while it is still in
    /// reach through the hole, else the one nearest its shoulders. Its place and where it is.
    /// (By the one nearest its head, every tick, its arms went from one to the next as its head
    /// moved, and their hold came and went: D-104's hands on the wheel, D-101's merge.)
    pub(crate) fn reach_spot(
        &self,
        slot: usize,
        pane: &Pane,
        from: Vec3,
        kept: Option<usize>,
    ) -> Option<(usize, Vec3)> {
        let pts = self.reachable(slot, pane);
        kept.and_then(|k| pts.iter().find(|p| p.0 == k).copied())
            .or_else(|| {
                pts.into_iter()
                    .min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from)))
            })
    }

    /// A hook for filming, as `PLAY_ZOMBIE_AT` (D-88): `PLAY_WINDOWS=model,x,z,s[,smart]` puts
    /// the first player at the wheel of the `model` nearest them, its hand brake on, and from
    /// the server's `s`th second sets a city zombie down at (x, z) in that car's frame (x its
    /// left, the driver's side; z its nose), smart if `smart` is 1.
    pub(crate) fn window_demo(&mut self) {
        if self.windows.demo != 0 || self.players.is_empty() {
            return;
        }
        let Ok(v) = std::env::var("PLAY_WINDOWS") else {
            self.windows.demo = 2;
            return;
        };
        let f: Vec<&str> = v.split(',').map(str::trim).collect();
        let num = |i: usize| f.get(i).and_then(|x| x.parse::<f32>().ok());
        let (Some(&model), Some(x), Some(z), Some(s)) = (f.first(), num(1), num(2), num(3)) else {
            self.windows.demo = 2;
            return;
        };
        if self.windows.demo_car.is_none() {
            let Some(me) = self.players[0]
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
            else {
                return;
            };
            let slot = (0..self.vehs.len())
                .filter(|&i| self.vehs[i].model == model && self.vehs[i].driver.is_none())
                .filter_map(|i| self.car_pose(Car::Jolt(i)).map(|p| (i, p.0.distance(me))))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|c| c.0);
            let Some(slot) = slot else {
                self.windows.demo = 2;
                return;
            };
            if let Err(e) = self.enter_vehicle(0, slot) {
                eprintln!("play: PLAY_WINDOWS: {e}");
                self.windows.demo = 2;
                return;
            }
            println!("play: PLAY_WINDOWS: player 0 at the wheel of the {model} in slot {slot}");
            self.windows.demo_car = Some(slot);
        }
        if (self.tick as f32 * DT) < s {
            return;
        }
        let slot = self.windows.demo_car.unwrap();
        let Some((cp, cr)) = self.car_pose(Car::Jolt(slot)) else {
            self.windows.demo = 2;
            return;
        };
        let at = cp + cr * Vec3::new(x, 0.0, z);
        let floor = self.floor_at(at.x, at.z, at.y + 2.0);
        let d = (cp - at).with_y(0.0);
        if self
            .spawn_zombie_of(0, at.with_y(floor), d.x.atan2(d.z))
            .is_ok()
        {
            if num(4) == Some(1.0) {
                if let Some(z) = self.zombies.last_mut() {
                    z.wits = smart::Wits::smart();
                }
            }
            println!(
                "play: PLAY_WINDOWS: a zombie at ({:.1}, {:.1}), {x} m to the {model}'s left of its middle",
                at.x, at.z
            );
        }
        self.windows.demo = 1;
    }

    /// Which side of closed car `slot` someone sitting on side `own` (+1 its left, -1 its right,
    /// times the distance out) gets out on: their own, or the other when a zombie is at a window
    /// on theirs and none on the other (climbing across: the escape, D-101). Any other vehicle,
    /// their own.
    pub(crate) fn exit_side(&self, slot: usize, own: f32) -> f32 {
        if !self.closed_car(slot) {
            return own;
        }
        let Some((cp, cr, hx, hz)) = self.outline(slot) else {
            return own;
        };
        let mut at = [0u32; 2];
        for z in &self.zombies {
            if z.brain.is_none() || z.gibbed {
                continue;
            }
            let key = z.body.parts[h::PELVIS];
            let Some(p) = pose(&self.world, key).map(|p| p.0) else {
                continue;
            };
            let l = cr.inverse() * (p - cp);
            let off = Vec3::new((l.x.abs() - hx).max(0.0), 0.0, (l.z.abs() - hz).max(0.0));
            if self.windows.jobs.get(&key).is_some_and(|j| j.car == slot) || off.length() < 1.5 {
                at[(l.x < 0.0) as usize] += 1;
            }
        }
        let (mine, other) = if own > 0.0 {
            (at[0], at[1])
        } else {
            (at[1], at[0])
        };
        if mine > 0 && other == 0 { -own } else { own }
    }

    /// Each tick, before the zombies drive: which zombies are at a closed car someone sits in,
    /// at which window, and what each asks of its brain (the way it wishes and its gait); none
    /// for one that hunts as before.
    pub(crate) fn window_wants(&mut self, aggro: f32) -> Vec<Option<(Vec3, Gait)>> {
        let tick = self.tick;
        let mut wants = vec![None; self.zombies.len()];
        // (whoever the zombies may be after, as `zombies` finds them, outside the refuge)
        let refuge = self.refuge();
        let people: Vec<(usize, Vec3)> = (0..self.players.len())
            .filter_map(|j| {
                let p = &self.players[j];
                let at = match (p.character, p.eye) {
                    (Some(c), _) => self
                        .world
                        .character(c)
                        .ok()
                        .map(|c| Vec3::from(c.position())),
                    (None, Some(e)) => self
                        .objs
                        .get(e)
                        .and_then(|o| o.body)
                        .and_then(|b| pose(&self.world, b))
                        .map(|(p, _)| p),
                    _ => None,
                }?;
                (!refuge.is_some_and(|r| r.has(at))).then_some((j, at))
            })
            .collect();
        // the cars someone sits in: closed, standing all but still
        let mut cars: Vec<usize> = Vec::new();
        for &(j, _) in &people {
            if let Some(Car::Jolt(slot)) = self.aboard(j) {
                let still = self
                    .world
                    .body(self.vehs[slot].built.chassis)
                    .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() < MOVING);
                if self.closed_car(slot)
                    && still
                    && !self.vehs[slot].burning
                    && !cars.contains(&slot)
                {
                    cars.push(slot);
                }
            }
        }
        let mut keep: Vec<BodyId> = Vec::new();
        for zi in 0..self.zombies.len() {
            let z = &self.zombies[zi];
            let key = z.body.parts[h::PELVIS];
            let able = z.settle == 0
                && !z.gibbed
                && tick >= z.stunned
                && !z.body.spec.parts[h::HEAD].cut
                && z.brain.as_ref().is_some_and(|b| b.want != Gait::Crawl);
            if !able || cars.is_empty() {
                continue;
            }
            let state = State::read(&self.world, &z.body);
            let at = state.pos[h::PELVIS];
            // who it is after: whoever it sees or feels, as `zombies` has it (D-179; before, the
            // nearest across the ground within its reach)
            let _ = aggro;
            let Some(&(who, _)) = z
                .eyes
                .on
                .and_then(|s| people.iter().find(|(j, _)| *j == s.k))
            else {
                continue;
            };
            let Some(Car::Jolt(slot)) = self.aboard(who) else {
                continue;
            };
            if !cars.contains(&slot) {
                continue;
            }
            let Some((cp, yaw, hx, hz)) = self.outline(slot) else {
                continue;
            };
            let smart = z.wits.is_smart();
            let local = yaw.inverse() * (at - cp);
            let off = Vec3::new(
                (local.x.abs() - hx).max(0.0),
                0.0,
                (local.z.abs() - hz).max(0.0),
            )
            .length();
            let had = self
                .windows
                .jobs
                .get(&key)
                .filter(|j| j.car == slot)
                .cloned();
            let engage = if smart { ENGAGE_SMART } else { ENGAGE_DUMB };
            // (one already at it keeps it a little further off: a step back is no leaving)
            if off > engage + if had.is_some() { 1.0 } else { 0.0 } {
                continue;
            }
            let panes = self.panes(slot);
            let spec = z.body.spec.clone();
            let arm_len = {
                let (_, ul, _) = long_axis(&spec.parts[h::UPPER_ARM_L].geometry);
                let (_, fl, _) = long_axis(&spec.parts[h::FOREARM_L].geometry);
                2.0 * (ul + fl)
            };
            let shoulder_up = (arm_now(&state, &spec, h::UPPER_ARM_L, h::FOREARM_L)
                .shoulder
                .y
                + arm_now(&state, &spec, h::UPPER_ARM_R, h::FOREARM_R)
                    .shoulder
                    .y)
                / 2.0
                - self.floor_under(at);
            // the windows it could bang on: one it can stand at (not over the car) and reach
            let standable = |p: &Pane| {
                let s = p.stand();
                let l = yaw.inverse() * (s - cp);
                let outside = l.x.abs() > hx + 0.05 || l.z.abs() > hz + 0.05;
                let shoulder = s + Vec3::Y * (shoulder_up + self.floor_under(s));
                outside && p.nearest(shoulder, 0.05).distance(shoulder) < arm_len + 0.05
            };
            // (whoever sits there by where they sit, the middle of them: by the nearest point of
            // them, a driver's forearm out at the wheel drew the smart ones to the door's glass,
            // and his head and shoulders were by the glass behind it, out of their reach)
            let sitters = self.sitting_in(slot);
            let pts: Vec<Vec3> = sitters.iter().filter_map(|&j| self.cabin(j)).collect();
            let near_sitter = |p: &Pane| {
                pts.iter()
                    .map(|q| q.distance(p.c))
                    .fold(f32::INFINITY, f32::min)
            };
            // (a broken window is worth going to only with someone to reach through it: a point
            // of them within `THROUGH` m of its middle, nothing of the car between)
            let through = |p: &Pane| !self.reachable(slot, p).is_empty();
            let pick = |p: &Pane| -> f32 {
                if smart {
                    near_sitter(p)
                        - CRACKED * p.blows as f32
                        - if p.whole {
                            0.0
                        } else if through(p) {
                            BROKEN
                        } else {
                            -BROKEN
                        }
                } else {
                    // (a dumb one: of the windows by where it reached the car, the one nearest
                    // whoever sits there, the coordinator's ask, bite5: its fists split their blows
                    // between the door glass behind the driver and the driver's, and broke the one
                    // behind, out of reach of them)
                    let d = p.stand().distance(at.with_y(0.0));
                    if d <= DUMB_NEAR {
                        near_sitter(p)
                    } else {
                        DUMB_FAR + d
                    }
                }
            };
            let usable: Vec<&Pane> = panes.iter().filter(|p| standable(p)).collect();
            if usable.is_empty() {
                continue;
            }
            let best = usable
                .iter()
                .filter(|p| smart || p.whole || through(p))
                .min_by(|a, b| pick(a).total_cmp(&pick(b)))
                .or_else(|| usable.first())
                .map(|p| p.glass)
                .unwrap();
            let mut job = had.unwrap_or(Job {
                car: slot,
                glass: best,
                phase: Phase::Go,
                since: tick,
                chose: tick,
                swing: 0.0,
                arms: [Arm::default(); 2],
                reach: 0.0,
                into: 0.0,
                wide: 0.0,
                short: 0.0,
                aim: None,
            });
            let current = panes.iter().find(|p| p.glass == job.glass).copied();
            let rechoose = match current {
                None => true,
                Some(p) if !p.whole && !through(&p) => true,
                Some(p) if smart && tick >= job.chose + (CHOOSE_EVERY / DT) as u64 => {
                    let b = panes.iter().find(|q| q.glass == best).unwrap();
                    job.chose = tick;
                    best != p.glass && pick(b) + CHANGE_FOR < pick(&p)
                }
                _ => false,
            };
            if rechoose && best != job.glass {
                job.glass = best;
                job.phase = Phase::Go;
                job.since = tick;
            }
            let Some(pane) = panes.iter().find(|p| p.glass == job.glass).copied() else {
                continue;
            };
            // where it is against the window
            let chest = state.pos[h::CHEST];
            let to_glass = (pane.nearest(chest, 0.05) - chest).with_y(0.0);
            let out = pane.n.with_y(0.0).normalize_or_zero();
            let along = pane.u.normalize_or_zero();
            let gap = (chest - (pane.c + pane.n * pane.thick))
                .with_y(0.0)
                .dot(out);
            let side = ((chest - pane.c).dot(along).abs() - pane.u.length()).max(0.0);
            let facing = (state.rot[h::CHEST] * Vec3::Z)
                .with_y(0.0)
                .normalize_or_zero()
                .dot(to_glass.normalize_or_zero());
            // (leaning in through a broken one, its chest goes past where the glass was)
            let deep = if job.phase == Phase::Reach {
                -1.0
            } else {
                -0.2
            };
            let close = gap < BANG_NEAR && gap > deep && side < BANG_SIDE;
            // its arms reach the glass from where it stands (and once at it, a blow's recoil is
            // no leaving: `STAY` m more)
            let shoulders = (arm_now(&state, &spec, h::UPPER_ARM_L, h::FOREARM_L).shoulder
                + arm_now(&state, &spec, h::UPPER_ARM_R, h::FOREARM_R).shoulder)
                / 2.0;
            let at_it = matches!(job.phase, Phase::Bang | Phase::Reach);
            // (its fist reaching the glass with room to strike: `ROOM` m of its arm to spare)
            let short = pane
                .nearest(shoulders - Vec3::Y * STRIKE_BELOW, 0.06)
                .distance(shoulders)
                - (arm_len - ROOM);
            job.short = short;
            // (out of reach a while at it: it steps in again)
            job.wide = if at_it && short > 0.0 {
                job.wide + DT
            } else {
                0.0
            };
            let (wish, gait, phase) = if close || (at_it && gap < BANG_NEAR + STEP_BACK) {
                let stays = at_it && job.wide < STEP_IN;
                if stays || ((facing > FACING || at_it) && short <= ARRIVE) {
                    // (banging, or broken: reaching in; it begins a little short and its
                    // stride carries it on)
                    let phase = if pane.whole {
                        Phase::Bang
                    } else {
                        Phase::Reach
                    };
                    // (it walks on into the car, pressing against it, toward the glass:
                    // stopped there, its idle taking over from its stride, it fell more and
                    // broke fewer, `window_bite_measured`)
                    let gait = if self.windows.stand {
                        Gait::Idle
                    } else {
                        Gait::Walk
                    };
                    (-out, gait, phase)
                } else {
                    // (not facing it yet, or not in reach: a step or two toward it)
                    (to_glass.normalize_or_zero(), Gait::Walk, Phase::Go)
                }
            } else {
                // going to it: a smart one round the car by its corners, a dumb one straight
                let stand = pane.stand();
                let aim = if smart {
                    let l = |p: Vec3| yaw.inverse() * (p - cp);
                    let from = l(at);
                    let to = l(stand);
                    let (bx, bz) = (hx + CLEAR, hz + CLEAR);
                    if !crosses(from, to, bx, bz) || (from - to).with_y(0.0).length() < 0.6 {
                        stand
                    } else {
                        // the corner to make for: the way round that is shorter
                        let (cx, cz) = (hx + CORNER, hz + CORNER);
                        let corners = [
                            Vec3::new(cx, 0.0, cz),
                            Vec3::new(-cx, 0.0, cz),
                            Vec3::new(-cx, 0.0, -cz),
                            Vec3::new(cx, 0.0, -cz),
                        ];
                        let seen = |a: Vec3, b: Vec3| !crosses(a, b, bx, bz);
                        // (from it to each corner it sees, round the outline either way to one
                        // that sees the spot)
                        let mut best: Option<(f32, Vec3)> = None;
                        for k in 0..4 {
                            if !seen(from, corners[k]) {
                                continue;
                            }
                            for dir in [1usize, 3] {
                                let mut len = (corners[k] - from).with_y(0.0).length();
                                let mut c = k;
                                for _ in 0..4 {
                                    if seen(corners[c], to) {
                                        len += (to - corners[c]).with_y(0.0).length();
                                        if best.is_none_or(|b| len < b.0) {
                                            best = Some((len, corners[k]));
                                        }
                                        break;
                                    }
                                    let n = (c + dir) % 4;
                                    len += (corners[n] - corners[c]).with_y(0.0).length();
                                    c = n;
                                }
                            }
                        }
                        best.map_or(stand, |b| cp + yaw * b.1)
                    }
                } else {
                    stand
                };
                let way = (aim - at).with_y(0.0);
                // (at its spot, it turns in to the glass)
                let way = if (stand - at).with_y(0.0).length() < 0.35 {
                    -out
                } else {
                    way.normalize_or_zero()
                };
                (way, Gait::Walk, Phase::Go)
            };
            if phase != job.phase {
                if phase == Phase::Bang && job.into <= 0.0 {
                    job.swing = 0.0;
                    job.arms = [Arm::default(); 2];
                }
                job.phase = phase;
            }
            wants[zi] = Some((wish, gait));
            keep.push(key);
            self.windows.jobs.insert(key, job);
        }
        self.windows.jobs.retain(|k, _| keep.contains(k));
        wants
    }

    /// Each tick after the zombies have driven (and the bite's lean): each zombie banging on a
    /// window drives its arms at it, and every fist of theirs that meets a window fast enough is
    /// a blow on it.
    pub(crate) fn bang(&mut self) {
        if self.windows.jobs.is_empty() {
            return;
        }
        let mut blows: Vec<(usize, Glass, Vec3, f32, BodyId)> = Vec::new();
        for zi in 0..self.zombies.len() {
            let key = self.zombies[zi].body.parts[h::PELVIS];
            let Some(mut job) = self.windows.jobs.get(&key).cloned() else {
                continue;
            };
            let z = &self.zombies[zi];
            let state = State::read(&self.world, &z.body);
            let spec = z.body.spec.clone();
            let panes = self.panes(job.car);
            let Some(pane) = panes.iter().find(|p| p.glass == job.glass).copied() else {
                continue;
            };
            let sides = [
                (h::UPPER_ARM_L, h::FOREARM_L, 0usize),
                (h::UPPER_ARM_R, h::FOREARM_R, 1),
            ];
            // blows: each fist against every window of its car
            for &(upper, fore, k) in &sides {
                if spec.parts[fore].cut || spec.parts[upper].cut {
                    continue;
                }
                let a = arm_now(&state, &spec, upper, fore);
                let r = a.fist - state.pos[fore];
                let vel = state.vel[fore] + state.ang[fore].cross(r);
                let arm = &mut job.arms[k];
                let mut touched = None;
                let mut nearest_gap = f32::INFINITY;
                for p in panes.iter().filter(|p| p.whole) {
                    let d = (a.fist - p.c).dot(p.n) - p.thick;
                    let (lu, lv) = (p.u.length(), p.v.length());
                    let inside = (a.fist - p.c).dot(p.u / lu).abs() <= lu + a.radius
                        && (a.fist - p.c).dot(p.v / lv).abs() <= lv + a.radius;
                    if !inside || d < -0.1 {
                        continue;
                    }
                    nearest_gap = nearest_gap.min(d);
                    if d <= a.radius + TOUCH {
                        touched = Some(*p);
                    }
                }
                let came = arm.was.iter().copied().fold(0.0f32, f32::max);
                if let Some(p) = touched {
                    if !arm.on {
                        self.windows.touches.push((self.tick, came));
                        if self.windows.touches.len() > LOG_MOST {
                            self.windows.touches.remove(0);
                        }
                    }
                    if arm.ready && came >= BLOW_SPEED {
                        let at = p.nearest(a.fist, 0.0);
                        blows.push((job.car, p.glass, at, came, key));
                        arm.ready = false;
                    }
                }
                if nearest_gap > a.radius + REARM {
                    arm.ready = true;
                }
                arm.on = touched.is_some();
                let approach = touched.or(panes.iter().find(|p| p.glass == job.glass).copied());
                arm.was.rotate_left(1);
                arm.was[2] = approach.map_or(0.0, |p| -vel.dot(p.n));
            }
            // the arms while it bangs; its trunk, head and arms while it reaches in (the bite's
            // lean, D-88, is for one standing: here this lean has it, deeper, through the hole)
            let leaning = self.gore.leans.contains_key(&key);
            let shoulders = (arm_now(&state, &spec, h::UPPER_ARM_L, h::FOREARM_L).shoulder
                + arm_now(&state, &spec, h::UPPER_ARM_R, h::FOREARM_R).shoulder)
                / 2.0;
            let inside = if job.phase == Phase::Reach {
                self.reach_spot(job.car, &pane, shoulders, job.aim)
            } else {
                None
            };
            job.aim = inside.map(|q| q.0);
            let inside = inside.map(|q| q.1);
            job.reach = if inside.is_some() {
                (job.reach + DT / REACH_IN).min(1.0)
            } else {
                (job.reach - DT / REACH_IN).max(0.0)
            };
            let z = &self.zombies[zi];
            // (only with the glass in reach: flailing at air from a step off, both arms
            // together, a zombie pumped itself over backwards)
            let banging = job.phase == Phase::Bang && !leaning && job.short <= STAY;
            // (its arms come over to the banging, and go back, over `BANG_IN` s: a target
            // stepped to the glass struck at 8 m/s and knocked the striker over)
            job.into = if banging {
                (job.into + DT / BANG_IN).min(1.0)
            } else {
                (job.into - DT / BANG_IN).max(0.0)
            };
            let reaching = job.reach > 0.0 && (inside.is_some() || job.phase != Phase::Bang);
            if (banging || reaching || job.into > 0.0) && !self.windows.arms_off {
                job.swing += DT;
                if let Some(mut want) = z.brain.as_ref().and_then(|b| b.asked(&state)) {
                    let out = pane.n.with_y(0.0).normalize_or_zero();
                    let left =
                        (state.pos[h::UPPER_ARM_L] - state.pos[h::UPPER_ARM_R]).normalize_or_zero();
                    // (its arms beat by `into`, and come over to the reach by `reach`: each
                    // eased in and out, a change of what they do never a step)
                    if job.into > 0.0 {
                        for &(upper, fore, k) in &sides {
                            if spec.parts[fore].cut || spec.parts[upper].cut {
                                continue;
                            }
                            let a = arm_now(&state, &spec, upper, fore);
                            let side = if k == 0 { left } else { -left };
                            // (a fist pounding the glass: drawn back by its shoulder, the elbow
                            // down and back, then thrown out at the glass and `THROUGH_GLASS` m
                            // on, so it is still going when it meets it; along a path, never a
                            // step: AGENTS.md's gotcha for legs, which launch a body stepped)
                            // (low on the glass, below its shoulder, where a sedan's is: the
                            // cyber truck's is at its shoulder's height)
                            let target = pane
                                .nearest(a.shoulder + side * 0.12 - Vec3::Y * STRIKE_BELOW, 0.06);
                            let toward = (target - a.shoulder).with_y(0.0).normalize_or_zero();
                            let drawn_u =
                                (-Vec3::Y * 0.8 - toward * DRAW + side * 0.2).normalize_or_zero();
                            let drawn_f = (Vec3::Y * 0.6 + toward * 0.8).normalize_or_zero();
                            let strike =
                                (target - out * THROUGH_GLASS - a.shoulder).normalize_or_zero();
                            let s =
                                swing_share((job.swing / SWING + START + APART * k as f32).fract());
                            let du = drawn_u.lerp(strike, s);
                            let df = drawn_f.lerp(strike, s);
                            want[upper] = turn_toward(want[upper], a.upper_axis, du, job.into);
                            want[fore] = turn_toward(want[fore], a.fore_axis, df, job.into);
                        }
                    }
                    if job.reach > 0.0 {
                        let q = inside.unwrap_or(pane.c - pane.n * 0.3);
                        // (the hole straight ahead of its chest, at the glass's middle height)
                        let hole =
                            pane.nearest(state.pos[h::CHEST], 0.1).with_y(pane.c.y) - pane.n * 0.3;
                        reach_lean(&mut want, &state, &spec, q, hole, job.reach);
                    }
                    if let Err(e) = control::drive(&mut self.world, &z.body, &state, &want) {
                        eprintln!("play: a zombie at a window: {e}");
                    }
                }
            }
            self.windows.jobs.insert(key, job);
        }
        for (slot, glass, at, speed, by) in blows {
            self.blow(slot, glass, at, speed, by);
        }
    }

    /// Car `slot`'s glass panel `i` breaks at `at` (a blow's or a round's): it comes off and,
    /// in pieces, is gone; the page shatters it there (`tear`, with `more` in it). It used to
    /// fall whole, a slab at the feet of the zombie that broke it.
    pub(crate) fn shatter(&mut self, slot: usize, i: usize, at: Vec3, more: Value) {
        // (its glass lies on the road under it, sharp, D-165)
        let fell = pose(&self.world, self.vehs[slot].built.panels[i].body).map_or(at, |(p, _)| p);
        self.glass_falls(fell);
        let p = &mut self.vehs[slot].built.panels[i];
        p.detach(&mut self.world);
        let (body, id) = (p.body, p.id.clone());
        match self.vehs[slot].by_body.get(&body).copied() {
            Some(o) => self.remove_obj(o),
            None => {
                let _ = self.world.remove_body(body);
            }
        }
        let mut e = json!({"panel": id});
        if let (Some(e), Value::Object(m)) = (e.as_object_mut(), more) {
            e.extend(m);
        }
        self.event("tear", at, e);
    }

    /// A blow on car `slot`'s window `glass` at `at`, `speed` m/s: it cracks, or breaks; the
    /// cyber truck's sparks.
    pub(crate) fn blow(&mut self, slot: usize, glass: Glass, at: Vec3, speed: f32, by: BodyId) {
        let most = self.settings.n(settings::K::PaneBlows).max(1);
        let (blows, broke) = match glass {
            Glass::Hull(_) => {
                let n = self
                    .windows
                    .blows
                    .entry(self.vehs[slot].built.chassis)
                    .or_insert(0);
                *n += 1;
                let n = *n;
                let normal = self
                    .panes(slot)
                    .iter()
                    .find(|p| p.glass == glass)
                    .map_or(Vec3::Y, |p| p.n);
                self.event(
                    "knock",
                    at,
                    json!({"steel": true, "n": [normal.x, normal.y, normal.z], "v": speed}),
                );
                (n, false)
            }
            Glass::Panel(i) => {
                let p = &self.vehs[slot].built.panels[i];
                if p.weld.is_none() {
                    return;
                }
                let (body, id) = (p.body, p.id.clone());
                let n = self.windows.blows.entry(body).or_insert(0);
                *n += 1;
                let n = *n;
                if n >= most {
                    self.shatter(slot, i, at, json!({"blow": true}));
                    println!(
                        "play: a zombie broke a {}'s {id} ({n} blows)",
                        self.vehs[slot].model
                    );
                    (n, true)
                } else {
                    // the crack, where it struck, on the glass as drawn (for anyone who joins
                    // later too)
                    let obj = self.vehs[slot].by_body.get(&body).copied();
                    let local =
                        pose(&self.world, body).map_or(Vec3::ZERO, |(p, r)| r.inverse() * (at - p));
                    let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
                    let hit = json!([r3(local.x), r3(local.y), r3(local.z)]);
                    if let Some(o) = obj.and_then(|o| self.objs.get_mut(o)) {
                        if let Some(part) = o.parts.first_mut() {
                            match part.colour.get_mut("cracks").and_then(|c| c.as_array_mut()) {
                                Some(c) => c.push(hit.clone()),
                                None => part.colour["cracks"] = json!([hit.clone()]),
                            }
                        }
                    }
                    self.event(
                        "pane",
                        at,
                        json!({"id": obj, "hit": hit, "n": n, "of": most, "v": speed}),
                    );
                    (n, false)
                }
            }
        };
        self.windows.log.push(Blow {
            tick: self.tick,
            car: slot,
            glass,
            speed,
            blows,
            broke,
            by,
        });
        if self.windows.log.len() > LOG_MOST {
            self.windows.log.remove(0);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A game with `n` players on a floor of its own at x = 1000, away from the horde.
    pub(crate) fn far(n: usize) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g
    }

    /// Where the zombie whose pelvis is `key` is in the list now (a dead one turned to remains
    /// leaves it, and those after it move up), if it is still there.
    pub(crate) fn zombie_at(g: &Game, key: BodyId) -> Option<usize> {
        g.zombies
            .iter()
            .position(|z| z.body.parts[h::PELVIS] == key)
    }

    /// `model` set down at `at` facing +z with player 0 at its wheel.
    pub(crate) fn at_wheel(g: &mut Game, model: &str, at: Vec3) -> usize {
        // (the lot's cars made at the first step, D-109, D-111, D-118)
        if !g.vehs.iter().any(|v| v.model == model) {
            g.step();
        }
        let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle(model, file, group, at, 0.0, false, None)
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.enter_vehicle(0, slot).expect("in");
        for _ in 0..10 {
            g.step();
        }
        slot
    }

    /// A city zombie (walk `walk`), smart or not, set down at `at` in car `slot`'s frame (x its
    /// left, z its nose), facing the car's middle.
    pub(crate) fn zombie_by(
        g: &mut Game,
        slot: usize,
        at: Vec3,
        walk: usize,
        smart: bool,
    ) -> usize {
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let feet = (cp + cr * at).with_y(0.0);
        let d = (cp - feet).with_y(0.0);
        let yaw = d.x.atan2(d.z);
        g.spawn_zombie_as(0, walk, Variant::default(), false, feet, yaw)
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        if smart {
            g.zombies[z].wits = smart::Wits::smart();
        }
        z
    }

    /// What one approach came to.
    #[derive(Debug, Default, Clone)]
    pub(crate) struct Run {
        /// s from the start: within `ENGAGE_DUMB` of the car's sides (arrived), its first blow,
        /// the window's crack (first blow) and break, the first bite.
        pub(crate) arrived: Option<f32>,
        pub(crate) first_blow: Option<f32>,
        pub(crate) broke: Option<f32>,
        pub(crate) bitten: Option<f32>,
        /// Blows that cracked the window it broke, and every blow's speed.
        pub(crate) blows_to_break: Option<u32>,
        pub(crate) speeds: Vec<f32>,
        pub(crate) falls: u32,
        /// What it was doing as it fell each time.
        pub(crate) fell_in: Vec<String>,
        /// Which windows were struck (ids).
        pub(crate) struck: Vec<String>,
    }

    /// Run car `slot` with a zombie `z` for `secs`: what happened, s from now.
    pub(crate) fn watch(g: &mut Game, slot: usize, z: usize, secs: f32) -> Run {
        let t0 = g.tick;
        let log0 = g.windows.log.len();
        let mut run = Run::default();
        let falls0 = g.zombies[z].brain.as_ref().map_or(0, |b| b.falls);
        let key = g.zombies[z].body.parts[h::PELVIS];
        let mut z = z;
        let mut falls_seen = falls0;
        // (what it did over the last second, by phase, for a fall)
        let mut recent: std::collections::VecDeque<String> = Default::default();
        for _ in 0..(secs / DT) as u32 {
            let doing = g
                .windows
                .jobs
                .get(&key)
                .map_or("hunting".to_string(), |j| format!("{:?}", j.phase));
            recent.push_back(doing);
            if recent.len() > 60 {
                recent.pop_front();
            }
            g.step();
            let Some(now) = zombie_at(g, key) else {
                break;
            };
            z = now;
            let f = g.zombies[z].brain.as_ref().map_or(0, |b| b.falls);
            if f > falls_seen {
                falls_seen = f;
                let mut kinds: Vec<String> = recent.iter().cloned().collect();
                kinds.dedup();
                run.fell_in.push(kinds.join(">"));
            }
            let t = (g.tick - t0) as f32 * DT;
            if run.arrived.is_none() {
                let (cp, yaw, hx, hz) = g.outline(slot).unwrap();
                let at = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
                let l = yaw.inverse() * (at - cp);
                let off =
                    Vec3::new((l.x.abs() - hx).max(0.0), 0.0, (l.z.abs() - hz).max(0.0)).length();
                if off <= ENGAGE_DUMB {
                    run.arrived = Some(t);
                }
            }
            if run.bitten.is_none() && g.injured(0) {
                run.bitten = Some(t);
                break;
            }
        }
        for b in &g.windows.log[log0..] {
            let t = (b.tick - t0) as f32 * DT;
            run.first_blow.get_or_insert(t);
            run.speeds.push(b.speed);
            let id = match b.glass {
                Glass::Panel(i) => g.vehs[b.car].built.panels[i].id.clone(),
                Glass::Hull(i) => format!("hull {i}"),
            };
            if !run.struck.contains(&id) {
                run.struck.push(id);
            }
            if b.broke && run.broke.is_none() {
                run.broke = Some(t);
                run.blows_to_break = Some(b.blows);
            }
        }
        run.falls = zombie_at(g, key)
            .and_then(|z| g.zombies[z].brain.as_ref())
            .map_or(falls_seen, |b| b.falls)
            - falls0;
        run
    }

    /// The driver of a sedan at x = 1000 and a dumb zombie set down at place `case` of the
    /// measure's (`batch::places`): the game, the car, the zombie.
    pub(crate) fn at_the_driver(case: usize) -> (Game, usize, usize) {
        let (at, walk) = super::batch::places()[case];
        let mut g = far(1);
        let slot = at_wheel(&mut g, "sedan", Vec3::new(1000.0, 0.0, 0.0));
        let z = zombie_by(&mut g, slot, at, walk, false);
        (g, slot, z)
    }

    /// The places on the driver's side a test tries in turn (a zombie falls often at a car,
    /// and where one gets in in 30 s moves with any change to the town's bodies: one place
    /// alone broke in on one build and fell short on the next).
    pub(crate) const DRIVER_SIDE: [usize; 12] = [0, 1, 2, 3, 4, 5, 10, 11, 12, 13, 14, 15];

    /// D-101: a zombie at a sedan with its driver in it beats on the window nearest it: the
    /// glass cracks at the first blow (on the glass as drawn, for anyone who joins later, and
    /// told to the pages), breaks at the `pane_blows`th, and through it the zombie takes hold
    /// of the driver and bites. The first of the driver's side places where one does in 30 s.
    #[test]
    fn a_zombie_breaks_a_sedan_window_and_bites() {
        for case in DRIVER_SIDE {
            let (mut g, slot, z) = at_the_driver(case);
            let r = watch(&mut g, slot, z, 30.0);
            let cracks = g
                .events
                .iter()
                .filter(|e| e["k"] == "pane" && e["n"].as_u64().is_some_and(|n| n < 5))
                .count();
            let breaks = g
                .events
                .iter()
                .filter(|e| e["k"] == "tear" && e["blow"] == true)
                .count();
            println!(
                "WINDOWS a dumb zombie at place {case} by a sedan's driver: arrived {:?} s, first blow {:?} s, broke {:?} s at {:?} blows, bitten {:?} s; {cracks} cracks and {breaks} breaks told; falls {}; blows at {:?} m/s",
                r.arrived, r.first_blow, r.broke, r.blows_to_break, r.bitten, r.falls, r.speeds
            );
            let (Some(blow), Some(broke), Some(bitten)) = (r.first_blow, r.broke, r.bitten) else {
                continue;
            };
            assert!(blow < broke && broke < bitten);
            assert_eq!(r.blows_to_break, Some(PANE_BLOWS));
            assert!(cracks as u32 >= PANE_BLOWS - 1);
            assert!(breaks >= 1);
            assert!(r.speeds.iter().all(|v| *v >= BLOW_SPEED));
            return;
        }
        panic!("at none of the places did a zombie break in and bite in 30 s");
    }

    /// D-101: the cyber truck's glass is its body's and bulletproof: a zombie at its driver
    /// knocks on it (sparks), nothing breaks, nobody is bitten.
    #[test]
    fn the_cyber_truck_holds() {
        let mut g = far(1);
        let slot = at_wheel(&mut g, "cyber", Vec3::new(1000.0, 0.0, 0.0));
        let z = zombie_by(&mut g, slot, Vec3::new(3.0, 0.0, -0.1), 0, false);
        let r = watch(&mut g, slot, z, 30.0);
        let knocks = g.events.iter().filter(|e| e["k"] == "knock").count();
        let broke = g.events.iter().filter(|e| e["k"] == "tear").count();
        println!(
            "WINDOWS a zombie 3 m off a cyber truck's driver, 30 s: arrived {:?} s, {knocks} knocks (first at {:?} s), {broke} broken, bitten {:?}, falls {}",
            r.arrived, r.first_blow, r.bitten, r.falls
        );
        assert!(knocks >= 1, "it never knocked");
        assert!(broke == 0 && r.bitten.is_none() && !g.injured(0));
    }

    /// D-101: driving off shakes it off. The zombie has broken the window and is reaching in;
    /// the driver drives away: it lets go of the window, and he is not bitten.
    #[test]
    fn driving_off_shakes_it_off() {
        // the first of the driver's side places where it breaks the window in 30 s: driving
        // off, it lets go, he is not bitten, and it is left behind or dead (D-112: with the
        // 18-wheeler's bodies in the world the first to break was place 0, whose zombie the car
        // ran over pulling away: last seen 3.0 m from it, it died and left the list; with the
        // small and fast cars made at the first step, place 2 again)
        for case in DRIVER_SIDE {
            let (mut g, slot, z) = at_the_driver(case);
            let mut broke = None;
            for t in 0..(30.0 / DT) as u32 {
                g.step();
                if g.injured(0) {
                    break;
                }
                if g.windows.log.iter().any(|b| b.broke) {
                    broke = Some(t as f32 * DT);
                    break;
                }
            }
            if broke.is_none() {
                continue;
            }
            let key = g.zombies[z].body.parts[h::PELVIS];
            // the engine running (parked cars are off, D-96: as `enter_running`), into first
            // (off the gas) and away
            g.vehs[slot].ign.run = crate::ignition::Run::On;
            g.players[0].input.f = 0.0;
            for _ in 0..30 {
                if g.vehs[slot].gear >= 1 {
                    break;
                }
                g.players[0].input.ups += 1;
                g.step();
            }
            let (mut left, mut far_off) = (None, 0.0f32);
            for t in 0..(6.0 / DT) as u32 {
                g.players[0].input.f = 1.0;
                g.step();
                if left.is_none() && !g.windows.jobs.contains_key(&key) {
                    left = Some(t as f32 * DT);
                }
                let car = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
                if let Some(z) = zombie_at(&g, key) {
                    let at = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
                    far_off = car.with_y(0.0).distance(at.with_y(0.0));
                }
            }
            let speed = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            let dead = zombie_at(&g, key).is_none();
            println!(
                "WINDOWS driving off a zombie reaching in through the broken window (place {case}, broke at {broke:?} s): it let the window go {left:?} s after the gas, the car {far_off:.1} m from it 6 s on (or where it died: {dead}) at {:.1} km/h; bitten {}",
                speed * 3.6,
                g.injured(0)
            );
            assert!(left.is_some() && !g.injured(0) && (far_off > 5.0 || dead));
            return;
        }
        panic!("at none of the places did it break the window in 30 s");
    }

    /// D-101: out the other side. With the zombie beating on his window, the driver gets out
    /// on the car's other side, and walks away unbitten.
    #[test]
    fn out_the_other_side() {
        let (mut g, slot, z) = at_the_driver(0);
        let key = g.zombies[z].body.parts[h::PELVIS];
        let mut banging = false;
        for _ in 0..(10.0 / DT) as u32 {
            g.step();
            if g.windows
                .jobs
                .get(&key)
                .is_some_and(|j| j.phase == Phase::Bang)
            {
                banging = true;
                break;
            }
        }
        assert!(banging, "it never banged");
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        g.exit_vehicle(0);
        let feet = Vec3::from(
            g.world
                .character(g.players[0].character.expect("out"))
                .unwrap()
                .position(),
        );
        let side = (cr.inverse() * (feet - cp)).x;
        // and away from the car, straight out from its right side
        let away = (cr * -Vec3::X).with_y(0.0).normalize();
        g.players[0].input.yaw = (-away.x).atan2(-away.z);
        for _ in 0..(4.0 / DT) as u32 {
            g.players[0].input.f = 1.0;
            g.step();
        }
        let now = Vec3::from(
            g.world
                .character(g.players[0].character.expect("out"))
                .unwrap()
                .position(),
        );
        let gap = now.with_y(0.0).distance(
            zombie_at(&g, key)
                .map_or(Vec3::splat(f32::INFINITY), |z| {
                    State::read(&g.world, &g.zombies[z].body).pos[h::HEAD]
                })
                .with_y(0.0),
        );
        println!(
            "WINDOWS out of a sedan with a zombie at the driver's window: out on its {} side ({side:.2} m), 4 s on {gap:.1} m from the zombie, bitten {}",
            if side < 0.0 { "right" } else { "left" },
            g.injured(0)
        );
        assert!(side < -1.0 && !g.injured(0) && gap > 3.0);
    }

    /// A probe: one zombie 3 m off a sedan's driver's side, the panes as they are, a trace.
    #[test]
    #[ignore = "a probe: cargo test -p play --release window_probe -- --ignored --nocapture"]
    fn window_probe() {
        let model = std::env::var("WIN_MODEL").unwrap_or("sedan".into());
        let smart = std::env::var("WIN_SMART").is_ok_and(|v| v == "1");
        let at: Vec<f32> = std::env::var("WIN_AT")
            .unwrap_or("3,0,0.3".into())
            .split(',')
            .map(|x| x.parse().unwrap())
            .collect();
        let mut g = far(1);
        let slot = at_wheel(&mut g, &model, Vec3::new(1000.0, 0.0, 0.0));
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        println!("WIN chassis at {cp:?}, outline {:?}", g.outline(slot));
        for p in g.panes(slot) {
            let l = cr.inverse() * (p.c - cp);
            println!(
                "WIN pane {:?} local middle {:.2},{:.2},{:.2} n {:?} |u| {:.2} |v| {:.2} stand {:?} whole {}",
                p.glass,
                l.x,
                l.y,
                l.z,
                (cr.inverse() * p.n),
                p.u.length(),
                p.v.length(),
                cr.inverse() * (p.stand() - cp),
                p.whole
            );
        }
        for q in g.body_points(0) {
            let l = cr.inverse() * (q - cp);
            println!(
                "WIN driver point {:.2},{:.2},{:.2} (y over ground {:.2})",
                l.x, l.y, l.z, q.y
            );
        }
        let z = zombie_by(&mut g, slot, Vec3::new(at[0], at[1], at[2]), 0, smart);
        let key = g.zombies[z].body.parts[h::PELVIS];
        let t0 = g.tick;
        let mut last_phase = None;
        for _ in 0..(20.0 / DT) as u32 {
            g.step();
            let Some(z) = zombie_at(&g, key) else {
                break;
            };
            let job = g.windows.jobs.get(&key).map(|j| (j.phase, j.glass));
            let tt = (g.tick - t0) as f32 * DT;
            let dense = std::env::var("WIN_DENSE")
                .ok()
                .and_then(|v| {
                    let w: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    (w.len() == 2).then(|| tt >= w[0] && tt <= w[1])
                })
                .unwrap_or(false);
            let every = (g.tick - t0) % if dense { 3 } else { 30 } == 0;
            if job != last_phase || every {
                let s = State::read(&g.world, &g.zombies[z].body);
                let l = cr.inverse() * (s.pos[h::PELVIS] - cp);
                let br = g.zombies[z].brain.as_ref().unwrap();
                let f = cr.inverse() * (s.rot[h::CHEST] * Vec3::Z);
                println!(
                    "WIN t {:.2} job {job:?} pelvis local {:.2},{:.2} head y {:.2} want {:?} now {:?} facing local {:.2},{:.2} wish local {:?}",
                    (g.tick - t0) as f32 * DT,
                    l.x,
                    l.z,
                    s.pos[h::HEAD].y,
                    br.want,
                    br.now,
                    f.x,
                    f.z,
                    cr.inverse() * br.wish
                );
                last_phase = job;
            }
            if g.injured(0) {
                println!("WIN t {:.2} bitten", (g.tick - t0) as f32 * DT);
                break;
            }
        }
        for b in &g.windows.log {
            println!(
                "WIN blow t {:.2} {:?} {:.2} m/s, {} blows, broke {}",
                (b.tick - t0) as f32 * DT,
                b.glass,
                b.speed,
                b.blows,
                b.broke
            );
        }
        let t: Vec<String> = g
            .windows
            .touches
            .iter()
            .map(|(k, v)| format!("{:.2}s {v:.2}", (k - t0) as f32 * DT))
            .collect();
        println!("WIN touches {}", t.join(", "));
        println!(
            "WIN falls {:?}",
            zombie_at(&g, key).and_then(|z| g.zombies[z].brain.as_ref().map(|b| b.falls))
        );
    }
}

#[cfg(test)]
mod batch {
    use super::tests::*;
    use super::*;

    /// The places a zombie is set down from in the measures: in the car's frame (x its left,
    /// the driver's side; z its nose), and the walk.
    pub(crate) fn places() -> Vec<(Vec3, usize)> {
        let mut out = Vec::new();
        for walk in 0..2 {
            for at in [
                // the driver's side
                Vec3::new(3.0, 0.0, -1.0),
                Vec3::new(3.0, 0.0, 0.0),
                Vec3::new(3.0, 0.0, 1.0),
                Vec3::new(2.5, 0.0, -2.8),
                Vec3::new(2.5, 0.0, 2.8),
                Vec3::new(3.5, 0.0, -0.4),
                // the other side, ahead and behind
                Vec3::new(-3.0, 0.0, 0.0),
                Vec3::new(-3.0, 0.0, -1.0),
                Vec3::new(0.5, 0.0, 4.5),
                Vec3::new(0.5, 0.0, -4.8),
            ] {
                out.push((at, walk));
            }
        }
        out
    }

    /// D-101's reach-in measure: as `window_bite_measured`, the glass behind the driver's door
    /// broken first (`WIN_BREAK`: the panels to break, by id, comma-separated), at the twelve
    /// places on the driver's side (`WIN_CASES` picks), `WIN_SECS` (25): when it reached the car
    /// and when it bit, the part bitten, its falls; a line each.
    #[test]
    #[ignore = "a measure: cargo test -p play --release window_reach_measured -- --ignored --nocapture"]
    fn window_reach_measured() {
        let smart = std::env::var("WIN_SMART").is_ok_and(|v| v == "1");
        let secs: f32 = std::env::var("WIN_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(25.0);
        let breaks: Vec<String> = std::env::var("WIN_BREAK")
            .unwrap_or("windscreen_rl".into())
            .split(',')
            .map(|x| x.trim().to_string())
            .collect();
        let all = places();
        let cases: Vec<usize> = std::env::var("WIN_CASES")
            .ok()
            .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_else(|| vec![0, 1, 2, 3, 4, 5, 10, 11, 12, 13, 14, 15]);
        for c in cases {
            let (at, walk) = all[c];
            let mut g = far(1);
            let slot = at_wheel(&mut g, "sedan", Vec3::new(1000.0, 0.0, 0.0));
            for id in &breaks {
                if let Some(i) = g.vehs[slot].built.panels.iter().position(|p| &p.id == id) {
                    let at = pose(&g.world, g.vehs[slot].built.panels[i].body)
                        .map_or(Vec3::ZERO, |p| p.0);
                    g.shatter(slot, i, at, json!({}));
                }
            }
            let z = zombie_by(&mut g, slot, at, walk, smart);
            g.events.clear();
            // (the reach as it goes, per tick at the broken window: the nearest a fist came to a
            // point of him with the point clear, and with its arm in clear too; its head's
            // nearest, clear; the part it reached for)
            let key = g.zombies[z].body.parts[h::PELVIS];
            let (mut fist_pt, mut fist_arm, mut head_pt) = (f32::MAX, f32::MAX, f32::MAX);
            let mut aims: Vec<usize> = Vec::new();
            let (mut reach_ticks, mut held_ticks, mut streak, mut best_streak) =
                (0u32, 0u32, 0u32, 0u32);
            let grab = g.settings.get(settings::K::GrabRange);
            let r = {
                let t0 = g.tick;
                let mut r = Run::default();
                for _ in 0..(secs / DT) as u32 {
                    g.step();
                    let Some(zi) = zombie_at(&g, key) else { break };
                    if g.injured(0) {
                        r.bitten = Some((g.tick - t0) as f32 * DT);
                        break;
                    }
                    let Some(job) = g.windows.jobs.get(&key).cloned() else {
                        continue;
                    };
                    if job.phase != Phase::Reach {
                        continue;
                    }
                    reach_ticks += 1;
                    let holding = g.pvp.get(&g.players[0].id).is_some_and(|h| h.held > 0.0);
                    if g.reached_in(slot, 0, grab, holding) {
                        held_ticks += 1;
                        streak += 1;
                        best_streak = best_streak.max(streak);
                    } else {
                        streak = 0;
                    }
                    let pts = g.body_points(0);
                    let st = State::read(&g.world, &g.zombies[zi].body);
                    let spec = g.zombies[zi].body.spec.clone();
                    for (u, f) in [
                        (h::UPPER_ARM_L, h::FOREARM_L),
                        (h::UPPER_ARM_R, h::FOREARM_R),
                    ] {
                        let a = arm_now(&st, &spec, u, f);
                        let clear_arm = !g.reach_blocked(slot, a.shoulder, a.fist);
                        for p in &pts {
                            if g.reach_clear(slot, 0, a.fist, *p) {
                                let d = p.distance(a.fist);
                                fist_pt = fist_pt.min(d);
                                if clear_arm {
                                    fist_arm = fist_arm.min(d);
                                }
                            }
                        }
                    }
                    for p in &pts {
                        if g.reach_clear(slot, 0, st.pos[h::HEAD], *p) {
                            head_pt = head_pt.min(p.distance(st.pos[h::HEAD]));
                        }
                    }
                    let panes = g.panes(slot);
                    if let Some(pane) = panes.iter().find(|p| p.glass == job.glass) {
                        if let Some(i) = job.aim.filter(|_| pane.whole == false) {
                            if !aims.contains(&i) {
                                aims.push(i);
                            }
                        }
                    }
                }
                r
            };
            println!(
                "WINR case {c} reach: {:.2} s reaching in, in reach of him {:.2} s of it (longest {:.2} s); fist to him {fist_pt:.2} m, with its arm in clear {fist_arm:.2} m, head {head_pt:.2} m; reached for points {aims:?}",
                reach_ticks as f32 * DT,
                held_ticks as f32 * DT,
                best_streak as f32 * DT
            );
            let parts: Vec<String> = g
                .events
                .iter()
                .filter(|e| e["k"] == "chomp")
                .filter_map(|e| e["part"].as_str().map(str::to_string))
                .collect();
            println!(
                "WINR case {c} at {:.1},{:.1} walk {walk}: bitten {:?} at {:?}",
                at.x,
                at.z,
                r.bitten,
                parts.first()
            );
        }
    }

    /// D-101's measure: a zombie set down at each of `places` (twice ten) beside a sedan with
    /// its driver in it, dumb or smart (`WIN_SMART=1`), for `WIN_SECS` (40): when it reached
    /// the car, its first blow, the window broken and the blows it took, the first bite, its
    /// falls; a line each. `WIN_CASES` picks places (indices, comma-separated), `WIN_MODEL`
    /// another car, `WIN_STAND=1` stands it at the window (its idle) instead of walking on.
    #[test]
    #[ignore = "a measure: cargo test -p play --release window_bite_measured -- --ignored --nocapture"]
    fn window_bite_measured() {
        let model = std::env::var("WIN_MODEL").unwrap_or("sedan".into());
        let smart = std::env::var("WIN_SMART").is_ok_and(|v| v == "1");
        let secs: f32 = std::env::var("WIN_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(25.0);
        let all = places();
        let cases: Vec<usize> = std::env::var("WIN_CASES")
            .ok()
            .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_else(|| (0..all.len()).collect());
        for c in cases {
            let (at, walk) = all[c];
            let mut g = far(1);
            let slot = at_wheel(&mut g, &model, Vec3::new(1000.0, 0.0, 0.0));
            let z = zombie_by(&mut g, slot, at, walk, smart);
            g.windows.arms_off = std::env::var("WIN_ARMS_OFF").is_ok_and(|v| v == "1");
            g.windows.stand = std::env::var("WIN_STAND").is_ok_and(|v| v == "1");
            let touches0 = g.windows.touches.len();
            let r = watch(&mut g, slot, z, secs);
            let slow = g.windows.touches[touches0..]
                .iter()
                .filter(|t| t.1 < BLOW_SPEED)
                .count();
            println!("WINB case {c} touches under the blow's speed {slow}");
            println!(
                "WINB case {c} at {:.1},{:.1} walk {walk}: arrived {:?} first blow {:?} broke {:?} ({:?} blows) bitten {:?} falls {} {:?} struck {:?} speeds {:?}",
                at.x,
                at.z,
                r.arrived,
                r.first_blow,
                r.broke,
                r.blows_to_break,
                r.bitten,
                r.falls,
                r.fell_in,
                r.struck,
                r.speeds
                    .iter()
                    .map(|v| (v * 10.0).round() / 10.0)
                    .collect::<Vec<_>>()
            );
        }
    }
}
