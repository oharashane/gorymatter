//! Arms that hold what you carry (D-104; the owner, 2026-11-04: "any chance we can add real arms?
//! for the hands, and holding guns, and wands, and other players can see our arms move?").
//!
//! A player's body is posed here and drawn as posed (D-27), so the arms others see are the arms
//! a round meets (D-84's zones are the drawn parts). On foot or riding shotgun, the arms hold what
//! is in hand: each thing has a hold (`hold`), the place of the right hand's grip in the *aim
//! frame* (the chest's middle, turned by the look: x right, y up, -z ahead) and how the thing is
//! turned in it; the grip and the left hand's place are points on the thing. What the hands are
//! doing (`Sent`: the act and how far through it, the pitch) moves them: the shotgun's forend
//! racked, the bolt worked, a magazine changed, shells pushed in, a sword thrown, the gravity
//! wand reached out while it works, both hands out round a thing carried. The sword lit holds its
//! hilt where the server's blade is (D-90's swing, D-95's twirl). Each arm reaches its hand by two
//! bones (`reach`): the upper arm from the shoulder, the forearm to the hand's middle, the elbow
//! down and out. An arm with nothing to hold walks as the walk has it.
//!
//! The page is told the pitch, the act and its phase in each player's record (three bytes), and
//! places the thing in the drawn hands from the same table (its `HOLD3`, held equal by a test),
//! with the same quantised numbers the server posed the arms by.
//!
//! Seated at a wheel, both hands are on its rim at ten and two, turning with it; riding shotgun
//! with nothing in hand they rest on the thighs (D-81 found the hands out past the side glass).

use super::*;

/// What the hands are doing, the act's low four bits.
pub(crate) const REST: u8 = 0;
pub(crate) const PUMP: u8 = 1;
pub(crate) const BOLT: u8 = 2;
pub(crate) const RELOAD: u8 = 3;
pub(crate) const LOAD: u8 = 4;
pub(crate) const THROW: u8 = 5;
/// (6 was a thing carried in both bare hands, before each hand was its own: `TWO`, D-172's
/// addition)
pub(crate) const GRAB: u8 = 7;
/// The shotgun's kick in the hands, `KICK_SECS` after a shot (D-106's addition).
pub(crate) const KICK: u8 = 8;
/// Getting into a seat by E (D-172; its phase over `doors::ENTRY_TICKS`: the page eases its view by
/// it).
pub(crate) const ENTER: u8 = 12;
/// Getting out along a path (D-193; its phase the path's share: the page's eye rides the head out of
/// the seat's view).
pub(crate) const OUT: u8 = 13;
/// The bare hands, each its own (D-172's addition): the act `TWO` with each hand's doing in two
/// bits (the left's lowest, then the right's): at rest, a jab (`JAB`), a grab by its point (`GRIP`),
/// a light thing carried (`BEAR`); the phase byte each hand's jab in sixteenths of
/// `hands::PUNCH_TICKS` (the left's low four bits, the right's high).
pub(crate) const TWO: u8 = 64;
pub(crate) const JAB: u8 = 1;
pub(crate) const GRIP: u8 = 2;
pub(crate) const BEAR: u8 = 3;

/// Hand `s`'s doing in a `TWO` act.
pub(crate) fn two_kind(act: u8, s: usize) -> u8 {
    (act >> (2 * s)) & 3
}

/// Hand `s`'s jab's phase (0 to 1) in a `TWO` act's phase byte.
pub(crate) fn two_phase(phase: u8, s: usize) -> f32 {
    ((phase >> (4 * s)) & 15) as f32 / 15.0
}
/// Down the sights (the act's fifth bit); the sword away, thrown (its sixth: nothing in hand).
pub(crate) const SIGHTS: u8 = 16;
pub(crate) const AWAY: u8 = 32;

/// The shotgun's kick in the hands (D-106's addition, the owner: "shotgun needs more kick back
/// too"): thrown back toward you and up (m) and tipped up (rad) at the shot, settling over
/// `KICK_SECS` as (1 - its share of them)²; the page's own view the same (its `jump`).
pub(crate) const SHOTGUN_KICK: [f32; 3] = [0.17, 0.03, 0.7];
pub(crate) const KICK_SECS: f32 = 0.25;
/// From the hip a gun's barrel points at the point the eye's line meets this far out (m):
/// off it by the same small angle at 5 m as at any distance past, about 1° for a gun held
/// 0.2 m off the eye (D-106's addition, the owner: "the line of sight on the shotgun w/o right
/// click, it isn't pointing at the actual target"). Each gun's muzzle in its own frame (the
/// page's).
pub(crate) const AIM_AT: f32 = 10.0;
pub(crate) const MUZZLES: [(u8, Vec3); 3] = [
    (3, v(0.0, 0.0, -0.2)),
    (13, v(0.0, 0.008, -0.72)),
    (14, v(0.0, 0.018, -0.72)),
];
/// How long a throw's fling is held (s).
const THROW_SECS: f32 = 0.35;
/// The pitch as sent: a signed byte, this at 127 (rad).
pub(crate) const PITCH_MOST: f32 = 1.5;
/// The hand's middle: the forearm's faces wholly in its last this much (m; the page's
/// `HAND_LEN`, its hands' glow).
pub(crate) const HAND_LEN: f32 = 0.085;
/// The palm's side of a forearm, in its own frame (the bind pose holds the arms out with the
/// palms down: the arm's local x is down there).
const PALM: Vec3 = Vec3::X;
/// Along a wand from its butt, where the hand holds it (m).
pub(crate) const WAND_GRIP: f32 = 0.08;

/// What the snapshot says of a player's hands: the look's pitch (a signed byte of
/// `PITCH_MOST`), the act (`REST`.. with `SIGHTS` and `AWAY`), how far through it (255 the
/// end), and how far they lean out (D-106: a signed byte, 127 all the way right).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Sent {
    pub(crate) pitch: i8,
    pub(crate) act: u8,
    pub(crate) phase: u8,
    pub(crate) lean: i8,
}

impl Sent {
    pub(crate) fn new(pitch: f32, act: u8, phase: f32) -> Sent {
        let p = if pitch.is_finite() { pitch } else { 0.0 };
        Sent {
            pitch: (p.clamp(-PITCH_MOST, PITCH_MOST) / PITCH_MOST * 127.0).round() as i8,
            act,
            phase: (phase.clamp(0.0, 1.0) * 255.0).round() as u8,
            lean: 0,
        }
    }
    pub(crate) fn leaning(mut self, lean: f32) -> Sent {
        let l = if lean.is_finite() { lean } else { 0.0 };
        self.lean = (l.clamp(-1.0, 1.0) * 127.0).round() as i8;
        self
    }
    pub(crate) fn lean(self) -> f32 {
        self.lean as f32 / 127.0
    }
    pub(crate) fn pitch(self) -> f32 {
        self.pitch as f32 / 127.0 * PITCH_MOST
    }
    pub(crate) fn phase(self) -> f32 {
        self.phase as f32 / 255.0
    }
    pub(crate) fn bytes(self) -> [u8; 4] {
        [self.pitch as u8, self.act, self.phase, self.lean as u8]
    }
}

/// The code the snapshot gives what is in hand (the page draws by it): a gun's own (3, 13, 14),
/// the wand's power (1 the gravity wand, 2 the sword, 4 the contraption, 5 the connector), 0
/// the hands.
pub(crate) fn held_code(slot: u8, gun: Option<Gun>, wand: Option<Tool>) -> u8 {
    match (slot == 1 && gun.is_some(), wand) {
        (true, _) => gun.map_or(3, |g| g.kind.spec().tool),
        (_, None) => 0,
        (_, Some(Tool::Beam)) => 1,
        (_, Some(Tool::Sword)) => 2,
        (_, Some(Tool::Connect)) => 4,
        (_, Some(Tool::Contraption)) => 5,
        (_, Some(Tool::Spell)) => 6,
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Each thing's hold in the *view frame* (D-106: the eye, turned by the look: x right, y up, -z
/// ahead; m), as your own view holds it, so what you hold is where everyone else sees it (the
/// page's `HOLD3`: code, then the thing's place and turn from the hip, down the sights, its grip
/// and the left hand's place on it in its own frame, -z its muzzle or tip; the place is the
/// thing's origin, the turn YXZ). The pistol held where D-65 and D-91 put it; the rifle carried
/// low (it fires only down the scope, D-106) and its scope at the eye; the shotgun nearer the
/// middle than D-66 had it, so the left hand reaches its forend; the wands as D-95's addition
/// holds them. From the hip each gun's barrel points at the eye's line `AIM_AT` out, the rifle
/// and the shotgun rolled about it so their rounds face you; the pistol's hands up its grip
/// (D-106's addition, the owner: "hands on the pistol need to be a little higher onthe
/// handle").
pub(crate) const HOLDS: [(u8, [Vec3; 6]); 8] = [
    // the pistol
    (
        3,
        [
            v(0.17, -0.152, -0.38),
            v(0.0158, 0.0177, 0.0),
            v(0.0, -0.027, -0.46),
            v(0.0, 0.0, 0.0),
            v(0.0, -0.075, 0.0125),
            v(-0.03, -0.085, 0.006),
        ],
    ),
    // the rifle: carried low from the hip; down the sights its scope at the eye
    (
        13,
        [
            v(0.15, -0.175, -0.3),
            v(0.0172, 0.0156, -0.2),
            v(0.0, -0.075, -0.22),
            v(0.0, 0.0, 0.0),
            v(0.0, -0.058, 0.057),
            v(0.0, -0.02, -0.17),
        ],
    ),
    // the shotgun
    (
        14,
        [
            v(0.12, -0.19, -0.2),
            v(0.0177, 0.0129, -0.35),
            v(0.0, -0.034, -0.27),
            v(0.0, 0.0, 0.0),
            v(0.0, -0.058, 0.066),
            v(0.0, -0.02, -0.22),
        ],
    ),
    // the gravity wand: higher, straight out
    (
        1,
        [
            v(0.19, -0.13, -0.45),
            v(0.08, 0.06, 0.0),
            v(0.19, -0.13, -0.45),
            v(0.08, 0.06, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
    ),
    // the sword, unlit: lower, tipped up
    (
        2,
        [
            v(0.23, -0.27, -0.4),
            v(0.78, 0.15, 0.0),
            v(0.23, -0.27, -0.4),
            v(0.78, 0.15, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
    ),
    // the contraption and connector wands
    (
        4,
        [
            v(0.22, -0.2, -0.42),
            v(0.55, 0.15, 0.0),
            v(0.22, -0.2, -0.42),
            v(0.55, 0.15, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
    ),
    (
        5,
        [
            v(0.22, -0.2, -0.42),
            v(0.55, 0.15, 0.0),
            v(0.22, -0.2, -0.42),
            v(0.55, 0.15, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
    ),
    // the spell wand (D-177): as the gravity wand, higher and straight out, to point a spell
    (
        6,
        [
            v(0.19, -0.13, -0.45),
            v(0.08, 0.06, 0.0),
            v(0.19, -0.13, -0.45),
            v(0.08, 0.06, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
    ),
];

/// The places a gun is brought to and back from as it is worked (D-91; the page's own, now
/// shared), each its place and turn (YXZ) in the view frame: the pistol and the rifle turned to
/// show a magazine change, the shotgun pumped up at 10 o'clock and turned down to load.
pub(crate) const PISTOL_RELOAD: [f32; 6] = [0.1, -0.04, -0.33, 0.25, 0.4, -0.35];
pub(crate) const RIFLE_RELOAD: [f32; 6] = [0.06, -0.12, -0.27, 0.2, 0.35, -0.45];
pub(crate) const SHOTGUN_PUMP: [f32; 6] = [0.02, -0.1, -0.36, 0.3, 0.75, 0.0];
pub(crate) const SHOTGUN_LOAD: [f32; 6] = [0.1, -0.15, -0.36, -0.6, 0.75, -0.9];
/// Where the rifle is worked (its bolt): low in front, turned across the view so its bolt and
/// its magazine both show, from the hip or the scope alike (D-106's addition).
pub(crate) const RIFLE_BOLT: [f32; 6] = [0.1, -0.15, -0.33, 0.1, 0.4, 0.0];
/// Where the left hand goes, in the view frame: low and out of the way (the pistol from the hip,
/// D-104), the pouch a shell comes from, up and open while the gravity wand works; both hands
/// round a thing carried (the left the right's mirror); the right flung out after a thrown sword.
pub(crate) const REST_LEFT: Vec3 = v(-0.2, -0.36, -0.34);
pub(crate) const POUCH: Vec3 = v(-0.12, -0.42, -0.3);
pub(crate) const GRAB_LEFT: Vec3 = v(-0.2, -0.17, -0.42);
pub(crate) const CARRY_AT: Vec3 = v(0.13, -0.17, -0.42);
pub(crate) const FLING: Vec3 = v(0.12, -0.08, -0.6);
/// A punch (D-172), the right hand's (the left's its mirror): the fist out at its farthest, and the
/// other hand up by the chin meanwhile; out by `PUNCH_PEAK` of the punch (where it lands,
/// `hands::PUNCH_LAND` of `hands::PUNCH_TICKS`), back by its end.
pub(crate) const PUNCH_TO: Vec3 = v(0.05, -0.12, -0.58);
pub(crate) const GUARD: Vec3 = v(0.14, -0.17, -0.3);
pub(crate) const PUNCH_PEAK: f32 =
    crate::hands::PUNCH_LAND as f32 / crate::hands::PUNCH_TICKS as f32;

/// How far out a punch's fist is (0 to 1) at `q` of the punch.
pub(crate) fn punch_out(q: f32) -> f32 {
    if q < PUNCH_PEAK {
        ss(0.0, PUNCH_PEAK, q)
    } else {
        1.0 - ss(PUNCH_PEAK, 1.0, q)
    }
}
/// A wand's tip, along it from its butt (m; the crystal, the stone, the ring).
pub(crate) const WAND_TIP: f32 = 0.27;
/// Leaning out down the sights (the page's): how far the eye goes, how far it drops, how far
/// the view rolls (m, m, rad; the server's `LEAN_REACH` and `LEAN_DROP`).
pub(crate) const LEAN_ROLL: f32 = 0.22;

/// smoothstep from `a` to `b` (the page's `ss3`).
pub(crate) fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// A jolt round `c` of a working (the page's `bump`).
fn bump(x: f32, c: f32) -> f32 {
    (-((x - c) / 0.045).powi(2)).exp()
}

pub(crate) fn euler(t: Vec3) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, t.y, t.x, t.z)
}

/// The view's turn: the look's yaw and pitch, and its roll leaning out (the camera's).
pub(crate) fn aim_turn(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, yaw, pitch, roll)
}

/// A pose blended toward `to` (place, turn) by `w`, as the page's `blendPose`.
fn blend(at: &mut Vec3, rot: &mut Quat, to: [f32; 6], w: f32) {
    *at = at.lerp(v(to[0], to[1], to[2]), w);
    *rot = rot.slerp(euler(v(to[3], to[4], to[5])), w);
}

/// What the hands are doing, unpacked: how far down the sights (0 to 1); how far through a
/// magazine change, a pump, the bolt and a shell going in (0: none); how far the shotgun is
/// turned down to load (0 to 1).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Doing {
    pub(crate) aim: f32,
    pub(crate) reload: f32,
    pub(crate) pump: f32,
    pub(crate) bolt: f32,
    pub(crate) load: f32,
    pub(crate) load_w: f32,
    pub(crate) kick: f32,
}

impl Doing {
    /// As the record's act and phase say (the page's `doingOf`).
    pub(crate) fn of(act: u8, q: f32) -> Doing {
        let mut d = Doing {
            aim: if act & SIGHTS != 0 { 1.0 } else { 0.0 },
            ..Default::default()
        };
        match act & 15 {
            RELOAD => d.reload = q,
            PUMP => d.pump = q,
            BOLT => d.bolt = q,
            KICK => d.kick = q,
            LOAD => {
                d.load = q;
                d.load_w = 1.0;
            }
            _ => {}
        }
        d
    }
}

/// A thing in hand placed for what the hands are doing, in the view frame: the thing's origin
/// and turn, the right hand's place and its palm's way, the left hand's (none: free), and how
/// far its forend is racked back (m). (The origin and the forend are the page's.)
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub(crate) struct Placed {
    pub(crate) at: Vec3,
    pub(crate) rot: Quat,
    pub(crate) right: Vec3,
    pub(crate) right_palm: Vec3,
    pub(crate) left: Option<Vec3>,
    pub(crate) left_palm: Vec3,
    pub(crate) forend: f32,
}

/// Where the rifle's bolt handle's knob is at `q` of its working (the page's bolt: lifted,
/// drawn back, run home, turned down).
pub(crate) fn knob(q: f32) -> Vec3 {
    let lever = -0.55 + 1.6 * ss(0.0, 0.18, q) * (1.0 - ss(0.78, 0.95, q));
    let back = 0.075 + 0.09 * ss(0.2, 0.45, q) * (1.0 - ss(0.5, 0.75, q));
    v(0.082 * lever.cos(), 0.012 + 0.082 * lever.sin(), back)
}

/// Where a magazine's foot is at `rp` of its change, in its gun's frame (the page's: the
/// pistol's slides out along its raked grip 0.08 m, the rifle's along its own rake 0.1 m).
pub(crate) fn mag_foot(code: u8, rp: f32) -> Vec3 {
    let out = ss(0.12, 0.3, rp) * (1.0 - ss(0.55, 0.78, rp));
    if code == 3 {
        v(0.0, -0.085, 0.015) + Quat::from_rotation_x(-0.25) * v(0.0, -0.08 * out - 0.072, 0.0)
    } else {
        v(0.0, -0.0275, -0.125) + Quat::from_rotation_x(0.15) * v(-0.008, -0.1 * out - 0.118, 0.0)
    }
}

/// Where the hand behind a shell is at `l` of its going in, in the shotgun's frame (the page's:
/// up under the port, up into it, forward into the tube).
pub(crate) fn shell_hand(l: f32) -> Vec3 {
    let (a, b, c) = (ss(0.0, 0.45, l), ss(0.45, 0.7, l), ss(0.7, 0.97, l));
    let lerp = |x: f32, y: f32, t: f32| x + (y - x) * t;
    v(
        lerp(0.05, 0.0, a),
        lerp(lerp(-0.12, -0.052, a), -0.014, b) - 0.016,
        lerp(lerp(-0.04, -0.115, a), -0.18, c) + 0.03,
    )
}

/// `code`'s hold placed for what the hands are doing, from `extra` (the page's sway and kick,
/// none here: place and YXZ turn added to the hold's) (the page's `placeHeld`, the same sums).
pub(crate) fn place(code: u8, d: Doing) -> Option<Placed> {
    let (_, t) = HOLDS.iter().find(|h| h.0 == code)?;
    let mut at = t[0].lerp(t[2], d.aim);
    let mut e = t[1].lerp(t[3], d.aim);
    if code == 14 && d.kick > 0.0 && d.kick < 1.0 {
        // (a shell's kick: thrown back and up, settling)
        let k = (1.0 - d.kick).powi(2);
        at += v(0.0, SHOTGUN_KICK[1] * k, SHOTGUN_KICK[0] * k);
        e.x += (SHOTGUN_KICK[2] - 0.2 * d.aim) * k;
    }
    let mut rot = euler(e);
    let mags = code == 3 || code == 13;
    if mags && d.reload > 0.0 {
        let rp = d.reload;
        let to = if code == 3 {
            PISTOL_RELOAD
        } else {
            RIFLE_RELOAD
        };
        blend(
            &mut at,
            &mut rot,
            to,
            ss(0.0, 0.12, rp) * (1.0 - ss(0.86, 1.0, rp)),
        );
        at += rot * v(0.0, 0.006 * bump(rp, 0.79), 0.0);
    }
    let mut stroke = 0.0;
    if code == 14 {
        if d.load_w > 0.001 {
            blend(
                &mut at,
                &mut rot,
                SHOTGUN_LOAD,
                smooth(d.load_w.clamp(0.0, 1.0)),
            );
        }
        let q = d.pump;
        if q > 0.0 && q < 1.12 {
            stroke = ss(0.04, 0.38, q) * (1.0 - ss(0.52, 0.85, q));
            blend(
                &mut at,
                &mut rot,
                SHOTGUN_PUMP,
                ss(0.0, 0.22, q) * (1.0 - ss(0.84, 1.1, q)),
            );
            rot *= Quat::from_rotation_x(0.07 * (bump(q, 0.38) + 1.4 * bump(q, 0.85)));
            at += rot * v(0.0, 0.0, 0.025 * bump(q, 0.38) - 0.03 * bump(q, 0.85));
        }
    }
    let bolt = code == 13 && d.bolt > 0.0 && d.bolt < 1.0;
    let mut bolt_w = 0.0;
    if bolt {
        let q = d.bolt;
        let w = smooth(((std::f32::consts::PI * q).sin() * 2.5).min(1.0));
        bolt_w = w;
        // (brought to where it is worked, the left hand taking it there; a jolt as the bolt is
        // drawn and run home)
        blend(&mut at, &mut rot, RIFLE_BOLT, w);
        rot *= Quat::from_rotation_x(0.05 * (bump(q, 0.45) + bump(q, 0.75)));
    }
    let to_view = |p: Vec3| at + rot * p;
    let mut right = to_view(t[4]);
    let mut right_palm = rot * -Vec3::X;
    if bolt {
        let q = d.bolt;
        let bw = ss(0.0, 0.12, q) * (1.0 - ss(0.88, 1.0, q));
        right = to_view(t[4].lerp(knob(q), bw));
        right_palm = right_palm.lerp(rot * -Vec3::Y, bw).normalize();
    }
    let left = (t[5] != Vec3::ZERO).then(|| {
        let mut l = t[5];
        l.z += 0.1 * stroke;
        let mut lp = to_view(l);
        if code == 3 || code == 13 {
            // (from the hip the pistol in one hand, the other low, so the rounds up its grip
            // show, D-104; the rifle carried so too, D-106's addition, the left hand taking it
            // to work the bolt)
            lp = lp.lerp(REST_LEFT, (1.0 - d.aim) * (1.0 - bolt_w));
        }
        if mags && d.reload > 0.0 {
            let rp = d.reload;
            let lw = ss(0.04, 0.16, rp) * (1.0 - ss(0.82, 0.96, rp));
            let mut m = to_view(mag_foot(code, rp));
            m.y -= 0.05 * ss(0.32, 0.42, rp) * (1.0 - ss(0.48, 0.58, rp));
            lp = lp.lerp(m, lw);
        }
        if code == 14 && d.load_w > 0.01 {
            let l = d.load;
            let to = if l > 0.0 && l < 0.97 {
                to_view(shell_hand(l))
            } else {
                POUCH
            };
            lp = lp.lerp(to, d.load_w.clamp(0.0, 1.0));
        }
        lp
    });
    let left_palm = rot
        * if code == 3 && d.reload <= 0.0 {
            Vec3::X
        } else {
            Vec3::Y
        };
    Some(Placed {
        at,
        rot,
        right,
        right_palm,
        left,
        left_palm,
        forend: 0.1 * stroke,
    })
}

/// The arms as the body file builds them: for each side (left, right) the shoulder in the
/// chest's frame; the upper arm's shoulder and its bone to the elbow, the forearm's elbow and its
/// bone to the hand's middle, each in its own part's frame.
#[derive(Clone, Debug)]
pub(crate) struct Build {
    shoulder: [Vec3; 2],
    upper_joint: [Vec3; 2],
    upper_bone: [Vec3; 2],
    fore_joint: [Vec3; 2],
    fore_bone: [Vec3; 2],
    pub(crate) grip: [Vec3; 2],
}

/// The hand's middle on a forearm (its own frame): the faces wholly in its last `HAND_LEN`
/// toward the hand (+y for the left arm, -y for the right), their corners' mean, as the page
/// finds the hands it lights (D-78); without a mesh, that far in from the capsule's end.
pub(crate) fn hand_middle(part: &h::PartSpec, sign: f32) -> Vec3 {
    let fallback = || match part.geometry {
        h::Geometry::Capsule {
            half_height,
            radius,
        } => Vec3::Y * sign * (half_height + radius - HAND_LEN / 2.0),
        h::Geometry::Box(b) => Vec3::Y * sign * (b.y - HAND_LEN / 2.0),
    };
    let Some(m) = part.mesh.as_ref() else {
        return fallback();
    };
    let end = m
        .vertices
        .iter()
        .map(|(p, _)| sign * p.y)
        .fold(f32::NEG_INFINITY, f32::max);
    let (mut sum, mut n) = (Vec3::ZERO, 0);
    for f in &m.faces {
        let c = f.map(|i| m.vertices[i as usize].0);
        if c.iter().all(|p| sign * p.y > end - HAND_LEN) {
            sum += c[0] + c[1] + c[2];
            n += 3;
        }
    }
    if n == 0 { fallback() } else { sum / n as f32 }
}

impl Build {
    pub(crate) fn of(spec: &h::Spec) -> Build {
        let mut b = Build {
            shoulder: [Vec3::ZERO; 2],
            upper_joint: [Vec3::ZERO; 2],
            upper_bone: [Vec3::ZERO; 2],
            fore_joint: [Vec3::ZERO; 2],
            fore_bone: [Vec3::ZERO; 2],
            grip: [Vec3::ZERO; 2],
        };
        let chest = &spec.parts[h::CHEST];
        for (s, (up, fo, sign)) in [
            (h::UPPER_ARM_L, h::FOREARM_L, 1.0f32),
            (h::UPPER_ARM_R, h::FOREARM_R, -1.0),
        ]
        .into_iter()
        .enumerate()
        {
            let (u, f) = (&spec.parts[up], &spec.parts[fo]);
            let (iu, iff) = (
                h::bind_rotation(up).inverse(),
                h::bind_rotation(fo).inverse(),
            );
            b.shoulder[s] = h::bind_rotation(h::CHEST).inverse() * (u.joint - chest.centre);
            b.upper_joint[s] = iu * (u.joint - u.centre);
            b.upper_bone[s] = iu * (f.joint - u.joint);
            b.fore_joint[s] = iff * (f.joint - f.centre);
            b.grip[s] = hand_middle(f, sign);
            b.fore_bone[s] = b.grip[s] - b.fore_joint[s];
        }
        b
    }

    /// What the page poses your own arms by (D-106: in your view they are posed each frame, from
    /// your eye, as the server poses them), with the chest where it stands from the eye (the view
    /// looking level ahead: x right, y up, -z ahead).
    pub(crate) fn page_json(&self, chest: (Vec3, Quat)) -> Value {
        let a = |v: Vec3| [v.x, v.y, v.z];
        json!({
            "shoulder": self.shoulder.map(a), "upper_joint": self.upper_joint.map(a),
            "upper_bone": self.upper_bone.map(a), "fore_joint": self.fore_joint.map(a),
            "fore_bone": self.fore_bone.map(a), "grip": self.grip.map(a),
            "chest": a(chest.0), "chest_q": [chest.1.x, chest.1.y, chest.1.z, chest.1.w],
        })
    }

    /// How far a hand reaches from its shoulder at most (m).
    #[cfg(test)]
    pub(crate) fn reach(&self, side: usize) -> f32 {
        self.upper_bone[side].length() + self.fore_bone[side].length()
    }

    /// Where a shoulder is with the chest at `chest`.
    pub(crate) fn shoulder(&self, side: usize, chest: (Vec3, Quat)) -> Vec3 {
        chest.0 + chest.1 * self.shoulder[side]
    }

    /// Side `side`'s arm (0 left, 1 right) reaching from its shoulder (the chest at `chest`) for
    /// `hand` with its palm toward `palm`, its elbow toward `pole`: the upper arm's and the
    /// forearm's centres and turns. Out of reach, the arm points at it, straight.
    pub(crate) fn arm(
        &self,
        side: usize,
        chest: (Vec3, Quat),
        hand: Vec3,
        palm: Vec3,
        pole: Vec3,
    ) -> [(Vec3, Quat); 2] {
        let s = self.shoulder(side, chest);
        let (a, b) = (
            self.upper_bone[side].length(),
            self.fore_bone[side].length(),
        );
        let to = hand - s;
        let u = to.try_normalize().unwrap_or(chest.1 * Vec3::Z);
        let d = to.length().clamp((a - b).abs() + 1e-3, a + b - 1e-4);
        let mut w = pole - u * pole.dot(u);
        if w.length_squared() < 1e-8 {
            w = u.any_orthonormal_vector();
        }
        let w = w.normalize();
        let ca = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
        let e = s + (u * ca + w * (1.0 - ca * ca).max(0.0).sqrt()) * a;
        let reached = s + u * d;
        let fr = frame(self.fore_bone[side], PALM, reached - e, palm);
        let ur = frame(self.upper_bone[side], PALM, e - s, fr * PALM);
        [
            (s - ur * self.upper_joint[side], ur),
            (e - fr * self.fore_joint[side], fr),
        ]
    }

    /// Where a forearm posed at `part` has its hand's middle.
    #[cfg(test)]
    pub(crate) fn hand_at(&self, side: usize, part: (Vec3, Quat)) -> Vec3 {
        part.0 + part.1 * self.grip[side]
    }
}

/// The turn taking `la` to `wa` and, as near as it goes, `lb` to `wb`.
fn frame(la: Vec3, lb: Vec3, wa: Vec3, wb: Vec3) -> Quat {
    let la = la.normalize();
    let lb = (lb - la * lb.dot(la)).normalize();
    let wa = wa.try_normalize().unwrap_or(la);
    let mut wb = wb - wa * wb.dot(wa);
    if wb.length_squared() < 1e-8 {
        wb = wa.any_orthonormal_vector();
    }
    let wb = wb.normalize();
    let l = glam::Mat3::from_cols(la, lb, la.cross(lb));
    let w = glam::Mat3::from_cols(wa, wb, wa.cross(wb));
    Quat::from_mat3(&(w * l.transpose())).normalize()
}

/// The steering wheel per model, in its car's frame (x its left, y up, z its nose): its middle,
/// its radius, how far its top leans away (the page's `DASH`, held equal by a test).
/// (D-153: the jeeps', the trucks' and the works machines' moved so the top quarter of each is on
/// the screen with its dials in sight over it, play's `tests/sightlines.rs`)
pub(crate) fn wheel_of(model: &str) -> Option<(Vec3, f32, f32)> {
    Some(match model {
        "sedan" | "police" | "wagon" => (v(0.38, 0.31, 0.33), 0.19, 0.44),
        // (D-109: as the sedan's, from their own seats: the hatch's 8 cm further forward and 5
        // cm lower; the mini's from its seat as the sedan's, nearer the middle and further back
        // since it was made smaller than the hatch, D-109's 2026-11-06 addition)
        "hatch" => (v(0.36, 0.26, 0.41), 0.18, 0.44),
        "mini" => (v(0.33, 0.32, 0.23), 0.18, 0.44),
        // (D-117: the saloon's small sporting wheel, the rally car's near the driver, upright)
        "saloon" => (v(0.38, 0.29, 0.25), 0.18, 0.44),
        "rally" => (v(0.37, 0.28, 0.33), 0.175, 0.36),
        // (D-145: the roadster's small wheel low and near, under its dials)
        "roadster" | "roadcop" => (v(0.38, 0.27, 0.22), 0.17, 0.5),
        "jeep" | "jeep2" => (v(0.27, 0.94, 0.12), 0.19, 0.5),
        "dually" => (v(0.45, 1.055, 0.9), 0.2, 0.55),
        // (the bus's big wheel laid back 1 rad, D-111; D-153's third round: near its old place, 4 cm
        // higher and 5 cm further on, before its cluster, which is 10 cm further on)
        "bus" => (v(0.62, 1.09, 2.17), 0.25, 1.0),
        "cyber" | "cybercop" => (v(0.42, 1.14, 0.88), 0.18, 0.45),
        // (the 18-wheeler's big wheel, lying flatter, D-112)
        "semi" => (v(0.55, 0.95, 1.9), 0.24, 0.55),
        "jeep3" => (v(0.38, 0.68, 0.5), 0.19, 0.5),
        "jeep4" => (v(0.38, 0.79, 0.5), 0.19, 0.5),
        // (D-153: the muscle car's lower and laid back, as the lowrider's, under its dials)
        "muscle" => (v(0.4, 0.22, 0.3), 0.2, 0.75),
        // (D-141: the lowrider's big thin wheel, laid back, low under its dials, D-141's addition)
        "lowrider" => (v(0.42, 0.36, 0.3), 0.2, 0.75),
        "trackcar" => (v(0.24, 0.4, 0.3), 0.15, 0.35),
        // (D-118: the pickup's from its bench; the van's high and laid back, as a truck's)
        "pickup" => (v(0.37, 0.62, 0.3), 0.19, 0.5),
        "van" => (v(0.45, 1.015, 1.15), 0.2, 0.75),
        // (D-155: the stretch limo's from its seat, as the pickup's from its bench)
        "limo" => (v(0.45, 0.77, 0.25), 0.19, 0.5),
        // (D-132: the monster truck's high in its cab, a truck's)
        "monster" => (v(0.42, 1.78, 0.35), 0.2, 0.35),
        // (D-133: the dump truck's big wheel from its bench, laid back as the van's)
        "dump" => (v(0.5, 1.165, 0.9), 0.22, 0.75),
        // (D-142: the bulldozer's small wheel on a column before its seat, in the middle)
        "dozer" => (v(0.0, 1.26, -0.37), 0.17, 0.6),
        // (D-142: the steamroller's on a column before its seat on its deck)
        "roller" => (v(0.0, 1.4, 0.65), 0.18, 0.75),
        // (D-143: the trash truck's cab is the dump truck's)
        "trash" | "loader" => (v(0.5, 1.165, 0.9), 0.22, 0.75),
        // (D-147: the tow truck's cab is the dump truck's, D-153's placing with it)
        "tow" => (v(0.5, 1.165, 0.9), 0.22, 0.75),
        _ => return None,
    })
}

/// The wheel turns this much for a full lock (rad: the page's `car.steer * 2.4`); the hands go
/// with it this far at most, and slide on the rim past it.
const WHEEL_TURN: f32 = 2.4;
const HANDS_TURN: f32 = 1.0;

/// Handlebars per model, in its frame (D-109, the tuk tuk's): where they turn, half their width
/// to the grips, and how far their axis leans back (rad: the page turns its `bars` panel about
/// such an axis, `BAR_OBJ_AXIS`, by the steer's sixth of a half turn).
pub(crate) fn bars_of(model: &str) -> Option<(Vec3, f32, f32)> {
    Some(match model {
        "tuktuk" => (v(0.0, 0.7, 0.86), 0.31, 0.44),
        // (the bikes' `bars` panels, their grips 5 cm in from the ends, D-192: the page turns them
        // as the tuk tuk's)
        "motorbike" => (v(0.0, 0.42, 0.55), 0.30, 0.44),
        "ebike" => (v(0.0, 0.7, 0.36), 0.25, 0.44),
        _ => return None,
    })
}

/// The helicopter's cyclic stick's grip in its frame (the page's `DASH.heli.stick`, its grip 3 cm
/// over it, D-134), which the pilot's right hand holds (D-192).
pub(crate) fn stick_of(model: &str) -> Option<Vec3> {
    Some(match model {
        "heli" => v(0.28, 0.45, 0.66),
        // (the attack helicopter's, before its pilot's seat in the middle, D-205)
        "gunship" => v(0.0, 0.62, 0.85),
        _ => return None,
    })
}

/// Where the hands hold a wheel (`wheel_of`) turned by `steer` (-1 to 1 of its lock), in its
/// car's frame: the left's and the right's places and palms, at ten and two. On handlebars
/// (`bars_of`), at the grips, palms down, as the bars turn. `k`: the size the car was made at
/// against its file's lengths (`VehicleFile::made_at`), the wheel's place and size times it.
pub(crate) fn on_wheel(model: &str, steer: f32, k: f32) -> Option<[(Vec3, Vec3); 2]> {
    if let Some((c, half, rake)) = bars_of(model) {
        let axis = v(0.0, rake.cos(), -rake.sin());
        let turn =
            Quat::from_axis_angle(axis, -steer.clamp(-1.0, 1.0) * std::f32::consts::PI / 6.0);
        return Some([1.0f32, -1.0].map(|side| {
            let p = (c + turn * v(side * half, 0.0, 0.0)) * k;
            (p, (turn * v(0.0, -1.0, 0.25)).normalize())
        }));
    }
    let (c, r, tilt) = wheel_of(model)?;
    let (c, r) = (c * k, r * k);
    let lean = Quat::from_rotation_x(tilt);
    let turn = (steer.clamp(-1.0, 1.0) * WHEEL_TURN).clamp(-HANDS_TURN, HANDS_TURN);
    let spin = Quat::from_rotation_z(turn);
    let ahead = lean * Vec3::Z;
    let a = std::f32::consts::FRAC_PI_3;
    Some([1.0f32, -1.0].map(|side| {
        let p = c + lean * (spin * v(side * r * a.sin(), r * a.cos(), 0.0));
        (p, (ahead + (c - p).normalize_or_zero() * 0.6).normalize())
    }))
}

impl Game {
    /// What player `k`'s hands are doing now (`Sent`) and the code of what is in them.
    pub(crate) fn hands_now(&self, k: usize) -> (u8, Sent) {
        let p = &self.players[k];
        let code = held_code(p.slot, p.gun, p.wand_in_hand());
        let mut act = REST;
        let mut q = 0.0f32;
        let tick = self.tick;
        let left = |end: u64, len: u64| 1.0 - end.saturating_sub(tick) as f32 / len.max(1) as f32;
        match (code, p.gun) {
            (3 | 13 | 14, Some(g)) => {
                let spec = g.kind.spec();
                if p.arms.pump_at != 0 && spec.cycle > 0 {
                    act = if g.kind == guns::Kind::Shotgun {
                        PUMP
                    } else {
                        BOLT
                    };
                    q = left(p.arms.pump_at, spec.cycle);
                } else if p.reload_at != 0 {
                    act = if g.kind == guns::Kind::Shotgun {
                        LOAD
                    } else {
                        RELOAD
                    };
                    q = left(p.reload_at, spec.reload);
                } else if g.kind == guns::Kind::Shotgun
                    && p.arms.shot_at != 0
                    && (tick.saturating_sub(p.arms.shot_at) as f32 * DT) < KICK_SECS
                {
                    act = KICK;
                    q = tick.saturating_sub(p.arms.shot_at) as f32 * DT / KICK_SECS;
                } else if p.arms.undo_at > tick {
                    // (a reload let go of, D-195: the same act run back to its start)
                    act = if g.kind == guns::Kind::Shotgun {
                        LOAD
                    } else {
                        RELOAD
                    };
                    q = p.arms.undo_q * (p.arms.undo_at - tick) as f32
                        / p.arms.undo_len.max(1) as f32;
                }
                if p.input.aim {
                    act |= SIGHTS;
                }
            }
            (2, _) if p.sword_away => {
                act = AWAY;
                if let Some(t) = self
                    .thrown
                    .iter()
                    .filter(|t| t.by == p.id)
                    .map(|t| t.from)
                    .max()
                {
                    let age = tick.saturating_sub(t) as f32 * DT;
                    if age < THROW_SECS {
                        act |= THROW;
                        q = age / THROW_SECS;
                    }
                }
            }
            (1, _) if p.hand.down.is_some() || p.hand.erase_from.is_some() => act = GRAB,
            _ => {}
        }
        // (the bare hands, each its own, D-172's addition: its doing and its jab's phase)
        let mut two: Option<u8> = None;
        if code == 0 {
            let (mut kinds, mut phases) = (0u8, 0u8);
            for (s, h) in p.bare.hands.iter().enumerate() {
                let kind = match (h.punch, h.held) {
                    (Some(_), _) => JAB,
                    (None, Some(_)) if h.point => GRIP,
                    (None, Some(_)) => BEAR,
                    (None, None) => 0,
                };
                if let Some(from) = h.punch {
                    let q = tick.saturating_sub(from) as f32 / crate::hands::PUNCH_TICKS as f32;
                    phases |= ((q.clamp(0.0, 1.0) * 15.0).round() as u8) << (4 * s);
                }
                kinds |= kind << (2 * s);
            }
            if kinds != 0 {
                act = TWO | kinds;
                two = Some(phases);
            }
        }
        // (getting into a seat by E, D-172)
        if let Some(e) = self.entering(k) {
            act = ENTER;
            q = e;
        }
        // (getting in or out along a path, D-193: the page's eye rides the head)
        if let Some((way, share)) = self.transit_share(k) {
            act = match way {
                crate::transit::Way::CarIn
                | crate::transit::Way::BikeOn
                | crate::transit::Way::SitUp => ENTER,
                _ => OUT,
            };
            q = share;
        }
        let lean = if p.mode == Mode::Walk { p.lean } else { 0.0 };
        let mut sent = Sent::new(p.input.pitch, act, q).leaning(lean);
        if let (Some(phases), true) = (two, act & TWO != 0) {
            sent.phase = phases;
        }
        (code, sent)
    }

    /// Player `k`'s eye as their view has it and the view's turn, from the record's numbers
    /// (`Sent`): on foot over the feet, leaned out as the walls let them (the eye moved and the view
    /// rolled); riding, the eye on the seat. None thrown, dead or at a wheel.
    pub(crate) fn view_of(&self, k: usize, sent: Sent) -> Option<(Vec3, Quat)> {
        let p = &self.players[k];
        let yaw = p.input.yaw;
        match p.mode {
            Mode::Walk => {
                let feet = Vec3::from(self.world.character(p.character?).ok()?.position());
                let lean = sent.lean();
                let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
                let eye = feet + Vec3::Y * (HEIGHT - 0.18) + right * (lean * LEAN_REACH)
                    - Vec3::Y * (lean.abs() * LEAN_DROP);
                Some((eye, aim_turn(yaw, sent.pitch(), -LEAN_ROLL * lean)))
            }
            Mode::Ride { .. } => Some((self.hand_eye(k)?, aim_turn(yaw, sent.pitch(), 0.0))),
            // (stuck at the wheel of a wreck: free in the seat, as riding, D-196)
            Mode::Drive { .. } if self.is_stuck(k) => {
                Some((self.hand_eye(k)?, aim_turn(yaw, sent.pitch(), 0.0)))
            }
            _ => None,
        }
    }

    /// Where player `k`'s gravity wand's tip is now, as everyone draws it (D-106: its shots
    /// leave from there); none without it in hand.
    pub(crate) fn wand_tip(&self, k: usize) -> Option<Vec3> {
        let (code, sent) = self.hands_now(k);
        // (the spell wand's too, held as the gravity wand is, D-177)
        if code != 1 && code != 6 {
            return None;
        }
        let (eye, look) = self.view_of(k, sent)?;
        let pl = place(code, Doing::of(sent.act, sent.phase()))?;
        Some(eye + look * (pl.at + pl.rot * v(0.0, 0.0, -WAND_TIP)))
    }

    /// A shot of player `k`'s gravity wand set off from its tip toward where the eye's line meets
    /// within `reach` (so it goes where they look): where it starts and its way. Should the line
    /// from the eye to the tip pass through something (against a wall), it starts short of that,
    /// on the eye's side; without the wand drawn, `ahead` m along the look.
    pub(crate) fn from_the_tip(
        &self,
        k: usize,
        eye: Vec3,
        look: Vec3,
        reach: f32,
        ahead: f32,
    ) -> (Vec3, Vec3) {
        let own = self.own_bodies(k);
        let filter = seats::tool_filter(&own);
        let cast = |from: Vec3, d: Vec3| {
            self.world
                .cast_ray(&oxijolt::RayCast::new(v3(from), d.into()), &filter)
                .ok()
                .flatten()
                .map(|h| h.fraction)
        };
        let target = eye + look * reach * cast(eye, look * reach).unwrap_or(1.0);
        let start = match self.wand_tip(k) {
            Some(tip) => {
                let d = tip - eye;
                match cast(eye, d) {
                    Some(f) => eye + d * (f - 0.05 / d.length().max(1e-3)).max(0.0),
                    None => tip,
                }
            }
            None => eye + look * ahead,
        };
        let way = target - start;
        let dir = if way.dot(look) > 0.05 {
            way.normalize()
        } else {
            look
        };
        (start, dir)
    }

    /// Every player's arms posed for what they hold (the module's note), after their bodies
    /// (`pose_puppets`); and what each one's record will say of their hands.
    pub(crate) fn pose_arms(&mut self) {
        let Some(kit) = self.pkit.as_ref() else {
            return;
        };
        let b = &kit.arms;
        let mut out: Vec<(usize, Sent, Vec<(usize, (Vec3, Quat))>)> = Vec::new();
        for k in 0..self.players.len() {
            let Some(posed) = self.players[k].stride.pose.as_ref() else {
                out.push((k, Sent::default(), Vec::new()));
                continue;
            };
            let (code, sent) = self.hands_now(k);
            // (stuck at the wheel of a wreck, the arms are free as riding, D-196)
            let free = self.is_stuck(k);
            let p = &self.players[k];
            let chest = posed[h::CHEST];
            let mut set = Vec::new();
            // the elbows down and out (the body's left is its +x)
            let pole = |side: usize| chest.1 * v(if side == 0 { 0.6 } else { -0.6 }, -1.0, -0.3);
            match p.mode {
                m if matches!(m, Mode::Walk | Mode::Ride { .. }) || free => {
                    // (from the eye as the view has it, D-106: what you hold is where your own view
                    // holds it)
                    let Some((eye, look)) = self.view_of(k, sent) else {
                        out.push((k, sent, Vec::new()));
                        continue;
                    };
                    let to_world = |a: Vec3| eye + look * a;
                    let kind = sent.act & 15;
                    // (getting in: the arms come as the body does, D-172; out too, D-193)
                    if kind == ENTER || kind == OUT {
                        out.push((k, sent, Vec::new()));
                        continue;
                    }
                    let blade = p.blade.as_ref().filter(|bl| code == 2 && bl.len() > 8);
                    if let Some(bl) = blade {
                        // the sword lit: the hilt where the server's blade is (D-90)
                        let dir = (bl[8] - bl[0]).normalize_or_zero();
                        let hand = bl[0] - dir * BLADE_FROM + dir * WAND_GRIP;
                        let palm = look * -Vec3::X;
                        set.push((1, b.arm(1, chest, hand, palm, pole(1))));
                    } else if sent.act & AWAY != 0 {
                        if kind == THROW {
                            let q = sent.phase();
                            let rest = place(2, Doing::default()).map_or(FLING, |pl| pl.right);
                            let at = rest.lerp(FLING, (std::f32::consts::PI * q).sin());
                            set.push((1, b.arm(1, chest, to_world(at), look * -Vec3::X, pole(1))));
                        }
                    } else if code == 0 && sent.act & TWO != 0 {
                        // the bare hands, each its own (D-172's addition): a jab out and back from
                        // the chin, a grab on the very point it holds, a light thing carried before
                        // you on its side (a loose wheel by its tread, D-200); a hand at rest
                        // swings with the walk
                        let hold =
                            |s: usize| p.bare.hands[s].held.and_then(|hb| pose(&self.world, hb));
                        for s in 0..2usize {
                            let x = if s == 1 { 1.0 } else { -1.0 };
                            let mirror = |a: Vec3| v(a.x * x, a.y, a.z);
                            let palm_in = look * v(-x, -0.3, 0.0).normalize();
                            match two_kind(sent.act, s) {
                                JAB => {
                                    let out_q = punch_out(two_phase(sent.phase, s));
                                    let fist = mirror(GUARD).lerp(mirror(PUNCH_TO), out_q);
                                    set.push((
                                        s,
                                        b.arm(s, chest, to_world(fist), palm_in, pole(s)),
                                    ));
                                }
                                GRIP => {
                                    if let Some((c, r)) = hold(s) {
                                        let at = c + r * p.bare.hands[s].pinch;
                                        let palm = (at - eye).normalize_or(look * Vec3::NEG_Z);
                                        set.push((s, b.arm(s, chest, at, palm, pole(s))));
                                    }
                                }
                                BEAR => {
                                    // (a loose wheel carried, D-200: each hand on its tread at
                                    // its side, so everyone sees it held and offered up to a hub)
                                    let on_wheel = p.bare.hands[s].held.and_then(|hb| {
                                        let l = self.wheels.loose.iter().find(|l| l.body == hb)?;
                                        let (c, _) = pose(&self.world, hb)?;
                                        let side = (look * Vec3::X).with_y(0.0).normalize_or_zero();
                                        Some(c + side * (x * l.r * 0.85) + Vec3::Y * (l.r * 0.3))
                                    });
                                    let palm = look * v(-x, 0.0, 0.0);
                                    let at = on_wheel.unwrap_or_else(|| to_world(mirror(CARRY_AT)));
                                    set.push((s, b.arm(s, chest, at, palm, pole(s))));
                                }
                                _ => {}
                            }
                        }
                    } else if let Some(pl) = place(code, Doing::of(sent.act, sent.phase())) {
                        set.push((
                            1,
                            b.arm(1, chest, to_world(pl.right), look * pl.right_palm, pole(1)),
                        ));
                        if let Some(l) = pl.left {
                            set.push((
                                0,
                                b.arm(0, chest, to_world(l), look * pl.left_palm, pole(0)),
                            ));
                        } else if kind == GRAB {
                            // (the gravity wand at work: the left hand up and open)
                            let palm = look * v(0.5, 0.2, -1.0).normalize();
                            set.push((0, b.arm(0, chest, to_world(GRAB_LEFT), palm, pole(0))));
                        }
                    } else if matches!(p.mode, Mode::Ride { .. }) || free {
                        // riding with nothing in hand: the hands on the thighs
                        for (side, thigh) in [(0usize, h::THIGH_L), (1, h::THIGH_R)] {
                            let (c, r) = posed[thigh];
                            let at = c + r * v(0.0, -0.1, 0.06) + Vec3::Y * 0.1;
                            set.push((side, b.arm(side, chest, at, -Vec3::Y, pole(side))));
                        }
                    }
                }
                // (getting in by E: the arms come as the body does, D-172; along a path they reach
                // for the wheel or the bars at its end, and let go of them at its start, D-193)
                Mode::Drive { .. }
                    if matches!(sent.act & 15, ENTER | OUT) && p.transit.is_none() => {}
                Mode::Drive { veh } => {
                    let v = &self.vehs[veh];
                    // (a bike's bars where its rider's hands have them, as the page turns them)
                    let steer = v.built.rider.as_ref().map_or(v.steer, |r| r.bars());
                    if let (Some(at), Some(cp)) =
                        (stick_of(v.model), pose(&self.world, v.built.chassis))
                    {
                        // (the helicopter's cyclic in the right hand, the left on the thigh, D-192)
                        set.push((
                            1,
                            b.arm(1, chest, cp.0 + cp.1 * at, cp.1 * Vec3::X, pole(1)),
                        ));
                        let (c, r) = posed[h::THIGH_L];
                        let at = c + r * Vec3::new(0.0, -0.1, 0.06) + Vec3::Y * 0.1;
                        set.push((0, b.arm(0, chest, at, -Vec3::Y, pole(0))));
                    } else if let (Some(hands), Some(cp)) = (
                        on_wheel(v.model, steer, v.file.made_at()),
                        pose(&self.world, v.built.chassis),
                    ) {
                        for (side, (at, palm)) in hands.into_iter().enumerate() {
                            set.push((
                                side,
                                b.arm(side, chest, cp.0 + cp.1 * at, cp.1 * palm, pole(side)),
                            ));
                        }
                    } else if v.model == crate::cab::MODEL {
                        // (no wheel to hold, the cybercab's, D-148: the hands on the thighs, as a
                        // passenger's with nothing in hand)
                        for (side, thigh) in [(0usize, h::THIGH_L), (1, h::THIGH_R)] {
                            let (c, r) = posed[thigh];
                            let at = c + r * Vec3::new(0.0, -0.1, 0.06) + Vec3::Y * 0.1;
                            set.push((side, b.arm(side, chest, at, -Vec3::Y, pole(side))));
                        }
                    }
                }
                Mode::Beam { car } => {
                    let steer = self.beam_dials(car).3;
                    let cp = self.beams[car].body.frame();
                    if let Some(hands) = on_wheel(self.beams[car].model, steer, 1.0) {
                        for (side, (at, palm)) in hands.into_iter().enumerate() {
                            set.push((
                                side,
                                b.arm(side, chest, cp.0 + cp.1 * at, cp.1 * palm, pole(side)),
                            ));
                        }
                    }
                }
                _ => {}
            }
            let parts: Vec<(usize, (Vec3, Quat))> = set
                .into_iter()
                .flat_map(|(side, [u, f])| {
                    let (up, fo) = if side == 0 {
                        (h::UPPER_ARM_L, h::FOREARM_L)
                    } else {
                        (h::UPPER_ARM_R, h::FOREARM_R)
                    };
                    [(up, u), (fo, f)]
                })
                .collect();
            // (along a path into a seat, the hands reach the wheel over its last quarter; out, they
            // let go of it over its first, D-193)
            let reach = match (p.mode, sent.act & 15) {
                (Mode::Drive { .. } | Mode::Beam { .. }, ENTER) => {
                    Some(crate::transit::ease((sent.phase() - 0.72) / 0.28))
                }
                (Mode::Drive { .. } | Mode::Beam { .. }, OUT) => {
                    Some(1.0 - crate::transit::ease(sent.phase() / 0.22))
                }
                _ => None,
            };
            let parts = match reach {
                Some(w) => parts
                    .into_iter()
                    .map(|(i, (c, r))| {
                        let (pc, pr) = posed[i];
                        (i, (pc.lerp(c, w), pr.slerp(r, w).normalize()))
                    })
                    .collect(),
                None => parts,
            };
            out.push((k, sent, parts));
        }
        let posing = !self.no_arms;
        for (k, sent, parts) in out {
            let p = &mut self.players[k];
            p.hands = sent;
            if !posing {
                continue;
            }
            if let Some(pose) = p.stride.pose.as_mut() {
                for (i, pr) in parts {
                    if pr.0.is_finite() && pr.1.is_finite() {
                        pose[i] = pr;
                    }
                }
            }
        }
    }
}

/// The page's table of holds, as its `HOLD3` line reads (`the_pages_holds_are_these`).
#[cfg(test)]
pub(crate) fn page_holds() -> String {
    let f = |x: f32| {
        let s = format!("{x}");
        if s == "-0" { "0".to_string() } else { s }
    };
    let v3 = |p: Vec3| format!("[{}, {}, {}]", f(p.x), f(p.y), f(p.z));
    let rows: Vec<String> = HOLDS
        .iter()
        .map(|(c, t)| {
            format!(
                "{c}: [{}]",
                t.iter().map(|p| v3(*p)).collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    format!("const HOLD3 = {{ {} }};", rows.join(", "))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::guns::{Gun, Kind};
    use crate::wounds::Zone;

    /// A game with `n` players on a floor of their own at x = 1000, away from the horde.
    pub(crate) fn far(n: usize) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            drop(rx);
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

    pub(crate) fn put(g: &mut Game, k: usize, at: Vec3) {
        let cid = g.players[k].character.expect("on foot");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(at.with_y(0.05)))
            .unwrap();
        g.players[k].vel = Vec3::ZERO;
    }

    fn feet_of(g: &Game, k: usize) -> Vec3 {
        Vec3::from(
            g.world
                .character(g.players[k].character.expect("on foot"))
                .unwrap()
                .position(),
        )
    }

    /// What player `k` holds for these tests: a gun, a wand's power or the hands.
    #[derive(Clone, Copy)]
    pub(crate) enum Item {
        Gun(Kind, bool),
        Wand(Tool),
        Hands,
    }

    pub(crate) fn give(g: &mut Game, k: usize, item: Item) {
        let p = &mut g.players[k];
        match item {
            Item::Gun(kind, sights) => {
                p.gun = Some(Gun::full(kind));
                p.slot = 1;
                p.wand = None;
                p.input.aim = sights;
            }
            Item::Wand(t) => {
                p.gun = None;
                p.slot = match t {
                    Tool::Sword => 2,
                    Tool::Beam => 3,
                    Tool::Contraption => 4,
                    Tool::Connect => 5,
                    Tool::Spell => 6,
                };
                p.wand = Some(t);
                p.has_wand = true;
                p.input.aim = false;
            }
            Item::Hands => {
                p.gun = None;
                p.wand = None;
                p.slot = 1;
            }
        }
    }

    /// The body's drawn triangles (each part's mesh where it is posed), with their parts.
    fn drawn(g: &Game, k: usize) -> Vec<(usize, [Vec3; 3])> {
        let kit = g.pkit.as_ref().unwrap();
        let pose = g.players[k].stride.pose.as_ref().expect("a pose");
        let mut out = Vec::new();
        for (i, &(c, r)) in pose.iter().enumerate() {
            let Some(m) = kit.spec.parts[i].mesh.as_ref() else {
                continue;
            };
            for f in &m.faces {
                out.push((i, f.map(|j| c + r * m.vertices[j as usize].0)));
            }
        }
        out
    }

    /// Where a ray from `o` along `d` meets a triangle (Möller-Trumbore), as a share of `d`.
    fn tri(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> {
        let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
        let pv = d.cross(e2);
        let det = e1.dot(pv);
        if det.abs() < 1e-12 {
            return None;
        }
        let tv = o - t[0];
        let u = tv.dot(pv) / det;
        let qv = tv.cross(e1);
        let w = d.dot(qv) / det;
        if !(0.0..=1.0).contains(&u) || w < 0.0 || u + w > 1.0 {
            return None;
        }
        let s = e2.dot(qv) / det;
        (s > 0.0).then_some(s)
    }

    /// Of the forearms' faces player `b` sees on player `a` (the nearest drawn face along the
    /// line to its middle is its own), how many a round there strikes in each zone, and none.
    fn forearm_shots(g: &Game, a: usize, b: usize) -> (usize, [usize; 5]) {
        let tris = drawn(g, a);
        let eye = feet_of(g, b) + Vec3::Y * (HEIGHT - 0.18);
        let mut zones = [0usize; 5];
        let mut seen = 0;
        for (n, (part, t)) in tris.iter().enumerate() {
            if *part != h::FOREARM_L && *part != h::FOREARM_R {
                continue;
            }
            let mid = (t[0] + t[1] + t[2]) / 3.0;
            let d = mid - eye;
            // (facing the eye)
            if (t[1] - t[0]).cross(t[2] - t[0]).dot(d).abs() < 1e-9 {
                continue;
            }
            let near = tris
                .iter()
                .enumerate()
                .filter_map(|(m, (_, u))| tri(eye, d * 1.01, u).map(|s| (m, s)))
                .min_by(|x, y| x.1.total_cmp(&y.1));
            if near.is_none_or(|(m, s)| m != n && tris[m].0 != *part && s < 0.999 / 1.01) {
                continue;
            }
            seen += 1;
            let ray = d.normalize() * (d.length() + 1.0);
            let z = match g.round_meets_player(b, eye, ray, 1.0) {
                Some((j, _, _, zone)) if j == a => match zone {
                    Zone::Head => 0,
                    Zone::Chest => 1,
                    Zone::Arm => 2,
                    Zone::Leg => 3,
                },
                _ => 4,
            };
            zones[z] += 1;
        }
        (seen, zones)
    }

    /// D-104, D-106: every hold's hands within the arms' reach (which no longer stretch), at every
    /// pitch the look goes to and through each working; the right hand on the grip (the bolt's
    /// knob), the left on the forend (the magazine, the shell), within a centimetre.
    #[test]
    fn the_holds_are_within_reach() {
        let mut g = far(1);
        put(&mut g, 0, Vec3::new(1000.0, 0.0, 0.0));
        let items = [
            ("pistol", Item::Gun(Kind::Pistol, false)),
            ("pistol sights", Item::Gun(Kind::Pistol, true)),
            ("rifle", Item::Gun(Kind::Rifle, false)),
            ("rifle sights", Item::Gun(Kind::Rifle, true)),
            ("shotgun", Item::Gun(Kind::Shotgun, false)),
            ("shotgun sights", Item::Gun(Kind::Shotgun, true)),
            ("gravity wand", Item::Wand(Tool::Beam)),
            ("sword", Item::Wand(Tool::Sword)),
            ("connector", Item::Wand(Tool::Connect)),
        ];
        // (each working at points through it, for the guns worked by hand or reloaded)
        let workings = |name: &str| -> Vec<(u8, f32)> {
            let qs = [0.1f32, 0.3, 0.45, 0.6, 0.8, 0.95];
            let of = |act: u8| qs.iter().map(move |&q| (act, q));
            match name {
                "pistol" | "pistol sights" => of(RELOAD).collect(),
                "rifle" | "rifle sights" => of(RELOAD).chain(of(BOLT)).collect(),
                "shotgun" | "shotgun sights" => of(PUMP).chain(of(LOAD)).chain(of(KICK)).collect(),
                _ => Vec::new(),
            }
        };
        let mut worst: f32 = 0.0;
        for (name, item) in items {
            give(&mut g, 0, item);
            let mut row = Vec::new();
            let mut work_worst: f32 = 0.0;
            for pitch in [-1.4f32, -0.7, 0.0, 0.7, 1.4] {
                g.players[0].input.pitch = pitch;
                g.step();
                let kit = g.pkit.as_ref().unwrap();
                let (code, sent) = g.hands_now(0);
                let off = |g: &Game, sent: Sent| -> (f32, f32) {
                    let chest = g.players[0].stride.pose.as_ref().unwrap()[h::CHEST];
                    let (eye, look) = g.view_of(0, sent).unwrap();
                    let pl = place(code, Doing::of(sent.act, sent.phase())).unwrap();
                    let b = &kit.arms;
                    let arm = |side: usize, at: Vec3, palm: Vec3| {
                        let pole = chest.1 * v(if side == 0 { 0.6 } else { -0.6 }, -1.0, -0.3);
                        let [_, f] = b.arm(side, chest, eye + look * at, look * palm, pole);
                        b.hand_at(side, f).distance(eye + look * at)
                    };
                    (
                        arm(1, pl.right, pl.right_palm),
                        pl.left.map_or(0.0, |l| arm(0, l, pl.left_palm)),
                    )
                };
                let (r_off, l_off) = off(&g, sent);
                worst = worst.max(r_off).max(l_off);
                row.push(format!("{pitch:+.1}: {:.3}/{:.3}", r_off, l_off));
                for (act, q) in workings(name) {
                    let s2 = Sent::new(g.players[0].input.pitch, (sent.act & SIGHTS) | act, q);
                    let (r, l) = off(&g, s2);
                    if r.max(l) > 0.01 && std::env::var("REACH_WHY").is_ok() {
                        println!(
                            "REACH-WHY {name} pitch {pitch:+.1} act {act} q {q}: right {r:.3} left {l:.3}"
                        );
                    }
                    work_worst = work_worst.max(r).max(l);
                }
            }
            worst = worst.max(work_worst);
            row.push(format!("through its workings at most {work_worst:.3}"));
            println!(
                "REACH {name}: the hands off their places (right/left, m) {}",
                row.join(", ")
            );
        }
        let kit = g.pkit.as_ref().unwrap();
        {
            let chest = g.players[0].stride.pose.as_ref().unwrap()[h::CHEST];
            g.players[0].input.pitch = 0.0;
            let (eye, look) = g.view_of(0, Sent::default()).unwrap();
            let s = [0, 1].map(|i| look.inverse() * (kit.arms.shoulder(i, chest) - eye));
            println!(
                "REACH the shoulders from the eye, the view's frame: left {:.3?}, right {:.3?}",
                s[0], s[1]
            );
        }
        println!(
            "REACH the arms reach {:.3} m (left) and {:.3} m (right) from the shoulder to the hand's middle",
            kit.arms.reach(0),
            kit.arms.reach(1)
        );
        assert!(worst < 0.01, "a hand {worst:.3} m off its place");
    }

    /// D-104's hit test: rounds aimed at the forearms as they are drawn, from another player
    /// 3.5 m off (ahead, at 45 degrees, to the side), with each thing held at three pitches:
    /// what the server says each struck. And how much of the drawn forearm is outside the
    /// capsule the server meets.
    #[test]
    fn rounds_at_the_drawn_forearms_strike_the_arm() {
        let mut g = far(2);
        put(&mut g, 0, Vec3::new(1000.0, 0.0, 0.0));
        let items = [
            ("pistol", Item::Gun(Kind::Pistol, false)),
            ("pistol sights", Item::Gun(Kind::Pistol, true)),
            ("rifle sights", Item::Gun(Kind::Rifle, true)),
            ("shotgun", Item::Gun(Kind::Shotgun, false)),
            ("gravity wand", Item::Wand(Tool::Beam)),
            ("sword", Item::Wand(Tool::Sword)),
            ("hands", Item::Hands),
        ];
        let mut all = [0usize; 5];
        let mut total = 0;
        for (name, item) in items {
            give(&mut g, 0, item);
            let mut zones = [0usize; 5];
            let mut seen = 0;
            for (view, ang) in [("ahead", 0.0f32), ("45", 0.785), ("side", 1.571)] {
                // (player 0 faces -z; player 1 stands 3.5 m off along the angle from ahead)
                let at = Vec3::new(1000.0 - 3.5 * ang.sin(), 0.0, -3.5 * ang.cos());
                put(&mut g, 1, at);
                g.players[1].input.yaw = (-(1000.0 - at.x)).atan2(at.z);
                for pitch in [-0.6f32, 0.0, 0.6] {
                    g.players[0].input.pitch = pitch;
                    g.players[0].input.yaw = 0.0;
                    for _ in 0..4 {
                        g.step();
                    }
                    let (n, z) = forearm_shots(&g, 0, 1);
                    seen += n;
                    for i in 0..5 {
                        zones[i] += z[i];
                    }
                    let _ = view;
                }
            }
            for i in 0..5 {
                all[i] += zones[i];
            }
            total += seen;
            println!(
                "HIT {name}: {seen} forearm faces seen; struck the arm {}, the chest {}, the head {}, a leg {}, nothing {}",
                zones[2], zones[1], zones[0], zones[3], zones[4]
            );
        }
        let share = all[2] as f32 / total.max(1) as f32;
        println!(
            "HIT all: {total} shots at drawn forearms, {} struck the arm ({:.1}%), {} the chest, {} the head, {} a leg, {} nothing",
            all[2],
            100.0 * share,
            all[1],
            all[0],
            all[3],
            all[4]
        );
        // the drawn forearm against the capsule the server meets
        let kit = g.pkit.as_ref().unwrap();
        for (name, i) in [("left", h::FOREARM_L), ("right", h::FOREARM_R)] {
            let part = &kit.spec.parts[i];
            let (half, r) = match part.geometry {
                h::Geometry::Capsule {
                    half_height,
                    radius,
                } => (half_height, radius),
                h::Geometry::Box(b) => (b.y, b.x),
            };
            let m = part.mesh.as_ref().unwrap();
            let out: Vec<f32> = m
                .vertices
                .iter()
                .map(|(p, _)| {
                    let a = Vec3::new(0.0, p.y.clamp(-half, half), 0.0);
                    (p.distance(a) - r).max(0.0)
                })
                .collect();
            let inside = out.iter().filter(|&&d| d == 0.0).count();
            println!(
                "HIT the {name} forearm: {inside} of {} drawn corners inside its capsule (radius {r:.3} m), the furthest out {:.3} m",
                out.len(),
                out.iter().copied().fold(0.0, f32::max)
            );
        }
        assert!(total > 100, "forearm faces seen: {total}");
        assert!(share > 0.9, "struck the arm {:.1}%", 100.0 * share);
    }

    /// D-104 (D-81's hands out past the side glass): seated at a wheel, both hands on its rim; a
    /// passenger's on the thighs, inside the car. For each forearm drawn (its mesh where it is
    /// posed), how far out across the car it reaches (its outermost corner from the car's middle
    /// line), D-81's seated pose against this one's, and the doors' panels' middles.
    #[test]
    fn seated_hands_hold_the_wheel_inside_the_car() {
        for model in [
            "sedan", "police", "dually", "cyber", "wagon", "hatch", "mini", "saloon", "rally",
            "pickup", "van", "monster", "dump", "lowrider", "limo", "trash", "loader", "tow",
            "roadster",
        ] {
            let (mut g, car) = crate::seats::tests::two_aboard(model);
            crate::seats::tests::press_e(&mut g, 1);
            for _ in 0..10 {
                g.step();
            }
            let crate::seats::Car::Jolt(slot) = car else {
                unreachable!()
            };
            let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let kit = g.pkit.as_ref().unwrap();
            let (c, r, _) = wheel_of(model).unwrap();
            // (at the size its car was made at, carscale)
            let k = g.vehs[slot].file.made_at();
            let (c, r) = (c * k, r * k);
            let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
            let seats = [
                pose(&g.world, g.vehs[slot].seat.as_ref().unwrap().body).unwrap(),
                g.rider_seat(1).expect("the passenger's seat"),
            ];
            let doors: Vec<String> = g.vehs[slot]
                .file
                .panels
                .iter()
                .filter(|p| p.id.starts_with("door"))
                .map(|p| format!("{:+.2}", p.at[0]))
                .collect();
            let out = |posed: &[(Vec3, Quat)], part: usize| -> f32 {
                let m = kit.spec.parts[part].mesh.as_ref().unwrap();
                m.vertices
                    .iter()
                    .map(|(v, _)| (cr.inverse() * (posed[part].0 + posed[part].1 * *v - cp)).x)
                    .fold(0.0f32, |a, x| if x.abs() > a.abs() { x } else { a })
            };
            let mut row = Vec::new();
            for (who, k) in [("driver", 0usize), ("passenger", 1)] {
                let now = g.players[k].stride.pose.clone().expect("seated");
                let was = crate::seats::seated_body(&kit.spec, &stand, seats[k], model);
                for (side, part) in [(0usize, h::FOREARM_L), (1, h::FOREARM_R)] {
                    row.push(format!(
                        "{who} {} {:+.3} -> {:+.3}",
                        ["left", "right"][side],
                        out(&was, part),
                        out(&now, part)
                    ));
                    if k == 0 {
                        let hand = cr.inverse() * (kit.arms.hand_at(side, now[part]) - cp);
                        let off = (hand - c).length();
                        assert!(
                            (off - r).abs() < 0.08,
                            "{model}: the driver's {side} hand {off:.3} m from the wheel's middle"
                        );
                    }
                }
            }
            println!(
                "SEATED {model}: each forearm's outermost drawn corner across the car (its left +, m), D-81's pose -> D-104's: {}; the doors at {}",
                row.join("; "),
                doors.join(", ")
            );
        }
    }

    /// D-104: what the arms cost the snapshot. Two players 3.5 m apart, one holding a rifle (or
    /// nothing) and nodding (its pitch 0.5 rad either way, a half cycle a second): a full
    /// snapshot, and what moved, on average over 60 snapshots; with the arms posed, and left as
    /// the walk has them.
    #[test]
    fn what_the_arms_cost_the_snapshot() {
        for (name, item) in [
            ("hands", Item::Hands),
            ("rifle", Item::Gun(Kind::Rifle, false)),
        ] {
            let mut row = Vec::new();
            for posed in [false, true] {
                let mut g = far(2);
                g.no_arms = !posed;
                put(&mut g, 0, Vec3::new(1000.0, 0.0, 0.0));
                put(&mut g, 1, Vec3::new(1000.0, 0.0, -3.5));
                give(&mut g, 0, item);
                for _ in 0..30 {
                    g.step();
                }
                let full = g.snapshot(true).len();
                let _ = g.snapshot(false);
                let mut sent = 0;
                let n = 60;
                for i in 0..n * SNAPSHOT_EVERY as usize {
                    g.players[0].input.pitch = 0.5 * (i as f32 * DT * std::f32::consts::PI).sin();
                    g.step();
                    if i % SNAPSHOT_EVERY as usize == 0 {
                        sent += g.snapshot(false).len();
                    }
                }
                row.push(format!(
                    "{}: a full snapshot {full} bytes, nodding {:.1} a snapshot",
                    if posed {
                        "the arms posed"
                    } else {
                        "the walk's arms"
                    },
                    sent as f32 / n as f32
                ));
            }
            println!("SNAPSHOT {name}: {}", row.join("; "));
        }
    }

    /// The page places a thing in the drawn hands by the same table and sums.
    #[test]
    fn the_pages_holds_are_these() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        let line = page_holds();
        assert!(page.contains(&line), "the page's {line}");
        for (name, p) in [
            ("REST_LEFT", REST_LEFT),
            ("POUCH", POUCH),
            ("GRAB_LEFT", GRAB_LEFT),
            ("CARRY_AT", CARRY_AT),
            ("FLING", FLING),
            ("PUNCH_TO", PUNCH_TO),
            ("GUARD", GUARD),
        ] {
            let js = format!("{name}: [{}, {}, {}]", p.x, p.y, p.z);
            assert!(page.contains(&js), "the page's {js}");
        }
        for (name, p) in [
            ("PISTOL_RELOAD", PISTOL_RELOAD),
            ("RIFLE_RELOAD", RIFLE_RELOAD),
            ("SHOTGUN_PUMP", SHOTGUN_PUMP),
            ("SHOTGUN_LOAD", SHOTGUN_LOAD),
            ("RIFLE_BOLT", RIFLE_BOLT),
        ] {
            let js = format!(
                "{name}: [{}]",
                p.iter()
                    .map(|x| format!("{x}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            assert!(page.contains(&js), "the page's {js}");
        }
        let js = format!(
            "SHOTGUN_KICK: [{}, {}, {}], KICK_SECS: {KICK_SECS}, AIM_AT: {AIM_AT}",
            SHOTGUN_KICK[0], SHOTGUN_KICK[1], SHOTGUN_KICK[2]
        );
        assert!(page.contains(&js), "the page's {js}");
        assert!(page.contains(&format!("KICK: {KICK},")));
        // (the bare hands, D-172)
        assert!(page.contains(&format!(
            "ENTER: {ENTER}, OUT: {OUT}, TWO: {TWO}, JAB: {JAB}, GRIP: {GRIP}, BEAR: {BEAR},"
        )));
        assert!(page.contains(&format!(
            "PUNCH_PEAK: {} / {},",
            crate::hands::PUNCH_LAND,
            crate::hands::PUNCH_TICKS
        )));
        for (_, m) in MUZZLES {
            let js = format!("muzzle.position.set({}, {}, {})", m.x, m.y, m.z);
            assert!(page.contains(&js), "the page's {js}");
        }
        assert!(page.contains(&format!("WAND_GRIP: {WAND_GRIP}")));
        assert!(page.contains(&format!("WAND_TIP: {WAND_TIP}")));
        assert!(page.contains(&format!("PITCH_MOST: {PITCH_MOST}")));
        assert!(page.contains(&format!("HAND_LEN = {HAND_LEN}")));
        assert!(page.contains(&format!(
            "LEAN_REACH = {LEAN_REACH}, LEAN_DROP = {LEAN_DROP}, LEAN_ROLL = {LEAN_ROLL}"
        )));
    }

    /// D-106's addition: from the hip each gun's barrel points at the point the eye's line meets
    /// `AIM_AT` out (its line from the muzzle against the line from the muzzle to that point), and
    /// how far off it is nearer and further.
    #[test]
    fn the_hip_barrels_point_where_the_eye_looks() {
        for (code, m) in MUZZLES {
            let p = place(code, Doing::default()).expect("a hold");
            let muzzle = p.at + p.rot * m;
            let barrel = p.rot * -Vec3::Z;
            let off = |d: f32| barrel.angle_between(v(0.0, 0.0, -d) - muzzle).to_degrees();
            let row: Vec<String> = [3.0f32, 5.0, AIM_AT, 20.0, 50.0, 1000.0]
                .iter()
                .map(|&d| format!("{d} m {:.3}°", off(d)))
                .collect();
            println!(
                "BARREL {code} from the hip, off the eye's line: {}",
                row.join(", ")
            );
            assert!(
                off(AIM_AT) < 0.05,
                "{code} at {AIM_AT} m: {:.3}°",
                off(AIM_AT)
            );
            for d in [5.0f32, 20.0, 50.0, 1000.0] {
                assert!(off(d) < 2.0, "{code} at {d} m: {:.3}°", off(d));
            }
        }
    }

    /// Each wheel is where the page draws it.
    #[test]
    fn the_wheels_are_the_pages() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        let nums = |l: &str, key: &str| -> Vec<f32> {
            let at = l.find(key).unwrap_or_else(|| panic!("{key} in {l}")) + key.len();
            l[at..]
                .split([',', ']', '}'])
                .map(|t| t.trim().trim_start_matches('['))
                .take_while(|t| !t.is_empty() && !t.contains(':'))
                .map(|t| t.parse::<f32>().expect("a number"))
                .collect()
        };
        for model in [
            "sedan", "jeep", "dually", "cyber", "jeep3", "jeep4", "hatch", "mini", "muscle",
            "trackcar", "semi", "saloon", "rally", "pickup", "van", "monster", "dump", "lowrider",
            "limo", "trash", "loader", "tow", "roadster",
        ] {
            let (c, r, tilt) = wheel_of(model).expect("a wheel");
            let line = page
                .lines()
                .find(|l| l.trim_start().starts_with(&format!("{model}: {{ eye:")))
                .unwrap_or_else(|| panic!("the page's DASH.{model}"));
            assert_eq!(
                nums(line, "wheel: ["),
                vec![c.x, c.y, c.z],
                "DASH.{model}.wheel"
            );
            assert_eq!(nums(line, " r: "), vec![r], "DASH.{model}.r");
            assert_eq!(nums(line, "tilt: "), vec![tilt], "DASH.{model}.tilt");
        }
    }
}
