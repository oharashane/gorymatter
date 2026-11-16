//! A berserk spider rips a car's roof off (D-187; the owner, 2026-11-15: "i don't think any car
//! should be safe (maybe cyber truck though), perhaps the spider could rip the roof off? that could
//! work for any car").
//!
//! A car's roof is a panel welded to its body by a seam all round (`gmat::vehicle::SEAMS`): it
//! comes off only when what the seam carries passes its rating, as any panel's does. The spider
//! does it with its legs and nothing else:
//!
//! - **Go**: it walks to the driver's side, square to the car, its middle `STAND_OUT` m out from
//!   the roof's edge, and turns broadside, its left side to the car (its front two legs on that side
//!   reach out across the ground most nearly square to its body).
//! - **Grip**: poised (`poise`), those two feet are lifted over the roof's edge and set on its top
//!   `GRIP_IN` m in from the edge, `GRIP_SPREAD` apart along it; there they stick (D-182's sticky
//!   feet: a pull into the surface and a hold against sliding, the surface pulled back as hard).
//! - **Pull**: each of the two legs is told to draw its foot `PULL_UP` m up and `PULL_IN` m in
//!   toward its hip, along a path over `PULL_RAMP` s, while the foot stays stuck to the roof: its
//!   hinges' motors pull on the roof's edge as hard as they are (their torque, no more), the other
//!   six feet stuck to the ground holding the body. The seam judges: past its rating (its pull or
//!   its twist) it parts and the roof is a loose body in the spider's grip.
//! - **Let go**: the two feet let the roof go and come back down to the ground; the roof falls
//!   where it was pulled. Pulling `PULL_MOST` s with the seam holding, it gives the roof up and goes
//!   for the glass as before (D-182).

use super::*;
use crate::poise::Foot;

/// Where it stands to grip (m out from the roof's edge, its middle) and how near it must come
/// (m, rad) before it grips; how long it tries to get there (s).
const STAND_OUT: f32 = 2.35;
const STAND_NEAR: f32 = 0.45;
const FACE_NEAR: f32 = 0.3;
const GO_MOST: f32 = 15.0;
/// Its grip: each foot set `GRIP_IN` m in from the roof's edge on its top, its front leg's
/// `GRIP_AHEAD[0]` m ahead of its middle along the roof and its second's `GRIP_AHEAD[1]` (where each
/// reaches, its foot 0.5 m over its hip: a leg 2.55 m long reaches 2.0 to 2.4 m out there, and its
/// front leg turns no nearer than 24 degrees ahead of square), the middle of the two over the roof's
/// middle; lifted `GRIP_LIFT` m on the way over `GRIP_TIME` s; a foot not stuck to the roof
/// `GRIP_CHECK` s after it landed is set again, `GRIPS` times at most.
const GRIP_IN: f32 = 0.15;
const GRIP_AHEAD: [f32; 2] = [1.25, 0.4];
const GRIP_LIFT: f32 = 0.05;
const GRIP_TIME: f32 = 1.0;
const GRIP_CHECK: f32 = 0.5;
const GRIPS: u32 = 3;
/// Its pull: each gripping foot drawn `PULL_UP` m up and `PULL_IN` m in toward its hip in its own
/// frame, over `PULL_RAMP` s, held there; given up after `PULL_MOST` s.
const PULL_UP: f32 = 0.9;
const PULL_IN: f32 = 0.6;
const PULL_RAMP: f32 = 1.2;
const PULL_MOST: f32 = 8.0;
/// Once the roof is off it holds it `LET_AFTER` s, then sets the two feet down over `LET_TIME` s.
const LET_AFTER: f32 = 0.4;
const LET_TIME: f32 = 0.6;
/// Before it reaches up it leans toward the car, its left side up `LEAN` rad and its body `RISE` m
/// higher, over `LEAN_TIME` s (its legs reach 1.2 m over their hips at most, and a roof's top is 0.6
/// m over its standing hips: leaning, its near legs reach up to it); its two feet go first to points
/// `VIA_OUT` m out from the roof's edge and `VIA_UP` m over its top, then down onto it.
const LEAN: f32 = 0.4;
const RISE: f32 = 0.2;
const LEAN_TIME: f32 = 1.2;
const VIA_OUT: f32 = 0.3;
const VIA_UP: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    Go,
    Grip,
    Pull,
    Let,
}

/// A rip under way: the roof (its panel's index on the car), the phase and since when, the two legs
/// that grip and the car's side it stands at (+1 the car's left), how often it gripped, where each
/// gripping foot began its pull (its own frame), the most the seam carried while it pulled (N, N·m)
/// and when the pull began and the seam parted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rip {
    pub(crate) car: usize,
    pub(crate) panel: usize,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) legs: [usize; 2],
    pub(crate) side: f32,
    pub(crate) grips: u32,
    /// The grip's steps: leaning toward the car (0), its two feet up over the car's side (1), down
    /// onto the roof (2).
    pub(crate) sub: u8,
    pub(crate) from: [Vec3; 2],
    pub(crate) most: (f32, f32),
    pub(crate) pulled: Option<u64>,
    pub(crate) gave: Option<u64>,
}

/// What a rip came to, for a measure: its roof's rating (N, N·m), the most the seam carried (N,
/// N·m), the seconds it pulled and whether the roof came off.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ripped {
    pub(crate) rating: (f32, f32),
    pub(crate) most: (f32, f32),
    pub(crate) secs: f32,
    pub(crate) off: bool,
}

impl Game {
    /// Car `slot`'s roof still on: the panel whose id begins `roof` nearest `near`, welded.
    pub(crate) fn car_roof(&self, slot: usize, near: Vec3) -> Option<usize> {
        let v = &self.vehs[slot];
        v.built
            .panels
            .iter()
            .enumerate()
            .filter(|(_, p)| p.id.starts_with("roof") && p.weld.is_some())
            .filter_map(|(k, p)| pose(&self.world, p.body).map(|(c, _)| (k, c.distance(near))))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    /// Spider `i` at `pos`, berserk at car `slot` with someone in it whose head is at `head`: its rip
    /// of the car's roof, the way it walks and how fast while it goes to grip (none once poised); none
    /// when there is no roof to rip (none on, or given up), and it goes for the glass.
    pub(crate) fn rip_way(
        &mut self,
        i: usize,
        slot: usize,
        pos: Vec3,
        head: Vec3,
    ) -> Option<(Vec3, f32)> {
        let tick = self.tick;
        if self.spiders[i].rage.rip_done == Some(slot) || !self.den.tune.rip {
            return None;
        }
        let rip = match self.spiders[i].rage.rip {
            Some(r) if r.car == slot => r,
            _ => {
                let panel = self.car_roof(slot, head)?;
                let (c, r) = pose(&self.world, self.vehs[slot].built.chassis)?;
                let side = if (r.inverse() * (head - c)).x >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let rip = Rip {
                    car: slot,
                    panel,
                    phase: Phase::Go,
                    since: tick,
                    legs: [0, 1],
                    side,
                    grips: 0,
                    sub: 0,
                    from: [Vec3::ZERO; 2],
                    most: (0.0, 0.0),
                    pulled: None,
                    gave: None,
                };
                self.spiders[i].rage.rip = Some(rip);
                rip
            }
        };
        let roof = self.vehs[slot].built.panels.get(rip.panel)?;
        let roof_body = roof.body;
        let roof_on = roof.weld.is_some();
        let spec = self.vehs[slot]
            .file
            .panels
            .iter()
            .find(|s| s.id == roof.id)?
            .clone();
        let half = Vec3::from(spec.size) / 2.0;
        let (rp, rr) = pose(&self.world, roof_body)?;
        let (_, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        // broadside, its left side to the car: facing along the car, the way it turns its left to it
        let fwd = cr * Vec3::Z * -rip.side;
        let rot = Quat::from_rotation_y(fwd.x.atan2(fwd.z));
        // (along the car: its two grips either side of the roof's middle)
        let ahead_z = (cr.inverse() * fwd).z;
        let mid_ahead = (GRIP_AHEAD[0] + GRIP_AHEAD[1]) / 2.0;
        let stand = (rp
            + cr * Vec3::new(rip.side * (half.x + STAND_OUT), 0.0, -ahead_z * mid_ahead))
        .with_y(pos.y);
        let _ = head;
        match rip.phase {
            Phase::Go => {
                if !roof_on {
                    self.rip_finish(i, false);
                    return None;
                }
                if tick > rip.since + (GO_MOST / DT) as u64 {
                    self.rip_finish(i, false);
                    return None;
                }
                let off = (stand - pos).with_y(0.0);
                self.spiders[i].climb.sticky = false;
                if off.length() > STAND_NEAR {
                    return Some((off.normalize_or_zero(), 0.5));
                }
                let (_, now, _, _) = self.spiders[i].spider.torso_state(&self.world);
                let facing = (now * Vec3::Z).with_y(0.0).normalize_or_zero();
                if facing.angle_between(fwd) > FACE_NEAR {
                    return Some((fwd, 0.15));
                }
                // there: poised, leaning toward the car to reach up over it
                self.poise_begin(i);
                let (at, _, _, _) = self.spiders[i].spider.torso_state(&self.world);
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    p.goal = (at + Vec3::Y * RISE, rot * Quat::from_rotation_z(LEAN));
                    p.speed = 0.2;
                    p.turn = 0.4;
                }
                let r = self.spiders[i].rage.rip.as_mut()?;
                r.phase = Phase::Grip;
                r.since = tick;
                r.sub = 0;
                r.grips = 1;
                Some((fwd, 0.0))
            }
            Phase::Grip => {
                if !roof_on {
                    self.rip_let(i);
                    return Some((fwd, 0.0));
                }
                let Some(p) = self.spiders[i].poise.as_ref() else {
                    self.rip_finish(i, false);
                    return None;
                };
                let landed = rip.legs.iter().all(|&l| p.holds(l));
                let stuck = rip
                    .legs
                    .iter()
                    .all(|&l| self.spiders[i].climb.feet[l].is_some_and(|f| f.2 == roof_body));
                let elapsed = (tick - rip.since) as f32 * DT;
                // (leaning, then its feet up over the car's side, then down onto the roof)
                if rip.sub == 0 {
                    if elapsed > LEAN_TIME {
                        self.rip_via(i, roof_body, half, rr, rp, fwd);
                        let r = self.spiders[i].rage.rip.as_mut()?;
                        r.sub = 1;
                        r.since = tick;
                    }
                    return Some((fwd, 0.0));
                }
                if rip.sub == 1 {
                    if landed && elapsed > GRIP_TIME {
                        self.rip_grip(i, roof_body, half, rr, rp, fwd);
                        let r = self.spiders[i].rage.rip.as_mut()?;
                        r.sub = 2;
                        r.since = tick;
                    }
                    return Some((fwd, 0.0));
                }
                if landed && stuck {
                    let from = [
                        self.foot_local(i, rip.legs[0]),
                        self.foot_local(i, rip.legs[1]),
                    ];
                    let r = self.spiders[i].rage.rip.as_mut()?;
                    r.phase = Phase::Pull;
                    r.since = tick;
                    r.from = from;
                    r.pulled = Some(tick);
                    println!(
                        "play: a spider gripped the roof of a {}",
                        self.vehs[slot].model
                    );
                } else if landed && tick > rip.since + ((GRIP_TIME + GRIP_CHECK) / DT) as u64 {
                    if rip.grips >= GRIPS {
                        self.rip_let(i);
                        if let Some(r) = self.spiders[i].rage.rip.as_mut() {
                            r.gave = None;
                        }
                        self.spiders[i].rage.rip_done = Some(slot);
                    } else {
                        self.rip_via(i, roof_body, half, rr, rp, fwd);
                        let r = self.spiders[i].rage.rip.as_mut()?;
                        r.since = tick;
                        r.sub = 1;
                        r.grips += 1;
                    }
                }
                Some((fwd, 0.0))
            }
            Phase::Pull => {
                let load = self.vehs[slot].built.panels[rip.panel].load();
                let b = self.spiders[i].spider.build;
                let k = ((tick - rip.since) as f32 * DT / PULL_RAMP).min(1.0);
                let k = k * k * (3.0 - 2.0 * k);
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    // (up, and in toward its hip across the ground, in the world; in its own frame)
                    let inv = p.rot.inverse();
                    for (n, &leg) in rip.legs.iter().enumerate() {
                        let from = rip.from[n];
                        let hip = b.hip(leg);
                        let inward = (p.rot * (hip - from)).with_y(0.0).normalize_or_zero();
                        let way = inv * (Vec3::Y * PULL_UP + inward * PULL_IN);
                        p.pull[leg] = Some(from + way * k);
                    }
                }
                let most = (rip.most.0.max(load.0), rip.most.1.max(load.1));
                let secs = (tick - rip.pulled.unwrap_or(tick)) as f32 * DT;
                let (breaks, twist) = {
                    let roof = &self.vehs[slot].built.panels[rip.panel];
                    (roof.breaks, roof.twist)
                };
                let model = self.vehs[slot].model;
                let gave_up = roof_on && secs > PULL_MOST;
                if let Some(r) = self.spiders[i].rage.rip.as_mut() {
                    r.most = most;
                    if !roof_on {
                        r.gave = Some(tick);
                        r.phase = Phase::Let;
                        r.since = tick;
                    }
                }
                if !roof_on || gave_up {
                    println!(
                        "play: a spider {} the roof of a {model}: it pulled {:.1} kN and {:.1} kN·m against its seam's {:.1} kN and {:.1} kN·m, {secs:.2} s",
                        if roof_on { "gave up on" } else { "ripped off" },
                        most.0 / 1000.0,
                        most.1 / 1000.0,
                        breaks / 1000.0,
                        twist / 1000.0
                    );
                    self.spiders[i].rage.ripped.push(Ripped {
                        rating: (breaks, twist),
                        most,
                        secs,
                        off: !roof_on,
                    });
                }
                if gave_up {
                    self.spiders[i].rage.rip_done = Some(slot);
                    self.rip_let(i);
                }
                Some((fwd, 0.0))
            }
            Phase::Let => {
                // (holding it a moment, then the feet back down: let go of, it falls)
                if tick > rip.since + (LET_AFTER / DT) as u64
                    && rip.legs.iter().any(|&l| {
                        self.spiders[i]
                            .poise
                            .as_ref()
                            .is_some_and(|p| p.pull[l].is_some())
                    })
                {
                    self.rip_set_down(i);
                }
                if tick > rip.since + ((LET_AFTER + LET_TIME + 0.1) / DT) as u64 {
                    self.rip_finish(i, true);
                    return None;
                }
                Some((fwd, 0.0))
            }
        }
    }

    /// Spider `i`'s two gripping feet up over the car's side, out from the roof's edge and over its
    /// top (D-187), on their way to it.
    fn rip_via(&mut self, i: usize, roof: BodyId, half: Vec3, rr: Quat, rp: Vec3, fwd: Vec3) {
        let Some(rip) = self.spiders[i].rage.rip else {
            return;
        };
        let (pos, _, _, _) = self.spiders[i].spider.torso_state(&self.world);
        let along = (rr.inverse() * (pos - rp)).z;
        let ahead = (rr.inverse() * fwd).z.signum();
        let z = |d: f32| (along + d).clamp(-half.z + GRIP_IN, half.z - GRIP_IN);
        let x = rip.side * (half.x + VIA_OUT);
        for (n, &leg) in rip.legs.iter().enumerate() {
            if let Some(p) = self.spiders[i].poise.as_mut() {
                p.pull[leg] = None;
            }
            let at = Vec3::new(x, half.y + VIA_UP, z(ahead * GRIP_AHEAD[n]));
            self.poise_step(i, leg, Some(roof), at, 0.1, GRIP_TIME);
        }
    }

    /// Spider `i`'s two gripping feet swung over the roof's edge onto its top (D-187).
    fn rip_grip(&mut self, i: usize, roof: BodyId, half: Vec3, rr: Quat, rp: Vec3, fwd: Vec3) {
        let Some(rip) = self.spiders[i].rage.rip else {
            return;
        };
        let (pos, _, _, _) = self.spiders[i].spider.torso_state(&self.world);
        // (along the roof's edge from where it stands: its front leg ahead by the spread, its second
        // beside it)
        let along = (rr.inverse() * (pos - rp)).z;
        let ahead = (rr.inverse() * fwd).z.signum();
        let z = |d: f32| (along + d).clamp(-half.z + GRIP_IN, half.z - GRIP_IN);
        let x = rip.side * (half.x - GRIP_IN);
        let points = [
            Vec3::new(x, half.y, z(ahead * GRIP_AHEAD[0])),
            Vec3::new(x, half.y, z(ahead * GRIP_AHEAD[1])),
        ];
        for (n, &leg) in rip.legs.iter().enumerate() {
            if let Some(p) = self.spiders[i].poise.as_mut() {
                p.pull[leg] = None;
            }
            self.poise_step(i, leg, Some(roof), points[n], GRIP_LIFT, GRIP_TIME * 0.6);
        }
    }

    /// Spider `i` lets the roof go once it is off, or gives it up: its pull ends (D-187).
    fn rip_let(&mut self, i: usize) {
        let tick = self.tick;
        if let Some(r) = self.spiders[i].rage.rip.as_mut() {
            r.phase = Phase::Let;
            r.since = tick;
        }
    }

    /// Spider `i`'s two gripping feet let go and set down on the ground beside it (D-187).
    fn rip_set_down(&mut self, i: usize) {
        let Some(rip) = self.spiders[i].rage.rip else {
            return;
        };
        let Some((at, rot)) = self.spiders[i].poise.as_ref().map(|p| (p.at, p.rot)) else {
            return;
        };
        for &leg in &rip.legs {
            if let Some(p) = self.spiders[i].poise.as_mut() {
                p.pull[leg] = None;
            }
            match self.stance_under(i, leg, at, rot, 0.75) {
                Some((on, to)) => self.poise_step(i, leg, on, to, 0.3, LET_TIME),
                None => {
                    let rest = self.spiders[i].spider.build.rest_foot(leg);
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.feet[leg] = Foot::Held {
                            on: None,
                            at: at + rot * rest,
                        };
                    }
                }
            }
        }
    }

    /// Spider `i`'s rip over (the roof off, or given up): no longer poised.
    fn rip_finish(&mut self, i: usize, _off: bool) {
        if let Some(r) = self.spiders[i].rage.rip.take()
            && r.gave.is_none()
            && r.phase != Phase::Go
        {
            self.spiders[i].rage.rip_done = Some(r.car);
        }
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
    }
}
