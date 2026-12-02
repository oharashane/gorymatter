//! A spider gets from the floor onto a wall, and from a wall onto a ceiling (D-187; the owner,
//! 2026-11-15: "i can imagine spider going from floor to wall would be tricky, i guess learning could
//! work, or scripted programming").
//!
//! D-182's climbing walk holds the spider on a wall it is already on; walking at a wall's foot with
//! its feet stuck it reared up once and fell back. This is a scripted physical controller in its
//! place, on the poise (`poise`: its feet held where they stick, its body moved by its legs' motors
//! alone, nothing put anywhere), `lab::spider_climb`'s mount (D-187's addition: shared with the
//! climb's training environment, where it is the reference a learned correction is trained on):
//!
//! - **Front feet up**: at the wall's foot (its middle within `FOOT_FROM` m of the face) its front
//!   pair are swung up onto the face over what it stands on, to either side, and stick there.
//! - **Pitch up**: its body's aim turns up toward the face, about its own across, half way and then
//!   to lying on the face (its back the face's way out, its front the way up), and rises up the face
//!   (its abdomen clear of what it stood on); its legs' torques do it against its weight, its front
//!   feet holding on and its back feet pushing.
//! - **Back feet follow**: as it goes every other foot farther than it would stand under its aim
//!   is stepped there, one at a time.
//! - **On**: lying on the face, five feet or more stuck to it: its climbing walk takes over
//!   (D-182). Not on within `WALL_MOST` s, it lets go.
//!
//! A wall to a ceiling is the same with the face it climbs as its floor and the ceiling as its wall.

use super::*;
use lab::spider as sp;
use lab::spider_climb as sc;

pub(crate) use lab::spider_climb::{FOOT_FROM, Mount, WALL_MOST};

impl Game {
    /// The face ahead of spider `i` (within `reach` m along its front, steeper than 0.7 against what
    /// it stands on): a point of it and its way out.
    pub(crate) fn face_ahead(&self, i: usize, reach: f32) -> Option<(Vec3, Vec3)> {
        let s = &self.spiders[i];
        sc::face_ahead(&self.world, &s.spider, &s.climb, reach)
    }

    /// Spider `i` begins to get onto the face at `face` (its way out `n`) from what it stands on: poised,
    /// its front pair swung up onto the face.
    pub(crate) fn mount_begin(&mut self, i: usize, face: Vec3, n: Vec3) {
        let tick = self.tick;
        let s = &mut self.spiders[i];
        let (m, p) = sc::mount_begin(&self.world, &s.spider, &s.climb, face, n, tick);
        s.climb.held = Some(true);
        s.poise = Some(p);
        s.mount = Some(m);
    }

    /// One tick of spider `i` getting onto a face (D-187): its phase's aim, its feet following, and
    /// whether it is on (then its climbing walk takes over) or has given up.
    pub(crate) fn mount_tick(&mut self, i: usize) {
        let tick = self.tick;
        let s = &mut self.spiders[i];
        let (Some(m), Some(p)) = (s.mount.as_mut(), s.poise.as_mut()) else {
            return;
        };
        let n = m.n;
        match sc::mount_tick(&self.world, &s.spider, &s.climb, m, p, tick) {
            sc::Mounted::Going => {}
            sc::Mounted::On { secs, up } => {
                // on: its climbing walk from here, the face kept as the way it wants
                s.climb.seen = Some((n, tick));
                s.mount = None;
                self.poise_end(i);
                let s = &mut self.spiders[i];
                s.climb.held = Some(true);
                s.mounted += 1;
                println!("play: a spider got onto a wall in {secs:.1} s, its middle {up:.2} m up");
            }
            sc::Mounted::GaveUp => {
                println!("play: a spider could not get onto a wall in {WALL_MOST:.0} s");
                s.mount = None;
                s.mount_failed += 1;
                self.poise_end(i);
            }
        }
    }
}

// ---------------------------------------------------------------- the learned climb

/// The climb onto a wall, learned (D-187's second addition; the owner, 2026-11-17: "a video of the
/// spider climb to get on a wall"): `lab::spider_wall`'s hand-written climb (the climbing walk at the
/// wall, at its foot the mount above, once on the climbing walk up the face) with a learned
/// correction on every hinge, every tick as the environment drives it: `policies/spider/climb-roof.gmpl`
/// (round five's crest-l it041300, trained with the move over the top, the push and the finish,
/// D-187's tenth addition; the roof climb the default since the ninth, the owner, 2026-11-27: "let's
/// try the new spider climb out too"). `PLAY_SPIDER_CLIMB` names another policy file under the repo
/// (`policies/spider/climb-roof-h.gmpl` is round four's crest-h it036400, the default before;
/// `policies/spider/climb.gmpl` the day run's climb-i it030400, D-187's fourth addition), or `ref`
/// for the hand-written climb alone.
const CLIMB_POLICY: &str = "policies/spider/climb-roof.gmpl";
/// Told at the wall at this share of its top speed, up it at this (`spider_wall`'s).
const AT_SPEED: f32 = 0.4;
const UP_SPEED: f32 = 0.5;
/// The face looked for this far ahead for what it sees (`spider_wall`'s), and the mount tried
/// again this long after it gave up (s).
const SEE_FACE: f32 = 4.0;
const RETRY: f32 = 1.0;

pub(crate) use lab::spider_wall::Phase;

/// Held at the top and over the top (D-187's fourth addition; `lab::spider_wall::top_hold` and
/// `crest_on`): `PLAY_SPIDER_TOP_HOLD=1` tells it to stand once the face runs out over it, not up
/// into nothing (off unless set, or set the lab's way). The move over the edge onto a roof
/// (`spider_climb::crest_begin`, with the owner's push and finish, D-187's seventh and eighth
/// additions) is on since the ninth; `PLAY_SPIDER_CREST=0` as before, the climbing walk alone at
/// the top (whatever the lab's `LAB_CLIMB_CREST` says: that is the training's).
fn top_hold() -> bool {
    static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *C.get_or_init(|| {
        std::env::var("PLAY_SPIDER_TOP_HOLD").is_ok_and(|v| v.trim() == "1")
            || lab::spider_wall::top_hold()
    })
}
fn crest_on() -> bool {
    static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *C.get_or_init(|| !std::env::var("PLAY_SPIDER_CREST").is_ok_and(|v| v.trim() == "0"))
}

/// The learned climb's policy (`PLAY_SPIDER_CLIMB`), loaded once; none for `ref` or a file that
/// does not load (said once).
pub(crate) fn climb_policy() -> Option<&'static lab::policy::Policy> {
    static P: std::sync::OnceLock<Option<lab::policy::Policy>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let name = std::env::var("PLAY_SPIDER_CLIMB").unwrap_or_else(|_| CLIMB_POLICY.into());
        let name = name.trim();
        if name == "ref" {
            println!("play: spiders climb onto walls by the hand-written climb alone");
            return None;
        }
        match lab::policy::Policy::load(&repo_root().join(name)) {
            Ok(p) if p.obs_len == lab::spider_wall::OBS_LEN && p.act_len == sp::ACT_LEN => Some(p),
            Ok(p) => {
                println!(
                    "play: {name} reads {} and gives {}, not the climb's; the hand-written climb alone",
                    p.obs_len, p.act_len
                );
                None
            }
            Err(e) => {
                println!("play: {name}: {e}; the hand-written climb alone");
                None
            }
        }
    })
    .as_ref()
}

/// A spider climbing onto a wall the learned way: the face's way out, the hand-written climb's
/// phase and since when, when the mount may be tried again, the face last seen ahead, the policy's
/// last decision and the ticks until its next, when it began and when it was first on the face.
#[derive(Clone, Debug)]
pub(crate) struct Learn {
    pub(crate) n: Vec3,
    pub(crate) phase: Phase,
    since: u64,
    retry: u64,
    face: Option<(Vec3, Vec3)>,
    act: Vec<f32>,
    wait: u32,
    pub(crate) began: u64,
    pub(crate) on_at: Option<u64>,
    /// The ground it set out from, and how often the mount gave up or it came back down since.
    pub(crate) ground: f32,
    pub(crate) downs: u32,
    /// Ticks running on the face while the mount lies it on (`lab::spider_wall::lie_up`).
    lie_on: u64,
    /// At the top, told to stand (`top_hold`); going over it (`crest_on`), and when that may be
    /// tried again.
    at_top: bool,
    pub(crate) crest: Option<sc::Crest>,
    crest_retry: u64,
}

impl Learn {
    /// The way it is told (`spider_wall`'s): at the wall walking, up it once on.
    fn told(&self) -> (Vec3, f32) {
        let at = (-self.n).with_y(0.0).normalize_or(-self.n);
        match self.phase {
            Phase::Up if self.at_top => ((Vec3::Y + at).normalize(), 0.0),
            Phase::Up | Phase::Rise | Phase::Pitch | Phase::Over => {
                ((Vec3::Y + at).normalize(), UP_SPEED)
            }
            _ => (at, AT_SPEED),
        }
    }
}

impl Game {
    /// Spider `i` sets out to climb the wall whose face's way out is `n` (ahead of it), the learned
    /// way: its feet stick from now.
    pub(crate) fn learn_begin(&mut self, i: usize, n: Vec3) {
        let tick = self.tick;
        let s = &mut self.spiders[i];
        s.climb.sticky = true;
        s.learn = Some(Learn {
            n,
            phase: Phase::Walk,
            since: tick,
            retry: 0,
            face: None,
            act: vec![0.0; sp::ACT_LEN],
            wait: 0,
            began: tick,
            on_at: None,
            ground: f32::NAN,
            downs: 0,
            lie_on: 0,
            at_top: false,
            crest: None,
            crest_retry: 0,
        });
    }

    /// Spider `i` stops climbing the learned way (mounting, it lets go); its feet stick as its brain
    /// says.
    pub(crate) fn learn_end(&mut self, i: usize) {
        let s = &mut self.spiders[i];
        s.learn = None;
        s.mount = None;
        if s.poise.is_some() {
            self.poise_end(i);
        }
        let s = &mut self.spiders[i];
        s.climb.held = None;
        s.climb.sticky = false;
    }

    /// Whether spider `i` is on the face it climbs (`spider_wall::on_face`): its back within 0.7 of
    /// the face's way out and three feet or more stuck to it.
    pub(crate) fn learn_on_face(&self, i: usize) -> bool {
        let s = &self.spiders[i];
        let Some(l) = s.learn.as_ref() else {
            return false;
        };
        let (_, rot, _, _) = s.spider.torso_state(&self.world);
        (rot * Vec3::Y).dot(l.n) > 0.7 && s.climb.stuck_on(l.n) >= 3
    }

    /// One tick of spider `i` climbing the learned way over ground at `ground` (`spider_wall`'s
    /// `reference_tick` with the policy's correction): its decision every `repeat` ticks, the face
    /// seen ahead, the hand-written climb's phase, its angles and the correction on them.
    pub(crate) fn learn_tick(&mut self, i: usize, ground: f32) {
        let tick = self.tick;
        let policy = climb_policy();
        let s = &mut self.spiders[i];
        let Some(l) = s.learn.as_mut() else {
            return;
        };
        // its decision, held `repeat` ticks
        if l.wait > 0 {
            l.wait -= 1;
        } else if let Some(p) = policy {
            let (dir, speed) = l.told();
            let mut o = sp::observation(&self.world, &s.spider, dir, speed, &l.act, ground);
            s.gait.extend(&mut o);
            o.extend(lab::spider_wall::climb_observation(
                &self.world,
                &s.spider,
                &s.climb,
                l.face,
                l.phase,
                (tick - l.since) as f32 * DT,
            ));
            l.act = p
                .act(&o)
                .into_iter()
                .map(|a| {
                    if a.is_finite() {
                        a.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .collect();
            l.wait = p.repeat.max(1) - 1;
        }
        // the hand-written climb
        if let Some(f) = sc::face_ahead(&self.world, &s.spider, &s.climb, SEE_FACE) {
            l.face = Some(f);
        }
        if l.phase == Phase::Walk && tick >= l.retry && s.mount.is_none() {
            if let Some((at, n)) = sc::face_ahead(&self.world, &s.spider, &s.climb, FOOT_FROM) {
                let (m, p) = sc::mount_begin(&self.world, &s.spider, &s.climb, at, n, tick);
                s.climb.held = Some(true);
                s.mount = Some(m);
                s.poise = Some(p);
                l.n = n;
                l.phase = Phase::Plant;
                l.since = tick;
            }
        }
        if let (Some(m), Some(p)) = (s.mount.as_mut(), s.poise.as_mut()) {
            let was = m.phase;
            match sc::mount_tick(&self.world, &s.spider, &s.climb, m, p, tick) {
                sc::Mounted::Going => {
                    if m.phase != was {
                        l.since = tick;
                    }
                    l.phase = match m.phase {
                        sc::MountPhase::Plant => Phase::Plant,
                        sc::MountPhase::Mid => Phase::Mid,
                        sc::MountPhase::Lie => Phase::Lie,
                    };
                }
                sc::Mounted::On { secs, up } => {
                    s.climb.seen = Some((m.n, tick));
                    if let Some(p) = s.poise.take() {
                        s.unpoise = Some((p.q, 1.0));
                    }
                    s.mount = None;
                    s.climb.held = Some(true);
                    s.mounted += 1;
                    l.phase = Phase::Up;
                    l.since = tick;
                    println!(
                        "play: a spider got onto a wall in {secs:.1} s (learned), its middle {up:.2} m up"
                    );
                }
                sc::Mounted::GaveUp => {
                    if let Some(p) = s.poise.take() {
                        s.unpoise = Some((p.q, 1.0));
                    }
                    s.mount = None;
                    s.climb.held = None;
                    s.mount_failed += 1;
                    l.downs += 1;
                    l.phase = Phase::Walk;
                    l.since = tick;
                    l.retry = tick + (RETRY / DT) as u64;
                }
            }
        }
        // (at the top: told to stand there, `top_hold`)
        if top_hold() && tick.is_multiple_of(lab::spider_wall::CREST_EVERY) {
            l.at_top = l.phase == Phase::Up && sc::at_top(&self.world, &s.spider, l.n);
        }
        // (up the face, its top a roof within reach: over it, `crest_on`)
        if crest_on()
            && l.phase == Phase::Up
            && s.poise.is_none()
            && tick >= l.crest_retry
            && tick.is_multiple_of(lab::spider_wall::CREST_EVERY)
            && let Some((edge, top)) = sc::crest_ahead(&self.world, &s.spider, &s.climb, l.n)
        {
            let (c, p) = sc::crest_begin(&self.world, &s.spider, &s.climb, edge, l.n, top, tick);
            s.climb.held = Some(true);
            l.crest = Some(c);
            s.poise = Some(p);
            l.phase = Phase::Rise;
            l.since = tick;
        }
        if let (Some(c), Some(p)) = (l.crest.as_mut(), s.poise.as_mut()) {
            let was = c.phase;
            match sc::crest_tick(&self.world, &s.spider, &s.climb, c, p, tick) {
                sc::Mounted::Going => {
                    if c.phase != was {
                        l.since = tick;
                    }
                    l.phase = match c.phase {
                        sc::CrestPhase::Rise => Phase::Rise,
                        sc::CrestPhase::Hook | sc::CrestPhase::Pitch => Phase::Pitch,
                        sc::CrestPhase::Lie => Phase::Over,
                    };
                }
                sc::Mounted::On { secs, .. } => {
                    s.climb.seen = Some((c.top, tick));
                    if let Some(p) = s.poise.take() {
                        s.unpoise = Some((p.q, 1.0));
                    }
                    l.crest = None;
                    l.crest_retry = u64::MAX;
                    s.climb.held = Some(true);
                    l.phase = Phase::Up;
                    l.since = tick;
                    println!("play: a spider went over a wall's top in {secs:.1} s (learned)");
                }
                sc::Mounted::GaveUp => {
                    if let Some(p) = s.poise.take() {
                        s.unpoise = Some((p.q, 1.0));
                    }
                    l.crest = None;
                    l.crest_retry = tick + (lab::spider_wall::CREST_RETRY / DT) as u64;
                    s.climb.held = Some(true);
                    l.phase = Phase::Up;
                    l.since = tick;
                }
            }
        }
        // (not mounting: up by the climbing walk once its feet hold it on the face; fallen back onto
        // the floor from it, at the wall again)
        let (pos, rot, _, _) = s.spider.torso_state(&self.world);
        let n = l.n;
        let on_face = (rot * Vec3::Y).dot(n) > 0.7 && s.climb.stuck_on(n) >= 3;
        // (on the face a while as the mount lies it on: on, `lab::spider_wall::lie_up`)
        if let Some(need) = lab::spider_wall::lie_up() {
            l.lie_on = if l.phase == Phase::Lie && on_face {
                l.lie_on + 1
            } else {
                0
            };
            if let Some(m) = s.mount
                && l.lie_on as f32 * DT >= need
            {
                s.climb.seen = Some((m.n, tick));
                if let Some(p) = s.poise.take() {
                    s.unpoise = Some((p.q, 1.0));
                }
                s.mount = None;
                s.climb.held = Some(true);
                s.mounted += 1;
                l.phase = Phase::Up;
                l.since = tick;
                l.lie_on = 0;
            }
        }
        let holding = s
            .climb
            .feet
            .iter()
            .flatten()
            .filter(|f| f.1.dot(n) > 0.8 || (f.1.y > 0.8 && f.0.y > ground + 0.5))
            .count();
        if l.phase == Phase::Walk && on_face {
            l.phase = Phase::Up;
            l.since = tick;
        } else if l.phase == Phase::Up
            && holding == 0
            && pos.y - ground < s.spider.build.rest_height + 0.3
        {
            l.phase = Phase::Walk;
            l.since = tick;
            l.retry = tick + (RETRY / DT) as u64;
            l.downs += 1;
        }
        if on_face && l.on_at.is_none() {
            l.on_at = Some(tick);
            println!(
                "play: a spider is on the wall's face {:.1} s after it set out (learned)",
                (tick - l.began) as f32 * DT
            );
        }
        let (dir, speed) = l.told();
        let act = l.act.clone();
        // (going over the top, the hand-written move with its push alone, `PLAY_SPIDER_CREST_BARE=1` or
        // the lab's knob: the climb's correction, trained on no push, got it over less, D-187's
        // seventh addition)
        let bare = l.crest.is_some()
            && (lab::spider_wall::crest_bare()
                || std::env::var("PLAY_SPIDER_CREST_BARE").is_ok_and(|v| v.trim() == "1"));
        let mut q = match s.poise.as_mut() {
            Some(p) => sc::poise_tick(&self.world, &s.spider, p),
            None => {
                let q = sc::climbing_angles(
                    &self.world,
                    &s.spider,
                    &mut s.gait,
                    &mut s.climb,
                    dir,
                    speed,
                    None,
                    tick,
                    sc::CLIMB_PRESS,
                );
                Self::unpoised(s, q)
            }
        };
        let share = if bare {
            0.0
        } else {
            policy.map_or(0.0, |p| p.share)
        };
        let b = s.spider.build;
        for (j, a) in q.iter_mut().enumerate() {
            *a += share * act.get(j).copied().unwrap_or(0.0) * b.half(j % 3);
        }
        s.spider.set_angles(&mut self.world, &q);
        // (what it is told, for the page and the brain)
        s.dir = dir;
        s.speed = speed;
    }
}

/// Where a spider can be set to climb a building's wall in the town (D-187's second addition, for
/// the film and the town's measure): places on flat open ground `ahead` m (its middle) square in
/// front of a plain static face at least `high` m tall and 4 m wide (rays along the four ways of
/// the town's grid at five heights and three places across meeting it within 5 cm of the same
/// distance), with 10 m clear behind for a camera; nearest `from` first, each at least 20 m from
/// the last. Each: the place (on the ground), the face's way out.
pub(crate) fn town_walls(g: &Game, from: Vec3, ahead: f32, high: f32) -> Vec<(Vec3, Vec3)> {
    town_walls_in(g, from, ahead, &[0.5, 2.0, 3.5, 5.0, high], None)
}

/// As `town_walls`, of low buildings (D-187's fifth addition, for the roof): a plain face at least
/// `low` m tall that ends under `high` m (a ray at `high` meets nothing there), a roof behind it.
pub(crate) fn town_low_walls(
    g: &Game,
    from: Vec3,
    ahead: f32,
    low: f32,
    high: f32,
) -> Vec<(Vec3, Vec3)> {
    town_walls_in(g, from, ahead, &[0.5, low * 0.5, low], Some(high))
}

fn town_walls_in(
    g: &Game,
    from: Vec3,
    ahead: f32,
    heights: &[f32],
    under: Option<f32>,
) -> Vec<(Vec3, Vec3)> {
    let layers = [oxijolt::ObjectLayer::NON_MOVING];
    let statics = QueryFilter::new().object_layers(&layers);
    let all = QueryFilter::new();
    let hit = |p: Vec3, d: Vec3, f: &QueryFilter| -> Option<(f32, Vec3)> {
        let ray = oxijolt::RayCast::new(RVec3::new(p.x, p.y, p.z), d.into());
        g.world
            .cast_ray(&ray, f)
            .ok()
            .flatten()
            .map(|h| (h.fraction * d.length(), Vec3::from(h.normal)))
    };
    let half = g.city.half + 40.0;
    let mut found: Vec<(f32, Vec3, Vec3)> = Vec::new();
    let step = 2.0;
    let n = (2.0 * half / step) as i32;
    for a in 0..=n {
        for b in 0..=n {
            let c = Vec3::new(-half + a as f32 * step, 0.0, -half + b as f32 * step);
            let ground = g.floor_at(c.x, c.z, 3.0);
            let c = c.with_y(ground);
            for d in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                let side = Vec3::new(d.z, 0.0, -d.x);
                let Some((dist, nrm)) = hit(c + Vec3::Y, d * (ahead + 0.6), &statics) else {
                    continue;
                };
                if (dist - ahead).abs() > 0.3 || nrm.dot(d) > -0.97 {
                    continue;
                }
                let flat_face = heights
                    .iter()
                    .flat_map(|y| [-2.0f32, 0.0, 2.0].map(|x| (*y, x)))
                    .all(|(y, x)| {
                        hit(c + Vec3::Y * y + side * x, d * (ahead + 1.0), &all)
                            .is_some_and(|(e, m)| (e - dist).abs() < 0.05 && m.dot(d) < -0.97)
                    })
                    && under.is_none_or(|top| {
                        // (it ends under `top`, and a roof lies behind its top, 2 m in)
                        hit(c + Vec3::Y * top, d * (ahead + 3.0), &all).is_none()
                            && hit(
                                c + d * (dist + 2.0) + Vec3::Y * top,
                                Vec3::NEG_Y * top,
                                &all,
                            )
                            .is_some_and(|(e, m)| m.y > 0.9 && top - e > heights[heights.len() - 1])
                    });
                // (flat open ground to the face and either side, nothing in the way behind)
                let flat_ground = [0.0f32, 1.0, 2.0, ahead - 0.3]
                    .iter()
                    .flat_map(|k| [-2.5f32, 0.0, 2.5].map(|x| (*k, x)))
                    .all(|(k, x)| {
                        let p = c + d * k + side * x;
                        (g.floor_at(p.x, p.z, 3.0) - ground).abs() < 0.08
                    });
                let clear = [-d, -d + side * 0.8, -d - side * 0.8].iter().all(|w| {
                    hit(c + Vec3::Y * 0.3, *w * 10.0, &all).is_none()
                        && hit(c + Vec3::Y * 2.5, *w * 10.0, &all).is_none()
                });
                if flat_face && flat_ground && clear {
                    let at = c + d * (dist - ahead);
                    found.push(((at - from).with_y(0.0).length(), at, nrm));
                }
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(Vec3, Vec3)> = Vec::new();
    for (_, at, nrm) in found {
        if out
            .iter()
            .all(|(p, _)| (*p - at).with_y(0.0).length() > 20.0)
        {
            out.push((at, nrm));
        }
    }
    out
}

/// The brain's use of the learned climb (D-187's second addition): after someone on foot this much
/// higher than its ground (m, their feet), within `UP_NEAR` m along the ground, with a face between
/// them within `UP_FACE` m ahead of its middle (steep: its way out within `UP_STEEP` of level, and
/// toward it), it climbs that face the learned way. It stops when they are no longer up out of its
/// reach (`UP_OVER` m less), farther than `UP_FAR` m, after `UP_MOST` s, once it has come back
/// down `UP_DOWNS` times, or once it is up on top (three feet or more stuck to a level surface
/// `UP_TOP` m or more over where it set out): then it hunts on as before, on what it stands on. It
/// waits `UP_AGAIN` s before it sets out again.
const UP_HIGH: f32 = 1.5;
const UP_OVER: f32 = 1.2;
const UP_NEAR: f32 = 10.0;
const UP_FAR: f32 = 15.0;
const UP_FACE: f32 = 4.0;
const UP_STEEP: f32 = 0.5;
const UP_MOST: f32 = 45.0;
const UP_DOWNS: u32 = 3;
const UP_TOP: f32 = 1.0;
const UP_AGAIN: f32 = 5.0;

impl Game {
    /// Spider `i` at `pos` over `ground`, after `prey` (or nobody): whether it sets out on a learned
    /// climb to them, or stops one (above).
    pub(crate) fn learn_brain(
        &mut self,
        i: usize,
        pos: Vec3,
        ground: f32,
        prey: Option<crate::prowl::Prey>,
    ) {
        let tick = self.tick;
        let s = &self.spiders[i];
        if s.dead.is_some() {
            return;
        }
        if let Some(l) = s.learn.as_ref() {
            let from = if l.ground.is_finite() {
                l.ground
            } else {
                ground
            };
            let on_top = s
                .climb
                .feet
                .iter()
                .flatten()
                .filter(|f| f.1.y > 0.8 && f.0.y > from + UP_TOP)
                .count()
                >= 3
                && l.phase == Phase::Up;
            let stop = match prey {
                None => Some("nobody"),
                Some(p) if p.at.y - from < UP_OVER => Some("they came down"),
                Some(p) if (p.at - pos).with_y(0.0).length() > UP_FAR => Some("they went"),
                _ if on_top => Some("up on top"),
                _ if tick > l.began + (UP_MOST / DT) as u64 => Some("too long"),
                _ if l.downs >= UP_DOWNS => Some("came down too often"),
                _ => None,
            };
            if let Some(why) = stop {
                let secs = (tick - l.began) as f32 * DT;
                if on_top {
                    self.spiders[i].learn_tops += 1;
                }
                self.learn_end(i);
                self.spiders[i].learn_after = tick + (UP_AGAIN / DT) as u64;
                println!("play: a spider's learned climb ended after {secs:.1} s: {why}");
            }
            return;
        }
        let Some(p) = prey else {
            return;
        };
        if tick < s.learn_after
            || p.at.y - ground < UP_HIGH
            || (p.at - pos).with_y(0.0).length() > UP_NEAR
        {
            return;
        }
        let way = (p.at - pos).with_y(0.0).normalize_or_zero();
        let mine = sc::mine(&s.spider);
        let ray = oxijolt::RayCast::new(v3(pos), (way * UP_FACE).into());
        let Some(h) = self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
            .ok()
            .flatten()
        else {
            return;
        };
        let n = Vec3::from(h.normal).normalize_or_zero();
        if n.y.abs() > UP_STEEP || n.dot(way) > -0.5 {
            return;
        }
        let n = n.with_y(0.0).normalize_or(-way);
        self.learn_begin(i, n);
        let s = &mut self.spiders[i];
        s.learn_tries += 1;
        if let Some(l) = s.learn.as_mut() {
            l.ground = ground;
        }
        println!(
            "play: a spider sets out to climb to someone {:.1} m up (learned)",
            p.at.y - ground
        );
    }
}
