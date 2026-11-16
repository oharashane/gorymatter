//! Spiders hate cars with people in them (D-182; the owner, 2026-11-14: "hate moving cars
//! (berserk: charge, sometimes flip, claw bodywork, break glass, kill the driver, chase a while)";
//! later "spiders hate humans, so human cars only").
//!
//! - **What sends one berserk.** A Jolt car moving faster than `MOVING` m/s with a player in it
//!   (at its wheel or riding) within `FROM` m of a living spider. An empty car, or one only a
//!   robot drives (the race's rival, a cab with nobody in it), sends nobody berserk. The nearest
//!   such car is the one it goes for, and it keeps to it.
//! - **The charge.** Straight at where the car will be (at most `LEAD_MOST` s ahead) at its top
//!   speed, past the lamps and through the light it would otherwise keep out of: no route, no
//!   flanking, no waiting in the dark (its wits are for hunting). It squeezes as ever.
//! - **At the car.** Within `ON_IT` m of the car's hull it sticks its feet and climbs at it
//!   (the climbing of D-182: the car's side is a wall ahead, its front pair reach up onto it),
//!   toward whoever sits in it. Whatever its legs do to the car is the physics' (its weight, its
//!   legs' strength): panels torn off, a car tipped, glass broken when what holds it carries more
//!   than its rating (`breaks`), as any panel's. The window nearest whoever sits inside, while it is
//!   whole, its front pair strike at (`strike`, `spider::walk_climbing`): each leg drawn back and up,
//!   then thrown at the glass and on through it, along a path, its foot's own weight and its motors'
//!   strength what meets the glass (the owner, 2026-11-15: "it should break the glass with its legs
//!   and actually reach its pinchers into the car to get the player, i just want to make sure we're
//!   keep aiming for that kind of realistic physicality, not just the typical programmatic
//!   shortcuts done with video games").
//! - **The one inside.** Its head and its fangs (solid, `lab::spider::fangs`) reach in through the
//!   hole; the bite is their touching the body that stands for them on their seat (D-171,
//!   `spider_bites`).
//! - **A while.** It chases `FOR` s after it last saw the car moving near it or was at it with
//!   someone still inside, then hunts as before.

use super::*;

/// A car moving faster than this (m/s) with someone in it, within `FROM` m, sends a spider
/// berserk; it chases `FOR` s after it last saw that, leading the car by at most `LEAD_MOST` s,
/// and sticks its feet to climb at it within `ON_IT` m of its hull (its legs' reach: at 2 m its
/// legs met the car first and shoved it along the road ahead of it, 30 s and more).
pub(crate) const MOVING: f32 = 3.0;
pub(crate) const FROM: f32 = 40.0;
pub(crate) const FOR: f32 = 30.0;
const LEAD_MOST: f32 = 1.5;
const ON_IT: f32 = 3.0;
/// A window within this of the head of whoever sits inside (m) is one it goes for: it stands
/// `AT_WINDOW` m out from it (its middle within `STAND_NEAR` m of there) to strike and reach in.
const STRIKE_NEAR: f32 = 1.6;
const AT_WINDOW: f32 = 1.3;
const STAND_NEAR: f32 = 1.0;
/// Reaching in it goes at `REACH_SPEED` of its top speed; its jaws not `CAUGHT_GAIN` m nearer them
/// in `CAUGHT_FOR` s, it is caught and backs out `CAUGHT_BACK` s.
const REACH_SPEED: f32 = 0.3;
const CAUGHT_GAIN: f32 = 0.05;
const CAUGHT_FOR: f32 = 3.0;
const CAUGHT_BACK: f32 = 1.0;

/// A spider's rage: the car it goes for (its slot) until a tick, since when, the window it strikes
/// at (a point on it) and how far into the strikes it is, and how often it went berserk.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rage {
    pub(crate) car: Option<usize>,
    pub(crate) until: u64,
    pub(crate) since: u64,
    pub(crate) strike: Option<Vec3>,
    pub(crate) strike_t: f32,
    pub(crate) strike_in: f32,
    /// Reaching in through a broken window at a point of whoever sits there; the nearest its jaws
    /// have come to it and when, and backing out until a tick when caught.
    pub(crate) reach: Option<Vec3>,
    best: (f32, u64),
    back_until: u64,
    pub(crate) backing: bool,
    pub(crate) rages: u32,
    pub(crate) tries: u32,
}

impl Game {
    /// Whether anyone sits in car `slot` (at its wheel or riding).
    pub(crate) fn peopled(&self, slot: usize) -> bool {
        self.vehs[slot].driver.is_some() || !self.sitting_in(slot).is_empty()
    }

    /// Car `slot`'s middle, turn, velocity and half size.
    fn car_box(&self, slot: usize) -> Option<(Vec3, Quat, Vec3, Vec3)> {
        let v = &self.vehs[slot];
        let b = self.world.body(v.built.chassis).ok()?;
        Some((
            Vec3::from(b.position()),
            Quat::from(b.rotation()),
            Vec3::from(b.linear_velocity()),
            Vec3::from(v.file.chassis.size) / 2.0,
        ))
    }

    /// How far `p` is from car `slot`'s hull (its chassis's box; m, 0 inside it).
    pub(crate) fn off_car(&self, slot: usize, p: Vec3) -> f32 {
        let Some((c, r, _, half)) = self.car_box(slot) else {
            return f32::INFINITY;
        };
        let l = r.inverse() * (p - c);
        (l - l.clamp(-half, half)).length()
    }

    /// Spider `i` at `pos`: berserk at a car with someone in it moving near it (the nearest), the
    /// way it charges and how fast; none when it is not (or no longer) berserk. It sticks its
    /// feet near the car.
    pub(crate) fn rage_way(&mut self, i: usize, pos: Vec3) -> Option<(Vec3, f32)> {
        let tick = self.tick;
        if !self.den.tune.rage {
            return None;
        }
        // what sets it off (again): a car with someone in it moving near
        let near = (0..self.vehs.len())
            .filter(|&slot| self.peopled(slot))
            .filter_map(|slot| {
                let (c, _, v, _) = self.car_box(slot)?;
                let d = (c - pos).with_y(0.0).length();
                (d < FROM && v.with_y(0.0).length() > MOVING).then_some((slot, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let r = &mut self.spiders[i].rage;
        match (near, r.car) {
            (Some((slot, _)), Some(c)) if slot == c => r.until = tick + (FOR / DT) as u64,
            (Some((slot, _)), None) => {
                r.car = Some(slot);
                r.until = tick + (FOR / DT) as u64;
                r.since = tick;
                r.rages += 1;
                println!(
                    "play: a spider went berserk at a {} with someone in it",
                    self.vehs[slot].model
                );
            }
            _ => {}
        }
        let r = &mut self.spiders[i].rage;
        let slot = r.car?;
        if tick >= r.until || slot >= self.vehs.len() {
            r.car = None;
            r.strike = None;
            self.spiders[i].climb.sticky = false;
            return None;
        }
        let (c, _, v, _) = self.car_box(slot)?;
        // (at the car with someone still in it, it keeps at it: the chase's while runs from when
        // it last had them in reach or saw them drive near)
        if self.peopled(slot) && self.off_car(slot, pos) < ON_IT {
            self.spiders[i].rage.until = tick + (FOR / DT) as u64;
        }
        let gap = (c - pos).with_y(0.0).length();
        let lead = (gap / (lab::spider::TOP_SPEED + 0.1)).min(LEAD_MOST);
        let aim = c + v.with_y(0.0) * lead;
        let on_it = self.off_car(slot, pos) < ON_IT;
        // (at it: to the window nearest whoever sits in it, outside it; there its feet stuck to the
        // car, its front pair strike at the glass while it is whole, and its head goes in at them
        // once it is not; with nobody left in it, at its middle)
        let inside = (0..self.players.len())
            .find(|&k| self.aboard(k) == Some(crate::seats::Car::Jolt(slot)))
            .and_then(|k| {
                self.body_points(k)
                    .into_iter()
                    .max_by(|a, b| a.y.total_cmp(&b.y))
            });
        // (of the windows near them, the one it is nearest the outside of, weighed by how near
        // them it is: walked at straight, round the car to the far one it shoved the car along)
        let window = inside.and_then(|head| {
            self.panes(slot)
                .into_iter()
                .filter(|p| p.c.distance(head) < STRIKE_NEAR)
                .map(|p| {
                    let stand = p.c + p.n.with_y(0.0).normalize_or_zero() * AT_WINDOW;
                    let score = (stand - pos).with_y(0.0).length() + 1.5 * p.c.distance(head);
                    (p, score)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(p, _)| p)
        });
        let mut strike = None;
        let mut reach = None;
        let mut speed = 1.0;
        let dir = match (on_it, inside, window) {
            (true, Some(head), Some(pane)) => {
                let out = pane.n.with_y(0.0).normalize_or_zero();
                let stand = (pane.c + out * AT_WINDOW).with_y(pos.y);
                let off = (stand - pos).with_y(0.0).length();
                if off > STAND_NEAR {
                    // (round to it, outside the car: aimed further out while on its far side)
                    self.spiders[i].climb.sticky = false;
                    let behind = (pos - c).dot(out) < 0.0;
                    let go = if behind { stand + out * 2.5 } else { stand };
                    speed = 0.6;
                    (go - pos).with_y(0.0).normalize_or_zero()
                } else {
                    self.spiders[i].climb.sticky = true;
                    if pane.whole {
                        strike = Some(pane.nearest(head, 0.08));
                        speed = 0.5;
                        (head - pos).normalize_or_zero()
                    } else {
                        // (the glass gone: its head along the line through the hole to their head
                        // and chest; caught, it backs out a moment and comes again)
                        let at = head - Vec3::Y * 0.2;
                        reach = Some(at);
                        let jaws = self.spiders[i].spider.torso_state(&self.world).1
                            * Vec3::new(0.0, 0.0, lab::spider::CEPH_HALF.z)
                            + pos;
                        let d = jaws.distance(at);
                        let r = &mut self.spiders[i].rage;
                        if d < r.best.0 - CAUGHT_GAIN || r.best.1 == 0 {
                            r.best = (d, tick);
                        }
                        if tick < r.back_until {
                            speed = 0.0;
                        } else if tick > r.best.1 + (CAUGHT_FOR / DT) as u64 {
                            r.back_until = tick + (CAUGHT_BACK / DT) as u64;
                            r.best = (f32::INFINITY, tick);
                            r.tries += 1;
                        }
                        if speed > 0.0 {
                            speed = REACH_SPEED;
                        }
                        (at - pos).normalize_or_zero()
                    }
                }
            }
            (true, _, _) => {
                self.spiders[i].climb.sticky = true;
                (inside.unwrap_or(c) - pos + Vec3::Y * 0.8).normalize_or_zero()
            }
            _ => {
                self.spiders[i].climb.sticky = false;
                (aim - pos).with_y(0.0).normalize_or_zero()
            }
        };
        self.spiders[i].rage.strike = strike;
        self.spiders[i].rage.reach = reach;
        if reach.is_none() {
            self.spiders[i].rage.best = (f32::INFINITY, 0);
        }
        let backing = tick < self.spiders[i].rage.back_until;
        self.spiders[i].rage.backing = backing;
        Some((dir, speed))
    }
}
