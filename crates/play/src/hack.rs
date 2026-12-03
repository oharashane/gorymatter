//! The robot hack (D-212). The owner, 2026-12-02: zombie control and robot control must differ, the
//! herd chaotic and many (D-211), the hack "precise and few"; RTS-style orders, no direct steering:
//! a unit keeps its own body and brain and takes goals; real time only; "a robot camera view and
//! minimap/hud would be cool"; a regular wand spell first, dark magic's unlocking later. His answers
//! the same day: "all of them" can be hacked (troopers, police robots on foot and the dog first, the
//! police cars and the gunship after); "one each at a time, but will continue following orders when
//! switching to other ones"; the minimap always on screen for everyone, its layers switched by what
//! hacks and spells are active; and "yes because they have no masters, will take commands from
//! anyone": a robot someone hacked can be hacked from them.
//!
//! - **The hold** (`hack_hold`, the spell wand's spell `HACK`): the left button held on a robot (a
//!   base robot or a police robot on foot) or the fire dog within `REACH` m, the aim within `SLACK`
//!   of its middle and nothing in the way, for the world's `hack_hold` s (`HOLD`) makes it the
//!   player's. Losing the aim or the line starts it again. One hold at a time; units hacked before
//!   keep doing their last orders. The page draws the hold's ring from what it is told (`hack_hud`).
//! - **Orders** (`hack_order`, a page's `{"hack": ...}` from the mouse, D-212's third addition: a left
//!   click is "click", "follow" at the hacker's own feet else "go"; the left held a second off any
//!   robot "guard"; a double click "destruct", on a unit of theirs "release"): go to a point, attack
//!   what is clicked (a player, a zombie, a robot, the dog), guard a point (strike what comes within
//!   `GUARD_NEAR` of it), follow the hacker, and for the dog destroy itself at a point; none named,
//!   every unit of theirs. Orders may be queued (`queue`, `ORDERS_MOST`), which the page no longer
//!   sends: the shift-queue went with the keyboard. A robot does them through its own brain (`hacked_mind`: `walk_to` and
//!   `close_and_strike`, its balance as ever), the dog through its `dog::Input` (`hacked_dog`).
//! - **The network fights back** (`hack_tick`): the world's `hack_detect` s after the hack (`DETECT`,
//!   at once if the unit strikes a robot of theirs) the robots know it: every free robot within
//!   `NET_NEAR` m goes after it (`Task::Purge`), strikes it and, within `RETAKE_NEAR` m of it, takes
//!   it back: its hack is purged in the world's `hack_purge` s (`PURGE`) and `RETAKE` s sooner for
//!   each such robot at once. Control ends then, when the unit is wrecked (or the dog destroyed), when
//!   its hacker lets it go, leaves or dies, or when someone hacks it from them.
//! - **The picture** (`hack_hud`, sent to the hacker alone every `HUD_EVERY` ticks): the hold, their
//!   units (each with the object its camera rides, its orders and how near its purge is), and while
//!   they hold one the robots' shared picture: every robot, dog and police car of theirs, and every
//!   player where the robots know them to be.
//!
//! Nothing here draws a random number or runs while nobody hacks: a world without the spell is as
//! it was (play's `a_world_without_the_hack_is_unchanged`).

use super::*;
use crate::base::{Aim, Task};
use crate::trooper::Life;
use std::collections::{BTreeMap, VecDeque};

/// The hack's number in the spell list (`spells::SPELLS`, 1 the first).
pub(crate) const HACK: u8 = 6;
/// The hold, the world's `hack_hold` by default (s): "a few seconds".
pub(crate) const HOLD: f32 = 3.0;
/// How long a hacked unit works before the network knows, the world's `hack_detect` (s).
pub(crate) const DETECT: f32 = 10.0;
/// Known, its hack is purged in this long with no robot near it, the world's `hack_purge` (s).
pub(crate) const PURGE: f32 = 60.0;
/// The hold reaches this far from the eye (m).
pub(crate) const REACH: f32 = 40.0;
/// The aim may pass this far from a robot's chest or the dog's middle and still be on it (m).
pub(crate) const SLACK: f32 = 0.6;
/// A police car's middle may be this far off the aim (m: a car is wider than a robot).
pub(crate) const CAR_SLACK: f32 = 1.5;
/// A hacked police car is at its point within this (m), and following stops this far off.
pub(crate) const CAR_THERE: f32 = 6.0;
pub(crate) const CAR_FOLLOW: f32 = 12.0;
/// The hacked helicopter hovers this high over its point (m), and is there within `GUNSHIP_THERE`.
pub(crate) const HOVER: f32 = 25.0;
pub(crate) const GUNSHIP_THERE: f32 = 8.0;
/// Known, every free robot within this of the unit goes after it (m; the robots' `SEE`), and the
/// fire dog within this of it, not after a player, too (D-212's 2nd addition).
pub(crate) const NET_NEAR: f32 = crate::base::SEE;
/// Known, every police car or bike about its business within this of the unit goes after it (m: as
/// far as their robots see, `police::SEE_FAR`; D-212's 2nd addition).
pub(crate) const CAR_NEAR: f32 = police::SEE_FAR;
/// A unit whose middle is more than this over the ground under it is out of the network's reach
/// (m): the helicopter in the air. Nothing of the network's reaches it there (a robot's fist, the
/// dog's flame, a car), and the one gunship there is is the unit itself; its purge is the timer's.
pub(crate) const REACH_UP: f32 = 3.0;
/// A robot's mass (kg, trooper.rs's 200 kg), for what a car's hit on one costs it.
const ROBOT_KG: f32 = 200.0;
/// A robot of theirs this near the unit takes it back, `RETAKE` s for one alone (m, s).
pub(crate) const RETAKE_NEAR: f32 = 2.5;
pub(crate) const RETAKE: f32 = 15.0;
/// How far an order's click reaches (m), and the most orders queued on a unit.
pub(crate) const ORDER_REACH: f32 = 150.0;
pub(crate) const ORDERS_MOST: usize = 8;
/// A point is reached within this (m, across the ground); the dog within `DOG_THERE`.
pub(crate) const THERE: f32 = 0.8;
pub(crate) const DOG_THERE: f32 = 1.5;
/// Following, it keeps this far from its hacker (m).
pub(crate) const FOLLOW_GAP: f32 = 2.5;
/// Guarding, it goes after what comes within this of its point (m).
pub(crate) const GUARD_NEAR: f32 = 6.0;
/// The dog destroys itself within this of its point (m).
pub(crate) const DESTRUCT_NEAR: f32 = 1.2;
/// A blow aimed at a unit lands when the fist's sweep passes this near one of its parts' middles
/// (m) at a robot's killing speed (`base::BLOW_KILLS`).
pub(crate) const BLOW_NEAR: f32 = 0.3;
/// The hacker's page is told every this many ticks.
const HUD_EVERY: u64 = 6;
/// The hold's sound again every this many seconds while it is held.
const PULSE: f32 = 1.0;
/// Robots go after a known unit only every this many ticks (their `THINK`).
const THINK: u64 = 6;

/// A unit of the robots' network, by its serial (never its place in a list).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unit {
    Trooper(u32),
    Dog(u32),
    /// A police car or motorbike with its robot at the controls, by its unit's number (D-191's
    /// units are never taken out of their list).
    Car(u32),
    /// The robots' attack helicopter (D-205; one at a time, its number always 0).
    Gunship(u32),
}

impl Unit {
    /// What the page calls it.
    pub(crate) fn key(self) -> String {
        match self {
            Unit::Trooper(s) => format!("r{s}"),
            Unit::Dog(s) => format!("d{s}"),
            Unit::Car(s) => format!("c{s}"),
            Unit::Gunship(s) => format!("g{s}"),
        }
    }

    pub(crate) fn parse(key: &str) -> Option<Unit> {
        let (k, n) = key.split_at(key.len().min(1));
        let n: u32 = n.parse().ok()?;
        match k {
            "r" => Some(Unit::Trooper(n)),
            "d" => Some(Unit::Dog(n)),
            "c" => Some(Unit::Car(n)),
            "g" => Some(Unit::Gunship(n)),
            _ => None,
        }
    }

    fn is_dog(self) -> bool {
        matches!(self, Unit::Dog(_))
    }

    fn kind(self) -> &'static str {
        match self {
            Unit::Trooper(_) => "robot",
            Unit::Dog(_) => "dog",
            Unit::Car(_) => "car",
            Unit::Gunship(_) => "gunship",
        }
    }
}

/// What an attack order is at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    Player(u32),
    Zombie(u64),
    Unit(Unit),
}

/// An order (a point is on the ground where the click met).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    Go(Vec3),
    Guard(Vec3),
    Attack(Target),
    Follow,
    /// The dog's alone: to the point, and there it destroys itself.
    Destruct(Vec3),
}

impl Order {
    /// Done only when replaced: guarding and following.
    fn holds(self) -> bool {
        matches!(self, Order::Guard(_) | Order::Follow)
    }
}

/// A hacked unit's state, in its brain (`base::Brain::hack`, `dog::Brain::hack`).
#[derive(Clone, Debug)]
pub(crate) struct Hacked {
    /// Its hacker's id, and since when it is theirs.
    pub(crate) by: u32,
    pub(crate) since: u64,
    /// When the network knew of it, and how far its purge has gone (0 to 1).
    pub(crate) found: Option<u64>,
    pub(crate) purge: f32,
    pub(crate) orders: VecDeque<Order>,
}

impl Hacked {
    fn new(by: u32, since: u64) -> Hacked {
        Hacked {
            by,
            since,
            found: None,
            purge: 0.0,
            orders: VecDeque::new(),
        }
    }
}

/// A hold under way: on which unit, since when, the tick it was last held, the last pulse.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    pub(crate) unit: Unit,
    pub(crate) since: u64,
    seen: u64,
    pulse: u64,
}

/// Why a hack ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum End {
    Purged,
    Wrecked,
    Released,
    Taken,
    HackerGone,
}

impl End {
    fn word(self) -> &'static str {
        match self {
            End::Purged => "purged",
            End::Wrecked => "wrecked",
            End::Released => "released",
            End::Taken => "taken",
            End::HackerGone => "hacker gone",
        }
    }
}

/// The hack's state in the game.
#[derive(Default)]
pub(crate) struct Hacks {
    /// Holds under way, by player id.
    pub(crate) holds: BTreeMap<u32, Hold>,
    /// Every hacked unit and its hacker (a mirror of the brains', to know one that is gone).
    pub(crate) held: BTreeMap<Unit, u32>,
    /// Each player's latest unit: their orders' unit when the page names none.
    pub(crate) last: BTreeMap<u32, Unit>,
    /// Those whose page was told something last time (told once more when they have nothing).
    told: BTreeMap<u32, bool>,
    /// What a player's last order or hold came to, and when (shown on their page a while).
    say: BTreeMap<u32, (String, u64)>,
    /// For a measure: none of this runs (a world without the hack, to compare).
    pub(crate) off: bool,
    /// What happened, for the tests and the log: (tick, what).
    pub(crate) log: Vec<(u64, String)>,
    /// Counts: units taken, ended by each way, blows landed on units.
    pub(crate) taken: u32,
    pub(crate) ended: BTreeMap<&'static str, u32>,
    pub(crate) blows: u32,
    /// Counts (D-212's 2nd addition): police cars and bikes sent after a hacked unit; a hacked car's
    /// robot out on foot for an attack, and back at its wheel after.
    pub(crate) cars_sent: u32,
    pub(crate) outs: u32,
    pub(crate) back_in: u32,
    /// Where a unit's hack went when it moved (a hacked police car's robot out on foot and back):
    /// a page's order naming the one still finds the other.
    pub(crate) moved: BTreeMap<Unit, Unit>,
    /// For pictures (`hack_demo`): when the first player joined, and whether it is done.
    demo_join: Option<u64>,
    demo_done: bool,
    /// The scene's last point, the way away from the player, and when the points were given.
    demo_ways: Option<(Vec3, Vec3, f32)>,
}

impl Hacks {
    fn note(&mut self, tick: u64, what: String) {
        println!("play: the hack t={:.1}: {what}", tick as f32 * DT);
        self.log.push((tick, what));
    }
}

impl Game {
    // ------------------------------------------------------------ the units
    /// Unit `u`'s hack state, if it is hacked.
    pub(crate) fn hacked(&self, u: Unit) -> Option<&Hacked> {
        match u {
            Unit::Trooper(s) => self
                .trooper_by_serial(s)
                .and_then(|t| self.troopers.list[t].brain.as_deref())
                .and_then(|b| b.hack.as_ref()),
            Unit::Dog(s) => self
                .dogs
                .list
                .iter()
                .find(|d| d.serial == s)
                .and_then(|d| d.brain.hack.as_ref()),
            Unit::Car(n) => self
                .police
                .units
                .get(n as usize)
                .and_then(|x| x.hack.as_ref()),
            Unit::Gunship(_) => self.gunship.hack.as_ref(),
        }
    }

    pub(crate) fn hacked_mut(&mut self, u: Unit) -> Option<&mut Hacked> {
        match u {
            Unit::Trooper(s) => {
                let t = self.trooper_by_serial(s)?;
                self.troopers.list[t]
                    .brain
                    .as_deref_mut()
                    .and_then(|b| b.hack.as_mut())
            }
            Unit::Dog(s) => self
                .dogs
                .list
                .iter_mut()
                .find(|d| d.serial == s)
                .and_then(|d| d.brain.hack.as_mut()),
            Unit::Car(n) => self
                .police
                .units
                .get_mut(n as usize)
                .and_then(|x| x.hack.as_mut()),
            Unit::Gunship(_) => self.gunship.hack.as_mut(),
        }
    }

    /// The attack helicopter's vehicle, while its robots fly it (none: gone, down, or a player's).
    fn gunship_slot(&self) -> Option<usize> {
        if self.gunship.gone.is_some() {
            return None;
        }
        let s = self.gunship.ship.as_ref()?;
        if !s.crew || matches!(s.job, gunship::Job::Down | gunship::Job::Stolen) {
            return None;
        }
        self.vehs
            .get(s.slot)
            .filter(|v| v.driver.is_none() && v.built.chassis == s.chassis)?;
        Some(s.slot)
    }

    /// Who the hacked helicopter is sent at, if a player (its guns fire on them).
    pub(crate) fn gunship_hack_target(&self) -> Option<(u32, bool)> {
        match self.gunship.hack.as_ref()?.orders.front()? {
            Order::Attack(Target::Player(id)) => self
                .player_index_of(*id)
                .is_some_and(|k| !matches!(self.players[k].mode, Mode::Dead { .. }))
                .then_some((*id, true)),
            _ => None,
        }
    }

    /// Where the hacked helicopter (at `p`) flies, and what it faces: over its point, over its
    /// hacker, off what it is sent at that is not a player; none for a player (its hunt's own
    /// standoff) or with no order (it holds where it is).
    pub(crate) fn gunship_hack_goal(&mut self, p: Vec3) -> Option<(Vec3, Option<Vec3>)> {
        let me = Unit::Gunship(0);
        let by = self.hacked(me)?.by;
        let over =
            |g: &Game, q: Vec3| -> Vec3 { q.with_y(g.floor_at(q.x, q.z, q.y + 40.0) + HOVER) };
        for _ in 0..4 {
            let front = self.hacked(me).and_then(|h| h.orders.front().copied());
            match front {
                None => return Some((p, None)),
                Some(Order::Go(q)) => {
                    if p.with_y(0.0).distance(q.with_y(0.0)) < GUNSHIP_THERE {
                        self.pop_order(me);
                        continue;
                    }
                    return Some((over(self, q), Some(q)));
                }
                Some(Order::Guard(q)) => return Some((over(self, q), None)),
                Some(Order::Follow) => {
                    let f = self
                        .player_index_of(by)
                        .and_then(|k| self.base_player_at(k))?;
                    return Some((over(self, f), Some(f)));
                }
                Some(Order::Attack(tg)) => {
                    let Some((at, _, _, _)) = self.target_aim(tg) else {
                        self.pop_order(me);
                        continue;
                    };
                    if matches!(tg, Target::Player(_)) {
                        return None;
                    }
                    let away = (p - at).with_y(0.0).normalize_or(Vec3::X);
                    return Some((over(self, at + away * 20.0), Some(at)));
                }
                Some(Order::Destruct(_)) => {
                    self.pop_order(me);
                    continue;
                }
            }
        }
        Some((p, None))
    }

    /// Police unit `n`'s vehicle, while it is the robots' (none: gone, or a player at its wheel).
    fn car_slot(&self, n: u32) -> Option<usize> {
        let un = self.police.units.get(n as usize)?;
        if un.gone.is_some() {
            return None;
        }
        let slot = un.slot?;
        self.vehs.get(slot).filter(|v| v.driver.is_none())?;
        Some(slot)
    }

    /// Whether police unit `n` has its robot at the controls (on its business, chasing, or hacked).
    fn car_hackable(&self, n: u32) -> bool {
        self.car_slot(n).is_some()
            && self.police.units.get(n as usize).is_some_and(|un| {
                matches!(
                    un.job,
                    police::Job::Business
                        | police::Job::Chase { .. }
                        | police::Job::Hacked
                        | police::Job::Purge { .. }
                )
            })
    }

    fn dog_by_serial(&self, s: u32) -> Option<usize> {
        self.dogs.list.iter().position(|d| d.serial == s)
    }

    /// Whether unit `u` is still there to hack or to be: a robot with a mind, a dog alive.
    pub(crate) fn unit_alive(&self, u: Unit) -> bool {
        match u {
            Unit::Trooper(s) => self
                .trooper_by_serial(s)
                .is_some_and(|t| self.troopers.list[t].brain.is_some()),
            Unit::Dog(s) => self
                .dog_by_serial(s)
                .is_some_and(|d| !self.dogs.list[d].dead() && self.dog_state(d).is_some()),
            Unit::Car(n) => self.car_slot(n).is_some(),
            Unit::Gunship(_) => self.gunship_slot().is_some(),
        }
    }

    /// Unit `u`'s middle (a robot's pelvis, the dog's torso).
    pub(crate) fn unit_at(&self, u: Unit) -> Option<Vec3> {
        match u {
            Unit::Trooper(s) => {
                let t = self.trooper_by_serial(s)?;
                Some(self.body_at(self.troopers.list[t].body.parts[h::PELVIS]))
            }
            Unit::Dog(s) => self.dog_state(self.dog_by_serial(s)?).map(|s| s.0),
            Unit::Car(n) => Some(self.body_at(self.vehs[self.car_slot(n)?].built.chassis)),
            Unit::Gunship(_) => Some(self.body_at(self.vehs[self.gunship_slot()?].built.chassis)),
        }
    }

    /// Where to walk to unit `u`, what to strike on it (a robot's head, the dog's torso), and how
    /// fast it goes.
    pub(crate) fn unit_aim(&self, u: Unit) -> Option<(Vec3, Vec3, Vec3)> {
        if !self.unit_alive(u) {
            return None;
        }
        match u {
            Unit::Trooper(s) => {
                let t = self.trooper_by_serial(s)?;
                let parts = &self.troopers.list[t].body.parts;
                let pelvis = self.body_at(parts[h::PELVIS]);
                let vel = self
                    .world
                    .body(parts[h::PELVIS])
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                Some((pelvis, self.body_at(parts[h::HEAD]), vel))
            }
            Unit::Dog(s) => {
                let (pos, _, vel, _) = self.dog_state(self.dog_by_serial(s)?)?;
                Some((pos, pos, vel))
            }
            Unit::Car(_) | Unit::Gunship(_) => {
                let slot = match u {
                    Unit::Car(n) => self.car_slot(n)?,
                    _ => self.gunship_slot()?,
                };
                let c = self.vehs[slot].built.chassis;
                let pos = self.body_at(c);
                let vel = self
                    .world
                    .body(c)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                Some((pos, pos + Vec3::Y * 0.6, vel))
            }
        }
    }

    /// Whether the network can reach unit `u` where it is: anything on the ground; the helicopter
    /// only landed or within `REACH_UP` of the ground.
    pub(crate) fn unit_reachable(&self, u: Unit) -> bool {
        match u {
            Unit::Gunship(_) => self
                .unit_at(u)
                .is_some_and(|p| p.y - self.floor_at(p.x, p.z, p.y) <= REACH_UP),
            _ => true,
        }
    }

    /// Unit `u`'s mass (kg).
    pub(crate) fn unit_mass(&self, u: Unit) -> f32 {
        match u {
            Unit::Trooper(_) => ROBOT_KG,
            Unit::Dog(_) => dog::MASS,
            Unit::Car(_) | Unit::Gunship(_) => {
                self.unit_slot(u).map_or(ROBOT_KG, |s| self.veh_mass(s))
            }
        }
    }

    /// Whether what attack target `tg` is stands on foot (a robot's blow can reach it): a player
    /// walking, a zombie, a robot, the dog; not a car, the helicopter or someone in a vehicle.
    fn on_foot(&self, tg: Target) -> bool {
        match tg {
            Target::Player(id) => self
                .player_index_of(id)
                .is_some_and(|k| self.players[k].mode == Mode::Walk),
            Target::Zombie(_) => true,
            Target::Unit(u) => matches!(u, Unit::Trooper(_) | Unit::Dog(_)),
        }
    }

    /// The hacked unit the fire dog `d` (at `pos`) goes after (D-212's 2nd addition): the nearest
    /// the network knows of within `NET_NEAR` and in reach, not itself; and the place to aim at.
    pub(crate) fn dog_purge_prey(&self, d: usize, pos: Vec3) -> Option<(Unit, Vec3)> {
        if self.hacks.off || self.hacks.held.is_empty() {
            return None;
        }
        let me = Unit::Dog(self.dogs.list[d].serial);
        self.hacks
            .held
            .keys()
            .copied()
            .filter(|&u| {
                u != me
                    && self.hacked(u).is_some_and(|h| h.found.is_some())
                    && self.unit_reachable(u)
            })
            .filter_map(|u| self.unit_aim(u).map(|a| (u, a.0)))
            .filter(|(_, p)| p.distance(pos) <= NET_NEAR)
            .min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)))
    }

    /// Unit `u`'s bodies.
    fn unit_bodies(&self, u: Unit) -> Vec<BodyId> {
        match u {
            Unit::Trooper(s) => self
                .trooper_by_serial(s)
                .map_or(Vec::new(), |t| self.troopers.list[t].body.parts.clone()),
            Unit::Dog(s) => self
                .dog_by_serial(s)
                .map_or(Vec::new(), |d| self.dogs.list[d].bodies()),
            Unit::Car(_) | Unit::Gunship(_) => self.unit_slot(u).map_or(Vec::new(), |slot| {
                let b = &self.vehs[slot].built;
                std::iter::once(b.chassis)
                    .chain(b.panels.iter().filter(|p| p.weld.is_some()).map(|p| p.body))
                    .collect()
            }),
        }
    }

    /// Unit `u`'s drawn objects and the one its camera rides (a robot's head, the dog's torso).
    fn unit_objs(&self, u: Unit) -> (Vec<usize>, Option<usize>) {
        match u {
            Unit::Trooper(s) => self.trooper_by_serial(s).map_or((Vec::new(), None), |t| {
                let o = &self.troopers.list[t].objs;
                (o.clone(), o.get(h::HEAD).copied())
            }),
            Unit::Dog(s) => self.dog_by_serial(s).map_or((Vec::new(), None), |d| {
                let o = &self.dogs.list[d].objs;
                (o.clone(), o.first().copied())
            }),
            Unit::Car(_) | Unit::Gunship(_) => {
                self.unit_slot(u).map_or((Vec::new(), None), |slot| {
                    let v = &self.vehs[slot];
                    let chassis = v.objs.iter().copied().find(|&o| {
                        self.objs
                            .get(o)
                            .is_some_and(|x| x.body == Some(v.built.chassis))
                    });
                    (v.objs.clone(), chassis)
                })
            }
        }
    }

    /// The unit body `b` belongs to, if any.
    fn unit_of(&self, b: BodyId) -> Option<Unit> {
        if let Some((t, _)) = self.trooper_of(b)
            && self.troopers.list[t].brain.is_some()
        {
            return Some(Unit::Trooper(self.troopers.list[t].serial));
        }
        if let Some((d, _)) = self.dog_of(b) {
            return Some(Unit::Dog(self.dogs.list[d].serial));
        }
        let slot = self.vehicle_of(b)?;
        if self.gunship_slot() == Some(slot) {
            return Some(Unit::Gunship(0));
        }
        let n = self
            .police
            .units
            .iter()
            .position(|u| u.slot == Some(slot))? as u32;
        self.car_hackable(n).then_some(Unit::Car(n))
    }

    /// A vehicle unit's slot.
    fn unit_slot(&self, u: Unit) -> Option<usize> {
        match u {
            Unit::Car(n) => self.car_slot(n),
            Unit::Gunship(_) => self.gunship_slot(),
            _ => None,
        }
    }

    /// Every unit that could be hacked now.
    fn units(&self) -> Vec<Unit> {
        let mut out: Vec<Unit> = self
            .troopers
            .list
            .iter()
            .filter(|t| t.brain.is_some())
            .map(|t| Unit::Trooper(t.serial))
            .collect();
        out.extend(
            self.dogs
                .list
                .iter()
                .filter(|d| !d.dead())
                .map(|d| Unit::Dog(d.serial)),
        );
        out.extend(
            (0..self.police.units.len() as u32)
                .filter(|&n| self.car_hackable(n))
                .map(Unit::Car),
        );
        if self.gunship_slot().is_some() {
            out.push(Unit::Gunship(0));
        }
        out
    }

    // ------------------------------------------------------------ the hold
    /// The unit player `k`'s aim is on (from `eye` along `look`), within `REACH` and `SLACK` and in
    /// their sight.
    pub(crate) fn hack_aim(&self, k: usize, eye: Vec3, look: Vec3) -> Option<Unit> {
        let own = self.own_bodies(k);
        let mut best: Option<(f32, Unit)> = None;
        for u in self.units() {
            // (a robot by its head, chest or pelvis, whichever the aim passes nearest)
            let pts: Vec<Vec3> = match u {
                Unit::Trooper(s) => self.trooper_by_serial(s).map_or(Vec::new(), |t| {
                    let parts = &self.troopers.list[t].body.parts;
                    [h::HEAD, h::CHEST, h::PELVIS]
                        .iter()
                        .map(|&i| self.body_at(parts[i]))
                        .collect()
                }),
                Unit::Dog(_) => self.unit_at(u).into_iter().collect(),
                Unit::Car(_) | Unit::Gunship(_) => self
                    .unit_at(u)
                    .map(|p| p + Vec3::Y * 0.4)
                    .into_iter()
                    .collect(),
            };
            let off_of = |m: Vec3| -> f32 {
                let along = (m - eye).dot(look);
                (m - (eye + look * along)).length()
            };
            let Some(mid) = pts
                .into_iter()
                .min_by(|a, b| off_of(*a).total_cmp(&off_of(*b)))
            else {
                continue;
            };
            let along = (mid - eye).dot(look);
            if !(0.5..=REACH).contains(&along) {
                continue;
            }
            let off = off_of(mid);
            let slack = if matches!(u, Unit::Car(_) | Unit::Gunship(_)) {
                CAR_SLACK
            } else {
                SLACK
            };
            if off > slack {
                continue;
            }
            // (in sight: nothing but the unit itself between)
            let way = mid - eye;
            let len = way.length();
            let ray = oxijolt::RayCast::new(v3(eye), way.into());
            let clear = match self
                .world
                .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&own))
            {
                Ok(Some(hit)) => {
                    hit.fraction * len >= len - 0.3 || self.unit_of(hit.body) == Some(u)
                }
                _ => true,
            };
            if !clear {
                continue;
            }
            let score = off / along;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, u));
            }
        }
        best.map(|b| b.1)
    }

    /// Player `k` with the hack spell on 6, each tick (`spells::spell_wand`): the left button held on
    /// a unit counts toward the hold; off it, or let go, the hold starts again.
    pub(crate) fn hack_hold(&mut self, k: usize, eye: Vec3, look: Vec3, held: bool) {
        if self.hacks.off {
            return;
        }
        let tick = self.tick;
        let id = self.players[k].id;
        let on = if held {
            self.hack_aim(k, eye, look)
        } else {
            None
        };
        // (a unit already theirs is no hold)
        let on = on.filter(|&u| self.hacked(u).is_none_or(|h| h.by != id));
        let Some(u) = on else {
            if self.hacks.holds.remove(&id).is_some() && held {
                self.hacks.say.insert(
                    id,
                    ("the hack lost its aim: hold it on a robot".into(), tick),
                );
            }
            return;
        };
        let hold = match self.hacks.holds.get(&id).copied() {
            Some(h) if h.unit == u => Hold { seen: tick, ..h },
            _ => {
                let at = self.unit_aim(u).map_or(eye, |a| a.1);
                self.hacks
                    .note(tick, format!("player {id} holds the hack on {}", u.key()));
                self.event("hack_in", at, json!({"by": id}));
                Hold {
                    unit: u,
                    since: tick,
                    seen: tick,
                    pulse: tick,
                }
            }
        };
        let mut hold = hold;
        if (tick - hold.pulse) as f32 * DT >= PULSE {
            hold.pulse = tick;
            let at = self.unit_aim(u).map_or(eye, |a| a.1);
            self.event("hack_in", at, json!({"by": id}));
        }
        let need = self.settings.get(settings::K::HackHold);
        if (tick - hold.since) as f32 * DT >= need {
            self.hacks.holds.remove(&id);
            self.hack_take(id, u);
        } else {
            self.hacks.holds.insert(id, hold);
        }
    }

    /// Unit `u` is player `id`'s now (from whoever had it, if anyone did).
    pub(crate) fn hack_take(&mut self, id: u32, u: Unit) {
        let tick = self.tick;
        // (someone else's: taken from them, the network's knowing kept)
        let before = self.hacked(u).cloned();
        if let Some(b) = &before
            && b.by != id
        {
            self.tell_end(b.by, u, End::Taken);
        }
        let mut h = Hacked::new(id, tick);
        if let Some(b) = before {
            h.found = b.found;
            h.purge = b.purge;
        }
        match u {
            Unit::Trooper(s) => {
                let Some(t) = self.trooper_by_serial(s) else {
                    return;
                };
                let holding = self.troopers.list[t]
                    .brain
                    .as_deref()
                    .and_then(|b| b.holding);
                if let Some(who) = holding {
                    self.bubble_release(who, "its robot was hacked");
                }
                let tr = &mut self.troopers.list[t];
                if let Some(b) = tr.brain.as_deref_mut() {
                    b.hack = Some(h);
                    b.task = Task::Hacked;
                    b.strike = None;
                    b.holding = None;
                    b.resting = false;
                }
                tr.route.clear();
                tr.next = 0;
                if let Ok(mut r) = self.world.ragdoll_mut(tr.body.id) {
                    r.activate();
                }
            }
            Unit::Dog(s) => {
                let Some(d) = self.dog_by_serial(s) else {
                    return;
                };
                let dog = &mut self.dogs.list[d];
                dog.brain.hack = Some(h);
                dog.brain.angry.clear();
                dog.input = dog::Input::default();
                self.dog_wake(d);
            }
            Unit::Car(n) => {
                let Some(slot) = self.car_slot(n) else {
                    return;
                };
                let un = &mut self.police.units[n as usize];
                un.hack = Some(h);
                un.job = police::Job::Hacked;
                un.to = None;
                un.driver.set(crate::autodrive::Goal::Halt);
                self.vehs[slot].siren = false;
            }
            Unit::Gunship(_) => {
                if self.gunship_slot().is_none() {
                    return;
                }
                self.gunship.hack = Some(h);
            }
        }
        self.hacks.held.insert(u, id);
        self.hacks.last.insert(id, u);
        self.hacks.taken += 1;
        self.hacks
            .say
            .insert(id, (format!("hacked: {}", unit_word(u)), tick));
        self.hacks
            .note(tick, format!("player {id} hacked {}", u.key()));
        let at = self.unit_aim(u).map_or(Vec3::ZERO, |a| a.1);
        self.event("hack_done", at, json!({"by": id, "unit": u.key()}));
    }

    /// Unit `u`'s hack ended (`why`): its brain its own again, the robots after it back to their
    /// work.
    pub(crate) fn hack_end(&mut self, u: Unit, why: End) {
        let tick = self.tick;
        let by = self.hacks.held.remove(&u);
        if let Some(by) = by {
            self.tell_end(by, u, why);
        }
        match u {
            Unit::Trooper(s) => {
                if let Some(t) = self.trooper_by_serial(s)
                    && let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                {
                    b.hack = None;
                    b.task = Task::Back;
                    b.strike = None;
                }
            }
            Unit::Dog(s) => {
                if let Some(d) = self.dog_by_serial(s) {
                    self.dogs.list[d].brain.hack = None;
                    self.dogs.list[d].input = dog::Input::default();
                }
            }
            Unit::Car(n) => {
                if let Some(un) = self.police.units.get_mut(n as usize) {
                    un.hack = None;
                    if un.job == police::Job::Hacked {
                        self.unit_about(n as usize);
                    }
                }
            }
            Unit::Gunship(_) => {
                self.gunship.hack = None;
                // (flying, it goes home; parked, it stays)
                if let Some(s) = self.gunship.ship.as_mut()
                    && matches!(s.job, gunship::Job::Hunt { .. })
                {
                    s.job = gunship::Job::Home;
                    s.post = None;
                }
            }
        }
        for tr in self.troopers.list.iter_mut() {
            if let Some(b) = tr.brain.as_deref_mut()
                && b.task == (Task::Purge { unit: u })
            {
                b.task = Task::Back;
                b.strike = None;
            }
        }
        *self.hacks.ended.entry(why.word()).or_default() += 1;
        self.hacks.note(
            tick,
            format!(
                "{}'s hack ended ({}), player {}'s",
                u.key(),
                why.word(),
                by.unwrap_or(0)
            ),
        );
        if matches!(why, End::Purged | End::Released)
            && let Some(at) = self.unit_aim(u).map(|a| a.1)
        {
            self.event(
                "hack_purge",
                at,
                json!({"unit": u.key(), "why": why.word()}),
            );
        }
    }

    /// Player `by` told their unit `u` is theirs no more.
    fn tell_end(&mut self, by: u32, u: Unit, why: End) {
        let tick = self.tick;
        if self.hacks.last.get(&by) == Some(&u) {
            self.hacks.last.remove(&by);
        }
        self.hacks.held.remove(&u);
        let say = match why {
            End::Purged => format!("the robots purged your hack of {}", unit_word(u)),
            End::Wrecked => format!("your {} is wrecked", unit_word(u)),
            End::Released => format!("you let {} go", unit_word(u)),
            End::Taken => format!("someone hacked your {} from you", unit_word(u)),
            End::HackerGone => String::new(),
        };
        self.hacks.say.insert(by, (say, tick));
        if let Some(k) = self.player_index_of(by) {
            let m = json!({"t": "hack_end", "unit": u.key(), "why": why.word()});
            let _ = self.players[k].tx.send(Out::Text(m.to_string()));
        }
    }

    fn player_index_of(&self, id: u32) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    // ------------------------------------------------------------ orders
    /// A page's order (`{"hack": {"do", "units", "dir", "queue"}}`, D-212's third addition: from the
    /// mouse, no command mode): `what` is "click" (the left click: "follow" on the ground at their own
    /// feet, else "go"), "go" (attack, if the click is on something to attack), "guard", "follow",
    /// "destruct", "stop" or "release"; `units` the page's selected units (none: all of theirs); `dir`
    /// the crosshair's way from the eye.
    pub(crate) fn hack_order(
        &mut self,
        id: u32,
        units: &[String],
        what: &str,
        dir: Option<[f32; 3]>,
        queue: bool,
    ) {
        if self.hacks.off {
            return;
        }
        let tick = self.tick;
        let Some(k) = self.player_index_of(id) else {
            return;
        };
        let mut mine: Vec<Unit> = units
            .iter()
            .filter_map(|s| Unit::parse(s))
            .map(|u| self.unit_now(u, id))
            .filter(|&u| self.hacked(u).is_some_and(|h| h.by == id))
            .collect();
        // (none named: every unit of theirs, D-212's third addition, the mouse's "all your units of
        // that spell's kind if none are selected"; before, their latest)
        if units.is_empty() {
            mine = self
                .hacks
                .held
                .iter()
                .filter(|(_, by)| **by == id)
                .map(|(u, _)| *u)
                .filter(|&u| self.hacked(u).is_some_and(|h| h.by == id))
                .collect();
        }
        mine.sort();
        mine.dedup();
        if mine.is_empty() {
            self.hacks.say.insert(
                id,
                (
                    "no robot of yours: hack one first (6, hold left on it)".into(),
                    tick,
                ),
            );
            return;
        }
        // where and what the click met
        let click = dir.and_then(|d| {
            let d = Vec3::from_array(d);
            if !d.is_finite() || d.length() < 0.1 {
                return None;
            }
            let (eye, _) = self.look_of(k).or_else(|| {
                self.base_player_at(k)
                    .map(|f| (f + Vec3::Y * (HEIGHT - 0.18), Vec3::NEG_Z))
            })?;
            Some(self.order_click(k, eye, d.normalize()))
        });
        // (the left click, D-212's third addition: on the ground at their own feet "follow me", else
        // as "go": to the point, or at what it is on)
        let what = match (what, click) {
            ("click", Some(Click::At(p))) if self.at_own_feet(k, p) => "follow",
            ("click", _) => "go",
            _ => what,
        };
        // (a click on a unit of their own is no attack on it: those sent go to where it stands)
        let on_own = matches!(click, Some(Click::On(Target::Unit(v), _))
            if self.hacked(v).is_some_and(|h| h.by == id));
        let mut said = String::new();
        for u in mine {
            let order = match (what, click) {
                ("release", _) => {
                    self.hack_end(u, End::Released);
                    said = format!("let {} go", unit_word(u));
                    continue;
                }
                ("stop", _) => {
                    if let Some(h) = self.hacked_mut(u) {
                        h.orders.clear();
                    }
                    said = "stopped".into();
                    continue;
                }
                ("follow", _) => Order::Follow,
                ("go", Some(Click::On(tg, _))) if tg != Target::Unit(u) && !on_own => {
                    Order::Attack(tg)
                }
                ("go", Some(Click::On(_, p) | Click::At(p))) => Order::Go(p),
                ("guard", Some(Click::On(_, p) | Click::At(p))) => Order::Guard(p),
                ("destruct", Some(Click::On(_, p) | Click::At(p))) => {
                    if !u.is_dog() {
                        said = "only the fire dog destroys itself".into();
                        continue;
                    }
                    Order::Destruct(p)
                }
                _ => {
                    said = "that order needs a place: click where".into();
                    continue;
                }
            };
            let Some(h) = self.hacked_mut(u) else {
                continue;
            };
            if queue {
                // (after a guard or a follow, the next order takes its place: those hold till replaced)
                if h.orders.back().is_some_and(|o| o.holds()) {
                    h.orders.pop_back();
                }
                if h.orders.len() < ORDERS_MOST {
                    h.orders.push_back(order);
                }
            } else {
                h.orders.clear();
                h.orders.push_back(order);
            }
            said = order_word(order);
            let at = match order {
                Order::Go(p) | Order::Guard(p) | Order::Destruct(p) => Some(p),
                _ => None,
            };
            if let Some(p) = at {
                self.event_unheard("hack_order", p, json!({"by": id, "what": what}));
            }
        }
        self.hacks.note(
            tick,
            format!(
                "player {id} ordered {what}{}: {said}",
                if queue { " (queued)" } else { "" }
            ),
        );
        self.hacks.say.insert(id, (said, tick));
    }

    /// What player `k`'s click from `eye` along `dir` meets: someone or something to attack (and
    /// where), else the point on what it meets.
    fn order_click(&self, k: usize, eye: Vec3, dir: Vec3) -> Click {
        let player = self.player_on_look(k, eye, dir, ORDER_REACH);
        let own = self.own_bodies(k);
        let ray = oxijolt::RayCast::new(v3(eye), (dir * ORDER_REACH).into());
        let hit = self
            .world
            .cast_ray(&ray, &seats::tool_filter(&own))
            .ok()
            .flatten();
        let hit_d = hit
            .as_ref()
            .map_or(ORDER_REACH, |h| h.fraction * ORDER_REACH);
        if let Some((j, d)) = player
            && d < hit_d
        {
            let at = self.base_player_at(j).unwrap_or(eye + dir * d);
            return Click::On(Target::Player(self.players[j].id), at);
        }
        let Some(hit) = hit else {
            // (nothing met: the ground where the way comes down to the floor, if it does)
            let p = if dir.y < -0.01 {
                eye + dir * ((eye.y - self.floor_at(eye.x, eye.z, eye.y)) / -dir.y).min(ORDER_REACH)
            } else {
                eye + dir * ORDER_REACH
            };
            return Click::At(p);
        };
        let p = eye + dir * hit_d;
        if let Some(u) = self.unit_of(hit.body) {
            return Click::On(Target::Unit(u), self.unit_at(u).unwrap_or(p));
        }
        if let Some(z) = self.zombie_of(hit.body) {
            return Click::On(Target::Zombie(self.zombies[z].serial), p);
        }
        Click::At(p)
    }

    /// Where an attack on `tg` walks to, what it strikes, how fast that goes, and the blow's aim;
    /// none when it is no more (dead, gone, wrecked).
    fn target_aim(&self, tg: Target) -> Option<(Vec3, Vec3, Vec3, Aim)> {
        match tg {
            Target::Player(id) => {
                let k = self.player_index_of(id)?;
                let at = self.base_player_at(k)?;
                let vel = if self.players[k].mode == Mode::Walk {
                    self.players[k].vel
                } else {
                    Vec3::ZERO
                };
                Some((at, at + Vec3::Y * (HEIGHT - 0.15), vel, Aim::Player(id)))
            }
            Target::Zombie(s) => {
                let z = self.zombie_by_serial(s)?;
                if !self.zombie_alive(z) || self.zombies[z].gibbed {
                    return None;
                }
                let pelvis = self.zombies[z].body.parts[h::PELVIS];
                let at = self.body_at(pelvis);
                let vel = self
                    .world
                    .body(pelvis)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                Some((at, self.zombie_head(z), vel, Aim::Zombie))
            }
            Target::Unit(u) => {
                let (at, strike, vel) = self.unit_aim(u)?;
                Some((at, strike, vel, Aim::Unit(u)))
            }
        }
    }

    /// What threatens a guard's point `p`: the nearest living zombie within `GUARD_NEAR` of it, or a
    /// robot after unit `u` there.
    fn guard_threat(&self, u: Unit, p: Vec3) -> Option<Target> {
        let zombie = self
            .nearest_zombie(p, GUARD_NEAR)
            .map(|(z, at)| (at.distance(p), Target::Zombie(self.zombies[z].serial)));
        let robot = self
            .troopers
            .list
            .iter()
            .filter(|t| {
                t.life == Life::Up
                    && t.brain
                        .as_deref()
                        .is_some_and(|b| b.task == (Task::Purge { unit: u }))
            })
            .map(|t| {
                (
                    self.body_at(t.body.parts[h::PELVIS]).distance(p),
                    Target::Unit(Unit::Trooper(t.serial)),
                )
            })
            .filter(|r| r.0 <= GUARD_NEAR)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match (zombie, robot) {
            (Some(z), Some(r)) => Some(if r.0 < z.0 { r.1 } else { z.1 }),
            (z, r) => z.or(r).map(|x| x.1),
        }
    }

    /// Robot `t`, hacked: its first order done through its own brain (a walk, a blow), each think.
    pub(crate) fn hacked_mind(&mut self, t: usize) {
        let Some(h) = self.troopers.list[t]
            .brain
            .as_deref()
            .and_then(|b| b.hack.clone())
        else {
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.task = Task::Back;
            }
            return;
        };
        let me = Unit::Trooper(self.troopers.list[t].serial);
        let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        let here = pelvis.with_y(0.0);
        for _ in 0..4 {
            let front = self.hacked(me).and_then(|h| h.orders.front().copied());
            match front {
                None => {
                    // (a police robot whose car waits for it walks back to its wheel, and gets in
                    // there still its hacker's: `unit_tick`'s robot out, D-212's 2nd addition)
                    match self.police_robot_door(t) {
                        Some(door) if here.distance(door.with_y(0.0)) > 0.5 => {
                            self.trooper_disarm(t);
                            self.walk_to(t, door, 0.0);
                        }
                        _ => self.trooper_stand(t),
                    }
                    return;
                }
                Some(Order::Go(p)) => {
                    if here.distance(p.with_y(0.0)) < THERE {
                        self.pop_order(me);
                        continue;
                    }
                    self.trooper_disarm(t);
                    self.walk_to(t, p, 0.0);
                    return;
                }
                Some(Order::Guard(p)) => {
                    match self.guard_threat(me, p).and_then(|tg| self.target_aim(tg)) {
                        Some((at, strike, vel, aim)) => {
                            // (a step or two off its point at most)
                            let off = (at - p).with_y(0.0);
                            let at = if off.length() > GUARD_NEAR {
                                p + off.normalize_or_zero() * GUARD_NEAR
                            } else {
                                at
                            };
                            self.close_and_strike(t, at, strike, vel, aim);
                        }
                        None if here.distance(p.with_y(0.0)) > THERE => {
                            self.trooper_disarm(t);
                            self.walk_to(t, p, 0.0);
                        }
                        None => self.trooper_stand(t),
                    }
                    return;
                }
                Some(Order::Attack(tg)) => {
                    let Some((at, strike, vel, aim)) = self.target_aim(tg) else {
                        self.pop_order(me);
                        continue;
                    };
                    self.close_and_strike(t, at, strike, vel, aim);
                    return;
                }
                Some(Order::Follow) => {
                    let feet = self
                        .player_index_of(h.by)
                        .and_then(|k| self.base_player_at(k));
                    match feet {
                        Some(f) if here.distance(f.with_y(0.0)) > FOLLOW_GAP + 0.5 => {
                            self.trooper_disarm(t);
                            self.walk_to(t, f, FOLLOW_GAP);
                        }
                        _ => self.trooper_stand(t),
                    }
                    return;
                }
                Some(Order::Destruct(_)) => {
                    self.pop_order(me);
                    continue;
                }
            }
        }
    }

    /// Robot `t` stands where it is, its arm down.
    fn trooper_stand(&mut self, t: usize) {
        self.trooper_disarm(t);
        let tr = &mut self.troopers.list[t];
        tr.route.clear();
        tr.next = 0;
    }

    /// Robot `t`'s wound-up arm let down (a blow under way finishes).
    fn trooper_disarm(&mut self, t: usize) {
        if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
            && b.strike.is_some_and(|s| s.armed)
        {
            b.strike = None;
        }
    }

    fn pop_order(&mut self, u: Unit) {
        if let Some(h) = self.hacked_mut(u) {
            h.orders.pop_front();
        }
    }

    /// Where police robot `t` gets back into its car or onto its bike, while it waits for it.
    pub(crate) fn police_robot_door(&self, t: usize) -> Option<Vec3> {
        let Some(crate::base::Duty::Police { unit }) =
            self.troopers.list[t].brain.as_deref().map(|b| b.duty)
        else {
            return None;
        };
        let un = self.police.units.get(unit)?;
        if un.gone.is_some() || un.job != police::Job::Out {
            return None;
        }
        self.police_door(unit)
    }

    /// Unit `from`'s hack moved to unit `to`, the same hacker's with its orders, the network's knowing
    /// and its purge as they were (D-212's 2nd addition: a hacked police car's robot out on foot to
    /// strike, and back at its wheel); the robots and cars after the one now after the other.
    pub(crate) fn hack_move(&mut self, from: Unit, to: Unit) {
        let tick = self.tick;
        let h = match from {
            Unit::Car(n) => self
                .police
                .units
                .get_mut(n as usize)
                .and_then(|un| un.hack.take()),
            Unit::Trooper(s) => self.trooper_by_serial(s).and_then(|t| {
                let b = self.troopers.list[t].brain.as_deref_mut()?;
                b.task = Task::Back;
                b.hack.take()
            }),
            _ => None,
        };
        let Some(h) = h else {
            return;
        };
        let by = h.by;
        match to {
            Unit::Trooper(s) => {
                let Some(t) = self.trooper_by_serial(s) else {
                    return;
                };
                let tr = &mut self.troopers.list[t];
                if let Some(b) = tr.brain.as_deref_mut() {
                    b.hack = Some(h);
                    b.task = Task::Hacked;
                    b.strike = None;
                    b.resting = false;
                }
                tr.route.clear();
                tr.next = 0;
            }
            Unit::Car(n) => {
                let Some(un) = self.police.units.get_mut(n as usize) else {
                    return;
                };
                un.hack = Some(h);
                un.job = police::Job::Hacked;
                un.to = None;
                un.driver.set(crate::autodrive::Goal::Halt);
                if let Some(slot) = un.slot
                    && let Some(v) = self.vehs.get_mut(slot)
                {
                    v.siren = false;
                }
            }
            _ => return,
        }
        self.hacks.held.remove(&from);
        self.hacks.held.insert(to, by);
        if self.hacks.last.get(&by) == Some(&from) {
            self.hacks.last.insert(by, to);
        }
        self.hacks.moved.insert(from, to);
        for tr in self.troopers.list.iter_mut() {
            if let Some(b) = tr.brain.as_deref_mut()
                && b.task == (Task::Purge { unit: from })
            {
                b.task = Task::Purge { unit: to };
            }
        }
        for un in self.police.units.iter_mut() {
            if un.job == (police::Job::Purge { unit: from }) {
                un.job = police::Job::Purge { unit: to };
            }
        }
        self.hacks
            .note(tick, format!("{}'s hack moved to {}", from.key(), to.key()));
    }

    /// Unit `u` as player `id` knows it: the unit its hack moved to, if theirs moved.
    fn unit_now(&self, mut u: Unit, id: u32) -> Unit {
        for _ in 0..4 {
            if self.hacked(u).is_some_and(|h| h.by == id) {
                break;
            }
            match self.hacks.moved.get(&u) {
                Some(&v) => u = v,
                None => break,
            }
        }
        u
    }

    /// Robot `t` of the network after hacked unit `u`: at it, striking it; back to its work once it
    /// is theirs again or gone.
    pub(crate) fn purge_mind(&mut self, t: usize, u: Unit) {
        let aim = self
            .hacked(u)
            .filter(|_| self.unit_reachable(u))
            .and_then(|_| self.unit_aim(u));
        let Some((at, strike, vel)) = aim else {
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.task = Task::Back;
                b.strike = None;
            }
            return;
        };
        self.close_and_strike(t, at, strike, vel, Aim::Unit(u));
    }

    /// The fire dog `d` (at `pos`, turned `rot`), hacked: its first order as its `Input`.
    pub(crate) fn hacked_dog(&mut self, d: usize, pos: Vec3, rot: Quat) -> dog::Input {
        let me = Unit::Dog(self.dogs.list[d].serial);
        let by = self.hacked(me).map_or(0, |h| h.by);
        let here = pos.with_y(0.0);
        for _ in 0..4 {
            let front = self.hacked(me).and_then(|h| h.orders.front().copied());
            match front {
                None => return dog::Input::default(),
                Some(Order::Go(p)) => {
                    if here.distance(p.with_y(0.0)) < DOG_THERE {
                        self.pop_order(me);
                        continue;
                    }
                    return self.dog_go(d, pos, rot, p, 0.0, dog::TROT);
                }
                Some(Order::Guard(p)) => {
                    let threat = self
                        .guard_threat(me, p)
                        .and_then(|tg| self.target_aim(tg))
                        .map(|a| a.1);
                    return match threat {
                        Some(aim) => self.dog_flame_at(d, pos, aim),
                        None if here.distance(p.with_y(0.0)) > DOG_THERE => {
                            self.dog_go(d, pos, rot, p, 0.0, dog::TROT)
                        }
                        None => dog::Input::default(),
                    };
                }
                Some(Order::Attack(tg)) => {
                    let Some((_, strike, _, _)) = self.target_aim(tg) else {
                        self.pop_order(me);
                        continue;
                    };
                    // (a player's chest, not their head)
                    let aim = match tg {
                        Target::Player(_) => strike - Vec3::Y * 0.6,
                        _ => strike,
                    };
                    return self.dog_flame_at(d, pos, aim);
                }
                Some(Order::Follow) => {
                    let feet = self
                        .player_index_of(by)
                        .and_then(|k| self.base_player_at(k));
                    return match feet {
                        Some(f) => self.dog_go(d, pos, rot, f, FOLLOW_GAP, dog::TROT),
                        None => dog::Input::default(),
                    };
                }
                Some(Order::Destruct(p)) => {
                    if here.distance(p.with_y(0.0)) < DESTRUCT_NEAR {
                        self.pop_order(me);
                        self.dog_blows(d, Some(by), "self-destructed on its hacker's order");
                        return dog::Input::default();
                    }
                    return self.dog_go(d, pos, rot, p, 0.0, dog::TROT);
                }
            }
        }
        dog::Input::default()
    }

    /// Police unit `u` (its vehicle `slot`), hacked: its robot drives it where its first order says,
    /// by the roads as it drives about its business (`road_command`), each tick.
    pub(crate) fn hacked_car(&mut self, u: usize, slot: usize) {
        let me = Unit::Car(u as u32);
        let Some(by) = self.hacked(me).map(|h| h.by) else {
            self.unit_about(u);
            return;
        };
        let p = self.body_at(self.vehs[slot].built.chassis).with_y(0.0);
        let mut goal = None;
        for _ in 0..4 {
            let front = self.hacked(me).and_then(|h| h.orders.front().copied());
            goal = match front {
                None => None,
                Some(Order::Go(q)) => {
                    let arrived =
                        self.police.units[u].to == Some(q) && self.police.units[u].driver.arrived;
                    if p.distance(q.with_y(0.0)) < CAR_THERE || arrived {
                        self.pop_order(me);
                        continue;
                    }
                    Some(q)
                }
                Some(Order::Guard(q)) => (p.distance(q.with_y(0.0)) > CAR_THERE).then_some(q),
                Some(Order::Attack(tg)) => match self.target_aim(tg) {
                    Some(a) => {
                        // (at what stands on foot, near it and slow, or where the roads take it
                        // nearest: its robot gets out and strikes it as police robots on foot do,
                        // D-212's 2nd addition; at a car, the helicopter or someone in a vehicle
                        // a blow does nothing, and it drives at them)
                        let d = p.distance(a.0.with_y(0.0));
                        let speed = self
                            .world
                            .body(self.vehs[slot].built.chassis)
                            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
                        let road_end = self.police.units[u].to.is_some()
                            && self.police.units[u].driver.arrived;
                        if self.on_foot(tg)
                            && speed < police::STILL_UNDER
                            && (d < police::ON_FOOT_NEAR || (road_end && d < NET_NEAR))
                        {
                            self.car_robot_out(u);
                            return;
                        }
                        Some(a.0)
                    }
                    None => {
                        self.pop_order(me);
                        continue;
                    }
                },
                Some(Order::Follow) => self
                    .player_index_of(by)
                    .and_then(|k| self.base_player_at(k))
                    .filter(|f| p.distance(f.with_y(0.0)) > CAR_FOLLOW),
                Some(Order::Destruct(_)) => {
                    self.pop_order(me);
                    continue;
                }
            };
            break;
        }
        let un = &mut self.police.units[u];
        match goal {
            Some(q) => {
                // (planned again only when the goal has moved a few metres: a target on the move)
                if un.to.is_none_or(|t| t.distance(q) > 4.0) {
                    un.to = Some(q);
                    un.driver.set(crate::autodrive::Goal::To(q));
                }
            }
            None => {
                if un.to.is_some() {
                    un.to = None;
                    un.driver.set(crate::autodrive::Goal::Halt);
                }
            }
        }
        let c = self.road_command(u, slot);
        self.unit_command(u, slot, c);
    }

    /// Hacked police unit `u`'s robot out of its car (or off its bike) on foot, its hack and orders
    /// with it (D-212's 2nd addition): a robot of the network's on foot, its hacker's as the car was.
    /// Done with its orders it walks back and gets in (`unit_tick`), and the car is theirs again.
    fn car_robot_out(&mut self, u: usize) {
        let tick = self.tick;
        let Some(t) = self.police_out(u, Task::Hacked, 0.0) else {
            return;
        };
        let s = self.troopers.list[t].serial;
        self.hacks.outs += 1;
        self.hacks
            .note(tick, format!("c{u}'s robot gets out as r{s} to strike"));
        self.hack_move(Unit::Car(u as u32), Unit::Trooper(s));
    }

    /// A robot's blow aimed at unit `u` (robot `t`'s, its fist from `was` to `fist` at `speed`):
    /// whether it met one of its parts fast enough. A hacked robot's blow on one of the network's
    /// gives it away at once.
    pub(crate) fn unit_blow(
        &mut self,
        t: usize,
        u: Unit,
        was: Vec3,
        fist: Vec3,
        speed: f32,
    ) -> bool {
        if speed < crate::base::BLOW_KILLS {
            return false;
        }
        let seg = fist - was;
        let near = |p: Vec3| -> f32 {
            let k = ((p - was).dot(seg) / seg.length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(was + seg * k)
        };
        let met = self
            .unit_bodies(u)
            .into_iter()
            .map(|b| self.body_at(b))
            .any(|p| near(p) <= BLOW_NEAR);
        if !met {
            return false;
        }
        let tick = self.tick;
        self.hacks.blows += 1;
        let striker = Unit::Trooper(self.troopers.list[t].serial);
        self.hacks.note(
            tick,
            format!("{}'s blow met {} ({speed:.1} m/s)", striker.key(), u.key()),
        );
        // (a hacked robot striking one of theirs: known at once)
        if self.hacked(u).is_none()
            && let Some(h) = self.hacked_mut(striker)
            && h.found.is_none()
        {
            h.found = Some(tick);
            self.hacks
                .note(tick, format!("{} gave itself away", striker.key()));
        }
        true
    }

    // ------------------------------------------------------------ each tick
    /// Each tick, before the robots think: holds no longer held dropped; each hacked unit's hacker
    /// and life looked at; the network's knowing, its robots sent, its purge; the hackers told.
    pub(crate) fn hack_tick(&mut self) {
        if self.hacks.off {
            return;
        }
        let tick = self.tick;
        // (a hold not held this tick: gone, the spell put away or the player off their feet)
        self.hacks.holds.retain(|_, h| h.seen == tick);
        // ---- the hacked: still there, still theirs
        let held: Vec<(Unit, u32)> = self.hacks.held.iter().map(|(u, b)| (*u, *b)).collect();
        for (u, by) in held {
            if !self.unit_alive(u) {
                self.hack_end(u, End::Wrecked);
                continue;
            }
            if self.hacked(u).is_none_or(|h| h.by != by) {
                self.hacks.held.remove(&u);
                continue;
            }
            let hacker_here = self
                .player_index_of(by)
                .is_some_and(|k| !matches!(self.players[k].mode, Mode::Dead { .. }));
            if !hacker_here {
                self.hack_end(u, End::HackerGone);
                continue;
            }
            // the network's knowing
            let detect = self.settings.get(settings::K::HackDetect);
            let purge_secs = self.settings.get(settings::K::HackPurge);
            let at = self.unit_at(u).unwrap_or(Vec3::ZERO);
            let near: usize = self
                .troopers
                .list
                .iter()
                .filter(|t| {
                    t.life == Life::Up
                        && t.brain.as_deref().is_some_and(|b| b.hack.is_none())
                        && self.body_at(t.body.parts[h::PELVIS]).distance(at) <= RETAKE_NEAR
                })
                .count()
                // (the fire dog after it within its flame's reach counts as a robot beside it,
                // D-212's 2nd addition: it holds off `dog::TOO_NEAR` and more, it never stands
                // within `RETAKE_NEAR`)
                + self
                    .dogs
                    .list
                    .iter()
                    .filter(|d| {
                        d.up()
                            && d.brain.hack.is_none()
                            && d.brain.job == dog::Job::Hunt(dog::Prey::Unit(u))
                            && self.body_at(d.torso).distance(at) <= dog::FLAME_FROM
                    })
                    .count();
            let mut purged = false;
            let mut fresh = false;
            if let Some(h) = self.hacked_mut(u) {
                if h.found.is_none() && (tick - h.since) as f32 * DT >= detect {
                    h.found = Some(tick);
                    fresh = true;
                }
                if h.found.is_some() {
                    h.purge += DT / purge_secs.max(DT) + near as f32 * DT / RETAKE;
                    purged = h.purge >= 1.0;
                }
            }
            if fresh {
                self.hacks
                    .note(tick, format!("the robots know {} is hacked", u.key()));
            }
            if purged {
                self.hack_end(u, End::Purged);
                continue;
            }
            // the network's robots sent after it, and its police cars and bikes about their
            // business (the dog goes after it of itself, `dog_purge_prey`); nothing while it is out
            // of their reach (the helicopter in the air)
            if tick % THINK == 0
                && self.hacked(u).is_some_and(|h| h.found.is_some())
                && self.unit_reachable(u)
            {
                for n in 0..self.police.units.len() {
                    let un = &self.police.units[n];
                    if un.gone.is_some()
                        || un.hack.is_some()
                        || un.job != police::Job::Business
                        || u == Unit::Car(n as u32)
                    {
                        continue;
                    }
                    let Some(slot) = un.slot else {
                        continue;
                    };
                    if self.vehs.get(slot).is_none_or(|v| v.driver.is_some()) {
                        continue;
                    }
                    if self.body_at(self.vehs[slot].built.chassis).distance(at) <= CAR_NEAR {
                        self.unit_purge(n, u);
                        self.hacks.cars_sent += 1;
                        self.hacks
                            .note(tick, format!("c{n} goes after {}", u.key()));
                    }
                }
                for t in 0..self.troopers.list.len() {
                    let tr = &self.troopers.list[t];
                    if tr.life != Life::Up || tr.serial == trooper_serial(u) {
                        continue;
                    }
                    let d = self.body_at(tr.body.parts[h::PELVIS]).distance(at);
                    let Some(b) = self.troopers.list[t].brain.as_deref_mut() else {
                        continue;
                    };
                    if d <= NET_NEAR
                        && b.hack.is_none()
                        && matches!(b.task, Task::Duty | Task::Back | Task::Clear { .. })
                    {
                        b.task = Task::Purge { unit: u };
                        b.resting = false;
                        let s = self.troopers.list[t].serial;
                        self.hacks
                            .note(tick, format!("r{s} goes after {}", u.key()));
                    }
                }
            }
        }
        // ---- the hackers told
        if tick % HUD_EVERY == 0 {
            for k in 0..self.players.len() {
                let id = self.players[k].id;
                let has = self.hacks.holds.contains_key(&id)
                    || self.hacks.held.values().any(|&b| b == id)
                    || self
                        .hacks
                        .say
                        .get(&id)
                        .is_some_and(|s| (tick - s.1) as f32 * DT < 4.0);
                let was = self.hacks.told.get(&id).copied().unwrap_or(false);
                if has || was {
                    let m = self.hack_hud(k);
                    let _ = self.players[k].tx.send(Out::Text(m.to_string()));
                }
                if has {
                    self.hacks.told.insert(id, true);
                } else {
                    self.hacks.told.remove(&id);
                }
            }
        }
    }

    /// What player `k`'s page is told of their hack: the hold, their units, what their last order came
    /// to, and while they hold a unit the robots' shared picture.
    pub(crate) fn hack_hud(&self, k: usize) -> Value {
        let id = self.players[k].id;
        let tick = self.tick;
        let need = self.settings.get(settings::K::HackHold);
        let hold = self.hacks.holds.get(&id).map(|h| {
            let (objs, eye) = self.unit_objs(h.unit);
            json!({
                "p": (((tick - h.since) as f32 * DT) / need.max(DT)).min(1.0),
                "unit": h.unit.key(),
                "objs": objs,
                "eye": eye,
            })
        });
        let detect = self.settings.get(settings::K::HackDetect);
        let mine: Vec<Unit> = self
            .hacks
            .held
            .iter()
            .filter(|(_, b)| **b == id)
            .map(|(u, _)| *u)
            .collect();
        let units: Vec<Value> = mine
            .iter()
            .filter_map(|&u| {
                let h = self.hacked(u)?;
                let (objs, eye) = self.unit_objs(u);
                let at = self.unit_at(u)?;
                let orders: Vec<Value> = h
                    .orders
                    .iter()
                    .map(|o| match *o {
                        Order::Go(p) => json!(["go", p.x, p.z]),
                        Order::Guard(p) => json!(["guard", p.x, p.z]),
                        Order::Destruct(p) => json!(["destruct", p.x, p.z]),
                        Order::Follow => json!(["follow"]),
                        Order::Attack(tg) => {
                            let p = self.target_aim(tg).map_or(at, |a| a.0);
                            json!(["attack", p.x, p.z])
                        }
                    })
                    .collect();
                Some(json!({
                    "key": u.key(),
                    "kind": u.kind(),
                "eye_off": match u {
                    Unit::Car(n) => self.car_slot(n).map(|s| {
                        let e = crate::robot::robot_eye(&self.vehs[s]);
                        [e.x, e.y, e.z]
                    }),
                    // (the chin turret's)
                    Unit::Gunship(_) => Some([0.0, -0.4, 2.2]),
                    _ => None,
                },
                    "objs": objs,
                    "eye": eye,
                    "at": [at.x, at.y, at.z],
                    "found": h.found.is_some(),
                    "found_in": if h.found.is_some() { 0.0 } else { (detect - (tick - h.since) as f32 * DT).max(0.0) },
                    "purge": h.purge.min(1.0),
                    "orders": orders,
                }))
            })
            .collect();
        let mut m = json!({
            "t": "hack",
            "hold": hold,
            "units": units,
            "last": self.hacks.last.get(&id).map(|u| u.key()),
        });
        if let Some((s, at)) = self.hacks.say.get(&id)
            && (tick - at) as f32 * DT < 4.0
        {
            m["say"] = json!(s);
        }
        if !mine.is_empty() {
            m["net"] = self.network_picture(id);
        }
        m
    }

    /// The robots' shared picture of the town (D-177's second addition: they know where everyone
    /// is): their robots (x, z, heading, 0 at work, 1 after someone or a hacked unit, 2 yours, 3
    /// someone else's), their dogs (x, z, the same), their police vehicles (x, z), every player where
    /// they are (id, x, z, 0 known, 1 wanted, 2 for termination, 3 in a cell).
    fn network_picture(&self, id: u32) -> Value {
        let state = |u: Unit, busy: bool| -> u8 {
            match self.hacks.held.get(&u) {
                Some(&b) if b == id => 2,
                Some(_) => 3,
                None if busy => 1,
                None => 0,
            }
        };
        let r = |v: f32| (v * 10.0).round() / 10.0;
        let robots: Vec<Value> = self
            .troopers
            .list
            .iter()
            .filter(|t| t.brain.is_some())
            .map(|t| {
                let p = self.body_at(t.body.parts[h::PELVIS]);
                let yaw = pose(&self.world, t.body.parts[h::PELVIS])
                    .map_or(0.0, |(_, q)| lab::march::yaw_of(q));
                let busy = t.brain.as_deref().is_some_and(|b| {
                    !matches!(b.task, Task::Duty | Task::Back | Task::Clear { .. })
                });
                json!([r(p.x), r(p.z), r(yaw), state(Unit::Trooper(t.serial), busy)])
            })
            .collect();
        let dogs: Vec<Value> = self
            .dogs
            .list
            .iter()
            .enumerate()
            .filter(|(_, d)| !d.dead())
            .filter_map(|(i, d)| {
                let (p, _, _, _) = self.dog_state(i)?;
                let busy = matches!(d.brain.job, dog::Job::Hunt(_));
                Some(json!([r(p.x), r(p.z), state(Unit::Dog(d.serial), busy)]))
            })
            .collect();
        let cars: Vec<Value> = self
            .police
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.gone.is_none())
            .filter_map(|(n, u)| {
                let c = u.chassis?;
                let p = self.body_at(c);
                let busy = !matches!(u.job, police::Job::Business);
                Some(json!([r(p.x), r(p.z), state(Unit::Car(n as u32), busy)]))
            })
            .collect();
        let players: Vec<Value> = (0..self.players.len())
            .filter_map(|j| {
                let p = self.base_player_at(j)?;
                let pid = self.players[j].id;
                let f = if self.base.jailed.contains_key(&pid) {
                    3
                } else if self.base.doomed.contains(&pid) {
                    2
                } else if self.base.wanted.contains_key(&pid) {
                    1
                } else {
                    0
                };
                Some(json!([pid, r(p.x), r(p.z), f]))
            })
            .collect();
        let ship: Vec<Value> = self
            .gunship
            .ship
            .as_ref()
            .filter(|_| self.gunship.gone.is_none())
            .map(|sh| {
                let p = self.body_at(sh.chassis);
                let busy = matches!(sh.job, gunship::Job::Hunt { .. });
                vec![json!([r(p.x), r(p.z), state(Unit::Gunship(0), busy)])]
            })
            .unwrap_or_default();
        json!({"r": robots, "d": dogs, "c": cars, "g": ship, "p": players})
    }
}

/// What a click met.
#[derive(Clone, Copy, Debug)]
enum Click {
    On(Target, Vec3),
    At(Vec3),
}

fn trooper_serial(u: Unit) -> u32 {
    match u {
        Unit::Trooper(s) => s,
        _ => u32::MAX,
    }
}

fn unit_word(u: Unit) -> &'static str {
    match u {
        Unit::Trooper(_) => "a robot",
        Unit::Dog(_) => "the fire dog",
        Unit::Car(_) => "a police car",
        Unit::Gunship(_) => "the attack helicopter",
    }
}

fn order_word(o: Order) -> String {
    match o {
        Order::Go(_) => "go there".into(),
        Order::Guard(_) => "guard there".into(),
        Order::Attack(Target::Player(_)) => "attack that player".into(),
        Order::Attack(Target::Zombie(_)) => "attack that zombie".into(),
        Order::Attack(Target::Unit(u)) => format!("attack {}", unit_word(u)),
        Order::Follow => "follow me".into(),
        Order::Destruct(_) => "self-destruct there".into(),
    }
}

impl Game {
    /// For pictures (`PLAY_HACK_DEMO=1`, D-212): `PLAY_HACK_AT` s (4 unless given) after the first
    /// player joined, the robot of the network with fewest others near it (of those within 80 m of
    /// the player) named in the log with its head's object, the player set down 9 m from it, and two
    /// points beside it to send it through; once a hacked robot comes within 3 m of the second, or
    /// `PLAY_HACK_ZAT` s on (8), a zombie set down 7 m beyond it, away from the player, its pelvis's
    /// object named: for the film's page to hack, order and send at.
    pub(crate) fn hack_demo(&mut self) {
        if std::env::var_os("PLAY_HACK_DEMO").is_none() || self.hacks.demo_done {
            return;
        }
        let Some(p) = self.players.first() else {
            return;
        };
        let joined = *self.hacks.demo_join.get_or_insert(self.tick);
        let secs = (self.tick - joined) as f32 * DT;
        let env = |k: &str, d: f32| -> f32 {
            std::env::var(k)
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(d)
        };
        // ---- the zombie, once the robot is through its points
        if let Some((last, away, since)) = self.hacks.demo_ways {
            let near = self.hacks.held.keys().any(|&u| {
                self.unit_at(u)
                    .is_some_and(|q| q.with_y(0.0).distance(last.with_y(0.0)) < 3.0)
            });
            if near || secs - since >= env("PLAY_HACK_ZAT", 8.0) {
                self.hacks.demo_done = true;
                let z = last + away * 7.0;
                let feet = Vec3::new(z.x, self.floor_at(z.x, z.z, 3.0), z.z);
                let yaw = (last.x - z.x).atan2(last.z - z.z);
                if self.spawn_zombie_of(0, feet, yaw).is_ok() {
                    let pelvis = self.zombies.last().map(|z| z.body.parts[h::PELVIS]);
                    let obj = self
                        .objs
                        .iter()
                        .position(|o| o.body.is_some() && o.body == pelvis);
                    println!(
                        "play: hack demo: zombie object {} at ({:.1}, {:.1})",
                        obj.map_or(-1, |o| o as i64),
                        z.x,
                        z.z
                    );
                }
            }
            return;
        }
        if secs < env("PLAY_HACK_AT", 4.0) {
            return;
        }
        let Some(me) = p
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
        else {
            return;
        };
        let up: Vec<(u32, Vec3, usize)> = self
            .troopers
            .list
            .iter()
            .filter(|t| t.brain.is_some() && t.life == Life::Up)
            .map(|t| {
                (
                    t.serial,
                    self.body_at(t.body.parts[h::PELVIS]),
                    t.objs[h::HEAD],
                )
            })
            .collect();
        let best = up
            .iter()
            .filter(|r| r.1.distance(me) < 80.0)
            .min_by_key(|r| {
                let others = up
                    .iter()
                    .filter(|o| o.0 != r.0 && o.1.distance(r.1) < NET_NEAR)
                    .count();
                (others, (r.1.distance(me) * 10.0) as i64)
            })
            .copied();
        let Some((serial, r, head)) = best else {
            return;
        };
        let clear = |g: &Game, q: Vec3| -> bool {
            let y = g.floor_at(q.x, q.z, 3.0);
            (0..4).all(|k| !g.in_solid(Vec3::new(q.x, y + 0.3 + 0.5 * k as f32, q.z)))
                && g.clear_line(Vec3::new(r.x, y + 1.2, r.z), Vec3::new(q.x, y + 1.2, q.z))
        };
        // (where the player stands: 9 m off it, the first way round from where they are that is
        // clear and in its sight)
        let from = (me - r).with_y(0.0).normalize_or(Vec3::Z);
        let mut stand = None;
        for k in 0..16 {
            let a = (k as f32) * std::f32::consts::TAU / 16.0;
            let f = Quat::from_rotation_y(a) * from;
            let q = r + f * 9.0;
            if clear(self, q) {
                stand = Some((q, f));
                break;
            }
        }
        let Some((q, f)) = stand else {
            println!("play: hack demo: nowhere clear by robot r{serial}");
            self.hacks.demo_done = true;
            return;
        };
        let mut chosen = None;
        for side in [1.0f32, -1.0] {
            let l = Vec3::new(f.z, 0.0, -f.x) * side;
            let ways = [r + l * 4.0, r + l * 4.0 - f * 4.0];
            let zombie = ways[1] - f * 7.0;
            if ways
                .iter()
                .chain(std::iter::once(&zombie))
                .all(|&w| clear(self, w))
            {
                chosen = Some(ways);
                break;
            }
        }
        let Some(ways) = chosen else {
            println!("play: hack demo: no clear points by robot r{serial}");
            self.hacks.demo_done = true;
            return;
        };
        if let Some(cid) = self.players[0].character {
            let y = self.floor_at(q.x, q.z, 3.0);
            if let Ok(mut c) = self.world.character_mut(cid) {
                let _ = c.set_position(RVec3::new(q.x, y + 0.05, q.z));
            }
            self.players[0].vel = Vec3::ZERO;
        }
        println!(
            "play: hack demo: robot r{serial} head object {head} at ({:.1}, {:.1}, {:.1}), the player at ({:.1}, {:.1})",
            r.x, r.y, r.z, q.x, q.z
        );
        println!(
            "play: hack demo: ways {}",
            ways.iter()
                .map(|w| format!("{:.1},{:.1}", w.x, w.z))
                .collect::<Vec<_>>()
                .join(";")
        );
        // (`PLAY_HACK_DOG`, D-212's 2nd addition: a fire dog of the network's set down standing
        // 12 m beyond the robot from the player, or where the zombie would come, to join its purge)
        if std::env::var_os("PLAY_HACK_DOG").is_some() {
            let spots = [r - f * 12.0, ways[1] - f * 7.0];
            if let Some(&at) = spots.iter().find(|&&s| clear(self, s)) {
                let feet = Vec3::new(at.x, self.floor_at(at.x, at.z, 3.0), at.z);
                let yaw = (r.x - at.x).atan2(r.z - at.z);
                match self.spawn_dog(feet, yaw) {
                    Ok(d) => println!(
                        "play: hack demo: dog d{} at ({:.1}, {:.1})",
                        self.dogs.list[d].serial, at.x, at.z
                    ),
                    Err(e) => println!("play: hack demo: no dog: {e}"),
                }
            }
        }
        self.hacks.demo_ways = Some((ways[1], -f, secs));
    }
}
