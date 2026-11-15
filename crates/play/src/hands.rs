//! Bare hands on 1 (D-172; the owner, 2026-11-14: "first-person hands on the default tool 1,
//! swaying when moving, faster when running", and to the coordinator's question 69: "left click
//! punch, hold left click to grab. save right click for something else later"). The hands are
//! what 1 holds with no gun out (D-22, D-66); with a gun carried, 1 again goes round the guns and
//! then to the hands (`swap_on_one`).
//!
//! - **A punch**, the left button tapped (let go within the gravity wand's `wand::TAP`, as its tap
//!   is told from its hold): the fist goes out along your look and lands `PUNCH_LAND` ticks after
//!   the button is let go, on the first thing within `PUNCH_REACH` of your eyes. What it lands on
//!   takes an impulse at the point struck along your look: the fist and forearm (`FIST_MASS`, the
//!   body behind them) at `FIST_SPEED` meeting what it strikes and stopping with it, two bodies
//!   meeting without a bounce, so a light thing takes nearly all of the fist's momentum and a heavy
//!   one nearly none (`fist_impulse`): a zombie's part as much as its own mass takes, a car its whole
//!   mass's share (nothing it would feel; a punch dents nothing), the world nothing. Nothing is
//!   decided for a zombie: its own balance keeps it up or loses it (D-03). A player on foot struck
//!   is pushed by it over their `PLAYER_MASS` along the ground, worked off by their footing
//!   (`punch_pushes`), hurt by nothing and credited to nobody (a little PvP, not rewarded). One punch
//!   at a time, `PUNCH_TICKS` out and back, the hands taking turns.
//! - **The grab**, the left button held past the tap: the hand takes what your look meets within
//!   `HAND_REACH`. A light thing (up to the world's `hand_most`, a crate, a gun or a wand lying
//!   there) is carried by its middle as the hands always carried (`HAND_FORCE`, `HAND_HOLD`). The
//!   rest (a zombie's or a dead body's part, a severed piece, someone in a seat by their body as it
//!   is drawn, anything heavier) is held by the point the hand caught, as the gravity wand holds by
//!   its point (D-62) but short and weak: a spring (`GRAB_STIFF`, `GRAB_DAMP`) from the hand's place,
//!   at the reach it was caught but no further than `GRAB_HOLD`, to that point, with your strength,
//!   `GRAB_FORCE` at most, its own weight at that point carried within it: a limb comes up, a body
//!   drags with its feet down, a car does not move. Walk and it comes with you, slowing you as it
//!   pulls (`DRAG_PACE`); let go and it falls. It tears free when it falls `HAND_SNAG` behind the
//!   hand. Players on foot are not taken.
//! - **Pulling someone out** (`pull_out_of_seat`): a hand that holds the one in a seat (their seat's
//!   body; the door open, or the glass gone, for the hand to reach them) and pulls away from
//!   them, its place `PULL_GAP` or more from the point it holds, for `PULL_TICKS`, pulls them out:
//!   their seat's weld goes and they are thrown from it as a crash throws them, still in the hand.
//!   The gravity wand's grab on someone seated pulls them out at once (it lifts a car). Then E.
//!   An occupied seat is never emptied by E (D-172).

use super::*;
use crate::seats::Car;

/// The fist and forearm with the body behind them (kg) and their speed as the punch lands (m/s):
/// Olympic boxers' straight punches measured 2.9 ± 2.0 kg of effective mass at 9.1 ± 2.1 m/s
/// (Walilko, Viano and Bir 2005); taken a little under that speed, 24 N·s against a wall. Measured
/// (play's `punch_measured`, six zombies each): at a standing zombie's chest this staggered it 4 to 13
/// cm back and felled 1 of 6; the boxers' mean felled 3 of 6, 4 kg at 9 m/s all 6.
pub(crate) const FIST_MASS: f32 = 3.0;
pub(crate) const FIST_SPEED: f32 = 8.0;
/// How far from your eyes a punch reaches along your look (m).
pub(crate) const PUNCH_REACH: f32 = 1.0;
/// Ticks from the button let go to the fist landing (0.1 s), and a punch's whole length out and
/// back (0.35 s).
pub(crate) const PUNCH_LAND: u64 = 6;
pub(crate) const PUNCH_TICKS: u64 = 21;
/// The grab's most (N): your strength, the weight of what it holds at the point included.
pub(crate) const GRAB_FORCE: f32 = 600.0;
/// The grab's hold by its point is a spring from the hand's place to the point it holds: this
/// stiff (N/m: a quarter of a metre apart it pulls with all of `GRAB_FORCE`), damped by this (N·s/m
/// of the point's speed against the hand's), each at most what the held body's own mass takes in a
/// tick without overshooting (a light part, a forearm, is not thrown about by it).
const GRAB_STIFF: f32 = 2400.0;
const GRAB_DAMP: f32 = 150.0;
/// The grab holds no nearer your eyes than this (m), and what it holds by its point no further than
/// `GRAB_HOLD` (an arm's length and a little: a body taken from the floor is drawn up to you).
const GRAB_NEAR: f32 = 0.6;
pub(crate) const GRAB_HOLD: f32 = 1.2;
/// Your pace while the grab's hold by its point is at its strength (`Bare::strain` 1): cut by this
/// share (a body dragged slows you; what you carry lightly does not).
pub(crate) const DRAG_PACE: f32 = 0.6;
/// Pulling the one in a seat out: the hand's place this far from the point it holds (m), for this
/// many ticks running.
pub(crate) const PULL_GAP: f32 = 0.25;
pub(crate) const PULL_TICKS: u32 = 15;

/// A player's bare hands between ticks.
#[derive(Default, Clone, Copy)]
pub(crate) struct Bare {
    /// A punch: the tick the button was let go and the hand (0 left, 1 right), until it is back;
    /// whether it has landed.
    pub(crate) punch: Option<(u64, usize)>,
    pub(crate) landed: bool,
    pub(crate) punches: u32,
    /// What the grab holds is held by the point it caught (not carried by its middle).
    pub(crate) point: bool,
    /// Ticks the hand has pulled the one it holds in a seat away from them.
    pub(crate) pulling: u32,
    /// How much of the grab's strength its hold by its point is using, 0 to 1, eased: it slows
    /// your walk (`DRAG_PACE`).
    pub(crate) strain: f32,
    /// A punch's push on you (m/s along the ground), worked off by your footing (the world's
    /// `footing`, D-111) and added to your walk meanwhile (`punch_pushes`).
    pub(crate) knock: Vec3,
}

/// Who or what is in a seat (D-172): a player, a robot driver (D-154: drawn only, it gives way to
/// E until the robots have bodies), or a body left in it (D-171's dead in their seats).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Occupant {
    Player(u32),
    Robot(usize),
    Body(BodyId),
}

/// What a fist at `FIST_SPEED` gives a body of `mass` it meets and stops with (N·s): the two
/// meeting without a bounce, `FIST_MASS × FIST_SPEED × mass / (FIST_MASS + mass)`; the world's
/// (no mass) the fist's whole momentum.
pub(crate) fn fist_impulse(mass: f32) -> f32 {
    let p = FIST_MASS * FIST_SPEED;
    if mass.is_finite() && mass > 0.0 {
        p * mass / (FIST_MASS + mass)
    } else {
        p
    }
}

impl Game {
    /// Player `k`'s bare hands this tick (the eye at `eye` looking along `look`; `pressed` the left
    /// button down this tick and not the last): the throw, the punch, the grab and its hold.
    pub(crate) fn bare_hands(&mut self, k: usize, eye: Vec3, look: Vec3, pressed: bool) {
        let input = self.players[k].input;
        let tick = self.tick;
        // A throw first, as before (the owner, 2026-10-31): what you hold, or let go of in the last
        // `THROW_GRACE` ticks, is thrown: a right click hurls it (the yeet), with Shift it tosses
        // (the chuck). Something held by its point is too heavy for it.
        let throw = input.throws != self.players[k].thrown;
        self.players[k].thrown = input.throws;
        let recent = self.players[k]
            .released
            .filter(|(_, at)| tick.saturating_sub(*at) <= THROW_GRACE)
            .map(|(b, _)| b);
        if throw && !self.players[k].bare.point {
            if let Some(body) = self.players[k].held.or(recent) {
                self.players[k].held = None;
                self.players[k].released = None;
                self.players[k].latched = true;
                let at = self.body_at(body);
                self.event("throw", at, json!({"hard": !input.run, "beam": false}));
                if let Ok(b) = self.world.body(body) {
                    let (vel, mass) = (Vec3::from(b.linear_velocity()), b.mass().unwrap_or(1.0));
                    let (speed, most) = if input.run {
                        (CHUCK, CHUCK_MOST)
                    } else {
                        (self.settings.get(settings::K::Yeet), YEET_MOST)
                    };
                    let impulse = ((look * speed - vel) * mass).clamp_length_max(most);
                    self.launched.insert(body, tick);
                    if let Ok(mut bm) = self.world.body_mut(body) {
                        bm.activate();
                        let _ = bm.add_impulse(impulse.into());
                    }
                }
                return;
            }
        }
        // left: a tap punches, held it grabs (the gravity wand's rule, D-95)
        let click = input.clicks != self.players[k].hand.clicks;
        self.players[k].hand.clicks = input.clicks;
        if input.grab && (pressed || self.players[k].hand.down.is_none()) {
            self.players[k].hand.down = Some(tick);
            self.players[k].hand.grabbed = false;
        }
        if input.grab {
            let p = &self.players[k];
            let due = p.hand.down.is_some_and(|d| tick >= d + wand::TAP);
            if due && !p.hand.grabbed && !p.latched && p.held.is_none() {
                self.players[k].hand.grabbed = true;
                self.bare_grab(k, eye, look);
            }
        } else {
            let tap = match self.players[k].hand.down.take() {
                Some(d) => tick.saturating_sub(d) <= wand::TAP && !self.players[k].hand.grabbed,
                // (pressed and let go between two inputs)
                None => click,
            };
            let p = &self.players[k];
            if tap && !p.latched && p.held.is_none() && p.bare.punch.is_none() {
                self.throw_punch(k);
            }
            let p = &mut self.players[k];
            p.latched = false;
            p.hand.grabbed = false;
            if let Some(b) = p.held.take() {
                p.released = (!p.bare.point).then_some((b, tick));
            }
            p.bare.point = false;
            p.bare.pulling = 0;
            p.bare.strain = 0.0;
        }
        self.punch_tick(k, eye, look);
        let Some(held) = self.players[k].held else {
            return;
        };
        if self.players[k].bare.point {
            self.hold_point(k, held, eye, look);
        } else {
            self.carry_middle(k, held, eye, look);
        }
    }

    /// A punch thrown by player `k`: the hands take turns, the right first.
    fn throw_punch(&mut self, k: usize) {
        let p = &mut self.players[k];
        let side = if p.bare.punches % 2 == 0 { 1 } else { 0 };
        p.bare.punches = p.bare.punches.wrapping_add(1);
        p.bare.punch = Some((self.tick, side));
        p.bare.landed = false;
    }

    /// Player `k`'s punch this tick: it lands `PUNCH_LAND` ticks on, and is back `PUNCH_TICKS` on.
    fn punch_tick(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let Some((from, _)) = self.players[k].bare.punch else {
            return;
        };
        if !self.players[k].bare.landed && self.tick >= from + PUNCH_LAND {
            self.players[k].bare.landed = true;
            self.punch_lands(k, eye, look);
        }
        if self.tick >= from + PUNCH_TICKS {
            self.players[k].bare.punch = None;
        }
    }

    /// Player `k`'s fist lands (the module's note): on a player on foot first, then the first thing
    /// along the look within `PUNCH_REACH`. What it struck and the impulse given, if anything.
    pub(crate) fn punch_lands(&mut self, k: usize, eye: Vec3, look: Vec3) -> Option<(BodyId, f32)> {
        let by = self.players[k].id;
        let ray = oxijolt::RayCast::new(v3(eye), (look * PUNCH_REACH).into());
        let hit = self.tool_ray(k, &ray);
        let upto = hit.as_ref().map_or(1.0, |h| h.fraction);
        if let Some((j, _, at, _)) = self.round_meets_player(k, eye, look * PUNCH_REACH, upto) {
            let j_impulse = fist_impulse(PLAYER_MASS);
            // (pushed over their own mass, along the ground, as long as their footing takes to stop
            // it; a seat holds you)
            if self.players[j].mode == Mode::Walk {
                let push = look.with_y(0.0).normalize_or(look) * (j_impulse / PLAYER_MASS);
                self.players[j].bare.knock += push;
            }
            let who = self.players[j].id;
            println!("play: player {by} punched player {who} ({j_impulse:.1} N·s)");
            self.event(
                "punch",
                at,
                json!({"by": by, "player": who, "what": "player"}),
            );
            return None;
        }
        let Some(h) = hit else {
            self.event(
                "punch",
                eye + look * PUNCH_REACH,
                json!({"by": by, "what": "air"}),
            );
            return None;
        };
        let at = eye + look * PUNCH_REACH * h.fraction;
        let dynamic = self
            .world
            .body(h.body)
            .is_ok_and(|b| b.motion_type() == MotionType::Dynamic);
        // (what it meets: a zombie's or a body's part by its own mass, a car by its whole)
        let mass = if dynamic {
            self.struck_mass(h.body)
        } else {
            f32::INFINITY
        };
        let impulse = fist_impulse(mass);
        let what = if self.zombie_of(h.body).is_some() {
            "zombie"
        } else if !dynamic {
            "wall"
        } else if self.vehicle_of(h.body).is_some() {
            "car"
        } else {
            "thing"
        };
        if dynamic {
            self.tidy.hit(h.body);
            self.knock(h.body, at, look * impulse);
            println!("play: player {by} punched a {what} ({impulse:.1} N·s)");
        }
        self.event("punch", at, json!({"by": by, "what": what}));
        Some((h.body, if dynamic { impulse } else { 0.0 }))
    }

    /// The grab held past a tap (the module's note): what the look meets within `HAND_REACH`.
    fn bare_grab(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let ray = oxijolt::RayCast::new(v3(eye), (look * HAND_REACH).into());
        let hit = self.tool_ray(k, &ray);
        let upto = hit.as_ref().map_or(1.0, |h| h.fraction);
        // someone seated, by their body as it is drawn (an arm, a shoulder through the open door
        // or a gone window: the glass and the car's body keep the hand out), held by their seat's
        // body at that point
        if let Some((j, s, at, _)) = self.round_meets_player(k, eye, look * HAND_REACH, upto)
            && let Some((car, seat)) = self.seat_of_player(j)
            && let Some(body) = self.seat_body(car, seat)
        {
            self.hand_takes(k, body, at, (s * HAND_REACH).max(GRAB_NEAR), true);
            return;
        }
        let Some(hit) = hit else {
            return;
        };
        let body = hit.body;
        let dynamic = self
            .world
            .body(body)
            .is_ok_and(|b| b.motion_type() == MotionType::Dynamic);
        if !dynamic {
            return;
        }
        let at = eye + look * hit.distance;
        let most = self.settings.get(settings::K::HandMost);
        // (a body's part, someone in a seat, anything heavier than the hands carry: by the point)
        let point = self.zombie_of(body).is_some()
            || self.in_pieces(body)
            || self.occupant_of_body(body).is_some()
            || self.lift_mass(body) > most;
        self.hand_takes(k, body, at, hit.distance, point);
    }

    /// Player `k`'s hand takes `body` at `at`, `d` m from their eyes, by its point or (a light thing)
    /// to carry by its middle.
    fn hand_takes(&mut self, k: usize, body: BodyId, at: Vec3, d: f32, point: bool) {
        let p = &mut self.players[k];
        p.held = Some(body);
        p.bare.point = point;
        p.bare.pulling = 0;
        p.bare.strain = 0.0;
        // (by its point, brought to an arm's length and a little: `GRAB_HOLD`)
        p.hold = d.clamp(GRAB_NEAR, GRAB_HOLD);
        p.pinch = pose(&self.world, body).map_or(Vec3::ZERO, |(c, r)| r.inverse() * (at - c));
        let by = p.id;
        self.event("hand_grab", at, json!({"by": by}));
    }

    /// The body that stands for whoever sits in seat `seat` of `car` (a Jolt car's seat body, or a
    /// body left in it).
    pub(crate) fn seat_body(&self, car: Car, seat: Option<usize>) -> Option<BodyId> {
        if let Some(b) = self.seated_body(car, seat) {
            return Some(b);
        }
        match (car, seat) {
            (Car::Jolt(slot), None) => self.vehs.get(slot)?.seat.as_ref().map(|s| s.body),
            (car, Some(n)) => self
                .riders
                .iter()
                .find(|r| r.car == car && r.n == n)
                .and_then(|r| r.seat.as_ref().map(|s| s.body)),
            _ => None,
        }
    }

    /// Whether `body` is a part of the dead or of a severed piece lying about.
    fn in_pieces(&self, body: BodyId) -> bool {
        self.pieces.iter().any(|p| p.parts.contains(&body))
    }

    /// A light thing carried by its middle at `HAND_HOLD`, as the hands always carried (a servo as
    /// strong as a person, `HAND_FORCE`, let go past `HAND_SNAG`).
    fn carry_middle(&mut self, k: usize, held: BodyId, eye: Vec3, look: Vec3) {
        let Ok(b) = self.world.body(held) else {
            self.players[k].held = None;
            return;
        };
        let (pos, vel, spin) = (
            Vec3::from(b.position()),
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        let mass = self.lift_mass(held);
        let _ = std::mem::take(&mut self.players[k].input.reel);
        let target = eye + look * HAND_HOLD;
        if pos.distance(target) > HAND_SNAG + HAND_HOLD {
            self.players[k].held = None;
            return;
        }
        let want = ((target - pos) * 12.0).clamp_length_max(10.0);
        let impulse =
            ((want - vel) * mass + Vec3::Y * GRAVITY * mass * DT).clamp_length_max(HAND_FORCE * DT);
        if let Ok(mut bm) = self.world.body_mut(held) {
            bm.activate();
            let _ = bm.add_impulse(impulse.into());
            let _ = bm.set_angular_velocity((spin * 0.85).into());
        }
    }

    /// The grab's hold by its point (the module's note): the point sped toward the hand's place at
    /// the reach it was caught, its weight there carried, within `GRAB_FORCE`; and pulling the one
    /// in a seat out.
    fn hold_point(&mut self, k: usize, held: BodyId, eye: Vec3, look: Vec3) {
        let Some((pos, rot)) = pose(&self.world, held) else {
            self.players[k].held = None;
            self.players[k].bare.point = false;
            return;
        };
        let Ok(b) = self.world.body(held) else {
            return;
        };
        let (vel, spin, mass) = (
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
            b.mass().unwrap_or(1.0),
        );
        let _ = std::mem::take(&mut self.players[k].input.reel);
        let (hold, pinch) = (self.players[k].hold, self.players[k].pinch);
        let r = rot * pinch;
        let point = pos + r;
        let target = eye + look * hold;
        let gap = target - point;
        if gap.length() > HAND_SNAG {
            // (torn free: it fell too far behind the hand)
            let by = self.players[k].id;
            self.players[k].held = None;
            self.players[k].bare.point = false;
            self.event("hand_tore", point, json!({"by": by}));
            return;
        }
        let point_vel = vel + spin.cross(r);
        let hand_vel = self.players[k].went;
        let (stiff, damp) = (
            GRAB_STIFF.min(0.5 * mass / (DT * DT)),
            GRAB_DAMP.min(0.5 * mass / DT),
        );
        let asked = (gap * stiff + (hand_vel - point_vel) * damp + Vec3::Y * GRAVITY * mass) * DT;
        let impulse = asked.clamp_length_max(GRAB_FORCE * DT);
        // (at the point it holds; one Jolt would refuse for its spin goes to the middle with as much
        // of its turn as Jolt takes, as a round's push does, `gmat::push`)
        if let Ok(mut bm) = self.world.body_mut(held) {
            bm.activate();
        }
        gmat::push::push_at(&mut self.world, held, impulse, point);
        // (how hard it pulls, for your pace: eased over a fifth of a second)
        let used = (asked.length() / (GRAB_FORCE * DT)).min(1.0);
        let b = &mut self.players[k].bare;
        b.strain += (used - b.strain) * (DT * 5.0).min(1.0);
        // someone in a seat, pulled away from
        if let Some((car, seat)) = self.occupant_of_body(held) {
            let p = &mut self.players[k];
            p.bare.pulling = if gap.length() >= PULL_GAP {
                p.bare.pulling + 1
            } else {
                0
            };
            if p.bare.pulling >= PULL_TICKS {
                p.bare.pulling = 0;
                let by = p.id;
                self.pull_out_of_seat(car, seat, Some(by));
            }
        }
    }

    // ------------------------------------------------------------ who sits where (D-172)

    /// Who or what is in seat `seat` (none: the driver's) of `car`.
    pub(crate) fn seat_occupant(&self, car: Car, seat: Option<usize>) -> Option<Occupant> {
        if let Some(b) = self.seated_body(car, seat) {
            return Some(Occupant::Body(b));
        }
        match (car, seat) {
            (Car::Jolt(slot), None) => {
                let v = self.vehs.get(slot)?;
                if let Some(id) = v.driver {
                    return Some(Occupant::Player(id));
                }
                self.robots
                    .in_seat(slot)
                    .filter(|&i| self.robots.list[i].present)
                    .map(Occupant::Robot)
            }
            (Car::Beam(c), None) => self.beams.get(c)?.driver.map(Occupant::Player),
            (car, Some(n)) => self
                .riders
                .iter()
                .find(|r| r.car == car && r.n == n)
                .map(|r| Occupant::Player(r.id)),
        }
    }

    /// Whether E may put someone in seat `seat` of `car`: nobody and no body in it. A robot driver
    /// still gives way to E (D-154; D-172 notes it, until the robots have bodies).
    pub(crate) fn seat_free(&self, car: Car, seat: Option<usize>) -> bool {
        matches!(
            self.seat_occupant(car, seat),
            None | Some(Occupant::Robot(_))
        )
    }

    /// The seat `body` stands for, if it is someone's or something's in a seat: a driver's or a
    /// passenger's seat body, or a body left in a seat.
    pub(crate) fn occupant_of_body(&self, body: BodyId) -> Option<(Car, Option<usize>)> {
        if let Some(s) = self.seat_of_body(body) {
            return Some(s);
        }
        if let Some(slot) = self
            .vehs
            .iter()
            .position(|v| v.seat.as_ref().is_some_and(|s| s.body == body))
        {
            return Some((Car::Jolt(slot), None));
        }
        self.riders
            .iter()
            .find(|r| r.seat.as_ref().is_some_and(|s| s.body == body))
            .map(|r| (r.car, Some(r.n)))
    }

    /// Whoever or whatever is in seat `seat` of `car` pulled out of it (a hand that pulled, or the
    /// gravity wand): a player's seat's weld gone and they thrown from it as a crash throws them;
    /// a body left there let go of it. The body now free, for what pulled to go on holding.
    pub(crate) fn pull_out_of_seat(
        &mut self,
        car: Car,
        seat: Option<usize>,
        by: Option<u32>,
    ) -> Option<BodyId> {
        let freed = match self.seat_occupant(car, seat)? {
            Occupant::Body(b) => {
                self.free_seated_body(car, seat, b);
                b
            }
            // (drawn only: nothing to take hold of)
            Occupant::Robot(_) => return None,
            Occupant::Player(id) => {
                let j = self.players.iter().position(|p| p.id == id)?;
                let (body, obj) = match (car, seat) {
                    (Car::Jolt(slot), None) => {
                        let s = self.vehs[slot].seat.take()?;
                        let _ = self.world.remove_constraint(s.weld);
                        // (as `unseat` and `check_seat` leave it: the throttle shut, the siren
                        // off, the engine and gear as they were, nobody's inputs)
                        let v = &mut self.vehs[slot];
                        v.built.cruise = None;
                        v.siren = false;
                        v.driver = None;
                        v.ign.parked = false;
                        self.left_rolling(slot);
                        let v = &mut self.vehs[slot];
                        v.built.set_input(&mut self.world, DriverInput::default());
                        self.heli_left(slot, by);
                        (s.body, s.obj)
                    }
                    (Car::Jolt(_), Some(_)) => {
                        let r = self.riders.iter().position(|r| r.id == id)?;
                        let s = self.riders[r].seat.as_ref()?;
                        let (body, obj, weld) = (s.body, s.obj, s.weld);
                        let _ = self.world.remove_constraint(weld);
                        self.riders.remove(r);
                        (body, obj)
                    }
                    // (a beam car's seat is posed, no body: as before)
                    (Car::Beam(_), _) => return None,
                };
                self.players[j].mode = Mode::Thrown {
                    obj,
                    body,
                    still: 0.0,
                    t: 0.0,
                };
                if let Ok(mut b) = self.world.body_mut(body) {
                    b.activate();
                }
                println!("play: player {id} pulled out of a seat by {by:?}");
                body
            }
        };
        let at = self.body_at(freed);
        self.event("pulled_out", at, json!({"by": by}));
        Some(freed)
    }

    // ------------------------------------------------- D-171: a body left in its seat
    // The crash rules (D-171, `crash.rs`) keep a dead body in its seat; these three read and free
    // their record of the seated dead.

    /// The body left in seat `seat` (none: the driver's) of `car`, if one is (D-171's
    /// `dead_in_seat`).
    fn seated_body(&self, car: Car, seat: Option<usize>) -> Option<BodyId> {
        self.dead_in_seat(car, seat)
    }

    /// The seat a body left in a seat sits in (D-171's `seat_of_dead`).
    fn seat_of_body(&self, body: BodyId) -> Option<(Car, Option<usize>)> {
        self.seat_of_dead(body)
    }

    /// The body left in seat `seat` of `car` let go of it, free for what pulled it out to hold
    /// (D-171's `body_out_of_seat`: the seat free, a body in the car until clear of it).
    fn free_seated_body(&mut self, _car: Car, _seat: Option<usize>, body: BodyId) {
        let _ = self.body_out_of_seat(body);
    }
}

impl Game {
    /// 1 pressed again with slot 1 out (D-66's turn round the guns carried, the bare hands now in
    /// it, D-172): from a gun to the next one carried, from the last of them to the hands (the gun
    /// slung), from the hands to the first gun slung.
    pub(crate) fn swap_on_one(&mut self, k: usize) {
        let tick = self.tick;
        let p = &mut self.players[k];
        let total = usize::from(p.gun.is_some()) + p.arms.slung.len();
        if total == 0 {
            return;
        }
        match p.gun.take() {
            Some(held) if p.arms.shown.max(1) >= total => {
                // to the hands: the gun slung last, so the turn starts again from the first
                p.arms.slung.push(held);
                p.arms.shown = 0;
            }
            Some(held) => {
                p.arms.slung.push(held);
                p.gun = Some(p.arms.slung.remove(0));
                p.arms.shown = p.arms.shown.max(1) + 1;
            }
            None => {
                p.gun = Some(p.arms.slung.remove(0));
                p.arms.shown = 1;
                // (what the hands held let go)
                p.held = None;
                p.bare = Bare::default();
            }
        }
        p.reload_at = 0;
        p.arms.pump_at = 0;
        p.arms.loading = false;
        p.fire_at = p.fire_at.max(tick + guns::SWAP_TICKS);
        let at = self.hand_eye(k).unwrap_or(Vec3::ZERO);
        let news = self.gun_news(k);
        self.event("gun", at, news);
    }
}

impl Game {
    /// The seat player `j` sits in, if a seat with a body of its own (a Jolt car's driver's or
    /// passenger's: none the driver's).
    pub(crate) fn seat_of_player(&self, j: usize) -> Option<(Car, Option<usize>)> {
        let p = self.players.get(j)?;
        match p.mode {
            Mode::Drive { veh } => self
                .vehs
                .get(veh)?
                .seat
                .as_ref()
                .map(|_| (Car::Jolt(veh), None)),
            Mode::Ride {
                car: car @ Car::Jolt(_),
            } => self
                .riders
                .iter()
                .find(|r| r.id == p.id && r.seat.is_some())
                .map(|r| (car, Some(r.n))),
            _ => None,
        }
    }
}

impl Game {
    /// Each tick, after the players' pushes on each other and before anyone walks: a punch's push on
    /// each player on foot added to their walk for this tick, then worked off by their footing.
    pub(crate) fn punch_pushes(&mut self) {
        let footing = self.settings.get(settings::K::Footing);
        for p in &mut self.players {
            let v = p.bare.knock;
            if v == Vec3::ZERO {
                continue;
            }
            if p.mode != Mode::Walk {
                p.bare.knock = Vec3::ZERO;
                continue;
            }
            p.shove += v;
            let left = (v.length() - footing * DT).max(0.0);
            p.bare.knock = v.normalize_or_zero() * left;
        }
    }
}

impl Game {
    /// For pictures (D-172), `PLAY_HANDS_DEMO=zombie|body|car|driver`: two seconds after the first
    /// player joins (ten for the zombie), before them as they stand (facing -z): a zombie 7 m ahead
    /// coming at them; a
    /// zombie dead 1.8 m ahead; the lot's sedan beside them, facing back past them, its driver's door at their right hand
    /// (`car`), and with a player of the server's own at its wheel (`driver`).
    pub(crate) fn hands_demo(&mut self) {
        let Ok(what) = std::env::var("PLAY_HANDS_DEMO") else {
            return;
        };
        // (a zombie's meshes are sent with the welcome, so one is made, dead and far off, before
        // anyone joins: one made after would be drawn by nobody already in)
        if self.tick == 1 && matches!(what.as_str(), "zombie" | "body") {
            let s = self.city.start;
            let far = Vec3::new(s[0], 0.0, s[2]) + Vec3::new(0.0, 0.0, -80.0);
            let far = far.with_y(self.floor_at(far.x, far.z, 2.0) + 0.05);
            if self.spawn_zombie_of(0, far, 0.0).is_ok() {
                let z = self.zombies.len() - 1;
                if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                    r.stop_motors();
                }
                self.zombies[z].brain = None;
            }
        }
        if self.doors.demo_done || self.players.is_empty() {
            return;
        }
        let first = *self.doors.demo_from.get_or_insert(self.tick);
        // (the page in and drawing first: its own loading takes a few seconds)
        let wait = if what == "zombie" { 600 } else { 120 };
        if self.tick < first + wait {
            return;
        }
        self.doors.demo_done = true;
        let Some(at) = self.players[0]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
        else {
            return;
        };
        let floor = |g: &Game, p: Vec3| p.with_y(g.floor_at(p.x, p.z, p.y + 2.0) + 0.05);
        match what.as_str() {
            "zombie" => {
                let p = floor(self, at - Vec3::Z * 7.0);
                let _ = self.spawn_zombie_of(0, p, 0.0);
                println!("play: the hands demo: a zombie at {p:.2?}");
            }
            "body" => {
                let p = floor(self, at - Vec3::Z * 1.8);
                if self.spawn_zombie_of(0, p, 0.0).is_ok() {
                    let z = self.zombies.len() - 1;
                    if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                        r.stop_motors();
                    }
                    self.zombies[z].brain = None;
                    self.zombies[z].settle = 0;
                    let chest = self.zombies[z].body.parts[h::CHEST];
                    if let Some((c, _)) = pose(&self.world, chest) {
                        self.knock(chest, c, Vec3::new(0.0, 0.0, -30.0));
                    }
                }
                println!("play: the hands demo: a zombie dead at {p:.2?}");
            }
            "car" | "driver" => {
                let Some(slot) = self.vehs.iter().position(|v| v.model == "sedan") else {
                    return;
                };
                let group = self.vehs[slot].group;
                let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path("sedan")))
                else {
                    return;
                };
                tune(&mut file);
                self.despawn_vehicle(slot);
                let p = floor(self, at + Vec3::new(2.2, 0.0, 0.6));
                if self
                    .spawn_vehicle("sedan", file, group, p, 180.0, false, None)
                    .is_err()
                {
                    return;
                }
                println!("play: the hands demo: the sedan at {p:.2?}, slot {slot}");
                if what == "driver" {
                    let (tx, rx) = mpsc::channel();
                    std::mem::forget(rx);
                    let id = self.join(tx);
                    self.set_name(id, "driver", None);
                    if let Some(k) = self.players.iter().position(|q| q.id == id)
                        && let Err(e) = self.enter_vehicle(k, slot)
                    {
                        eprintln!("play: the hands demo's driver: {e}");
                    }
                }
            }
            _ => {}
        }
    }
}
