//! The spider in the town (D-38; the owner, 2026-11-02: "let's keep pushing forward on the
//! spider"). Its walk drives its body here as it did in training: every decision the policy
//! sees what it saw there. Since D-43 the walk is gmgof's tetrapod (`lab::spider_gait`) on the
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
//! Not yet: hating light, webs, climbing, being killed.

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
            let Some(at) = self.spider_spot(start, &taken) else {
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
    /// another spider within 12, not in the car lot.
    fn spider_spot(&self, start: Vec3, taken: &[Vec3]) -> Option<Vec3> {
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
        };
        let steps = ((PLACE_TO - PLACE_FROM) / 2.5) as usize;
        // off the road first (a car park, a plaza: paved, kerb height), then anywhere flat
        for (lo, hi) in [(0.1, 0.3), (-0.01, 0.3)] {
            for s in 0..=steps {
                let r = PLACE_FROM + s as f32 * 2.5;
                for i in 0..48 {
                    let a = i as f32 * std::f32::consts::TAU / 48.0;
                    let c = start + Vec3::new(r * a.sin(), 0.0, r * a.cos());
                    if open(c, lo, hi) {
                        return Some(c.with_y(floor(c.x, c.z)));
                    }
                }
            }
        }
        None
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
        let group = GROUP + self.spiders.len() as u32;
        let build = walker.build();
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
        });
        Ok(())
    }

    /// Before the step: each spider, at each decision, told the way to the nearest player
    /// and walked by its policy; one lying upside down too long stood up again.
    pub(crate) fn spiders(&mut self) {
        if self.spiders.is_empty() {
            return;
        }
        let targets: Vec<Vec3> = self
            .players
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
                _ => None,
            })
            .collect();
        for i in 0..self.spiders.len() {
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
        s.righted += 1;
        println!(
            "play: a spider stood up again at ({:.1}, {:.1})",
            at.x, at.z
        );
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
}
