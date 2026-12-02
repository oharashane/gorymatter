//! The black robots (D-183, the owner's design of 2026-11-14): "All-black Terminator-style metal
//! skeletons; slow, diligent, tough and stable, 'opposite of the zombies'". This part is the robot
//! itself: its body, how it stands and walks, and how it takes damage. The base, the jail, being
//! provoked, termination and the police come later.
//!
//! - **The body** is a humanoid of the lab's fourteen parts (`bodies/trooper-cyborg.gmbd`, the
//!   owner's pick of the looks `train/trooper.py` makes, all on one skeleton; `PLAY_ROBOT_BODY`
//!   another), 200 kg, on flesh's layer as every ragdoll in
//!   the game is (no car's wheel stands on it: a tyre presses it softly, D-93), drawn in its own
//!   colours, its parts sounding of metal. A vehicle meets it at its full weight (it is not in the
//!   flesh the contact listener softens).
//! - **Two types** (`Kind`): the trooper (look A) and the enforcer (look D,
//!   `bodies/trooper-enforcer.gmbd`), one skeleton, so one walk and one damage for both.
//! - **The walk** is `lab::march`: a hand-written controller on its joint motors, no learning; each
//!   robot has one of its styles and walks a route of points, turning on the spot where the next
//!   point is far round, and steering round what stands in its way (`steer`: rays every 0.1 m across
//!   its width at knee and chest height, the gentlest way round first).
//! - **Damage** (the owner, 2026-11-15: "only big sword hits to the head, or big physics to the
//!   head should kill it. and only big hits to a limb should remove the limb, not typical sword
//!   hits"): rounds spark off it and push it, as off any metal (`round_hits`). A part's speed
//!   changing by more than `HEAD_KILL` (its head) or `LIMB_OFF` (an arm's or a leg's part) in a
//!   tick, whatever did it (a car, a fall, a blast, a thrown thing), wrecks it or takes that limb
//!   off. The sword: a stroke whose blade goes through it faster than `SWORD_BIG` takes the limb or,
//!   at the head, wrecks it; slower, a spark and a knock. Wrecked, it comes apart into its metal
//!   parts, each a body of its own.
//! - **Down**: knocked over, it lies (its motors off after `DOWN_SECS`). With `PLAY_ROBOT_RISE=1` it
//!   tries `lab::march::Rise` (searched keys, then the walk's balance from a crouch), which stands it
//!   from some falls by popping up off the floor, not steadily (D-183); off otherwise.
//! - **Eyes** (`Mood`): black, lit red while berserk (the later parts set it).

use super::*;
use lab::march::{self, Command, Style, Walker};

/// A robot's part whose speed changes by more than this in one tick is torn off (an arm's or a
/// leg's part), m/s; its head, `HEAD_KILL`, and the robot is wrecked. The trunk takes any blow.
pub(crate) const LIMB_OFF: f32 = 16.0;
pub(crate) const HEAD_KILL: f32 = 14.0;
/// A blade through a robot faster than this (m/s, where it met it) is a big hit: the limb comes
/// off, or at the head the robot is wrecked. Slower, a spark and `SWORD_KNOCK` N·s along the swing.
pub(crate) const SWORD_BIG: f32 = 20.0;
pub(crate) const SWORD_KNOCK: f32 = 30.0;
/// Down (its chest tipped past `DOWN_UPRIGHT`) for `DOWN_SECS`, it starts getting up.
const DOWN_UPRIGHT: f32 = 0.45;
const DOWN_SECS: f32 = 1.5;
/// It looks this far ahead for what stands in its way (m), and keeps to a way round it this long (s).
/// (first 2.5 m, 1 s and rays 0.35 m either side: four walks of five clipped a lamp post's pole,
/// passing 0.13 to 0.24 m from its middle, and fell, D-183)
const STEER_REACH: f32 = 4.0;
const STEER_HOLD: f32 = 1.5;
/// Half the clear way it wants past something (m): its shoulders' half-width and a margin.
const STEER_HALF: f32 = 0.5;

/// How far off `want` (rad) a robot at `at` (flat), its feet at `floor`, should walk to pass what
/// stands in its way within `reach` m: 0 when the way is clear, else the nearest of the turns
/// either side whose way is clear for its body's width (rays at knee and chest height, its own
/// parts left out), the widest if none is.
pub(crate) fn steer(
    world: &PhysicsWorld,
    own: &[BodyId],
    at: Vec3,
    floor: f32,
    want: f32,
    reach: f32,
) -> f32 {
    let clear = |yaw: f32| -> bool {
        let f = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let side = Vec3::new(f.z, 0.0, -f.x);
        // (a ray every 0.1 m across: three, 0.35 m apart, let a lamp's pole 0.09 m across through
        // between them, D-183)
        [0.45f32, 1.1].iter().all(|&y| {
            (0..=10).all(|i| {
                let o = STEER_HALF * (i as f32 / 5.0 - 1.0);
                let from = at + side * o + Vec3::Y * (floor + y);
                let ray = oxijolt::RayCast::new(v3(from), (f * reach).into());
                world
                    .cast_ray(&ray, &QueryFilter::new().exclude_bodies(own))
                    .ok()
                    .flatten()
                    .is_none()
            })
        })
    };
    if clear(want) {
        return 0.0;
    }
    // (the gentlest way round first: a walk turning hard as it walks can fall, D-183)
    for dev in [0.15f32, 0.3, 0.45, 0.6, 0.9, 1.2] {
        for sgn in [1.0f32, -1.0] {
            if clear(want + sgn * dev) {
                return sgn * dev;
            }
        }
    }
    1.2
}

/// A route's next point more than this far round (rad) it turns to on the spot, else as it walks.
const TURN_ON_SPOT: f32 = 2.0;
/// Turning on the spot, it walks on once its feet face within this of the way (rad; D-189's
/// addition: it walked on once its pelvis was within `spot_turn`, its feet still as much as 1.9 rad
/// round, and fell).
const TURN_DONE: f32 = 0.3;

/// The old way, for a measure (`PLAY_TURN_AT_ONCE=1`): walking on once its pelvis is within
/// `spot_turn` of the way.
fn turn_at_once() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| std::env::var_os("PLAY_TURN_AT_ONCE").is_some())
}
/// For a measure (`PLAY_TUNE_TWICE=1`): a zapped robot or one that lost a limb with its walk's tune
/// put on twice, as before the robotrun fix.
pub(crate) fn tune_twice() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| std::env::var_os("PLAY_TUNE_TWICE").is_some())
}

/// Its wrecked parts lie this long before they go (s).
const WRECK_SECS: f32 = 600.0;

/// Where a robot is in its life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Life {
    /// Standing or walking.
    Up,
    /// Fallen, since this tick.
    Down(u64),
    /// Getting up since this tick.
    Rising(u64),
}

/// What a robot's eyes show (the owner, 2026-11-15: "robot eyes should reflect the mood, black by
/// default, red when berserk ... when targeting player for termination"). The later parts set it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mood {
    /// About its work: the eyes black.
    Calm,
    /// Berserk, or after someone to terminate: the eyes lit red.
    Berserk,
}

/// The body file's colour of an unlit eye (`train/trooper.py`'s `EYE`): the game lays the glow over
/// the points of that colour on the head.
const EYE_UNLIT: [u8; 3] = [14, 6, 6];

/// The middles of a body's eyes on its head, in the head's own frame (left, right): its points of
/// the unlit eye's colour, each side's together.
pub(crate) fn eye_points(spec: &h::Spec) -> Vec<Vec3> {
    let Some(mesh) = spec.parts[h::HEAD].mesh.as_ref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for side in [1.0f32, -1.0] {
        let pts: Vec<Vec3> = mesh
            .vertices
            .iter()
            .filter(|(p, c)| *c == EYE_UNLIT && p.x * side > 0.0)
            .map(|(p, _)| *p)
            .collect();
        if !pts.is_empty() {
            out.push(pts.iter().copied().sum::<Vec3>() / pts.len() as f32);
        }
    }
    out
}

pub(crate) struct Trooper {
    /// Its number, never reused, kept through a zap (D-212: what a hack and an order name it by).
    pub(crate) serial: u32,
    pub(crate) body: h::Body,
    /// Its eyes' mood.
    pub(crate) mood: Mood,
    pub(crate) walker: Walker,
    pub(crate) cmd: Command,
    /// The points it walks to in turn (flat), the next one, and whether it goes round again.
    pub(crate) route: Vec<Vec3>,
    pub(crate) next: usize,
    pub(crate) lap: bool,
    /// A point of the route further round than this (rad) it turns to on the spot, else as it walks.
    pub(crate) spot_turn: f32,
    /// Turning on the spot to a point far round (`spot_turn`), not yet facing it.
    pub(crate) spot_turning: bool,
    /// How far off its way it is steering round something (rad), and until when it keeps to it.
    pub(crate) steer: f32,
    steer_until: u64,
    /// Its drawn parts, by part.
    pub(crate) objs: Vec<usize>,
    /// Its parts' speeds last tick, for the jolt.
    last: Vec<Vec3>,
    pub(crate) life: Life,
    /// The largest jolt each part has taken (m/s, for the tests' measures).
    pub(crate) peak: Vec<f32>,
    /// The tick it last moved on its route (for pictures: a wait before setting off).
    pub(crate) start_at: u64,
    /// Its get-up's state.
    rise: lab::march::Rise,
    /// For pictures (`PLAY_ROBOT_KNOCK`): the tick it is shoved over forward at.
    pub(crate) knock_at: Option<u64>,
    /// Its type.
    pub(crate) kind: Kind,
    /// A robot of the base: its mind (D-189).
    pub(crate) brain: Option<Box<crate::base::Brain>>,
    /// The pace it walks its route at, if not its walk's own (m/s).
    pub(crate) pace: Option<f32>,
    /// The walk it was made with and its tune: its gait whenever it is not running.
    pub(crate) walk: (Style, march::Tune),
    /// Running (after someone to terminate, D-197's addition, robotrun): its walker changes to the run as
    /// its next step starts, and back to `walk` when this is let go.
    pub(crate) running: bool,
    /// Its last ticks for the census, its jolts, when it was made, its balance's state (D-197).
    pub(crate) watch: crate::balance::Watch,
}

/// The robots, their body and what is left of the wrecked.
#[derive(Default)]
pub(crate) struct Troopers {
    pub(crate) list: Vec<Trooper>,
    /// How many robots were ever made: the next one's serial (D-212).
    pub(crate) made: u32,
    /// Each type's body, as loaded.
    specs: Vec<(Kind, Arc<h::Spec>)>,
    /// Its parts' meshes in the table every welcome carries.
    pub(crate) meshes: Vec<u32>,
    /// The parts of wrecked robots: their objects and when they came apart.
    pub(crate) wrecks: Vec<(usize, u64)>,
    /// Wrecked robots, for the tests and the log.
    pub(crate) wrecked: u32,
    /// Limbs torn off, for the tests and the log.
    pub(crate) limbs_lost: u32,
    demo_done: bool,
    /// The falls census (D-197, for the measures): each robot's last ticks watched, and its falls.
    pub(crate) census: bool,
    pub(crate) falls: Vec<crate::balance::Fall>,
}

/// The robots' body file: `PLAY_ROBOT_BODY`, else the trooper.
fn body_file(kind: Kind) -> String {
    match kind {
        Kind::Trooper => {
            std::env::var("PLAY_ROBOT_BODY").unwrap_or_else(|_| "bodies/trooper-cyborg.gmbd".into())
        }
        Kind::Enforcer => "bodies/trooper-enforcer.gmbd".into(),
    }
}

/// The two types of one style (the owner on look D, 2026-11-15: "close enough to robot a that they
/// could be two types of the same style"): the same skeleton, joints, mass and walks, each its own
/// mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Look A, the evil cyborg's mesh refitted (`trooper-cyborg`): the default.
    Trooper,
    /// Look D, Irondust's sci-fi soldier refitted (`trooper-enforcer`).
    Enforcer,
}

impl Kind {
    pub(crate) fn named(name: &str) -> Option<Kind> {
        match name {
            "trooper" => Some(Kind::Trooper),
            "enforcer" => Some(Kind::Enforcer),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Trooper => "trooper",
            Kind::Enforcer => "enforcer",
        }
    }
}

/// Whether part `i` is an arm's or a leg's (a limb that can come off).
fn limb_part(i: usize) -> bool {
    !matches!(i, h::PELVIS | h::ABDOMEN | h::CHEST | h::HEAD)
}

impl Game {
    /// A type's body, loaded once, its meshes in the table.
    pub(crate) fn trooper_spec(
        &mut self,
        kind: Kind,
    ) -> Result<Arc<h::Spec>, Box<dyn std::error::Error>> {
        if let Some((_, s)) = self.troopers.specs.iter().find(|(k, _)| *k == kind) {
            return Ok(s.clone());
        }
        let spec = h::Spec::from_name(&body_file(kind))?;
        let meshes: Vec<u32> = (0..h::PART_COUNT)
            .filter_map(|i| self.zrec.mesh_index(&spec, i))
            .collect();
        self.troopers.meshes.extend(meshes);
        self.troopers.specs.push((kind, spec.clone()));
        Ok(spec)
    }

    /// A robot (a trooper) standing with its soles at `feet`, facing `yaw`, walking `style`. Its
    /// index.
    pub(crate) fn spawn_trooper(
        &mut self,
        feet: Vec3,
        yaw: f32,
        style: Style,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        self.spawn_trooper_as(feet, yaw, style, Kind::Trooper)
    }

    /// A robot of type `kind`, as `spawn_trooper`.
    pub(crate) fn spawn_trooper_as(
        &mut self,
        feet: Vec3,
        yaw: f32,
        style: Style,
        kind: Kind,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        self.spawn_trooper_with(feet, yaw, style, kind, 1.0)
    }

    /// A robot of type `kind` whose arms' motors may use `arms` times the torque its body file
    /// gives them (the base's robots strike with theirs, D-189), as `spawn_trooper`.
    pub(crate) fn spawn_trooper_with(
        &mut self,
        feet: Vec3,
        yaw: f32,
        style: Style,
        kind: Kind,
        arms: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let spec = self.trooper_spec(kind)?;
        let spec = if arms != 1.0 {
            let mut s = (*spec).clone();
            for i in [h::UPPER_ARM_L, h::UPPER_ARM_R, h::FOREARM_L, h::FOREARM_R] {
                s.parts[i].strength *= arms;
            }
            Arc::new(s)
        } else {
            spec
        };
        let settings = flesh_settings(&spec);
        let body = h::spawn_with(&mut self.world, spec.clone(), &settings, feet, yaw)?;
        let mut objs = Vec::with_capacity(h::PART_COUNT);
        let n = self.troopers.list.len();
        // (`PLAY_ROBOT_EYES=1`, for pictures: every robot's eyes lit)
        let mood = if std::env::var_os("PLAY_ROBOT_EYES").is_some() {
            Mood::Berserk
        } else {
            Mood::Calm
        };
        let eyes: Vec<[f32; 3]> = eye_points(&spec).iter().map(|e| e.to_array()).collect();
        for (i, &b) in body.parts.iter().enumerate() {
            let mesh = self.zrec.mesh_index(&spec, i);
            let mut colour = json!({"p": spec.parts[i].colour, "part": h::PARTS[i].name, "robot": n, "walk": style.name, "kind": kind.name()});
            if i == h::HEAD && !eyes.is_empty() {
                colour["eyes"] = json!(eyes);
                colour["lit"] = json!(mood == Mood::Berserk);
            }
            let vis = match mesh {
                Some(m) => Vis {
                    kind: "mesh",
                    dims: [m as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                // (a part with no mesh of its own, the cyborg's pelvis: a small dark box, still
                // named as the robot's)
                None => Vis {
                    kind: "box",
                    dims: [0.05, 0.05, 0.05],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: {
                        let mut c = colour;
                        c["p"] = json!(6);
                        c
                    },
                },
            };
            let id = self.add_obj(Some(b), None, vec![vis]);
            self.objs[id].mat = "metal";
            objs.push(id);
        }
        let walker = Walker::new(&self.world, &body, style);
        let walker = {
            let mut w = walker;
            w.set_tune(march::Tune::for_style(style.name));
            w
        };
        let serial = self.troopers.made;
        self.troopers.made += 1;
        self.troopers.list.push(Trooper {
            serial,
            body,
            mood,
            walker,
            cmd: Command {
                speed: 0.0,
                heading: yaw,
            },
            route: Vec::new(),
            next: 0,
            lap: false,
            spot_turn: TURN_ON_SPOT,
            spot_turning: false,
            steer: 0.0,
            steer_until: 0,
            objs,
            last: Vec::new(),
            life: Life::Up,
            peak: vec![0.0; h::PART_COUNT],
            start_at: 0,
            rise: lab::march::Rise::default(),
            knock_at: None,
            kind,
            brain: None,
            pace: None,
            walk: (style, march::Tune::for_style(style.name)),
            running: false,
            watch: crate::balance::Watch {
                born: self.tick,
                ..Default::default()
            },
        });
        Ok(n)
    }

    /// Robot `t`'s eyes to `mood`: its head's object told, and every page now (`robot_eyes`).
    pub(crate) fn set_trooper_mood(&mut self, t: usize, mood: Mood) {
        let Some(tr) = self.troopers.list.get_mut(t) else {
            return;
        };
        if tr.mood == mood {
            return;
        }
        tr.mood = mood;
        let o = tr.objs[h::HEAD];
        let lit = mood == Mood::Berserk;
        if let Some(v) = self.objs[o].parts.first_mut() {
            v.colour["lit"] = json!(lit);
        }
        let at = self.body_at(self.troopers.list[t].body.parts[h::HEAD]);
        self.event("robot_eyes", at, json!({"o": o, "lit": lit}));
    }

    /// Which robot and which of its parts body `b` is.
    /// The robot whose serial is `serial` (D-212), if it is still in the list.
    pub(crate) fn trooper_by_serial(&self, serial: u32) -> Option<usize> {
        self.troopers.list.iter().position(|t| t.serial == serial)
    }

    pub(crate) fn trooper_of(&self, b: BodyId) -> Option<(usize, usize)> {
        self.troopers.list.iter().enumerate().find_map(|(t, tr)| {
            tr.body
                .parts
                .iter()
                .position(|&p| p == b)
                .filter(|&i| !tr.body.spec.parts[i].cut)
                .map(|i| (t, i))
        })
    }

    /// Before the step: each robot's command from its route, and its walk (or its get-up) driving
    /// its motors.
    pub(crate) fn troopers_tick(&mut self) {
        let tick = self.tick;
        self.balance_watch();
        self.balance_car_demo();
        let mut fell = Vec::new();
        for t in 0..self.troopers.list.len() {
            // (a base robot resting: its body asleep, no walk, D-189)
            if self.troopers.list[t]
                .brain
                .as_deref()
                .is_some_and(|b| b.resting)
            {
                continue;
            }
            let s = h::State::read(&self.world, &self.troopers.list[t].body);
            let tr = &mut self.troopers.list[t];
            match tr.life {
                Life::Up => {
                    // (for pictures: shoved over forward at the chest, as the lab's front shove)
                    if tr.knock_at == Some(tick) {
                        let ahead = march::yaw_of(s.rot[h::PELVIS]);
                        let push = Vec3::new(ahead.sin(), 0.0, ahead.cos()) * 250.0;
                        let chest = tr.body.parts[h::CHEST];
                        if let Ok(mut b) = self.world.body_mut(chest) {
                            let _ = b.add_impulse(push.into());
                        }
                    }
                    // the route: toward the next point at the walk's pace; on the spot first
                    // when it is far round; stopped at the last
                    let pelvis = s.pos[h::PELVIS];
                    let here = Vec3::new(pelvis.x, 0.0, pelvis.z);
                    let mut speed = 0.0;
                    if tick >= tr.start_at && tr.next < tr.route.len() {
                        let to = tr.route[tr.next];
                        let d = Vec3::new(to.x, 0.0, to.z) - here;
                        if d.length() < 0.5 {
                            tr.next += 1;
                            if tr.next == tr.route.len() && tr.lap {
                                tr.next = 0;
                            }
                        } else {
                            let want = d.x.atan2(d.z);
                            // (round what stands in its way: a post, a parked bike, a barrel)
                            let floor = s.pos[h::FOOT_L].y.min(s.pos[h::FOOT_R].y) - 0.06;
                            if tick >= tr.steer_until {
                                let reach = (d.length() - 0.3).clamp(0.5, STEER_REACH);
                                let dev =
                                    steer(&self.world, &tr.body.parts, here, floor, want, reach);
                                // (a way round kept `STEER_HOLD`; the clear way looked along again
                                // a quarter second on)
                                tr.steer_until = tick
                                    + if dev != tr.steer {
                                        (STEER_HOLD / DT) as u64
                                    } else {
                                        (0.25 / DT) as u64
                                    };
                                tr.steer = dev;
                            }
                            let want = want + tr.steer;
                            tr.cmd.heading = want;
                            // (it turns as it walks; a point far round it turns to on the spot)
                            let facing = march::yaw_of(s.rot[h::PELVIS]);
                            let off = march::angle_diff(want, facing).abs();
                            if turn_at_once() {
                                if off < tr.spot_turn {
                                    speed = tr.pace.unwrap_or(tr.walker.style.speed);
                                }
                            } else {
                                // (far round: it stands and turns on the spot until its feet face
                                // within `TURN_DONE` of the way, then walks; walking on with its
                                // feet still far round, its legs crossed and it fell)
                                let feet_off =
                                    march::angle_diff(want, tr.walker.feet_facing()).abs();
                                if off >= tr.spot_turn {
                                    tr.spot_turning = true;
                                } else if feet_off < TURN_DONE {
                                    tr.spot_turning = false;
                                }
                                if !tr.spot_turning {
                                    speed = tr.pace.unwrap_or(tr.walker.style.speed);
                                }
                            }
                        }
                    }
                    tr.cmd.speed = speed;
                    if s.upright() < DOWN_UPRIGHT {
                        tr.life = Life::Down(tick);
                        fell.push(t);
                        println!("play: robot {t} is down");
                        let _ = self
                            .world
                            .ragdoll_mut(tr.body.id)
                            .map(|mut r| r.stop_motors());
                        continue;
                    }
                    // (the run while running, its own walk else: changed as its next step starts)
                    let want = if tr.running { "run" } else { tr.walk.0.name };
                    let now = tr.walker.switching_to().unwrap_or(tr.walker.style.name);
                    if now != want {
                        let (st, tune) = if tr.running {
                            (Style::RUN, march::Tune::for_style("run"))
                        } else {
                            tr.walk
                        };
                        tr.walker.switch_to(st, tune);
                    }
                    let cmd = tr.cmd;
                    let mut desired = tr.walker.decide(&self.world, &s, &cmd, DT);
                    // (a base robot's blow: its arm's targets over the walk's, D-189)
                    if let Some(b) = tr.brain.as_deref() {
                        b.pose_arms(tick, &s, &mut desired);
                    }
                    let _ = lab::control::drive(&mut self.world, &tr.body, &s, &desired);
                    // (the self-balancing assist, D-197)
                    self.balance_assist(t, &s, &desired);
                }
                Life::Down(since) => {
                    // (the get-up does not stand it yet, D-183: it lies, still, unless
                    // `PLAY_ROBOT_RISE=1` tries it)
                    if std::env::var_os("PLAY_ROBOT_RISE").is_some()
                        && (tick - since) as f32 * DT >= DOWN_SECS
                        && s.com_velocity().length() < 0.5
                    {
                        tr.life = Life::Rising(tick);
                        tr.rise = lab::march::Rise::default();
                        println!("play: robot {t} gets up");
                    }
                }
                Life::Rising(_) => {
                    let (desired, up) = tr.rise.tick(&s, &tr.body.spec, DT);
                    let _ = lab::control::drive(&mut self.world, &tr.body, &s, &desired);
                    if up {
                        tr.life = Life::Up;
                        let yaw = march::yaw_of(s.rot[h::PELVIS]);
                        // (the style as named: the walker's own has its tune's scales in it)
                        let style = Style::named(tr.walker.style.name).unwrap_or(tr.walker.style);
                        let tune = tr.walker.tune;
                        let mut w = Walker::new(&self.world, &tr.body, style);
                        w.set_tune(tune);
                        // (crouched: the walk's balance rises it from there)
                        w.rise_from_here(&s);
                        tr.walker = w;
                        tr.cmd.heading = yaw;
                        println!("play: robot {t} is up again");
                    } else if tr.rise.failed() {
                        tr.life = Life::Down(tick);
                        let _ = self
                            .world
                            .ragdoll_mut(tr.body.id)
                            .map(|mut r| r.stop_motors());
                    }
                }
            }
        }
        // (the census: why each one fell, D-197)
        if self.troopers.census {
            for t in fell {
                let f = self.fall_of(t);
                println!(
                    "play: robot {t} fell at {:.1} s ({}): {} [{}]",
                    tick as f32 * DT,
                    f.duty,
                    f.cause,
                    f.detail
                );
                self.troopers.falls.push(f);
            }
        }
    }

    /// After the step: each robot's parts' jolts this tick; a limb jolted past `LIMB_OFF` comes
    /// off, a head past `HEAD_KILL` wrecks it.
    pub(crate) fn troopers_after(&mut self) {
        let mut offs: Vec<(usize, usize)> = Vec::new();
        let mut wreck: Vec<(usize, f32)> = Vec::new();
        for t in 0..self.troopers.list.len() {
            let tr = &mut self.troopers.list[t];
            let now: Vec<Vec3> = tr
                .body
                .parts
                .iter()
                .map(|&p| {
                    self.world
                        .body(p)
                        .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
                })
                .collect();
            tr.watch.jolt = 0.0;
            tr.watch.limb = 0.0;
            if tr.last.len() == now.len() {
                for i in 0..now.len() {
                    if tr.body.spec.parts[i].cut {
                        continue;
                    }
                    // (what the step did to it, less what gravity did)
                    let jolt = (now[i] - tr.last[i] - Vec3::new(0.0, -9.81 * DT, 0.0)).length();
                    tr.peak[i] = tr.peak[i].max(jolt);
                    if limb_part(i) {
                        tr.watch.limb = tr.watch.limb.max(jolt);
                    } else {
                        tr.watch.jolt = tr.watch.jolt.max(jolt);
                    }
                    if i == h::HEAD && jolt > HEAD_KILL {
                        wreck.push((t, jolt));
                    } else if limb_part(i) && jolt > LIMB_OFF {
                        offs.push((t, i));
                    }
                }
            }
            tr.last = now;
        }
        for (t, jolt) in wreck.iter().rev() {
            println!("play: robot {t} wrecked by a blow to its head ({jolt:.1} m/s in a tick)");
            self.trooper_wreck(*t);
        }
        let wrecked: Vec<usize> = wreck.iter().map(|w| w.0).collect();
        for (t, i) in offs.into_iter().rev() {
            if wrecked.contains(&t) || t >= self.troopers.list.len() {
                continue;
            }
            self.trooper_loses(t, i);
        }
        // (the wrecks' parts go after a long while)
        let tick = self.tick;
        let old: Vec<usize> = self
            .troopers
            .wrecks
            .iter()
            .filter(|w| (tick - w.1) as f32 * DT > WRECK_SECS)
            .map(|w| w.0)
            .collect();
        for o in old {
            self.remove_obj(o);
        }
        self.troopers
            .wrecks
            .retain(|w| (tick - w.1) as f32 * DT <= WRECK_SECS);
    }

    /// Part `part` of robot `t` (and what hangs from it) torn off: a piece of its own.
    pub(crate) fn trooper_loses(&mut self, t: usize, part: usize) {
        let old_spec = self.troopers.list[t].body.spec.clone();
        if old_spec.parts[part].cut || !limb_part(part) {
            return;
        }
        let below = |mut i: usize, top: usize| loop {
            if i == top {
                return true;
            }
            match h::PARTS[i].parent {
                Some(p) => i = p as usize,
                None => return false,
            }
        };
        let lost: Vec<usize> = (0..h::PART_COUNT)
            .filter(|&i| below(i, part) && !old_spec.parts[i].cut)
            .collect();
        let mut spec = (*old_spec).clone();
        let names: Vec<&str> = lost.iter().map(|&i| h::PARTS[i].name).collect();
        if spec.cut(&names).is_err() {
            return;
        }
        let old_parts = self.troopers.list[t].body.parts.clone();
        let Ok((body, fallen)) = cut_body(
            &mut self.world,
            &self.troopers.list[t].body,
            Arc::new(spec),
            &lost,
        ) else {
            return;
        };
        for i in 0..old_parts.len() {
            let to = if lost.contains(&i) {
                fallen
                    .iter()
                    .find(|f| !f.spec.parts[i].cut)
                    .map(|f| f.parts[i])
            } else {
                Some(body.parts[i])
            };
            let o = self.troopers.list[t].objs[i];
            if let Some(to) = to {
                self.objs[o].body = Some(to);
            }
        }
        let at = self.body_at(body.parts[h::PELVIS]);
        self.event(
            "tear",
            at,
            json!({"panel": h::PARTS[part].name, "robot": true}),
        );
        println!("play: robot {t} lost its {}", h::PARTS[part].name);
        self.troopers.limbs_lost += 1;
        let tick = self.tick;
        for f in fallen {
            for (i, &p) in f.parts.iter().enumerate() {
                if !f.spec.parts[i].cut {
                    self.troopers
                        .wrecks
                        .push((self.troopers.list[t].objs[i], tick));
                }
                let _ = p;
            }
            // (the piece keeps its ragdoll; its parts are drawn by the robot's objects)
            std::mem::forget(f);
        }
        let tr = &mut self.troopers.list[t];
        tr.body = body;
        tr.last.clear();
        // (a leg gone, it cannot stand: it lies)
        let legless = [
            h::THIGH_L,
            h::SHIN_L,
            h::FOOT_L,
            h::THIGH_R,
            h::SHIN_R,
            h::FOOT_R,
        ]
        .iter()
        .any(|&i| tr.body.spec.parts[i].cut);
        if legless {
            tr.life = Life::Down(u64::MAX / 2);
            let _ = self
                .world
                .ragdoll_mut(tr.body.id)
                .map(|mut r| r.stop_motors());
        } else {
            // (its walk as made with its tune put on once: the walker's own style has the scales
            // on it already, and put on again they stood it on near straight legs; `PLAY_TUNE_TWICE`
            // the old way, for a measure)
            let (style, tune) = if tune_twice() {
                (tr.walker.style, tr.walker.tune)
            } else if tr.running {
                (Style::RUN, march::Tune::for_style("run"))
            } else {
                tr.walk
            };
            let mut w = Walker::new(&self.world, &tr.body, style);
            w.set_tune(tune);
            tr.walker = w;
        }
    }

    /// Robot `t` wrecked: it comes apart into its metal parts, each a body of its own moving as it
    /// moved, and leaves the list.
    pub(crate) fn trooper_wreck(&mut self, t: usize) {
        if t >= self.troopers.list.len() {
            return;
        }
        // (whoever killed a robot of the base is targeted for termination, D-189)
        self.base_robot_wrecked(t);
        let tr = self.troopers.list.remove(t);
        let mut moving = Vec::new();
        for (i, &p) in tr.body.parts.iter().enumerate() {
            if let Ok(b) = self.world.body(p) {
                moving.push((
                    i,
                    Vec3::from(b.position()),
                    Quat::from(b.rotation()),
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                ));
            }
        }
        let at = moving.first().map_or(Vec3::ZERO, |m| m.1);
        let _ = self.world.remove_ragdoll(tr.body.id);
        let shapes = h::shapes(&tr.body.spec);
        let tick = self.tick;
        for (i, pos, rot, v, w) in moving {
            if tr.body.spec.parts[i].cut {
                continue;
            }
            let mass = (tr.body.spec.mass * tr.body.spec.parts[i].mass_fraction).max(1.0);
            let settings = BodySettings::new_dynamic()
                .position(v3(pos))
                .rotation(rot.into())
                .mass(mass)
                .friction(0.7)
                .restitution(0.2)
                .linear_damping(0.05)
                .angular_damping(0.1)
                .object_layer(vehicle::FLESH);
            if let Ok(b) = self.world.create_body(&shapes[i], &settings) {
                if let Ok(mut body) = self.world.body_mut(b) {
                    let _ = body.set_linear_velocity(v.into());
                    let _ = body.set_angular_velocity(w.into());
                }
                let o = tr.objs[i];
                self.objs[o].body = Some(b);
                self.troopers.wrecks.push((o, tick));
            }
        }
        self.event("blast", at, json!({"robot": true, "small": true}));
        self.troopers.wrecked += 1;
    }

    /// A blade through robot `t`'s part `part` at `at` along `along` at `speed` m/s, by player `by`:
    /// faster than `SWORD_BIG`, the limb comes off or, at the head, it is wrecked; slower, a spark
    /// and a knock.
    pub(crate) fn trooper_struck(
        &mut self,
        t: usize,
        part: usize,
        at: Vec3,
        along: Vec3,
        speed: f32,
        by: u32,
    ) {
        println!(
            "play: player {by}'s blade through robot {t}'s {} at {speed:.1} m/s",
            h::PARTS[part].name
        );
        // (it lets go of whoever it holds, and is provoked, D-189)
        self.robot_struck_by(t, by, "struck a robot with the sword");
        if speed > SWORD_BIG && part == h::HEAD {
            self.event("strike", at, json!({"by": by, "robot": true}));
            self.trooper_wreck(t);
            return;
        }
        if speed > SWORD_BIG && limb_part(part) {
            self.event("strike", at, json!({"by": by, "robot": true}));
            self.trooper_loses(t, part);
            return;
        }
        self.event("ricochet", at, json!({"by": by}));
        let b = self.troopers.list[t].body.parts[part];
        self.knock(b, at, along * SWORD_KNOCK);
    }

    /// The town's nearest kerb edge from `from` along one of the four axes within `most` m: where
    /// the ground rises or falls 0.1 to 0.2 m within 0.6 m, with nothing standing on the way from 5 m
    /// before it on the lower side to 4 m past it (no parked car, no post: rays at knee and chest
    /// height, a robot's width apart). The edge's foot on the lower side, the way from the lower
    /// side up, and the lower ground's height.
    pub(crate) fn kerb_near(&self, from: Vec3, most: f32) -> Option<(Vec3, Vec3, f32)> {
        let clear = |foot: Vec3, up: Vec3, low: f32| -> bool {
            let side = Vec3::new(up.z, 0.0, -up.x);
            let start = foot - up * 5.0;
            [0.5f32, 1.2].iter().all(|&y| {
                [-0.5f32, 0.0, 0.5].iter().all(|&o| {
                    let a = start + side * o + Vec3::Y * (low + y);
                    let ray = oxijolt::RayCast::new(v3(a), (up * 9.0).into());
                    self.world
                        .cast_ray(&ray, &QueryFilter::new())
                        .ok()
                        .flatten()
                        .is_none()
                })
            })
        };
        let mut best: Option<(f32, Vec3, Vec3, f32)> = None;
        for dir in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
            let n = (most / 0.05) as usize;
            let hs: Vec<f32> = (0..n)
                .map(|i| {
                    let p = from + dir * (i as f32 * 0.05);
                    self.floor_at(p.x, p.z, 3.0)
                })
                .collect();
            let mut i = 0;
            while i + 12 < n {
                let d = hs[i + 12] - hs[i];
                // (a steady rise or fall, nothing taller between: a kerb, not a post or a car)
                let smooth = hs[i..=i + 12].iter().all(|&h| {
                    h >= hs[i].min(hs[i + 12]) - 0.02 && h <= hs[i].max(hs[i + 12]) + 0.02
                });
                if (0.1..=0.2).contains(&d.abs()) && smooth {
                    let dist = i as f32 * 0.05;
                    let (foot, up, low) = if d > 0.0 {
                        (from + dir * dist, dir, hs[i])
                    } else {
                        (from + dir * (dist + 0.6), -dir, hs[i + 12])
                    };
                    if best.is_some_and(|b| dist >= b.0) {
                        break;
                    }
                    if clear(foot, up, low) {
                        best = Some((dist, foot, up, low));
                        break;
                    }
                    // (something in the way: on to the next edge along)
                    i += 20;
                    continue;
                }
                i += 1;
            }
        }
        best.map(|b| (b.1, b.2, b.3))
    }

    /// `PLAY_ROBOT_DEMO` (D-183's pictures): at the server's first seconds, the five walks on the
    /// open paving by the start, each walking north, up a square kerb step laid across its way and
    /// down off it, then a quarter turn on the spot to the east; `PLAY_ROBOT_STYLES` some of them by name, comma-separated;
    /// `PLAY_ROBOT_AT=x,z` where the first starts.
    pub(crate) fn trooper_demo(&mut self) {
        if self.troopers.demo_done || std::env::var_os("PLAY_ROBOT_DEMO").is_none() {
            return;
        }
        if self.tick < 30 {
            return;
        }
        self.troopers.demo_done = true;
        let styles: Vec<Style> = match std::env::var("PLAY_ROBOT_STYLES") {
            Ok(v) => v
                .split(',')
                .filter_map(|n| Style::named(n.trim()))
                .collect(),
            Err(_) => Style::ALL.to_vec(),
        };
        // (on the open paving by the start by default, walking north; the turn at the end east)
        let s0 = self.city.start;
        let base = std::env::var("PLAY_ROBOT_AT")
            .ok()
            .and_then(|v| {
                let mut it = v.split(',').map(|x| x.trim().parse::<f32>().ok());
                Some(Vec3::new(it.next()??, 0.0, it.next()??))
            })
            .unwrap_or(Vec3::new(s0[0] + 3.0, 0.0, s0[2] + 4.0));
        let (along, kerb_dir) = (Vec3::Z, Vec3::X);
        println!(
            "play: the robots' demo at {:.1}, {:.1}, walking along {:?}",
            base.x, base.z, along
        );
        let gap: f32 = std::env::var("PLAY_ROBOT_GAP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(16.0);
        let wait = (std::env::var("PLAY_ROBOT_WAIT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(4.0)
            / DT) as u64;
        // (`PLAY_ROBOT_KIND=enforcer`: look D's type)
        let kind = std::env::var("PLAY_ROBOT_KIND")
            .ok()
            .and_then(|k| Kind::named(&k))
            .unwrap_or(Kind::Trooper);
        // (`PLAY_ROBOT_KERB=1`: on the town's own kerb nearest the start instead: 5 m out on the
        // lower side, up the kerb's slope 4 m onto the higher, round on the spot, and back down
        // 4 m past it; one robot)
        if std::env::var_os("PLAY_ROBOT_KERB").is_some() {
            let Some((foot, up, low)) = self.kerb_near(base, 40.0) else {
                eprintln!("play: no kerb near the robots' demo");
                return;
            };
            let Some(&st) = styles.first() else {
                return;
            };
            let start = foot - up * 5.0;
            let feet = Vec3::new(start.x, low, start.z);
            println!(
                "play: the robots' demo on the town's kerb at {:.1}, {:.1}, up toward {:?}",
                foot.x, foot.z, up
            );
            match self.spawn_trooper_as(feet, up.x.atan2(up.z), st, kind) {
                Ok(t) => {
                    let tr = &mut self.troopers.list[t];
                    tr.route = vec![foot + up * 4.0, foot - up * 4.0];
                    tr.start_at = self.tick + wait;
                    // (`PLAY_ROBOT_LAP=1`: up and down again and again, D-197's films)
                    tr.lap = std::env::var_os("PLAY_ROBOT_LAP").is_some();
                    println!(
                        "play: robot {t} ({}) at {:.1}, {:.1}, its pelvis object {}",
                        st.name,
                        feet.x,
                        feet.z,
                        tr.objs[h::PELVIS]
                    );
                }
                Err(e) => eprintln!("play: a robot for the demo: {e}"),
            }
            return;
        }
        for (n, st) in styles.into_iter().enumerate() {
            let start = base + along * (n as f32 * gap);
            let feet = Vec3::new(start.x, self.floor_at(start.x, start.z, 2.0), start.z);
            let yaw = along.x.atan2(along.z);
            // (a kerb as the lab's, a square step 0.15 m high and 2 m deep across its way 5 m on,
            // drawn as concrete: the town's own kerbs are a slope, which the walk is not yet tuned
            // to, D-183)
            let mid = start + along * 6.0;
            let half = Vec3::new(
                (along.z.abs() * 1.6 + along.x.abs() * 1.0).max(0.1),
                0.075,
                (along.x.abs() * 1.6 + along.z.abs() * 1.0).max(0.1),
            );
            if let Ok(shape) = Shape::new_box(half.into())
                && let Ok(b) = self.world.create_body(
                    &shape,
                    &BodySettings::new_static()
                        .position(RVec3::new(mid.x, feet.y + half.y, mid.z))
                        .friction(0.9),
                )
            {
                let o = self.add_obj(
                    Some(b),
                    None,
                    vec![Vis {
                        kind: "box",
                        dims: half.to_array(),
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"p": 1}),
                    }],
                );
                self.objs[o].mat = "concrete";
            }
            match self.spawn_trooper_as(feet, yaw, st, kind) {
                Ok(t) => {
                    let tr = &mut self.troopers.list[t];
                    // along the street, up the step and down off it, on to 11 m, then a quarter
                    // turn on the spot toward the sidewalk and a step that way, and stop
                    let end = start + along * 11.0;
                    tr.route = vec![end, end + kerb_dir * 0.7];
                    tr.start_at = self.tick + wait;
                    tr.spot_turn = 0.35;
                    // (`PLAY_ROBOT_ZIGZAG=1`, D-197's films: round and round a zigzag of quarter
                    // turns 2.5 m apart short of the step, turning as it walks)
                    if std::env::var_os("PLAY_ROBOT_ZIGZAG").is_some() {
                        let side = kerb_dir;
                        tr.route = [
                            (0.0, 2.5),
                            (2.5, 2.5),
                            (2.5, 5.0),
                            (0.0, 5.0),
                            (0.0, 2.5),
                            (-2.5, 2.5),
                            (-2.5, 0.0),
                            (0.0, 0.0),
                        ]
                        .iter()
                        .map(|&(x, z)| start + side * x + along * (z - 2.0))
                        .collect();
                        tr.lap = true;
                        tr.spot_turn = 1.2;
                    }
                    // (`PLAY_ROBOT_KNOCK=S`: shoved over forward S s after it sets off, for the
                    // get-up's pictures with `PLAY_ROBOT_RISE=1`)
                    tr.knock_at = std::env::var("PLAY_ROBOT_KNOCK")
                        .ok()
                        .and_then(|v| v.parse::<f32>().ok())
                        .map(|secs| tr.start_at + (secs / DT) as u64);
                    println!(
                        "play: robot {t} ({}) at {:.1}, {:.1}, its pelvis object {}",
                        st.name,
                        feet.x,
                        feet.z,
                        tr.objs[h::PELVIS]
                    );
                }
                Err(e) => eprintln!("play: a robot for the demo: {e}"),
            }
        }
    }
}
