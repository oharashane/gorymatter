//! A berserk spider tears the door off a car to get at whoever sits by it (D-208; the owner,
//! 2026-11-27: "it would be cool if the spider just rips apart the car driven by players: rips the
//! door off, rips the roof off if needed, rips anything to get to the player").
//!
//! A car's door is a panel latched shut and hung on a hinge (`gmat::vehicle`): its latch lets go
//! when it carries more than its rating, and the hinge tears when it carries more than the door's
//! `breaks` (N) or, against its stop, more than its twist (N·m). Nothing here takes a door off: the
//! spider grips it with a foot (D-187's gripping feet) and pulls with that leg's motors, braced on
//! its other feet, and the latch and the hinge judge what they carry as they do in a crash.
//!
//! - **What it goes for** (`tear_way`): at a car going slower than `SLOW` with someone in it and no
//!   way in near them yet (no broken window, no open doorway), the door nearest them still hanging.
//!   A hull car's doors are its hull's (the cyber truck, D-52: never tried). A door that held
//!   `TRIES` pulls is given up, and it goes for the roof at once (`rip`); on top of the car it goes
//!   for the roof as before.
//! - **Stand** (`Phase::Stand`): out from the door, turned by its walk to face the car.
//! - **Grip** (`Phase::Grip`): poised (`poise`), its body moved by its legs until the nearer front
//!   foot reaches the door where it hangs now (shut, or swung: its latch often gives to the first
//!   knock), that foot swung onto it and gripping it.
//! - **Pull** (`Phase::Pull`): each foot gripping the door drawn `PULL_IN` m toward its hip (out from the car and along
//!   toward the hinge: the way the door swings, and past its stop the way that wrenches it) while its
//!   body backs `BACK` m away on its other feet. The latch gives, the door swings to its stop, the
//!   hinge tears. Before the pull the other front foot is swung onto the door too if it reaches
//!   (the owner, 2026-11-28, "yes" to both front feet); `HAUL_AFTER` s into the pull its body is
//!   walked back out from the car with those legs left to straighten (the haul). Its grip broken or `PULL_MOST` s gone, it grips again.
//! - **Let go** (`Phase::Let`): the door off, held a moment, dropped; the doorway is then an opening
//!   like a broken window's (`doorways`) and its head goes in as through one (`rage`).

use super::*;

/// A door within this of the head of whoever sits inside (m) is theirs; the car slower than `SLOW`
/// m/s for it to begin, and left alone again faster than `FAST`.
const DOOR_NEAR: f32 = 2.0;
const SLOW: f32 = 1.5;
const FAST: f32 = 4.0;
/// Where it grips: this share of the door's half length from its middle toward its free edge, this
/// share of its half height up, `GRIP_IN` m into its face (so the foot meets it).
const GRIP_ALONG: f32 = 0.7;
const GRIP_UP: f32 = 0.3;
const GRIP_IN: f32 = 0.02;
/// Where it stands: its middle `STAND_OUT` m out from the door's middle; within `STAND_NEAR` m of there (or after `GO_MOST` s) it is poised.
const STAND_OUT: f32 = 2.7;
/// There it turns to face the car (its facing's share along the way in at least `FACING`), walking
/// at `TURN_SPEED` of its top speed.
const FACING: f32 = 0.92;
const TURN_SPEED: f32 = 0.12;
const STAND_NEAR: f32 = 0.7;
const GO_MOST: f32 = 10.0;
/// Poised at the door, its body is moved until the nearer front foot's comfortable place is within
/// `REACH_OK` m of the door (`SQUARE` s at most); then that foot is drawn back `READY_BACK` m and up
/// `READY_UP` m over `READY_TIME` s, clear of the car it walked up against, and swung onto the door
/// (lifted `SWING_LIFT` m, over `SWING_TIME` s); not gripping the door `GRIP_WAIT` s after it lands,
/// it swings again; after `SWINGS` swings or `GRIP_MOST` s the try is over.
const REACH_OK: f32 = 0.3;
/// Its comfortable reach at the door's height, as a share of its rest foot's; a foot that lands
/// short has its aim carried past by `FEEL` of its miss a second, `FEEL_MOST` m at most.
const REACH_SHARE: f32 = 0.9;
const FEEL: f32 = 3.0;
const FEEL_MOST: f32 = 0.5;
const SQUARE: f32 = 2.5;
const READY_BACK: f32 = 0.4;
const READY_UP: f32 = 0.45;
const READY_TIME: f32 = 0.6;
const SWING_LIFT: f32 = 0.15;
const SWING_TIME: f32 = 0.8;
const GRIP_WAIT: f32 = 1.5;
/// The foot takes hold only within this of the door's face (m).
const AT_DOOR: f32 = 0.12;
const SWINGS: u32 = 3;
const GRIP_MOST: f32 = 16.0;
/// The pull: the foot drawn this far toward its hip and up (m) over `PULL_RAMP` s, its body backed
/// `BACK` m away; `PULL_MOST` s a pull, `TRIES` pulls, `TEAR_MOST` s all told.
const PULL_IN: f32 = 1.1;
const PULL_UP: f32 = 0.1;
const PULL_RAMP: f32 = 0.8;
const BACK: f32 = 0.5;
const PULL_MOST: f32 = 6.0;
const PULL_MOST_HAUL: f32 = 9.0;
/// The second front foot goes onto the door too when the door is within this of where it stands
/// easily (m). `HAUL_AFTER` s into a pull its body is walked back `HAUL` m out from the car at
/// `HAUL_SPEED` m/s, its feet on the door kept, their legs left to straighten.
const SECOND_REACH: f32 = 0.7;
/// The quartering stand: turned this far (rad) off the way in, the door's middle at `QUARTER_AT`
/// in its own frame (m: 28 degrees off its side, 1.6 m out from its front hips).
const QUARTER: f32 = 1.05;
const QUARTER_AT: [f32; 3] = [1.74, 0.0, 0.95];
const HAUL_AFTER: f32 = 2.0;
const HAUL: f32 = 1.6;
const HAUL_SPEED: f32 = 0.5;
const TRIES: u32 = 3;
const TEAR_MOST: f32 = 45.0;
/// The door off, it holds it `LET_AFTER` s, then lets go and sets its foot down over `LET_TIME` s.
const LET_AFTER: f32 = 0.5;
const LET_TIME: f32 = 0.7;
/// A door swung further than this (rad) leaves its doorway open.
const AJAR: f32 = 0.9;

/// A tear's number, or a test's own (`TEARK_<NAME>`, tests only: the measures try several in one
/// build).
pub(crate) fn knob(name: &str, d: f32) -> f32 {
    if cfg!(test) {
        std::env::var(format!("TEARK_{name}"))
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    } else {
        d
    }
}

/// Both front feet and the haul (D-208's addition; the owner, 2026-11-28, "yes" to both front
/// feet): `PLAY_SPIDER_TEAR_TWO=1`. Off: measured, it took fewer doors off than one foot's pull.
fn two_mode() -> u8 {
    static T: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *T.get_or_init(|| {
        std::env::var("PLAY_SPIDER_TEAR_TWO")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0)
    })
}

/// `PLAY_SPIDER_TEAR_TWO=1`: both front feet and the haul.
fn two_feet() -> bool {
    two_mode() == 1
}

/// `PLAY_SPIDER_TEAR_TWO=2`: the quartering stand (D-208's second addition): turned `QUARTER` rad
/// off the way in, so the door stands at its front quarter where the first and second legs of one
/// side both reach it (their swings overlap between about 24 and 32 degrees off its side), those
/// two the feet for the door.
fn quartering() -> bool {
    two_mode() == 2
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    Stand,
    Grip,
    Pull,
    Let,
}

/// A door being torn off: the car and the door (the panel's index), the phase and since when, the
/// legs gripping it and where each foot was when the pull began (its own frame), how many pulls, when it began.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tear {
    pub(crate) car: usize,
    pub(crate) panel: usize,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) legs: [bool; lab::spider::LEGS],
    pub(crate) from: [Vec3; lab::spider::LEGS],
    pub(crate) swung: Option<(u64, usize)>,
    pub(crate) swings: u32,
    pub(crate) stepped: bool,
    pub(crate) second_done: bool,
    pub(crate) pair: [usize; 2],
    pub(crate) back: Vec3,
    pub(crate) tries: u32,
    pub(crate) began: u64,
    pub(crate) note: Torn,
}

/// What a tear came to, for a measure: the door's ratings (its latch N, its hinge N and N·m), the
/// most each carried while it pulled, the most its gripping foot's grip carried (N), when the latch
/// gave and when the door came off (s from the beginning), how many pulls.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Torn {
    pub(crate) rating: (f32, f32, f32),
    pub(crate) most: (f32, f32, f32),
    pub(crate) grip: f32,
    pub(crate) unlatched: Option<f32>,
    pub(crate) off: Option<f32>,
    pub(crate) secs: f32,
    pub(crate) tries: u32,
}

/// A door as it hangs now: its body, its middle, its outward way, the way from its hinge to its
/// free edge and its up (the world), its half length that way and half height.
struct Door {
    body: BodyId,
    c: Vec3,
    n: Vec3,
    free: Vec3,
    up: Vec3,
    half_thin: f32,
    half_free: f32,
    half_up: f32,
}

impl Game {
    /// Car `slot`'s door nearest `near` still hanging (a hinged panel whose id begins `door`), within
    /// `DOOR_NEAR` of it.
    pub(crate) fn car_door(&self, slot: usize, near: Vec3) -> Option<usize> {
        let v = &self.vehs[slot];
        v.built
            .panels
            .iter()
            .enumerate()
            .filter(|(_, p)| p.id.starts_with("door") && p.weld.is_some())
            .filter(|(_, p)| {
                v.file
                    .panels
                    .iter()
                    .any(|s| s.id == p.id && s.hinge.is_some())
            })
            .filter_map(|(k, p)| pose(&self.world, p.body).map(|(c, _)| (k, c.distance(near))))
            .filter(|(_, d)| *d < DOOR_NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    /// Car `slot`'s door `panel` as it hangs now.
    fn door(&self, slot: usize, panel: usize) -> Option<Door> {
        let v = &self.vehs[slot];
        let p = v.built.panels.get(panel)?;
        let spec = v.file.panels.iter().find(|s| s.id == p.id)?;
        let hinge = spec.hinge.as_ref()?;
        let (c, r) = pose(&self.world, p.body)?;
        let half = Vec3::from(spec.size) / 2.0;
        let axis = Vec3::from(hinge.axis).normalize_or(Vec3::Y);
        let off = Vec3::from(hinge.at) - Vec3::from(spec.at);
        let free = -(off - axis * off.dot(axis)).normalize_or(Vec3::Z);
        // (its thin way, out from the car as built: its place against the car's middle)
        let thin = axis.cross(free).normalize_or(Vec3::X);
        let thin = if thin.dot(Vec3::from(spec.at)) < 0.0 {
            -thin
        } else {
            thin
        };
        Some(Door {
            body: p.body,
            c,
            n: r * thin,
            free: r * free,
            up: r * axis,
            half_thin: half.dot(thin.abs()),
            half_free: half.dot(free.abs()),
            half_up: half.dot(axis.abs()),
        })
    }

    /// Car `slot`'s doorways left open: each door torn off (or swung further than `AJAR`), as the
    /// opening a broken pane leaves (`windows::Pane`, not whole): the door's place and its glass's
    /// over it, in the car's frame as built.
    pub(crate) fn doorways(&self, slot: usize) -> Vec<crate::windows::Pane> {
        let v = &self.vehs[slot];
        let Some((cp, cr)) = pose(&self.world, v.built.chassis) else {
            return Vec::new();
        };
        if v.file.chassis.hull.is_some() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (i, p) in v.built.panels.iter().enumerate() {
            if !p.id.starts_with("door") {
                continue;
            }
            let Some(spec) = v.file.panels.iter().find(|s| s.id == p.id) else {
                continue;
            };
            if spec.hinge.is_none() {
                continue;
            }
            let open = p.weld.is_none()
                || p.hinge_angle(&self.world)
                    .is_some_and(|a| a.abs() > knob("AJAR", AJAR));
            if !open {
                continue;
            }
            // (the door and whatever glass it carried: their box in the car's frame)
            let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
            for s in v
                .file
                .panels
                .iter()
                .filter(|s| s.id == p.id || s.on.as_deref() == Some(p.id.as_str()))
            {
                let (at, half) = (Vec3::from(s.at), Vec3::from(s.size) / 2.0);
                lo = lo.min(at - half);
                hi = hi.max(at + half);
            }
            let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
            let at = Vec3::from(spec.at);
            // (across the car or along it: the way it faces is the thin way of the door)
            let size = Vec3::from(spec.size);
            let (n, u, c) = if size.x <= size.z {
                (
                    Vec3::X * at.x.signum(),
                    Vec3::Z * half.z,
                    Vec3::new(at.x, mid.y, mid.z),
                )
            } else {
                (
                    Vec3::Z * at.z.signum(),
                    Vec3::X * half.x,
                    Vec3::new(mid.x, mid.y, at.z),
                )
            };
            out.push(crate::windows::Pane {
                glass: crate::windows::Glass::Panel(i),
                c: cp + cr * c,
                n: cr * n,
                u: cr * u,
                v: cr * Vec3::Y * half.y,
                // (no thickness: what marks an open doorway, `rage::reach_poised`)
                thick: 0.0,
                whole: false,
                blows: 0,
            });
        }
        out
    }

    /// Spider `i` at `pos`, berserk at car `slot` with someone in it whose head is at `head`: its
    /// tearing of the door by them, the way it walks and how fast; none when there is no door to
    /// tear (a way in is open, none hangs by them, it held) or the tear is over, and it goes on at
    /// the car as before.
    pub(crate) fn tear_way(
        &mut self,
        i: usize,
        slot: usize,
        pos: Vec3,
        head: Vec3,
    ) -> Option<(Vec3, f32)> {
        let tick = self.tick;
        if !self.den.tune.tear || self.vehs[slot].file.chassis.hull.is_some() {
            return None;
        }
        let speed = self.car_box(slot)?.2.with_y(0.0).length();
        let mut tear = match self.spiders[i].rage.tear {
            Some(t) if t.car == slot => t,
            _ => {
                if speed > knob("SLOW", SLOW) {
                    return None;
                }
                // (a way in already: a broken pane or an open doorway near them)
                let near = crate::rage::STRIKE_NEAR;
                if self
                    .panes(slot)
                    .into_iter()
                    .chain(self.doorways(slot))
                    .any(|p| !p.whole && p.c.distance(head) < near)
                {
                    return None;
                }
                let panel = self.car_door(slot, head)?;
                if self.spiders[i].rage.tear_done.contains(&(slot, panel)) {
                    return None;
                }
                let p = &self.vehs[slot].built.panels[panel];
                let rating = (p.latch_load().map_or(0.0, |l| l.1), p.breaks, p.twist);
                let id = p.id.clone();
                let t = Tear {
                    car: slot,
                    panel,
                    phase: Phase::Stand,
                    since: tick,
                    legs: [false; lab::spider::LEGS],
                    from: [Vec3::ZERO; lab::spider::LEGS],
                    swung: None,
                    swings: 0,
                    stepped: false,
                    second_done: false,
                    pair: [0, 4],
                    back: Vec3::ZERO,
                    tries: 0,
                    began: tick,
                    note: Torn {
                        rating,
                        ..Torn::default()
                    },
                };
                if self.spiders[i].poise.is_some() {
                    self.poise_end(i);
                }
                self.spiders[i].rage.reach_in = None;
                self.spiders[i].rage.tear = Some(t);
                println!(
                    "play: a spider went for a door of a {} ({})",
                    self.vehs[slot].model, id
                );
                t
            }
        };
        let elapsed = (tick - tear.since) as f32 * DT;
        let all = (tick - tear.began) as f32 * DT;
        let on = self.vehs[slot].built.panels[tear.panel].weld.is_some();
        if !on && tear.phase != Phase::Let {
            tear.note.off = Some(all);
            tear.note.tries = tear.tries;
            println!(
                "play: a spider tore a door off a {}: its latch carried {:.1} of {:.1} kN, its hinge {:.1} of {:.1} kN and {:.1} of {:.1} kN·m at most, {:.1} s after it went for it, {} pulls",
                self.vehs[slot].model,
                tear.note.most.0 / 1000.0,
                tear.note.rating.0 / 1000.0,
                tear.note.most.1 / 1000.0,
                tear.note.rating.1 / 1000.0,
                tear.note.most.2 / 1000.0,
                tear.note.rating.2 / 1000.0,
                all,
                tear.tries
            );
            tear.phase = Phase::Let;
            tear.since = tick;
            self.spiders[i].rage.tear = Some(tear);
            return Some((Vec3::ZERO, 0.0));
        }
        if tear.phase != Phase::Let && (all > knob("MOST", TEAR_MOST) || speed > FAST) {
            self.tear_end(i, tear, speed <= FAST);
            return None;
        }
        let Some(d) = self.door(slot, tear.panel) else {
            self.tear_end(i, tear, true);
            return None;
        };
        // (where it stands: square to the car's side as the door was built, toward the hinge, its
        // free-side front leg's foot on the grip point)
        let (_, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let closed_n = {
            let v = &self.vehs[slot];
            let spec = v
                .file
                .panels
                .iter()
                .find(|s| s.id == v.built.panels[tear.panel].id)?;
            let size = Vec3::from(spec.size);
            if size.x <= size.z {
                cr * Vec3::X * spec.at[0].signum()
            } else {
                cr * Vec3::Z * spec.at[2].signum()
            }
        };
        let inward = -closed_n.with_y(0.0).normalize_or(-closed_n);
        let rot = Quat::from_rotation_y(inward.x.atan2(inward.z));
        let grip = d.c
            + d.n * (d.half_thin - GRIP_IN)
            + d.free * d.half_free * knob("GRIP_ALONG", GRIP_ALONG)
            + d.up * d.half_up * knob("GRIP_UP", GRIP_UP);
        let b = self.spiders[i].spider.build;
        match tear.phase {
            Phase::Stand => {
                self.spiders[i].climb.sticky = false;
                // (quartering: the door at its front left quarter, `QUARTER_AT` from its middle in
                // its own frame; else square on, out from the door)
                let (heading, stand) = if quartering() {
                    let heading = Quat::from_rotation_y(-knob("QUARTER", QUARTER)) * inward;
                    let rot = Quat::from_rotation_y(heading.x.atan2(heading.z));
                    (heading, (d.c - rot * Vec3::from(QUARTER_AT)).with_y(pos.y))
                } else {
                    (
                        inward,
                        (d.c + closed_n * knob("STAND_OUT", STAND_OUT)).with_y(pos.y),
                    )
                };
                tear.pair = if quartering() { [0, 1] } else { [0, 4] };
                let off = (stand - pos).with_y(0.0);
                if off.length() > knob("STAND_NEAR", STAND_NEAR) && elapsed < GO_MOST {
                    // (round the car, not through it: aimed further out while on its far side)
                    let behind = (pos - d.c).dot(closed_n) < 0.0;
                    let go = if behind {
                        stand + closed_n * 2.5
                    } else {
                        stand
                    };
                    self.spiders[i].rage.tear = Some(tear);
                    return Some(((go - pos).with_y(0.0).normalize_or_zero(), 0.6));
                }
                // (turned to face the car by its walk: a poise does not turn it far)
                let facing = self.spiders[i].spider.torso_state(&self.world).1 * Vec3::Z;
                let err = facing.with_y(0.0).normalize_or_zero().dot(heading);
                if err < knob("FACING", FACING) && elapsed < GO_MOST {
                    self.spiders[i].rage.tear = Some(tear);
                    return Some((heading, TURN_SPEED));
                }
                // (poised there, its front pair kept for the door)
                self.poise_begin(i);
                let mut keep = [false; lab::spider::LEGS];
                keep[tear.pair[0]] = true;
                keep[tear.pair[1]] = true;
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    p.speed = 0.5;
                    p.restep = Some(crate::poise::Restep {
                        far: 0.5,
                        out: 0.85,
                        keep,
                        lost: Some(0.25),
                        level: None,
                    });
                }
                tear.phase = Phase::Grip;
                tear.since = tick;
                tear.swung = None;
                tear.swings = 0;
            }
            Phase::Grip => {
                if self.spiders[i].poise.is_none() {
                    self.poise_begin(i);
                }
                let on: [bool; lab::spider::LEGS] = std::array::from_fn(|l| {
                    self.spiders[i].climb.feet[l].is_some_and(|f| f.2 == d.body)
                        && self.spiders[i].climb.grips[l].is_some()
                });
                // (the front foot nearer the door, and the point of the door nearest where that
                // foot comfortably stands, from where its body is now)
                let (at, now, _, _) = self.spiders[i].spider.torso_state(&self.world);
                let both = on[tear.pair[0]] && on[tear.pair[1]];
                let (leg, comfort, near) = tear
                    .pair
                    .into_iter()
                    // (the one not on the door yet first: the second foot, D-208's addition)
                    .filter(|&leg| !on[leg] || both)
                    .map(|leg| {
                        // (where the foot stands easily from where its body is now: its build's
                        // rest foot, a little nearer at the door's height; a held foot stays where
                        // it is as the body moves, so it is not the measure)
                        let rest = b.rest_foot(leg);
                        let rest = b.hip(leg) + (rest - b.hip(leg)).with_y(0.0) * REACH_SHARE;
                        let comfort = (at + now * rest).with_y(grip.y);
                        // (on the door's middle plane, kept inside its edges)
                        let l = comfort - d.c;
                        let near = d.c
                            + d.free * l.dot(d.free).clamp(-0.45 * d.half_free, 0.45 * d.half_free)
                            + d.up * l.dot(d.up).clamp(-0.3 * d.half_up, 0.3 * d.half_up);
                        (leg, comfort, near)
                    })
                    .min_by(|a, b| a.1.distance(a.2).total_cmp(&b.1.distance(b.2)))
                    .unwrap();
                let gap = (near - comfort).with_y(0.0);
                let swing_due = (SWING_TIME + GRIP_WAIT + READY_TIME) / DT;
                let first = on.iter().any(|g| *g);
                if two_mode() == 0 {
                    tear.second_done = true;
                }
                if first && (both || tear.second_done) && tear.swung.is_none() {
                    // (holding it: the pull begins from where its feet are; its body backs away)
                    let from: [Vec3; lab::spider::LEGS] =
                        std::array::from_fn(|l| self.foot_local(i, l));
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.goal = (p.at - inward * knob("BACK", BACK), p.rot);
                        p.speed = 0.3;
                        p.restep = None;
                        tear.back = p.at;
                    }
                    self.spiders[i].climb.choose = None;
                    tear.legs = on;
                    tear.from = from;
                    tear.tries += 1;
                    tear.phase = Phase::Pull;
                    tear.since = tick;
                } else if let Some((t, l)) = tear.swung {
                    // (swung on and not gripping the door a while after: back off it and again)
                    if !tear.stepped && tick >= t + (READY_TIME / DT) as u64 {
                        let (hold, to) = self.hold_on(d.body, near);
                        self.poise_step(i, l, hold, to, SWING_LIFT, SWING_TIME);
                        tear.stepped = true;
                    }
                    // (the foot takes hold only at the door: let down anywhere else on its way it
                    // would grip the ground or the sill, the owner's "voluntary attachment ... per leg")
                    let foot = self.spiders[i].spider.feet(&self.world)[l];
                    let rel = foot - d.c;
                    let at_door = (rel.dot(d.n).abs() - d.half_thin) < AT_DOOR
                        && rel.dot(d.free).abs() < d.half_free
                        && rel.dot(d.up).abs() < d.half_up;
                    // (landed short of where it was sent: its aim carried on past by what it
                    // misses by, a little each tick, as a leg feels for a hold)
                    if tear.stepped
                        && !at_door
                        && let Some(p) = self.spiders[i].poise.as_mut()
                        && let lab::spider_climb::Foot::Held {
                            on: Some(body),
                            at: held,
                        } = p.feet[l]
                        && body == d.body
                        && let Some((dp, dq)) = pose(&self.world, d.body)
                    {
                        let miss = dq.inverse() * (near - foot);
                        let aim = dq.inverse() * (near - dp);
                        let next = held + miss * FEEL * DT;
                        let next = aim + (next - aim).clamp_length_max(FEEL_MOST);
                        p.feet[l] = lab::spider_climb::Foot::Held {
                            on: Some(body),
                            at: next,
                        };
                    }
                    let mut choose = [None; lab::spider::LEGS];
                    if !at_door {
                        choose[l] = Some(false);
                    }
                    self.spiders[i].climb.choose = Some(choose);
                    if tick > t + swing_due as u64 {
                        if cfg!(test) && std::env::var_os("TEAR_SAY").is_some() {
                            let s = &self.spiders[i];
                            let foot = s.spider.feet(&self.world)[l];
                            println!(
                                "tear: swing {} leg {l} ended {:.2} m out from the door's face, {:.2} along, {:.2} up, gap {:.2}, stuck to {:?}, grip {}, foot {:?}",
                                tear.swings,
                                (foot - d.c).dot(d.n) - d.half_thin,
                                (foot - d.c).dot(d.free),
                                (foot - d.c).dot(d.up),
                                gap.length(),
                                s.climb.feet[l].map(|f| self.vehs[slot]
                                    .built
                                    .panels
                                    .iter()
                                    .find(|p| p.body == f.2)
                                    .map_or("other".to_string(), |p| p.id.clone())),
                                s.climb.grips[l].is_some(),
                                s.poise.as_ref().map(|p| p.feet[l]),
                            );
                        }
                        tear.swung = None;
                        if first {
                            // (the second foot had its swing, on the door or not)
                            tear.second_done = true;
                        } else {
                            tear.swings += 1;
                        }
                    }
                } else if first {
                    // (one foot on it: the other front foot onto the door too if it reaches, the
                    // owner's "yes" to both front feet; out of its reach, one foot pulls)
                    if gap.length() < knob("SECOND_REACH", SECOND_REACH) {
                        let ready = self.foot_local(i, leg) + Vec3::new(0.0, READY_UP, -READY_BACK);
                        self.poise_raise(i, leg, ready, READY_TIME, 0.3);
                        tear.swung = Some((tick, leg));
                        tear.stepped = false;
                    } else {
                        tear.second_done = true;
                    }
                } else if tear.swings >= SWINGS || elapsed > knob("GRIP_MOST", GRIP_MOST) {
                    tear.tries += 1;
                    if !self.tear_again(i, &mut tear) {
                        return None;
                    }
                } else if gap.length() < knob("REACH_OK", REACH_OK)
                    || elapsed > knob("SQUARE", SQUARE) * (tear.swings + 1) as f32
                {
                    // (in reach: the foot drawn back and up clear of the car, then onto the door)
                    let ready = self.foot_local(i, leg) + Vec3::new(0.0, READY_UP, -READY_BACK);
                    self.poise_raise(i, leg, ready, READY_TIME, 0.3);
                    tear.swung = Some((tick, leg));
                    tear.stepped = false;
                } else if let Some(p) = self.spiders[i].poise.as_mut() {
                    // (not in reach: its body moved by its legs until it is)
                    p.goal = (p.at + gap.clamp_length_max(0.3), p.rot);
                }
            }
            Phase::Pull => {
                let p = &self.vehs[slot].built.panels[tear.panel];
                let m = &mut tear.note.most;
                match p.latch_load() {
                    Some((l, _)) => m.0 = m.0.max(l),
                    None => {
                        let l = p.load();
                        *m = (m.0, m.1.max(l.0), m.2.max(l.1));
                        if tear.note.unlatched.is_none() {
                            tear.note.unlatched = Some(all);
                        }
                    }
                }
                let weight = crate::spider::grip_now() * b.mass() * 9.81;
                let k = (elapsed / PULL_RAMP).min(1.0);
                let k = k * k * (3.0 - 2.0 * k);
                let (inw, up) = (knob("PULL_IN", PULL_IN), knob("PULL_UP", PULL_UP));
                let (haul_after, pull_most) = if two_feet() {
                    (knob("HAUL_AFTER", HAUL_AFTER), PULL_MOST_HAUL)
                } else {
                    (f32::INFINITY, knob("PULL_MOST", PULL_MOST))
                };
                let mut holding = false;
                for leg in 0..lab::spider::LEGS {
                    if !tear.legs[leg] {
                        continue;
                    }
                    let s = &self.spiders[i];
                    if s.climb.feet[leg].is_some_and(|f| f.2 == d.body) {
                        holding = true;
                    }
                    tear.note.grip = tear.note.grip.max(s.climb.need[leg] * weight);
                    let from = tear.from[leg];
                    let toward = (b.hip(leg) - from).with_y(0.0).normalize_or_zero();
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        p.pull[leg] = if elapsed < haul_after {
                            Some(from + (toward * inw + Vec3::Y * up) * k)
                        } else {
                            // (the haul: the leg left to follow its hold, so it straightens)
                            None
                        };
                    }
                }
                // (the haul: its body walked back out from the car on its other feet, the legs on
                // the door drawn straight and taut: what they carry then is their hinges' and their
                // grips' to bear, not their motors' alone)
                if elapsed >= haul_after
                    && let Some(p) = self.spiders[i].poise.as_mut()
                {
                    p.goal = (tear.back - inward * knob("HAUL", HAUL), p.rot);
                    p.speed = HAUL_SPEED;
                    if p.restep.is_none() {
                        p.restep = Some(crate::poise::Restep {
                            far: 0.5,
                            out: 0.85,
                            keep: tear.legs,
                            lost: Some(0.25),
                            level: None,
                        });
                    }
                }
                if (!holding && elapsed > 0.2) || elapsed > pull_most {
                    if !self.tear_again(i, &mut tear) {
                        return None;
                    }
                }
            }
            Phase::Let => {
                if elapsed > LET_AFTER
                    && let Some(p) = self.spiders[i].poise.as_mut()
                    && p.pull.iter().any(Option::is_some)
                {
                    p.pull = [None; lab::spider::LEGS];
                    for leg in 0..lab::spider::LEGS {
                        if tear.legs[leg] {
                            let to = b.rest_foot(leg) + Vec3::Y * 0.5;
                            self.poise_raise(i, leg, to, LET_TIME, 0.0);
                        }
                    }
                }
                if elapsed > LET_AFTER + LET_TIME {
                    self.tear_end(i, tear, true);
                    return None;
                }
            }
        }
        self.spiders[i].rage.tear = Some(tear);
        Some((inward, 0.0))
    }

    /// Spider `i`'s pull not done: off the door and gripping again from where it stands to, or after
    /// `TRIES` pulls the door given up. Whether it goes on.
    fn tear_again(&mut self, i: usize, tear: &mut Tear) -> bool {
        self.spiders[i].climb.choose = None;
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        if tear.tries >= knob("TRIES", TRIES as f32) as u32 {
            self.tear_end(i, *tear, true);
            return false;
        }
        tear.phase = Phase::Stand;
        tear.second_done = false;
        tear.since = self.tick;
        true
    }

    /// Spider `i`'s tear over (noted, for a measure): off its poise; `done`, the door is not gone
    /// for again (off, or it held: then the roof at once, `rage`).
    fn tear_end(&mut self, i: usize, mut tear: Tear, done: bool) {
        self.spiders[i].climb.choose = None;
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        tear.note.secs = (self.tick - tear.began) as f32 * DT;
        tear.note.tries = tear.tries;
        let held = tear.note.off.is_none();
        let r = &mut self.spiders[i].rage;
        r.tear = None;
        r.torn.push(tear.note);
        if done {
            r.tear_done.push((tear.car, tear.panel));
            // (the wait before the roof: over if the door held, from now if it is off)
            if held {
                r.door_held = Some(tear.car);
            } else {
                r.at_car = Some((tear.car, self.tick));
            }
        }
        if held {
            println!(
                "play: a spider gave up on a door of a {} after {} pulls: its latch carried {:.1} of {:.1} kN, its hinge {:.1} of {:.1} kN and {:.1} of {:.1} kN·m at most",
                self.vehs[tear.car].model,
                tear.tries,
                tear.note.most.0 / 1000.0,
                tear.note.rating.0 / 1000.0,
                tear.note.most.1 / 1000.0,
                tear.note.rating.1 / 1000.0,
                tear.note.most.2 / 1000.0,
                tear.note.rating.2 / 1000.0,
            );
        }
    }
}

#[cfg(test)]
impl Game {
    /// For a trace: which of spider `i`'s feet are stuck to car `slot`'s door, which grip it, and
    /// the most any pulling foot's grip carries of what it holds.
    pub(crate) fn tear_said(&self, i: usize, slot: usize) -> String {
        let Some(t) = self.spiders[i].rage.tear else {
            return String::new();
        };
        let s = &self.spiders[i];
        let body = self.vehs[slot].built.panels[t.panel].body;
        let on: Vec<usize> = (0..lab::spider::LEGS)
            .filter(|&l| s.climb.feet[l].is_some_and(|f| f.2 == body))
            .collect();
        let grips: Vec<usize> = on
            .iter()
            .copied()
            .filter(|&l| s.climb.grips[l].is_some())
            .collect();
        let need = on.iter().map(|&l| s.climb.need[l]).fold(0.0, f32::max);
        let angle = self.vehs[slot].built.panels[t.panel]
            .hinge_angle(&self.world)
            .map_or(0.0, f32::to_degrees);
        format!(
            "feet on the door {on:?} gripping {grips:?} need {need:.2}, swung {angle:.0} degrees"
        )
    }
}
