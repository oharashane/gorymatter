//! Relentless, and the driver dragged out through the doorway (D-208's sixth addition; the owner,
//! 2026-11-29, asked whether a spider that shoves a driver out of the car should chase them: "yes,
//! if player is still alive, it should be relentless"; asked about breaking the window beside the
//! driver and biting through it once the door is off: "ok but silly"; before, 2026-11-27: "rips the
//! door off, rips the roof off if needed, rips anything to get to the player").
//!
//! - **The quarry** (`Rage::quarry`): a spider berserk at a car takes whoever sits in it (the driver
//!   first) for its quarry. From then it has them alone in mind (`prowl::spider_senses` senses only
//!   them, down or up), and follows them through whatever happens: thrown about in the car, out of
//!   it, on their feet and running, into another car (`rage_way` goes for the car they are in). It
//!   finds them by sight and sound as every creature does (D-177's second addition: where it last
//!   sensed them, then a search round there), and lets them go only when they are dead or lost: not
//!   sensed, nowhere left to go and its search over (`quarry_tick`). Down (thrown, knocked down) its
//!   jaws bite their body (`spider_bites`) and its moves take it (`moves::choose_move`).
//! - **The drag** (`drag_way`): with the door off (not swung wide: the bite as before), its quarry by
//!   that doorway, it
//!   stands out from the doorway's far end turned in toward them, poised; the front foot on the side
//!   away from them is drawn up and struck in through the doorway at their body (the seat body that
//!   stands for them, D-171) and takes hold of it as a foot takes hold of any body (`moves::Hold`,
//!   a ball joint, let go past `GRIP` times its weight); then that leg is aimed far out of the
//!   doorway and its body backs away on its other feet, its motors pulling as hard as they are. The
//!   seat's weld judges what holds them in (`SEAT_BREAKS`, `SEAT_TWIST`, as a crash's throw), the
//!   car's panels what their body meets on the way out (D-171's `loosen`). Nothing is moved by fiat.
//!   Out of the car (`CLEAR_FAR` m past its hull) the kill, a roll (`THEN_WEIGHTS`; the owner,
//!   2026-11-29: "once dragged out the spider should probably just smash the player into the ground
//!   or bite them, but if we're randomizing then tossing them can be an option too"): the slam with
//!   the hold it has, its body first backed out on its other legs until they are clear of the car
//!   and each stroke brought down where it lands furthest from it (`moves::Act::clear_of`); the bite,
//!   its jaws on them lying there; less often the toss (D-209's second addition) with the hold it
//!   has, its other front foot swung with it. Alive after it, the chase goes on and the menu with
//!   it (`moves::choose_move`). A strike that never takes
//!   hold, a grip torn loose or a body that will not come is tried `TRIES` times; then the drag is
//!   given up for that car, why is said, and the bite goes in as before (`rage`).

use super::*;
use crate::moves::{FRONT, Hold, Kind, Prey};
use lab::spider as sp;

/// A doorway whose middle is within this of their body (m) is the way out it drags them through.
const DOOR_NEAR: f32 = 2.2;
/// The car slower than this (m/s) for a drag to begin; faster than `FAST` it is given up.
const SLOW: f32 = 1.5;
const FAST: f32 = 4.0;
/// It faces in through the doorway turned this far toward them (rad), so its leg comes in past the
/// doorway's end at them.
const SLANT: f32 = 0.9;
/// Where the point it grips stands in its own frame for the reaching leg (m; the far side's x):
/// a front foot reaches about 0.95 m out to its side 2 m ahead at its hips' height (D-209's
/// `ONE_AT`), and further out higher (D-187: 2.0 to 2.4 m 0.5 m over them); at 2.05 ahead its foot,
/// asked 0.35 m over its middle in the doorway's mouth, stayed 0.4 to 0.5 m under that against the
/// sill and never took hold on the wagon.
const SPOT: Vec3 = Vec3::new(0.95, 0.0, 2.4);
/// The point gripped: on their body nearest a point this far along the doorway from its end toward
/// its middle (m), `MOUTH_DEEP` m in from the doorway's face.
const MOUTH_IN: f32 = 0.25;
const MOUTH_DEEP: f32 = 0.15;
/// (and this far over their body's middle, m)
const MOUTH_Y: f32 = -0.05;
/// Its walk to where it stands: there within `STAND_NEAR` m (or after `GO_MOST` s), turned until
/// its facing's share along its heading is `FACING` (at `TURN_SPEED` of its top speed).
const STAND_NEAR: f32 = 0.5;
/// Turning there, it walks back to it only once it is `STAND_AGAIN` m off, and turns `TURN_MOST` s
/// at most.
const STAND_AGAIN: f32 = 1.2;
const TURN_MOST: f32 = 5.0;
const GO_MOST: f32 = 12.0;
const FACING: f32 = 0.95;
const TURN_SPEED: f32 = 0.12;
/// Going round to it, as at an opening (`rage`): nearer the hull than `ROUND_NEAR` it steps out
/// first, further along than `ROUND_ALONG` it walks `ROUND_OUT` further out.
const ROUND_NEAR: f32 = 1.0;
const ROUND_ALONG: f32 = 0.8;
const ROUND_OUT: f32 = 1.2;
/// Poised, its foot raised to `READY` (its own frame, the far side's x) over `READY_TIME` s while its
/// body is moved by its legs until the grip point stands within `SPOT_OK` m of `SPOT` (`READY_MOST`
/// s at most).
const READY: Vec3 = Vec3::new(0.55, 0.85, 1.0);
const READY_TIME: f32 = 0.45;
const READY_MOST: f32 = 3.0;
const SPOT_OK: f32 = 0.2;
/// The strike: from where it is ready through the doorway's mouth (`MOUTH_OUT` m out of its face,
/// `MOUTH_UP` m over the grip) to `THROUGH` m past the grip point, over `STRIKE_TIME` s; not holding
/// `STRIKE_WAIT` s after, it strikes again, `STRIKES` times.
const MOUTH_OUT: f32 = 0.1;
const MOUTH_UP: f32 = 0.1;
const THROUGH: f32 = 0.15;
const STRIKE_TIME: f32 = 0.6;
const STRIKE_WAIT: f32 = 0.5;
const STRIKES: u32 = 3;
/// The pull: the foot aimed `PULL_FAR` m from where it took hold, out of the doorway and `ALONG` of
/// that toward its middle and `PULL_UP` up (past its reach, so its motors pull their hardest), over
/// `PULL_RAMP` s, its body backing `BACK` m out; `PULL_MOST` s a pull.
const PULL_FAR: f32 = 2.5;
const ALONG: f32 = 0.6;
const PULL_UP: f32 = 0.3;
const PULL_RAMP: f32 = 0.6;
const BACK: f32 = 0.8;
const PULL_MOST: f32 = 6.0;
/// Tries (a strike's three, a pull, a grip lost) and all of a drag (s).
const TRIES: u32 = 3;
const DRAG_MOST: f32 = 40.0;
/// A grip more than `RISE_FROM` m over its hips (a truck's cab): it stands taller, by `RISE_MOST` m at
/// most, while it reaches in and pulls (D-208's eighth addition).
const RISE_FROM: f32 = 0.4;
const RISE_MOST: f32 = 0.9;
/// The kill once they are out: 0 a roll by `THEN_WEIGHTS` (a test's `DRAGK_THEN` 1 the toss, 2 the
/// slam, 3 the rip, 4 the bite).
const THEN: f32 = 0.0;
/// The roll's weights (the owner, 2026-11-29: the slam or the bite, the toss "can be an option too").
const THEN_WEIGHTS: [(Kind, f32); 3] = [(Kind::Slam, 3.0), (Kind::Bite, 3.0), (Kind::Throw, 1.0)];
/// Their body `CLEAR_FAR` m past the car's hull is out, or `CLEAR` m past it once the pull has gone
/// on `CLEAR_AFTER` s: then the kill has room away from the car.
const CLEAR: f32 = 0.6;
const CLEAR_FAR: f32 = 1.2;
const CLEAR_AFTER: f32 = 2.0;

/// A drag's number, or a test's own (`DRAGK_<NAME>`, tests only).
pub(crate) fn knob(name: &str, d: f32) -> f32 {
    if cfg!(test) {
        std::env::var(format!("DRAGK_{name}"))
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    } else {
        d
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    Stand,
    Ready,
    Strike,
    Pull,
}

/// A drag under way: the car, the player, the leg, the phase and since when, when it began, the
/// strikes and tries so far, the hold, where the foot was when the strike or the pull began and
/// where the pull aims (its own frame), what it came to.
#[derive(Clone, Debug)]
pub(crate) struct Drag {
    pub(crate) car: usize,
    pub(crate) id: u32,
    pub(crate) leg: usize,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) began: u64,
    pub(crate) strikes: u32,
    pub(crate) tries: u32,
    pub(crate) hold: Option<Hold>,
    pub(crate) from: Vec3,
    pub(crate) pull_to: Vec3,
    /// Since when it turns where it stands.
    pub(crate) turn_from: Option<u64>,
    /// Its height when it was poised there (to stand taller from at a high cab, D-208's eighth
    /// addition).
    pub(crate) rise_from: Option<f32>,
    /// The opening it reaches in through (its panel's index: the door's, or a broken pane's), and
    /// whether its foot stabs them there rather than gripping them (a hole their body does not go
    /// through, D-208's ninth addition).
    pub(crate) hole: Option<usize>,
    pub(crate) stab: bool,
    pub(crate) note: Dragged,
}

/// What a drag came to, for a measure: the car, when the foot took hold and the seat's weld gave and
/// their body came out (s from when it went for them), the most the seat's weld and the hold carried
/// (N), how many strikes and tries, grips lost, how far past the hull their body came at most (m),
/// the move it began outside, and why it was given up.
#[derive(Clone, Debug, Default)]
pub(crate) struct Dragged {
    pub(crate) model: &'static str,
    pub(crate) gripped: Option<f32>,
    pub(crate) loose: Option<f32>,
    pub(crate) out: Option<f32>,
    pub(crate) weld: f32,
    pub(crate) grip: f32,
    pub(crate) strikes: u32,
    pub(crate) tries: u32,
    pub(crate) lost: u32,
    pub(crate) furthest: f32,
    pub(crate) then: Option<Kind>,
    pub(crate) why: String,
    pub(crate) secs: f32,
    /// What it reached in through ("doorway", "open door", "window"), and when its foot stabbed
    /// them there (s), D-208's ninth addition.
    pub(crate) through: &'static str,
    pub(crate) stabbed: Option<f32>,
}

/// Spider `i`'s quarry in car `slot`: the player, the body that stands for them (their seat body,
/// or their body thrown about in the cabin), whether they sit in their seat.
#[derive(Clone, Copy, Debug)]
pub(crate) struct QuarryIn {
    pub(crate) k: usize,
    pub(crate) body: Option<BodyId>,
    pub(crate) seated: bool,
}

/// The point of a box (middle `p`, turn `q`, half size `half`) nearest `at`.
fn box_nearest(p: Vec3, q: Quat, half: Vec3, at: Vec3) -> Vec3 {
    p + q * (q.inverse() * (at - p)).clamp(-half, half)
}

fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

impl Game {
    /// Spider `i`'s quarry's index, while it has one in the world.
    pub(crate) fn quarry_k(&self, i: usize) -> Option<usize> {
        let id = self.spiders[i].rage.quarry?;
        self.players.iter().position(|p| p.id == id)
    }

    /// Where player `k` is now: their feet, their body down, the car they are in.
    pub(crate) fn quarry_place(&self, k: usize) -> Option<Vec3> {
        match self.players[k].mode {
            Mode::Thrown { body, .. } => pose(&self.world, body).map(|p| p.0),
            _ => self.player_spot(k),
        }
    }

    /// Spider `i`'s quarry in car `slot`, seated or thrown about in its cabin.
    pub(crate) fn quarry_in(&self, i: usize, slot: usize) -> Option<QuarryIn> {
        let k = self.quarry_k(i)?;
        if self.aboard(k) == Some(crate::seats::Car::Jolt(slot)) {
            let body = self
                .seat_of_player(k)
                .and_then(|(car, n)| self.seat_body(car, n));
            return Some(QuarryIn {
                k,
                body,
                seated: true,
            });
        }
        match (self.players[k].mode, self.players[k].thrown_from) {
            (Mode::Thrown { body, .. }, Some((crate::seats::Car::Jolt(s), _)))
                if s == slot && self.in_cabin(slot, self.body_at(body)) =>
            {
                Some(QuarryIn {
                    k,
                    body: Some(body),
                    seated: false,
                })
            }
            _ => None,
        }
    }

    /// Spider `i`'s quarry let go when they are dead or gone, or lost: out of its senses (`sensed`,
    /// whoever it senses now), nowhere it heard or last saw them left to go and no search under way,
    /// not in the car it is at, not in its drag or its move.
    pub(crate) fn quarry_tick(&mut self, i: usize, sensed: Option<usize>) {
        let Some(id) = self.spiders[i].rage.quarry else {
            return;
        };
        let why = match self.quarry_k(i) {
            None => Some("gone"),
            Some(k) if matches!(self.players[k].mode, Mode::Dead { .. }) => Some("dead"),
            Some(k) => {
                let s = &self.spiders[i];
                // (at a car still: out of it this tick, its rage lets the car go and remembers
                // where they are)
                let in_car = s.rage.car.is_some();
                let busy = s.rage.drag.is_some()
                    || s.moves.act.as_ref().is_some_and(|a| {
                        a.prey == Prey::Player(id) || a.mark == Some(Prey::Player(id))
                    });
                let known = sensed == Some(k) || s.wits.heard.is_some() || s.wits.search.is_some();
                (!(in_car || busy || known)).then_some("lost")
            }
        };
        if let Some(why) = why {
            println!("play: a spider let player {id} go ({why})");
            let s = &mut self.spiders[i];
            s.rage.quarry = None;
            s.rage.quarries.push((id, why));
            if s.rage.car.is_none() && !s.berserk(self.tick) {
                self.tell_eyes(i, false);
            }
        }
    }

    /// The load on the weld that holds player `k` in their seat now (N, its force), if they sit in one.
    fn seat_weld_load(&self, k: usize) -> Option<f32> {
        let weld = match self.players[k].mode {
            Mode::Drive { veh } => self.vehs.get(veh)?.seat.as_ref()?.weld,
            Mode::Ride { .. } => {
                let id = self.players[k].id;
                self.riders.iter().find(|r| r.id == id)?.seat.as_ref()?.weld
            }
            _ => return None,
        };
        let c = self.world.constraint(weld).ok()?;
        Some(Vec3::from(c.total_lambda_position()).length() / DT)
    }

    /// How far `p` is out past car `slot`'s hull across the ground (m, 0 over its plan).
    pub(crate) fn past_hull(&self, slot: usize, p: Vec3) -> f32 {
        let Some((c, r, _, half)) = self.car_box(slot) else {
            return f32::INFINITY;
        };
        let l = r.inverse() * (p - c);
        (l - l.clamp(-half, half)).with_y(0.0).length()
    }

    /// The body a drag holds for player `id` now: their seat body while they sit, their own when
    /// thrown.
    pub(crate) fn drag_body(&self, id: u32) -> Option<BodyId> {
        let k = self.players.iter().position(|p| p.id == id)?;
        match self.players[k].mode {
            Mode::Thrown { body, .. } => Some(body),
            _ => self
                .seat_of_player(k)
                .and_then(|(car, n)| self.seat_body(car, n)),
        }
    }

    /// Spider `i`'s drag every step (before the world steps): its hold kept (`holds_tick`), what the
    /// seat's weld and the hold carry noted, and their body out of the car: the kill begins.
    pub(crate) fn drag_hold(&mut self, i: usize) {
        let Some(mut d) = self.spiders[i].rage.drag.take() else {
            return;
        };
        let all = (self.tick - d.began) as f32 * DT;
        if let Some(h) = d.hold {
            let mut v = vec![h];
            self.holds_tick(i, &mut v);
            d.hold = v.pop();
            match d.hold {
                Some(h) => d.note.grip = d.note.grip.max(h.force),
                None => {
                    d.note.lost += 1;
                    println!(
                        "play: a spider's grip on player {} tore loose at {:.1} kN",
                        d.id,
                        h.force / 1000.0
                    );
                }
            }
        }
        // (a stab through a hole their body does not go through: its foot meeting them kills them,
        // as the rip's stab does, D-208's ninth addition)
        if d.phase == Phase::Strike
            && d.hold.is_none()
            && d.stab
            && let Some(b) = self.drag_body(d.id)
            && self.foot_on(i, d.leg, &[b]).is_some()
            && let Some(k) = self.players.iter().position(|p| p.id == d.id)
        {
            println!(
                "play: a spider's leg stabbed player {} in the {} through its {}",
                d.id, d.note.model, d.note.through
            );
            self.kill_aboard(k, Cause::Creature);
            if matches!(self.players[k].mode, Mode::Dead { .. }) {
                self.spiders[i].bitten += 1;
                d.note.stabbed = Some(all);
                self.drag_end(i, d, "stabbed");
                return;
            }
        }
        // (striking: its foot takes hold of their body where it meets it)
        if d.phase == Phase::Strike
            && d.hold.is_none()
            && !d.stab
            && let Some(b) = self.drag_body(d.id)
            && let Some((b, _)) = self.foot_on(i, d.leg, &[b])
            && let Some(h) = self.take_hold(i, d.leg, b, None)
        {
            d.hold = Some(h);
            d.note.gripped.get_or_insert(all);
        }
        if let Some(k) = self.players.iter().position(|p| p.id == d.id) {
            if d.hold.is_some()
                && let Some(l) = self.seat_weld_load(k)
            {
                d.note.weld = d.note.weld.max(l);
            }
            if d.note.gripped.is_some()
                && d.note.loose.is_none()
                && matches!(self.players[k].mode, Mode::Thrown { .. })
            {
                d.note.loose = Some(all);
            }
        }
        if d.car < self.vehs.len()
            && let Some(b) = self.drag_body(d.id)
        {
            let at = self.body_at(b);
            let past = self.past_hull(d.car, at);
            if d.hold.is_some() {
                d.note.furthest = d.note.furthest.max(past);
            }
            let pulled = (self.tick - d.since) as f32 * DT;
            if d.phase == Phase::Pull
                && d.hold.is_some()
                && (past > knob("CLEAR_FAR", CLEAR_FAR)
                    || (past > knob("CLEAR", CLEAR) && pulled > knob("CLEAR_AFTER", CLEAR_AFTER)))
                && !self.in_cabin(d.car, at)
            {
                self.drag_out(i, d);
                return;
            }
        }
        self.spiders[i].rage.drag = Some(d);
    }

    /// Spider `i` has dragged its quarry out of the car: the kill outside, rolled by `THEN_WEIGHTS`
    /// (the slam or the toss with the hold it has, the bite once it lets go).
    fn drag_out(&mut self, i: usize, mut d: Drag) {
        let all = (self.tick - d.began) as f32 * DT;
        d.note.out = Some(all);
        // (the owner, 2026-11-29: "once dragged out the spider should probably just smash the
        // player into the ground or bite them, but if we're randomizing then tossing them can be an
        // option too": the slam and the bite by `THEN_WEIGHTS`, the toss less likely; the bite
        // reaches someone lying down, its jaws on their body, `spider_bites`. `DRAGK_THEN` in a
        // test: 1 the toss, 2 the slam, 3 the rip, 4 the bite, for a measure)
        let then = knob("THEN", THEN) as usize;
        let only = (1..=4)
            .contains(&then)
            .then(|| [Kind::Throw, Kind::Slam, Kind::Rip, Kind::Bite][then - 1]);
        let kind = only.or(self.spiders[i].moves.only).unwrap_or_else(|| {
            let weights: Vec<f32> = THEN_WEIGHTS
                .iter()
                .map(|&(k, w)| knob(&format!("THEN_{}", k.word().to_uppercase()), w))
                .collect();
            let sum: f32 = weights.iter().sum();
            let mut r = self.move_roll(i, 11) * sum;
            let mut pick = Kind::Slam;
            for (n, w) in weights.iter().enumerate() {
                if r < *w {
                    pick = THEN_WEIGHTS[n].0;
                    break;
                }
                r -= w;
            }
            pick
        });
        d.note.then = Some(kind);
        d.note.secs = all;
        println!(
            "play: a spider dragged player {} out of the {} through its {}, {:.1} s after it went for them (the seat's weld carried {:.1} kN at most, its grip {:.1} kN): a {}",
            d.id,
            d.note.model,
            d.note.through,
            all,
            d.note.weld / 1000.0,
            d.note.grip / 1000.0,
            kind.word()
        );
        self.spiders[i].rage.dragged.push(d.note.clone());
        self.spiders[i].rage.drag_done.push(d.car);
        let Some(h) = d.hold else {
            return;
        };
        let prey = Prey::Player(d.id);
        if matches!(kind, Kind::Slam | Kind::Throw) && self.spiders[i].poise.is_some() {
            // (the slam or the toss with the hold it has: its foot, holding them, raised from where
            // it is; the toss with both front feet, the other's hip let in as a toss's is)
            let here = self.foot_local(i, d.leg);
            let other = if d.leg == FRONT[0] {
                FRONT[1]
            } else {
                FRONT[0]
            };
            let legs = if kind == Kind::Throw {
                let s = &mut self.spiders[i];
                s.spider.set_front_in(
                    &mut self.world,
                    crate::moves::knob("FRONT_IN", crate::moves::FRONT_IN),
                );
                vec![d.leg, other]
            } else {
                vec![d.leg]
            };
            let mut keep = [false; sp::LEGS];
            for &l in &legs {
                keep[l] = true;
            }
            // (a slam: the way out of the car, level, so its body backs clear first and every
            // stroke comes down away from it; slammed where it stood, the body went back in at the
            // car: of 13 dragged out, 7 slammed back into the cabin and died there)
            let clear_of = (kind == Kind::Slam)
                .then(|| {
                    let (c, r, _, half) = self.car_box(d.car)?;
                    let at = self.body_at(self.drag_body(d.id)?);
                    let l = r.inverse() * (at - c);
                    let out = (r * (l - l.clamp(-half, half))).with_y(0.0);
                    let out = out.try_normalize().or_else(|| {
                        // (over its plan still: out the nearer side)
                        let side = if l.x >= 0.0 { Vec3::X } else { Vec3::NEG_X };
                        Some((r * side).with_y(0.0).normalize_or_zero())
                    })?;
                    Some((d.car, out))
                })
                .flatten();
            if let Some(p) = self.spiders[i].poise.as_mut() {
                p.pull[d.leg] = None;
                p.speed = 0.4;
                p.goal = (p.at, p.rot);

                p.restep = Some(crate::poise::Restep {
                    far: 0.5,
                    out: 0.85,
                    keep,
                    lost: Some(0.25),
                    level: None,
                    land: false,
                    back: 0.0,
                });
            }
            self.poise_raise(i, d.leg, here, DT, 0.0);
            let tick = self.tick;
            let from_y = self.prey_at(prey).map_or(0.0, |p| p.0.y);
            let mut note = crate::moves::Done::new(kind);
            note.held = true;
            println!("play: a spider began a {} at player {}", kind.word(), d.id);
            let parts = vec![Some(h::CHEST); legs.len()];
            self.spiders[i].moves.act = Some(crate::moves::Act {
                kind,
                prey,
                mark: Some(prey),
                // (the toss straight from the hold, the other front foot swung with it: made ready
                // and struck to take hold as well first, its strikes missed the body lying against
                // the hold's leg in half the starts, and 8 of 13 dragged out died within 40 s against 9 of 13)
                phase: crate::moves::Phase::Work,
                since: tick,
                began: tick,
                legs,
                parts,
                holds: vec![h],
                strikes: 0,
                step: 0,
                from_y,
                pulls: VecDeque::new(),
                last_v: Vec::new(),
                from: Vec::new(),
                keep: Vec::new(),
                fresh: true,
                lost: false,
                note,
                combo: 0,
                car_way: Vec3::ZERO,
                pivot: Vec3::ZERO,
                clear_of,
                cleared: false,
            });
        } else {
            self.hold_let_go(&h);
            if let Some(p) = self.spiders[i].poise.as_mut() {
                p.pull[d.leg] = None;
            }
            self.begin_move(i, kind, prey, Some(prey));
        }
    }

    /// The drag given up or over without them out (`why`): its hold let go, its poise ended, noted.
    pub(crate) fn drag_end(&mut self, i: usize, mut d: Drag, why: &str) {
        if let Some(h) = d.hold.take() {
            self.hold_let_go(&h);
        }
        if self.spiders[i].poise.is_some() && self.spiders[i].moves.act.is_none() {
            self.poise_end(i);
        }
        d.note.why = why.to_string();
        d.note.secs = (self.tick - d.began) as f32 * DT;
        d.note.strikes += d.strikes;
        println!(
            "play: a spider gave up dragging player {} out of the {} ({why}; {} tries, the seat's weld carried {:.1} kN at most, its grip {:.1} kN, their body {:.2} m past the hull at most)",
            d.id,
            d.note.model,
            d.note.tries,
            d.note.weld / 1000.0,
            d.note.grip / 1000.0,
            d.note.furthest
        );
        // (a hole tried once more, for the ways at a door that held, D-208's ninth addition)
        if let Some(k) = d.hole
            && why != "stabbed"
        {
            self.persist_hole_failed(i, d.car, k);
        }
        let r = &mut self.spiders[i].rage;
        r.dragged.push(d.note);
        r.drag_done.push(d.car);
    }

    /// One more try at the drag, from its stand again; false and given up after `TRIES`.
    fn drag_again(&mut self, i: usize, d: &mut Drag, why: &str) -> bool {
        if let Some(h) = d.hold.take() {
            self.hold_let_go(&h);
        }
        d.tries += 1;
        d.note.tries = d.tries;
        d.note.strikes += d.strikes;
        d.strikes = 0;
        println!(
            "play: a spider's drag of player {}: {why} (try {} of {TRIES})",
            d.id, d.tries
        );
        if d.tries >= TRIES {
            let d2 = d.clone();
            self.drag_end(i, d2, why);
            return false;
        }
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        d.phase = Phase::Stand;
        d.since = self.tick;
        true
    }

    /// Spider `i` at `pos`, berserk at car `slot` with its quarry in it (`q`): dragging them out
    /// through a doorway by them, the way it walks and how fast; none when there is no doorway by
    /// them, the car moves, the drag is given up or over, and it goes on at the car as before.
    pub(crate) fn drag_way(
        &mut self,
        i: usize,
        slot: usize,
        pos: Vec3,
        q: QuarryIn,
    ) -> Option<(Vec3, f32)> {
        let tick = self.tick;
        let body = q.body?;
        let (bp, bq) = pose(&self.world, body)?;
        let speed = self.car_box(slot)?.2.with_y(0.0).length();
        // (a doorway whose door is off: a door swung wide on its hinge leaves the bite as before, so
        // the window bite stands where a pane by them is broken; swung open by its legs, the door of
        // the window bite's scene sent it to drag and the bite missed its 12 s in 1 of 5)
        // (at a car whose door held, D-208's ninth addition: a door swung wide on its hinge and a
        // broken pane are ways in too, each but a hole tried `REACH_FAILS` times; a broken pane their
        // body does not go through, its foot stabs them)
        let holes = self.spiders[i]
            .rage
            .persist
            .as_ref()
            .filter(|p| p.car == slot)
            .map(|p| p.holes.clone());
        let persisting = holes.is_some();
        let tried = |k: usize| {
            holes.as_ref().is_some_and(|h| {
                h.iter()
                    .any(|h| h.0 == k && h.1 >= crate::persist::REACH_FAILS)
            })
        };
        let current = self.spiders[i]
            .rage
            .drag
            .as_ref()
            .filter(|d| d.car == slot)
            .and_then(|d| d.hole);
        let pane = self
            .doorways(slot)
            .into_iter()
            .filter_map(|p| match p.glass {
                crate::windows::Glass::Panel(k) => {
                    let off = self.vehs[slot]
                        .built
                        .panels
                        .get(k)
                        .is_some_and(|d| d.weld.is_none());
                    if off {
                        Some((p, "doorway"))
                    } else if persisting {
                        Some((p, "open door"))
                    } else {
                        None
                    }
                }
                _ => None,
            })
            .chain(
                self.panes(slot)
                    .into_iter()
                    .filter(|p| persisting && !p.whole && p.thick > 0.0)
                    .map(|p| (p, "window")),
            )
            .filter(|(p, _)| match p.glass {
                crate::windows::Glass::Panel(k) => !tried(k),
                _ => false,
            })
            .filter(|(p, _)| p.c.distance(bp) < knob("DOOR_NEAR", DOOR_NEAR))
            .min_by(|a, b| {
                // (the one it reaches through already first)
                let key = |p: &crate::windows::Pane| {
                    let same =
                        matches!(p.glass, crate::windows::Glass::Panel(k) if Some(k) == current);
                    p.c.distance(bp) - if same { 10.0 } else { 0.0 }
                };
                key(&a.0).total_cmp(&key(&b.0))
            });
        let (pane, opening) = match pane {
            Some((p, t)) => (Some(p), t),
            None => (None, "doorway"),
        };
        let hole = pane.as_ref().and_then(|p| match p.glass {
            crate::windows::Glass::Panel(k) => Some(k),
            _ => None,
        });
        let stab = opening == "window"
            && pane.as_ref().is_some_and(|p| {
                !Self::hole_fits(p)
                    || holes
                        .as_ref()
                        .is_some_and(|h| h.iter().any(|h| Some(h.0) == hole && h.1 >= 1))
            });
        let id = self.players[q.k].id;
        let mut d = match self.spiders[i].rage.drag.take() {
            Some(d) if d.car == slot && d.id == id => d,
            other => {
                if let Some(d) = other {
                    self.drag_end(i, d, "another car or player");
                }
                if pane.is_none() || speed > SLOW {
                    return None;
                }
                if self.spiders[i].poise.is_some() {
                    self.poise_end(i);
                }
                println!(
                    "play: a spider went to {} player {id} {} the {} through its {opening}",
                    if stab { "stab" } else { "drag" },
                    if stab { "in" } else { "out of" },
                    self.vehs[slot].model
                );
                Drag {
                    car: slot,
                    id,
                    leg: FRONT[0],
                    phase: Phase::Stand,
                    since: tick,
                    began: tick,
                    strikes: 0,
                    tries: 0,
                    hold: None,
                    from: Vec3::ZERO,
                    pull_to: Vec3::ZERO,
                    turn_from: None,
                    rise_from: None,
                    hole,
                    stab,
                    note: Dragged {
                        model: self.vehs[slot].model,
                        through: opening,
                        ..Dragged::default()
                    },
                }
            }
        };
        let Some(pane) = pane else {
            // (the doorway gone with the body thrown away from it: given up)
            self.drag_end(i, d, "no doorway by them");
            return None;
        };
        // (another hole now: the reach goes through it from its stand again)
        if d.hole != hole && d.hold.is_none() {
            d.hole = hole;
            d.stab = stab;
            d.note.through = opening;
            if d.phase != Phase::Stand {
                if self.spiders[i].poise.is_some() {
                    self.poise_end(i);
                }
                d.phase = Phase::Stand;
                d.since = tick;
            }
        }
        let elapsed = (tick - d.since) as f32 * DT;
        let all = (tick - d.began) as f32 * DT;
        if speed > FAST || all > knob("MOST", DRAG_MOST) {
            self.drag_end(
                i,
                d,
                if speed > FAST {
                    "the car moving"
                } else {
                    "too long"
                },
            );
            return None;
        }
        // (the doorway's way out, and along it toward them)
        let out = pane.n.with_y(0.0).normalize_or_zero();
        let du = pane.u.normalize_or_zero();
        let lu = pane.u.length();
        let toward = du * (bp - pane.c).dot(du).signum();
        // (the point of their body it grips: nearest a point in the doorway's mouth by its end on
        // their side)
        let half = Vec3::from(DRIVER_HALF);
        // (through a window, no lower than its sill: the hole is all there is, D-208's ninth
        // addition)
        let mouth_y = if opening == "window" {
            let lv = pane.v.length();
            (bp.y + knob("MOUTH_Y", MOUTH_Y)).clamp(pane.c.y - lv + 0.12, pane.c.y + lv - 0.08)
        } else {
            bp.y + knob("MOUTH_Y", MOUTH_Y)
        };
        let mouth = (pane.c + toward * (lu - knob("MOUTH_IN", MOUTH_IN)).max(0.0)
            - out * knob("MOUTH_DEEP", MOUTH_DEEP))
        .with_y(mouth_y);
        let grip = box_nearest(bp, bq, half, mouth);
        let slant = knob("SLANT", SLANT);
        let heading = (-out * slant.cos() + toward * slant.sin()).normalize_or(-out);
        let rot = Quat::from_rotation_y(heading.x.atan2(heading.z));
        // (the front leg on the side away from them along the car: its leg comes in past the
        // doorway's end at them)
        if d.phase == Phase::Stand {
            d.leg = if (rot * Vec3::X).dot(-toward) > 0.0 {
                FRONT[0]
            } else {
                FRONT[1]
            };
        }
        let sx = Self::leg_side(d.leg);
        let spot = Vec3::new(sx * knob("SPOT_X", SPOT.x), 0.0, knob("SPOT_Z", SPOT.z));
        match d.phase {
            Phase::Stand => {
                self.spiders[i].climb.sticky = false;
                let stand = grip.with_y(pos.y) - rot * spot.with_y(0.0);
                let off = (stand - pos).with_y(0.0);
                if cfg!(test) && std::env::var_os("DRAG_SAY").is_some() && tick % 15 == 0 {
                    let (cc, cq) =
                        pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
                    let car = |w: Vec3| cq.inverse() * (w - cc);
                    let facing = (self.spiders[i].spider.torso_state(&self.world).1 * Vec3::Z)
                        .with_y(0.0)
                        .normalize_or_zero();
                    println!(
                        "drag: stand {elapsed:.1} s: leg {}, in the car's frame stand {:.2?} it {:.2?} grip {:.2?} doorway {:.2?} ({:.2} long); {:.2} m off, {:.2} off the hull, facing {:.2}",
                        d.leg,
                        car(stand),
                        car(pos),
                        car(grip),
                        car(pane.c),
                        2.0 * lu,
                        off.length(),
                        self.off_car(slot, pos),
                        facing.dot(heading)
                    );
                }
                // (there, it turns where it stands; walked off it while it turns, again)
                let near = if d.turn_from.is_some() {
                    STAND_AGAIN
                } else {
                    knob("STAND_NEAR", STAND_NEAR)
                };
                if off.length() > near && elapsed < GO_MOST {
                    d.turn_from = None;
                    let behind = (pos - pane.c).dot(out) < 0.0;
                    let along = off - out * off.dot(out);
                    let go = if behind {
                        stand + out * 2.5
                    } else if self.off_car(slot, pos) < ROUND_NEAR {
                        pos + out * 1.0
                    } else if along.length() > ROUND_ALONG {
                        stand + out * ROUND_OUT
                    } else {
                        stand
                    };
                    self.spiders[i].rage.drag = Some(d);
                    return Some(((go - pos).with_y(0.0).normalize_or_zero(), 0.6));
                }
                let facing = (self.spiders[i].spider.torso_state(&self.world).1 * Vec3::Z)
                    .with_y(0.0)
                    .normalize_or_zero();
                let from = *d.turn_from.get_or_insert(tick);
                if facing.dot(heading) < knob("FACING", FACING)
                    && tick < from + (TURN_MOST / DT) as u64
                {
                    self.spiders[i].rage.drag = Some(d);
                    return Some((heading, TURN_SPEED));
                }
                d.turn_from = None;
                // (poised there, its reaching leg kept from the re-planting, raised)
                self.poise_begin(i);
                let mut keep = [false; sp::LEGS];
                keep[d.leg] = true;
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    p.speed = 0.4;
                    p.restep = Some(crate::poise::Restep {
                        far: 0.5,
                        out: 0.85,
                        keep,
                        lost: Some(0.25),
                        level: None,
                        land: true,
                        back: crate::rage::RESTEP_BACK,
                    });
                }
                let ready = Vec3::new(
                    sx * READY.x,
                    knob("READY_Y", READY.y),
                    knob("READY_Z", READY.z),
                );
                self.poise_raise(i, d.leg, ready, READY_TIME, 0.3);
                d.rise_from = Some(pos.y);
                d.phase = Phase::Ready;
                d.since = tick;
            }
            Phase::Ready => {
                if self.spiders[i].poise.is_none() {
                    self.poise_begin(i);
                    let ready = Vec3::new(
                        sx * READY.x,
                        knob("READY_Y", READY.y),
                        knob("READY_Z", READY.z),
                    );
                    self.poise_raise(i, d.leg, ready, READY_TIME, 0.3);
                }
                if cfg!(test) && std::env::var_os("DRAG_SAY").is_some() {
                    println!(
                        "drag: ready {elapsed:.2} s: leg {} foot local {:.2?}, stuck {:?} grip {}, touches {:?}, {:?}",
                        d.leg,
                        self.foot_local(i, d.leg),
                        self.spiders[i].climb.feet[d.leg].map(|f| self.body_said(slot, f.2)),
                        self.spiders[i].climb.grips[d.leg].is_some(),
                        self.foot_touches(i, d.leg)
                            .iter()
                            .map(|t| self.body_said(slot, t.0))
                            .collect::<Vec<_>>(),
                        self.spiders[i].poise.as_ref().map(|p| p.feet[d.leg])
                    );
                }
                let mut err = 0.0;
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    let local = p.rot.inverse() * (grip - p.at);
                    let gap = (local - spot).with_y(0.0);
                    err = gap.length();
                    if err > 0.1 {
                        p.goal = (p.at + p.rot * gap.clamp_length_max(0.3), p.rot);
                    }
                }
                if elapsed >= READY_TIME
                    && (err < knob("SPOT_OK", SPOT_OK) || elapsed > knob("READY_MOST", READY_MOST))
                {
                    if cfg!(test) && std::env::var_os("DRAG_SAY").is_some() {
                        println!(
                            "drag: ready after {elapsed:.2} s, the grip {err:.2} m off its spot"
                        );
                    }
                    d.from = self.foot_local(i, d.leg);
                    d.phase = Phase::Strike;
                    d.since = tick;
                }
            }
            Phase::Strike => {
                // (its foot took hold of them, looked at every step, `drag_hold`)
                if d.hold.is_some() {
                    println!(
                        "play: a spider's foot took hold of player {id} in the {}",
                        self.vehs[slot].model
                    );
                    // (the pull: far out of the doorway and toward its middle, up a little; its
                    // body backing out)
                    let way = (out + -toward * knob("ALONG", ALONG)).normalize_or(out);
                    let to = grip
                        + way * knob("PULL_FAR", PULL_FAR)
                        + Vec3::Y * knob("PULL_UP", PULL_UP);
                    d.from = self.foot_local(i, d.leg);
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        d.pull_to = p.rot.inverse() * (to - p.at);
                        p.goal = (p.at + out * knob("BACK", BACK), p.rot);
                        p.speed = 0.3;
                        p.restep = None;
                    }
                    d.phase = Phase::Pull;
                    d.since = tick;
                    self.spiders[i].rage.drag = Some(d);
                    return Some((Vec3::ZERO, 0.0));
                }
                let k = ease(elapsed / knob("STRIKE_TIME", STRIKE_TIME));
                let through =
                    (grip - mouth).with_y(0.0).normalize_or(-out) * knob("THROUGH", THROUGH);
                let via = pane.c
                    + toward * (lu - knob("MOUTH_IN", MOUTH_IN)).max(0.0)
                    + out * knob("MOUTH_OUT", MOUTH_OUT);
                let via = via.with_y(if opening == "window" {
                    (grip.y + knob("MOUTH_UP", MOUTH_UP)).max(mouth_y)
                } else {
                    grip.y + knob("MOUTH_UP", MOUTH_UP)
                });
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    let (via_l, end_l) = (
                        p.rot.inverse() * (via - p.at),
                        p.rot.inverse() * (grip + through - p.at),
                    );
                    let aim = if k < 0.5 {
                        d.from.lerp(via_l, k * 2.0)
                    } else {
                        via_l.lerp(end_l, (k - 0.5) * 2.0)
                    };
                    p.pull[d.leg] = Some(aim);
                }
                if cfg!(test) && std::env::var_os("DRAG_SAY").is_some() {
                    let foot = self.spiders[i].spider.feet(&self.world)[d.leg];
                    let (cc, cq) =
                        pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
                    let car = |w: Vec3| cq.inverse() * (w - cc);
                    let (pat, prot) = self.spiders[i]
                        .poise
                        .as_ref()
                        .map_or((pos, Quat::IDENTITY), |p| (p.at, p.rot));
                    let aim = self.spiders[i].poise.as_ref().and_then(|p| p.pull[d.leg]);
                    println!(
                        "drag: strike {} leg {} {elapsed:.2} s: foot {:.2} m from the grip, {:.2} from the mouth; in the car's frame foot {:.2?} grip {:.2?} via {:.2?} aim {:.2?} body {:.2?}; touches {:?}",
                        d.strikes,
                        d.leg,
                        foot.distance(grip),
                        foot.distance(via),
                        car(foot),
                        car(grip),
                        car(via),
                        aim.map(|a| car(pat + prot * a)),
                        car(pos),
                        self.foot_touches(i, d.leg)
                            .iter()
                            .map(|t| self.body_said(slot, t.0))
                            .collect::<Vec<_>>()
                    );
                }
                if elapsed > knob("STRIKE_TIME", STRIKE_TIME) + STRIKE_WAIT {
                    d.strikes += 1;
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.pull[d.leg] = None;
                    }
                    if d.strikes >= STRIKES {
                        if !self.drag_again(i, &mut d, "its foot never took hold") {
                            return None;
                        }
                    } else {
                        let ready = Vec3::new(
                            sx * READY.x,
                            knob("READY_Y", READY.y),
                            knob("READY_Z", READY.z),
                        );
                        self.poise_raise(i, d.leg, ready, READY_TIME, 0.3);
                        d.phase = Phase::Ready;
                        d.since = tick;
                    }
                }
            }
            Phase::Pull => {
                if d.hold.is_none() {
                    if !self.drag_again(i, &mut d, "its grip tore loose") {
                        return None;
                    }
                    self.spiders[i].rage.drag = Some(d);
                    return Some((Vec3::ZERO, 0.0));
                }
                let k = ease(elapsed / PULL_RAMP);
                let aim = d.from.lerp(d.pull_to, k);
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    p.pull[d.leg] = Some(aim);
                }
                if cfg!(test) && std::env::var_os("DRAG_SAY").is_some() {
                    let k = q.k;
                    println!(
                        "drag: pull {elapsed:.2} s: hold {:.1} kN, seat weld {:?} kN, their body {:.2} m past the hull, {}",
                        d.hold.map_or(0.0, |h| h.force / 1000.0),
                        self.seat_weld_load(k).map(|l| (l / 100.0).round() / 10.0),
                        self.past_hull(slot, bp),
                        if q.seated { "seated" } else { "thrown" }
                    );
                }
                if elapsed > knob("PULL_MOST", PULL_MOST) {
                    let why = if q.seated {
                        "their seat held them"
                    } else {
                        "their body would not come out"
                    };
                    if !self.drag_again(i, &mut d, why) {
                        return None;
                    }
                }
            }
        }
        // (at a high cab, standing taller on its legs while it reaches in: a leg cannot set a foot
        // high and far out, and from its height a dually's driver stood 0.9 m over its hips and a
        // semi's 1.3 m, the strike ending 0.7 and 1.1 to 1.5 m short of them, D-208's eighth
        // addition, as the tear stands taller at a high door)
        if matches!(d.phase, Phase::Ready | Phase::Strike | Phase::Pull)
            && let Some(from) = d.rise_from
            && let Some(p) = self.spiders[i].poise.as_mut()
        {
            let rise = (grip.y - from - knob("RISE_FROM", RISE_FROM))
                .clamp(0.0, knob("RISE_MOST", RISE_MOST));
            if rise > 0.0 {
                p.goal.0.y = from + rise;
            }
            // (and, reaching in through a broken window, pitched nose up as the ninth addition's
            // stab is, `persist::PITCH_PER`; through a doorway it is not: pitched there too, the
            // van's and the dually's drivers died later, by 5 to 46 s in 7 of 30 starts)
            let pitch = if d.note.through != "window" {
                0.0
            } else {
                ((grip.y - from - knob("PITCH_FROM", crate::persist::PITCH_FROM))
                    * knob("PITCH_PER", crate::persist::PITCH_PER))
                .clamp(0.0, knob("PITCH_MOST", crate::persist::PITCH_MOST))
                .to_radians()
            };
            if pitch > 0.0 {
                p.goal.1 = Quat::from_axis_angle(rot * Vec3::X, -pitch) * rot;
            }
        }
        self.spiders[i].rage.drag = Some(d);
        Some((Vec3::ZERO, 0.0))
    }
}
