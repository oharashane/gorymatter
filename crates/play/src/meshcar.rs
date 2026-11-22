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
        let m = self.meshcars.len();
        let obj = self.add_obj(None, None, parts);
        self.objs[obj].mesh_car = Some(m);
        self.objs[obj].fixed = Some(body.frame());
        self.meshcars.push(MeshCar {
            slot,
            body,
            obj,
            before: None,
        });
        m
    }

    /// Before Jolt's step: where each mesh's chassis stands.
    pub(crate) fn meshes_before(&mut self) {
        for i in 0..self.meshcars.len() {
            let ch = self.vehs[self.meshcars[i].slot].built.chassis;
            self.meshcars[i].before = pose(&self.world, ch);
        }
    }

    /// After Jolt's step: each mesh's held points carried along its chassis's path through the
    /// step, its own substeps, what it pushed handed out, and what its beams pushed on its held
    /// points handed to the chassis. A mesh on a chassis asleep sleeps with it.
    pub(crate) fn meshes_after(&mut self) {
        if self.meshcars.is_empty() {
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
            awake.push(i);
        }
        if awake.is_empty() {
            return;
        }
        {
            let mut bodies: Vec<&mut BeamBody> = self
                .meshcars
                .iter_mut()
                .enumerate()
                .filter(|(i, _)| awake.contains(i))
                .map(|(_, m)| &mut m.body)
                .collect();
            gmat::beam::step_all(&mut bodies, &mut self.world, DT);
        }
        for i in awake {
            let m = &self.meshcars[i];
            let (imp, turn) = (m.body.anchor_imp, m.body.anchor_turn);
            let host = m.body.host.expect("a host");
            let at = host.p + host.v * (DT / 2.0);
            let ch = self.vehs[m.slot].built.chassis;
            if let Ok(mut c) = self.world.body_mut(ch)
                && imp.is_finite()
                && turn.is_finite()
            {
                let _ = c.add_impulse_at_point(imp.into(), v3(at));
                let _ = c.add_angular_impulse(turn.into());
            }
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
