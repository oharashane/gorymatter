//! Parked vehicles sleep (D-168; the owner, 2026-11-14: "yes parked cars should sleep after a
//! while", and of the game the same day: "recall that this is a physics sandbox and physicality
//! is paramount").
//!
//! - **The rule.** A vehicle the world sets down standing (off, its hand brake on) is let sleep
//!   in Jolt from the start, as the lot's cars have been since D-41 (`spawn_vehicle`). One that
//!   comes to rest later, with nobody in it and nothing driving it, is let sleep once it has not
//!   been under way for `WAIT` s (`Game::park_asleep`). Jolt puts either to sleep once every body
//!   of it has kept under its own 3 cm/s half a second. Gone from where it rested, got into, or
//!   driven, it is kept awake once more (`Game::rouse`) and must rest the whole wait again: a car
//!   left in neutral on a slope rolls off, and never sleeps mid-roll. Under way is going somewhere
//!   at a speed (past `REST_UNDER` or `REST_TURN`, and out of that place): a vehicle that trembles
//!   goes nowhere, and one that creeps a few millimetres a second on tyres that hold nothing that
//!   slow (D-41) has no speed; both are at rest.
//! - **One that trembles.** Jolt never puts to sleep a vehicle that trembles, and awake the bus,
//!   the dually and the 18-wheeler's tractor do for good: their chassis rock to and fro on their
//!   own wheels (0.03 to 0.12 rad/s; their fastest parts, welded panels far from the middle, at 7
//!   to 23 cm/s; nothing of theirs touching anything; the cause not found, D-168). So a vehicle
//!   come to rest, no body of which has gone `STAYED` m or turned `STAYED_TURN` from where it was
//!   in the last `CALM` s, is put to sleep by the rule itself (`deactivate`). If Jolt wakes it at
//!   once (something awake leans on it, or holds it by a joint) it is left alone until the next
//!   `RETRY`, so nothing is held still that something pushes.
//! - **Asleep is not driven.** A car someone has left is driven each tick as a driver pressing
//!   nothing drives it (D-96, `engines_before`): asleep it is not (its brakes hold as last set, and
//!   at rest they were set the same every tick); awake again (touched, or something near it) it is
//!   driven as ever.
//! - **What wakes it.** Jolt wakes a sleeping body to a touch, a force, an impulse or a velocity;
//!   but only that body, and what is welded to it a step later and a weld at a time, so a blow on a
//!   sleeping car's door would move the door before the car. So here, before every step:
//!   a resting vehicle any of whose bodies is awake is woken whole; whatever moves near a resting
//!   vehicle (any body moving within `NEAR` m of its box and `LOOK` s of its own speed, a vehicle
//!   under way within `CAR_NEAR` m of where it will be in `CAR_LOOK` s, a player walking within
//!   `ON_FOOT` m) wakes it before it touches, every body and weld of it awake when the contact
//!   comes; and a sleeping vehicle whose wheels find the ground gone or moved under them
//!   (`GROUND_MOVED`) is woken, for Jolt's wheels are casts, not contacts, and a body taken from
//!   under them wakes nothing. A sensor wakes nothing (it touches nothing), nor what lies still.
//!   Anyone in or on a vehicle (driving it, seated in it, standing in its aisle or room or on its
//!   floor, or in the other half of a limo joined to it) wakes it and keeps it awake (`manned`):
//!   only vehicles with nobody in them sleep.
//! - **The dead with a part cut off.** Jolt never lets a sensor sleep, and a cut part is a sensor
//!   jointed to the rest (D-55): a severed piece (one part kept, thirteen cut) or a trunk whose head
//!   or limbs are off is awake for as long as it lies there, though a dead zombie whole sleeps.
//!   So one of those no part of which, kept or cut, has gone `STAYED` m or turned `STAYED_TURN` in
//!   `CALM` s is put to sleep the same way (`lying_tick`, looked at every `LYING_EVERY` ticks), and
//!   left to Jolt until the next `RETRY` if it is awake again by the next look. A touch, a wheel, a
//!   round or a blast wakes it as it wakes any sleeping body, and its joints wake the rest of it.
//!
//! The lot's cars are made let sleep (D-41), the e-bike sleeps by its own file's rule (D-119) and a
//! resting cab by its own (D-166): they come to rest by Jolt's judgement alone the first time, and
//! are woken whole and by what comes near as every vehicle is.

use super::*;
use oxijolt::BodyPose;

/// How long a vehicle stands at rest before it may sleep (s). Measured (`settle_measure`,
/// `left_measure`): set down on its wheels where the world makes it, the slowest of the town's to
/// settle (a monster truck) was last over 3 cm/s 2.2 s on; this is twice that and a little.
pub(crate) const WAIT: f32 = 5.0;
/// Under way: its chassis faster than this (m/s) or turning faster than this (rad/s); a body
/// slower than the first wakes nothing it is near.
pub(crate) const REST_UNDER: f32 = 0.05;
pub(crate) const REST_TURN: f32 = 0.05;
/// An awake body wakes a resting vehicle from this near its box (m) and this long of its own
/// speed (s); only bodies whose middle is within `GATE` m of the box are looked at closely.
pub(crate) const NEAR: f32 = 0.15;
pub(crate) const LOOK: f32 = 0.25;
pub(crate) const GATE: f32 = 3.5;
/// A vehicle under way wakes a resting one from this near (m, box to box) along its way this long
/// ahead (s).
pub(crate) const CAR_NEAR: f32 = 0.5;
pub(crate) const CAR_LOOK: f32 = 0.5;
/// A player on foot moving (past `REST_UNDER`) wakes a resting vehicle from this near its box
/// (m); one standing still wakes nothing, as nothing else lying still does (standing on it or in
/// it is `manned`).
pub(crate) const ON_FOOT: f32 = 1.5;
/// A sleeping vehicle's wheel whose suspension reads this much longer or shorter than as it fell
/// asleep (m), or that has lost or found the ground: the ground under it went or moved. Looked at
/// every this many ticks (reading every sleeping vehicle's wheels every tick was most of what the
/// rule cost).
const GROUND_MOVED: f32 = 0.002;
const GROUND_EVERY: u64 = 4;
/// Staying put: within this far (m) and this turn (the cosine of half the angle: half a degree).
/// A vehicle come to rest no body of which has gone further in `CALM` s is put to sleep by the
/// rule; one Jolt woke at once after that is tried again at the next multiple of `RETRY` ticks.
pub(crate) const STAYED: f32 = 0.005;
const STAYED_TURN: f32 = 0.999_990_5;
pub(crate) const CALM: f32 = 1.0;
const RETRY: u64 = 300;
/// The dead with a part cut off are looked at this often (ticks).
const LYING_EVERY: u64 = 20;
/// The grid the resting vehicles' boxes are kept in (m).
const CELL: f32 = 16.0;
/// How far along its axle a tyre's contact normal may lean and the tyre still stand on its tread
/// (the sine of the angle off the wheel's plane, 30°: a tread's crown runs out to its shoulders
/// well within it; on its side a tyre's flat meets the ground at 90°). `treads`.
const TREAD_SIDE: f32 = 0.5;

/// `TREAD_SIDE`, or in a test run `PLAY_TREAD_SIDE` for a comparison.
fn tread_side() -> f32 {
    #[cfg(test)]
    if let Some(n) = std::env::var("PLAY_TREAD_SIDE")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return n;
    }
    TREAD_SIDE
}

/// A vehicle's rest.
#[derive(Default)]
pub(crate) struct Rest {
    /// Ticks at rest with nobody in it and nothing driving it: its chassis within `STAYED` and
    /// `STAYED_TURN` of where it was when they began (`anchor`).
    pub(crate) still: u32,
    pub(crate) anchor: Option<(Vec3, Quat)>,
    /// What the rule last made of it (for a probe): 1 in use, 2 not staying put, 3 moved from its
    /// rest, 4 waiting, 5 calm not long enough, 6 a part strayed, 7 something near, 8 put to
    /// sleep, 9 asleep.
    pub(crate) why: u8,
    /// The tick a driver of its own last gave it its inputs (`engines_before`).
    pub(crate) driven: u64,
    /// Come to rest and let sleep: where, and whether asleep when last looked at.
    pub(crate) at_rest: Option<AtRest>,
    /// The tick the rule last put it to sleep itself, and the tick before which it does not again.
    pub(crate) put: u64,
    pub(crate) not_before: u64,
    /// Made let sleep by this rule alone (not the lot's, D-41, nor its own file's): for a
    /// comparison with the game before it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) by_rule: bool,
}

/// A vehicle come to rest: its bodies' box in the world (low and high corners), whether it was
/// asleep in Jolt when last looked at, and each wheel's ground as it fell asleep (whether it stood
/// on something, its suspension's length).
pub(crate) struct AtRest {
    lo: Vec3,
    hi: Vec3,
    asleep: bool,
    wheels: Vec<(bool, f32)>,
    /// Each body of it where it was at `since` (a tick): none has gone anywhere since.
    parts: Vec<(BodyId, Vec3, Quat)>,
    since: u64,
}

/// One of the dead with a part cut off, lying: each part where it was at `since` (a tick), the tick
/// the rule last put it to sleep, and the tick before which it does not again.
struct Lying {
    parts: Vec<(Vec3, Quat)>,
    since: u64,
    put: u64,
    not_before: u64,
}

/// What the rule keeps between ticks.
#[derive(Default)]
pub(crate) struct Sleep {
    /// For a comparison (a test's, a measure's): nothing comes to rest by the rule, as before D-168.
    #[cfg(test)]
    pub(crate) off: bool,
    /// For a comparison: these vehicles (slots) are never let sleep.
    #[cfg(test)]
    pub(crate) keep_awake: Vec<usize>,
    /// For a probe: what last came near each vehicle (its slot).
    #[cfg(test)]
    pub(crate) near: HashMap<usize, String>,
    /// The vehicle being driven now is one at rest, driven as nobody pressing anything drives it:
    /// `drive_with` does not keep it awake.
    pub(crate) quiet: bool,
    /// Every vehicle's bodies: its slot and which (its panel's index, `u32::MAX` its chassis), and
    /// the vehicles they were listed from.
    of_body: HashMap<BodyId, (u32, u32)>,
    listed: Vec<(BodyId, usize)>,
    poses: Vec<BodyPose>,
    awake: Vec<u16>,
    /// The resting vehicles by where their boxes are, and whether that needs making again.
    grid: HashMap<(i32, i32), Vec<u32>>,
    stale: bool,
    /// Sleeping vehicles woken so far, by what: something near, a part of it awake, the ground
    /// under it; and vehicles the rule put to sleep itself.
    pub(crate) woke: [u64; 3],
    pub(crate) put: u64,
    /// The dead with a part cut off as they lie (by their first part), and how many times the rule
    /// has put one to sleep.
    lying: HashMap<BodyId, Lying>,
    pub(crate) laid: u64,
    /// For a comparison: the dead are left to Jolt, as before D-168.
    #[cfg(test)]
    pub(crate) dead_awake: bool,
    /// For a measure: the time spent in the rule itself, and in the beam cars' own step.
    #[cfg(test)]
    pub(crate) spent: std::time::Duration,
    #[cfg(test)]
    pub(crate) beams_spent: std::time::Duration,
    /// The cabin cages' time in the step, before Jolt's step and after (tests, D-202 step two).
    #[cfg(test)]
    pub(crate) cages_spent: std::time::Duration,
    /// Who is in the town this tick (`town_tick`).
    pub(crate) town: Town,
    /// For a comparison: the zombies, the beam cars and the dead with a part cut off as before
    /// D-168's additions (never put to sleep by them, no wanderer, the dead never made one piece).
    #[cfg(test)]
    pub(crate) zombies_off: bool,
    #[cfg(test)]
    pub(crate) beams_off: bool,
    #[cfg(test)]
    pub(crate) pieces_off: bool,
    /// For a measure: the zombies' sleep's `wander::CALM` as this instead.
    #[cfg(test)]
    pub(crate) zombie_calm: Option<f32>,
}

/// Who is in the town this tick (D-168's additions; the owner, 2026-11-14: "if no one is town, no
/// activity, they should sleep"). The town is the ground inside the highway's inner edge: every
/// street, building, yard, lot and zombie source; the highway and the race track round it are not.
#[derive(Default)]
pub(crate) struct Town {
    /// Anyone in it (the dead too: they start again at the hospital, in it).
    pub(crate) anyone: bool,
    /// Each player in it: their index, where they are (on foot, or the vehicle they are in), and
    /// whether on foot.
    pub(crate) people: Vec<(usize, Vec3, bool)>,
}

impl Sleep {
    /// A game's, as it is made. In a test run `PLAY_SLEEP_OFF=1` makes every game's the game
    /// before D-168 (`off`), to tell whether a test's result turns on the rule.
    pub(crate) fn made() -> Self {
        #[cfg(test)]
        let off = std::env::var_os("PLAY_SLEEP_OFF").is_some();
        // (`PLAY_SLEEP_PARTS_OFF=zombies,beams,pieces`: some of D-168's additions off, for a
        // comparison)
        #[cfg(test)]
        let part = |k: &str| {
            off || std::env::var("PLAY_SLEEP_PARTS_OFF").is_ok_and(|v| v.split(',').any(|x| x == k))
        };
        Sleep {
            #[cfg(test)]
            off,
            #[cfg(test)]
            zombies_off: part("zombies"),
            #[cfg(test)]
            beams_off: part("beams"),
            #[cfg(test)]
            pieces_off: part("pieces"),
            ..Sleep::default()
        }
    }

    /// The resting vehicles' grid is to be made again.
    pub(crate) fn stale(&mut self) {
        self.stale = true;
    }
}

/// How far point `p` is outside the box `lo` to `hi` (0 inside it).
fn gap_point(p: Vec3, lo: Vec3, hi: Vec3) -> f32 {
    (lo - p).max(p - hi).max(Vec3::ZERO).length()
}

/// How far apart two boxes are (0 touching or overlapping).
fn gap_box(lo: Vec3, hi: Vec3, lo2: Vec3, hi2: Vec3) -> f32 {
    (lo - hi2).max(lo2 - hi).max(Vec3::ZERO).length()
}

fn cell(x: f32, z: f32) -> (i32, i32) {
    ((x / CELL).floor() as i32, (z / CELL).floor() as i32)
}

impl Game {
    /// Whether `p` is in the town (`Town`): inside the highway's inner edge.
    pub(crate) fn in_town(&self, p: Vec3) -> bool {
        let h0 = self.city.half + city::HW_VERGE;
        p.x.abs() < h0 && p.z.abs() < h0
    }

    /// Who is in the town this tick, once a tick after the players have acted (`Town`).
    pub(crate) fn town_tick(&mut self) {
        let mut people = std::mem::take(&mut self.sleep.town.people);
        people.clear();
        let mut anyone = false;
        for k in 0..self.players.len() {
            if matches!(self.players[k].mode, Mode::Dead { .. }) {
                anyone = true;
                continue;
            }
            if let Some(p) = self.player_at(k).filter(|&p| self.in_town(p)) {
                anyone = true;
                people.push((k, p, self.players[k].mode == Mode::Walk));
            }
        }
        self.sleep.town = Town { anyone, people };
    }

    /// Vehicle `slot`'s bodies that hang together: its chassis and every panel still on it.
    /// (Still on it: welded, to the chassis, a cabin cage's frame or a panel itself on it,
    /// `held_panels`. A panel welded to another that tore off, a police car's bonnet_front on its
    /// bonnet_rear or its lightbar on its roof, is welded still but lies in the road: counted as
    /// the car's, its box was 100 to 380 m across and woke the parked cars of half the town, the
    /// freeze of 2026-12-04.)
    fn whole(&self, slot: usize) -> Vec<BodyId> {
        let v = &self.vehs[slot];
        let frames = self.cage_frames(slot);
        let on = self.held_panels(slot);
        std::iter::once(v.built.chassis)
            .chain(
                v.built
                    .panels
                    .iter()
                    .zip(on)
                    .filter(|(_, on)| *on)
                    .map(|(p, _)| p.body),
            )
            // (its cabin cage's frames, D-202 step two: they sleep and wake with it)
            .chain(frames)
            .collect()
    }

    /// Vehicle `slot`'s cabin cage's frames (D-202 step two).
    fn cage_frames(&self, slot: usize) -> Vec<BodyId> {
        self.cagecars
            .iter()
            .filter(|c| c.slot == slot)
            .flat_map(|c| c.frames.iter().map(|f| f.ghost))
            .collect()
    }

    /// Which of vehicle `slot`'s panels are on it: welded to its chassis or a cage frame of it, or
    /// to a panel that is (the census reads the same).
    pub(crate) fn held_panels(&self, slot: usize) -> Vec<bool> {
        let v = &self.vehs[slot];
        let mut held: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(self.cage_frames(slot))
            .collect();
        let mut on = vec![false; v.built.panels.len()];
        loop {
            let mut more = false;
            for (i, p) in v.built.panels.iter().enumerate() {
                if !on[i] && p.weld.is_some() && held.contains(&p.base) {
                    on[i] = true;
                    held.push(p.body);
                    more = true;
                }
            }
            if !more {
                return on;
            }
        }
    }

    /// Vehicle `slot` woken whole, asleep or not, still let sleep again: every body that hangs
    /// together awake for the next step.
    pub(crate) fn wake_whole(&mut self, slot: usize) {
        for b in self.whole(slot) {
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
            }
        }
    }

    /// Whether every body of vehicle `slot` that hangs together is asleep in Jolt.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn asleep(&self, slot: usize) -> bool {
        self.whole(slot)
            .into_iter()
            .all(|b| self.world.body(b).is_ok_and(|b| !b.is_active()))
    }

    /// Whether anyone is in or on vehicle `s`: driving it, seated in it, or standing in or on it
    /// (the bus's aisle, the limo's room, a van's back, `riding::ride_floor`'s aboard); a limo's
    /// half while the other half joined to it is. Such a one is never asleep: being in it wakes
    /// it and keeps it awake.
    pub(crate) fn manned(&self, s: usize) -> bool {
        let one = |s: usize| self.vehs[s].driver.is_some() || self.occupied(s);
        one(s)
            || self.limos.iter().any(|l| {
                l.joint.is_some()
                    && ((l.front == s && l.rear < self.vehs.len() && one(l.rear))
                        || (l.rear == s && l.front < self.vehs.len() && one(l.front)))
            })
    }

    /// Each wheel of vehicle `slot`: whether it stands on something, and its suspension's length.
    fn wheels_ground(&self, slot: usize) -> Vec<(bool, f32)> {
        let v = &self.vehs[slot];
        let read = |w: Option<oxijolt::WheelState>| {
            w.map_or((false, 0.0), |w| (w.contact.is_some(), w.suspension_length))
        };
        match v.built.vehicle {
            Ride::Car(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                (0..c.wheel_count()).map(|i| read(c.wheel(i))).collect()
            }),
            Ride::Bike(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                (0..c.wheel_count()).map(|i| read(c.wheel(i))).collect()
            }),
            Ride::Tracked(id) => self.world.vehicle(id).map_or(Vec::new(), |c| {
                (0..c.wheel_count()).map(|i| read(c.wheel(i))).collect()
            }),
        }
    }

    /// The box round vehicle `slot`'s bodies that hang together, in the world.
    /// (A body of it farther from its chassis than the car is long, twice its farthest panel's
    /// place as built, is left out: whatever the records say, it is not on the car.)
    pub(crate) fn box_of(&self, slot: usize) -> Option<(Vec3, Vec3)> {
        let v = &self.vehs[slot];
        let chassis = pose(&self.world, v.built.chassis).map(|p| p.0);
        let long = 2.0
            * v.built
                .panels
                .iter()
                .map(|p| p.at.length())
                .fold(0.0f32, f32::max)
                .max(1.0);
        let mut out: Option<(Vec3, Vec3)> = None;
        for b in self.whole(slot) {
            if let (Some(c), Some((at, _))) = (chassis, pose(&self.world, b))
                && at.distance(c) > long
            {
                continue;
            }
            if let Some((lo, hi)) = self.world.body(b).ok().and_then(|b| b.world_bounds()) {
                let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
                out = Some(out.map_or((lo, hi), |(l, h)| (l.min(lo), h.max(hi))));
            }
        }
        out
    }

    /// Vehicle `slot` noted as come to rest where it stands now (`asleep` in Jolt or not).
    fn note_rest(&mut self, slot: usize, asleep: bool) {
        let Some((lo, hi)) = self.box_of(slot) else {
            return;
        };
        let wheels = self.wheels_ground(slot);
        let parts = self
            .whole(slot)
            .into_iter()
            .filter_map(|b| pose(&self.world, b).map(|(p, q)| (b, p, q)))
            .collect();
        self.vehs[slot].rest.at_rest = Some(AtRest {
            lo,
            hi,
            asleep,
            wheels,
            parts,
            since: self.tick,
        });
        self.sleep.stale = true;
    }

    #[cfg(test)]
    pub(crate) fn wheels_ground_for_test(&self, slot: usize) -> Vec<(bool, f32)> {
        self.wheels_ground(slot)
    }

    #[cfg(test)]
    pub(crate) fn strayed_for_test(&self, slot: usize) -> bool {
        self.strayed(slot)
    }

    /// Whether a body of vehicle `slot` has gone anywhere from where its rest was noted.
    fn strayed(&self, slot: usize) -> bool {
        self.vehs[slot].rest.at_rest.as_ref().is_none_or(|a| {
            a.parts.iter().any(|&(b, p, q)| {
                pose(&self.world, b)
                    .is_none_or(|(p1, q1)| p1.distance(p) > STAYED || q1.dot(q).abs() < STAYED_TURN)
            })
        })
    }

    /// The bodies of every vehicle, listed again when a vehicle was made, taken away or built
    /// anew.
    fn sleep_list(&mut self) {
        let same = self.sleep.listed.len() == self.vehs.len()
            && self
                .vehs
                .iter()
                .zip(&self.sleep.listed)
                .all(|(v, l)| (v.built.chassis, v.built.panels.len()) == *l);
        if same {
            return;
        }
        // (a slot's vehicle may be another now: its rest is that one's to come to)
        for (s, v) in self.vehs.iter_mut().enumerate() {
            if self.sleep.listed.get(s) != Some(&(v.built.chassis, v.built.panels.len())) {
                v.rest.at_rest = None;
                v.rest.still = 0;
            }
        }
        self.sleep.listed = self
            .vehs
            .iter()
            .map(|v| (v.built.chassis, v.built.panels.len()))
            .collect();
        self.sleep.of_body.clear();
        for (s, v) in self.vehs.iter().enumerate() {
            self.sleep
                .of_body
                .insert(v.built.chassis, (s as u32, u32::MAX));
            for (i, p) in v.built.panels.iter().enumerate() {
                self.sleep.of_body.insert(p.body, (s as u32, i as u32));
            }
        }
        self.sleep.stale = true;
    }

    /// The resting vehicles' grid made again.
    fn sleep_grid(&mut self) {
        self.sleep.stale = false;
        self.sleep.grid.clear();
        for (s, v) in self.vehs.iter().enumerate() {
            let Some(a) = v.rest.at_rest.as_ref() else {
                continue;
            };
            let (c0, c1) = (
                cell(a.lo.x - GATE, a.lo.z - GATE),
                cell(a.hi.x + GATE, a.hi.z + GATE),
            );
            for cx in c0.0..=c1.0 {
                for cz in c0.1..=c1.1 {
                    self.sleep.grid.entry((cx, cz)).or_default().push(s as u32);
                }
            }
        }
    }

    /// A tyre that pushes at its tread's middle (`tread_middle`, D-168's additions) does so only
    /// while it stands on its tread: its last contact's normal (the ground's up if it had none)
    /// within `TREAD_SIDE` of the wheel's plane (its axle taken as the chassis's across; the
    /// steering turns it about the chassis's up, which barely moves it along the normal).
    /// Otherwise it pushes where its cast met, as every tyre did before (D-111's 2026-11-15
    /// addition). A truck on its side met the ground
    /// with the flat of its lowest tyres, and their springs, at their stops, pushed it up at a
    /// point a tread's middle away across the tyre: the rigid beam righted the bus in none of
    /// five starts, pushed from its roof's side or pulled from its underside; now it comes up in
    /// all five pushed and four of five pulled (`righting_the_heavy_ones`, `RIGHTING_NUDGE`).
    pub(crate) fn treads(&mut self) {
        for v in &self.vehs {
            if !v.file.wheels.tread_middle {
                continue;
            }
            let Ride::Car(id) = v.built.vehicle else {
                continue;
            };
            let Some((_, r)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            let axle = r * Vec3::X;
            let on: Vec<bool> = self.world.vehicle(id).map_or(Vec::new(), |c| {
                (0..c.wheel_count())
                    .map(|i| {
                        // (no contact last step: the ground's up, as the next one would be)
                        let n = c
                            .wheel(i)
                            .and_then(|w| w.contact)
                            .map_or(Vec3::Y, |ct| Vec3::from(ct.normal));
                        n.dot(axle).abs() < tread_side()
                    })
                    .collect()
            });
            if let Ok(mut c) = self.world.vehicle_mut(id) {
                for (i, on) in on.into_iter().enumerate() {
                    let _ = c.set_suspension_force_point_enabled(i as u32, on);
                }
            }
        }
    }

    /// Before every step, after everything that pushes, pulls or drives a vehicle this tick: the
    /// vehicles at rest let sleep, the moved and the used kept awake, and the resting woken whole
    /// to what is near, to a part of theirs awake, and to the ground going (the module's note).
    pub(crate) fn sleep_tick(&mut self) {
        #[cfg(test)]
        if self.sleep.off {
            // (as before D-168: what only this rule lets sleep is kept awake)
            for s in 0..self.vehs.len() {
                if self.vehs[s].rest.by_rule && self.vehs[s].file.chassis.sleeps {
                    self.rouse(s);
                }
            }
            return;
        }
        #[cfg(test)]
        let t0 = std::time::Instant::now();
        self.sleep_list();
        let n = self.vehs.len();
        let tick = self.tick;
        let mut poses = std::mem::take(&mut self.sleep.poses);
        let mut awake = std::mem::take(&mut self.sleep.awake);
        self.world.active_body_poses_into(&mut poses);
        awake.clear();
        awake.resize(n, 0);
        // (the slots to wake whole, and why: 0 something near, 1 a part of it awake, 2 the ground)
        let mut wake: Vec<(usize, usize)> = Vec::new();
        for p in &poses {
            // (a vehicle's own bodies that hang together: counted; a vehicle under way is looked
            // at as a whole below)
            let mine = self.sleep.of_body.get(&p.id).copied().filter(|&(s, i)| {
                i == u32::MAX
                    || self.vehs[s as usize]
                        .built
                        .panels
                        .get(i as usize)
                        .is_some_and(|q| q.weld.is_some())
            });
            if let Some((s, _)) = mine {
                awake[s as usize] = awake[s as usize].saturating_add(1);
                continue;
            }
            if self.sleep.grid.is_empty() {
                continue;
            }
            let at = Vec3::from(p.position);
            let Some(list) = self.sleep.grid.get(&cell(at.x, at.z)) else {
                continue;
            };
            for &s in list {
                let s = s as usize;
                if wake.iter().any(|w| w.0 == s) {
                    continue;
                }
                let Some(a) = self.vehs[s].rest.at_rest.as_ref() else {
                    continue;
                };
                if gap_point(at, a.lo, a.hi) > GATE {
                    continue;
                }
                // (its own sheet of metal, a soft body that never sleeps and trembles with it)
                if self.vehs[s]
                    .built
                    .sheets
                    .iter()
                    .any(|sh| sh.sheet.as_ref().is_some_and(|x| x.body == p.id))
                {
                    continue;
                }
                let Ok(b) = self.world.body(p.id) else {
                    continue;
                };
                // (what lies still wakes nothing: the dead and their pieces never sleep, and one
                // lying by a car would keep it awake for good; nor does a sensor, which touches
                // nothing: a severed piece's cut parts swing through the floor for minutes)
                let speed = Vec3::from(b.linear_velocity()).length();
                if speed < REST_UNDER || b.is_sensor() {
                    continue;
                }
                let Some((lo, hi)) = b.world_bounds() else {
                    continue;
                };
                if gap_box(Vec3::from(lo), Vec3::from(hi), a.lo, a.hi) < NEAR + speed * LOOK {
                    wake.push((s, 0));
                    // (the census, a diagnosis: what came near, and whether it slept)
                    if self.census.on() {
                        self.census.near.push((p.id, a.asleep));
                    }
                    #[cfg(test)]
                    self.sleep.near.insert(
                        s,
                        format!(
                            "a body at ({:.1}, {:.1}, {:.1}) at {speed:.3} m/s, {:.2} m from its box ({:?})",
                            at.x,
                            at.y,
                            at.z,
                            gap_box(Vec3::from(lo), Vec3::from(hi), a.lo, a.hi),
                            self.sleep.of_body.get(&p.id)
                        ),
                    );
                }
            }
        }
        // each vehicle's rest
        let wait = (WAIT / DT) as u32;
        // (the vehicles under way: their bodies' box now, their velocity, how fast they turn)
        let mut under_way: Vec<(usize, Vec3, Vec3, Vec3, f32)> = Vec::new();
        // (awake and at rest: the rule's to put to sleep if nothing of them goes anywhere)
        let mut calm: Vec<usize> = Vec::new();
        for s in 0..n {
            let chassis = self.vehs[s].built.chassis;
            let Ok(b) = self.world.body(chassis) else {
                // (taken out of the world, erased and due back)
                let r = &mut self.vehs[s].rest;
                r.still = 0;
                r.anchor = None;
                if r.at_rest.take().is_some() {
                    self.sleep.stale = true;
                }
                continue;
            };
            let drowsy = self.vehs[s].file.chassis.sleeps;
            if awake[s] == 0 && drowsy {
                // asleep: where it lies and its wheels' ground kept as it fell asleep; the ground
                // gone or moved under a wheel wakes it, and anyone in or on it
                if self.manned(s) {
                    wake.push((s, 0));
                    self.vehs[s].rest.why = 1;
                    continue;
                }
                if self.vehs[s].rest.at_rest.as_ref().is_some_and(|a| a.asleep) {
                    // (each one's wheels looked at every `GROUND_EVERY` ticks, in turn)
                    if (tick + s as u64) % GROUND_EVERY != 0 {
                        self.vehs[s].rest.why = 9;
                        continue;
                    }
                    let now = self.wheels_ground(s);
                    let a = self.vehs[s].rest.at_rest.as_ref().expect("at rest");
                    let moved = a.wheels.len() != now.len()
                        || a.wheels
                            .iter()
                            .zip(&now)
                            .any(|(w0, w1)| w0.0 != w1.0 || (w0.1 - w1.1).abs() > GROUND_MOVED);
                    if moved {
                        wake.push((s, 2));
                    }
                } else {
                    self.note_rest(s, true);
                }
                self.vehs[s].rest.why = 9;
                continue;
            }
            let (vel, ang) = (
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()).length(),
            );
            let (at, rot) = (Vec3::from(b.position()), Quat::from(b.rotation()));
            if let Some(a) = self.vehs[s].rest.at_rest.as_mut() {
                // (put to sleep by the rule and awake again at once: something awake leans on it
                // or holds it; left to Jolt until the next try)
                if a.asleep {
                    a.asleep = false;
                    a.since = tick;
                    if self.vehs[s].rest.put + 2 >= tick {
                        self.vehs[s].rest.not_before = (tick / RETRY + 1) * RETRY;
                    }
                }
            }
            // (a part of it awake, the rest asleep: Jolt woke what was touched or pushed)
            if drowsy
                && self
                    .whole(s)
                    .into_iter()
                    .any(|b| self.world.body(b).is_ok_and(|b| b.is_sleeping()))
            {
                wake.push((s, 1));
            }
            let used = self.vehs[s].rest.driven == tick || self.manned(s);
            #[cfg(test)]
            let used = used || self.sleep.keep_awake.contains(&s);
            // (under way is going somewhere at a speed: a vehicle that trembles goes nowhere, and
            // one that creeps a few millimetres a second, its tyres holding nothing below Jolt's
            // 1 mm/s (D-41), has no speed; both are at rest)
            let fast = vel.length() > REST_UNDER || ang > REST_TURN;
            let stays = |from: Option<(Vec3, Quat)>| {
                from.is_some_and(|(p, q)| {
                    p.distance(at) <= STAYED && q.dot(rot).abs() >= STAYED_TURN
                })
            };
            // (under way, it wakes what it comes near: at a speed and out of the place it was, as
            // the module says; one that trembles in its place wakes nothing, D-160's 2026-11-15
            // addition: on Jolt built here the 18-wheeler's tractor trembled past `REST_UNDER`
            // and woke its own trailer every tick, so neither slept)
            if fast && !stays(self.vehs[s].rest.anchor) {
                if let Some((lo, hi)) = self.box_of(s) {
                    under_way.push((s, lo, hi, vel, ang));
                }
            }
            let r = &mut self.vehs[s].rest;
            let held = stays(r.anchor);
            if !held {
                r.anchor = Some((at, rot));
            }
            // (gone from where it came to rest: moved, kept awake until it rests the whole wait
            // again; one the world made let sleep is Jolt's to judge until it first rests, D-41)
            let gone = r
                .at_rest
                .as_ref()
                .is_some_and(|a| !stays(a.parts.first().map(|c| (c.1, c.2))));
            let moved = gone && fast;
            let renote = gone && !fast;
            if used || moved || (fast && !held) {
                r.still = 0;
                r.why = if used {
                    1
                } else if moved {
                    3
                } else {
                    2
                };
                if used || moved {
                    if r.at_rest.take().is_some() {
                        self.sleep.stale = true;
                    }
                    if drowsy {
                        self.rouse(s);
                    }
                }
            } else if renote {
                // (crept from where its rest was noted: noted again where it is)
                r.still = r.still.saturating_add(1);
                r.why = 6;
                self.note_rest(s, false);
            } else {
                r.still = r.still.saturating_add(1);
                r.why = 4;
                if r.still >= wait && r.at_rest.is_none() {
                    if !drowsy {
                        self.park_asleep(s);
                    }
                    self.note_rest(s, false);
                } else if r.at_rest.is_some() && tick >= r.not_before {
                    calm.push(s);
                }
            }
        }
        // a vehicle under way, or a player on foot, near a resting one
        if !under_way.is_empty() || !self.players.is_empty() {
            let people: Vec<Vec3> = self
                .players
                .iter()
                .filter_map(|p| p.character)
                .filter_map(|c| self.world.character(c).ok())
                .filter(|c| Vec3::from(c.linear_velocity()).length() > REST_UNDER)
                .map(|c| Vec3::from(c.position()))
                .collect();
            for s in 0..n {
                let Some(a) = self.vehs[s].rest.at_rest.as_ref() else {
                    continue;
                };
                if wake.iter().any(|w| w.0 == s) {
                    continue;
                }
                // (its box swept along its way `CAR_LOOK` s on, and as far round as its ends swing)
                let near = under_way.iter().any(|&(m, lo, hi, vel, ang)| {
                    let on = vel * CAR_LOOK;
                    let swing = ang * (hi - lo).length() / 2.0 * CAR_LOOK;
                    m != s
                        && gap_box(lo.min(lo + on), hi.max(hi + on), a.lo, a.hi) < CAR_NEAR + swing
                }) || people.iter().any(|&p| {
                    gap_point(p, a.lo, a.hi) < ON_FOOT
                        || gap_point(p + Vec3::Y, a.lo, a.hi) < ON_FOOT
                });
                if near {
                    wake.push((s, 0));
                    if self.census.on() {
                        self.census.near_way[a.asleep as usize] += 1;
                        // (which vehicle under way it was: its model, its box's size, its speed,
                        // its turning, how far its reach goes past its box)
                        for &(m, lo, hi, vel, ang) in &under_way {
                            let on = vel * CAR_LOOK;
                            let swing = ang * (hi - lo).length() / 2.0 * CAR_LOOK;
                            if m != s
                                && gap_box(lo.min(lo + on), hi.max(hi + on), a.lo, a.hi)
                                    < CAR_NEAR + swing
                            {
                                let e = self
                                    .census
                                    .way
                                    .entry((self.vehs[m].model, m))
                                    .or_insert([0.0; 5]);
                                e[0] += 1.0;
                                e[1] = e[1].max((hi - lo).length());
                                e[2] = e[2].max(vel.length());
                                e[3] = e[3].max(ang);
                                e[4] = e[4].max(swing + on.length());
                            }
                        }
                    }
                    #[cfg(test)]
                    self.sleep.near.insert(
                        s,
                        format!(
                            "a vehicle under way {:?} or a player {:?}",
                            under_way
                                .iter()
                                .filter(|u| u.0 != s)
                                .map(|u| (u.0, u.3.length(), u.4, gap_box(u.1, u.2, a.lo, a.hi)))
                                .filter(|u| u.3 < 3.0)
                                .collect::<Vec<_>>(),
                            people
                                .iter()
                                .map(|&p| gap_point(p, a.lo, a.hi))
                                .filter(|&d| d < 3.0)
                                .collect::<Vec<_>>()
                        ),
                    );
                }
            }
        }
        // one at rest that trembles: nothing of it gone anywhere a whole `CALM`, put to sleep
        for s in calm {
            if wake.iter().any(|w| w.0 == s) {
                self.vehs[s].rest.why = 7;
                continue;
            }
            if self.strayed(s) {
                self.note_rest(s, false);
                self.vehs[s].rest.why = 6;
                continue;
            }
            let since = self.vehs[s].rest.at_rest.as_ref().map_or(tick, |a| a.since);
            if (tick - since) as f32 * DT < CALM {
                self.vehs[s].rest.why = 5;
                continue;
            }
            for b in self.whole(s) {
                if let Ok(mut b) = self.world.body_mut(b) {
                    let _ = b.deactivate();
                }
            }
            if let Some(a) = self.vehs[s].rest.at_rest.as_mut() {
                a.asleep = true;
            }
            let wheels = self.wheels_ground(s);
            if let Some(a) = self.vehs[s].rest.at_rest.as_mut() {
                a.wheels = wheels;
            }
            self.vehs[s].rest.put = tick;
            self.vehs[s].rest.why = 8;
            self.sleep.put += 1;
        }
        for (s, why) in wake {
            if self.vehs[s].rest.at_rest.as_ref().is_some_and(|a| a.asleep) {
                self.sleep.woke[why] += 1;
            }
            self.wake_whole(s);
            if let Some(a) = self.vehs[s].rest.at_rest.as_mut() {
                a.asleep = false;
                a.since = tick;
            }
        }
        if self.sleep.stale {
            self.sleep_grid();
        }
        self.sleep.poses = poses;
        self.sleep.awake = awake;
        if tick % LYING_EVERY == 0 {
            self.lying_tick();
        }
        // (and a severed piece come to rest made one solid piece, D-168's additions)
        self.solid_tick();
        #[cfg(test)]
        {
            self.sleep.spent += t0.elapsed();
        }
    }

    /// The dead with a part cut off (a severed piece, a trunk whose head or limbs are off) that lie
    /// still, put to sleep: Jolt never does (the module's note).
    fn lying_tick(&mut self) {
        #[cfg(test)]
        if self.sleep.dead_awake {
            return;
        }
        let tick = self.tick;
        let dead: Vec<Vec<BodyId>> = self
            .pieces
            .iter()
            .chain(self.corpses.iter())
            .chain(
                self.zombies
                    .iter()
                    .filter(|z| z.brain.is_none())
                    .map(|z| &z.body),
            )
            .filter(|b| b.spec.parts.iter().any(|p| p.cut) && !crate::solid::is_solid(b))
            .map(|b| b.parts.clone())
            .collect();
        let mut lying = std::mem::take(&mut self.sleep.lying);
        for parts in dead {
            let Some(&key) = parts.first() else {
                continue;
            };
            if parts
                .iter()
                .all(|&b| self.world.body(b).is_ok_and(|b| !b.is_active()))
            {
                continue;
            }
            let now: Vec<(Vec3, Quat)> =
                parts.iter().filter_map(|&b| pose(&self.world, b)).collect();
            if now.len() != parts.len() {
                continue;
            }
            let e = lying.entry(key).or_insert_with(|| Lying {
                parts: now.clone(),
                since: tick,
                put: 0,
                not_before: 0,
            });
            // (put to sleep and awake again by the next look: something leans on it or moves it)
            if e.put != 0 && e.put + LYING_EVERY >= tick {
                e.not_before = (tick / RETRY + 1) * RETRY;
            }
            let strayed = e.parts.len() != now.len()
                || e.parts
                    .iter()
                    .zip(&now)
                    .any(|(a, b)| a.0.distance(b.0) > STAYED || a.1.dot(b.1).abs() < STAYED_TURN);
            if strayed {
                e.parts = now;
                e.since = tick;
            } else if (tick - e.since) as f32 * DT >= CALM && tick >= e.not_before {
                for &b in &parts {
                    if let Ok(mut b) = self.world.body_mut(b) {
                        let _ = b.deactivate();
                    }
                }
                e.put = tick;
                self.sleep.laid += 1;
            }
        }
        if tick % 1800 == 0 {
            lying.retain(|b, _| self.world.body(*b).is_ok());
        }
        self.sleep.lying = lying;
    }
}
