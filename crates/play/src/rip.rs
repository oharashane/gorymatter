//! A berserk spider pulls a car's roof off on purpose when its climbing did not (D-187's addition;
//! the owner, 2026-11-15: "i don't think any car should be safe (maybe cyber truck though), perhaps
//! the spider could rip the roof off? that could work for any car"; 2026-11-16: "spiders only need
//! to deliberately pull a roof off if they didn't already unintentionally while climbing on it").
//!
//! A car's roof is a panel welded to its body by a seam all round (`gmat::vehicle::SEAMS`): it
//! comes off only when what the seam carries passes its rating, as any panel's does. Climbing at a
//! car with its feet stuck (D-182) the spider tears most roofs off without meaning to (measured: 9 of
//! 11 tears 3 to 11 s after it reached the car); one still on after it has been at the car
//! `PULL_AFTER` s (the den's `pull_after`) it goes for on purpose, with its legs and its sticky feet
//! and nothing else:
//!
//! - **Climb on** (`Phase::Climb`): off its poise at the window, its feet stuck, its climbing walk
//!   (D-182) at the roof's middle and up from where it is, at `CLIMB_SPEED` of its top speed: up the
//!   car's side until `GRIP_FEET` feet are stuck to the roof. (Measured from beside the car its
//!   climbing puts feet on the roof, though its legs standing there reach no higher than 1.2 m over
//!   its hips, D-187. `Way::End`, a test's `S4K_WAY=0`, first walks round to the car's nearer end,
//!   its bonnet or its boot, `END_OUT` m out from the roof's edge, and climbs on there: off as often,
//!   and slower, the car shoved along by its boot as it came on.)
//! - **Pull** (`Phase::Pull`): poised (`poise`), every foot held where it is stuck; each foot stuck
//!   to the roof is told to draw `PULL_UP` m up and `PULL_IN` m in toward its hip in its own frame,
//!   along a path over `PULL_RAMP` s, while it stays stuck there, and its body is told up `PULL_RISE`
//!   m off its other feet: its hinges' motors pull on the roof as hard as they are (their torque, no
//!   more), its other feet pushing on the car and the ground. The seam judges: past its rating (its
//!   pull or its twist) it parts. (In the measures the climbing on mostly tore the roof first.)
//! - **Let go**: the roof off, it lets it go and goes for whoever sits inside as before. Pulling
//!   `PULL_MOST` s with the seam holding, it climbs again; after `TRIES` pulls, or `RIP_MOST` s all
//!   told, it gives the roof up.
//!
//! The cyber truck's roof is its hull's (D-52): nothing to come off, so it is never tried (the
//! owner, 2026-11-16: "cyber truck safe from spiders (for now)").

use super::*;

/// The wait (s at the car with the roof still on) before it goes for the roof on purpose: just
/// beyond the climbing's own usual tears (D-187's addition: 9 of 11 within 3.2 to 10.6 s of reaching
/// the car, the other two 30.8 and 37.1 s); 20 s at first, shortened (the owner, 2026-11-16: "ok, but
/// shorter would be better").
pub(crate) const PULL_AFTER: f32 = 11.0;
/// Where it stands at an end: its middle this far out from the roof's edge along the car (m), within
/// `STAND_NEAR` of there; how long it tries to get there (s).
const END_OUT: f32 = 2.6;
const STAND_NEAR: f32 = 0.6;
const GO_MOST: f32 = 12.0;
/// Climbing on: at this share of its top speed toward the roof's middle and `CLIMB_UP` m over it;
/// this many feet stuck to the roof and it pulls; this long and it goes round again (s).
const CLIMB_SPEED: f32 = 0.6;
const CLIMB_UP: f32 = 0.8;
const GRIP_FEET: u32 = 1;
const CLIMB_MOST: f32 = 10.0;
/// The pull: each foot on the roof drawn this far up and in toward its hip in its own frame (m), over
/// `PULL_RAMP` s, its body up `PULL_RISE` m; given up after `PULL_MOST` s; `TRIES` pulls at most.
const PULL_UP: f32 = 0.9;
const PULL_IN: f32 = 0.6;
const PULL_RAMP: f32 = 1.2;
const PULL_RISE: f32 = 0.3;
const PULL_MOST: f32 = 6.0;
const TRIES: u32 = 4;
/// All told it tries this long (s), then gives the roof up and goes for whoever is inside as before.
const RIP_MOST: f32 = 40.0;
/// Once the roof is off it holds it `LET_AFTER` s, then sets its feet down over `LET_TIME` s.
const LET_AFTER: f32 = 0.4;
const LET_TIME: f32 = 0.6;

/// A rip's number, or a test's own (`S4K_<NAME>`, tests only: the measures try several in one
/// build).
fn knob(name: &str, d: f32) -> f32 {
    if cfg!(test) {
        std::env::var(format!("S4K_{name}"))
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    } else {
        d
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    Go,
    Climb,
    Pull,
    Let,
}

/// Where it climbs on from: round at the car's nearer end (its bonnet or boot), or from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    End,
    Side,
}

/// A deliberate pull under way: the car and its roof (the panel's index), the phase and since when,
/// the end it climbs on at (+1 the car's front), how many pulls, the legs pulling and where each
/// began (its own frame), the most the seam carried while it pulled (N, N·m), when it began.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rip {
    pub(crate) car: usize,
    pub(crate) panel: usize,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) end: f32,
    pub(crate) tries: u32,
    pub(crate) legs: [bool; lab::spider::LEGS],
    pub(crate) from: [Vec3; lab::spider::LEGS],
    pub(crate) most: (f32, f32),
    pub(crate) began: u64,
}

/// What a deliberate pull came to, for a measure: its roof's rating (N, N·m), the most the seam
/// carried while it pulled (N, N·m), the seconds from its beginning, how many pulls and whether the
/// roof came off.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ripped {
    pub(crate) rating: (f32, f32),
    pub(crate) most: (f32, f32),
    pub(crate) secs: f32,
    pub(crate) tries: u32,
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

    /// Spider `i` at `pos`, berserk at car `slot` (someone in it, whose head is at `head`), at it
    /// `PULL_AFTER` s with its roof still on: its deliberate pull of the roof, the way it walks and how
    /// fast (its feet stuck as the pull's phase says); none when there is no roof to pull (none on, or
    /// given up) or the pull is over, and it goes on at the car as before.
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
                // (the nearer end: in front of the car or behind it, the way it is from its middle)
                let end = if (r.inverse() * (pos - c)).z >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let way = if knob("WAY", 1.0) > 0.5 {
                    Way::Side
                } else {
                    Way::End
                };
                let rip = Rip {
                    car: slot,
                    panel,
                    phase: if way == Way::End {
                        Phase::Go
                    } else {
                        Phase::Climb
                    },
                    since: tick,
                    end,
                    tries: 0,
                    legs: [false; lab::spider::LEGS],
                    from: [Vec3::ZERO; lab::spider::LEGS],
                    most: (0.0, 0.0),
                    began: tick,
                };
                if self.spiders[i].poise.is_some() {
                    self.poise_end(i);
                }
                self.spiders[i].rage.reach_in = None;
                self.spiders[i].rage.rip = Some(rip);
                println!(
                    "play: a spider went for the roof of a {} on purpose",
                    self.vehs[slot].model
                );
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
        let (rp, _) = pose(&self.world, roof_body)?;
        let (_, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let elapsed = (tick - rip.since) as f32 * DT;
        let to_roof = (rp + Vec3::Y * knob("CLIMB_UP", CLIMB_UP) - pos).normalize_or_zero();
        if !roof_on && rip.phase != Phase::Let {
            self.rip_off(i, slot, rip);
            return Some((to_roof, 0.0));
        }
        if rip.phase != Phase::Let && tick > rip.began + (knob("MOST", RIP_MOST) / DT) as u64 {
            self.rip_give_up(i, rip);
            return None;
        }
        match rip.phase {
            Phase::Go => {
                // (round to the nearer end, its feet free, at half its speed; there it climbs on)
                self.spiders[i].climb.sticky = false;
                let along = cr * Vec3::Z * rip.end;
                let stand = (rp + along * (half.z + knob("END_OUT", END_OUT))).with_y(pos.y);
                let off = (stand - pos).with_y(0.0);
                if off.length() > knob("STAND_NEAR", STAND_NEAR) && elapsed < GO_MOST {
                    // (round the car, not through it: aimed out to the side while beside it)
                    let c = rp.with_y(pos.y);
                    let side = cr * Vec3::X;
                    let lat = (pos - c).dot(side);
                    let lon = (pos - c).dot(along);
                    let go = if lon < half.z + 1.0 {
                        c + side * lat.signum() * (half.x + 2.6) + along * (half.z + 2.0)
                    } else {
                        stand
                    };
                    return Some(((go - pos).with_y(0.0).normalize_or_zero(), 0.5));
                }
                self.rip_phase(i, Phase::Climb);
                Some((to_roof, 0.0))
            }
            Phase::Climb => {
                self.spiders[i].climb.sticky = true;
                let gripping: [bool; lab::spider::LEGS] = std::array::from_fn(|l| {
                    self.spiders[i].climb.feet[l].is_some_and(|f| f.2 == roof_body)
                });
                let n = gripping.iter().filter(|g| **g).count() as u32;
                if n >= knob("GRIP_FEET", GRIP_FEET as f32) as u32 {
                    // (on it: poised, every foot held where it is, the ones on the roof pulling)
                    self.poise_begin(i);
                    let from: [Vec3; lab::spider::LEGS] =
                        std::array::from_fn(|l| self.foot_local(i, l));
                    let (at, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.goal = (at + Vec3::Y * knob("PULL_RISE", PULL_RISE), rot);
                        p.speed = 0.3;
                    }
                    let r = self.spiders[i].rage.rip.as_mut()?;
                    r.legs = gripping;
                    r.from = from;
                    r.tries += 1;
                    r.phase = Phase::Pull;
                    r.since = tick;
                    return Some((to_roof, 0.0));
                }
                if elapsed > knob("CLIMB_MOST", CLIMB_MOST) {
                    self.rip_again(i);
                }
                Some((to_roof, knob("CLIMB_SPEED", CLIMB_SPEED)))
            }
            Phase::Pull => {
                let load = self.vehs[slot].built.panels[rip.panel].load();
                let b = self.spiders[i].spider.build;
                let k = (elapsed / PULL_RAMP).min(1.0);
                let k = k * k * (3.0 - 2.0 * k);
                let (up, inward) = (knob("PULL_UP", PULL_UP), knob("PULL_IN", PULL_IN));
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    // (up, and in toward its hip, in the world; in its own frame)
                    let inv = p.rot.inverse();
                    for leg in 0..lab::spider::LEGS {
                        if !rip.legs[leg] {
                            continue;
                        }
                        let from = rip.from[leg];
                        let hip = b.hip(leg);
                        let toward = (p.rot * (hip - from)).with_y(0.0).normalize_or_zero();
                        let way = inv * (Vec3::Y * up + toward * inward);
                        p.pull[leg] = Some(from + way * k);
                    }
                }
                if let Some(r) = self.spiders[i].rage.rip.as_mut() {
                    r.most = (r.most.0.max(load.0), r.most.1.max(load.1));
                }
                if elapsed > knob("PULL_MOST", PULL_MOST) {
                    self.rip_again(i);
                }
                Some((to_roof, 0.0))
            }
            Phase::Let => {
                // (holding it a moment, then its feet back: let go of, it falls)
                if elapsed > LET_AFTER
                    && let Some(p) = self.spiders[i].poise.as_mut()
                {
                    p.pull = [None; lab::spider::LEGS];
                    p.speed = 0.4;
                }
                if elapsed > LET_AFTER + LET_TIME {
                    self.spiders[i].rage.rip = None;
                    self.spiders[i].rage.rip_done = Some(slot);
                    if self.spiders[i].poise.is_some() {
                        self.poise_end(i);
                    }
                    return None;
                }
                Some((to_roof, 0.0))
            }
        }
    }

    /// Spider `i`'s pull to phase `ph` from now.
    fn rip_phase(&mut self, i: usize, ph: Phase) {
        let tick = self.tick;
        if let Some(r) = self.spiders[i].rage.rip.as_mut() {
            r.phase = ph;
            r.since = tick;
        }
    }

    /// Spider `i`'s pull not done: off its poise and climbing again, or after `TRIES` pulls the roof
    /// given up (noted, for a measure).
    fn rip_again(&mut self, i: usize) {
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        let Some(r) = self.spiders[i].rage.rip else {
            return;
        };
        if r.tries >= knob("TRIES", TRIES as f32) as u32 {
            self.rip_give_up(i, r);
            return;
        }
        self.rip_phase(i, Phase::Climb);
    }

    /// Spider `i` gives the roof up (noted, for a measure): off its poise, its feet as its brain says.
    fn rip_give_up(&mut self, i: usize, r: Rip) {
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        self.rip_note(i, r, false);
        self.spiders[i].rage.rip = None;
        self.spiders[i].rage.rip_done = Some(r.car);
        println!(
            "play: a spider gave up on the roof of a {} after {} pulls",
            self.vehs[r.car].model, r.tries
        );
    }

    /// Spider `i`'s pull's roof came off: noted, and it lets go.
    fn rip_off(&mut self, i: usize, slot: usize, r: Rip) {
        self.rip_note(i, r, true);
        println!(
            "play: a spider pulled the roof off a {} on purpose: it carried {:.1} kN and {:.1} kN·m at most, {:.1} s after it went for it, {} pulls",
            self.vehs[slot].model,
            r.most.0 / 1000.0,
            r.most.1 / 1000.0,
            (self.tick - r.began) as f32 * DT,
            r.tries
        );
        self.rip_phase(i, Phase::Let);
    }

    /// What spider `i`'s pull came to, noted for a measure.
    fn rip_note(&mut self, i: usize, r: Rip, off: bool) {
        let (breaks, twist) = self.vehs[r.car]
            .built
            .panels
            .get(r.panel)
            .map_or((0.0, 0.0), |p| (p.breaks, p.twist));
        let secs = (self.tick - r.began) as f32 * DT;
        self.spiders[i].rage.ripped.push(Ripped {
            rating: (breaks, twist),
            most: r.most,
            secs,
            tries: r.tries,
            off,
        });
    }
}
