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
        for (i, &d) in dirs.iter().enumerate() {
            let vel = launched(d, speed, spec.zero) * speed;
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
        let mut impacts: Vec<(Surface, u16, Vec3)> = Vec::new();
        let mut spent: Vec<(u16, Vec3)> = Vec::new();
        for (r, what) in ended {
            match what {
                Landed::Thing(b, at, dir, push, surface) => {
                    hits.push((b, at, dir, push));
                    impacts.push((surface, r.i, at));
                }
                Landed::Player(j, at, dir, zone, push) => {
                    on_players.push((j, at, dir, zone));
                    push_players = push_players.min(push);
                    impacts.push((Surface::Flesh, r.i, at));
                }
                Landed::Robot(i, at, dir, head) => {
                    on_robots.push((i, at, dir, head));
                    impacts.push((Surface::Metal, r.i, at));
                }
                Landed::Tyre(slot, i, at, dir, push) => {
                    on_tyres.push((slot, i, at, dir, push));
                    impacts.push((Surface::Soft, r.i, at));
                }
                Landed::Out => spent.push((r.i, r.at)),
                Landed::On => {}
            }
        }
        // (where each ended, by what it met: the page's sounds and puffs, its tracer stopped)
        let mut by_surface: Vec<(Surface, Vec<u16>, Vec<Vec3>)> = Vec::new();
        for (s, i, at) in impacts {
            match by_surface.iter_mut().find(|q| q.0 == s) {
                Some(q) => {
                    q.1.push(i);
                    q.2.push(at);
                }
                None => by_surface.push((s, vec![i], vec![at])),
            }
        }
        for (s, ns, ats) in by_surface {
            let ends: Vec<Value> = ats.iter().map(|a| json!([a.x, a.y, a.z])).collect();
            self.event(
                "impact",
                ats[0],
                json!({"s": shot, "n": ns, "ends": ends, "m": s.word(), "by": by, "kind": spec.name}),
            );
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
        // (the robots' attack helicopter's rounds, for its measures, D-205)
        let bodies: Vec<BodyId> = hits.iter().map(|h| h.0).collect();
        self.gunship_landed(shot, on_players.len(), &bodies);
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
