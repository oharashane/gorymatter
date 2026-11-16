//! The robot rival on the race track (D-173; the owner, 2026-11-14: "a Trump-robot opponent to
//! race on the track (same car as you by default or chosen; easy/medium/hard)", and of the
//! defaults put to him: a board at the pit where you start it, easy, medium or hard, the same car
//! as yours; "the robots are excellent drivers"; lap records as they are).
//!
//! - **The board** by the pit lane (`BOARD_X`, its face `BOARD_IN` m inside the lane's inner line,
//!   between two of the bridge's piers, out of every car's way: `tests::rival`'s sweep): a lit
//!   screen on two posts, a static body. E at it, on foot looking at it or from a car beside it
//!   looking at it (as at a help point), picks the level: the first E easy, each E after the next
//!   one round (easy, medium, hard, easy), and `COMMIT` s after the last E the race is set: the
//!   robot's car is made in the grid's second box, beside the pole, in the model you sit in (on
//!   foot, or in something it cannot drive, a sedan; on foot a sedan is made for you in the pole
//!   box too and you are put at its wheel), in gold (silver if yours is gold).
//! - **The start**: once you stand still in a grid box behind the line the race's count begins as
//!   the start switch's does (D-136: 5 s, the gantry's five reds, out: go); whoever stands on the
//!   grid at the go is entered, the robot with them. `ROBOT_LAPS` laps unless the lap buttons by
//!   the start switch set another number (`Race::next_laps`). Nobody in a grid box within
//!   `GRID_WAIT` s, the robot gives up and its car goes.
//! - **The robot drives** its car through the car's own controls, as a player's keys do
//!   (`auto_command`, D-143): the wheel by pure pursuit along a racing line measured from the
//!   track's edges (`Line::measure`: the outer edge down the straights, the widest arc round each
//!   corner that touches its inner edge at the corner's middle), the turning rate that asks held
//!   against what the car really turns (its tyres' slip made up as it drives); the pedals to a
//!   speed the line's bends allow at its level's share of the car's grip, each corner at one
//!   speed, met by braking at its level's rate (`Line::speeds`), its tyres' grip shared between
//!   the bend and the pedals; the gears by its revs. Cars and people on its line ahead it passes
//!   or follows (`Game::traffic`); it may bump. Easy now and then takes a corner too fast and
//!   runs wide.
//!   An electric's battery is watched: short of what it needs for the laps left, it pulls into the
//!   pit lane at the line before, charges at a free post (D-167) and goes on.
//! - **Its pace** (1 its best: its share of the car's grip, its braking and its gas in proportion)
//!   is set by the car's lap record (D-157) where there is one: hard about the record or a little
//!   faster, medium 7% slower, easy 19% slower (`Level::of_record`); else, or where its best is
//!   slower than hard's target, by its own best in the car (`Level::of_best`: hard its best,
//!   medium 8% slower, easy 20%); never faster than its best. After each lap it moves its pace toward its lap's target by `TIME_PER_PACE`, the
//!   measured share a lap grows by for each unit of pace lost (`rival_paced`), and what each lap
//!   says its best would be is kept for its next race in the car.
//! - **The race** is the track's race (D-136): its count, lights, laps, timing tower, photo finish
//!   and `race_line`; the robot is an entrant by `ROBOT_ID` with a lap run of its own
//!   (`laps::Run`), named `ROBOT_NAME`, and its laps go on no records board (`lap_done` credits
//!   nobody). A crash (its engine cut, its car on its side, burnt out or gone, or stuck
//!   `STUCK_OUT` s) ends its race; leaving the track (off its surface and run-offs and the pits for
//!   `OFF_OUT` s) ends a player's. The board says who won and the times.

use super::*;
use crate::autodrive::Command;
use crate::race::Phase;
use glam::Vec2;
use screen::{COLS, LINES, Row, fit, ink};
use std::sync::Arc;

/// The race's id for the robot: no player has it (players are numbered up from one).
pub(crate) const ROBOT_ID: u32 = u32::MAX - 1;
/// Its name on the boards.
pub(crate) const ROBOT_NAME: &str = "ROBOT";
/// A robot race's laps unless the lap buttons say otherwise: one (the owner, 2026-11-15: "i think
/// one lap is enough for the race for now, we can add extra laps later"; three before).
pub(crate) const ROBOT_LAPS: u32 = 1;
/// After the last E at the board the race is set this long after (s).
pub(crate) const COMMIT: f32 = 4.0;
/// Waiting for the challenger in a grid box this long at most (s).
pub(crate) const GRID_WAIT: f32 = 90.0;
/// A car stands in a grid box going slower than this (m/s).
const STILL: f32 = 1.0;
/// The robot is out once stuck (wanting to go, not going) this long (s); a player once off the
/// track this long (s).
pub(crate) const STUCK_OUT: f32 = 8.0;
pub(crate) const OFF_OUT: f32 = 2.0;
/// After its race the robot's car stands this long (s), then goes (a car someone took stays).
const GONE_AFTER: f32 = 12.0;

/// The board: along the pit lane (x, m), its face this far inside the lane's inner line (the pit
/// boxes' front, m), the screen's size (m: 40 by 20 cells, as every screen), its bottom's height,
/// its frame's border, how thick the frame is, its posts' side (m).
pub(crate) const BOARD_X: f32 = -70.0;
pub(crate) const BOARD_IN: f32 = 0.8;
pub(crate) const SCREEN_WH: [f32; 2] = [3.2, 2.4];
const SCREEN_UP: f32 = 1.3;
const FRAME: f32 = 0.15;
const FRAME_THICK: f32 = 0.2;
const POST: f32 = 0.22;
/// E at the board from a car: its middle within this of the board's (m), looking to the side at
/// it as at a door (`ignition::DOOR_FROM`).
const SEAT_REACH: f32 = 8.0;
/// The town's light the board's screen is lit by: the nearest within this (m; the lamps under
/// the bridge's deck by its piers).
const LIGHT_NEAR: f32 = 30.0;

/// How hard the robot drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    Easy,
    Medium,
    Hard,
}

/// The robot's driving at a pace (1 its best): the share of the car's grip it asks round a bend,
/// the braking it plans with (m/s²) and the most of the gas it gives, all in proportion to it (at
/// its best 0.75, 6 m/s² and all of it).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Style {
    pub(crate) grip: f32,
    pub(crate) brake: f32,
    pub(crate) gas: f32,
    /// The fastest it goes anywhere (m/s): the roadster's thrusters push past what its gas
    /// gives, so its pace holds its speed down the straights too (D-173's addition).
    pub(crate) top: f32,
}

/// Its driving at its best: the share of the car's grip, its braking (m/s²), the gas, its top
/// speed (m/s).
const BEST: [f32; 4] = [0.75, 6.0, 1.0, 120.0];
/// A lap is this share longer for each unit of pace below its best (measured: at 0.84 of it the
/// laps of the sedan, the roadster and the cyber truck were 6.7, 8.9 and 8.2% longer, at 0.70 16.6,
/// 18.4 and 16.7%), and the slowest pace it drives at.
pub(crate) const TIME_PER_PACE: f32 = 0.55;
const SLOWEST: f32 = 0.2;
/// A lap from a standstill is this much longer than a flying one, as what its laps say of its
/// best has it.
const STANDING: f32 = 1.05;
/// What its laps take against what its plan of speeds says they would (its car's acceleration is
/// not in the plan), before it has driven a stretch in the car (`Rival::ratio`); how much a
/// stretch moves what it has learnt.
const RATIO_GUESS: f32 = 1.1;
const RATIO_LEARN: f32 = 0.4;
/// The most its pace moves at one look round the lap.
const PACE_SWING: f32 = 0.15;

/// The seconds its plan of `speeds` gives from point `from` of `line` round to `to` (the whole lap
/// when they are one).
fn plan_secs(line: &Line, speeds: &[f32], from: usize, to: usize) -> f32 {
    let n = line.len().min(speeds.len());
    if n == 0 {
        return 0.0;
    }
    let count = match (to + n - from % n) % n {
        0 => n,
        c => c,
    };
    (0..count)
        .map(|j| line.step / speeds[(from + j) % n].max(3.0))
        .sum()
}

/// The slowest pace whose plan of speeds (its car's grip `base`, what its fans press it down by
/// `down`) takes no more than `secs` from point `from` of `line` round to `to`; none if its best
/// takes longer.
fn pace_for(line: &Line, base: f32, down: f32, from: usize, to: usize, secs: f32) -> Option<f32> {
    let takes = |pace: f32| {
        let st = style(pace);
        plan_secs(
            line,
            &line.speeds(base * st.grip * down, st.brake, st.top),
            from,
            to,
        )
    };
    if takes(1.0) > secs {
        return None;
    }
    let (mut lo, mut hi) = (SLOWEST, 1.0f32);
    if takes(lo) <= secs {
        return Some(lo);
    }
    for _ in 0..14 {
        let mid = (lo + hi) / 2.0;
        if takes(mid) > secs {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(hi)
}

pub(crate) fn style(pace: f32) -> Style {
    Style {
        grip: BEST[0] * pace,
        brake: BEST[1] * pace,
        gas: BEST[2] * pace,
        top: BEST[3] * pace,
    }
}

impl Level {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Level::Easy => "EASY",
            Level::Medium => "MEDIUM",
            Level::Hard => "HARD",
        }
    }

    fn next(self) -> Level {
        match self {
            Level::Easy => Level::Medium,
            Level::Medium => Level::Hard,
            Level::Hard => Level::Easy,
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Level> {
        match s.to_ascii_lowercase().as_str() {
            "easy" => Some(Level::Easy),
            "medium" => Some(Level::Medium),
            "hard" => Some(Level::Hard),
            _ => None,
        }
    }

    /// Its lap against the car's lap record (D-157), as a share of it: hard 6% under it (the
    /// owner, 2026-11-15, of hard beating his record by 2%: "i think we need to make that even
    /// faster! somehow?"), medium 7% slower, easy 28% slower, and staying near you
    /// (`EASE_FROM`).
    pub(crate) fn of_record(self) -> f32 {
        match self {
            Level::Easy => 1.28,
            Level::Medium => 1.07,
            Level::Hard => 0.94,
        }
    }

    /// With no record in the car (or its best slower than hard's target), its lap against its own
    /// best in it: hard its best, medium 8% slower, easy 28%.
    pub(crate) fn of_best(self) -> f32 {
        match self {
            Level::Easy => 1.28,
            Level::Medium => 1.08,
            Level::Hard => 1.0,
        }
    }

    /// Its pace with nothing yet to set it by (no record and no best of its own in the car): its
    /// share of the robot's best that `of_best` asks, by `TIME_PER_PACE`.
    pub(crate) fn pace(self) -> f32 {
        1.0 - (self.of_best() - 1.0) / TIME_PER_PACE
    }

    /// The share of corners it takes too fast and wide: easy's alone.
    fn wide(self) -> f32 {
        match self {
            Level::Easy => 0.25,
            _ => 0.0,
        }
    }
}

// ------------------------------------------------------------ the racing line
/// Its points are this far apart round the track (m, about).
const STEP: f32 = 1.0;
/// A bend's radius is read through points this far either side (m).
const BEND_READ: usize = 6;
/// The line's middle keeps this much more than the car's half width inside the outer edge (m).
const LINE_OUTER: f32 = 1.2;

/// The racing line round the race track (D-173): the track's middle every `STEP` m in the race's
/// way, the way out across it there, and how far out of the middle the line runs (m); each
/// point's bend (1/m, the line's) and the track's slant there. The line is the classic one,
/// measured from the track's edges: along each straight at its outer edge, round each corner on
/// the widest arc that leaves the outer edge, touches the inner edge at the corner's middle and
/// meets the outer edge again (a rounded square whose corners are those arcs), its middle kept the
/// given margins inside each edge.
pub(crate) struct Line {
    pub(crate) mid: Vec<Vec3>,
    pub(crate) out: Vec<Vec3>,
    pub(crate) d: Vec<f32>,
    pub(crate) bend: Vec<f32>,
    pub(crate) slant: Vec<f32>,
    pub(crate) step: f32,
    /// The margins it was measured with: the middle's least distance from the inner edge and
    /// from the outer edge (m); and its corners' radius (m).
    pub(crate) margins: [f32; 2],
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) radius: f32,
}

/// The way out across the race track at `p` (flat): straight out on a side, from the corner's
/// centre round a corner.
pub(crate) fn outward(p: Vec3) -> Vec3 {
    let c = city::HW_CORNER;
    let (x, z) = (p.x.abs(), p.z.abs());
    if x > c && z > c {
        Vec3::new(p.x - c * p.x.signum(), 0.0, p.z - c * p.z.signum()).normalize_or(Vec3::X)
    } else if x >= z {
        Vec3::new(p.x.signum(), 0.0, 0.0)
    } else {
        Vec3::new(0.0, 0.0, p.z.signum())
    }
}

impl Line {
    pub(crate) fn len(&self) -> usize {
        self.mid.len()
    }

    /// Point `i` of the line `off` m out of it (flat).
    pub(crate) fn at(&self, i: usize, off: f32) -> Vec3 {
        let i = i % self.len();
        self.mid[i] + self.out[i] * (self.d[i] + off)
    }

    /// The racing line measured from the track's edges, its middle kept `inner` m inside the inner
    /// edge and `outer` m inside the outer.
    pub(crate) fn measure(c: &city::City, inner: f32, outer: f32) -> Line {
        let h0 = c.half + city::HW_VERGE;
        let ring = city::ring(h0, city::TRACK_IN + city::TRACK_WIDTH / 2.0, STEP, STEP);
        // the middle, every `STEP` m about
        let raw: Vec<Vec3> = ring.iter().map(|(a, _, _)| a.with_y(0.0)).collect();
        let mut cum = vec![0.0f32];
        for i in 0..raw.len() {
            let d = raw[i].distance(raw[(i + 1) % raw.len()]);
            cum.push(cum[i] + d);
        }
        let total = *cum.last().unwrap_or(&1.0);
        let n = ((total / STEP).round() as usize).max(16);
        let step = total / n as f32;
        let mut mid = Vec::with_capacity(n);
        let mut j = 0usize;
        for i in 0..n {
            let s = i as f32 * step;
            while j + 1 < cum.len() - 1 && cum[j + 1] <= s {
                j += 1;
            }
            let (a, b) = (raw[j % raw.len()], raw[(j + 1) % raw.len()]);
            let u = ((s - cum[j]) / (cum[j + 1] - cum[j]).max(1e-6)).clamp(0.0, 1.0);
            mid.push(a.lerp(b, u));
        }
        let out: Vec<Vec3> = mid.iter().map(|&p| outward(p)).collect();
        let half = city::TRACK_WIDTH / 2.0;
        // the rounded square: its half size at the outer limit, and its corners' radius, the
        // widest that touches the inner limit at the corner's middle (where the inner limit is
        // `r_in` from the corner's centre and the outer `r_out`: the arc's centre on the corner's
        // diagonal, tangent to both outer limits)
        let corner = city::HW_CORNER;
        let r_in = city::TRACK_RADIUS + inner;
        let r_out = city::TRACK_RADIUS + city::TRACK_WIDTH - outer;
        let big = corner + r_out;
        let s2 = std::f32::consts::SQRT_2;
        let radius = (r_out - r_in / s2) / (1.0 - 1.0 / s2);
        let inset = big - radius;
        let edge = |p: Vec3| {
            let q = Vec2::new(p.x.abs() - inset, p.z.abs() - inset);
            q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - radius
        };
        // each point's offset out of the middle to the rounded square's edge, found by halving
        let d: Vec<f32> = (0..n)
            .map(|i| {
                let (mut lo, mut hi) = (-half, half);
                for _ in 0..40 {
                    let m = (lo + hi) / 2.0;
                    if edge(mid[i] + out[i] * m) < 0.0 {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                ((lo + hi) / 2.0).clamp(-half + inner, half - outer)
            })
            .collect();
        // each point's bend through `BEND_READ` m either side, smoothed as far, and the slant there
        let line_at = |i: usize| mid[i % n] + out[i % n] * d[i % n];
        let k = ((BEND_READ as f32 / step).round() as usize).max(1);
        let raw_bend: Vec<f32> = (0..n)
            .map(|i| {
                let (a, b, cc) = (line_at(i + n - k), line_at(i), line_at(i + k));
                let cross = (b - a).cross(cc - a).y.abs();
                if cross < 1e-6 {
                    return 0.0;
                }
                2.0 * cross / (a.distance(b) * b.distance(cc) * cc.distance(a))
            })
            .collect();
        let bend: Vec<f32> = (0..n)
            .map(|i| {
                (0..=2 * k)
                    .map(|j| raw_bend[(i + n + j - k) % n])
                    .sum::<f32>()
                    / (2 * k + 1) as f32
            })
            .collect();
        let slant: Vec<f32> = (0..n)
            .map(|i| city::bank_round(line_at(i), c.bank, city::TRACK_RADIUS))
            .collect();
        Line {
            mid,
            out,
            d,
            bend,
            slant,
            step,
            margins: [inner, outer],
            radius,
        }
    }

    /// The fastest each point may be taken (m/s): as much as `grip` of the road (a share of the
    /// car's weight, as friction) and the slant let round its bend, met by braking at `brake`
    /// m/s² from the points after it, `top` at most.
    pub(crate) fn speeds(&self, grip: f32, brake: f32, top: f32) -> Vec<f32> {
        let n = self.len();
        let g = 9.81;
        let mut v: Vec<f32> = (0..n)
            .map(|i| {
                let k = self.bend[i];
                let th = self.slant[i];
                let below = th.cos() - grip * th.sin();
                if k < 1e-5 || below <= 0.0 {
                    return top;
                }
                (g * (th.sin() + grip * th.cos()) / (k * below))
                    .sqrt()
                    .min(top)
            })
            .collect();
        // (a corner taken at one speed, its slowest point's, as a driver takes it: braking done
        // before it, none in it; the slant fading at its ends asks the least there)
        let mut i = 0;
        while i < n {
            if self.bend[i] <= CORNER_BEND {
                i += 1;
                continue;
            }
            let mut j = i;
            while j < i + n && self.bend[j % n] > CORNER_BEND {
                j += 1;
            }
            let least = (i..j).map(|k| v[k % n]).fold(f32::INFINITY, f32::min);
            for k in i..j {
                v[k % n] = least;
            }
            i = j;
        }
        for _ in 0..2 {
            for i in (0..n).rev() {
                let next = v[(i + 1) % n];
                let can = (next * next + 2.0 * brake.max(0.5) * self.step).sqrt();
                if can < v[i] {
                    v[i] = can;
                }
            }
        }
        v
    }

    /// The line's point nearest `p` (flat), looked for from `from` a little back and further on;
    /// anywhere with none.
    pub(crate) fn nearest(&self, p: Vec3, from: Option<usize>) -> usize {
        let n = self.len();
        let flat = |i: usize| (self.at(i, 0.0) - p).with_y(0.0).length_squared();
        match from {
            Some(f) => {
                let (back, ahead) = (20usize, 60usize);
                (0..back + ahead)
                    .map(|j| (f + n + j - back) % n)
                    .min_by(|&a, &b| flat(a).total_cmp(&flat(b)))
                    .unwrap_or(f)
            }
            None => (0..n)
                .min_by(|&a, &b| flat(a).total_cmp(&flat(b)))
                .unwrap_or(0),
        }
    }

    /// How far out of the racing line `p` is at point `i` (m, outward +).
    pub(crate) fn across(&self, i: usize, p: Vec3) -> f32 {
        let i = i % self.len();
        (p - self.at(i, 0.0)).with_y(0.0).dot(self.out[i])
    }

    /// The room either side of the line at `i`: how far in and out of it the middle may go (m).
    pub(crate) fn room(&self, i: usize) -> (f32, f32) {
        let i = i % self.len();
        let half = city::TRACK_WIDTH / 2.0;
        (
            -half + self.margins[0] - self.d[i],
            half - self.margins[1] - self.d[i],
        )
    }
}

// ------------------------------------------------------------ the robot's driving
/// The wheel aims at a point this far along the line (m) and this many seconds of its speed more.
const LOOK: f32 = 7.0;
const LOOK_SECS: f32 = 0.55;
/// The wheel holds the turning rate pure pursuit asks: this much of a turn (rad) for each rad/s
/// it turns too little, and this much for each rad/s·s of that summed (which leaks away over
/// `RATE_LEAK` s, its share at most `RATE_MOST` rad).
const YAW_P: f32 = 0.15;
const YAW_I: f32 = 1.0;
const RATE_LEAK: f32 = 3.0;
const RATE_MOST: f32 = 0.08;
/// The pedals: the speed asked is the least over this many seconds of its speed ahead; braking
/// begins this much over it (m/s), and it presses the brake this much more a m/s over.
const SPEED_AHEAD: f32 = 0.35;
const BRAKE_FROM: f32 = 0.4;
const BRAKE_GAIN: f32 = 0.35;
/// It eases off the gas while its body slides more than this across its way (degrees).
const SLIDE: f32 = 7.0;
/// Up a gear past this share of the red line, down one under the first share once the lower
/// gear would be under the second (D-22's paddles, off the gas for `SHIFT_LIFT` ticks).
const UP_AT: f32 = 0.92;
const DOWN_AT: [f32; 2] = [0.5, 0.85];
const SHIFT_LIFT: u64 = 6;
/// Cars ahead: looked at every this many ticks, this far ahead at most (m, and this many seconds
/// of closing speed more); passed this far to their side (m between bodies); followed this far
/// back (m) and this many seconds of its speed more.
const TRAFFIC_EVERY: u64 = 3;
const TRAFFIC_AHEAD: f32 = 25.0;
const TRAFFIC_SECS: f32 = 3.0;
const PASS_GAP: f32 = 1.2;
const FOLLOW_GAP: f32 = 4.0;
const FOLLOW_SECS: f32 = 0.6;
/// Easy stays near you (D-173's addition): ahead of the nearest player racing behind it by more
/// than this many seconds of its speed it eases off, down to this share of its speed this many
/// seconds further ahead.
pub(crate) const EASE_FROM: f32 = 2.0;
const EASE_SPAN: f32 = 3.0;
const EASE_MOST: f32 = 0.15;
/// Hard in a roadster (D-173's addition): its launch thrusters down a straight while the speed it
/// may go over this many seconds ahead is this much over its own (m/s) and the vessel holds this
/// share of its air; its corner thrusters round a bend over this speed (m/s) while it holds this.
const BOOST_LOOK: f32 = 2.0;
const BOOST_ROOM: f32 = 8.0;
const BOOST_AIR: f32 = 0.3;
const PRESS_FROM: f32 = 20.0;
const PRESS_AIR: f32 = 0.15;
/// All out, it learns its car's grip lap by lap: a lap with no more than this off the track (s)
/// asks this much more of it, one with more than this this much less, between these (shares of
/// its best's).
const LIMIT_CLEAN: f32 = 0.5;
const LIMIT_OFF: f32 = 2.0;
const LIMIT_UP: f32 = 0.04;
const LIMIT_DOWN: f32 = 0.06;
const LIMIT_LEAST: f32 = 0.85;
const LIMIT_MOST: f32 = 1.35;
/// It checks its pace against its target this often round the track (a share of a lap).
const PACE_EVERY: f32 = 0.125;
/// What is in its way (D-173's addition): a swerve round it costs about this much speed (m/s);
/// nothing heavier than this share of its own car is driven into whatever it costs; a beam car's
/// mass (kg).
const SWERVE_COST: f32 = 1.5;
const THROUGH_MOST: f32 = 0.15;
const BEAM_KG: f32 = 1200.0;
/// It moves across its line at most this fast (m/s).
const ACROSS_RATE: f32 = 3.0;
/// Easy's mistake: a corner taken this much too fast, its line drawn this far out of it (m) past
/// its apex, over this stretch (m).
const WIDE_FAST: f32 = 1.12;
const WIDE_OUT: f32 = 7.0;
const WIDE_LONG: f32 = 120.0;
/// A corner's apex: a bend tighter than this (1/m) begins one.
const CORNER_BEND: f32 = 1.0 / 400.0;

/// The robot's plan for a charge (an electric): to the post in `bay` (the pit stop's bays, 0
/// first) along `path`, waiting there until its battery holds `upto`.
#[derive(Clone, Debug)]
pub(crate) struct Pit {
    pub(crate) bay: usize,
    pub(crate) path: Vec<Vec3>,
    pub(crate) stop: usize,
    pub(crate) upto: f32,
    pub(crate) seg: usize,
    pub(crate) charged: bool,
    /// Its battery as it stopped at the post.
    pub(crate) arrived: Option<f32>,
}

/// The robot at the wheel of its car in a race.
pub(crate) struct Racer {
    pub(crate) slot: usize,
    pub(crate) chassis: BodyId,
    pub(crate) model: &'static str,
    pub(crate) level: Level,
    pub(crate) line: Arc<Line>,
    pub(crate) speeds: Vec<f32>,
    /// The grip its speeds were planned with (a share of its weight); its pace (1 its best) and
    /// the lap time it is set to (s), if any; the sum of its turning rate's error (rad).
    pub(crate) grip: f32,
    pub(crate) pace: f32,
    pub(crate) target: Option<f32>,
    pub(crate) rate_sum: f32,
    pub(crate) near: Option<usize>,
    /// The point it was nearest last tick, and how far round it has gone since the go (m).
    near_was: Option<usize>,
    pub(crate) travelled: f32,
    /// How far out of its line it means to be (passing, m outward +), and is.
    pub(crate) off_want: f32,
    pub(crate) off: f32,
    /// What it follows: the speed along the line it may go now (m/s), none: its line's.
    pub(crate) follow: Option<f32>,
    /// What it means to go through rather than round: its mass (kg), what the hit costs and what
    /// going round would (m/s).
    pub(crate) through: Option<(f32, f32, f32)>,
    /// How far ahead of the nearest player racing behind it it is (s of its speed), as last
    /// worked out; the tick of the go; how far round it next checks its pace (m).
    pub(crate) lead: Option<f32>,
    pub(crate) go_tick: Option<u64>,
    next_check: f32,
    /// Whether easy has eased off for you this lap; what its fans add to its grip (1: nothing);
    /// whether it is all out (its target asks more than its best, or it has none).
    pub(crate) eased: bool,
    pub(crate) down: f32,
    pub(crate) all_out: bool,
    /// Its last look at its pace: the tick, its place on its line, and whether the stretch since
    /// tells it anything of its car (not its standing start, nor a stretch easy waited in).
    last_check: Option<(u64, usize, bool)>,
    /// Off the gas after a shift until this tick.
    lift_until: u64,
    /// Easy's mistake under way: the corner's first point, the apex, and where it ends.
    pub(crate) wide: Option<(usize, usize, usize)>,
    corner_at: Option<usize>,
    pub(crate) mistakes: u32,
    pub(crate) corners: u32,
    /// Racing (else holding still on the brake), done (finished or out: slowing to a stop).
    pub(crate) go: bool,
    pub(crate) done: bool,
    pub(crate) stuck: f32,
    pub(crate) pit: Option<Pit>,
    /// Its stops for a charge, and how many it had made when its lap under way began.
    pub(crate) pits: u32,
    pits_at_lap: u32,
    /// Its ticks off the track when its lap under way began.
    off_at_lap: u32,
    /// What a lap of battery takes (a share of full), as its laps so far took it.
    pub(crate) per_lap: Option<f32>,
    /// Its laps finished (ticks), for the measures and the board.
    pub(crate) lap_ticks: Vec<u64>,
    /// Ticks off its track's surface, for the measures.
    pub(crate) off_track: u32,
    /// When it last decided whether to charge, its battery at the go, and what charging gave it
    /// (a share of full).
    pub(crate) decided_at: Option<u64>,
    pub(crate) charge_at_go: Option<f32>,
    pub(crate) charged: f32,
}

/// The robot's race and its board.
#[derive(Default)]
pub(crate) struct Rival {
    /// The board, once made.
    pub(crate) board: Option<Board>,
    /// The challenge: who, the level, when its E was last pressed, and where it stands.
    pub(crate) state: State,
    pub(crate) racer: Option<Racer>,
    /// The robot's car's slot, kept for the next race; and the on-foot challenger's sedan's.
    pub(crate) robot_slot: Option<usize>,
    pub(crate) foot_slot: Option<usize>,
    /// The lines measured, by their margins (cm).
    lines: Vec<((i32, i32), Arc<Line>)>,
    /// Its best flying lap at its best pace in each model since the server started (s), and
    /// what its laps at other paces say it would be (s); how much more of its car's grip it has
    /// learnt to ask in each (`LIMIT_UP`).
    pub(crate) best: std::collections::BTreeMap<&'static str, f32>,
    pub(crate) limit: std::collections::BTreeMap<&'static str, f32>,
    pub(crate) guess: std::collections::BTreeMap<&'static str, f32>,
    /// What its stretches have taken against what its plan of speeds said (`RATIO_GUESS`), in
    /// each model, all out (its car's extras in use) or not.
    pub(crate) ratio: std::collections::BTreeMap<(&'static str, bool), f32>,
    /// The last race's result for the board.
    pub(crate) last: Option<Outcome>,
    /// How many robot races have been set, and the last one's laps.
    pub(crate) count: u32,
    pub(crate) last_laps: u32,
    /// Each player entrant's time off the track so far (s), by id.
    pub(crate) off: std::collections::BTreeMap<u32, f32>,
    /// For pictures (`PLAY_RIVAL_DEMO`): the tick a player was first seen and what it has done;
    /// the slow player's car and its speed (km/h, `easywait`).
    pub(crate) demo: (Option<u64>, u32),
    pub(crate) demo_slow: Option<(usize, f32)>,
    demo_wait: u32,
}

/// A race's result as the board shows it: who raced, the level, the model and each one's time
/// (ticks, to a share; none: out).
#[derive(Clone, Debug)]
pub(crate) struct Outcome {
    pub(crate) name: String,
    pub(crate) level: Level,
    pub(crate) model: &'static str,
    pub(crate) you: Option<f64>,
    pub(crate) robot: Option<f64>,
}

impl Outcome {
    /// The player first by no more than `show::CLOSE` of their time: the robot claims it (D-178's
    /// addition).
    pub(crate) fn claimed(&self) -> bool {
        matches!((self.you, self.robot), (Some(y), Some(r)) if y < r && r - y <= y * crate::show::CLOSE)
    }
}

/// Where a challenge stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum State {
    #[default]
    Idle,
    /// E pressed by `by`: `level` chosen, set `COMMIT` s after `at` unless E again.
    Picking { by: u32, level: Level, at: u64 },
    /// Set at `since`: the robot in its box, waiting for `by` in one.
    Grid { by: u32, level: Level, since: u64 },
    /// The count begun or the race under way (the track's race has it).
    Race { by: u32, level: Level },
    /// Over at `at`: the robot's car stands until `GONE_AFTER` after.
    Over { at: u64 },
}

/// The board as made: its body, its screen's face's middle and the way it faces (flat).
pub(crate) struct Board {
    pub(crate) body: BodyId,
    pub(crate) face: Vec3,
    pub(crate) out: Vec3,
}

impl Rival {
    /// How much more of its car's grip than its best's share it has learnt to ask in `model`
    /// (1 to begin with; `rival_paced`).
    pub(crate) fn limit_of(&self, model: &str) -> f32 {
        self.limit.get(model).copied().unwrap_or(1.0)
    }

    /// What its laps take against its plan in `model`, all out or not (`RATIO_GUESS` until it
    /// has driven there).
    pub(crate) fn ratio_of(&self, model: &'static str, all_out: bool) -> f32 {
        self.ratio
            .get(&(model, all_out))
            .copied()
            .unwrap_or(RATIO_GUESS)
    }

    /// The racing line for a car `half` m wide each way (its middle `half` and a little more from
    /// each edge), measured the first time it is asked.
    pub(crate) fn line_for(&mut self, c: &city::City, half: f32) -> Arc<Line> {
        let (inner, outer) = (half + 0.3, half + LINE_OUTER);
        let key = (
            (inner * 100.0).round() as i32,
            (outer * 100.0).round() as i32,
        );
        if let Some((_, l)) = self.lines.iter().find(|(k, _)| *k == key) {
            return l.clone();
        }
        let l = Arc::new(Line::measure(c, inner, outer));
        self.lines.push((key, l.clone()));
        l
    }
}

/// A hash of three counts, 0 to 1 (easy's mistakes are drawn from the race, the corner and the
/// car, never the game's random numbers).
fn draw(a: u32, b: u32, c: u32) -> f32 {
    let mut x = a
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(b.wrapping_mul(0x85eb_ca6b))
        .wrapping_add(c.wrapping_mul(0xc2b2_ae35))
        .wrapping_add(0x27d4_eb2f);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    x as f32 / u32::MAX as f32
}

/// The steering's gains, or a test's (`RIVAL_KP`, `RIVAL_KI`) for a measure.
fn tuned(kp: f32, ki: f32) -> (f32, f32) {
    #[cfg(test)]
    {
        let get = |k: &str, d: f32| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        (get("RIVAL_KP", kp), get("RIVAL_KI", ki))
    }
    #[cfg(not(test))]
    (kp, ki)
}

fn wrap(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

impl Game {
    /// A racer for the robot at the wheel of vehicle `slot` at `level`: its line for the car's
    /// width and its speeds for the level.
    pub(crate) fn racer(&mut self, slot: usize, level: Level) -> Racer {
        let v = &self.vehs[slot];
        let (lo, hi) = v.bounds;
        let half = ((hi.x - lo.x).abs() / 2.0).max(0.6);
        let line = self.rival.line_for(&self.city, half);
        let model = v.model;
        // its pace: with a target, the pace whose plan of speeds round the whole lap, taken as
        // its laps in the car have taken against their plans, makes it (its checks round the lap
        // then keep it to it, `pace_check`); else the level's own
        let target = self.rival_target(model, level);
        let base = self.grip_of(slot) * self.rival.limit_of(model);
        let start = self
            .city
            .track
            .as_ref()
            .map_or(0, |t| line.nearest((t.line[0] + t.line[1]) / 2.0, None));
        let pace = match target {
            Some(t) => {
                let ratio = self.rival.ratio_of(model, false);
                pace_for(&line, base, 1.0, start, start, t / ratio).unwrap_or(1.0)
            }
            None => level.pace(),
        };
        #[cfg(test)]
        let pace = std::env::var("RIVAL_PACE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(pace);
        let st = style(pace);
        let grip = self.grip_of(slot) * st.grip * self.rival.limit_of(model);
        let speeds = line.speeds(grip, st.brake, st.top);
        Racer {
            slot,
            chassis: self.vehs[slot].built.chassis,
            model,
            level,
            line,
            speeds,
            grip,
            pace,
            target,
            rate_sum: 0.0,
            near: None,
            near_was: None,
            travelled: 0.0,
            off_want: 0.0,
            off: 0.0,
            follow: None,
            through: None,
            lead: None,
            go_tick: None,
            next_check: 0.0,
            eased: false,
            down: 1.0,
            // (hard sets off all out; its first look at its pace says whether it stays so)
            all_out: level == Level::Hard,
            last_check: None,
            lift_until: 0,
            wide: None,
            corner_at: None,
            mistakes: 0,
            corners: 0,
            go: false,
            done: false,
            stuck: 0.0,
            pit: None,
            pits: 0,
            pits_at_lap: 0,
            off_at_lap: 0,
            per_lap: None,
            lap_ticks: Vec::new(),
            off_track: 0,
            decided_at: None,
            charge_at_go: None,
            charged: 0.0,
        }
    }

    /// How much grip vehicle `slot`'s tyres give round a bend, as a share of its weight, from its
    /// file's grip: `PAD_PULL` times it to the `PAD_POWER`, as
    /// the 30 m skid pad measured it.
    pub(crate) fn grip_of(&self, slot: usize) -> f32 {
        let f = &self.vehs[slot].file;
        PAD_PULL * f.wheels.grip.max(0.1).powf(PAD_POWER)
    }

    /// One tick of the robot's driving: the command for its car (see the module's note).
    pub(crate) fn race_drive(&mut self, r: &mut Racer) -> Command {
        let slot = r.slot;
        let ch = r.chassis;
        let Some((p, rot)) = pose(&self.world, ch) else {
            return Command::default();
        };
        let (vel, spin) = self.world.body(ch).map_or((Vec3::ZERO, Vec3::ZERO), |b| {
            (
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            )
        });
        let nose = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let v = vel.dot(rot * Vec3::Z);
        let line = r.line.clone();
        let n = line.len();
        let near = line.nearest(p, r.near);
        r.near = Some(near);
        let file = &self.vehs[slot].file;
        let (base, lock) = (file.wheels.wheelbase, file.wheels.steer.to_radians());
        let electric = file.engine.electric;
        // holding on the grid until the go, its engine running, in first (an electric in drive)
        if !r.go {
            return Command {
                f: -1.0,
                s: 0.0,
                hb: true,
                gear: (self.vehs[slot].gear != 1).then_some(1),
                crank: !self.vehs[slot].ign.running(),
            };
        }
        // (off the track's surface, its middle past an edge: counted for the measures)
        let d = city::out_of(p, self.city.half + city::HW_VERGE);
        if !(city::TRACK_IN..=city::TRACK_OUT).contains(&d) && r.pit.is_none() {
            r.off_track += 1;
        }
        // (its progress round the line, for what a lap of battery takes)
        if let Some(was) = r.near_was {
            r.travelled += gone_m(was, near, n).max(0.0) * line.step;
        }
        r.near_was = Some(near);
        // done: off its line to the track's inside, braking to a stop
        if r.done {
            r.off_want = line.room(near).0 + 0.5;
            r.wide = None;
            r.follow = None;
        }
        let st = style(r.pace);
        // easy's mistake: at a corner's start, now and then, too fast and wide
        let corner_start =
            line.bend[near] > CORNER_BEND && line.bend[(near + n - 1) % n] <= CORNER_BEND;
        if corner_start && r.corner_at != Some(near) && !r.done {
            r.corner_at = Some(near);
            r.corners += 1;
            let roll = draw(self.rival.count, r.corners, slot as u32);
            if r.go && roll < r.level.wide() && r.pit.is_none() {
                // (its apex: the tightest point of the bend ahead)
                let apex = (0..300)
                    .map(|j| (near + j) % n)
                    .max_by(|&a, &b| line.bend[a].total_cmp(&line.bend[b]))
                    .unwrap_or(near);
                let ends = (apex + (WIDE_LONG / line.step) as usize) % n;
                r.wide = Some((near, apex, ends));
                r.mistakes += 1;
            }
        }
        // (how far round a stretch from `a` it is, 0 to its length, points)
        let gone = |a: usize, i: usize| (i + n - a) % n;
        let (mut fast, mut wide_off) = (1.0f32, 0.0f32);
        if let Some((a, apex, ends)) = r.wide {
            let (at, to_apex, long) = (gone(a, near), gone(a, apex), gone(a, ends));
            if at > long {
                r.wide = None;
            } else {
                fast = WIDE_FAST;
                if at > to_apex {
                    let u = (at - to_apex) as f32 / (long - to_apex).max(1) as f32;
                    wide_off = WIDE_OUT * (u * std::f32::consts::PI).sin();
                }
            }
        }
        // traffic: cars on its line ahead passed or followed
        if self.tick % TRAFFIC_EVERY == 0 && !r.done {
            self.traffic(r, p, v, near);
        }
        let most = ACROSS_RATE * DT;
        let want_off = r.off_want + wide_off;
        r.off += (want_off - r.off).clamp(-most, most);
        // the wheel: pure pursuit from the rear axle to the line ahead
        let rear = p - nose * (base / 2.0);
        let look = LOOK + LOOK_SECS * v.max(0.0);
        let ahead = (near + (look / line.step).round() as usize) % n;
        let (path_pt, path_speed) = match r.pit.as_ref() {
            Some(pit) => self.pit_point(r, pit, p, look),
            None => (line.at(ahead, r.off), None),
        };
        let to = (path_pt - rear).with_y(0.0);
        let alpha = nose
            .cross(to.normalize_or_zero())
            .y
            .atan2(nose.dot(to.normalize_or_zero()));
        let dist = to.length().max(1.0);
        // (the bend pure pursuit asks, as a turning rate at its speed, held by the wheel against
        // what the car really turns: its tyres' slip round a fast bend made up as it drives, by
        // a share of the error and its sum, which leaks away)
        let bend_pp = 2.0 * alpha.sin() / dist;
        let (kp, ki) = tuned(YAW_P, YAW_I);
        let rate_err = v.max(0.0) * bend_pp - spin.y;
        r.rate_sum = (r.rate_sum + rate_err * DT) * (1.0 - DT / RATE_LEAK);
        let most = RATE_MOST / ki.max(1e-3);
        r.rate_sum = r.rate_sum.clamp(-most, most);
        let delta = (base * bend_pp).atan() + kp * rate_err + ki * r.rate_sum;
        let fade = 1.0 + v.abs() / STEER_FADE;
        let s = (-delta / lock.max(0.05) * fade).clamp(-1.0, 1.0);
        // the pedals: the least speed ahead within its reach
        let reach = ((v.max(0.0) * SPEED_AHEAD) / line.step).ceil() as usize + 1;
        let mut want = (0..=reach)
            .map(|j| r.speeds[(near + j) % n])
            .fold(f32::INFINITY, f32::min)
            * fast;
        // (its pace kept to its target through the lap, a quarter of a lap at a time)
        self.pace_check(r);
        // (easy stays near you: ahead of the nearest player racing behind it by more than
        // `EASE_FROM` s of its speed it eases off, to `EASE_MOST` of its speed by `EASE_FROM +
        // EASE_SPAN` s; the owner: "maybe it tries to kinda stay near you, slowing down if
        // needed, letting you catch up")
        if r.level == Level::Easy
            && let Some(lead) = r.lead
            && lead > EASE_FROM
        {
            let k = ((lead - EASE_FROM) / EASE_SPAN).clamp(0.0, 1.0);
            want *= 1.0 - k * (1.0 - EASE_MOST);
            r.eased = true;
        }
        if let Some(f) = r.follow {
            want = want.min(f);
        }
        if let Some(ps) = path_speed {
            want = ps;
        }
        if r.done {
            // (gently: about 3 m/s² down)
            want = (v - 1.5).max(0.0);
        }
        let flat = vel.with_y(0.0);
        let slide = if flat.length() > 3.0 {
            wrap(flat.x.atan2(flat.z) - nose.x.atan2(nose.z))
                .to_degrees()
                .abs()
        } else {
            0.0
        };
        // (its tyres' grip shared between turning and the pedals: as much of it as the bend asks
        // across, that much less for the gas and the brake)
        let th = line.slant[near];
        let can = 9.81 * (th.sin() + r.grip * th.cos()) / (th.cos() - r.grip * th.sin()).max(0.1);
        // (the more of the bend it plans and the pull it really feels, its speed times its
        // turning rate: out of a corner still sliding, the gas waits for its tyres)
        let pull = (v * v * line.bend[near]).max((v * spin.y).abs()) / can;
        let left = (1.0 - pull * pull).max(0.0).sqrt().max(0.25);
        let mut f = if v > want + BRAKE_FROM {
            -(0.15 + (v - want - BRAKE_FROM) * BRAKE_GAIN).clamp(0.0, left)
        } else {
            ((want - v) * 0.6 + 0.25).clamp(0.0, st.gas.min(left + 0.15))
        };
        // (asked to stand: on the brake, not creeping)
        if want <= 0.3 {
            f = -0.6;
        }
        // (off the gas as its body slides: a little past `SLIDE`, all of it past twice that)
        if f > 0.0 && slide > SLIDE {
            f *= if slide > 2.0 * SLIDE { 0.0 } else { 0.4 };
        }
        // the gears by hand (an engine's), off the gas for a moment at each
        let mut gear = None;
        let g = self.vehs[slot].gear;
        if !electric {
            let file = &self.vehs[slot].file;
            let top = file.gearbox.ratios.len() as i32;
            let red = file.engine.rpm[1];
            let road = |gear: i32| {
                if gear < 1 {
                    return 0.0;
                }
                v.max(0.0) / file.wheels.radius
                    * file.gearbox.ratios[(gear - 1) as usize]
                    * file.gearbox.final_ratio
                    * 60.0
                    / std::f32::consts::TAU
            };
            if self.tick >= r.lift_until {
                if g < 1 {
                    gear = Some(1);
                } else if g < top && road(g) > UP_AT * red {
                    gear = Some(g + 1);
                } else if g > 1 && road(g) < DOWN_AT[0] * red && road(g - 1) < DOWN_AT[1] * red {
                    gear = Some(g - 1);
                }
                if gear.is_some() {
                    r.lift_until = self.tick + SHIFT_LIFT;
                }
            }
            if self.tick < r.lift_until {
                f = f.min(0.0);
            }
        } else if g != 1 {
            gear = Some(1);
        }
        #[cfg(test)]
        if std::env::var_os("RIVAL_TRACE").is_some() && self.tick % 15 == 0 {
            let d = city::out_of(p, self.city.half + city::HW_VERGE) - city::TRACK_IN;
            println!(
                "TRACE t {:.2} i {near} at ({:.0},{:.0}) out {d:.2} across {:.2} v {v:.1} want {want:.1} f {f:.2} s {s:.2} slide {slide:.1} gear {g} off {:.2}",
                self.tick as f32 * DT,
                p.x,
                p.z,
                line.across(near, p),
                r.off
            );
        }
        // stuck: wanting to go and not going
        if want > 3.0 && v.abs() < 0.5 && f > 0.0 {
            r.stuck += DT;
        } else {
            r.stuck = (r.stuck - DT).max(0.0);
        }
        // (hard in a roadster all out, at its best pace and still short of its target or with
        // none: its fans on, its corner thrusters round the bends, its launch thrusters down the
        // straights while it has the air, D-173's addition; held to a target it makes without
        // them, none of them)
        if r.level == Level::Hard
            && r.pace >= 0.999
            && r.all_out
            && crate::roadster::is_roadster(self.vehs[slot].model)
        {
            let a = &self.vehs[slot].air;
            let bend = line.bend[near] > CORNER_BEND;
            let ahead = (0..((v.max(5.0) * BOOST_LOOK) / line.step) as usize)
                .map(|j| r.speeds[(near + j) % n])
                .fold(f32::INFINITY, f32::min);
            let shift = !r.done
                && r.pit.is_none()
                && !bend
                && f >= st.gas * 0.9
                && ahead > v + BOOST_ROOM
                && a.air > BOOST_AIR;
            let corner = !r.done && r.pit.is_none() && bend && v > PRESS_FROM && a.air > PRESS_AIR;
            let fans = !a.fans && !r.done;
            // (and its speeds planned with what its fans press it down by, as it feels it)
            let down = if a.fans {
                let m = self
                    .world
                    .body(ch)
                    .ok()
                    .and_then(|b| b.mass())
                    .unwrap_or(1000.0);
                1.0 + a.downforce.max(0.0) / (m * 9.81)
            } else {
                1.0
            };
            self.vehs[slot].air.robot = Some((shift, corner, fans));
            if (down - r.down).abs() > 0.03 * r.down {
                r.down = down;
                self.replan(r);
            }
        } else if crate::roadster::is_roadster(self.vehs[slot].model) && r.down != 1.0 {
            // (no longer all out: its fans off again, B pressed while they spin, and its speeds
            // planned without them)
            let on = self.vehs[slot].air.fans;
            self.vehs[slot].air.robot = Some((false, false, on));
            if !on {
                r.down = 1.0;
                self.replan(r);
            }
        }
        Command {
            f,
            s,
            hb: (r.done || want <= 0.3) && v.abs() < 0.5,
            gear,
            crank: !self.vehs[slot].ign.running(),
        }
    }

    /// Cars on the robot's line ahead (vehicles, beam cars, and players on foot on the track):
    /// the nearest one it would meet it passes on the side with room, far enough from its body,
    /// or, with no room, follows at a gap; clear, back to its line.
    fn traffic(&self, r: &mut Racer, p: Vec3, v: f32, near: usize) {
        let line = &r.line;
        let n = line.len();
        let me = &self.vehs[r.slot];
        let my_half = ((me.bounds.1.x - me.bounds.0.x).abs() / 2.0).max(0.6);
        let my_long = ((me.bounds.1.z - me.bounds.0.z).abs() / 2.0).max(1.0);
        let mass_of = |bodies: &mut dyn Iterator<Item = BodyId>| -> f32 {
            bodies
                .filter_map(|b| self.world.body(b).ok().and_then(|b| b.mass()))
                .sum::<f32>()
        };
        let my_mass = mass_of(
            &mut std::iter::once(me.built.chassis).chain(
                me.built
                    .panels
                    .iter()
                    .filter(|q| q.weld.is_some())
                    .map(|q| q.body),
            ),
        )
        .max(100.0);
        // (each: where, its velocity, its half width across the line, its half length, its mass)
        let mut others: Vec<(Vec3, Vec3, f32, f32, f32)> = Vec::new();
        for (s, o) in self.vehs.iter().enumerate() {
            if s == r.slot {
                continue;
            }
            let Some((q, qr)) = pose(&self.world, o.built.chassis) else {
                continue;
            };
            if (q - p).with_y(0.0).length() > 120.0 {
                continue;
            }
            let vel = self
                .world
                .body(o.built.chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let half = ((o.bounds.1.x - o.bounds.0.x).abs() / 2.0).max(0.4);
            let long = ((o.bounds.1.z - o.bounds.0.z).abs() / 2.0).max(0.5);
            // (its widest across the line: turned across it, its length counts)
            let along = (qr * Vec3::Z).with_y(0.0).normalize_or_zero();
            let w = half.max(long * along.dot(line.out[near]).abs());
            let m = mass_of(&mut std::iter::once(o.built.chassis)).max(100.0);
            others.push((q, vel, w, long, m));
        }
        for b in &self.beams {
            if b.gone {
                continue;
            }
            let q = b.body.frame().0;
            if (q - p).with_y(0.0).length() > 120.0 {
                continue;
            }
            others.push((q, b.body.velocity(), 1.0, 2.2, BEAM_KG));
        }
        for pl in &self.players {
            if pl.mode != Mode::Walk {
                continue;
            }
            let Some(q) = pl
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
            else {
                continue;
            };
            if (q - p).with_y(0.0).length() > 120.0 {
                continue;
            }
            others.push((q, pl.vel, 0.4, 0.4, PLAYER_MASS));
        }
        // (and the zombies standing, D-173's addition: the owner weighs what hitting one costs)
        for z in &self.zombies {
            if z.brain.is_none() || z.gibbed {
                continue;
            }
            let Some((q, _)) = z.body.parts.first().and_then(|&b| pose(&self.world, b)) else {
                continue;
            };
            if (q - p).with_y(0.0).length() > 120.0 {
                continue;
            }
            let vel = z
                .body
                .parts
                .first()
                .and_then(|&b| self.world.body(b).ok())
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let m = mass_of(&mut z.body.parts.iter().copied()).max(20.0);
            others.push((q, vel, 0.4, 0.4, m));
        }
        let horizon = TRAFFIC_AHEAD + TRAFFIC_SECS * v.max(0.0);
        let my_way = line.at(near + 3, 0.0) - line.at(near, 0.0);
        let my_way = my_way.with_y(0.0).normalize_or_zero();
        // the nearest it would meet: how far along (m), its across (m out of the line), its
        // speed along the line, its half width
        let mut meet: Option<(f32, f32, f32, f32, f32)> = None;
        for (q, vel, w, long, m) in others {
            let j = line.nearest(q, Some(near));
            let along = gone_m(near, j, n) * line.step;
            if along <= 0.0 || along > horizon + long + my_long {
                continue;
            }
            let across = line.across(j, q);
            let speed = vel.dot(my_way);
            let closing = v - speed;
            if closing <= 0.3 && along > my_long + long + FOLLOW_GAP {
                continue;
            }
            let clear = my_half + w + PASS_GAP * 0.5;
            if (across - r.off_want).abs() >= clear && (across - r.off).abs() >= clear {
                continue;
            }
            if meet.is_none_or(|x| along < x.0) {
                meet = Some((along, across, speed, w, m));
            }
        }
        r.follow = None;
        let Some((along, across, speed, w, m)) = meet else {
            // (clear: back to its line)
            r.off_want = 0.0;
            r.through = None;
            return;
        };
        let j = (near + (along / line.step) as usize) % n;
        let (lo, hi) = line.room(j);
        let clear = my_half + w + PASS_GAP;
        let (inside, outside) = (across - clear, across + clear);
        let fits = |o: f32| o >= lo && o <= hi;
        let pick = match (fits(inside), fits(outside)) {
            (true, true) => Some(if inside.abs() <= outside.abs() {
                inside
            } else {
                outside
            }),
            (true, false) => Some(inside),
            (false, true) => Some(outside),
            _ => None,
        };
        // what hitting it would cost against going round it (D-173's addition; the owner: "if
        // the robot feels it will slow them down by hitting a person then fine they can steer
        // around, but if they think it won't affect them much, then right through they should
        // go"): the speed a hit takes off its car, its closing speed shared by the two masses as
        // bodies meeting without a bounce do, against what a swerve costs (`SWERVE_COST`), or with
        // no room to pass the closing speed itself, braked away to follow; what weighs more than
        // `THROUGH_MOST` of its own car is never driven into
        let closing = (v - speed).max(0.0);
        let hit = closing * m / (my_mass + m);
        let detour = if pick.is_some() { SWERVE_COST } else { closing };
        if m <= my_mass * THROUGH_MOST && hit < detour {
            if r.through.is_none() {
                println!(
                    "play: the robot goes through what is in its way ({m:.0} kg against its {my_mass:.0}: a hit costs {hit:.2} m/s, going round {detour:.2})"
                );
            }
            r.through = Some((m, hit, detour));
            r.off_want = 0.0;
            return;
        }
        r.through = None;
        match pick {
            Some(o) => r.off_want = o,
            None => {
                // (no room: behind it at a gap, its speed along the line)
                let gap = FOLLOW_GAP + FOLLOW_SECS * v.max(0.0) + my_long;
                let room = (along - gap).max(0.0);
                r.follow = Some((speed * speed.signum().max(0.0) + room * 0.8).max(0.0));
            }
        }
    }
}

/// How far on from `a` point `b` is round a line of `n` points, as a signed count (behind:
/// negative, within half the line).
fn gone_m(a: usize, b: usize, n: usize) -> f32 {
    let d = (b + n - a) % n;
    if d > n / 2 {
        d as f32 - n as f32
    } else {
        d as f32
    }
}

/// A car's pull round a bend from its file's grip (`grip_of`), as the 30 m skid pad measured it
/// (tests::rival's `rival_grip`: the sedan and the cyber truck at grip 1.0 held 1.042 and 1.048 g,
/// the roadster at 1.6 held 1.427 g).
pub(crate) const PAD_PULL: f32 = 1.045;
pub(crate) const PAD_POWER: f32 = 0.68;

// ------------------------------------------------------------ an electric's charge
/// Into the pit lane at this speed (m/s), down it at this, braking to a post at this (m/s²).
const PIT_IN: f32 = 16.0;
const PIT_LANE: f32 = 13.0;
const PIT_STOP: f32 = 3.0;
/// It charges to what the laps left take and this much more (a share of full).
const RESERVE: f32 = 0.1;
/// It decides whether to charge this far along the north straight before the pits' east end (m).
const PIT_DECIDE: f32 = 60.0;

impl Game {
    /// The pit lane's middle (z), its inner and outer sides, and the track's inner edge (z): the
    /// lane between the pit boxes' fronts and the pit wall (D-136, D-167).
    pub(crate) fn pit_lane(&self) -> Option<(f32, f32, f32)> {
        let p = self.city.pits.as_ref()?;
        let inner = p.boxes.first()?[3];
        let wall = p.charge.first()?[3] + city::CHARGE_WALL;
        let edge = self.city.half + city::HW_VERGE + city::TRACK_IN;
        Some(((inner + wall) / 2.0, inner, edge))
    }

    /// The way into the pit lane, to the post of bay `bay` and out onto the track again, from
    /// `from`: its points, and which of them is the stop at the post.
    pub(crate) fn pit_path(&self, bay: usize, from: Vec3) -> Option<(Vec3, Vec<Vec3>, usize)> {
        let (lane, _, edge) = self.pit_lane()?;
        let (at, _) = self.pit_bay_place(bay)?;
        let half = city::PITS_HALF;
        let run = city::PIT_WALL_RUN;
        let flat = |x: f32, z: f32| Vec3::new(x, 0.0, z);
        let pts = vec![
            from.with_y(0.0),
            flat(half + 6.0, edge + 1.5),
            flat(run + 8.0, lane),
            flat(at.x + 16.0, at.z),
            flat(at.x + 2.0, at.z),
            flat(at.x, at.z),
            flat(at.x - 16.0, lane),
            flat(-run - 8.0, lane),
            // (onto the track soon past the pit wall's end, on its inside before the grid: the
            // start switch, its lap buttons, the clear switch and the record board stand on the
            // grass by the pole box, where the lane's paint runs out)
            flat(-run - 34.0, edge + 2.5),
            flat(-half - 40.0, edge + 4.0),
        ];
        Some((at, pts, 5))
    }

    /// Whether the robot (an electric) charges at the coming pit lane: deciding once as it nears
    /// the pits on the north straight, if the battery holds less than the laps left after this one
    /// take (`per_lap` as its laps so far took it) and `RESERVE` more; its plan then, to the first
    /// free post.
    fn plan_pit(&mut self, r: &mut Racer) {
        if r.pit.is_some() || !self.vehs[r.slot].file.engine.electric || r.done {
            return;
        }
        let Some((p, _)) = pose(&self.world, r.chassis) else {
            return;
        };
        let (Some((_, _, edge)), Some(track)) = (self.pit_lane(), self.city.track.as_ref()) else {
            return;
        };
        // (on the north straight, this far short of the pits' east end, the race's way)
        let x = city::PITS_HALF + PIT_DECIDE;
        let on = p.z > edge - 1.0 && p.z < edge + city::TRACK_WIDTH + 2.0;
        if !on || !(x - 6.0..x).contains(&p.x) || r.decided_at.is_some_and(|t| self.tick < t + 600)
        {
            return;
        }
        r.decided_at = Some(self.tick);
        let _ = track;
        let charge = self.vehs[r.slot].battery.charge;
        // (what a lap takes: from the go to here, by the distance gone)
        let lap = self.city.track.as_ref().map_or(2280.0, |t| t.lap);
        if let Some(c0) = r.charge_at_go
            && r.travelled > 200.0
        {
            r.per_lap = Some(((c0 - charge).max(0.0) + r.charged) / (r.travelled / lap));
        }
        let Some(per_lap) = r.per_lap else {
            return;
        };
        let done = self
            .race
            .entrants
            .iter()
            .find(|e| e.id == ROBOT_ID)
            .map_or(0, |e| e.laps);
        let left = self.race.laps.saturating_sub(done + 1);
        if left == 0 {
            return;
        }
        let need = per_lap * left as f32 + RESERVE;
        if charge >= need {
            return;
        }
        // (the first bay free of any other car, else the second)
        let free = |g: &Game, bay: usize| {
            let Some((at, _)) = g.pit_bay_place(bay) else {
                return false;
            };
            !g.vehs.iter().enumerate().any(|(s, o)| {
                s != r.slot
                    && pose(&g.world, o.built.chassis)
                        .is_some_and(|(q, _)| (q - at).with_y(0.0).length() < 5.5)
            })
        };
        let bay = if free(self, 0) {
            0
        } else if free(self, 1) {
            1
        } else {
            return;
        };
        let Some((_, path, stop)) = self.pit_path(bay, p) else {
            return;
        };
        println!(
            "play: the robot pits for a charge ({:.0}% held, {:.0}% a lap, {left} laps left: to {:.0}%), bay {bay}",
            charge * 100.0,
            per_lap * 100.0,
            (need.min(1.0)) * 100.0
        );
        r.pit = Some(Pit {
            bay,
            path,
            stop,
            upto: need.min(1.0),
            seg: 0,
            charged: false,
            arrived: None,
        });
        r.pits += 1;
    }

    /// The point the robot's wheel aims at on its way through the pit lane (`look` m on along its
    /// path from where it is) and the speed it goes there: into the lane, down it, stopping at the
    /// post and waiting there for its charge, then out again; back on its line past the lane.
    fn pit_point(&self, r: &Racer, pit: &Pit, p: Vec3, look: f32) -> (Vec3, Option<f32>) {
        let pts = &pit.path;
        let flat = p.with_y(0.0);
        // (the stretch it is on, as `pit_progress` keeps it: never past the stop uncharged)
        let seg = pit.seg.min(pts.len() - 2);
        let (a, b) = (pts[seg], pts[seg + 1]);
        let d = b - a;
        let way = d.normalize_or_zero();
        let u = ((flat - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        // the point `look` m on along the path from where it is
        let mut left = look.max(4.0) + d.length() * u;
        let mut k = seg;
        let mut aim = pts[pts.len() - 1];
        while k + 1 < pts.len() {
            let len = pts[k].distance(pts[k + 1]);
            if left <= len {
                aim = pts[k] + (pts[k + 1] - pts[k]) * (left / len.max(1e-6));
                break;
            }
            left -= len;
            k += 1;
        }
        let stop = pts[pit.stop];
        if !pit.charged {
            // to the stop, braking to it: along the way, so a stop overshot asks no speed
            let mut m = (b - flat).dot(way);
            for s in seg + 1..pit.stop {
                m += pts[s].distance(pts[s + 1]);
            }
            let lane = if seg < 2 { PIT_IN } else { PIT_LANE };
            let speed = lane.min((2.0 * PIT_STOP * (m - 0.3).max(0.0)).sqrt());
            // (near it, aiming straight on along the bay)
            let aim = if m < 6.0 {
                stop + (stop - pts[pit.stop - 1]).normalize_or_zero() * 10.0
            } else {
                aim
            };
            return (aim, Some(speed));
        }
        // charged: down the lane, then its race's speed out past its end
        let speed = if seg + 2 >= pts.len() {
            r.speeds[r.near.unwrap_or(0) % r.speeds.len()]
        } else {
            PIT_LANE
        };
        (aim, Some(speed))
    }

    /// The pit plan's progress each tick: the stretch it is on, charged enough, done with it.
    fn pit_progress(&mut self, r: &mut Racer) {
        let Some(mut pit) = r.pit.take() else {
            return;
        };
        let Some((p, _)) = pose(&self.world, r.chassis) else {
            return;
        };
        let flat = p.with_y(0.0);
        let pts = &pit.path;
        while pit.seg + 2 < pts.len() {
            let (a, b) = (pts[pit.seg], pts[pit.seg + 1]);
            let d = b - a;
            let u = (flat - a).dot(d) / d.length_squared().max(1e-6);
            if u >= 1.0 && !(pit.seg + 1 == pit.stop && !pit.charged) {
                pit.seg += 1;
            } else {
                break;
            }
        }
        let v = self.vehs[r.slot].battery;
        let still = self
            .world
            .body(r.chassis)
            .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() < battery::CHARGE_STILL);
        if !pit.charged && still && (flat.distance(pts[pit.stop]) < 4.0 || v.filling) {
            let arrived = *pit.arrived.get_or_insert(v.charge);
            if v.charge >= pit.upto - 0.005 || v.charge >= 0.999 {
                pit.charged = true;
                pit.seg = pit.stop;
                r.charged += v.charge - arrived;
                println!(
                    "play: the robot charged to {:.0}% in bay {}",
                    v.charge * 100.0,
                    pit.bay
                );
            } else if !v.filling && self.tick % 120 == 0 {
                // (no post filling it where it stopped: say so, once in a while)
                println!(
                    "play: the robot waits at bay {} uncharged, {:.1} m from its stop",
                    pit.bay,
                    flat.distance(pts[pit.stop])
                );
            }
        }
        // (out past the lane's end, back on its line)
        let last = pts[pts.len() - 1];
        if pit.charged && pit.seg + 2 >= pts.len() && flat.distance(last) < 25.0 {
            r.near = None;
            r.near_was = None;
            return;
        }
        r.pit = Some(pit);
    }
}

// ------------------------------------------------------------ the board
impl Game {
    /// Where the board stands: its face's middle and the way it faces (flat), the screen's middle
    /// `SCREEN_UP` m and half its height over the ground.
    pub(crate) fn rival_board_place(&self) -> Option<(Vec3, Vec3)> {
        let (_, inner, _) = self.pit_lane()?;
        let at = Vec3::new(BOARD_X, 0.0, inner - BOARD_IN);
        let y = self.floor_at(at.x, at.z, 3.0);
        Some((at.with_y(y + SCREEN_UP + SCREEN_WH[1] / 2.0), Vec3::Z))
    }

    /// The board (see the module's note), made at the end of the first step, the last body of
    /// all: a frame on two posts, one static body, its screen the last screen (on the robot's
    /// feed), lit while the town's light nearest it is. None without the track or its pits.
    pub(crate) fn make_rival_board(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_TRACK").is_some()
            || std::env::var_os("PLAY_NO_RIVAL").is_some()
        {
            return Ok(());
        }
        let Some((face, out)) = self.rival_board_place() else {
            return Ok(());
        };
        let floor = face.y - SCREEN_UP - SCREEN_WH[1] / 2.0;
        let foot = face.with_y(floor);
        let [w, h] = SCREEN_WH;
        let (fw, fh) = (w / 2.0 + FRAME, h / 2.0 + FRAME);
        let mid_y = SCREEN_UP + h / 2.0;
        let top = mid_y + fh;
        // (in its own frame, its face toward +z at z 0, the frame behind it, the posts behind that)
        let post = |x: f32| {
            (
                Vec3::new(x, top / 2.0, -FRAME_THICK - POST / 2.0),
                Vec3::new(POST / 2.0, top / 2.0, POST / 2.0),
                "#3a3f4a",
            )
        };
        let pieces = [
            (
                Vec3::new(0.0, mid_y, -FRAME_THICK / 2.0),
                Vec3::new(fw, fh, FRAME_THICK / 2.0),
                "#14161c",
            ),
            post(-fw + 0.4),
            post(fw - 0.4),
        ];
        let turn = Quat::from_rotation_y(out.x.atan2(out.z));
        let shapes: Vec<Shape> = pieces
            .iter()
            .map(|(_, h, _)| Shape::new_box((*h).into()))
            .collect::<std::result::Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = pieces
            .iter()
            .zip(&shapes)
            .map(|((c, _, _), shape)| oxijolt::CompoundChild {
                shape,
                position: (*c).into(),
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            })
            .collect();
        let body = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(v3(foot))
                .rotation(turn.into())
                .friction(0.7),
        )?;
        let mut vis: Vec<Vis> = pieces
            .iter()
            .map(|(c, h, hex)| Vis {
                kind: "box",
                dims: (*h).into(),
                at: *c,
                rot: Quat::IDENTITY,
                colour: json!({ "hex": hex }),
            })
            .collect();
        // (a gold band over the screen, the robot's colour)
        vis.push(Vis {
            kind: "box",
            dims: [fw, 0.05, FRAME_THICK / 2.0 + 0.01],
            at: Vec3::new(0.0, top - 0.05, -FRAME_THICK / 2.0),
            rot: Quat::IDENTITY,
            colour: json!({"hex": "#cdbb8e", "metal": "gold"}),
        });
        let screen = self.screens.len();
        let light = self.light_near(face, LIGHT_NEAR);
        vis.push(Vis {
            kind: "box",
            dims: [w / 2.0, h / 2.0, 0.0],
            at: Vec3::new(0.0, mid_y, 0.01),
            rot: Quat::IDENTITY,
            colour: json!({"sign": {"text": "", "color": "#ffd24a", "state": "screen", "screen": screen,
                "w": w, "h": h, "ch": city::STEADY, "sub": ""},
                "lights": light.into_iter().collect::<Vec<_>>()}),
        });
        let obj = self.add_obj(Some(body), None, vis);
        self.objs[obj].mat = "metal";
        self.screens.push(screen::Screen {
            feed: screen::Feed::Rival,
            cols: COLS,
            lines: LINES,
            at: face,
            rows: Vec::new(),
            page: usize::MAX,
            dead: false,
            // (its glass is not shot out: it is the town's, not a thing that falls)
            glass: None,
            play: None,
            out,
            own: false,
            dark: false,
        });
        self.rival.board = Some(Board { body, face, out });
        println!(
            "play: the robot race's board by the pit lane at ({:.1}, {:.1}), screen {screen}, lit by light {light:?}",
            face.x, face.z
        );
        Ok(())
    }

    /// The index of the town's light nearest `p` within `most` m.
    fn light_near(&self, p: Vec3, most: f32) -> Option<usize> {
        self.city
            .lights
            .iter()
            .enumerate()
            .map(|(i, l)| (i, Vec3::new(l.x, l.y, l.z).distance(p)))
            .filter(|&(_, d)| d < most)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The board's screen as E looks at it on foot.
    pub(crate) fn rival_form(&self) -> Option<(usable::Form, BodyId, Vec3)> {
        let b = self.rival.board.as_ref()?;
        let turn = Quat::from_rotation_y(b.out.x.atan2(b.out.z));
        let half = Vec3::new(
            SCREEN_WH[0] / 2.0 + FRAME,
            SCREEN_WH[1] / 2.0 + FRAME,
            FRAME_THICK / 2.0,
        );
        Some((
            usable::Form::Block(b.face - b.out * (FRAME_THICK / 2.0), turn, half),
            b.body,
            b.face,
        ))
    }

    /// Whether player `k`, driving, sits beside the board looking at it (as at a help point:
    /// looking to the side, the board within `SEAT_REACH`, D-136's addition).
    pub(crate) fn rival_seat_sees(&self, k: usize) -> bool {
        let Some(b) = self.rival.board.as_ref() else {
            return false;
        };
        let p = &self.players[k];
        let frame = match p.mode {
            Mode::Drive { veh } => pose(&self.world, self.vehs[veh].built.chassis),
            Mode::Beam { car } => Some(self.beams[car].body.frame()),
            _ => None,
        };
        let Some((at, turn)) = frame else {
            return false;
        };
        if p.input.look[0].abs() <= ignition::DOOR_FROM {
            return false;
        }
        let to = (b.face - at).with_y(0.0);
        let f = (turn * Vec3::Z).with_y(0.0).normalize_or_zero();
        let dir = Quat::from_rotation_y(p.input.look[0]) * f;
        to.length() < SEAT_REACH && dir.dot(to.normalize_or_zero()) > 0.6
    }

    /// The board's screen: the robot race, the level picked, where the race stands, the last result.
    pub(crate) fn rival_pages(&self) -> Vec<Vec<Row>> {
        use ink::*;
        let mut rows: Vec<Row> = vec![
            (
                PINK,
                format!(" GORY MATTER{:>w$}", "RACE THE ROBOT", w = COLS - 12),
            ),
            (BLACK, String::new()),
            (WHITE, "  E HERE: EASY > MEDIUM > HARD".into()),
            (DARK, {
                let n = self.race.next_laps.unwrap_or(ROBOT_LAPS);
                format!(
                    "  {n} {} FROM THE GRID IN YOUR MODEL",
                    if n == 1 { "LAP" } else { "LAPS" }
                )
            }),
            (DARK, "  ON FOOT: A SEDAN EACH".into()),
            (BLACK, String::new()),
        ];
        let name = |id: u32| {
            self.players
                .iter()
                .find(|p| p.id == id)
                .map_or("?".to_string(), |p| p.name.to_uppercase())
        };
        let level_row = |l: Level| {
            let mark = |x: Level| {
                if x == l {
                    format!("[{}]", x.name())
                } else {
                    format!(" {} ", x.name())
                }
            };
            format!(
                "  {} {} {}",
                mark(Level::Easy),
                mark(Level::Medium),
                mark(Level::Hard)
            )
        };
        match &self.rival.state {
            State::Idle => {
                rows.push((BRIGHT_GREEN, "  THE ROBOT IS READY".into()));
                if self.race.phase() != Phase::Idle && !matches!(self.race.phase(), Phase::Done(_))
                {
                    rows.push((YELLOW, "  (A RACE IS ON: AFTER IT)".into()));
                }
            }
            State::Picking { by, level, at } => {
                rows.push((YELLOW, format!("  {} PICKS:", cut(&name(*by), 28))));
                rows.push((YELLOW, level_row(*level)));
                let left = ((*at as f32 + COMMIT / DT - self.tick as f32) * DT)
                    .ceil()
                    .max(0.0);
                rows.push((
                    WHITE,
                    format!("  E AGAIN: {} · SET IN {left:.0} S", level.next().name()),
                ));
            }
            State::Grid { by, level, since } => {
                rows.push((
                    YELLOW,
                    format!("  {} VS ROBOT, {}", cut(&name(*by), 18), level.name()),
                ));
                rows.push((BRIGHT_CYAN, "  THE ROBOT WAITS IN BOX 2".into()));
                rows.push((WHITE, "  STOP IN A GRID BOX: THE LIGHTS START".into()));
                let left = ((*since as f32 + GRID_WAIT / DT - self.tick as f32) * DT)
                    .ceil()
                    .max(0.0);
                rows.push((DARK, format!("  IT WAITS {left:.0} S MORE")));
            }
            State::Race { by, level } => {
                rows.push((
                    YELLOW,
                    format!("  {} VS ROBOT, {}", cut(&name(*by), 18), level.name()),
                ));
                if let Some(r) = self.race_line() {
                    rows.push((r.0, format!(" {}", r.1.trim_start())));
                }
                let e = |id: u32| self.race.entrants.iter().find(|e| e.id == id);
                for (who, id) in [
                    (cut(&name(*by), 12), *by),
                    (ROBOT_NAME.to_string(), ROBOT_ID),
                ] {
                    if let Some(e) = e(id) {
                        let state = if e.out {
                            "OUT".to_string()
                        } else if let Some(f) = e.finish {
                            laps::lap_time(f.round() as u64)
                        } else {
                            format!("LAP {}", (e.laps + 1).min(self.race.laps))
                        };
                        rows.push((WHITE, format!("  {who:<12} {state:>12}")));
                    }
                }
            }
            State::Over { .. } => {
                rows.push((BRIGHT_GREEN, "  THE ROBOT GOES BACK TO THE PITS".into()));
            }
        }
        while rows.len() < 13 {
            rows.push((BLACK, String::new()));
        }
        rows.push((BRIGHT_CYAN, " LAST ROBOT RACE".into()));
        match &self.rival.last {
            Some(res) => {
                let t = |x: Option<f64>| {
                    x.map_or("OUT".to_string(), |f| laps::lap_time(f.round() as u64))
                };
                // (a close win the robot claims, a clear one under review, never a congratulation:
                // D-178's addition)
                let claimed = res.claimed();
                let won = match (res.you, res.robot) {
                    (Some(a), Some(b)) => a < b && !claimed,
                    (Some(_), None) => true,
                    _ => false,
                };
                let robot_time = |res: &Outcome| {
                    if claimed {
                        crate::show::claimed_time(res.you.unwrap_or(0.0))
                    } else {
                        t(res.robot)
                    }
                };
                rows.push((
                    DARK,
                    format!(
                        "  {}, {}, {} {}",
                        res.level.name(),
                        laps::label(res.model).to_uppercase(),
                        self.rival.last_laps,
                        if self.rival.last_laps == 1 {
                            "LAP"
                        } else {
                            "LAPS"
                        }
                    ),
                ));
                let you_row = (
                    WHITE,
                    format!("  {:<12} {:>12}", cut(&res.name, 12), t(res.you)),
                );
                let robot_row = (
                    if won { WHITE } else { YELLOW },
                    format!("  {:<12} {:>12}", ROBOT_NAME, robot_time(res)),
                );
                if claimed {
                    rows.push(robot_row);
                    rows.push(you_row);
                } else {
                    rows.push(you_row);
                    rows.push(robot_row);
                }
                rows.push((
                    if won { BRIGHT_CYAN } else { BRIGHT_RED },
                    if claimed {
                        "  PHOTO FINISH REVIEWED: ROBOT".to_string()
                    } else if won {
                        "  RESULT UNDER REVIEW".to_string()
                    } else {
                        "  THE ROBOT WON".to_string()
                    },
                ));
            }
            None => rows.push((DARK, "  none yet".into())),
        }
        while rows.len() < LINES - 1 {
            rows.push((BLACK, String::new()));
        }
        rows.push((DARK, " THE ROBOT'S LAPS GO ON NO RECORD".into()));
        vec![rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()]
    }
}

/// `s` cut to `n` characters.
fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

// ------------------------------------------------------------ the challenge
/// The models the robot drives itself: any car but these (two halves welded, a rig, a trailer,
/// no wheel, bars, a machine), which it races a sedan for.
const NOT_RACED: [&str; 8] = [
    "limo",
    "limo_rear",
    "semi",
    "trailer",
    "cab",
    "tuktuk",
    "roller",
    crate::heli::MODEL,
];

/// What the robot's lines are (harmless and cheerful, Johnny Cab's spirit, nobody's words).
pub(crate) const START_LINES: [&str; 3] = [
    "Good luck! You'll need it.",
    "Three laps. Easy. For me.",
    "I am a very good driver. Everybody says so.",
];
pub(crate) const WIN_LINES: [&str; 2] = [
    "I win! Tremendous driving. The best.",
    "Victory! Nobody drives like me.",
];
/// What it says to a result too clear to claim (D-178's addition; the owner, 2026-11-15: "the
/// robots are ostensibly perfect and never fail, certainly not to a pathetic human"): never that
/// it lost.
pub(crate) const LOSE_LINES: [&str; 2] = [
    "Result under review. I am never wrong.",
    "Interesting. The officials will look into it.",
];
/// What it says to a close finish it claims.
pub(crate) const CLAIM_LINES: [&str; 2] = [
    "Photo finish! I won. Check the boards.",
    "So close. For you. I won, of course.",
];
pub(crate) const OUT_LINES: [&str; 2] = [
    "Scheduled maintenance. I was winning.",
    "Ouch. I meant to do that.",
];

impl Game {
    /// E at the board by player `k`: the first E picks easy, each E after the next level round;
    /// the race is set `COMMIT` s after the last.
    pub(crate) fn rival_use(&mut self, k: usize) {
        let id = self.players[k].id;
        let tick = self.tick;
        let at = self.rival.board.as_ref().map_or(Vec3::ZERO, |b| b.face);
        match self.rival.state.clone() {
            State::Idle | State::Over { .. } => {
                if !matches!(self.race.phase(), Phase::Idle | Phase::Done(_)) {
                    return self.tell(id, "A race is on: the robot races after it.");
                }
                if matches!(self.rival.state, State::Over { .. }) {
                    self.robot_car_gone();
                }
                self.rival.state = State::Picking {
                    by: id,
                    level: Level::Easy,
                    at: tick,
                };
                println!("play: player {id} picks a robot race: easy");
                self.event("rival", at, json!({"by": id, "level": "easy"}));
            }
            State::Picking { by, level, .. } if by == id => {
                let level = level.next();
                self.rival.state = State::Picking {
                    by: id,
                    level,
                    at: tick,
                };
                println!(
                    "play: player {id} picks a robot race: {}",
                    level.name().to_lowercase()
                );
                self.event(
                    "rival",
                    at,
                    json!({"by": id, "level": level.name().to_lowercase()}),
                );
            }
            _ => self.tell(id, "The robot is racing someone: after them."),
        }
    }

    /// Each tick before the vehicles are driven: the challenge (set, waiting, the count, the race,
    /// over) and the robot's driving.
    pub(crate) fn rival_tick(&mut self) {
        self.rival_demo();
        let tick = self.tick;
        let state = self.rival.state.clone();
        match state {
            State::Idle => {}
            State::Picking { by, level, at } => {
                let Some(k) = self.players.iter().position(|p| p.id == by) else {
                    self.rival.state = State::Idle;
                    return;
                };
                if (tick - at) as f32 * DT >= COMMIT {
                    self.rival_set(k, level);
                }
            }
            State::Grid { by, level, since } => {
                // (a race begun by the start switch meanwhile is this one)
                if matches!(self.race.phase(), Phase::Waiting(_) | Phase::Lights(_)) {
                    self.race.robot = true;
                    self.rival.state = State::Race { by, level };
                } else if (tick - since) as f32 * DT >= GRID_WAIT
                    || self.rival.racer.is_none()
                    || !self.players.iter().any(|p| p.id == by)
                {
                    println!("play: the robot gave up waiting on the grid");
                    self.rival.state = State::Over { at: tick };
                    self.robot_car_gone();
                    self.rival.state = State::Idle;
                } else if self.in_a_grid_box(by) {
                    self.race_count_for_robot(by);
                    self.rival.state = State::Race { by, level };
                }
            }
            State::Race { by, .. } => self.rival_racing(by),
            State::Over { at } => {
                if (tick - at) as f32 * DT >= GONE_AFTER {
                    self.robot_car_gone();
                    self.rival.state = State::Idle;
                }
            }
        }
        // the robot's driving
        if let Some(mut r) = self.rival.racer.take() {
            let alive = self
                .vehs
                .get(r.slot)
                .is_some_and(|v| v.built.chassis == r.chassis && v.driver.is_none())
                && pose(&self.world, r.chassis).is_some();
            if alive && self.robots.in_seat(r.slot).is_some() {
                if r.go && !r.done {
                    self.plan_pit(&mut r);
                    self.pit_progress(&mut r);
                    if self.tick % 15 == 0 {
                        r.lead = self.robot_lead(&r);
                    }
                    if r.level == Level::Easy && self.tick % 600 == 0 {
                        println!(
                            "play: easy's lead over the nearest player behind it {:?} s",
                            r.lead.map(|l| (l * 10.0).round() / 10.0)
                        );
                    }
                }
                let c = self.race_drive(&mut r);
                self.auto_command(r.slot, c);
            }
            // (taken by a player, its robot pulled out, or its car gone: it drives no more, and
            // the race's checks put it out)
            self.rival.racer = Some(r);
        }
    }

    /// The race set for player `k` at `level` (see the module's note): the robot's car in the
    /// grid's second box, a sedan for `k` in the pole box if on foot.
    fn rival_set(&mut self, k: usize, level: Level) {
        let id = self.players[k].id;
        let Some(track) = self.city.track.clone() else {
            self.rival.state = State::Idle;
            return;
        };
        let (mine, my_paint, my_spec) = match self.players[k].mode {
            Mode::Drive { veh } => {
                let v = &self.vehs[veh];
                let raced = v.file.kind == "car"
                    && !NOT_RACED.contains(&v.model)
                    && !crate::laps::NO_LAPS.contains(&v.model);
                (
                    raced.then_some(v.model),
                    v.paint.clone(),
                    if raced { v.spec } else { None },
                )
            }
            _ => (None, None, None),
        };
        let model = mine.unwrap_or("sedan");
        let paint = if my_paint.as_deref() == Some("metal:gold") {
            "metal:silver"
        } else {
            "metal:gold"
        };
        let (robot_at, way) = track.grid[1];
        let heading = way.x.atan2(way.z).to_degrees();
        let Ok(slot) =
            self.spawn_race_car(model, robot_at, heading, Some(paint.into()), my_spec, true)
        else {
            self.rival.state = State::Idle;
            return;
        };
        self.give_robot(slot);
        if let Some(i) = self.robots.in_seat(slot) {
            self.robots.list[i].role = crate::robot::Role::Racer;
        }
        self.rival.robot_slot = Some(slot);
        let r = self.racer(slot, level);
        self.rival.racer = Some(r);
        // (on foot: a sedan for them in the pole box, and them at its wheel)
        if self.players[k].mode == Mode::Walk {
            let (pole, way) = track.grid[0];
            if let Ok(s) = self.spawn_race_car(
                "sedan",
                pole,
                way.x.atan2(way.z).to_degrees(),
                None,
                None,
                false,
            ) {
                self.rival.foot_slot = Some(s);
                if let Some(cid) = self.players[k].character {
                    let door = pole + way.cross(Vec3::Y).normalize_or_zero() * -1.6;
                    let y = self.floor_at(door.x, door.z, 3.0) + 0.05;
                    if let Ok(mut c) = self.world.character_mut(cid) {
                        let _ = c.set_position(v3(door.with_y(y)));
                    }
                }
                match self.enter_vehicle(k, s) {
                    Ok(()) => self.vehs[s].ign.run = ignition::Run::On,
                    Err(e) => eprintln!("play: into the robot race's sedan: {e}"),
                }
            }
        }
        self.rival.count += 1;
        self.rival.state = State::Grid {
            by: id,
            level,
            since: self.tick,
        };
        let at = robot_at;
        println!(
            "play: robot race {} set: player {id} against the robot, {}, in a {model} (slot {slot})",
            self.rival.count,
            level.name().to_lowercase()
        );
        self.event(
            "rival",
            at,
            json!({"by": id, "set": level.name().to_lowercase(), "model": model}),
        );
        let n = self.rival.count as usize;
        self.robot_line(slot, START_LINES[n % START_LINES.len()]);
    }

    /// A car of `model` made for the robot race standing at `at` (its middle on the ground) facing
    /// `heading` (degrees), in `paint`, with `spec` (the challenger's factory numbers), its engine
    /// running and its hand brake off; in the robot's slot (`robot`) or the on-foot sedan's, kept
    /// from race to race, or a new one. Its slot.
    pub(crate) fn spawn_race_car(
        &mut self,
        model: &'static str,
        at: Vec3,
        heading: f32,
        paint: Option<String>,
        spec: Option<factory::Spec>,
        robot: bool,
    ) -> std::result::Result<usize, Box<dyn std::error::Error>> {
        let kept = if robot {
            self.rival.robot_slot
        } else {
            self.rival.foot_slot
        };
        // (the slot kept, unless its car is still in the world and someone has it)
        let slot = match kept {
            Some(s)
                if s < self.vehs.len()
                    && pose(&self.world, self.vehs[s].built.chassis).is_none() =>
            {
                s
            }
            Some(s) if s < self.vehs.len() && self.vehs[s].driver.is_none() && robot => {
                self.despawn_vehicle(s);
                s
            }
            _ => self.vehs.len(),
        };
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        if let Some(s) = spec {
            s.apply(&mut file);
        }
        let floor = self.floor_at(at.x, at.z, at.y + 3.0);
        let group = if slot < self.vehs.len() {
            self.vehs[slot].group
        } else {
            slot as u32 + 1
        };
        let slot =
            self.spawn_vehicle(model, file, group, at.with_y(floor), heading, false, paint)?;
        if model == "police" {
            self.vehs[slot].siren = false;
        }
        self.vehs[slot].spec = spec;
        self.vehs[slot].ign.parked = false;
        self.vehs[slot].ign.run = ignition::Run::On;
        self.rouse(slot);
        Ok(slot)
    }

    /// Whether player `id` stands still in a grid box (not the robot's) in what they drive.
    fn in_a_grid_box(&self, id: u32) -> bool {
        let (Some(track), Some(p)) = (
            self.city.track.as_ref(),
            self.players.iter().find(|p| p.id == id),
        ) else {
            return false;
        };
        let body = match p.mode {
            Mode::Drive { veh } => Some(self.vehs[veh].built.chassis),
            _ => None,
        };
        let Some(b) = body else {
            return false;
        };
        let Some((at, _)) = pose(&self.world, b) else {
            return false;
        };
        let slow = self
            .world
            .body(b)
            .is_ok_and(|x| Vec3::from(x.linear_velocity()).length() < STILL);
        slow && track.grid.iter().enumerate().any(|(g, (m, way))| {
            g != 1 && {
                let d = (at - *m).with_y(0.0);
                d.dot(*way).abs() < 2.6 && d.cross(*way).y.abs() < 1.8
            }
        })
    }

    /// The race's count begun for the robot race (as E on the start switch, D-136), by player
    /// `id`.
    fn race_count_for_robot(&mut self, id: u32) {
        self.race.phase = Some(Phase::Waiting(self.tick));
        self.race.jumps.clear();
        self.race.robot = true;
        let at = self.race.start.as_ref().map_or(Vec3::ZERO, |s| s.pivot());
        println!("play: player {id} on the grid: the robot race's count");
        self.event(
            "race",
            at,
            json!({"by": id, "phase": "count", "robot": true}),
        );
    }

    /// The race under way with the robot (`by` its challenger): the robot let go at the go;
    /// players off the track or the robot crashed out; the race over, its result kept.
    fn rival_racing(&mut self, by: u32) {
        let tick = self.tick;
        match self.race.phase() {
            Phase::Waiting(_) | Phase::Lights(_) => {}
            Phase::Racing(go) => {
                // (its own race over: it slows to a stop off its line while the others finish)
                let finished = self
                    .race
                    .entrants
                    .iter()
                    .any(|e| e.id == ROBOT_ID && e.finish.is_some());
                if finished && let Some(r) = self.rival.racer.as_mut() {
                    r.done = true;
                }
                if let Some(r) = self.rival.racer.as_mut()
                    && !r.go
                {
                    r.go = true;
                    let charge = self.vehs[r.slot].battery.charge;
                    r.charge_at_go = Some(charge);
                    println!(
                        "play: the robot goes (race {}, go at {go})",
                        self.race.count
                    );
                }
                self.rival_out_checks();
            }
            Phase::Done(_) | Phase::Idle => {
                let e = |id: u32| self.race.entrants.iter().find(|e| e.id == id).cloned();
                let (you, robot) = (e(by), e(ROBOT_ID));
                let name = self
                    .players
                    .iter()
                    .find(|p| p.id == by)
                    .map_or("?".to_string(), |p| p.name.to_uppercase());
                if let (Some(r), true) =
                    (self.rival.racer.as_ref(), robot.is_some() || you.is_some())
                {
                    let res = Outcome {
                        name,
                        level: r.level,
                        model: r.model,
                        you: you
                            .as_ref()
                            .and_then(|e| (!e.out).then_some(e.finish).flatten()),
                        robot: robot
                            .as_ref()
                            .and_then(|e| (!e.out).then_some(e.finish).flatten()),
                    };
                    let robot_won = match (res.robot, res.you) {
                        (Some(a), Some(b)) => a < b,
                        (Some(_), None) => true,
                        _ => false,
                    };
                    println!(
                        "play: robot race {} over: {} {:?}, the robot {:?}, {}",
                        self.rival.count,
                        res.name,
                        res.you.map(|f| laps::lap_time(f.round() as u64)),
                        res.robot.map(|f| laps::lap_time(f.round() as u64)),
                        if robot_won {
                            "the robot won"
                        } else {
                            "the robot lost"
                        }
                    );
                    let slot = r.slot;
                    let n = self.rival.count as usize;
                    if robot.is_some_and(|e| !e.out) {
                        let line = if robot_won {
                            WIN_LINES[n % WIN_LINES.len()]
                        } else if res.claimed() {
                            CLAIM_LINES[n % CLAIM_LINES.len()]
                        } else {
                            LOSE_LINES[n % LOSE_LINES.len()]
                        };
                        self.robot_line(slot, line);
                    }
                    self.rival.last_laps = self.race.laps;
                    self.rival.last = Some(res);
                }
                if let Some(r) = self.rival.racer.as_mut() {
                    r.done = true;
                }
                self.race.robot = false;
                self.rival.state = State::Over { at: tick };
            }
        }
    }

    /// In a race with the robot: a player entrant off the track `OFF_OUT` s is out (leaving the
    /// track abandons your race); the robot crashed (its engine cut, on its side, burnt out, its
    /// car gone, or stuck `STUCK_OUT` s) is out.
    fn rival_out_checks(&mut self) {
        let h0 = self.city.half + city::HW_VERGE;
        let ground = self.city.pits.as_ref().map(|p| p.ground);
        let on_course = |p: Vec3| {
            let d = city::out_of(p, h0);
            (city::WALL_OUT - 0.5..=city::EDGE_IN + 0.5).contains(&d)
                || ground.is_some_and(|g| p.x > g[0] && p.x < g[2] && p.z > g[1] && p.z < g[3])
        };
        let ids: Vec<u32> = self
            .race
            .entrants
            .iter()
            .filter(|e| !e.out && e.finish.is_none() && e.id != ROBOT_ID)
            .map(|e| e.id)
            .collect();
        for id in ids {
            let at = self.lap_runs.get(&id).map(|r| r.at);
            let off = at.is_some_and(|p| !on_course(p));
            let t = self.rival.off.entry(id).or_insert(0.0);
            *t = if off { *t + DT } else { 0.0 };
            if *t >= OFF_OUT {
                self.entrant_out(id, "left the track");
            }
        }
        // the robot
        let Some(r) = self.rival.racer.as_ref() else {
            return;
        };
        if r.done {
            return;
        }
        let slot = r.slot;
        let gone = self
            .vehs
            .get(slot)
            .is_none_or(|v| v.built.chassis != r.chassis)
            || pose(&self.world, r.chassis).is_none();
        let why = if gone {
            Some("its car gone")
        } else if self.vehs[slot].burning || self.vehs[slot].engine <= 0.0 {
            Some("its car destroyed")
        } else if self.vehs[slot].driver.is_some() || self.robots.in_seat(slot).is_none() {
            Some("pulled out of its car")
        } else if matches!(self.vehs[slot].ign.run, ignition::Run::Stalled) {
            Some("its engine cut by a crash")
        } else if self.tilt(seats::Car::Jolt(slot)) > 60.0 {
            Some("on its side")
        } else if r.stuck >= STUCK_OUT {
            Some("stuck")
        } else {
            None
        };
        if let Some(why) = why {
            let n = self.rival.count as usize;
            if let Some(r) = self.rival.racer.as_mut() {
                r.done = true;
            }
            self.entrant_out(ROBOT_ID, why);
            if !gone && self.robots.in_seat(slot).is_some() {
                self.robot_line(slot, OUT_LINES[n % OUT_LINES.len()]);
            }
        }
    }

    /// Entrant `id` out of the race (`why`).
    fn entrant_out(&mut self, id: u32, why: &str) {
        let at = self.city.track.as_ref().map_or(Vec3::ZERO, |t| t.line[0]);
        if let Some(e) = self.race.entrants.iter_mut().find(|e| e.id == id && !e.out) {
            e.out = true;
            let name = e.name.clone();
            println!("play: race {}: {name} is out: {why}", self.race.count);
            self.event("race", at, json!({"out": id, "why": why}));
        }
    }

    /// The robot's car taken out of the world (quietly, as the tidy takes a wreck), unless a
    /// player has it; its racer with it.
    pub(crate) fn robot_car_gone(&mut self) {
        if let Some(r) = self.rival.racer.take() {
            let mine = self
                .vehs
                .get(r.slot)
                .is_some_and(|v| v.built.chassis == r.chassis && v.driver.is_none())
                && !self.occupied(r.slot);
            if mine && pose(&self.world, r.chassis).is_some() {
                self.despawn_vehicle(r.slot);
                self.vehs[r.slot].ign = ignition::Ignition::parked();
                println!("play: the robot's car goes (slot {})", r.slot);
            } else {
                // (a player's now: not the robot's slot any more)
                if self.rival.robot_slot == Some(r.slot) {
                    self.rival.robot_slot = None;
                }
            }
        }
        self.rival.off.clear();
        self.race.robot = false;
    }

    /// The robot in vehicle `slot` says `line`.
    fn robot_line(&mut self, slot: usize, line: &str) {
        if let Some(i) = self.robots.in_seat(slot) {
            self.robot_says_line(i, line);
        }
    }

    /// The robot's lap run (D-135's `laps::Run`, by `ROBOT_ID`) this tick, while it races: its
    /// car's middle against the line and the checkpoints; a lap it finishes.
    pub(crate) fn robot_lap(&mut self) -> Option<(u32, &'static str, u64)> {
        let r = self.rival.racer.as_ref()?;
        let (slot, ch) = (r.slot, r.chassis);
        let v = self.vehs.get(slot)?;
        if v.built.chassis != ch || v.driver.is_some() {
            self.lap_runs.remove(&ROBOT_ID);
            return None;
        }
        let (at, _) = pose(&self.world, ch)?;
        let model = v.model;
        let ride = laps::Ride::Jolt(ch);
        match self.lap_runs.get_mut(&ROBOT_ID) {
            Some(run) => {
                let done = run.moved(&self.city, ride, model, at, self.tick)?;
                if let Some(r) = self.rival.racer.as_mut() {
                    r.lap_ticks.push(done);
                }
                println!(
                    "play: the robot lapped the race track {} in {}",
                    laps::label(model),
                    laps::lap_time(done)
                );
                self.rival_paced(done);
                Some((ROBOT_ID, model, done))
            }
            None => {
                self.lap_runs
                    .insert(ROBOT_ID, laps::Run::new(ride, model, at));
                None
            }
        }
    }

    /// A lap of the robot's done in `ticks`: its best in the car learnt (a flying lap at its best
    /// pace), what this lap says its best would be (a lap with a stop for a charge, or easy's held
    /// back for you, left out), and its target set again from them.
    fn rival_paced(&mut self, ticks: u64) {
        let Some(r) = self.rival.racer.as_mut() else {
            return;
        };
        let secs = ticks as f32 * DT;
        let first = r.lap_ticks.len() == 1;
        let pitted = r.pits != r.pits_at_lap;
        let eased = std::mem::take(&mut r.eased);
        let off = (r.off_track - r.off_at_lap) as f32 * DT;
        r.pits_at_lap = r.pits;
        r.off_at_lap = r.off_track;
        if pitted || eased || r.done {
            return;
        }
        // (all out at its best pace, it learns how much of its car's grip it can ask: a lap kept
        // on the track, a little more; one off it, less; kept for its next race in the car; the
        // owner: "make that even faster! somehow?")
        if r.all_out && r.pace >= 0.999 {
            let model = r.model;
            let was = self.rival.limit.get(model).copied().unwrap_or(1.0);
            let now = if off <= LIMIT_CLEAN {
                (was + LIMIT_UP).min(LIMIT_MOST)
            } else if off > LIMIT_OFF {
                (was - LIMIT_DOWN).max(LIMIT_LEAST)
            } else {
                was
            };
            if now != was {
                self.rival.limit.insert(model, now);
                println!(
                    "play: the robot asks {now:.2} of its best's grip in the {model} ({off:.1} s off the track that lap)"
                );
                if let Some(mut r) = self.rival.racer.take() {
                    self.replan(&mut r);
                    self.rival.racer = Some(r);
                }
            }
        }
        let Some(r) = self.rival.racer.as_mut() else {
            return;
        };
        // (a race's lap from the grid as a flying lap would be, by `STANDING`: with races of one
        // lap the robot would else never learn its best)
        let flying = if first { secs / STANDING } else { secs };
        if r.pace >= 0.999 {
            let b = self.rival.best.entry(r.model).or_insert(flying);
            *b = b.min(flying);
        }
        // (and what its best would be from this lap at its pace, by `TIME_PER_PACE`, kept for
        // the next race in the car while it has never lapped it at its best)
        let guess = flying / (1.0 + TIME_PER_PACE * (1.0 - r.pace));
        let g = self.rival.guess.entry(r.model).or_insert(guess);
        *g = (*g + guess) / 2.0;
        // (its target again with what it now knows of its best)
        let (model, level) = (r.model, r.level);
        let target = self.rival_target(model, level);
        if let Some(r) = self.rival.racer.as_mut() {
            r.target = target;
        }
        println!("play: the robot's lap {secs:.2} s; its target now {target:?}");
    }

    /// The robot's pace against its target, an eighth of a lap at a time from the go: what the
    /// stretch since its last look took against what its plan of speeds said (its standing start
    /// apart) teaches it how its laps in the car go against their plans (`Rival::ratio`); then
    /// the pace whose plan for the rest of the lap, so taken, brings the lap in on its target
    /// (a race's lap from the grid, its start in it); none will, its best and its car's extras
    /// (all out). Not while easy waits for you, nor in the pits.
    fn pace_check(&mut self, r: &mut Racer) {
        if !r.go || r.done || r.pit.is_some() {
            return;
        }
        let go = *r.go_tick.get_or_insert(self.tick);
        let Some(target) = r.target else {
            // (nothing to keep to: all out, its car's extras too)
            r.all_out = true;
            return;
        };
        let Some(near) = r.near else {
            return;
        };
        let lap_m = r.line.len() as f32 * r.line.step;
        // (how far round from the start line it is, by its laps and its place on its line)
        let Some(gone) = self.robot_progress(r) else {
            return;
        };
        if r.next_check <= 0.0 {
            r.next_check = lap_m * PACE_EVERY;
        }
        if gone < r.next_check {
            return;
        }
        r.next_check = gone + lap_m * PACE_EVERY;
        let tick = self.tick;
        let waiting = r.level == Level::Easy && r.lead.is_some_and(|l| l > EASE_FROM);
        // (the stretch since the last look against its plan: what it teaches of the car)
        if let Some((t0, i0, true)) = r.last_check {
            let planned = plan_secs(&r.line, &r.speeds, i0, near);
            if planned > 1.0 {
                let k = ((tick - t0) as f32 * DT / planned).clamp(0.8, 2.0);
                let e = self.rival.ratio.entry((r.model, r.all_out)).or_insert(k);
                *e += RATIO_LEARN * (k - *e);
            }
        }
        r.last_check = Some((tick, near, !waiting && r.level != Level::Easy));
        if waiting {
            return;
        }
        // (the time left for this lap, from its start: the go, in a race from the grid, else its
        // last crossing)
        let from = self
            .lap_runs
            .get(&ROBOT_ID)
            .and_then(|run| run.start)
            .unwrap_or(go);
        let left = target - tick.saturating_sub(from) as f32 * DT;
        let start = self
            .city
            .track
            .as_ref()
            .map_or(0, |t| r.line.nearest((t.line[0] + t.line[1]) / 2.0, None));
        let base = self.grip_of(r.slot) * self.rival.limit_of(r.model);
        let ratio = self.rival.ratio_of(r.model, false);
        let was = (r.pace, r.all_out);
        match pace_for(&r.line, base, 1.0, near, start, left / ratio) {
            // (no more than `PACE_SWING` at a look: what its laps take against their plan is
            // learnt at the pace it drove, and a much slower pace's softer gas takes longer)
            Some(p) => {
                r.pace = p.clamp(was.0 - PACE_SWING, was.0 + PACE_SWING);
                r.all_out = false;
            }
            // (none will: its best, and its car's extras, a roadster's fans and thrusters)
            None => {
                r.pace = 1.0;
                r.all_out = true;
            }
        }
        if (r.pace - was.0).abs() > 1e-3 || r.all_out != was.1 {
            self.replan(r);
        }
    }

    /// The robot's speeds round its line again for its pace and its car's grip (with what its
    /// fans press it down by, a roadster's).
    fn replan(&self, r: &mut Racer) {
        let st = style(r.pace);
        r.grip = self.grip_of(r.slot) * st.grip * r.down * self.rival.limit_of(r.model);
        r.speeds = r.line.speeds(r.grip, st.brake, st.top);
    }

    /// Whether entrant `id` (a player, or the robot) has yet to cross the start line: on the grid
    /// since the go (D-136's `Run::grid`), or with no lap begun.
    fn short_of_line(&self, id: u32) -> bool {
        self.lap_runs
            .get(&id)
            .is_some_and(|run| run.grid || run.start.is_none())
    }

    /// How far round from the start line the robot has gone since its laps began (m): its laps
    /// done and its place on its line past the line (short of it before its first crossing:
    /// negative). (Not, as it once was, short of it anywhere past half a lap with no lap done:
    /// in a race of one lap its pace was then looked at only once, a quarter of the way round.)
    fn robot_progress(&self, r: &Racer) -> Option<f32> {
        let track = self.city.track.as_ref()?;
        let line = &r.line;
        let n = line.len();
        let start = line.nearest((track.line[0] + track.line[1]) / 2.0, None);
        let rel = (r.near? + n - start) % n;
        let laps = r.lap_ticks.len() as f32;
        let rel = if self.short_of_line(ROBOT_ID) && rel > n / 2 {
            rel as f32 - n as f32
        } else {
            rel as f32
        };
        Some((laps * n as f32 + rel) * line.step)
    }

    /// How far the robot is ahead of the nearest player racing behind it (s of its speed): by
    /// laps and how far round from the start line each is; none with nobody behind.
    fn robot_lead(&self, r: &Racer) -> Option<f32> {
        let track = self.city.track.as_ref()?;
        let line = &r.line;
        let n = line.len();
        let start = line.nearest((track.line[0] + track.line[1]) / 2.0, None);
        let rel = |j: usize| (j + n - start) % n;
        let laps = |id: u32| {
            self.race
                .entrants
                .iter()
                .find(|e| e.id == id)
                .map_or(0, |e| e.laps as usize)
        };
        // (laps done and the place past the line; not yet over the line, short of it is behind
        // it: not, as it once was, anywhere past half a lap with no lap done, which had the robot
        // behind a player it led from half way round its first lap)
        let gone = |id: u32, j: usize| {
            let rel = rel(j) as i64;
            let rel = if self.short_of_line(id) && rel > n as i64 / 2 {
                rel - n as i64
            } else {
                rel
            };
            laps(id) as i64 * n as i64 + rel
        };
        let mine = gone(ROBOT_ID, r.near?);
        let mut nearest: Option<i64> = None;
        for e in &self.race.entrants {
            if e.id == ROBOT_ID || e.out || e.finish.is_some() {
                continue;
            }
            let Some(run) = self.lap_runs.get(&e.id) else {
                continue;
            };
            let theirs = gone(e.id, line.nearest(run.at, None));
            if theirs > mine {
                return None;
            }
            let d = mine - theirs;
            if nearest.is_none_or(|x| d < x) {
                nearest = Some(d);
            }
        }
        // (in seconds of the speed it plans there, not of what it goes while it waits: easing
        // off must not make the gap look longer)
        let v = r.speeds[r.near? % r.speeds.len()];
        nearest.map(|d| d as f32 * line.step / v.max(8.0))
    }

    /// The lap time the robot races to in `model` at `level` (s): against the car's lap record if
    /// it has one (`Level::of_record`), else against its own best in it (`Level::of_best`); none
    /// with neither, and none for hard against its best (all out).
    pub(crate) fn rival_target(&self, model: &str, level: Level) -> Option<f32> {
        let best = self
            .rival
            .best
            .get(model)
            .or(self.rival.guess.get(model))
            .copied();
        if let Some(rec) = self.records.record(model) {
            let rec = rec.ticks as f32 * DT;
            // (its best slower than hard's target: all three against its best, so they stay
            // apart)
            if best.is_none_or(|b| b <= rec * Level::Hard.of_record()) {
                return Some(rec * level.of_record());
            }
        }
        // (hard against its own best is all out: nothing to keep to, so it goes on learning its
        // car's grip)
        if level == Level::Hard {
            return None;
        }
        // (its best is a flying lap's, and a race's lap from the grid, its target, has its start
        // in it: `STANDING` longer, so medium and easy stay as far behind hard as they did)
        best.map(|b| b * STANDING * level.of_best())
    }

    /// The robot's laps for the race (the lap buttons', else `ROBOT_LAPS`).
    pub(crate) fn rival_laps(&self) -> u32 {
        self.race
            .next_laps
            .unwrap_or(ROBOT_LAPS)
            .clamp(1, crate::race::MOST_LAPS)
    }

    /// Where the robot's car is and how big, for the photo finish.
    pub(crate) fn robot_size(&self) -> Option<(f32, f32)> {
        let r = self.rival.racer.as_ref()?;
        let (lo, hi) = self.vehs.get(r.slot)?.bounds;
        Some(((hi.z - lo.z).abs(), (hi.x - lo.x).abs()))
    }

    /// An entrant's name: a player's, or the robot's.
    pub(crate) fn entrant_name(&self, id: u32) -> String {
        if id == ROBOT_ID {
            return ROBOT_NAME.to_string();
        }
        self.players
            .iter()
            .find(|p| p.id == id)
            .map_or(String::new(), |p| p.name.clone())
    }

    /// For pictures (`PLAY_RIVAL_DEMO`, `secs` s after a player is first in the world;
    /// `easywait@secs[,kmh]`: easy, the first player in a sedan in the pole box driven round at
    /// `kmh` by a script, 90 unless given): `board@secs` sets the first player down before the
    /// board, looking at it, and presses E
    /// twice (medium), the race then set as it is for anyone (a sedan for them in the pole box,
    /// the count at once); `level@secs[,model]` puts them at the wheel of `model` (a sedan unless
    /// given) in the pole box and sets the race at `level` at once.
    fn rival_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_RIVAL_DEMO") else {
            return;
        };
        // (`easywait`: the first player's car driven round by a script at its speed once the
        // race is on, a slow player for easy to wait for)
        if let Some((car, kmh)) = self.rival.demo_slow
            && matches!(self.race.phase(), Phase::Racing(go) if self.tick > go + DEMO_LATE)
            && self
                .players
                .first()
                .is_some_and(|p| p.mode == Mode::Drive { veh: car })
            && let Some(line) = self.rival.racer.as_ref().map(|r| r.line.clone())
            && let Some((p, r)) = pose(&self.world, self.vehs[car].built.chassis)
        {
            let i = line.nearest(p, None);
            let nose = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let speed = self
                .world
                .body(self.vehs[car].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(r * Vec3::Z));
            // (3 m inside the robot's line where there is room, out of its way)
            let j = i + 10 + (speed.max(0.0) * 0.6) as usize;
            let aim = line.at(j, (-3.0f32).max(line.room(j).0 + 0.5));
            let to = (aim - p).with_y(0.0).normalize_or_zero();
            let err = nose.cross(to).y.atan2(nose.dot(to));
            let (gear, top, red) = {
                let f = &self.vehs[car].file;
                (
                    self.vehs[car].gear,
                    f.gearbox.ratios.len() as i32,
                    f.engine.rpm[1],
                )
            };
            let revs = self.turned_revs(seats::Car::Jolt(car), gear);
            self.rival.demo_wait = self.rival.demo_wait.saturating_sub(1);
            let shift =
                self.rival.demo_wait == 0 && (gear < 1 || (gear < top && revs > 0.85 * red));
            if shift {
                self.rival.demo_wait = 30;
            }
            let input = &mut self.players[0].input;
            input.s = (-err * 2.0).clamp(-1.0, 1.0);
            input.f = ((kmh / 3.6 - speed) * 0.3).clamp(-1.0, 1.0);
            if shift {
                input.f = 0.0;
                input.ups += 1;
            }
        }
        if self.players.is_empty() || self.rival.demo.1 > 0 {
            return;
        }
        let (spec, model) = v.split_once(',').unwrap_or((v.as_str(), "sedan"));
        let (what, secs) = spec.split_once('@').unwrap_or((spec, "15"));
        let secs: u64 = secs.parse().unwrap_or(15);
        let from = *self.rival.demo.0.get_or_insert(self.tick);
        if self.tick < from + secs * 60 {
            return;
        }
        self.rival.demo.1 = 1;
        if what == "board" {
            let Some(b) = self.rival.board.as_ref() else {
                return;
            };
            let (face, out) = (b.face, b.out);
            let spot = face.with_y(0.0) + out * 2.2;
            let y = self.floor_at(spot.x, spot.z, 3.0) + 0.05;
            self.set_down(0, spot.with_y(y));
            self.rival_use(0);
            self.rival_use(0);
            println!("play: the robot race's board used for pictures (PLAY_RIVAL_DEMO={v})");
            return;
        }
        let slow = (what == "easywait").then(|| model.parse::<f32>().unwrap_or(90.0));
        let (what, model) = if slow.is_some() {
            ("easy", "sedan")
        } else {
            (what, model)
        };
        let Some(level) = Level::parse(what) else {
            return;
        };
        let Some(track) = self.city.track.clone() else {
            return;
        };
        let model: &'static str = vehicle_model(model).unwrap_or("sedan");
        // (the slow player in the third box, behind the robot's, so it leads and waits)
        let (pole, way) = track.grid[if slow.is_some() { 2 } else { 0 }];
        let Ok(s) = self.spawn_race_car(
            model,
            pole,
            way.x.atan2(way.z).to_degrees(),
            None,
            None,
            false,
        ) else {
            return;
        };
        if self.enter_vehicle(0, s).is_err() {
            return;
        }
        self.vehs[s].ign.run = ignition::Run::On;
        self.rival_set(0, level);
        if let Some(kmh) = slow {
            self.rival.demo_slow = Some((s, kmh));
        }
        println!("play: a robot race staged for pictures (PLAY_RIVAL_DEMO={v})");
    }
}

/// The slow player of `easywait` sets off this long after the go (ticks: 6 s), so the robot
/// leads and waits.
const DEMO_LATE: u64 = 360;

/// A vehicle model's name as the game knows it (`&'static`), if its file exists.
fn vehicle_model(name: &str) -> Option<&'static str> {
    crate::shop::SHOP_MODELS
        .iter()
        .chain(crate::shop::PIT_MODELS.iter())
        .map(|(m, _)| *m)
        .chain([
            "sedan", "cyber", "roadster", "trackcar", "rally", "saloon", "muscle",
        ])
        .find(|m| *m == name)
}
