//! Stuck in a wrecked car, and prying your way out (D-196; the owner, 2026-11-18: "one interesting
//! scenario it's getting stuck in a crashed or rolled car / what if you can't get out? i think this
//! is fun actually. i propose you get released from the steering wheel and get your wand, and you
//! have to pry your way out, maybe you blast or bend the roof off, or a door or windshield. the idea
//! of bending the roof is a fascinating problem, sounds fun to look into").
//!
//! - **Stuck.** Getting out (E or Q at a walk or slower) opens the door on your side and then the
//!   other; when neither opens far enough (pinned against the ground or a wall, or jammed: a door's
//!   latch that carried `gmat::vehicle::JAM_SHARE` of its rating in a crash and held is bent in its
//!   frame and no longer lets go by hand), D-193's `exit_blocked` makes you stuck (`make_stuck`): still in
//!   your seat, the car no longer yours to drive (no gas, no wheel, no brake), off the wheel and free
//!   in the seat (the owner, of the films: "you should be free from the steering wheel and move
//!   around like usual (obviously still constrained to being stuck in the car seat)"): your trunk
//!   turns and leans toward where you look (`free_in_seat`), your arms hold what you hold as on foot,
//!   and your own wand, if you carry one, is out in your hand (none is given). Its tap and grab
//!   reach your own car's panels (`reaches`): its glass, its doors, its roof (never its chassis or
//!   its seats).
//! - **A wreck that traps you burns** (the owner: "a wreck (bad enough to trap you in) catches fire
//!   after a minute"), wand or not: from the moment you are stuck its engine heats toward failing
//!   (`stuck_heat`), so D-188's overheating does the rest: its strain heard from 0.7 of the way, its
//!   smoke from 0.8 (48 s), thin then thick, and at a minute (`STUCK_FIRE`) it catches in its
//!   engine bay, and the fire may end you; an electric's motor bay is lit at the minute. Getting out
//!   stops the clock for you; what has caught burns on. Only a wreck that really shuts you in
//!   (`make_stuck`), never an ordinary crash. The pause screen's Respawn ends you anywhere, as a
//!   death (`respawn_asked`).
//! - **Fists on the glass** (the owner: "you should be able to use your fists to punch crack and
//!   eventually break the glass on windows and attempt to get out that way"): stuck, your bare
//!   hands' jab (1, each button its own hand, D-172) at your own car's windscreen or a side window
//!   cracks it, drawn and heard each time (`pry_fist`), and a few break it (`fist_hits`; the owner,
//!   2026-11-20: "breaking window with fist should take only a few punches, 2-5 or so"): a side or
//!   back window's tempered glass, which shatters whole once its skin is cracked through, at the
//!   third; the windscreen's laminated glass, held together by its layer, at the fifth. Then E or Q
//!   crawls you out through the hole. The cyber truck's glass is its steel body's and bulletproof
//!   (D-86): a fist only knocks.
//! - **The ways out** (`way_out`, E or Q while stuck; anything else in the way and you stay):
//!   - *the windscreen or a side window*: its glass taken by taps of the wand (each tap a blow, as a
//!     zombie's fist is, D-101: it cracks, and shatters at the setting's count), then you crawl out
//!     through the hole (`Crawl`), seen by everyone, if the ground is not against it;
//!   - *a door*: taps on a jammed door spring its latch after `JAM_BLOWS` (a pop), and more tear it off
//!     its hinges at `HINGE_BLOWS`; or the wand's grab pulls it (its latch and its hinges give at their
//!     own ratings, a pinned door pulled in against its stop). A door that now swings far enough lets
//!     you out by it as usual; one gone leaves its doorway to crawl through;
//!   - *the roof*, bent back: the grab on your own roof (`peel`) makes its seam a latch at the seam's own
//!     rating on a hinge along its edge farthest from the hold, so the pull tears the seam with a
//!     groan and folds the roof back about that edge, a plastic fold (`ROOF_YIELD` N·m, staying where
//!     it is left) paced by the metal's flow (`ROOF_FLOW`). Its free edge `ROOF_GAP` m clear of where
//!     it lay and you climb out through it.
//! - **Fire** is left as it is: stuck in a burning car is as dangerous as it sounds.

use super::*;
use crate::seats::Car;
use gmat::vehicle::Mount;

/// A door's gap you can get out by (m: its length times the sine of its angle), as the getting out
/// has it (D-193's `GAP_LEAST`).
pub(crate) const DOOR_GAP: f32 = crate::transit::GAP_LEAST;
/// The roof's free edge this far from where it lay (m) and you climb out over it (D-193's `GAP_FREE`,
/// where a door's squeeze is no longer slowed).
pub(crate) const ROOF_GAP: f32 = crate::transit::GAP_FREE;
/// The roof's fold, a plastic hinge that flows (D-196): the torque about its fold line under which it
/// does not turn at all (N·m, its yield: the roof's weight on its edge many times over), and how much
/// more it takes for each rad/s it folds (N·m·s, its flow: the metal's own pace). The hinge's motor
/// holds the fold to the rate this law gives for the wand's pull of the tick, both ways, with up to
/// `FOLD_HOLDS` N·m; left alone it stays where it is.
pub(crate) const ROOF_YIELD: f32 = 6_000.0;
pub(crate) const ROOF_FLOW: f32 = 120_000.0;
/// What the fold line, with the pillars at it, holds once the seam has torn (N, N·m): more than the
/// wand pulls, so it folds rather than comes away.
pub(crate) const FOLD_HOLDS: f32 = 60_000.0;
/// Stuck this long (s), the wreck catches fire (its engine heated to failing over it).
pub(crate) const STUCK_FIRE: f32 = 60.0;
/// Seated jabs of the bare hands that break a pane of your own car's glass: tempered (a side or back
/// window) and laminated (the windscreen, its layer holding it together while it cracks).
pub(crate) const FIST_TEMPERED: u32 = 3;
pub(crate) const FIST_LAMINATED: u32 = 5;

/// The jabs that break the pane `id` (`FIST_TEMPERED`, the windscreen `FIST_LAMINATED`).
pub(crate) fn fist_hits(id: &str) -> u32 {
    if id == "windscreen" {
        FIST_LAMINATED
    } else {
        FIST_TEMPERED
    }
}
/// Taps of the wand that spring a jammed door's latch, and that take a door off its hinges (in all).
pub(crate) const JAM_BLOWS: u32 = 3;
pub(crate) const HINGE_BLOWS: u32 = 6;
/// What a tap gives the panel it strikes, m/s (the pulse's own, `pulse::DV`), at most N·s.
const TAP_MOST: f32 = 300.0;
/// Crawling out: how long (ticks), and how far out of the opening you come before you stand (m).
pub(crate) const CRAWL_TICKS: u64 = 120;
const OUT: f32 = 0.7;
/// The roof groans at most this often while it folds (ticks), when it folds faster than `GROANS`
/// rad/s.
const GROAN_EVERY: u64 = 24;
const GROANS: f32 = 0.08;

/// A way out of the car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    /// A door that swings far enough: out by it as usual.
    Door(usize),
    /// Crawling through an opening where a panel was (a glass pane, a door gone) or under the
    /// roof's free edge: the panel.
    Hole(usize),
    /// Over the roof folded back.
    Roof(usize),
}

/// Crawling out (seen, not a snap): along the car's frame from the seat to the opening and out of it,
/// then standing up at `feet`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crawl {
    pub(crate) from: u64,
    pub(crate) way: Way,
    /// The seat's pelvis, the opening's middle and its outward way, in the car's frame.
    seat: Vec3,
    hole: Vec3,
    out: Vec3,
    /// Where you stand when out (world).
    feet: Vec3,
}

/// A player stuck in their seat.
pub(crate) struct Stuck {
    pub(crate) id: u32,
    pub(crate) slot: usize,
    pub(crate) seat: Option<usize>,
    #[allow(dead_code)]
    pub(crate) since: u64,
    /// Whether the wreck has caught fire for being stuck in it without a wand.
    pub(crate) fired: bool,
    pub(crate) crawl: Option<Crawl>,
    /// E and Q seen.
    acts: u32,
    quits: u32,
}

/// Everyone stuck, the taps each panel has taken, the roofs being folded and when each last groaned.
#[derive(Default)]
pub(crate) struct Pry {
    pub(crate) stuck: Vec<Stuck>,
    pub(crate) taps: HashMap<BodyId, u32>,
    /// The seated jabs each pane has taken.
    pub(crate) fists: HashMap<BodyId, u32>,
    pub(crate) folds: Vec<Fold>,
    /// The wand's pulls on panels pried at this tick: the panel, the point pulled and the force (N).
    pub(crate) pulls: Vec<(BodyId, Vec3, Vec3)>,
    /// For pictures (`PLAY_PRY_DEMO`): when it began, the car, and how far it has got.
    demo: Option<(u64, usize, u8)>,
}

/// A roof being folded back: its car and body, its fold line's way in the car's frame, how far its
/// free edge is from the line (m), and when it last groaned.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fold {
    pub(crate) slot: usize,
    pub(crate) body: BodyId,
    axis: Vec3,
    pub(crate) reach: f32,
    last: u64,
    /// The fold line's point in the frame of what holds the roof (the chassis, or a cage car's
    /// roof's frame), and the rate its motor was last asked for (rad/s).
    at: Vec3,
    rate: Option<f32>,
}

impl Game {
    /// Player `k` stuck in seat `seat` of car `slot`: let go of the wheel, the wand out.
    pub(crate) fn make_stuck(&mut self, k: usize, slot: usize, seat: Option<usize>) {
        let id = self.players[k].id;
        if self.pry.stuck.iter().any(|s| s.id == id) {
            return;
        }
        let input = self.players[k].input;
        // (your own wand out, if you carry one, on the gravity wand's key, D-95; none is given: the
        // owner, "hopefully you have a wand already with you, not given one")
        if self.players[k].has_wand && !self.players[k].sword_away {
            self.give_wand(k, Tool::Beam);
        }
        self.wand_let_go(k);
        self.pry.stuck.push(Stuck {
            id,
            slot,
            seat,
            since: self.tick,
            fired: false,
            crawl: None,
            acts: input.act,
            quits: input.quits,
        });
        let at = self.body_at(self.vehs[slot].built.chassis);
        self.event("stuck", at, json!({"who": id, "on": true, "veh": slot}));
    }

    /// Whether player `k` is stuck in their seat.
    pub(crate) fn is_stuck(&self, k: usize) -> bool {
        let Some(p) = self.players.get(k) else {
            return false;
        };
        self.pry.stuck.iter().any(|s| s.id == p.id)
    }

    pub(crate) fn stuck_of(&self, k: usize) -> Option<&Stuck> {
        let id = self.players.get(k)?.id;
        self.pry.stuck.iter().find(|s| s.id == id)
    }

    /// The driver's tick while stuck (instead of driving): the car let go of, the hands and the wand
    /// from the seat. Whether they are stuck.
    pub(crate) fn pry_drive(&mut self, k: usize, slot: usize) -> bool {
        if !self.is_stuck(k) {
            return false;
        }
        let (mut shifted, mut grind) = (None, false);
        self.drive_with(Some(k), slot, Input::default(), &mut shifted, &mut grind);
        if slot >= self.vehs.len() || self.crawling(k) {
            return true;
        }
        // (the look from the seat as the page shows it, in the world: the tools act along it)
        if let Some(seat) = self.vehs[slot].seat.as_ref()
            && let Some((_, r)) = pose(&self.world, seat.body)
        {
            let [ly, lp] = self.players[k].input.look;
            let (ly, lp) = (
                if ly.is_finite() { ly } else { 0.0 },
                if lp.is_finite() {
                    lp.clamp(-1.45, 1.45)
                } else {
                    0.0
                },
            );
            let d = r
                * Quat::from_rotation_y(std::f32::consts::PI + ly)
                * Quat::from_rotation_x(lp)
                * Vec3::NEG_Z;
            let i = &mut self.players[k].input;
            i.yaw = (-d.x).atan2(-d.z);
            i.pitch = d.y.clamp(-1.0, 1.0).asin();
        }
        self.hands(k);
        true
    }

    /// Where a stuck driver's tools act from: their eyes on the seat (a passenger's are theirs
    /// already, `hand_eye`).
    pub(crate) fn pry_eye(&self, k: usize) -> Option<Vec3> {
        let s = self.stuck_of(k)?;
        if s.seat.is_some() {
            return None;
        }
        let v = self.vehs.get(s.slot)?;
        let (c, r) = pose(&self.world, v.seat.as_ref()?.body)?;
        Some(c + r * crate::seats::eye_up(v.model, self.players[k].bare.up))
    }

    /// The chassis of the car player `k` is stuck in.
    pub(crate) fn pry_chassis(&self, k: usize) -> Option<BodyId> {
        let s = self.stuck_of(k)?;
        Some(self.vehs.get(s.slot)?.built.chassis)
    }

    /// The bodies of their own car a stuck player's tools pass through: its chassis and its seats
    /// (their cushions and backs), never its glass, doors or roof.
    pub(crate) fn pry_own(&self, k: usize) -> Option<Vec<BodyId>> {
        let s = self.stuck_of(k)?;
        let v = self.vehs.get(s.slot)?;
        let mut out = vec![v.built.chassis];
        out.extend(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some() && p.id.starts_with("seat"))
                .map(|p| p.body),
        );
        out.extend(v.seat.as_ref().map(|s| s.body));
        out.extend(
            self.riders
                .iter()
                .filter(|r| r.car == Car::Jolt(s.slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        );
        Some(out)
    }

    /// Whether `body` is a panel of the car player `k` is stuck in, theirs to pry at (the wand holds
    /// it, not the whole car); which panel.
    pub(crate) fn reaches(&self, k: usize, body: BodyId) -> Option<usize> {
        let s = self.stuck_of(k)?;
        self.vehs
            .get(s.slot)?
            .built
            .panels
            .iter()
            .position(|p| p.body == body && p.weld.is_some() && !p.id.starts_with("seat"))
    }

    /// The wand's grab took `body` at `at`: a stuck player's own roof is made to peel (`peel`).
    pub(crate) fn pry_took(&mut self, k: usize, body: BodyId, at: Vec3) {
        let Some(i) = self.reaches(k, body) else {
            return;
        };
        let Some(slot) = self.stuck_of(k).map(|s| s.slot) else {
            return;
        };
        if self.vehs[slot].built.panels[i].id == "roof" {
            self.peel(slot, i, at);
        }
    }

    /// Car `slot`'s roof, panel `i`, pried at `at` (world): its seam a latch at its own rating on a
    /// hinge along the edge farthest from the hold, which holds `FOLD_HOLDS` once the seam has gone.
    pub(crate) fn peel(&mut self, slot: usize, i: usize, at: Vec3) -> bool {
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let p = &self.vehs[slot].built.panels[i];
        if p.latch.is_some() || !matches!(p.weld, Some(Mount::Weld(_))) {
            return false;
        }
        let Some((rp, rr)) = pose(&self.world, p.body) else {
            return false;
        };
        let half = p.half;
        // the hold in the roof's own frame; the far edge of the two long ways it can fold
        let hold = rr.inverse() * (at - rp);
        let (edge, axis, reach) = if (hold.z / half.z).abs() >= (hold.x / half.x).abs() {
            // folded about its front or back edge, across the car
            let z = -hold.z.signum() * half.z;
            (Vec3::new(0.0, 0.0, z), Vec3::X, 2.0 * half.z)
        } else {
            let x = -hold.x.signum() * half.x;
            (Vec3::new(x, 0.0, 0.0), Vec3::Z, 2.0 * half.x)
        };
        // (in the frame of what holds it, as a latch's hinge is kept: the chassis, or a cage car's
        // roof's own frame on the cage, D-202 step two, round nine)
        let (bp, br) = pose(&self.world, p.base).unwrap_or((cp, cr));
        let world_at = rp + rr * edge;
        let world_axis = rr * axis;
        let local_at = br.inverse() * (world_at - bp);
        let local_axis = br.inverse() * world_axis;
        let breaks = p.breaks;
        let p = &mut self.vehs[slot].built.panels[i];
        let fold = std::f32::consts::PI * 0.95;
        if !p.hinge_waiting(
            local_at,
            local_axis,
            [-fold, fold],
            ROOF_YIELD,
            breaks,
            reach,
        ) {
            return false;
        }
        p.breaks = FOLD_HOLDS;
        // (a cage car's roof pushed out from inside bears on its rails, D-202 step two, round
        // nine; pried, its seam's pull is a load again)
        p.bears_both = false;
        p.twist = FOLD_HOLDS;
        let body = p.body;
        self.pry.folds.retain(|f| f.body != body);
        self.pry.folds.push(Fold {
            slot,
            body,
            axis: local_axis.normalize_or(Vec3::X),
            reach,
            last: 0,
            at: local_at,
            rate: None,
        });
        true
    }

    /// A stuck player's tap struck `body` at `at` going along `dir`: on their own car's glass a blow
    /// (D-101), on a door a blow on its latch and hinges, on any other panel a knock on that panel
    /// alone. Whether it was theirs to take.
    pub(crate) fn pry_tap(&mut self, k: usize, body: BodyId, at: Vec3, dir: Vec3) -> bool {
        let Some(i) = self.reaches(k, body) else {
            return false;
        };
        let Some(slot) = self.stuck_of(k).map(|s| s.slot) else {
            return false;
        };
        let by = self.players[k].id;
        let id = self.vehs[slot].built.panels[i].id.clone();
        if id.contains("windscreen") {
            let speed = crate::pulse::SPEED;
            self.blow(slot, windows::Glass::Panel(i), at, speed, body);
            self.event(
                "pry",
                at,
                json!({"veh": slot, "panel": id, "what": "glass", "by": by}),
            );
            return true;
        }
        // (the panel knocked, alone)
        let mass = self
            .world
            .body(body)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(10.0);
        self.knock(body, at, dir * (mass * crate::pulse::DV).min(TAP_MOST));
        if id.starts_with("door") {
            let n = {
                let n = self.pry.taps.entry(body).or_insert(0);
                *n += 1;
                *n
            };
            let p = &mut self.vehs[slot].built.panels[i];
            let mut what = "dent";
            if p.latch.is_some() && (n >= JAM_BLOWS || !p.jammed()) {
                // (its latch knocked loose: it hangs on its hinges)
                p.unlatch(&mut self.world);
                what = "latch";
            } else if p.latch.is_none() && n >= HINGE_BLOWS {
                self.tear_off(slot, i);
                what = "hinge";
            }
            self.event(
                "pry",
                at,
                json!({"veh": slot, "panel": id, "what": what, "n": n, "by": by}),
            );
        } else {
            self.event(
                "pry",
                at,
                json!({"veh": slot, "panel": id, "what": "dent", "by": by}),
            );
        }
        self.wake_whole(slot);
        true
    }

    /// Car `slot`'s panel `i` torn off (a door off its hinges): loose, as a crash tears one.
    fn tear_off(&mut self, slot: usize, i: usize) {
        let p = &mut self.vehs[slot].built.panels[i];
        p.detach(&mut self.world);
        let (body, id) = (p.body, p.id.clone());
        if let Ok(mut b) = self.world.body_mut(body) {
            b.activate();
        }
        let at = self.body_at(body);
        self.event("tear", at, json!({"panel": id}));
    }

    /// Each tick: the roofs being folded paced by their flow and groaning; who is stuck and no
    /// longer in their seat let go; the crawls on their way.
    pub(crate) fn pry_tick(&mut self) {
        self.folds_tick();
        let mut k = 0;
        while k < self.pry.stuck.len() {
            let s = &self.pry.stuck[k];
            let j = self.players.iter().position(|p| p.id == s.id);
            let seated = j.is_some_and(|j| match self.players[j].mode {
                Mode::Drive { veh } => s.seat.is_none() && veh == s.slot,
                Mode::Ride { car } => s.seat.is_some() && car == Car::Jolt(s.slot),
                _ => false,
            });
            if !seated {
                let s = self.pry.stuck.remove(k);
                if let Some(j) = j {
                    self.unstuck(j, s);
                }
                continue;
            }
            let (j, crawl) = (j.unwrap_or(0), s.crawl);
            // (the wreck that traps you heats to catching over a minute, D-188's fire)
            let (slot, since, fired) = (s.slot, s.since, s.fired);
            if !fired && self.stuck_heat(slot, since) {
                self.pry.stuck[k].fired = true;
            }
            if let Some(c) = crawl
                && self.tick >= c.from + CRAWL_TICKS
            {
                self.crawled_out(j, c);
                continue;
            }
            k += 1;
        }
    }

    /// A player no longer stuck: told.
    fn unstuck(&mut self, _k: usize, s: Stuck) {
        let at = self
            .vehs
            .get(s.slot)
            .map_or(Vec3::ZERO, |v| self.body_at(v.built.chassis));
        self.event("stuck", at, json!({"who": s.id, "on": false}));
    }

    /// The roofs being folded: each one's turn about its fold line paced by the metal's flow (taken
    /// away as a damper that cannot overshoot takes it), and a groan while it folds.
    fn folds_tick(&mut self) {
        let tick = self.tick;
        let (mut groans, mut seams) = (Vec::new(), Vec::new());
        let pulls = std::mem::take(&mut self.pry.pulls);
        let vehs = &self.vehs;
        self.pry.folds.retain(|f| {
            vehs.get(f.slot).is_some_and(|v| {
                v.built
                    .panels
                    .iter()
                    .any(|p| p.body == f.body && p.weld.is_some())
            })
        });
        for n in 0..self.pry.folds.len() {
            let f = self.pry.folds[n];
            let v = &self.vehs[f.slot];
            let Some(p) = v.built.panels.iter().find(|p| p.body == f.body) else {
                continue;
            };
            let Some(Mount::Hinge(h)) = p.weld else {
                continue;
            };
            // (in the frame of what holds it, as `peel` keeps its fold line)
            let Some((cp, cr)) = pose(&self.world, p.base) else {
                continue;
            };
            let (axis, at) = (cr * f.axis, cp + cr * f.at);
            // the wand's torque about the fold line this tick, and the rate the metal flows at under it
            let torque: f32 = pulls
                .iter()
                .filter(|q| q.0 == f.body)
                .map(|&(_, point, force)| (point - at).cross(force).dot(axis))
                .sum();
            let rate = torque.signum() * (torque.abs() - ROOF_YIELD).max(0.0) / ROOF_FLOW;
            // (its seam just torn: heard)
            if f.rate.is_none() {
                seams.push((f.slot, f.body));
            }
            if f.rate.is_none_or(|r| (r - rate).abs() > 1e-4)
                && let Ok(mut c) = self.world.constraint_mut(h)
            {
                let _ = c.set_max_friction_torque(0.0);
                let _ = c.set_motor_settings(
                    oxijolt::MotorSettings::default().torque_limits(-FOLD_HOLDS, FOLD_HOLDS),
                );
                let _ = c.set_target_angular_velocity(rate);
                c.set_motor_state(oxijolt::MotorState::Velocity);
                self.pry.folds[n].rate = Some(rate);
            }
            if rate != 0.0 {
                if let Ok(mut b) = self.world.body_mut(f.body) {
                    b.activate();
                }
                if rate.abs() > GROANS && tick >= f.last + GROAN_EVERY {
                    self.pry.folds[n].last = tick;
                    groans.push((f.slot, f.body, rate.abs()));
                }
            }
        }
        for (slot, body) in seams {
            let at = self.body_at(body);
            self.event(
                "pry",
                at,
                json!({"veh": slot, "panel": "roof", "what": "seam"}),
            );
        }
        for (slot, body, rate) in groans {
            let at = self.body_at(body);
            self.event(
                "pry",
                at,
                json!({"veh": slot, "panel": "roof", "what": "groan", "rate": rate}),
            );
        }
    }

    /// How far car `slot`'s roof (panel `i`) has been folded: its free edge's distance from where it
    /// lay (m), or none while it lies welded.
    pub(crate) fn roof_gap(&self, slot: usize, i: usize) -> Option<f32> {
        let p = self.vehs.get(slot)?.built.panels.get(i)?;
        let angle = p.hinge_angle(&self.world)?;
        let reach = self
            .pry
            .folds
            .iter()
            .find(|f| f.body == p.body)
            .map_or(2.0 * p.half.z, |f| f.reach);
        Some(2.0 * reach * (angle.abs() / 2.0).sin())
    }

    /// The way out of the car player `k` is stuck in, if there is one: a door that swings far
    /// enough, a hole where a pane or a door was with nothing outside against it, the roof folded
    /// back far enough.
    pub(crate) fn way_out(&self, k: usize) -> Option<Way> {
        let s = self.stuck_of(k)?;
        let v = self.vehs.get(s.slot)?;
        let from = self.stuck_seat(k)?;
        let mut best: Option<(f32, Way)> = None;
        for (i, p) in v.built.panels.iter().enumerate() {
            let way = if p.id.starts_with("door") {
                match p.weld {
                    None => Way::Hole(i),
                    Some(Mount::Hinge(_)) => {
                        let gap =
                            p.half.z * 2.0 * p.hinge_angle(&self.world).unwrap_or(0.0).sin().abs();
                        if gap < DOOR_GAP {
                            continue;
                        }
                        Way::Door(i)
                    }
                    _ => continue,
                }
            } else if p.id.contains("windscreen") && p.weld.is_none() {
                Way::Hole(i)
            } else if p.id == "roof" {
                match p.weld {
                    None => Way::Hole(i),
                    Some(Mount::Hinge(_))
                        if self.roof_gap(s.slot, i).unwrap_or(0.0) >= ROOF_GAP =>
                    {
                        Way::Roof(i)
                    }
                    _ => continue,
                }
            } else {
                continue;
            };
            let Some((hole, out)) = self.opening(s.slot, i) else {
                continue;
            };
            #[cfg(test)]
            if std::env::var("PRY_TRACE").is_ok() {
                println!(
                    "way {way:?} {} hole {hole:.2?} out {out:.2?} from {from:.2?} clear {}",
                    p.id,
                    self.opening_clear(k, s.slot, from, hole, out)
                );
            }
            if !self.opening_clear(k, s.slot, from, hole, out) {
                continue;
            }
            let d = from.distance(hole);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, way));
            }
        }
        best.map(|b| b.1)
    }

    /// Where player `k`'s body sits (their seat body's middle).
    fn stuck_seat(&self, k: usize) -> Option<Vec3> {
        let s = self.stuck_of(k)?;
        match s.seat {
            None => pose(&self.world, self.vehs.get(s.slot)?.seat.as_ref()?.body).map(|p| p.0),
            Some(_) => self.rider_seat(k).map(|p| p.0),
        }
    }

    /// The opening panel `i` of car `slot` leaves (where it was built, in the world): its middle and
    /// its outward way.
    pub(crate) fn opening(&self, slot: usize, i: usize) -> Option<(Vec3, Vec3)> {
        let v = self.vehs.get(slot)?;
        let p = v.built.panels.get(i)?;
        let spec = v.file.panels.iter().find(|s| s.id == p.id)?;
        let (cp, cr) = pose(&self.world, v.built.chassis)?;
        let at = Vec3::from(spec.at);
        let half = Vec3::from(spec.size) / 2.0;
        let [x, y, z] = spec.tilt.map(f32::to_radians);
        let tilt = Quat::from_rotation_z(z) * Quat::from_rotation_y(y) * Quat::from_rotation_x(x);
        // (its thinnest way, outward from the car's middle)
        let thin = if half.x <= half.y && half.x <= half.z {
            Vec3::X
        } else if half.y <= half.z {
            Vec3::Y
        } else {
            Vec3::Z
        };
        let mut n = tilt * thin;
        if n.dot(at - Vec3::new(0.0, 0.2, 0.0)) < 0.0 {
            n = -n;
        }
        Some((cp + cr * at, cr * n))
    }

    /// Whether the way from `from` (inside) out through the opening at `hole` (outward `out`) is
    /// clear of everything but car `slot` itself and who sits in it: the ground or a wall against
    /// a hole closes it.
    fn opening_clear(&self, k: usize, slot: usize, from: Vec3, hole: Vec3, out: Vec3) -> bool {
        let mut skip = vec![self.vehs[slot].built.chassis];
        skip.extend(self.vehs[slot].built.panels.iter().map(|p| p.body));
        skip.extend(self.pry_own(k).unwrap_or_default());
        let filter = QueryFilter::new().exclude_bodies(&skip);
        let to = hole + out * OUT;
        let side = out.any_orthonormal_vector() * 0.15;
        let up = out.cross(side).normalize_or(Vec3::Y) * 0.15;
        let mut clear = 0;
        for off in [Vec3::ZERO, side, -side, up, -up] {
            let (a, b) = (from + off * 0.3, to + off);
            let ray = oxijolt::RayCast::new(v3(a), (b - a).into());
            let hit = self.world.cast_ray(&ray, &filter).ok().flatten();
            #[cfg(test)]
            if std::env::var("PRY_TRACE").is_ok()
                && let Some(h) = &hit
            {
                println!(
                    "  ray hit at {:.2} of the way, {:?}",
                    h.fraction,
                    self.world.body(h.body).map(|b| b.motion_type()).ok()
                );
            }
            if hit.is_none() {
                clear += 1;
            }
        }
        clear >= 3
    }

    /// E or Q while stuck: out by the way there is (a door as usual, a hole or the roof crawled out
    /// of), or a strain and still stuck.
    pub(crate) fn pry_keys(&mut self, k: usize) {
        let input = self.players[k].input;
        // (what the page counts is seen either way)
        self.players[k].acts = input.act;
        self.players[k].quits = input.quits;
        let id = self.players[k].id;
        let Some(si) = self.pry.stuck.iter().position(|s| s.id == id) else {
            return;
        };
        let s = &mut self.pry.stuck[si];
        let pressed = input.act != s.acts || input.quits != s.quits;
        s.acts = input.act;
        s.quits = input.quits;
        if !pressed || s.crawl.is_some() {
            return;
        }
        let slot = s.slot;
        match self.way_out(k) {
            Some(Way::Door(_)) => {
                // (out by the door as anyone gets out, D-193)
                let s = self.pry.stuck.remove(si);
                self.unstuck(k, s);
                let driving = matches!(self.players[k].mode, Mode::Drive { .. });
                if driving {
                    // (along the path out by its door, D-193)
                    if !self.begin_out(k) {
                        self.quit_vehicle(k);
                        if self.players[k].mode == Mode::Walk {
                            self.door_on_the_way_out(k, slot);
                        }
                    }
                } else {
                    self.leave_shotgun(k);
                }
            }
            Some(way @ (Way::Hole(i) | Way::Roof(i))) => {
                let Some(c) = self.crawl_for(k, slot, i, way) else {
                    return;
                };
                self.wand_let_go(k);
                if let Some(s) = self.pry.stuck.get_mut(si) {
                    s.crawl = Some(c);
                }
                let at = self.body_at(self.vehs[slot].built.chassis);
                self.event("crawl", at, json!({"who": id, "veh": slot}));
            }
            None => {
                let at = self.body_at(self.vehs[slot].built.chassis);
                self.event("pry_strain", at, json!({"who": id, "veh": slot}));
            }
        }
    }

    /// The crawl out of car `slot` by panel `i`'s opening.
    fn crawl_for(&self, k: usize, slot: usize, i: usize, way: Way) -> Option<Crawl> {
        let (cp, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let inv = cr.inverse();
        let from = self.stuck_seat(k)?;
        let (hole, out) = self.opening(slot, i)?;
        // (on your feet clear of the car: from the opening across the ground the way it faces, or,
        // facing up or down, away from the car's middle (ahead of it if square over it), until past
        // its box all round)
        let (lo, hi) = self.vehs[slot].bounds;
        let mut along = out.with_y(0.0);
        if along.length() < 0.3 {
            along = (hole - cp).with_y(0.0);
        }
        if along.length() < 0.2 {
            along = (cr * Vec3::Z).with_y(0.0);
        }
        let along = along.normalize_or(Vec3::X);
        let clear = |p: Vec3| {
            let l = inv * (p - cp);
            let m = 0.45;
            l.x < lo.x - m
                || l.x > hi.x + m
                || l.y < lo.y - m
                || l.y > hi.y + m
                || l.z < lo.z - m
                || l.z > hi.z + m
        };
        let mut end = hole;
        for _ in 0..80 {
            let ground = self.floor_at(end.x, end.z, end.y + 1.0);
            if clear(end.with_y(ground + 0.9)) {
                break;
            }
            end += along * 0.1;
        }
        let feet = end.with_y(self.floor_at(end.x, end.z, end.y + 1.0) + 0.2);
        Some(Crawl {
            from: self.tick,
            way,
            seat: inv * (from - cp),
            hole: inv * (hole - cp),
            out: inv * out,
            feet,
        })
    }

    /// Whether player `k` is crawling out.
    pub(crate) fn crawling(&self, k: usize) -> bool {
        self.stuck_of(k).is_some_and(|s| s.crawl.is_some())
    }

    /// Out: on their feet where the crawl ends.
    fn crawled_out(&mut self, k: usize, c: Crawl) {
        let id = self.players[k].id;
        let Some(si) = self.pry.stuck.iter().position(|s| s.id == id) else {
            return;
        };
        let s = self.pry.stuck.remove(si);
        let slot = s.slot;
        self.unstuck(k, s);
        match self.players[k].mode {
            Mode::Drive { .. } => self.exit_vehicle_at(k, Some(c.feet)),
            Mode::Ride { .. } => self.leave_shotgun(k),
            _ => {}
        }
        if let Some(ch) = self.players[k].character
            && let Ok(mut ch) = self.world.character_mut(ch)
        {
            let _ = ch.set_position(v3(c.feet));
        }
        let how = match c.way {
            Way::Roof(_) => "roof",
            _ => "hole",
        };
        self.event(
            "crawled_out",
            c.feet,
            json!({"who": id, "veh": slot, "by": how}),
        );
    }

    /// The crawl seen: the seated body carried along the car's frame from the seat to the opening,
    /// turned head first through it, and out to stand where the crawl ends.
    pub(crate) fn crawl_pose(&self, k: usize, posed: &mut [(Vec3, Quat)]) {
        let Some(c) = self.stuck_of(k).and_then(|s| s.crawl) else {
            return;
        };
        let Some(slot) = self.stuck_of(k).map(|s| s.slot) else {
            return;
        };
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        if posed.len() <= h::PELVIS {
            return;
        }
        let q = (self.tick.saturating_sub(c.from) as f32 / CRAWL_TICKS as f32).clamp(0.0, 1.0);
        let seat = cp + cr * c.seat;
        let hole = cp + cr * c.hole;
        let out = cr * c.out;
        let lie = Quat::from_rotation_arc(cr * Vec3::Y, out);
        let stand = c.feet + Vec3::Y * 0.95;
        let (at, turn) = if q < 0.5 {
            let w = doors::ease(q / 0.5);
            (seat.lerp(hole, w), Quat::IDENTITY.slerp(lie, w))
        } else if q < 0.8 {
            let w = doors::ease((q - 0.5) / 0.3);
            (hole.lerp(hole + out * OUT, w), lie)
        } else {
            let w = doors::ease((q - 0.8) / 0.2);
            let upright = Quat::from_rotation_arc(lie * (cr * Vec3::Y), Vec3::Y) * lie;
            ((hole + out * OUT).lerp(stand, w), lie.slerp(upright, w))
        };
        let pelvis = posed[h::PELVIS].0;
        for part in posed.iter_mut() {
            *part = (at + turn * (part.0 - pelvis), (turn * part.1).normalize());
        }
    }

    /// The crawls seen, after the seated bodies are posed.
    pub(crate) fn crawl_poses(&mut self) {
        for k in 0..self.players.len() {
            if !self.crawling(k) {
                continue;
            }
            if let Some(mut posed) = self.players[k].stride.pose.take() {
                self.crawl_pose(k, &mut posed);
                self.players[k].stride.pose = Some(posed);
            }
        }
    }

    /// For tests: Q pressed at a walk, the getting out along its path (D-193) let run until it has
    /// them out or shut in. Whether it left them stuck.
    #[cfg(test)]
    pub(crate) fn try_to_get_out(&mut self, k: usize) -> bool {
        self.players[k].input.quits += 1;
        for _ in 0..360 {
            self.step();
            if self.is_stuck(k)
                || (self.players[k].transit.is_none()
                    && !matches!(self.players[k].mode, Mode::Drive { .. } | Mode::Ride { .. }))
            {
                break;
            }
        }
        self.is_stuck(k)
    }

    /// For pictures (`PLAY_PRY_DEMO`, D-196, `train/runs/pryout/scenes.sh`): two seconds after the
    /// first page joins, a sedan beside its player with them at its wheel (`PLAY_PRY_ROLL`: up m/s,
    /// turn rad/s, sideways m/s, the roll the tests found keeps its roof and jams its doors); a second
    /// later rolled; five seconds on, the getting out tried as D-193's does it (each door opened and
    /// waited on), stuck if no door lets them out.
    pub(crate) fn pry_demo(&mut self) {
        if std::env::var("PLAY_PRY_DEMO").is_err() || self.players.is_empty() {
            return;
        }
        let tick = self.tick;
        let (from, slot, stage) = match self.pry.demo {
            Some(d) => d,
            None => {
                self.pry.demo = Some((tick, usize::MAX, 0));
                return;
            }
        };
        let roll: Vec<f32> = std::env::var("PLAY_PRY_ROLL")
            .unwrap_or("4,2.8,0".into())
            .split(',')
            .filter_map(|x| x.parse().ok())
            .collect();
        let roll = [0, 1, 2].map(|i| roll.get(i).copied().unwrap_or(0.0));
        match stage {
            0 if tick >= from + 120 => {
                let Some(at) = self.players[0]
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()))
                else {
                    return;
                };
                // (carscale's pictures, a measure: `PLAY_PRY_MODEL` the car, `PLAY_PRY_OFFSET`
                // where from you, x,z; the sedan 6 m behind you if not set)
                let model: &'static str = match std::env::var("PLAY_PRY_MODEL") {
                    Ok(m) => Box::leak(m.into_boxed_str()),
                    Err(_) => "sedan",
                };
                let off: Vec<f32> = std::env::var("PLAY_PRY_OFFSET")
                    .unwrap_or("0,-6".into())
                    .split(',')
                    .filter_map(|x| x.parse().ok())
                    .collect();
                let off = Vec3::new(
                    off.first().copied().unwrap_or(0.0),
                    0.0,
                    off.get(1).copied().unwrap_or(-6.0),
                );
                let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
                    return;
                };
                let group = self.vehs[old].group;
                let Ok(mut file) =
                    vehicle::load(&lab::motion::repo_root().join(vehicle::model_path(model)))
                else {
                    return;
                };
                tune(&mut file);
                self.despawn_vehicle(old);
                let p = at + off;
                let p = p.with_y(self.floor_at(p.x, p.z, p.y + 2.0) + 0.05);
                let Ok(slot) = self.spawn_vehicle(model, file, group, p, 0.0, false, None) else {
                    return;
                };
                if self.enter_vehicle(0, slot).is_err() {
                    return;
                }
                self.vehs[slot].ign.run = ignition::Run::On;
                println!("play: the pry demo: the {model} at {p:.2?}, slot {slot}");
                self.pry.demo = Some((tick, slot, 1));
            }
            1 if tick >= from + 90 && std::env::var_os("PLAY_PRY_SIDE").is_some() => {
                // (for pictures, D-202's addition: the cut-out test's scene, `PLAY_PRY_SIDE`: turned
                // onto its side about its middle, lifted 0.3 m, with `PLAY_PRY_CLEAR` lifted on clear
                // of the ground, and sent sliding along at 20 m/s)
                let v = &self.vehs[slot];
                let Some((c, r)) = pose(&self.world, v.built.chassis) else {
                    return;
                };
                let q = Quat::from_axis_angle(r * Vec3::Z, std::f32::consts::FRAC_PI_2);
                let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                    .chain(
                        v.built
                            .panels
                            .iter()
                            .filter(|p| p.weld.is_some())
                            .map(|p| p.body),
                    )
                    .chain(v.seat.as_ref().map(|s| s.body))
                    .collect();
                let mut moved: Vec<(BodyId, Vec3, Quat)> = bodies
                    .iter()
                    .filter_map(|&b| {
                        pose(&self.world, b)
                            .map(|(p, rb)| (b, c + Vec3::Y * 0.3 + q * (p - c), q * rb))
                    })
                    .collect();
                for &(b, p, rb) in &moved {
                    if let Ok(mut body) = self.world.body_mut(b) {
                        let _ = body.set_position_and_rotation(
                            v3(p),
                            rb.into(),
                            oxijolt::Activation::Activate,
                        );
                    }
                }
                if std::env::var_os("PLAY_PRY_CLEAR").is_some() {
                    let ground = self.floor_at(c.x, c.z, c.y + 0.5);
                    let lowest = bodies
                        .iter()
                        .filter_map(|&b| self.world.body(b).ok().and_then(|b| b.world_bounds()))
                        .map(|(lo, _)| lo.y)
                        .fold(f32::MAX, f32::min);
                    let lift = (ground + 0.02 - lowest).max(0.0);
                    println!("play: the pry demo: on its side, lifted {lift:.2} m clear");
                    for m in moved.iter_mut() {
                        m.1 += Vec3::Y * lift;
                    }
                    for &(b, p, rb) in &moved {
                        if let Ok(mut body) = self.world.body_mut(b) {
                            let _ = body.set_position_and_rotation(
                                v3(p),
                                rb.into(),
                                oxijolt::Activation::Activate,
                            );
                        }
                    }
                }
                let ahead = (r * Vec3::Z).with_y(0.0).normalize_or_zero() * 20.0;
                for b in bodies {
                    if let Ok(mut body) = self.world.body_mut(b) {
                        let _ = body.set_linear_velocity(ahead.into());
                        let _ = body.set_angular_velocity(oxijolt::Vec3::ZERO);
                    }
                }
                println!("play: the pry demo: on its side, sliding along {ahead:.2?}");
                self.pry.demo = Some((tick, slot, 2));
            }
            1 if tick >= from + 90 => {
                let v = &self.vehs[slot];
                let Some((c, _)) = pose(&self.world, v.built.chassis) else {
                    return;
                };
                let r = pose(&self.world, v.built.chassis).map_or(Quat::IDENTITY, |p| p.1);
                let (lin, ang) = (
                    r * Vec3::new(-roll[2], 0.0, 0.0) + Vec3::Y * roll[0],
                    r * Vec3::new(0.0, 0.0, roll[1]),
                );
                let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                    .chain(v.built.panels.iter().map(|p| p.body))
                    .chain(v.seat.as_ref().map(|s| s.body))
                    .collect();
                for b in bodies {
                    let p = pose(&self.world, b).map_or(c, |p| p.0);
                    if let Ok(mut b) = self.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity((lin + ang.cross(p - c)).into());
                        let _ = b.set_angular_velocity(ang.into());
                    }
                }
                println!("play: the pry demo: rolled ({roll:?})");
                self.pry.demo = Some((tick, slot, 2));
            }
            // (carscale's pictures: `PLAY_PRY_STAY`, left sitting)
            2 if tick >= from + 300 && std::env::var_os("PLAY_PRY_STAY").is_none() => {
                // (E or Q as a page presses it: out along a path by its doors, D-193, which says
                // when none lets them out)
                if matches!(self.players[0].mode, Mode::Drive { .. }) && !self.begin_out(0) {
                    self.quit_vehicle(0);
                }
                println!("play: the pry demo: getting out");
                self.pry.demo = Some((tick, slot, 3));
            }
            _ => {}
        }
    }

    /// Whether car `slot`'s engine bay is alight (tests).
    #[cfg(test)]
    pub(crate) fn engine_alight(&self, slot: usize) -> bool {
        self.fire
            .entries
            .iter()
            .any(|e| e.key == fire::Key::Veh(slot, fire::VehPart::Engine) && e.burning())
    }

    /// The pause screen's Respawn (D-196; the owner: "maybe we're need a respawn option on the pause
    /// screen to escape stuck situations"): player `k` dies where they are, a death as any other (by
    /// "other"), and starts again as after one. Not while dead already.
    pub(crate) fn respawn_asked(&mut self, k: usize) {
        let n = self.players[k].input.respawns;
        if n == self.players[k].respawns {
            return;
        }
        self.players[k].respawns = n;
        if matches!(self.players[k].mode, Mode::Dead { .. }) {
            return;
        }
        let id = self.players[k].id;
        println!("play: player {id} asked to respawn");
        // (in a robot's bubble too, D-194's addition, the owner: "yes respawn should be available
        // at all times": out of it where it is, then dead as on foot)
        if matches!(self.players[k].mode, Mode::Bubble { .. }) {
            self.bubble_burst(k);
        }
        self.kill_aboard(k, crate::stats::Cause::Other);
        // (a hole left anywhere shows in the journal)
        if !matches!(self.players[k].mode, Mode::Dead { .. }) {
            eprintln!("play: player {id}'s respawn did nothing (no body to die in)");
        }
    }
}

/// Seated and free in it, off the wheel (D-196): the trunk above the hips turned toward where you look
/// (`share` of the look's turn either way, at most `TWIST_MOST` rad) and leaned toward its pitch (at
/// most `LEAN_MOST`), about the hips, in the seat's frame `seat`; the head then turned the rest of the
/// way. `posed` is the body seated looking ahead.
pub(crate) fn free_in_seat(posed: &mut [(Vec3, Quat)], seat: Quat, look: (f32, f32)) {
    if posed.len() <= h::FOREARM_R {
        return;
    }
    let twist = (look.0 * 0.6).clamp(-TWIST_MOST, TWIST_MOST);
    let lean = (-look.1 * 0.4).clamp(-LEAN_MOST, LEAN_MOST);
    let turn =
        Quat::from_axis_angle(seat * Vec3::Y, twist) * Quat::from_axis_angle(seat * Vec3::X, lean);
    let pivot = posed[h::PELVIS].0;
    for part in [
        h::ABDOMEN,
        h::CHEST,
        h::HEAD,
        h::UPPER_ARM_L,
        h::FOREARM_L,
        h::UPPER_ARM_R,
        h::FOREARM_R,
    ] {
        let (c, r) = posed[part];
        posed[part] = (pivot + turn * (c - pivot), (turn * r).normalize());
    }
    crate::astride::look_head(posed, turn * seat, look.0 - twist, look.1);
}

/// How far the trunk turns and leans in the seat (rad).
pub(crate) const TWIST_MOST: f32 = 0.9;
pub(crate) const LEAN_MOST: f32 = 0.35;

impl Game {
    /// Car `slot`, someone stuck in it since tick `since`: its engine heated to where the share of the
    /// way to failing is the share of `STUCK_FIRE` gone (never cooled by it), so D-188's overheating
    /// strains, smokes and at the minute catches in its engine bay; an electric's motor bay (no heat
    /// of its own here) lit at the minute. Whether it has caught.
    pub(crate) fn stuck_heat(&mut self, slot: usize, since: u64) -> bool {
        let q = (self.tick.saturating_sub(since) as f32 * DT / STUCK_FIRE).max(0.0);
        let Some(v) = self.vehs.get_mut(slot) else {
            return true;
        };
        if v.file.engine.electric {
            if q < 1.0 {
                return false;
            }
            if self.ignite(fire::Key::Veh(slot, fire::VehPart::Engine), None) {
                let at = self.body_at(self.vehs[slot].built.chassis);
                println!("play: a stuck {} caught fire", self.vehs[slot].model);
                self.event("ignite", at, json!({"stuck": true, "veh": slot}));
            }
            return true;
        }
        if v.heat.failed {
            println!("play: a stuck {} caught fire", v.model);
            return true;
        }
        let want = crate::fire::AMBIENT
            + (crate::overheat::ENGINE_FAILS - crate::fire::AMBIENT) * q.min(1.02);
        if v.heat.temp < want {
            v.heat.temp = want;
            v.heat.most = v.heat.most.max(want);
        }
        false
    }

    /// Player `k`'s seated jab landed on `body` at `at`: a pane of the car they are stuck in cracks
    /// (drawn where it struck, heard), and breaks at its `fist_hits`; the cyber truck's steel glass
    /// (D-86) only knocks. Whether it was theirs.
    pub(crate) fn pry_fist(&mut self, k: usize, body: BodyId, at: Vec3) -> bool {
        let Some(i) = self.reaches(k, body) else {
            return false;
        };
        let Some(slot) = self.stuck_of(k).map(|s| s.slot) else {
            return false;
        };
        let id = self.vehs[slot].built.panels[i].id.clone();
        if !id.contains("windscreen") {
            return false;
        }
        let n = {
            let n = self.pry.fists.entry(body).or_insert(0);
            *n += 1;
            *n
        };
        let by = self.players[k].id;
        let most = fist_hits(&id);
        if n >= most {
            self.shatter(slot, i, at, json!({"fist": true}));
            println!(
                "play: player {by} punched out a {}'s {id} ({n} jabs)",
                self.vehs[slot].model
            );
            return true;
        }
        // the crack where it struck, on the glass as drawn (for anyone who joins later too)
        let obj = self.vehs[slot].by_body.get(&body).copied();
        let local = pose(&self.world, body).map_or(Vec3::ZERO, |(p, r)| r.inverse() * (at - p));
        let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
        let hit = json!([r3(local.x), r3(local.y), r3(local.z)]);
        if let Some(o) = obj.and_then(|o| self.objs.get_mut(o))
            && let Some(part) = o.parts.first_mut()
        {
            match part.colour.get_mut("cracks").and_then(|c| c.as_array_mut()) {
                Some(c) => c.push(hit.clone()),
                None => part.colour["cracks"] = json!([hit.clone()]),
            }
        }
        self.event(
            "pane",
            at,
            json!({"id": obj, "hit": hit, "n": n, "of": most, "v": 3.0, "by": by}),
        );
        true
    }
}
