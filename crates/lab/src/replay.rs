//! Recording a scene as a replay: the pose of every tracked body, every recorded frame, plus
//! captions. A replay is a state stream, not inputs: any client plays it back with no physics
//! and no server, which is what a public demo of a private game needs. Format v1, little
//! endian:
//!
//! ```text
//! "GMRP" u32 version=3  f32 dt  u32 frames  u32 bodies  f32 pos_scale
//! u32 meshes  meshes × { full mesh, then its low-poly copy, each:
//!                        u32 vertices  u32 faces
//!                        vertices × { f32 pos×3  u8 rgb  u8 pad }  faces × u32 index×3 }
//! bodies × { u8 kind  u8 colour  u8 flags  u8 pad  f32 a  f32 b  f32 c
//!            [static: f32 pos×3  f32 rot×4]  [soft: u32 index × 3 × faces] }
//! frames × { every non-static body in order:
//!            rigid: i16 pos×3 (÷ pos_scale)  i16 rot×4 (÷ 32767)
//!            soft:  i16 pos×3 per vertex }
//! ```
//!
//! kind 0 is a box (a, b, c = half extents), 1 a capsule along Y (a = half height of the
//! cylinder, b = radius), 2 a sphere (a = radius), 3 a soft mesh whose vertices are in every
//! frame (a = vertices, b = faces), 4 a rigid mesh from the mesh table (a = its index),
//! posed like a box, 5 a cylinder along Y (a = half height, b = radius: a wheel, posed by
//! the caller each frame, not read from a body). Flag bit 0 marks a static body, whose pose is written once in the
//! table. Positions are 16-bit integers in units of `pos_scale` metres, so 0.002 covers
//! ±65 m at 2 mm. Version 1 had no mesh table and no kind 4; version 2 had no low-poly
//! copy after each mesh (`LOW_POLY_FACES`, the page's "low poly" toggle).

use std::io::Write;

use glam::{Quat, Vec3};
use oxijolt::{BodyId, PhysicsWorld};

use crate::humanoid::{self as h, Body, Geometry};

#[derive(Clone, Copy)]
pub enum Kind {
    Box,
    Capsule,
    Sphere,
    /// A rigid mesh: the index into the recorder's mesh table.
    Mesh(u32),
    /// A cylinder along Y: a = half height, b = radius.
    Cylinder,
}

/// One thing a recorder tracks (`Recorder::tracked`).
pub struct TrackedInfo {
    pub body: Option<BodyId>,
    pub kind: Kind,
    pub dims: [f32; 3],
    pub colour: u8,
    pub pose: Option<(Vec3, Quat)>,
}

enum Tracked {
    Rigid {
        id: BodyId,
        kind: Kind,
        colour: u8,
        dims: [f32; 3],
        fixed: Option<(Vec3, Quat)>,
        /// The first frame this body is part of; earlier frames park it out of sight.
        since: usize,
    },
    Soft {
        id: BodyId,
        colour: u8,
        vertices: usize,
        faces: Vec<[u32; 3]>,
        since: usize,
    },
    /// A shape with no body (a vehicle's wheel): its pose is set by `set_pose` before each
    /// capture.
    Posed {
        kind: Kind,
        colour: u8,
        dims: [f32; 3],
        pose: (Vec3, Quat),
        since: usize,
    },
}

/// Where a body sits in the frames before it exists: far under the floor.
const PARKED_Y: i16 = -32767;

/// Faces a part's low-poly copy is planed down to (`h::Mesh::simplified`): about 3,000 for
/// a fourteen-part body, a game character's usual budget. The city zombie's 24,046 come
/// down to that; the cyborg's 2,062 and the Quake monsters' hundreds are under it already
/// and are drawn as they are.
const LOW_POLY_FACES: usize = 220;

pub struct Recorder {
    dt: f32,
    pos_scale: f32,
    /// Rigid meshes bodies of `Kind::Mesh` share, each written once with its low-poly copy;
    /// keyed by the body spec's name and part.
    meshes: Vec<(String, usize, h::Mesh, h::Mesh)>,
    bodies: Vec<Tracked>,
    /// Per frame, the values of the bodies that existed then, in body order.
    frames: Vec<Vec<f32>>,
    /// The farthest any recorded position has been from the origin on an axis, metres: the
    /// scale is widened to cover it when the replay is encoded.
    extent: f32,
    captions: Vec<(f32, String)>,
}

/// Palette indices the player maps to colours.
pub mod colour {
    pub const CONCRETE: u8 = 1;
    pub const RUST: u8 = 2;
    pub const SKIN: u8 = 3;
    pub const JACKET: u8 = 4;
    pub const TROUSERS: u8 = 5;
    pub const BOOTS: u8 = 6;
    pub const SOFT_A: u8 = 7;
    pub const SOFT_B: u8 = 8;
    pub const BLOCK: u8 = 9;
    pub const BRICK: u8 = 10;
    /// Jacket variants for a crowd: JACKETS..JACKETS + JACKET_VARIANTS.
    pub const JACKETS: u8 = 11;
    pub const JACKET_VARIANTS: u8 = 6;
}

impl Recorder {
    /// `dt` is the time between recorded frames; `pos_scale` the metres per position unit.
    pub fn new(dt: f32, pos_scale: f32) -> Self {
        Recorder {
            dt,
            pos_scale,
            meshes: Vec::new(),
            bodies: Vec::new(),
            frames: Vec::new(),
            extent: 0.0,
            captions: Vec::new(),
        }
    }

    /// A dynamic rigid body.
    pub fn rigid(&mut self, id: BodyId, kind: Kind, dims: [f32; 3], colour: u8) {
        self.bodies.push(Tracked::Rigid {
            id,
            kind,
            colour,
            dims,
            fixed: None,
            since: self.frames.len(),
        });
    }

    /// A static body: its pose is read now and written once.
    pub fn fixed(
        &mut self,
        world: &PhysicsWorld,
        id: BodyId,
        kind: Kind,
        dims: [f32; 3],
        colour: u8,
    ) {
        let b = world.body(id).expect("a body to record");
        self.bodies.push(Tracked::Rigid {
            id,
            kind,
            colour,
            dims,
            fixed: Some((b.position().into(), b.rotation().into())),
            since: self.frames.len(),
        });
    }

    /// A shape with no body, posed by `set_pose`; returns the handle to pose it by.
    pub fn posed(&mut self, kind: Kind, dims: [f32; 3], colour: u8) -> usize {
        self.bodies.push(Tracked::Posed {
            kind,
            colour,
            dims,
            pose: (Vec3::ZERO, Quat::IDENTITY),
            since: self.frames.len(),
        });
        self.bodies.len() - 1
    }

    /// Where a `posed` shape is for the next capture.
    pub fn set_pose(&mut self, handle: usize, position: Vec3, rotation: Quat) {
        if let Some(Tracked::Posed { pose, .. }) = self.bodies.get_mut(handle) {
            *pose = (position, rotation);
        }
    }

    /// A soft body whose vertices are recorded every frame; `faces` index them.
    pub fn soft(&mut self, id: BodyId, vertices: usize, faces: Vec<[u32; 3]>, colour: u8) {
        self.bodies.push(Tracked::Soft {
            id,
            colour,
            vertices,
            faces,
            since: self.frames.len(),
        });
    }

    /// Every part of a humanoid: a part with a mesh is drawn as it, the rest as their
    /// shapes in the spec's colours, a jacket-coloured part in `jacket` (a crowd's variety).
    pub fn humanoid(&mut self, body: &Body, jacket: u8) {
        let spec = &body.spec;
        // A body from a model draws nothing for a part the model gave no faces (the shape
        // still collides): an empty mesh, not a palette capsule beside the model's pieces.
        let modelled = spec.parts.iter().any(|p| p.mesh.is_some());
        let empty = h::Mesh::default();
        for (i, part) in spec.parts.iter().enumerate() {
            let mesh = match (&part.mesh, modelled) {
                (Some(m), _) => Some(m),
                (None, true) => Some(&empty),
                (None, false) => None,
            };
            let (kind, dims) = match (mesh, part.geometry) {
                (Some(mesh), _) => {
                    let at = match self
                        .meshes
                        .iter()
                        .position(|(name, p, _, _)| *name == spec.name && *p == i)
                    {
                        Some(at) => at,
                        None => {
                            let low = mesh.simplified(LOW_POLY_FACES);
                            self.meshes.push((spec.name.clone(), i, mesh.clone(), low));
                            self.meshes.len() - 1
                        }
                    };
                    (Kind::Mesh(at as u32), [at as f32, 0.0, 0.0])
                }
                (
                    None,
                    Geometry::Capsule {
                        half_height,
                        radius,
                    },
                ) => (Kind::Capsule, [half_height, radius, 0.0]),
                (None, Geometry::Box(half)) => (Kind::Box, [half.x, half.y, half.z]),
            };
            let colour = if part.colour == colour::JACKET {
                jacket
            } else {
                part.colour
            };
            self.rigid(body.parts[i], kind, dims, colour);
        }
    }

    /// The index of `spec`'s part `part`'s mesh in the table (added if it is not there yet),
    /// for a client drawing a body the recorder does not track (a player's, posed by hand);
    /// none for a part with no mesh.
    pub fn mesh_index(&mut self, spec: &h::Spec, part: usize) -> Option<u32> {
        let mesh = spec.parts.get(part)?.mesh.as_ref()?;
        if let Some(at) = self
            .meshes
            .iter()
            .position(|(name, p, _, _)| *name == spec.name && *p == part)
        {
            return Some(at as u32);
        }
        let low = mesh.simplified(LOW_POLY_FACES);
        self.meshes
            .push((spec.name.clone(), part, mesh.clone(), low));
        Some((self.meshes.len() - 1) as u32)
    }

    /// What the recorder tracks, in order, for a live client that draws the same things: each
    /// body's handle (none for a posed or soft shape), shape, size and colour, and a posed
    /// shape's pose as last set.
    pub fn tracked(&self) -> Vec<TrackedInfo> {
        self.bodies
            .iter()
            .map(|b| match b {
                Tracked::Rigid {
                    id,
                    kind,
                    colour,
                    dims,
                    ..
                } => TrackedInfo {
                    body: Some(*id),
                    kind: *kind,
                    dims: *dims,
                    colour: *colour,
                    pose: None,
                },
                Tracked::Posed {
                    kind,
                    colour,
                    dims,
                    pose,
                    ..
                } => TrackedInfo {
                    body: None,
                    kind: *kind,
                    dims: *dims,
                    colour: *colour,
                    pose: Some(*pose),
                },
                Tracked::Soft { colour, .. } => TrackedInfo {
                    body: None,
                    kind: Kind::Box,
                    dims: [0.0; 3],
                    colour: *colour,
                    pose: None,
                },
            })
            .collect()
    }

    /// The low-poly copy of mesh `index` (the one `Kind::Mesh(index)` draws), for a live client.
    pub fn mesh(&self, index: usize) -> Option<&h::Mesh> {
        self.meshes.get(index).map(|(_, _, _, low)| low)
    }

    /// How many meshes the recorder holds.
    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    /// A recorded body's track carried on by another body from now on (a body rebuilt,
    /// a part fallen free): same shape, same colour.
    pub fn rebind(&mut self, from: BodyId, to: BodyId) {
        for body in &mut self.bodies {
            if let Tracked::Rigid { id, .. } | Tracked::Soft { id, .. } = body {
                if *id == from {
                    *id = to;
                }
            }
        }
    }

    pub fn caption(&mut self, t: f32, text: impl Into<String>) {
        self.captions.push((t, text.into()));
    }

    /// The time of the frame about to be captured.
    pub fn now(&self) -> f32 {
        self.frames.len() as f32 * self.dt
    }

    pub fn frames(&self) -> usize {
        self.frames.len()
    }

    /// Appends a frame from the world's current poses.
    pub fn capture(&mut self, world: &PhysicsWorld) {
        let mut extent = self.extent;
        let mut q = |v: f32| {
            extent = extent.max(v.abs());
            v
        };
        let r = |v: f32| v;
        let mut frame = Vec::new();
        for body in &self.bodies {
            match body {
                Tracked::Rigid { fixed: Some(_), .. } => {}
                Tracked::Rigid { id, .. } => {
                    let b = world.body(*id).expect("a recorded body");
                    let p = b.position();
                    let o = b.rotation();
                    frame.extend_from_slice(&[
                        q(p.x),
                        q(p.y),
                        q(p.z),
                        r(o.x),
                        r(o.y),
                        r(o.z),
                        r(o.w),
                    ]);
                }
                Tracked::Posed { pose: (p, o), .. } => {
                    frame.extend_from_slice(&[
                        q(p.x),
                        q(p.y),
                        q(p.z),
                        r(o.x),
                        r(o.y),
                        r(o.z),
                        r(o.w),
                    ]);
                }
                Tracked::Soft { id, vertices, .. } => {
                    let vs = world
                        .soft_body(*id)
                        .expect("a recorded soft body")
                        .vertices();
                    assert_eq!(vs.len(), *vertices, "a soft body changed its vertex count");
                    for v in &vs {
                        let p: Vec3 = v.position.into();
                        frame.extend_from_slice(&[q(p.x), q(p.y), q(p.z)]);
                    }
                }
            }
        }
        self.frames.push(frame);
        self.extent = extent;
    }

    /// Metres per position unit as encoded: `pos_scale`, or coarser when something went
    /// farther than 32767 of those units (2026-10-28: a jeep 70 m out was pinned at 65 m and
    /// came apart on the page).
    pub fn scale(&self) -> f32 {
        self.pos_scale.max(self.extent * 1.001 / 32767.0)
    }

    /// Bytes of the replay in format v2.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"GMRP");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&self.dt.to_le_bytes());
        out.extend_from_slice(&(self.frames.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.bodies.len() as u32).to_le_bytes());
        let scale = self.scale();
        out.extend_from_slice(&scale.to_le_bytes());
        out.extend_from_slice(&(self.meshes.len() as u32).to_le_bytes());
        let write_mesh = |out: &mut Vec<u8>, mesh: &h::Mesh| {
            out.extend_from_slice(&(mesh.vertices.len() as u32).to_le_bytes());
            out.extend_from_slice(&(mesh.faces.len() as u32).to_le_bytes());
            for (v, c) in &mesh.vertices {
                for x in [v.x, v.y, v.z] {
                    out.extend_from_slice(&x.to_le_bytes());
                }
                out.extend_from_slice(&[c[0], c[1], c[2], 0]);
            }
            for f in &mesh.faces {
                for i in f {
                    out.extend_from_slice(&i.to_le_bytes());
                }
            }
        };
        for (_, _, mesh, low) in &self.meshes {
            write_mesh(&mut out, mesh);
            write_mesh(&mut out, low);
        }
        for body in &self.bodies {
            match body {
                Tracked::Rigid {
                    kind,
                    colour,
                    dims,
                    fixed,
                    ..
                } => {
                    let kind = match kind {
                        Kind::Box => 0u8,
                        Kind::Capsule => 1,
                        Kind::Sphere => 2,
                        Kind::Mesh(_) => 4,
                        Kind::Cylinder => 5,
                    };
                    out.extend_from_slice(&[kind, *colour, fixed.is_some() as u8, 0]);
                    for d in dims {
                        out.extend_from_slice(&d.to_le_bytes());
                    }
                    if let Some((p, r)) = fixed {
                        for v in [p.x, p.y, p.z, r.x, r.y, r.z, r.w] {
                            out.extend_from_slice(&v.to_le_bytes());
                        }
                    }
                }
                Tracked::Posed {
                    kind, colour, dims, ..
                } => {
                    let kind = match kind {
                        Kind::Box => 0u8,
                        Kind::Capsule => 1,
                        Kind::Sphere => 2,
                        Kind::Mesh(_) => 4,
                        Kind::Cylinder => 5,
                    };
                    out.extend_from_slice(&[kind, *colour, 0, 0]);
                    for d in dims {
                        out.extend_from_slice(&d.to_le_bytes());
                    }
                }
                Tracked::Soft {
                    colour,
                    vertices,
                    faces,
                    ..
                } => {
                    out.extend_from_slice(&[3u8, *colour, 0, 0]);
                    out.extend_from_slice(&(*vertices as f32).to_le_bytes());
                    out.extend_from_slice(&(faces.len() as f32).to_le_bytes());
                    out.extend_from_slice(&0f32.to_le_bytes());
                    for face in faces {
                        for i in face {
                            out.extend_from_slice(&i.to_le_bytes());
                        }
                    }
                }
            }
        }
        // Frames hold only the bodies that existed when they were captured; a body that
        // joined later is parked under the floor in the frames before it.
        for (f, frame) in self.frames.iter().enumerate() {
            let mut cursor = 0;
            for body in &self.bodies {
                let (since, count) = match body {
                    Tracked::Rigid { fixed: Some(_), .. } => continue,
                    Tracked::Rigid { since, .. } | Tracked::Posed { since, .. } => (*since, 7),
                    Tracked::Soft {
                        since, vertices, ..
                    } => (*since, vertices * 3),
                };
                if since > f {
                    for i in 0..count {
                        let v: i16 = match (count, i % 7, i % 3) {
                            (7, 1, _) => PARKED_Y,
                            (7, 6, _) => 32767,
                            (7, _, _) => 0,
                            (_, _, 1) => PARKED_Y,
                            _ => 0,
                        };
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                } else {
                    for (i, v) in frame[cursor..cursor + count].iter().enumerate() {
                        // A rigid body's seven are a position and a quaternion; a soft
                        // body's are all positions.
                        let unit = if count == 7 && i >= 3 {
                            1.0 / 32767.0
                        } else {
                            scale
                        };
                        let q = (v / unit).round().clamp(-32767.0, 32767.0) as i16;
                        out.extend_from_slice(&q.to_le_bytes());
                    }
                    cursor += count;
                }
            }
            assert_eq!(cursor, frame.len(), "frame {f} holds values no body claims");
        }
        out
    }

    /// Writes the replay to `path` and, beside it, a base64 text copy (`.txt` in place of
    /// `.bin`) for hosts that serve text but not binary. Returns the binary size.
    pub fn write(&self, path: &std::path::Path) -> std::io::Result<usize> {
        let bytes = self.encode();
        std::fs::File::create(path)?.write_all(&bytes)?;
        std::fs::File::create(path.with_extension("txt"))?.write_all(base64(&bytes).as_bytes())?;
        Ok(bytes.len())
    }

    /// The captions as a JSON array, for the manifest.
    /// The captions in time order (they may be added in any order).
    pub fn captions_json(&self) -> String {
        let mut sorted: Vec<&(f32, String)> = self.captions.iter().collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let items: Vec<String> = sorted
            .iter()
            .map(|(t, text)| format!("{{\"t\":{t:.3},\"text\":\"{}\"}}", json_escape(text)))
            .collect();
        format!("[{}]", items.join(","))
    }
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Standard base64 with padding, so the demo host can serve a replay as text.
pub fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.len();
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let v = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(v >> 18) as usize & 63] as char);
        out.push(TABLE[(v >> 12) as usize & 63] as char);
        out.push(if n > 1 {
            TABLE[(v >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if n > 2 {
            TABLE[v as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
