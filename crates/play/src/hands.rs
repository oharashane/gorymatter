//! Bare hands on 1 (D-172; the owner, 2026-11-14: "first-person hands on the default tool 1,
//! swaying when moving, faster when running"). The hands are what 1 holds with no gun out (D-22,
//! D-66); with the one gun carried (D-174), 1 again goes between it and the hands (`swap_on_one`).
//! Each mouse button is its own hand (D-172's addition; the owner, 2026-11-15: "left hand is left
//! click, right hand right click. quick click is a punch/jab, hold for grabbing. grab a zombie with
//! one hand and punch with the other hand"), each worked on its own (`Hand`).
//!
//! - **A jab**, a button tapped (let go within the gravity wand's `wand::TAP`, as its tap is told
//!   from its hold): that hand's fist goes out from its shoulder toward where your look meets
//!   something within `PUNCH_REACH` of your eyes, and lands `PUNCH_LAND` ticks after the button is
//!   let go. What it lands on takes an impulse at the point struck along the fist's way: the fist
//!   and forearm (`FIST_MASS`, the body behind them) at `FIST_SPEED` meeting what it strikes and
//!   stopping with it, two bodies meeting without a bounce, so a light thing takes nearly all of the
//!   fist's momentum and a heavy one nearly none (`fist_impulse`): a zombie's part as much as its own
//!   mass takes, a car its whole mass's share (nothing it would feel; a punch dents nothing), the
//!   world nothing. Nothing is decided for a zombie: its own balance keeps it up or loses it (D-03).
//!   A player on foot struck is pushed by it over their `PLAYER_MASS` along the ground, worked off by
//!   their footing (`punch_pushes`), hurt by nothing and credited to nobody (a little PvP, not
//!   rewarded). Each hand one jab at a time, `PUNCH_TICKS` out and back.
//! - **The grab**, a button held past the tap: that hand takes what your look meets within
//!   `HAND_REACH`. A light thing (up to half the world's `hand_most`, a crate, a gun or a wand lying
//!   there) is carried by its middle, as the hands always carried, with half their strength
//!   (`CARRY_SHARE` of `HAND_FORCE`); both hands on it, with all of it. The rest (a zombie's or a
//!   dead body's part, a severed piece, someone in a seat by their body as it is drawn, anything
//!   heavier) is held by the point the hand caught, as the gravity wand holds by its point (D-62) but
//!   short and weak: a spring (`GRAB_STIFF`, `GRAB_DAMP`) from the hand's place (`HAND_SPREAD` to its
//!   side, at the reach it was caught but no further than `GRAB_HOLD`) to that point, with one arm's
//!   strength, `GRAB_FORCE` at most, its own weight at that point carried within it: a limb comes up,
//!   a body drags with its feet down, a car does not move. Two hands on it pull with twice that.
//!   Walk and it comes with you, slowing you as it pulls (`DRAG_PACE`); let go and it falls. It tears
//!   free when it falls `HAND_SNAG` behind the hand. Players on foot are not taken.
//! - **The throw** (the owner: "but if you hold with both hands, then when you let go (any hand,
//!   which ever first) it yeets them (not that far, grav wand is further)"): both hands on one thing
//!   (one body, or parts of one zombie, one of the dead, one severed piece), the first button let go
//!   throws it with both arms (`throw_with_both`): `THROW_WORK` into its whole mass, at most
//!   `THROW_FASTEST`, and the other hand lets go with it. The right button's old throw (2026-10-31)
//!   is gone.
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
/// One hand's grab at its most (N): your strength in one arm, the weight of what it holds at the
/// point included; both hands on one thing pull with twice it. Chosen by measure (D-172's addition,
/// play's `the_grab_holds_with_your_strength` with `HANDS_GRAB`): a dead zombie (82 kg) taken by its
/// forearm in one hand and walked back from for 3 s came 0.21 m at 300 N (the arm straightened, the
/// body did not slide), 0.61 m at 350, 1.11 m at 400; in both hands 3.89 m at 700 and at 800.
pub(crate) const GRAB_FORCE: f32 = 350.0;
/// One hand's grab (`GRAB_FORCE`; a measure may try another by `HANDS_GRAB`, tests only).
fn grab_force() -> f32 {
    #[cfg(test)]
    if let Some(f) = std::env::var("HANDS_GRAB")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return f;
    }
    GRAB_FORCE
}
/// One hand carries a light thing by its middle with half of `HAND_FORCE`, and one up to half the
/// world's `hand_most`; both on it, as the hands always carried.
pub(crate) const CARRY_SHARE: f32 = 0.5;
/// Each hand holds this far to its own side of your look (m), so two on one thing hold it apart.
pub(crate) const HAND_SPREAD: f32 = 0.15;
/// The grab's hold by its point is a spring from the hand's place to the point it holds: this
/// stiff (N/m: 0.15 m apart it pulls with all of one hand's `GRAB_FORCE`), damped by
/// this (N·s/m of the point's speed against the hand's), each at most what the held body's own mass
/// takes in a tick without overshooting (a light part, a forearm, is not thrown about by it).
const GRAB_STIFF: f32 = 2400.0;
const GRAB_DAMP: f32 = 150.0;
/// The grab holds no nearer your eyes than this (m), and what it holds by its point no further than
/// `GRAB_HOLD` (an arm's length and a little: a body taken from the floor is drawn up to you).
const GRAB_NEAR: f32 = 0.6;
pub(crate) const GRAB_HOLD: f32 = 1.2;
/// Your pace while a hand's hold by its point is at its strength (`Hand::strain` 1): cut by this
/// share (a body dragged slows you; what you carry lightly does not).
pub(crate) const DRAG_PACE: f32 = 0.6;
/// And as what a hand holds by its point falls behind it, your arm holds you back (D-172's
/// addition: one hand too weak to drag a body at your pace does not tear free as you walk off, you
/// go no faster than it comes): your pace whole up to `LEASH_FROM` m between the hand's place and
/// the point, down to `LEASH_LEAST` of it at `LEASH_TO`.
const LEASH_FROM: f32 = 0.4;
const LEASH_TO: f32 = 1.1;
const LEASH_LEAST: f32 = 0.0;
/// Pulling the one in a seat out: the hand's place this far from the point it holds (m), for this
/// many ticks running.
pub(crate) const PULL_GAP: f32 = 0.25;
pub(crate) const PULL_TICKS: u32 = 15;
/// Both hands on one thing, one let go: it is thrown by both arms, the work they put into it over
/// their stroke (J) its speed, `sqrt(2 × THROW_WORK / its mass)`, at most a hand's speed
/// (`THROW_FASTEST`, m/s), along your look tipped up by `THROW_LIFT` (rad). The work is a strong
/// two-handed heave: a 10 kg medicine ball thrown two-handed at about 8 m/s is 320 J, a 7.26 kg shot
/// put at 14 m/s 711 J.
pub(crate) const THROW_WORK: f32 = 400.0;
pub(crate) const THROW_FASTEST: f32 = 9.0;
pub(crate) const THROW_LIFT: f32 = 0.25;
/// A jab starts from its hand's shoulder: this far to its side of your eyes and this far below (m).
const SHOULDER: [f32; 2] = [0.18, 0.22];

/// One hand between ticks (D-172's addition: each mouse button its own hand, the left the left).
#[derive(Default, Clone, Copy)]
pub(crate) struct Hand {
    /// The tick its button went down (none: up), whether it has grabbed since, its button's clicks
    /// seen, and whether a throw let go of what it held while its button was still down (nothing
    /// taken until the button is let go).
    pub(crate) down: Option<u64>,
    pub(crate) grabbed: bool,
    pub(crate) clicks: u32,
    pub(crate) latched: bool,
    /// What it holds, the point it caught in that thing's own frame, how far from your eyes it
    /// holds, and whether by that point (else a light thing carried by its middle).
    pub(crate) held: Option<BodyId>,
    pub(crate) pinch: Vec3,
    pub(crate) hold: f32,
    pub(crate) point: bool,
    /// Ticks it has pulled the one it holds in a seat away from them; how much of its strength its
    /// hold by its point is using (0 to 1, eased).
    pub(crate) pulling: u32,
    pub(crate) strain: f32,
    /// How far the point it holds is from its place, last tick (m).
    pub(crate) gap: f32,
    /// A jab: the tick its button was let go, until it is back; whether it has landed.
    pub(crate) punch: Option<u64>,
    pub(crate) landed: bool,
}

/// A player's bare hands between ticks: the left (0) and the right (1).
#[derive(Default, Clone, Copy)]
pub(crate) struct Bare {
    pub(crate) hands: [Hand; 2],
    /// A punch's push on you (m/s along the ground), worked off by your footing (the world's
    /// `footing`, D-111) and added to your walk meanwhile (`punch_pushes`).
    pub(crate) knock: Vec3,
    /// What `Player::held` was set to last (the left hand's hold, else the right's): the rest of
    /// the game lets go of a thing, or moves a hold onto another, through that.
    pub(crate) shown: Option<BodyId>,
    /// Seated, how far up from their lean they sit to punch (0 leant back as the car sits them, 1
    /// sat up: `seats::sat_up`), rising while a punch is out and easing back after (carscale, the
    /// coordinator for the owner: the seated driver sits up to punch the windscreen, the body really
    /// moving, the reach from where the eyes then are).
    pub(crate) up: f32,
}

/// Ticks to sit up for a punch (its fist lands `PUNCH_LAND` ticks on: up by then, the eyes the
/// landing is measured from among them), and to settle back after.
const SIT_UP_TICKS: f32 = 4.0;
const SIT_BACK_TICKS: f32 = 18.0;

impl Bare {
    /// Your pace's share while the hands hold by their points (`DRAG_PACE`, the leash): the least
    /// either hand leaves you; 1 holding nothing so.
    pub(crate) fn pace(&self) -> f32 {
        self.hands
            .iter()
            .filter(|h| h.held.is_some() && h.point)
            .map(|h| {
                let leash = 1.0
                    - (1.0 - LEASH_LEAST)
                        * ((h.gap - LEASH_FROM) / (LEASH_TO - LEASH_FROM)).clamp(0.0, 1.0);
                (1.0 - DRAG_PACE * h.strain).min(leash)
            })
            .fold(1.0, f32::min)
    }

    /// A hand holding `from` holds `to` now, by its middle's point (D-171: a seat body become its
    /// dead's chest); `to` none, let go of.
    pub(crate) fn moved(&mut self, from: BodyId, to: Option<BodyId>) {
        for h in self.hands.iter_mut().filter(|h| h.held == Some(from)) {
            match to {
                Some(b) => {
                    h.held = Some(b);
                    h.pinch = Vec3::ZERO;
                }
                None => h.let_go(),
            }
        }
    }
}

impl Hand {
    fn let_go(&mut self) {
        self.held = None;
        self.point = false;
        self.pulling = 0;
        self.strain = 0.0;
        self.gap = 0.0;
    }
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
    /// Player `k`'s bare hands this tick (the eye at `eye` looking along `look`): each mouse button
    /// its own hand, the left the left (D-172's addition): a tap jabs with it, held it grabs with it;
    /// both on one thing, the first let go throws it.
    pub(crate) fn bare_hands(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let input = self.players[k].input;
        let tick = self.tick;
        // (seated, sat up while a punch is out, back after)
        {
            let b = &mut self.players[k].bare;
            b.up = if b.hands.iter().any(|h| h.punch.is_some()) {
                (b.up + 1.0 / SIT_UP_TICKS).min(1.0)
            } else {
                (b.up - 1.0 / SIT_BACK_TICKS).max(0.0)
            };
        }
        // (the right button's old throw is gone, D-172's addition; its clicks are seen, so nothing
        // waits to go off in another hand)
        self.players[k].thrown = input.throws;
        self.players[k].released = None;
        self.players[k].hand.clicks = input.clicks;
        // what the rest of the game did to what the hands hold (`Bare::shown`), and what is gone
        let (ext, shown) = (self.players[k].held, self.players[k].bare.shown);
        if ext != shown
            && let Some(was) = shown
        {
            self.players[k].bare.moved(was, ext);
        }
        for s in 0..2 {
            if let Some(b) = self.players[k].bare.hands[s].held
                && pose(&self.world, b).is_none()
            {
                self.players[k].bare.hands[s].let_go();
            }
        }
        // both hands on one thing, one let go: thrown with both
        let [l, r] = self.players[k].bare.hands;
        if let (Some(a), Some(b)) = (l.held, r.held)
            && self.same_thing(a, b)
            && (!input.grab || !input.rgrab)
        {
            self.throw_with_both(k, look);
        }
        let buttons = [(input.grab, input.clicks), (input.rgrab, input.rclicks)];
        for (s, (down, clicks)) in buttons.into_iter().enumerate() {
            let h = &mut self.players[k].bare.hands[s];
            let click = clicks != h.clicks;
            h.clicks = clicks;
            if down {
                if h.down.is_none() {
                    h.down = Some(tick);
                    h.grabbed = false;
                }
                let due = h.down.is_some_and(|d| tick >= d + wand::TAP);
                if due && !h.grabbed && !h.latched && h.held.is_none() {
                    h.grabbed = true;
                    self.bare_grab(k, s, eye, look);
                }
            } else {
                let tap = match h.down.take() {
                    Some(d) => tick.saturating_sub(d) <= wand::TAP && !h.grabbed,
                    // (pressed and let go between two inputs)
                    None => click,
                };
                if tap && !h.latched && h.held.is_none() && h.punch.is_none() {
                    h.punch = Some(tick);
                    h.landed = false;
                }
                h.latched = false;
                h.grabbed = false;
                h.let_go();
            }
        }
        let _ = std::mem::take(&mut self.players[k].input.reel);
        for s in 0..2 {
            self.punch_tick(k, s, eye, look);
            let h = self.players[k].bare.hands[s];
            match h.held {
                Some(held) if h.point => self.hold_point(k, s, held, eye, look),
                Some(held) => self.carry_middle(k, s, held, eye, look),
                None => {}
            }
        }
        // (for the rest of the game: what the left hand holds, else the right)
        let [l, r] = self.players[k].bare.hands;
        let shown = l.held.or(r.held);
        self.players[k].held = shown;
        self.players[k].bare.shown = shown;
    }

    /// Whether bodies `a` and `b` are one thing to throw: the same body, or parts of one zombie, one
    /// of the dead or one severed piece.
    fn same_thing(&self, a: BodyId, b: BodyId) -> bool {
        a == b || self.thing_parts(a).contains(&b)
    }

    /// The bodies that go together with `body` when it is thrown: a zombie's, a dead body's or a
    /// severed piece's parts, else itself.
    fn thing_parts(&self, body: BodyId) -> Vec<BodyId> {
        if let Some(z) = self.zombie_of(body) {
            return self.zombies[z].body.parts.clone();
        }
        if let Some(c) = self.corpses.iter().find(|c| c.parts.contains(&body)) {
            return c.parts.clone();
        }
        if let Some(p) = self.pieces.iter().find(|p| p.parts.contains(&body)) {
            return p.parts.clone();
        }
        vec![body]
    }

    /// Both of player `k`'s hands on one thing, one let go (D-172's addition: "if you hold with both
    /// hands, then when you let go (any hand, which ever first) it yeets them"): thrown along `look`
    /// tipped up by `THROW_LIFT`, at the speed both arms' `THROW_WORK` gives its whole mass (at most
    /// `THROW_FASTEST`), every part of it at that velocity; a live zombie limp a moment, as the
    /// gravity wand's fling leaves one (`pulse::STUN`). Both hands let go; one whose button is still
    /// down takes nothing until it is let go. The speed given, m/s.
    pub(crate) fn throw_with_both(&mut self, k: usize, look: Vec3) -> f32 {
        let Some(body) = self.players[k].bare.hands[0].held else {
            return 0.0;
        };
        let parts = self.thing_parts(body);
        let mass: f32 = if parts.len() > 1 {
            parts
                .iter()
                .filter_map(|&b| self.world.body(b).ok().and_then(|b| b.mass()))
                .sum()
        } else {
            self.lift_mass(body)
        };
        let speed = (2.0 * THROW_WORK / mass.max(1.0)).sqrt().min(THROW_FASTEST);
        let flat = look.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let pitch = (look.y.clamp(-1.0, 1.0).asin() + THROW_LIFT).min(1.4);
        let way = flat * pitch.cos() + Vec3::Y * pitch.sin();
        if let Some(z) = self.zombie_of(body) {
            self.stun_zombie(z, crate::pulse::STUN);
        }
        let tick = self.tick;
        for &b in &parts {
            if let Ok(mut bm) = self.world.body_mut(b) {
                let (m, v) = (bm.mass().unwrap_or(1.0), Vec3::from(bm.linear_velocity()));
                bm.activate();
                let _ = bm.add_impulse(((way * speed - v) * m).into());
            }
            self.launched.insert(b, tick);
        }
        let input = self.players[k].input;
        let p = &mut self.players[k];
        for (s, down) in [input.grab, input.rgrab].into_iter().enumerate() {
            p.bare.hands[s].let_go();
            p.bare.hands[s].latched = down;
        }
        let by = p.id;
        let at = self.body_at(body);
        // (a thing thrown at a robot is an attack, D-191)
        self.police_thrown(body, by);
        self.event(
            "throw",
            at,
            json!({"by": by, "hard": true, "beam": false, "hands": 2, "speed": speed, "kg": mass}),
        );
        println!(
            "play: player {by} threw a thing of {mass:.0} kg with both hands at {speed:.2} m/s"
        );
        speed
    }

    /// Player `k`'s hand `s`'s jab this tick: it lands `PUNCH_LAND` ticks on, and is back
    /// `PUNCH_TICKS` on.
    fn punch_tick(&mut self, k: usize, s: usize, eye: Vec3, look: Vec3) {
        let Some(from) = self.players[k].bare.hands[s].punch else {
            return;
        };
        if !self.players[k].bare.hands[s].landed && self.tick >= from + PUNCH_LAND {
            self.players[k].bare.hands[s].landed = true;
            self.punch_lands(k, s, eye, look);
        }
        if self.tick >= from + PUNCH_TICKS {
            self.players[k].bare.hands[s].punch = None;
        }
    }

    /// Where player `k`'s hand `s` jabs from (its shoulder: to its side of the eyes and below), and
    /// along what: toward where the eyes' look meets something within `PUNCH_REACH` (else the look's
    /// end there), on a little past it.
    fn jab_line(&self, k: usize, s: usize, eye: Vec3, look: Vec3) -> (Vec3, Vec3) {
        let yaw = self.players[k].input.yaw;
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let side = if s == 0 { -1.0 } else { 1.0 };
        // (stuck in a wreck's seat, a cramped jab from before the face: from the shoulder, as the
        // world's up has it, the right fist of a driver lying on their side met the door under the
        // window, D-196)
        let from = if self.is_stuck(k) {
            eye
        } else {
            eye + right * (side * SHOULDER[0]) - Vec3::Y * SHOULDER[1]
        };
        let ray = oxijolt::RayCast::new(v3(eye), (look * PUNCH_REACH).into());
        let d = self
            .tool_ray(k, &ray)
            .map_or(PUNCH_REACH, |h| h.fraction * PUNCH_REACH);
        let to = eye + look * d;
        let way = (to - from).normalize_or(look);
        (from, way * ((to - from).length() + 0.1))
    }

    /// Player `k`'s hand `s`'s fist lands (the module's note): from its shoulder toward where the
    /// look meets, on a player on foot first, then the first thing it meets. What it struck and the
    /// impulse given, if anything.
    pub(crate) fn punch_lands(
        &mut self,
        k: usize,
        s: usize,
        eye: Vec3,
        look: Vec3,
    ) -> Option<(BodyId, f32)> {
        let by = self.players[k].id;
        let (from, line) = self.jab_line(k, s, eye, look);
        let way = line.normalize_or(look);
        let ray = oxijolt::RayCast::new(v3(from), line.into());
        let hit = self.tool_ray(k, &ray);
        let upto = hit.as_ref().map_or(1.0, |h| h.fraction);
        let hand = if s == 0 { "left" } else { "right" };
        // (a web's strand in its way takes the fist's energy, D-184)
        self.fist_on_webs(from, from + line * upto, by);
        if let Some((j, _, at, _)) = self.round_meets_player(k, from, line, upto) {
            let j_impulse = fist_impulse(PLAYER_MASS);
            // (pushed over their own mass, along the ground, as long as their footing takes to stop
            // it; a seat holds you)
            if self.players[j].mode == Mode::Walk {
                let push = way.with_y(0.0).normalize_or(way) * (j_impulse / PLAYER_MASS);
                self.players[j].bare.knock += push;
            }
            let who = self.players[j].id;
            println!("play: player {by} punched player {who} ({j_impulse:.1} N·s)");
            self.event(
                "punch",
                at,
                json!({"by": by, "player": who, "what": "player", "hand": hand}),
            );
            return None;
        }
        let Some(h) = hit else {
            self.event(
                "punch",
                from + line,
                json!({"by": by, "what": "air", "hand": hand}),
            );
            return None;
        };
        let at = from + line * h.fraction;
        // (stuck in a wreck, a jab at its glass cracks it, D-196)
        if self.pry_fist(k, h.body, at) {
            self.event("punch", at, json!({"by": by, "what": "car", "hand": hand}));
            return Some((h.body, 0.0));
        }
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
        // (a black robot punched: it lets go of whoever it holds, and is provoked, D-189)
        if let Some((t, _)) = self.trooper_of(h.body) {
            self.robot_struck_by(t, by, "punched a robot");
        }
        // (the robots' fire dog punched: provoked, D-207)
        if let Some((d, _)) = self.dog_of(h.body) {
            self.dog_hit_by(d, by, at);
        }
        if dynamic {
            self.tidy.hit(h.body);
            self.knock(h.body, at, way * impulse);
            println!("play: player {by} punched a {what} with the {hand} ({impulse:.1} N·s)");
        }
        self.event("punch", at, json!({"by": by, "what": what, "hand": hand}));
        Some((h.body, if dynamic { impulse } else { 0.0 }))
    }

    /// Hand `s`'s grab held past a tap (the module's note): what the look meets within `HAND_REACH`.
    fn bare_grab(&mut self, k: usize, s: usize, eye: Vec3, look: Vec3) {
        let ray = oxijolt::RayCast::new(v3(eye), (look * HAND_REACH).into());
        let hit = self.tool_ray(k, &ray);
        let upto = hit.as_ref().map_or(1.0, |h| h.fraction);
        // someone seated, by their body as it is drawn (an arm, a shoulder through the open door
        // or a gone window: the glass and the car's body keep the hand out), held by their seat's
        // body at that point
        if let Some((j, d, at, _)) = self.round_meets_player(k, eye, look * HAND_REACH, upto)
            && let Some((car, seat)) = self.seat_of_player(j)
            && let Some(body) = self.seat_body(car, seat)
        {
            self.hand_takes(k, s, body, at, (d * HAND_REACH).max(GRAB_NEAR), true);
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
        let most = self.settings.get(settings::K::HandMost) * CARRY_SHARE;
        // (a body's part, someone in a seat, anything heavier than one hand carries: by the point)
        let point = self.zombie_of(body).is_some()
            || self.in_pieces(body)
            || self.corpses.iter().any(|c| c.parts.contains(&body))
            || self.occupant_of_body(body).is_some()
            || self.lift_mass(body) > most;
        self.hand_takes(k, s, body, at, hit.distance, point);
    }

    /// Player `k`'s hand `s` takes `body` at `at`, `d` m from their eyes, by its point or (a light
    /// thing) to carry by its middle.
    fn hand_takes(&mut self, k: usize, s: usize, body: BodyId, at: Vec3, d: f32, point: bool) {
        let pinch = pose(&self.world, body).map_or(Vec3::ZERO, |(c, r)| r.inverse() * (at - c));
        let p = &mut self.players[k];
        let h = &mut p.bare.hands[s];
        h.held = Some(body);
        h.point = point;
        h.pulling = 0;
        h.strain = 0.0;
        // (by its point, brought to an arm's length and a little: `GRAB_HOLD`)
        h.hold = d.clamp(GRAB_NEAR, GRAB_HOLD);
        h.pinch = pinch;
        let by = p.id;
        self.event(
            "hand_grab",
            at,
            json!({"by": by, "hand": if s == 0 { "left" } else { "right" }}),
        );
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

    /// Where player `k`'s hand `s` holds, `d` m out along `look` and `HAND_SPREAD` to its own side
    /// (on the look itself when both hands carry the same light thing).
    fn hand_place(&self, k: usize, s: usize, eye: Vec3, look: Vec3, d: f32) -> Vec3 {
        let [l, r] = self.players[k].bare.hands;
        let both_carry = l.held.is_some() && l.held == r.held && !l.point && !r.point;
        let yaw = self.players[k].input.yaw;
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let side = match (both_carry, s) {
            (true, _) => 0.0,
            (_, 0) => -1.0,
            _ => 1.0,
        };
        eye + look * d + right * (side * HAND_SPREAD)
    }

    /// A light thing carried by its middle at `HAND_HOLD` by hand `s`, as the hands always carried,
    /// with half their strength (`CARRY_SHARE` of `HAND_FORCE`), let go past `HAND_SNAG`.
    fn carry_middle(&mut self, k: usize, s: usize, held: BodyId, eye: Vec3, look: Vec3) {
        let Ok(b) = self.world.body(held) else {
            self.players[k].bare.hands[s].let_go();
            return;
        };
        let (pos, vel, spin) = (
            Vec3::from(b.position()),
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        let mass = self.lift_mass(held);
        // (a wheel being fitted is offered up to its hub, turned as the hub is, D-200)
        let fitting = self.fit_carry(k, held);
        let target = fitting.map_or_else(|| self.hand_place(k, s, eye, look, HAND_HOLD), |f| f.0);
        if pos.distance(target) > HAND_SNAG + HAND_HOLD {
            self.players[k].bare.hands[s].let_go();
            return;
        }
        let want = ((target - pos) * 12.0).clamp_length_max(10.0);
        let impulse = ((want - vel) * mass + Vec3::Y * GRAVITY * mass * DT)
            .clamp_length_max(HAND_FORCE * CARRY_SHARE * DT);
        let turn = match (fitting, pose(&self.world, held)) {
            (Some((_, to)), Some((_, now))) => {
                // (its axle brought to the hub's, either face out: a wheel goes on either way)
                let (a, b) = (now * Vec3::Y, to * Vec3::Y);
                let b = if a.dot(b) < 0.0 { -b } else { b };
                a.cross(b) * 6.0
            }
            _ => spin * 0.85,
        };
        if let Ok(mut bm) = self.world.body_mut(held) {
            bm.activate();
            let _ = bm.add_impulse(impulse.into());
            let _ = bm.set_angular_velocity(turn.into());
        }
    }

    /// Hand `s`'s hold by its point (the module's note): a spring from its place to the point,
    /// that body's weight there carried, within one hand's `GRAB_FORCE`; and pulling the one in a
    /// seat out.
    fn hold_point(&mut self, k: usize, s: usize, held: BodyId, eye: Vec3, look: Vec3) {
        let Some((pos, rot)) = pose(&self.world, held) else {
            self.players[k].bare.hands[s].let_go();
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
        let h = self.players[k].bare.hands[s];
        let r = rot * h.pinch;
        let point = pos + r;
        let target = self.hand_place(k, s, eye, look, h.hold);
        let gap = target - point;
        if gap.length() > HAND_SNAG {
            // (torn free: it fell too far behind the hand)
            let by = self.players[k].id;
            self.players[k].bare.hands[s].let_go();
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
        let impulse = asked.clamp_length_max(grab_force() * DT);
        // (at the point it holds; one Jolt would refuse for its spin goes to the middle with as much
        // of its turn as Jolt takes, as a round's push does, `gmat::push`)
        if let Ok(mut bm) = self.world.body_mut(held) {
            bm.activate();
        }
        gmat::push::push_at(&mut self.world, held, impulse, point);
        // (how hard it pulls, for your pace: eased over a fifth of a second)
        let used = (asked.length() / (grab_force() * DT)).min(1.0);
        let h = &mut self.players[k].bare.hands[s];
        h.strain += (used - h.strain) * (DT * 5.0).min(1.0);
        h.gap = gap.length();
        // someone in a seat, pulled away from
        if let Some((car, seat)) = self.occupant_of_body(held) {
            let h = &mut self.players[k].bare.hands[s];
            h.pulling = if gap.length() >= PULL_GAP {
                h.pulling + 1
            } else {
                0
            };
            if h.pulling >= PULL_TICKS {
                h.pulling = 0;
                let by = self.players[k].id;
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
    /// 1 pressed again with slot 1 out (D-172's bare hands; one gun a player, D-174): from the gun
    /// to the hands (the gun put away, in its holster or on the back), from the hands to the gun.
    pub(crate) fn swap_on_one(&mut self, k: usize) {
        let tick = self.tick;
        let p = &mut self.players[k];
        match (p.gun.take(), p.arms.slung.take()) {
            (Some(held), worn) => {
                debug_assert!(worn.is_none(), "one gun a player");
                p.arms.slung = Some(held);
            }
            (None, Some(worn)) => {
                p.gun = Some(worn);
                // (what the hands held let go)
                p.held = None;
                p.bare = Bare::default();
            }
            (None, None) => return,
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
    /// For pictures (D-172), `PLAY_HANDS_DEMO=zombie|body|car|driver|cyberdriver`: two seconds
    /// after the first player joins (ten for the zombie), before them as they stand (facing -z): a
    /// zombie 7 m ahead coming at them; a zombie dead 1.8 m ahead; the lot's sedan beside them,
    /// facing back past them, its driver's door at their right hand (`car`), and with a player of
    /// the server's own at its wheel (`driver`); the cyber truck so, with its driver (`cyberdriver`,
    /// D-172's addition).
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
            "car" | "driver" | "cyberdriver" => {
                // (the sedan with its driver's door at your right hand; or the cyber truck with you
                // a little behind its left doorway, clear of its door as it swings out ahead)
                let (model, off) = if what == "cyberdriver" {
                    ("cyber", Vec3::new(1.9, 0.0, 0.1))
                } else {
                    ("sedan", Vec3::new(2.2, 0.0, 0.6))
                };
                let Some(slot) = self.vehs.iter().position(|v| v.model == model) else {
                    return;
                };
                let group = self.vehs[slot].group;
                let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path(model)))
                else {
                    return;
                };
                tune(&mut file);
                self.despawn_vehicle(slot);
                let p = floor(self, at + off);
                if self
                    .spawn_vehicle(model, file, group, p, 180.0, false, None)
                    .is_err()
                {
                    return;
                }
                println!("play: the hands demo: the {model} at {p:.2?}, slot {slot}");
                if what != "car" {
                    let (tx, rx) = mpsc::channel();
                    drop(rx);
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
