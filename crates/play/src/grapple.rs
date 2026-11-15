//! The gravity wand's line (D-50; gmgof's grapple, its D-92, D-94 #67 and D-97 #90/#91): with
//! the wand out and nothing it could take under the crosshair, a press at the world within the
//! beam's reach latches a line there, from your hand. Walls and ceilings take one at once; a
//! floor only when you look within `FLOOR_LOOK` degrees of straight down (gmgof's rule: a press
//! at the ground ahead is a miss, not a line). Letting go of the button lets go of the line.
//!
//! The line is a rod, not a rope: it seeks its length from both sides. Your speed along it is
//! taken `TAKE` of the way each tick toward `SEEK` per second of the gap between how far your
//! hand is from where it holds and its length, at most `PULL_MOST` m/s in and `PUSH_MOST` out.
//! The wheel changes the length as it reels a held thing (a notch out pushes you away from
//! where it holds, a notch in pulls you toward it): latched to the floor below, out launches
//! you; to a ceiling, in lifts you; to a wall, it walks you in and out. In the air the keys add
//! `STEER` m/s² the way they push, beyond the air's own acceleration, enough to pump a swing,
//! and you fall under `GRAVITY` m/s² instead of your full weight. A line stretched more than
//! the beam's snag past its length while you fly off faster than `SNAG_AWAY` (a car hit you,
//! say) lets go; one reeled in fast, you still coming, holds.
//!
//! The line holds the static world only. A thing too heavy for the wand to lift (D-56) is held,
//! not lined (D-62, `hold_heavy`): the wand carries it up and down with its own strength, and
//! sideways you and it move each other by your masses.
//!
//! What the line is, the server's setting (D-58; `PLAY_LINE`, the hybrid unless set): the rod,
//! a rope or the hybrid. A rope pulls only when it is taut (stretched to its length), never
//! pushes, and goes slack closer than its length; it wraps round the world's corners: where
//! the static world comes between where it last bent (or where it holds) and your hand, it
//! bends at that corner (found between your hand last tick and now), and it unbends when you
//! swing back past straight and nothing is between. The rope's length runs along its bends;
//! the pull acts along its last stretch. The hybrid is the rope, but while the wheel reels it
//! out (and `PUSH_TICKS` after the last notch out) on a line with no bends, it pushes as the
//! rod does: the floor still launches you.

use crate::{BEAM_FASTEST, BEAM_GAIN, BEAM_MOST, BEAM_SNAG, DT, Game, HEIGHT, PLAYER_MASS, pose};
use glam::Vec3;
use oxijolt::{BodyId, ObjectLayer, PhysicsWorld, QueryFilter, RayCast};

/// Your fall while on a line and off the ground, m/s² (gmgof's 7 against its 22; yours is
/// 20 off a line).
pub const GRAVITY: f32 = 7.0;
/// The rod's pull: the speed along the line it seeks for each metre of the gap, per second;
/// the most it pulls you in and pushes you out, m/s; and the share of the way to that speed
/// it takes a tick (gmgof's 6, 22, 14 and 0.35, at the same 60 ticks a second).
pub const SEEK: f32 = 6.0;
pub const PULL_MOST: f32 = 22.0;
pub const PUSH_MOST: f32 = 14.0;
pub const TAKE: f32 = 0.35;
/// Steering in the air on a line, m/s² (gmgof's).
pub const STEER: f32 = 2.0;
/// The shortest line, m (gmgof's).
pub const SHORTEST: f32 = 1.1;
/// A floor takes a line only looking within this many degrees of straight down.
pub const FLOOR_LOOK: f32 = 20.0;
/// Stretched past its snag, a line lets go only while you go away from where it holds faster
/// than this, m/s.
pub const SNAG_AWAY: f32 = 1.0;
/// The most corners a rope bends round at once (more, and it passes through).
pub const MAX_BENDS: usize = 8;
/// A bend sits this far off the face it bends round, and a line on the world looks for what
/// comes between from this far off the face it holds (m).
pub const BEND_OFF: f32 = 0.05;
/// The hybrid pushes for this many ticks after the wheel's last notch out.
pub const PUSH_TICKS: u8 = 15;
/// Halvings of the hand's last tick that find where the world first came between.
const SEARCH: usize = 10;

/// What a line is (D-58).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    /// D-50's: it seeks its length from both sides.
    Rod,
    /// Pulls only taut, never pushes, bends round the world's corners.
    Rope,
    /// The rope, pushing as the rod while the wheel reels it out straight (the owner: "yes i
    /// love the idea of the rope that goes stiff when reeling it out!").
    #[default]
    Hybrid,
}

impl Kind {
    /// The server's: `PLAY_LINE` (rod, rope or hybrid), the hybrid unless set.
    pub fn from_env() -> Kind {
        match std::env::var("PLAY_LINE").as_deref() {
            Ok("rod") => Kind::Rod,
            Ok("rope") => Kind::Rope,
            _ => Kind::Hybrid,
        }
    }
}

/// A heavy thing held (D-62): up and down the wand works on it as a spring this stiff (N a
/// metre between where it holds it and where it wants it, whatever it weighs), this share of
/// critically damped; and you walk slower by up to this share as it nears the wand's whole
/// strength (`Game::heft`). None: what you hold already slows you (the spider: 1.27 m/s
/// walking back with it, 0.50 to the side), and at half it pinned you.
pub const HEFT_SPRING: f32 = 40_000.0;
/// While a heavy thing held is slow (its point under `SLOW` m/s) and you stand your ground
/// (under `PLANTED` m/s, on it), the wand's spring pulls it toward you as a rope does, braced;
/// else only up and down, and sideways you and it share (D-62).
pub const SLOW: f32 = 1.5;
pub const PLANTED: f32 = 1.0;
/// Where a line holds on a thing jumping further than this in a tick beyond what its speed
/// carries it (m): the thing was put somewhere else, and the line lets go (D-56).
pub const JUMPED: f32 = 1.0;
/// The rope on a thing the wand can lift takes this share of the way to the closing it asks
/// a tick (D-79: pulled off its middle, a point moves more than the thing's mass says).
pub const THING_TAKE: f32 = 0.2;
/// A press of the wand that misses takes a thing within this of the look (radians, D-62).
pub const NEAR_MISS: f32 = 0.035;
pub const HEFT_DAMP: f32 = 0.7;
pub const HEFT_PACE: f32 = 0.0;

/// Dragged along the ground by a thing too heavy to lift faster than you run, your feet slide
/// instead of braking as a walker's do (D-58; the owner: "i think getting pulled by a truck
/// means slight slow down, but not 96->57. maybe 5-10%"): the ground holds back this share of
/// your weight. More than a body sliding on a road would (about half), for the slow-down the
/// owner asked: the dually dragging you tops out 6% under its own top speed (D-62).
pub const SLIDE: f32 = 1.2;

/// What the ground takes off your speed this tick when a heavy thing you hold drags you over
/// it (`dragged`) at `speed` (m/s, flat) faster than `run`, at `gravity` (none otherwise: the
/// walk's own friction).
pub fn sliding(dragged: bool, speed: f32, run: f32, gravity: f32, dt: f32) -> Option<f32> {
    (dragged && speed > run).then_some(SLIDE * gravity * dt)
}

/// A line latched to the world, or to a thing too heavy to lift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Where it holds.
    pub at: Vec3,
    /// Its length, m (along its bends).
    pub len: f32,
    /// What it is (D-58).
    pub kind: Kind,
    /// The face it holds on the world faces this way (none on a thing).
    pub out: Vec3,
    /// Where it bends, from where it holds toward your hand, and for each the way it went
    /// round (to know when it lies straight again); how many.
    pub bends: [Vec3; MAX_BENDS],
    pub sides: [Vec3; MAX_BENDS],
    pub nb: usize,
    /// Its length from where it holds to its last bend, m.
    pub fixed: f32,
    /// Ticks the hybrid still pushes after the wheel's last notch out.
    pub pushing: u8,
    /// Your hand last tick.
    pub hand_was: Vec3,
    /// What it holds, when that is a thing (D-56, D-79), and how fast where it holds goes.
    pub on: Option<On>,
    pub moving: Vec3,
}

/// The thing a line holds (D-56, D-79).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct On {
    pub body: BodyId,
    /// Where it holds and the body's centre of mass, in the body's own frame.
    pub local: Vec3,
    pub com: Vec3,
    /// Its mass (the wand's lift mass), and your share of each pull: none on a thing the
    /// wand can lift (it moves, you are the anchor), its mass over both on one it cannot.
    pub mass: f32,
    pub yours: f32,
}

/// Whether a press looking along `look` at a static surface facing `normal` takes a line:
/// walls and ceilings do; a floor (facing more up than sideways) only looked at within
/// `FLOOR_LOOK` of straight down.
pub fn takes(normal: Vec3, look: Vec3) -> bool {
    normal.y <= 0.5 || -look.normalize_or_zero().y >= FLOOR_LOOK.to_radians().cos()
}

impl Line {
    /// A rod from a hand at `hand` to `at` on the world, as long as it is.
    pub fn new(hand: Vec3, at: Vec3, longest: f32) -> Self {
        Line {
            at,
            len: hand.distance(at).clamp(SHORTEST, longest),
            kind: Kind::Rod,
            out: Vec3::ZERO,
            bends: [Vec3::ZERO; MAX_BENDS],
            sides: [Vec3::ZERO; MAX_BENDS],
            nb: 0,
            fixed: 0.0,
            pushing: 0,
            hand_was: hand,
            on: None,
            moving: Vec3::ZERO,
        }
    }

    /// Where its last stretch, the one to your hand, starts: its last bend, or where it holds.
    pub fn pivot(&self) -> Vec3 {
        if self.nb > 0 {
            self.bends[self.nb - 1]
        } else {
            self.at
        }
    }

    /// What is left of its length for the last stretch, m.
    pub fn free(&self) -> f32 {
        self.len - self.fixed
    }

    /// The length from where it holds along its bends to the last, from where they are now.
    fn measure(&mut self) {
        let mut from = self.at;
        self.fixed = 0.0;
        for b in &self.bends[..self.nb] {
            self.fixed += from.distance(*b);
            from = *b;
        }
    }

    /// Reels it `by` m (out positive), between `SHORTEST` (past its bends) and `longest`; a
    /// notch out keeps the hybrid pushing `PUSH_TICKS` more.
    pub fn reel(&mut self, by: f32, longest: f32) {
        self.len = (self.len + by).clamp(SHORTEST + self.fixed, longest.max(SHORTEST + self.fixed));
        self.pushing = if by > 0.0 {
            PUSH_TICKS
        } else {
            self.pushing.saturating_sub(1)
        };
    }

    /// Whether it still holds with the hand at `hand` going at `vel`: not stretched more than
    /// `snag` past its length, or not going away from where it holds faster than `SNAG_AWAY`.
    pub fn holds(&self, hand: Vec3, vel: Vec3, snag: f32) -> bool {
        let to = self.pivot() - hand;
        to.length() <= self.free() + snag
            || (vel - self.pivot_moving()).dot(to.normalize_or_zero()) >= -SNAG_AWAY
    }

    /// How fast its last stretch's start goes (a bend is on the static world).
    fn pivot_moving(&self) -> Vec3 {
        if self.nb > 0 { Vec3::ZERO } else { self.moving }
    }

    /// Whether it pushes this tick as the rod does: the rod always; the hybrid while the wheel
    /// reels it out with no bends; the rope never.
    fn pushes(&self) -> bool {
        match self.kind {
            Kind::Rod => true,
            Kind::Hybrid => self.pushing > 0 && self.nb == 0,
            Kind::Rope => false,
        }
    }

    /// The line's change to your velocity `vel` this tick, the hand at `hand`: your speed
    /// along its last stretch, taken `TAKE` of the way toward what the gap asks. A rope (and
    /// the hybrid not pushing) only pulls, and only taut.
    pub fn rod(&self, hand: Vec3, vel: Vec3) -> Vec3 {
        self.closing(hand, vel) * self.on.map_or(1.0, |o| o.yours)
    }

    /// The change to your speed against where it holds the line asks this tick, all of it:
    /// your share is yours (`rod`), the rest the thing's (`tug`).
    fn closing(&self, hand: Vec3, vel: Vec3) -> Vec3 {
        let to = self.pivot() - hand;
        let dist = to.length();
        if dist <= 0.01 {
            return Vec3::ZERO;
        }
        let dir = to / dist;
        let gap = dist - self.free();
        let along = (vel - self.pivot_moving()).dot(dir);
        if self.pushes() {
            let want = (gap * SEEK).clamp(-PUSH_MOST, PULL_MOST);
            return dir * ((want - along) * TAKE);
        }
        if gap <= 0.0 {
            return Vec3::ZERO;
        }
        let want = (gap * SEEK).min(PULL_MOST);
        dir * ((want - along).max(0.0) * TAKE)
    }

    /// Your velocity `vel` after the line's pull for a tick of `dt`, the hand at `hand`; `wish`
    /// (horizontal, at most 1 long) is the way the keys push, felt only `airborne`.
    pub fn pull(&self, hand: Vec3, vel: Vec3, wish: Vec3, airborne: bool, dt: f32) -> Vec3 {
        let mut vel = vel + self.rod(hand, vel);
        if airborne {
            vel += wish.with_y(0.0).clamp_length_max(1.0) * STEER * dt;
        }
        vel
    }

    /// What the line does to the thing it holds this tick (you `mass` kg at `vel`, the hand at
    /// `hand`): the rest of the closing the line asks, at where it holds, as an impulse (N·s),
    /// along its first stretch; on a thing the wand can lift all of it, taken `THING_TAKE` of
    /// the way (an impulse off its middle moves that point more than its mass says). None on
    /// the world.
    pub fn tug(&self, hand: Vec3, vel: Vec3, mass: f32) -> Option<(BodyId, Vec3, Vec3)> {
        let o = self.on?;
        let c = self.closing(hand, vel);
        let back = if o.yours > 0.0 {
            // equal and opposite to what you got
            -c * o.yours * mass
        } else {
            -c * (THING_TAKE / TAKE) * o.mass
        };
        let back = if self.nb > 0 {
            (self.bends[0] - self.at).normalize_or_zero() * back.length()
        } else {
            back
        };
        Some((o.body, self.at, back))
    }

    /// Where it holds now, from the thing's pose in `world` if it holds one.
    pub fn point(&self, world: &PhysicsWorld) -> Vec3 {
        self.on
            .and_then(|o| pose(world, o.body).map(|(p, r)| p + r * o.local))
            .unwrap_or(self.at)
    }

    /// Where its first stretch starts looking for what comes between: off the face it holds.
    fn start(&self) -> Vec3 {
        self.at + self.out * BEND_OFF
    }

    /// A rope round the static world's corners in `world`, your hand now at `hand` (D-58):
    /// unbent where it would lie straight with nothing between, bent where the world comes
    /// between its last bend and your hand. The rod never bends.
    pub fn wrap(&mut self, world: &PhysicsWorld, hand: Vec3) {
        if self.kind == Kind::Rod {
            return;
        }
        let layers = [ObjectLayer::NON_MOVING];
        let filter = QueryFilter::new().object_layers(&layers);
        let between = |a: Vec3, b: Vec3| {
            let ray = RayCast::new(crate::v3(a), (b - a).into());
            world.cast_ray(&ray, &filter).ok().flatten()
        };
        // unbent: past straight at the last bend, and nothing between the one before and you
        while self.nb > 0 {
            let b = self.bends[self.nb - 1];
            let before = if self.nb > 1 {
                self.bends[self.nb - 2]
            } else {
                self.start()
            };
            let side = (b - before).cross(hand - b).dot(self.sides[self.nb - 1]);
            if side < 0.0 && between(before, hand).is_none() {
                self.nb -= 1;
            } else {
                break;
            }
        }
        // bent: where the world first came between, over your hand's last tick
        let from = if self.nb > 0 {
            self.pivot()
        } else {
            self.start()
        };
        if self.nb < MAX_BENDS
            && let Some(hit) = between(from, hand)
        {
            let was = self.hand_was;
            let mut met = (hit, hand);
            if between(from, was).is_none() {
                let (mut lo, mut hi) = (0.0f32, 1.0f32);
                for _ in 0..SEARCH {
                    let mid = (lo + hi) / 2.0;
                    let h = was.lerp(hand, mid);
                    match between(from, h) {
                        Some(m) => {
                            hi = mid;
                            met = (m, h);
                        }
                        None => lo = mid,
                    }
                }
            }
            let (m, h) = met;
            let point = from + (h - from) * m.fraction + Vec3::from(m.normal) * BEND_OFF;
            let side = (point - from).cross(hand - point).normalize_or_zero();
            if side != Vec3::ZERO {
                self.bends[self.nb] = point;
                self.sides[self.nb] = side;
                self.nb += 1;
            }
        }
        self.measure();
        self.hand_was = hand;
    }
}

impl Game {
    /// The mass the wand lifts taking `body` (D-56): a vehicle's whole (`struck_mass`: its
    /// chassis and the panels still on it), a spider's whole (every part of it still on it,
    /// its legs jointed to its body; a leg off, D-57, only what came off), anything else its
    /// own.
    pub(crate) fn lift_mass(&self, body: BodyId) -> f32 {
        let own = |b: BodyId| {
            self.world
                .body(b)
                .ok()
                .and_then(|b| b.mass())
                .unwrap_or(0.0)
        };
        for h in &self.spiders {
            let s = &h.spider;
            let parts = || {
                [s.torso, s.abdomen]
                    .into_iter()
                    .chain(s.segments.iter().copied())
            };
            if !parts().any(|b| b == body) {
                continue;
            }
            if let Some(j) = s.segments.iter().position(|&b| b == body)
                && s.is_off(body)
            {
                let leg = j / 3 * 3;
                return s.segments[leg..leg + 3]
                    .iter()
                    .filter(|&&b| s.is_off(b))
                    .map(|&b| own(b))
                    .sum();
            }
            return parts().filter(|&b| !s.is_off(b)).map(own).sum();
        }
        self.struck_mass(body)
    }

    /// The line a press latches where the wand's ray met `hit` at `at` on the static world,
    /// looking along `look` from `eye` (D-50), of the server's kind (D-58).
    pub(crate) fn line_to(
        &self,
        hit: &oxijolt::RayCastHit,
        eye: Vec3,
        at: Vec3,
        look: Vec3,
        kind: Kind,
    ) -> Option<Line> {
        let mut line = Line::new(eye, at, self.settings.get(crate::settings::K::BeamReach));
        line.kind = kind;
        line.out = Vec3::from(hit.normal);
        self.anchors(hit, at, look).then_some(line)
    }

    /// Player `k`'s hold on `held`, a thing too heavy for the wand to lift (D-62; the owner:
    /// "for cars there should be a little bit of moving each other? in relation to the
    /// weights? i want to be able to upright the cybertruck without picking it up and
    /// launching it, so maybe it just feels heavy?"), the point it caught pulled toward
    /// `target` as a light thing's is. Up and down the wand works on its own, as it does on
    /// whatever it holds: a damped spring as stiff whatever the thing weighs (`HEFT_SPRING`),
    /// at most the wand's `BEAM_FORCE`, its weight not carried first, so the heavier it is the
    /// slower it follows and the lower it hangs, and a truck never rises whole. Sideways the
    /// wand has nothing to push from but you: your
    /// speed and the point's against each other taken `TAKE` of the way toward what the gap
    /// asks, the impulse shared by your masses, on it at the point and the other way on you,
    /// so you are pulled to it, or dragged after it, far more than it is to you. Let go
    /// when the point is more than `BEAM_SNAG` m from where the wand wants it.
    pub(crate) fn hold_heavy(&mut self, k: usize, held: BodyId, target: Vec3) {
        let Some((pos, rot)) = pose(&self.world, held) else {
            self.players[k].held = None;
            return;
        };
        let Ok(b) = self.world.body(held) else {
            self.players[k].held = None;
            return;
        };
        let (vel, spin) = (
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        let mass = self.lift_mass(held);
        let com = self
            .vehs
            .iter()
            .find(|v| v.built.chassis == held)
            .map_or(Vec3::ZERO, |v| Vec3::from(v.file.chassis.centre_of_mass));
        let point = pos + rot * self.players[k].pinch;
        let point_vel = vel + spin.cross(point - (pos + rot * com));
        let gap = target - point;
        if gap.length() > BEAM_SNAG {
            self.players[k].held = None;
            return;
        }
        let want = (gap * BEAM_GAIN).clamp_length_max(BEAM_FASTEST);
        let most = self.settings.beam_force() * DT;
        // (a spring as stiff as `HEFT_SPRING` whatever it weighs, damped: the heavier, the
        // slower it follows and the lower it hangs, D-62)
        let damp = 2.0 * HEFT_DAMP * (HEFT_SPRING * mass).sqrt();
        // (the wand's own spring, braced as it is for anything it holds: up and down first, so
        // a truck on its side lifted by the top of its roof's side goes over onto its wheels;
        // then, with what strength is left, toward you or away, while the thing is slow (its
        // point under `SLOW` m/s) and you stand your ground (on it, under `PLANTED` m/s): the
        // top of one whose underside faces you, pulled toward you, comes over too, and the top
        // of one whose roof faces you, pushed away (the wheel out), D-62; the rigid beam pushes
        // as it pulls, D-79)
        let you = self.players[k].vel;
        let (you_at, on_ground) = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map_or((point, false), |c| {
                (
                    Vec3::from(c.position()),
                    c.ground_state() == oxijolt::GroundState::OnGround,
                )
            });
        let slow = point_vel.with_y(0.0).length() < SLOW
            && on_ground
            && you.with_y(0.0).length() < PLANTED;
        let to_you = (you_at - point).with_y(0.0).normalize_or_zero();
        let up = ((HEFT_SPRING * gap.y - damp * point_vel.y) * DT).clamp(-most, most);
        let left = (most * most - up * up).max(0.0).sqrt();
        let pull = if slow {
            (HEFT_SPRING * gap.dot(to_you) - damp * point_vel.dot(to_you)) * DT
        } else {
            0.0
        }
        .clamp(-left, left);
        // (the rest of sideways, and all of it once it runs off or you walk, you and it pull on
        // each other by your masses: it drags you, you drag it)
        let shared = mass * PLAYER_MASS / (mass + PLAYER_MASS);
        let rel = (want - (point_vel - you)).with_y(0.0);
        let rel = if slow {
            rel - to_you * rel.dot(to_you)
        } else {
            rel
        };
        let side = (rel * (TAKE * shared)).clamp_length_max(most);
        if let Ok(mut bm) = self.world.body_mut(held) {
            bm.activate();
            let _ = bm.add_impulse_at_point(
                (side + to_you * pull + Vec3::Y * up).into(),
                crate::v3(point),
            );
        }
        self.players[k].vel -= side / PLAYER_MASS;
    }

    /// How heavy what player `k` holds with the wand is, against its strength (D-62): 0 up to
    /// its 1,500 kg lift (light things are as they were), 1 at its whole strength (`BEAM_FORCE`
    /// holds up 2,039 kg) and more.
    pub(crate) fn heft(&self, k: usize) -> f32 {
        let p = &self.players[k];
        if p.wand != Some(crate::Tool::Beam) {
            return 0.0;
        }
        p.held.map_or(0.0, |b| {
            let weight = self.lift_mass(b) * crate::GRAVITY;
            let lift = BEAM_MOST * crate::GRAVITY;
            ((weight - lift) / (self.settings.beam_force() - lift)).clamp(0.0, 1.0)
        })
    }

    /// A test hook (D-62): `PLAY_TIPPED=cyber:90,dually:180` sets each named vehicle down
    /// new on the open ground south of the car lot, rolled that many degrees about its length
    /// (90 on its side, 180 on its roof), 10 m apart from (-15, 24) along +x, facing +z, one
    /// second in.
    pub(crate) fn tipped(&mut self) {
        if self.tick != 60 {
            return;
        }
        let Ok(v) = std::env::var("PLAY_TIPPED") else {
            return;
        };
        for (i, item) in v.split(',').enumerate() {
            let mut it = item.split(':').map(str::trim);
            let (Some(model), Some(Ok(roll))) = (it.next(), it.next().map(str::parse::<f32>))
            else {
                eprintln!("play: PLAY_TIPPED is model:degrees,..., not {item:?}");
                continue;
            };
            let (x, z) = (-15.0 + 10.0 * i as f32, 24.0);
            let floor = self.floor_at(x, z, 3.0);
            let q = glam::Quat::from_rotation_z(roll.to_radians());
            let at = Vec3::new(x, floor + 1.8, z);
            // (a beam car: its points turned about its middle)
            if let Some(c) = self.beams.iter().position(|b| b.model == model) {
                self.reset_beam(c, Vec3::new(x, floor + 0.02, z), 0.0);
                let mid = self.beams[c].body.frame().0;
                for n in self.beams[c].body.nodes.iter_mut() {
                    n.x = at + q * (n.x - mid);
                    n.v = Vec3::ZERO;
                }
                println!(
                    "play: PLAY_TIPPED: the {model} at ({x:.0}, {z:.0}) rolled {roll} degrees"
                );
                continue;
            }
            let Some(slot) = self.vehs.iter().position(|v| v.model == model) else {
                eprintln!("play: PLAY_TIPPED: no {model}");
                continue;
            };
            let (m, group) = (self.vehs[slot].model, self.vehs[slot].group);
            let Ok(mut file) = gmat::vehicle::load(&self.root.join(gmat::vehicle::model_path(m)))
            else {
                continue;
            };
            crate::tune(&mut file);
            self.despawn_vehicle(slot);
            let Ok(slot) = self.spawn_vehicle(
                m,
                file,
                group,
                Vec3::new(x, floor + 0.02, z),
                0.0,
                false,
                None,
            ) else {
                continue;
            };
            let chassis = self.vehs[slot].built.chassis;
            let Some((c, _)) = pose(&self.world, chassis) else {
                continue;
            };
            let bodies: Vec<BodyId> = std::iter::once(chassis)
                .chain(
                    self.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .collect();
            for b in bodies {
                if let Some((p, r)) = pose(&self.world, b)
                    && let Ok(mut body) = self.world.body_mut(b)
                {
                    let _ = body.set_position_and_rotation(
                        crate::v3(at + q * (p - c)),
                        (q * r).into(),
                        oxijolt::Activation::Activate,
                    );
                    let _ = body.set_linear_velocity(oxijolt::Vec3::ZERO);
                    let _ = body.set_angular_velocity(oxijolt::Vec3::ZERO);
                }
            }
            println!("play: PLAY_TIPPED: the {m} at ({x:.0}, {z:.0}) rolled {roll} degrees");
        }
    }

    /// Player `k` takes `body` by the point `caught`, `distance` m off: what it holds, how far,
    /// and where in the thing's own frame.
    pub(crate) fn hold_at(&mut self, k: usize, body: BodyId, caught: Vec3, distance: f32) {
        // (the wand's reach as the world's settings have it, D-75)
        let reach = self.settings.get(crate::settings::K::BeamReach);
        let p = &mut self.players[k];
        p.held = Some(body);
        p.hold = distance.clamp(crate::BEAM_NEAR, reach);
        p.pinch = pose(&self.world, body).map_or(Vec3::ZERO, |(at, r)| r.inverse() * (caught - at));
    }

    /// The nearest wheel of a Jolt vehicle the ray from `from` along `ray` (its length the
    /// reach) passes through (D-62: a wheel is a cast, not a body, so the world's rays miss
    /// it): the vehicle's chassis and how far along. A wheel is its tyre's cylinder.
    pub(crate) fn wheel_hit(&self, from: Vec3, ray: Vec3) -> Option<(BodyId, f32)> {
        let reach = ray.length();
        let dir = ray / reach.max(1e-6);
        let mut best: Option<(BodyId, f32)> = None;
        for v in &self.vehs {
            for i in 0..v.file.wheel_count() {
                // (a front wheel's own size, D-142)
                let (r, hw) = (v.file.wheel_size(i).0, v.file.wheel_size(i).1 / 2.0);
                let pose = match v.built.vehicle {
                    gmat::vehicle::Ride::Car(id) => self
                        .world
                        .vehicle(id)
                        .ok()
                        .and_then(|w| w.wheel_world_transform(i as u32)),
                    gmat::vehicle::Ride::Bike(id) => self
                        .world
                        .vehicle(id)
                        .ok()
                        .and_then(|w| w.wheel_world_transform(i as u32)),
                    gmat::vehicle::Ride::Tracked(id) => self
                        .world
                        .vehicle(id)
                        .ok()
                        .and_then(|w| w.wheel_world_transform(i as u32)),
                };
                let Some((at, q)) = pose else {
                    continue;
                };
                let (at, q) = (Vec3::new(at.x, at.y, at.z), glam::Quat::from(q));
                // the ray in the wheel's frame, its axle along y
                let inv = q.inverse();
                let (o, d) = (inv * (from - at), inv * dir);
                let mut near = f32::INFINITY;
                let a = d.x * d.x + d.z * d.z;
                if a > 1e-9 {
                    let b = o.x * d.x + o.z * d.z;
                    let c = o.x * o.x + o.z * o.z - r * r;
                    let disc = b * b - a * c;
                    if disc >= 0.0 {
                        for t in [(-b - disc.sqrt()) / a, (-b + disc.sqrt()) / a] {
                            if t >= 0.0 && (o.y + t * d.y).abs() <= hw {
                                near = near.min(t);
                            }
                        }
                    }
                }
                if d.y.abs() > 1e-9 {
                    for cap in [-hw, hw] {
                        let t = (cap - o.y) / d.y;
                        let (x, z) = (o.x + t * d.x, o.z + t * d.z);
                        if t >= 0.0 && x * x + z * z <= r * r {
                            near = near.min(t);
                        }
                    }
                }
                if near <= reach && best.is_none_or(|b| near < b.1) {
                    best = Some((v.built.chassis, near));
                }
            }
        }
        best
    }

    /// A press of the wand that just missed a thing (D-62: a truck's outline as drawn stands a
    /// little proud of what it is, its light bar, its mirrors): the nearest thing that moves
    /// a ray within `NEAR_MISS` of the look meets (rings at half and all of it), and that
    /// ray's way.
    pub(crate) fn near_miss(
        &self,
        eye: Vec3,
        look: Vec3,
        reach: f32,
        own: &[oxijolt::BodyId],
    ) -> Option<(oxijolt::RayCastHit, Vec3)> {
        let right = look.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(look).normalize_or_zero();
        let mut best: Option<(oxijolt::RayCastHit, Vec3)> = None;
        for ring in [0.5, 1.0] {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let dir = (look + (right * a.cos() + up * a.sin()) * (NEAR_MISS * ring))
                    .normalize_or_zero();
                let ray = RayCast::new(crate::v3(eye), (dir * reach).into());
                // (not the car you ride in, D-82)
                if let Ok(Some(h)) = self.world.cast_ray(&ray, &crate::seats::tool_filter(own))
                    && self
                        .world
                        .body(h.body)
                        .is_ok_and(|b| b.motion_type() == oxijolt::MotionType::Dynamic)
                    && best.as_ref().is_none_or(|b| h.distance < b.0.distance)
                {
                    best = Some((h, dir));
                }
            }
        }
        best
    }

    /// Whether player `k` holds a thing too heavy to lift with the wand (D-62).
    pub(crate) fn holds_heavy(&self, k: usize) -> bool {
        let p = &self.players[k];
        p.wand == Some(crate::Tool::Beam) && p.held.is_some_and(|b| self.lift_mass(b) > BEAM_MOST)
    }

    /// Player `k`'s line before it pulls: a rope bent and unbent round the world's corners
    /// (D-58).
    pub(crate) fn follow_line(&mut self, k: usize) {
        let Some(mut line) = self.players[k].line else {
            return;
        };
        // (on a thing, D-56: where it holds goes with it; gone, or put somewhere else, it
        // lets go)
        if let Some(on) = line.on {
            let Some((pos, rot)) = pose(&self.world, on.body) else {
                self.players[k].line = None;
                return;
            };
            let at = pos + rot * on.local;
            let moving = self.world.body(on.body).map_or(Vec3::ZERO, |b| {
                Vec3::from(b.linear_velocity())
                    + Vec3::from(b.angular_velocity()).cross(at - (pos + rot * on.com))
            });
            if (at - line.at - moving * DT).length() > JUMPED {
                self.players[k].line = None;
                return;
            }
            line.at = at;
            line.moving = moving;
        }
        if line.kind != Kind::Rod
            && let Some(c) = self.players[k]
                .character
                .and_then(|c| self.world.character(c).ok())
        {
            let hand = Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18);
            line.wrap(&self.world, hand);
        }
        self.players[k].line = Some(line);
    }

    /// The snapshot's section after the lines (D-58): for each line of a player on foot, its
    /// player, what it is (0 the rod, 1 a rope, 2 the hybrid), its length and its bends from
    /// where it holds; then this section's length in bytes (u16), so a page that reads only
    /// as far as the lines reads the snapshot as before.
    pub(crate) fn line_shapes(&self) -> Vec<u8> {
        let lines: Vec<(u32, Line)> = self
            .players
            .iter()
            .filter(|p| p.mode == crate::Mode::Walk)
            .filter_map(|p| p.line.map(|l| (p.id, l)))
            .take(255)
            .collect();
        let mut out = vec![lines.len() as u8];
        for (id, l) in lines {
            out.extend((id as u16).to_le_bytes());
            out.push(match l.kind {
                Kind::Rod => 0,
                Kind::Rope => 1,
                Kind::Hybrid => 2,
            });
            out.extend(l.len.to_le_bytes());
            out.push(l.nb as u8);
            for b in &l.bends[..l.nb] {
                for f in [b.x, b.y, b.z] {
                    out.extend(f.to_le_bytes());
                }
            }
        }
        let n = out.len() as u16;
        out.extend(n.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_takes_a_line_only_looking_down() {
        let up = Vec3::Y;
        let down = Vec3::NEG_Y;
        let ahead = Vec3::new(0.0, -0.5, -1.0).normalize();
        let steep = Vec3::new(0.0, -(65.0f32.to_radians().tan()), -1.0).normalize();
        let near_down = Vec3::new(0.0, -(80.0f32.to_radians().tan()), -1.0).normalize();
        assert!(takes(up, down));
        assert!(takes(up, near_down), "10 degrees off straight down");
        assert!(!takes(up, steep), "25 degrees off");
        assert!(!takes(up, ahead));
        assert!(takes(Vec3::Z, ahead), "a wall, whatever the look");
        assert!(takes(Vec3::NEG_Y, Vec3::Y), "a ceiling");
    }

    #[test]
    fn the_rod_seeks_its_length_from_both_sides() {
        let line = Line {
            len: 3.0,
            ..Line::new(Vec3::ZERO, Vec3::new(0.0, 5.0, 0.0), 30.0)
        };
        // 4 m under it: pulled up; 2 m under it: pushed down; 3 m: left alone
        let from_rest = |y: f32| line.pull(Vec3::Y * y, Vec3::ZERO, Vec3::ZERO, true, 1.0 / 60.0);
        let (up, down, still) = (from_rest(1.0), from_rest(3.0), from_rest(2.0));
        assert!((up.y - SEEK * TAKE).abs() < 1e-5, "{up}");
        assert!((down.y + SEEK * TAKE).abs() < 1e-5, "{down}");
        assert!(still.length() < 1e-6, "{still}");
        // across the line the rod does nothing: a swing keeps its speed
        let across = line.pull(Vec3::Y * 2.0, Vec3::X * 5.0, Vec3::ZERO, true, 0.1);
        assert!((across - Vec3::X * 5.0).length() < 1e-5, "{across}");
        // stretched past the snag it lets go only flying off
        let far = Vec3::new(0.0, -6.0, 0.0);
        assert!(line.holds(far, Vec3::ZERO, 6.0), "11 m off, still: holds");
        assert!(
            line.holds(far, Vec3::Y * 5.0, 6.0),
            "11 m off, coming: holds"
        );
        assert!(
            !line.holds(far, Vec3::NEG_Y * 5.0, 6.0),
            "11 m off, going: lets go"
        );
        assert!(
            line.holds(Vec3::ZERO, Vec3::NEG_Y * 5.0, 6.0),
            "5 m off, going: holds"
        );
        // reeled, it stays between the shortest and the longest
        let mut l = line;
        l.reel(-10.0, 30.0);
        assert_eq!(l.len, SHORTEST);
        l.reel(100.0, 30.0);
        assert_eq!(l.len, 30.0);
    }
}

/// The line in the game: latched by the wand's press, reeled by the wheel, let go with the
/// button (D-50).
#[cfg(test)]
mod in_game {
    use super::{GRAVITY, Kind, Line};
    use crate::{BEAM_REACH, Game, HEIGHT, PLAYER_GRAVITY, pose, v3};
    use glam::Vec3;
    use lab::motion::repo_root;
    use lab::world::DT;
    use oxijolt::{BodySettings, Shape};
    use std::sync::mpsc;

    /// One player with the gravity wand out, standing south of the car lot (open sky over it,
    /// nothing within 60 m south or east at eye height), static boxes added there (each its
    /// least and most corners from the player's feet); and the floor under the feet.
    fn wand_world(boxes: &[(Vec3, Vec3)]) -> (Game, Vec3) {
        wand_world_as(boxes, Kind::Rod)
    }

    /// The same, the server's line `kind` (D-58).
    fn wand_world_as(boxes: &[(Vec3, Vec3)], kind: Kind) -> (Game, Vec3) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.line_kind = kind;
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Beam);
        let spot = Vec3::new(-15.0, 0.0, 10.0);
        let floor = spot.with_y(g.floor_at(spot.x, spot.z, 2.0));
        for (a, b) in boxes {
            let (a, b) = (floor + *a, floor + *b);
            g.world
                .create_body(
                    &Shape::new_box(((b - a) / 2.0).into()).expect("a box"),
                    &BodySettings::new_static()
                        .position(v3((a + b) / 2.0))
                        .friction(0.8),
                )
                .expect("a static box");
        }
        stand_at(&mut g, floor);
        (g, floor)
    }

    /// The button let go and the player set down at `feet`, standing still a half second.
    fn stand_at(g: &mut Game, feet: Vec3) {
        g.players[0].input.grab = false;
        let cid = g.players[0].character.expect("a character");
        g.world
            .character_mut(cid)
            .expect("its character")
            .set_position(v3(feet + Vec3::Y * 0.05))
            .expect("set down");
        g.players[0].vel = Vec3::ZERO;
        for _ in 0..30 {
            g.step();
        }
    }

    fn feet(g: &Game) -> Vec3 {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands")
    }

    fn aim(g: &mut Game, at: Vec3) {
        let d = at - (feet(g) + Vec3::Y * (HEIGHT - 0.18));
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// The wand's left button held or let go (D-95: held past a tap, it grabs; at the world,
    /// the line of `g.line_kind`); held, the tap's ticks waited out.
    fn button(g: &mut Game, on: bool) {
        hold(g, on);
        g.step();
        if on {
            for _ in 0..crate::wand::TAP as usize {
                g.step();
            }
        }
    }

    /// The same, set without stepping.
    fn hold(g: &mut Game, on: bool) {
        g.players[0].input.grab = on;
    }

    /// The button let go a tick, then pressed looking at `yaw`, `pitch`: the line it latched.
    fn press(g: &mut Game, yaw: f32, pitch: f32) -> Option<Line> {
        button(g, false);
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = pitch;
        button(g, true);
        g.players[0].line
    }

    /// Where a snapshot's lines section ends: before the shapes section (D-58), whose length
    /// is the snapshot's last two bytes, and those two.
    fn lines_end(snap: &[u8]) -> usize {
        // (back past the robots, D-154, the rifles' lasers, D-91's addition, the engines left on,
        // D-96, the wands, D-95, the blades, D-78, then the shapes: each section's length last)
        let back = |n: usize| n - 2 - u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize;
        back(back(back(back(back(crate::robot::before_robots(snap))))))
    }

    /// A snapshot's one line (its lines section: a count, then the player and where it holds,
    /// 14 bytes each), if it has one.
    fn line_sent(snap: &[u8]) -> Option<(u16, Vec3)> {
        let at = lines_end(snap).checked_sub(14)?;
        (snap[at - 1] == 1).then(|| {
            let f = |o: usize| f32::from_le_bytes(snap[o..o + 4].try_into().unwrap());
            (
                u16::from_le_bytes([snap[at], snap[at + 1]]),
                Vec3::new(f(at + 2), f(at + 6), f(at + 10)),
            )
        })
    }

    /// A snapshot's shapes section (D-58): each line's player, kind, length and bends.
    fn shapes_sent(snap: &[u8]) -> Vec<(u16, u8, f32, Vec<Vec3>)> {
        let mut o = lines_end(snap);
        let f = |o: usize| f32::from_le_bytes(snap[o..o + 4].try_into().unwrap());
        let n = snap[o];
        o += 1;
        (0..n)
            .map(|_| {
                let (id, kind, len, nb) = (
                    u16::from_le_bytes([snap[o], snap[o + 1]]),
                    snap[o + 2],
                    f(o + 3),
                    snap[o + 7] as usize,
                );
                o += 8;
                let bends = (0..nb)
                    .map(|b| Vec3::new(f(o + 12 * b), f(o + 12 * b + 4), f(o + 12 * b + 8)))
                    .collect();
                o += 12 * nb;
                (id, kind, len, bends)
            })
            .collect()
    }

    /// What a line to the floor below did, reeled out 10 notches (one every 4 ticks), 6 s:
    /// its length at the press and after, the feet's height at 1 s, their highest and when
    /// (s), and how long they were over 1 m up (s).
    struct Launch {
        len0: f32,
        len: f32,
        at_1s: f32,
        top: f32,
        top_t: f32,
        up_for: f32,
    }

    fn floor_launch(kind: Kind) -> Launch {
        let (mut g, floor) = wand_world_as(&[], kind);
        let yaw = g.players[0].input.yaw;
        let len0 = press(&mut g, yaw, -1.5)
            .expect("a line to the floor below")
            .len;
        // the wheel out, a notch every 4 ticks for 10 notches
        let (mut top, mut top_t, mut up_for, mut at_1s) = (0.0f32, 0, 0, 0.0);
        for t in 0..360 {
            if t < 40 && t % 4 == 0 {
                g.players[0].input.reel = 1.0;
            }
            g.step();
            let h = feet(&g).y - floor.y;
            if h > top {
                (top, top_t) = (h, t + 1);
            }
            if h > 1.0 {
                up_for += 1;
            }
            if t == 59 {
                at_1s = h;
            }
        }
        Launch {
            len0,
            len: g.players[0].line.map_or(f32::NAN, |l| l.len),
            at_1s,
            top,
            top_t: top_t as f32 * DT,
            up_for: up_for as f32 * DT,
        }
    }

    #[test]
    fn a_line_to_the_floor_reeled_out_launches_you() {
        let l = floor_launch(Kind::Rod);
        eprintln!(
            "LINE floor: {:.2} m, 10 notches out over 0.67 s to {:.2} m: the feet {:.2} m up at 1 s, at most {:.2} m at {:.2} s; over 1 m up {:.2} s of 6",
            l.len0, l.len, l.at_1s, l.top, l.top_t, l.up_for
        );
        assert!(l.top > 4.0, "the floor line lifted you {:.2} m", l.top);
    }

    /// Under a ceiling 7 m up, a line latched straight up and reeled in 6 notches (one every 4
    /// ticks), then held 4 s: (the line's length at the press, how far the feet went up and
    /// down in the last second, when they first passed 3 m up, their height at the end); the
    /// game, and the floor.
    fn ceiling_hang(kind: Kind) -> ((f32, f32, f32, f32), Game, Vec3) {
        let ceiling = 7.0;
        let (mut g, floor) = wand_world_as(
            &[(
                Vec3::new(-6.0, ceiling, -6.0),
                Vec3::new(6.0, ceiling + 0.3, 6.0),
            )],
            kind,
        );
        let yaw = g.players[0].input.yaw;
        let len0 = press(&mut g, yaw, 1.5).expect("a line to the ceiling").len;
        let (mut first, mut lo, mut hi) = (None, f32::MAX, f32::MIN);
        for t in 0..240 {
            if t < 24 && t % 4 == 0 {
                g.players[0].input.reel = -1.0;
            }
            g.step();
            let h = feet(&g).y - floor.y;
            if first.is_none() && h > 3.0 {
                first = Some((t + 1) as f32 * DT);
            }
            if t >= 180 {
                (lo, hi) = (lo.min(h), hi.max(h));
            }
        }
        let hang = feet(&g).y - floor.y;
        let first = first.unwrap_or(f32::NAN);
        ((len0, hi - lo, first, hang), g, floor)
    }

    #[test]
    fn a_line_to_a_ceiling_reeled_in_lifts_you() {
        let ((len0, _, first, hang), g, _) = ceiling_hang(Kind::Rod);
        let len = g.players[0].line.map_or(f32::NAN, |l| l.len);
        eprintln!(
            "LINE ceiling 7 m up: {len0:.2} m, 6 notches in over 0.4 s to {len:.2} m: the feet 3 m up at {first:.2} s, hanging {hang:.2} m up after 4 s"
        );
        assert!(hang > 3.0, "hanging {hang:.2} m up");
    }

    #[test]
    fn letting_go_mid_air_drops_the_line_at_once() {
        let ((_, _, _, h0), mut g, floor) = ceiling_hang(Kind::Rod);
        let id = g.players[0].id as u16;
        let line = g.players[0].line.expect("the line");
        assert_eq!(
            line_sent(&g.snapshot(true)),
            Some((id, line.at)),
            "not sent"
        );
        hold(&mut g, false);
        g.step();
        assert!(g.players[0].line.is_none(), "the line held a tick after");
        let snap = g.snapshot(true);
        assert_eq!(snap[lines_end(&snap) - 1], 0, "still sent");
        let mut t = 1;
        while feet(&g).y - floor.y > 0.02 && t < 300 {
            g.step();
            t += 1;
        }
        eprintln!(
            "LINE let go {h0:.2} m up: gone the same tick, the feet on the floor {:.2} s later (from rest at {PLAYER_GRAVITY} m/s², {:.2} s; at the line's {GRAVITY}, {:.2} s)",
            t as f32 * DT,
            (2.0 * h0 / PLAYER_GRAVITY).sqrt(),
            (2.0 * h0 / GRAVITY).sqrt(),
        );
        assert!(feet(&g).y - floor.y <= 0.02, "still up");
        // and a tool switched lets go too
        let yaw = g.players[0].input.yaw;
        assert!(press(&mut g, yaw, 1.5).is_some(), "no line again");
        g.players[0].input.slot = 1;
        g.step();
        assert!(g.players[0].line.is_none(), "the hands out, the line held");
    }

    /// What a swing on a wall did.
    struct Swing {
        /// The farthest you swung either side of where the line holds, along the wall, in the
        /// last 5 s (m); the time between turning back, s (none if it never turned twice).
        far: f32,
        half: Option<f32>,
        /// Fastest (m/s), and the lowest the feet came (m).
        fastest: f32,
        lowest: f32,
        /// When the hand first rose over where the line holds (s).
        over: Option<f32>,
        len: f32,
    }

    /// A wall 15 m high, its face 2.3 m south of you and 50 m along; a line latched on it 12 m
    /// up and 8 m to your right (west, facing it), reeled in 6 notches and left 10 s, the keys
    /// pushing the way you swing when `pump`.
    fn wall_swing(pump: bool, kind: Kind) -> Swing {
        let (mut g, floor) = wand_world_as(
            &[(Vec3::new(-25.0, 0.0, 2.3), Vec3::new(25.0, 15.0, 2.6))],
            kind,
        );
        let anchor = floor + Vec3::new(-8.0, 12.0, 2.3);
        button(&mut g, false);
        aim(&mut g, anchor);
        button(&mut g, true);
        let line = g.players[0].line.expect("a line to the wall");
        assert!(line.at.distance(anchor) < 0.05, "held at {}", line.at);
        // facing the wall: D pushes west (-x)
        g.players[0].input.yaw = std::f32::consts::PI;
        g.players[0].input.pitch = 0.0;
        let (mut far, mut fastest, mut lowest) = (0.0f32, 0.0f32, f32::INFINITY);
        let (mut over, mut turns, mut was) = (None, Vec::new(), 0.0f32);
        for t in 0..600 {
            if t < 24 && t % 4 == 0 {
                g.players[0].input.reel = -1.0;
            }
            let v = g.players[0].vel;
            g.players[0].input.s = if pump && t > 24 {
                -v.x.signum() * (v.x.abs() > 0.3) as i32 as f32
            } else {
                0.0
            };
            g.step();
            let f = feet(&g);
            if t >= 300 {
                far = far.max((f.x - anchor.x).abs());
            }
            if t > 60 {
                let v = g.players[0].vel;
                fastest = fastest.max(v.length());
                lowest = lowest.min(f.y - floor.y);
                if v.x * was < 0.0 {
                    turns.push(t as f32 * DT);
                }
                was = v.x;
            }
            if over.is_none() && f.y + HEIGHT - 0.18 > anchor.y {
                over = Some((t + 1) as f32 * DT);
            }
        }
        let half = (turns.len() >= 2)
            .then(|| (turns[turns.len() - 1] - turns[0]) / (turns.len() - 1) as f32);
        Swing {
            far,
            half,
            fastest,
            lowest,
            over,
            len: g.players[0].line.map_or(f32::NAN, |l| l.len),
        }
    }

    #[test]
    fn a_line_on_a_wall_swings_you_and_the_keys_pump_it() {
        let (free, pumped) = (wall_swing(false, Kind::Rod), wall_swing(true, Kind::Rod));
        eprintln!(
            "LINE wall 12 m up, 8 m along, reeled to {:.2} m: left alone it swung {:.2} m either side, turning back every {:.2?} s (fastest {:.2} m/s, the feet at least {:.2} m up, over the line's point at {:?} s); pumped with A and D: over the line's point at {:.2?} s (fastest {:.2} m/s, the feet at least {:.2} m up)",
            free.len,
            free.far,
            free.half,
            free.fastest,
            free.lowest,
            free.over,
            pumped.over,
            pumped.fastest,
            pumped.lowest
        );
        assert!(free.far > 2.0 && free.over.is_none(), "no swing");
        assert!(
            pumped.over.is_some(),
            "pumping did not swing it over the top"
        );
    }

    #[test]
    fn a_line_takes_only_the_world_in_reach() {
        // a wall 35 m south, past the beam's reach
        let (mut g, floor) =
            wand_world(&[(Vec3::new(-10.0, 0.0, 35.0), Vec3::new(10.0, 10.0, 35.3))]);
        assert!(BEAM_REACH < 35.0);
        let south = std::f32::consts::PI;
        let far = press(&mut g, south, (5.0 - 1.62f32).atan2(35.0));
        let ahead = press(&mut g, south, -0.5);
        let sky = press(&mut g, south, 1.2);
        let steep = press(&mut g, south, -1.1);
        let down = press(&mut g, south, -1.5);
        // 15 m nearer the wall
        stand_at(&mut g, floor + Vec3::Z * 15.0);
        let near = press(&mut g, south, (5.0 - 1.62f32).atan2(20.0));
        // 15 notches in at once (9 m), as a fast wheel might send: it holds and pulls you in
        let z0 = feet(&g).z;
        g.players[0].input.reel = -15.0;
        let mut held_on = true;
        for _ in 0..60 {
            g.step();
            held_on &= g.players[0].line.is_some();
        }
        let pulled = feet(&g).z - z0;
        eprintln!(
            "LINE reach: 15 notches in at once from {:.2} m: held on {held_on}, pulled {pulled:.2} m toward the wall in 1 s",
            near.map_or(f32::NAN, |l| l.len)
        );
        eprintln!(
            "LINE reach: the wall 35 m off {:?}, the floor ahead looking 29 degrees down {:?}, the sky {:?}, the floor looking 27 degrees off straight down {:?}, 4 degrees off {:?}, the wall 20 m off {:?}",
            far.map(|l| l.len),
            ahead.map(|l| l.len),
            sky.map(|l| l.len),
            steep.map(|l| l.len),
            down.map(|l| l.len),
            near.map(|l| l.len)
        );
        assert!(far.is_none() && ahead.is_none() && sky.is_none() && steep.is_none());
        assert!(down.is_some() && near.is_some());
        assert!(
            held_on && pulled > 5.0,
            "a fast reel let go or did not pull"
        );
    }

    #[test]
    fn a_thing_under_the_crosshair_is_taken_and_a_full_hand_takes_no_line() {
        // a wall 6 m south, a crate on the floor 3 m south
        let (mut g, floor) = wand_world(&[(Vec3::new(-5.0, 0.0, 6.0), Vec3::new(5.0, 6.0, 6.3))]);
        let i = g
            .objs
            .iter()
            .position(|o| o.alive && o.mat == "wood")
            .expect("a crate");
        let body = g.objs[i].body.expect("its body");
        if let Ok(mut b) = g.world.body_mut(body) {
            let _ = b.set_position(
                v3(floor + Vec3::new(0.0, 0.5, 3.0)),
                oxijolt::Activation::Activate,
            );
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
        }
        for _ in 0..30 {
            g.step();
        }
        let at = pose(&g.world, body).expect("the crate").0;
        // the grab on the crate (D-95)
        g.players[0].input.grab = false;
        g.step();
        aim(&mut g, at);
        g.players[0].input.grab = true;
        for _ in 0..30 {
            g.step();
        }
        let (held, line) = (g.players[0].held == Some(body), g.players[0].line);
        // holding it, the wall under the crosshair, the button still held: no line
        g.players[0].input.pitch = 0.3;
        let mut lined = false;
        for _ in 0..30 {
            g.step();
            lined |= g.players[0].line.is_some();
        }
        let still = g.players[0].held == Some(body);
        // let go, the crate falls, and the left held at the wall over it: the rope
        g.players[0].input.grab = false;
        for _ in 0..60 {
            g.step();
        }
        g.line_kind = Kind::Rope;
        let yaw = g.players[0].input.yaw;
        let after = press(&mut g, yaw, 0.3);
        eprintln!(
            "LINE a crate before a wall: the grab took it {held}, a line {}; held and turned to the wall 0.5 s: a line {lined}, still held {still}; let go and the left held at the wall: a rope {:?}",
            line.is_some(),
            after.map(|l| l.len)
        );
        assert!(held && line.is_none());
        assert!(!lined && still);
        assert!(after.is_some());
    }

    /// A thing too heavy for the wand to lift (D-56): held as far as the wand's strength goes,
    /// you and it moving each other sideways by your masses (D-62).
    mod heavy {
        use super::{aim, feet, wand_world};
        use crate::{BEAM_MOST, Game, Mode, pose, tune, v3};
        use glam::{Quat, Vec3};
        use gmat::vehicle;
        use lab::motion::repo_root;
        use lab::world::DT;
        use oxijolt::{BodyId, BodySettings, GroundState, Shape};
        use std::sync::mpsc;

        /// `model` taken from the lot and set down new at `at` (on the ground), facing
        /// `heading` degrees (0 along +z, 90 along +x): its slot.
        fn place(g: &mut Game, model: &str, at: Vec3, heading: f32) -> usize {
            let slot = g
                .vehs
                .iter()
                .position(|v| v.model == model)
                .expect("one in the lot");
            let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(m))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(m, file, group, at, heading, false, None)
                .unwrap()
        }

        /// Where vehicle `slot`'s centre of mass is.
        fn middle(g: &Game, slot: usize) -> Vec3 {
            let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("it stands");
            // (its centre of mass, kept within its chassis's box: the dually's is below its
            // frame since D-60, the axles' and wheels' mass in it)
            let c = &g.vehs[slot].file.chassis;
            let half = c.size[1] / 2.0 - 0.05;
            let mut at = Vec3::from(c.centre_of_mass);
            at.y = at.y.clamp(-half, half);
            p + r * at
        }

        /// A press at `at` (let go a tick first): the line it latched, what the wand holds, and
        /// whether that is too heavy to lift.
        fn press_at(g: &mut Game, at: Vec3) -> (Option<super::Line>, Option<BodyId>, bool) {
            g.players[0].input.grab = false;
            g.step();
            aim(g, at);
            g.players[0].input.grab = true;
            for _ in 0..((crate::wand::TAP as f32 * DT / DT).round() as usize + 2) {
                g.step();
            }
            let p = &g.players[0];
            (p.line, p.held, g.holds_heavy(0))
        }

        fn let_go(g: &mut Game) {
            g.players[0].input.grab = false;
            for _ in 0..5 {
                g.step();
            }
        }

        /// The mass the wand would lift taking each vehicle of the lot (its chassis and the
        /// panels on it), each beam car, and a spider whole; and what a press at each does.
        #[test]
        fn a_thing_too_heavy_to_lift_is_held_as_far_as_the_wand_can() {
            let (mut g, floor) = wand_world(&[]);
            let mut masses: Vec<(&str, f32)> = Vec::new();
            for v in &g.vehs {
                if !masses.iter().any(|m| m.0 == v.model) {
                    masses.push((v.model, g.lift_mass(v.built.chassis)));
                }
            }
            for b in &g.beams {
                if !masses.iter().any(|m| m.0 == b.model) {
                    masses.push((b.model, b.body.mass()));
                }
            }
            eprintln!(
                "HEAVY: what the wand would lift (kg): {}",
                masses
                    .iter()
                    .map(|(m, kg)| format!("{m} {kg:.0}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let beam_cars_light = g.beams.iter().all(|b| b.body.mass() <= BEAM_MOST);
            // side on, 9 to 12 m south: a press at each one's middle
            let mut caught = Vec::new();
            for (model, x, z) in [
                ("sedan", -8.0, 9.0),
                ("dually", 0.0, 12.0),
                ("cyber", 9.0, 9.0),
            ] {
                let at = floor + Vec3::new(x, 0.02, z);
                let slot = place(&mut g, model, at, 90.0);
                for _ in 0..60 {
                    g.step();
                }
                let chassis = g.vehs[slot].built.chassis;
                let m = middle(&g, slot);
                let (line, held, heavy) = press_at(&mut g, m);
                caught.push((model, line.is_none() && held == Some(chassis), heavy));
                let_go(&mut g);
            }
            eprintln!("HEAVY a press at each (held, too heavy): {caught:?}");
            assert!(beam_cars_light, "a beam car over the wand's lift");
            assert_eq!(
                caught,
                vec![
                    ("sedan", true, false),
                    ("dually", true, true),
                    ("cyber", true, true)
                ]
            );
        }

        /// A long floor of its own 300 m up (40 m across, 2 km along z), `model` on it at its
        /// south end facing north, player 1 at its wheel and player 0 on foot with the wand out
        /// `behind` m behind its tail: (the game, its slot, where its tail is).
        fn truck_world(model: &str, behind: f32) -> (Game, usize, Vec3) {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            for _ in 0..2 {
                let (tx, _rx) = mpsc::channel();
                std::mem::forget(_rx);
                g.join(tx);
            }
            g.give_wand(0, crate::Tool::Beam);
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(20.0, 0.5, 1000.0)).expect("a box"),
                    &BodySettings::new_static()
                        .position(oxijolt::RVec3::new(0.0, 299.5, 0.0))
                        .friction(0.9),
                )
                .expect("a floor");
            let slot = place(&mut g, model, Vec3::new(0.0, 300.02, -950.0), 0.0);
            g.enter_running(1, slot).expect("a driver");
            for _ in 0..60 {
                g.step();
            }
            // its tail: what a ray from behind meets, 0.3 m over its centre of mass
            let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("it stands");
            let from = middle(&g, slot) - r * Vec3::Z * 12.0 + Vec3::Y * 0.3;
            let ray = oxijolt::RayCast::new(v3(from), (r * Vec3::Z * 12.0).into());
            let hit = g
                .world
                .cast_ray(&ray, &oxijolt::QueryFilter::new())
                .ok()
                .flatten()
                .expect("its tail");
            let tail = from + r * Vec3::Z * 12.0 * hit.fraction;
            let stand = (tail - r * Vec3::Z * behind).with_y(300.0);
            let cid = g.players[0].character.expect("on foot");
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(stand + Vec3::Y * 0.05))
                .unwrap();
            g.players[0].vel = Vec3::ZERO;
            for _ in 0..30 {
                g.step();
            }
            (g, slot, tail)
        }

        /// The truck's driver for a tick: along x = 0 to the north, the gas held to `kmh`
        /// (eased near the red line, S when 8 over), up a gear near the red line.
        fn drive(g: &mut Game, slot: usize, kmh: f32) -> f32 {
            let built = &g.vehs[slot].built;
            let (p, r) = pose(&g.world, built.chassis).expect("the truck");
            let speed = built.get(&g.world, "forward");
            let rpm = built.get(&g.world, "rpm");
            let file = &g.vehs[slot].file;
            let (redline, electric, top) = (
                file.engine.rpm[1],
                file.engine.electric,
                file.gearbox.ratios.len() as i32,
            );
            if !electric && rpm > redline * 0.85 && g.vehs[slot].gear < top {
                let gear = g.vehs[slot].gear + 1;
                g.set_gear(slot, gear);
            }
            let ahead = Vec3::new(0.0, p.y, p.z + 15.0 + speed.abs());
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let want = (ahead - p).with_y(0.0).normalize_or_zero();
            let err = f.cross(want).y.atan2(f.dot(want));
            let kmh_now = speed * 3.6;
            let mut gas = (0.4 + 0.12 * (kmh - kmh_now)).clamp(0.0, 1.0);
            if !electric && rpm > redline * 0.9 && g.vehs[slot].gear == top {
                gas = gas.min(0.45);
            }
            let input = &mut g.players[1].input;
            input.s = (-err / 0.35).clamp(-1.0, 1.0);
            input.f = if kmh_now > kmh + 8.0 { -0.6 } else { gas };
            kmh_now
        }

        /// How fast you go: your character's own speed (the walk's `vel` also carries what a
        /// hold gives you for the coming tick).
        fn your_speed(g: &Game) -> Vec3 {
            g.players[0]
                .character
                .and_then(|c| g.world.character(c).ok())
                .map_or(Vec3::ZERO, |c| Vec3::from(c.linear_velocity()))
        }

        /// How you started as the truck set off.
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Start {
            /// Still, no keys.
            Standing,
            /// Running after it, W and Shift held.
            Running,
            /// Let go 3 m up behind it, the press made in the air.
            Air,
        }

        /// What a drive-off did.
        struct Off {
            /// Seconds to `kmh` from setting off (none if never).
            to_speed: Option<f32>,
            /// Whether the wand held to the end; if not, when it let go (s) and the truck's
            /// speed then (km/h).
            let_go: Option<(f32, f32)>,
            /// Your speed and the truck's at the end (km/h), the farthest the point it held
            /// was from where the wand wanted it (m), the share of the time on the ground once
            /// it was moving, your feet's highest over the floor (m), whether you were still on
            /// foot, and the truck's fastest (km/h).
            you: f32,
            truck: f32,
            gap: f32,
            ground: f32,
            top: f32,
            on_foot: bool,
            fastest: f32,
            /// Over the last 4 s: how far your speed along its way went either side of its
            /// (the most ahead and the most behind, km/h), and how far you went from side to
            /// side behind it (m).
            swing_along: (f32, f32),
            swing_side: f32,
        }

        /// `model` floored from rest to `kmh` and held there 4 s (at most 40 s in all), you
        /// holding its tail with the wand from `start` (none: the truck alone).
        fn drive_off(model: &str, kmh: f32, start: Option<Start>) -> Off {
            let (mut g, slot, tail) = truck_world(model, 6.0);
            if start == Some(Start::Air) {
                let cid = g.players[0].character.expect("on foot");
                let f = feet(&g);
                g.world
                    .character_mut(cid)
                    .unwrap()
                    .set_position(v3(f + Vec3::Y * 3.0))
                    .unwrap();
            }
            if start.is_some() {
                let (_, held, heavy) = press_at(&mut g, tail);
                assert!(held.is_some() && heavy, "the {model} not held");
            }
            if !g.vehs[slot].file.engine.electric || g.vehs[slot].gear == 0 {
                g.set_gear(slot, 1);
            }
            let (mut to_speed, mut held_for, mut let_go) = (None, 0usize, None);
            let (mut gap, mut moving, mut grounded, mut top) = (0.0f32, 0usize, 0usize, 0.0f32);
            let (mut truck, mut fastest) = (0.0, 0.0f32);
            let mut last: std::collections::VecDeque<(f32, f32)> = Default::default();
            let chassis = g.vehs[slot].built.chassis;
            for t in 0..(40.0 / DT) as usize {
                truck = drive(&mut g, slot, kmh);
                fastest = fastest.max(truck);
                if let Some(s) = start {
                    let p = &mut g.players[0].input;
                    p.f = if s == Start::Running { 1.0 } else { 0.0 };
                    p.run = s == Start::Running;
                    if s == Start::Running {
                        // (after it, north)
                        g.players[0].input.yaw = std::f32::consts::PI;
                    }
                }
                g.step();
                let secs = (t + 1) as f32 * DT;
                if to_speed.is_none() && truck >= kmh - 1.0 {
                    to_speed = Some(secs);
                }
                if to_speed.is_some() {
                    held_for += 1;
                    if held_for as f32 * DT >= 4.0 {
                        break;
                    }
                }
                if start.is_none() {
                    continue;
                }
                let f = feet(&g);
                top = top.max(f.y - 300.0);
                if let (Some((tp, tr)), Ok(tb)) = (pose(&g.world, chassis), g.world.body(chassis)) {
                    let way = (tr * Vec3::Z).with_y(0.0).normalize_or_zero();
                    let across = Vec3::new(way.z, 0.0, -way.x);
                    let rel = (your_speed(&g) - Vec3::from(tb.linear_velocity())).dot(way);
                    last.push_back((rel * 3.6, (f - tp).dot(across)));
                    if last.len() > 240 {
                        last.pop_front();
                    }
                }
                match g.players[0].held {
                    Some(b) => {
                        let p = &g.players[0];
                        let eye = f + Vec3::Y * (crate::HEIGHT - 0.18);
                        let (yaw, pitch) = (p.input.yaw, p.input.pitch);
                        let look = Vec3::new(
                            -yaw.sin() * pitch.cos(),
                            pitch.sin(),
                            -yaw.cos() * pitch.cos(),
                        );
                        if let Some((bp, br)) = pose(&g.world, b) {
                            gap = gap.max((bp + br * p.pinch).distance(eye + look * p.hold));
                        }
                    }
                    None if let_go.is_none() => let_go = Some((secs, truck)),
                    None => {}
                }
                if truck > 10.0 {
                    moving += 1;
                    let on = g.players[0]
                        .character
                        .and_then(|c| g.world.character(c).ok())
                        .is_some_and(|c| c.ground_state() == GroundState::OnGround);
                    grounded += on as usize;
                }
            }
            let you = match g.players[0].mode {
                Mode::Walk => your_speed(&g).with_y(0.0).length() * 3.6,
                _ => f32::NAN,
            };
            Off {
                to_speed,
                let_go,
                you,
                truck,
                gap,
                ground: grounded as f32 / moving.max(1) as f32,
                top,
                on_foot: matches!(g.players[0].mode, Mode::Walk),
                fastest,
                swing_along: last.iter().fold((f32::MIN, f32::MAX), |(hi, lo), e| {
                    (hi.max(e.0), lo.min(e.0))
                }),
                swing_side: last.iter().map(|e| e.1).fold(f32::MIN, f32::max)
                    - last.iter().map(|e| e.1).fold(f32::MAX, f32::min),
            }
        }

        fn said_off(model: &str, kmh: f32, start: Option<Start>, r: &Off) -> String {
            format!(
                "HEAVY drive-off {model} to {kmh} km/h, you {start:?}: there in {} (at most {:.1} km/h); the wand {}; at the end you {:.1} km/h, it {:.1}; its point at most {:.2} m from where the wand wanted it; on the ground {:.0}% of the time it moved; your feet at most {:.2} m up; on foot {}{}",
                r.to_speed
                    .map_or("never (40 s)".into(), |t| format!("{t:.1} s")),
                r.fastest,
                r.let_go.map_or("held".into(), |(t, v)| format!(
                    "let go at {t:.2} s, it at {v:.1} km/h"
                )),
                r.you,
                r.truck,
                r.gap,
                r.ground * 100.0,
                r.top,
                r.on_foot,
                if r.swing_side.is_finite() {
                    format!(
                        "; the last 4 s your speed along its way from {:.1} to {:.1} km/h against its, {:.2} m side to side",
                        r.swing_along.1, r.swing_along.0, r.swing_side
                    )
                } else {
                    String::new()
                }
            )
        }

        #[test]
        #[ignore = "slow: ten drives of up to 40 s; cargo test drives_off -- --ignored --nocapture"]
        fn trucks_drive_off_with_you_holding_on() {
            for (model, kmh, start) in [
                ("dually", 60.0, None),
                ("dually", 60.0, Some(Start::Standing)),
                ("dually", 100.0, None),
                ("dually", 100.0, Some(Start::Standing)),
                ("cyber", 60.0, None),
                ("cyber", 60.0, Some(Start::Standing)),
                ("cyber", 100.0, None),
                ("cyber", 100.0, Some(Start::Standing)),
                ("cyber", 100.0, Some(Start::Running)),
                ("cyber", 100.0, Some(Start::Air)),
            ] {
                let r = drive_off(model, kmh, start);
                eprintln!("{}", said_off(model, kmh, start, &r));
            }
        }

        #[test]
        #[ignore = "slow: four drives of up to 40 s; cargo test the_swing -- --ignored --nocapture"]
        fn the_swing_behind_a_truck() {
            for (model, kmh) in [
                ("cyber", 60.0),
                ("cyber", 100.0),
                ("dually", 60.0),
                ("dually", 100.0),
            ] {
                let r = drive_off(model, kmh, Some(Start::Standing));
                eprintln!("{}", said_off(model, kmh, Some(Start::Standing), &r));
            }
        }

        /// The cyber truck driving off to 60 km/h with you holding its tail: it drags you along
        /// the ground, going as fast as it goes.
        #[test]
        fn a_truck_driving_off_drags_you() {
            let r = drive_off("cyber", 60.0, Some(Start::Standing));
            eprintln!("{}", said_off("cyber", 60.0, Some(Start::Standing), &r));
            assert!(r.to_speed.is_some() && r.let_go.is_none() && r.on_foot);
            assert!((r.you - r.truck).abs() < 2.0 && r.ground > 0.9);
        }

        /// Newton's third law sideways: the dually standing in neutral, no brake, held by its
        /// tail and reeled in 10 notches over 0.67 s: how far it rolls toward you in 3 s,
        /// against the same left alone, and how far you go toward it. Held by the grab you
        /// stand your ground and it comes (D-62, D-79; the rope on things is gone, D-95).
        #[test]
        fn you_and_a_heavy_thing_move_each_other() {
            let mut rolled = Vec::new();
            for how in ["alone", "rigid"] {
                let (mut g, slot, tail) = truck_world("dually", 8.0);
                g.set_gear(slot, 0);
                let chassis = g.vehs[slot].built.chassis;
                let z0 = pose(&g.world, chassis).expect("it").0.z;
                if how == "rigid" {
                    let (_, held, _) = press_at(&mut g, tail);
                    assert!(held.is_some());
                }
                let (mut fastest, mut you, mut quickest) = (0.0f32, 0.0f32, 0.0f32);
                let f0 = feet(&g);
                for t in 0..180 {
                    if how != "alone" && t < 40 && t % 4 == 0 {
                        g.players[0].input.reel = -1.0;
                    }
                    g.players[1].input.f = 0.0;
                    g.step();
                    let v = g
                        .world
                        .body(chassis)
                        .map_or(0.0, |b| -b.linear_velocity().z);
                    fastest = fastest.max(v);
                    you = you.max((feet(&g) - f0).z);
                    quickest = quickest.max(g.players[0].vel.length());
                }
                let z1 = pose(&g.world, chassis).expect("it").0.z;
                rolled.push((z0 - z1, fastest, you, quickest));
            }
            for (i, how) in [(1, "the grab")] {
                eprintln!(
                    "HEAVY moving each other: the dually in neutral held by its tail by {how}, 10 notches in: it rolled {:.3} m toward you in 3 s, at most {:.3} m/s (left alone {:.3} m); you went {:.2} m toward it, at most {:.2} m/s",
                    rolled[i].0, rolled[i].1, rolled[0].0, rolled[i].2, rolled[i].3
                );
            }
            assert!(rolled[1].0 > rolled[0].0 + 0.01, "the truck felt nothing");
        }

        /// The hold on a heavy thing lets go as any hold does: the button, another tool, a car;
        /// the truck taken out of the world; the spider put somewhere else.
        #[test]
        fn a_heavy_hold_lets_go_as_any_hold_does() {
            let (mut g, slot, _) = truck_world("dually", 6.0);
            let chassis = g.vehs[slot].built.chassis;
            let mut gone = Vec::new();
            let tail_now = |g: &Game| {
                let (_, r) = pose(&g.world, chassis).expect("it");
                middle(g, slot) - r * Vec3::Z * 2.0
            };
            // the button
            let t = tail_now(&g);
            press_at(&mut g, t);
            g.players[0].input.grab = false;
            g.step();
            gone.push(("the button let go", g.players[0].held.is_none()));
            // another tool
            let t = tail_now(&g);
            press_at(&mut g, t);
            g.players[0].input.slot = 1;
            g.step();
            gone.push(("the hands taken", g.players[0].held.is_none()));
            g.players[0].input.slot = 3;
            g.step();
            // the truck taken out of the world (nobody in it)
            let t = tail_now(&g);
            let held = press_at(&mut g, t).1.is_some();
            g.exit_vehicle(1);
            g.step();
            g.despawn_vehicle(slot);
            g.step();
            gone.push(("the truck taken out", held && g.players[0].held.is_none()));
            // the spider, put 50 m off
            let f = feet(&g);
            g.spawn_spider(f + Vec3::new(0.0, 0.0, 8.0), std::f32::consts::PI)
                .expect("a spider");
            let i = g.spiders.len() - 1;
            g.spiders[i].told = Some((Vec3::Z, 0.0));
            for _ in 0..30 {
                g.step();
            }
            // (dead: alive, the grab electrocutes it, D-95)
            g.spider_dies(i, Vec3::ZERO, 0.0, serde_json::Value::Null);
            for _ in 0..60 {
                g.step();
            }
            let torso = g.spiders[i].spider.torso;
            let t = pose(&g.world, torso).expect("it").0;
            let held = press_at(&mut g, t).1.is_some();
            for _ in 0..30 {
                g.step();
            }
            let held_on = g.players[0].held.is_some();
            let parts: Vec<_> = [g.spiders[i].spider.torso, g.spiders[i].spider.abdomen]
                .into_iter()
                .chain(g.spiders[i].spider.segments.iter().copied())
                .collect();
            for b in parts {
                if let Some((p, q)) = pose(&g.world, b) {
                    let _ = g.world.body_mut(b).map(|mut m| {
                        m.set_position_and_rotation(
                            v3(p + Vec3::new(0.0, 0.0, 50.0)),
                            q.into(),
                            oxijolt::Activation::Activate,
                        )
                    });
                }
            }
            g.step();
            gone.push((
                "the spider put 50 m off",
                held && held_on && g.players[0].held.is_none(),
            ));
            // into a car
            let car = place(&mut g, "cyber", f + Vec3::new(4.0, 0.0, 0.0), 0.0);
            for _ in 0..30 {
                g.step();
            }
            let c = middle(&g, car);
            let held = press_at(&mut g, c).1.is_some();
            g.enter_running(0, car).expect("in");
            g.step();
            gone.push(("getting into it", held && g.players[0].held.is_none()));
            // and a right click lets go of it without a fling
            eprintln!(
                "HEAVY a hold on a truck, let go by: {}",
                gone.iter()
                    .map(|(w, ok)| format!("{w} {ok}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            assert!(gone.iter().all(|g| g.1), "{gone:?}");
        }

        /// What righting a truck did: when it first stood (its up within 25 degrees of up), its
        /// up at the end (1 is upright, -1 upside down), its middle's highest over where it
        /// lay (m), its fastest turn (degrees a second), and you: your fastest (m/s), how far
        /// you went toward it (m), the share of the time on the ground.
        #[derive(Debug)]
        struct Righting {
            stood: Option<f32>,
            up_end: f32,
            /// Its up 2 s after you let go.
            up_after: f32,
            rose: f32,
            spin: f32,
            you_fastest: f32,
            you_went: f32,
            ground: f32,
        }

        /// The whole of vehicle `slot` (its chassis and the panels on it) turned by `q` about
        /// its middle and set down at `at` (its middle), still.
        fn set_turned(g: &mut Game, slot: usize, at: Vec3, q: Quat) {
            let chassis = g.vehs[slot].built.chassis;
            let (c, _) = pose(&g.world, chassis).expect("it");
            let bodies: Vec<BodyId> = std::iter::once(chassis)
                .chain(
                    g.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .collect();
            for b in bodies {
                if let Some((p, r)) = pose(&g.world, b)
                    && let Ok(mut m) = g.world.body_mut(b)
                {
                    let _ = m.set_position_and_rotation(
                        v3(at + q * (p - c)),
                        (q * r).into(),
                        oxijolt::Activation::Activate,
                    );
                    let _ = m.set_linear_velocity(oxijolt::Vec3::ZERO);
                    let _ = m.set_angular_velocity(oxijolt::Vec3::ZERO);
                }
            }
        }

        /// `model` laid at the open spot rolled `roll` degrees (90 on its side, 180 upside
        /// down) and left 3 s; then up to `tries` times, while it does not stand: you 4 m off
        /// the side its roof faces (`roof`, upside down its right) or the other, the rigid beam
        /// (D-79) charged at the point of that side a level look from there meets `grab` of
        /// the way up it (0 its lowest, 1 its highest), the view turned up `rate` rad a second
        /// (down if less than 0) and the wheel `reel` notches (out if more than 0) over 1.5 s,
        /// held 4.5 s more, and let go.
        fn right(
            model: &str,
            roll: f32,
            tries: usize,
            grab: f32,
            roof: bool,
            rate: f32,
            reel: f32,
        ) -> Vec<Righting> {
            let (mut g, floor) = wand_world(&[]);
            // (`RIGHTING_KN`, for a measure: the wand's strength, kN, the world's setting)
            if let Some(kn) = std::env::var("RIGHTING_KN")
                .ok()
                .and_then(|v| v.parse().ok())
            {
                g.settings.set_for_test(crate::settings::K::BeamForce, kn);
            }
            // (`RIGHTING_NUDGE`, for a measure: set down and laid that many m further along x)
            let nudge = std::env::var("RIGHTING_NUDGE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
            let slot = place(&mut g, model, floor + Vec3::new(nudge, 0.02, 30.0), 0.0);
            for _ in 0..30 {
                g.step();
            }
            set_turned(
                &mut g,
                slot,
                floor + Vec3::new(nudge, 1.8, 12.0),
                Quat::from_rotation_z(roll.to_radians()),
            );
            for _ in 0..180 {
                g.step();
            }
            let chassis = g.vehs[slot].built.chassis;
            let off = g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .count();
            eprintln!(
                "HEAVY the {model} laid down rolled {roll} degrees: {off} pieces off it {:?}",
                g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_none())
                    .map(|p| p.id.as_str())
                    .collect::<Vec<_>>()
            );
            let mut all = Vec::new();
            for _ in 0..tries {
                let (_, r) = pose(&g.world, chassis).expect("it");
                if (r * Vec3::Y).y > 25f32.to_radians().cos() {
                    break;
                }
                let on_side = (r * Vec3::Y).y > -0.5;
                let side = if on_side { r * Vec3::Y } else { r * Vec3::X };
                let side = side.with_y(0.0).normalize_or_zero() * if roof { 1.0 } else { -1.0 };
                let mid = middle(&g, slot);
                // its top over its high side
                let ray = oxijolt::RayCast::new(
                    v3(mid + side * 0.6 + Vec3::Y * 6.0),
                    oxijolt::Vec3::new(0.0, -8.0, 0.0),
                );
                let top = g
                    .world
                    .cast_ray(&ray, &oxijolt::QueryFilter::new())
                    .ok()
                    .flatten()
                    .map_or(mid.y + 1.0, |h| mid.y + 6.0 - 8.0 * h.fraction);
                let stand = (mid + side * 4.0).with_y(floor.y);
                let cid = g.players[0].character.expect("on foot");
                g.world
                    .character_mut(cid)
                    .unwrap()
                    .set_position(v3(stand + Vec3::Y * 0.05))
                    .unwrap();
                g.players[0].vel = Vec3::ZERO;
                g.players[0].input.pitch = 0.0;
                for _ in 0..20 {
                    g.step();
                }
                // the highest point of its near side a level ray from you meets, from 0.3 m
                // under its top down
                let mine: Vec<BodyId> = std::iter::once(chassis)
                    .chain(
                        g.vehs[slot]
                            .built
                            .panels
                            .iter()
                            .filter(|p| p.weld.is_some())
                            .map(|p| p.body),
                    )
                    .collect();
                let high = (top - 0.3).max(mid.y + 1.6);
                let met: Vec<Vec3> = (0..80)
                    .map(|i| high - 0.05 * i as f32)
                    .filter(|h| *h > floor.y + 0.3)
                    .filter_map(|h| {
                        let from = stand.with_y(h);
                        let ray = oxijolt::RayCast::new(v3(from), (-side * 5.0).into());
                        g.world
                            .cast_ray(&ray, &oxijolt::QueryFilter::new())
                            .ok()
                            .flatten()
                            .filter(|hit| mine.contains(&hit.body))
                            .map(|hit| from - side * 5.0 * hit.fraction)
                    })
                    .collect();
                let (lo, hi) = (met.last().expect("its side").y, met[0].y);
                let want = lo + grab * (hi - lo);
                let aim_at = *met.iter().find(|p| p.y <= want + 0.001).expect("its side");
                let (_, held, heavy) = press_at(&mut g, aim_at);
                assert!(
                    held == Some(chassis) && heavy,
                    "the {model} not held: {held:?} heavy {heavy}, aimed at {aim_at} from {} (top {top}), panels off {}",
                    feet(&g),
                    g.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_none())
                        .count()
                );
                let (c0, _) = pose(&g.world, chassis).expect("it");
                let f0 = feet(&g);
                let mut out = Righting {
                    stood: None,
                    up_end: 0.0,
                    up_after: 0.0,
                    rose: 0.0,
                    spin: 0.0,
                    you_fastest: 0.0,
                    you_went: 0.0,
                    ground: 0.0,
                };
                let mut on = 0;
                for t in 0..360 {
                    if t < 90 {
                        g.players[0].input.pitch += rate * DT;
                    }
                    if t < 90 && t % 12 == 0 && (t / 12) < reel.abs() as usize {
                        g.players[0].input.reel = reel.signum();
                    }
                    g.step();
                    let (c, r) = pose(&g.world, chassis).expect("it");
                    let up = (r * Vec3::Y).y;
                    if out.stood.is_none() && up > 25f32.to_radians().cos() {
                        out.stood = Some((t + 1) as f32 * DT);
                    }
                    out.up_end = up;
                    out.rose = out.rose.max(c.y - c0.y);
                    if let Ok(b) = g.world.body(chassis) {
                        out.spin = out
                            .spin
                            .max(Vec3::from(b.angular_velocity()).length().to_degrees());
                    }
                    out.you_fastest = out.you_fastest.max(g.players[0].vel.length());
                    out.you_went = out.you_went.max((f0 - feet(&g)).with_y(0.0).dot(side));
                    let ground = g.players[0]
                        .character
                        .and_then(|c| g.world.character(c).ok())
                        .is_some_and(|c| c.ground_state() == GroundState::OnGround);
                    on += ground as usize;
                }
                out.ground = on as f32 / 360.0;
                let_go(&mut g);
                for _ in 0..120 {
                    g.step();
                }
                out.up_after = pose(&g.world, chassis).map_or(f32::NAN, |(_, r)| (r * Vec3::Y).y);
                all.push(out);
            }
            all
        }

        /// The rigid beam (D-79) on a truck on its side: from its roof's side looking up (the
        /// owner's "aim at the top, hold, look up"), reeled out and looking down; from its
        /// underside's reeled in (the owner's "grab the part sticking up and pull it back") and
        /// looking up. Upside down, one lift from its left.
        #[test]
        fn righting_with_the_rigid_beam() {
            let mut all = Vec::new();
            for model in ["cyber", "dually"] {
                for (roll, roof, rate, reel, how) in [
                    (
                        90.0,
                        true,
                        0.4,
                        0.0,
                        "on its side, from its roof's side looking up",
                    ),
                    (
                        90.0,
                        true,
                        0.0,
                        6.0,
                        "on its side, from its roof's side reeled out 6",
                    ),
                    (
                        90.0,
                        true,
                        -1.0,
                        0.0,
                        "on its side, from its roof's side looking down",
                    ),
                    (
                        90.0,
                        false,
                        0.0,
                        -6.0,
                        "on its side, from its underside reeled in 6",
                    ),
                    (
                        90.0,
                        false,
                        1.0,
                        0.0,
                        "on its side, from its underside looking up",
                    ),
                    (
                        180.0,
                        false,
                        1.0,
                        0.0,
                        "upside down, from its left looking up",
                    ),
                ] {
                    let r = right(model, roll, 1, 0.9, roof, rate, reel);
                    eprintln!("RIGID righting the {model} {how}: {r:?}");
                    all.push((model, how, r));
                }
            }
            let up = |model: &str, how: &str| {
                all.iter()
                    .find(|(m, h, _)| *m == model && h.contains(how))
                    .and_then(|(_, _, r)| r.last())
                    .map_or(1.0, |r| r.up_after)
            };
            for model in ["cyber", "dually"] {
                assert!(up(model, "roof's side looking up") > 0.9, "the {model}");
                assert!(up(model, "reeled out") > 0.9, "the {model}");
                assert!(up(model, "upside down") > -0.5, "the {model} upside down");
            }
            assert!(
                all.iter().flat_map(|(_, _, r)| r).all(|r| r.rose < 2.0),
                "it flew"
            );
        }

        /// `model` set down at the open spot (rolled `roll` degrees, 0 on its wheels), you 4 m
        /// off its left; the grab (D-95) at the highest point of its near side a level look
        /// from you meets, at most 2.2 m up, the view raised `rate` rad a second for 1.5 s,
        /// held 1.5 s more, let go, 2 s: its up at the most tipped, the held point's rise and
        /// its middle's, its up 2 s after letting go; `tries` times while it is not upright.
        fn lift_side(model: &str, roll: f32, rate: f32, tries: usize) -> Vec<(f32, f32, f32, f32)> {
            lift_side_at(model, roll, rate, tries, None)
        }

        fn lift_side_at(
            model: &str,
            roll: f32,
            rate: f32,
            tries: usize,
            kn: Option<f32>,
        ) -> Vec<(f32, f32, f32, f32)> {
            let (mut g, floor) = wand_world(&[]);
            if let Some(kn) = kn {
                g.settings.set_for_test(crate::settings::K::BeamForce, kn);
            }
            let slot = place(&mut g, model, floor + Vec3::new(0.0, 0.02, 30.0), 0.0);
            for _ in 0..30 {
                g.step();
            }
            let at = middle(&g, slot) + Vec3::Y * if roll == 0.0 { 0.0 } else { 0.8 };
            set_turned(&mut g, slot, at, Quat::from_rotation_z(roll.to_radians()));
            for _ in 0..180 {
                g.step();
            }
            let chassis = g.vehs[slot].built.chassis;
            let mut out = Vec::new();
            for _ in 0..tries {
                let (_, r) = pose(&g.world, chassis).expect("it");
                if out.len() > 0 && (r * Vec3::Y).y > 25f32.to_radians().cos() {
                    break;
                }
                let mid = middle(&g, slot);
                let stand = (mid - Vec3::X * 4.0).with_y(floor.y);
                let cid = g.players[0].character.expect("on foot");
                g.world
                    .character_mut(cid)
                    .unwrap()
                    .set_position(v3(stand + Vec3::Y * 0.05))
                    .unwrap();
                g.players[0].vel = Vec3::ZERO;
                g.players[0].input.pitch = 0.0;
                for _ in 0..20 {
                    g.step();
                }
                let mine: Vec<BodyId> = std::iter::once(chassis)
                    .chain(
                        g.vehs[slot]
                            .built
                            .panels
                            .iter()
                            .filter(|p| p.weld.is_some())
                            .map(|p| p.body),
                    )
                    .collect();
                let aim_at = (0..60)
                    .map(|i| floor.y + if roll == 0.0 { 2.2 } else { 1.4 } - 0.03 * i as f32)
                    .find_map(|h| {
                        let from = stand.with_y(h);
                        let ray = oxijolt::RayCast::new(v3(from), (Vec3::X * 6.0).into());
                        g.world
                            .cast_ray(&ray, &oxijolt::QueryFilter::new())
                            .ok()
                            .flatten()
                            .filter(|hit| mine.contains(&hit.body))
                            .map(|hit| from + Vec3::X * 6.0 * hit.fraction)
                    })
                    .expect("its side")
                    // (laid down, a little under its top edge: the look from your eye rises to
                    // it)
                    - Vec3::Y * if roll == 0.0 { 0.0 } else { 0.1 };
                let (line, held, _) = press_at(&mut g, aim_at);
                assert_eq!(
                    held,
                    Some(chassis),
                    "the {model} not held, aimed at {aim_at} (its middle {mid}): a line {:?}, a beam car {:?}",
                    line.map(|l| l.at),
                    g.players[0].grip.as_ref().map(|q| q.0)
                );
                let (c0, _) = pose(&g.world, chassis).expect("it");
                let pinch = g.players[0].pinch;
                let p0 = aim_at;
                let (mut tipped, mut rose, mut mid_rose) = (1.0f32, 0.0f32, 0.0f32);
                for t in 0..180 {
                    if t < 90 {
                        g.players[0].input.pitch += rate * DT;
                    }
                    g.step();
                    let (c, r) = pose(&g.world, chassis).expect("it");
                    tipped = tipped.min((r * Vec3::Y).y);
                    rose = rose.max((c + r * pinch).y - p0.y);
                    mid_rose = mid_rose.max(c.y - c0.y);
                }
                let_go(&mut g);
                for _ in 0..120 {
                    g.step();
                }
                let up = pose(&g.world, chassis).map_or(f32::NAN, |(_, r)| (r * Vec3::Y).y);
                out.push((tipped, rose, mid_rose, up));
            }
            out
        }

        /// The dually on its wheels lifted by the top of its side at the wand's strengths.
        #[test]
        #[ignore = "a measure: the side lift at four strengths; cargo test dually_side -- --ignored --nocapture"]
        fn dually_side_lift_by_strength() {
            for kn in [20.0f32, 24.0, 27.0, 30.0] {
                let r = lift_side_at("dually", 0.0, 0.5, 1, Some(kn))[0];
                println!(
                    "GRAB the dually's side at {kn} kN: tipped {:.0} degrees, the held point rose {:.2} m, its middle {:.2} m, its up after {:.2}",
                    r.0.clamp(-1.0, 1.0).acos().to_degrees(),
                    r.1,
                    r.2,
                    r.3
                );
            }
        }

        /// The bus laid on its side as `right` lays it, every 0.5 s for 3 s: how it lies and
        /// each wheel's contact (D-111's 2026-11-15 addition: with `tread_middle` it would not
        /// be righted).
        #[test]
        #[ignore = "a probe: cargo test -p play --release bus_side_probe -- --ignored --nocapture"]
        fn bus_side_probe() {
            let model = std::env::var("SIDE_MODEL").unwrap_or("bus".into());
            let (mut g, floor) = wand_world(&[]);
            let slot = place(&mut g, &model, floor + Vec3::new(0.0, 0.02, 30.0), 0.0);
            for _ in 0..30 {
                g.step();
            }
            set_turned(
                &mut g,
                slot,
                floor + Vec3::new(0.0, 1.8, 12.0),
                Quat::from_rotation_z(90f32.to_radians()),
            );
            for k in 1..=420 {
                g.step();
                if k % 30 != 0 {
                    continue;
                }
                let chassis = g.vehs[slot].built.chassis;
                let (p, r) = pose(&g.world, chassis).expect("it");
                let b = g.world.body(chassis).unwrap();
                let spin = Vec3::from(b.angular_velocity()).length();
                let wheels: Vec<String> = match g.vehs[slot].built.vehicle {
                    gmat::vehicle::Ride::Car(id) => g.world.vehicle(id).map_or(vec![], |c| {
                        (0..c.wheel_count())
                            .filter_map(|i| c.wheel(i))
                            .map(|w| match w.contact {
                                None => "-".into(),
                                Some(ct) => format!(
                                    "n({:.2},{:.2},{:.2}) {:.0}N",
                                    ct.normal.x,
                                    ct.normal.y,
                                    ct.normal.z,
                                    w.suspension_lambda / DT
                                ),
                            })
                            .collect()
                    }),
                    _ => vec![],
                };
                let awake = b.is_active();
                drop(b);
                let asleep_panels = g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .filter(|p| g.world.body(p.body).is_ok_and(|x| !x.is_active()))
                    .count();
                eprintln!(
                    "SIDE {model} {:.1} s: chassis awake {awake}, panels asleep {asleep_panels}; middle {:.2} {:.2} {:.2}, up {:.3} (its up's y), its right's y {:.3}, spin {spin:.3} rad/s; wheels {wheels:?}",
                    k as f32 * DT,
                    p.x - floor.x,
                    p.y - floor.y,
                    p.z - floor.z,
                    (r * Vec3::Y).y,
                    (r * Vec3::X).y
                );
            }
        }

        /// The school bus and the 18-wheeler's tractor on their sides (D-111's addition; the
        /// owner: "it's too heavy to flip back"), beside the dually: the rigid beam's gestures
        /// that stand the trucks (D-79), and the grab by the top looking up (D-95).
        #[test]
        #[ignore = "a measure: RIGHTING=bus,semi,dually cargo test -p play --release righting_the_heavy_ones -- --ignored --nocapture"]
        fn righting_the_heavy_ones() {
            let models = std::env::var("RIGHTING").unwrap_or("bus,semi,dually".into());
            for model in models.split(',') {
                for (roof, rate, reel, how) in [
                    (true, 0.4, 0.0, "from its roof's side looking up"),
                    (true, 0.0, 6.0, "from its roof's side reeled out 6"),
                    (false, 0.0, -6.0, "from its underside reeled in 6"),
                    (false, 1.0, 0.0, "from its underside looking up"),
                ] {
                    // (a gesture that leaves you not standing, under it or thrown, says so)
                    let r =
                        std::panic::catch_unwind(|| right(model, 90.0, 1, 0.9, roof, rate, reel));
                    eprintln!("RIGHTING the {model} on its side, the beam {how}: {r:?}");
                }
                let r = std::panic::catch_unwind(|| lift_side(model, 90.0, 0.4, 1));
                eprintln!(
                    "RIGHTING the {model} on its side, the grab by the top looking up: (up at the most tipped, the held point's rise, its middle's, its up 2 s after) {r:?}"
                );
            }
        }

        /// D-95: the grab lifts one side of the dually standing on its wheels (the owner asked
        /// it be strong enough), rights it from its side, and turns the sedan over from its
        /// roof.
        #[test]
        fn the_grab_lifts_the_dually_and_rights_cars() {
            let side = lift_side("dually", 0.0, 0.5, 1);
            let (tipped, rose, mid, up) = side[0];
            println!(
                "GRAB the dually on its wheels by the top of its side, looking up 0.5 rad a second: tipped to an up of {tipped:.2} ({:.0} degrees), the held point rose {rose:.2} m, its middle {mid:.2} m; its up 2 s after letting go {up:.2}",
                tipped.clamp(-1.0, 1.0).acos().to_degrees()
            );
            let on_side = lift_side("dually", 90.0, 0.4, 1);
            println!("GRAB the dually on its side, by the top, looking up: {on_side:?}");
            let roof = lift_side("sedan", 180.0, 1.0, 1);
            println!("GRAB the sedan on its roof, by its side, looking up: {roof:?}");
            assert!(
                rose > 0.2 && tipped < 0.98,
                "one side of the dually did not come up"
            );
            assert!(on_side[0].3 > 0.9, "the dually was not righted");
            // (light, it is lifted whole and turned with your look: one lift from its roof puts it
            // on its side, as one does a truck upside down, D-79)
            assert!(
                roof[0].3 > -0.5 && roof[0].2 > 1.0,
                "the sedan did not come over"
            );
        }

        /// `model`, under the wand's lift, held by the middle of its side 6 m off, the view raised
        /// 0.35 rad over 0.5 s, held 3 s: how far the held point rose (m).
        fn lift(model: &str) -> f32 {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, _rx) = mpsc::channel();
            std::mem::forget(_rx);
            g.join(tx);
            g.give_wand(0, crate::Tool::Beam);
            let spot = Vec3::new(-15.0, 0.0, 10.0);
            let floor = spot.with_y(g.floor_at(spot.x, spot.z, 2.0));
            let at = floor + Vec3::new(0.0, 0.02, 6.0);
            let middle = if let Some(c) = g.beams.iter().position(|b| b.model == model) {
                g.reset_beam(c, at, std::f32::consts::FRAC_PI_2);
                for _ in 0..60 {
                    g.step();
                }
                g.beams[c].body.frame().0 + Vec3::Y * 0.4
            } else {
                let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
                let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
                let mut file =
                    gmat::vehicle::load(&repo_root().join(gmat::vehicle::model_path(m))).unwrap();
                crate::tune(&mut file);
                g.despawn_vehicle(slot);
                let slot = g
                    .spawn_vehicle(m, file, group, at, 90.0, false, None)
                    .unwrap();
                for _ in 0..60 {
                    g.step();
                }
                let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                p + r * Vec3::from(g.vehs[slot].file.chassis.centre_of_mass) + Vec3::Y * 0.2
            };
            let cid = g.players[0].character.unwrap();
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(floor + Vec3::Y * 0.05))
                .unwrap();
            for _ in 0..20 {
                g.step();
            }
            let eye = Vec3::from(g.world.character(cid).unwrap().position())
                + Vec3::Y * (crate::HEIGHT - 0.18);
            let d = middle - eye;
            g.players[0].input.yaw = (-d.x).atan2(-d.z);
            g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
            g.step();
            g.players[0].input.grab = true;
            for _ in 0..((crate::wand::TAP as f32 * DT / DT).round() as usize + 2) {
                g.step();
            }
            let point = |g: &Game| -> Option<Vec3> {
                if let Some((c, grip)) = g.players[0].grip.clone() {
                    return Some(g.beams[c].body.grip_at(&grip).0);
                }
                let b = g.players[0].held?;
                let (p, r) = pose(&g.world, b)?;
                Some(p + r * g.players[0].pinch)
            };
            let p0 = point(&g).expect("held");
            let mut top = 0.0f32;
            for t in 0..210 {
                if t < 30 {
                    g.players[0].input.pitch += 0.35 / 30.0;
                }
                g.step();
                if let Some(p) = point(&g) {
                    top = top.max(p.y - p0.y);
                }
            }
            top
        }

        #[test]
        fn the_wand_on_cars_under_its_lift_is_as_it_was() {
            let (sedan, jeep4) = (lift("sedan"), lift("jeep4"));
            eprintln!(
                "HEAVY under the lift: held by its side and the view raised 0.35 rad: the sedan's point rose {sedan:.3} m, the jeep4's {jeep4:.3} m"
            );
            assert!(sedan > 1.0 && jeep4 > 1.0, "not lifted");
        }

        /// How a held thing feels (D-62): how fast it follows the view raised 0.35 rad over
        /// 0.5 s (the held point's rise at 0.5 s and 1 s, when it first came within 10% of
        /// the rise the wand asks, and how far under where the wand wants it it hangs after 3
        /// s), and your pace held to the side, back and ahead, 2 s each, while you hold it
        /// (m/s).
        #[derive(Debug)]
        struct Feel {
            rise_half: f32,
            rise_one: f32,
            within: Option<f32>,
            sag: f32,
            pace: f32,
            /// Your pace held back (away from it, pulling it after you) and ahead, 2 s each.
            back: f32,
            ahead: f32,
        }

        /// `what` (a crate, the sedan, the v4 jeep, the spider) set 6 m south of you, held by
        /// the wand at its middle.
        fn feel(what: &str) -> Feel {
            let (mut g, floor) = wand_world(&[]);
            let at = floor + Vec3::new(0.0, 0.02, 6.0);
            let middle_at = match what {
                "crate" => {
                    let i = g
                        .objs
                        .iter()
                        .position(|o| o.alive && o.mat == "wood")
                        .expect("a crate");
                    let body = g.objs[i].body.expect("its body");
                    if let Ok(mut b) = g.world.body_mut(body) {
                        let _ =
                            b.set_position(v3(at + Vec3::Y * 0.5), oxijolt::Activation::Activate);
                    }
                    for _ in 0..60 {
                        g.step();
                    }
                    pose(&g.world, body).expect("the crate").0
                }
                "spider" => {
                    g.spawn_spider(at, std::f32::consts::PI).expect("a spider");
                    g.spiders[0].told = Some((Vec3::NEG_Z, 0.0));
                    for _ in 0..60 {
                        g.step();
                    }
                    pose(&g.world, g.spiders[0].spider.torso).expect("it").0
                }
                "jeep4" => {
                    let c = g
                        .beams
                        .iter()
                        .position(|b| b.model == "jeep4")
                        .expect("one");
                    g.reset_beam(c, at, std::f32::consts::FRAC_PI_2);
                    for _ in 0..60 {
                        g.step();
                    }
                    g.beams[c].body.frame().0 + Vec3::Y * 0.4
                }
                model => {
                    let slot = place(&mut g, model, at, 90.0);
                    for _ in 0..60 {
                        g.step();
                    }
                    middle(&g, slot) + Vec3::Y * 0.2
                }
            };
            let (_, held, _) = press_at(&mut g, middle_at);
            assert!(
                held.is_some() || g.players[0].grip.is_some(),
                "{what} not held"
            );
            for _ in 0..30 {
                g.step();
            }
            let point = |g: &Game| -> Option<Vec3> {
                if let Some((c, grip)) = g.players[0].grip.clone() {
                    return Some(g.beams[c].body.grip_at(&grip).0);
                }
                let b = g.players[0].held?;
                let (p, r) = pose(&g.world, b)?;
                Some(p + r * g.players[0].pinch)
            };
            let target = |g: &Game| {
                let p = &g.players[0];
                let eye = feet(g) + Vec3::Y * (crate::HEIGHT - 0.18);
                let (yaw, pitch) = (p.input.yaw, p.input.pitch);
                eye + Vec3::new(
                    -yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    -yaw.cos() * pitch.cos(),
                ) * p.hold
            };
            let (p0, t0) = (point(&g).expect("held"), target(&g));
            let mut f = Feel {
                rise_half: 0.0,
                rise_one: 0.0,
                within: None,
                sag: 0.0,
                pace: 0.0,
                back: 0.0,
                ahead: 0.0,
            };
            for t in 0..180 {
                if t < 30 {
                    g.players[0].input.pitch += 0.35 / 30.0;
                }
                g.step();
                let (p, tg) = (point(&g).unwrap_or(p0), target(&g));
                let (rise, asked) = (p.y - p0.y, tg.y - t0.y);
                if t == 29 {
                    f.rise_half = rise;
                }
                if t == 59 {
                    f.rise_one = rise;
                }
                if f.within.is_none() && t >= 29 && rise >= 0.9 * asked {
                    f.within = Some((t + 1) as f32 * DT);
                }
                f.sag = tg.y - p.y;
            }
            // to the side 2 s, still holding it
            for _ in 0..120 {
                g.players[0].input.s = 1.0;
                g.step();
            }
            f.pace = g.players[0].vel.with_y(0.0).length();
            g.players[0].input.s = 0.0;
            for fw in [-1.0, 1.0] {
                for _ in 0..120 {
                    g.players[0].input.f = fw;
                    g.step();
                }
                let v = g.players[0].vel.with_y(0.0).length();
                if fw < 0.0 {
                    f.back = v;
                } else {
                    f.ahead = v;
                }
            }
            g.players[0].input.f = 0.0;
            f
        }

        #[test]
        fn how_a_held_thing_feels() {
            let mut all = Vec::new();
            // (the spider alive is electrocuted by the grab, D-95: not held)
            for what in ["crate", "sedan", "jeep4"] {
                let f = feel(what);
                eprintln!("HEAVY feel, {what}: {f:?}");
                all.push(f);
            }
            assert!(
                all.iter().take(3).all(|f| f.within.is_some()),
                "a light thing did not follow"
            );
        }

        /// A crate held by the wand by a corner (D-62: the wand holds the point it caught), the
        /// view raised 0.35 rad over 0.5 s, then held 3 s: how far its middle hangs under the
        /// corner at the end (m, 0.87 is straight under a 1 m crate's corner), its fastest turn
        /// in the last second (degrees a second), and how fast a click's fling sends it.
        #[test]
        fn a_crate_held_by_a_corner() {
            let (mut g, floor) = wand_world(&[]);
            let i = g
                .objs
                .iter()
                .position(|o| o.alive && o.mat == "wood")
                .expect("a crate");
            let body = g.objs[i].body.expect("its body");
            if let Ok(mut b) = g.world.body_mut(body) {
                let _ = b.set_position(
                    v3(floor + Vec3::new(0.0, 0.52, 5.0)),
                    oxijolt::Activation::Activate,
                );
            }
            for _ in 0..60 {
                g.step();
            }
            let (c, r) = pose(&g.world, body).expect("the crate");
            // its top corner nearest you
            let corner = c + r * Vec3::new(0.45, 0.45, -0.45);
            let (_, held, _) = press_at(&mut g, corner);
            assert_eq!(held, Some(body), "not held");
            let (mut spin, mut hang) = (0.0f32, 0.0f32);
            for t in 0..210 {
                if t < 30 {
                    g.players[0].input.pitch += 0.35 / 30.0;
                }
                g.step();
                let b = g.world.body(body).expect("it");
                if t >= 150 {
                    spin = spin.max(Vec3::from(b.angular_velocity()).length().to_degrees());
                }
                let (p, r) = pose(&g.world, body).expect("it");
                let held_at = p + r * g.players[0].pinch;
                hang = held_at.y - p.y;
                if t % 30 == 0 && std::env::var("CRATE_DEBUG").is_ok() {
                    eprintln!(
                        "CRATE t {t} p {p} up {} pinch {} held {:?} w {}",
                        r * Vec3::Y,
                        g.players[0].pinch,
                        g.players[0].held,
                        Vec3::from(b.angular_velocity())
                    );
                }
            }
            g.players[0].input.throws += 1;
            g.players[0].input.charge = 0.0;
            g.step();
            for _ in 0..3 {
                g.step();
            }
            let fling = g
                .world
                .body(body)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            eprintln!(
                "HEAVY a crate held by its corner: its middle {hang:.2} m under the corner after 3 s, turning at most {spin:.1} degrees a second in the last second; a click flung it at {fling:.1} m/s"
            );
        }
    }

    /// The line as a rope or the hybrid against the rod (D-58).
    mod kinds {
        use super::{
            Kind, Launch, Swing, aim, ceiling_hang, feet, floor_launch, wall_swing, wand_world_as,
        };
        use crate::{Game, HEIGHT};
        use glam::Vec3;
        use lab::world::DT;
        use std::time::Instant;

        /// Hanging under the ceiling 7 m up (`ceiling_hang`), then 6 notches out (one every 4
        /// ticks), 2 s: the feet's height before, 0.5 s and 1 s on, the lowest, and how long
        /// the line was slack (your hand nearer where it holds than its length by 5 cm), s.
        fn slack_under_a_ceiling(kind: Kind) -> [f32; 5] {
            let ((_, _, _, h0), mut g, floor) = ceiling_hang(kind);
            let (mut half, mut one, mut low, mut slack) = (0.0, 0.0, f32::MAX, 0usize);
            for t in 0..120 {
                if t < 24 && t % 4 == 0 {
                    g.players[0].input.reel = 1.0;
                }
                g.step();
                let f = feet(&g);
                let h = f.y - floor.y;
                low = low.min(h);
                if t == 29 {
                    half = h;
                }
                if t == 59 {
                    one = h;
                }
                if let Some(l) = g.players[0].line {
                    let hand = f + Vec3::Y * (HEIGHT - 0.18);
                    slack += (hand.distance(l.pivot()) < l.free() - 0.05) as usize;
                }
            }
            [h0, half, one, low, slack as f32 * DT]
        }

        /// W held toward `to` (flat), the button held, until within 0.3 m or `secs`.
        fn walk_to(g: &mut Game, to: Vec3, secs: f32, each: &mut impl FnMut(&mut Game)) {
            for _ in 0..(secs / DT) as usize {
                let d = (to - feet(g)).with_y(0.0);
                if d.length() < 0.3 {
                    break;
                }
                let p = &mut g.players[0];
                p.input.yaw = (-d.x).atan2(-d.z);
                p.input.pitch = 0.0;
                p.input.f = 1.0;
                super::hold(g, true);
                g.step();
                each(g);
            }
            g.players[0].input.f = 0.0;
        }

        /// What going round a corner did.
        struct Corner {
            /// The most bends it had; the first bend's distance from the corner's edge (flat,
            /// m) and its height over the floor; how far round the corner the line went (the
            /// turn between its stretches, degrees); the most its length along its bends and
            /// your hand fell short of or ran past its length while it was slack (m).
            most: usize,
            off_edge: f32,
            bend_up: f32,
            round: f32,
            /// After walking back: its bends, and where you were when it last unbent (west of
            /// the edge, and south of the face it holds: m).
            after: usize,
            unbent_at: Option<(f32, f32)>,
            /// What the snapshot sent while it was bent: its kind, length and bends.
            sent: Option<(u8, f32, Vec<Vec3>)>,
            /// Its length along the bends against what is left for the last stretch, at the
            /// farthest round (m): the bends' share and the whole.
            fixed: f32,
            len: f32,
            /// The wrap's cost: one tick's look with no bend and with one (µs), and a tick
            /// that bends it (µs); a whole game tick, for scale (µs).
            look: f32,
            look_bent: f32,
            bending: f32,
            tick: f32,
        }

        /// A building 10 by 10 m and 15 m high whose north face is 2 m south of you and whose
        /// west edge is in line with you; a line latched on that face 4 m east of the edge at
        /// hand height and given 14 m; you walk west past the edge, then south behind the
        /// building's face, then back the way you came.
        fn round_a_corner(kind: Kind) -> Corner {
            let (mut g, floor) = wand_world_as(
                &[(Vec3::new(0.0, 0.0, 2.0), Vec3::new(10.0, 15.0, 12.0))],
                kind,
            );
            let anchor = floor + Vec3::new(4.0, HEIGHT - 0.18, 2.0);
            super::button(&mut g, false);
            aim(&mut g, anchor);
            super::button(&mut g, true);
            let line = g.players[0].line.expect("a line on the face");
            assert!(line.at.distance(anchor) < 0.05, "held at {}", line.at);
            if let Some(l) = g.players[0].line.as_mut() {
                l.len = 14.0;
            }
            let edge = floor + Vec3::new(0.0, 0.0, 2.0);
            let (mut most, mut off_edge, mut bend_up, mut round) = (0, f32::NAN, f32::NAN, 0.0f32);
            let (mut fixed, mut len) = (0.0, 0.0);
            let mut before: Option<(super::Line, Vec3)> = None;
            let mut first_bend: Option<(super::Line, Vec3)> = None;
            let (mut ticks, mut spent) = (0u32, 0.0f64);
            let mut watch = |g: &mut Game| {
                let Some(l) = g.players[0].line else { return };
                let hand = feet(g) + Vec3::Y * (HEIGHT - 0.18);
                if l.nb > 0 && first_bend.is_none() {
                    first_bend = before;
                }
                before = Some((l, hand));
                if l.nb > most {
                    most = l.nb;
                }
                if l.nb > 0 {
                    let b = l.bends[0];
                    off_edge = (b - edge).with_y(0.0).length();
                    bend_up = b.y - floor.y;
                    let a = (b - l.at).with_y(0.0).normalize_or_zero();
                    let c = (hand - b).with_y(0.0).normalize_or_zero();
                    let turn = a.dot(c).clamp(-1.0, 1.0).acos().to_degrees();
                    if turn > round {
                        round = turn;
                        fixed = l.fixed;
                        len = l.len;
                    }
                }
            };
            let mut sent = None;
            let t0 = Instant::now();
            let path = [
                floor + Vec3::new(-2.0, 0.0, 0.0),
                floor + Vec3::new(-2.0, 0.0, 6.0),
                floor + Vec3::new(-2.0, 0.0, 10.0),
            ];
            for p in path {
                walk_to(&mut g, p, 4.0, &mut |g| {
                    ticks += 1;
                    watch(g)
                });
            }
            if g.players[0].line.is_some_and(|l| l.nb > 0) {
                sent = super::shapes_sent(&g.snapshot(true))
                    .into_iter()
                    .next()
                    .map(|s| (s.1, s.2, s.3));
            }
            spent += t0.elapsed().as_secs_f64();
            let mut unbent_at = None;
            let mut was = most;
            let back = [
                floor + Vec3::new(-2.0, 0.0, 6.0),
                floor + Vec3::new(-2.0, 0.0, 0.0),
                floor + Vec3::new(3.0, 0.0, 0.0),
            ];
            for p in back {
                walk_to(&mut g, p, 4.0, &mut |g| {
                    let nb = g.players[0].line.map_or(0, |l| l.nb);
                    if nb < was {
                        let f = feet(g);
                        unbent_at = Some((edge.x - f.x, f.z - edge.z));
                    }
                    was = nb;
                });
            }
            let after = g.players[0].line.map_or(usize::MAX, |l| l.nb);
            // the wrap's cost: a look from where you stand now (no bend, or one), and the tick
            // that first bent it, each done again on a copy
            let hand = feet(&g) + Vec3::Y * (HEIGHT - 0.18);
            let time = |g: &Game, l: super::Line, hand: Vec3| {
                let n = 2000;
                let t = Instant::now();
                for _ in 0..n {
                    let mut c = l;
                    c.wrap(&g.world, hand);
                    std::hint::black_box(c);
                }
                t.elapsed().as_secs_f64() * 1e6 / n as f64
            };
            let line_now = g.players[0].line.expect("still held");
            let look = time(&g, line_now, hand) as f32;
            let (look_bent, bending) = match first_bend {
                Some((l, h)) => {
                    let mut bent = l;
                    bent.wrap(&g.world, h + Vec3::new(-0.3, 0.0, 0.3));
                    let bent_hand = edge + Vec3::new(-1.5, HEIGHT - 0.18 + floor.y - edge.y, 3.0);
                    (
                        time(&g, bent, bent_hand) as f32,
                        time(&g, l, h + Vec3::new(-0.3, 0.0, 0.3)) as f32,
                    )
                }
                None => (f32::NAN, f32::NAN),
            };
            Corner {
                most,
                off_edge,
                bend_up,
                round,
                after,
                unbent_at,
                fixed,
                len,
                sent,
                look,
                look_bent,
                bending,
                tick: (spent * 1e6 / ticks.max(1) as f64) as f32,
            }
        }

        fn said_corner(kind: Kind, c: &Corner) -> String {
            format!(
                "LINE {kind:?} round a corner: at most {} bend(s); the first {:.3} m from the edge, {:.2} m up; round it at most {:.1} degrees (its length {:.2} m, {:.2} along the bends); the snapshot sent {:?}; walked back: {} bend(s), it unbent with you (west of the edge, south of the face) {:?} m; the look a tick {:.1} us, bent {:.1} us, the tick it bends {:.1} us (a game tick {:.0} us)",
                c.most,
                c.off_edge,
                c.bend_up,
                c.round,
                c.len,
                c.fixed,
                c.sent,
                c.after,
                c.unbent_at,
                c.look,
                c.look_bent,
                c.bending,
                c.tick
            )
        }

        #[test]
        fn a_rope_bends_round_a_corner_and_unbends_coming_back() {
            let (rod, rope) = (round_a_corner(Kind::Rod), round_a_corner(Kind::Rope));
            let hybrid = round_a_corner(Kind::Hybrid);
            eprintln!("{}", said_corner(Kind::Rod, &rod));
            eprintln!("{}", said_corner(Kind::Rope, &rope));
            eprintln!("{}", said_corner(Kind::Hybrid, &hybrid));
            assert_eq!(hybrid.most, rope.most, "the hybrid bent otherwise");
            assert_eq!(rod.most, 0, "the rod bent");
            assert!(
                rope.most >= 1 && rope.off_edge < 0.15,
                "the rope did not bend at the edge"
            );
            assert_eq!(rope.after, 0, "the rope did not unbend");
            assert!(
                rope.sent
                    .as_ref()
                    .is_some_and(|s| s.0 == 1 && s.2.len() == 1),
                "the snapshot did not send the bend"
            );
        }

        #[test]
        fn a_rope_does_not_push_and_the_hybrid_still_launches() {
            let launches = [Kind::Rod, Kind::Rope, Kind::Hybrid].map(floor_launch);
            for (k, l) in [Kind::Rod, Kind::Rope, Kind::Hybrid].iter().zip(&launches) {
                eprintln!("{}", said_launch(*k, l));
            }
            assert!(launches[1].top < 0.5, "the rope pushed");
            assert!(launches[2].top > 3.0, "the hybrid did not launch");
        }

        fn said_launch(kind: Kind, l: &Launch) -> String {
            format!(
                "LINE {kind:?} floor: {:.2} m, 10 notches out to {:.2} m: the feet {:.2} m up at 1 s, at most {:.2} m at {:.2} s; over 1 m up {:.2} s of 6",
                l.len0, l.len, l.at_1s, l.top, l.top_t, l.up_for
            )
        }

        fn said_swing(kind: Kind, free: &Swing, pumped: &Swing) -> String {
            format!(
                "LINE {kind:?} wall: reeled to {:.2} m, left alone it swung {:.2} m either side, turning back every {:.2?} s (fastest {:.2} m/s, the feet at least {:.2} m up); pumped: over the line's point at {:.2?} s (fastest {:.2} m/s)",
                free.len,
                free.far,
                free.half,
                free.fastest,
                free.lowest,
                pumped.over,
                pumped.fastest
            )
        }

        /// D-50's table for each kind, and the line slack under a ceiling.
        #[test]
        #[ignore = "slow: D-50's scenes three times; cargo test three_ways -- --ignored --nocapture"]
        fn the_line_three_ways() {
            for kind in [Kind::Rod, Kind::Rope, Kind::Hybrid] {
                let l = floor_launch(kind);
                let ((len0, bob, first, hang), g, _) = ceiling_hang(kind);
                let len = g.players[0].line.map_or(f32::NAN, |l| l.len);
                drop(g);
                let s = slack_under_a_ceiling(kind);
                let (free, pumped) = (wall_swing(false, kind), wall_swing(true, kind));
                eprintln!("{}", said_launch(kind, &l));
                eprintln!(
                    "LINE {kind:?} ceiling 7 m up: {len0:.2} m, 6 notches in to {len:.2} m: the feet 3 m up at {first:.2} s, hanging {hang:.2} m up after 4 s, up and down {bob:.2} m in its last second"
                );
                eprintln!(
                    "LINE {kind:?} slack: hanging {:.2} m up, 6 notches out: {:.2} m up 0.5 s on, {:.2} m 1 s on, at least {:.2} m; slack {:.2} s of 2",
                    s[0], s[1], s[2], s[3], s[4]
                );
                eprintln!("{}", said_swing(kind, &free, &pumped));
            }
        }
    }
}
