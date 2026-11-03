//! The spider in the town (D-38; the owner, 2026-11-02: "let's keep pushing forward on the
//! spider"). Its walk drives its body here as it did in training: every decision the policy
//! sees what it saw there. Since D-48 the walk is gmgof's tetrapod (`lab::spider_gait`) on the
//! build made for it, a learned correction of at most 0.12 of each joint's travel on top
//! (`policies/spider/tetrapod.gmpl`): every tick the walk is steered toward the way it is
//! told and its pose plus the correction set as every joint's target, as `lab::spider::drive`
//! does in training. `PLAY_SPIDER_WALK` picks another walker: a policy file under the repo
//! (`policies/spider/walk.gmpl` is spider3's scramble, D-38, every joint's target outright),
//! or `gait` for the walk alone, nothing learned.
//!
//! What it is told is the only new thing: the way to the nearest player within `HUNT_RANGE`,
//! at its top speed from `FULL_FROM` out, easing to `CLOSE_SPEED` close; with nobody near it
//! is told to stand. A player on foot its cephalothorax touches, or who is within
//! `BITE_REACH` of its front, is bitten (killed, as a zombie's bite kills).
//!
//! Killed by a car (D-51; the owner, 2026-11-03: "the spider needs to be killable with a car at
//! high speed i think but shrugs off bullets and crates. and should damage the car
//! significantly"). It is its build `HEAVY` times as heavy with motors as many times as strong
//! (`Build::heavier`, so it walks as trained): what hits it meets that mass, and the cars' own
//! crash damage does the rest. A vehicle meeting any part of it closing at `KILL_KMH` or faster
//! kills it: its motors go off and it lies where it fell for `AGAIN_AFTER` s, then a new one
//! stands on open ground away from every player. It hunts whoever drives a beam car too.
//!
//! Not yet: hating light, webs, climbing.

use super::*;
use lab::spider::{self as sp, Build, Spider};
use std::sync::{Mutex, OnceLock};

/// The walker the town's spiders use unless `PLAY_SPIDER_WALK` says otherwise.
const DEFAULT_WALK: &str = "policies/spider/tetrapod.gmpl";

/// Spiders' collision groups from here (a vehicle's is its slot plus one): a spider's own parts
/// never collide with each other, as in training.
const GROUP: u32 = 1000;
/// It hunts the nearest player within this far (m), at full speed from `FULL_FROM` m out,
/// slowing to `CLOSE_SPEED` (a share of its top speed) as it reaches them.
const HUNT_RANGE: f32 = 50.0;
const FULL_FROM: f32 = 10.0;
const CLOSE_SPEED: f32 = 0.4;
/// Its bite reaches this far beyond the front of its cephalothorax (m); its cephalothorax
/// touching you (within `TOUCH` m) bites too.
const BITE_REACH: f32 = 0.6;
const TOUCH: f32 = 0.05;
/// Upside down or on its side (its back's up under `UPRIGHT`) this long (ticks), or fallen
/// below the world, it is stood up again where it lay.
const UPRIGHT: f32 = 0.2;
const DOWN_FOR: u32 = 300;
/// Where it is placed: open ground (a disk this wide with nothing standing on it) between
/// these distances from where players start.
const CLEAR: f32 = 3.5;
const PLACE_FROM: f32 = 60.0;
const PLACE_TO: f32 = 80.0;
/// The town's spider is its build this many times as heavy, its motors as many times as strong
/// (`Build::heavier`: it walks as trained; `Walker::town_build`).
const HEAVY: f32 = 10.0;
/// A vehicle meeting any part of it (within `STRUCK` m) closing at this or faster kills it
/// (km/h): its velocity less the spider's along the line between their middles, the most of
/// the last `CLOSING_TICKS` (what it meets first slows it). A vehicle is judged once its
/// middle is within its own half length and `NEAR` m of the spider's.
const KILL_KMH: f32 = 50.0;
const STRUCK: f32 = 0.15;
const CLOSING_TICKS: u64 = 8;
const NEAR: f32 = 3.0;
const JOLT: f32 = 0.5;
/// How far a beam car reaches from its frame's middle (m; the v4 jeep's nose is 2.4 m ahead).
const BEAM_REACH: f32 = 3.0;
/// Dead, its motors are off (its legs fold under its weight) and it lies so for `AGAIN_AFTER`
/// s; then it is gone and a new one stands on open ground at least `PLACE_FROM` m from every
/// player (tried again every `RETRY` s while there is none).
const AGAIN_AFTER: f32 = 60.0;
const RETRY: f32 = 5.0;

/// The most `who` closed on it over the closing speeds noted (m/s).
fn fastest_of(closing: &VecDeque<(u64, Car, f32)>, who: Car) -> f32 {
    closing
        .iter()
        .filter(|e| e.1 == who)
        .map(|e| e.2)
        .fold(0.0, f32::max)
}

/// A vehicle, of Jolt's (its slot) or a beam car.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Car {
    Jolt(usize),
    Beam(usize),
}

/// What walks a spider: a policy (spider3's targets outright, or a correction on gmgof's
/// walk; its file says which, its share and its build), or the walk alone on its build.
#[derive(Clone, Copy)]
pub(crate) enum Walker {
    Policy(&'static Policy),
    Gait(Build),
}

impl Walker {
    /// A walker by name: `gait`, or a policy file under the repo (loaded once and kept).
    pub(crate) fn named(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        if name == "gait" {
            return Ok(Walker::Gait(Build::GAIT));
        }
        static LOADED: OnceLock<Mutex<HashMap<String, &'static Policy>>> = OnceLock::new();
        let map = LOADED.get_or_init(|| Mutex::new(HashMap::new()));
        let mut map = map.lock().map_err(|_| "spider walkers poisoned")?;
        if let Some(p) = map.get(name) {
            return Ok(Walker::Policy(p));
        }
        let policy: &'static Policy = Box::leak(Box::new(Policy::load(&repo_root().join(name))?));
        if policy.act_len != sp::ACT_LEN {
            return Err(format!("{name}: {} outputs, not a spider's", policy.act_len).into());
        }
        map.insert(name.to_string(), policy);
        Ok(Walker::Policy(policy))
    }

    /// The town's: `PLAY_SPIDER_WALK`, or `DEFAULT_WALK`.
    fn town() -> Result<Self, Box<dyn std::error::Error>> {
        let name = std::env::var("PLAY_SPIDER_WALK").unwrap_or_else(|_| DEFAULT_WALK.into());
        Self::named(name.trim())
    }

    /// The build it walks in the town: `HEAVY` times as heavy (D-51), but for spider3's,
    /// kept for comparison at its own weight (D-38; at ten times it came within 2.0 m of a
    /// player and did not bite in 40 s).
    pub(crate) fn town_build(&self) -> Build {
        let b = self.build();
        if b == Build::SPIDER3 {
            b
        } else {
            b.heavier(HEAVY)
        }
    }

    /// The build it walks.
    pub(crate) fn build(&self) -> Build {
        match self {
            Walker::Policy(p) => Build::from_name(&p.body).unwrap_or(Build::SPIDER3),
            Walker::Gait(b) => *b,
        }
    }

    /// Whether it walks gmgof's walk (a correction on it, or the walk alone).
    fn tracks(&self) -> bool {
        match self {
            Walker::Policy(p) => p.mode == lab::policy::Mode::Track,
            Walker::Gait(_) => true,
        }
    }

    /// How far its correction reaches (`lab::spider::combine`).
    fn share(&self) -> f32 {
        match self {
            Walker::Policy(p) => p.share,
            Walker::Gait(_) => 0.0,
        }
    }

    /// Physics ticks a decision is held for.
    fn repeat(&self) -> u32 {
        match self {
            Walker::Policy(p) => p.repeat.max(1),
            Walker::Gait(_) => 1,
        }
    }
}

pub(crate) struct Hunter {
    pub(crate) spider: Spider,
    pub(crate) walker: Walker,
    /// gmgof's walk in progress (for a walker that tracks it), and whether the world has stepped
    /// since it was last set (it advances then).
    gait: lab::spider_gait::Gait,
    stepped: bool,
    /// Every body of it, and where it sits against the cephalothorax standing at rest (to stand
    /// it up again).
    rest: Vec<(BodyId, Vec3, Quat)>,
    /// Its last decision (targets, or the correction on the walk), the way it is told to go and
    /// how fast (a share of its top speed), and the ticks until it next decides.
    last: Vec<f32>,
    pub(crate) dir: Vec3,
    pub(crate) speed: f32,
    /// A command held instead of hunting (the way and the speed), for a scene or a test.
    pub(crate) told: Option<(Vec3, f32)>,
    wait: u32,
    /// Ticks it has lain upside down; where it was put.
    down: u32,
    home: Vec3,
    /// How many it has bitten, and how many times it was stood up again.
    pub(crate) bitten: u32,
    pub(crate) righted: u32,
    /// The tick it was killed, while it lies dead (`AGAIN_AFTER`), and how many times it was.
    pub(crate) dead: Option<u64>,
    pub(crate) deaths: u32,
    /// Its parts' shapes (the cephalothorax's box, the abdomen's, a coxa's, a femur's and a
    /// tibia's capsule) and each of its bodies with its shape, for what meets them; the closing
    /// speed of each vehicle near over the last `CLOSING_TICKS` (the tick, the vehicle, m/s).
    shapes: Vec<Shape>,
    parts: Vec<(BodyId, usize)>,
    closing: VecDeque<(u64, Car, f32)>,
    /// Each part's velocity last tick, while a vehicle is near.
    last_v: Vec<Vec3>,
}

/// How many spiders the town has: `PLAY_SPIDERS`, 1 unless set (none in tests unless a test
/// puts one).
fn wanted() -> usize {
    std::env::var("PLAY_SPIDERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(if cfg!(test) { 0 } else { 1 })
}

impl Game {
    /// The town's spiders, each on open ground `PLACE_FROM`..`PLACE_TO` m from the start,
    /// facing it.
    pub(crate) fn make_spiders(&mut self) {
        let start = Vec3::from(self.city.spawn);
        let mut taken: Vec<Vec3> = Vec::new();
        for _ in 0..wanted() {
            let Some(at) = self.spider_spot(start, &taken, &[]) else {
                eprintln!("play: no open ground for a spider");
                break;
            };
            let to = (start - at).with_y(0.0);
            let yaw = to.x.atan2(to.z);
            match self.spawn_spider(at, yaw) {
                Ok(()) => {
                    println!(
                        "play: a spider at ({:.1}, {:.2}, {:.1}), {:.1} m from the start",
                        at.x,
                        at.y,
                        at.z,
                        to.length()
                    );
                    taken.push(at);
                }
                Err(e) => {
                    eprintln!("play: a spider: {e}");
                    break;
                }
            }
        }
    }

    /// Open ground for a spider: off the road if it can be (paved at kerb height, a car park),
    /// nothing standing within `CLEAR` m, no vehicle within 6 m nor zombie within 5, nor
    /// another spider within 12, not in the car lot; `PLACE_FROM`..`PLACE_TO` m from `start`
    /// and at least `PLACE_FROM` from each of `away` (then out to twice `PLACE_TO`).
    fn spider_spot(&self, start: Vec3, taken: &[Vec3], away: &[Vec3]) -> Option<Vec3> {
        let cars: Vec<Vec3> = self
            .vehs
            .iter()
            .filter_map(|v| pose(&self.world, v.built.chassis).map(|p| p.0))
            .chain(self.city.wrecks.iter().map(|w| w.0))
            .collect();
        let zombies: Vec<Vec3> = self
            .zombies
            .iter()
            .map(|z| State::read(&self.world, &z.body).pos[h::PELVIS])
            .collect();
        let floor = |x: f32, z: f32| self.floor_at(x, z, 14.0);
        // (not in the car lot, paved and open as it is: people stand there looking at cars)
        let lot: Vec<[f32; 4]> = self
            .city
            .lot
            .as_ref()
            .map_or(Vec::new(), |l| l.ground.clone());
        let open = |c: Vec3, lo: f32, hi: f32| {
            let mut ok = (lo..=hi).contains(&floor(c.x, c.z))
                && !lot.iter().any(|r| {
                    c.x > r[0] - CLEAR
                        && c.x < r[2] + CLEAR
                        && c.z > r[1] - CLEAR
                        && c.z < r[3] + CLEAR
                });
            for ring in [CLEAR * 0.5, CLEAR] {
                for i in 0..12 {
                    let a = i as f32 * std::f32::consts::TAU / 12.0;
                    let (x, z) = (c.x + ring * a.cos(), c.z + ring * a.sin());
                    ok &= (lo..=hi).contains(&floor(x, z));
                }
            }
            ok && cars.iter().all(|p| (*p - c).with_y(0.0).length() > 6.0)
                && zombies.iter().all(|p| (*p - c).with_y(0.0).length() > 5.0)
                && taken.iter().all(|p| (*p - c).with_y(0.0).length() > 12.0)
                && away
                    .iter()
                    .all(|p| (*p - c).with_y(0.0).length() >= PLACE_FROM)
        };
        // off the road first (a car park, a plaza: paved, kerb height), then anywhere flat;
        // further out if every place in reach is too near someone
        for (from, to) in [(PLACE_FROM, PLACE_TO), (PLACE_TO + 2.5, PLACE_TO * 2.0)] {
            let steps = ((to - from) / 2.5) as usize;
            for (lo, hi) in [(0.1, 0.3), (-0.01, 0.3)] {
                for s in 0..=steps {
                    let r = from + s as f32 * 2.5;
                    for i in 0..48 {
                        let a = i as f32 * std::f32::consts::TAU / 48.0;
                        let c = start + Vec3::new(r * a.sin(), 0.0, r * a.cos());
                        if open(c, lo, hi) {
                            return Some(c.with_y(floor(c.x, c.z)));
                        }
                    }
                }
            }
            if away.is_empty() {
                break;
            }
        }
        None
    }

    /// Where every player is: on foot, or the car they drive.
    fn player_spots(&self) -> Vec<Vec3> {
        self.players
            .iter()
            .filter_map(|p| match (p.character, &p.mode) {
                (Some(c), _) => self
                    .world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position())),
                (None, Mode::Drive { veh }) => self
                    .vehs
                    .get(*veh)
                    .and_then(|v| pose(&self.world, v.built.chassis))
                    .map(|p| p.0),
                (None, Mode::Beam { car }) => self.beams.get(*car).map(|c| c.body.frame().0),
                _ => None,
            })
            .collect()
    }

    /// A spider standing at `feet`, facing `yaw` (0 is +z), drawn as its bodies, walked by the
    /// town's walker.
    pub(crate) fn spawn_spider(
        &mut self,
        feet: Vec3,
        yaw: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.spawn_spider_walked(feet, yaw, Walker::town()?)
    }

    /// A spider standing at `feet`, facing `yaw`, walked by `walker`.
    pub(crate) fn spawn_spider_walked(
        &mut self,
        feet: Vec3,
        yaw: f32,
        walker: Walker,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.spawn_spider_as(feet, yaw, walker, walker.town_build())
    }

    /// A spider of `build` standing at `feet`, facing `yaw`, walked by `walker`.
    pub(crate) fn spawn_spider_as(
        &mut self,
        feet: Vec3,
        yaw: f32,
        walker: Walker,
        build: Build,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let group = GROUP + self.spiders.len() as u32;
        let spider = Spider::spawn(&mut self.world, feet, yaw, group, &build)?;
        let mut rec = Recorder::new(DT, 0.002);
        spider.record(&mut rec);
        for t in rec.tracked() {
            let (kind, dims) = match t.kind {
                Kind::Capsule => ("cap", t.dims),
                _ => ("box", t.dims),
            };
            let id = self.add_obj(
                t.body,
                None,
                vec![Vis {
                    kind,
                    dims,
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"p": t.colour}),
                }],
            );
            self.objs[id].mat = "flesh";
        }
        let (c, r) = pose(&self.world, spider.torso).ok_or("a spider without a body")?;
        let inv = r.inverse();
        let rest = [spider.torso, spider.abdomen]
            .into_iter()
            .chain(spider.segments.iter().copied())
            .filter_map(|b| pose(&self.world, b).map(|(p, q)| (b, inv * (p - c), inv * q)))
            .collect();
        let capsule = |(len, radius, _): (f32, f32, f32)| Shape::new_capsule(len / 2.0, radius);
        let shapes = vec![
            Shape::new_box(sp::CEPH_HALF.into())?,
            Shape::new_box(sp::ABD_HALF.into())?,
            capsule(build.coxa)?,
            capsule(build.femur)?,
            capsule(build.tibia)?,
        ];
        let parts = [(spider.torso, 0), (spider.abdomen, 1)]
            .into_iter()
            .chain(
                spider
                    .segments
                    .iter()
                    .enumerate()
                    .map(|(i, &b)| (b, 2 + i % 3)),
            )
            .collect();
        self.spiders.push(Hunter {
            spider,
            walker,
            gait: lab::spider_gait::Gait::new(&build),
            stepped: false,
            rest,
            last: vec![0.0; sp::ACT_LEN],
            dir: Quat::from_rotation_y(yaw) * Vec3::Z,
            speed: 0.0,
            told: None,
            wait: 0,
            down: 0,
            home: feet,
            bitten: 0,
            righted: 0,
            dead: None,
            deaths: 0,
            shapes,
            parts,
            closing: VecDeque::new(),
            last_v: Vec::new(),
        });
        Ok(())
    }

    /// Before the step: each spider, at each decision, told the way to the nearest player
    /// and walked by its policy; one lying upside down too long stood up again; one dead
    /// `AGAIN_AFTER` s gone, and a new one away from everyone.
    pub(crate) fn spiders(&mut self) {
        if self.spiders.is_empty() {
            return;
        }
        let targets = self.player_spots();
        for i in 0..self.spiders.len() {
            if let Some(t) = self.spiders[i].dead {
                if self.tick >= t + (AGAIN_AFTER / DT).round() as u64 {
                    self.spider_again(i, &targets);
                }
                continue;
            }
            // the walk's clock runs with the world: once a step, before anything reads it
            let s = &mut self.spiders[i];
            if s.stepped && s.walker.tracks() {
                s.gait.advance(DT);
            }
            s.stepped = true;
            let (pos, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
            let up = (rot * Vec3::Y).y;
            let lost = !pos.is_finite() || pos.y < -5.0;
            let s = &mut self.spiders[i];
            s.down = if up < UPRIGHT { s.down + 1 } else { 0 };
            if lost || s.down >= DOWN_FOR {
                let at = if pos.is_finite() { pos } else { s.home };
                let ahead = (rot * Vec3::Z).with_y(0.0);
                let yaw = if ahead.length() > 0.1 {
                    ahead.x.atan2(ahead.z)
                } else {
                    0.0
                };
                self.right_spider(i, at, yaw);
                continue;
            }
            if self.spiders[i].wait > 0 {
                self.spiders[i].wait -= 1;
                self.walk_spider(i);
                continue;
            }
            // told: the way to the nearest player in range, or to stand
            let near = targets
                .iter()
                .map(|t| (*t - pos).with_y(0.0))
                .filter(|d| d.length() < HUNT_RANGE)
                .min_by(|a, b| a.length().total_cmp(&b.length()));
            let s = &mut self.spiders[i];
            match (s.told, near) {
                (Some((dir, speed)), _) => (s.dir, s.speed) = (dir, speed),
                (None, Some(d)) if d.length() > 0.05 => {
                    s.dir = d.normalize();
                    s.speed = CLOSE_SPEED + (1.0 - CLOSE_SPEED) * (d.length() / FULL_FROM).min(1.0);
                }
                _ => s.speed = 0.0,
            }
            let ground = self.floor_at(pos.x, pos.z, pos.y);
            let s = &self.spiders[i];
            let act: Vec<f32> = match s.walker {
                Walker::Policy(policy) => {
                    let mut obs =
                        sp::observation(&self.world, &s.spider, s.dir, s.speed, &s.last, ground);
                    if s.walker.tracks() {
                        s.gait.extend(&mut obs);
                    }
                    policy
                        .act(&obs)
                        .into_iter()
                        .map(|a| {
                            if a.is_finite() {
                                a.clamp(-1.0, 1.0)
                            } else {
                                0.0
                            }
                        })
                        .collect()
                }
                Walker::Gait(_) => vec![0.0; sp::ACT_LEN],
            };
            let s = &mut self.spiders[i];
            s.last = act;
            s.wait = s.walker.repeat() - 1;
            self.walk_spider(i);
        }
    }

    /// Spider `i`'s targets this tick: its last decision outright (spider3's), or gmgof's walk
    /// steered the way it is told with its last correction on it (`lab::spider::drive`).
    fn walk_spider(&mut self, i: usize) {
        let s = &mut self.spiders[i];
        if s.walker.tracks() {
            let share = s.walker.share();
            sp::drive(
                &mut self.world,
                &s.spider,
                &mut s.gait,
                s.dir,
                s.speed,
                &s.last,
                share,
            );
        } else {
            s.spider.set_targets(&mut self.world, &s.last);
        }
    }

    /// Spider `i` stood up where it lay: every body put back in its standing pose about
    /// `at` (on the ground there), facing `yaw`, still.
    fn right_spider(&mut self, i: usize, at: Vec3, yaw: f32) {
        self.place_spider(i, at, yaw);
        self.spiders[i].righted += 1;
        println!(
            "play: a spider stood up again at ({:.1}, {:.1})",
            at.x, at.z
        );
    }

    /// Spider `i` dead long enough: gone, and a new one standing on open ground away from
    /// every player (`away`), facing the start (its bodies, put back in their standing pose
    /// there, motors on again). With nowhere open, tried again in `RETRY` s.
    fn spider_again(&mut self, i: usize, away: &[Vec3]) {
        let start = Vec3::from(self.city.spawn);
        let taken: Vec<Vec3> = (0..self.spiders.len())
            .filter(|&j| j != i && self.spiders[j].dead.is_none())
            .map(|j| self.spiders[j].spider.torso_state(&self.world).0)
            .collect();
        let Some(at) = self.spider_spot(start, &taken, away) else {
            let wait = ((AGAIN_AFTER - RETRY) / DT).round() as u64;
            self.spiders[i].dead = Some(self.tick.saturating_sub(wait));
            return;
        };
        let to = (start - at).with_y(0.0);
        self.place_spider(i, at, to.x.atan2(to.z));
        let s = &mut self.spiders[i];
        s.spider.wake(&mut self.world);
        s.dead = None;
        s.closing.clear();
        s.last_v.clear();
        s.home = at;
        let near = away
            .iter()
            .map(|p| (*p - at).with_y(0.0).length())
            .fold(f32::INFINITY, f32::min);
        println!(
            "play: a new spider at ({:.1}, {:.1}), the nearest player {near:.0} m off",
            at.x, at.z
        );
    }

    /// Every body of spider `i` put in its standing pose about `at` (on the ground there),
    /// facing `yaw`, still, its walk begun again.
    fn place_spider(&mut self, i: usize, at: Vec3, yaw: f32) {
        let ground = self.floor_at(at.x, at.z, at.y.max(0.0) + 3.0);
        let centre = Vec3::new(
            at.x,
            ground + self.spiders[i].spider.build.rest_height + 0.05,
            at.z,
        );
        let turn = Quat::from_rotation_y(yaw);
        let s = &mut self.spiders[i];
        for &(b, p, q) in &s.rest {
            if let Ok(mut body) = self.world.body_mut(b) {
                let _ = body.set_position_and_rotation(
                    v3(centre + turn * p),
                    (turn * q).into(),
                    oxijolt::Activation::Activate,
                );
                let _ = body.set_linear_velocity(oxijolt::Vec3::ZERO);
                let _ = body.set_angular_velocity(oxijolt::Vec3::ZERO);
            }
        }
        s.gait = lab::spider_gait::Gait::new(&s.spider.build);
        s.last = vec![0.0; sp::ACT_LEN];
        let rest = s.spider.build.rest_pose();
        s.spider.set_targets(&mut self.world, &rest);
        s.down = 0;
        s.wait = 0;
    }

    /// After the step: a player on foot its cephalothorax touches, or within `BITE_REACH` of
    /// its front, is bitten.
    pub(crate) fn spider_bites(&mut self) {
        if self.spiders.is_empty() {
            return;
        }
        let jaws: Vec<(usize, Vec3, Quat)> = self
            .spiders
            .iter()
            .enumerate()
            .filter(|(_, s)| s.dead.is_none())
            .filter_map(|(i, s)| pose(&self.world, s.spider.torso).map(|(p, q)| (i, p, q)))
            .collect();
        let half = sp::CEPH_HALF;
        let mut bitten = Vec::new();
        for (k, p) in self.players.iter().enumerate() {
            let Some(c) = p.character.and_then(|c| self.world.character(c).ok()) else {
                continue;
            };
            let feet = Vec3::from(c.position());
            for &(i, at, rot) in &jaws {
                let inv = rot.inverse();
                // the nearest of you (a line from your shins to your head) to its cephalothorax
                let hit = (0..6).any(|n| {
                    let y = feet.y + 0.3 + (HEIGHT - 0.4) * n as f32 / 5.0;
                    let local = inv * (feet.with_y(y) - at);
                    let near = local.clamp(-half, half);
                    let d = local.distance(near);
                    d < RADIUS + TOUCH || (d < RADIUS + BITE_REACH && near.z >= half.z - 1e-3)
                });
                if hit {
                    bitten.push((k, i));
                    break;
                }
            }
        }
        for (k, i) in bitten {
            self.spiders[i].bitten += 1;
            println!("play: a spider bit player {}", self.players[k].id);
            if let Err(e) = self.kill(k) {
                eprintln!("play: a spider's bite: {e}");
            }
        }
    }

    /// After the step: a vehicle that met a living spider closing at `KILL_KMH` or faster kills
    /// it (D-51). Each tick every vehicle near it has its closing speed noted; only one near and
    /// fast enough to kill, on a tick some part of it jolted (its speed changing by more than
    /// `JOLT` m/s), has its parts asked what they touch (a query costs up to 0.1 ms).
    pub(crate) fn spider_hits(&mut self) {
        #[cfg(test)]
        let t0 = Instant::now();
        if self.spiders.iter().all(|s| s.dead.is_some()) {
            return;
        }
        // every vehicle: its middle, its velocity and how far it reaches from its middle
        let mut cars: Vec<(Vec3, Vec3, f32, Car)> = Vec::new();
        for (slot, v) in self.vehs.iter().enumerate() {
            let Ok(b) = self.world.body(v.built.chassis) else {
                continue;
            };
            // (the nose and the tail stand beyond the floor pan)
            let reach = Vec3::from(v.file.chassis.size).length() * 0.5 + 0.8;
            cars.push((
                Vec3::from(b.position()),
                Vec3::from(b.linear_velocity()),
                reach,
                Car::Jolt(slot),
            ));
        }
        for (c, car) in self.beams.iter().enumerate() {
            cars.push((
                car.body.frame().0,
                car.body.velocity(),
                BEAM_REACH,
                Car::Beam(c),
            ));
        }
        let tick = self.tick;
        for i in 0..self.spiders.len() {
            if self.spiders[i].dead.is_some() {
                continue;
            }
            let (pos, _, vel, _) = self.spiders[i].spider.torso_state(&self.world);
            let s = &mut self.spiders[i];
            s.closing.retain(|e| e.0 + CLOSING_TICKS > tick);
            let mut near = Vec::new();
            for &(c, v, reach, who) in &cars {
                let d = (pos - c).with_y(0.0);
                let dist = d.length();
                if dist > reach + NEAR || dist < 1e-3 {
                    continue;
                }
                s.closing.push_back((tick, who, (v - vel).dot(d / dist)));
                near.push((who, c, reach));
            }
            if near.is_empty() {
                s.last_v.clear();
                continue;
            }
            let now: Vec<Vec3> = s
                .parts
                .iter()
                .map(|p| {
                    self.world
                        .body(p.0)
                        .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
                })
                .collect();
            let jolted = s.last_v.len() == now.len()
                && now
                    .iter()
                    .zip(&s.last_v)
                    .any(|(a, b)| (*a - *b).length() > JOLT);
            s.last_v = now;
            near.retain(|n| fastest_of(&s.closing, n.0) * 3.6 >= KILL_KMH);
            if near.is_empty() || !jolted {
                continue;
            }
            if let Some(who) = self.spider_struck(i, &near) {
                let closing = fastest_of(&self.spiders[i].closing, who);
                self.kill_spider(i, closing, who);
            }
        }
        #[cfg(test)]
        tests::cost(t0.elapsed().as_secs_f64() * 1e6);
    }

    /// Which of the vehicles `near` (each with its middle and reach) touches spider `i` (any
    /// part of it within their reach, within `STRUCK` m): a beam car by what its points pushed
    /// this tick, one of Jolt's by its chassis, a panel still on it or its driver.
    fn spider_struck(&self, i: usize, near: &[(Car, Vec3, f32)]) -> Option<Car> {
        let s = &self.spiders[i];
        for &(c, _, _) in near {
            if let Car::Beam(b) = c
                && self.beams[b]
                    .body
                    .pushed()
                    .any(|(id, _)| s.parts.iter().any(|p| p.0 == id))
            {
                return Some(c);
            }
        }
        let ours = |slot: usize, b: BodyId| {
            let v = &self.vehs[slot];
            b == v.built.chassis
                || v.seat.as_ref().is_some_and(|s| s.body == b)
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == b && p.weld.is_some())
        };
        let jolt: Vec<(usize, Vec3, f32)> = near
            .iter()
            .filter_map(|&(c, at, reach)| match c {
                Car::Jolt(slot) => Some((slot, at, reach)),
                Car::Beam(_) => None,
            })
            .collect();
        if jolt.is_empty() {
            return None;
        }
        // (moving things only: a leg on the ground costs more to ask)
        let layers = [oxijolt::ObjectLayer::MOVING, vehicle::PANEL];
        for &(b, k) in &s.parts {
            let Some((p, q)) = pose(&self.world, b) else {
                continue;
            };
            // (a part beyond every car's reach is not asked: a leg is 1.45 m at most)
            if jolt.iter().all(|j| p.distance(j.1) > j.2 + 1.0) {
                continue;
            }
            let query = oxijolt::CollideShape::new(&s.shapes[k], v3(p), q.into())
                .max_separation_distance(STRUCK);
            let filter = QueryFilter::new().object_layers(&layers);
            let Ok(hits) = self.world.collide_shape(&query, &filter) else {
                continue;
            };
            if let Some(slot) = jolt
                .iter()
                .map(|j| j.0)
                .find(|&slot| hits.iter().any(|h| ours(slot, h.body)))
            {
                return Some(Car::Jolt(slot));
            }
        }
        None
    }

    /// Spider `i` killed by `who` closing at `closing` m/s: its motors off, it lies where it
    /// falls; the page hears and sees it ("splat").
    fn kill_spider(&mut self, i: usize, closing: f32, who: Car) {
        let (driver, vel) = match who {
            Car::Jolt(slot) => (
                self.vehs[slot].driver,
                self.world
                    .body(self.vehs[slot].built.chassis)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity())),
            ),
            Car::Beam(c) => (self.beams[c].driver, self.beams[c].body.velocity()),
        };
        let s = &mut self.spiders[i];
        s.dead = Some(self.tick);
        s.deaths += 1;
        s.closing.clear();
        s.spider.go_limp(&mut self.world);
        let at = s.spider.torso_state(&self.world).0;
        let along = vel.with_y(0.0).normalize_or_zero();
        let model = match who {
            Car::Jolt(slot) => self.vehs[slot].model,
            Car::Beam(c) => self.beams[c].model,
        };
        println!(
            "play: a spider was run down by a {model} closing at {:.0} km/h",
            closing * 3.6
        );
        self.event(
            "splat",
            at,
            json!({"dir": [along.x, along.y, along.z], "kmh": (closing * 3.6).round(), "by": driver}),
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// `spider_hits`'s time on this thread: the most in one tick and the ticks counted (µs).
        static COST: Cell<(f64, f64, u32)> = const { Cell::new((0.0, 0.0, 0)) };
    }

    pub(crate) fn cost(us: f64) {
        COST.with(|c| {
            let (most, all, n) = c.get();
            c.set((most.max(us), all + us, n + 1));
        });
    }

    /// The most and the mean `spider_hits` took a tick since last asked (µs), and starts again.
    fn cost_taken() -> (f64, f64) {
        COST.with(|c| {
            let (most, all, n) = c.replace((0.0, 0.0, 0));
            (most, all / n.max(1) as f64)
        })
    }

    /// Where a crash is set: on a floor 800 m across far east of the town (its top at 0), so
    /// nothing of the town is met.
    const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

    /// A game with one player and the far floor.
    fn far_game() -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(AT.x, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g
    }

    /// The town's spider standing at `AT`, facing `yaw`, told to stand (not to hunt), settled
    /// a second.
    fn spider_at(g: &mut Game, yaw: f32, k: f32) {
        let w = Walker::town().expect("the town's walker");
        g.spawn_spider_as(AT, yaw, w, w.build().heavier(k))
            .expect("a spider");
        let i = g.spiders.len() - 1;
        g.spiders[i].told = Some((Quat::from_rotation_y(yaw) * Vec3::Z, 0.0));
        for _ in 0..60 {
            g.step();
        }
    }

    /// The spider's middle, how upright it is (its back's up, 1 standing) and its body's speed.
    fn how(g: &Game) -> (Vec3, f32, f32) {
        let (p, r, v, _) = g.spiders[0].spider.torso_state(&g.world);
        (p, (r * Vec3::Y).y, v.length())
    }

    /// What a car is driven into: the town's spider (`k` times its build's weight; facing the
    /// car, or broadside), or a pole 0.24 m across (the crash yard's and `gmat`'s).
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Into {
        Spider(f32),
        Side(f32),
        Pole,
    }

    /// What a crash did, to the car and to what it hit.
    #[derive(Debug)]
    #[allow(dead_code)]
    struct Crash {
        /// Its speed at the hit and 1 s after it began (km/h, along its way).
        before: f32,
        after: f32,
        /// Its engine (0..1), the pieces it lost, how far its nose crushed (m: the most any
        /// crush mount gave, or a beam car's nose shorter) and beams torn.
        engine: f32,
        lost: Vec<String>,
        crush: f32,
        torn: u32,
        burning: bool,
        /// What became of the one driving: "in", "thrown", "dead" (and bitten by it).
        driver: &'static str,
        bitten: u32,
        /// The spider: killed, the "splat"s heard, its body's fastest after the hit (km/h),
        /// righted, and where it lies 3 s on: its middle's height, its back's up.
        dead: bool,
        splats: usize,
        flung: f32,
        righted: u32,
        height: f32,
        up: f32,
    }

    /// `model` (as the game tunes it, someone driving it in neutral) sent at `kmh` square into
    /// `into`, its middle on the spider's (or the pole's) line; 3 s. The game is handed back
    /// for more.
    fn crash_in(model: &'static str, kmh: f32, into: Into) -> (Game, Crash) {
        let mut g = far_game();
        match into {
            Into::Spider(k) => spider_at(&mut g, std::f32::consts::PI, k),
            Into::Side(k) => spider_at(&mut g, std::f32::consts::FRAC_PI_2, k),
            Into::Pole => {
                g.world
                    .create_body(
                        &Shape::new_cylinder(2.0, 0.12).unwrap(),
                        &BodySettings::new_static().position(v3(AT + Vec3::Y * 2.0)),
                    )
                    .unwrap();
                for _ in 0..60 {
                    g.step();
                }
            }
        }
        let v = kmh / 3.6;
        // its nose 0.6 s short of the spider's front feet (1.9 m ahead of its middle)
        let start = AT - Vec3::Z * (1.9 + 2.4 + 0.6 * v);
        let beam = model.starts_with("jeep3") || model.starts_with("jeep4");
        let mut slot = 0;
        let mut car = 0;
        if beam {
            car = g
                .beams
                .iter()
                .position(|c| c.model == model)
                .expect("the beam car");
            g.reset_beam(car, start, 0.0);
            g.enter_beam(0, car);
            g.beams[car].body.set_gear(0);
            g.beams[car].want = 0;
        } else {
            slot = g
                .vehs
                .iter()
                .position(|v| v.model == model)
                .expect("the car");
            let group = g.vehs[slot].group;
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(model, file, group, start, 0.0, false, None)
                .unwrap();
            g.enter_vehicle(0, slot).expect("in");
            g.set_gear(slot, 0);
        }
        for _ in 0..20 {
            g.step();
        }
        let held: Vec<String> = if beam {
            Vec::new()
        } else {
            g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.id.clone())
                .collect()
        };
        // sent off at the speed, and again a quarter second later, once Jolt's wheels have
        // spun up to it (they skid it down 3 km/h at first)
        for again in 0..2 {
            if beam {
                for n in &mut g.beams[car].body.nodes {
                    n.v.z = v;
                }
                for w in &mut g.beams[car].body.wheels {
                    w.spin = v / w.radius;
                }
            } else {
                let mut bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
                    .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
                    .collect();
                if let Some(s) = &g.vehs[slot].seat {
                    bodies.push(s.body);
                }
                for b in bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        b.activate();
                        let mut vel = Vec3::from(b.linear_velocity());
                        vel.z = v;
                        let _ = b.set_linear_velocity(vel.into());
                    }
                }
            }
            if again == 0 {
                for _ in 0..15 {
                    g.step();
                }
            }
        }
        g.events.clear();
        let nose = |b: &gmat::beam::BeamBody| {
            let i = |n: &str| b.names[n] as usize;
            let pts = b.local_points();
            ((b.shape[i("bf1lo")] + b.shape[i("bf2lo")]) - (pts[i("bf1lo")] + pts[i("bf2lo")])).z
                * 0.5
        };
        let speed = |g: &Game| {
            if beam {
                g.beams[car].body.velocity().z
            } else {
                g.world
                    .body(g.vehs[slot].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).z)
            }
        };
        let spider = !g.spiders.is_empty();
        let (mut hit, mut before, mut after) = (None, 0.0, 0.0);
        let (mut crush, mut flung) = (0.0f32, 0.0f32);
        let mut last = speed(&g);
        let (mut height, mut up) = (0.0, 0.0);
        let mut died = None;
        for t in 0..300 {
            g.step();
            let s = speed(&g);
            let body = if spider { how(&g).2 } else { 0.0 };
            if hit.is_none() && (last - s > 0.3 || body > 0.6) {
                hit = Some(t);
                before = last * 3.6;
            }
            if hit.is_some_and(|h| t == h + 60) {
                after = s * 3.6;
            }
            last = s;
            if hit.is_some() {
                flung = flung.max(body * 3.6);
            }
            if !beam {
                for p in &g.vehs[slot].built.panels {
                    crush = crush.max(p.crushed(&g.world));
                }
            }
            if spider && died.is_none() && g.spiders[0].dead.is_some() {
                died = Some(t);
            }
            if spider && hit.is_some_and(|h| t == died.unwrap_or(h) + 180) {
                let (p, u, _) = how(&g);
                (height, up) = (p.y - g.floor_at(p.x, p.z, p.y + 1.0), u);
            }
        }
        let driver = match g.players[0].mode {
            Mode::Drive { .. } | Mode::Beam { .. } => "in",
            Mode::Thrown { .. } => "thrown",
            Mode::Dead { .. } => "dead",
            Mode::Walk => "walking",
        };
        let (engine, lost, torn, burning) = if beam {
            let b = &g.beams[car].body;
            crush = nose(b);
            (b.engine(), Vec::new(), b.broken, b.blown)
        } else {
            let v = &g.vehs[slot];
            let lost = held
                .iter()
                .filter(|id| {
                    v.built
                        .panels
                        .iter()
                        .any(|p| &p.id == *id && p.weld.is_none())
                })
                .cloned()
                .collect();
            (v.engine, lost, 0, v.burning)
        };
        let (dead, righted, bitten) = g
            .spiders
            .first()
            .map_or((false, 0, 0), |s| (s.dead.is_some(), s.righted, s.bitten));
        let splats = g.events.iter().filter(|e| e["k"] == "splat").count();
        let c = Crash {
            before,
            after,
            engine,
            lost,
            crush,
            torn,
            burning,
            driver,
            bitten,
            dead,
            splats,
            flung,
            righted,
            height,
            up,
        };
        (g, c)
    }

    fn crash(model: &'static str, kmh: f32, into: Into) -> Crash {
        crash_in(model, kmh, into).1
    }

    #[test]
    fn a_car_at_speed_kills_the_spider() {
        // "the spider needs to be killable with a car at high speed" (D-51): square on, a
        // sedan and the v4 jeep at 60 km/h; a sedan into its side at 60
        for (model, into) in [
            ("sedan", Into::Spider(HEAVY)),
            ("sedan", Into::Side(HEAVY)),
            ("jeep4", Into::Spider(HEAVY)),
        ] {
            let (g, c) = crash_in(model, 60.0, into);
            eprintln!(
                "KILLED: a {model} at {:.1} km/h into {into:?}: dead {}, {} splat, its body \
                 flung at {:.1} km/h, lying 3 s on at {:.2} m, up {:.2}; the {model} left at \
                 {:.1} km/h",
                c.before, c.dead, c.splats, c.flung, c.height, c.up, c.after
            );
            assert!(c.dead && c.splats == 1, "{model} into {into:?}: not killed");
            assert!(g.spiders[0].deaths == 1);
        }
    }

    #[test]
    fn a_slow_knock_does_not_kill_it_and_it_stands_again() {
        // below the line it is knocked about and stays alive: a sedan, the bike and the v4
        // jeep at 40 km/h square on, a sedan into its side at 45; then told to walk, it walks
        for (model, kmh, into) in [
            ("sedan", 40.0, Into::Spider(HEAVY)),
            ("motorbike", 40.0, Into::Spider(HEAVY)),
            ("jeep4", 40.0, Into::Spider(HEAVY)),
            ("sedan", 45.0, Into::Side(HEAVY)),
        ] {
            let (mut g, c) = crash_in(model, kmh, into);
            let from = how(&g).0;
            let ahead = (g.spiders[0].spider.torso_state(&g.world).1 * Vec3::Z).with_y(0.0);
            g.spiders[0].told = Some((ahead.normalize_or(Vec3::Z), 0.5));
            for _ in 0..180 {
                g.step();
            }
            let (to, up, _) = how(&g);
            let walked = (to - from).with_y(0.0).length();
            eprintln!(
                "KNOCKED: a {model} at {:.1} km/h into {into:?}: dead {}, its body flung at \
                 {:.1} km/h, righted {}; told to walk, 3 s later {walked:.1} m on, up {up:.2}",
                c.before, c.dead, c.flung, g.spiders[0].righted
            );
            assert!(!c.dead && c.splats == 0, "{model} at {kmh} killed it");
            assert!(c.flung > 1.0, "{model} at {kmh} did not move it");
            assert!(up > 0.9 && walked > 1.0, "it did not walk on after {model}");
        }
        // knocked over (shoved up at one side of its body, 1.5 m/s of its weight a tick for
        // four ticks: Jolt refuses more at once, too fast a spin), it stands up again where it
        // lies
        let mut g = far_game();
        spider_at(&mut g, 0.0, HEAVY);
        let (torso, m) = (g.spiders[0].spider.torso, g.spiders[0].spider.build.mass());
        for _ in 0..4 {
            let (p, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
            let side = p + r * Vec3::X * sp::CEPH_HALF.x;
            if let Ok(mut b) = g.world.body_mut(torso) {
                b.add_impulse_at_point((Vec3::Y * m * 1.5).into(), v3(side))
                    .expect("a shove Jolt takes");
            }
            g.step();
        }
        let mut lowest = 1.0f32;
        for _ in 0..600 {
            g.step();
            lowest = lowest.min(how(&g).1);
        }
        let (_, up, _) = how(&g);
        eprintln!(
            "ROLLED: its back's up at least {lowest:.2}; righted {}; 10 s on, up {up:.2}",
            g.spiders[0].righted
        );
        assert!(lowest < UPRIGHT && g.spiders[0].righted >= 1 && up > 0.9);
        assert!(g.spiders[0].dead.is_none());
    }

    #[test]
    fn the_spider_shrugs_off_bullets_and_crates() {
        // "shrugs off bullets and crates": a magazine into its front, a crate flung at the
        // wand's full charge into it, one yeeted, one dropped from 8 m onto its back; and what
        // the sword does to it (the blade left as it is). Each against the spider before
        // D-51 (its build's own weight) for scale.
        for k in [HEAVY, 1.0] {
            let mut g = far_game();
            spider_at(&mut g, std::f32::consts::PI, k);
            let torso = g.spiders[0].spider.torso;
            let start = how(&g).0;
            let mut fastest = 0.0f32;
            let mut watch = |g: &mut Game, ticks: u32, fastest: &mut f32| {
                for _ in 0..ticks {
                    g.step();
                    *fastest = fastest.max(how(g).2);
                }
            };
            for _ in 0..MAG {
                let at = how(&g).0 + Vec3::new(0.0, 0.05, -sp::CEPH_HALF.z);
                g.shot_hit(torso, at, Vec3::Z, 1);
                watch(&mut g, FIRE_TICKS as u32, &mut fastest);
            }
            let shot = (how(&g).0 - start).with_y(0.0).length();
            let shot_fastest = fastest;
            // crates: 30 kg, 1 m across
            let crate_body = g
                .objs
                .iter()
                .find(|o| o.alive && o.mat == "wood")
                .and_then(|o| o.body)
                .expect("a crate");
            let mut throw = |g: &mut Game, from: Vec3, vel: Vec3| {
                if let Ok(mut b) = g.world.body_mut(crate_body) {
                    let _ = b.set_position(v3(from), oxijolt::Activation::Activate);
                    let _ = b.set_rotation(Quat::IDENTITY.into(), oxijolt::Activation::Activate);
                    let _ = b.set_linear_velocity(vel.into());
                    let _ = b.set_angular_velocity(oxijolt::Vec3::ZERO);
                }
                let before = how(g).0;
                let mut most = 0.0f32;
                for _ in 0..90 {
                    g.step();
                    most = most.max(how(g).2);
                }
                ((how(g).0 - before).with_y(0.0).length(), most)
            };
            let ahead = |g: &Game| how(g).0 + Vec3::new(0.0, 0.1, -2.2);
            let a = ahead(&g);
            let flung = throw(&mut g, a, Vec3::Z * FLING);
            let a = ahead(&g);
            let yeeted = throw(&mut g, a, Vec3::Z * YEET);
            let above = how(&g).0 + Vec3::new(0.0, 8.0, -0.5);
            let dropped = throw(&mut g, above, Vec3::ZERO);
            // the sword: five strikes across its cephalothorax
            let before = how(&g).0;
            let mut struck = 0.0f32;
            for _ in 0..5 {
                g.strike(torso, Vec3::X, 1);
                watch(&mut g, STRIKE_AGAIN as u32, &mut struck);
            }
            let swept = (how(&g).0 - before).with_y(0.0).length();
            let (_, up, _) = how(&g);
            let s = &g.spiders[0];
            eprintln!(
                "SHRUGS (x{k}, {:.0} kg): a magazine ({MAG}) moved it {shot:.2} m, its body at \
                 most {shot_fastest:.2} m/s; a crate at {FLING} m/s {:.2} m, {:.2} m/s; at \
                 {YEET} m/s {:.2} m, {:.2} m/s; dropped from 8 m {:.2} m, {:.2} m/s; five \
                 sword strikes {swept:.2} m, {struck:.2} m/s; dead {}, up {up:.2}",
                s.spider.build.mass(),
                flung.0,
                flung.1,
                yeeted.0,
                yeeted.1,
                dropped.0,
                dropped.1,
                s.dead.is_some()
            );
            assert!(s.dead.is_none() && s.deaths == 0);
            if k == HEAVY {
                assert!(shot < 0.2 && shot_fastest < 0.3, "the bullets moved it");
                assert!(flung.1 < 1.5 && yeeted.1 < 1.5, "a crate moved it");
                assert!(up > 0.9);
            }
        }
    }

    #[test]
    fn hitting_the_spider_hurts_the_car() {
        // "and should damage the car significantly": a sedan at 60 km/h into it, against the
        // same into a pole 0.24 m across
        let spider = crash("sedan", 60.0, Into::Spider(HEAVY));
        let pole = crash("sedan", 60.0, Into::Pole);
        eprintln!(
            "HURTS: a sedan at {:.1} km/h into the spider: engine {:.0}%, crushed {:.2} m, lost \
             {:?}, left at {:.1} km/h, its driver {}; into a pole: engine {:.0}%, crushed {:.2} \
             m, lost {:?}, left at {:.1} km/h, its driver {}",
            spider.before,
            spider.engine * 100.0,
            spider.crush,
            spider.lost,
            spider.after,
            spider.driver,
            pole.engine * 100.0,
            pole.crush,
            pole.lost,
            pole.after,
            pole.driver
        );
        assert!(spider.engine < 0.5, "its engine came off too well");
        assert!(spider.engine < pole.engine + 0.25);
        assert!(spider.after < spider.before * 0.4, "it was hardly slowed");
        assert!(spider.lost.len() >= 2);
    }

    #[test]
    fn a_dead_spider_lies_then_a_new_one_comes_away_from_players() {
        // "easy to die, easy to respawn": run down (a sedan into its side: square on, its body
        // comes to rest on the car's nose), it lies limp where it fell; `AGAIN_AFTER` s on it
        // is gone and a new one stands on open ground away from every player (the player
        // waiting where the first spider in town would have stood)
        let (mut g, c) = crash_in("sedan", 60.0, Into::Side(HEAVY));
        assert!(c.dead);
        let died = g.spiders[0].dead.unwrap();
        g.set_gear(g.vehs.iter().position(|v| v.model == "sedan").unwrap(), 0);
        g.players[0].input.act += 1;
        g.step();
        let start = Vec3::from(g.city.spawn);
        let first = g.spider_spot(start, &[], &[]).expect("open ground");
        if let Some(cid) = g.players[0].character {
            let floor = g.floor_at(first.x, first.z, first.y + 2.0);
            let _ = g
                .world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(first.with_y(floor + 0.05)));
        }
        let lying = |g: &Game| {
            let (p, u, v) = how(g);
            (p.y - g.floor_at(p.x, p.z, p.y + 1.0), u, v)
        };
        while g.tick < died + 600 {
            g.step();
        }
        let (h10, _, v10) = lying(&g);
        let corpse = how(&g).0;
        let again = died + (AGAIN_AFTER / DT).round() as u64;
        while g.tick < again - 1 {
            g.step();
        }
        let still = g.spiders[0].dead.is_some() && how(&g).0.distance(corpse) < 0.5;
        g.step();
        g.step();
        let back = g.spiders[0].dead.is_none();
        let at = how(&g).0;
        let you = g.player_spots()[0];
        let off = (at - you).with_y(0.0).length();
        g.spiders[0].told = None;
        for _ in 0..120 {
            g.step();
        }
        let (stand, up, _) = lying(&g);
        eprintln!(
            "AGAIN: 10 s dead its body {h10:.2} m off the ground, moving {v10:.2} m/s; still \
             there at {:.0} s {still}; a new one at {:.0} s {back}, at ({:.1}, {:.1}), {off:.1} m \
             from the player (the first spot {:.1} m from them); 2 s on its body {stand:.2} m up, \
             its back's up {up:.2}",
            AGAIN_AFTER - DT,
            AGAIN_AFTER + DT,
            at.x,
            at.z,
            (first - you).with_y(0.0).length()
        );
        assert!(
            h10 < 0.4 && v10 < 0.1,
            "the corpse does not lie still and low"
        );
        assert!(still, "it went before its time");
        assert!(back, "no new spider");
        assert!(
            off >= PLACE_FROM - 0.5,
            "the new one is {off:.1} m from the player"
        );
        assert!(stand > 0.5 && up > 0.9, "the new one does not stand");
    }

    /// What `spider_hits` costs a tick (`cargo test --release -p play spider_hits_cost --
    /// --ignored --nocapture`): hunting with nothing near, a car parked against its legs, and a
    /// sedan into it at 60 km/h; and a step with it hunting and dead.
    #[test]
    #[ignore]
    fn spider_hits_cost() {
        let mut g = far_game();
        spider_at(&mut g, std::f32::consts::PI, HEAVY);
        cost_taken();
        for _ in 0..600 {
            g.step();
        }
        let far = cost_taken();
        let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle("sedan", file, group, AT - Vec3::Z * 3.9, 0.0, false, None)
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        cost_taken();
        for _ in 0..600 {
            g.step();
        }
        let parked = cost_taken();
        cost_taken();
        let (_, c) = crash_in("sedan", 60.0, Into::Spider(HEAVY));
        let hit = cost_taken();
        assert!(c.dead);
        eprintln!(
            "COST: spider_hits a tick, most and mean (µs): nothing near {:.1}, {:.1}; a car parked \
             against it {:.1}, {:.1}; a sedan into it at 60 km/h (its run from launch, 5 s) {:.1}, {:.1}",
            far.0, far.1, parked.0, parked.1, hit.0, hit.1
        );
    }

    /// The table (`cargo test --release -p play spider_crash_table -- --ignored --nocapture`;
    /// `SPIDER_K`, `SPIDER_CARS`, `SPIDER_KMH`, `SPIDER_POLE`, `SPIDER_SIDE` to vary it): each
    /// car at 40, 60 and 80 km/h into the spider.
    #[test]
    #[ignore]
    fn spider_crash_table() {
        let k: f32 = std::env::var("SPIDER_K")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(HEAVY);
        let models: Vec<String> = std::env::var("SPIDER_CARS")
            .map(|s| s.split(',').map(String::from).collect())
            .unwrap_or(vec![
                "sedan".into(),
                "police".into(),
                "motorbike".into(),
                "jeep4".into(),
            ]);
        let speeds: Vec<f32> = std::env::var("SPIDER_KMH")
            .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or(vec![40.0, 60.0, 80.0]);
        let into = if std::env::var("SPIDER_SIDE").is_ok() {
            Into::Side(k)
        } else {
            Into::Spider(k)
        };
        for m in &models {
            let m: &'static str = Box::leak(m.clone().into_boxed_str());
            for &kmh in &speeds {
                let c = crash(m, kmh, into);
                eprintln!("CRASH {m} {kmh} into {into:?}: {c:?}");
            }
            if std::env::var("SPIDER_POLE").is_ok() {
                for &kmh in &speeds {
                    let c = crash(m, kmh, Into::Pole);
                    eprintln!("CRASH {m} {kmh} into a pole: {c:?}");
                }
            }
        }
    }
}
