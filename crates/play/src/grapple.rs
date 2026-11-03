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
//! A thing too heavy for the wand to lift catches the line instead (D-56; the owner: "if you
//! can't lift the car, then it should catch and drag you"): a press at it latches the line to
//! a point fixed on it, which goes where it goes. The rod then seeks its length in that
//! point's frame (its speed along the line is yours less the point's), the snag judges how
//! fast you go away from the point, not from where it was, and what pulls you pulls the thing
//! back as hard at that point: your share of each pull is the thing's mass over both, the
//! rest moves the thing. On the world, a still point of no give, it is the rod it was. The thing gone (taken out of the world), or
//! put somewhere else (its point jumped further in a tick than its speed carries it,
//! `JUMPED`), the line lets go.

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

use crate::{BEAM_MOST, Game, HEIGHT, pose};
use glam::{Quat, Vec3};
use oxijolt::{BodyId, MotionType, ObjectLayer, PhysicsWorld, QueryFilter, RayCast};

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
/// Where a line holds on a thing jumping further than this in a tick beyond what its speed
/// carries it (m): the thing was put somewhere else, and the line lets go.
pub const JUMPED: f32 = 1.0;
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

/// Dragged along the ground by a thing on the wand's line faster than you run, your feet slide
/// instead of braking as a walker's do (D-58; the owner: "i think getting pulled by a truck
/// means slight slow down"): the ground holds back this share of your weight.
pub const SLIDE: f32 = 0.5;

/// What the ground takes off your speed this tick when the line drags you over it at `speed`
/// (m/s, flat) faster than `run`, at `gravity` (none otherwise: the walk's own friction).
pub fn sliding(line: Option<Line>, speed: f32, run: f32, gravity: f32, dt: f32) -> Option<f32> {
    line.filter(|l| l.on.is_some() && speed > run)
        .map(|_| SLIDE * gravity * dt)
}

/// A line latched to the world, or to a thing too heavy to lift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Where it holds.
    pub at: Vec3,
    /// Its length, m (along its bends).
    pub len: f32,
    /// How fast where it holds is going, m/s (none on the world).
    pub moving: Vec3,
    /// What it holds, when that is a thing (D-56).
    pub on: Option<On>,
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
}

/// The thing a line holds (D-56).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct On {
    pub body: BodyId,
    /// Where it holds and the body's centre of mass, in the body's own frame.
    pub local: Vec3,
    pub com: Vec3,
    /// Your share of each pull of the rod: the thing's mass over both.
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
            moving: Vec3::ZERO,
            on: None,
            kind: Kind::Rod,
            out: Vec3::ZERO,
            bends: [Vec3::ZERO; MAX_BENDS],
            sides: [Vec3::ZERO; MAX_BENDS],
            nb: 0,
            fixed: 0.0,
            pushing: 0,
            hand_was: hand,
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

    /// How fast that point goes (a bend is on the static world).
    fn pivot_moving(&self) -> Vec3 {
        if self.nb > 0 { Vec3::ZERO } else { self.moving }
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
    /// `snag` past its length, or not going away from where it holds faster than `SNAG_AWAY`
    /// (against that point: a truck driving off with you is not you flying off).
    pub fn holds(&self, hand: Vec3, vel: Vec3, snag: f32) -> bool {
        let to = self.pivot() - hand;
        to.length() <= self.free() + snag
            || (vel - self.pivot_moving()).dot(to.normalize_or_zero()) >= -SNAG_AWAY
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
    /// against its last stretch's start, along it, taken `TAKE` of the way toward what the gap
    /// asks, and of that your share. A rope (and the hybrid not pushing) only pulls, and only
    /// taut.
    pub fn rod(&self, hand: Vec3, vel: Vec3) -> Vec3 {
        let to = self.pivot() - hand;
        let dist = to.length();
        if dist <= 0.01 {
            return Vec3::ZERO;
        }
        let dir = to / dist;
        let gap = dist - self.free();
        let along = (vel - self.pivot_moving()).dot(dir);
        let yours = self.on.map_or(1.0, |o| o.yours);
        if self.pushes() {
            let want = (gap * SEEK).clamp(-PUSH_MOST, PULL_MOST);
            return dir * ((want - along) * TAKE * yours);
        }
        if gap <= 0.0 {
            return Vec3::ZERO;
        }
        let want = (gap * SEEK).min(PULL_MOST);
        dir * ((want - along).max(0.0) * TAKE * yours)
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

    /// What the line's pull on you (`mass` kg, at `vel`) does to the thing it holds: the
    /// opposite impulse, at where it holds (N·s), along its first stretch. None on the world.
    pub fn tug(&self, hand: Vec3, vel: Vec3, mass: f32) -> Option<(BodyId, Vec3, Vec3)> {
        let rod = self.rod(hand, vel);
        self.on.map(|o| {
            let back = if self.nb > 0 {
                (self.bends[0] - self.at).normalize_or_zero() * rod.length() * mass
            } else {
                -rod * mass
            };
            (o.body, self.at, back)
        })
    }

    /// Where it holds now, from the thing's pose in `world` if it holds one (the snapshot's
    /// point, after the step).
    pub fn point(&self, world: &PhysicsWorld) -> Vec3 {
        self.on
            .and_then(|o| pose(world, o.body).map(|(p, r)| p + r * o.local))
            .unwrap_or(self.at)
    }

    /// Where its first stretch starts looking for what comes between: off the face it holds
    /// on the world, or on the thing it holds (a thing is not the static world).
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

    /// The line a press latches where the wand's ray met `hit` at `at`, looking along `look`
    /// from `eye`, nothing there it could take (`body` is what it met, a vehicle's chassis for
    /// any piece still on it): the world, as D-50 says, or a thing too heavy to lift (D-56),
    /// held at that point in its own frame; of the server's kind (D-58).
    pub(crate) fn line_to(
        &self,
        hit: &oxijolt::RayCastHit,
        body: BodyId,
        eye: Vec3,
        at: Vec3,
        look: Vec3,
        mass: f32,
    ) -> Option<Line> {
        let mut line = Line::new(eye, at, crate::BEAM_REACH);
        line.kind = self.line_kind;
        let dynamic = self
            .world
            .body(body)
            .is_ok_and(|b| b.motion_type() == MotionType::Dynamic);
        if !dynamic {
            line.out = Vec3::from(hit.normal);
            return self.anchors(hit, at, look).then_some(line);
        }
        let heavy = self.lift_mass(body);
        if heavy <= BEAM_MOST {
            return None;
        }
        let (pos, rot) = pose(&self.world, body)?;
        let com = self
            .vehs
            .iter()
            .find(|v| v.built.chassis == body)
            .map_or(Vec3::ZERO, |v| Vec3::from(v.file.chassis.centre_of_mass));
        let local = rot.inverse() * (at - pos);
        line.moving = self.point_speed(body, at, com, pos, rot);
        line.on = Some(On {
            body,
            local,
            com,
            yours: heavy / (heavy + mass),
        });
        Some(line)
    }

    /// How fast the point `at` of `body` goes (its centre of mass at `com` in its frame, its
    /// pose `pos`, `rot`).
    fn point_speed(&self, body: BodyId, at: Vec3, com: Vec3, pos: Vec3, rot: Quat) -> Vec3 {
        self.world.body(body).map_or(Vec3::ZERO, |b| {
            Vec3::from(b.linear_velocity())
                + Vec3::from(b.angular_velocity()).cross(at - (pos + rot * com))
        })
    }

    /// Player `k`'s line before it pulls: on a thing (D-56), where it holds now and how fast
    /// that point goes, let go if the thing is gone or was put somewhere else (`JUMPED`); a
    /// rope bent and unbent round the world's corners (D-58).
    pub(crate) fn follow_line(&mut self, k: usize) {
        let Some(mut line) = self.players[k].line else {
            return;
        };
        if let Some(on) = line.on {
            let Some((pos, rot)) = pose(&self.world, on.body) else {
                self.players[k].line = None;
                return;
            };
            let at = pos + rot * on.local;
            let moving = self.point_speed(on.body, at, on.com, pos, rot);
            if (at - line.at - moving * crate::DT).length() > JUMPED {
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

    #[test]
    fn on_a_moving_thing_the_rod_and_the_snag_go_by_its_point() {
        // where it holds going +x at 20 m/s, 3 m above a hand at its length
        let line = Line {
            len: 3.0,
            moving: Vec3::X * 20.0,
            ..Line::new(Vec3::ZERO, Vec3::new(0.0, 5.0, 0.0), 30.0)
        };
        let hand = Vec3::Y * 2.0;
        // going with it: the rod does nothing; standing still: along the line, nothing either
        // (the point's speed is across it)
        assert!(line.rod(hand, Vec3::X * 20.0).length() < 1e-5);
        assert!(line.rod(hand, Vec3::ZERO).length() < 1e-5);
        // 11 m off and both going off the same way at 20 m/s: it holds; you at rest while it
        // goes off: you go away from it at 20 m/s, and it lets go
        let away = Line {
            moving: Vec3::NEG_Y * 20.0,
            ..line
        };
        let far = Vec3::new(0.0, 16.0, 0.0);
        assert!(away.holds(far, Vec3::NEG_Y * 20.0, 6.0));
        let off = Line {
            moving: Vec3::Y * 20.0,
            ..line
        };
        assert!(!off.holds(Vec3::new(0.0, -6.0, 0.0), Vec3::ZERO, 6.0));
        // the thing's pull back: what the rod gives you, the other way, by your mass; your
        // share of it is the thing's mass over both
        let mut world = lab::world::new_world(1).expect("a world");
        let body = world
            .create_body(
                &oxijolt::Shape::new_sphere(0.5).expect("a ball"),
                &oxijolt::BodySettings::new_dynamic(),
            )
            .expect("a body");
        let mut on = off;
        on.on = Some(On {
            body,
            local: Vec3::ZERO,
            com: Vec3::ZERO,
            yours: 0.75,
        });
        let hand = Vec3::new(0.0, -6.0, 0.0);
        let mine = on.rod(hand, Vec3::ZERO);
        let whole = off.rod(hand, Vec3::ZERO);
        assert!((mine - whole * 0.75).length() < 1e-5, "{mine} {whole}");
        let (_, at, back) = on.tug(hand, Vec3::ZERO, 80.0).expect("a tug");
        assert_eq!(at, on.at);
        assert!((back + mine * 80.0).length() < 1e-4);
    }
}

/// The line in the game: latched by the wand's press, reeled by the wheel, let go with the
/// button (D-50).
#[cfg(test)]
mod in_game {
    use super::{GRAVITY, Kind, Line};
    use crate::{BEAM_REACH, Game, HEIGHT, PLAYER_GRAVITY, Tool, pose, v3};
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
        g.players[0].wand = Some(Tool::Beam);
        g.players[0].slot = 3;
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

    /// The left button let go a tick, then pressed looking at `yaw`, `pitch`: the line it
    /// latched.
    fn press(g: &mut Game, yaw: f32, pitch: f32) -> Option<Line> {
        g.players[0].input.grab = false;
        g.step();
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = pitch;
        g.players[0].input.grab = true;
        g.step();
        g.players[0].line
    }

    /// Where a snapshot's lines section ends: before the shapes section (D-58), whose length
    /// is the snapshot's last two bytes, and those two.
    fn lines_end(snap: &[u8]) -> usize {
        let n = snap.len();
        n - 2 - u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize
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
        g.players[0].input.grab = false;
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
        g.players[0].input.grab = false;
        g.step();
        aim(&mut g, anchor);
        g.players[0].input.grab = true;
        g.step();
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
        g.players[0].input.grab = false;
        g.step();
        aim(&mut g, at);
        g.players[0].input.grab = true;
        g.step();
        let (held, line) = (g.players[0].held == Some(body), g.players[0].line);
        // holding it, the wall under the crosshair
        g.players[0].input.pitch = 0.3;
        let mut lined = false;
        for _ in 0..30 {
            g.step();
            lined |= g.players[0].line.is_some();
        }
        let still = g.players[0].held == Some(body);
        // let go, the crate falls, and press at the wall over it
        g.players[0].input.grab = false;
        for _ in 0..60 {
            g.step();
        }
        let yaw = g.players[0].input.yaw;
        let after = press(&mut g, yaw, 0.3);
        eprintln!(
            "LINE a crate before a wall: taken {held}, a line {}; held and the wall looked at 0.5 s: a line {lined}, still held {still}; let go and pressed at the wall: a line {:?}",
            line.is_some(),
            after.map(|l| l.len)
        );
        assert!(held && line.is_none());
        assert!(!lined && still);
        assert!(after.is_some());
    }

    /// A thing too heavy for the wand to lift catches the line (D-56).
    mod heavy {
        use super::{aim, feet, line_sent, wand_world};
        use crate::{BEAM_MOST, Game, Mode, pose, tune, v3};
        use glam::Vec3;
        use gmat::vehicle;
        use lab::motion::repo_root;
        use lab::world::DT;
        use oxijolt::{BodySettings, GroundState, Shape};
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

        /// A press at `at` (let go a tick first): the line it latched, and whether the wand
        /// took something instead.
        fn press_at(g: &mut Game, at: Vec3) -> (Option<super::Line>, bool) {
            g.players[0].input.grab = false;
            g.step();
            aim(g, at);
            g.players[0].input.grab = true;
            g.step();
            let p = &g.players[0];
            (p.line, p.held.is_some() || p.grip.is_some())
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
        fn a_thing_too_heavy_to_lift_catches_the_line() {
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
            g.spawn_spider(
                floor + Vec3::new(14.0, 0.0, 0.0),
                -std::f32::consts::FRAC_PI_2,
            )
            .expect("a spider");
            g.spiders[0].told = Some((Vec3::NEG_X, 0.0));
            let torso = g.spiders[0].spider.torso;
            masses.push(("spider", g.lift_mass(torso)));
            let own = g
                .world
                .body(torso)
                .ok()
                .and_then(|b| b.mass())
                .unwrap_or(0.0);
            eprintln!(
                "LINE heavy: what the wand would lift (kg): {}; the spider's body alone {own:.0}",
                masses
                    .iter()
                    .map(|(m, kg)| format!("{m} {kg:.0}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let beam_cars_light = g.beams.iter().all(|b| b.body.mass() <= BEAM_MOST);
            // side on, 9 to 12 m south: a press at each one's middle
            let mut said = Vec::new();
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
                let (line, took) = press_at(&mut g, m);
                let on = line.and_then(|l| l.on).map(|o| o.body == chassis);
                said.push(format!(
                    "{model}: taken {took}, a line {} m long on its chassis {on:?}, your share {:.3}",
                    line.map_or(f32::NAN, |l| l.len),
                    line.and_then(|l| l.on).map_or(f32::NAN, |o| o.yours)
                ));
                caught.push((model, took, on == Some(true)));
                let_go(&mut g);
            }
            for _ in 0..30 {
                g.step();
            }
            let (t, _) = pose(&g.world, torso).expect("the spider");
            let (line, took) = press_at(&mut g, t);
            let parts: Vec<_> = [g.spiders[0].spider.torso, g.spiders[0].spider.abdomen]
                .into_iter()
                .chain(g.spiders[0].spider.segments.iter().copied())
                .collect();
            let on_spider = line
                .and_then(|l| l.on)
                .is_some_and(|o| parts.contains(&o.body));
            said.push(format!(
                "the spider: taken {took}, a line {} m long on it {on_spider}",
                line.map_or(f32::NAN, |l| l.len)
            ));
            // a leg off it (D-57): the leg is what came off, the spider what is left
            let_go(&mut g);
            assert!(g.sever_leg(0, 0, 0, Vec3::ZERO, None), "no leg off");
            let off = g.spiders[0].spider.segments[0];
            let (leg, rest) = (g.lift_mass(off), g.lift_mass(torso));
            said.push(format!(
                "a leg off it: the leg {leg:.0} kg, the spider {rest:.0} kg"
            ));
            eprintln!("LINE heavy, a press at each: {}", said.join("; "));
            assert!(
                beam_cars_light,
                "a beam car over the wand's lift: give it a line"
            );
            assert!(caught.iter().any(|c| c.0 == "sedan" && c.1 && !c.2));
            assert!(
                caught
                    .iter()
                    .filter(|c| c.0 != "sedan")
                    .all(|c| !c.1 && c.2)
            );
            assert!(on_spider && !took);
            assert!(leg < BEAM_MOST && rest > BEAM_MOST && leg + rest > 1990.0);
        }

        /// A long floor of its own 300 m up (40 m across, 2 km along z), `model` on it at its
        /// south end facing north, player 1 at its wheel and player 0 on foot with the wand out
        /// `behind` m behind its tail: (the game, its slot, where its tail is).
        fn truck_world(model: &str, behind: f32) -> (Game, usize, Vec3) {
            truck_world_as(model, behind, super::Kind::default())
        }

        /// The same, the server's line `kind` (D-58).
        pub(super) fn truck_world_as(
            model: &str,
            behind: f32,
            kind: super::Kind,
        ) -> (Game, usize, Vec3) {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            g.line_kind = kind;
            for _ in 0..2 {
                let (tx, _rx) = mpsc::channel();
                std::mem::forget(_rx);
                g.join(tx);
            }
            g.players[0].wand = Some(crate::Tool::Beam);
            g.players[0].slot = 3;
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(20.0, 0.5, 1000.0)).expect("a box"),
                    &BodySettings::new_static()
                        .position(oxijolt::RVec3::new(0.0, 299.5, 0.0))
                        .friction(0.9),
                )
                .expect("a floor");
            let slot = place(&mut g, model, Vec3::new(0.0, 300.02, -950.0), 0.0);
            g.enter_vehicle(1, slot).expect("a driver");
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

        /// How you started on the line as the truck set off.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub(super) enum Start {
            /// Still, no keys.
            Standing,
            /// Running after it, W and Shift held.
            Running,
            /// Let go 3 m up behind it, the line taken in the air.
            Air,
        }

        /// What a drive-off did.
        pub(super) struct Off {
            /// Seconds to `kmh` from setting off (none if never).
            pub(super) to_speed: Option<f32>,
            /// Whether the line held to the end; if not, when it let go (s) and the truck's
            /// speed then (km/h).
            pub(super) let_go: Option<(f32, f32)>,
            /// Your speed and the truck's at the end (km/h), the most the line stretched past
            /// its length (m), the share of the time on the ground once it was moving, your
            /// feet's highest over the floor (m), and whether you were still on foot.
            pub(super) you: f32,
            pub(super) truck: f32,
            pub(super) stretch: f32,
            pub(super) ground: f32,
            pub(super) top: f32,
            pub(super) on_foot: bool,
            /// The truck's fastest (km/h).
            pub(super) fastest: f32,
        }

        /// `model` floored from rest to `kmh` and held there 4 s (at most 40 s in all), you
        /// on its line from `start` (none: the truck alone).
        fn drive_off(model: &str, kmh: f32, start: Option<Start>) -> Off {
            drive_off_as(model, kmh, start, super::Kind::default())
        }

        /// The same, the server's line `kind` (D-58).
        pub(super) fn drive_off_as(
            model: &str,
            kmh: f32,
            start: Option<Start>,
            kind: super::Kind,
        ) -> Off {
            let (mut g, slot, tail) = truck_world_as(model, 6.0, kind);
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
                let (line, _) = press_at(&mut g, tail);
                assert!(line.and_then(|l| l.on).is_some(), "no line on the {model}");
            }
            if !g.vehs[slot].file.engine.electric || g.vehs[slot].gear == 0 {
                g.set_gear(slot, 1);
            }
            let (mut to_speed, mut held_for, mut let_go) = (None, 0usize, None);
            let (mut stretch, mut moving, mut grounded, mut top) = (0.0f32, 0usize, 0usize, 0.0f32);
            let (mut truck, mut fastest) = (0.0, 0.0f32);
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
                if let Some(l) = g.players[0].line {
                    let hand = f + Vec3::Y * (crate::HEIGHT - 0.18);
                    stretch = stretch.max(hand.distance(l.at) - l.len);
                } else if let_go.is_none() {
                    let_go = Some((secs, truck));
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
                Mode::Walk => g.players[0].vel.with_y(0.0).length() * 3.6,
                _ => f32::NAN,
            };
            Off {
                to_speed,
                let_go,
                you,
                truck,
                stretch,
                ground: grounded as f32 / moving.max(1) as f32,
                top,
                on_foot: matches!(g.players[0].mode, Mode::Walk),
                fastest,
            }
        }

        fn drive_offs(model: &str) {
            let mut lines = Vec::new();
            for kmh in [30.0, 60.0, 100.0] {
                let alone = drive_off(model, kmh, None);
                lines.push(format!(
                    "LINE drive-off {model} to {kmh} km/h alone: there in {}, at most {:.1} km/h",
                    alone
                        .to_speed
                        .map_or("never (40 s)".into(), |t| format!("{t:.1} s")),
                    alone.fastest
                ));
                for start in [Start::Standing, Start::Running, Start::Air] {
                    let r = drive_off(model, kmh, Some(start));
                    lines.push(format!(
                        "LINE drive-off {model} to {kmh} km/h, you {start:?}: it got there in {} (at most {:.1} km/h); the line {}; at the end you {:.1} km/h, it {:.1}; stretched at most {:.2} m past its length; on the ground {:.0}% of the time it moved; your feet at most {:.2} m up; on foot {}",
                        r.to_speed.map_or("never (40 s)".into(), |t| format!("{t:.1} s")),
                        r.fastest,
                        r.let_go.map_or("held".into(), |(t, v)| format!(
                            "let go at {t:.2} s, it at {v:.1} km/h"
                        )),
                        r.you,
                        r.truck,
                        r.stretch,
                        r.ground * 100.0,
                        r.top,
                        r.on_foot
                    ));
                }
            }
            for l in &lines {
                eprintln!("{l}");
            }
        }

        #[test]
        #[ignore = "slow: twelve drives of up to 40 s; cargo test drives_off -- --ignored --nocapture"]
        fn the_dually_drives_off_with_you_on_its_line() {
            drive_offs("dually");
        }

        #[test]
        #[ignore = "slow: twelve drives of up to 40 s; cargo test drives_off -- --ignored --nocapture"]
        fn the_cyber_truck_drives_off_with_you_on_its_line() {
            drive_offs("cyber");
        }

        /// The cyber truck driving off to 60 km/h with you standing on its line: it drags you
        /// along the ground, going as fast as it goes.
        #[test]
        fn a_truck_driving_off_drags_you() {
            let r = drive_off("cyber", 60.0, Some(Start::Standing));
            eprintln!(
                "LINE the cyber truck off to 60 km/h, you standing: there in {:?} s; let go {:?}; at the end you {:.1} km/h, it {:.1}; on the ground {:.0}% of the time it moved",
                r.to_speed,
                r.let_go,
                r.you,
                r.truck,
                r.ground * 100.0
            );
            assert!(r.to_speed.is_some() && r.let_go.is_none() && r.on_foot);
            assert!((r.you - r.truck).abs() < 2.0 && r.ground > 0.9);
        }

        /// Newton's third law: a line on the dually standing in neutral, no brake, reeled in
        /// 10 notches over 0.67 s: how far it rolls toward you in 3 s, against the same left
        /// alone.
        #[test]
        fn what_pulls_you_pulls_it_back() {
            let mut rolled = Vec::new();
            for pull in [false, true] {
                let (mut g, slot, tail) = truck_world("dually", 8.0);
                g.set_gear(slot, 0);
                let chassis = g.vehs[slot].built.chassis;
                let z0 = pose(&g.world, chassis).expect("it").0.z;
                if pull {
                    let (line, _) = press_at(&mut g, tail);
                    assert!(line.is_some());
                }
                let (mut fastest, mut you) = (0.0f32, 0.0f32);
                let f0 = feet(&g);
                for t in 0..180 {
                    if pull && t < 40 && t % 4 == 0 {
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
                }
                let z1 = pose(&g.world, chassis).expect("it").0.z;
                rolled.push((z0 - z1, fastest, you));
            }
            eprintln!(
                "LINE third law: the dually in neutral, 10 notches in on a line to its tail: it rolled {:.3} m toward you in 3 s, at most {:.3} m/s (left alone {:.3} m, {:.3} m/s); you went {:.2} m toward it",
                rolled[1].0, rolled[1].1, rolled[0].0, rolled[0].1, rolled[1].2
            );
            assert!(rolled[1].0 > rolled[0].0 + 0.01, "the truck felt nothing");
        }

        /// A line on a truck lets go as any line does: the button, another tool, a car; and the
        /// truck taken out of the world; on the spider, the spider put somewhere else. While it
        /// holds, every snapshot has where it holds now.
        #[test]
        fn a_line_on_a_thing_lets_go_as_any_line_does() {
            let (mut g, slot, tail) = truck_world("dually", 6.0);
            let chassis = g.vehs[slot].built.chassis;
            let mut gone = Vec::new();
            // the snapshot's point goes with the truck
            let (line, _) = press_at(&mut g, tail);
            let at0 = line.expect("a line").at;
            g.set_gear(slot, 1);
            for _ in 0..60 {
                drive(&mut g, slot, 20.0);
                g.step();
            }
            let id = g.players[0].id as u16;
            let now = g.players[0].line.expect("held").point(&g.world);
            let (pos, rot) = pose(&g.world, chassis).expect("it");
            let local = g.players[0].line.and_then(|l| l.on).expect("on it").local;
            let sent = line_sent(&g.snapshot(true));
            eprintln!(
                "LINE on a truck driven 1 s: the snapshot's point {:?}, the truck's point now {:?} ({:.2} m from where it took hold)",
                sent.map(|s| s.1),
                pos + rot * local,
                now.distance(at0)
            );
            assert_eq!(sent.map(|s| s.0), Some(id));
            assert!(sent.is_some_and(|s| s.1.distance(pos + rot * local) < 1e-3));
            assert!(now.distance(at0) > 1.0, "the point stayed");
            g.players[1].input.f = -1.0;
            for _ in 0..120 {
                g.step();
            }
            g.players[1].input.f = 0.0;
            let tail_now = |g: &Game| {
                let (_, r) = pose(&g.world, chassis).expect("it");
                middle(g, slot) - r * Vec3::Z * 2.0
            };
            // the button
            let t = tail_now(&g);
            press_at(&mut g, t);
            g.players[0].input.grab = false;
            g.step();
            gone.push(("the button let go", g.players[0].line.is_none()));
            // another tool
            let t = tail_now(&g);
            press_at(&mut g, t);
            g.players[0].input.slot = 1;
            g.step();
            gone.push(("the hands taken", g.players[0].line.is_none()));
            g.players[0].input.slot = 3;
            g.step();
            // the truck taken out of the world
            let t = tail_now(&g);
            let held = press_at(&mut g, t).0.is_some();
            // (out of it first: a car is taken out with nobody in it)
            g.exit_vehicle(1);
            g.step();
            g.despawn_vehicle(slot);
            g.step();
            gone.push(("the truck taken out", held && g.players[0].line.is_none()));
            // the spider, put 50 m off
            let f = feet(&g);
            g.spawn_spider(f + Vec3::new(0.0, 0.0, 8.0), std::f32::consts::PI)
                .expect("a spider");
            let i = g.spiders.len() - 1;
            g.spiders[i].told = Some((Vec3::Z, 0.0));
            for _ in 0..30 {
                g.step();
            }
            let torso = g.spiders[i].spider.torso;
            let t = pose(&g.world, torso).expect("it").0;
            let held = press_at(&mut g, t).0.is_some();
            for _ in 0..30 {
                g.step();
            }
            let held_on = g.players[0].line.is_some();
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
                held && held_on && g.players[0].line.is_none(),
            ));
            // into a car
            let car = place(&mut g, "cyber", f + Vec3::new(4.0, 0.0, 0.0), 0.0);
            for _ in 0..30 {
                g.step();
            }
            let c = middle(&g, car);
            let held = press_at(&mut g, c).0.is_some();
            g.enter_vehicle(0, car).expect("in");
            g.step();
            gone.push(("getting into it", held && g.players[0].line.is_none()));
            eprintln!(
                "LINE on a thing, let go by: {}",
                gone.iter()
                    .map(|(w, ok)| format!("{w} {ok}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            assert!(gone.iter().all(|g| g.1), "{gone:?}");
        }
    }

    /// The line as a rope or the hybrid against the rod (D-58).
    mod kinds {
        use super::heavy::{Start, drive_off_as};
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
                p.input.grab = true;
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
            g.players[0].input.grab = false;
            g.step();
            aim(&mut g, anchor);
            g.players[0].input.grab = true;
            g.step();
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

        /// D-50's table for each kind, the line slack under a ceiling, and a truck driving
        /// off with you on it.
        #[test]
        #[ignore = "slow: D-50's scenes three times and four drives; cargo test three_ways -- --ignored --nocapture"]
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
                for model in ["cyber", "dually"] {
                    let r = drive_off_as(model, 60.0, Some(Start::Standing), kind);
                    eprintln!(
                        "LINE {kind:?} {model} off to 60 km/h, you standing: there in {:?} s (at most {:.1} km/h); let go {:?}; at the end you {:.1} km/h, it {:.1}; stretched at most {:.2} m; on the ground {:.0}%",
                        r.to_speed,
                        r.fastest,
                        r.let_go,
                        r.you,
                        r.truck,
                        r.stretch,
                        r.ground * 100.0
                    );
                }
            }
        }
    }
}
