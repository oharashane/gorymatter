//! A spider moving its body by its legs with its feet held where they stand (D-187; the owner,
//! 2026-11-15: "it should break the glass with its legs and actually reach its pinchers into the car
//! to get the player, i just want to make sure we're keep aiming for that kind of realistic
//! physicality, not just the typical programmatic shortcuts done with video games").
//!
//! The walk (`lab::spider_gait`) moves the body by stepping; a poise moves it by its legs alone:
//! each foot is held at a point of what it stands on (stuck there by `spider::stick_feet`, D-182) or
//! swung along a path to a new one, and every tick each leg's three hinges are aimed (`foot_angles`)
//! to put its foot there with the body where it means to be next: a body pose eased toward a goal no
//! faster than `Poise::speed`. Nothing moves the body but the legs' motors pushing on what the feet
//! hold (AGENTS rule 1: a controller that picks joint targets is physics); where a leg cannot reach,
//! its hinges stop at their travel and the body goes no further. A leg may also be told to pull its
//! foot toward a point of its own frame while the foot stays stuck where it is (`Poise::pull`): its
//! motors then pull on what it holds as hard as they are (a roof's edge, `rage`'s rip).
//!
//! Three moves use it: reaching the head in through an opening at whoever sits in a car (`rage`),
//! gripping a roof's edge and pulling it off (`rage`), and getting from the floor onto a wall (`wall`).

use super::*;
use lab::spider::{self as sp, Build};
use lab::spider_gait::foot_angles;

/// A foot: held at a point of what it stands on (`on`, a body that moves, else the world's statics;
/// `at` in that body's frame, or the world's), swinging from where it was (the world) to a point
/// of something, lifted `lift` m at the middle of its path, `t` of `dur` s along; or raised off
/// everything, moved from `from` to `to` in the spider's own frame over `dur` s (it sticks to
/// nothing then: a front leg held up out of the way, a leg drawing back).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Foot {
    Up {
        from: Vec3,
        to: Vec3,
        t: f32,
        dur: f32,
    },
    Held {
        on: Option<BodyId>,
        at: Vec3,
    },
    Swing {
        from: Vec3,
        on: Option<BodyId>,
        to: Vec3,
        lift: f32,
        t: f32,
        dur: f32,
    },
}

/// A spider poised: its feet, the body pose it aims at now and the goal it eases toward (its
/// cephalothorax's middle and turn), how fast (m/s, rad/s), a pull a leg makes on its own (a point
/// of the spider's frame its foot is drawn toward) and the angles it last set.
#[derive(Clone, Debug)]
pub(crate) struct Poise {
    pub(crate) feet: [Foot; sp::LEGS],
    pub(crate) at: Vec3,
    pub(crate) rot: Quat,
    pub(crate) goal: (Vec3, Quat),
    pub(crate) speed: f32,
    pub(crate) turn: f32,
    pub(crate) pull: [Option<Vec3>; sp::LEGS],
    pub(crate) q: [f32; sp::JOINTS],
    /// Feet re-planted as the body goes (`Restep`), none while a move places them itself.
    pub(crate) restep: Option<Restep>,
    /// What the legs aim past the aim to bring the body to it against its weight and what it leans
    /// on: the body's lag behind its aim summed over time (`TRIM_GAIN` a second, at most `TRIM_MOST`
    /// m and `TRIM_TURN` rad), as a muscle tightens on a load it does not lift.
    pub(crate) trim: Vec3,
    pub(crate) trim_turn: Vec3,
    /// Its down for re-planting (where a foot is brought onto what is under it): the world's when
    /// none, its own on a wall (`wall`).
    pub(crate) down: Option<Vec3>,
}

/// The trim's gain (a share of the lag a second) and its most (m, rad).
const TRIM_GAIN: f32 = 1.5;
const TRIM_MOST: f32 = 0.25;
const TRIM_TURN: f32 = 0.3;

/// Re-planting as it goes: while no foot swings, the held foot farthest from where it would stand
/// under the goal (its build's rest foot drawn in to `out` of its reach, brought down onto what is
/// there) is stepped there, if that is more than `far` m; the legs in `keep` never are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Restep {
    pub(crate) far: f32,
    pub(crate) out: f32,
    pub(crate) keep: [bool; sp::LEGS],
}

/// A poise's aim goes no further than this ahead of the body (m).
const LEAD: f32 = 0.35;
/// A re-planted foot is lifted this high on its way (m) and takes this long (s).
const STEP_LIFT: f32 = 0.3;
const STEP_TIME: f32 = 0.45;

/// The middle of its fang tips in its cephalothorax's frame (`lab::spider::fangs`): what reaches.
pub(crate) fn jaws() -> Vec3 {
    let [a, b] = sp::fangs();
    (a.1 + b.1) / 2.0
}

/// Smooth 0 to 1 over 0 to 1.
fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

impl Poise {
    /// Whether leg `leg`'s foot is held (and so sticks, `spider::stick_feet`).
    pub(crate) fn holds(&self, leg: usize) -> bool {
        matches!(self.feet[leg], Foot::Held { .. })
    }

    /// Whether every foot is held (none swinging).
    pub(crate) fn planted(&self) -> bool {
        (0..sp::LEGS).all(|l| self.holds(l))
    }
}

impl Game {
    /// A point `at` of body `on` (the world's when none) in the world now.
    pub(crate) fn point_of(&self, on: Option<BodyId>, at: Vec3) -> Vec3 {
        match on.and_then(|b| pose(&self.world, b)) {
            Some((p, q)) => p + q * at,
            None => at,
        }
    }

    /// What `p` stands on within `below` m under it (a ray down), as a hold: a moving body and the
    /// point in its frame, or the world's statics and the point; none when nothing is there. The
    /// spider's own bodies are passed over.
    pub(crate) fn hold_under(
        &self,
        i: usize,
        p: Vec3,
        below: f32,
    ) -> Option<(Option<BodyId>, Vec3)> {
        let s = &self.spiders[i];
        let mine: Vec<BodyId> = s
            .spider
            .segments
            .iter()
            .copied()
            .chain([s.spider.torso, s.spider.abdomen])
            .collect();
        let ray =
            oxijolt::RayCast::new(v3(p + Vec3::Y * 0.3), (Vec3::NEG_Y * (below + 0.3)).into());
        let h = self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
            .ok()
            .flatten()?;
        let at = p + Vec3::Y * 0.3 + Vec3::NEG_Y * (below + 0.3) * h.fraction;
        Some(self.hold_on(h.body, at))
    }

    /// A hold at world point `at` of `body`: in its frame if it moves, else the world's.
    pub(crate) fn hold_on(&self, body: BodyId, at: Vec3) -> (Option<BodyId>, Vec3) {
        match self.world.body(body) {
            Ok(b) if b.motion_type() == oxijolt::MotionType::Dynamic => {
                let (p, q) = (Vec3::from(b.position()), Quat::from(b.rotation()));
                (Some(body), q.inverse() * (at - p))
            }
            _ => (None, at),
        }
    }

    /// Spider `i` poised where it stands: each foot stuck now held where it is stuck, each other foot
    /// swung down onto what is under it (or held where it is, over nothing within 1.5 m), the body
    /// aiming at its pose now. Its feet stick from now (`climb.held`).
    pub(crate) fn poise_begin(&mut self, i: usize) {
        let (pos, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
        let feet = self.spiders[i].spider.feet(&self.world);
        let stuck = self.spiders[i].climb.feet;
        let mut held = [Foot::Held {
            on: None,
            at: Vec3::ZERO,
        }; sp::LEGS];
        for leg in 0..sp::LEGS {
            let f = feet[leg];
            held[leg] = match stuck[leg] {
                Some((at, _, body)) => {
                    let (on, at) = self.hold_on(body, at);
                    Foot::Held { on, at }
                }
                None => match self.hold_under(i, f, 1.5) {
                    Some((on, at)) if (self.point_of(on, at) - f).length() < 0.05 => {
                        Foot::Held { on, at }
                    }
                    Some((on, at)) => Foot::Swing {
                        from: f,
                        on,
                        to: at,
                        lift: 0.05,
                        t: 0.0,
                        dur: 0.3,
                    },
                    None => Foot::Held { on: None, at: f },
                },
            };
        }
        let q = self.spiders[i].spider.angles(&self.world);
        let mut qa = [0.0; sp::JOINTS];
        for (k, a) in q.iter().enumerate().take(sp::JOINTS) {
            qa[k] = *a;
        }
        let s = &mut self.spiders[i];
        s.climb.held = Some(true);
        s.poise = Some(Poise {
            feet: held,
            at: pos,
            rot,
            goal: (pos, rot),
            speed: 0.4,
            turn: 0.6,
            pull: [None; sp::LEGS],
            q: qa,
            restep: None,
            trim: Vec3::ZERO,
            trim_turn: Vec3::ZERO,
            down: None,
        });
    }

    /// Spider `i` no longer poised: its walk takes its legs again from the angles the poise last
    /// set, eased over `spider::UNPOISE` s; its feet stick as its brain says.
    pub(crate) fn poise_end(&mut self, i: usize) {
        let s = &mut self.spiders[i];
        if let Some(p) = s.poise.take() {
            s.unpoise = Some((p.q, 1.0));
        }
        s.climb.held = None;
    }

    /// Spider `i`'s leg `leg` swung to point `to` of `on` (the world's when none), lifted `lift` m
    /// on the way, over `dur` s; it is held there once it lands.
    pub(crate) fn poise_step(
        &mut self,
        i: usize,
        leg: usize,
        on: Option<BodyId>,
        to: Vec3,
        lift: f32,
        dur: f32,
    ) {
        let f = self.spiders[i].spider.feet(&self.world)[leg];
        if let Some(p) = self.spiders[i].poise.as_mut() {
            p.feet[leg] = Foot::Swing {
                from: f,
                on,
                to,
                lift,
                t: 0.0,
                dur: dur.max(DT),
            };
        }
    }

    /// Where spider `i`'s leg `leg` would stand with its body at `at` turned `rot`: its build's rest
    /// foot there, its reach drawn in to `out`, brought down onto what is under it (`hold_under`); on
    /// the world's statics only, drawn in further (to half its reach at most) while something that
    /// moves (a car) is over that place, so the leg is not set down on it or under it.
    pub(crate) fn stance_under(
        &self,
        i: usize,
        leg: usize,
        at: Vec3,
        rot: Quat,
        out: f32,
    ) -> Option<(Option<BodyId>, Vec3)> {
        let b = &self.spiders[i].spider.build;
        let hip = b.hip(leg);
        let rest = b.rest_foot(leg);
        let mut k = out;
        while k >= 0.45 {
            let local = hip + (rest - hip).with_y(0.0) * k + Vec3::Y * rest.y;
            let p = at + rot * local;
            match self.hold_under(i, p + Vec3::Y * 1.0, 3.0) {
                Some((None, w)) => return Some((None, w)),
                Some(_) => k -= 0.1,
                None => return None,
            }
        }
        None
    }

    /// Where spider `i`'s leg `leg` would stand with its body at `at` turned `rot`, its reach drawn
    /// in to `out`, brought along `down` onto the nearest thing (static or not) within 2.5 m: on a
    /// wall, its own down (`wall`).
    pub(crate) fn stance_along(
        &self,
        i: usize,
        leg: usize,
        at: Vec3,
        rot: Quat,
        out: f32,
        down: Vec3,
    ) -> Option<(Option<BodyId>, Vec3)> {
        let s = &self.spiders[i];
        let b = &s.spider.build;
        let hip = b.hip(leg);
        let rest = b.rest_foot(leg);
        let local = hip + (rest - hip).with_y(0.0) * out + Vec3::Y * rest.y;
        let p = at + rot * local;
        let mine: Vec<BodyId> = s
            .spider
            .segments
            .iter()
            .copied()
            .chain([s.spider.torso, s.spider.abdomen])
            .collect();
        let down = down.normalize_or(Vec3::NEG_Y);
        let from = p - down * 1.0;
        let ray = oxijolt::RayCast::new(v3(from), (down * 3.5).into());
        let h = self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
            .ok()
            .flatten()?;
        Some(self.hold_on(h.body, from + down * 3.5 * h.fraction))
    }

    /// One tick of spider `i` poised: its body's aim eased toward its goal, each swinging foot along
    /// its path (held once it lands), and every hinge aimed to put each foot where it is held, swung
    /// or pulled with the body where it aims (`foot_angles`).
    pub(crate) fn poise_tick(&mut self, i: usize) {
        let Some(mut p) = self.spiders[i].poise.clone() else {
            return;
        };
        // (the aim eased toward the goal along a line, no faster than its speed and turn, and never
        // more than `LEAD` m ahead of where the body is: held, it waits for it)
        let (body, body_rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
        let d = p.goal.0 - p.at;
        let step = p.speed * DT;
        let next = p.at
            + if d.length() > step {
                d.normalize() * step
            } else {
                d
            };
        if (next - body).length() <= LEAD || (next - body).length() < (p.at - body).length() {
            p.at = next;
        }
        let angle = p.rot.angle_between(p.goal.1);
        let turn = p.turn * DT;
        p.rot = if angle > turn {
            p.rot.slerp(p.goal.1, turn / angle)
        } else {
            p.goal.1
        };
        // (re-planting: the foot farthest from where it would stand under the goal, D-187)
        if let Some(r) = p.restep
            && p.planted()
        {
            let mut worst: Option<(usize, f32, (Option<BodyId>, Vec3))> = None;
            for leg in 0..sp::LEGS {
                let Foot::Held { on, at } = p.feet[leg] else {
                    continue;
                };
                if r.keep[leg] || !self.spiders[i].spider.has_joint(leg * 3 + 2) {
                    continue;
                }
                let spot = match p.down {
                    Some(down) => self.stance_along(i, leg, p.goal.0, p.goal.1, r.out, down),
                    None => self.stance_under(i, leg, p.goal.0, p.goal.1, r.out),
                };
                let Some(spot) = spot else {
                    continue;
                };
                let d = (self.point_of(on, at) - self.point_of(spot.0, spot.1)).length();
                if d > r.far && worst.is_none_or(|w| d > w.1) {
                    worst = Some((leg, d, spot));
                }
            }
            if let Some((leg, _, (on, to))) = worst {
                let from = self.spiders[i].spider.feet(&self.world)[leg];
                p.feet[leg] = Foot::Swing {
                    from,
                    on,
                    to,
                    lift: STEP_LIFT,
                    t: 0.0,
                    dur: STEP_TIME,
                };
            }
        }
        // (the trim: the body's lag behind its aim, summed)
        p.trim = (p.trim + (p.at - body) * TRIM_GAIN * DT).clamp_length_max(TRIM_MOST);
        let lag = (p.rot * body_rot.inverse()).to_scaled_axis();
        if lag.is_finite() {
            p.trim_turn = (p.trim_turn + lag * TRIM_GAIN * DT).clamp_length_max(TRIM_TURN);
        }
        let aim_at = p.at + p.trim;
        let aim_rot = Quat::from_scaled_axis(p.trim_turn) * p.rot;
        let build: Build = self.spiders[i].spider.build;
        let inv = aim_rot.inverse();
        let mut q = p.q;
        for leg in 0..sp::LEGS {
            let world = match p.feet[leg] {
                Foot::Up { from, to, t, dur } => {
                    let t = (t + DT).min(dur);
                    p.feet[leg] = Foot::Up { from, to, t, dur };
                    // (in its own frame: where that is with the body where it aims)
                    aim_at + aim_rot * from.lerp(to, ease(t / dur))
                }
                Foot::Held { on, at } => self.point_of(on, at),
                Foot::Swing {
                    from,
                    on,
                    to,
                    lift,
                    t,
                    dur,
                } => {
                    let t = t + DT;
                    let s = ease(t / dur);
                    let end = self.point_of(on, to);
                    let at = from.lerp(end, s) + Vec3::Y * lift * (std::f32::consts::PI * s).sin();
                    p.feet[leg] = if t >= dur {
                        Foot::Held { on, at: to }
                    } else {
                        Foot::Swing {
                            from,
                            on,
                            to,
                            lift,
                            t,
                            dur,
                        }
                    };
                    at
                }
            };
            let local = p.pull[leg].unwrap_or(inv * (world - aim_at));
            let a = foot_angles(&build, leg, local);
            q[leg * 3..leg * 3 + 3].copy_from_slice(&a);
        }
        p.q = q;
        let s = &mut self.spiders[i];
        s.spider.set_angles(&mut self.world, &q);
        s.poise = Some(p);
    }

    /// Spider `i`'s leg `leg` raised off what it stands on to `to` in its own frame, over `dur` s,
    /// from where its foot is now; it sticks to nothing while raised.
    pub(crate) fn poise_raise(&mut self, i: usize, leg: usize, to: Vec3, dur: f32) {
        let from = self.foot_local(i, leg);
        if let Some(p) = self.spiders[i].poise.as_mut() {
            p.feet[leg] = Foot::Up {
                from,
                to,
                t: 0.0,
                dur: dur.max(DT),
            };
        }
    }

    /// Spider `i`'s leg `leg`'s foot now in the frame of the body it aims at (for a pull to start
    /// from where the foot is).
    pub(crate) fn foot_local(&self, i: usize, leg: usize) -> Vec3 {
        let s = &self.spiders[i];
        let f = s.spider.feet(&self.world)[leg];
        match &s.poise {
            Some(p) => p.rot.inverse() * (f - p.at),
            None => {
                let (pos, rot, _, _) = s.spider.torso_state(&self.world);
                rot.inverse() * (f - pos)
            }
        }
    }
}
