//! A door that holds is not the end of it (D-208's ninth addition; the owner, 2026-12-02: "spider
//! can use two arms for door fine, but i don't like the idea of giving up, should either start
//! smashing it with legs or other objects, or even stabbing through the windshield"; before,
//! 2026-11-27: "rips anything to get to the player").
//!
//! When the door by whoever sits inside has held its pulls (`tear`), and the roof is no way in (too
//! high for its legs, or pulled at and given up, `rip`), a berserk spider keeps at the car while
//! they are alive and in it. It picks one of three ways the way its moves are picked (D-209's menu:
//! weights and a roll), and when one comes to nothing the next roll leans away from it:
//!
//! - **Stab** (`Way::Stab`): a front foot's tip driven into the glass by them (the side window, or
//!   the windscreen), poised, standing taller at a high cab, its leg aimed `THROUGH` m past the glass
//!   so its motors push as hard as they are; the glass's weld judges it (its `breaks`), as a crash
//!   or a fist's would.
//! - **Kick** (`Way::Kick`): its two front feet in turn struck at the door's face, at its latch edge
//!   and its hinge edge, until the hinge or the latch gives, the door swings wide or its glass breaks.
//! - **Club** (`Way::Club`): a loose thing near (a torn-off panel, debris, `CLUB_LEAST` to
//!   `CLUB_MOST` kg) taken by a front foot (D-209's hold), carried to the cab on its other legs and
//!   beaten against the glass or the door.
//!
//! Once a way in is open by them (a pane broken, the door off or swung wide), the drag reaches
//! through it (`drag`): a hole their body fits through, it grips them and drags them out; one it
//! does not, its foot stabs them where they sit (a stab kills as a bite does, D-209's rip). Nothing
//! is moved but by its legs' motors; no rating changes. Driven off, the chase is as before. A hull
//! car (the cyber truck, D-52) is never tried.

use super::*;
use crate::moves::{FRONT, Hold};
use lab::spider as sp;

/// The car slower than this (m/s) to keep at it.
const SLOW: f32 = 1.5;
/// A roof whose top stands higher than this over the ground (m) is not pulled at: its legs did
/// not get a roof that high off in any measure (D-208's tables: the van's, the pickup's, the
/// semi's, the bus's, the monster's).
pub(crate) const ROOF_LOW: f32 = 1.7;
/// A pane within this of their head (m) is one it goes for; a windscreen counts `SIDE_FIRST` m
/// further off than a side window.
const PANE_NEAR: f32 = 1.6;
const SIDE_FIRST: f32 = 1.0;
/// Where the point it strikes stands in its own frame (m; the striking leg's side's x): a front
/// foot reaches about 0.95 m out to its side 2 m ahead at its hips' height and further out higher
/// (D-187), as the drag's `SPOT`.
const SPOT: Vec3 = Vec3::new(0.95, 0.0, 2.1);
/// The kick stands with the door's middle on its middle line this far ahead (m).
const MID_AHEAD: f32 = 2.3;
/// Its walk to where it stands, as the drag's: there within `STAND_NEAR` m (`STAND_AGAIN` once it
/// turns there), `GO_MOST` s at most; turned until its facing's share along the way in is `FACING`.
const STAND_NEAR: f32 = 0.5;
const STAND_AGAIN: f32 = 1.2;
const GO_MOST: f32 = 15.0;
const FACING: f32 = 0.93;
const TURN_SPEED: f32 = 0.12;
const TURN_MOST: f32 = 5.0;
const ROUND_NEAR: f32 = 1.0;
const ROUND_ALONG: f32 = 0.8;
const ROUND_OUT: f32 = 1.2;
/// Poised, the striking foot raised to `READY` (its own frame, its side's x) over `READY_TIME` s
/// while its body is moved by its legs until the point stands within `SPOT_OK` m of its spot.
const READY: Vec3 = Vec3::new(0.55, 0.85, 1.0);
const READY_TIME: f32 = 0.45;
const READY_MOST: f32 = 2.5;
const SPOT_OK: f32 = 0.25;
/// A blow: from where it is ready to `THROUGH` m past the point, over `BLOW_TIME` s (gathering
/// speed), then held there `PUSH_TIME` s, its motors pushing.
const BLOW_TIME: f32 = 0.3;
const THROUGH: f32 = 0.5;
const PUSH_TIME: f32 = 0.35;
/// A point more than `RISE_FROM` m over its hips: it stands taller, by `RISE_MOST` m at most (the
/// drag's at a high cab, D-208's eighth addition).
const RISE_FROM: f32 = 0.2;
const RISE_MOST: f32 = 0.9;
/// And pitched nose up, `PITCH_PER` degrees for each m the point is more than `PITCH_FROM` m over its
/// height when it stood there, `PITCH_MOST` at most: a front leg's hinges stop its foot at most
/// about 1.2 m over its hip, and only with the leg near straight out (2.1 m), so a pane 2.5 m up
/// was struck at the door below it; pitched, the hinges' stops turn up with the body, as the flip's
/// do (`moves::FLIP_PITCH`).
pub(crate) const PITCH_FROM: f32 = 0.3;
pub(crate) const PITCH_PER: f32 = 50.0;
pub(crate) const PITCH_MOST: f32 = 28.0;
/// Blows a try, by way (stab, kick, club), and a way's time at most (s).
const BLOWS: [u32; 3] = [6, 8, 6];
const WAY_MOST: f32 = 40.0;
/// The menu's weights (stab, kick, club) and what each failure leaves of its weight.
pub(crate) const WEIGHTS: [f32; 3] = [3.0, 2.0, 2.0];
const FAILED_SHARE: f32 = 0.25;
/// A club: a loose thing of `CLUB_LEAST` to `CLUB_MOST` kg within `CLUB_NEAR` m of where it would
/// stand at the cab; taken at `TAKE_AT` (its own frame, its side's x), lifted to `HELD` over
/// `LIFT_TIME` s (risen less than `LIFTED` m, too heavy), carried at `CARRY_SPEED` m/s, `CARRY_MOST`
/// s at most; a stroke drawn back to `DRAWN` first.
const CLUB_LEAST: f32 = 8.0;
const CLUB_MOST: f32 = 300.0;
const CLUB_NEAR: f32 = 6.0;
const TAKE_AT: Vec3 = Vec3::new(0.95, 0.0, 2.05);
const TAKE_THROUGH: f32 = 0.2;
const TAKE_TIME: f32 = 0.45;
const TAKES: u32 = 3;
const HELD: Vec3 = Vec3::new(0.7, 1.15, 1.4);
const DRAWN: Vec3 = Vec3::new(0.8, 1.2, 0.9);
const LIFT_TIME: f32 = 1.0;
const LIFTED: f32 = 0.15;
const CARRY_SPEED: f32 = 0.5;
const CARRY_MOST: f32 = 12.0;
/// A broken pane's hole their body goes through (m, its short side and its long side, the body
/// standing for them 0.3 by 0.4 m across and a foot beside it); a hole tried this many times
/// without them out is left for another way.
pub(crate) const FIT_SHORT: f32 = 0.45;
pub(crate) const FIT_LONG: f32 = 0.6;
pub(crate) const REACH_FAILS: u32 = 2;

/// A number, or a test's own (`PERSISTK_<NAME>`, tests only).
pub(crate) fn knob(name: &str, d: f32) -> f32 {
    if cfg!(test) {
        std::env::var(format!("PERSISTK_{name}"))
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    } else {
        d
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    Stab,
    Kick,
    Club,
}

impl Way {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Way::Stab => "stab",
            Way::Kick => "kick",
            Way::Club => "club",
        }
    }
    fn n(self) -> usize {
        match self {
            Way::Stab => 0,
            Way::Kick => 1,
            Way::Club => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    /// Walking to where it stands to strike (or to take its club).
    Stand,
    /// Poised, its foot raised, its body lining up.
    Ready,
    /// The blow.
    Blow,
    /// Poised at its club: the foot struck at it to take hold.
    Take,
    /// Holding it: lifted.
    Lift,
    /// Holding it: carried to the cab on its other legs.
    Carry,
    /// Waiting while a way in near them is the drag's.
    Open,
}

/// What it strikes: a pane (the glass panel's index) or the door (the door panel's index).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    Pane(usize),
    Door(usize),
}

/// What it does at a car whose door held: the car, the way and its phase and since when, when the
/// way began and when all of it began, the striking leg, blows, what it strikes, its club and its
/// hold, each way's failures, where the foot was when the blow began (its own frame), its height
/// when poised, since when it turns, the holes tried and how often, what it came to.
#[derive(Clone, Debug)]
pub(crate) struct Persist {
    pub(crate) car: usize,
    pub(crate) way: Way,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) began: u64,
    pub(crate) first: u64,
    pub(crate) leg: usize,
    pub(crate) blows: u32,
    pub(crate) target: Option<Target>,
    pub(crate) thing: Option<BodyId>,
    pub(crate) hold: Option<Hold>,
    pub(crate) fails: [u32; 3],
    pub(crate) from: Vec3,
    pub(crate) rise_from: Option<f32>,
    pub(crate) turn_from: Option<u64>,
    pub(crate) holes: Vec<(usize, u32)>,
    pub(crate) taken_y: f32,
    pub(crate) takes: u32,
    /// The most the thing struck carried in this blow, and where the foot came nearest the point
    /// (for a trace).
    pub(crate) blow_most: f32,
    pub(crate) blow_near: f32,
    pub(crate) note: Persisted,
}

/// What it came to, for a measure: the car, each way tried (the way, how it ended, its seconds),
/// when the first pane by them broke and when a door opened (s from when it began), blows, the
/// most the thing struck carried in a blow (its weld's force, N), the club's mass.
#[derive(Clone, Debug, Default)]
pub(crate) struct Persisted {
    pub(crate) model: &'static str,
    pub(crate) ways: Vec<(&'static str, &'static str, f32)>,
    pub(crate) glass: Option<f32>,
    pub(crate) opened: Option<f32>,
    pub(crate) blows: u32,
    pub(crate) most: f32,
    pub(crate) club: Option<f32>,
}

fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

impl Game {
    /// Whether car `slot`'s roof is one its legs pull at: on, and its top no higher than
    /// `ROOF_LOW` over the ground under it.
    pub(crate) fn roof_low(&self, slot: usize) -> bool {
        let Some((c, _, _, _)) = self.car_box(slot) else {
            return false;
        };
        let Some(k) = self.car_roof(slot, c) else {
            return false;
        };
        let v = &self.vehs[slot];
        let p = &v.built.panels[k];
        let Some(spec) = v.file.panels.iter().find(|s| s.id == p.id) else {
            return false;
        };
        let Some((rp, _)) = pose(&self.world, p.body) else {
            return false;
        };
        let ground = self.floor_at(rp.x, rp.z, rp.y);
        rp.y + spec.size[1] / 2.0 - ground <= knob("ROOF_LOW", ROOF_LOW)
    }

    /// Whether spider `i` keeps at car `slot` by these ways now (its door held, or no door by them to
    /// tear; the roof not its to pull).
    pub(crate) fn persist_due(&self, i: usize, slot: usize, them: Vec3) -> bool {
        if !self.den.tune.persist || self.vehs[slot].file.chassis.hull.is_some() {
            return false;
        }
        let r = &self.spiders[i].rage;
        if r.persist.as_ref().is_some_and(|p| p.car == slot) {
            return true;
        }
        if r.tear.is_some() || r.rip.is_some() {
            return false;
        }
        // (a drag given up counts: through a door off it could not reach them, and the other door, the
        // far side's, was never gone for, at the monster)
        let door_done = r.door_held == Some(slot)
            || r.drag_done.contains(&slot)
            || self.car_door(slot, them).is_none_or(|d| {
                r.tear_done.contains(&(slot, d))
                    || self.vehs[slot]
                        .built
                        .panels
                        .get(d)
                        .is_none_or(|q| q.weld.is_none())
            });
        door_done && (r.rip_done == Some(slot) || !self.roof_low(slot))
    }

    /// Car `slot`'s ways in by `them` now: doorways (a door off or swung wide) and broken panes, not
    /// a hole spider `i` has tried `REACH_FAILS` times.
    fn persist_open(&self, i: usize, slot: usize, them: Vec3) -> bool {
        let holes = self.spiders[i]
            .rage
            .persist
            .as_ref()
            .map(|p| p.holes.clone())
            .unwrap_or_default();
        let tried = |k: usize| holes.iter().any(|h| h.0 == k && h.1 >= REACH_FAILS);
        self.doorways(slot)
            .into_iter()
            .chain(self.panes(slot).into_iter().filter(|p| !p.whole))
            .filter(|p| p.c.distance(them) < PANE_NEAR + 0.6)
            .any(|p| match p.glass {
                crate::windows::Glass::Panel(k) => !tried(k),
                _ => false,
            })
    }

    /// Whether a hole's opening (`pane`, a broken one) is one a body standing for someone goes
    /// through: its short side `FIT_SHORT` and its long side `FIT_LONG` at least.
    pub(crate) fn hole_fits(pane: &crate::windows::Pane) -> bool {
        let (a, b) = (2.0 * pane.u.length(), 2.0 * pane.v.length());
        a.min(b) >= knob("FIT_SHORT", FIT_SHORT) && a.max(b) >= knob("FIT_LONG", FIT_LONG)
    }

    /// A hole spider `i`'s drag through it came to nothing once more (for the next way).
    pub(crate) fn persist_hole_failed(&mut self, i: usize, slot: usize, panel: usize) {
        if let Some(p) = self.spiders[i].rage.persist.as_mut()
            && p.car == slot
        {
            match p.holes.iter_mut().find(|h| h.0 == panel) {
                Some(h) => h.1 += 1,
                None => p.holes.push((panel, 1)),
            }
        }
    }

    /// The way spider `i` takes next at car `slot`: a roll over the menu's weights, each way's weight
    /// cut to `FAILED_SHARE` for each time it came to nothing; the club only with a thing near.
    fn persist_pick(&self, i: usize, p: &Persist, club: bool) -> Way {
        if cfg!(test)
            && let Ok(w) = std::env::var("PERSIST_ONLY")
        {
            match w.trim() {
                "stab" => return Way::Stab,
                "kick" => return Way::Kick,
                "club" if club => return Way::Club,
                _ => {}
            }
        }
        let ways = [Way::Stab, Way::Kick, Way::Club];
        let weights: Vec<f32> = ways
            .iter()
            .map(|w| {
                let open = *w != Way::Club || club;
                if !open {
                    return 0.0;
                }
                knob(&format!("W_{}", w.word().to_uppercase()), WEIGHTS[w.n()])
                    * FAILED_SHARE.powi(p.fails[w.n()] as i32)
            })
            .collect();
        let all: f32 = weights.iter().sum();
        let mut r = self.move_roll(i, 23 + p.note.ways.len() as u32) * all;
        for (k, w) in weights.iter().enumerate() {
            if r < *w {
                return ways[k];
            }
            r -= w;
        }
        Way::Stab
    }

    /// The whole pane by `them` spider `i` strikes at: within `PANE_NEAR` of them, its outer face
    /// reachable from outside the car (where it would stand not over the car's plan), the nearest them.
    fn persist_pane(&self, slot: usize, them: Vec3) -> Option<usize> {
        // (a side window before a windscreen: before a windscreen stands the bonnet, and its foot
        // struck that, 3 m short of the glass, at the dually)
        let ahead = pose(&self.world, self.vehs[slot].built.chassis).map_or(Vec3::Z, |(_, r)| {
            (r * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z)
        });
        let key = |p: &crate::windows::Pane| {
            p.c.distance(them) + SIDE_FIRST * p.n.with_y(0.0).normalize_or_zero().dot(ahead).abs()
        };
        self.panes(slot)
            .into_iter()
            .filter(|p| p.whole && p.c.distance(them) < PANE_NEAR)
            .filter(|p| {
                let out = p.n.with_y(0.0).normalize_or_zero();
                out.length() > 0.5 && self.off_car(slot, p.c + out * 1.5) > 0.3
            })
            .min_by(|a, b| key(a).total_cmp(&key(b)))
            .and_then(|p| match p.glass {
                crate::windows::Glass::Panel(k) => Some(k),
                _ => None,
            })
    }

    /// A loose thing near `at` spider `i` may take for a club: `CLUB_LEAST` to `CLUB_MOST` kg, not
    /// glass, not one it gave up on, the nearest.
    fn club_near(&self, i: usize, slot: usize, at: Vec3) -> Option<BodyId> {
        let shape = Shape::new_sphere(knob("CLUB_NEAR", CLUB_NEAR)).ok()?;
        let q =
            oxijolt::CollideShape::new(&shape, RVec3::new(at.x, at.y, at.z), Quat::IDENTITY.into());
        let mine = lab::spider_climb::mine(&self.spiders[i].spider);
        let hits = self
            .world
            .collide_shape(&q, &QueryFilter::new().exclude_bodies(&mine))
            .ok()?;
        let left = &self.spiders[i].moves.left;
        let glass = |b: BodyId| {
            self.vehs.iter().any(|v| {
                v.built.panels.iter().any(|p| {
                    p.body == b
                        && (p.id.contains("windscreen")
                            || p.id.contains("glass")
                            || p.id.contains("window"))
                })
            })
        };
        let mut best: Option<(BodyId, f32)> = None;
        let mut seen = Vec::new();
        for h in hits {
            let b = h.body;
            if seen.contains(&b) {
                continue;
            }
            seen.push(b);
            if left.iter().any(|l| l.0 == b) || glass(b) || !self.loose(b) {
                continue;
            }
            if self.car_bodies(slot).contains(&b)
                && self.vehs[slot].built.panels.iter().all(|p| p.body != b)
            {
                continue;
            }
            let Some(m) = self.world.body(b).ok().and_then(|x| x.mass()) else {
                continue;
            };
            if !(knob("CLUB_LEAST", CLUB_LEAST)..=knob("CLUB_MOST", CLUB_MOST)).contains(&m) {
                continue;
            }
            let Some((p, _)) = pose(&self.world, b) else {
                continue;
            };
            // (lying on the ground, not up on the car)
            if p.y - self.floor_at(p.x, p.z, p.y) > 1.0 {
                continue;
            }
            let d = (p - at).with_y(0.0).length();
            if best.is_none_or(|x| d < x.1) {
                best = Some((b, d));
            }
        }
        best.map(|b| b.0)
    }

    /// The point spider `i`'s leg `leg` strikes at on `target` now, the way out of the car there (level,
    /// a unit), and whether that way in is open already (the pane broken, the door off or wide).
    fn persist_point(
        &self,
        slot: usize,
        target: Target,
        them: Vec3,
        side: Option<Vec3>,
    ) -> Option<(Vec3, Vec3, bool)> {
        match target {
            Target::Pane(k) => {
                let pane = self
                    .panes(slot)
                    .into_iter()
                    .find(|p| p.glass == crate::windows::Glass::Panel(k))?;
                let out = pane.n.with_y(0.0).normalize_or(pane.n);
                Some((pane.nearest(them, 0.15), out, !pane.whole))
            }
            Target::Door(k) => {
                let p = self.vehs[slot].built.panels.get(k)?;
                let open = p.weld.is_none()
                    || p.hinge_angle(&self.world)
                        .is_some_and(|a| a.abs() > crate::tear::knob("AJAR", 0.9));
                let d = self.door(slot, k)?;
                let out = d.n.with_y(0.0).normalize_or(d.n);
                // (at its latch edge or its hinge edge, whichever is on the striking foot's side;
                // half way up, kept off its edges)
                let along = side.map_or(0.6, |s| if s.dot(d.free) >= 0.0 { 0.65 } else { -0.65 });
                let at =
                    d.c + d.n * d.half_thin + d.free * d.half_free * along + d.up * d.half_up * 0.2;
                Some((at, out, open))
            }
        }
    }

    /// Spider `i` at `pos`, berserk at car `slot` whose door held, its quarry `q` inside, `them` their
    /// head (or body): the way it walks and how fast while it keeps at the car by its three ways;
    /// none while a way in by them is open (the drag's) or the car moves.
    pub(crate) fn persist_way(
        &mut self,
        i: usize,
        slot: usize,
        pos: Vec3,
        them: Vec3,
    ) -> Option<(Vec3, f32)> {
        let tick = self.tick;
        let speed = self.car_box(slot)?.2.with_y(0.0).length();
        let mut p = match self.spiders[i].rage.persist.take() {
            Some(p) if p.car == slot => p,
            other => {
                if let Some(p) = other {
                    self.persist_end(i, p, "another car");
                }
                if speed > SLOW {
                    return None;
                }
                if self.spiders[i].poise.is_some() {
                    self.poise_end(i);
                }
                println!(
                    "play: a spider keeps at the {} whose door held",
                    self.vehs[slot].model
                );
                Persist {
                    car: slot,
                    way: Way::Stab,
                    phase: Phase::Open,
                    since: tick,
                    began: tick,
                    first: tick,
                    leg: FRONT[0],
                    blows: 0,
                    target: None,
                    thing: None,
                    hold: None,
                    fails: [0; 3],
                    from: Vec3::ZERO,
                    rise_from: None,
                    turn_from: None,
                    holes: Vec::new(),
                    taken_y: 0.0,
                    takes: 0,
                    blow_most: 0.0,
                    blow_near: f32::INFINITY,
                    note: Persisted {
                        model: self.vehs[slot].model,
                        ..Persisted::default()
                    },
                }
            }
        };
        if speed > SLOW {
            // (moving: off its poise, the chase as before; the way kept for when it stops)
            self.persist_release(i, &mut p);
            p.phase = Phase::Open;
            p.since = tick;
            self.spiders[i].rage.persist = Some(p);
            return None;
        }
        // (a way in by them open: the drag's, `drag_way`, which reaches in through it)
        if self.persist_open(i, slot, them) {
            self.persist_opened(i, slot, them, &mut p);
            self.spiders[i].rage.persist = Some(p);
            return None;
        }
        if p.phase == Phase::Open {
            // (nothing open by them: the next way, by a roll)
            let pane = self.persist_pane(slot, them);
            let door = self.vehs[slot]
                .built
                .panels
                .iter()
                .position(|q| q.id.starts_with("door") && q.weld.is_some())
                .and_then(|_| self.car_door(slot, them));
            let stand_at = self.car_box(slot).map_or(pos, |b| b.0);
            let club = self.club_near(i, slot, stand_at);
            let mut way = self.persist_pick(i, &p, club.is_some());
            // (what it strikes: the pane by them for a stab or a club, the door for a kick; the
            // other when one is not there)
            let target = match way {
                Way::Kick => door.map(Target::Door).or(pane.map(Target::Pane)),
                _ => pane.map(Target::Pane).or(door.map(Target::Door)),
            };
            let Some(target) = target else {
                // (nothing whole by them left to strike: it waits as the bite does)
                self.spiders[i].rage.persist = Some(p);
                return None;
            };
            if way == Way::Stab && matches!(target, Target::Door(_)) {
                way = Way::Kick;
            }
            p.way = way;
            p.target = Some(target);
            p.thing = if way == Way::Club { club } else { None };
            p.phase = if way == Way::Club {
                Phase::Stand
            } else {
                Phase::Stand
            };
            p.since = tick;
            p.began = tick;
            p.blows = 0;
            p.takes = 0;
            p.turn_from = None;
            p.rise_from = None;
            println!(
                "play: a spider at the {} goes to {} its {}",
                self.vehs[slot].model,
                match way {
                    Way::Stab => "stab through",
                    Way::Kick => "kick at",
                    Way::Club => "club",
                },
                match target {
                    Target::Pane(k) | Target::Door(k) => self.vehs[slot].built.panels[k].id.clone(),
                }
            );
        }
        let elapsed = (tick - p.since) as f32 * DT;
        let way_secs = (tick - p.began) as f32 * DT;
        if way_secs > knob("WAY_MOST", WAY_MOST) {
            self.persist_failed(i, &mut p, "too long");
            self.spiders[i].rage.persist = Some(p);
            return Some((Vec3::ZERO, 0.0));
        }
        let target = p.target?;
        // (the striking leg's side, for the door's two edges)
        let (_, now, _, _) = self.spiders[i].spider.torso_state(&self.world);
        let side = Some(now * Vec3::X * Self::leg_side(p.leg));
        let Some((point, out, open)) = self.persist_point(slot, target, them, side) else {
            self.persist_failed(i, &mut p, "its target gone");
            self.spiders[i].rage.persist = Some(p);
            return Some((Vec3::ZERO, 0.0));
        };
        if open {
            // (opened by this blow: the drag's next tick)
            self.spiders[i].rage.persist = Some(p);
            return Some((Vec3::ZERO, 0.0));
        }
        let heading = -out;
        let rot = Quat::from_rotation_y(heading.x.atan2(heading.z));
        // (the striking leg: for a pane the one on the side away from the cab's front along the car,
        // so it stands clear of the bonnet; for the door both in turn)
        let (cc, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let rear = -(cr * Vec3::Z).with_y(0.0).normalize_or_zero();
        let pick_leg = |toward: Vec3| {
            if (rot * Vec3::X).dot(toward) >= 0.0 {
                FRONT[0]
            } else {
                FRONT[1]
            }
        };
        let _ = cc;
        // (where it stands: the point at its leg's spot; the kick's door middle on its middle line)
        let mid_spot = |leg: usize| {
            if p.way == Way::Kick {
                Vec3::new(Self::leg_side(leg) * 0.0, 0.0, knob("MID_AHEAD", MID_AHEAD))
            } else {
                Vec3::new(
                    Self::leg_side(leg) * knob("SPOT_X", SPOT.x),
                    0.0,
                    knob("SPOT_Z", SPOT.z),
                )
            }
        };
        let aim_at = if p.way == Way::Kick {
            match target {
                Target::Door(k) => self
                    .door(slot, k)
                    .map_or(point, |d| d.c + d.n * d.half_thin),
                _ => point,
            }
        } else {
            point
        };
        match p.phase {
            Phase::Open => {}
            Phase::Stand => {
                self.spiders[i].climb.sticky = false;
                // (a club first: to where it takes it, turned as it will stand at the cab)
                let (goal, spot_leg) = if p.way == Way::Club && p.hold.is_none() {
                    let Some(thing) = p.thing.and_then(|b| pose(&self.world, b)) else {
                        self.persist_failed(i, &mut p, "its club gone");
                        self.spiders[i].rage.persist = Some(p);
                        return Some((Vec3::ZERO, 0.0));
                    };
                    p.leg = pick_leg(rear);
                    let take = Vec3::new(Self::leg_side(p.leg) * TAKE_AT.x, 0.0, TAKE_AT.z);
                    (thing.0.with_y(pos.y) - rot * take, p.leg)
                } else {
                    if p.way != Way::Kick {
                        p.leg = pick_leg(rear);
                    }
                    (aim_at.with_y(pos.y) - rot * mid_spot(p.leg), p.leg)
                };
                let _ = spot_leg;
                let off = (goal - pos).with_y(0.0);
                let near = if p.turn_from.is_some() {
                    STAND_AGAIN
                } else {
                    knob("STAND_NEAR", STAND_NEAR)
                };
                if off.length() > near && elapsed < GO_MOST {
                    p.turn_from = None;
                    let behind = (pos - point).dot(out) < 0.0;
                    let along = off - out * off.dot(out);
                    let go = if behind {
                        self.round_end(slot, pos, point, out, goal)
                    } else if self.off_car(slot, pos) < ROUND_NEAR {
                        pos + out * 1.0
                    } else if along.length() > ROUND_ALONG && p.way != Way::Club {
                        goal + out * ROUND_OUT
                    } else {
                        goal
                    };
                    let way = (go - pos).with_y(0.0).normalize_or_zero();
                    let facing = (now * Vec3::Z).with_y(0.0).normalize_or_zero();
                    // (its way behind it: turned by one side, as the tear's walk, D-208's eighth
                    // addition)
                    let way = if facing.dot(way) < -0.3 {
                        let s = if facing.cross(way).y >= 0.0 {
                            1.0
                        } else {
                            -1.0
                        };
                        Quat::from_rotation_y(s * 1.75) * facing
                    } else {
                        way
                    };
                    self.spiders[i].rage.persist = Some(p);
                    return Some((way, 0.6));
                }
                let facing = (now * Vec3::Z).with_y(0.0).normalize_or_zero();
                let from = *p.turn_from.get_or_insert(tick);
                if facing.dot(heading) < knob("FACING", FACING)
                    && tick < from + (TURN_MOST / DT) as u64
                {
                    self.spiders[i].rage.persist = Some(p);
                    return Some((heading, TURN_SPEED));
                }
                p.turn_from = None;
                self.poise_begin(i);
                let mut keep = [false; sp::LEGS];
                keep[FRONT[0]] = true;
                keep[FRONT[1]] = true;
                if let Some(q) = self.spiders[i].poise.as_mut() {
                    q.speed = 0.4;
                    q.restep = Some(crate::poise::Restep {
                        far: 0.5,
                        out: 0.85,
                        keep,
                        lost: Some(0.25),
                        level: None,
                        land: true,
                        back: crate::rage::RESTEP_BACK,
                    });
                }
                if p.rise_from.is_none() {
                    p.rise_from = Some(pos.y);
                }
                let ready = Vec3::new(Self::leg_side(p.leg) * READY.x, READY.y, READY.z);
                self.poise_raise(i, p.leg, ready, READY_TIME, 0.3);
                p.phase = if p.way == Way::Club && p.hold.is_none() {
                    Phase::Take
                } else {
                    Phase::Ready
                };
                p.since = tick;
            }
            Phase::Take => {
                // (its foot struck at the club; it takes hold where it meets it, `persist_hold`)
                let Some((tp, _)) = p.thing.and_then(|b| pose(&self.world, b)) else {
                    self.persist_failed(i, &mut p, "its club gone");
                    self.spiders[i].rage.persist = Some(p);
                    return Some((Vec3::ZERO, 0.0));
                };
                if p.hold.is_some() {
                    let held = Vec3::new(Self::leg_side(p.leg) * HELD.x, HELD.y, HELD.z);
                    p.from = self.foot_local(i, p.leg);
                    p.taken_y = tp.y;
                    if let Some(q) = self.spiders[i].poise.as_mut() {
                        q.pull[p.leg] = Some(held);
                    }
                    p.phase = Phase::Lift;
                    p.since = tick;
                    self.spiders[i].rage.persist = Some(p);
                    return Some((Vec3::ZERO, 0.0));
                }
                if elapsed < READY_TIME {
                    self.spiders[i].rage.persist = Some(p);
                    return Some((Vec3::ZERO, 0.0));
                }
                let k = ease((elapsed - READY_TIME) / TAKE_TIME);
                let hip = self.spiders[i].spider.build.hip(p.leg);
                if let Some(q) = self.spiders[i].poise.as_mut() {
                    let local = q.rot.inverse() * (tp - q.at);
                    let toward = (local - hip).normalize_or(Vec3::Z);
                    let ready = Vec3::new(Self::leg_side(p.leg) * READY.x, READY.y, READY.z);
                    q.pull[p.leg] = Some(ready.lerp(local + toward * TAKE_THROUGH, k));
                }
                if elapsed > READY_TIME + TAKE_TIME + 0.4 {
                    p.takes += 1;
                    if p.takes >= TAKES {
                        if let Some(b) = p.thing {
                            self.spiders[i]
                                .moves
                                .left
                                .push((b, tick + (30.0 / DT) as u64));
                        }
                        self.persist_failed(i, &mut p, "its foot never took its club");
                    } else {
                        let ready = Vec3::new(Self::leg_side(p.leg) * READY.x, READY.y, READY.z);
                        self.poise_raise(i, p.leg, ready, READY_TIME, 0.3);
                        p.since = tick;
                    }
                }
            }
            Phase::Lift => {
                let k = ease(elapsed / LIFT_TIME);
                let held = Vec3::new(Self::leg_side(p.leg) * HELD.x, HELD.y, HELD.z);
                if let Some(q) = self.spiders[i].poise.as_mut() {
                    q.pull[p.leg] = Some(p.from.lerp(held, k));
                }
                if elapsed > LIFT_TIME {
                    let risen = p
                        .thing
                        .and_then(|b| pose(&self.world, b))
                        .map_or(0.0, |x| x.0.y - p.taken_y);
                    if risen < LIFTED {
                        if let Some(b) = p.thing {
                            self.spiders[i]
                                .moves
                                .left
                                .push((b, tick + (30.0 / DT) as u64));
                        }
                        self.persist_failed(i, &mut p, "its club too heavy");
                    } else {
                        p.note.club = p.thing.and_then(|b| self.world.body(b).ok()?.mass());
                        p.phase = Phase::Carry;
                        p.since = tick;
                    }
                }
            }
            Phase::Carry => {
                // (to where it stands at the cab, on its other legs, the club held up)
                let goal = aim_at - rot * mid_spot(p.leg);
                let held = Vec3::new(Self::leg_side(p.leg) * HELD.x, HELD.y, HELD.z);
                let mut there = false;
                if let Some(q) = self.spiders[i].poise.as_mut() {
                    q.pull[p.leg] = Some(held);
                    let gap = (goal - q.at).with_y(0.0);
                    there = gap.length() < 0.3;
                    q.goal = (q.at + gap.clamp_length_max(0.4), q.rot);
                    q.speed = knob("CARRY_SPEED", CARRY_SPEED);
                    let mut keep = [false; sp::LEGS];
                    keep[p.leg] = true;
                    q.restep = Some(crate::poise::Restep {
                        far: 0.5,
                        out: 0.85,
                        keep,
                        lost: Some(0.25),
                        level: None,
                        land: false,
                        back: 0.0,
                    });
                }
                if there || elapsed > CARRY_MOST {
                    p.from = self.foot_local(i, p.leg);
                    p.phase = Phase::Ready;
                    p.since = tick;
                }
            }
            Phase::Ready => {
                if self.spiders[i].poise.is_none() {
                    self.poise_begin(i);
                    let ready = Vec3::new(Self::leg_side(p.leg) * READY.x, READY.y, READY.z);
                    self.poise_raise(i, p.leg, ready, READY_TIME, 0.3);
                }
                let drawn = if p.hold.is_some() {
                    Vec3::new(Self::leg_side(p.leg) * DRAWN.x, DRAWN.y, DRAWN.z)
                } else {
                    Vec3::new(Self::leg_side(p.leg) * READY.x, READY.y, READY.z)
                };
                let mut err = 0.0;
                let spot = mid_spot(p.leg);
                if let Some(q) = self.spiders[i].poise.as_mut() {
                    if p.hold.is_some() {
                        let k = ease(elapsed / READY_TIME);
                        q.pull[p.leg] = Some(p.from.lerp(drawn, k));
                    }
                    let local = q.rot.inverse() * (aim_at - q.at);
                    let gap = (local - spot).with_y(0.0);
                    err = gap.length();
                    if err > 0.1 {
                        q.goal = (q.at + q.rot * gap.clamp_length_max(0.3), q.rot);
                    }
                }
                if elapsed >= READY_TIME && (err < SPOT_OK || elapsed > READY_MOST) {
                    p.from = self.foot_local(i, p.leg);
                    p.phase = Phase::Blow;
                    p.since = tick;
                }
            }
            Phase::Blow => {
                let k = (elapsed / knob("BLOW_TIME", BLOW_TIME)).clamp(0.0, 1.0);
                let k = k * k;
                if let Some(q) = self.spiders[i].poise.as_mut() {
                    let end = q.rot.inverse() * (point - out * knob("THROUGH", THROUGH) - q.at);
                    q.pull[p.leg] = Some(p.from.lerp(end, k));
                }
                // (what the thing struck carries, its weld's force)
                let carried = match target {
                    Target::Pane(k) | Target::Door(k) => self.vehs[slot]
                        .built
                        .panels
                        .get(k)
                        .filter(|q| q.weld.is_some())
                        .map_or(0.0, |q| q.load().0),
                };
                p.note.most = p.note.most.max(carried);
                p.blow_most = p.blow_most.max(carried);
                let foot = self.spiders[i].spider.feet(&self.world)[p.leg];
                p.blow_near = p.blow_near.min(foot.distance(point));
                if elapsed > knob("BLOW_TIME", BLOW_TIME) + knob("PUSH_TIME", PUSH_TIME) {
                    if cfg!(test) && std::env::var_os("PERSIST_SAY").is_some() {
                        let rel = foot - point;
                        let up = Vec3::Y;
                        let along = out.cross(up).normalize_or_zero();
                        let (body, _, _, _) = self.spiders[i].spider.torso_state(&self.world);
                        let ground = self.floor_at(point.x, point.z, point.y);
                        println!(
                            "persist: {} blow {} leg {}: foot {:.2} out of the face, {:.2} along, {:.2} up from the point (nearest {:.2}); the point {:.2} m up, its body {:.2} up {:.2} out; carried {:.1} kN at most; touches {:?}",
                            p.way.word(),
                            p.blows,
                            p.leg,
                            rel.dot(out),
                            rel.dot(along),
                            rel.y,
                            p.blow_near,
                            point.y - ground,
                            body.y - ground,
                            (body - point).dot(out),
                            p.blow_most / 1000.0,
                            self.foot_touches(i, p.leg)
                                .iter()
                                .map(|t| self.body_said(slot, t.0))
                                .collect::<Vec<_>>()
                        );
                    }
                    p.blow_most = 0.0;
                    p.blow_near = f32::INFINITY;
                    p.blows += 1;
                    p.note.blows += 1;
                    if p.blows >= BLOWS[p.way.n()] {
                        self.persist_failed(i, &mut p, "it held its blows");
                    } else {
                        // (the next blow: the kick's other foot; drawn back first)
                        if p.way == Way::Kick {
                            if let Some(q) = self.spiders[i].poise.as_mut() {
                                q.pull[p.leg] = None;
                            }
                            p.leg = if p.leg == FRONT[0] {
                                FRONT[1]
                            } else {
                                FRONT[0]
                            };
                        }
                        if p.hold.is_some() {
                            p.from = self.foot_local(i, p.leg);
                        } else {
                            let ready =
                                Vec3::new(Self::leg_side(p.leg) * READY.x, READY.y, READY.z);
                            if let Some(q) = self.spiders[i].poise.as_mut() {
                                q.pull[p.leg] = None;
                            }
                            self.poise_raise(i, p.leg, ready, READY_TIME, 0.3);
                        }
                        p.phase = Phase::Ready;
                        p.since = tick;
                    }
                }
            }
        }
        // (at a high cab, standing taller on its legs while it strikes, as the drag does)
        if matches!(p.phase, Phase::Ready | Phase::Blow)
            && let Some(from) = p.rise_from
            && let Some(q) = self.spiders[i].poise.as_mut()
        {
            let rise = (point.y - from - knob("RISE_FROM", RISE_FROM))
                .clamp(0.0, knob("RISE_MOST", RISE_MOST));
            if rise > 0.0 {
                q.goal.0.y = from + rise;
            }
            let pitch = ((point.y - from - knob("PITCH_FROM", PITCH_FROM))
                * knob("PITCH_PER", PITCH_PER))
            .clamp(0.0, knob("PITCH_MOST", PITCH_MOST))
            .to_radians();
            if pitch > 0.0 {
                q.goal.1 = Quat::from_axis_angle(rot * Vec3::X, -pitch) * rot;
            }
        }
        self.spiders[i].rage.persist = Some(p);
        Some((Vec3::ZERO, 0.0))
    }

    /// A way in by them (`them`) open while spider `i` was at a way: noted (its own blow's, or another
    /// way in), and back to the roll for when the drag gives up.
    fn persist_opened(&mut self, i: usize, slot: usize, them: Vec3, p: &mut Persist) {
        if p.phase == Phase::Open {
            return;
        }
        let got = match p.target {
            Some(t) => self.persist_point(slot, t, them, None).is_some_and(|x| x.2),
            None => false,
        };
        if got && p.note.glass.is_none() && matches!(p.target, Some(Target::Pane(_))) {
            p.note.glass = Some((self.tick - p.first) as f32 * DT);
        }
        self.persist_done(i, p, if got { "opened" } else { "a way in opened" });
        p.phase = Phase::Open;
        p.since = self.tick;
    }

    /// The drag under way at spider `i`'s car (`slot`, them at `them`): the way it was at noted as
    /// opened (the drag runs first, so `persist_way` would not see it).
    pub(crate) fn persist_dragging(&mut self, i: usize, slot: usize, them: Vec3) {
        let Some(mut p) = self.spiders[i].rage.persist.take() else {
            return;
        };
        if p.car == slot {
            self.persist_opened(i, slot, them, &mut p);
        }
        self.spiders[i].rage.persist = Some(p);
    }

    /// Spider `i`'s club held every step (before the world steps): its hold kept (`holds_tick`), and
    /// taken when its striking foot meets it.
    pub(crate) fn persist_hold(&mut self, i: usize) {
        let Some(mut p) = self.spiders[i].rage.persist.take() else {
            return;
        };
        if let Some(h) = p.hold {
            let mut v = vec![h];
            self.holds_tick(i, &mut v);
            p.hold = v.pop();
            if p.hold.is_none() {
                println!(
                    "play: a spider's club tore loose at {:.1} kN",
                    h.force / 1000.0
                );
                if p.way == Way::Club && p.phase != Phase::Open {
                    self.persist_failed(i, &mut p, "its club tore loose");
                }
            }
        } else if p.phase == Phase::Take
            && let Some(b) = p.thing
            && let Some((b, _)) = self.foot_on(i, p.leg, &[b])
            && let Some(h) = self.take_hold(i, p.leg, b, None)
        {
            p.hold = Some(h);
        }
        self.spiders[i].rage.persist = Some(p);
    }

    /// Spider `i`'s way came to nothing (`why`): noted, its club dropped, off its poise; the next
    /// roll leans away from it.
    fn persist_failed(&mut self, i: usize, p: &mut Persist, why: &'static str) {
        p.fails[p.way.n()] += 1;
        self.persist_done(i, p, why);
        p.phase = Phase::Open;
        p.since = self.tick;
    }

    /// Spider `i`'s way over (`why`): noted, its club dropped, off its poise.
    fn persist_done(&mut self, i: usize, p: &mut Persist, why: &'static str) {
        let secs = (self.tick - p.began) as f32 * DT;
        if p.target.is_some() {
            p.note.ways.push((p.way.word(), why, secs));
            println!(
                "play: a spider's {} at the {}: {why} after {secs:.1} s, {} blows",
                p.way.word(),
                self.vehs[p.car].model,
                p.blows
            );
        }
        p.target = None;
        self.persist_release(i, p);
    }

    /// Spider `i`'s club let go and its poise ended.
    fn persist_release(&mut self, i: usize, p: &mut Persist) {
        if let Some(h) = p.hold.take() {
            self.hold_let_go(&h);
        }
        p.thing = None;
        if self.spiders[i].poise.is_some()
            && self.spiders[i].moves.act.is_none()
            && self.spiders[i].rage.drag.is_none()
        {
            self.poise_end(i);
        }
    }

    /// Spider `i` no longer at the car (`why`): its persistence noted for a measure.
    pub(crate) fn persist_end(&mut self, i: usize, mut p: Persist, why: &'static str) {
        if p.target.is_some() {
            self.persist_done(i, &mut p, why);
        } else {
            self.persist_release(i, &mut p);
        }
        self.spiders[i].rage.persisted.push(p.note);
    }
}
