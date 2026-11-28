//! A zombie puts a limb back on (D-206; the owner, Q49, 2026-11-14: "a zombie can pick up any limb
//! lying around, not only its own"; "the limb reattaches immediately when held to the stump"; "smart
//! zombies do it on purpose, dumb ones when they come across one"; "proceed with the rest",
//! 2026-11-23).
//!
//! - **Who.** A zombie that has lost a limb and still has a whole arm to pick one up with: in the
//!   game that is a crawler (a city zombie that loses an arm or a leg crawls, D-55), on the ground
//!   where the limbs lie. One on its feet (the strong zombie walks on without an arm) does not bend
//!   to the floor for one: leaning far, zombies fall (D-185's lunge).
//! - **What fits** (`stumps`, `piece_top`): a severed piece of a creature (never a dead player's,
//!   `Game::creature_piece`) whose top part is the very part the zombie has lost first down that
//!   limb, on the same side: a whole arm to a shoulder, a forearm to an elbow, a leg to a hip, a shin
//!   with its foot to a knee, a foot to an ankle (`Socket::Joint`); or, where the sword cut through a
//!   bone (D-199), the far side of a cut through that same bone (`Socket::Cut`). Whose it was does
//!   not matter: another zombie's, a bigger one's, a dead one's, rotting where it lay. An arm does
//!   not fit a hip, a forearm not a shoulder. Either arm fits either shoulder (the owner,
//!   2026-11-27: "either arm fine"): an arm from the other side goes on turned half round about the
//!   body's forward axis (`mirror_of`, `TURN`), the same rigid arm with its elbow bending the way
//!   that side's does, never a mirror image of it; a leg fits only its own side.
//! - **Finding one.** A smart zombie looks every `LOOK_EVERY` ticks for one it can see (a clear line
//!   from its head, `Game::sees_point`) within `SEE_FAR` m, and crawls to it (its brain's wish, D-03)
//!   unless someone it sees is within `PLAYER_FIRST` m. A dumb one takes only one that comes within
//!   its free hand's reach as it goes, and then crawls up beside it (`DUMB_SEEK` s at most).
//! - **Picking it up** (`Phase::Reach`): the crawl lets go of the body and its pose is held on its
//!   own motors while the free arm reaches for the piece (a two-bone reach, `reach_arm`), the near
//!   end of its top part (never nearer its shoulder than `HAND_LEAST`, nor begun with the piece
//!   under its shoulder, nearer than `REACH_LEAST`: an elbow folded to its limit holds still); a hand
//!   that touches it holds it on a spring at that point (grippy hands'
//!   spring, D-185's second addition: `bite::HAND_K`, `HAND_C`, at most `HAND_MOST`, let go past
//!   `HAND_BREAK`), the piece pulled one way and the hand the other.
//! - **Holding it to the stump** (`Phase::Bring`): the arm carries the hand so the piece's cut end
//!   goes to the stump, the arm's own pull on it (`pull_to_stump`, at most `PULL_MOST`, the same
//!   back on the body). Holding a leg its trunk curls to that side on its abdomen's and chest's
//!   motors (`CURL_ABDOMEN`, `CURL_CHEST`), its shoulder brought down toward its hip. Within `JOIN` m (a cut through a bone also turned within `ALIGN` of it) it
//!   takes at once (`Game::put_on`): the zombie's ragdoll is made again with the limb's parts as its
//!   own, so the joint at the stump is the body's own joint there in the solver, with the body's own
//!   limits, posed where the piece is (turned into those limits if it was held past them) and moving
//!   with the stump; a bone cut through is whole again. The limb keeps what it was: its shape, its
//!   mass, its muscle, its mesh and its colour. Then the brain is the one its body now calls for: a
//!   whole zombie gets up and walks, grips and bites as it did; one still missing a limb crawls on.
//!   It can be cut off again like any limb. A leg put back stops the bleeding a cut through it
//!   started (D-199's addition).
//! - **The arm's reach** (`reach_within`, D-206's addition): its shoulder's and elbow's turns are
//!   searched within their limits as Jolt reads them, clear of its own trunk and head, its elbow,
//!   hand and the piece held off the floor, at the end and on the way there; an arm whose straight
//!   way to the stump passes through its head is carried over the head first; holding a forearm for
//!   an elbow whose upper arm is still on, that upper arm comes forward beside its head to meet it.
//! - **Giving up**: not there in `SEEK_MOST` s, not in hand in `REACH_MOST` s, not on in
//!   `BRING_MOST` s, or the piece pulled from its hand: it leaves that piece for `GIVE_UP_FOR` s.

use super::*;

/// A smart zombie sees a limb this far (m).
pub(crate) const SEE_FAR: f32 = 10.0;
/// Someone it sees within this (m), a smart zombie goes for them rather than a limb.
pub(crate) const PLAYER_FIRST: f32 = 2.5;
/// How often each zombie looks for a limb (ticks).
pub(crate) const LOOK_EVERY: u64 = 15;
/// The piece's cut end within this of the stump (m), it takes. The stump's joint lies inside the
/// body (the chest's, the pelvis's shape round it), which a limb not yet joined collides with: held
/// pressed to the shoulder, the cut end came no nearer than 0.13 to 0.22 m (`reattach_fetch_probe`'s
/// trace and the film, D-206).
pub(crate) const JOIN: f32 = 0.22;
/// A piece is carried to the stump's face: this far out from its joint (m).
const FACE: f32 = 0.1;
/// A bone cut through takes only with the two sides' axes within this (degrees).
pub(crate) const ALIGN: f32 = 45.0;
/// Its free shoulder within this share of its arm's length of the piece's grip, it reaches.
const REACH_SHARE: f32 = 0.8;
/// Give up: not at it, not in hand, not on in this long (s); then that piece is left for
/// `GIVE_UP_FOR` s.
pub(crate) const SEEK_MOST: f32 = 40.0;
pub(crate) const REACH_MOST: f32 = 2.5;
/// One whose hand is not on it in `REACH_MOST` s crawls on toward it and tries again, at most this
/// many times.
pub(crate) const TRIES: u32 = 3;
pub(crate) const BRING_MOST: f32 = 8.0;
/// A dumb one that came across a piece crawls up beside it for at most this long (s), never
/// farther than this past its reach (m).
pub(crate) const DUMB_SEEK: f32 = 8.0;
const DUMB_NEAR: f32 = 1.0;
/// A piece nearer its shoulder than this across the ground (m) is too near to reach: an elbow folds
/// at most 2.45 rad, which puts the hand no nearer than about 0.24 m (a dumb one had crawled onto
/// the arm in its way and held its forearm folded at its limit, still, for 2.5 s a try). It crawls
/// off `BACK_OFF` m farther and comes at it again.
const REACH_LEAST: f32 = 0.3;
const BACK_OFF: f32 = 0.3;
/// A reaching hand is sent no nearer its shoulder than this (m): nearer, the elbow folds to its
/// 2.45 rad and the forearm lies still on the ground.
const HAND_LEAST: f32 = 0.33;
pub(crate) const GIVE_UP_FOR: f32 = 8.0;
/// Where a piece is looked at and gone to: this share of its top part's kept length from its cut
/// end.
const GRIP_AT: f32 = 0.35;
/// The arm's pull of a held piece to its stump (`Game::pull_to_stump`): N a metre off, at most
/// N.
const PULL_K: f32 = 400.0;
const PULL_MOST: f32 = 120.0;

/// The arm's pull on (`PLAY_REATTACH_PULL`: unset or 1 on, 0 off).
pub(crate) fn pull_on() -> bool {
    std::env::var("PLAY_REATTACH_PULL").map_or(true, |v| v.trim() != "0")
}

/// A smart one crawls so its chest lies this far from the piece (m), the piece on its free side,
/// and reaches once it is to that side (the cosine of the way to it from its shoulder against the
/// way out of it at least `BESIDE`).
const SIDE_OFF: f32 = 0.4;
/// A hand's grip on a piece keeps its turn too: a torque of this much a radian off (N·m), damped
/// (N·m·s), at most `GRIP_TURN_MOST` (N·m).
const GRIP_TURN_K: f32 = 20.0;
/// A hand takes hold of a piece whose surface is within this of its forearm's end's (m): the bite's
/// contact and the hand itself, which the model draws past the forearm's capsule.
const GRAB: f32 = 0.08;
/// Reaching for a piece the hand goes this far over it (m) until within `ABOVE_NEAR` of it across
/// the ground, then down onto it.
const ABOVE: f32 = 0.15;
const ABOVE_NEAR: f32 = 0.07;
const GRIP_TURN_C: f32 = 1.0;
const GRIP_TURN_MOST: f32 = 12.0;
const BESIDE: f32 = 0.75;
/// Holding a leg, its trunk curls to the stump's side: the abdomen's and the chest's sideways bend
/// (radians, within their joints' 0.4 and 0.3), eased in over `CURL_IN` s. Off with
/// `PLAY_REATTACH_CURL=0`.
const CURL_ABDOMEN: f32 = 0.38;
const CURL_CHEST: f32 = 0.28;
const CURL_IN: f32 = 0.6;

/// The reach searched within the arm's joints' limits (`reach_within`; `PLAY_REATTACH_IK=0` for the
/// free reach held to them afterwards, as first built).
fn ik_on() -> bool {
    std::env::var("PLAY_REATTACH_IK").map_or(true, |v| v.trim() != "0")
}

fn curl_on() -> bool {
    std::env::var("PLAY_REATTACH_CURL").map_or(true, |v| v.trim() != "0")
}

/// A leg is fetched lying beside its hips: its chest crawls to `HIP_BACK` m past the piece and
/// `HIP_ASIDE` m to the side of it away from its free hand.
const HIP_BACK: f32 = 0.4;
const HIP_ASIDE: f32 = 0.25;

/// A stump's kind: a whole part off at its joint, or a bone cut through by the sword.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Socket {
    Joint,
    Cut,
}

/// What a zombie has lost first down one limb: the part, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stump {
    pub(crate) part: usize,
    pub(crate) socket: Socket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Crawling to it (a smart one).
    Seek,
    /// Its free arm reaching for it.
    Reach,
    /// Holding it, its cut end carried to the stump.
    Bring,
}

/// One zombie at one piece.
#[derive(Clone, Debug)]
pub(crate) struct Job {
    pub(crate) serial: u64,
    pub(crate) smart: bool,
    pub(crate) phase: Phase,
    /// The piece by its top part's body, which part that is (the piece's), the part it goes on as
    /// (the zombie's: the other side's for an arm from the other side), and the stump's kind.
    pub(crate) piece: BodyId,
    pub(crate) top: usize,
    pub(crate) stump: usize,
    pub(crate) socket: Socket,
    /// The forearm whose hand picks it up.
    pub(crate) hand: usize,
    /// Ticks: the job began, the phase began.
    pub(crate) began: u64,
    pub(crate) since: u64,
    /// Where it holds the piece, in its top part's frame, and the piece's turn against its forearm
    /// as it took hold (a hand's grip keeps it).
    pub(crate) held: Option<Vec3>,
    pub(crate) grip_turn: Quat,
    /// The pose kept while its arm works: each part's turn against its parent's.
    pub(crate) rel: Vec<Quat>,
    /// Where it is going (a smart one crawling to it).
    pub(crate) goal: Vec3,
    /// Reaches tried.
    pub(crate) tries: u32,
}

/// One limb put back on, for the measures.
#[derive(Clone, Debug)]
pub(crate) struct Done {
    pub(crate) tick: u64,
    pub(crate) serial: u64,
    pub(crate) smart: bool,
    pub(crate) part: usize,
    pub(crate) socket: Socket,
    /// Not its own: another body's.
    pub(crate) foreign: bool,
    /// From the job's start, and from the piece in hand (s).
    pub(crate) secs: f32,
    pub(crate) held_secs: f32,
    /// The cut end's gap to the stump as it took (m).
    pub(crate) gap: f32,
}

#[derive(Default)]
pub(crate) struct Reattach {
    pub(crate) jobs: Vec<Job>,
    /// Pieces a zombie gave up on: its serial, the piece, until when (tick).
    pub(crate) left: Vec<(u64, BodyId, u64)>,
    /// Off: nobody puts a limb back on (a measure's comparison).
    pub(crate) off: bool,
    pub(crate) done: Vec<Done>,
    /// Counted: jobs begun, pieces taken in hand, jobs given up (by phase: seek, reach, bring),
    /// pieces pulled from a hand.
    pub(crate) begun: u64,
    pub(crate) gripped: u64,
    pub(crate) gave_up: [u64; 3],
    pub(crate) dropped: u64,
    /// The film's scene (`PLAY_REATTACH_DEMO`): when it was set, the crawler's serial.
    pub(crate) demo: Option<(u64, u64)>,
    demo_first: Option<u64>,
    /// For the measures: the thread's CPU time in `reattach_tick` (ns) and ticks counted.
    #[cfg(test)]
    pub(crate) cost_ns: u64,
    #[cfg(test)]
    pub(crate) cost_ticks: u64,
}

/// The limbs, each from its top: the arms, the legs.
const LIMBS: [&[usize]; 4] = [
    &[h::UPPER_ARM_L, h::FOREARM_L],
    &[h::UPPER_ARM_R, h::FOREARM_R],
    &[h::THIGH_L, h::SHIN_L, h::FOOT_L],
    &[h::THIGH_R, h::SHIN_R, h::FOOT_R],
];

fn parent(i: usize) -> Option<usize> {
    h::PARTS[i].parent.map(|p| p as usize)
}

/// Whether part `i` is `top` or hangs from it.
fn under(mut i: usize, top: usize) -> bool {
    loop {
        if i == top {
            return true;
        }
        match parent(i) {
            Some(p) => i = p,
            None => return false,
        }
    }
}

/// Whether part `i` of `spec` still has its own joint end (no cut has taken it).
fn keeps_joint(spec: &h::Spec, i: usize) -> bool {
    let j = slice::joint_local(spec, i);
    spec.parts[i]
        .trim
        .iter()
        .all(|t| Vec3::new(t[0], t[1], t[2]).dot(j) <= t[3] + 1e-4)
}

/// What a body has lost first down each limb whose parent is whole (a trunk cut through has no
/// stump to fit).
pub(crate) fn stumps(spec: &h::Spec) -> Vec<Stump> {
    let mut out = Vec::new();
    for limb in LIMBS {
        let Some(&part) = limb.iter().find(|&&i| spec.parts[i].lost()) else {
            continue;
        };
        // (a limb's top whose trunk part is cut through: nothing to fit it to)
        if parent(part).is_some_and(|p| spec.parts[p].lost()) {
            continue;
        }
        out.push(Stump {
            part,
            socket: if spec.parts[part].cut {
                Socket::Joint
            } else {
                Socket::Cut
            },
        });
    }
    out
}

/// A severed piece's top part and the end it would go on by, when it is one limb (or the far side
/// of a limb cut through) and nothing else: none for a head, a trunk, a body missing a part.
pub(crate) fn piece_top(spec: &h::Spec) -> Option<(usize, Socket)> {
    let live: Vec<usize> = (0..h::PART_COUNT).filter(|&i| !spec.parts[i].cut).collect();
    let tops: Vec<usize> = live
        .iter()
        .copied()
        .filter(|&i| parent(i).is_none_or(|p| spec.parts[p].cut))
        .collect();
    let [top] = tops[..] else {
        return None;
    };
    if !LIMBS.iter().any(|l| l.contains(&top)) || !live.iter().all(|&i| under(i, top)) {
        return None;
    }
    Some((
        top,
        if keeps_joint(spec, top) {
            Socket::Joint
        } else {
            Socket::Cut
        },
    ))
}

/// Whether part `i` is an arm's.
fn is_arm(i: usize) -> bool {
    matches!(
        i,
        h::UPPER_ARM_L | h::FOREARM_L | h::UPPER_ARM_R | h::FOREARM_R
    )
}

/// The same part on the other side (an arm's or a leg's), the trunk's and the head's itself.
pub(crate) fn mirror_of(i: usize) -> usize {
    match i {
        h::UPPER_ARM_L => h::UPPER_ARM_R,
        h::UPPER_ARM_R => h::UPPER_ARM_L,
        h::FOREARM_L => h::FOREARM_R,
        h::FOREARM_R => h::FOREARM_L,
        h::THIGH_L => h::THIGH_R,
        h::THIGH_R => h::THIGH_L,
        h::SHIN_L => h::SHIN_R,
        h::SHIN_R => h::SHIN_L,
        h::FOOT_L => h::FOOT_R,
        h::FOOT_R => h::FOOT_L,
        i => i,
    }
}

/// Whether a piece whose top is `top` goes on a stump of part `stump`: the same part, or an arm's
/// the other side's ("either arm fine").
pub(crate) fn fits(top: usize, stump: usize) -> bool {
    top == stump || (is_arm(top) && mirror_of(top) == stump)
}

/// An arm put on the other side is turned half round about the forward axis (Z, in the body's frame
/// and in every arm part's own, whose bind turn is about Z too): out to that side, its elbow's
/// hinge on that side's axis (the left's -Y is the right's +Y).
const TURN: Quat = Quat::from_xyzw(0.0, 0.0, 1.0, 0.0);

/// The arm whose hand can pick a piece up: both its parts whole (the left first).
pub(crate) fn free_hand(spec: &h::Spec) -> Option<usize> {
    [h::FOREARM_L, h::FOREARM_R]
        .into_iter()
        .find(|&f| !spec.parts[f].lost() && !spec.parts[f - 1].lost())
}

/// The end of part `i`'s kept stretch along its axis nearer its joint (`near`) or farther, in its
/// own frame.
fn end_of(spec: &h::Spec, i: usize, near: bool) -> Vec3 {
    let (lo, hi) = spec.parts[i].span();
    let jy = slice::joint_local(spec, i).y;
    let lo_near = (jy - lo).abs() <= (jy - hi).abs();
    Vec3::new(0.0, if lo_near == near { lo } else { hi }, 0.0)
}

/// `child` (a world turn) against `parent`'s, turned into part `i`'s joint's limits.
fn within_limits(parent_rot: Quat, child_rot: Quat, i: usize) -> Quat {
    let Some(p) = parent(i) else {
        return child_rot;
    };
    let bind_rel = h::bind_rotation(p).inverse() * h::bind_rotation(i);
    let rel = parent_rot.inverse() * child_rot * bind_rel.inverse();
    let v = rel.to_scaled_axis();
    let fixed = match h::joint_kind(i) {
        Some(h::JointKind::Hinge { axis, min, max }) => {
            let local = (h::bind_rotation(p).inverse() * axis).normalize();
            Quat::from_axis_angle(local, v.dot(local).clamp(min, max))
        }
        Some(h::JointKind::Free { bounds }) => Quat::from_scaled_axis(Vec3::new(
            v.x.clamp(bounds[0].0, bounds[0].1),
            v.y.clamp(bounds[1].0, bounds[1].1),
            v.z.clamp(bounds[2].0, bounds[2].1),
        )),
        None => rel,
    };
    (parent_rot * fixed * bind_rel).normalize()
}

/// An arm's wanted turns (`want`) set to put its hand at `target`: its upper arm from `shoulder` to
/// an elbow placed by the two lengths it has (`elbow`, `hand` where they are now), bent toward
/// `pole`, and its forearm from there to the target (as far as the arm reaches).
#[allow(clippy::too_many_arguments)]
pub(crate) fn reach_arm(
    want: &mut [Quat],
    s: &State,
    fore: usize,
    shoulder: Vec3,
    elbow: Vec3,
    hand: Vec3,
    target: Vec3,
    pole: Vec3,
) {
    let upper = fore - 1;
    let (a, b) = ((elbow - shoulder).length(), (hand - elbow).length());
    if a < 1e-3 || b < 1e-3 {
        return;
    }
    let to = target - shoulder;
    let d = to.length().clamp(0.05, (a + b) * 0.999);
    let u = to.normalize_or(Vec3::NEG_Y);
    let cos_a = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();
    let side = pole - u * pole.dot(u);
    let v = side.normalize_or(u.any_orthonormal_vector());
    let e = shoulder + (u * cos_a + v * sin_a) * a;
    let t = shoulder + u * d;
    // the upper arm along the shoulder to the elbow and turned about itself so the elbow's hinge
    // bends in the plane of the reach (the elbow bends one way only, about its own axis)
    let up_local = (s.rot[upper].inverse() * (elbow - shoulder)).normalize_or_zero();
    let Some(h::JointKind::Hinge { axis, .. }) = h::joint_kind(fore) else {
        return;
    };
    let hinge_local = (h::bind_rotation(upper).inverse() * axis).normalize();
    let (ud, fd) = (
        (e - shoulder).normalize_or_zero(),
        (t - e).normalize_or_zero(),
    );
    let bend = ud.cross(fd);
    let a = if bend.length() > 1e-3 {
        bend.normalize()
    } else {
        let now = s.rot[upper] * hinge_local;
        (now - ud * now.dot(ud)).normalize_or(ud.any_orthonormal_vector())
    };
    let frame = |x: Vec3, y: Vec3| {
        let y = (y - x * y.dot(x)).normalize_or(x.any_orthonormal_vector());
        glam::Mat3::from_cols(x, y, x.cross(y))
    };
    let (bl, bw) = (frame(up_local, hinge_local), frame(ud, a));
    let turn = Quat::from_mat3(&(bw * bl.transpose())).normalize();
    want[upper] = turn;
    let straight = turn * (h::bind_rotation(upper).inverse() * h::bind_rotation(fore));
    let angle = ud.dot(fd).clamp(-1.0, 1.0).acos();
    want[fore] = (Quat::from_axis_angle(a, angle) * straight).normalize();
    let _ = hand;
}

/// How far a reach within the joints' limits may put a part under the floor before it costs (m):
/// a forearm's thickness.
const IK_FLOOR: f32 = 0.05;
/// What a reach's turns away from the arm's pose now cost against its tip's miss (m² a rad²): of
/// two reaches as near, the one nearer its pose.
const IK_STAY: f32 = 0.004;

/// A reach keeps this clear of its own trunk and head (m): the forearm, the elbow and the piece held
/// (but for its cut end, `HELD_END`). Ways round where the held arm was pushed into the chest or
/// under the hips stalled there (`reattach_fetch_probe`'s ways 4 and 5, D-206's addition).
const IK_CLEAR: f32 = 0.03;
/// A stump on an arm whose upper arm is still on is brought forward along the body, this share of
/// the way in toward its middle (D-206's addition: the forearm held to an elbow lying back by its
/// hips had stalled 0.24 m off it, pressed against its own hips).
const STUMP_IN: f32 = 0.3;

/// The upper arm a stump is on, when it is still on: an elbow's (a forearm off at its joint), or a
/// bone cut through in the upper arm or the forearm.
fn stump_upper(spec: &h::Spec, stump: usize, socket: Socket) -> Option<usize> {
    let upper = match (stump, socket) {
        (h::FOREARM_L, _) | (h::UPPER_ARM_L, Socket::Cut) => h::UPPER_ARM_L,
        (h::FOREARM_R, _) | (h::UPPER_ARM_R, Socket::Cut) => h::UPPER_ARM_R,
        _ => return None,
    };
    (!spec.parts[upper].cut).then_some(upper)
}

/// Upper arm `upper`'s world turn `u` held to its shoulder's limits as Jolt reads them (`ArmFk`).
fn shoulder_within(chest: Quat, upper: usize, u: Quat) -> Quat {
    let Some(h::JointKind::Hinge { axis, min, max }) = h::joint_kind(upper + 1) else {
        return u;
    };
    let (frame, b) = shoulder_joint(upper);
    let p = h::CHEST;
    let fk = ArmFk {
        chest,
        shoulder: Vec3::ZERO,
        frame: h::bind_rotation(p).inverse() * frame,
        bind_u: h::bind_rotation(p).inverse() * h::bind_rotation(upper),
        bind_f: h::bind_rotation(upper).inverse() * h::bind_rotation(upper + 1),
        hinge: (h::bind_rotation(upper).inverse() * axis).normalize(),
        elbow_in_upper: Vec3::ZERO,
        hand_in_fore: Vec3::ZERO,
        tip_in_fore: Vec3::ZERO,
        bounds: [b[0], b[1], b[2], (min, max)],
    };
    let q = fk.read(u, u * fk.bind_f);
    fk.turns(q).0
}

/// An arm carried to its stump goes over the head when its straight way passes nearer the head
/// than this (m, past both thicknesses), its cut end this far over the head's top (m).
const OVER_CLEAR: f32 = 0.05;
const OVER_UP: f32 = 0.2;
/// A reach's way from the pose now is looked at in this many steps.
const IK_WAY: usize = 5;
/// The held piece's cut end left out of that (m): it goes to the stump, on the chest or the hips.
const HELD_END: f32 = 0.1;

/// What a reach keeps clear of: the floor under it, its own trunk's and head's capsules (ends,
/// radius), the piece it holds (its capsule, short of the cut end) and its forearm's thickness.
struct Around {
    floor: f32,
    trunk: Vec<(Vec3, Vec3, f32)>,
    held: Option<(Vec3, Vec3, f32)>,
    arm_r: f32,
}

/// The turns of an arm on its shoulder and its elbow as Jolt's joints read them (`p`: the
/// shoulder's twist about the arm and its pyramid's two swings, in its joint's own frame, then the
/// elbow's bend), and where they put its elbow, its hand and its tip.
struct ArmFk {
    chest: Quat,
    shoulder: Vec3,
    /// The shoulder joint's frame (twist axis X, plane axis Y) in the chest's bind frame.
    frame: Quat,
    bind_u: Quat,
    bind_f: Quat,
    hinge: Vec3,
    elbow_in_upper: Vec3,
    hand_in_fore: Vec3,
    tip_in_fore: Vec3,
    /// Twist, swing about the plane axis, swing about their cross; the elbow's bend.
    bounds: [(f32, f32); 4],
}

impl ArmFk {
    /// The upper arm's and the forearm's turns in the world for `p`: Jolt's swing then twist
    /// (`SwingTwistConstraintPart`: q = swing * twist, the pyramid's swings 2 atan2(q.y, q.w) and
    /// 2 atan2(q.z, q.w)).
    fn turns(&self, p: [f32; 4]) -> (Quat, Quat) {
        let (sy, cy) = (p[1] * 0.5).sin_cos();
        let (sz, cz) = (p[2] * 0.5).sin_cos();
        let swing = Quat::from_xyzw(0.0, sy * cz, cy * sz, cy * cz).normalize();
        let q = swing * Quat::from_rotation_x(p[0]);
        let rel = self.frame * q * self.frame.inverse();
        let u = (self.chest * rel * self.bind_u).normalize();
        let f = (u * Quat::from_axis_angle(self.hinge, p[3]) * self.bind_f).normalize();
        (u, f)
    }

    /// `turns`' four numbers for a pair of world turns.
    fn read(&self, u: Quat, f: Quat) -> [f32; 4] {
        let rel = (self.chest.inverse() * u * self.bind_u.inverse()).normalize();
        let mut q = (self.frame.inverse() * rel * self.frame).normalize();
        if q.w < 0.0 {
            q = -q;
        }
        let twist = Quat::from_xyzw(q.x, 0.0, 0.0, q.w).normalize();
        let swing = (q * twist.inverse()).normalize();
        let rf = (u.inverse() * f * self.bind_f.inverse()).normalize();
        self.clamp([
            2.0 * twist.x.atan2(twist.w),
            2.0 * swing.y.atan2(swing.w),
            2.0 * swing.z.atan2(swing.w),
            rf.to_scaled_axis().dot(self.hinge),
        ])
    }

    /// Its elbow, hand and tip for `p`.
    fn points(&self, p: [f32; 4]) -> (Vec3, Vec3, Vec3) {
        let (u, f) = self.turns(p);
        let e = self.shoulder + u * self.elbow_in_upper;
        (e, e + f * self.hand_in_fore, e + f * self.tip_in_fore)
    }

    fn clamp(&self, mut p: [f32; 4]) -> [f32; 4] {
        for (k, b) in self.bounds.iter().enumerate() {
            p[k] = p[k].clamp(b.0, b.1);
        }
        p
    }
}

/// The shoulder's joint as `humanoid::joint_with` builds it: its frame in the world's bind pose (the
/// arm's twist axis X, out of that side; the plane axis up) and its limits (twist, swing about the
/// plane axis, swing about their cross).
fn shoulder_joint(upper: usize) -> (Quat, [(f32, f32); 3]) {
    let left = upper == h::UPPER_ARM_L;
    let frame = if left {
        Quat::IDENTITY
    } else {
        Quat::from_rotation_y(std::f32::consts::PI)
    };
    let swing = if left {
        (-h::SHOULDER_FORWARD, h::SHOULDER_BACK)
    } else {
        (-h::SHOULDER_BACK, h::SHOULDER_FORWARD)
    };
    (
        frame,
        [
            (-h::SHOULDER_TWIST, h::SHOULDER_TWIST),
            swing,
            (-h::SHOULDER_UP_DOWN, h::SHOULDER_UP_DOWN),
        ],
    )
}

/// An arm's wanted turns in the world (its upper arm's, its forearm's) that bring `tip` (fixed to
/// its forearm: its hand, or what the hand holds firm) nearest `target`, searched within its
/// shoulder's and its elbow's own limits (`within_limits`' reading of them) and with its elbow and
/// hand kept above `floor`; and how far the tip would be from the target. A reach worked out
/// freely and then held to the limits had asked a shoulder for a twist past its 0.79 rad, so the
/// elbow bent in another plane and pressed the held arm into the ground (D-206's addition).
#[allow(clippy::too_many_arguments)]
fn reach_within(
    s: &State,
    spec: &h::Spec,
    fore: usize,
    shoulder: Vec3,
    elbow: Vec3,
    hand: Vec3,
    tip: Vec3,
    target: Vec3,
    around: &Around,
    starts: &[(Quat, Quat)],
) -> Option<(Quat, Quat, f32)> {
    let upper = fore - 1;
    let p = parent(upper)?;
    let Some(h::JointKind::Hinge { axis, min, max }) = h::joint_kind(fore) else {
        return None;
    };
    let (frame, b) = shoulder_joint(upper);
    let fk = ArmFk {
        chest: s.rot[p],
        shoulder,
        frame: h::bind_rotation(p).inverse() * frame,
        bind_u: h::bind_rotation(p).inverse() * h::bind_rotation(upper),
        bind_f: h::bind_rotation(upper).inverse() * h::bind_rotation(fore),
        hinge: (h::bind_rotation(upper).inverse() * axis).normalize(),
        elbow_in_upper: slice::child_joint(spec, upper, fore) - slice::joint_local(spec, upper),
        hand_in_fore: s.rot[fore].inverse() * (hand - elbow),
        tip_in_fore: s.rot[fore].inverse() * (tip - elbow),
        bounds: [b[0], b[1], b[2], (min, max)],
    };
    let read = |u: Quat, f: Quat| fk.read(u, f);
    let now = read(s.rot[upper], s.rot[fore]);
    // (the held piece's capsule, but for its cut end, fixed to the forearm as it is held now)
    let held = around.held.map(|(a, b, r)| {
        let local = |x: Vec3| s.rot[fore].inverse() * (x - elbow);
        (local(a), local(b), r)
    });
    // (what a pose puts under the floor or into its own trunk or head: the elbow and the hand
    // under the floor; the forearm to the hand and the piece held into the trunk or the head)
    let blocked = |q: [f32; 4]| -> f32 {
        let (e, hd, t) = fk.points(q);
        let under = |y: f32| (around.floor + IK_FLOOR - y).max(0.0);
        let (_, f) = fk.turns(q);
        let mut into = under(e.y).powi(2) + under(hd.y).powi(2);
        // (the piece held pressed into the ground: its ends and its cut end at least its thickness
        // up, or the ground holds it, hand and all)
        if let Some((a, b, r)) = held {
            for y in [(e + f * a).y, (e + f * b).y, t.y] {
                into += (around.floor + r + 0.01 - y).max(0.0).powi(2);
            }
        }
        for &(c0, c1, cr) in &around.trunk {
            let gap = bite::segments(e, hd, c0, c1) - cr - around.arm_r;
            into += (IK_CLEAR - gap).max(0.0).powi(2);
            if let Some((a, b, r)) = held {
                let gap = bite::segments(e + f * a, e + f * b, c0, c1) - cr - r;
                into += (IK_CLEAR - gap).max(0.0).powi(2);
            }
        }
        into
    };
    let cost = |q: [f32; 4]| -> f32 {
        let t = fk.points(q).2;
        let stay: f32 = (0..4).map(|k| (q[k] - now[k]).powi(2)).sum();
        // (and on the way there from the pose now, as its motors would turn it: a pose whose way
        // goes through the floor is not got to, the arm pressed on the ground, D-206's addition)
        let way: f32 = (1..IK_WAY)
            .map(|n| {
                let k = n as f32 / IK_WAY as f32;
                blocked(std::array::from_fn(|i| now[i] + (q[i] - now[i]) * k))
            })
            .sum::<f32>()
            / (IK_WAY - 1) as f32;
        (t - target).length_squared() + 4.0 * (blocked(q) + way) + IK_STAY * stay
    };
    let mut best: Option<([f32; 4], f32)> = None;
    let mut tries = vec![now];
    tries.extend(starts.iter().map(|&(u, f)| read(u, f)));
    for start in tries {
        // (a pattern search: each turn tried a step either way, the step halved when none helps)
        let (mut q, mut c, mut step) = (start, cost(start), 0.3f32);
        while step > 0.004 {
            let mut moved = false;
            for k in 0..4 {
                for sign in [1.0, -1.0] {
                    let mut t = q;
                    t[k] += sign * step;
                    let t = fk.clamp(t);
                    let ct = cost(t);
                    if ct < c {
                        (q, c, moved) = (t, ct, true);
                    }
                }
            }
            if !moved {
                step *= 0.5;
            }
        }
        if best.is_none_or(|b| c < b.1) {
            best = Some((q, c));
        }
    }
    let (q, _) = best?;
    let (u, f) = fk.turns(q);
    Some((u, f, fk.points(q).2.distance(target)))
}

impl Game {
    /// Whether a severed piece is a creature's (a zombie's, any kind): a dead player's body's parts
    /// are not taken (no human victims).
    pub(crate) fn creature_piece(&self, b: &h::Body) -> bool {
        self.pkit
            .as_ref()
            .is_none_or(|k| k.spec.name != b.spec.name)
    }

    /// Whether zombie `z` can put a limb on now: alive, crawling (on the ground where limbs lie),
    /// awake, not stunned, not cut in two.
    fn can_reattach(&self, z: &Zombie) -> bool {
        z.settle == 0
            && !z.nap.asleep
            && !z.gibbed
            && !z.writhes
            && self.tick >= z.stunned
            && z.brain
                .as_ref()
                .is_some_and(|b| b.want == Gait::Crawl && b.now == brain::Now::Skill)
    }

    /// Zombie `zi`'s shoulder, elbow and hand on the arm whose forearm is `fore`, in the world.
    pub(crate) fn arm_points(&self, zi: usize, fore: usize) -> Option<(Vec3, Vec3, Vec3)> {
        let z = &self.zombies[zi];
        let spec = &z.body.spec;
        let (cp, cr) = pose(&self.world, z.body.parts[h::CHEST])?;
        let (up, ur) = pose(&self.world, z.body.parts[fore - 1])?;
        let shoulder = cp + cr * slice::child_joint(spec, h::CHEST, fore - 1);
        let elbow = up + ur * slice::child_joint(spec, fore - 1, fore);
        Some((shoulder, elbow, self.hand_point(zi, fore)?))
    }

    /// Where zombie `zi`'s stump is in the world: the joint on its parent where the part came off,
    /// or the middle of the cut through its bone.
    pub(crate) fn stump_point(&self, zi: usize, s: Stump) -> Option<Vec3> {
        let z = &self.zombies[zi];
        let spec = &z.body.spec;
        match s.socket {
            Socket::Joint => {
                let p = parent(s.part)?;
                let (pp, pr) = pose(&self.world, z.body.parts[p])?;
                Some(pp + pr * slice::child_joint(spec, p, s.part))
            }
            Socket::Cut => {
                let (sp, sr) = pose(&self.world, z.body.parts[s.part])?;
                Some(sp + sr * end_of(spec, s.part, false))
            }
        }
    }

    /// Piece `pi`'s cut end in the world (its top part's joint, or the middle of the cut through
    /// it), and the way into it from there along the top part's axis.
    pub(crate) fn cut_end(&self, pi: usize, top: usize, socket: Socket) -> Option<(Vec3, Vec3)> {
        let b = &self.pieces[pi];
        let (p, r) = self.part_pose(b, top)?;
        let near = match socket {
            Socket::Joint => slice::joint_local(&b.spec, top),
            Socket::Cut => end_of(&b.spec, top, true),
        };
        let far = end_of(&b.spec, top, false);
        Some((p + r * near, (r * (far - near)).normalize_or_zero()))
    }

    /// Where piece `pi` is picked up: on its top part's axis `GRIP_AT` of its kept length from its
    /// cut end (the cut end left free for the stump).
    fn grip_spot(&self, pi: usize, top: usize) -> Option<Vec3> {
        let b = &self.pieces[pi];
        let (p, r) = self.part_pose(b, top)?;
        let (near, far) = (end_of(&b.spec, top, true), end_of(&b.spec, top, false));
        Some(p + r * near.lerp(far, GRIP_AT))
    }

    /// Whether piece `pi` was another zombie's than the one with `serial`: its drawn parts say
    /// whose they were (`zg`, D-203's addition).
    pub(crate) fn piece_of_another(&self, pi: usize, serial: u64) -> bool {
        let parts = &self.pieces[pi].parts;
        self.objs
            .iter()
            .filter(|o| o.alive && o.body.is_some_and(|b| parts.contains(&b)))
            .flat_map(|o| o.parts.iter())
            .filter_map(|v| v.colour["zg"].as_u64())
            .any(|zg| zg != serial)
    }

    /// The bodies of the pieces zombies hold (not made solid while held).
    pub(crate) fn reattach_held(&self) -> Vec<BodyId> {
        self.reattach
            .jobs
            .iter()
            .filter(|j| j.held.is_some())
            .map(|j| j.piece)
            .collect()
    }

    /// What players hold, carry, have picked out or have a line on.
    fn held_by_players(&self) -> HashSet<BodyId> {
        self.players
            .iter()
            .flat_map(|p| {
                p.held
                    .into_iter()
                    .chain(p.selected.iter().copied())
                    .chain(p.carry.iter().flat_map(|c| c.pieces.iter().map(|q| q.0)))
                    .chain(p.line.as_ref().and_then(|l| l.on).map(|on| on.body))
            })
            .collect()
    }

    /// Where the job's piece is in `pieces` now.
    fn job_piece(&self, j: &Job) -> Option<usize> {
        self.pieces
            .iter()
            .position(|b| b.parts.get(j.top) == Some(&j.piece))
    }

    /// Each tick, after the zombies have decided: new jobs looked for, and each job tended (the
    /// module's note).
    pub(crate) fn reattach_tick(&mut self) {
        if self.reattach.off || (self.pieces.is_empty() && self.reattach.jobs.is_empty()) {
            return;
        }
        #[cfg(test)]
        let cpu0 = smart::cpu_ns();
        let tick = self.tick;
        self.reattach.left.retain(|l| tick < l.2);
        self.look_for_limbs();
        let jobs = std::mem::take(&mut self.reattach.jobs);
        let mut kept = Vec::new();
        for job in jobs {
            if let Some(j) = self.tend(job) {
                kept.push(j);
            }
        }
        // (a job begun by a zombie put back together in this tick's put-on is kept)
        kept.append(&mut self.reattach.jobs);
        self.reattach.jobs = kept;
        #[cfg(test)]
        {
            self.reattach.cost_ns += smart::cpu_ns().saturating_sub(cpu0);
            self.reattach.cost_ticks += 1;
        }
    }

    /// Every `LOOK_EVERY` ticks for each zombie (in turn): a smart one with no job picks the nearest
    /// fitting piece it sees within `SEE_FAR` m; a dumb one one within its free hand's reach.
    fn look_for_limbs(&mut self) {
        let tick = self.tick;
        let busy = self.held_by_players();
        let taken: Vec<BodyId> = self.reattach.jobs.iter().map(|j| j.piece).collect();
        // the pieces that could go on something: index, top part, socket, grip spot
        let mut cands: Option<Vec<(usize, usize, Socket, Vec3, BodyId)>> = None;
        let mut new = Vec::new();
        for zi in 0..self.zombies.len() {
            if !(tick + zi as u64).is_multiple_of(LOOK_EVERY) {
                continue;
            }
            let z = &self.zombies[zi];
            if !self.can_reattach(z) || self.reattach.jobs.iter().any(|j| j.serial == z.serial) {
                continue;
            }
            let stumps = stumps(&z.body.spec);
            let Some(hand) = free_hand(&z.body.spec) else {
                continue;
            };
            if stumps.is_empty() {
                continue;
            }
            let smart = z.wits.is_smart();
            let Some((shoulder, elbow, hand_at)) = self.arm_points(zi, hand) else {
                continue;
            };
            let Some((head, _)) = pose(&self.world, z.body.parts[h::HEAD]) else {
                continue;
            };
            // (someone it sees close: a smart one goes for them)
            if smart
                && z.eyes
                    .on
                    .is_some_and(|s| (s.at - head).with_y(0.0).length() < PLAYER_FIRST)
            {
                continue;
            }
            let reach = ((elbow - shoulder).length() + (hand_at - elbow).length()) * REACH_SHARE;
            let cands = cands.get_or_insert_with(|| {
                self.pieces
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| {
                        self.creature_piece(b) && !b.parts.iter().any(|p| busy.contains(p))
                    })
                    .filter_map(|(pi, b)| {
                        let (top, socket) = piece_top(&b.spec)?;
                        if taken.contains(&b.parts[top]) {
                            return None;
                        }
                        let spot = self.grip_spot(pi, top)?;
                        Some((pi, top, socket, spot, b.parts[top]))
                    })
                    .collect()
            });
            let serial = z.serial;
            let skip: Vec<BodyId> = z.body.parts.clone();
            let mut best: Option<(f32, usize)> = None;
            for (k, &(pi, top, socket, spot, key)) in cands.iter().enumerate() {
                if !stumps
                    .iter()
                    .any(|s| fits(top, s.part) && s.socket == socket)
                    || self
                        .reattach
                        .left
                        .iter()
                        .any(|l| l.0 == serial && l.1 == key)
                {
                    continue;
                }
                let d = if smart {
                    let d = (spot - head).length();
                    let mut through = skip.clone();
                    through.extend(self.pieces[pi].parts.iter().copied());
                    if d > SEE_FAR || !self.sees_point(head, spot, &through) {
                        continue;
                    }
                    d
                } else {
                    let d = (spot - shoulder).length();
                    if d > reach {
                        continue;
                    }
                    d
                };
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, k));
                }
            }
            if let Some((_, k)) = best {
                let (_, top, socket, spot, key) = cands[k];
                // (its own side's stump when it has lost both)
                let stump = stumps
                    .iter()
                    .map(|s| s.part)
                    .filter(|&p| fits(top, p))
                    .min_by_key(|&p| p != top)
                    .unwrap_or(top);
                // (for a leg, the hand on its side when it has it)
                let left = matches!(top, h::THIGH_L | h::SHIN_L | h::FOOT_L);
                let side = if left { h::FOREARM_L } else { h::FOREARM_R };
                let spec = &self.zombies[zi].body.spec;
                let hand =
                    if !is_arm(top) && !spec.parts[side].lost() && !spec.parts[side - 1].lost() {
                        side
                    } else {
                        hand
                    };
                new.push(Job {
                    serial,
                    smart,
                    phase: Phase::Seek,
                    piece: key,
                    top,
                    stump,
                    socket,
                    hand,
                    began: tick,
                    since: tick,
                    held: None,
                    grip_turn: Quat::IDENTITY,
                    rel: Vec::new(),
                    goal: spot,
                    tries: 0,
                });
                println!(
                    "play: a {} zombie goes for a {} {} m off",
                    if smart { "smart" } else { "dumb" },
                    h::PARTS[top].name,
                    ((spot - head).length() * 10.0).round() / 10.0
                );
            }
        }
        self.reattach.begun += new.len() as u64;
        self.reattach.jobs.extend(new);
    }

    /// Leaves job `j`'s piece for `GIVE_UP_FOR` s, counted by its phase.
    fn give_up(&mut self, j: &Job, why: &str) {
        let k = match j.phase {
            Phase::Seek => 0,
            Phase::Reach => 1,
            Phase::Bring => 2,
        };
        self.reattach.gave_up[k] += 1;
        self.reattach
            .left
            .push((j.serial, j.piece, self.tick + (GIVE_UP_FOR / DT) as u64));
        println!(
            "play: a zombie gives up on a {} ({why})",
            h::PARTS[j.top].name
        );
    }

    /// One job's tick: none once it is over (put on, or given up).
    fn tend(&mut self, mut j: Job) -> Option<Job> {
        let tick = self.tick;
        let zi = self.zombies.iter().position(|z| z.serial == j.serial)?;
        if !self.can_reattach(&self.zombies[zi]) {
            return None;
        }
        // (the arm it holds with, and the stump, still there: a cut since may have taken them)
        let spec = self.zombies[zi].body.spec.clone();
        let stump = stumps(&spec)
            .into_iter()
            .find(|s| s.part == j.stump && s.socket == j.socket)?;
        if spec.parts[j.hand].lost() || spec.parts[j.hand - 1].lost() {
            return None;
        }
        let Some(pi) = self.job_piece(&j) else {
            if j.held.is_some() {
                self.reattach.dropped += 1;
            }
            return None;
        };
        let secs = (tick - j.since) as f32 * DT;
        let (shoulder, elbow, hand) = self.arm_points(zi, j.hand)?;
        let spot = self.grip_spot(pi, j.top)?;
        let reach = ((elbow - shoulder).length() + (hand - elbow).length()) * REACH_SHARE;
        match j.phase {
            Phase::Seek => {
                // (its free side brought to it: lying on the ground, a hand reaches out to its
                // side, not past its own head)
                let chest = pose(&self.world, self.zombies[zi].body.parts[h::CHEST])?.0;
                let pelvis = pose(&self.world, self.zombies[zi].body.parts[h::PELVIS])?.0;
                let out = (shoulder - chest).with_y(0.0).normalize_or_zero();
                let head = pose(&self.world, self.zombies[zi].body.parts[h::HEAD])?.0;
                let ahead = (head - chest).with_y(0.0).normalize_or_zero();
                let to = (spot - shoulder).with_y(0.0);
                // (an arm: its free hand is on its other side, so the arm is fetched lying before
                // its face on the stump's side, where that hand reaches across; a leg: beside it)
                // (a leg is fetched lying beside its hips, where the stump is, the hand reaching
                // back along its side; an arm beside its free shoulder)
                let leg = !is_arm(j.top);
                let placed = if leg {
                    let from_chest = (spot - chest).with_y(0.0);
                    from_chest.dot(ahead) <= -HIP_BACK * 0.6 && to.length() <= reach
                } else {
                    to.normalize_or_zero().dot(out) >= BESIDE
                };
                // (a dumb one that came across it turns up beside it too, briefly and near: a
                // hand reaching across under its own chest for one lying before its face never got
                // to it, `a_dumb_zombie_only_takes_one_it_comes_across`)
                if to.length() <= reach && to.length() >= REACH_LEAST && placed {
                    j.phase = Phase::Reach;
                    j.since = tick;
                    j.rel = self.pose_kept(zi);
                } else if (j.smart && secs > SEEK_MOST)
                    || (!j.smart && (to.length() > reach + DUMB_NEAR || secs > DUMB_SEEK))
                {
                    self.give_up(&j, "never got to it");
                    return None;
                } else {
                    // (where its hips go for its chest to lie `SIDE_OFF` m from it, the piece on
                    // its free side)
                    let near = if to.length() < REACH_LEAST {
                        BACK_OFF
                    } else {
                        0.0
                    };
                    let at = if leg {
                        spot + ahead * HIP_BACK - out * (HIP_ASIDE + near)
                    } else {
                        spot - out * (SIDE_OFF + near)
                    };
                    j.goal = at - (chest - pelvis).with_y(0.0);
                    if self.hand_on(&mut j, zi, pi, hand) {
                        j.rel = self.pose_kept(zi);
                    } else {
                        return Some(j);
                    }
                }
            }
            Phase::Reach => {
                if secs > REACH_MOST || (spot - shoulder).length() > reach + 0.3 {
                    j.tries += 1;
                    if j.tries >= TRIES {
                        self.give_up(&j, "could not reach it");
                        return None;
                    }
                    // (it crawls on and comes at it again)
                    j.phase = Phase::Seek;
                    j.since = tick;
                    return Some(j);
                }
            }
            Phase::Bring => {
                if secs > BRING_MOST {
                    self.give_up(&j, "could not get it on");
                    return None;
                }
            }
        }
        let b = &self.pieces[pi];
        let (tp, tr) = self.part_pose(b, j.top)?;
        #[cfg(test)]
        if tick.is_multiple_of(15) && std::env::var_os("REATTACH_TRACE").is_some() {
            let (a0, a1, r) = bite::capsule_of(&b.spec.parts[j.top].geometry, tp, tr);
            let hr = bite::geometry_half_radius(&spec.parts[j.hand].geometry);
            let chest =
                pose(&self.world, self.zombies[zi].body.parts[h::CHEST]).map_or(Vec3::NAN, |p| p.0);
            eprintln!(
                "RATRACE {:.2} s {:?}: shoulder {:.2} m from the grip (reach {:.2}), hand {:.2} m off the piece, hand {:.2} shoulder {:.2} spot {:.2} chest {:.2}",
                tick as f32 * DT,
                j.phase,
                (spot - shoulder).length(),
                reach,
                bite::segments(hand, hand, a0, a1) - r - hr,
                hand,
                shoulder,
                spot,
                chest
            );
        }
        let target = match j.phase {
            Phase::Reach => {
                // (the nearest of its top part's kept axis to the shoulder, a little into it)
                let (near, far) = (end_of(&b.spec, j.top, true), end_of(&b.spec, j.top, false));
                let (a, c) = (tp + tr * near, tp + tr * far);
                let ac = c - a;
                let k = ((shoulder - a).dot(ac) / ac.length_squared().max(1e-6)).clamp(0.15, 0.85);
                // (no nearer its shoulder than `HAND_LEAST`, where its elbow would fold past its
                // limit and hold still: the nearest point along it that far off, or the farthest)
                let k = if (a + ac * k).distance(shoulder) >= HAND_LEAST {
                    k
                } else {
                    let ks = (3..=17).map(|n| n as f32 * 0.05);
                    ks.clone()
                        .filter(|&q| (a + ac * q).distance(shoulder) >= HAND_LEAST)
                        .min_by(|x, y| (x - k).abs().total_cmp(&(y - k).abs()))
                        .unwrap_or_else(|| {
                            ks.max_by(|x, y| {
                                (a + ac * *x)
                                    .distance(shoulder)
                                    .total_cmp(&(a + ac * *y).distance(shoulder))
                            })
                            .unwrap_or(k)
                        })
                };
                // (from above: a hand pressed on the ground drags and stops short)
                let t = a + ac * k;
                let t = if (hand - t).with_y(0.0).length() > ABOVE_NEAR {
                    t + Vec3::Y * ABOVE
                } else {
                    t - Vec3::Y * 0.02
                };
                self.hand_on(&mut j, zi, pi, hand);
                t
            }
            _ => Vec3::ZERO,
        };
        if j.phase == Phase::Bring {
            let local = j.held?;
            let held_at = tp + tr * local;
            if held_at.distance(hand) > bite::HAND_BREAK {
                self.reattach.dropped += 1;
                self.give_up(&j, "it came out of its hand");
                return None;
            }
            let (end, into) = self.cut_end(pi, j.top, j.socket)?;
            let at = self.stump_point(zi, stump)?;
            let gap = end.distance(at);

            let aligned = j.socket == Socket::Joint || {
                let (_, sr) = pose(&self.world, self.zombies[zi].body.parts[j.stump])?;
                let out = (sr
                    * (end_of(&spec, j.stump, false) - slice::joint_local(&spec, j.stump)))
                .normalize_or_zero();
                out.dot(into) >= ALIGN.to_radians().cos()
            };
            if gap <= JOIN && aligned {
                let secs = (tick - j.began) as f32 * DT;
                let held_secs = secs - (j.since - j.began) as f32 * DT;
                let foreign = self.piece_of_another(pi, j.serial);
                match self.put_on(zi, pi, stump) {
                    Ok(()) => {
                        self.reattach.done.push(Done {
                            tick,
                            serial: j.serial,
                            smart: j.smart,
                            part: j.stump,
                            socket: j.socket,
                            foreign,
                            secs,
                            held_secs,
                            gap,
                        });
                    }
                    Err(e) => eprintln!("play: putting a limb back on: {e}"),
                }
                return None;
            }
            // the piece held firm in its hand, its arm and the piece one reach: the cut end put to
            // the stump as a fingertip is, at the stump's face (`FACE` m out from its joint, the way
            // from the middle of the part it is on: the joint itself is inside the body)
            let base = match j.socket {
                Socket::Joint => parent(j.stump).unwrap_or(h::CHEST),
                Socket::Cut => j.stump,
            };
            let mid = pose(&self.world, self.zombies[zi].body.parts[base])?.0;
            let target = at + (at - mid).normalize_or_zero() * FACE;
            // (an arm whose way to the stump goes through its head is carried over it first: the
            // way from the cut end straight to the stump's face clear of the head by the piece's
            // thickness and `OVER_CLEAR`, or the cut end goes to `OVER_UP` m over the head halfway
            // along; held round the face, the piece lay against the head with the stump 0.4 m off,
            // `reattach_fetch_probe`'s way 3, D-206's addition)
            let target = if is_arm(j.top) && !spec.parts[h::HEAD].lost() {
                let (hp, hq) = pose(&self.world, self.zombies[zi].body.parts[h::HEAD])?;
                let (h0, h1, hr) = bite::capsule_of(&spec.parts[h::HEAD].geometry, hp, hq);
                let pr = bite::geometry_half_radius(&self.pieces[pi].spec.parts[j.top].geometry);
                let clear = bite::segments(end, target, h0, h1) - hr - pr;
                if clear < OVER_CLEAR {
                    let over = (end + target) * 0.5;
                    over.with_y(over.y.max(hp.y + hr + OVER_UP))
                } else {
                    target
                }
            } else {
                target
            };
            #[cfg(test)]
            if tick.is_multiple_of(15) && std::env::var_os("REATTACH_TRACE").is_some() {
                // (what the piece's top part touches of the zombie: each part's clearance)
                let (a0, a1, r) =
                    bite::capsule_of(&self.pieces[pi].spec.parts[j.top].geometry, tp, tr);
                let zb = &self.zombies[zi].body;
                let mut near: Vec<(f32, &str)> = (0..h::PART_COUNT)
                    .filter(|&i| !spec.parts[i].lost())
                    .filter_map(|i| {
                        let (p, q) = pose(&self.world, zb.parts[i])?;
                        let (b0, b1, rb) = bite::capsule_of(&spec.parts[i].geometry, p, q);
                        Some((bite::segments(a0, a1, b0, b1) - r - rb, h::PARTS[i].name))
                    })
                    .collect();
                near.sort_by(|x, y| x.0.total_cmp(&y.0));
                near.truncate(3);
                // (and the piece's other parts: the nearest of the zombie's to each)
                let pb = &self.pieces[pi];
                let others: Vec<String> = (0..h::PART_COUNT)
                    .filter(|&k| k != j.top && !pb.spec.parts[k].cut)
                    .filter_map(|k| {
                        let (kp, kr) = self.part_pose(pb, k)?;
                        let (c0, c1, rc) = bite::capsule_of(&pb.spec.parts[k].geometry, kp, kr);
                        let best = (0..h::PART_COUNT)
                            .filter(|&i| !spec.parts[i].lost())
                            .filter_map(|i| {
                                let (p, q) = pose(&self.world, zb.parts[i])?;
                                let (b0, b1, rb) = bite::capsule_of(&spec.parts[i].geometry, p, q);
                                Some((bite::segments(c0, c1, b0, b1) - rc - rb, i))
                            })
                            .min_by(|x, y| x.0.total_cmp(&y.0))?;
                        Some(format!(
                            "{} {:.3} from {} (y {:.2})",
                            h::PARTS[k].name,
                            best.0,
                            h::PARTS[best.1].name,
                            kp.y
                        ))
                    })
                    .collect();
                eprintln!("RAPIECE {:.2} s: {others:?}", tick as f32 * DT);
                let bend = (elbow - shoulder).angle_between(hand - elbow);
                eprintln!(
                    "RABRING {:.2} s: cut end {:.2} m from the stump {:.2} (end {:.2}), hand target {:.2} m from the shoulder, the hand {:.2} m from it; hold stretched {:.3}, elbow bent {:.2} rad, clear of {:?}, end to target {:.2}",
                    tick as f32 * DT,
                    gap,
                    at,
                    end,
                    (target - shoulder).length(),
                    (target - hand).length(),
                    held_at.distance(hand),
                    bend,
                    near.iter()
                        .map(|n| format!("{} {:.3}", n.1, n.0))
                        .collect::<Vec<_>>(),
                    end.distance(target)
                );
            }
            self.hold_piece(zi, pi, &j, hand, held_at);
            self.pull_to_stump(zi, pi, &j, stump, end, target, shoulder, reach);
            self.drive_reach_with(zi, &j, target, Some(end));
            return Some(j);
        }
        self.drive_reach(zi, &j, target);
        Some(j)
    }

    /// Whether job `j`'s zombie `zi`'s free hand (at `hand`) touches piece `pi`'s top part (its
    /// surface within the bite's contact): if so it holds it there from now on (`Phase::Bring`).
    fn hand_on(&mut self, j: &mut Job, zi: usize, pi: usize, hand: Vec3) -> bool {
        let b = &self.pieces[pi];
        let Some((tp, tr)) = self.part_pose(b, j.top) else {
            return false;
        };
        let (a0, a1, r) = bite::capsule_of(&b.spec.parts[j.top].geometry, tp, tr);
        let hr = bite::geometry_half_radius(&self.zombies[zi].body.spec.parts[j.hand].geometry);
        if bite::segments(hand, hand, a0, a1) - r - hr > GRAB {
            return false;
        }
        let held = tr.inverse() * (hand - tp);
        j.held = Some(held);
        // (its grip turns the piece in line with its forearm, the cut end out past its hand, as a
        // club is held: then its arm and the piece are one reach, `drive_reach_with`'s tip)
        let zb = &self.zombies[zi].body;
        let Some((fp, fr)) = pose(&self.world, zb.parts[j.hand]) else {
            return false;
        };
        let near = match j.socket {
            Socket::Joint => slice::joint_local(&b.spec, j.top),
            Socket::Cut => end_of(&b.spec, j.top, true),
        };
        let now = (fr.inverse() * tr).normalize();
        let along = (fr.inverse() * (hand - fp)).normalize_or(Vec3::Y);
        let out = now * (near - held).normalize_or(Vec3::Y);
        j.grip_turn = (Quat::from_rotation_arc(out, along) * now).normalize();
        j.phase = Phase::Bring;
        j.since = self.tick;
        self.reattach.gripped += 1;
        println!("play: a zombie picks up a {}", h::PARTS[j.top].name);
        true
    }

    /// Zombie `zi`'s pose now, each part's turn against its parent's: held on its motors while its
    /// arm works.
    pub(crate) fn pose_kept(&self, zi: usize) -> Vec<Quat> {
        let s = State::read(&self.world, &self.zombies[zi].body);
        (0..h::PART_COUNT)
            .map(|i| match parent(i) {
                Some(p) => (s.rot[p].inverse() * s.rot[i]).normalize(),
                None => Quat::IDENTITY,
            })
            .collect()
    }

    /// Job `j`'s zombie `zi` held in its kept pose, its free arm putting its hand at `target`.
    fn drive_reach(&mut self, zi: usize, j: &Job, target: Vec3) {
        self.drive_reach_with(zi, j, target, None);
    }

    /// `drive_reach`, with `tip` (what is held firm in its hand, as far from its elbow as it is)
    /// put at `target` instead of its hand.
    pub(crate) fn drive_reach_with(&mut self, zi: usize, j: &Job, target: Vec3, tip: Option<Vec3>) {
        let body = &self.zombies[zi].body;
        let s = State::read(&self.world, body);
        if j.rel.len() != h::PART_COUNT {
            return;
        }
        let mut want = vec![Quat::IDENTITY; h::PART_COUNT];
        want[h::PELVIS] = s.rot[h::PELVIS];
        // (a leg: its trunk curled to the stump's side, its shoulder brought down toward its hip,
        // on its abdomen's and chest's motors, eased in over `CURL_IN` s from the reach's start)
        let curl = if is_arm(j.top) || !curl_on() {
            0.0
        } else {
            let k = match j.phase {
                Phase::Bring => 1.0,
                _ => ((self.tick - j.since) as f32 * DT / CURL_IN).min(1.0),
            };
            let left = matches!(j.stump, h::THIGH_L | h::SHIN_L | h::FOOT_L);
            // (the body's +X is its left; a turn about +Z leans its spine to its right)
            if left { -k } else { k }
        };
        for i in 1..h::PART_COUNT {
            if let Some(p) = parent(i) {
                let bend = match i {
                    h::ABDOMEN => CURL_ABDOMEN,
                    h::CHEST => CURL_CHEST,
                    _ => 0.0,
                };
                want[i] = (want[p] * j.rel[i] * Quat::from_rotation_z(bend * curl)).normalize();
            }
        }
        // (an arm's stump with its upper arm still on, holding what goes on it: that upper arm
        // brought forward beside its head on its own shoulder's motor, the elbow put where the free
        // hand reaches across before its face, eased in over `CURL_IN` s from taking hold)
        if j.phase == Phase::Bring
            && let Some(su) = stump_upper(&body.spec, j.stump, j.socket)
        {
            let k = ((self.tick - j.since) as f32 * DT / CURL_IN).min(1.0);
            let sp =
                s.pos[h::CHEST] + s.rot[h::CHEST] * slice::child_joint(&body.spec, h::CHEST, su);
            let out_s = (sp - s.pos[h::CHEST]).normalize_or_zero();
            let ahead = (s.pos[h::HEAD] - s.pos[h::CHEST]).normalize_or_zero();
            let to = (ahead - out_s * STUMP_IN).normalize_or(ahead);
            let along = (-slice::joint_local(&body.spec, su)).normalize_or(Vec3::X);
            let now = s.rot[su];
            let full =
                (Quat::from_rotation_arc((now * along).normalize_or(to), to) * now).normalize();
            let wanted = shoulder_within(s.rot[h::CHEST], su, now.slerp(full, k));
            want[su] = (want[h::CHEST] * (s.rot[h::CHEST].inverse() * wanted)).normalize();
            if su + 1 < h::PART_COUNT && !body.spec.parts[su + 1].lost() {
                want[su + 1] = (want[su] * (s.rot[su].inverse() * s.rot[su + 1])).normalize();
            }
        }
        let Some((shoulder, elbow, hand)) = self.arm_points(zi, j.hand) else {
            return;
        };
        // (its elbow bent the way its shoulder's limits let it reach: of a few ways round the
        // line to the target, the one whose upper arm is turned least past them)
        let out = (shoulder - s.pos[h::CHEST]).normalize_or_zero();
        let ahead = (s.pos[h::HEAD] - s.pos[h::CHEST]).normalize_or_zero();
        let tipped = tip.unwrap_or(hand);
        let poles = [
            out + Vec3::Y * 0.5,
            Vec3::Y,
            out,
            -Vec3::Y,
            ahead,
            -ahead,
            out - Vec3::Y * 0.5,
            -out,
        ];
        let pole = poles
            .into_iter()
            .map(|pole| {
                let mut w = want.clone();
                reach_arm(&mut w, &s, j.hand, shoulder, elbow, tipped, target, pole);
                let kept = within_limits(s.rot[h::CHEST], w[j.hand - 1], j.hand - 1);
                (pole, kept.angle_between(w[j.hand - 1]))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(out, |p| p.0);
        // (the arm's turns in the world, then against its chest as the chest is: the pose kept is
        // what the chest is asked for, which lying on the ground it may not be in)
        let free = |pole: Vec3| {
            let mut world = want.clone();
            world[j.hand - 1] = s.rot[j.hand - 1];
            world[j.hand] = s.rot[j.hand];
            reach_arm(
                &mut world, &s, j.hand, shoulder, elbow, tipped, target, pole,
            );
            (world[j.hand - 1], world[j.hand])
        };
        let (mut wu, mut wf) = free(pole);
        let mut miss = f32::NAN;
        // (searched within its joints' limits from where it is and from each of those reaches,
        // its elbow and hand above the floor, `reach_within`)
        if ik_on() {
            let floor = self.floor_at(shoulder.x, shoulder.z, shoulder.y + 0.5);
            let starts: Vec<(Quat, Quat)> = poles.iter().map(|&p| free(p)).collect();
            let spec = &body.spec;
            let trunk = [h::PELVIS, h::ABDOMEN, h::CHEST, h::HEAD]
                .into_iter()
                .filter(|&i| !spec.parts[i].lost())
                .map(|i| bite::capsule_of(&spec.parts[i].geometry, s.pos[i], s.rot[i]))
                .collect();
            // (the piece held, its capsule but for `HELD_END` m at its cut end, `tip`)
            let held = tip.and_then(|tip| {
                let b = self
                    .pieces
                    .iter()
                    .find(|b| b.parts.get(j.top) == Some(&j.piece))?;
                let (tp, tr) = self.part_pose(b, j.top)?;
                let (a0, a1, r) = bite::capsule_of(&b.spec.parts[j.top].geometry, tp, tr);
                let (near, far) = if a0.distance(tip) < a1.distance(tip) {
                    (a0, a1)
                } else {
                    (a1, a0)
                };
                let len = near.distance(far);
                let cut = (HELD_END - near.distance(tip).min(HELD_END)).min(len * 0.5);
                Some((near + (far - near).normalize_or_zero() * cut, far, r))
            });
            let around = Around {
                floor,
                trunk,
                held,
                arm_r: bite::geometry_half_radius(&spec.parts[j.hand].geometry),
            };
            if let Some((u, f, m)) = reach_within(
                &s, &body.spec, j.hand, shoulder, elbow, hand, tipped, target, &around, &starts,
            ) {
                (wu, wf, miss) = (u, f, m);
            }
        }
        #[cfg(test)]
        if self.tick.is_multiple_of(30) && std::env::var_os("REATTACH_ARMTRACE").is_some() {
            let up_local = (s.rot[j.hand - 1].inverse() * (elbow - shoulder)).normalize_or_zero();
            let fo_local = (s.rot[j.hand].inverse() * (hand - elbow)).normalize_or_zero();
            let kept = within_limits(s.rot[h::CHEST], wu, j.hand - 1);
            let (frame, _) = shoulder_joint(j.hand - 1);
            let bind_u = h::bind_rotation(h::CHEST).inverse() * h::bind_rotation(j.hand - 1);
            // (the shoulder as Jolt reads it: twist, the pyramid's two swings)
            let v_of = |u: Quat| {
                let rel = (s.rot[h::CHEST].inverse() * u * bind_u.inverse()).normalize();
                let mut q = (frame.inverse() * rel * frame).normalize();
                if q.w < 0.0 {
                    q = -q;
                }
                let tw = Quat::from_xyzw(q.x, 0.0, 0.0, q.w).normalize();
                let sw = (q * tw.inverse()).normalize();
                Vec3::new(
                    2.0 * tw.x.atan2(tw.w),
                    2.0 * sw.y.atan2(sw.w),
                    2.0 * sw.z.atan2(sw.w),
                )
            };
            eprintln!(
                "ARMV the shoulder (twist, swings) now {:.2} wanted {:.2}; the chest's turn now against its kept {:.2} rad",
                v_of(s.rot[j.hand - 1]),
                v_of(wu),
                s.rot[h::CHEST].angle_between(want[h::CHEST])
            );
            eprintln!(
                "ARMTRACE upper now {:.2} wanted {:.2}; fore now {:.2} wanted {:.2}; target {:.2} from the shoulder; wanted upper past the shoulder's limits {:.2} rad, now off the wanted {:.2} rad, fore off {:.2} rad, pole {:.2}, the reach's own miss {:.3} m",
                (elbow - shoulder).normalize_or_zero(),
                wu * up_local,
                (hand - elbow).normalize_or_zero(),
                wf * fo_local,
                (target - shoulder),
                kept.angle_between(wu),
                s.rot[j.hand - 1].angle_between(wu),
                s.rot[j.hand].angle_between(wf),
                pole,
                miss
            );
        }
        want[j.hand - 1] = (want[h::CHEST] * (s.rot[h::CHEST].inverse() * wu)).normalize();
        want[j.hand] = (want[j.hand - 1] * (wu.inverse() * wf)).normalize();
        // (its motors' new targets move nothing asleep in Jolt: lying still, a body sleeps)
        for &p in &body.parts {
            if let Ok(mut b) = self.world.body_mut(p) {
                b.activate();
            }
        }
        if let Err(e) = control::drive(&mut self.world, body, &s, &want) {
            eprintln!("play: a zombie reaching for a limb: {e}");
        }
    }

    /// The hand of zombie `zi` holding piece `pi` at `held_at`: grippy hands' spring between them,
    /// the piece pulled one way and the hand the other.
    fn hold_piece(&mut self, zi: usize, pi: usize, j: &Job, hand: Vec3, held_at: Vec3) {
        let hb = self.zombies[zi].body.parts[j.hand];
        let pb = self.pieces[pi].parts[j.top];
        let vel = |w: &PhysicsWorld, b: BodyId| {
            w.body(b)
                .map(|x| Vec3::from(x.linear_velocity()))
                .unwrap_or(Vec3::ZERO)
        };
        let (vh, vp) = (vel(&self.world, hb), vel(&self.world, pb));
        let f = ((held_at - hand) * bite::HAND_K - (vh - vp) * bite::HAND_C)
            .clamp_length_max(bite::HAND_MOST);
        if let Ok(mut b) = self.world.body_mut(hb) {
            b.activate();
            let _ = b.add_force_at_point(f.into(), v3(hand));
        }
        if let Ok(mut b) = self.world.body_mut(pb) {
            b.activate();
            let _ = b.add_force_at_point((-f).into(), v3(held_at));
        }
        // (and its turn kept, a grip's: a torque between the forearm and the piece toward the turn
        // it had as it took hold, each the other way)
        let turn = |w: &PhysicsWorld, b: BodyId| {
            w.body(b)
                .map(|x| (Quat::from(x.rotation()), Vec3::from(x.angular_velocity())))
                .unwrap_or((Quat::IDENTITY, Vec3::ZERO))
        };
        let ((fr, fw), (pr, pw)) = (turn(&self.world, hb), turn(&self.world, pb));
        let want = (fr * j.grip_turn).normalize();
        let mut err = (want * pr.inverse()).normalize();
        if err.w < 0.0 {
            err = -err;
        }
        let t = (err.to_scaled_axis() * GRIP_TURN_K - (pw - fw) * GRIP_TURN_C)
            .clamp_length_max(GRIP_TURN_MOST);
        if let Ok(mut b) = self.world.body_mut(pb) {
            let _ = b.add_torque(t.into());
        }
        if let Ok(mut b) = self.world.body_mut(hb) {
            let _ = b.add_torque((-t).into());
        }
    }

    /// The arm's pull (bite5's `ARM_PULL`'s kind: what its arm does, as a force): while its hand
    /// holds piece `pi` and the stump is within its arm's reach, a force on the piece's cut end
    /// (`end`) toward where the arm carries it (`at`: the stump's face, or over the head on the way
    /// there), `PULL_K` a metre off, at most `PULL_MOST`, and the same on
    /// the part the stump is on the other way, so nothing is pushed from outside. Off with
    /// `PLAY_REATTACH_PULL=0`.
    #[allow(clippy::too_many_arguments)]
    fn pull_to_stump(
        &mut self,
        zi: usize,
        pi: usize,
        j: &Job,
        stump: Stump,
        end: Vec3,
        at: Vec3,
        shoulder: Vec3,
        reach: f32,
    ) {
        if !pull_on() || (at - shoulder).length() > reach / REACH_SHARE {
            return;
        }
        let f = ((at - end) * PULL_K).clamp_length_max(PULL_MOST);
        let pb = self.pieces[pi].parts[j.top];
        let base = match stump.socket {
            Socket::Joint => parent(stump.part).unwrap_or(h::CHEST),
            Socket::Cut => stump.part,
        };
        let zb = self.zombies[zi].body.parts[base];
        if let Ok(mut b) = self.world.body_mut(pb) {
            let _ = b.add_force_at_point(f.into(), v3(end));
        }
        if let Ok(mut b) = self.world.body_mut(zb) {
            let _ = b.add_force_at_point((-f).into(), v3(at));
        }
    }

    /// Piece `pi` put on zombie `zi` at `stump` (the module's note): its ragdoll made again with the
    /// limb's parts as its own, posed where the piece is, the piece gone; the drawn parts follow;
    /// its brain the one its body now calls for.
    pub(crate) fn put_on(
        &mut self,
        zi: usize,
        pi: usize,
        stump: Stump,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let top = stump.part;
        let zb = &self.zombies[zi].body;
        let piece = &self.pieces[pi];
        let (zspec, pspec) = (zb.spec.clone(), piece.spec.clone());
        let chain: Vec<usize> = (0..h::PART_COUNT).filter(|&i| under(i, top)).collect();
        // (an arm from the other side: the zombie's part `i` is the piece's `mirror_of(i)`, turned
        // half round, `TURN`)
        let mirrored = piece_top(&pspec).is_some_and(|(t, _)| t != top);
        let of = |i: usize| if mirrored { mirror_of(i) } else { i };
        let turn = |v: Vec3| if mirrored { TURN * v } else { v };
        let turned = |i: usize| -> h::PartSpec {
            let mut q = pspec.parts[of(i)].clone();
            if mirrored {
                q.centre = TURN * q.centre;
                q.joint = TURN * q.joint;
                for t in q.trim.iter_mut() {
                    let n = TURN * Vec3::new(t[0], t[1], t[2]);
                    (t[0], t[1], t[2]) = (n.x, n.y, n.z);
                }
                if let Some(m) = q.mesh.as_mut() {
                    for v in m.vertices.iter_mut() {
                        v.0 = TURN * v.0;
                    }
                }
            }
            q
        };
        // the spec: the limb's parts as the zombie's, each at its joint on the body
        let mut spec = (*zspec).clone();
        let mass_k = pspec.mass / zspec.mass.max(1e-3);
        let take = |spec: &mut h::Spec, i: usize, shift: Vec3| {
            let mut q = turned(i);
            q.centre += shift;
            q.joint += shift;
            q.mass_fraction *= mass_k;
            spec.parts[i] = q;
        };
        match stump.socket {
            Socket::Joint => {
                let shift = zspec.parts[top].joint - turn(pspec.parts[of(top)].joint);
                for &i in &chain {
                    take(&mut spec, i, shift);
                }
            }
            Socket::Cut => {
                // (the bone whole again: its cuts gone, its mass and muscle back by the length it
                // had lost)
                let s = &mut spec.parts[top];
                let ((lo, hi), (flo, fhi)) = (s.span(), s.full_span());
                let back = (fhi - flo) / (hi - lo).max(1e-3);
                s.trim.clear();
                s.mass_fraction *= back;
                s.strength *= back;
                for &c in chain.iter().filter(|&&c| parent(c) == Some(top)) {
                    let shift = zspec.parts[c].joint - turn(pspec.parts[of(c)].joint);
                    for &i in chain.iter().filter(|&&i| under(i, c)) {
                        take(&mut spec, i, shift);
                    }
                }
            }
        }
        let spec = slice::least_mass(Arc::new(spec));
        // the pose: the zombie as it is, the limb where the piece is, each joint met
        let mut place: Vec<(Vec3, Quat)> = Vec::with_capacity(h::PART_COUNT);
        let mut moving = Vec::with_capacity(h::PART_COUNT);
        for &p in &zb.parts {
            let b = self.world.body(p)?;
            place.push((Vec3::from(b.position()), Quat::from(b.rotation())));
            moving.push((
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            ));
        }
        // (the piece's parts' poses as the zombie's parts: turned, a part's frame is its old one
        // turned half round, so the same flesh stays where it is in the world)
        let old: Vec<Option<(Vec3, Quat)>> = (0..h::PART_COUNT)
            .map(|i| {
                (!pspec.parts[of(i)].cut)
                    .then(|| self.part_pose(piece, of(i)))
                    .flatten()
                    .map(|(p, r)| (p, if mirrored { (r * TURN).normalize() } else { r }))
            })
            .collect();
        let rel = |i: usize| -> Quat {
            let p = parent(i).unwrap_or(h::PELVIS);
            match (old[p], old[i]) {
                (Some(a), Some(b)) => (a.1.inverse() * b.1).normalize(),
                _ => h::bind_rotation(p).inverse() * h::bind_rotation(i),
            }
        };
        let base = match stump.socket {
            Socket::Joint => parent(top).ok_or("a limb with no parent")?,
            Socket::Cut => top,
        };
        if stump.socket == Socket::Joint {
            let (pp, pr) = place[base];
            let held = old[top].ok_or("the piece's top has no pose")?.1;
            let rot = within_limits(pr, held, top);
            let socket = pp + pr * slice::child_joint(&spec, base, top);
            place[top] = (socket - rot * slice::joint_local(&spec, top), rot);
        }
        for &i in &chain {
            if i == top {
                continue;
            }
            let p = parent(i).ok_or("a limb part with no parent")?;
            let (pp, pr) = place[p];
            let rot = (pr * rel(i)).normalize();
            let socket = pp + pr * slice::child_joint(&spec, p, i);
            place[i] = (socket - rot * slice::joint_local(&spec, i), rot);
        }
        let (stem_v, stem_w) = moving[base];
        for &i in &chain {
            if stump.socket == Socket::Joint || i != top {
                moving[i] = (stem_v, stem_w);
            }
        }
        let pose = oxijolt::SkeletonPose {
            root_offset: place[0].0.into(),
            joints: place
                .iter()
                .map(|&(p, q)| oxijolt::JointTransform {
                    translation: (p - place[0].0).into(),
                    rotation: q.into(),
                })
                .collect(),
        };
        // the bodies made again
        let old_parts = zb.parts.clone();
        let piece_parts = piece.parts.clone();
        let (zid, pid) = (zb.id, piece.id);
        let solid = crate::solid::is_solid(piece);
        let at = self.stump_point(zi, stump).unwrap_or(place[top].0);
        self.world.remove_ragdoll(zid)?;
        self.world.remove_ragdoll(pid)?;
        let settings = h::settings_on_layer(&spec, 1.0, true, vehicle::FLESH);
        let body = h::spawn_posed(&mut self.world, spec, &settings, &pose)?;
        for (&p, (v, w)) in body.parts.iter().zip(&moving) {
            if let Ok(mut b) = self.world.body_mut(p) {
                let _ = b.set_linear_velocity((*v).into());
                let _ = b.set_angular_velocity((*w).into());
            }
        }
        self.gore.rebuilt(&old_parts, &body.parts);
        self.gore.forget(&piece_parts);
        // the drawn parts: the zombie's to its new bodies; the limb's to the zombie's
        let serial = self.zombies[zi].serial;
        let locals = if solid {
            self.solids
                .parts
                .remove(&piece_parts[0])
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        for o in 0..self.objs.len() {
            let Some(was) = self.objs[o].body.filter(|_| self.objs[o].alive) else {
                continue;
            };
            if let Some(i) = old_parts.iter().position(|&p| p == was) {
                // (its own: a bone cut through and made whole is drawn whole)
                if stump.socket == Socket::Cut && i == top {
                    for v in self.objs[o].parts.iter_mut() {
                        if let Some(c) = v.colour.as_object_mut() {
                            c.remove("cut");
                            c.remove("bone");
                        }
                    }
                    self.added.push(o);
                }
                self.objs[o].body = Some(body.parts[i]);
                continue;
            }
            if !piece_parts.contains(&was) {
                continue;
            }
            // which of the piece's parts it draws (a solid piece's are all on one body)
            let i = if solid {
                self.objs[o].parts.first().and_then(|v| {
                    let name = v.colour["part"].as_str()?;
                    h::PARTS.iter().position(|q| q.name == name)
                })
            } else {
                piece_parts.iter().position(|&p| p == was)
            }
            .map(of);
            let keep =
                i.filter(|&i| chain.contains(&i) && (stump.socket == Socket::Joint || i != top));
            let Some(i) = keep else {
                self.objs[o].alive = false;
                self.removed.push(o);
                continue;
            };
            if let Some(&(_, lp, lq)) = locals.iter().find(|x| x.0 == of(i)) {
                for v in self.objs[o].parts.iter_mut() {
                    v.at = lq.inverse() * (v.at - lp);
                    v.rot = (lq.inverse() * v.rot).normalize();
                }
            }
            for v in self.objs[o].parts.iter_mut() {
                v.colour["zg"] = json!(serial);
                // (an arm from the other side: drawn in its part's turned frame, named as the
                // part it now is)
                if mirrored {
                    v.at = TURN * v.at;
                    v.rot = (TURN * v.rot).normalize();
                    v.colour["part"] = json!(h::PARTS[i].name);
                }
            }
            self.objs[o].body = Some(body.parts[i]);
            self.added.push(o);
        }
        self.pieces.remove(pi);
        // its brain: what its body now calls for (whole, it gets up and walks)
        let brain = self.brain_after_cut(zi, &body.spec, false)?;
        let legs_whole = ![
            h::THIGH_L,
            h::SHIN_L,
            h::FOOT_L,
            h::THIGH_R,
            h::SHIN_R,
            h::FOOT_R,
            h::PELVIS,
            h::ABDOMEN,
            h::CHEST,
        ]
        .iter()
        .any(|&i| body.spec.parts[i].lost());
        let z = &mut self.zombies[zi];
        z.body = body;
        z.brain = brain;
        z.settle = 0;
        z.last.clear();
        // (a leg back on stops the bleeding its cut began, D-199's addition)
        if legs_whole {
            z.bleeds = None;
        }
        println!(
            "play: a zombie put a {} back on{}",
            h::PARTS[top].name,
            if stump.socket == Socket::Cut {
                " (a bone cut through, whole again)"
            } else {
                ""
            }
        );
        self.event(
            "reattach",
            at,
            json!({"part": h::PARTS[top].name, "cut": stump.socket == Socket::Cut}),
        );
        Ok(())
    }
}

impl Game {
    /// For pictures, `PLAY_REATTACH_DEMO=arm|leg[,secs[,way]]`: `secs` s (15 unless given) after the
    /// first player is in, the sun up, on the race track's main straight: a smart city zombie without
    /// its left arm (`arm`) or its left leg (`leg`), crawling, and another zombie's left arm or leg
    /// lying 3 m off behind it and to its left (or `way` degrees round from straight ahead, as
    /// `reattach_fetch_probe`'s ways). Every half second `reattach demo: at (x, y, z)` says where its
    /// chest is, and `reattach demo: limb at (x, y, z)` where the limb lies, for the film's camera.
    pub(crate) fn reattach_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<(usize, f32, Option<f32>)>> =
            std::sync::OnceLock::new();
        let Some((part, secs, way)) = *ASKED.get_or_init(|| {
            let v = std::env::var("PLAY_REATTACH_DEMO").ok()?;
            let mut it = v.split(',');
            let part = match it.next()?.trim() {
                "arm" => h::UPPER_ARM_L,
                "leg" => h::THIGH_L,
                _ => return None,
            };
            let secs = it
                .next()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(15.0);
            let way = it.next().and_then(|s| s.trim().parse().ok());
            Some((part, secs, way))
        }) else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let first = *self.reattach.demo_first.get_or_insert(self.tick);
        let Some((from, serial)) = self.reattach.demo else {
            if ((self.tick - first) as f32) < secs / DT {
                return;
            }
            if let Err(e) = self.reattach_demo_set(part, way) {
                println!("reattach demo: {e}");
                self.reattach.demo = Some((self.tick, u64::MAX));
            }
            return;
        };
        if !(self.tick - from).is_multiple_of(30) {
            return;
        }
        if let Some(z) = self.zombies.iter().find(|z| z.serial == serial)
            && let Some((p, _)) = pose(&self.world, z.body.parts[h::CHEST])
        {
            println!("reattach demo: at ({:.2}, {:.2}, {:.2})", p.x, p.y, p.z);
        }
        for b in &self.pieces {
            if let Some((top, _)) = piece_top(&b.spec)
                && let Some((p, _)) = self.part_pose(b, top)
            {
                println!(
                    "reattach demo: limb at ({:.2}, {:.2}, {:.2})",
                    p.x, p.y, p.z
                );
            }
        }
    }

    fn reattach_demo_set(
        &mut self,
        part: usize,
        way_deg: Option<f32>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.flip_sun(0);

        let tr = self.city.track.as_ref().ok_or("no track")?;
        let mid = (tr.line[0] + tr.line[1]) / 2.0;
        let way = tr.forward.with_y(0.0).normalize_or_zero();
        let side = Vec3::new(-way.z, 0.0, way.x);
        let yaw = way.x.atan2(way.z);
        let at = mid.with_y(self.floor_at(mid.x, mid.z, 3.0));
        // the limb: another zombie's, cut off and the zombie taken away
        // (behind it and to its left, where it has to turn and crawl to it: `reattach_fetch_probe`'s
        // third way round)
        // (or, given `way_deg`, 3 m off that way round as `reattach_fetch_probe` lays it: 0 ahead,
        // 90 to its left)
        let limb_at = match way_deg {
            Some(d) => {
                let a = d.to_radians();
                at + (-side * a.sin() + way * a.cos()) * 3.0
            }
            None => at - side * 2.6 - way * 1.5,
        };
        let limb_at = limb_at.with_y(self.floor_at(limb_at.x, limb_at.z, at.y + 3.0));
        self.spawn_zombie_as(0, 0, Variant::default(), false, limb_at, yaw + 1.2)?;
        let donor = self.zombies.len() - 1;
        self.cut_zombie(donor, part)?;
        let zb = self.zombies.remove(donor);
        for o in 0..self.objs.len() {
            if self.objs[o].alive
                && self.objs[o]
                    .body
                    .is_some_and(|b| zb.body.parts.contains(&b))
            {
                self.objs[o].alive = false;
                self.removed.push(o);
            }
        }
        self.world.remove_ragdoll(zb.body.id)?;
        // the crawler: its own limb off and taken away
        self.spawn_zombie_as(0, 0, Variant::default(), false, at, yaw)?;
        let z = self.zombies.len() - 1;
        self.zombies[z].wits = smart::Wits::smart();
        self.zombies[z].settle = 0;
        let before = self.pieces.len();
        self.cut_zombie(z, part)?;
        if self.pieces.len() > before {
            let b = self.pieces.remove(before);
            for o in 0..self.objs.len() {
                if self.objs[o].alive && self.objs[o].body.is_some_and(|x| b.parts.contains(&x)) {
                    self.objs[o].alive = false;
                    self.removed.push(o);
                }
            }
            self.world.remove_ragdoll(b.id)?;
        }
        if let Some(b) = self.zombies[z].brain.as_mut() {
            b.wish = way;
        }
        let serial = self.zombies[z].serial;
        self.reattach.demo = Some((self.tick, serial));
        // (the film's page stood 12 m behind it, where it does not see them: near enough that it
        // stays awake, D-168's addition)
        let back = at - way * 12.0;
        let back = back.with_y(self.floor_at(back.x, back.z, at.y + 3.0) + 0.05);
        if let Some(cid) = self.players[0].character
            && let Ok(mut ch) = self.world.character_mut(cid)
        {
            let _ = ch.set_position(v3(back));
        }
        println!(
            "reattach demo: {}: zombie at ({:.2}, {:.2}, {:.2}) facing ({:.3}, {:.3}); limb at ({:.2}, {:.2}, {:.2})",
            h::PARTS[part].name,
            at.x,
            at.y,
            at.z,
            way.x,
            way.z,
            limb_at.x,
            limb_at.y,
            limb_at.z
        );
        Ok(())
    }
}
