//! The mesh car (D-202's addition, a prototype behind a switch; the owner, 2026-11-21: "i'm
//! interested in seeing what the existing sedan model covered exactly into mesh (not a new smooth
//! mesh) would feel like. i would think the inner frame would be strong (large mesh pieces) and
//! the front and rear and doors would have some smaller mesh pieces"; on the lab's sheets: "yes
//! that mesh sedan looks excellent!! right direction for sure").
//!
//! A Jolt car's own panels, the boxes the page draws, cut into a lattice of points (finer on the
//! front, the rear and the doors, coarse on the frame, the pillars, the roof, the glass and the
//! engine), points shared where panels meet, beams along every cell's edges, across its faces and
//! through it, and seams between panels that touch: `gmat::beam`'s points and beams. The Jolt car
//! keeps its chassis and wheels (its drawn panels taken off, `stripped`); the points inside its
//! floor pan and at its sills, the pillars, the roof, the rear rails and the spoiler are held to
//! the chassis (anchors), the engine rides on mounts that yield and let it slide back to a stop,
//! the rest are free, meet the world, and hand back to the chassis what they push. What the page
//! draws is the mesh's own triangles, creased where it is bent.
//!
//! Only behind `PLAY_CRASH_MESH` (the crash demo's sedan) and the softcar lab: no car of the town's
//! is a mesh.

use super::*;
use gmat::beam::{Anchor, BeamBody, Builder, Stuff};

const fn s(k: f32, c: f32, deform: f32, breaks: f32) -> Stuff {
    Stuff {
        k,
        c,
        deform,
        breaks,
    }
}

/// What each kind of panel's beams are made of: spring, damping, the force past which each bends
/// and stays bent, the force past which it breaks. (The frame yields late and breaks later; a
/// front skin panel yields early and keeps its dent and tears at its edges; the rear's structure
/// stiffer than the front's skin, so the car's own stop does not crumple it; the bumpers between.)
pub(crate) mod stuff {
    use super::*;
    pub const FRAME: Stuff = s(6.0e6, 600.0, 60.0e3, 400.0e3);
    pub const ENGINE: Stuff = s(8.0e6, 800.0, 200.0e3, 1.0e6);
    pub const SKIN: Stuff = s(1.5e6, 200.0, 8.0e3, 50.0e3);
    pub const REAR: Stuff = s(3.0e6, 300.0, 25.0e3, 100.0e3);
    pub const BUMPER: Stuff = s(3.0e6, 300.0, 70.0e3, 200.0e3);
    pub const GLASS: Stuff = s(1.5e6, 200.0, 10.0e3, 18.0e3);
    /// (between panels that touch: spot welds, a little weaker than either)
    pub const SEAM: Stuff = s(2.0e6, 250.0, 15.0e3, 60.0e3);
    /// (the engine's mounts: they hold it until the front's crumple reaches it, then give and
    /// let it go back, and tear past their break)
    pub const MOUNT: Stuff = s(6.0e6, 600.0, 60.0e3, 200.0e3);
    /// (the front rails ahead of the floor: the crumple zone, giving before the cabin's frame)
    pub const RAIL: Stuff = s(6.0e6, 600.0, 25.0e3, 150.0e3);
}

/// A fine panel's cell and a coarse one's (m): the front, rear and doors; the frame, pillars,
/// roof, engine and glass.
const FINE: f32 = 0.3;
const COARSE: f32 = 0.6;
/// Its substeps a tick, against the beam cars' 40: its beams softened to what these hold.
const SUBSTEPS: u32 = 20;
/// The least a thin panel's two layers stand apart (m), the inner moved in toward the car's
/// middle (0: as the panel is; tried at 0.12 m, the shell came apart at a 15 mph post).
const LAYERS: f32 = 0.0;
/// A panel thinner than this (m) is drawn by its outer face only.
const THIN: f32 = 0.12;
/// How far back the engine slides before it meets its stop (m): the bulkhead.
const ENGINE_TRAVEL: f32 = 0.25;
/// Its chassis handed the whole of its push a tick late, as it was before `Carry` (to compare).
pub(crate) fn old_hand() -> bool {
    std::env::var_os("PLAY_MESH_OLD_HAND").is_some()
}
/// How many held points each of the engine's points is mounted to: on three, its block swayed on
/// its mounts at rest, yielded them, and the car folded up after a 5 mph tap.
const MOUNTS: f32 = 8.0;

/// Its kind of panel: its beams and its cell, or none (the seats stay Jolt's).
fn grade(id: &str) -> Option<(Stuff, f32)> {
    let starts = |p: &str| id.starts_with(p);
    if starts("seat") {
        return None;
    }
    Some(if id == "frame_front" {
        (stuff::RAIL, COARSE)
    } else if starts("frame") || starts("pillar") || id == "roof" || id == "wing" || starts("fin_")
    {
        (stuff::FRAME, COARSE)
    } else if id == "engine" {
        (stuff::ENGINE, COARSE)
    } else if starts("windscreen") || id == "rear_windscreen" {
        (stuff::GLASS, COARSE)
    } else if id.ends_with("bumper") {
        (stuff::BUMPER, FINE)
    } else if starts("quarter") || starts("trunk") || id == "tail" {
        (stuff::REAR, FINE)
    } else {
        (stuff::SKIN, FINE)
    })
}

/// Held to the chassis outright: the cabin's ring, the rear rails and the spoiler.
fn held_panel(id: &str) -> bool {
    id == "roof"
        || id == "frame_rear"
        || id == "wing"
        || id.starts_with("pillar")
        || id.starts_with("fin_")
}

/// The weaker of two stuffs, beam by beam.
fn weaker(a: Stuff, b: Stuff) -> Stuff {
    s(
        a.k.min(b.k),
        a.c.min(b.c),
        a.deform.min(b.deform),
        a.breaks.min(b.breaks),
    )
}

/// The file the Jolt car under a mesh is made from: `f` with its drawn panels taken off (the mesh
/// is them; its points carry their mass).
pub(crate) fn stripped(mut f: VehicleFile) -> VehicleFile {
    f.panels.retain(|p| grade(&p.id).is_none());
    f
}

/// The mesh of `file`'s panels on the Jolt car whose chassis is `chassis`, where it stands;
/// `scale` times every beam's yield and break.
pub(crate) fn build(
    world: &PhysicsWorld,
    chassis: BodyId,
    file: &VehicleFile,
    scale: f32,
) -> BeamBody {
    let num = |k: &str, or: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(or)
    };
    let (cp, cr) = pose(world, chassis).expect("a chassis");
    let floor = Vec3::from(file.chassis.size) / 2.0 + Vec3::new(0.05, 0.05, 0.02);
    // the points, in the car's frame: shared within 3 cm where panels meet
    let mut pts: Vec<Vec3> = Vec::new();
    let mut mass: Vec<f32> = Vec::new();
    let mut owner: Vec<Vec<usize>> = Vec::new();
    let point = |p: Vec3, panel: usize, pts: &mut Vec<Vec3>, owner: &mut Vec<Vec<usize>>| {
        if let Some(i) = pts.iter().position(|q| q.distance(p) < 0.03) {
            if !owner[i].contains(&panel) {
                owner[i].push(panel);
            }
            return i;
        }
        pts.push(p);
        owner.push(vec![panel]);
        pts.len() - 1
    };
    struct Cut {
        stuff: Stuff,
        colour: String,
        n: [usize; 3],
        idx: Vec<usize>,
        /// Its thin axis and which of its two faces is outward, if it is thin.
        thin: Option<(usize, usize)>,
    }
    let mut cuts: Vec<Cut> = Vec::new();
    for (k, p) in file.panels.iter().enumerate() {
        let Some((stuff, h)) = grade(&p.id) else {
            continue;
        };
        let size = Vec3::from(p.size);
        let [tx, ty, tz] = p.tilt.map(f32::to_radians);
        let rot = Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
        let n = [
            ((size.x / h).round() as usize).max(1),
            ((size.y / h).round() as usize).max(1),
            ((size.z / h).round() as usize).max(1),
        ];
        // (a thin panel: its inner layer moved in, `LAYERS`)
        let axis = (0..3).min_by(|&a, &b| size[a].total_cmp(&size[b])).unwrap();
        let layers = num("PLAY_MESH_LAYERS", LAYERS);
        let thin = (size[axis] < THIN && n[axis] == 1).then(|| {
            let mut ax = Vec3::ZERO;
            ax[axis] = 1.0;
            let out = rot * ax;
            // (outward: away from the car's middle, lifted a little so a floor-level panel's
            // outward is down)
            let side = if (Vec3::from(p.at) - Vec3::new(0.0, 0.05, 0.0)).dot(out) >= 0.0 {
                1
            } else {
                0
            };
            (axis, side)
        });
        let mut idx = Vec::new();
        for i in 0..=n[0] {
            for j in 0..=n[1] {
                for l in 0..=n[2] {
                    let mut f = Vec3::new(
                        i as f32 / n[0] as f32 - 0.5,
                        j as f32 / n[1] as f32 - 0.5,
                        l as f32 / n[2] as f32 - 0.5,
                    ) * size;
                    if let Some((a, side)) = thin.filter(|&(a, _)| layers > size[a]) {
                        let k = [i, j, l][a];
                        let sign = if side == 1 { 1.0 } else { -1.0 };
                        if k != side {
                            // (the inner layer: the outer face less `LAYERS`)
                            f[a] = sign * (size[a] / 2.0 - layers);
                        }
                    }
                    let local = Vec3::from(p.at) + rot * f;
                    idx.push(point(local, k, &mut pts, &mut owner));
                }
            }
        }
        let per = p.mass / idx.len() as f32;
        while mass.len() < pts.len() {
            mass.push(0.0);
        }
        for &i in &idx {
            mass[i] += per;
        }
        cuts.push(Cut {
            stuff,
            colour: p.colour.clone(),
            n,
            idx,
            thin,
        });
    }
    let engine = file.panels.iter().position(|p| p.id == "engine");
    let engine_held = std::env::var_os("PLAY_MESH_ENGINE_HELD").is_some();
    let is_engine = |i: usize| !engine_held && engine.is_some_and(|e| owner[i] == [e]);
    let held = |i: usize| {
        (!is_engine(i) && pts[i].abs().cmple(floor).all())
            || owner[i].iter().all(|&k| held_panel(&file.panels[k].id))
    };
    // the builder: held points light and not meeting the world, the rest meeting it
    let mut b = Builder::new();
    let mut anchors = Vec::new();
    for (i, p) in pts.iter().enumerate() {
        let w = cp + cr * *p;
        let h = held(i);
        b.node(
            &format!("p{i}"),
            w.into(),
            if h { 5.0 } else { mass[i].max(1.0) },
            if h { 0.0 } else { 0.04 },
        );
        if h {
            anchors.push(Anchor {
                node: i as u32,
                local: *p,
            });
        }
    }
    // each panel's cells: their edges, the diagonals of their faces and through them
    let mut made = std::collections::HashSet::new();
    let beam = |b: &mut Builder,
                a: usize,
                c: usize,
                st: Stuff,
                made: &mut std::collections::HashSet<(usize, usize)>| {
        if a == c {
            return;
        }
        let key = (a.min(c), a.max(c));
        if made.insert(key) && !(held(a) && held(c)) {
            b.beam(a as u32, c as u32, st);
        }
    };
    for cut in &cuts {
        let [nx, ny, nz] = cut.n;
        let at = |i: usize, j: usize, l: usize| cut.idx[(i * (ny + 1) + j) * (nz + 1) + l];
        for i in 0..nx {
            for j in 0..ny {
                for l in 0..nz {
                    let c: Vec<usize> = (0..8)
                        .map(|q| at(i + (q & 1), j + ((q >> 1) & 1), l + ((q >> 2) & 1)))
                        .collect();
                    for a in 0..8 {
                        for z in (a + 1)..8 {
                            beam(&mut b, c[a], c[z], cut.stuff, &mut made);
                        }
                    }
                }
            }
        }
        // its faces, drawn: two triangles a cell's face; a thin panel only its outer face; not
        // the engine, under the bonnet (the bonnet folding over it, with nothing of its own
        // keeping its points off the engine's, showed the engine through it: the dark patch)
        if cut.stuff.k == stuff::ENGINE.k && cut.stuff.deform == stuff::ENGINE.deform {
            continue;
        }
        let mut face = |q: [usize; 4]| b.quad(q.map(|i| i as u32), &cut.colour);
        let shows = |axis: usize, side: usize| cut.thin.is_none_or(|(a, s)| a == axis && s == side);
        for i in 0..nx {
            for j in 0..ny {
                if shows(2, 0) {
                    face([
                        at(i, j, 0),
                        at(i + 1, j, 0),
                        at(i + 1, j + 1, 0),
                        at(i, j + 1, 0),
                    ]);
                }
                if shows(2, 1) {
                    face([
                        at(i, j, nz),
                        at(i, j + 1, nz),
                        at(i + 1, j + 1, nz),
                        at(i + 1, j, nz),
                    ]);
                }
            }
        }
        for i in 0..nx {
            for l in 0..nz {
                if shows(1, 0) {
                    face([
                        at(i, 0, l),
                        at(i, 0, l + 1),
                        at(i + 1, 0, l + 1),
                        at(i + 1, 0, l),
                    ]);
                }
                if shows(1, 1) {
                    face([
                        at(i, ny, l),
                        at(i + 1, ny, l),
                        at(i + 1, ny, l + 1),
                        at(i, ny, l + 1),
                    ]);
                }
            }
        }
        for j in 0..ny {
            for l in 0..nz {
                if shows(0, 0) {
                    face([
                        at(0, j, l),
                        at(0, j + 1, l),
                        at(0, j + 1, l + 1),
                        at(0, j, l + 1),
                    ]);
                }
                if shows(0, 1) {
                    face([
                        at(nx, j, l),
                        at(nx, j, l + 1),
                        at(nx, j + 1, l + 1),
                        at(nx, j + 1, l),
                    ]);
                }
            }
        }
    }
    // seams: points of different panels within 12 cm of each other (not the engine's: it rides
    // on its mounts)
    let stuff_of = |i: usize| {
        owner[i]
            .iter()
            .filter_map(|&k| grade(&file.panels[k].id).map(|g| g.0))
            .reduce(weaker)
            .unwrap_or(stuff::SEAM)
    };
    for a in 0..pts.len() {
        for c in (a + 1)..pts.len() {
            if is_engine(a) || is_engine(c) {
                continue;
            }
            if pts[a].distance(pts[c]) < 0.12 && !owner[a].iter().any(|k| owner[c].contains(k)) {
                let st = weaker(weaker(stuff_of(a), stuff_of(c)), stuff::SEAM);
                beam(&mut b, a, c, st, &mut made);
            }
        }
    }
    // the engine on its mounts: each of its points to the `MOUNTS` held points nearest it, which
    // give and let it go back; and to the nearest held point behind it a stop, `ENGINE_TRAVEL`
    let held_idx: Vec<usize> = (0..pts.len()).filter(|&i| held(i)).collect();
    for e in (0..pts.len()).filter(|&i| is_engine(i)) {
        let mut near = held_idx.clone();
        near.sort_by(|&a, &c| pts[a].distance(pts[e]).total_cmp(&pts[c].distance(pts[e])));
        for &h in near.iter().take(num("PLAY_MESH_MOUNTS", MOUNTS) as usize) {
            beam(&mut b, e, h, stuff::MOUNT, &mut made);
        }
        if std::env::var_os("PLAY_MESH_NO_STOP").is_none()
            && let Some(&h) = near.iter().find(|&&h| pts[h].z < pts[e].z - 0.3)
        {
            b.spring(e as u32, h as u32, 2.0e3, 0.0, 0.0, ENGINE_TRAVEL, 0.5);
        }
    }
    // (its frame: four held points, the floor's corners as near as there are)
    let corner = |sx: f32, sz: f32| {
        let want = Vec3::new(sx * floor.x, 0.0, sz * floor.z);
        anchors
            .iter()
            .min_by(|a, c| a.local.distance(want).total_cmp(&c.local.distance(want)))
            .map(|a| format!("p{}", a.node))
            .expect("held points")
    };
    let frame = [
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
        corner(1.0, -1.0),
        corner(-1.0, -1.0),
    ];
    let drive = gmat::beam::jeep4(Vec3::ZERO, 0.0).drive.clone();
    let mut body = b.build(
        [&frame[0], &frame[1], &frame[2], &frame[3]],
        drive,
        Vec3::ZERO,
        0.0,
    );
    for bm in body.beams.iter_mut() {
        bm.deform *= scale;
        bm.breaks *= scale;
    }
    body.still_air = true;
    body.damping = 0.05;
    body.substeps = std::env::var("PLAY_MESH_SUB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(SUBSTEPS);
    body.govern_yield = true;
    body.govern(DT);
    body.no_self_pinch();
    body.anchors = anchors;
    body
}

/// A mesh on a car of the world's.
pub(crate) struct MeshCar {
    pub slot: usize,
    pub body: BeamBody,
    /// What the page draws it as.
    pub obj: usize,
    before: Option<(Vec3, Quat)>,
    /// Its chassis as `meshes_after` left it (place, turn, speed, spin).
    left: Option<Moving>,
    carry: Carry,
}

/// How a mesh's chassis carries it (D-202's addition, 2026-11-22). The chassis is given the free
/// points' mass, and their inertia about its centre of mass as built, in Jolt; each tick it is
/// handed only what its mesh pushed beyond that: what it met, and its own give. (Handed the whole
/// of its mesh's push a tick late, a mesh with more inertia than its chassis, 1,830 kg·m² to the
/// sedan's 850 about the up and 1,680 to 700 about the axle line, rang on it and grew: the car
/// wound round, 9° and 1.3 m aside over the crash demo's 20 m run-up, and pitched.)
#[derive(Clone, Copy, Debug)]
pub(crate) struct Carry {
    /// The free points' mass (kg) and their inertia along the chassis's axes about its centre of
    /// mass (kg·m²).
    mass: f32,
    inertia: Vec3,
    installed: bool,
    /// The least push it hands (N·s, and N·m·s turning): 0 for a mesh, more for a cage.
    pub(crate) least: f32,
    /// The share of the free points' mass and inertia given the chassis in Jolt (1: all, rigidly);
    /// the rest reaches it only through its held points, a tick late (a compliant carry, D-202
    /// step two's measure).
    pub(crate) share: f32,
    /// Its chassis's linear damping in Jolt (1/s): what the share it does not carry would have been
    /// damped by there is taken off it by hand (left out, the police car's top was 117 mph against
    /// plain's 98).
    pub(crate) drag: f32,
    /// The chassis's centre of mass, turn, speed and spin as the tick began.
    start: Option<(Vec3, Quat, Vec3, Vec3)>,
    /// Mass (kg) of the carried points' own that the car already weighed in its chassis, taken
    /// off the chassis as it is installed, with its share of the chassis's inertia: a cage's bare
    /// points, which are its body's frame, not mass added to it (`bare_points`); none for a mesh.
    bare: f32,
}

impl Carry {
    pub(crate) fn new(body: &BeamBody, world: &PhysicsWorld, chassis: BodyId) -> Carry {
        let held: std::collections::HashSet<u32> = body.anchors.iter().map(|a| a.node).collect();
        let (com, r) = world
            .body(chassis)
            .map(|b| (Vec3::from(b.center_of_mass()), Quat::from(b.rotation())))
            .unwrap_or((Vec3::ZERO, Quat::IDENTITY));
        let inv = r.inverse();
        let (mut mass, mut inertia) = (0.0, Vec3::ZERO);
        for (i, n) in body.nodes.iter().enumerate() {
            if held.contains(&(i as u32)) {
                continue;
            }
            let l = inv * (n.x - com);
            mass += n.m;
            inertia += n.m
                * Vec3::new(
                    l.y * l.y + l.z * l.z,
                    l.x * l.x + l.z * l.z,
                    l.x * l.x + l.y * l.y,
                );
        }
        Carry {
            mass,
            inertia,
            installed: false,
            least: 0.0,
            share: 1.0,
            drag: 0.0,
            start: None,
            bare: 0.0,
        }
    }

    /// Its free points' own mass, `each` kg a point, counted as the chassis's already (a cabin
    /// cage's: carried on top of the chassis, its 16 points' 32 kg sat the sedan and the police car
    /// 2.5 mm lower than plain, softcar2-on), taken off the chassis when installed.
    pub(crate) fn bare_points(&mut self, body: &BeamBody, each: f32) {
        let held: std::collections::HashSet<u32> = body.anchors.iter().map(|a| a.node).collect();
        let free = (0..body.nodes.len() as u32)
            .filter(|i| !held.contains(i))
            .count();
        self.bare = each * free as f32;
    }

    /// The mass it gives its chassis in Jolt (kg), once installed.
    pub(crate) fn carried(&self) -> f32 {
        if self.installed {
            self.mass * self.share - self.bare
        } else {
            0.0
        }
    }

    /// Before Jolt's step: the chassis given its mesh's mass (once), and where it starts.
    /// Before Jolt's step: where the chassis starts.
    pub(crate) fn begin(&mut self, world: &mut PhysicsWorld, chassis: BodyId) {
        self.start = world.body(chassis).ok().map(|b| {
            (
                Vec3::from(b.center_of_mass()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            )
        });
    }

    /// After the mesh's step on `host`: the chassis handed what its mesh pushed on its held points
    /// (`anchor_imp`, `anchor_turn_p`) less what Jolt did for it as carried: its weight, and its
    /// mass and inertia going with the chassis.
    pub(crate) fn hand(
        &self,
        world: &mut PhysicsWorld,
        chassis: BodyId,
        body: &BeamBody,
        host: gmat::beam::Host,
    ) {
        let Some((c0, r0, v0, w0)) = self.start else {
            return;
        };
        let Ok(mut b) = world.body_mut(chassis) else {
            return;
        };
        let (c1, r1, v1, w1) = (
            Vec3::from(b.center_of_mass()),
            Quat::from(b.rotation()),
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        let p0 = host.p;
        let m = self.mass * self.share;
        let inertia = self.inertia * self.share;
        let weight = Vec3::new(0.0, -9.81, 0.0) * m * DT;
        let spun = |r: Quat, w: Vec3| r * (inertia * (r.inverse() * w));
        // (the share it does not carry damped as Jolt damps the chassis, at its centre of mass)
        let damped = -(self.mass - m) * self.drag * v1 * DT;
        let imp = body.anchor_imp - weight + m * (v1 - v0) + damped;
        let turn = body.anchor_turn_p + spun(r1, w1) - spun(r0, w0) + (c1 - p0).cross(m * v1)
            - (c0 - p0).cross(m * v0)
            - ((c0 + c1) / 2.0 - p0).cross(weight)
            + (c1 - p0).cross(damped);
        // (a push too small to move it is not handed: every impulse wakes a body, and a car at rest
        // whose frame trembles a hair would never sleep, D-168)
        if imp.length() < self.least && (turn - (c1 - p0).cross(imp)).length() < self.least {
            return;
        }
        if imp.is_finite() && turn.is_finite() {
            // (its push at the centre of mass, and its turn about the tick's start less what that
            // push turns about it)
            let _ = b.add_impulse(imp.into());
            let _ = b.add_angular_impulse((turn - (c1 - p0).cross(imp)).into());
        }
    }
}

/// Car `slot`'s chassis given its mesh's mass and inertia (`Carry`), once; its springs kept as
/// they were. (Jolt sets a spring given as a frequency on the mass it moves; carrying the mesh, the
/// springs stiffened two and a half times and the car rode 7 cm high: each is set instead to the
/// stiffness and damping it had on the chassis alone, as today's sedan's are.)
pub(crate) fn install(g: &mut Game, slot: usize, carry: &mut Carry) {
    if carry.installed {
        return;
    }
    carry.installed = true;
    let chassis = g.vehs[slot].built.chassis;
    let Ok(b) = g.world.body(chassis) else {
        return;
    };
    let (Some(m), Some(inv_i), Some(axes)) =
        (b.mass(), b.inverse_inertia_diagonal(), b.inertia_rotation())
    else {
        return;
    };
    // (its principal axes as Jolt keeps them, which may be the chassis's own in another order)
    let axes = glam::Mat3::from_quat(Quat::from(axes));
    let own_inv =
        axes * glam::Mat3::from_diagonal(Vec3::new(inv_i.x, inv_i.y, inv_i.z)) * axes.transpose();
    // (`PLAY_SPRING_COM=1`, tests only, a measure: the arm about the centre of mass as before
    // cagesettle, so a test can be run as on staging d39e792d; teartwo, D-208's fourth addition)
    let com_local = if cfg!(test) && std::env::var("PLAY_SPRING_COM").is_ok_and(|v| v == "1") {
        Some(
            Quat::from(b.rotation()).inverse()
                * (Vec3::from(b.center_of_mass()) - Vec3::from(b.position())),
        )
    } else {
        None
    };
    if let Ride::Car(id) = g.vehs[slot].built.vehicle
        && let Ok(mut c) = g.world.vehicle_mut(id)
    {
        for i in 0..g.vehs[slot].file.wheel_count() as u32 {
            let (Some((at, _, _)), Some((f, zeta, true))) =
                (c.wheel_geometry(i), c.suspension_spring(i))
            else {
                continue;
            };
            // (as Jolt's frequency mode takes it, `VehicleConstraint::SetupVelocityConstraint`:
            // the wheel's suspension point in the body's frame crossed with its up, about the
            // body's origin, not its centre of mass; its suspension straight down on every
            // car, so its attachment's place along the travel does not count. Taken about the
            // centre of mass, a caged car whose file moves its centre of mass off its middle
            // stood pitched against its plain self: the saloon −0.53° against −0.12, the muscle
            // car −0.46° against −0.005, cagesettle)
            let arm = (Vec3::from(at) - com_local.unwrap_or(Vec3::ZERO)).cross(Vec3::Y);
            let m_eff = 1.0 / (1.0 / m + arm.dot(own_inv * arm));
            let w = std::f32::consts::TAU * f;
            let _ = c.set_suspension_spring(i, m_eff * w * w, 2.0 * zeta * m_eff * w, false);
        }
    }
    let added = axes.transpose() * glam::Mat3::from_diagonal(carry.inertia * carry.share) * axes;
    // (the bare points' mass taken off the chassis spread as its own is, its inertia with it)
    let own_m = (m - carry.bare).max(m * 0.5);
    let own = Vec3::new(inv_i.x, inv_i.y, inv_i.z).recip() * (own_m / m);
    let inertia = own + Vec3::new(added.x_axis.x, added.y_axis.y, added.z_axis.z);
    if let Ok(mut b) = g.world.body_mut(chassis) {
        let _ = b.set_inverse_mass_and_inertia(
            1.0 / (own_m + carry.mass * carry.share),
            inertia.recip().into(),
        );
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

impl Game {
    /// Vehicle `slot` (made from a `stripped` file) given the mesh of `file`'s panels, drawn.
    pub(crate) fn add_mesh_car(&mut self, slot: usize, file: &VehicleFile) -> usize {
        let body = build(&self.world, self.vehs[slot].built.chassis, file, 1.0);
        let pts: Vec<f32> = body
            .drawn(&body.shape)
            .iter()
            .flat_map(|p| [p.x, p.y, p.z])
            .map(|x| (x * 1000.0).round() / 1000.0)
            .collect();
        let n = body.shape.len();
        let mut parts = Vec::new();
        for (c, name) in body.colours.iter().enumerate() {
            let idx: Vec<u32> = body
                .faces
                .iter()
                .filter(|f| f.colour as usize == c)
                .flat_map(|f| f.n)
                .collect();
            if idx.is_empty() {
                continue;
            }
            let mut colour = crate::beamcar::colour_of(name);
            colour["pts"] = json!(pts);
            colour["idx"] = json!(idx);
            parts.push(Vis {
                kind: "beam",
                dims: [n as f32, 0.0, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour,
            });
        }
        let carry = Carry::new(&body, &self.world, self.vehs[slot].built.chassis);
        let m = self.meshcars.len();
        let obj = self.add_obj(None, None, parts);
        self.objs[obj].mesh_car = Some(m);
        self.objs[obj].fixed = Some(body.frame());
        self.meshcars.push(MeshCar {
            slot,
            body,
            obj,
            before: None,
            // (built at rest with its chassis: whatever sets the chassis going before the first
            // tick carries it too)
            left: moving(&self.world, self.vehs[slot].built.chassis).map(|c| Moving {
                v: Vec3::ZERO,
                w: Vec3::ZERO,
                ..c
            }),
            carry,
        });
        m
    }

    /// Before Jolt's step: where each mesh's chassis stands.
    pub(crate) fn meshes_before(&mut self) {
        for i in 0..self.meshcars.len() {
            let ch = self.vehs[self.meshcars[i].slot].built.chassis;
            self.meshcars[i].before = pose(&self.world, ch);
            // (a chassis set going, stopped or moved between ticks, as the crash demo's driver
            // held at his speed, a tow or a respawn: its mesh carried with it, as every body of the
            // car is; left behind, the held points yanked it, 157 kN at the crash demo's start)
            let now = moving(&self.world, ch);
            let m = &mut self.meshcars[i];
            if let (Some(was), Some(now)) = (m.left, now)
                && was != now
            {
                let turn = now.r * was.r.inverse();
                for n in m.body.nodes.iter_mut() {
                    let off = n.x - was.p;
                    let own = n.v - (was.v + was.w.cross(off));
                    let x = now.p + turn * off;
                    n.x = x;
                    n.v = now.v + now.w.cross(x - now.p) + turn * own;
                }
            }
            if !old_hand() {
                let slot = m.slot;
                let mut carry = m.carry;
                install(self, slot, &mut carry);
                carry.begin(&mut self.world, ch);
                self.meshcars[i].carry = carry;
            }
        }
    }

    /// After Jolt's step: each mesh's held points carried along its chassis's path through the
    /// step, its own substeps, what it pushed handed out, and what its beams pushed on its held
    /// points handed to the chassis. A mesh on a chassis asleep sleeps with it.
    pub(crate) fn meshes_after(&mut self) {
        if self.meshcars.is_empty() && self.cagecars.is_empty() {
            return;
        }
        let mut awake = Vec::new();
        for i in 0..self.meshcars.len() {
            let slot = self.meshcars[i].slot;
            let ch = self.vehs[slot].built.chassis;
            let (Some((p0, r0)), Some((p1, r1))) = (self.meshcars[i].before, pose(&self.world, ch))
            else {
                continue;
            };
            if self.world.body(ch).is_ok_and(|b| b.is_sleeping()) {
                continue;
            }
            let ignore: Vec<BodyId> = std::iter::once(ch)
                .chain(self.vehs[slot].built.panels.iter().map(|p| p.body))
                .chain(self.vehs[slot].seat.as_ref().map(|s| s.body))
                .collect();
            let m = &mut self.meshcars[i];
            m.body.host = Some(gmat::beam::Host {
                p: p0,
                r: r0,
                v: (p1 - p0) / DT,
                w: (r1 * r0.inverse()).to_scaled_axis() / DT,
            });
            m.body.ignore = ignore;
            m.body.anchor_imp = Vec3::ZERO;
            m.body.anchor_turn = Vec3::ZERO;
            m.body.anchor_turn_p = Vec3::ZERO;
            awake.push(i);
        }
        // (the cabin cages, D-202 step two, stepped in the same call)
        let cages = self.cages_prepare();
        if awake.is_empty() && cages.is_empty() {
            return;
        }
        {
            let mut bodies: Vec<&mut BeamBody> = self
                .meshcars
                .iter_mut()
                .enumerate()
                .filter(|(i, _)| awake.contains(i))
                .map(|(_, m)| &mut m.body)
                .chain(
                    self.cagecars
                        .iter_mut()
                        .enumerate()
                        .filter(|(i, _)| cages.contains(i))
                        .map(|(_, c)| &mut c.body),
                )
                .collect();
            gmat::beam::step_all(&mut bodies, &mut self.world, DT);
        }
        self.cages_finish(cages);
        for i in awake {
            let m = &self.meshcars[i];
            let (imp, turn) = (m.body.anchor_imp, m.body.anchor_turn);
            let host = m.body.host.expect("a host");
            let at = host.p + host.v * (DT / 2.0);
            let ch = self.vehs[m.slot].built.chassis;
            if !old_hand() {
                let carry = m.carry;
                let body = &self.meshcars[i].body;
                carry.hand(&mut self.world, ch, body, host);
            } else if let Ok(mut c) = self.world.body_mut(ch)
                && imp.is_finite()
                && turn.is_finite()
            {
                // (as it was: the whole of its push handed a tick late, at where the chassis was
                // through the tick, and its turn about that place)
                let _ = c.add_impulse_at_point(imp.into(), v3(at));
                let _ = c.add_angular_impulse(turn.into());
            }
            self.meshcars[i].left = moving(&self.world, ch);
            let frame = self.meshcars[i].body.frame();
            let obj = self.meshcars[i].obj;
            self.objs[obj].fixed = Some(frame);
        }
    }

    /// Mesh `m`'s points as drawn now, in its frame (the page's sheet of it).
    pub(crate) fn mesh_points(&self, m: usize) -> Option<Vec<Vec3>> {
        self.meshcars.get(m).map(|c| c.body.drawn_points())
    }
}
