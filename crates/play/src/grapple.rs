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
//! The line holds the world as it is: what it holds is static, so nothing pulls back.

use glam::Vec3;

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

/// A line latched to the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Where it holds.
    pub at: Vec3,
    /// Its length, m.
    pub len: f32,
}

/// Whether a press looking along `look` at a static surface facing `normal` takes a line:
/// walls and ceilings do; a floor (facing more up than sideways) only looked at within
/// `FLOOR_LOOK` of straight down.
pub fn takes(normal: Vec3, look: Vec3) -> bool {
    normal.y <= 0.5 || -look.normalize_or_zero().y >= FLOOR_LOOK.to_radians().cos()
}

impl Line {
    /// A line from a hand at `hand` to `at`, as long as it is.
    pub fn new(hand: Vec3, at: Vec3, longest: f32) -> Self {
        Line {
            at,
            len: hand.distance(at).clamp(SHORTEST, longest),
        }
    }

    /// Reels it `by` m (out positive), between `SHORTEST` and `longest`.
    pub fn reel(&mut self, by: f32, longest: f32) {
        self.len = (self.len + by).clamp(SHORTEST, longest);
    }

    /// Whether it still holds with the hand at `hand` going at `vel`: not stretched more than
    /// `snag` past its length, or not going away from where it holds faster than `SNAG_AWAY`.
    pub fn holds(&self, hand: Vec3, vel: Vec3, snag: f32) -> bool {
        let to = self.at - hand;
        to.length() <= self.len + snag || vel.dot(to.normalize_or_zero()) >= -SNAG_AWAY
    }

    /// Your velocity `vel` after the rod's pull for a tick of `dt`, the hand at `hand`; `wish`
    /// (horizontal, at most 1 long) is the way the keys push, felt only `airborne`.
    pub fn pull(&self, hand: Vec3, vel: Vec3, wish: Vec3, airborne: bool, dt: f32) -> Vec3 {
        let to = self.at - hand;
        let dist = to.length();
        let mut vel = vel;
        if dist > 0.01 {
            let dir = to / dist;
            let want = ((dist - self.len) * SEEK).clamp(-PUSH_MOST, PULL_MOST);
            vel += dir * ((want - vel.dot(dir)) * TAKE);
        }
        if airborne {
            vel += wish.with_y(0.0).clamp_length_max(1.0) * STEER * dt;
        }
        vel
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
            at: Vec3::new(0.0, 5.0, 0.0),
            len: 3.0,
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
    use super::{GRAVITY, Line};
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
        let mut g = Game::new(1987, &repo_root()).expect("a game");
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

    /// A snapshot's one line (its last section: a count, then the player and where it holds,
    /// 14 bytes each), if it has one.
    fn line_sent(snap: &[u8]) -> Option<(u16, Vec3)> {
        let at = snap.len().checked_sub(14)?;
        (snap[at - 1] == 1).then(|| {
            let f = |o: usize| f32::from_le_bytes(snap[o..o + 4].try_into().unwrap());
            (
                u16::from_le_bytes([snap[at], snap[at + 1]]),
                Vec3::new(f(at + 2), f(at + 6), f(at + 10)),
            )
        })
    }

    #[test]
    fn a_line_to_the_floor_reeled_out_launches_you() {
        let (mut g, floor) = wand_world(&[]);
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
        let len = g.players[0].line.map_or(f32::NAN, |l| l.len);
        eprintln!(
            "LINE floor: {len0:.2} m, 10 notches out over 0.67 s to {len:.2} m: the feet {at_1s:.2} m up at 1 s, at most {top:.2} m at {:.2} s; over 1 m up {:.2} s of 6",
            top_t as f32 * DT,
            up_for as f32 * DT
        );
        assert!(top > 4.0, "the floor line lifted you {top:.2} m");
    }

    /// Under a ceiling 7 m up, a line latched straight up and reeled in 6 notches (one every 4
    /// ticks), then held 4 s: (the line's length at the press, the feet's height when they
    /// first passed 3 m and when, the feet's height at the end); the game, and the floor.
    fn ceiling_hang() -> ((f32, f32, f32, f32), Game, Vec3) {
        let ceiling = 7.0;
        let (mut g, floor) = wand_world(&[(
            Vec3::new(-6.0, ceiling, -6.0),
            Vec3::new(6.0, ceiling + 0.3, 6.0),
        )]);
        let yaw = g.players[0].input.yaw;
        let len0 = press(&mut g, yaw, 1.5).expect("a line to the ceiling").len;
        let mut first = None;
        for t in 0..240 {
            if t < 24 && t % 4 == 0 {
                g.players[0].input.reel = -1.0;
            }
            g.step();
            let h = feet(&g).y - floor.y;
            if first.is_none() && h > 3.0 {
                first = Some((t + 1) as f32 * DT);
            }
        }
        let hang = feet(&g).y - floor.y;
        let first = first.unwrap_or(f32::NAN);
        ((len0, 3.0, first, hang), g, floor)
    }

    #[test]
    fn a_line_to_a_ceiling_reeled_in_lifts_you() {
        let ((len0, _, first, hang), g, _) = ceiling_hang();
        let len = g.players[0].line.map_or(f32::NAN, |l| l.len);
        eprintln!(
            "LINE ceiling 7 m up: {len0:.2} m, 6 notches in over 0.4 s to {len:.2} m: the feet 3 m up at {first:.2} s, hanging {hang:.2} m up after 4 s"
        );
        assert!(hang > 3.0, "hanging {hang:.2} m up");
    }

    #[test]
    fn letting_go_mid_air_drops_the_line_at_once() {
        let ((_, _, _, h0), mut g, floor) = ceiling_hang();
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
        assert_eq!(g.snapshot(true).last(), Some(&0), "still sent");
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
    fn wall_swing(pump: bool) -> Swing {
        let (mut g, floor) =
            wand_world(&[(Vec3::new(-25.0, 0.0, 2.3), Vec3::new(25.0, 15.0, 2.6))]);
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
        let (free, pumped) = (wall_swing(false), wall_swing(true));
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
}
