//! D-202's addition, the owner's (2026-11-21): "i'm interested in seeing what the existing sedan
//! model covered exactly into mesh (not a new smooth mesh) would feel like. i would think the inner
//! frame would be strong (large mesh pieces) and the front and rear and doors would have some
//! smaller mesh pieces." A lab prototype: the sedan's own panels, the boxes the page draws, cut into
//! a lattice of points (finer on the front, the rear and the doors, coarse on the frame, the
//! pillars, the roof and the engine), points shared where panels meet, beams along every cell's
//! edges, across its faces and through it, and between panels that touch; the points inside the
//! Jolt chassis's floor pan held to it (`gmat::beam`'s anchors), so Jolt carries the wheels and the
//! car's mass and the mesh carries the shape. What it draws is its own triangles, creased where it
//! is bent.

use super::*;
use gmat::beam::{Anchor, Builder, Stuff};

const fn s(k: f32, c: f32, deform: f32, breaks: f32) -> Stuff {
    Stuff {
        k,
        c,
        deform,
        breaks,
    }
}

/// What each kind of panel's beams are made of, and how fine it is cut (m, a cell's side at most).
/// (The frame's beams yield late and break later; a skin panel's yield early and stay bent and
/// tear at its edges; the bumpers between.)
pub(super) mod stuff {
    use super::*;
    pub const FRAME: Stuff = s(6.0e6, 600.0, 60.0e3, 400.0e3);
    pub const ENGINE: Stuff = s(8.0e6, 800.0, 200.0e3, 1.0e6);
    pub const SKIN: Stuff = s(1.5e6, 200.0, 8.0e3, 50.0e3);
    pub const BUMPER: Stuff = s(3.0e6, 300.0, 40.0e3, 160.0e3);
    pub const GLASS: Stuff = s(1.5e6, 200.0, 10.0e3, 18.0e3);
    /// (between panels that touch: spot welds, a little weaker than either)
    pub const SEAM: Stuff = s(2.0e6, 250.0, 15.0e3, 60.0e3);
}

/// A fine panel's cell and a coarse one's (m): the front, rear and doors, the frame, pillars,
/// roof, engine and glass.
const FINE: f32 = 0.3;
const COARSE: f32 = 0.6;
/// Its substeps a tick, against the world's beam cars' 40: its beams are softened to what these
/// hold (`govern`).
const SUBSTEPS: u32 = 20;
/// The share of the drawn panels' mass its points carry; the rest the chassis does (`stripped`):
/// carrying it all, it tore off its held points and flew off the chassis at a 15 mph post.
const MESH_SHARE: f32 = 1.0;

/// The grade of a panel by its id: its beams, its cell, its colour's name for the drawing.
fn grade(id: &str) -> Option<(Stuff, f32)> {
    let starts = |p: &str| id.starts_with(p);
    if starts("seat") {
        return None;
    }
    let num = |k: &str, or: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(or)
    };
    let (fine, coarse) = (
        num("SOFTCAR_MESH_FINE", FINE),
        num("SOFTCAR_MESH_COARSE", COARSE),
    );
    Some(
        if starts("frame") || starts("pillar") || id == "roof" || id == "wing" || starts("fin_") {
            (stuff::FRAME, coarse)
        } else if id == "engine" {
            (stuff::ENGINE, coarse)
        } else if starts("windscreen") || id == "rear_windscreen" {
            (stuff::GLASS, coarse)
        } else if id.ends_with("bumper") {
            (stuff::BUMPER, fine)
        } else {
            (stuff::SKIN, fine)
        },
    )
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

/// How many points, beams, faces and held points it has.
pub(super) fn counts(c: &Cage) -> (usize, usize, usize, usize) {
    (
        c.body.nodes.len(),
        c.body.beams.len(),
        c.body.faces.len(),
        c.body.anchors.len(),
    )
}

/// The mesh of `file`'s panels (the game's sedan as it is drawn) on the Jolt car whose chassis is
/// `chassis`, where it stands; `scale` times every beam's yield and break.
pub(super) fn build(world: &PhysicsWorld, chassis: BodyId, file: &VehicleFile, scale: f32) -> Cage {
    let (cp, cr) = pose(world, chassis).expect("a chassis");
    let floor = Vec3::from(file.chassis.size) / 2.0 + Vec3::new(0.05, 0.05, 0.02);
    // the points, in the car's frame: shared within 3 cm where panels meet
    let mut pts: Vec<Vec3> = Vec::new();
    let mut mass: Vec<f32> = Vec::new();
    let mut owner: Vec<Vec<usize>> = Vec::new();
    let mut point = |p: Vec3, panel: usize, pts: &mut Vec<Vec3>, owner: &mut Vec<Vec<usize>>| {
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
        let mut idx = Vec::new();
        for i in 0..=n[0] {
            for j in 0..=n[1] {
                for l in 0..=n[2] {
                    let f = Vec3::new(
                        i as f32 / n[0] as f32 - 0.5,
                        j as f32 / n[1] as f32 - 0.5,
                        l as f32 / n[2] as f32 - 0.5,
                    );
                    let local = Vec3::from(p.at) + rot * (f * size);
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
        });
    }
    // (held: what the floor pan holds, the sills with it, and the engine on its mounts)
    // (and the cabin's ring, its pillars and roof: the inner frame, strong)
    let ring: Vec<usize> = file
        .panels
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.id == "engine" || p.id == "roof" || p.id == "frame_rear" || p.id.starts_with("pillar")
        })
        .map(|(k, _)| k)
        .collect();
    let held =
        |i: usize| pts[i].abs().cmple(floor).all() || owner[i].iter().all(|k| ring.contains(k));
    // the builder: held points light and not meeting the world, the rest meeting it
    let mut b = Builder::new();
    let mut anchors = Vec::new();
    for (i, p) in pts.iter().enumerate() {
        let w = cp + cr * *p;
        let h = held(i);
        b.node(
            &format!("p{i}"),
            w.into(),
            if h {
                5.0
            } else {
                (mass[i] * MESH_SHARE).max(1.0)
            },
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
    let mut beam = |b: &mut Builder,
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
        // its outer faces, drawn: two triangles a cell's face
        let mut face = |q: [usize; 4]| b.quad(q.map(|i| i as u32), &cut.colour);
        for i in 0..nx {
            for j in 0..ny {
                face([
                    at(i, j, 0),
                    at(i + 1, j, 0),
                    at(i + 1, j + 1, 0),
                    at(i, j + 1, 0),
                ]);
                face([
                    at(i, j, nz),
                    at(i, j + 1, nz),
                    at(i + 1, j + 1, nz),
                    at(i + 1, j, nz),
                ]);
            }
        }
        for i in 0..nx {
            for l in 0..nz {
                face([
                    at(i, 0, l),
                    at(i, 0, l + 1),
                    at(i + 1, 0, l + 1),
                    at(i + 1, 0, l),
                ]);
                face([
                    at(i, ny, l),
                    at(i + 1, ny, l),
                    at(i + 1, ny, l + 1),
                    at(i, ny, l + 1),
                ]);
            }
        }
        for j in 0..ny {
            for l in 0..nz {
                face([
                    at(0, j, l),
                    at(0, j + 1, l),
                    at(0, j + 1, l + 1),
                    at(0, j, l + 1),
                ]);
                face([
                    at(nx, j, l),
                    at(nx, j, l + 1),
                    at(nx, j + 1, l + 1),
                    at(nx, j + 1, l),
                ]);
            }
        }
    }
    // seams: points of different panels within 12 cm of each other
    let stuff_of = |i: usize| {
        owner[i]
            .iter()
            .filter_map(|&k| grade(&file.panels[k].id).map(|g| g.0))
            .reduce(weaker)
            .unwrap_or(stuff::SEAM)
    };
    for a in 0..pts.len() {
        for c in (a + 1)..pts.len() {
            if pts[a].distance(pts[c]) < 0.12 && !owner[a].iter().any(|k| owner[c].contains(k)) {
                let st = weaker(weaker(stuff_of(a), stuff_of(c)), stuff::SEAM);
                beam(&mut b, a, c, st, &mut made);
            }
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
    body.substeps = std::env::var("SOFTCAR_MESH_SUB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(SUBSTEPS);
    body.govern_yield = true;
    body.govern(DT);
    body.no_self_pinch();
    body.anchors = anchors;
    let inv = cr.inverse();
    let built = body.nodes.iter().map(|nd| inv * (nd.x - cp)).collect();
    Cage {
        body,
        chassis,
        built,
        skins: Vec::new(),
    }
}

/// The sedan for the mesh: today's file with its drawn panels taken off (the mesh is them), their
/// mass but the mesh's given to the chassis.
pub(super) fn stripped(mut f: VehicleFile) -> VehicleFile {
    let meshed: f32 = f
        .panels
        .iter()
        .filter(|p| grade(&p.id).is_some())
        .map(|p| p.mass)
        .sum();
    f.chassis.mass += meshed * (1.0 - MESH_SHARE);
    f.panels.retain(|p| grade(&p.id).is_none());
    f
}

/// How far in its front went at each of `ACROSS` (m): the most any point of its front half within
/// 12 cm across went back against the chassis, built against now (a crumple pushes some points in
/// and some out; the deepest is the dent).
pub(super) fn front_depth(built: &[Vec3], now: &[Vec3]) -> Vec<(f32, f32)> {
    ACROSS
        .iter()
        .map(|&x| {
            let most = now
                .iter()
                .zip(built)
                .filter(|(_, b)| (b.x - x).abs() < 0.12 && b.y < 0.35 && b.z > 1.2)
                .map(|(p, b)| b.z - p.z)
                .fold(0.0f32, f32::max);
            (x, most)
        })
        .collect()
}
