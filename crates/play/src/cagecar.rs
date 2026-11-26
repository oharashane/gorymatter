//! The cabin cage in the game (D-202 step two; the owner, 2026-11-21: "cage strength maybe should
//! depend on the car"; "sturdy at slow speeds and only at higher speeds should things get crazy").
//!
//! A beam frame inside a Jolt car's cabin (`gmat::beam`, stepped with the mesh cars): A and C posts
//! from its pillars, sills, belt line and B posts from its doors and sides, roof rails from its
//! roof, built by rule from the file's cabin panels. Its feet are held to the chassis
//! (`beam::Anchor`) and its free points' mass is carried by the chassis (`meshcar::Carry`).
//!
//! Every cabin panel keeps its body, its weld and its latch, and so its door, E, getting in and
//! out and prying out; only what it is welded to changes: a small frame body of its own that meets
//! nothing, posed each tick from the cage's points round the panel. What the panel's mount carries
//! goes to those points, so a door struck pushes the cage in, and the cage, bent, carries the door
//! in with it. The cage's points meet nothing themselves: the panels over them do.
//!
//! Only behind `PLAY_CAGE` for now (D-202's addition): no car of the town's has a cage without it.

use super::*;
use gmat::beam::{Anchor, BeamBody, Builder, Stuff};
use oxijolt::MotionType;

const fn s(k: f32, c: f32, deform: f32, breaks: f32) -> Stuff {
    Stuff {
        k,
        c,
        deform,
        breaks,
    }
}

/// What its beams are made of (the softcar lab's cage, D-202): spring (N/m), damping, the force
/// past which each bends and stays bent, the force past which it breaks; scaled by the car's
/// strength.
pub(crate) mod stuff {
    use super::*;
    pub const PILLAR: Stuff = s(4.0e6, 400.0, 30.0e3, 250.0e3);
    pub const RAIL: Stuff = s(4.0e6, 400.0, 30.0e3, 250.0e3);
    pub const BOW: Stuff = s(3.0e6, 400.0, 20.0e3, 200.0e3);
    /// (across the window openings and the roof: what stands in for the pillars' and the roof
    /// panel's own stiffness in bending, which a beam has none of)
    pub const WINDOW: Stuff = s(1.5e6, 300.0, 10.0e3, 100.0e3);
    pub const GLASS: Stuff = s(1.5e6, 300.0, 8.0e3, 30.0e3);
    pub const DOOR: Stuff = s(2.0e6, 1500.0, 15.0e3, 120.0e3);
    pub const RING: Stuff = s(1.5e6, 300.0, 12.0e3, 120.0e3);
    /// (a wall's middle held across to the floor: a door's impact beam)
    pub const BAR: Stuff = s(2.0e6, 3000.0, 15.0e3, 120.0e3);
}

/// How far in from the car's middle the floor point a wall's bar holds to stands (m).
const BAR_IN: f32 = 0.3;

/// A held point's mass (it moves with the chassis) and a free point's sphere: none, the panels
/// over it meet the world.
const HELD_MASS: f32 = 5.0;
/// A free point's own mass (kg), before the panels it carries.
const NODE_MASS: f32 = 2.0;
/// A free point's sphere (m): it meets other vehicles and the static world, as the lab's cage's.
const NODE_RADIUS: f32 = 0.05;
/// The least sphere a held point on the car's side is given to reach its skin (m), and the most
/// any point is given: further in than that, it is not on the side (the floor pan's points).
const SKIN_LEAST: f32 = 0.03;
const SKIN_MOST: f32 = 0.15;

/// How far across the car from `local` (its frame) the outer face of the panel over it stands
/// (m), if it is a point on the car's side: the outermost face across of the file's panels whose
/// box takes in its height and its place along the car (5 cm round), when no more than
/// `SKIN_MOST` out.
fn skin_reach(file: &VehicleFile, local: Vec3) -> Option<f32> {
    let face = file
        .panels
        .iter()
        .filter(|p| {
            let (lo, hi) = (
                Vec3::from(p.at) - Vec3::from(p.size) / 2.0,
                Vec3::from(p.at) + Vec3::from(p.size) / 2.0,
            );
            local.y > lo.y - 0.05
                && local.y < hi.y + 0.05
                && local.z > lo.z - 0.05
                && local.z < hi.z + 0.05
                && (p.at[0] >= 0.0) == (local.x >= 0.0)
        })
        .map(|p| p.at[0].abs() + p.size[0] / 2.0)
        .fold(f32::MIN, f32::max);
    let out = face - local.x.abs();
    (out > 0.0 && out <= SKIN_MOST).then_some(out)
}

/// How near an awake cage a vehicle's chassis is for its parts to be listed (m): its parts' reach
/// and a tick's travel at speed, with room.
const NEAR: f32 = 25.0;
/// A frame slower than this (m/s, rad/s) is left where it is, still, so it and its panel can sleep:
/// under Jolt's own 3 cm/s for sleep.
const STILL: f32 = 0.05;
/// A cabin panel on a car asleep moving faster than this (m/s, rad/s) was struck and wakes the car:
/// Jolt's own 3 cm/s for sleep.
const WOKEN: f32 = 0.03;
/// A still frame further than this from its points' pose (m, rad) is set on it again: nearer, it
/// is left, so its panel is not moved a hair each tick and can sleep.
const OFF: f32 = 0.002;
/// The share of its free points' mass and inertia its chassis carries rigidly in Jolt
/// (`meshcar::Carry::share`; `PLAY_CAGE_CARRY` for a measure): the rest reaches it through the
/// cage's feet, a tick late, as a welded-on panel's weight reaches a plain car through welds that
/// give. Measured on the muscle car's held turn at 37 mph (plain 5.7° of slip): all of it, 11.2°;
/// three quarters, 17.4°; half, 20.5°; a quarter, 26.3° (D-202 step two, round seven). All of it.
const CARRY_SHARE: f32 = 1.0;
/// Whether a moving frame is set on its points whenever off them (`PLAY_CAGE_FRAMES=set`, round
/// eight's, a measure).
fn frames_set() -> bool {
    static SET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SET.get_or_init(|| std::env::var("PLAY_CAGE_FRAMES").is_ok_and(|v| v == "set"))
}

/// A moving frame further than this from its points' pose (m, rad) is set on it, not moved there.
const FAR: f32 = 0.1;
/// The least push a cage hands its chassis (N·s): about 2% of its weight a tick; less is a tremble.
const CARRY_LEAST: f32 = 0.5;
/// A free point's tremble against its chassis slower than this (m/s) is damped by `QUIET_SHARE`
/// a tick.
const QUIET_SPEED: f32 = 1.0;
const QUIET_SHARE: f32 = 0.5;

/// What the points' damped speed does (D-202 step two, round seven): `Turn`, its turn handed to
/// the chassis and its push kept within the cage; `PLAY_CAGE_QUIET_MODE=handed` all of it handed
/// (round six's dashpot) or `internal` none of it, measures.
#[derive(Clone, Copy, PartialEq)]
enum Quiet {
    Turn,
    Handed,
    Internal,
}

fn quiet_mode() -> Quiet {
    static MODE: std::sync::OnceLock<Quiet> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("PLAY_CAGE_QUIET_MODE").as_deref() {
        Ok("handed") => Quiet::Handed,
        Ok("internal") => Quiet::Internal,
        _ => Quiet::Turn,
    })
}

/// `QUIET_SHARE`, or `PLAY_CAGE_QUIET` (a measure).
fn quiet_share() -> f32 {
    static SHARE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *SHARE.get_or_init(|| env_num("PLAY_CAGE_QUIET", QUIET_SHARE))
}

/// How a panel's frame body is moved: kinematic (posed each tick, infinitely stiff within it), or
/// (`PLAY_CAGE_MODE=spring`) a light body of its own pulled by a stiff spring to a kinematic body
/// posed so, what the spring pulled handed to the cage's points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mode {
    Kinematic,
    Spring,
}

pub(crate) fn mode() -> Mode {
    match std::env::var("PLAY_CAGE_MODE").as_deref() {
        Ok("spring") => Mode::Spring,
        _ => Mode::Kinematic,
    }
}

fn env_num(k: &str, or: f32) -> f32 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(or)
}

/// The spring between a frame and its pose (N/m, N·s/m), `PLAY_CAGE_K` and `PLAY_CAGE_C`.
const SPRING_K: f32 = 1.0e6;
const SPRING_C: f32 = 5.0e3;

/// The cage's strength for a car, if it has one: its file's `[cage] strength`, only behind
/// `PLAY_CAGE` for now (D-202 step two: the sedan family's files have it, measured each).
pub(crate) fn strength_for(model: &str, file: &VehicleFile) -> Option<f32> {
    std::env::var_os("PLAY_CAGE")?;
    // (`PLAY_CAGE_ONLY`: only these kinds, comma separated, a measure)
    if let Ok(only) = std::env::var("PLAY_CAGE_ONLY")
        && !only.is_empty()
        && !only.split(',').any(|m| m.trim() == model)
    {
        return None;
    }
    file.cage.map(|c| c.strength)
}

/// The frame one cabin panel is welded to.
pub(crate) struct Frame {
    /// The panel, by its index in the car's panels.
    pub panel: usize,
    pub ghost: BodyId,
    /// In the spring mode: the kinematic body posed on the cage, and the spring to it.
    pub target: Option<BodyId>,
    spring: Option<oxijolt::ConstraintId<oxijolt::SixDofConstraint>>,
    /// The points that turn it (the first three make its frame) and, if any, the one it moves
    /// with (a door's or a side's middle); else it moves with its points' middle.
    pub nodes: Vec<u32>,
    pub middle: Option<u32>,
    /// Where it sat and how it was turned in the frame its points made as built.
    offset: Vec3,
    rot0: Quat,
    /// Its own mass, in the dynamic mode.
    mass: f32,
    /// Its speed and spin as set before the step (dynamic mode).
    set: (Vec3, Vec3),
    /// Its panel and the panels on it (a door's glass), by index; whether the cage's points carry
    /// their mass; and their speeds and spins as the step began.
    group: Vec<usize>,
    /// Which of them are torn off and back on the panels' layer.
    loose: Vec<bool>,
    carried: bool,
    began: Vec<(Vec3, Vec3)>,
}

/// A body's inertia in the world's frame times `w` (kg·m²/s), from Jolt's own.
fn spun(world: &PhysicsWorld, b: BodyId, w: Vec3) -> Vec3 {
    let Ok(b) = world.body(b) else {
        return Vec3::ZERO;
    };
    match (b.inverse_inertia_diagonal(), b.inertia_rotation()) {
        (Some(inv), Some(ax)) => {
            let r = Quat::from(b.rotation()) * Quat::from(ax);
            let d = r.inverse() * w;
            let i = Vec3::new(inv.x, inv.y, inv.z);
            r * Vec3::new(
                if i.x > 0.0 { d.x / i.x } else { 0.0 },
                if i.y > 0.0 { d.y / i.y } else { 0.0 },
                if i.z > 0.0 { d.z / i.z } else { 0.0 },
            )
        }
        _ => Vec3::ZERO,
    }
}

fn speeds(world: &PhysicsWorld, b: BodyId) -> (Vec3, Vec3) {
    world.body(b).map_or((Vec3::ZERO, Vec3::ZERO), |b| {
        (
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        )
    })
}

/// A cage on a car of the world's.
pub(crate) struct CageCar {
    pub slot: usize,
    pub chassis: BodyId,
    pub body: BeamBody,
    pub frames: Vec<Frame>,
    before: Option<(Vec3, Quat)>,
    left: Option<Moving>,
    carry: meshcar::Carry,
    /// Its free points as built, in the chassis's frame.
    pub built: Vec<Vec3>,
    /// The bodies held in its car's seats that meet its panels (`seat_into_cages`).
    seated: Vec<BodyId>,
}

/// The frame three points make: the first to the second its x, the third's side its plane.
fn frame3(a: Vec3, b: Vec3, c: Vec3) -> Quat {
    let x = (b - a).normalize_or(Vec3::X);
    let z = x.cross(c - a).normalize_or(Vec3::Z);
    let y = z.cross(x);
    Quat::from_mat3(&glam::Mat3::from_cols(x, y, z)).normalize()
}

impl Frame {
    fn origin(&self, pts: &[Vec3]) -> Vec3 {
        match self.middle {
            Some(m) => pts[m as usize],
            None => {
                self.nodes.iter().map(|&i| pts[i as usize]).sum::<Vec3>() / self.nodes.len() as f32
            }
        }
    }

    /// Its pose from its points now (world).
    fn pose(&self, pts: &[Vec3]) -> (Vec3, Quat) {
        let p = |k: usize| pts[self.nodes[k] as usize];
        let f = frame3(p(0), p(1), p(2));
        (
            self.origin(pts) + f * self.offset,
            (f * self.rot0).normalize(),
        )
    }

    /// An impulse on it (`imp` at `at`, and a turn `turn`) as forces on its points through the
    /// tick (N): the whole push on the point it moves with (or shared out over its points), its
    /// turn as a couple over its points (what the way it is posed takes from them, transposed).
    fn spread(&self, pts: &[Vec3], imp: Vec3, at: Vec3, turn: Vec3, out: &mut Vec<(u32, Vec3)>) {
        let c = self.nodes.iter().map(|&i| pts[i as usize]).sum::<Vec3>() / self.nodes.len() as f32;
        let o = self.origin(pts);
        let tau = turn + (at - o).cross(imp);
        let mut inertia = glam::Mat3::from_diagonal(Vec3::splat(1e-4));
        for &i in &self.nodes {
            let r = pts[i as usize] - c;
            inertia += glam::Mat3::from_diagonal(Vec3::splat(r.length_squared()))
                - glam::Mat3::from_cols(r * r.x, r * r.y, r * r.z);
        }
        let alpha = inertia.inverse() * tau;
        let n = self.nodes.len() as f32;
        for &i in &self.nodes {
            let r = pts[i as usize] - c;
            let mut f = alpha.cross(r);
            if self.middle.is_none() {
                f += imp / n;
            }
            out.push((i, f / DT));
        }
        if let Some(m) = self.middle {
            out.push((m, imp / DT));
        }
    }
}

/// A chassis's place, turn, speed and spin.
#[derive(Clone, Copy, PartialEq)]
struct Moving {
    p: Vec3,
    r: Quat,
    v: Vec3,
    w: Vec3,
}

fn moving(world: &PhysicsWorld, ch: BodyId) -> Option<Moving> {
    let b = world.body(ch).ok()?;
    Some(Moving {
        p: Vec3::from(b.position()),
        r: Quat::from(b.rotation()),
        v: Vec3::from(b.linear_velocity()),
        w: Vec3::from(b.angular_velocity()),
    })
}

/// The cage's points by rule from a file's cabin panels, in the car's frame: per side its belt
/// line (A post's foot, each B post's foot, C post's foot), its sills, its roof line (A post's
/// top, each B post's top, C post's top), and its doors' and sides' middles.
struct Plan {
    /// Points: name, place, held.
    pts: Vec<(String, Vec3, bool)>,
    beams: Vec<(String, String, Stuff)>,
    /// Frames: panel id, its points, the one it moves with.
    frames: Vec<(String, Vec<String>, Option<String>)>,
    /// Faces (a triangle repeats its last point): what other cars' points meet, and whose edges
    /// meet the world.
    faces: Vec<[String; 4]>,
}

fn plan(file: &VehicleFile) -> Option<Plan> {
    let floor_lo = -file.chassis.size[1] / 2.0;
    let panel = |id: &str| file.panels.iter().find(|p| p.id == id);
    let roof = panel("roof")?;
    let roof_half = roof.size[0] / 2.0;
    let mut pts = Vec::new();
    let mut beams = Vec::new();
    let mut frames = Vec::new();
    // (a pillar's two ends, lower first)
    let ends = |p: &gmat::vehicle::Panel| {
        let [tx, ty, tz] = p.tilt.map(f32::to_radians);
        let rot = Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
        let up = rot * Vec3::Y * (p.size[1] / 2.0);
        let at = Vec3::from(p.at);
        let (a, b) = (at - up, at + up);
        if a.y <= b.y { (a, b) } else { (b, a) }
    };
    for (sgn, k) in [(1.0f32, "l"), (-1.0, "r")] {
        let on_side = |p: &&gmat::vehicle::Panel| p.at[0] * sgn > 0.1 && p.on.is_none();
        let mut pillars: Vec<&gmat::vehicle::Panel> = file
            .panels
            .iter()
            .filter(on_side)
            .filter(|p| p.id.starts_with("pillar"))
            .collect();
        pillars.sort_by(|a, b| b.at[2].total_cmp(&a.at[2]));
        let (Some(a), Some(c)) = (pillars.first(), pillars.last()) else {
            return None;
        };
        if pillars.len() < 2 {
            return None;
        }
        let mut walls: Vec<&gmat::vehicle::Panel> = file
            .panels
            .iter()
            .filter(on_side)
            .filter(|p| p.id.starts_with("door") || p.id.starts_with("side"))
            .collect();
        walls.sort_by(|a, b| b.at[2].total_cmp(&a.at[2]));
        if walls.is_empty() {
            return None;
        }
        let (af, at) = ends(a);
        let (cf, ct) = ends(c);
        let x = |s: &str| format!("{s}{k}");
        // the belt line and the roof line: the A post, a B post between each two walls, the C post
        let mut belt = vec![(x("af"), af, true)];
        let mut top = vec![(x("at"), at, false)];
        let mut sills = Vec::new();
        for (i, w) in walls.iter().enumerate() {
            let inner = w.at[0] - sgn * w.size[0] / 2.0;
            let lo = (w.at[1] - w.size[1] / 2.0).max(floor_lo + 0.03);
            let front = w.at[2] + w.size[2] / 2.0;
            let rear = w.at[2] - w.size[2] / 2.0;
            if i == 0 {
                sills.push((x("s0"), Vec3::new(inner, lo, front), true));
            }
            let z = match walls.get(i + 1) {
                Some(n) => (rear + n.at[2] + n.size[2] / 2.0) / 2.0,
                None => rear,
            };
            sills.push((x(&format!("s{}", i + 1)), Vec3::new(inner, lo, z), true));
            if i + 1 < walls.len() {
                let hi = w.at[1] + w.size[1] / 2.0;
                belt.push((
                    x(&format!("b{}", i + 1)),
                    Vec3::new(inner + sgn * 0.01, hi, z),
                    false,
                ));
                top.push((
                    x(&format!("t{}", i + 1)),
                    Vec3::new(sgn * (roof_half + 0.01), roof.at[1], z),
                    false,
                ));
            }
        }
        belt.push((x("cf"), cf, true));
        top.push((x("ct"), ct, false));
        let mids: Vec<(String, Vec3, bool)> = walls
            .iter()
            .enumerate()
            .map(|(i, w)| (x(&format!("m{i}")), Vec3::from(w.at), false))
            .collect();
        // (each wall's middle held across by a bar to a point in the floor pan inboard of it, as a
        // door's impact beam: a point beamed only to the four corners of the wall it sits in has
        // nothing holding it across, and the walls' middles flopped out within a fifth of a
        // second of the car settling onto its wheels)
        let floor_in: Vec<(String, Vec3, bool)> = walls
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let y = w.at[1].clamp(floor_lo + 0.03, -floor_lo - 0.03);
                (
                    x(&format!("f{i}")),
                    Vec3::new(sgn * BAR_IN, y, w.at[2]),
                    true,
                )
            })
            .collect();
        for set in [&belt, &top, &sills, &mids, &floor_in] {
            pts.extend(set.iter().cloned());
        }
        let name = |v: &[(String, Vec3, bool)], i: usize| v[i].0.clone();
        let nb = belt.len();
        // posts: A and C from their feet to their tops, each B from its sill to its foot to its top
        beams.push((name(&belt, 0), name(&top, 0), stuff::PILLAR));
        beams.push((name(&belt, nb - 1), name(&top, nb - 1), stuff::PILLAR));
        for j in 1..nb - 1 {
            beams.push((name(&sills, j), name(&belt, j), stuff::PILLAR));
            beams.push((name(&belt, j), name(&top, j), stuff::PILLAR));
        }
        // the rails along the roof and the belt line, crosses in each window opening
        for j in 0..nb - 1 {
            beams.push((name(&top, j), name(&top, j + 1), stuff::RAIL));
            beams.push((name(&belt, j), name(&belt, j + 1), stuff::RAIL));
            beams.push((name(&belt, j), name(&top, j + 1), stuff::WINDOW));
            beams.push((name(&top, j), name(&belt, j + 1), stuff::WINDOW));
        }
        // each wall's middle to its four corners, and from each B post's foot to the sills
        // either side
        for (i, _) in walls.iter().enumerate() {
            let m = name(&mids, i);
            for c in [
                name(&sills, i),
                name(&sills, i + 1),
                name(&belt, i),
                name(&belt, i + 1),
            ] {
                beams.push((m.clone(), c, stuff::DOOR));
            }
        }
        for i in 0..walls.len() {
            beams.push((name(&mids, i), name(&floor_in, i), stuff::BAR));
        }
        for j in 1..nb - 1 {
            beams.push((name(&belt, j), name(&sills, j - 1), stuff::DOOR));
            beams.push((name(&belt, j), name(&sills, j + 1), stuff::DOOR));
        }
        // the frames: each wall on its corners, moving with its middle; each pillar on its ends
        // and the belt point behind (before) it
        for (i, w) in walls.iter().enumerate() {
            frames.push((
                w.id.clone(),
                vec![
                    name(&sills, i),
                    name(&sills, i + 1),
                    name(&belt, i + 1),
                    name(&belt, i),
                ],
                Some(name(&mids, i)),
            ));
        }
        frames.push((
            a.id.clone(),
            vec![name(&belt, 0), name(&top, 0), name(&belt, 1)],
            None,
        ));
        frames.push((
            c.id.clone(),
            vec![name(&belt, nb - 1), name(&top, nb - 1), name(&belt, nb - 2)],
            None,
        ));
    }
    // across: the roof's bows and crosses, the screens' diagonals, the rings through the B posts
    let tops = |k: &str| {
        let mut v: Vec<(String, f32)> = pts
            .iter()
            .filter(|(n, _, _)| {
                n.ends_with(k) && (n.starts_with("at") || n.starts_with('t') || n.starts_with("ct"))
            })
            .map(|(n, p, _)| (n.clone(), p.z))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.into_iter().map(|(n, _)| n).collect::<Vec<String>>()
    };
    let (tl, tr) = (tops("l"), tops("r"));
    if tl.len() != tr.len() {
        return None;
    }
    for j in 0..tl.len() {
        beams.push((tl[j].clone(), tr[j].clone(), stuff::BOW));
        if j + 1 < tl.len() {
            beams.push((tl[j].clone(), tr[j + 1].clone(), stuff::WINDOW));
            beams.push((tr[j].clone(), tl[j + 1].clone(), stuff::WINDOW));
        }
    }
    beams.push(("afl".into(), "atr".into(), stuff::GLASS));
    beams.push(("afr".into(), "atl".into(), stuff::GLASS));
    beams.push(("cfl".into(), "ctr".into(), stuff::GLASS));
    beams.push(("cfr".into(), "ctl".into(), stuff::GLASS));
    for j in 1..tl.len() - 1 {
        beams.push((tl[j].clone(), format!("s{j}r"), stuff::RING));
        beams.push((tr[j].clone(), format!("s{j}l"), stuff::RING));
        // (and each B post's foot across to the other side's sill: the post's two beams in a
        // line hold nothing across at the joint between them)
        beams.push((format!("b{j}l"), format!("s{j}r"), stuff::RING));
        beams.push((format!("b{j}r"), format!("s{j}l"), stuff::RING));
    }
    // the roof on its corners and B posts' tops; the screens on their posts
    let mut roof_nodes = vec![tl[0].clone(), tr[0].clone()];
    roof_nodes.push(tl[tl.len() - 1].clone());
    roof_nodes.push(tr[tr.len() - 1].clone());
    for j in 1..tl.len() - 1 {
        roof_nodes.push(tl[j].clone());
        roof_nodes.push(tr[j].clone());
    }
    frames.push(("roof".into(), roof_nodes, None));
    for (id, ns) in [
        ("windscreen", ["afl", "afr", "atl", "atr"]),
        ("rear_windscreen", ["cfl", "cfr", "ctl", "ctr"]),
    ] {
        if panel(id).is_some_and(|p| p.on.is_none()) {
            frames.push((id.into(), ns.map(String::from).to_vec(), None));
        }
    }
    // the faces: each wall's four triangles to its middle, the roof between its rails, the screens
    let mut faces = Vec::new();
    for (_, ns, mid) in &frames {
        if let Some(m) = mid {
            for i in 0..ns.len() {
                let (a, c) = (ns[i].clone(), ns[(i + 1) % ns.len()].clone());
                faces.push([a, c, m.clone(), m.clone()]);
            }
        }
    }
    for j in 0..tl.len() - 1 {
        faces.push([
            tl[j].clone(),
            tr[j].clone(),
            tr[j + 1].clone(),
            tl[j + 1].clone(),
        ]);
    }
    for q in [["afl", "afr", "atr", "atl"], ["cfl", "cfr", "ctr", "ctl"]] {
        faces.push(q.map(String::from));
    }
    Some(Plan {
        pts,
        beams,
        frames,
        faces,
    })
}

impl Game {
    /// Vehicle `slot` given a cage of `strength` (its beams' bending and breaking forces scaled):
    /// its cabin panels moved onto frames the cage poses. Whether it has one.
    pub(crate) fn add_cage_car(&mut self, slot: usize, strength: f32) -> bool {
        let file = &self.vehs[slot].file;
        let Some(plan) = plan(file) else {
            return false;
        };
        // (each frame's panel's mass)
        let masses: Vec<f32> = plan
            .frames
            .iter()
            .map(|(id, _, _)| {
                file.panels
                    .iter()
                    .find(|p| &p.id == id)
                    .map_or(5.0, |p| p.mass)
            })
            .collect();
        let chassis = self.vehs[slot].built.chassis;
        let Some((cp, cr)) = pose(&self.world, chassis) else {
            return false;
        };
        // its free points' own mass (`PLAY_CAGE_NODE`, kg each); the cabin panels' masses are
        // added on the points that carry each below
        let m: f32 = std::env::var("PLAY_CAGE_NODE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(NODE_MASS);
        let mut b = Builder::new();
        let mut anchors = Vec::new();
        for (name, local, held) in &plan.pts {
            let w = cp + cr * *local;
            let (mass, r) = if *held {
                (HELD_MASS, 0.0)
            } else {
                (m, NODE_RADIUS)
            };
            let i = b.node(name, w.into(), mass, r);
            if *held {
                anchors.push(Anchor {
                    node: i,
                    local: *local,
                });
            }
        }
        // (each free point on the car's side as far out as its skin: its sphere, and the edges
        // between such points, reach the outer face of the panels over it, so another car meets
        // the cage where its skin is, D-202 step two, round nine. They stood 1 to 6 cm in, under
        // their 5 cm spheres, so this changes little. `PLAY_CAGE_SKIN=held` gives the held points
        // along the sills and the feet theirs too, a measure: a striker then met the sills
        // weighing as the car itself, and the doors came in twice as far and more, the sedan's
        // 55 cm at 30 mph against 27, the hatch's 85 against 21; `0`, none)
        let skin = std::env::var("PLAY_CAGE_SKIN").unwrap_or_default();
        if skin != "0" {
            for (name, local, held) in &plan.pts {
                if *held && skin != "held" {
                    continue;
                }
                let Some(r) = skin_reach(file, *local) else {
                    continue;
                };
                let i = b.n(name) as usize;
                let least = if *held { SKIN_LEAST } else { NODE_RADIUS };
                b.set_radius(i as u32, r.max(least));
            }
        }
        for (a, c, st) in &plan.beams {
            let (ia, ic) = (b.n(a), b.n(c));
            b.beam(ia, ic, *st);
        }
        for q in &plan.faces {
            let q = [b.n(&q[0]), b.n(&q[1]), b.n(&q[2]), b.n(&q[3])];
            b.quad(q, "maroon");
        }
        let drive = gmat::beam::jeep4(Vec3::ZERO, 0.0).drive.clone();
        let mut body = b.build(["afl", "afr", "cfl", "cfr"], drive, Vec3::ZERO, 0.0);
        for bm in body.beams.iter_mut() {
            bm.deform *= strength;
            bm.breaks *= strength;
        }
        body.still_air = true;
        // (no damping of its own: its chassis carries its mass and Jolt damps that with the
        // chassis; damped here too, the sedan's top fell from 95.6 mph to 87.5)
        body.damping = 0.0;
        body.anchors = anchors;
        // (its points meet the static world and what `only` lists: other vehicles' parts)
        body.layers = vec![
            oxijolt::ObjectLayer::NON_MOVING,
            oxijolt::ObjectLayer::MOVING,
            vehicle::PANEL,
        ];
        body.look_first = true;
        let pts: Vec<Vec3> = body.nodes.iter().map(|n| n.x).collect();
        let built: Vec<Vec3> = pts.iter().map(|p| cr.inverse() * (*p - cp)).collect();
        let dynamic = mode() == Mode::Spring;
        let mut frames = Vec::new();
        for ((id, ns, mid), &fm) in plan.frames.iter().zip(&masses) {
            let Some(k) = self.vehs[slot]
                .built
                .panels
                .iter()
                .position(|p| &p.id == id)
            else {
                continue;
            };
            let pb = self.vehs[slot].built.panels[k].body;
            if self.vehs[slot].built.panels[k].base != chassis {
                continue;
            }
            let Some((pp, pr)) = pose(&self.world, pb) else {
                continue;
            };
            let nodes: Vec<u32> = ns.iter().map(|n| body.names[n.as_str()]).collect();
            let middle = mid.as_ref().map(|n| body.names[n.as_str()]);
            let half = self.vehs[slot].built.panels[k].half;
            let group: Vec<usize> = std::iter::once(k)
                .chain(
                    self.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| q.base == pb && q.weld.is_some())
                        .map(|(j, _)| j),
                )
                .collect();
            // (their mass on the points that carry the frame: its middle, else its free points)
            let gm: f32 = group
                .iter()
                .map(|&j| self.vehs[slot].built.panels[j].mass_of(&self.world))
                .sum();
            let anchored = |i: u32| body.anchors.iter().any(|a| a.node == i);
            let carriers: Vec<u32> = match middle {
                Some(mid) => vec![mid],
                None => nodes.iter().copied().filter(|&i| !anchored(i)).collect(),
            };
            // (the spring mode's frame as heavy as its panels, `PLAY_CAGE_GHOST` times: lighter,
            // Jolt's solver let a struck door 4 cm off a 2 kg frame welded to it)
            let ghost_m = if dynamic {
                (gm * env_num("PLAY_CAGE_GHOST", 1.0)).max(0.5)
            } else {
                0.0
            };
            for &i in &carriers {
                body.nodes[i as usize].m += (gm + ghost_m) / carriers.len() as f32;
            }
            let settings = if dynamic {
                // (as heavy as the cage's own point under it: struck, the panel and it are the
                // mass the cage's point is, its panels' and its own)
                BodySettings::new_dynamic()
                    .mass(ghost_m)
                    .gravity_factor(0.0)
                    .linear_damping(0.0)
                    .angular_damping(0.0)
            } else {
                BodySettings::new_kinematic()
            };
            let Ok(ghost) = self.world.create_body(
                // (kinematic, a speck: queries that take every layer, rays and casts, never meet it;
                // the spring mode's frame its panel's size, for Jolt's lever check on its hinge)
                &if dynamic {
                    Shape::new_box(half.max(Vec3::splat(0.05)).into()).expect("a box")
                } else {
                    Shape::new_sphere(0.005).expect("a speck")
                },
                &settings
                    .position(v3(if dynamic { pp } else { cp }))
                    .rotation(pr.into())
                    // (on the rotor's layer, which meets nothing in Jolt; not a sensor: Jolt never
                    // lets a sensor sleep, and its car would never sleep with it, D-168)
                    .object_layer(vehicle::BLADE)
                    .allow_sleeping(true),
            ) else {
                continue;
            };
            if !self.vehs[slot].built.panels[k].rebase(&mut self.world, ghost) {
                let _ = self.world.remove_body(ghost);
                continue;
            }
            // (it bears on its frame: pushed in, it presses on the cage, not on its weld or latch;
            // its outward way its thinnest, away from the car's middle, in its frame's frame,
            // which is its own as built)
            if std::env::var_os("PLAY_CAGE_NO_BEAR").is_none() {
                let h = half;
                let axis = if h.x <= h.y && h.x <= h.z {
                    Vec3::X
                } else if h.y <= h.z {
                    Vec3::Y
                } else {
                    Vec3::Z
                };
                let away = cr.inverse() * (pp - cp);
                let way = cr.inverse() * (pr * axis);
                let out = if way.dot(away) >= 0.0 { axis } else { -axis };
                self.vehs[slot].built.panels[k].bears = Some(out);
                // (the roof both ways, D-202 step two, round nine: pushed out by those inside, it
                // presses on its rails as one pushed in does; a hand's pry, D-196, makes its seam a
                // latch and turns this off, `peel`, so the pried roof still lets go)
                if self.vehs[slot].built.panels[k].id == "roof"
                    && std::env::var("PLAY_CAGE_ROOF_BOTH").as_deref() != Ok("0")
                {
                    self.vehs[slot].built.panels[k].bears_both = true;
                }
            }
            // (it and what rides on it on the cabin's layer: people, zombies and loose things meet
            // them, other vehicles and the static world meet the cage)
            // (and in its table's `CAGED`: whoever sits in the car meets them, D-202 step two,
            // round eight)
            let caged = CollisionGroup::new(
                self.vehs[slot].built.collision.table(),
                self.vehs[slot].group,
                vehicle::CAGED,
            )
            .ok();
            for &j in &group {
                let b = self.vehs[slot].built.panels[j].body;
                if let Ok(mut b) = self.world.body_mut(b) {
                    let _ = b.set_object_layer(vehicle::CABIN);
                    if let Some(c) = caged.as_ref() {
                        let _ = b.set_collision_group(c);
                    }
                }
            }
            // (the spring mode: a kinematic body where the frame should be, the frame sprung to
            // it along each way and held to it in turn)
            let (mut target, mut spring) = (None, None);
            if dynamic {
                use oxijolt::{SixDofAxis, SixDofConstraintAxis as A, SixDofConstraintSettings};
                let t = self.world.create_body(
                    &Shape::new_sphere(0.05).expect("a sphere"),
                    &BodySettings::new_kinematic()
                        .position(v3(pp))
                        .rotation(pr.into())
                        .object_layer(vehicle::BLADE)
                        .allow_sleeping(true),
                );
                if let Ok(t) = t {
                    let sp = oxijolt::SpringSettings::StiffnessAndDamping {
                        stiffness: env_num("PLAY_CAGE_K", SPRING_K),
                        damping: env_num("PLAY_CAGE_C", SPRING_C),
                    };
                    let mut j = SixDofConstraintSettings::new(
                        v3(pp),
                        (pr * Vec3::X).into(),
                        (pr * Vec3::Y).into(),
                    );
                    for a in [A::TranslationX, A::TranslationY, A::TranslationZ] {
                        j = j.axis(a, SixDofAxis::Fixed).limits_spring(a, sp);
                    }
                    for a in [A::RotationX, A::RotationY, A::RotationZ] {
                        j = j.axis(a, SixDofAxis::Fixed);
                    }
                    let steps = env_num("PLAY_CAGE_STEPS", 0.0) as u32;
                    if steps > 0 {
                        j = j.solver_steps(steps, 4);
                    }
                    target = Some(t);
                    spring = self.world.create_constraint(t, ghost, &j).ok();
                }
            }
            let mut f = Frame {
                panel: k,
                ghost,
                target,
                spring,
                nodes,
                middle,
                offset: Vec3::ZERO,
                rot0: Quat::IDENTITY,
                mass: if dynamic { ghost_m } else { fm },
                set: (Vec3::ZERO, Vec3::ZERO),
                carried: !carriers.is_empty(),
                began: vec![(Vec3::ZERO, Vec3::ZERO); group.len()],
                loose: vec![false; group.len()],
                group,
            };
            let p = |j: usize| pts[f.nodes[j] as usize];
            let fr = frame3(p(0), p(1), p(2));
            // (a kinematic frame stands inside the floor pan, where nothing reaches it but through the
            // chassis: at its panel's middle, a hand reaching through the doorway or a ray took
            // hold of the speck before the seat; its weld holds the panel where the panel is)
            let at = if dynamic { pp } else { cp };
            f.offset = fr.inverse() * (at - f.origin(&pts));
            f.rot0 = fr.inverse() * pr;
            frames.push(f);
        }
        if frames.is_empty() {
            return false;
        }
        let mut carry = meshcar::Carry::new(&body, &self.world, chassis);
        carry.least = CARRY_LEAST;
        carry.share = env_num("PLAY_CAGE_CARRY", CARRY_SHARE).clamp(0.0, 1.0);
        carry.drag = self.vehs[slot].file.chassis.drag.unwrap_or(0.05);

        // (its chassis carries it from the start: a car made again, a kit fitted, weighs at once
        // what it will)
        meshcar::install(self, slot, &mut carry);
        // (a held point touched weighs as its car, and the touch goes to its chassis, D-202 step
        // two, round nine)
        body.held_mass = self
            .world
            .body(chassis)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(0.0);
        self.cagecars.push(CageCar {
            slot,
            chassis,
            body,
            frames,
            before: None,
            left: moving(&self.world, chassis).map(|c| Moving {
                v: Vec3::ZERO,
                w: Vec3::ZERO,
                ..c
            }),
            carry,
            built,
            seated: Vec::new(),
        });
        true
    }

    /// Vehicle `slot`'s cage gone with it (despawned, or replaced), its frames' bodies out.
    pub(crate) fn remove_cage_car(&mut self, slot: usize) {
        let mut i = 0;
        while i < self.cagecars.len() {
            if self.cagecars[i].slot == slot {
                let c = self.cagecars.remove(i);
                for f in c.frames {
                    if let Some(sp) = f.spring {
                        let _ = self.world.remove_constraint(sp);
                    }
                    if let Some(t) = f.target {
                        let _ = self.world.remove_body(t);
                    }
                    let _ = self.world.remove_body(f.ghost);
                }
            } else {
                i += 1;
            }
        }
    }

    /// Before Jolt's step: each cage carried with its chassis if that was set going or moved
    /// between ticks, its chassis carrying its mass, and each frame posed where its points are
    /// and set moving to where they go through the tick.
    pub(crate) fn cages_before(&mut self) {
        if self.cagecars.is_empty() {
            return;
        }
        self.seat_into_cages();
        // (all asleep: nothing of theirs moves, and what the listener holds stands)
        let awake = self
            .cagecars
            .iter()
            .any(|c| self.world.body(c.chassis).is_ok_and(|b| !b.is_sleeping()));
        if !awake && self.cagecars.iter().all(|c| c.left.is_some()) {
            return;
        }
        // (every vehicle's parts: what the cages' points meet of what moves, and what the cabins'
        // panels do not)
        // (only the vehicles near an awake cage: what nothing near could meet need not be listed)
        let near: Vec<Vec3> = self
            .cagecars
            .iter()
            .filter(|c| self.world.body(c.chassis).is_ok_and(|b| !b.is_sleeping()))
            .filter_map(|c| pose(&self.world, c.chassis).map(|p| p.0))
            .collect();
        let parts: HashSet<BodyId> = self
            .vehs
            .iter()
            .filter(|v| {
                pose(&self.world, v.built.chassis)
                    .is_some_and(|(p, _)| near.iter().any(|q| q.distance_squared(p) < NEAR * NEAR))
            })
            .flat_map(|v| {
                std::iter::once(v.built.chassis).chain(
                    v.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
            })
            .collect();
        let parts = std::sync::Arc::new(parts);
        let mut cabins = HashSet::new();
        for c in self.cagecars.iter_mut() {
            c.body.only = Some(parts.clone());
            for f in &c.frames {
                for (j, &k) in f.group.iter().enumerate() {
                    if !f.loose[j] {
                        cabins.insert(self.vehs[c.slot].built.panels[k].body);
                    }
                }
            }
        }
        if std::env::var_os("PLAY_CAGE_NO_LISTEN").is_none() {
            self.flesh_contacts.set_cabins(cabins, parts);
        }
        for i in 0..self.cagecars.len() {
            let slot = self.cagecars[i].slot;
            let ch = self.cagecars[i].chassis;
            // (asleep with its car, D-168: nothing to do; woken, its car's moves carry it)
            if self.world.body(ch).is_ok_and(|b| b.is_sleeping()) && self.cagecars[i].left.is_some()
            {
                continue;
            }
            self.cagecars[i].before = pose(&self.world, ch);
            let now = moving(&self.world, ch);
            {
                let c = &mut self.cagecars[i];
                if let (Some(was), Some(now)) = (c.left, now)
                    && was != now
                {
                    let turn = now.r * was.r.inverse();
                    for n in c.body.nodes.iter_mut() {
                        let off = n.x - was.p;
                        let own = n.v - (was.v + was.w.cross(off));
                        let x = now.p + turn * off;
                        n.x = x;
                        n.v = now.v + now.w.cross(x - now.p) + turn * own;
                    }
                }
            }
            let mut carry = self.cagecars[i].carry;
            meshcar::install(self, slot, &mut carry);
            carry.begin(&mut self.world, ch);
            self.cagecars[i].carry = carry;
            if self.world.body(ch).is_ok_and(|b| b.is_sleeping()) {
                continue;
            }
            let slot = self.cagecars[i].slot;
            for f in self.cagecars[i].frames.iter_mut() {
                for (j, &k) in f.group.iter().enumerate() {
                    let p = &self.vehs[slot].built.panels[k];
                    // (torn off, it is a loose panel again: back on the panels' layer, meeting the
                    // ground and the cars)
                    let off =
                        p.weld.is_none() || self.vehs[slot].built.panels[f.panel].weld.is_none();
                    if off && !f.loose[j] {
                        f.loose[j] = true;
                        // (and back in its car's `PANELS`: a roof the spider tore off, left in
                        // `CAGED`, fell on the driver held in the seat, threw him, and he left by
                        // the door, out of the spider's reach, D-202 step two, round ten)
                        let panels = CollisionGroup::new(
                            self.vehs[slot].built.collision.table(),
                            self.vehs[slot].group,
                            vehicle::PANELS,
                        );
                        if let Ok(mut b) = self.world.body_mut(p.body) {
                            let _ = b.set_object_layer(vehicle::PANEL);
                            if let Ok(g) = panels.as_ref() {
                                let _ = b.set_collision_group(g);
                            }
                        }
                    }
                }
            }
            for f in &self.cagecars[i].frames {
                for (j, &k) in f.group.iter().enumerate() {
                    let v = f.began[j];
                    let swings = matches!(
                        self.vehs[slot].built.panels[f.panel].weld,
                        Some(vehicle::Mount::Hinge(_))
                    );
                    let p = &mut self.vehs[slot].built.panels[k];
                    // (carried along by its frame while welded or latched; swinging on its hinge,
                    // its own)
                    p.carried = (!f.loose[j] && !swings).then_some(v);
                }
            }
            let still = self.world.body(ch).is_ok_and(|b| {
                Vec3::from(b.linear_velocity()).length() < STILL
                    && Vec3::from(b.angular_velocity()).length() < STILL
            });
            let c = &mut self.cagecars[i];
            let x0: Vec<Vec3> = c.body.nodes.iter().map(|n| n.x).collect();
            let x1: Vec<Vec3> = c.body.nodes.iter().map(|n| n.x + n.v * DT).collect();
            for f in c.frames.iter_mut() {
                let (p0, r0) = f.pose(&x0);
                let (p1, r1) = f.pose(&x1);
                f.set = speeds(&self.world, f.ghost);
                let Ok(mut g) = self.world.body_mut(f.target.unwrap_or(f.ghost)) else {
                    continue;
                };
                // (its car still and it where its points are, it is left at rest and lets its panel
                // sleep, D-168: set each tick, or moved by its points' tremble, it kept its panel
                // awake and so its car)
                let (gp, gr) = (Vec3::from(g.position()), Quat::from(g.rotation()));
                let off = gp.distance(p0) > OFF || gr.angle_between(r0) > OFF;
                if still && !off {
                    if g.motion_type() == MotionType::Kinematic {
                        let _ = g.set_linear_velocity(oxijolt::Vec3::ZERO);
                        let _ = g.set_angular_velocity(oxijolt::Vec3::ZERO);
                    }
                    continue;
                }
                // (its car still and it off its points: set on them, not woken, not set moving: woken
                // each time its points' last tremble took it past `OFF`, a car left after braking
                // never slept)
                if still {
                    let _ = g.set_position_and_rotation(
                        v3(p0),
                        r0.into(),
                        oxijolt::Activation::DontActivate,
                    );
                    if g.motion_type() == MotionType::Kinematic {
                        let _ = g.set_linear_velocity(oxijolt::Vec3::ZERO);
                        let _ = g.set_angular_velocity(oxijolt::Vec3::ZERO);
                    }
                    continue;
                }
                // (moving, a frame its roof swings on is moved from where it is to where its
                // points will be, never set there: set each tick on its points and moved on by
                // their speeds, a panel hinged to it was carried by speeds it never kept, and a
                // pried roof on its hinge turned down onto the one prying it at 4°/s against its
                // motor, D-202 step two, round nine; only far off, a car set somewhere new, is it
                // set)
                // (`PLAY_CAGE_FRAMES=set`: set on its points whenever off them, as before, a measure;
                // a frame whose panel is welded or latched to it is still set: moved there instead,
                // its panels were yanked to it and tore, a sedan into the spider lost both doors
                // and its glass)
                // (the roof folded back on its hinge, D-196; every other frame set as before:
                // doors swung on theirs moved so too, the monster truck no longer went over a
                // parked sedan upright)
                let swings = matches!(
                    self.vehs[slot].built.panels[f.panel].weld,
                    Some(vehicle::Mount::Hinge(_))
                ) && self.vehs[slot].built.panels[f.panel].id == "roof";
                let far = if frames_set() || !swings {
                    off
                } else {
                    gp.distance(p0) > FAR || gr.angle_between(r0) > FAR
                };
                if far {
                    let _ = g.set_position_and_rotation(
                        v3(p0),
                        r0.into(),
                        oxijolt::Activation::Activate,
                    );
                }
                if g.motion_type() == MotionType::Kinematic {
                    let _ = g.move_kinematic(v3(p1), r1.into(), DT);
                }
            }
        }
    }

    /// After Jolt's step, before the beams' step: what each cabin panel's mount pushed on its
    /// frame, as forces on the frame's points through the cage's step; the cage's host its
    /// chassis's path through the step. The awake cages, by index.
    pub(crate) fn cages_prepare(&mut self) -> Vec<usize> {
        let mut awake = Vec::new();
        for i in 0..self.cagecars.len() {
            let slot = self.cagecars[i].slot;
            let ch = self.cagecars[i].chassis;
            let (Some((p0, r0)), Some((p1, r1))) = (self.cagecars[i].before, pose(&self.world, ch))
            else {
                continue;
            };
            if self.world.body(ch).is_ok_and(|b| b.is_sleeping()) {
                // (its car fallen asleep: its cabin's panels and frames, islands of their own in
                // Jolt, put to sleep with it, or the sleep rule found a part of it awake and woke it
                // whole every tick, D-168; one moving, struck on a car asleep, wakes the car, for
                // the panel no longer hangs on the chassis and nothing else in Jolt would)
                let mut struck = false;
                let mut calm = Vec::new();
                for f in &self.cagecars[i].frames {
                    calm.push(f.ghost);
                    for &k in &f.group {
                        let p = &self.vehs[slot].built.panels[k];
                        if p.weld.is_none() {
                            continue;
                        }
                        let Ok(b) = self.world.body(p.body) else {
                            continue;
                        };
                        if !b.is_active() {
                            continue;
                        }
                        let (v, w) = (
                            Vec3::from(b.linear_velocity()),
                            Vec3::from(b.angular_velocity()),
                        );
                        if v.length() > WOKEN || w.length() > WOKEN {
                            struck = true;
                        } else {
                            calm.push(p.body);
                        }
                    }
                }
                if struck {
                    if let Ok(mut b) = self.world.body_mut(ch) {
                        b.activate();
                    }
                } else {
                    for b in calm {
                        if let Ok(mut b) = self.world.body_mut(b)
                            && b.is_active()
                        {
                            let _ = b.deactivate();
                        }
                    }
                }
                continue;
            }
            let pts: Vec<Vec3> = self.cagecars[i].body.nodes.iter().map(|n| n.x).collect();
            let drag = self.vehs[slot].file.chassis.drag.unwrap_or(0.05);
            let mut pulls = Vec::new();
            for f in &self.cagecars[i].frames {
                let p = &self.vehs[slot].built.panels[f.panel];
                let Some((gp, gr)) = pose(&self.world, f.ghost) else {
                    continue;
                };
                let at = gp;
                let _ = gr;
                // what its mount pushed on its frame
                let (mut imp, mut turn) = match mode() {
                    Mode::Kinematic => match p.weld {
                        Some(vehicle::Mount::Weld(c)) => match self.world.constraint(c) {
                            Ok(c) => {
                                let l = -Vec3::from(c.total_lambda_position());
                                let x = pose(&self.world, p.body).map_or(gp, |q| q.0);
                                (l, (x - at).cross(l) - Vec3::from(c.total_lambda_rotation()))
                            }
                            Err(_) => continue,
                        },
                        Some(vehicle::Mount::Hinge(c)) => match self.world.constraint(c) {
                            Ok(c) => {
                                let l = -Vec3::from(c.total_lambda_position());
                                let x = p.latch_line(&self.world).map_or(gp, |l| l.0);
                                (l, (x - at).cross(l))
                            }
                            Err(_) => continue,
                        },
                        _ => continue,
                    },
                    Mode::Spring => {
                        // (what the spring pulled on its kinematic end, and the frame's own going
                        // with it carried as its panels' is, below)
                        let (Some(sp), Some(t)) = (f.spring, f.target) else {
                            continue;
                        };
                        let Ok(c) = self.world.constraint(sp) else {
                            continue;
                        };
                        let tr = pose(&self.world, t).map_or(Quat::IDENTITY, |q| q.1);
                        let l = -(tr * Vec3::from(c.total_lambda_position()));
                        let r = -Vec3::from(c.total_lambda_rotation());
                        let (v, w) = speeds(&self.world, f.ghost);
                        if std::env::var_os("PLAY_CAGE_TRACE").is_some() && p.id == "door_l" {
                            eprintln!(
                                "CAGESPRING {} | spring {:.2} {:.2} {:.2} | cs {:?}",
                                self.tick,
                                l.x,
                                l.y,
                                l.z,
                                c.total_lambda_position()
                            );
                        }
                        (
                            l + f.mass * (v - f.set.0),
                            r + spun(&self.world, f.ghost, w - f.set.1),
                        )
                    }
                };
                // less what the cage's points carry of its panels: their weight, and their going
                // with it (what is left is what struck them; handed whole, a 24 kg door on its
                // 11 kg point rang a tick late and grew)
                // (a door swinging on its hinge is not carried along by its frame: its going is its
                // own, and what its hinge's stop holds of it is not read here; counted as carried, a
                // door swung out to its stop was handed to the cage as a blow and the cage rang on
                // it until it threw its driver from the seat)
                let swings = matches!(p.weld, Some(vehicle::Mount::Hinge(_)));
                if f.carried && !swings {
                    for (j, &k) in f.group.iter().enumerate() {
                        let q = &self.vehs[slot].built.panels[k];
                        if q.weld.is_none() {
                            continue;
                        }
                        let m = q.mass_of(&self.world);
                        let x = pose(&self.world, q.body).map_or(at, |q| q.0);
                        let (v, w) = speeds(&self.world, q.body);
                        let (v0, w0) = f.began[j];
                        // (and its own damping in Jolt, which its chassis damps again as it carries
                        // its mass: counted twice, the sedan's top fell 4 mph)
                        let dp =
                            m * (v - v0) - m * Vec3::new(0.0, -9.81, 0.0) * DT + m * v * drag * DT;
                        imp += dp;
                        turn += (x - at).cross(dp) + spun(&self.world, q.body, w - w0);
                    }
                }
                if std::env::var("PLAY_CAGE_TRACE").is_ok_and(|v| v == p.id) {
                    let m = f.middle.map_or(Vec3::ZERO, |m| pts[m as usize]);
                    let (cp, cr) = pose(&self.world, ch).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                    let ml = cr.inverse() * (m - cp);
                    let dl =
                        pose(&self.world, p.body).map_or(Vec3::ZERO, |q| cr.inverse() * (q.0 - cp));
                    let gl = cr.inverse() * (gp - cp);
                    eprintln!(
                        "CAGETRACE {} | push {:.0} N·s ({:.0},{:.0},{:.0}) | mount {} | middle x {:.3} | door x {:.3} | frame x {:.3}",
                        self.tick,
                        imp.length(),
                        imp.x,
                        imp.y,
                        imp.z,
                        match p.weld {
                            Some(vehicle::Mount::Weld(_)) if p.latch.is_some() => "latched",
                            Some(vehicle::Mount::Weld(_)) => "weld",
                            Some(vehicle::Mount::Hinge(_)) => "hinge",
                            None => "off",
                            _ => "other",
                        },
                        ml.x,
                        dl.x,
                        gl.x
                    );
                }
                if imp.is_finite() && turn.is_finite() {
                    f.spread(&pts, imp, at, turn, &mut pulls);
                }
            }
            let c = &mut self.cagecars[i];
            c.body.pulls = pulls;
            // (its panels' speeds as this step left them: the next step's start, so what pushes
            // them between steps, a hand's pull, a blow's impulse, counts as what met them; taken
            // as the next step began, a hand prying at the roof was never felt by its seam)
            for f in c.frames.iter_mut() {
                for (j, &k) in f.group.iter().enumerate() {
                    f.began[j] = speeds(&self.world, self.vehs[slot].built.panels[k].body);
                }
            }
            let ignore: Vec<BodyId> = std::iter::once(ch)
                .chain(self.vehs[slot].built.panels.iter().map(|p| p.body))
                .chain(self.vehs[slot].seat.as_ref().map(|s| s.body))
                .collect();
            c.body.host = Some(gmat::beam::Host {
                p: p0,
                r: r0,
                v: (p1 - p0) / DT,
                w: (r1 * r0.inverse()).to_scaled_axis() / DT,
            });
            c.body.ignore = ignore;
            c.body.anchor_imp = Vec3::ZERO;
            c.body.anchor_turn = Vec3::ZERO;
            c.body.anchor_turn_p = Vec3::ZERO;
            awake.push(i);
        }
        awake
    }

    /// After the beams' step: what each awake cage pushed on its feet handed to its chassis.
    pub(crate) fn cages_finish(&mut self, awake: Vec<usize>) {
        for i in awake {
            let c = &self.cagecars[i];
            let host = c.body.host.expect("a host");
            c.carry.hand(&mut self.world, c.chassis, &c.body, host);
            self.cagecars[i].left = moving(&self.world, self.cagecars[i].chassis);
            // (its points' tremble against its chassis damped away: slower than `QUIET_SPEED`
            // against it, a point keeps `1 - QUIET_SHARE` of that a tick. Undamped, its stiff beams
            // rang at about 48 Hz, above what a tick can follow, and the frames posed from them
            // shook a door hung open on its hinge at 16 rad/s; faster, it is a crash's give and
            // left alone)
            // (against the chassis's own motion about its centre of mass, where its speed is: about
            // its body's place, a turning car's points were dragged toward a motion it did not
            // have, 0.24 m/s at the muscle car's held turn, and the cage, handing that on, turned it)
            let com = self
                .world
                .body(self.cagecars[i].chassis)
                .ok()
                .map(|b| Vec3::from(b.center_of_mass()));
            if let (Some(m), Some(com)) = (self.cagecars[i].left, com) {
                let held: Vec<u32> = self.cagecars[i]
                    .body
                    .anchors
                    .iter()
                    .map(|a| a.node)
                    .collect();
                // (a dashpot between each point and its chassis: taken from the points alone, it
                // was a drag on the car, the hatch's top 72.8 mph against 77.2, and a turn on it,
                // the muscle car spun; what a point lost handed to its chassis, a car standing
                // with its driver in crept forward, 0.1 m/s and gaining, its points' damped speed
                // and the chassis's carrying the same mass feeding each other. Now the push the
                // points lose is taken back off them as the whole cage's going, so none passes to
                // the chassis, and the turn they lose is handed to it: kept within the cage too,
                // the cage rocked on its feet and the hatch's open door would not let its
                // passenger in)
                let nodes = &mut self.cagecars[i].body.nodes;
                let mut dvs: Vec<(usize, Vec3)> = Vec::new();
                for (k, n) in nodes.iter().enumerate() {
                    if held.contains(&(k as u32)) {
                        continue;
                    }
                    let rel = n.v - (m.v + m.w.cross(n.x - com));
                    if rel.length() < QUIET_SPEED {
                        dvs.push((k, rel * quiet_share()));
                    }
                }
                let mode = quiet_mode();
                if mode == Quiet::Turn {
                    // (what they lose less its push spread over them by mass: its turn, about
                    // the chassis's centre of mass, handed)
                    let (mut mass, mut push) = (0.0f32, Vec3::ZERO);
                    for &(k, dv) in &dvs {
                        mass += nodes[k].m;
                        push += dv * nodes[k].m;
                    }
                    let u = if mass > 0.0 { push / mass } else { Vec3::ZERO };
                    let mut turn = Vec3::ZERO;
                    for &(k, dv) in &dvs {
                        let n = &mut nodes[k];
                        let d = dv - u;
                        n.v -= d;
                        turn += (n.x - com).cross(d * n.m);
                    }
                    if turn.length() >= CARRY_LEAST
                        && turn.is_finite()
                        && let Ok(mut b) = self.world.body_mut(self.cagecars[i].chassis)
                    {
                        let _ = b.add_angular_impulse(turn.into());
                    }
                } else if mode == Quiet::Handed {
                    let (mut imp, mut turn) = (Vec3::ZERO, Vec3::ZERO);
                    for &(k, dv) in &dvs {
                        let n = &mut nodes[k];
                        n.v -= dv;
                        imp += dv * n.m;
                        turn += (n.x - com).cross(dv * n.m);
                    }
                    if (imp.length() >= CARRY_LEAST || turn.length() >= CARRY_LEAST)
                        && imp.is_finite()
                        && turn.is_finite()
                        && let Ok(mut b) = self.world.body_mut(self.cagecars[i].chassis)
                    {
                        let _ = b.add_impulse(imp.into());
                        let _ = b.add_angular_impulse(turn.into());
                    }
                } else {
                    // (the damped points' whole motion in what they lose: its push and turn about
                    // their middle, given back to them as one body's)
                    let (mut mass, mut mid) = (0.0f32, Vec3::ZERO);
                    for &(k, _) in &dvs {
                        mass += nodes[k].m;
                        mid += nodes[k].x * nodes[k].m;
                    }
                    if mass > 0.0 {
                        mid /= mass;
                        let (mut p, mut l) = (Vec3::ZERO, Vec3::ZERO);
                        let mut inertia = glam::Mat3::from_diagonal(Vec3::splat(1e-4));
                        for &(k, dv) in &dvs {
                            let (x, mk) = (nodes[k].x - mid, nodes[k].m);
                            p += dv * mk;
                            l += x.cross(dv * mk);
                            inertia += (glam::Mat3::from_diagonal(Vec3::splat(x.length_squared()))
                                - glam::Mat3::from_cols(x * x.x, x * x.y, x * x.z))
                                * mk;
                        }
                        let (u, w) = (p / mass, inertia.inverse() * l);
                        for &(k, dv) in &dvs {
                            let n = &mut nodes[k];
                            let rigid = u + w.cross(n.x - mid);
                            let d = dv - rigid;
                            if d.is_finite() {
                                n.v -= d;
                            }
                        }
                    }
                }
            }
        }
    }

    /// What car `slot`'s chassis carries in Jolt of its cage (kg): its mass in Jolt less this is
    /// its own (dark magic's `chassis.mass`).
    pub(crate) fn carried_mass(&self, slot: usize) -> f32 {
        self.cagecars
            .iter()
            .filter(|c| c.slot == slot)
            .map(|c| c.carry.carried())
            .sum()
    }

    /// Those held in the seats of cage cars made to meet the cage's panels (their table's
    /// `SEATED`), each once it is clear of them: sat down, or set back in the seat after being
    /// thrown about, into a cabin the cage has bent in, it was pushed out of the panels at once and
    /// thrown again, out of the car (a spider at the broken back window then never reached the
    /// driver, D-202 step two, round ten). `PLAY_CAGE_SEATED=0`: never, a measure.
    fn seat_into_cages(&mut self) {
        if std::env::var("PLAY_CAGE_SEATED").as_deref() == Ok("0") {
            return;
        }
        let Ok(shape) = Shape::new_box(Vec3::from(DRIVER_HALF).into()) else {
            return;
        };
        for i in 0..self.cagecars.len() {
            let slot = self.cagecars[i].slot;
            let seats: Vec<BodyId> = self.vehs[slot]
                .seat
                .as_ref()
                .map(|s| s.body)
                .into_iter()
                .chain(
                    self.riders
                        .iter()
                        .filter(|r| r.car == crate::seats::Car::Jolt(slot))
                        .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
                )
                .collect();
            self.cagecars[i].seated.retain(|b| seats.contains(b));
            let panels: Vec<BodyId> = self.cagecars[i]
                .frames
                .iter()
                .flat_map(|f| {
                    f.group
                        .iter()
                        .map(|&k| self.vehs[slot].built.panels[k].body)
                })
                .collect();
            for b in seats {
                if self.cagecars[i].seated.contains(&b) {
                    continue;
                }
                let Some((at, rot)) = pose(&self.world, b) else {
                    continue;
                };
                let q = oxijolt::CollideShape::new(&shape, v3(at), rot.into());
                let layers = [vehicle::CABIN];
                let filter = QueryFilter::new().object_layers(&layers);
                let inside = self
                    .world
                    .collide_shape(&q, &filter)
                    .unwrap_or_default()
                    .iter()
                    .any(|h| panels.contains(&h.body) && h.penetration_depth > 0.0);
                if inside {
                    continue;
                }
                let Ok(group) = CollisionGroup::new(
                    self.vehs[slot].built.collision.table(),
                    self.vehs[slot].group,
                    vehicle::SEATED,
                ) else {
                    continue;
                };
                if let Ok(mut body) = self.world.body_mut(b) {
                    let _ = body.set_collision_group(&group);
                }
                self.cagecars[i].seated.push(b);
            }
        }
    }

    /// Car `slot`'s cage, if it has one.
    pub(crate) fn cage_of(&self, slot: usize) -> Option<&CageCar> {
        self.cagecars.iter().find(|c| c.slot == slot)
    }
}

impl CageCar {
    /// Its points in its chassis's frame now.
    pub(crate) fn local(&self, world: &PhysicsWorld) -> Vec<Vec3> {
        let Some((cp, cr)) = pose(world, self.chassis) else {
            return Vec::new();
        };
        let inv = cr.inverse();
        self.body.nodes.iter().map(|n| inv * (n.x - cp)).collect()
    }

    /// The most any free point stands moved from where it was built (m), and which.
    pub(crate) fn most_moved(&self, world: &PhysicsWorld) -> (f32, String) {
        let now = self.local(world);
        let mut best = (0.0, String::new());
        for (i, (a, b)) in now.iter().zip(&self.built).enumerate() {
            if self.body.anchors.iter().any(|an| an.node as usize == i) {
                continue;
            }
            let d = a.distance(*b);
            if d > best.0 {
                let name = self
                    .body
                    .names
                    .iter()
                    .find(|(_, k)| **k as usize == i)
                    .map_or(format!("point {i}"), |(n, _)| n.clone());
                best = (d, name);
            }
        }
        best
    }
}
