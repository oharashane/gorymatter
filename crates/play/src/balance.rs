//! Robots that don't fall over (D-197). The owner, 2026-11-18: "i'm concerned how much the robots
//! are falling over. being knocked over is fine, and zombies falling over is fine. but robots should
//! be exceptionally stable walkers. i think we're should look into cheating with self balancing for
//! the robot's maybe".
//!
//! - **The census** (`Troopers::census`, for the measures): each robot standing keeps its last
//!   `HISTORY` ticks (`Watch`): where it was, how fast, whether it was turning, how near another
//!   robot, a zombie or a moving vehicle came, the hardest jolt its trunk took, what it was doing;
//!   when it goes down, `fall_of` reads that and the ground it walked over and says why (`Fall`).
//! - **The assist** (`Assist`, the owner's "cheating with self balancing"): forces the walk's motors
//!   do not make, capped so that a real knock still floors it. Each tick a robot stands, a torque on
//!   its pelvis and its chest toward the tilt its walk wants them at (never their yaw), a spring and
//!   damping on the tilt less that part's steady tilt off the walk's (its own lean, `Watch::bias`),
//!   capped per part (`Assist::Strong`, the game's; the others are kept for the measures).
//!   A knock (its trunk jolted past `GATE_JOLT` in a tick, or tipped past `GATE_TILT`) switches it
//!   off for `GATE_SECS`, so it goes down as before, and zaps upright (D-189).

use super::*;
use crate::base::Task;
use std::collections::VecDeque;

/// How many ticks back a fall is looked at (1.5 s).
pub(crate) const HISTORY: usize = 90;

/// One tick of a standing robot, for the census.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sample {
    pub(crate) tick: u64,
    pub(crate) pelvis: Vec3,
    /// Its centre of mass's speed across the ground (m/s) and the command's.
    pub(crate) speed: f32,
    pub(crate) asked: f32,
    /// How far its feet face off the way it is told (rad), and turning on the spot.
    pub(crate) turn: f32,
    pub(crate) spot: bool,
    /// The nearest of another robot's parts to one of its own (m, between the parts' middles), a
    /// living zombie's, and a vehicle moving faster than 2 m/s (its chassis's middle, m).
    pub(crate) robot: f32,
    pub(crate) zombie: f32,
    pub(crate) vehicle: f32,
    /// The hardest jolt its trunk (pelvis, abdomen, chest) and its limbs took this tick (m/s in a
    /// tick, gravity's taken out).
    pub(crate) jolt: f32,
    pub(crate) limb: f32,
    /// How upright its chest was (1 standing).
    pub(crate) up: f32,
    /// Swinging a blow, holding someone, and its task's name.
    pub(crate) striking: bool,
    pub(crate) holding: bool,
    pub(crate) task: &'static str,
}

/// A robot's watch: its last ticks, for the census, and when it was made.
#[derive(Clone, Debug, Default)]
pub(crate) struct Watch {
    pub(crate) ring: VecDeque<Sample>,
    pub(crate) born: u64,
    /// The trunk's and the limbs' hardest jolt in the last step (written after the step).
    pub(crate) jolt: f32,
    pub(crate) limb: f32,
    /// The assist is off until this tick (a knock).
    pub(crate) off_until: u64,
    /// The point of its way it was going to when the base last began watching it for being stuck
    /// (`base::zap_check`).
    pub(crate) goal: Option<Vec3>,
    /// The pelvis's and the chest's steady tilt off what the walk wants (rad, an axis times an
    /// angle, followed over `BIAS_SECS`): its own lean, which the assist leaves alone.
    pub(crate) bias: [Vec3; 2],
    /// The assist's torque and push last tick (for the measures: N·m, N).
    pub(crate) torque: f32,
    pub(crate) push: f32,
}

/// The self-balancing assist's kinds (`PLAY_BALANCE` picks one for a measure).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Assist {
    /// None: the walk alone (D-183).
    Off,
    /// A torque on the pelvis and the chest toward their wanted tilt, capped at `UPRIGHT_CAP` each.
    Upright,
    /// The same capped at `STRONG_CAP` each.
    Strong,
    /// The same capped at `LIGHT_CAP` each.
    Light,
    /// The same capped at `FIRM_CAP` each, let go only past `FIRM_TILT`.
    Firm,
    /// `Upright` and a push across the ground at the pelvis while the capture point is outside the
    /// feet, capped at `HOLD_CAP`.
    Hold,
}

impl Assist {
    pub(crate) fn named(n: &str) -> Option<Assist> {
        match n {
            "off" => Some(Assist::Off),
            "upright" => Some(Assist::Upright),
            "strong" => Some(Assist::Strong),
            "light" => Some(Assist::Light),
            "firm" => Some(Assist::Firm),
            "hold" => Some(Assist::Hold),
            _ => None,
        }
    }

    /// The game's: `PLAY_BALANCE`, else `DEFAULT`.
    pub(crate) fn current() -> Assist {
        static ONCE: std::sync::OnceLock<Assist> = std::sync::OnceLock::new();
        *ONCE.get_or_init(|| {
            std::env::var("PLAY_BALANCE")
                .ok()
                .and_then(|v| Assist::named(v.trim()))
                .unwrap_or(DEFAULT)
        })
    }
}

/// The assist every robot has.
pub(crate) const DEFAULT: Assist = Assist::Strong;

/// The tilt spring (N·m a radian) and its damping (N·m a radian a second), each of the two parts.
pub(crate) const TILT_K: f32 = 1500.0;
pub(crate) const TILT_D: f32 = 150.0;

/// `TILT_K` and `TILT_D`, or `PLAY_BALANCE_KD=k,d` for a measure.
fn gains() -> (f32, f32) {
    static ONCE: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        let v: Vec<f32> = std::env::var("PLAY_BALANCE_KD")
            .unwrap_or_default()
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        match v[..] {
            [k, d] => (k, d),
            _ => (TILT_K, TILT_D),
        }
    })
}
/// The tilt left alone (rad) on the pelvis and on the chest: the walk's own sway
/// (`PLAY_BALANCE_DEAD=pelvis,chest` for a measure).
pub(crate) const DEAD: [f32; 2] = [0.0, 0.0];

fn dead() -> [f32; 2] {
    static ONCE: std::sync::OnceLock<[f32; 2]> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        let Ok(v) = std::env::var("PLAY_BALANCE_DEAD") else {
            return DEAD;
        };
        let mut it = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok());
        match (it.next(), it.next()) {
            (Some(a), Some(b)) => [a, b],
            (Some(a), None) => [a, a],
            _ => DEAD,
        }
    })
}

/// The torque's cap on each part (N·m): 200 kg with its centre of mass about 1 m up topples with
/// about 1960 N·m a radian, so `UPRIGHT_CAP` on both holds a lean of about 0.3 rad at most.
pub(crate) const UPRIGHT_CAP: f32 = 300.0;
pub(crate) const STRONG_CAP: f32 = 900.0;
pub(crate) const LIGHT_CAP: f32 = 150.0;
pub(crate) const FIRM_CAP: f32 = 1500.0;
pub(crate) const FIRM_TILT: f32 = 0.8;
/// The push across the ground: N a metre the capture point is outside the feet (expanded by
/// `HOLD_MARGIN`), capped at `HOLD_CAP` N (a sixth of its weight).
pub(crate) const HOLD_K: f32 = 1500.0;
pub(crate) const HOLD_MARGIN: f32 = 0.2;
pub(crate) const HOLD_CAP: f32 = 330.0;
/// A knock: its trunk jolted past this in a tick (m/s), or its chest tipped past this (rad); the
/// assist is off this long after (s).
pub(crate) const GATE_JOLT: f32 = 2.5;
pub(crate) const GATE_TILT: f32 = 0.6;
pub(crate) const GATE_SECS: f32 = 3.0;

/// The torque turning a part at `rot` (spinning at `ang`) toward the tilt of `want`, not its yaw,
/// less its steady tilt off it (`bias`, followed here over `BIAS_SECS` and at most `BIAS_MOST`):
/// the walk's own lean is left alone and what changes quickly, a topple, is resisted. Nothing
/// within `dead` (rad); past that a spring on the excess and the damping of its tipping.
fn tilt_torque(
    rot: Quat,
    want: Quat,
    ang: Vec3,
    cap: f32,
    dead: f32,
    bias: &mut Vec3,
    secs: f32,
) -> Vec3 {
    let up = rot * Vec3::Y;
    let up_want = want * Vec3::Y;
    let axis = up.cross(up_want);
    let angle = axis.length().atan2(up.dot(up_want));
    let e = axis.normalize_or_zero() * angle;
    if secs > 0.0 {
        *bias += (e - *bias) * (DT / secs).min(1.0);
        let most = bias_most();
        if bias.length() > most {
            *bias = bias.normalize() * most;
        }
    }
    let e = e - *bias;
    let over = (e.length() - dead).max(0.0);
    if over <= 0.0 {
        return Vec3::ZERO;
    }
    let e = e.normalize_or_zero() * over;
    let ease = if dead > 0.0 {
        (over / dead).min(1.0)
    } else {
        1.0
    };
    let spin = ang - Vec3::Y * ang.y;
    let (k, d) = gains();
    let tau = e * k - spin * (d * ease);
    let n = tau.length();
    if n > cap { tau * (cap / n) } else { tau }
}

/// How long the steady tilt is followed over (s; `PLAY_BALANCE_BIAS` for a measure, 0 none), and
/// the most it may be (rad). March, every robot's walk in the game, has none: with none it went up
/// and down the hills as fast as alone and never fell on the course's kerbs, while with the bias
/// over 1.5 s one kerb's robot fell 10 times in 180 s; the other walks have it, or the tilt's
/// spring slowed them on the hills (D-197).
pub(crate) const BIAS_SECS: f32 = 1.5;
pub(crate) const BIAS_MOST: f32 = 0.15;

fn bias_most() -> f32 {
    static ONCE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        std::env::var("PLAY_BALANCE_BIAS_MOST")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(BIAS_MOST)
    })
}

fn bias_secs(walk: &str) -> f32 {
    static ONCE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let set = *ONCE.get_or_init(|| {
        std::env::var("PLAY_BALANCE_BIAS")
            .ok()
            .and_then(|v| v.parse().ok())
    });
    set.unwrap_or(if walk == "march" { 0.0 } else { BIAS_SECS })
}

/// A robot's fall, and why.
#[derive(Clone, Debug)]
pub(crate) struct Fall {
    pub(crate) tick: u64,
    pub(crate) robot: usize,
    /// Its duty's name (gate guard, patrol, police) and its walk.
    pub(crate) duty: String,
    pub(crate) walk: &'static str,
    pub(crate) at: Vec3,
    /// The cause, by `CAUSES`' order (the first that holds).
    pub(crate) cause: &'static str,
    /// What held over its last `HISTORY` ticks.
    pub(crate) flags: Vec<&'static str>,
    pub(crate) detail: String,
}

/// The causes in the order they are judged: a real knock first, walking on the flat last.
pub(crate) const CAUSES: [&str; 11] = [
    "knock",
    "off a vehicle",
    "just zapped",
    "carrying or escorting",
    "another robot",
    "a zombie (fighting or bumping)",
    "kerb or step",
    "slope",
    "turning",
    "walking",
    "standing",
];

/// A trunk jolt past this in a tick while still upright (its chest `KNOCK_UP` up at least) is a
/// knock (m/s): walking, the trunk's is under 1; a robot's foot catching a kerb as it topples jolts
/// it 2.5 to 4 once already tipping.
pub(crate) const KNOCK_JOLT: f32 = 3.0;
pub(crate) const KNOCK_UP: f32 = 0.9;

impl Game {
    /// For pictures (`PLAY_ROBOT_CAR=mph`, with `PLAY_ROBOT_DEMO`): `PLAY_ROBOT_CAR_AT` s (6 unless
    /// set) after the first robot sets off, a sedan 14 m to its right rolling straight at it at that
    /// speed, the knock the assist must not hold.
    pub(crate) fn balance_car_demo(&mut self) {
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let Some(mph) = std::env::var("PLAY_ROBOT_CAR")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        if DONE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let Some(tr) = self.troopers.list.first() else {
            return;
        };
        let after = std::env::var("PLAY_ROBOT_CAR_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(6.0);
        if self.tick < tr.start_at + (after / DT) as u64 {
            return;
        }
        DONE.store(true, std::sync::atomic::Ordering::Relaxed);
        let s = h::State::read(&self.world, &tr.body);
        let yaw = lab::march::yaw_of(s.rot[h::PELVIS]);
        let at = s.pos[h::PELVIS];
        // (from its right: its facing turned a quarter clockwise)
        let right = Vec3::new(-yaw.cos(), 0.0, yaw.sin());
        let from = at + right * 14.0;
        let from = from.with_y(self.floor_at(from.x, from.z, at.y + 2.0));
        let way = (at - from).with_y(0.0).normalize_or(Vec3::Z);
        let Ok(file) = vehicle::load(&self.root.join(vehicle::model_path("sedan"))) else {
            return;
        };
        let group = self.vehs.len() as u32 + 1;
        let Ok(slot) = self.spawn_vehicle(
            "sedan",
            file,
            group,
            from,
            way.x.atan2(way.z).to_degrees(),
            false,
            None,
        ) else {
            return;
        };
        self.rouse(slot);
        self.vehs[slot].ign.parked = false;
        self.vehs[slot].gear = 0;
        self.vehs[slot].want = 0;
        let v = &self.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                let _ = b.set_linear_velocity((way * mph / 2.236_94).into());
            }
        }
        println!("play: the robots' demo: a sedan at {mph:.0} mph at robot 0 from 14 m");
    }

    /// Robot `t`, standing and its walk's `desired` orientations decided: the assist's torque and
    /// push for this tick (see the module's note).
    pub(crate) fn balance_assist(&mut self, t: usize, s: &h::State, desired: &[Quat]) {
        let assist = Assist::current();
        let tick = self.tick;
        let tr = &mut self.troopers.list[t];
        tr.watch.torque = 0.0;
        tr.watch.push = 0.0;
        if assist == Assist::Off {
            return;
        }
        // (a knock: off for a while, so it goes down as it would)
        let tilt = (s.rot[h::CHEST] * Vec3::Y).y.clamp(-1.0, 1.0).acos();
        let gate_tilt = if assist == Assist::Firm {
            FIRM_TILT
        } else {
            GATE_TILT
        };
        if tr.watch.jolt > GATE_JOLT || tilt > gate_tilt {
            tr.watch.off_until = tick + (GATE_SECS / DT) as u64;
            tr.watch.bias = [Vec3::ZERO; 2];
        }
        if tick < tr.watch.off_until {
            return;
        }
        let cap = match assist {
            Assist::Strong => STRONG_CAP,
            Assist::Light => LIGHT_CAP,
            Assist::Firm => FIRM_CAP,
            _ => UPRIGHT_CAP,
        };
        let mut most = 0.0f32;
        let mut torques = Vec::new();
        for (k, i) in [h::PELVIS, h::CHEST].into_iter().enumerate() {
            let tau = tilt_torque(
                s.rot[i],
                desired[i],
                s.ang[i],
                cap,
                dead()[k],
                &mut tr.watch.bias[k],
                bias_secs(tr.walker.style.name),
            );
            most = most.max(tau.length());
            torques.push((tr.body.parts[i], tau));
        }
        let mut push = Vec3::ZERO;
        if assist == Assist::Hold {
            // the capture point against the box round both ankles, out by the margin
            let com = s.centre_of_mass();
            let v = s.com_velocity();
            let omega =
                (9.81 / (com.y - s.pos[h::FOOT_L].y.min(s.pos[h::FOOT_R].y)).max(0.3)).sqrt();
            let xi = com + v / omega;
            let (a, b) = (s.pos[h::FOOT_L], s.pos[h::FOOT_R]);
            let lo = a.min(b) - Vec3::splat(HOLD_MARGIN);
            let hi = a.max(b) + Vec3::splat(HOLD_MARGIN);
            let inside = xi.clamp(lo, hi);
            let out = (inside - xi).with_y(0.0);
            push = out * HOLD_K;
            let n = push.length();
            if n > HOLD_CAP {
                push *= HOLD_CAP / n;
            }
        }
        tr.watch.torque = most;
        tr.watch.push = push.length();
        let pelvis = tr.body.parts[h::PELVIS];
        for (b, tau) in torques {
            if tau != Vec3::ZERO
                && let Ok(mut body) = self.world.body_mut(b)
            {
                let _ = body.add_torque(tau.into());
            }
        }
        if push != Vec3::ZERO
            && let Ok(mut body) = self.world.body_mut(pelvis)
        {
            let _ = body.add_force(push.into());
        }
    }

    /// Before the step, census on: each standing robot's tick into its watch.
    pub(crate) fn balance_watch(&mut self) {
        // (`PLAY_FALLS=1`: a server's census, each fall and why in its log)
        static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *ENV.get_or_init(|| std::env::var_os("PLAY_FALLS").is_some()) {
            self.troopers.census = true;
        }
        if !self.troopers.census {
            return;
        }
        let tick = self.tick;
        let n = self.troopers.list.len();
        // every robot's parts' middles, and the living zombies' and the moving vehicles'
        let parts: Vec<Vec<Vec3>> = self
            .troopers
            .list
            .iter()
            .map(|tr| {
                tr.body
                    .parts
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !tr.body.spec.parts[*i].cut)
                    .map(|(_, &p)| self.body_at(p))
                    .collect()
            })
            .collect();
        let zombies: Vec<Vec3> = (0..self.zombies.len())
            .filter(|&z| self.zombie_alive(z))
            .flat_map(|z| {
                self.zombies[z]
                    .body
                    .parts
                    .iter()
                    .map(|&p| self.body_at(p))
                    .collect::<Vec<_>>()
            })
            .collect();
        let moving: Vec<Vec3> = self
            .vehs
            .iter()
            .filter_map(|v| {
                let b = self.world.body(v.built.chassis).ok()?;
                (Vec3::from(b.linear_velocity()).length() > 2.0).then(|| Vec3::from(b.position()))
            })
            .collect();
        let nearest = |mine: &[Vec3], others: &[Vec3]| -> f32 {
            let mut best = f32::MAX;
            for a in mine {
                for b in others {
                    best = best.min(a.distance(*b));
                }
            }
            best
        };
        for t in 0..n {
            let tr = &self.troopers.list[t];
            if tr.life != crate::trooper::Life::Up {
                continue;
            }
            let mine = &parts[t];
            let pelvis = mine.first().copied().unwrap_or(Vec3::ZERO);
            let mut robot = f32::MAX;
            for (o, other) in parts.iter().enumerate() {
                if o == t || other.is_empty() || other[0].distance(pelvis) > 2.5 {
                    continue;
                }
                robot = robot.min(nearest(mine, other));
            }
            let near_z: Vec<Vec3> = zombies
                .iter()
                .copied()
                .filter(|z| z.distance(pelvis) < 2.5)
                .collect();
            let zombie = nearest(mine, &near_z);
            let vehicle = moving
                .iter()
                .map(|v| v.distance(pelvis))
                .fold(f32::MAX, f32::min);
            let v = self
                .world
                .body(tr.body.parts[h::PELVIS])
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let (striking, holding, task) = match tr.brain.as_deref() {
                Some(b) => (
                    b.strike.is_some(),
                    b.holding.is_some(),
                    match b.task {
                        Task::Duty => "duty",
                        Task::Clear { .. } => "clear",
                        Task::Chase { .. } => "chase",
                        Task::Escort { .. } => "escort",
                        Task::Terminate { .. } => "terminate",
                        Task::Fetch { .. } => "fetch",
                        Task::Load { .. } => "load",
                        Task::Back => "back",
                    },
                ),
                None => (false, false, "none"),
            };
            let sample = Sample {
                tick,
                pelvis,
                speed: v.with_y(0.0).length(),
                asked: tr.cmd.speed,
                turn: lab::march::angle_diff(tr.cmd.heading, tr.walker.feet_facing()).abs(),
                spot: tr.spot_turning,
                robot,
                zombie,
                vehicle,
                jolt: tr.watch.jolt,
                limb: tr.watch.limb,
                up: self
                    .world
                    .body(tr.body.parts[h::CHEST])
                    .map_or(1.0, |b| (Quat::from(b.rotation()) * Vec3::Y).y),
                striking,
                holding,
                task,
            };
            let w = &mut self.troopers.list[t].watch;
            w.ring.push_back(sample);
            while w.ring.len() > HISTORY {
                w.ring.pop_front();
            }
        }
    }

    /// Robot `t` has just gone down: why, from its watch and the ground it walked over.
    pub(crate) fn fall_of(&self, t: usize) -> Fall {
        let tr = &self.troopers.list[t];
        let tick = self.tick;
        let ring = &tr.watch.ring;
        let at = self.body_at(tr.body.parts[h::PELVIS]);
        let any = |f: &dyn Fn(&Sample) -> bool| ring.iter().any(f);
        let most = |f: &dyn Fn(&Sample) -> f32| ring.iter().map(f).fold(0.0f32, f32::max);
        let least = |f: &dyn Fn(&Sample) -> f32| ring.iter().map(f).fold(f32::MAX, f32::min);
        let jolt = most(&|s| s.jolt);
        let upright_jolt = most(&|s| if s.up >= KNOCK_UP { s.jolt } else { 0.0 });
        let limb = most(&|s| s.limb);
        let robot = least(&|s| s.robot);
        let zombie = least(&|s| s.zombie);
        let vehicle = least(&|s| s.vehicle);
        let turn = most(&|s| s.turn);
        let speed = ring.iter().map(|s| s.speed).sum::<f32>() / ring.len().max(1) as f32;
        let asked = most(&|s| s.asked);
        let age = (tick.saturating_sub(tr.watch.born)) as f32 * DT;
        let police = matches!(
            tr.brain.as_deref().map(|b| b.duty),
            Some(crate::base::Duty::Police { .. })
        );
        let zapped = tr
            .brain
            .as_deref()
            .and_then(|b| b.zapped)
            .is_some_and(|z| tick.saturating_sub(z) as f32 * DT < 4.0);
        // the ground it walked over: heights every 0.25 m round its pelvis's way, 0.6 m about
        let mut step = 0.0f32;
        let mut grade = 0.0f32;
        let track: Vec<Vec3> = ring.iter().step_by(10).map(|s| s.pelvis).collect();
        for p in track.iter().chain(std::iter::once(&at)) {
            let top = p.y + 0.5;
            let h = |dx: f32, dz: f32| self.floor_at(p.x + dx, p.z + dz, top);
            let mut grid = [[0.0f32; 7]; 7];
            for (i, row) in grid.iter_mut().enumerate() {
                for (j, c) in row.iter_mut().enumerate() {
                    *c = h((i as f32 - 3.0) * 0.2, (j as f32 - 3.0) * 0.2);
                }
            }
            for i in 0..7 {
                for j in 0..7 {
                    if i + 1 < 7 {
                        step = step.max((grid[i + 1][j] - grid[i][j]).abs());
                    }
                    if j + 1 < 7 {
                        step = step.max((grid[i][j + 1] - grid[i][j]).abs());
                    }
                }
            }
            // (the grade over 1.2 m across, where no step is)
            let gx = (grid[6][3] - grid[0][3]) / 1.2;
            let gz = (grid[3][6] - grid[3][0]) / 1.2;
            grade = grade.max(gx.hypot(gz));
        }
        let mut flags: Vec<&'static str> = Vec::new();
        if upright_jolt > KNOCK_JOLT || vehicle < 2.5 {
            flags.push("knock");
        }
        if police && age < 4.0 {
            flags.push("off a vehicle");
        }
        if zapped || age < 4.0 {
            flags.push("just zapped");
        }
        if any(&|s| s.holding || s.task == "escort" || s.task == "load") {
            flags.push("carrying or escorting");
        }
        if robot < 0.35 {
            flags.push("another robot");
        }
        if zombie < 0.4 || any(&|s| s.striking) {
            flags.push("a zombie (fighting or bumping)");
        }
        if step > 0.05 {
            flags.push("kerb or step");
        }
        if grade > 0.012 && step <= 0.05 {
            flags.push("slope");
        }
        if turn > 0.5 || any(&|s| s.spot) {
            flags.push("turning");
        }
        if asked > 0.05 {
            flags.push("walking");
        }
        flags.push("standing");
        // ("just zapped" is a robot made new standing: off a vehicle is the police's own)
        // (a jolt while a zombie or a robot touches it is theirs, not a knock, unless a vehicle came)
        let touched = robot < 0.35 || zombie < 0.4;
        let cause = CAUSES
            .iter()
            .copied()
            .find(|c| {
                flags.contains(c)
                    && !(*c == "just zapped" && police && age < 4.0)
                    && !(*c == "knock" && touched && vehicle >= 2.5)
            })
            .unwrap_or("standing");
        let (duty, walk) = match tr.brain.as_deref() {
            Some(b) => (format!("{:?}", b.duty), b.walk),
            None => ("none".to_string(), tr.walker.style.name),
        };
        let duty = duty.split([' ', '{']).next().unwrap_or("").to_string();
        let (robot, zombie, vehicle) = (robot.min(99.0), zombie.min(99.0), vehicle.min(999.0));
        let detail = format!(
            "trunk jolt {jolt:.2} ({upright_jolt:.2} upright), limb jolt {limb:.2}, robot {robot:.2} m, zombie {zombie:.2} m, moving vehicle {vehicle:.1} m, turn {turn:.2} rad, speed {speed:.2} m/s (asked {asked:.2}), step {step:.3} m, grade {:.1}%, age {age:.1} s, tasks {:?}",
            grade * 100.0,
            {
                let mut ts: Vec<&str> = ring.iter().map(|s| s.task).collect();
                ts.dedup();
                ts
            }
        );
        Fall {
            tick,
            robot: t,
            duty,
            walk,
            at,
            cause,
            flags,
            detail,
        }
    }
}
