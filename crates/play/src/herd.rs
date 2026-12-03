//! The herd spell (D-211). The owner, 2026-12-02: zombie control and robot
//! control must feel different, zombies about numbers and chaos, robots (a later spell) precise and
//! few; no direct steering of bodies, "click a unit, then click a location, and the unit goes to
//! that location", "I love the idea of sending a herd of zombies, that is fun"; real time only,
//! because multiplayer must work; a regular wand spell first, dark magic's unlocking later.
//!
//! - **The cast** (`cast_herd`, the spell wand's fifth spell, `HERD`): the zombies within `CIRCLE`
//!   m of where the look lands become the caster's (`Held`), at most `HERD_MOST` a caster; a smart
//!   one (D-89) is taken only `SMART_TAKES` of the time. One another caster holds is taken over as
//!   a free one is: it obeys whoever cast on it last (the owner, 2026-12-02: "yes because they have
//!   no masters, will take commands from anyone"). Every page is told who holds which
//!   (`{"t": "herds"}`) and draws them glowing in their caster's colour.
//! - **The mouse** (`herd_left`, D-211's first addition: no command mode): a left click with the herd
//!   picked casts on zombies not yours, else an order; a double click is "follow me", on one of yours
//!   it lets that one go (`herd_let_go`, the second addition); the page's right button selects. Held
//!   zombies are berserk until they fall: one that falls gets up walking for the rest of that order
//!   (`Herds::pace`, the second addition, the owner's "berserk zombies who fall down get up no longer
//!   berserk"). A smart one that shakes the cast off shakes its head (`herd_shakes`).
//! - **Orders** (`herd_order`, a page's `{"herd": ...}`): go to a point, attack a
//!   player, a vehicle, a zombie or a robot, or follow the caster. They are goals in each zombie's
//!   own brain (`herd_eyes` before the zombies decide; taken, each stands its ground, an order to
//!   where it stood): it walks or crawls there on its own body, a
//!   smart one along its route (`smart_tick` plans to the goal), and stands where it got to. At a
//!   player, or a car someone sits in, it goes after them as one it sees (`Eyes::on`), so its bite
//!   and its window work as ever (D-185, D-101). At a zombie it mauls: its head on the other's body
//!   for the world's `bite_after` tears off what it bit (`herd_maul`). At a robot or an empty car it
//!   piles on with its weight, nothing more.
//! - **Its own wits**: a held zombie never goes after its caster (`look`'s spot dropped, its bite
//!   and hold skip them); under an order, someone it sees within `DISTRACT_SEE` m or a sound within
//!   `DISTRACT_HEAR` m draws it off its order for `DISTRACT_FOR` s at a chance its own (`wild`),
//!   tried every `ROLL_EVERY` s; with no order it does as it would.
//! - **No fade** (the owner, 2026-12-02: "big herds, no fade"): a herd is held however long and
//!   however far, up to `HERD_MOST`; it is let go (`herd_eyes`) only when its caster dies, loses the
//!   wand or leaves. A zombie let go makes a sound (`herd_release`) and is its own again.
//!
//! The world's numbers drawn here come from hashes of a zombie's serial and the tick, never the
//! game's random numbers: a world where nobody casts it is as it was.

use super::*;
use crate::seats::Car;
use std::collections::BTreeMap;

/// The herd's number in the spell list (`spells::SPELLS`, 1 the first).
pub(crate) const HERD: u8 = 5;
/// The cast takes the zombies whose middles are within this of where it lands (m, across the
/// ground) and `CIRCLE_UP` up or down.
pub(crate) const CIRCLE: f32 = 5.0;
pub(crate) const CIRCLE_UP: f32 = 3.0;
/// The most zombies one caster holds (the owner, 2026-12-02: "big herds, no fade"; the cost of 20,
/// 40 and 60 measured by play's `herd_step_cost`, D-211).
pub(crate) const HERD_MOST: usize = 60;
/// A smart zombie is taken this share of the casts that reach it (a hash of its serial and the
/// tick: the same cast, the same answer).
pub(crate) const SMART_TAKES: f32 = 0.35;
/// How far an order's click reaches (m).
pub(crate) const ORDER_REACH: f32 = 150.0;
/// Sent to a point, each takes its own place about it, `SPREAD * sqrt(i)` m out on a sunflower's
/// spiral (the i-th nearest), and stands within `THERE` m of it.
pub(crate) const SPREAD: f32 = 0.9;
pub(crate) const THERE: f32 = 1.2;
/// Following, its place is about the caster `FOLLOW_OFF` m out and more on the same spiral; it
/// runs to it from farther than `CHARGE` m, and at what it attacks from nearer.
pub(crate) const FOLLOW_OFF: f32 = 2.5;
pub(crate) const CHARGE: f32 = 8.0;
/// Sent at a car someone sits in, each goes first to its own side of it, `SURROUND_OUT` m out from
/// its outline at an angle by its place in the herd, and once within `SURROUND_NEAR` m of the
/// outline goes at whoever sits there as one it sees (its window, its bite, D-101, D-185).
pub(crate) const SURROUND_OUT: f32 = 0.9;
pub(crate) const SURROUND_NEAR: f32 = 1.3;
/// The way from `l` to `t` round a car's outline (its frame, half `hx` by `hz`): `t` if the
/// straight way misses the outline grown by half a metre, else the corner of it grown by
/// `SURROUND_OUT` that makes the way round shortest (a dumb zombie walks straight, into the car).
pub(crate) fn round_the_car(l: Vec3, t: Vec3, hx: f32, hz: f32) -> Vec3 {
    let (gx, gz) = (hx + 0.5, hz + 0.5);
    let blocked = (1..10).any(|i| {
        let p = l.lerp(t, i as f32 / 10.0);
        p.x.abs() < gx && p.z.abs() < gz
    });
    if !blocked {
        return t;
    }
    let (cx, cz) = (hx + SURROUND_OUT, hz + SURROUND_OUT);
    [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .into_iter()
        .map(|(sx, sz)| Vec3::new(sx * cx, 0.0, sz * cz))
        .filter(|c| (*c - l).length() > 0.6)
        .min_by(|a, b| {
            ((*a - l).length() + (*a - t).length())
                .total_cmp(&((*b - l).length() + (*b - t).length()))
        })
        .unwrap_or(t)
}

/// Under an order, someone it sees within `DISTRACT_SEE` m, or a sound heard within `DISTRACT_HEAR`
/// m, may draw it off for `DISTRACT_FOR` s: tried every `ROLL_EVERY` s at its own chance, drawn
/// between `WILD`'s two when it is taken.
pub(crate) const DISTRACT_SEE: f32 = 6.0;
pub(crate) const DISTRACT_HEAR: f32 = 15.0;
pub(crate) const DISTRACT_FOR: f32 = 6.0;
pub(crate) const ROLL_EVERY: f32 = 2.0;
pub(crate) const WILD: (f32, f32) = (0.1, 0.45);
/// A sound heard within this of a zombie (its middle, across the ground) is a zombie's own noise (a
/// groan, a snarl, a fall), never a distraction (m).
pub(crate) const VOICE_NEAR: f32 = 2.5;

/// Its head within this of the other's body is on it (m, the bite's `CONTACT` and a little for the
/// two moving).
pub(crate) const MAUL_GAP: f32 = 0.08;
/// Every page is told the herds at least this often (ticks) while any is held, and at once when
/// one changes.
const TELL_EVERY: u64 = 30;
/// A smart zombie that shakes the cast off shakes its head (D-211's first addition, the owner:
/// "there should be some feedback from smart zombies who resist, like they shake their head or
/// something"): its neck's motor turned side to side about its chest's up, `SHAKE_TURN` rad at
/// most, `SHAKE_HZ` times a second, for `SHAKE_FOR` s, eased in and out (a path, never a step).
pub(crate) const SHAKE_FOR: f32 = 1.0;
pub(crate) const SHAKE_HZ: f32 = 2.5;
pub(crate) const SHAKE_TURN: f32 = 0.5;

/// The witch's herd (D-213): her name and id as its caster, never a player's (an id the game never
/// gives): held while she is here and alive (`Game::witch_holds`), let go when she is gone.
pub(crate) const WITCH: &str = "\u{1}the witch";
pub(crate) const WITCH_ID: u32 = u32::MAX;

/// A zombie of the witch's going to a place (her corners, or standing where she left it): it walks,
/// not berserk (D-213: running to its corner it overshot, milled about and stood at its corner in 2
/// of 4 a minute on); sent at someone, it is berserk as any held one (D-211's first addition).
pub(crate) fn witch_walks(h: &Held) -> bool {
    h.id == WITCH_ID && matches!(h.order, Order::Go(_))
}

/// What an attack is at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Aim {
    /// A player by id.
    Player(u32),
    Vehicle(usize),
    /// A zombie by serial.
    Zombie(u64),
    /// A black robot by its place in the troopers' list.
    Robot(usize),
}

/// A held zombie's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    /// None: its own wits, its caster spared.
    Free,
    Go(Vec3),
    Attack(Aim),
    Follow,
}

/// A zombie held by a caster.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    /// Its caster's name (a caster is a player by name, D-177) and their id now.
    pub(crate) by: String,
    pub(crate) id: u32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) since: u64,
    pub(crate) smart: bool,
    pub(crate) order: Order,
    /// Its place in the order's spread (the i-th nearest when it was given), and, sent to a point,
    /// where it stood in the herd then (from the herd's middle, across the ground): its place there,
    /// so each walks its own lane and the herd keeps its shape.
    pub(crate) slot: u32,
    pub(crate) off: Vec3,
    /// Its chance to be drawn off its order at each try.
    pub(crate) wild: f32,
    /// When it last tried, and until when it is drawn off.
    pub(crate) rolled: u64,
    pub(crate) distracted: u64,
    /// Mauling a zombie: when its head first touched it and when last.
    pub(crate) maul: Option<(u64, u64)>,
}

/// A held zombie's pace under its order (D-211's second addition): the order it is for, its falls
/// (`Brain::falls`) when it was given, and whether it has fallen since; fallen, it walks till the
/// next order.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pace {
    pub(crate) order: Order,
    pub(crate) falls: u32,
    pub(crate) fell: bool,
}

/// Where a held zombie heads this tick, how, and how near is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Goal {
    pub(crate) to: Vec3,
    pub(crate) run: bool,
    pub(crate) there: f32,
    /// Also there within `round` m of `centre` (its place's ring about where the herd was sent: one
    /// held off its own place by another standing on it stops among them rather than pushing on).
    pub(crate) centre: Vec3,
    pub(crate) round: f32,
}

impl Goal {
    /// Whether one at `at` is there.
    pub(crate) fn reached(&self, at: Vec3) -> bool {
        (self.to - at).with_y(0.0).length() < self.there
            || (self.centre - at).with_y(0.0).length() < self.round
    }
}

/// The world's herds.
#[derive(Default)]
pub(crate) struct Herds {
    /// Every held zombie by serial.
    pub(crate) held: BTreeMap<u64, Held>,
    /// This tick, by place in `zombies`: its goal, and its caster's place in `players`.
    pub(crate) goals: Vec<Option<Goal>>,
    pub(crate) owners: Vec<Option<usize>>,
    told: u64,
    changed: bool,
    /// The picture's scene made (`herd_demo`).
    demo: bool,
    /// Smart zombies shaking a cast off, by serial: the tick it began.
    pub(crate) shakes: BTreeMap<u64, u64>,
    /// Each held zombie's pace under its order, by serial (D-211's second addition): kept here, not
    /// in `Held`, so an order given anywhere (a page's, the witch's) starts it again when it changes.
    pub(crate) pace: BTreeMap<u64, Pace>,
    /// For the tests: the head shake left out (its sound and its cue to the caster kept), to
    /// measure falls with and without it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) shake_off: bool,
    /// For the tests: held zombies at their own pace, as before D-211's first addition, to measure
    /// berserk against it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) calm: bool,
    /// For the tests: each let go (tick, serial, why) and each limb torn (tick, by, from, part).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) gone: Vec<(u64, u64, &'static str)>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) torn: Vec<(u64, u64, u64, usize)>,
}

impl Herds {
    /// Whether zombie `serial` is held.
    pub(crate) fn holds(&self, serial: u64) -> bool {
        self.held.contains_key(&serial)
    }

    /// The goal of the zombie at `zi` this tick.
    pub(crate) fn goal(&self, zi: usize) -> Option<Goal> {
        self.goals.get(zi).copied().flatten()
    }

    /// Whether held zombies are berserk (D-211's first addition: always, but in a measure of the pace
    /// before; the witch's walking to her corners or standing in them not, `witch_walks`).
    pub(crate) fn berserk(&self) -> bool {
        !self.calm
    }

    /// Whether zombie `serial` fell since its order and so walks for the rest of it (D-211's second
    /// addition, the owner: "berserk zombies who fall down get up no longer berserk").
    pub(crate) fn fell(&self, serial: u64) -> bool {
        self.pace.get(&serial).is_some_and(|p| p.fell)
    }

    /// Whether zombie `serial` (at `zi` in the zombies' list) is held and so berserk (D-211's first
    /// addition): not while it goes at whoever sits in a car it was sent at, at the car (it walks in
    /// to the window as before: running there, the windows broke soon and the driver went unbitten
    /// in 150 s); not once it has fallen under its order (the second addition).
    pub(crate) fn berserk_held(&self, zi: usize, serial: u64) -> bool {
        self.berserk()
            && !self.fell(serial)
            && self.held.get(&serial).is_some_and(|h| {
                !(matches!(h.order, Order::Attack(Aim::Vehicle(_))) && self.goal(zi).is_none())
                    && !witch_walks(h)
            })
    }

    /// How many caster `by` holds.
    pub(crate) fn size_of(&self, by: &str) -> usize {
        self.held.values().filter(|h| h.by == by).count()
    }

    /// Every page to be told the herds again (the witch's casts and orders, D-213).
    pub(crate) fn mark_changed(&mut self) {
        self.changed = true;
    }
}

#[cfg(test)]
thread_local! {
    /// The herd's work on this thread's CPU since last asked (ns) and the ticks it was asked in.
    static COST: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

/// The herd's work a tick on the CPU since last asked (µs, the mean) and the ticks; starts again.
#[cfg(test)]
pub(crate) fn cost_taken() -> (f64, u64) {
    COST.with(|c| {
        let (ns, n) = c.replace((0, 0));
        (ns as f64 / 1000.0 / n.max(1) as f64, n)
    })
}

#[cfg(test)]
fn cost_add(ns: u64, tick: bool) {
    COST.with(|c| {
        let (a, n) = c.get();
        c.set((a + ns, n + u64::from(tick)));
    });
}

/// A number in [0, 1) from `a` and `b` (splitmix64).
pub(crate) fn roll(a: u64, b: u64) -> f32 {
    let mut x = a
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(b.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(0x94D0_49BB_1331_11EB);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// The `i`-th place out on a sunflower's spiral of `step` m (the first at the middle).
pub(crate) fn spiral(i: u32, step: f32) -> Vec3 {
    if i == 0 {
        return Vec3::ZERO;
    }
    let a = i as f32 * 2.399_963;
    let r = step * (i as f32).sqrt();
    Vec3::new(a.cos() * r, 0.0, a.sin() * r)
}

impl Game {
    /// The herd spell (D-211), cast by player `k` along `look`: the zombies within `CIRCLE` of where
    /// it lands become theirs.
    pub(crate) fn cast_herd(
        &mut self,
        k: usize,
        eye: Vec3,
        look: Vec3,
    ) -> Result<(), &'static str> {
        let Some((_, point, _, _)) = self.spell_ray(k, eye, look) else {
            return Err("nothing there within reach");
        };
        let tick = self.tick;
        let by = self.players[k].name.clone();
        let id = self.players[k].id;
        let mut mine = self.herd.size_of(&by);
        let mut near: Vec<(f32, usize)> = self
            .zombies
            .iter()
            .enumerate()
            .filter(|(_, z)| z.brain.is_some() && !z.gibbed)
            .filter_map(|(i, z)| {
                let (at, _) = pose(&self.world, z.body.parts[h::PELVIS])?;
                let d = (at - point).with_y(0.0).length();
                (d <= CIRCLE && (at.y - point.y).abs() <= CIRCLE_UP).then_some((d, i))
            })
            .collect();
        near.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(self.zombies[a.1].serial.cmp(&self.zombies[b.1].serial))
        });
        let (mut taken, mut again, mut shook, mut full) = (0, 0, 0, false);
        for (_, zi) in near {
            let serial = self.zombies[zi].serial;
            // (one of your own already: yours still)
            if self.herd.held.get(&serial).is_some_and(|h| h.by == by) {
                again += 1;
                continue;
            }
            // (another's is taken over as a free one is: it obeys whoever cast on it last; the
            // owner, 2026-12-02: "yes because they have no masters, will take commands from anyone")
            if mine >= HERD_MOST {
                full = true;
                continue;
            }
            let smart = self.zombies[zi].wits.is_smart();
            if smart && roll(serial, tick) >= SMART_TAKES {
                shook += 1;
                // (it shakes its head, D-211's first addition)
                self.herd_shake(zi, id);
                continue;
            }
            // (taken, it stands its ground until it is sent: free, it went after whoever it saw)
            let stand = pose(&self.world, self.zombies[zi].body.parts[h::PELVIS])
                .map_or(point, |p| p.0)
                .with_y(point.y);
            self.herd.held.insert(
                serial,
                Held {
                    by: by.clone(),
                    id,
                    since: tick,
                    smart,
                    order: Order::Go(stand),
                    slot: mine as u32,
                    off: Vec3::ZERO,
                    wild: WILD.0 + (WILD.1 - WILD.0) * roll(serial, 0x5eed),
                    rolled: 0,
                    distracted: 0,
                    maul: None,
                },
            );
            // (its pace starts again with its new caster's order, D-211's second addition)
            self.herd.pace.remove(&serial);
            mine += 1;
            taken += 1;
            // (one asleep wakes to it, D-168)
            if self.zombies[zi].nap.asleep {
                for &p in &self.zombies[zi].body.parts {
                    if let Ok(mut b) = self.world.body_mut(p) {
                        b.activate();
                    }
                }
                self.zombies[zi].nap.asleep = false;
            }
        }
        let from = self.wand_tip(k).unwrap_or(eye + look * 0.6);
        self.event(
            "herd_cast",
            point,
            json!({"by": id, "r": CIRCLE, "n": taken, "shook": shook, "from": [from.x, from.y, from.z]}),
        );
        if taken + again > 0 {
            self.herd.changed = true;
            return Ok(());
        }
        Err(if shook > 0 {
            "it shook the spell off"
        } else if full {
            "your herd is full: 60 at most"
        } else {
            "no zombie there"
        })
    }

    /// Player `id`'s order (`{"herd": ...}`): `units` (their own held zombies by serial; none: all
    /// of them) to follow them, or to what a click along `dir` from their eye meets within
    /// `ORDER_REACH`.
    pub(crate) fn herd_order(
        &mut self,
        id: u32,
        units: &[u64],
        dir: Option<[f32; 3]>,
        follow: bool,
    ) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        if !self.players[k].has_wand {
            self.tell_spells(k, Some("no wand"));
            return;
        }
        if self.herd_mine(k, units).is_empty() {
            self.tell_spells(k, Some("none of yours"));
            return;
        }
        let order = if follow {
            Order::Follow
        } else {
            let Some((eye, d)) = self.herd_way(k, dir) else {
                return;
            };
            match self.herd_click(k, eye, d) {
                Some(o) => o,
                None => {
                    self.tell_spells(k, Some("nothing there within reach"));
                    return;
                }
            }
        };
        self.herd_command(k, units, order);
    }

    /// Player `id`'s left click with the herd picked (`{"herd": {"click": true, ...}}`, D-211's first
    /// addition: no command mode, the mouse alone, the crosshair's way `dir`): on zombies not
    /// theirs within the cast's reach (any within `CIRCLE` of where the look lands), the cast; else
    /// `units` (none: the whole herd) sent to the point or at what it is on, as `herd_order`. "Follow
    /// me" is the page's double click (`{"herd": {"follow": true}}`, the second addition: the owner's
    /// "double left click to follow"; before, a click at your own feet).
    pub(crate) fn herd_left(&mut self, id: u32, units: &[u64], dir: Option<[f32; 3]>) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        // (the wand in hand with the herd picked, as the cast's own click needs)
        let input = self.players[k].input;
        if self.players[k].wand != Some(Tool::Spell) || input.spell != HERD {
            return;
        }
        let Some((eye, d)) = self.herd_way(k, dir) else {
            return;
        };
        if self.herd_free_near(k, eye, d) {
            let tick = self.tick;
            let c = self.caster_of(k);
            if self.spells.casters[c]
                .cast_at
                .is_some_and(|t| tick < t + spells::CAST_GAP)
            {
                return;
            }
            self.spells.casters[c].cast_at = Some(tick);
            let done = self.cast_herd(k, eye, d);
            if let Err(why) = done {
                let at = self.wand_tip(k).unwrap_or(eye + d * 0.6);
                self.event("spell_fizzle", at, json!({"by": id, "why": why}));
            }
            self.tell_spells(k, done.err());
            return;
        }
        if self.herd_mine(k, units).is_empty() {
            let why = "no zombie there: aim at zombies to take them";
            let at = self.wand_tip(k).unwrap_or(eye + d * 0.6);
            self.event("spell_fizzle", at, json!({"by": id, "why": why}));
            self.tell_spells(k, Some(why));
            return;
        }
        let order = match self.herd_click(k, eye, d) {
            Some(o) => o,
            None => {
                self.tell_spells(k, Some("nothing there within reach"));
                return;
            }
        };
        self.herd_command(k, units, order);
    }

    /// Player `k`'s eye and the way `dir` from it (unit), if both are sound.
    fn herd_way(&self, k: usize, dir: Option<[f32; 3]>) -> Option<(Vec3, Vec3)> {
        let d = dir
            .map(Vec3::from)
            .filter(|d| d.is_finite() && d.length() > 0.1)
            .map(Vec3::normalize)?;
        Some((self.hand_eye(k)?, d))
    }

    /// Whether a cast by player `k` along `look` would reach a zombie not theirs: within the spell's
    /// reach, the look lands within `CIRCLE` of one (`cast_herd`'s own test).
    fn herd_free_near(&self, k: usize, eye: Vec3, look: Vec3) -> bool {
        let Some((_, point, _, _)) = self.spell_ray(k, eye, look) else {
            return false;
        };
        let by = &self.players[k].name;
        self.zombies
            .iter()
            .filter(|z| z.brain.is_some() && !z.gibbed)
            .filter(|z| !self.herd.held.get(&z.serial).is_some_and(|h| &h.by == by))
            .any(|z| {
                pose(&self.world, z.body.parts[h::PELVIS]).is_some_and(|(at, _)| {
                    (at - point).with_y(0.0).length() <= CIRCLE
                        && (at.y - point.y).abs() <= CIRCLE_UP
                })
            })
    }

    /// Player `id`'s double click on one of their own (`{"herd": {"release": true, "units": [...]}}`,
    /// D-211's second addition, the owner's "double click to release robot", the herd's zombies as
    /// the robots): each of `units` theirs let go, its own again (`herd_release`'s sound). None
    /// named, none let go.
    pub(crate) fn herd_let_go(&mut self, id: u32, units: &[u64]) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        if units.is_empty() {
            return;
        }
        let mine = self.herd_mine(k, units);
        if mine.is_empty() {
            self.tell_spells(k, Some("none of yours"));
            return;
        }
        for s in &mine {
            self.herd_release(*s, "let go by its caster");
        }
        println!("play: herd: player {id} let {} go", mine.len());
        self.tell_spells(k, Some("let go"));
    }

    /// Player `k`'s own held zombies among `units` (none: all of them).
    fn herd_mine(&self, k: usize, units: &[u64]) -> Vec<u64> {
        let by = &self.players[k].name;
        self.herd
            .held
            .iter()
            .filter(|(s, h)| &h.by == by && (units.is_empty() || units.contains(s)))
            .map(|(s, _)| *s)
            .collect()
    }

    /// `order` given to player `k`'s own `units` (none: all of theirs).
    fn herd_command(&mut self, k: usize, units: &[u64], order: Order) {
        let id = self.players[k].id;
        let mut mine = self.herd_mine(k, units);
        if mine.is_empty() {
            return;
        }
        // (each its place: the nearest to where they go first)
        let to = match order {
            Order::Go(p) => Some(p),
            _ => None,
        };
        let at_of = |g: &Game, s: u64| {
            g.zombies
                .iter()
                .find(|z| z.serial == s)
                .and_then(|z| pose(&g.world, z.body.parts[h::PELVIS]))
                .map_or(Vec3::ZERO, |p| p.0)
        };
        if let Some(p) = to {
            mine.sort_by(|a, b| {
                let (da, db) = (at_of(self, *a).distance(p), at_of(self, *b).distance(p));
                da.total_cmp(&db).then(a.cmp(b))
            });
        }
        // (where each stands in the herd: from its middle, no farther out than the spread's edge)
        let places: Vec<Vec3> = mine.iter().map(|s| at_of(self, *s).with_y(0.0)).collect();
        let middle = places.iter().copied().sum::<Vec3>() / places.len().max(1) as f32;
        let edge = SPREAD * (places.len() as f32).sqrt() + THERE;
        for (i, s) in mine.iter().enumerate() {
            let off = (places[i] - middle).clamp_length_max(edge);
            if let Some(h) = self.herd.held.get_mut(s) {
                h.order = order;
                h.slot = i as u32;
                h.off = off;
                h.distracted = 0;
                h.maul = None;
            }
            // (a new order, berserk again: D-211's second addition)
            self.herd.pace.remove(s);
        }
        let at = match order {
            Order::Go(p) => p,
            _ => self.target_at(k).unwrap_or(Vec3::ZERO),
        };
        let what = match order {
            Order::Go(_) => "go",
            Order::Follow => "follow",
            Order::Attack(_) => "attack",
            Order::Free => "free",
        };
        println!(
            "play: herd: player {id} sent {} zombies: {what}",
            mine.len()
        );
        self.event_unheard(
            "herd_order",
            at,
            json!({"by": id, "n": mine.len(), "what": what}),
        );
        self.herd.changed = true;
    }

    /// What a click from player `k`'s eye along `d` sends their herd at: a player, a vehicle, a
    /// zombie not theirs or a robot to attack, else the point it meets (one of their own zombies:
    /// where it stands).
    pub(crate) fn herd_click(&self, k: usize, eye: Vec3, d: Vec3) -> Option<Order> {
        let own = self.own_bodies(k);
        let filter = seats::tool_filter(&own);
        let ray = oxijolt::RayCast::new(v3(eye), (d * ORDER_REACH).into());
        let hit = self.world.cast_ray(&ray, &filter).ok().flatten();
        let far = hit
            .as_ref()
            .map_or(ORDER_REACH, |h| h.fraction * ORDER_REACH);
        if let Some((j, _)) = self.player_on_look(k, eye, d, far) {
            return Some(Order::Attack(Aim::Player(self.players[j].id)));
        }
        let hit = hit?;
        let point = eye + d * far;
        let body = hit.body;
        // (a car is its chassis, its panels and seat, and its things: doors, sheets, the cage)
        let obj = self
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(body));
        if let Some((slot, _)) = obj.and_then(|o| self.objs[o].sheet) {
            return Some(Order::Attack(Aim::Vehicle(slot)));
        }
        if let Some(s) = self.vehs.iter().position(|v| {
            v.built.chassis == body
                || v.built.panels.iter().any(|p| p.body == body)
                || v.seat.as_ref().is_some_and(|s| s.body == body)
                || obj.is_some_and(|o| v.objs.contains(&o))
        }) {
            return Some(Order::Attack(Aim::Vehicle(s)));
        }
        if let Some(z) = self.zombies.iter().find(|z| z.body.parts.contains(&body)) {
            let name = &self.players[k].name;
            if self.herd.held.get(&z.serial).is_some_and(|h| &h.by == name) {
                return Some(Order::Go(point));
            }
            return Some(Order::Attack(Aim::Zombie(z.serial)));
        }
        if let Some(t) = self
            .troopers
            .list
            .iter()
            .position(|t| t.body.parts.contains(&body))
        {
            return Some(Order::Attack(Aim::Robot(t)));
        }
        Some(Order::Go(point))
    }

    /// The caster (player index) holding the zombie at `zi` now, by its serial (the zombies' list
    /// may move between `herd_eyes` and the bites).
    pub(crate) fn herd_owner(&self, zi: usize) -> Option<usize> {
        let h = self.herd.held.get(&self.zombies.get(zi)?.serial)?;
        self.players.iter().position(|p| p.id == h.id)
    }

    /// Whether the zombie whose pelvis is `pelvis` is held by player `pid` (it spares them).
    pub(crate) fn herd_spares(&self, pelvis: BodyId, pid: u32) -> bool {
        self.zombies
            .iter()
            .find(|z| z.body.parts[h::PELVIS] == pelvis)
            .and_then(|z| self.herd.held.get(&z.serial))
            .is_some_and(|h| h.id == pid)
    }

    /// Zombie `serial` let go: its sound, and every page told.
    fn herd_release(&mut self, serial: u64, why: &'static str) {
        if self.herd.held.remove(&serial).is_none() {
            return;
        }
        self.herd.changed = true;
        #[cfg(test)]
        self.herd.gone.push((self.tick, serial, why));
        println!("play: herd: zombie {serial} let go ({why})");
        let at = self
            .zombies
            .iter()
            .find(|z| z.serial == serial)
            .and_then(|z| pose(&self.world, z.body.parts[h::HEAD]));
        if let Some((at, _)) = at {
            self.event("herd_release", at, json!({"z": serial}));
        }
    }

    /// Each tick before the zombies decide, after they look (`ks`: the players outside the refuge,
    /// `targets`' order): the held whose caster is gone are let go; each one's caster is spared from what it
    /// sees; an attack at a player or a car someone sits in is someone it sees; every other order a
    /// goal, unless it is drawn off.
    pub(crate) fn herd_eyes(&mut self, ks: &[usize]) {
        #[cfg(test)]
        let cpu0 = smart::cpu_ns();
        self.herd_eyes_now(ks);
        #[cfg(test)]
        cost_add(smart::cpu_ns().saturating_sub(cpu0), true);
    }

    fn herd_eyes_now(&mut self, ks: &[usize]) {
        if self.herd.held.is_empty() {
            if !self.herd.goals.is_empty() {
                self.herd.goals.clear();
                self.herd.owners.clear();
            }
            self.herd_tell();
            return;
        }
        let tick = self.tick;
        let n = self.zombies.len();
        self.herd.goals = vec![None; n];
        self.herd.owners = vec![None; n];
        // the living, by serial
        let index: BTreeMap<u64, usize> = self
            .zombies
            .iter()
            .enumerate()
            .filter(|(_, z)| z.brain.is_some() && !z.gibbed)
            .map(|(i, z)| (z.serial, i))
            .collect();
        let before = self.herd.held.len();
        self.herd.held.retain(|s, _| index.contains_key(s));
        if self.herd.held.len() != before {
            self.herd.changed = true;
        }
        let held = &self.herd.held;
        self.herd.pace.retain(|s, _| held.contains_key(s));
        // each caster's place in `players` (by id, or by name come back), and how many they hold
        let mut casters: BTreeMap<String, (Option<usize>, usize)> = BTreeMap::new();
        for h in self.herd.held.values() {
            let e = casters.entry(h.by.clone()).or_insert_with(|| {
                // (the witch is no player, D-213)
                if h.id == WITCH_ID {
                    return (None, 0);
                }
                let k = self
                    .players
                    .iter()
                    .position(|p| p.id == h.id && p.name == h.by)
                    .or_else(|| self.players.iter().position(|p| p.name == h.by));
                (k, 0)
            });
            e.1 += 1;
        }
        // let go only when its caster leaves, dies or loses the wand: no fade with time or distance
        // (the owner, 2026-12-02: "big herds, no fade")
        let mut letgo: Vec<(u64, &'static str)> = Vec::new();
        let witch_here = self.witch_holds();
        for (s, h) in self.herd.held.iter_mut() {
            // (the witch's, while she is here and alive, D-213)
            if h.id == WITCH_ID {
                if !witch_here {
                    letgo.push((*s, "the witch is gone"));
                }
                continue;
            }
            let Some(k) = casters[&h.by].0 else {
                letgo.push((*s, "its caster left"));
                continue;
            };
            h.id = self.players[k].id;
            if matches!(self.players[k].mode, Mode::Dead { .. }) {
                letgo.push((*s, "its caster died"));
            } else if !self.players[k].has_wand {
                letgo.push((*s, "its caster lost the wand"));
            }
        }
        for (s, why) in letgo {
            self.herd_release(s, why);
        }
        // each held one's caster spared, its order a goal or someone it sees
        let serials: Vec<u64> = self.herd.held.keys().copied().collect();
        let roll_every = (ROLL_EVERY / DT).round() as u64;
        let distract_for = (DISTRACT_FOR / DT).round() as u64;
        // (where every zombie is: what is heard among them is the herd's own noise, its voices,
        // its falls)
        let voices: Vec<Vec3> = self
            .zombies
            .iter()
            .filter_map(|z| pose(&self.world, z.body.parts[h::PELVIS]).map(|p| p.0.with_y(0.0)))
            .collect();
        for s in serials {
            let zi = index[&s];
            let h = self.herd.held[&s].clone();
            // (the witch's herd has no player for its caster, D-213)
            let k = casters[&h.by].0;
            if k.is_none() && h.id != WITCH_ID {
                continue;
            }
            self.herd.owners[zi] = k;
            let Some((at, _)) = pose(&self.world, self.zombies[zi].body.parts[h::PELVIS]) else {
                continue;
            };
            if self.zombies[zi].eyes.on.is_some_and(|o| Some(o.k) == k) {
                self.zombies[zi].eyes.on = None;
            }
            // its pace: a new order starts it again; a fall since its order, and it walks for the
            // rest of that order (D-211's second addition, the owner: "berserk zombies who fall
            // down get up no longer berserk")
            let falls = self.zombies[zi].brain.as_ref().map_or(0, |b| b.falls);
            let pace = self.herd.pace.entry(s).or_insert(Pace {
                order: h.order,
                falls,
                fell: false,
            });
            if pace.order != h.order {
                *pace = Pace {
                    order: h.order,
                    falls,
                    fell: false,
                };
            } else if falls > pace.falls {
                pace.fell = true;
            }
            let fell = pace.fell;
            // someone it would go after: the one attacked, or whoever sits in the car attacked
            let after = |g: &Game, j: usize| -> Option<eyes::Spot> {
                if Some(j) == k {
                    return None;
                }
                let t = ks.iter().position(|&q| q == j)?;
                let at = g.target_at(j)?;
                Some(eyes::Spot {
                    k: j,
                    id: g.players[j].id,
                    at,
                    touch: false,
                    t,
                })
            };
            let mut order = h.order;
            let goal =
                match order {
                    Order::Free => None,
                    Order::Attack(Aim::Player(pid)) => {
                        match self
                            .players
                            .iter()
                            .position(|p| p.id == pid)
                            .and_then(|j| after(self, j))
                        {
                            Some(spot) => self.zombies[zi].eyes.on = Some(spot),
                            None => order = Order::Free,
                        }
                        None
                    }
                    Order::Attack(Aim::Vehicle(slot)) => {
                        let chassis = self.vehs.get(slot).map(|v| v.built.chassis);
                        match chassis.and_then(|c| pose(&self.world, c)) {
                            None => {
                                order = Order::Free;
                                None
                            }
                            Some((c, _)) => {
                                let inside = (0..self.players.len())
                                    .filter(|&j| self.aboard(j) == Some(Car::Jolt(slot)))
                                    .find_map(|j| after(self, j));
                                // (round the car first, each to its own side by its place in the
                                // herd, then at whoever sits there as one it sees: its window, its
                                // bite; all at one side, they knocked each other down there)
                                let side = self.outline(slot).and_then(|(cp, yaw, hx, hz)| {
                                    let l = yaw.inverse() * (at - cp);
                                    let off = Vec3::new(
                                        (l.x.abs() - hx).max(0.0),
                                        0.0,
                                        (l.z.abs() - hz).max(0.0),
                                    )
                                    .length();
                                    (off > SURROUND_NEAR).then(|| {
                                        let a = h.slot as f32 * 2.399_963;
                                        let t = Vec3::new(
                                            a.sin() * (hx + SURROUND_OUT),
                                            0.0,
                                            a.cos() * (hz + SURROUND_OUT),
                                        );
                                        cp + yaw * round_the_car(l.with_y(0.0), t, hx, hz)
                                    })
                                });
                                match inside {
                                    Some(spot) if side.is_none() => {
                                        self.zombies[zi].eyes.on = Some(spot);
                                        None
                                    }
                                    Some(_) => side.map(|p| Goal {
                                        to: p,
                                        run: false,
                                        there: SURROUND_NEAR,
                                        centre: p,
                                        round: 0.0,
                                    }),
                                    None => Some(Goal {
                                        to: c,
                                        run: (c - at).with_y(0.0).length() < CHARGE,
                                        there: 0.3,
                                        centre: c,
                                        round: 0.0,
                                    }),
                                }
                            }
                        }
                    }
                    Order::Attack(Aim::Zombie(t)) => match index.get(&t).filter(|&&ti| ti != zi) {
                        Some(&ti) => pose(&self.world, self.zombies[ti].body.parts[h::PELVIS]).map(
                            |(c, _)| Goal {
                                to: c,
                                run: (c - at).with_y(0.0).length() < CHARGE,
                                there: 0.2,
                                centre: c,
                                round: 0.0,
                            },
                        ),
                        None => {
                            order = Order::Free;
                            None
                        }
                    },
                    Order::Attack(Aim::Robot(r)) => {
                        match self
                            .troopers
                            .list
                            .get(r)
                            .and_then(|t| pose(&self.world, t.body.parts[h::PELVIS]))
                        {
                            Some((c, _)) => Some(Goal {
                                to: c,
                                run: (c - at).with_y(0.0).length() < CHARGE,
                                there: 0.2,
                                centre: c,
                                round: 0.0,
                            }),
                            None => {
                                order = Order::Free;
                                None
                            }
                        }
                    }
                    Order::Go(p) => Some(Goal {
                        to: p + h.off,
                        run: self.zombies[zi].berserk_at.is_some_and(|b| tick >= b),
                        // (the witch's walk right into their corners, D-213)
                        there: if h.id == WITCH_ID {
                            crate::witch::CORNER_THERE
                        } else {
                            THERE
                        },
                        centre: p,
                        round: if h.id == WITCH_ID {
                            0.0
                        } else {
                            h.off.length() + 0.5
                        },
                    }),
                    Order::Follow => k.and_then(|k| self.target_at(k)).map(|c| {
                        let off = spiral(h.slot + 1, SPREAD);
                        let off = off.normalize_or(Vec3::X) * (FOLLOW_OFF + off.length());
                        let to = c + off;
                        Goal {
                            to,
                            run: (to - at).with_y(0.0).length() > CHARGE,
                            there: THERE + 0.8,
                            centre: c,
                            round: FOLLOW_OFF + SPREAD * (h.slot as f32 + 2.0).sqrt(),
                        }
                    }),
                };
            if order != h.order
                && let Some(hh) = self.herd.held.get_mut(&s)
            {
                hh.order = order;
                self.herd.changed = true;
                // (its order ended of itself, not a new one: its pace kept)
                if let Some(p) = self.herd.pace.get_mut(&s) {
                    p.order = order;
                }
            }
            let Some(mut goal) = goal else { continue };
            // (held, it is berserk, D-211's first addition, the owner: "oh any zombie she controls
            // (or players control) should move quickly (berserk mode)": it runs to its goal as a
            // berserk one does, wherever it is)
            // (the witch's, to her corners, walk: running there they overshot and milled about,
            // D-213; berserk once she sends them)
            // (fallen since its order, it walks the rest of it, D-211's second addition)
            goal.run |= self.herd.berserk() && !witch_walks(&h) && !fell;
            // drawn off its order: someone it sees near, or a sound near, at its own chance
            let z = &self.zombies[zi];
            let sees = z
                .eyes
                .on
                .is_some_and(|o| (o.at - at).with_y(0.0).length() < DISTRACT_SEE);
            // (not a zombie's own voice: a herd hears its own groans and snarls all the while, and
            // drawn off by them it milled about going nowhere)
            let hears = z.wits.heard.is_some_and(|w| {
                tick.saturating_sub(w.since) < roll_every
                    && (w.at - at).with_y(0.0).length() < DISTRACT_HEAR
                    && !voices
                        .iter()
                        .any(|v| v.distance(w.at.with_y(0.0)) < VOICE_NEAR)
            });
            let hh = self.herd.held.get_mut(&s).expect("held");
            if tick < hh.distracted {
                continue;
            }
            if (sees || hears) && tick >= hh.rolled + roll_every {
                hh.rolled = tick;
                if roll(s, tick) < hh.wild {
                    hh.distracted = tick + distract_for;
                    continue;
                }
            }
            // (on its order: what it sees waits)
            self.zombies[zi].eyes.on = None;
            self.herd.goals[zi] = Some(goal);
        }
        self.herd_tell();
    }

    /// The zombie at `zi` shook off player `by`'s cast (D-211's first addition): it shakes its head
    /// for `SHAKE_FOR` s (`herd_shakes`), a sound of its own (`herd_shake`, a row in `loud.rs`), and
    /// the caster's page flashes its outline red (the event's `by`).
    fn herd_shake(&mut self, zi: usize, by: u32) {
        let z = &self.zombies[zi];
        if z.body.spec.parts[h::HEAD].cut {
            return;
        }
        let serial = z.serial;
        let Some((head, _)) = pose(&self.world, z.body.parts[h::HEAD]) else {
            return;
        };
        // (one already shaking goes on with the shake it began)
        self.herd.shakes.entry(serial).or_insert(self.tick);
        self.event("herd_shake", head, json!({"z": serial, "by": by}));
    }

    /// Each tick after the zombies decide (`herd_maul`'s place): each shaking zombie on its feet has
    /// its neck's motor turned side to side through its own muscles, the rest of its body as its
    /// walk or stand asked (`Brain::asked`, as the bite and the window's arms do); off its feet,
    /// crawling or biting, it skips the shake. Done after `SHAKE_FOR` s.
    pub(crate) fn herd_shakes(&mut self) {
        if self.herd.shakes.is_empty() {
            return;
        }
        let tick = self.tick;
        let list: Vec<(u64, u64)> = self.herd.shakes.iter().map(|(s, t)| (*s, *t)).collect();
        for (serial, from) in list {
            let t = (tick - from) as f32 * DT;
            let Some(zi) = self.zombies.iter().position(|z| z.serial == serial) else {
                self.herd.shakes.remove(&serial);
                continue;
            };
            if t >= SHAKE_FOR || self.zombies[zi].body.spec.parts[h::HEAD].cut {
                self.herd.shakes.remove(&serial);
                continue;
            }
            if self.herd.shake_off || tick < self.zombies[zi].stunned {
                continue;
            }
            let z = &self.zombies[zi];
            let state = State::read(&self.world, &z.body);
            let Some(mut want) = z.brain.as_ref().and_then(|b| b.asked(&state)) else {
                continue;
            };
            // (eased in and out over the shake: never a step)
            let ease = (std::f32::consts::PI * t / SHAKE_FOR).sin();
            let turn = SHAKE_TURN * ease * (std::f32::consts::TAU * SHAKE_HZ * t).sin();
            let up = state.rot[h::CHEST] * Vec3::Y;
            want[h::HEAD] = Quat::from_axis_angle(up, turn) * want[h::HEAD];
            if let Err(e) = control::drive(&mut self.world, &z.body, &state, &want) {
                eprintln!("play: a zombie's head shake: {e}");
            }
        }
    }

    /// Each held zombie sent at a zombie: its head on the other's body for the world's `bite_after`
    /// tears off what it bit (a limb, the head; at the trunk, the limb or head nearest its mouth).
    pub(crate) fn herd_maul(&mut self) {
        if self.herd.held.is_empty() {
            return;
        }
        #[cfg(test)]
        let cpu0 = smart::cpu_ns();
        self.herd_maul_now();
        #[cfg(test)]
        cost_add(smart::cpu_ns().saturating_sub(cpu0), false);
    }

    fn herd_maul_now(&mut self) {
        let tick = self.tick;
        let after = (self.settings.get(settings::K::BiteAfter).max(DT) / DT).round() as u64;
        let grace = (bite::GRACE / DT).round() as u64;
        let mut tears: Vec<(u64, usize, usize, Vec3)> = Vec::new();
        let serials: Vec<(u64, u64)> = self
            .herd
            .held
            .iter()
            .filter_map(|(s, h)| match h.order {
                Order::Attack(Aim::Zombie(t)) => Some((*s, t)),
                _ => None,
            })
            .collect();
        for (s, t) in serials {
            let (Some(zi), Some(ti)) = (
                self.zombies.iter().position(|z| z.serial == s),
                self.zombies.iter().position(|z| z.serial == t),
            ) else {
                continue;
            };
            let z = &self.zombies[zi];
            if zi == ti || z.settle > 0 || z.body.spec.parts[h::HEAD].cut {
                continue;
            }
            let Some((head, hrot)) = pose(&self.world, z.body.parts[h::HEAD]) else {
                continue;
            };
            let (h0, h1, hr) = bite::capsule_of(&z.body.spec.parts[h::HEAD].geometry, head, hrot);
            let other = &self.zombies[ti];
            let mut best: Option<(f32, usize, Vec3)> = None;
            for (p, &b) in other.body.parts.iter().enumerate() {
                if other.body.spec.parts[p].cut {
                    continue;
                }
                let Some((c, rot)) = pose(&self.world, b) else {
                    continue;
                };
                if c.distance(head) > 1.5 {
                    continue;
                }
                let (a0, a1, r) = bite::capsule_of(&other.body.spec.parts[p].geometry, c, rot);
                let gap = bite::segments(h0, h1, a0, a1) - r - hr;
                if best.is_none_or(|b| gap < b.0) {
                    best = Some((gap, p, c));
                }
            }
            let touching = best.filter(|b| b.0 <= MAUL_GAP);
            let hh = self.herd.held.get_mut(&s).expect("held");
            let Some((_, part, _)) = touching else {
                if hh.maul.is_some_and(|m| tick > m.1 + grace) {
                    hh.maul = None;
                }
                continue;
            };
            let first = match hh.maul {
                Some((f, last)) if tick <= last + grace => f,
                _ => tick,
            };
            hh.maul = Some((first, tick));
            if tick < first + after {
                continue;
            }
            hh.maul = None;
            // at the trunk: the limb or the head nearest its mouth
            let part = if matches!(part, h::PELVIS | h::ABDOMEN | h::CHEST) {
                [
                    h::HEAD,
                    h::UPPER_ARM_L,
                    h::UPPER_ARM_R,
                    h::THIGH_L,
                    h::THIGH_R,
                ]
                .into_iter()
                .filter(|&p| !other.body.spec.parts[p].cut)
                .filter_map(|p| pose(&self.world, other.body.parts[p]).map(|q| (p, q.0)))
                .min_by(|a, b| a.1.distance(head).total_cmp(&b.1.distance(head)))
                .map(|(p, _)| p)
            } else {
                Some(part)
            };
            if let Some(part) = part {
                tears.push((s, ti, part, head));
            }
        }
        for (s, ti, part, head) in tears {
            let Some(&b) = self.zombies.get(ti).and_then(|z| z.body.parts.get(part)) else {
                continue;
            };
            let at = self.body_at(b);
            let dir = (at - head).normalize_or(Vec3::Y);
            let news = self.cut_news(&self.zombies[ti].body, part, at, dir, None);
            self.event("cut", at, news);
            #[cfg(test)]
            self.herd
                .torn
                .push((self.tick, s, self.zombies[ti].serial, part));
            let _ = s;
            if let Err(e) = self.cut_zombie(ti, part) {
                eprintln!("play: a herd's bite: {e}");
            }
        }
    }

    /// Every page told who holds which zombies (`{"t": "herds", "h": [[serial, caster's id, order],
    /// ...]}`): at once when one changes, and every `TELL_EVERY` ticks while any is held.
    fn herd_tell(&mut self) {
        let due = self.herd.changed
            || (!self.herd.held.is_empty() && self.tick >= self.herd.told + TELL_EVERY);
        if !due {
            return;
        }
        self.herd.changed = false;
        self.herd.told = self.tick;
        let list: Vec<Value> = self
            .herd
            .held
            .iter()
            .map(|(s, h)| json!([s, h.id, order_word(h.order)]))
            .collect();
        let m = json!({"t": "herds", "h": list}).to_string();
        for p in &self.players {
            let _ = p.tx.send(Out::Text(m.clone()));
        }
    }
}

impl Game {
    /// For pictures, `PLAY_HERD_DEMO=x,z[,secs[,smart]]`: from `secs` s in (6 by default), once two
    /// players are in, once: a sedan at (x + 6, z) facing north with the first player at its wheel,
    /// ten city zombies (no runners) on a spread about (x - 6, z) facing west, away from it, the first
    /// `smart` of them smart (none by default; D-211's first addition, a head shake to film), and the
    /// second player 14 m south of them.
    pub(crate) fn herd_demo(&mut self) {
        if self.herd.demo || self.tick % 30 != 0 || self.players.len() < 2 {
            return;
        }
        let Ok(spec) = std::env::var("PLAY_HERD_DEMO") else {
            return;
        };
        let v: Vec<f32> = spec
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let (Some(&x), Some(&z)) = (v.first(), v.get(1)) else {
            return;
        };
        if (self.tick as f32) < v.get(2).copied().unwrap_or(6.0) / DT {
            return;
        }
        self.herd.demo = true;
        let car = Vec3::new(x + 6.0, 0.0, z);
        match self.spawn_group("sedan", car, 180.0) {
            Ok(slots) => {
                if let Some(&slot) = slots.first() {
                    let _ = self.enter_vehicle(0, slot);
                    println!("play: PLAY_HERD_DEMO: a sedan in slot {slot}, player 0 at its wheel");
                }
            }
            Err(e) => eprintln!("play: PLAY_HERD_DEMO: no sedan ({e})"),
        }
        let at = Vec3::new(x - 6.0, 0.0, z);
        for i in 0..10u32 {
            let p = at + spiral(i, 0.95);
            let p = p.with_y(self.floor_at(p.x, p.z, 3.0) + 0.03);
            let made = self
                .spawn_zombie_as(
                    0,
                    i as usize,
                    Variant::default(),
                    false,
                    p,
                    -std::f32::consts::FRAC_PI_2,
                )
                .is_ok();
            if made
                && (i as f32) < v.get(3).copied().unwrap_or(0.0)
                && let Some(z) = self.zombies.last_mut()
            {
                z.wits = crate::smart::Wits::smart();
            }
        }
        if let Some(cid) = self.players[1].character {
            let me = at + Vec3::new(0.0, 0.0, 14.0);
            let me = me.with_y(self.floor_at(me.x, me.z, 3.0) + 0.05);
            if let Ok(mut c) = self.world.character_mut(cid) {
                let _ = c.set_position(v3(me));
            }
        }
        println!(
            "play: PLAY_HERD_DEMO: ten zombies about ({:.1}, {:.1})",
            at.x, at.z
        );
    }
}

/// An order as the page shows it.
fn order_word(o: Order) -> &'static str {
    match o {
        Order::Free => "free",
        Order::Go(_) => "go",
        Order::Attack(_) => "attack",
        Order::Follow => "follow",
    }
}
