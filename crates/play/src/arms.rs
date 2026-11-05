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
pub(crate) const CARRY: u8 = 6;
pub(crate) const GRAB: u8 = 7;
/// Down the sights (the act's fifth bit); the sword away, thrown (its sixth: nothing in hand).
pub(crate) const SIGHTS: u8 = 16;
pub(crate) const AWAY: u8 = 32;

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
/// `PITCH_MOST`), the act (`REST`.. with `SIGHTS` and `AWAY`), and how far through it (255 the
/// end).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Sent {
    pub(crate) pitch: i8,
    pub(crate) act: u8,
    pub(crate) phase: u8,
}

impl Sent {
    pub(crate) fn new(pitch: f32, act: u8, phase: f32) -> Sent {
        let p = if pitch.is_finite() { pitch } else { 0.0 };
        Sent {
            pitch: (p.clamp(-PITCH_MOST, PITCH_MOST) / PITCH_MOST * 127.0).round() as i8,
            act,
            phase: (phase.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }
    pub(crate) fn pitch(self) -> f32 {
        self.pitch as f32 / 127.0 * PITCH_MOST
    }
    pub(crate) fn phase(self) -> f32 {
        self.phase as f32 / 255.0
    }
    pub(crate) fn bytes(self) -> [u8; 3] {
        [self.pitch as u8, self.act, self.phase]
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
    }
}

/// A way of holding a thing: where the right hand's grip is in the aim frame (m), how the
/// thing is turned in it (YXZ, rad), the grip and the left hand's place on the thing (its own
/// frame: -z its muzzle or tip, y up; none, the left hand free).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hold {
    pub(crate) at: Vec3,
    pub(crate) turn: Vec3,
    pub(crate) grip: Vec3,
    pub(crate) left: Option<Vec3>,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Each thing's hold, from the hip and down the sights (the page's `HOLD3`: code, then the hip's
/// place and turn, the sights' place and turn, the grip, the left hand). The long guns'
/// stocks sit in the shoulder and their sights at the eye; the pistol out in both hands; the
/// gravity wand higher and straight out, the sword lower and tipped up (D-95's addition).
pub(crate) const HOLDS: [(u8, [Vec3; 6], bool); 7] = [
    // the pistol: low and in both hands; up at the eye
    (
        3,
        [
            v(0.12, -0.16, -0.36),
            v(-0.15, 0.0, 0.0),
            v(0.05, 0.06, -0.44),
            v(0.0, 0.0, 0.0),
            v(0.0, -0.08, 0.015),
            v(-0.025, -0.09, 0.005),
        ],
        true,
    ),
    // the rifle: the scope's eyepiece before the eye down the sights, the left hand at the
    // handguard's back
    (
        13,
        [
            v(0.06, -0.1, -0.25),
            v(-0.1, 0.0, 0.0),
            v(0.03, 0.035, -0.25),
            v(0.0, 0.0, 0.0),
            v(0.0, -0.07, 0.06),
            v(0.0, -0.03, -0.21),
        ],
        true,
    ),
    // the shotgun: the bead's line at the eye, the left hand on the forend
    (
        14,
        [
            v(0.06, -0.06, -0.2),
            v(-0.1, 0.0, 0.0),
            v(0.03, 0.076, -0.2),
            v(0.0, 0.0, 0.0),
            v(0.0, -0.07, 0.07),
            v(0.0, -0.03, -0.25),
        ],
        true,
    ),
    // the gravity wand: higher, straight out
    (
        1,
        [
            v(0.14, -0.04, -0.42),
            v(0.05, 0.03, 0.0),
            v(0.14, -0.04, -0.42),
            v(0.05, 0.03, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
        false,
    ),
    // the sword, unlit: lower, tipped up
    (
        2,
        [
            v(0.17, -0.22, -0.3),
            v(0.78, 0.15, 0.0),
            v(0.17, -0.22, -0.3),
            v(0.78, 0.15, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
        false,
    ),
    // the contraption and connector wands
    (
        4,
        [
            v(0.16, -0.14, -0.36),
            v(0.55, 0.15, 0.0),
            v(0.16, -0.14, -0.36),
            v(0.55, 0.15, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
        false,
    ),
    (
        5,
        [
            v(0.16, -0.14, -0.36),
            v(0.55, 0.15, 0.0),
            v(0.16, -0.14, -0.36),
            v(0.55, 0.15, 0.0),
            v(0.0, 0.0, -WAND_GRIP),
            v(0.0, 0.0, 0.0),
        ],
        false,
    ),
];

/// Where a magazine's foot is on the pistol and the rifle, the shotgun's loading port and
/// where a shell is pushed to in its tube (their own frames); the belt the left hand goes to
/// for a magazine or a shell (the aim frame).
pub(crate) const PISTOL_MAG: Vec3 = v(0.0, -0.145, 0.03);
pub(crate) const RIFLE_MAG: Vec3 = v(-0.008, -0.13, -0.14);
pub(crate) const PORT: Vec3 = v(0.0, -0.05, -0.09);
pub(crate) const TUBE: Vec3 = v(0.0, -0.035, -0.17);
pub(crate) const BELT: Vec3 = v(-0.12, -0.38, -0.15);
/// The magazine changed: how the gun is turned to show it (YXZ, rad) and moved (aim frame).
pub(crate) const RELOAD_TURN: Vec3 = v(0.35, 0.35, -0.5);
pub(crate) const RELOAD_SHIFT: Vec3 = v(-0.04, 0.03, 0.0);
/// Shells going in: the shotgun turned, its muzzle down and to the left, rolled (YXZ, rad).
pub(crate) const LOAD_TURN: Vec3 = v(-0.45, 0.55, -0.9);
/// A sword thrown: the hand flung out to here (aim frame) and back.
pub(crate) const FLING: Vec3 = v(0.1, 0.1, -0.55);
/// Both hands round a thing carried (aim frame; the left the right's mirror).
pub(crate) const CARRY_AT: Vec3 = v(0.13, -0.05, -0.4);
/// The gravity wand at work: held this much further out (m).
pub(crate) const GRAB_OUT: f32 = 0.08;

/// The hold of what is in hand (by `held_code`), or none (the hands).
pub(crate) fn hold(code: u8, sights: bool) -> Option<Hold> {
    let (_, t, _) = HOLDS.iter().find(|h| h.0 == code)?;
    let (at, turn) = if sights { (t[2], t[3]) } else { (t[0], t[1]) };
    let left = (t[5] != Vec3::ZERO).then_some(t[5]);
    Some(Hold {
        at,
        turn,
        grip: t[4],
        left,
    })
}

/// smoothstep from `a` to `b` (the page's `ss`).
pub(crate) fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn euler(t: Vec3) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, t.y, t.x, t.z)
}

/// The aim frame's turn: the look's yaw and pitch (the camera's).
pub(crate) fn aim_turn(yaw: f32, pitch: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, yaw, pitch, 0.0)
}

/// A thing in hand placed for what the hands are doing: the thing's origin and turn in the aim
/// frame, the right hand's and the left hand's places there (none: free), and how far its
/// forend is racked back (m). (The origin and the forend are the page's, which draws the thing.)
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub(crate) struct Placed {
    pub(crate) at: Vec3,
    pub(crate) rot: Quat,
    pub(crate) right: Vec3,
    pub(crate) left: Option<Vec3>,
    pub(crate) forend: f32,
}

/// Where the rifle's bolt handle's knob is at `q` of its working (the page's bolt: lifted,
/// drawn back, run home, turned down).
pub(crate) fn knob(q: f32) -> Vec3 {
    let lever = -0.55 + 1.6 * ss(0.0, 0.18, q) * (1.0 - ss(0.78, 0.95, q));
    let back = 0.075 + 0.09 * ss(0.2, 0.45, q) * (1.0 - ss(0.5, 0.75, q));
    v(0.082 * lever.cos(), 0.012 + 0.082 * lever.sin(), back)
}

/// `code`'s hold placed for `act` at `q` (the page's `placeHeld`, the same sums).
pub(crate) fn place(code: u8, act: u8, q: f32) -> Option<Placed> {
    let h = hold(code, act & SIGHTS != 0)?;
    let mut turn = h.turn;
    let mut at = h.at;
    let mut forend = 0.0;
    let kind = act & 15;
    let (mut lw, mut belt) = (0.0f32, 0.0f32);
    let mut lpt = h.left;
    match kind {
        PUMP => {
            forend = 0.1 * ss(0.04, 0.38, q) * (1.0 - ss(0.52, 0.85, q));
            turn.x += 0.15 * ss(0.0, 0.22, q) * (1.0 - ss(0.84, 1.0, q));
        }
        BOLT => {
            turn.z += 0.4 * (std::f32::consts::PI * q).sin().max(0.0);
        }
        RELOAD => {
            let w = ss(0.0, 0.15, q) * (1.0 - ss(0.85, 1.0, q));
            turn += RELOAD_TURN * w;
            at += RELOAD_SHIFT * w;
            // the left hand to the magazine, down to the belt for a full one, back, and home
            lw = ss(0.05, 0.2, q) * (1.0 - ss(0.85, 0.98, q));
            belt = ss(0.35, 0.5, q) * (1.0 - ss(0.55, 0.72, q));
            lpt = Some(if code == 13 { RIFLE_MAG } else { PISTOL_MAG });
        }
        LOAD => {
            turn += LOAD_TURN;
            // a shell from the belt, up into the port, forward into the tube, back for the next
            lw = 1.0;
            belt = 1.0 - ss(0.0, 0.35, q) + ss(0.75, 1.0, q);
            lpt = Some(PORT.lerp(TUBE, ss(0.4, 0.7, q)));
        }
        GRAB => at.z -= GRAB_OUT,
        _ => {}
    }
    let rot = euler(turn);
    let origin = at - rot * h.grip;
    let right = match kind {
        BOLT => {
            let wk = ss(0.0, 0.12, q) * (1.0 - ss(0.88, 1.0, q));
            origin + rot * h.grip.lerp(knob(q), wk)
        }
        _ => at,
    };
    let left = h.left.map(|l0| {
        let mut l = l0;
        if kind == PUMP {
            l.z += forend;
        }
        let on = origin + rot * l;
        match lpt {
            Some(m) if lw > 0.0 => {
                let to = (origin + rot * m).lerp(BELT, belt.clamp(0.0, 1.0));
                on.lerp(to, lw)
            }
            _ => on,
        }
    });
    Some(Placed {
        at: origin,
        rot,
        right,
        left,
        forend,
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
pub(crate) fn wheel_of(model: &str) -> Option<(Vec3, f32, f32)> {
    Some(match model {
        "sedan" | "police" => (v(0.38, 0.31, 0.33), 0.19, 0.44),
        "jeep" | "jeep2" => (v(0.27, 0.8, 0.12), 0.19, 0.5),
        "dually" => (v(0.45, 0.875, 1.0), 0.2, 0.55),
        "cyber" => (v(0.42, 1.14, 0.88), 0.18, 0.45),
        "jeep3" => (v(0.38, 0.5, 0.5), 0.19, 0.5),
        "jeep4" => (v(0.38, 0.57, 0.5), 0.19, 0.5),
        _ => return None,
    })
}

/// The wheel turns this much for a full lock (rad: the page's `car.steer * 2.4`); the hands go
/// with it this far at most, and slide on the rim past it.
const WHEEL_TURN: f32 = 2.4;
const HANDS_TURN: f32 = 1.0;

/// Where the hands hold a wheel (`wheel_of`) turned by `steer` (-1 to 1 of its lock), in its
/// car's frame: the left's and the right's places and palms, at ten and two.
pub(crate) fn on_wheel(model: &str, steer: f32) -> Option<[(Vec3, Vec3); 2]> {
    let (c, r, tilt) = wheel_of(model)?;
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
        let code = held_code(p.slot, p.gun, p.wand);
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
            (0, _) if p.held.is_some() => act = CARRY,
            _ => {}
        }
        (code, Sent::new(p.input.pitch, act, q))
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
            let p = &self.players[k];
            let chest = posed[h::CHEST];
            let mut set = Vec::new();
            // the elbows down and out (the body's left is its +x)
            let pole = |side: usize| chest.1 * v(if side == 0 { 0.6 } else { -0.6 }, -1.0, -0.3);
            match p.mode {
                Mode::Walk | Mode::Ride { .. } => {
                    let (yaw, pitch) = (p.input.yaw, sent.pitch());
                    let look = aim_turn(yaw, pitch);
                    let to_world = |a: Vec3| chest.0 + look * a;
                    let kind = sent.act & 15;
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
                            let rest = hold(2, false).map_or(FLING, |h| h.at);
                            let at = rest.lerp(FLING, (std::f32::consts::PI * q).sin());
                            set.push((1, b.arm(1, chest, to_world(at), look * -Vec3::X, pole(1))));
                        }
                    } else if kind == CARRY {
                        for (side, x) in [(0usize, -1.0f32), (1, 1.0)] {
                            let at = v(CARRY_AT.x * x, CARRY_AT.y, CARRY_AT.z);
                            let palm = look * v(-x, 0.0, 0.0);
                            set.push((side, b.arm(side, chest, to_world(at), palm, pole(side))));
                        }
                    } else if let Some(pl) = place(code, sent.act, sent.phase()) {
                        let rot = look * pl.rot;
                        set.push((
                            1,
                            b.arm(1, chest, to_world(pl.right), rot * -Vec3::X, pole(1)),
                        ));
                        if let Some(l) = pl.left {
                            let palm = if code == 3 {
                                rot * Vec3::X
                            } else {
                                rot * Vec3::Y
                            };
                            set.push((0, b.arm(0, chest, to_world(l), palm, pole(0))));
                        }
                    } else if matches!(p.mode, Mode::Ride { .. }) {
                        // riding with nothing in hand: the hands on the thighs
                        for (side, thigh) in [(0usize, h::THIGH_L), (1, h::THIGH_R)] {
                            let (c, r) = posed[thigh];
                            let at = c + r * v(0.0, -0.1, 0.06) + Vec3::Y * 0.1;
                            set.push((side, b.arm(side, chest, at, -Vec3::Y, pole(side))));
                        }
                    }
                }
                Mode::Drive { veh } => {
                    let v = &self.vehs[veh];
                    if let (Some(hands), Some(cp)) = (
                        on_wheel(v.model, v.steer),
                        pose(&self.world, v.built.chassis),
                    ) {
                        for (side, (at, palm)) in hands.into_iter().enumerate() {
                            set.push((
                                side,
                                b.arm(side, chest, cp.0 + cp.1 * at, cp.1 * palm, pole(side)),
                            ));
                        }
                    }
                }
                Mode::Beam { car } => {
                    let steer = self.beam_dials(car).3;
                    let cp = self.beams[car].body.frame();
                    if let Some(hands) = on_wheel(self.beams[car].model, steer) {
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
        .map(|(c, t, _)| {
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
                };
                p.wand = Some(t);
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

    /// D-104: every hold's hands within the arms' reach, at every pitch the look goes to; the
    /// right hand on the grip, the left on the forend, within a centimetre.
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
        let mut worst: f32 = 0.0;
        for (name, item) in items {
            give(&mut g, 0, item);
            let mut row = Vec::new();
            for pitch in [-1.4f32, -0.7, 0.0, 0.7, 1.4] {
                g.players[0].input.pitch = pitch;
                g.step();
                let (code, sent) = g.hands_now(0);
                let pose = g.players[0].stride.pose.clone().unwrap();
                let kit = g.pkit.as_ref().unwrap();
                let chest = pose[h::CHEST];
                let look = aim_turn(g.players[0].input.yaw, sent.pitch());
                let pl = place(code, sent.act, sent.phase()).unwrap();
                let right = chest.0 + look * pl.right;
                let r_off = kit.arms.hand_at(1, pose[h::FOREARM_R]).distance(right);
                let l_off = pl.left.map_or(0.0, |l| {
                    kit.arms
                        .hand_at(0, pose[h::FOREARM_L])
                        .distance(chest.0 + look * l)
                });
                worst = worst.max(r_off).max(l_off);
                row.push(format!("{pitch:+.1}: {:.3}/{:.3}", r_off, l_off));
            }
            println!(
                "REACH {name}: the hands off their places (right/left, m) {}",
                row.join(", ")
            );
        }
        let kit = g.pkit.as_ref().unwrap();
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
        for model in ["sedan", "police", "dually", "cyber"] {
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
            ("PISTOL_MAG", PISTOL_MAG),
            ("RIFLE_MAG", RIFLE_MAG),
            ("PORT", PORT),
            ("TUBE", TUBE),
            ("BELT", BELT),
            ("RELOAD_TURN", RELOAD_TURN),
            ("RELOAD_SHIFT", RELOAD_SHIFT),
            ("LOAD_TURN", LOAD_TURN),
        ] {
            let js = format!("{name}: [{}, {}, {}]", p.x, p.y, p.z);
            assert!(page.contains(&js), "the page's {js}");
        }
        assert!(page.contains(&format!("GRAB_OUT: {GRAB_OUT}")));
        assert!(page.contains(&format!("WAND_GRIP: {WAND_GRIP}")));
        assert!(page.contains(&format!("PITCH_MOST: {PITCH_MOST}")));
        assert!(page.contains(&format!("HAND_LEN = {HAND_LEN}")));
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
        for model in ["sedan", "jeep", "dually", "cyber", "jeep3", "jeep4"] {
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
