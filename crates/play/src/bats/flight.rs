//! A bat's flight (D-181): what its two flapping wings do to its body, and how it flies them.
//!
//! - **The wings.** Each wing beats about the shoulder, `FLAP_HZ` times a second, its elevation
//!   `DIHEDRAL` plus `amp` times the cosine of the beat. Its force is worked out once a tick at its
//!   centre of pressure (`CP` of the way out) as a blade of the wing's whole area meets the air
//!   there (quasi-steady, as flapping flight is usually reckoned): the air's speed past it is the
//!   body's own, its turning and the beat's; the force is a lift square to that air and a drag
//!   along it, `½ ρ S v²` times a flapping wing's measured coefficients at the angle of attack
//!   the bat twists the wing to (`lift`, `drag`). On the upstroke the wing is flexed in to
//!   `UP_AREA` of itself and twisted `UP_TWIST` as far. Each
//!   wing's force is put on the body where it acts (`Out::forces`), and the body's own drag at
//!   its middle. Nothing else holds it up: a bat that stops beating falls.
//! - **Flying them** (`Pilot::fly`): told the velocity it wants, it works out the force it needs
//!   (its weight and the change), banks its body so that the wings' lift is square to its path on
//!   the side it needs (its muscles a torque on the body, at most `TURN_MOST` a second squared
//!   of its own build), twists its wings for the lift that needs, and beats harder for the push
//!   along its path. What its wings gave it last is read back (`Pilot::lift_i`, `push_i`) and
//!   made up, so what it asks for is what it gets.
//!
//! Pure arithmetic on the body's state, no Jolt here: the game puts `Out` on the bat's body.

use glam::{Mat3, Quat, Vec3};

/// The bat: its mass (kg), each wing's length from the shoulder (m), its chord (m), the
/// shoulder's distance from the body's middle (m) and each wing's area (m²: tapered, 0.85 of
/// length times chord). Tip to tip `2 (SHOULDER + WING)`.
pub(crate) const MASS: f32 = 0.12;
pub(crate) const WING: f32 = 0.22;
pub(crate) const CHORD: f32 = 0.13;
pub(crate) const SHOULDER: f32 = 0.04;
pub(crate) const AREA: f32 = WING * CHORD * 0.85;
/// The share of the wing out from the shoulder where its force acts.
pub(crate) const CP: f32 = 0.55;
/// The beat: how often (Hz), the wings' mean elevation (rad), the least and most half stroke
/// (rad), and the share of the wing left on the upstroke (flexed in).
pub(crate) const FLAP_HZ: f32 = 11.0;
pub(crate) const DIHEDRAL: f32 = 0.12;
/// How far the stroke leans from square to the body (rad): the wing goes down and forward, up
/// and back, as a bat's does.
pub(crate) const STROKE_LEAN: f32 = 0.4;
pub(crate) const AMP_MIN: f32 = 0.2;
pub(crate) const AMP_MAX: f32 = 1.3;
pub(crate) const UP_AREA: f32 = 0.5;
/// The share of the downstroke's twist the upstroke keeps.
pub(crate) const UP_TWIST: f32 = 0.2;
/// The air's density (kg/m³), the body's drag area (m²), gravity (m/s²).
pub(crate) const RHO: f32 = 1.2;
pub(crate) const BODY_CDA: f32 = 0.002;
pub(crate) const G: f32 = 9.81;
/// The most it twists its wings' angle of attack to (rad): 43 degrees, at the lift's most.
pub(crate) const ALPHA_MOST: f32 = 0.75;
/// A bat's wing's profile drag; and how far past the beat's own downward way through the air the
/// downstroke's twist may go (rad: the wing pitched up into the air at most this, as it glides).
const CD0: f32 = 0.06;
const GLIDE: f32 = 0.1;
/// Its body's moments of inertia about its own axes (kg·m²: x across, the pitch; y up, the yaw;
/// z along, the roll), from its shape: the wings' plate and the body's capsule.
pub(crate) const INERTIA: Vec3 = Vec3::new(2.2e-4, 1.8e-3, 1.7e-3);
/// How it holds its body where it wants it: the muscles' stiffness and damping as a natural
/// frequency (rad/s) and a damping ratio, and the most angular acceleration they give (rad/s²).
const TURN_HZ: f32 = 14.0;
const TURN_DAMP: f32 = 0.8;
pub(crate) const TURN_MOST: f32 = 400.0;
/// How hard it chases the velocity it wants (1/s), and the most it asks of its wings (m/s²).
const CHASE: f32 = 2.5;
const PULL_MOST: f32 = 14.0;
/// The amplitude's trim and how it follows the push wanted along the path (rad per weight); the
/// least it beats at 3 m/s and slower (rad: from there down to `AMP_MIN` at 9 m/s); how far it
/// raises its nose to brake (rad, at a braking need of its weight).
const AMP_TRIM: f32 = 0.9;
const AMP_SLOW: f32 = 1.2;
/// Slow (from `SLOW_FROM` m/s down to a standstill) it raises its body toward this pitch over
/// level (rad), so the beat's force, which leans forward off a level body, stands up under it.
const SLOW_PITCH: f32 = 0.6;
const SLOW_FROM: f32 = 4.5;
const BRAKE_PITCH: f32 = 0.3;
const AMP_PER_W: f32 = 1.6;
/// The read-backs: how fast the lift's and the push's shortfalls are made up (1/s) and how far.
const LIFT_I: f32 = 3.0;
const PUSH_I: f32 = 2.0;
const I_MOST: f32 = 1.5;
/// The read-back's memory (s): about two beats.
const AVG_S: f32 = 0.25;

/// A body's state, world frame: its middle, velocity, rotation and turning.
#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
    pub(crate) p: Vec3,
    pub(crate) v: Vec3,
    pub(crate) q: Quat,
    pub(crate) w: Vec3,
}

/// What to put on the body this tick: each wing's force and where it acts, the body's drag (at
/// its middle) and the muscles' torque.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Out {
    pub(crate) forces: [(Vec3, Vec3); 2],
    pub(crate) drag: Vec3,
    pub(crate) torque: Vec3,
}

impl Out {
    /// Everything it put on itself (N).
    pub(crate) fn total(&self) -> Vec3 {
        self.forces[0].0 + self.forces[1].0 + self.drag
    }
}

/// A bat's flying between ticks: where its beat is (cycles), how far it beats (rad), the angle
/// it twists its wings to (rad), the read-backs and the force its wings made lately (world, N).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pilot {
    pub(crate) phase: f32,
    pub(crate) amp: f32,
    pub(crate) alpha: f32,
    pub(crate) lift_i: f32,
    pub(crate) push_i: f32,
    pub(crate) made: Vec3,
}

/// A flapping wing's lift coefficient at angle of attack `a` (rad, either sign): the translational
/// coefficient measured on a model wing beating in oil at a flapping wing's Reynolds number
/// (Dickinson, Lehmann and Sane 1999, `C_L = 0.225 + 1.58 sin(2.13 a - 7.2°)`), whose leading-edge
/// vortex holds the flow on far past a steady wing's stall: most, 1.8, at about 45 degrees.
pub(crate) fn lift(a: f32) -> f32 {
    let d = a.abs().min(std::f32::consts::FRAC_PI_2);
    let c = 0.225 + 1.58 * (2.13 * d - 7.2f32.to_radians()).sin();
    c.max(0.0) * a.signum()
}

/// Its drag coefficient at `a`: the measured force stands square to the wing (its drag the lift
/// times `tan a`: the measure's `1.92 - 1.55 cos(2.04 a - 9.82°)` comes within 0.2 of it from
/// 15 to 60 degrees), and a bat's profile drag, `CD0` (the model wing's 0.39 at no angle is at a
/// fiftieth of a bat's Reynolds number).
pub(crate) fn drag(a: f32) -> f32 {
    let d = a.abs().min(1.2);
    CD0 + lift(d) * d.tan()
}

/// The angle of attack (rad) whose lift is `cl`, at most `ALPHA_MOST` (the rising side of `lift`).
pub(crate) fn alpha_for(cl: f32) -> f32 {
    let k = ((cl.abs() - 0.225) / 1.58).clamp(-1.0, 1.0);
    let a = (k.asin() + 7.2f32.to_radians()) / 2.13;
    a.clamp(0.0, ALPHA_MOST) * cl.signum()
}

/// The beat at `phase` (cycles) with half stroke `amp`: the wings' elevation (rad) and how fast
/// it changes (rad/s); a downstroke while it falls.
pub(crate) fn beat(phase: f32, amp: f32) -> (f32, f32) {
    let t = std::f32::consts::TAU * phase;
    (
        DIHEDRAL + amp * t.cos(),
        -amp * std::f32::consts::TAU * FLAP_HZ * t.sin(),
    )
}

/// One wing's force on the body (world, N) and where it acts: `side` +1 the left (+x), -1 the
/// right; its elevation `phi` and how fast it changes `dphi`; the angle of attack it is twisted to
/// on the downstroke `alpha` (the upstroke flexed in and twisted less).
pub(crate) fn wing(s: &State, side: f32, phi: f32, dphi: f32, alpha: f32) -> (Vec3, Vec3) {
    let span = Vec3::new(side * phi.cos(), phi.sin(), 0.0);
    let normal = Vec3::new(-side * phi.sin(), phi.cos(), 0.0);
    let r = WING * CP;
    let at = s.q * (Vec3::new(side * SHOULDER, 0.0, 0.0) + span * r);
    let sw = s.q * span;
    let beat = (normal * STROKE_LEAN.cos() - Vec3::Z * STROKE_LEAN.sin()) * (dphi * r);
    let moving = s.v + s.w.cross(at) + s.q * beat;
    let m = moving - sw * moving.dot(sw);
    let v2 = m.length_squared();
    if v2 < 1e-6 {
        return (Vec3::ZERO, s.p + at);
    }
    let dir = m / v2.sqrt();
    let up = dir.cross(sw) * side;
    // (the downstroke twisted no further than the air's way past it allows: its force never
    // leans back off its path more than gliding leans it)
    let fwd = s.q * Vec3::Z;
    let normal_w = s.q * normal;
    let slope = (-dir.dot(normal_w)).atan2(dir.dot(fwd).max(1e-3));
    let (a, area) = if dphi < 0.0 {
        (alpha.min(slope.max(0.0) + GLIDE), AREA)
    } else {
        (alpha * UP_TWIST, AREA * UP_AREA)
    };
    let k = 0.5 * RHO * area * v2;
    (k * (lift(a) * up - drag(a) * dir), s.p + at)
}

/// The forces of both wings at the beat's `phase` and half stroke `amp`, twisted to `alpha`, and
/// the body's drag.
pub(crate) fn forces(s: &State, phase: f32, amp: f32, alpha: f32) -> Out {
    let (phi, dphi) = beat(phase, amp);
    let speed = s.v.length();
    Out {
        forces: [
            wing(s, 1.0, phi, dphi, alpha),
            wing(s, -1.0, phi, dphi, alpha),
        ],
        drag: -0.5 * RHO * BODY_CDA * speed * s.v,
        torque: Vec3::ZERO,
    }
}

/// A rotation whose z is `fwd` and whose y is as near `up` as square to it allows.
pub(crate) fn facing(fwd: Vec3, up: Vec3) -> Quat {
    let z = fwd.normalize_or(Vec3::Z);
    let y = (up - z * up.dot(z)).try_normalize().unwrap_or_else(|| {
        let alt = if z.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        (alt - z * alt.dot(z)).normalize()
    });
    let x = y.cross(z);
    Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize()
}

/// The muscles' torque (world) turning a body at `s` toward rotation `want`.
pub(crate) fn turn_to(s: &State, want: Quat) -> Vec3 {
    let mut e = want * s.q.conjugate();
    if e.w < 0.0 {
        e = -e;
    }
    let (axis, angle) = e.to_axis_angle();
    let err = if angle.is_finite() && axis.is_finite() {
        axis * angle
    } else {
        Vec3::ZERO
    };
    let inv = s.q.conjugate();
    let (eb, wb) = (inv * err, inv * s.w);
    let kp = TURN_HZ * TURN_HZ;
    let kd = 2.0 * TURN_DAMP * TURN_HZ;
    let acc = (eb * kp - wb * kd).clamp_length_max(TURN_MOST);
    s.q * (acc * INERTIA)
}

impl Pilot {
    /// A pilot with its wings at the top of the beat, beating at the trim.
    pub(crate) fn new(phase: f32) -> Pilot {
        Pilot {
            phase,
            amp: AMP_TRIM,
            alpha: 0.1,
            ..Pilot::default()
        }
    }

    /// One tick's flying toward velocity `wish` (world, m/s): what to put on the body, and the beat
    /// moved on.
    pub(crate) fn fly(&mut self, s: &State, wish: Vec3, dt: f32) -> Out {
        let weight = MASS * G;
        let speed = s.v.length();
        let pull = ((wish - s.v) * CHASE).clamp_length_max(PULL_MOST);
        let body = -0.5 * RHO * BODY_CDA * speed * s.v;
        // what the wings must give: its weight held, the change it wants, its body's drag made up
        let need = MASS * (pull + Vec3::Y * G) - body;
        // its path: where it goes, or (barely moving) where it wants to
        let path = if speed > 1.5 {
            s.v / speed
        } else {
            let w = wish.normalize_or(s.q * Vec3::Z);
            (s.v + w * (1.5 - speed)).normalize_or(w)
        };
        let along = need.dot(path);
        let square = need - path * along;
        // banked so the wings' lift is square to its path where it needs it, and its nose raised
        // off its path to brake (the beat's force leans back with the body)
        let up = if square.length() > 0.05 * weight {
            square
        } else {
            Vec3::Y
        };
        let slow = 1.0 - (speed / SLOW_FROM).clamp(0.0, 1.0);
        // (slow, its heading level: a path barely made says little)
        let path_h = path.with_y(0.0).normalize_or(path);
        let head = path.lerp(path_h, slow).normalize_or(path);
        let up_n = (up - head * up.dot(head)).normalize_or(Vec3::Y);
        let brake = ((-along / weight).clamp(0.0, 1.0) * BRAKE_PITCH).max(slow * SLOW_PITCH);
        let want = facing(
            head * brake.cos() + up_n * brake.sin(),
            up_n * brake.cos() - head * brake.sin(),
        );
        // the lift that needs: its twist from what the air past the wings gives, made up by what
        // they gave lately
        let (made_along, made_square) = {
            let a = self.made.dot(path);
            (a, (self.made - path * a).length())
        };
        let r = WING * CP;
        let flap = self.amp * std::f32::consts::TAU * FLAP_HZ * r;
        let air = 0.5 * RHO * 2.0 * AREA * (speed * speed + 0.5 * flap * flap) * 0.7;
        self.lift_i = (self.lift_i + (square.length() - made_square) / weight * LIFT_I * dt)
            .clamp(-I_MOST, I_MOST);
        let cl = square.length() / air.max(0.05) + self.lift_i;
        self.alpha = alpha_for(cl);
        // the push along its path from the beat, made up by what it gave lately
        self.push_i =
            (self.push_i + (along - made_along) / weight * PUSH_I * dt).clamp(-I_MOST, I_MOST);
        // (never so little that slow it cannot hold itself up: its lift is its beat's when slow)
        let floor = AMP_MIN + (AMP_SLOW - AMP_MIN) * (1.0 - ((speed - 3.0) / 6.0).clamp(0.0, 1.0));
        self.amp = (AMP_TRIM + (along / weight + self.push_i) * AMP_PER_W).clamp(floor, AMP_MAX);
        let mut out = forces(s, self.phase, self.amp, self.alpha);
        out.torque = turn_to(s, want);
        let k = (dt / AVG_S).min(1.0);
        self.made += (out.forces[0].0 + out.forces[1].0 - self.made) * k;
        self.phase = (self.phase + FLAP_HZ * dt).fract();
        out
    }
}
