//! D-185's learned bite: the lab's `bite` task. The owner, 2026-11-15: "i just want to make sure
//! it isn't just proximity, i want contact. either on the ground at your feet, or lunging head
//! first at your body". The game's zombie walks in on its walk and bends at the bite on joint
//! targets written by hand (`gore::lean_by`); here a correction on the steerable walk is
//! trained toward one of five targets the game has, and paid for its head on their body.
//!
//! Each episode draws a target (`Kind::draw`) and sets it 0.6 to 2.5 m before the zombie, half the time any way round, the zombie
//! told toward it (the steer task's command: its way, and a speed falling to standing still as
//! it arrives, `Scene::command`):
//!
//! - **Standing**: a player on foot as the game has them: the character's capsule (1.8 m tall,
//!   0.3 m round, 75 kg, strength 400, Jolt's `CharacterVirtual`), which zombies' bodies shove
//!   and their heads go into (the game's query filter), and inside it their body as drawn
//!   (`bodies/lq-player.gmbd` posed standing, any way round). Held (the zombie's head, chest or
//!   arms on them) they are drawn toward its head to 0.55 m, as D-18's grab draws them.
//! - **Jeep**: the open jeep's driver (jeep2's tub and sides, the side's top 1.23 m up, its seat
//!   body as the game makes it, a box 0.4 by 0.7 by 0.3 m with its middle 1.245 m up).
//! - **Bike**: an e-bike's rider (no seat body in the game: their drawn points, each 0.12 m
//!   thick, as `wounds::body_points` has them on a bike) and the bike's frame.
//! - **Window**: a sedan's driver behind its broken front door window (the sedan's sill 0.70 m
//!   and roof 1.20 m up, the hole 0.63 m long as spiders3 measured it, the seat body 0.4 m in).
//! - **Lying**: a player lying on their back at its feet (their drawn body, and a box it cannot
//!   walk through).
//!
//! Contact is the game's (`bite::CONTACT`, 5 cm between the head's shape and the body), and so
//! is the hold: 1.2 s from the first touch, the head on them in the last 0.6 s, bites.

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, BodySettings, CharacterId, CharacterSettings, CollideShape, ExtendedUpdateSettings,
    PhysicsWorld, QueryFilter, RVec3, Shape,
};

use crate::humanoid::{self as h, Body, State};
use crate::world::DT;

/// The observation's numbers for the target (after the task's own): from the head to the
/// nearest point of the target's body (3, in the pelvis's heading frame), the gap between the
/// head's shape and the body (1, m), from the head to the window's hole (3, zeros but at a
/// window), and the kind (4: standing, seated in the open, behind a window, lying).
pub const TARGET_OBS: usize = 11;
/// The game's contact (m) and hold (s): `play::bite::CONTACT`, `bite_after`, `GRACE`.
pub const CONTACT: f32 = 0.05;
pub const HOLD: f32 = 1.2;
pub const GRACE: f32 = 0.6;
/// The reward's knobs (`env`'s bite terms), each `LAB_BITE_*` when set: how fast the head's
/// nearness pays off with its gap (1/m, `LAB_BITE_CLOSE_K`), its head on them a tick
/// (`LAB_BITE_TOUCH`), and nearness to the walk's pose's share of the tick (`LAB_BITE_POSE`).
pub fn close_k() -> f32 {
    knob("LAB_BITE_CLOSE_K", 6.0)
}
pub fn touch_pay() -> f32 {
    knob("LAB_BITE_TOUCH", 1.0)
}
pub fn pose_share() -> f32 {
    knob("LAB_BITE_POSE", 0.1)
}

/// Within this of the body of a player behind a window or lying down (m, the head's gap), the
/// chest bowed past the walk's fall is no fall (bite5's round three; the game's brain too).
pub const REACH_FALL: f32 = 0.35;
/// `REACH_FALL`, or `LAB_BITE_REACH_FALL` (0: round two's rule, a fall wherever it is).
pub fn reach_fall() -> f32 {
    static K: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *K.get_or_init(|| knob("LAB_BITE_REACH_FALL", REACH_FALL))
}
/// The chest's up under which the zombie has fallen, at least (`LAB_BITE_FALL_UP`; the lab's
/// 0.3 unset, the game's brain tips at 0.5).
pub fn fall_up() -> f32 {
    static K: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *K.get_or_init(|| knob("LAB_BITE_FALL_UP", 0.0))
}

fn knob(name: &str, or: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(or)
}

/// The player's capsule (`play`'s `HEIGHT`, `RADIUS`) and a drawn point's thickness on a bike.
const HEIGHT: f32 = 1.8;
const RADIUS: f32 = 0.3;
const DRAWN: f32 = 0.12;
/// D-18's grab: a held player is drawn toward the head at this pace (m/s) to this far off it.
const PULL: f32 = 1.2;
const STANDS_OFF: f32 = 0.55;
/// The seat body's half extents (`play`'s `DRIVER_HALF`).
const SEAT_HALF: Vec3 = Vec3::new(0.2, 0.35, 0.15);
/// The parts of the zombie whose touch on the capsule holds a player (`play::bite`).
const GRIP_PARTS: [usize; 5] = [
    h::CHEST,
    h::UPPER_ARM_L,
    h::UPPER_ARM_R,
    h::FOREARM_L,
    h::FOREARM_R,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Standing,
    Jeep,
    Bike,
    Window,
    Lying,
}

impl Kind {
    /// Its slot in the observation's one-hot.
    pub fn slot(self) -> usize {
        match self {
            Kind::Standing => 0,
            Kind::Jeep | Kind::Bike => 1,
            Kind::Window => 2,
            Kind::Lying => 3,
        }
    }

    /// `LAB_BITE_KIND` (standing, jeep, bike, window, lying) for a measure of one; else drawn:
    /// round two (bite4) standing and the window 0.25 each, the jeep and the bike 0.15, lying 0.2
    /// (round one: standing 0.45, the window, jeep and bike 0.15, lying 0.1).
    fn draw(r: f32) -> Self {
        if let Some(k) = std::env::var("LAB_BITE_KIND")
            .ok()
            .and_then(|s| Self::parse(&s))
        {
            return k;
        }
        // (`LAB_BITE_DRAW`: five shares, standing, the window, the jeep, the bike and lying, as
        // round three's night draws them, bite5)
        let shares: Vec<f32> = std::env::var("LAB_BITE_DRAW")
            .ok()
            .map(|s| s.split(',').filter_map(|v| v.trim().parse().ok()).collect())
            .filter(|v: &Vec<f32>| v.len() == 5 && v.iter().sum::<f32>() > 0.0)
            .unwrap_or_else(|| vec![0.25, 0.25, 0.15, 0.15, 0.2]);
        let total: f32 = shares.iter().sum();
        let order = [
            Kind::Standing,
            Kind::Window,
            Kind::Jeep,
            Kind::Bike,
            Kind::Lying,
        ];
        let mut upto = 0.0;
        for (k, share) in order.iter().zip(&shares) {
            upto += share / total;
            if r < upto {
                return *k;
            }
        }
        Kind::Lying
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "standing" => Some(Kind::Standing),
            "jeep" => Some(Kind::Jeep),
            "bike" => Some(Kind::Bike),
            "window" => Some(Kind::Window),
            "lying" => Some(Kind::Lying),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Standing => "standing",
            Kind::Jeep => "jeep",
            Kind::Bike => "bike",
            Kind::Window => "window",
            Kind::Lying => "lying",
        }
    }
}

/// What a target's body is made of, for the head's gap.
enum Flesh {
    /// The player's body as drawn, each part a capsule (ends, radius), world.
    Drawn(Vec<(Vec3, Vec3, f32)>),
    /// A seat body (the game's contact with a seated player).
    Seat(BodyId),
}

/// One episode's target.
pub struct Scene {
    pub kind: Kind,
    flesh: Flesh,
    /// A standing player's character and which way their body faces (its yaw).
    character: Option<CharacterId>,
    yaw: f32,
    /// Where the command steers to, and how near it the zombie is told to stand still (m).
    aim: Vec3,
    stop: f32,
    /// A window's hole: its middle and its outward normal.
    pub hole: Option<(Vec3, Vec3)>,
    /// The head's nearest point of the body and its gap, as of the last tick.
    pub nearest: Vec3,
    pub gap: f32,
    /// The hold: since the first touch (s), since the head was last on them (s).
    pub held: f32,
    pub off: f32,
    /// Bites this episode, ticks the head touched them, the first touch's tick.
    pub bites: u32,
    pub touched: u32,
    pub first_touch: Option<u32>,
    pub first_bite: Option<u32>,
    /// The head's least gap to the body this episode (m).
    pub least: f32,
}

/// The player's body (`bodies/lq-player.gmbd`) and its standing pose, read once.
fn player() -> &'static (std::sync::Arc<h::Spec>, Vec<f32>) {
    static P: std::sync::OnceLock<(std::sync::Arc<h::Spec>, Vec<f32>)> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let spec = h::Spec::from_name("bodies/lq-player.gmbd").expect("the player's body");
        (spec, crate::motion::Clip::Stand.pose(0.0, 0.0))
    })
}

/// A part's capsule (its ends and radius) at `at`, turned `rot`; a box as the capsule round its
/// longest axis.
pub fn capsule_of(g: &h::Geometry, at: Vec3, rot: Quat) -> (Vec3, Vec3, f32) {
    match *g {
        h::Geometry::Capsule {
            half_height,
            radius,
        } => {
            let d = rot * Vec3::Y * half_height;
            (at - d, at + d, radius)
        }
        h::Geometry::Box(b) => {
            let mut axes = [(b.x, Vec3::X), (b.y, Vec3::Y), (b.z, Vec3::Z)];
            axes.sort_by(|p, q| q.0.total_cmp(&p.0));
            let d = rot * axes[0].1 * (axes[0].0 - axes[1].0);
            (at - d, at + d, axes[1].0)
        }
    }
}

/// The nearest points of segments `a0`–`a1` and `b0`–`b1` (on the first, on the second).
pub fn nearest_points(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> (Vec3, Vec3) {
    let (d1, d2, r) = (a1 - a0, b1 - b0, a0 - b0);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let (s, t);
    if a <= 1e-9 && e <= 1e-9 {
        return (a0, b0);
    }
    if a <= 1e-9 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1e-9 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let mut s0 = if den > 1e-9 {
                ((b * f - c * e) / den).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t0 = 0.0;
                s0 = (-c / a).clamp(0.0, 1.0);
            } else if t0 > 1.0 {
                t0 = 1.0;
                s0 = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = s0;
            t = t0;
        }
    }
    (a0 + d1 * s, b0 + d2 * t)
}

/// A static box of half extents `half` at `at` turned `rot`.
fn boxed(world: &mut PhysicsWorld, half: Vec3, at: Vec3, rot: Quat) -> BodyId {
    world
        .create_body(
            &Shape::new_box(half.into()).expect("a box"),
            &BodySettings::new_static()
                .position(RVec3::new(at.x, at.y, at.z))
                .rotation(rot.into())
                .friction(0.8),
        )
        .expect("a box")
}

impl Scene {
    /// A target drawn from `r` (five numbers in [0, 1)), before a zombie standing at the
    /// origin facing +Z. Its static parts go into `ground` (what the body stands on and the
    /// observation's probes see).
    pub fn build(world: &mut PhysicsWorld, ground: &mut Vec<BodyId>, r: [f32; 5]) -> Self {
        let kind = Kind::draw(r[0]);
        // (round two, bite4: from 0.6 m, and half the episodes from any way round, as the game hands
        // it bodies: set down side on 0.9 m off a seated rider, round one's fell or circled)
        let near = 0.6 + 1.9 * r[1];
        let way = if r[2] < 0.5 {
            (r[2] / 0.5 - 0.5) * 1.2
        } else {
            ((r[2] - 0.5) / 0.5 - 0.5) * std::f32::consts::TAU
        };
        let toward = Vec3::new(way.sin(), 0.0, way.cos());
        let at = toward * near;
        let spin = (r[3] - 0.5) * 0.8;
        let mut scene = Scene {
            kind,
            flesh: Flesh::Drawn(Vec::new()),
            character: None,
            yaw: 0.0,
            aim: at,
            stop: stop(kind),
            hole: None,
            nearest: at,
            gap: f32::MAX,
            held: 0.0,
            off: f32::MAX,
            bites: 0,
            touched: 0,
            first_touch: None,
            first_bite: None,
            least: f32::MAX,
        };
        // (a car's side toward the zombie: its local +X turned to face back along `toward`)
        let side = Quat::from_rotation_arc(Vec3::X, -toward) * Quat::from_rotation_y(spin);
        match kind {
            Kind::Standing => {
                let settings = CharacterSettings::humanoid(HEIGHT, RADIUS)
                    .expect("a capsule")
                    .mass(75.0)
                    .max_strength(400.0);
                let id = world
                    .create_character(
                        &settings,
                        RVec3::new(at.x, 0.05, at.z),
                        oxijolt::Quat::IDENTITY,
                    )
                    .expect("a character");
                let _ = world.refresh_character_contacts(id, &QueryFilter::new());
                scene.character = Some(id);
                scene.yaw = r[4] * std::f32::consts::TAU;
                scene.flesh = Flesh::Drawn(Self::drawn_standing(at, scene.yaw));
            }
            Kind::Lying => {
                let yaw = r[4] * std::f32::consts::TAU;
                let flat = Quat::from_rotation_y(yaw)
                    * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                let (spec, stand) = player();
                let sp = crate::learn::posed(spec, at + Vec3::Y * 0.13, flat, stand);
                let root = Vec3::from(sp.root_offset);
                let parts = sp
                    .joints
                    .iter()
                    .enumerate()
                    .map(|(i, j)| {
                        capsule_of(
                            &spec.parts[i].geometry,
                            root + Vec3::from(j.translation),
                            Quat::from(j.rotation),
                        )
                    })
                    .collect::<Vec<_>>();
                // (a box it cannot walk through, as their body lies)
                let mid =
                    parts.iter().map(|p| (p.0 + p.1) * 0.5).sum::<Vec3>() / parts.len() as f32;
                ground.push(boxed(
                    world,
                    Vec3::new(0.2, 0.1, 0.8),
                    mid.with_y(0.1),
                    Quat::from_rotation_y(yaw),
                ));
                scene.flesh = Flesh::Drawn(parts);
                scene.aim = mid.with_y(0.0);
            }
            Kind::Bike => {
                // (the bike faces any way; its rider's drawn points as the game has them)
                let rot = Quat::from_rotation_y(r[4] * std::f32::consts::TAU);
                let hips = Vec3::new(0.0, 1.254, -0.221);
                let pos = at - rot * hips.with_y(0.0);
                let pts = [
                    hips,
                    Vec3::new(-0.155, 1.254, -0.221),
                    Vec3::new(0.155, 1.254, -0.221),
                    Vec3::new(0.0, 0.674, -0.080),
                    Vec3::new(0.0, 1.694, -0.142),
                ];
                ground.push(boxed(
                    world,
                    Vec3::new(0.1, 0.3, 0.7),
                    pos + Vec3::Y * 0.5,
                    rot,
                ));
                scene.flesh = Flesh::Drawn(
                    pts.iter()
                        .map(|p| {
                            let w = pos + rot * *p;
                            (w, w, DRAWN)
                        })
                        .collect(),
                );
                scene.aim = (pos + rot * hips).with_y(0.0);
            }
            Kind::Jeep => {
                // (jeep2, its chassis 0.56 m up: the tub, its sides, the driver's seat body)
                let seat = Vec3::new(0.271, 1.245, -0.297);
                let reach = Vec3::new(0.58, 0.0, seat.z);
                let pos = at - side * reach;
                let put = |p: Vec3| pos + side * p;
                for (half, mid) in [
                    (Vec3::new(0.52, 0.42, 1.6), Vec3::new(0.0, 0.56, -0.42)),
                    (Vec3::new(0.03, 0.25, 0.82), Vec3::new(0.55, 0.98, -0.42)),
                    (Vec3::new(0.03, 0.25, 0.82), Vec3::new(-0.55, 0.98, -0.42)),
                ] {
                    ground.push(boxed(world, half, put(mid), side));
                }
                let body = boxed(world, SEAT_HALF, put(seat), side);
                scene.flesh = Flesh::Seat(body);
                scene.aim = put(seat).with_y(0.0);
            }
            Kind::Window => {
                // (the sedan, its chassis 0.4 m up: below the sill, the roof, the door's glass
                // either side of the hole as solid, the far side, the driver's seat body)
                let seat = Vec3::new(0.38, 0.78, -0.148);
                let hole = Vec3::new(0.785, 0.95, -0.243);
                let pos = at - side * hole.with_y(0.0);
                let put = |p: Vec3| pos + side * p;
                for (half, mid) in [
                    (Vec3::new(0.78, 0.30, 2.2), Vec3::new(0.0, 0.40, -0.45)),
                    (Vec3::new(0.78, 0.10, 1.3), Vec3::new(0.0, 1.30, -0.45)),
                    (Vec3::new(0.02, 0.25, 0.764), Vec3::new(0.77, 0.95, 0.836)),
                    (Vec3::new(0.02, 0.25, 1.021), Vec3::new(0.77, 0.95, -1.579)),
                    (Vec3::new(0.02, 0.25, 2.2), Vec3::new(-0.77, 0.95, -0.45)),
                ] {
                    ground.push(boxed(world, half, put(mid), side));
                }
                let body = boxed(world, SEAT_HALF, put(seat), side);
                scene.flesh = Flesh::Seat(body);
                scene.hole = Some((put(hole), side * Vec3::X));
                scene.aim = put(hole).with_y(0.0);
            }
        }
        scene
    }

    /// A standing player's body as drawn, their feet at `feet` and facing `yaw` (the game's
    /// `pose_puppets` standing still: a little behind the eyes, the lowest part on the ground).
    fn drawn_standing(feet: Vec3, yaw: f32) -> Vec<(Vec3, Vec3, f32)> {
        let (spec, stand) = player();
        let facing = Quat::from_rotation_y(yaw + std::f32::consts::PI);
        let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let sp = crate::learn::grounded(spec, feet - fwd * 0.08, facing, stand);
        let root = Vec3::from(sp.root_offset);
        sp.joints
            .iter()
            .enumerate()
            .map(|(i, j)| {
                capsule_of(
                    &spec.parts[i].geometry,
                    root + Vec3::from(j.translation),
                    Quat::from(j.rotation),
                )
            })
            .collect()
    }

    /// The command toward the target: its way across the ground from the pelvis, and a speed
    /// falling from the walk's to nothing over the last metre before `stop`.
    pub fn command(&self, pelvis: Vec3) -> (Vec3, f32) {
        command_to(self.aim, pelvis, self.stop)
    }

    /// Before each physics tick: a standing player kept on their feet (gravity, D-18's pull
    /// toward a head that holds them), zombies' heads going through their capsule.
    pub fn before_tick(&mut self, world: &mut PhysicsWorld, body: &Body) {
        let Some(id) = self.character else {
            return;
        };
        let Some(feet) = world.character(id).ok().map(|c| Vec3::from(c.position())) else {
            return;
        };
        let head = body.parts[h::HEAD];
        let head_at = world
            .body(head)
            .ok()
            .map(|b| Vec3::from(b.position()))
            .unwrap_or(feet);
        let gripping = GRIP_PARTS.iter().any(|&part| {
            let Ok(b) = world.body(body.parts[part]) else {
                return false;
            };
            let (a0, a1, r) = capsule_of(
                &body.spec.parts[part].geometry,
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
            );
            let (c0, c1) = (feet + Vec3::Y * RADIUS, feet + Vec3::Y * (HEIGHT - RADIUS));
            let (p, q) = nearest_points(a0, a1, c0, c1);
            p.distance(q) - r - RADIUS <= CONTACT
        });
        let holding = gripping || self.off <= GRACE;
        let mut vel = world
            .character(id)
            .map(|c| Vec3::from(c.linear_velocity()))
            .unwrap_or(Vec3::ZERO);
        vel.x = 0.0;
        vel.z = 0.0;
        let to = (head_at - feet).with_y(0.0);
        if holding && to.length() > STANDS_OFF {
            vel += to.normalize_or_zero() * PULL;
        }
        if let Ok(mut c) = world.character_mut(id) {
            let _ = c.set_linear_velocity(vel.into());
        }
        let _ = world.update_character(
            id,
            DT,
            oxijolt::Vec3::new(0.0, -9.81, 0.0),
            &ExtendedUpdateSettings::default(),
            &QueryFilter::new().exclude_bodies(&[head]),
        );
    }

    /// After each physics tick, at tick `tick`: the head's gap to the body, the hold, a bite.
    /// Whether it bit this tick.
    pub fn after_tick(&mut self, world: &PhysicsWorld, body: &Body, tick: u32) -> bool {
        if let (Some(id), Flesh::Drawn(_)) = (self.character, &self.flesh)
            && let Ok(c) = world.character(id)
        {
            self.flesh = Flesh::Drawn(Self::drawn_standing(Vec3::from(c.position()), self.yaw));
        }
        let Ok(hb) = world.body(body.parts[h::HEAD]) else {
            return false;
        };
        let (at, rot) = (Vec3::from(hb.position()), Quat::from(hb.rotation()));
        let geometry = &body.spec.parts[h::HEAD].geometry;
        let (h0, h1, hr) = capsule_of(geometry, at, rot);
        let (nearest, gap) = match &self.flesh {
            Flesh::Drawn(parts) => parts
                .iter()
                .map(|&(b0, b1, br)| {
                    let (p, q) = nearest_points(h0, h1, b0, b1);
                    let d = q - p;
                    // (the body's surface, toward the head)
                    (q + d.normalize_or_zero() * -br, d.length() - hr - br)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap_or((at, f32::MAX)),
            Flesh::Seat(seat) => {
                let shape = Shape::new_capsule(((h1 - h0).length() * 0.5).max(0.001), hr)
                    .expect("a capsule");
                let up = (h1 - h0).normalize_or(Vec3::Y);
                let q = Quat::from_rotation_arc(Vec3::Y, up);
                let mid = (h0 + h1) * 0.5;
                let query = CollideShape::new(&shape, RVec3::new(mid.x, mid.y, mid.z), q.into())
                    .max_separation_distance(3.0);
                world
                    .collide_shape(&query, &QueryFilter::new())
                    .unwrap_or_default()
                    .iter()
                    .filter(|c| c.body == *seat)
                    .map(|c| {
                        let p = c.point_on_body;
                        (
                            Vec3::new(p.x as f32, p.y as f32, p.z as f32),
                            -c.penetration_depth,
                        )
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap_or((at, 3.0))
            }
        };
        self.nearest = nearest;
        self.gap = gap;
        self.least = self.least.min(gap);
        let touching = gap <= CONTACT;
        if touching {
            self.touched += 1;
            self.first_touch.get_or_insert(tick);
            if self.off > GRACE {
                self.held = 0.0;
            }
            self.off = 0.0;
        } else {
            self.off += DT;
        }
        if self.off <= GRACE {
            self.held += DT;
        } else {
            self.held = 0.0;
        }
        if self.held >= HOLD && self.off <= GRACE {
            self.bites += 1;
            self.first_bite.get_or_insert(tick);
            self.held = 0.0;
            self.off = f32::MAX;
            return true;
        }
        false
    }

    /// The observation's numbers for the target (`TARGET_OBS`), in the frame `to_heading`.
    pub fn extend(&self, obs: &mut Vec<f32>, state: &State, to_heading: Quat) {
        obs.extend_from_slice(&target_obs(
            state.pos[h::HEAD],
            self.nearest,
            self.gap,
            self.hole.map(|h| h.0),
            self.kind,
            to_heading,
        ));
    }

    /// Whether a fall ends the episode for this target: at a player lying down the zombie may
    /// kneel and go down to them, so only its chest turned over is one.
    pub fn fallen(&self, tall: f32, up: f32, fallen_height: f32, fallen_up: f32) -> bool {
        // (`LAB_BITE_NOFALL`, a probe's: no fall ends the episode, bite5's reach probe)
        static NOFALL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *NOFALL.get_or_init(|| std::env::var_os("LAB_BITE_NOFALL").is_some()) {
            return false;
        }
        // (bite5, round three: at a window or a player lying down the head reaches them only
        // with the chest bowed past what the walk calls a fall, folded over the sill or down
        // over them, so within `reach_fall` of their body nothing is a fall; the game's brain
        // lets it be the same way, `REACH_FALL`)
        if matches!(self.kind, Kind::Window | Kind::Lying) && self.gap <= reach_fall() {
            return false;
        }
        let fallen_up = fallen_up.max(fall_up());
        match self.kind {
            Kind::Lying => up < fallen_up,
            _ => tall < fallen_height || up < fallen_up,
        }
    }
}

/// A target's numbers for the bite's observation (`TARGET_OBS`), the lab's and the game's alike:
/// from the head at `head` to the body's nearest point and the gap, from the head to a window's
/// hole (zeros with none), and the kind, in the frame `to_heading` (the pelvis's heading's
/// inverse, as the walk's observation is read).
pub fn target_obs(
    head: Vec3,
    nearest: Vec3,
    gap: f32,
    hole: Option<Vec3>,
    kind: Kind,
    to_heading: Quat,
) -> [f32; TARGET_OBS] {
    let to = to_heading * (nearest - head);
    let w = hole.map_or(Vec3::ZERO, |c| to_heading * (c - head));
    let mut out = [
        to.x,
        to.y,
        to.z,
        gap.clamp(-0.2, 3.0),
        w.x,
        w.y,
        w.z,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    out[7 + kind.slot()] = 1.0;
    out
}

/// Where the bite is told to go and how near to stand still, by kind (the lab's and the game's):
/// a standing player's feet 0.4 m, a seat body 0.55, a window's hole 0.45, a lying body 0.5.
pub fn stop(kind: Kind) -> f32 {
    match kind {
        Kind::Standing => 0.4,
        Kind::Jeep | Kind::Bike => 0.55,
        Kind::Window => 0.45,
        Kind::Lying => 0.5,
    }
}

/// The command toward `aim` from `pelvis`: its way across the ground, and a speed falling from
/// the walk's to nothing over the last metre before `stop`.
pub fn command_to(aim: Vec3, pelvis: Vec3, stop: f32) -> (Vec3, f32) {
    let d = (aim - pelvis).with_y(0.0);
    (
        d.normalize_or(Vec3::Z),
        ((d.length() - stop) / 1.0).clamp(0.0, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::{Env, Task};

    /// Every kind of target is drawn in a few episodes, each before the zombie (1 to 2.5 m to
    /// where it is told, the command toward it and walking), its observation as wide as the
    /// task says, and stepping on the clip alone runs.
    #[test]
    fn every_target_is_built_before_the_zombie() {
        let mut seen = std::collections::HashSet::new();
        for seed in 0..60u64 {
            let mut env = Env::new(seed, Task::Bite, 2);
            env.set_mode(crate::policy::Mode::Track);
            let scene = env.bite_scene().expect("a target");
            let kind = scene.kind;
            let (dir, speed) = scene.command(Vec3::ZERO);
            assert!(
                dir.is_finite() && (0.0..=1.0).contains(&speed),
                "{kind:?}: {dir} {speed}"
            );
            assert_eq!(env.observe().len(), env.obs_len(), "{kind:?}");
            if seen.insert(kind) {
                let zero = vec![0.0; env.act_len()];
                for _ in 0..30 {
                    let s = env.step(&zero);
                    assert_eq!(s.obs.len(), env.obs_len());
                    assert!(s.reward.is_finite(), "{kind:?}");
                    if s.done {
                        break;
                    }
                }
                let b = env.bite_scene().unwrap();
                assert!(b.gap.is_finite() && b.gap < 3.5, "{kind:?}: gap {}", b.gap);
            }
        }
        assert_eq!(seen.len(), 5, "{seen:?}");
    }

    #[test]
    fn nearest_points_of_crossing_segments() {
        let (p, q) = nearest_points(
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, -1.0),
            Vec3::new(0.0, 1.0, 1.0),
        );
        assert!(
            p.distance(Vec3::ZERO) < 1e-5 && q.distance(Vec3::Y) < 1e-5,
            "{p} {q}"
        );
    }

    /// Bite5's reach probe (window and lying, 0 of 20 in round two's lab): the round-two pick
    /// walks up to the target, then a bow is laid over its correction (hips flexed, the
    /// abdomen, chest and neck bent one way or the other, the knees bent or not), eased in over
    /// a second and held; no fall ends the episode (`LAB_BITE_NOFALL`). Per pattern: in how many
    /// of 20 its head touched, the least gap before the training's fall rule would have ended
    /// it, and the least gap at all, with the chest's up and the pelvis's height there.
    /// `BITE_PROBE_POLICY` (default `policies/city-zombie/bite-r2a.gmpl`), `LAB_BITE_KIND`.
    #[test]
    #[ignore = "a probe: LAB_BITE_NOFALL=1 LAB_BITE_KIND=window cargo test -p lab --release bite_reach_probe -- --ignored --nocapture"]
    fn bite_reach_probe() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let file = std::env::var("BITE_PROBE_POLICY")
            .unwrap_or_else(|_| "policies/city-zombie/bite-r2a.gmpl".into());
        let policy = crate::policy::Policy::load(&root.join(&file)).expect("the policy");
        let seconds: f32 = knob("BITE_PROBE_AT", 3.5);
        // (abdomen X, chest X, head X; thighs X; shins)
        let mut patterns = Vec::new();
        for s in [1.0f32, -1.0, 0.0] {
            for hips in [-1.0f32, -0.5, 0.0] {
                for knees in [0.0f32, -1.0] {
                    patterns.push((s, hips, knees));
                }
            }
        }
        for &(s, hips, knees) in &patterns {
            let mut touched = 0;
            let mut fell = 0;
            let (mut ok_least, mut least) = (Vec::new(), Vec::new());
            let mut at_least = Vec::new();
            for i in 0..20u64 {
                let mut env = Env::new(10_000 + i, Task::Bite, policy.repeat);
                if let Ok(b) = policy.body_handle() {
                    env.set_body(b);
                }
                env.set_mode(policy.mode);
                if let Ok(Some(c)) = policy.clip_handle() {
                    env.set_clip(c);
                }
                env.set_share(policy.share);
                let mut pilot = crate::learn::Pilot::for_env(&policy, 1.0);
                let mut obs = env.observe();
                let (mut t, mut ruled, mut ok, mut all) = (0.0f32, false, f32::MAX, f32::MAX);
                let mut there = (0.0f32, 0.0f32);
                let mut hit = false;
                loop {
                    let mut a = pilot.decide(&obs).to_vec();
                    let w = ((t - seconds) / 1.0).clamp(0.0, 1.0);
                    if w > 0.0 {
                        for (k, v) in [
                            (0, s),
                            (3, s),
                            (6, s),
                            (17, hips),
                            (24, hips),
                            (20, knees),
                            (27, knees),
                        ] {
                            a[k] = (a[k] * (1.0 - w) + v * w).clamp(-1.0, 1.0);
                        }
                    }
                    let st = env.step(&a);
                    t += policy.repeat as f32 * crate::world::DT;
                    let (tall, up) = env.posture_now();
                    let scene = env.bite_scene().expect("a target");
                    let rule = match scene.kind {
                        Kind::Lying => up < 0.3,
                        _ => tall < 0.5 || up < 0.3,
                    };
                    ruled |= rule;
                    if t >= seconds {
                        if !ruled {
                            ok = ok.min(scene.gap);
                        }
                        if scene.gap < all {
                            all = scene.gap;
                            there = (up, tall);
                        }
                        hit |= scene.gap <= CONTACT;
                    }
                    if st.done || t > 9.0 {
                        break;
                    }
                    obs = st.obs;
                }
                touched += u32::from(hit);
                fell += u32::from(ruled);
                ok_least.push(ok);
                least.push(all);
                at_least.push(there);
            }
            let mean = |v: &[f32]| {
                let f: Vec<f32> = v.iter().copied().filter(|x| *x < 10.0).collect();
                if f.is_empty() {
                    f32::NAN
                } else {
                    f.iter().sum::<f32>() / f.len() as f32
                }
            };
            let lo = |v: &[f32]| v.iter().copied().fold(f32::MAX, f32::min);
            eprintln!(
                "REACH bend {s:+.1} hips {hips:+.1} knees {knees:+.1}: touched {touched}/20, the fall rule met in {fell}; before it least {:.2} (mean {:.2}); at all least {:.2} (mean {:.2}), chest up there {:.2}, pelvis {:.2}",
                lo(&ok_least),
                mean(&ok_least),
                lo(&least),
                mean(&least),
                at_least.iter().map(|p| p.0).sum::<f32>() / 20.0,
                at_least.iter().map(|p| p.1).sum::<f32>() / 20.0,
            );
        }
    }
}
