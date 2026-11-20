//! Rounds that fly (D-198; the owner, 2026-11-18: "bullets- maybe you should set them fly out, and
//! hit the targets, we're already mock the recoil and kick back, maybe those can be more physics
//! based. maybe gravity pulls the bullets eventually? maybe they can ricochet?"; Q204, real muzzle
//! speeds; Q205, ricochets only at shallow angles, as real ones do).
//!
//! Behind the world's `flying_rounds` setting (on by default; off, a round is D-65's instant ray).
//!
//! - **In flight**: each round is a point with a velocity, stepped every tick as a falling segment
//!   (its place plus its velocity times the tick, gravity pulling it down), and that segment goes
//!   through the same way a round always went (`round_way`: out of the car it was fired from, past
//!   the seated, through glass into the car behind it, to a player, a robot, a tyre or a thing).
//!   It lives until it stops in something, has gone its gun's reach, or falls under the ground. Its
//!   first segment goes the tick it is fired. Its speed is its gun's real muzzle speed (`Spec::speed`):
//!   no drag, so what it carries (`Spec::push`) stays until a ricochet takes some away.
//! - **The sights' zero** (`Spec::zero`): a round leaves the eye a little above the line of the
//!   sights, so that falling it crosses that line again at its gun's zero; nearer, it passes over
//!   the point aimed at, further it drops under it.
//! - **Ricochet**: a round meeting a hard surface (`Surface`: steel, a car's metal, concrete, asphalt)
//!   at less than that surface's critical angle glances off it: it leaves at a share of the angle
//!   it came in at, along the surface, keeping a share of its speed (more the shallower), and flies
//!   on as a round that carries that much less. Steeper, it stops there as before. Flesh, wood,
//!   glass, earth and the rest never send a round on.
//! - **Hits** are judged against what is there at the tick the segment reaches it: a moving target
//!   far off can now be missed. What one shot's rounds do is still taken together (`Carry`): a
//!   shell's pellets reaching a zombie over two ticks tear it apart as if they came in one.
//! - **On the wire**: the `shot` event carries each round's start and velocity (`o`, `v`) and the
//!   shot's number (`s`); a round ending sends `impact` (where, on what), a ricochet `glance` (where,
//!   its new velocity). Every page flies its tracer along the same arc itself.
//! - **Recoil**: what leaves the gun pushes you back (on foot) by its momentum times `GAS` (the
//!   powder's gases leave the muzzle too), over your mass; the shotgun keeps the owner's
//!   `SHOTGUN_SHOVE` (D-106's addition) as the stated exception. The view's kick on the page comes
//!   from the same impulse turning the gun about its grip (`Spec::lever`, `Spec::hold`, `kick`).

use super::*;
use crate::guns::{Kind, Spec};
use crate::wounds::End;

/// What leaves a gun beside its rounds: the gases push back about half again as much.
pub(crate) const GAS: f32 = 1.5;
/// Gravity on a round (m/s²).
pub(crate) const ROUND_G: f32 = 9.81;
/// Sea-level air (kg/m³, the ISA's 15 °C).
pub(crate) const AIR: f32 = 1.225;
/// With drag (D-198's addition), the longest a round flies (s): the rifle's round fired straight
/// up comes back down in 47.0 s (`a_round_shot_up_comes_back_down`), and about a quarter more.
pub(crate) const DRAG_LIFE: f32 = 60.0;
/// A round past this from the world's middle on any axis (m) stops: Jolt's f32 frame ends at 5 km.
const FRAME_MOST: f32 = 4800.0;
/// Each tick's drag stepped in this many parts.
const DRAG_STEPS: u32 = 4;

/// What a round is in the air (D-198's addition): its mass (kg), its width (m) and its drag
/// coefficient, from the published ballistics of the round each gun is modelled on (the sources in
/// D-198's addition): the pistol's Federal American Eagle 9 mm 124 gr FMJ, the rifle's 7.62×51 mm
/// NATO ball (Federal XM80C, 149 gr), the shotgun's 00 buckshot pellet (54 gr, 0.33 in). Each
/// coefficient is the one a drag by the speed squared needs to keep the speed its maker publishes
/// downrange (the pistol at 100 yd, the rifle at 100 yd, the pellet at 50 and 100 yd together).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ballistics {
    pub(crate) mass: f32,
    pub(crate) width: f32,
    pub(crate) cd: f32,
}

pub(crate) fn ballistics(kind: Kind) -> Ballistics {
    match kind {
        // 1,150 fps at the muzzle, 977 at 100 yd: k = ln(1150/977)/91.44 m
        Kind::Pistol => Ballistics {
            mass: 0.00804,
            width: 0.00901,
            cd: 0.367,
        },
        // 2,790 fps at the muzzle, 2,591 at 100 yd: k = ln(2790/2591)/91.44 m
        Kind::Rifle => Ballistics {
            mass: 0.00966,
            width: 0.00782,
            cd: 0.266,
        },
        // 1,290 fps at the muzzle, 1,060 at 50 yd and 780 at 100: k fitted to both
        Kind::Shotgun => Ballistics {
            mass: 0.0035,
            width: 0.00838,
            cd: 0.545,
        },
    }
}

impl Ballistics {
    /// Its drag's constant (1/m): the slowing a second is `k·v²` m/s² (ρ·Cd·A / 2m).
    pub(crate) fn k(self) -> f32 {
        let area = std::f32::consts::PI * self.width * self.width / 4.0;
        AIR * self.cd * area / (2.0 * self.mass)
    }

    /// The speed it falls at in still air (m/s), its drag equal to its weight.
    pub(crate) fn terminal(self) -> f32 {
        (ROUND_G / self.k()).sqrt()
    }
}

/// A round at `at` with velocity `vel` and drag `k` (1/m) over `dt` s, in `DRAG_STEPS` parts
/// (each the velocity's change by gravity and drag, the place by its mean): where it is, its
/// velocity.
pub(crate) fn drag_step(at: Vec3, vel: Vec3, k: f32, dt: f32) -> (Vec3, Vec3) {
    let h = dt / DRAG_STEPS as f32;
    let (mut p, mut v) = (at, vel);
    for _ in 0..DRAG_STEPS {
        let a = |v: Vec3| Vec3::NEG_Y * ROUND_G - v * (k * v.length());
        // (a second-order step: the slope at the start and at the end of the part)
        let v1 = v + a(v) * h;
        let vn = v + (a(v) + a(v1)) * (0.5 * h);
        p += (v + vn) * (0.5 * h);
        v = vn;
    }
    (p, v)
}

/// The direction a round of drag `k` leaves along at `speed` to cross the sights' line `look`
/// again at `zero` m: its fall over the time it takes to get there slowing (`t = (e^{kz} − 1) /
/// (k·v)`), as `launched` for none.
pub(crate) fn launched_drag(look: Vec3, speed: f32, zero: f32, k: f32) -> Vec3 {
    if k <= 0.0 {
        return launched(look, speed, zero);
    }
    let right = look.cross(Vec3::Y).normalize_or_zero();
    if right == Vec3::ZERO || speed <= 0.0 {
        return look;
    }
    let up = right.cross(look);
    let across = ROUND_G * look.with_y(0.0).length();
    let t = ((k * zero).exp() - 1.0) / (k * speed);
    let lift = (across * t * t / (2.0 * zero)).clamp(0.0, 0.2);
    (look * lift.cos() + up * lift.sin()).normalize()
}

/// The most ricochets one round makes.
const GLANCES_MOST: u8 = 3;
/// A round stops this far under the ground (m), whatever it is over.
const UNDER: f32 = 1.0;

/// What a round meets, as it matters to a round: what it sounds like and whether it may glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Flesh,
    Glass,
    Wood,
    /// A car's sheet metal and the town's metal (sheds, rails, posts).
    Metal,
    /// Armour-hard plate: the range's gongs and poppers, the town's steel.
    Steel,
    /// Concrete, brick, stone, tile: the town's masonry, and the ground under it all.
    Concrete,
    Asphalt,
    /// Dirt, grass, the berms, gravel: soft ground.
    Earth,
    /// Anything else: rubber, plastic, cloth, a robot's or a spider's body.
    Soft,
}

/// How a hard surface turns a round (`Surface::glance`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glance {
    /// Shallower than this (rad, from the surface) it glances; steeper it stops.
    pub(crate) critical: f32,
    /// The share of its speed kept: at a graze, and at the critical angle.
    pub(crate) keep_graze: f32,
    pub(crate) keep_critical: f32,
    /// The angle it leaves at, as a share of the angle it came in at.
    pub(crate) leave: f32,
}

impl Surface {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Surface::Flesh => "flesh",
            Surface::Glass => "glass",
            Surface::Wood => "wood",
            Surface::Metal => "metal",
            Surface::Steel => "steel",
            Surface::Concrete => "concrete",
            Surface::Asphalt => "asphalt",
            Surface::Earth => "earth",
            Surface::Soft => "soft",
        }
    }

    /// The town's surface by its name (the page draws by the same names).
    pub(crate) fn of_town(s: &str) -> Surface {
        let s = s.to_ascii_lowercase();
        let has = |w: &[&str]| w.iter().any(|w| s.contains(w));
        if has(&["glass", "window", "screen"]) {
            Surface::Glass
        } else if has(&["steel", "gong", "plate"]) {
            Surface::Steel
        } else if has(&[
            "metal",
            "rail",
            "pole",
            "chrome",
            "iron",
            "tank",
            "container",
        ]) {
            Surface::Metal
        } else if has(&[
            "wood", "plank", "crate", "pallet", "counter", "bench", "fence",
        ]) {
            Surface::Wood
        } else if has(&["asphalt", "road", "tarmac", "lane"]) {
            Surface::Asphalt
        } else if has(&[
            "dirt", "earth", "berm", "mud", "grass", "gravel", "sand", "lawn", "soil", "hedge",
        ]) {
            Surface::Earth
        } else if has(&[
            "carpet", "cloth", "canvas", "rubber", "foam", "awning", "tyre",
        ]) {
            Surface::Soft
        } else {
            Surface::Concrete
        }
    }

    /// An object's sound (`Obj::mat`) as a surface.
    pub(crate) fn of_mat(m: &str) -> Surface {
        match m {
            "flesh" => Surface::Flesh,
            "wood" => Surface::Wood,
            "glass" => Surface::Glass,
            "metal" => Surface::Metal,
            _ => Surface::Soft,
        }
    }

    /// How it turns a round, if it can. From the shooting-incident literature (Haag, *Shooting
    /// Incident Reconstruction*, its ricochet tables; Jauhari's and McConnell's measurements):
    /// handgun and rifle rounds glance off steel plate below about 20 to 30 degrees, off car body
    /// sheet below about 15 (steeper they go in), off concrete below about 15 and asphalt about 10;
    /// they leave lower than they came (steel the most like a mirror, the softer road the flattest)
    /// keeping most of their speed at a graze and about half near the critical angle.
    pub(crate) fn glance(self) -> Option<Glance> {
        let deg = |d: f32| d.to_radians();
        match self {
            Surface::Steel => Some(Glance {
                critical: deg(25.0),
                keep_graze: 0.85,
                keep_critical: 0.5,
                leave: 0.8,
            }),
            Surface::Metal => Some(Glance {
                critical: deg(15.0),
                keep_graze: 0.85,
                keep_critical: 0.5,
                leave: 0.7,
            }),
            Surface::Concrete => Some(Glance {
                critical: deg(15.0),
                keep_graze: 0.8,
                keep_critical: 0.45,
                leave: 0.4,
            }),
            Surface::Asphalt => Some(Glance {
                critical: deg(10.0),
                keep_graze: 0.8,
                keep_critical: 0.45,
                leave: 0.3,
            }),
            _ => None,
        }
    }
}

/// One round in flight.
#[derive(Clone, Debug)]
pub(crate) struct Round {
    /// Its shot's number, and its own in the shot (a pellet's, for the page).
    pub(crate) shot: u32,
    pub(crate) i: u16,
    pub(crate) at: Vec3,
    pub(crate) vel: Vec3,
    /// How far it has gone (m), and what it carries now (N·s).
    pub(crate) gone: f32,
    pub(crate) push: f32,
    pub(crate) glances: u8,
    /// What it passes: the car it was fired from, the car it went into through glass.
    pub(crate) skip: Vec<BodyId>,
    /// Air drag (D-198's addition): its `drag_k` (1/m; 0: none, the setting off), its ticks in the
    /// air, and its speed where it met what it met.
    pub(crate) drag: f32,
    pub(crate) age: u32,
    pub(crate) hit_speed: f32,
}

/// One shot's rounds in flight, and what they have done so far.
pub(crate) struct Shot {
    pub(crate) id: u32,
    /// Who fired it (their id), none for a mounted gun nobody works.
    pub(crate) by: Option<u32>,
    pub(crate) kind: Kind,
    /// A mounted gun's (D-163): its index, for what it struck.
    pub(crate) mounted: Option<usize>,
    pub(crate) reach: f32,
    /// Counted for the range's lane its shooter stood on (D-70).
    pub(crate) tally: Option<range::Tally>,
    /// Whether a round of it has struck something alive or a target (D-77's hits).
    pub(crate) struck: bool,
    pub(crate) carry: Carry,
}

/// What one shot's rounds have done, carried from tick to tick: the bodies already counted (a
/// barrel, a car's nose: once a shot), and each zombie's share (by its pelvis: the momentum it
/// took, the parts struck).
#[derive(Debug, Default)]
pub(crate) struct Carry {
    pub(crate) seen: Vec<BodyId>,
    pub(crate) zombies: Vec<(BodyId, f32, Vec<usize>)>,
}

/// The town's surfaces by where they are, for what a round meets of the static world.
#[derive(Default)]
pub(crate) struct Surfaces {
    cells: HashMap<(i32, i32), Vec<u32>>,
    shapes: Vec<(Solid, u16)>,
    names: Vec<String>,
}

const CELL: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
enum Solid {
    Box([f32; 6]),
    Rbox(Vec3, Vec3, Quat),
    Quad(Vec3, Vec3, Vec3),
    Cyl(Vec3, f32, f32),
}

impl Solid {
    /// How far `p` is outside it (0 inside).
    fn out(&self, p: Vec3) -> f32 {
        match *self {
            Solid::Box(b) => {
                let lo = Vec3::new(b[0], b[1], b[2]);
                let hi = Vec3::new(b[3], b[4], b[5]);
                (lo - p).max(p - hi).max(Vec3::ZERO).length()
            }
            Solid::Rbox(c, h, q) => {
                let l = q.inverse() * (p - c);
                (l.abs() - h).max(Vec3::ZERO).length()
            }
            Solid::Quad(p0, u, v) => {
                let n = u.cross(v).normalize_or_zero();
                let d = p - p0;
                let (a, b) = (d.dot(u) / u.length_squared(), d.dot(v) / v.length_squared());
                let off = (-a).max(a - 1.0).max(0.0) * u.length()
                    + (-b).max(b - 1.0).max(0.0) * v.length();
                d.dot(n).abs() + off
            }
            Solid::Cyl(base, r, h) => {
                let d = p - base;
                let radial = (d.with_y(0.0).length() - r).max(0.0);
                let up = (-d.y).max(d.y - h).max(0.0);
                (radial * radial + up * up).sqrt()
            }
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        match *self {
            Solid::Box(b) => (Vec3::new(b[0], b[1], b[2]), Vec3::new(b[3], b[4], b[5])),
            Solid::Rbox(c, h, q) => {
                let e = (q * Vec3::X * h.x).abs()
                    + (q * Vec3::Y * h.y).abs()
                    + (q * Vec3::Z * h.z).abs();
                (c - e, c + e)
            }
            Solid::Quad(p0, u, v) => {
                let pts = [p0, p0 + u, p0 + v, p0 + u + v];
                let lo = pts.iter().fold(Vec3::splat(f32::MAX), |a, p| a.min(*p));
                let hi = pts.iter().fold(Vec3::splat(f32::MIN), |a, p| a.max(*p));
                (lo, hi)
            }
            Solid::Cyl(b, r, h) => (b - Vec3::new(r, 0.0, r), b + Vec3::new(r, h, r)),
        }
    }
}

impl Surfaces {
    fn build(parts: &[&city::Part]) -> Surfaces {
        let mut out = Surfaces::default();
        for p in parts {
            let (shape, s) = match p {
                city::Part::Box { b, s, .. } => (Solid::Box(*b), s),
                city::Part::Rbox { c, h, q, s, .. } => (
                    Solid::Rbox(Vec3::from(*c), Vec3::from(*h), Quat::from_array(*q)),
                    s,
                ),
                city::Part::Quad { p0, u, v, s, .. } => (
                    Solid::Quad(Vec3::from(*p0), Vec3::from(*u), Vec3::from(*v)),
                    s,
                ),
                city::Part::Cyl {
                    x, y, z, r, h, s, ..
                } => (Solid::Cyl(Vec3::new(*x, *y, *z), *r, *h), s),
                _ => continue,
            };
            let name = match out.names.iter().position(|n| n == s) {
                Some(i) => i,
                None => {
                    out.names.push(s.clone());
                    out.names.len() - 1
                }
            };
            let (lo, hi) = shape.bounds();
            if !(lo.is_finite() && hi.is_finite()) || (hi - lo).max_element() > 4000.0 {
                continue;
            }
            let i = out.shapes.len() as u32;
            out.shapes.push((shape, name as u16));
            let (x0, z0) = ((lo.x / CELL).floor() as i32, (lo.z / CELL).floor() as i32);
            let (x1, z1) = ((hi.x / CELL).floor() as i32, (hi.z / CELL).floor() as i32);
            for x in x0..=x1 {
                for z in z0..=z1 {
                    out.cells.entry((x, z)).or_default().push(i);
                }
            }
        }
        out
    }

    /// The name of the town's surface at `p` (a hit point, a centimetre in from its face), the
    /// nearest within 6 cm.
    fn at(&self, p: Vec3) -> Option<&str> {
        let key = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
        let mut best: Option<(f32, u16)> = None;
        for &i in self.cells.get(&key)? {
            let (shape, name) = self.shapes[i as usize];
            let d = shape.out(p);
            if d <= 0.06 && best.is_none_or(|b| d < b.0) {
                best = Some((d, name));
            }
        }
        best.map(|b| self.names[b.1 as usize].as_str())
    }
}

/// The rounds in flight.
#[derive(Default)]
pub(crate) struct Flight {
    pub(crate) rounds: Vec<Round>,
    pub(crate) shots: Vec<Shot>,
    next: u32,
    surfaces: Option<Surfaces>,
    /// While a flown round's end is worked out: `round_hits` leaves the sparks to its `impact`.
    pub(crate) landing: bool,
    /// Whether the round stepped now holed the range's paper.
    holed: bool,
    /// While a tick's rounds fly: the seated's bodies and the cars with tyres, found once for all
    /// of them (none moves while they do).
    near: Option<(Vec<BodyId>, Vec<(usize, Vec3, f32)>)>,
    /// For the measures: the time spent stepping rounds, the ticks it was spent over, the most in
    /// the air at once.
    #[cfg(test)]
    pub(crate) spent: Duration,
    #[cfg(test)]
    pub(crate) ticks: u32,
}

impl Flight {
    /// The cars with tyres as this tick's rounds see them (`Game::cars_with_tyres`), while they fly.
    pub(crate) fn cars(&self) -> Option<&[(usize, Vec3, f32)]> {
        self.near.as_ref().map(|n| n.1.as_slice())
    }

    /// The bodies standing for the seated (`Game::sitters`), while this tick's rounds fly.
    pub(crate) fn sitters(&self) -> Option<&[BodyId]> {
        self.near.as_ref().map(|n| n.0.as_slice())
    }

    /// The town's surfaces are found again (a plot re-made, D-176).
    pub(crate) fn town_changed(&mut self) {
        self.surfaces = None;
    }
}

/// The direction a round leaves along to cross the sights' line `look` again at `zero` m, at
/// `speed`: lifted in the plane of `look` and up by the angle its fall over that distance needs.
pub(crate) fn launched(look: Vec3, speed: f32, zero: f32) -> Vec3 {
    let right = look.cross(Vec3::Y).normalize_or_zero();
    if right == Vec3::ZERO || speed <= 0.0 {
        return look;
    }
    let up = right.cross(look);
    // (the part of gravity across the line: all of it level, less up or down a slope)
    let across = ROUND_G * look.with_y(0.0).length();
    let lift = (across * zero / (2.0 * speed * speed)).clamp(0.0, 0.2);
    (look * lift.cos() + up * lift.sin()).normalize()
}

/// How far a round of `spec` falls under the line of its sights at `d` m (m; negative: over it),
/// fired level: its zero's lift less gravity's pull over the time to get there.
pub(crate) fn drop_at(spec: &Spec, d: f32) -> f32 {
    ROUND_G * d * (d - spec.zero) / (2.0 * spec.speed * spec.speed)
}

/// How fast the arms' spring brings a kicked gun back (1/s): the pistol's view eased back at this
/// before (D-35, the page's `back` for it), a person's arms whatever they hold.
pub(crate) const ARM_RATE: f32 = 11.0;

/// The view's kick of a shot of `spec` (rad): its recoil (what its rounds carry, times `GAS`) at
/// its bore's height over what it turns about (`lever`) turns the gun and the arms holding it
/// (`hold`), and the arms' spring (`ARM_RATE`, critically damped) stops it at the peak: an
/// impulse on such a spring rises to `L / (I·ω·e)`.
pub(crate) fn kick(spec: &Spec) -> f32 {
    let recoil = spec.push * spec.pellets as f32 * GAS;
    recoil * spec.lever / (spec.hold * ARM_RATE * std::f32::consts::E)
}

/// The speed a shot of `spec` gives its shooter on foot (m/s), away from where it went: what its
/// rounds carry times `GAS` over their mass; the shotgun the owner's `SHOTGUN_SHOVE`.
pub(crate) fn recoil_speed(spec: &Spec) -> f32 {
    if spec.shove > 0.0 {
        spec.shove
    } else {
        spec.push * spec.pellets as f32 * GAS / PLAYER_MASS
    }
}

/// What a round's segment came to this tick.
enum Landed {
    /// It flies on (perhaps having glanced).
    On,
    /// It stopped: on a thing (the body, where, along what, what it carried), a player, a robot,
    /// a tyre; or ran out.
    Thing(BodyId, Vec3, Vec3, f32, Surface),
    Player(usize, Vec3, Vec3, wounds::Zone, f32),
    Robot(usize, Vec3, Vec3, bool),
    Tyre(usize, usize, Vec3, Vec3, f32),
    Out,
}

impl Game {
    /// Whether rounds fly (the world's setting, D-198).
    pub(crate) fn flying(&self) -> bool {
        // (`PLAY_INSTANT_ROUNDS=1`, a test's knob: the setting off, for a measure before and after
        // in one build)
        #[cfg(test)]
        if std::env::var_os("PLAY_INSTANT_ROUNDS").is_some() {
            return false;
        }
        self.settings.on(settings::K::FlyingRounds)
    }

    /// Whether flying rounds slow in the air (D-198's addition, the `round_drag` setting).
    pub(crate) fn dragging(&self) -> bool {
        self.settings.on(settings::K::RoundDrag)
    }

    /// One shot's rounds leaving `eye` along `dirs` (where each pointed: its zero's lift is added
    /// here), fired by player `k` (or nobody) with `kind`'s numbers, passing `skip` (the car it is
    /// fired from); `mounted`, a mounted gun's. Its number, and each round's velocity.
    pub(crate) fn launch(
        &mut self,
        k: Option<usize>,
        eye: Vec3,
        dirs: &[Vec3],
        kind: Kind,
        skip: Vec<BodyId>,
        mounted: Option<(usize, f32, f32)>,
    ) -> (u32, Vec<Vec3>) {
        let spec = kind.spec();
        let id = self.flight.next;
        self.flight.next = self.flight.next.wrapping_add(1);
        let reach = mounted.map_or(spec.reach, |m| m.1);
        let speed = mounted.map_or(spec.speed, |m| m.2);
        let mut vels = Vec::with_capacity(dirs.len());
        // (air drag, the experiment of D-198's addition: none while its setting is off)
        let drag = if self.dragging() {
            ballistics(kind).k()
        } else {
            0.0
        };
        for (i, &d) in dirs.iter().enumerate() {
            let vel = launched_drag(d, speed, spec.zero, drag) * speed;
            vels.push(vel);
            self.flight.rounds.push(Round {
                shot: id,
                i: i as u16,
                at: eye,
                vel,
                gone: 0.0,
                push: spec.push,
                glances: 0,
                skip: skip.clone(),
                drag,
                age: 0,
                hit_speed: speed,
            });
        }
        let tally = self.range.tally.take();
        if let Some(t) = tally {
            self.tally_fired(&t);
        }
        self.flight.shots.push(Shot {
            id,
            by: k.map(|k| self.players[k].id),
            kind,
            mounted: mounted.map(|m| m.0),
            reach,
            tally,
            struck: false,
            carry: Carry::default(),
        });
        (id, vels)
    }

    /// The surface of `body` a round met at `at` (its face's normal `n`).
    pub(crate) fn surface_of(&mut self, body: BodyId, at: Vec3, n: Vec3) -> Surface {
        if self.plate_of(body).is_some() {
            return Surface::Steel;
        }
        if self.glass_of(body).is_some() {
            return Surface::Glass;
        }
        if let Some(o) = self.objs.iter().find(|o| o.alive && o.body == Some(body)) {
            return Surface::of_mat(o.mat);
        }
        if self
            .vehs
            .iter()
            .any(|v| v.built.chassis == body || v.by_body.contains_key(&body))
        {
            return Surface::Metal;
        }
        let moving = self
            .world
            .body(body)
            .is_ok_and(|b| b.motion_type() != MotionType::Static);
        if moving {
            return Surface::Soft;
        }
        if self.flight.surfaces.is_none() {
            let parts: Vec<&city::Part> = self
                .city
                .parts
                .iter()
                .chain(self.city.plots.iter().flat_map(|f| f.parts.iter()))
                .collect();
            self.flight.surfaces = Some(Surfaces::build(&parts));
        }
        let inside = at - n.normalize_or_zero() * 0.01;
        self.flight
            .surfaces
            .as_ref()
            .and_then(|s| s.at(inside))
            .map_or(Surface::Concrete, Surface::of_town)
    }

    /// Every round in flight goes on one tick: its segment cast, what it meets struck or glanced
    /// off, what it passed (paper, webs, spiders) told; each shot's hits worked out together; a
    /// shot whose rounds are all down counted.
    pub(crate) fn rounds_tick(&mut self) {
        if self.flight.rounds.is_empty() {
            return;
        }
        #[cfg(test)]
        let from = Instant::now();
        self.flight.near = Some((self.sitters(), self.cars_with_tyres()));
        let rounds = std::mem::take(&mut self.flight.rounds);
        let mut keep = Vec::with_capacity(rounds.len());
        // (by shot, in the order fired: what landed this tick)
        let mut landed: Vec<(u32, Vec<(Round, Landed)>)> = Vec::new();
        for mut r in rounds {
            let Some(si) = self.flight.shots.iter().position(|s| s.id == r.shot) else {
                continue;
            };
            let (by, reach) = (self.flight.shots[si].by, self.flight.shots[si].reach);
            let k = by.and_then(|id| self.players.iter().position(|p| p.id == id));
            // (its lane counted while it flies: paper it holes on the way, D-70)
            self.range.tally = self.flight.shots[si].tally.take();
            self.flight.holed = false;
            let what = self.round_on(&mut r, k, by, reach);
            self.flight.shots[si].tally = self.range.tally.take();
            if self.flight.holed {
                self.shot_struck(si);
            }
            match landed.iter_mut().find(|l| l.0 == r.shot) {
                Some(l) => l.1.push((r.clone(), what)),
                None => landed.push((r.shot, vec![(r.clone(), what)])),
            }
        }
        // (what they struck may move from here on: a car pushed, a seat emptied)
        self.flight.near = None;
        for (shot, list) in landed {
            let mut ended = Vec::new();
            for (r, what) in list {
                if matches!(what, Landed::On) {
                    keep.push(r);
                } else {
                    ended.push((r, what));
                }
            }
            if !ended.is_empty() {
                self.rounds_landed(shot, ended);
            }
        }
        // (rounds fired while these landed: a mounted gun's next, none today, kept)
        keep.append(&mut self.flight.rounds);
        self.flight.rounds = keep;
        // (shots with nothing left in the air: counted for their lane)
        let live: Vec<u32> = self.flight.rounds.iter().map(|r| r.shot).collect();
        let mut i = 0;
        while i < self.flight.shots.len() {
            if live.contains(&self.flight.shots[i].id) {
                i += 1;
                continue;
            }
            let s = self.flight.shots.remove(i);
            if let Some(t) = s.tally {
                self.tally_landed(&t);
            }
        }
        #[cfg(test)]
        {
            self.flight.spent += from.elapsed();
            self.flight.ticks += 1;
        }
    }

    /// Round `r` (fired by player `k`, id `by`; its shot's `reach`) over this tick's segment.
    fn round_on(&mut self, r: &mut Round, k: Option<usize>, by: Option<u32>, reach: f32) -> Landed {
        if r.drag > 0.0 {
            return self.round_on_drag(r, k, by);
        }
        let g = Vec3::NEG_Y * ROUND_G;
        let mut seg = r.vel * DT + g * (0.5 * DT * DT);
        let left = reach - r.gone;
        if left <= 0.0 {
            return Landed::Out;
        }
        let len = seg.length();
        let last = len >= left;
        if last {
            seg *= left / len;
        }
        // (the shooter is passed until a ricochet: it may come back at them)
        let shooter = if r.glances == 0 { k } else { None };
        let from = r.at;
        let dir = seg.normalize_or_zero();
        let end = self.round_way(shooter, &mut r.skip, from, seg);
        let (f, out) = match end {
            End::Player(j, f, at, zone) => (f, Landed::Player(j, at, dir, zone, r.push)),
            End::Robot(i, f, at, head) => (f, Landed::Robot(i, at, dir, head)),
            End::Tyre(slot, i, f, at) => (f, Landed::Tyre(slot, i, at, dir, r.push)),
            End::Thing(body, f, n) => {
                let at = from + seg * f;
                let surface = self.surface_of(body, at, n);
                // (the angle it came in at, from the surface)
                let n = if n.dot(dir) > 0.0 { -n } else { n };
                let angle = (-dir.dot(n)).clamp(0.0, 1.0).asin();
                match surface.glance() {
                    Some(gl) if angle < gl.critical && r.glances < GLANCES_MOST => {
                        let q = angle / gl.critical;
                        let keep = gl.keep_graze + (gl.keep_critical - gl.keep_graze) * q;
                        // (a little either way off the plane it came in, and off the angle)
                        let (a, b) = (self.draw(), self.draw());
                        let leave = angle * gl.leave * (1.0 + 0.2 * a);
                        let along = (dir - n * dir.dot(n)).normalize_or_zero();
                        let along = Quat::from_axis_angle(n, b * 0.08) * along;
                        let out = (along * leave.cos() + n * leave.sin()).normalize_or_zero();
                        let speed = r.vel.length() * keep;
                        let push = r.push * keep;
                        // (what it gave the thing: the momentum it lost)
                        let gave = dir * r.push - out * push;
                        self.knock(body, at, gave);
                        self.tidy.hit(body);
                        let s = r.shot;
                        let more = json!({"s": s, "i": r.i, "by": by, "m": surface.word(),
                            "v": [out.x * speed, out.y * speed, out.z * speed],
                            "deg": (angle.to_degrees() * 10.0).round() / 10.0,
                            "keep": (keep * 100.0).round() / 100.0});
                        self.event("glance", at, more);
                        self.passed(by, from, at);
                        r.gone += seg.length() * f;
                        r.at = at + out * 0.01;
                        r.vel = out * speed;
                        r.push = push;
                        r.glances += 1;
                        return Landed::On;
                    }
                    _ => (f, Landed::Thing(body, at, dir, r.push, surface)),
                }
            }
            End::Nothing => (1.0, Landed::On),
        };
        let to = from + seg * f;
        self.passed(by, from, to);
        r.gone += seg.length() * f;
        if !matches!(out, Landed::On) {
            r.at = to;
            return out;
        }
        r.at = to;
        r.vel += g * DT;
        if last || r.at.y < self.ground_at(r.at.x, r.at.z) - UNDER {
            return Landed::Out;
        }
        Landed::On
    }

    /// Round `r` with air drag (D-198's addition) over this tick: its segment from where it is to
    /// where gravity and drag take it, through the same way and the same glances as `round_on`;
    /// it flies until it meets something or the ground (no reach), `DRAG_LIFE` s at most; what it
    /// carries falls with its speed. The shooter is passed for its first half second, then not:
    /// one shot up may come down on them.
    fn round_on_drag(&mut self, r: &mut Round, k: Option<usize>, by: Option<u32>) -> Landed {
        r.age += 1;
        if r.age as f32 * DT > DRAG_LIFE {
            return Landed::Out;
        }
        let (to, vel) = drag_step(r.at, r.vel, r.drag, DT);
        let seg = to - r.at;
        let (v0, v1) = (r.vel.length(), vel.length());
        let shooter = if r.glances == 0 && r.age <= 30 {
            k
        } else {
            None
        };
        let from = r.at;
        let dir = seg.normalize_or_zero();
        let end = self.round_way(shooter, &mut r.skip, from, seg);
        let f = match &end {
            End::Player(_, f, _, _)
            | End::Robot(_, f, _, _)
            | End::Tyre(_, _, f, _)
            | End::Thing(_, f, _) => *f,
            End::Nothing => 1.0,
        };
        // (its speed and what it carries where it met it)
        let speed = v0 + (v1 - v0) * f;
        if v0 > 0.0 {
            r.push *= speed / v0;
        }
        r.hit_speed = speed;
        r.vel = r.vel.normalize_or_zero() * speed;
        let out = match end {
            End::Player(j, _, at, zone) => Landed::Player(j, at, dir, zone, r.push),
            End::Robot(i, _, at, head) => Landed::Robot(i, at, dir, head),
            End::Tyre(slot, i, _, at) => Landed::Tyre(slot, i, at, dir, r.push),
            End::Thing(body, _, n) => {
                let at = from + seg * f;
                match self.glance_off(r, by, body, at, n, dir) {
                    Some(l) => l,
                    None => {
                        self.passed(by, from, at);
                        r.gone += seg.length() * f;
                        return Landed::On;
                    }
                }
            }
            End::Nothing => Landed::On,
        };
        let at = from + seg * f;
        self.passed(by, from, at);
        r.gone += seg.length() * f;
        r.at = at;
        if !matches!(out, Landed::On) {
            return out;
        }
        r.vel = vel;
        r.push *= if speed > 0.0 { v1 / speed } else { 1.0 };
        r.hit_speed = v1;
        let off = r.at.abs().max_element() > FRAME_MOST;
        if off || r.at.y < self.ground_at(r.at.x, r.at.z) - UNDER {
            return Landed::Out;
        }
        Landed::On
    }

    /// Round `r` met `body` at `at` (its face's normal `n`) going along `dir`: glanced off it if it
    /// came in shallow enough on a hard surface (none: it flies on from there, as `round_on`'s
    /// glance), or stopped there.
    fn glance_off(
        &mut self,
        r: &mut Round,
        by: Option<u32>,
        body: BodyId,
        at: Vec3,
        n: Vec3,
        dir: Vec3,
    ) -> Option<Landed> {
        let surface = self.surface_of(body, at, n);
        let n = if n.dot(dir) > 0.0 { -n } else { n };
        let angle = (-dir.dot(n)).clamp(0.0, 1.0).asin();
        match surface.glance() {
            Some(gl) if angle < gl.critical && r.glances < GLANCES_MOST => {
                let q = angle / gl.critical;
                let keep = gl.keep_graze + (gl.keep_critical - gl.keep_graze) * q;
                let (a, b) = (self.draw(), self.draw());
                let leave = angle * gl.leave * (1.0 + 0.2 * a);
                let along = (dir - n * dir.dot(n)).normalize_or_zero();
                let along = Quat::from_axis_angle(n, b * 0.08) * along;
                let out = (along * leave.cos() + n * leave.sin()).normalize_or_zero();
                let speed = r.vel.length() * keep;
                let push = r.push * keep;
                let gave = dir * r.push - out * push;
                self.knock(body, at, gave);
                self.tidy.hit(body);
                let more = json!({"s": r.shot, "i": r.i, "by": by, "m": surface.word(),
                    "v": [out.x * speed, out.y * speed, out.z * speed],
                    "deg": (angle.to_degrees() * 10.0).round() / 10.0,
                    "keep": (keep * 100.0).round() / 100.0});
                self.event("glance", at, more);
                r.at = at + out * 0.01;
                r.vel = out * speed;
                r.push = push;
                r.hit_speed = speed;
                r.glances += 1;
                None
            }
            _ => Some(Landed::Thing(body, at, dir, r.push, surface)),
        }
    }

    /// A round from `from` to `to` passed what does not stop it: the range's paper (holed), a
    /// web's strands (cut, D-184), a spider near it (it backs off, D-100). Whether it holed paper.
    fn passed(&mut self, by: Option<u32>, from: Vec3, to: Vec3) -> bool {
        let holed = self.paper_holes(from, to);
        self.flight.holed |= holed;
        self.rounds_on_webs(from, &[to], by.unwrap_or(u32::MAX));
        self.rounds_past_spiders(from, &[to]);
        holed
    }

    /// Shot `shot`'s rounds that ended this tick (each with what it came to): what they struck
    /// worked out together, as `guns::fire` did for an instant shot.
    fn rounds_landed(&mut self, shot: u32, ended: Vec<(Round, Landed)>) {
        let Some(si) = self.flight.shots.iter().position(|s| s.id == shot) else {
            return;
        };
        let (by, kind, mounted) = {
            let s = &self.flight.shots[si];
            (s.by, s.kind, s.mounted)
        };
        let spec = kind.spec();
        let who = by.unwrap_or(u32::MAX);
        // (its lane's count, while its rounds land)
        self.range.tally = self.flight.shots[si].tally.take();
        let mut hits: Vec<(BodyId, Vec3, Vec3, f32)> = Vec::new();
        let mut on_players = Vec::new();
        let mut push_players = spec.push;
        let mut on_robots = Vec::new();
        let mut on_tyres = Vec::new();
        let mut impacts: Vec<(Surface, u16, Vec3, f32)> = Vec::new();
        let dragged = ended.iter().any(|(r, _)| r.drag > 0.0);
        let mut spent: Vec<(u16, Vec3)> = Vec::new();
        for (r, what) in ended {
            match what {
                Landed::Thing(b, at, dir, push, surface) => {
                    hits.push((b, at, dir, push));
                    impacts.push((surface, r.i, at, r.hit_speed));
                }
                Landed::Player(j, at, dir, zone, push) => {
                    on_players.push((j, at, dir, zone));
                    push_players = push_players.min(push);
                    impacts.push((Surface::Flesh, r.i, at, r.hit_speed));
                }
                Landed::Robot(i, at, dir, head) => {
                    on_robots.push((i, at, dir, head));
                    impacts.push((Surface::Metal, r.i, at, r.hit_speed));
                }
                Landed::Tyre(slot, i, at, dir, push) => {
                    on_tyres.push((slot, i, at, dir, push));
                    impacts.push((Surface::Soft, r.i, at, r.hit_speed));
                }
                Landed::Out => spent.push((r.i, r.at)),
                Landed::On => {}
            }
        }
        // (where each ended, by what it met: the page's sounds and puffs, its tracer stopped)
        let mut by_surface: Vec<(Surface, Vec<u16>, Vec<Vec3>, Vec<f32>)> = Vec::new();
        for (s, i, at, v) in impacts {
            match by_surface.iter_mut().find(|q| q.0 == s) {
                Some(q) => {
                    q.1.push(i);
                    q.2.push(at);
                    q.3.push(v);
                }
                None => by_surface.push((s, vec![i], vec![at], vec![v])),
            }
        }
        for (s, ns, ats, vs) in by_surface {
            let ends: Vec<Value> = ats.iter().map(|a| json!([a.x, a.y, a.z])).collect();
            let mut e = json!({"s": shot, "n": ns, "ends": ends, "m": s.word(), "by": by, "kind": spec.name});
            // (with drag, D-198's addition: each round's speed there, m/s, and its energy, J)
            if dragged {
                let m = ballistics(kind).mass;
                let r1 = |x: f32| (x * 10.0).round() / 10.0;
                e["spd"] = json!(vs.iter().map(|&v| r1(v)).collect::<Vec<_>>());
                e["j"] = json!(vs.iter().map(|&v| r1(0.5 * m * v * v)).collect::<Vec<_>>());
            }
            self.event("impact", ats[0], e);
        }
        // (those that ran out of their reach or fell under the ground: their tracers stopped there,
        // no sound)
        if let Some(&(_, at)) = spent.first() {
            let ns: Vec<u16> = spent.iter().map(|q| q.0).collect();
            let ends: Vec<Value> = spent.iter().map(|q| json!([q.1.x, q.1.y, q.1.z])).collect();
            self.event_unheard(
                "spent",
                at,
                json!({"s": shot, "n": ns, "ends": ends, "by": by}),
            );
        }
        let alive = hits.iter().any(|&(b, _, _, _)| self.alive_or_target(b))
            || !on_players.is_empty()
            || !on_robots.is_empty();
        let plain: Vec<(BodyId, Vec3, Vec3)> =
            hits.iter().map(|&(b, at, d, _)| (b, at, d)).collect();
        self.spatter_of(&plain, &on_players, spec.pellets);
        self.rounds_on_spider_joints(&plain, who, kind);
        let mut carry = std::mem::take(&mut self.flight.shots[si].carry);
        self.flight.landing = true;
        self.round_hits_with(&hits, who, kind, &mut carry);
        self.flight.landing = false;
        if !on_players.is_empty() {
            self.rounds_on_players(&on_players, who, push_players);
        }
        if !on_robots.is_empty() {
            self.rounds_on_robots(&on_robots, who);
        }
        for (slot, i, at, dir, push) in on_tyres {
            self.puncture(slot, i, "round", at, by);
            let chassis = self.vehs[slot].built.chassis;
            self.knock(chassis, at, dir * push);
        }
        // (the shot's index may have moved: shots are only removed in `rounds_tick`)
        let Some(si) = self.flight.shots.iter().position(|s| s.id == shot) else {
            return;
        };
        let s = &mut self.flight.shots[si];
        s.carry = carry;
        s.tally = self.range.tally.take();
        if let Some(m) = mounted
            && alive
            && m < self.mounteds.len()
        {
            self.mounteds[m].struck += 1;
        }
        if alive {
            self.shot_struck(si);
        }
    }

    /// Shot `si` struck something alive or a target: counted once a shot (D-77's hits; a mounted
    /// gun's are its own).
    fn shot_struck(&mut self, si: usize) {
        let s = &mut self.flight.shots[si];
        let first = !s.struck;
        s.struck = true;
        let (by, mounted) = (s.by, s.mounted);
        if first && mounted.is_none() {
            self.tally(by, "hits", 1.0);
        }
    }

    /// For a test: steps until no round is in the air (at most `most` ticks); the ticks it took.
    #[cfg(test)]
    pub(crate) fn land_rounds(&mut self, most: u32) -> u32 {
        let mut n = 0;
        while !self.flight.rounds.is_empty() && n < most {
            self.step();
            n += 1;
        }
        n
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Where the last shot's first round ended (D-198: its rounds stepped down first, at most 60
    /// ticks): the instant shot's `to`, or the flown round's `impact`, its last `glance`'s way on
    /// to where it was `spent`.
    pub(crate) fn shot_end(g: &mut Game) -> Option<Vec3> {
        g.land_rounds(60);
        let shot = g.events.iter().rev().find(|e| e["k"] == "shot")?.clone();
        let p = |t: &Value| {
            Some(Vec3::new(
                t[0].as_f64()? as f32,
                t[1].as_f64()? as f32,
                t[2].as_f64()? as f32,
            ))
        };
        if shot.get("to").is_some() {
            return p(&shot["to"]);
        }
        let s = shot["s"].as_u64()?;
        g.events
            .iter()
            .filter(|e| (e["k"] == "impact" || e["k"] == "spent") && e["s"].as_u64() == Some(s))
            .find_map(|e| p(&e["ends"][0]))
    }

    /// The sparks a round's end threw in `events`: the instant round's `ricochet`, or a flown one's
    /// `impact` on something hard, or its `glance` (D-198: a flown round's end sends its own).
    pub(crate) fn sparks_in(events: &[Value]) -> usize {
        events
            .iter()
            .filter(|e| {
                e["k"] == "ricochet"
                    || e["k"] == "glance"
                    || (e["k"] == "impact"
                        && matches!(
                            e["m"].as_str(),
                            Some("metal" | "steel" | "concrete" | "asphalt")
                        ))
            })
            .count()
    }

    fn town() -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..3 {
            g.step();
        }
        g
    }

    /// A static wall 40 m square facing back along `dir` (level), its middle `d` m from `from`.
    fn wall(g: &mut Game, from: Vec3, dir: Vec3, d: f32) -> BodyId {
        let mid = from + dir * (d + 0.5);
        let rot = Quat::from_rotation_arc(Vec3::Z, dir);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(20.0, 20.0, 0.5)).expect("a box"),
                &BodySettings::new_static()
                    .position(v3(mid))
                    .rotation(rot.into()),
            )
            .expect("a wall")
    }

    /// The events of kind `k` for shot `s`.
    fn of_shot(g: &Game, k: &str, s: u32) -> Vec<Value> {
        g.events
            .iter()
            .filter(|e| e["k"] == k && e["s"].as_u64() == Some(s as u64))
            .cloned()
            .collect()
    }

    fn v(e: &Value) -> Vec3 {
        Vec3::new(
            e[0].as_f64().unwrap_or(0.0) as f32,
            e[1].as_f64().unwrap_or(0.0) as f32,
            e[2].as_f64().unwrap_or(0.0) as f32,
        )
    }

    /// One round of `kind` launched from `from` along `look` (its zero's lift added): where it
    /// ended (none: it never did in `most` ticks) and the ticks it flew.
    fn fly(g: &mut Game, kind: Kind, from: Vec3, look: Vec3, most: u32) -> (Option<Vec3>, u32) {
        let (s, _) = g.launch(None, from, &[look], kind, Vec::new(), None);
        g.events.clear();
        let mut ticks = 0;
        let mut end = None;
        while ticks < most {
            g.step();
            ticks += 1;
            if let Some(e) = of_shot(g, "impact", s).first() {
                end = Some(v(&e["ends"][0]));
                break;
            }
        }
        (end, ticks)
    }

    /// D-198: a round falls under its sights' line by gravity alone, from the zero on, as
    /// `drop_at` has it; on the line at its zero (the point aimed at, D-65's bar at one
    /// distance); and takes its distance over its speed to get there. Fired level 300 m over
    /// the town at a wall at each distance.
    #[test]
    fn a_round_falls_from_its_zero() {
        let mut g = town();
        // (over the town's tallest, nothing between but the wall)
        let from = Vec3::new(0.0, 300.0, 0.0);
        let mut rows = Vec::new();
        let mut worst_zero = 0.0f32;
        let mut worst_model = 0.0f32;
        for kind in Kind::ALL {
            let spec = kind.spec();
            for d in [10.0f32, 25.0, 50.0, 100.0, 200.0, 450.0] {
                if d > spec.reach - 1.0 {
                    continue;
                }
                // (each its own direction, its own wall)
                let a = d * 0.37 + spec.speed * 0.01;
                let dir = Vec3::new(a.sin(), 0.0, a.cos());
                let w = wall(&mut g, from, dir, d);
                let (end, ticks) = fly(&mut g, kind, from, dir, 60);
                let _ = g.world.remove_body(w);
                let end = end.expect("it reached the wall");
                let along = (end - from).with_y(0.0).length();
                assert!(
                    (along - d).abs() < 0.05,
                    "{} at {d} m ended {along} m off",
                    spec.name
                );
                let drop = from.y - end.y;
                worst_model = worst_model.max((drop - drop_at(spec, d)).abs());
                if (d - spec.zero).abs() < 0.01 {
                    worst_zero = worst_zero.max(drop.abs());
                }
                rows.push(format!(
                    "{} {d} m: {:+.1} cm under the line ({:+.1} by the sum), {ticks} ticks",
                    spec.name,
                    drop * 100.0,
                    drop_at(spec, d) * 100.0
                ));
            }
        }
        eprintln!("DROP {}", rows.join("; "));
        assert!(
            worst_zero < 0.003,
            "on the line at the zero: {worst_zero} m off"
        );
        assert!(
            worst_model < 0.003,
            "as the sum has it: {worst_model} m off"
        );
    }

    /// Where a surface `kind` of the town is, a face of it to shoot at: (a point on it, its normal).
    fn face(g: &mut Game, want: Surface) -> Option<(Vec3, Vec3)> {
        let spawn = Vec3::from(g.city.spawn);
        for i in 0..4000 {
            let a = i as f32 * 0.61;
            let r = 4.0 + (i as f32) * 0.08;
            let o = spawn + Vec3::new(a.sin() * r, 0.0, a.cos() * r);
            // down onto the ground, and level at walls
            for (from, d) in [
                (o + Vec3::Y * 3.0, Vec3::NEG_Y * 6.0),
                (o + Vec3::Y * 1.2, Vec3::new(a.cos(), 0.0, -a.sin()) * 12.0),
            ] {
                let cast = oxijolt::RayCast::new(v3(from), d.into());
                let layers = [oxijolt::ObjectLayer::NON_MOVING];
                let Some(h) = g
                    .world
                    .cast_ray(&cast, &QueryFilter::new().object_layers(&layers))
                    .ok()
                    .flatten()
                else {
                    continue;
                };
                let at = from + d * h.fraction;
                let n = Vec3::from(h.normal);
                if g.surface_of(h.body, at, n) == want {
                    return Some((at, n));
                }
            }
        }
        None
    }

    /// One round of `kind` at `at` on a face of normal `n`, coming in `deg` degrees off the face:
    /// (what it met, glanced, the angle it left at (deg), the share of its speed kept).
    fn at_angle(
        g: &mut Game,
        kind: Kind,
        at: Vec3,
        n: Vec3,
        deg: f32,
        side: Vec3,
    ) -> (String, bool, f32, f32) {
        let t = (side - n * side.dot(n)).normalize_or_zero();
        let a = deg.to_radians();
        let dir = (t * a.cos() - n * a.sin()).normalize();
        // (from close by, so nothing beside the face is met first)
        let from = at - dir * 0.4;
        // (no zero's lift: straight along `dir`)
        let speed = kind.spec().speed;
        let s = g.flight.next;
        g.flight.next += 1;
        g.flight.rounds.push(Round {
            shot: s,
            i: 0,
            at: from,
            vel: dir * speed,
            gone: 0.0,
            push: kind.spec().push,
            glances: GLANCES_MOST - 1,
            skip: Vec::new(),
            drag: 0.0,
            age: 0,
            hit_speed: speed,
        });
        g.flight.shots.push(Shot {
            id: s,
            by: None,
            kind,
            mounted: None,
            reach: 1.0,
            tally: None,
            struck: false,
            carry: Carry::default(),
        });
        g.events.clear();
        g.step();
        if let Some(e) = of_shot(g, "glance", s).first() {
            let out = v(&e["v"]);
            let leave = (out.normalize_or_zero().dot(n)).asin().to_degrees();
            return (
                e["m"].as_str().unwrap_or("").to_string(),
                true,
                leave,
                out.length() / speed,
            );
        }
        let m = of_shot(g, "impact", s)
            .first()
            .map_or("nothing".to_string(), |e| {
                e["m"].as_str().unwrap_or("").to_string()
            });
        (m, false, 0.0, 0.0)
    }

    /// D-198 (Q205: "rounds ricochet only at shallow angles, as real ones do"): a round off the
    /// street's asphalt, a wall, a car's side and the range's steel at angles from a graze to
    /// steep, each measured as it goes in the game: which glance, the angle they leave at and the
    /// speed they keep.
    #[test]
    fn rounds_glance_only_shallow() {
        let mut g = town();
        let mut rows = Vec::new();
        let mut table: Vec<(Surface, f32, bool)> = Vec::new();
        // (each face as a probe to find it again before each round: what it is on, if it moves,
        // and a ray to it in that body's frame; the car rocks and the gong swings a little)
        let mut faces: Vec<(Surface, Option<BodyId>, Vec3, Vec3, bool)> = Vec::new();
        for s in [Surface::Asphalt, Surface::Concrete] {
            if let Some((at, n)) = face(&mut g, s) {
                faces.push((s, None, at + n * 0.5, -n, false));
            }
        }
        // a car's side: the first parked sedan's, its body's flank
        if let Some(slot) = g.vehs.iter().position(|v| v.model == "sedan") {
            let chassis = g.vehs[slot].built.chassis;
            let (c, q) = pose(&g.world, chassis).expect("a car");
            let side = q * Vec3::X;
            'probe: for dy in [0.1f32, 0.0, 0.2, -0.1, 0.3] {
                for dz in [0.6f32, -0.6, 0.3, -0.3, 0.9, 0.0] {
                    let from = c + side * 3.0 + Vec3::Y * dy + q * Vec3::Z * dz;
                    let cast = oxijolt::RayCast::new(v3(from), (-side * 3.0).into());
                    let Some(h) = g.world.cast_ray(&cast, &QueryFilter::new()).ok().flatten()
                    else {
                        continue;
                    };
                    let n = Vec3::from(h.normal);
                    let at = from - side * 3.0 * h.fraction;
                    let what = g.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .find(|p| p.body == h.body)
                        .map_or("its chassis".to_string(), |p| p.id.clone());
                    if n.y.abs() < 0.3 && g.surface_of(h.body, at, n) == Surface::Metal {
                        let inv = q.inverse();
                        faces.push((
                            Surface::Metal,
                            Some(chassis),
                            inv * (at + n * 0.5 - c),
                            inv * -n,
                            false,
                        ));
                        eprintln!(
                            "GLANCE the sedan's side ({what}) at dy {dy} dz {dz}, its normal {n:?}"
                        );
                        break 'probe;
                    }
                }
            }
        }
        // a gong at the range, from its firing line
        if let Some(i) = (0..g.range.plates.len()).find(|&i| g.range.plates[i].hangs()) {
            // (from the firing line's side, east: it hangs facing west; rounds along it come up
            // from under it, its frame's posts beside it)
            let p = pose(&g.world, g.range.plates[i].body).expect("a gong").0;
            faces.push((Surface::Steel, None, p - Vec3::X * 1.5, Vec3::X, true));
        }
        assert_eq!(faces.len(), 4, "the four faces found: {faces:?}");
        for (want, body, from_l, d_l, up) in faces {
            for deg in [3.0f32, 6.0, 9.0, 12.0, 14.0, 17.0, 20.0, 24.0, 28.0, 45.0] {
                for kind in [Kind::Pistol, Kind::Rifle] {
                    // (the face found again)
                    let (from, d) = match body.and_then(|b| pose(&g.world, b)) {
                        Some((p, q)) => (p + q * from_l, q * d_l),
                        None => (from_l, d_l),
                    };
                    let cast = oxijolt::RayCast::new(v3(from), (d * 3.0).into());
                    let h = g
                        .world
                        .cast_ray(&cast, &QueryFilter::new())
                        .ok()
                        .flatten()
                        .expect("the face again");
                    let (at, n) = (from + d * 3.0 * h.fraction, Vec3::from(h.normal));
                    let side = if up {
                        Vec3::Y
                    } else if n.y.abs() > 0.7 {
                        Vec3::X
                    } else {
                        Vec3::Y.cross(n)
                    };
                    let (m, glanced, leave, keep) = at_angle(&mut g, kind, at, n, deg, side);
                    // (the steel swings and the car rocks a little from each: let them settle; the
                    // rounds that stop in the car's body are not let add up to blow it up, D-30)
                    for v in g.vehs.iter_mut() {
                        v.shots = 0;
                    }
                    for _ in 0..if up { 180 } else { 20 } {
                        g.step();
                    }
                    if kind == Kind::Pistol {
                        table.push((want, deg, glanced));
                    }
                    rows.push(format!(
                        "{} {} at {deg}°: {}",
                        kind.spec().name,
                        m,
                        if glanced {
                            format!("glanced, left at {leave:.1}°, kept {:.0}%", keep * 100.0)
                        } else {
                            "stopped".to_string()
                        }
                    ));
                    assert_eq!(
                        m,
                        want.word(),
                        "{} at {deg}°: the face probed on {:?} (a plate: {:?}) at {at:?}, its normal {n:?}",
                        want.word(),
                        h.body,
                        g.plate_of(h.body)
                    );
                }
            }
        }
        eprintln!("GLANCE {}", rows.join("; "));
        for (s, deg, glanced) in table {
            let crit = s.glance().expect("hard").critical.to_degrees();
            // (an edge a degree or two either way: the face's own tilt where it was struck)
            if (deg - crit).abs() > 2.0 {
                assert_eq!(
                    glanced,
                    deg < crit,
                    "{} at {deg}° (critical {crit}°)",
                    s.word()
                );
            }
        }
    }

    /// D-198's cost: the time spent stepping rounds a tick with `N` in the air in the town (kept
    /// topped up: pistol rounds from about the start, level, every way), `ROUNDS_N=10,50`.
    #[test]
    #[ignore = "measures; cargo test rounds_cost -- --ignored --nocapture"]
    fn rounds_cost() {
        let ns: Vec<usize> = std::env::var("ROUNDS_N")
            .ok()
            .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or(vec![10, 50]);
        for n in ns {
            let mut g = town();
            let spawn = Vec3::from(g.city.spawn);
            let mut fired = 0u32;
            let mut base = Duration::ZERO;
            let mut ticks = 0u32;
            let mut most = 0usize;
            let mut step_total = Duration::ZERO;
            for t in 0..600u32 {
                while g.flight.rounds.len() < n {
                    let a = fired as f32 * 2.399;
                    let r = (fired % 7) as f32 * 3.0;
                    let from = spawn + Vec3::new(a.sin() * r, 1.6, a.cos() * r);
                    let dir = Vec3::new(a.cos(), 0.02, -a.sin()).normalize();
                    let kind = if fired % 3 == 0 {
                        Kind::Rifle
                    } else {
                        Kind::Pistol
                    };
                    g.launch(None, from, &[dir], kind, Vec::new(), None);
                    fired += 1;
                }
                most = most.max(g.flight.rounds.len());
                let before = g.flight.spent;
                let s0 = Instant::now();
                g.step();
                let took = s0.elapsed();
                if t >= 60 {
                    base += g.flight.spent - before;
                    step_total += took;
                    ticks += 1;
                }
                g.events.clear();
            }
            eprintln!(
                "ROUNDS {n} in the air (at most {most}, {fired} fired): {:.3} ms a tick stepping them (mean over {ticks} ticks), the whole step {:.2} ms",
                base.as_secs_f64() * 1000.0 / ticks as f64,
                step_total.as_secs_f64() * 1000.0 / ticks as f64
            );
        }
    }
}

#[cfg(test)]
mod drag {
    use super::*;
    use crate::settings::K;

    /// A test's town with air drag on (D-198's addition) or off.
    fn town(on: bool) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.settings
            .set_for_test(K::RoundDrag, if on { 1.0 } else { 0.0 });
        for _ in 0..3 {
            g.step();
        }
        g
    }

    /// One round of `kind` launched from `from` along `dir` exactly (no zero's lift), nobody's;
    /// stepped until it ends (at most `most` ticks): its highest point and the tick it was there,
    /// the ticks it flew, the event that ended it.
    fn fly(
        g: &mut Game,
        kind: Kind,
        from: Vec3,
        dir: Vec3,
        most: u32,
    ) -> (Vec3, u32, u32, Option<Value>) {
        let spec = kind.spec();
        let k = if g.dragging() {
            ballistics(kind).k()
        } else {
            0.0
        };
        let s = g.flight.next;
        g.flight.next += 1;
        g.flight.rounds.push(Round {
            shot: s,
            i: 0,
            at: from,
            vel: dir * spec.speed,
            gone: 0.0,
            push: spec.push,
            glances: 0,
            skip: Vec::new(),
            drag: k,
            age: 0,
            hit_speed: spec.speed,
        });
        g.flight.shots.push(Shot {
            id: s,
            by: None,
            kind,
            mounted: None,
            reach: spec.reach,
            tally: None,
            struck: false,
            carry: Carry::default(),
        });
        g.events.clear();
        let (mut top, mut top_at, mut n) = (from, 0, 0);
        while n < most {
            g.step();
            n += 1;
            if let Some(r) = g.flight.rounds.iter().find(|r| r.shot == s) {
                if r.at.y > top.y {
                    (top, top_at) = (r.at, n);
                }
            }
            let end = g
                .events
                .iter()
                .find(|e| {
                    (e["k"] == "impact" || e["k"] == "spent") && e["s"].as_u64() == Some(s as u64)
                })
                .cloned();
            if end.is_some() {
                return (top, top_at, n, end);
            }
            g.events.clear();
        }
        (top, top_at, n, None)
    }

    fn v(e: &Value) -> Vec3 {
        Vec3::new(
            e[0].as_f64().unwrap_or(0.0) as f32,
            e[1].as_f64().unwrap_or(0.0) as f32,
            e[2].as_f64().unwrap_or(0.0) as f32,
        )
    }

    /// D-198's addition: each round's speed kept downrange, against its maker's published figures
    /// (fps converted at 0.3048): fired level 300 m over the town at a wall at each distance, its
    /// speed where it struck over its speed leaving; within 2% (the pistol and the rifle), within
    /// 6% (the pellet: no one coefficient keeps both of its published points); and the speed left at
    /// each gun's reach.
    #[test]
    fn drag_keeps_the_published_speeds() {
        let mut g = town(true);
        let from = Vec3::new(0.0, 300.0, 0.0);
        // (gun, yards, the published share kept, the tolerance)
        let rows: [(Kind, f32, f32, f32); 7] = [
            (Kind::Pistol, 50.0, 1049.0 / 1150.0, 0.02),
            (Kind::Pistol, 100.0, 977.0 / 1150.0, 0.02),
            (Kind::Rifle, 100.0, 2591.0 / 2790.0, 0.02),
            (Kind::Rifle, 200.0, 2401.0 / 2790.0, 0.02),
            (Kind::Rifle, 300.0, 2219.0 / 2790.0, 0.02),
            (Kind::Shotgun, 50.0, 1060.0 / 1290.0, 0.06),
            (Kind::Shotgun, 100.0, 780.0 / 1290.0, 0.06),
        ];
        let mut said = Vec::new();
        let mut bad = Vec::new();
        for (n, &(kind, yd, published, tol)) in rows.iter().enumerate() {
            let d = yd * 0.9144;
            let a = n as f32 * 0.9;
            let dir = Vec3::new(a.sin(), 0.0, a.cos());
            let mid = from + dir * (d + 0.5);
            let w = g
                .world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(20.0, 20.0, 0.5)).expect("a box"),
                    &BodySettings::new_static()
                        .position(v3(mid))
                        .rotation(Quat::from_rotation_arc(Vec3::Z, dir).into()),
                )
                .expect("a wall");
            let (_, _, ticks, end) = fly(&mut g, kind, from, dir, 300);
            let _ = g.world.remove_body(w);
            let e = end.expect("it struck the wall");
            let spd = e["spd"][0].as_f64().unwrap_or(0.0) as f32;
            let kept = spd / kind.spec().speed;
            said.push(format!(
                "{} {yd} yd: kept {:.1}% ({:.0} m/s, {:.0} mph) against the published {:.1}%, {ticks} ticks",
                kind.spec().name,
                kept * 100.0,
                spd,
                spd * 2.23694,
                published * 100.0
            ));
            if (kept / published - 1.0).abs() > tol {
                bad.push(format!("{} at {yd} yd", kind.spec().name));
            }
        }
        // the speed left at each gun's reach, and the drop there with drag and without (fired level
        // from the eye, its zero's lift each way)
        for kind in Kind::ALL {
            let spec = kind.spec();
            let k = ballistics(kind).k();
            let mut reach = Vec::new();
            for kk in [0.0, k] {
                let dir = launched_drag(Vec3::X, spec.speed, spec.zero, kk);
                let (mut p, mut vel) = (Vec3::ZERO, dir * spec.speed);
                let mut t = 0.0;
                while p.x < spec.reach {
                    let (np, nv) = if kk > 0.0 {
                        drag_step(p, vel, kk, DT)
                    } else {
                        (
                            p + vel * DT + Vec3::NEG_Y * (0.5 * ROUND_G * DT * DT),
                            vel + Vec3::NEG_Y * ROUND_G * DT,
                        )
                    };
                    if np.x >= spec.reach {
                        let u = (spec.reach - p.x) / (np.x - p.x);
                        p += (np - p) * u;
                        vel += (nv - vel) * u;
                        t += DT * u;
                        break;
                    }
                    (p, vel, t) = (np, nv, t + DT);
                }
                reach.push((-p.y, vel.length(), t));
            }
            said.push(format!(
                "{} at its reach ({} m): {:.0} m/s ({:.0} mph) left, dropped {:.2} m under its sights in {:.2} s (without drag {:.2} m in {:.2} s); falls at {:.0} m/s ({:.0} mph)",
                spec.name,
                spec.reach,
                reach[1].1,
                reach[1].1 * 2.23694,
                reach[1].0,
                reach[1].2,
                reach[0].0,
                reach[0].2,
                ballistics(kind).terminal(),
                ballistics(kind).terminal() * 2.23694
            ));
        }
        // the published drop: the pistol at 1,150 fps zeroed at 25 yd with its sights 0.9 in over
        // the bore, 8.8 in under them at 100 yd (Federal's table)
        let k = ballistics(Kind::Pistol).k();
        let (v0, sight, zero, at) = (1150.0 * 0.3048, 0.9 * 0.0254, 25.0 * 0.9144, 100.0 * 0.9144);
        let path = |lift: f32| {
            let (mut p, mut vel) = (Vec3::ZERO, Vec3::new(lift.cos(), lift.sin(), 0.0) * v0);
            let (mut at_zero, mut at_far) = (0.0, 0.0);
            while p.x < at {
                let (np, nv) = drag_step(p, vel, k, DT / 4.0);
                for (x, out) in [(zero, &mut at_zero), (at, &mut at_far)] {
                    if p.x < x && np.x >= x {
                        *out = p.y + (np.y - p.y) * (x - p.x) / (np.x - p.x);
                    }
                }
                (p, vel) = (np, nv);
            }
            (at_zero - sight, at_far - sight)
        };
        let (mut lo, mut hi) = (0.0f32, 0.02f32);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if path(mid).0 > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let drop = -path(lo).1 / 0.0254;
        said.push(format!("the pistol's drop at 100 yd zeroed at 25 yd, its sights 0.9 in up: {drop:.1} in (published 8.8)"));
        eprintln!("DRAG {}", said.join("; "));
        assert!(bad.is_empty(), "off the published speeds: {bad:?}");
        assert!(
            (drop - 8.8).abs() < 1.0,
            "the pistol's drop at 100 yd: {drop} in"
        );
    }

    /// D-198's addition: a round shot straight up comes back down, lands within `DRAG_LIFE` near
    /// where it was fired (still air), and its energy where it lands is its mass times its speed
    /// squared over two. The rifle's against Hatcher's (*Hatcher's Notebook*: a .30 caliber 150 gr
    /// ball round up about 9,000 ft, 18 s up and 31 s down, back at about 300 fps, base first):
    /// its height, times and the speed it comes back at within 15%, 20%, 20% and 25%.
    #[test]
    fn a_round_shot_up_comes_back_down() {
        let mut g = town(true);
        let from = Vec3::from(g.city.spawn) + Vec3::Y * 1.6;
        let mut said = Vec::new();
        for kind in [Kind::Pistol, Kind::Rifle] {
            let (top, up, n, end) = fly(&mut g, kind, from, Vec3::Y, (DRAG_LIFE / DT) as u32 + 10);
            let e = end.expect("it ended");
            assert_eq!(
                e["k"],
                "impact",
                "{} came back down onto something",
                kind.spec().name
            );
            let at = v(&e["ends"][0]);
            let spd = e["spd"][0].as_f64().unwrap_or(0.0) as f32;
            let j = e["j"][0].as_f64().unwrap_or(0.0) as f32;
            let m = ballistics(kind).mass;
            let (t_up, t_all) = (up as f32 * DT, n as f32 * DT);
            let off = (at - from).with_y(0.0).length();
            said.push(format!(
                "{}: up {:.0} m ({:.0} ft) in {t_up:.1} s, down in {:.1} s, {t_all:.1} s in all; back at {spd:.1} m/s ({:.0} mph, {:.0} fps; it falls at {:.1}), {j:.1} J ({:.1} by m·v²/2), {off:.2} m from where it left, on {}",
                kind.spec().name,
                top.y - from.y,
                (top.y - from.y) / 0.3048,
                t_all - t_up,
                spd * 2.23694,
                spd / 0.3048,
                ballistics(kind).terminal(),
                0.5 * m * spd * spd,
                e["m"]
            ));
            assert!(t_all < DRAG_LIFE, "{} within the cap", kind.spec().name);
            assert!(
                off < 1.0,
                "{} near where it left: {off} m",
                kind.spec().name
            );
            assert!(
                (j - 0.5 * m * spd * spd).abs() <= 0.1,
                "its energy: {j} J at {spd} m/s"
            );
            if kind == Kind::Rifle {
                let (h, ft) = (top.y - from.y, 9000.0 * 0.3048);
                assert!((h / ft - 1.0).abs() < 0.15, "the rifle's height {h} m");
                assert!((t_up / 18.0 - 1.0).abs() < 0.2, "up in {t_up} s");
                assert!(
                    ((t_all - t_up) / 31.0 - 1.0).abs() < 0.2,
                    "down in {} s",
                    t_all - t_up
                );
                assert!(
                    (spd / (300.0 * 0.3048) - 1.0).abs() < 0.25,
                    "back at {spd} m/s"
                );
            }
        }
        eprintln!("UP {}", said.join("; "));
    }

    /// D-198's addition, the setting off (as it ships): no drag. A rifle round straight up keeps
    /// its speed but for gravity and ends at its reach, 500 m up, `spent` in the air; the shot's
    /// event and its end carry nothing of drag; a level pistol round at a wall arrives at its
    /// muzzle speed's momentum.
    #[test]
    fn without_drag_rounds_are_as_they_were() {
        let mut g = town(false);
        assert!(!g.dragging());
        let from = Vec3::from(g.city.spawn) + Vec3::Y * 1.6;
        let (top, _, n, end) = fly(&mut g, Kind::Rifle, from, Vec3::Y, 200);
        let e = end.expect("it ended");
        eprintln!(
            "NODRAG a rifle round straight up: {} at {:.1} m after {n} ticks",
            e["k"],
            top.y - from.y
        );
        assert_eq!(e["k"], "spent");
        assert!(((top.y - from.y) - 500.0).abs() < 15.0 && n <= 37);
        assert!(e.get("spd").is_none());
        // a level shot's round keeps its momentum as before
        let p = Vec3::new(0.0, 300.0, 0.0);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(20.0, 20.0, 0.5)).expect("a box"),
                &BodySettings::new_static().position(v3(p + Vec3::Z * 50.5)),
            )
            .expect("a wall");
        let s = g.flight.next;
        g.launch(None, p, &[Vec3::Z], Kind::Pistol, Vec::new(), None);
        assert!(
            g.flight
                .rounds
                .iter()
                .all(|r| r.shot != s || (r.drag == 0.0 && r.push == PISTOL_PUSH))
        );
        g.land_rounds(60);
        let hit = g
            .events
            .iter()
            .find(|e| e["k"] == "impact" && e["s"].as_u64() == Some(s as u64));
        assert!(hit.is_some_and(|e| e.get("spd").is_none()));
    }

    const PISTOL_PUSH: f32 = crate::guns::PISTOL.push;
}

#[cfg(test)]
mod places {
    use super::*;

    /// For D-198's films: a parked sedan near the start (its middle, its heading's forward and
    /// right), and the range's firing line, as `train/runs/bullets/scenes.sh` places them.
    #[test]
    #[ignore = "for the films; cargo test film_places -- --ignored --nocapture"]
    fn film_places() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..3 {
            g.step();
        }
        let spawn = Vec3::from(g.city.spawn);
        let mut cars: Vec<(f32, usize)> = g
            .vehs
            .iter()
            .enumerate()
            .filter(|(_, v)| v.model == "sedan")
            .filter_map(|(i, v)| {
                pose(&g.world, v.built.chassis).map(|(p, _)| (p.distance(spawn), i))
            })
            .collect();
        cars.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(d, i) in cars.iter().take(4) {
            let (p, q) = pose(&g.world, g.vehs[i].built.chassis).expect("a car");
            let (f, r) = (q * Vec3::Z, q * Vec3::X);
            eprintln!(
                "SEDAN {d:.1} m from the start: at {:.2},{:.2},{:.2} forward {:.3},{:.3},{:.3} right {:.3},{:.3},{:.3} half {:?}",
                p.x, p.y, p.z, f.x, f.y, f.z, r.x, r.y, r.z, g.vehs[i].bounds
            );
        }
        let lay = city::range_layout();
        eprintln!("LINE {:.2},{:.2} spawn {spawn:?}", lay.line.x, lay.line.z);
        // (a far wall for the drag film: from the start, level at the eye, the first static face
        // between 350 and 450 m off, every 2 degrees)
        let mut found = 0;
        'all: for (ox, oz) in
            (-6..=6).flat_map(|x| (-6..=6).map(move |z| (x as f32 * 60.0, z as f32 * 60.0)))
        {
            let base = Vec3::new(ox, 0.0, oz);
            let fl = g.floor_at(base.x, base.z, 3.0);
            if fl > 0.3 {
                continue;
            }
            for i in 0..90 {
                let a = (i as f32 * 4.0).to_radians();
                let d = Vec3::new(a.sin(), 0.0, a.cos());
                let from = base + Vec3::Y * 1.62;
                let _ = spawn;
                let cast = oxijolt::RayCast::new(v3(from), (d * 450.0).into());
                if let Some(h) = g.world.cast_ray(&cast, &QueryFilter::new()).ok().flatten() {
                    let dist = 450.0 * h.fraction;
                    let n = Vec3::from(h.normal);
                    if dist > 330.0 && n.y.abs() < 0.2 {
                        let at = from + d * dist;
                        eprintln!(
                            "FAR from {:.0},{:.0} {:.0} deg: {dist:.0} m to {:.1},{:.1},{:.1} normal {:?}",
                            base.x,
                            base.z,
                            i as f32 * 4.0,
                            at.x,
                            at.y,
                            at.z,
                            n
                        );
                        found += 1;
                        if found > 12 {
                            break 'all;
                        }
                    }
                }
            }
        }
        for p in &g.range.plates {
            let at = pose(&g.world, p.body).map(|q| q.0).unwrap_or_default();
            let lane = &g.range.lanes[p.lane];
            eprintln!(
                "PLATE {} ({} m) at {:.2},{:.2},{:.2} hangs {}",
                lane.name,
                lane.dist,
                at.x,
                at.y,
                at.z,
                p.hangs()
            );
        }
    }
}
