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
pub(crate) const STRIKE_NEAR: f32 = 1.6;
const AT_WINDOW: f32 = 1.3;
const STAND_NEAR: f32 = 1.0;
/// Going round to where it stands at an opening (bitein): nearer the car's hull than `ROUND_NEAR` m
/// it steps straight out first; further along the car than `ROUND_ALONG` m from there it walks
/// `ROUND_OUT` m further out than that.
const ROUND_NEAR: f32 = 1.0;
const ROUND_ALONG: f32 = 0.8;
const ROUND_OUT: f32 = 1.2;
/// Reaching in, its jaws not `CAUGHT_GAIN` m nearer them in `CAUGHT_FOR` s, it is caught and lines
/// up again (D-187); as D-182 had it (the den's `poised` off), it walked its head in at
/// `REACH_SPEED` of its top speed and backed out `CAUGHT_BACK` s when caught.
const REACH_SPEED: f32 = 0.3;
const CAUGHT_GAIN: f32 = 0.05;
const CAUGHT_FOR: f32 = 3.0;
const CAUGHT_BACK: f32 = 1.0;
/// Reaching in through an opening poised (D-187): its body turned square to the opening, its nose up
/// `REACH_PITCH` rad, lined up with its jaws `STANDOFF` m outside the point of them it goes for at
/// `LINE_UP_SPEED` m/s, then in at `REACH_IN_SPEED` until its jaws are `DEEP` m past it; lined up
/// within `LINED_UP` m, or after `LINE_UP_MOST` s, it goes in. The point it goes for is on the seat
/// body nearest a point `REACH_LOW` m under the opening's middle (its fangs come in over the sill);
/// its feet are re-planted as it goes, each more than `RESTEP_FAR` m from where it would stand under
/// the goal, drawn in to `RESTEP_OUT` of its reach.
const REACH_PITCH: f32 = 0.35;
const STANDOFF: f32 = 0.35;
const DEEP: f32 = 0.08;
const LINE_UP_SPEED: f32 = 0.5;
const REACH_IN_SPEED: f32 = 0.25;
const LINED_UP: f32 = 0.12;
const LINE_UP_MOST: f32 = 3.0;
const REACH_LOW: f32 = 0.0;
const REACH_EDGE: f32 = 0.04;
/// Through an open doorway at someone who sits beyond its end, its head comes in turned this far
/// toward them (rad, D-208).
const SLANT: f32 = 0.8;
/// Before it reaches in through a doorway it turns by its walk (at `TURN_SPEED` of its top speed)
/// until its facing's share along the way in is `TURN_FACING`, `TURN_MOST` s at most.
const TURN_FACING: f32 = 0.92;
const TURN_SPEED: f32 = 0.12;
const TURN_MOST: f32 = 5.0;
/// While it reaches in its front pair are held up out of the way (in its own frame, m), raised over
/// `RAISE_TIME` s, each foot first drawn in level `RAISE_DRAW` of the way toward its hip, out from
/// under the car's sill or boot, then lifted (raised straight from where it stood, a front tibia
/// under the car lifted and tipped it, D-187's third addition). A held foot dragged more than
/// `RESTEP_LOST` m from its hold has lost it and is re-planted first.
const RAISED: Vec3 = Vec3::new(1.3, 1.0, 0.2);
/// Raised as `RAISED` has it for an opening whose top stands this high over the ground (m: the
/// sedan's rear side window at its file's size, 1.15 m), and for a higher one that much higher, so the
/// held pair clears the car's side whatever its size (carscale, the coordinator for the owner: the
/// front pair raised against the window's top edge, not to a fixed height). The sedan made 1.10
/// times its size has that window's top 1.26 m up, and at the fixed height a raised front leg swept
/// in through the opening onto the driver's seat body (10.8 kN at its weld) and threw the driver
/// before the bite.
const RAISED_TOP: f32 = 1.15;
const RAISE_TIME: f32 = 0.6;
const RAISE_DRAW: f32 = 0.5;
const RESTEP_FAR: f32 = 0.5;
const RESTEP_OUT: f32 = 0.75;
const RESTEP_LOST: f32 = 0.25;
/// A foot whose spot under the goal has the car over it is set up to this far back, clear of it,
/// before it is drawn in under the body (m, bitein).
pub(crate) const RESTEP_BACK: f32 = 1.0;
/// Charging at where it last sensed a car it no longer senses, within this of there (m) it gives up
/// (spawnzs2).
const LOST_AT: f32 = 3.0;
/// Its eyes are told hot to every page when it goes berserk and calm when it stops (D-187), and
/// told again every `EYES_AGAIN` s while it lasts, so a page that joined since catches up.
const EYES_AGAIN: f32 = 3.0;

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
    /// When its eyes were last told hot (D-187).
    eyes_told: u64,
    /// Reaching in poised (D-187): lining up outside the opening (0) or going in (1), and since when.
    pub(crate) reach_in: Option<(u8, u64)>,
    /// The roof pulled off on purpose (D-187's addition, `rip`), the car whose roof it pulled off or
    /// gave up on, and what each pull came to; the car it is at and since when (the tick it came
    /// within `ON_IT` of it), for the wait before it pulls.
    pub(crate) rip: Option<crate::rip::Rip>,
    pub(crate) rip_done: Option<usize>,
    pub(crate) ripped: Vec<crate::rip::Ripped>,
    pub(crate) at_car: Option<(usize, u64)>,
    /// The door by whoever sits inside torn off first (D-208, `tear`): the tear under way, the
    /// doors torn off or given up (car, panel), and what each tear came to.
    pub(crate) tear: Option<crate::tear::Tear>,
    pub(crate) tear_done: Vec<(usize, usize)>,
    pub(crate) torn: Vec<crate::tear::Torn>,
    /// The car whose door held: its roof is gone for with no more wait.
    pub(crate) door_held: Option<usize>,
    /// Since when it turns to face a doorway's way in before it reaches (D-208's addition).
    pub(crate) turn_from: Option<u64>,
    /// What it did at the car this tick, for a trace: "round", "strike", "reach", "poised",
    /// "climb" (at it with no window to go for), "charge", "rip".
    pub(crate) way: &'static str,
    /// The window it went for this tick (its middle) and how far it stood from where it stands to
    /// reach in (m), for a trace.
    pub(crate) window: Option<(Vec3, f32)>,
    /// Where it last saw or felt the car it goes for (spawnzs2: it charges there while it does not
    /// sense it, and gives up there).
    pub(crate) last: Option<Vec3>,
    /// Whoever sat in the car it went berserk at (their id): its quarry through everything that
    /// happens after, thrown, out, running, in another car, until they are dead or lost (D-208's
    /// sixth addition; the owner, 2026-11-29: "yes, if player is still alive, it should be
    /// relentless").
    pub(crate) quarry: Option<u32>,
    /// Dragging them out through a doorway (D-208's sixth addition, `drag`): the drag under way, the
    /// cars it gave up dragging from (today's bite there), and what each drag came to.
    pub(crate) drag: Option<crate::drag::Drag>,
    pub(crate) drag_done: Vec<usize>,
    pub(crate) dragged: Vec<crate::drag::Dragged>,
    /// Each quarry it let go and why ("dead", "lost", "gone"), for a measure.
    pub(crate) quarries: Vec<(u32, &'static str)>,
    /// At a car whose door held, keeping at it by its three ways (D-208's ninth addition,
    /// `persist`): what it does there now, and what each time came to.
    pub(crate) persist: Option<crate::persist::Persist>,
    pub(crate) persisted: Vec<crate::persist::Persisted>,
}

/// Spider `i` berserk at car `slot` from now, as a car driven past would set it off (for a scene or
/// a test that sets one beside a car, D-187).
pub(crate) fn set_berserk(g: &mut Game, i: usize, slot: usize) {
    let tick = g.tick;
    let r = &mut g.spiders[i].rage;
    r.car = Some(slot);
    r.until = tick + (FOR / DT) as u64;
    r.since = tick;
    r.rages += 1;
}

impl Game {
    /// Whether anyone sits in car `slot` (at its wheel or riding).
    pub(crate) fn peopled(&self, slot: usize) -> bool {
        self.vehs[slot].driver.is_some() || !self.sitting_in(slot).is_empty()
    }

    /// Spider `i`'s eyes told hot (berserk) or calm to every page (D-187; the owner, 2026-11-15: "the
    /// spider eyes should glow brighter when berserk too"): its cephalothorax's object, which carries
    /// them.
    pub(crate) fn tell_eyes(&mut self, i: usize, on: bool) {
        let torso = self.spiders[i].spider.torso;
        self.spiders[i].rage.eyes_told = if on { self.tick.max(1) } else { 0 };
        let Some(obj) = self
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(torso))
        else {
            return;
        };
        let at = pose(&self.world, torso).map_or(Vec3::ZERO, |p| p.0);
        self.event_unheard("berserk", at, json!({"obj": obj, "on": on}));
    }

    /// Spider `i` berserk at someone on foot (spawned by a spell, D-177's addition): its eyes told
    /// hot to every page now and again while it lasts, as at a car (D-187).
    pub(crate) fn berserk_eyes(&mut self, i: usize) {
        let told = self.spiders[i].rage.eyes_told;
        if told == 0 || self.tick >= told + (EYES_AGAIN / DT) as u64 {
            self.tell_eyes(i, true);
        }
    }

    /// The car spider `i`, spawned and berserk (D-177's addition), goes for: the one the nearest
    /// player outside the hospital's refuge sits in, with someone in it, however far and however
    /// fast it goes (D-182's berserk wants a car moving near it).
    fn berserk_car(&self, i: usize, pos: Vec3) -> Option<usize> {
        // (the car of whoever it senses, spawnzs2; relentless, its quarry's, D-208's sixth addition)
        if !self.spiders[i].berserk(self.tick) && self.spiders[i].rage.quarry.is_none() {
            return None;
        }
        // (whoever it sees or feels, spawnzs2: before, the nearest player wherever they were)
        let _ = pos;
        let k = self.spiders[i].wits.sensed?;
        match self.aboard(k) {
            Some(crate::seats::Car::Jolt(slot)) if self.peopled(slot) => Some(slot),
            _ => None,
        }
    }

    /// Whether spider `i` at `pos` senses car `slot` (spawnzs2): it feels it within `ON_IT` of its
    /// hull, or sees its middle within `FROM` (nothing of the town's structure, no other vehicle and
    /// nothing loose between its eyes and the car), or sees or feels someone sitting in it.
    pub(crate) fn senses_car(&self, i: usize, slot: usize, pos: Vec3) -> bool {
        if slot >= self.vehs.len() || self.off_car(slot, pos) < ON_IT {
            return slot < self.vehs.len();
        }
        if self.spiders[i]
            .wits
            .sensed
            .is_some_and(|k| self.aboard(k) == Some(crate::seats::Car::Jolt(slot)))
        {
            return true;
        }
        let Some((c, _, _, _)) = self.car_box(slot) else {
            return false;
        };
        if (c - pos).with_y(0.0).length() > FROM {
            return false;
        }
        let s = &self.spiders[i];
        let (p, q, _, _) = s.spider.torso_state(&self.world);
        let eye = p + q * Vec3::new(0.0, 0.12, lab::spider::CEPH_HALF.z);
        let mut skip = self.car_bodies(slot);
        skip.extend([s.spider.torso, s.spider.abdomen]);
        skip.extend(s.spider.segments.iter().copied());
        self.sees_point(eye, c + Vec3::Y * 0.3, &skip)
    }

    /// The point of whoever sits in car `slot` its fangs go for through the opening `pane` left: on
    /// the body that stands for them on their seat (D-171), its face toward the opening, nearest a
    /// point `REACH_LOW` m under the opening's middle and along it no nearer its ends than its head's
    /// half width and `REACH_EDGE` (so its head comes in clear of them) where the body allows.
    pub(crate) fn seat_target(&self, slot: usize, pane: &crate::windows::Pane) -> Option<Vec3> {
        let k = (0..self.players.len())
            .find(|&k| self.aboard(k) == Some(crate::seats::Car::Jolt(slot)))?;
        let body = self
            .seat_of_player(k)
            .and_then(|(car, n)| self.seat_body(car, n))?;
        let (p, q) = pose(&self.world, body)?;
        let half = Vec3::from(DRIVER_HALF);
        let at = |from: Vec3| p + q * (q.inverse() * (from - p)).clamp(-half, half);
        let low = pane.c - Vec3::Y * REACH_LOW;
        let first = at(low);
        // (along the opening, kept clear of its ends)
        let (lu, du) = (pane.u.length(), pane.u.normalize_or_zero());
        let room = (lu - lab::spider::CEPH_HALF.x - REACH_EDGE).max(0.0);
        let along = (first - pane.c).dot(du).clamp(-room, room);
        let from = low + du * along;
        let second = at(from);
        Some(if (second - from).dot(du).abs() < 0.02 {
            second
        } else {
            first
        })
    }

    /// Where spider `i` would stand lined up to reach in through the opening of car `slot`'s pane
    /// `panel` at whoever sits there (as `reach_poised` lines up: square to it, its jaws `STANDOFF` m
    /// short of the point it goes for), on the ground under that, and the way it faces (yaw): for a
    /// scene or a test that sets it there.
    pub(crate) fn reach_stand(&self, slot: usize, panel: usize) -> Option<(Vec3, f32)> {
        let pane = self
            .panes(slot)
            .into_iter()
            .find(|p| p.glass == crate::windows::Glass::Panel(panel))?;
        let target = self.seat_target(slot, &pane)?;
        let inward = -pane.n.with_y(0.0).normalize_or(-pane.n);
        let yaw = inward.x.atan2(inward.z);
        let stand = target - Quat::from_rotation_y(yaw) * crate::poise::jaws() - inward * STANDOFF;
        Some((stand, yaw))
    }

    /// The way its head goes in through `pane`'s opening at `target` (level, a unit): square to the
    /// opening; through an open doorway at someone who sits beyond its end, aslant, turned `SLANT`
    /// rad toward them, so its fangs come round the doorway's post (D-208).
    fn reach_heading(pane: &crate::windows::Pane, target: Vec3) -> Vec3 {
        let inward = -pane.n.with_y(0.0).normalize_or(-pane.n);
        let du = pane.u.normalize_or_zero();
        let past = (target - pane.c).dot(du);
        let room = (pane.u.length() - lab::spider::CEPH_HALF.x).max(0.0);
        if pane.thick == 0.0 && past.abs() > room {
            (inward * SLANT.cos() + du * past.signum() * SLANT.sin()).normalize_or(inward)
        } else {
            inward
        }
    }

    /// Where its middle stands lined up to reach in through `pane`'s opening at `target` (its jaws
    /// `STANDOFF` m short of it), and where it is with its jaws `DEEP` m past it.
    fn reach_line(pane: &crate::windows::Pane, target: Vec3) -> (Vec3, Vec3) {
        let inward = Self::reach_heading(pane, target);
        let rot =
            Quat::from_rotation_y(inward.x.atan2(inward.z)) * Quat::from_rotation_x(-REACH_PITCH);
        let jaws = crate::poise::jaws();
        (
            target - rot * jaws - inward * STANDOFF,
            target - rot * jaws + inward * DEEP,
        )
    }

    /// Spider `i` reaching in through `pane`'s opening at `target` poised (D-187): lined up square to
    /// it outside, its jaws `STANDOFF` m short of the target, then in until they are `DEEP` past it;
    /// its jaws not `CAUGHT_GAIN` m nearer in `CAUGHT_FOR` s, it is caught and lines up again.
    fn reach_poised(&mut self, i: usize, pane: &crate::windows::Pane, target: Vec3) {
        let tick = self.tick;
        if self.spiders[i].poise.is_none() {
            self.poise_begin(i);
            // (its front pair held up out of the way of the car, D-187: with them on the ground the
            // knees of the pair pressed on the car's side and it got its jaws in 4 times of 5 lined
            // up at the opening, held up 5 of 5)
            let mut keep = [false; lab::spider::LEGS];
            keep[0] = true;
            keep[4] = true;
            if let Some(p) = self.spiders[i].poise.as_mut() {
                p.restep = Some(crate::poise::Restep {
                    far: RESTEP_FAR,
                    out: RESTEP_OUT,
                    keep,
                    lost: Some(RESTEP_LOST),
                    level: None,
                    land: crate::tear::knob("RESTEP_LAND", 1.0) > 0.5,
                    back: crate::tear::knob("RESTEP_BACK", RESTEP_BACK),
                });
            }
            let b = self.spiders[i].spider.build;
            let (pos, _, _, _) = self.spiders[i].spider.torso_state(&self.world);
            let top = pane.c.y + pane.u.y.abs() + pane.v.y.abs();
            let ground = self.floor_at(pos.x, pos.z, pos.y);
            let over = (top - ground - RAISED_TOP).max(0.0);
            for (leg, side) in [(0usize, 1.0f32), (4, -1.0)] {
                let to = b.hip(leg) + Vec3::new(side * RAISED.x, RAISED.y + over, RAISED.z);
                self.poise_raise(i, leg, to, RAISE_TIME, RAISE_DRAW);
            }
            let r = &mut self.spiders[i].rage;
            r.reach_in = Some((0, tick));
            r.best = (f32::INFINITY, tick);
        }
        let inward = Self::reach_heading(pane, target);
        let rot =
            Quat::from_rotation_y(inward.x.atan2(inward.z)) * Quat::from_rotation_x(-REACH_PITCH);
        let jaws = crate::poise::jaws();
        let (stand, deep) = Self::reach_line(pane, target);
        let (pos, now, _, _) = self.spiders[i].spider.torso_state(&self.world);
        let jaws_now = pos + now * jaws;
        let (phase, since) = self.spiders[i].rage.reach_in.unwrap_or((0, tick));
        thread_local!(static SAID: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
        if cfg!(test)
            && std::env::var_os("REACH_SAY").is_some()
            && tick >= SAID.with(|c| c.get()) + 30
        {
            SAID.with(|c| c.set(tick));
            let s = &self.spiders[i];
            let feet = s.spider.feet(&self.world);
            let held: Vec<String> = (0..lab::spider::LEGS)
                .map(|l| {
                    let f = now.inverse() * (feet[l] - pos);
                    let on = match s.poise.as_ref().map(|p| p.feet[l]) {
                        Some(lab::spider_climb::Foot::Held { on, .. }) => ("h", on),
                        Some(lab::spider_climb::Foot::Swing { on, .. }) => ("w", on),
                        Some(lab::spider_climb::Foot::Up { .. }) => ("u", None),
                        None => ("-", None),
                    };
                    let what = on.1.map_or("ground".to_string(), |b| {
                        self.vehs
                            .iter()
                            .find_map(|v| {
                                if v.built.chassis == b {
                                    Some("chassis".to_string())
                                } else {
                                    v.built
                                        .panels
                                        .iter()
                                        .find(|p| p.body == b)
                                        .map(|p| p.id.clone())
                                }
                            })
                            .unwrap_or_else(|| format!("{b:?}"))
                    });
                    format!(
                        "{l}:({:.2},{:.2},{:.2}){}{}{}",
                        f.x,
                        f.y,
                        f.z,
                        if s.climb.feet[l].is_some() { "s" } else { "" },
                        on.0,
                        what
                    )
                })
                .collect();
            // (what of its body touches the car: its two boxes and each leg's segments, leg.part)
            let touch = {
                let bodies = s.rage.car.map(|c| self.car_bodies(c)).unwrap_or_default();
                let name = |b: BodyId| {
                    self.vehs
                        .iter()
                        .find_map(|v| {
                            if v.built.chassis == b {
                                Some("chassis".to_string())
                            } else {
                                v.built
                                    .panels
                                    .iter()
                                    .find(|p| p.body == b)
                                    .map(|p| p.id.clone())
                            }
                        })
                        .unwrap_or_else(|| "seat".into())
                };
                let mut out = Vec::new();
                let mut probe = |n: String, sh: &Shape, at: Vec3, rot: Quat, gap: f32| {
                    let q = oxijolt::CollideShape::new(sh, v3(at), rot.into())
                        .max_separation_distance(gap);
                    for h in self
                        .world
                        .collide_shape(&q, &QueryFilter::new())
                        .unwrap_or_default()
                    {
                        if bodies.contains(&h.body) {
                            out.push(format!("{n}>{}", name(h.body)));
                        }
                    }
                };
                for (n, b, half) in [
                    ("ceph", s.spider.torso, lab::spider::CEPH_HALF),
                    ("abd", s.spider.abdomen, lab::spider::ABD_HALF),
                ] {
                    if let (Ok(sh), Some((bp, bq))) =
                        (Shape::new_box(half.into()), pose(&self.world, b))
                    {
                        probe(n.into(), &sh, bp, bq, 0.02);
                    }
                }
                if let Ok(ball) = Shape::new_sphere(0.09) {
                    for (k, &seg) in s.spider.segments.iter().enumerate() {
                        if let Some((bp, _)) = pose(&self.world, seg) {
                            probe(
                                format!("{}.{}", k / 3, k % 3),
                                &ball,
                                bp,
                                Quat::IDENTITY,
                                0.05,
                            );
                        }
                    }
                }
                out.sort();
                out.dedup();
                out.join(" ")
            };
            if let Some(p) = s.poise.as_ref() {
                println!(
                    "reach: touch [{touch}] phase {phase} body {:.2} goal off {:.2} (aim at {:.2}, its height {:.2} against {:.2}), jaws {:.2} from target, trim {:.2}, feet {}",
                    pos.y,
                    (p.goal.0 - pos).length(),
                    (p.at - pos).length(),
                    p.at.y,
                    p.goal.0.y,
                    jaws_now.distance(target),
                    p.trim.length(),
                    held.join(" ")
                );
            }
        }
        let Some(p) = self.spiders[i].poise.as_mut() else {
            return;
        };
        match phase {
            0 => {
                p.goal = (stand, rot);
                p.speed = LINE_UP_SPEED;
                let lined = (p.at - stand).length() < 0.02 && (pos - stand).length() < LINED_UP;
                if lined || tick > since + (LINE_UP_MOST / DT) as u64 {
                    let r = &mut self.spiders[i].rage;
                    r.reach_in = Some((1, tick));
                    r.best = (jaws_now.distance(target), tick);
                }
            }
            _ => {
                // (going in, its body is moved to bring its jaws themselves to the point and `DEEP`
                // past it, from where they are now: lagging its turn, a body sent where it would be
                // square held its jaws 0.2 m to one side of the point for 20 s, bitein)
                p.goal = if crate::tear::knob("JAWS_LEAD", 1.0) > 0.5 {
                    (pos + (target + inward * DEEP - jaws_now), rot)
                } else {
                    (deep, rot)
                };
                p.speed = REACH_IN_SPEED;
                let d = jaws_now.distance(target);
                let r = &mut self.spiders[i].rage;
                if d < r.best.0 - CAUGHT_GAIN {
                    r.best = (d, tick);
                } else if tick > r.best.1 + (CAUGHT_FOR / DT) as u64 {
                    r.reach_in = Some((0, tick));
                    r.tries += 1;
                }
            }
        }
    }

    /// Car `slot`'s middle, turn, velocity and half size.
    pub(crate) fn car_box(&self, slot: usize) -> Option<(Vec3, Quat, Vec3, Vec3)> {
        let v = &self.vehs[slot];
        let b = self.world.body(v.built.chassis).ok()?;
        Some((
            Vec3::from(b.position()),
            Quat::from(b.rotation()),
            Vec3::from(b.linear_velocity()),
            Vec3::from(v.file.chassis.size) / 2.0,
        ))
    }

    /// Whether `p` is over car `slot`'s roof: over its hull's plan and higher than a roof panel
    /// still on.
    pub(crate) fn on_top(&self, slot: usize, p: Vec3) -> bool {
        let Some((c, r, _, half)) = self.car_box(slot) else {
            return false;
        };
        let l = r.inverse() * (p - c);
        l.x.abs() < half.x
            && l.z.abs() < half.z
            && self
                .car_roof(slot, p)
                .and_then(|k| pose(&self.world, self.vehs[slot].built.panels[k].body))
                .is_some_and(|(rp, _)| p.y > rp.y)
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
        // (relentless, only the car its quarry is in, D-208's sixth addition)
        let quarry_k = self.quarry_k(i);
        let near = (0..self.vehs.len())
            .filter(|&slot| self.peopled(slot))
            .filter(|&slot| {
                self.spiders[i].rage.quarry.is_none()
                    || quarry_k
                        .is_some_and(|k| self.aboard(k) == Some(crate::seats::Car::Jolt(slot)))
            })
            .filter_map(|slot| {
                let (c, _, v, _) = self.car_box(slot)?;
                let d = (c - pos).with_y(0.0).length();
                // (seen or felt, spawnzs2: before, any such car within `FROM`)
                (d < FROM && v.with_y(0.0).length() > MOVING && self.senses_car(i, slot, pos))
                    .then_some((slot, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            // (or, spawned and berserk, the car the nearest player sits in, D-177's addition)
            .or_else(|| self.berserk_car(i, pos).map(|slot| (slot, 0.0)));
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
        let slot = self.spiders[i].rage.car?;
        // (whoever sits in it its quarry from now, the driver first: relentless, D-208's sixth
        // addition)
        if self.den.tune.relentless
            && self.spiders[i].rage.quarry.is_none()
            && slot < self.vehs.len()
            && let Some(k) = (0..self.players.len())
                .filter(|&k| self.aboard(k) == Some(crate::seats::Car::Jolt(slot)))
                .min_by_key(|&k| !matches!(self.players[k].mode, Mode::Drive { .. }))
        {
            self.spiders[i].rage.quarry = Some(self.players[k].id);
            println!(
                "play: a spider has player {} in the {} for its quarry",
                self.players[k].id, self.vehs[slot].model
            );
        }
        // (its quarry in the car, seated or thrown about in its cabin, D-208's sixth addition)
        let held_in = if slot < self.vehs.len() {
            self.quarry_in(i, slot)
        } else {
            None
        };
        // (held in its drag, they are its to finish dragging out: `drag_hold` lets the car go)
        let dragging = self.spiders[i]
            .rage
            .drag
            .as_ref()
            .is_some_and(|d| d.car == slot && d.hold.is_some());
        let quarry_out = self.spiders[i].rage.quarry.is_some() && held_in.is_none() && !dragging;
        let held_in = held_in.or_else(|| {
            if !dragging {
                return None;
            }
            let k = self.quarry_k(i)?;
            Some(crate::drag::QuarryIn {
                k,
                body: self.drag_body(self.players[k].id),
                seated: false,
            })
        });
        // (spawned and berserk, a car left empty is let go at once: it goes for whoever is nearest;
        // relentless, a car its quarry is out of: it goes after them, D-208's sixth addition)
        let left = slot < self.vehs.len()
            && ((self.spiders[i].berserk(tick) && !self.peopled(slot)) || quarry_out);
        let r = &mut self.spiders[i].rage;
        if tick >= r.until || slot >= self.vehs.len() || left {
            r.car = None;
            r.strike = None;
            r.reach_in = None;
            r.rip = None;
            if r.tear.take().is_some() {
                self.spiders[i].spider.set_front_in(&mut self.world, 0.0);
                self.spiders[i].climb.choose = None;
                self.spiders[i].climb.take = [None; lab::spider::LEGS];
            }
            let r = &mut self.spiders[i].rage;
            r.tear_done.clear();
            r.door_held = None;
            r.at_car = None;
            r.last = None;
            // (its quarry out of the car it was at: where they are now is where it last had them,
            // D-208's sixth addition)
            if quarry_out
                && let Some(k) = self.quarry_k(i)
                && self.spiders[i].wits.sensed != Some(k)
                && let Some(at) = self.quarry_place(k)
            {
                self.spiders[i].wits.remember(at, pos, tick);
            }
            let r = &mut self.spiders[i].rage;
            if let Some(d) = r.drag.take() {
                self.drag_end(i, d, "the car let go");
            }
            if let Some(p) = self.spiders[i].rage.persist.take() {
                self.persist_end(i, p, "the car let go");
            }
            self.spiders[i].rage.drag_done.clear();
            self.spiders[i].climb.sticky = false;
            // (a move begun as the drag ended keeps its poise, D-208's sixth addition)
            if self.spiders[i].poise.is_some() && self.spiders[i].moves.act.is_none() {
                self.poise_end(i);
            }
            // (relentless, its eyes stay hot: it is after them still)
            if self.spiders[i].rage.quarry.is_none() {
                self.tell_eyes(i, false);
            }
            return None;
        }
        // (its eyes hot, told now and again while it lasts, D-187)
        if r.eyes_told == 0 || tick >= r.eyes_told + (EYES_AGAIN / DT) as u64 {
            self.tell_eyes(i, true);
        }
        let (c, _, v, _) = self.car_box(slot)?;
        // (sensed now: where it is; not: to where it last sensed it, and there it gives up,
        // spawnzs2)
        let sensed = self.senses_car(i, slot, pos);
        if sensed {
            self.spiders[i].rage.last = Some(c);
        } else if let Some(last) = self.spiders[i].rage.last
            && (last - pos).with_y(0.0).length() < LOST_AT
        {
            let r = &mut self.spiders[i].rage;
            r.until = tick;
            r.last = None;
        }
        let last = self.spiders[i].rage.last.unwrap_or(c);
        // (at the car with someone still in it, it keeps at it: the chase's while runs from when
        // it last had them in reach or saw them drive near)
        let occupied = self.peopled(slot) || held_in.is_some();
        if occupied && self.off_car(slot, pos) < ON_IT {
            self.spiders[i].rage.until = tick + (FOR / DT) as u64;
        }
        let gap = (c - pos).with_y(0.0).length();
        let lead = (gap / (lab::spider::TOP_SPEED + 0.1)).min(LEAD_MOST);
        let aim = if sensed {
            c + v.with_y(0.0) * lead
        } else {
            last
        };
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
            })
            // (its quarry thrown about in the cabin: their body, D-208's sixth addition)
            .or_else(|| {
                held_in
                    .filter(|q| !q.seated)
                    .and_then(|q| q.body)
                    .and_then(|b| pose(&self.world, b).map(|p| p.0))
            });
        // (of the windows near them, the one it is nearest the outside of, weighed by how near
        // them it is: walked at straight, round the car to the far one it shoved the car along)
        let window = inside.and_then(|head| {
            // (a doorway whose door is off or swung wide is a way in as a broken pane's is, and
            // the one it goes for before any glass, D-208)
            // (any doorway near them, even one they sit beyond the end of; `TEARK_DOORWAY=0` in a
            // test: only a doorway they sit beside, the glass beside them otherwise, which measured
            // worse on the sedan, bitten in 1 of 5 against 3 of 5)
            let any = crate::tear::knob("DOORWAY", 1.0) > 0.5;
            let doorways: Vec<crate::windows::Pane> = self
                .doorways(slot)
                .into_iter()
                .filter(|p| p.c.distance(head) < STRIKE_NEAR)
                .filter(|p| any || (head - p.c).dot(p.u.normalize_or_zero()).abs() < p.u.length())
                .collect();
            // (but a pane already broken by them is gone for as before)
            let panes = self.panes(slot);
            let holed = panes
                .iter()
                .any(|p| !p.whole && p.c.distance(head) < STRIKE_NEAR);
            let panes = if doorways.is_empty() || holed {
                panes
            } else {
                doorways
            };
            panes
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
        let mut poised = false;
        // (at the car since when: the wait before it pulls the roof off on purpose runs from there)
        let at_car = match self.spiders[i].rage.at_car {
            Some((c, t)) if c == slot => Some(t),
            _ if on_it => {
                self.spiders[i].rage.at_car = Some((slot, tick));
                Some(tick)
            }
            _ => None,
        };
        // (at a car whose roof its climbing did not tear off, someone in it, a while: it pulls the
        // roof off on purpose, by its legs and its sticky feet, D-187's addition)
        let waited = at_car.is_some_and(|t| tick >= t + (self.den.tune.pull_after / DT) as u64)
            || self.spiders[i].rage.rip.is_some();
        // (on top of the car, the roof is what is nearest: no wait, D-208)
        let waited = waited || (on_it && self.on_top(slot, pos));
        // (the door by them first while its wait for the roof runs, D-208: gripped by a foot and
        // pulled until its latch and its hinge give; under way, it is seen through)
        let tearing = self.spiders[i].rage.tear.is_some();
        if (tearing || (!waited && on_it))
            && self.spiders[i].rage.rip.is_none()
            && let Some(head) = inside.or_else(|| (tearing && occupied).then_some(c))
            && let Some((dir, speed)) = self.tear_way(i, slot, pos, head)
        {
            let r = &mut self.spiders[i].rage;
            r.strike = None;
            r.reach = None;
            r.backing = false;
            r.way = "tear";
            return Some((dir, speed));
        }
        // (the door off: its quarry by the doorway gripped by a front foot and dragged out through
        // it, D-208's sixth addition; under way, it is seen through; given up, the bite as before)
        // (at a car whose door held it reaches in again and again, D-208's ninth addition)
        let persisting = self.spiders[i]
            .rage
            .persist
            .as_ref()
            .is_some_and(|p| p.car == slot);
        if self.den.tune.drag
            && self.spiders[i].rage.rip.is_none()
            && let Some(q) = held_in
            && (persisting || !self.spiders[i].rage.drag_done.contains(&slot))
            && let Some((dir, speed)) = self.drag_way(i, slot, pos, q)
        {
            if persisting && let Some(at) = q.body.and_then(|b| pose(&self.world, b)).map(|p| p.0) {
                self.persist_dragging(i, slot, at);
            }
            let r = &mut self.spiders[i].rage;
            r.strike = None;
            r.reach = None;
            r.backing = false;
            r.reach_in = None;
            r.way = "drag";
            return Some((dir, speed));
        }
        // (a door that held: no giving up while they are alive and in it, its three ways, the
        // roof first where its legs pull at it, D-208's ninth addition; the owner, 2026-12-02: "i
        // don't like the idea of giving up, should either start smashing it with legs or other
        // objects, or even stabbing through the windshield")
        let them_at = inside.or_else(|| {
            held_in
                .and_then(|q| q.body)
                .and_then(|b| pose(&self.world, b).map(|p| p.0))
        });
        if occupied
            && self.spiders[i].rage.rip.is_none()
            && let Some(them_at) = them_at
            && (on_it || persisting)
            && self.persist_due(i, slot, them_at)
            && let Some((dir, speed)) = self.persist_way(i, slot, pos, them_at)
        {
            let r = &mut self.spiders[i].rage;
            r.strike = None;
            r.reach = None;
            r.backing = false;
            r.reach_in = None;
            r.way = "persist";
            return Some((dir, speed));
        }
        // (a door that held, or one just off: the wait as the tear left it; a roof too high for its
        // legs is not pulled at while it keeps at the car its other ways)
        let roof_ok = !self.den.tune.persist
            || self.vehs[slot].file.chassis.hull.is_some()
            || self.roof_low(slot);
        let at_car = self.spiders[i].rage.at_car.map(|c| c.1).or(at_car);
        let waited = roof_ok
            && ((waited
                && at_car.is_some_and(|t| tick >= t + (self.den.tune.pull_after / DT) as u64))
                || self.spiders[i].rage.rip.is_some()
                || self.spiders[i].rage.door_held == Some(slot)
                || (on_it && self.on_top(slot, pos)));
        // (whoever sits inside, or the car's middle while someone is still in it: a tick without
        // their points does not end the pull)
        let them = inside.or_else(|| occupied.then_some(c));
        if waited
            && let Some(head) = them
            && let Some((dir, speed)) = self.rip_way(i, slot, pos, head)
        {
            let r = &mut self.spiders[i].rage;
            r.strike = None;
            r.reach = None;
            r.backing = false;
            r.way = "rip";
            return Some((dir, speed));
        }
        // (a pull that ended without the roof, or with nobody left inside: no longer poised for it)
        if self.spiders[i].rage.rip.is_some() {
            self.spiders[i].rage.rip = None;
            if self.spiders[i].poise.is_some() {
                self.poise_end(i);
            }
        }
        self.spiders[i].rage.window = None;
        let dir = match (on_it, inside, window) {
            (true, Some(head), Some(pane)) => {
                let out = pane.n.with_y(0.0).normalize_or_zero();
                let stand = (pane.c + out * AT_WINDOW).with_y(pos.y);
                let mut off = (stand - pos).with_y(0.0).length();
                // (poised and reaching in, it stays while its middle is near the line its reach
                // moves it along, from where it lines up to where its jaws are in: measured from
                // the point out from a long opening's middle, a reach at someone by one end of it
                // took its middle past `STAND_NEAR` and it left its poise to go round, bitein)
                if self.spiders[i].poise.is_some()
                    && self.spiders[i].rage.reach_in.is_some()
                    && !pane.whole
                    && crate::tear::knob("LINE", 1.0) > 0.5
                    && let Some(at) = self.seat_target(slot, &pane)
                {
                    let (a, b) = Self::reach_line(&pane, at);
                    let (a, b, q) = (a.with_y(0.0), b.with_y(0.0), pos.with_y(0.0));
                    let ab = b - a;
                    let t = ((q - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    off = off.min((a + ab * t - q).length());
                }
                self.spiders[i].rage.window = Some((pane.c, off));
                if off > STAND_NEAR {
                    self.spiders[i].rage.way = "round";
                    // (round to it, outside the car: aimed further out while on its far side)
                    self.spiders[i].climb.sticky = false;
                    let behind = (pos - c).dot(out) < 0.0;
                    // (on the near side: along the car it keeps out of its legs' reach of the car's
                    // side, and from in close it steps out first; walked straight at where it stands
                    // along the car's side, its legs shoved the car ahead of it 10 m and more, or it
                    // stood wedged against the side for 20 s, bitein)
                    let clear = crate::tear::knob("ROUND_CLEAR", 1.0) > 0.5;
                    let along = (stand - pos).with_y(0.0) - out * (stand - pos).dot(out);
                    let go = if behind {
                        stand + out * 2.5
                    } else if clear && self.off_car(slot, pos) < ROUND_NEAR {
                        pos + out * 1.0
                    } else if clear && along.length() > ROUND_ALONG {
                        stand + out * ROUND_OUT
                    } else {
                        stand
                    };
                    speed = 0.6;
                    (go - pos).with_y(0.0).normalize_or_zero()
                } else {
                    self.spiders[i].climb.sticky = true;
                    if pane.whole {
                        self.spiders[i].rage.way = "strike";
                        strike = Some(pane.nearest(head, 0.08));
                        speed = 0.5;
                        (head - pos).normalize_or_zero()
                    } else if !self.den.tune.poised {
                        // (as D-182 had it: its head along the line through the hole to their head
                        // and chest; caught, it backs out a moment and comes again)
                        self.spiders[i].rage.way = "reach";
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
                    } else {
                        // (the glass gone: poised, its body moved by its legs to bring its fangs in
                        // through the hole at the body that stands for them in their seat, D-187)
                        let at = self
                            .seat_target(slot, &pane)
                            .unwrap_or(head - Vec3::Y * 0.2);
                        reach = Some(at);
                        // (at a doorway it turns to face the way in by its walk first, `TURN_MOST`
                        // s at most: a poise does not turn it far, and poised a quarter turn off
                        // its jaws came no nearer than 1.35 m in 14 s, D-208's addition)
                        let heading = Self::reach_heading(&pane, at);
                        let facing = (self.spiders[i].spider.torso_state(&self.world).1 * Vec3::Z)
                            .with_y(0.0)
                            .normalize_or_zero();
                        let from = *self.spiders[i].rage.turn_from.get_or_insert(tick);
                        if pane.thick == 0.0
                            && self.spiders[i].poise.is_none()
                            && facing.dot(heading) < TURN_FACING
                            && tick < from + (TURN_MOST / DT) as u64
                        {
                            self.spiders[i].rage.way = "turn";
                            self.spiders[i].climb.sticky = false;
                            speed = TURN_SPEED;
                            heading
                        } else {
                            self.spiders[i].rage.way = "poised";
                            self.reach_poised(i, &pane, at);
                            poised = true;
                            speed = 0.0;
                            (at - pos).with_y(0.0).normalize_or_zero()
                        }
                    }
                }
            }
            (true, _, _) => {
                self.spiders[i].rage.way = "climb";
                self.spiders[i].climb.sticky = true;
                (inside.unwrap_or(c) - pos + Vec3::Y * 0.8).normalize_or_zero()
            }
            _ => {
                self.spiders[i].rage.way = "charge";
                self.spiders[i].climb.sticky = false;
                (aim - pos).with_y(0.0).normalize_or_zero()
            }
        };
        // (out of reach of the opening, its poise is over, D-187)
        if !poised && self.spiders[i].poise.is_some() {
            self.poise_end(i);
            self.spiders[i].rage.reach_in = None;
        }
        if reach.is_none() {
            self.spiders[i].rage.turn_from = None;
        }
        self.spiders[i].rage.strike = strike;
        self.spiders[i].rage.reach = reach;
        if reach.is_none() && !poised {
            self.spiders[i].rage.best = (f32::INFINITY, 0);
        }
        let backing = tick < self.spiders[i].rage.back_until;
        self.spiders[i].rage.backing = backing;
        Some((dir, speed))
    }
}
