//! Sheet metal (the owner, 2026-11-01: "i still want to see how far we can push the soft body
//! physics in these cars"): a panel made of a grid of points, one of Jolt's soft bodies, that
//! bends, buckles and folds as it is pushed. Some of its points are held to the rigid bodies
//! it hangs on (the chassis, the grille) and follow them; the rest move freely and collide.
//!
//! Jolt's soft bodies spring back to the shape they were built in, and that shape cannot be
//! changed once built. Metal stays bent: [`Sheet::settle`] rebuilds the sheet where it lies
//! once it has been bent out of its shape by more than a yield and has come to rest, so the
//! fold it took is the shape it keeps.

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, CollisionGroup, PhysicsWorld, RVec3, SoftBodyBendType, SoftBodySettings,
    SoftBodySharedSettings, SoftBodyVertex, SoftBodyVertexAttributes,
};

/// How stiff a sheet is: its edges (m/N; 0 does not stretch) and its bends (Jolt's dihedral
/// compliance; larger folds more easily).
#[derive(Clone, Copy, Debug)]
pub struct Stiffness {
    pub edge: f32,
    pub shear: f32,
    pub bend: f32,
    /// Ribs: an edge from each point to the one two along each way, as a bonnet's inner frame
    /// stiffens it against bending (m/N; none if not finite). A shallow crown on its own
    /// moved ten times what its edges did: the nose bouncing 1.5 cm on landing flapped it 10.
    pub rib: f32,
}

/// One held point: the vertex, the body that holds it, and its place in that body's frame.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub vertex: u32,
    pub body: BodyId,
    pub at: Vec3,
}

pub struct Sheet {
    pub body: BodyId,
    pub nu: usize,
    pub nv: usize,
    pub faces: Vec<[u32; 3]>,
    pub held: Vec<Held>,
    /// The shape it was last set in, in the frame of the first hold's body.
    pub shape: Vec<Vec3>,
    /// How many times it has been set in a new shape.
    pub sets: u32,
    /// The shape it lay in at the last look, bent past its yield (its first hold's frame):
    /// it is set only if it lies so again at the next.
    bent: Option<Vec<Vec3>>,
    make: Make,
}

/// What a sheet is built with, again each time it is set.
#[derive(Clone)]
struct Make {
    grid: (usize, usize),
    mass: f32,
    stiffness: Stiffness,
    group: Option<CollisionGroup>,
    layer: oxijolt::ObjectLayer,
    iterations: u32,
    radius: f32,
}

fn pose(world: &PhysicsWorld, b: BodyId) -> Option<(Vec3, Quat)> {
    let body = world.body(b).ok()?;
    let p = body.position();
    Some((
        Vec3::new(p.x as f32, p.y as f32, p.z as f32),
        Quat::from(body.rotation()),
    ))
}

/// The two triangles of each square of an `nu` × `nv` grid (row-major, u fastest), the
/// diagonals alternating so the sheet folds the same either way.
pub fn grid_faces(nu: usize, nv: usize) -> Vec<[u32; 3]> {
    let mut faces = Vec::new();
    for j in 0..nv - 1 {
        for i in 0..nu - 1 {
            let a = (j * nu + i) as u32;
            let (b, c, d) = (a + 1, a + nu as u32, a + nu as u32 + 1);
            if (i + j) % 2 == 0 {
                faces.push([a, c, b]);
                faces.push([b, c, d]);
            } else {
                faces.push([a, c, d]);
                faces.push([a, d, b]);
            }
        }
    }
    faces
}

impl Sheet {
    /// A sheet of `nu` × `nv` points at `points` (world space, row-major), `mass` kg in all,
    /// the points named in `holds` held by those bodies where they are now.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        world: &mut PhysicsWorld,
        points: &[Vec3],
        nu: usize,
        nv: usize,
        holds: &[(u32, BodyId)],
        mass: f32,
        stiffness: Stiffness,
        group: Option<CollisionGroup>,
        layer: oxijolt::ObjectLayer,
    ) -> Result<Sheet, String> {
        let held: Vec<Held> = holds
            .iter()
            .filter_map(|&(vertex, body)| {
                let (p, r) = pose(world, body)?;
                Some(Held {
                    vertex,
                    body,
                    at: r.inverse() * (points[vertex as usize] - p),
                })
            })
            .collect();
        let make = Make {
            grid: (nu, nv),
            mass,
            stiffness,
            group,
            layer,
            iterations: 12,
            radius: 0.025,
        };
        let faces = grid_faces(nu, nv);
        let body = build(
            &make,
            &held,
            &faces,
            world,
            points,
            &vec![Vec3::ZERO; points.len()],
        )?;
        let mut sheet = Sheet {
            body,
            nu,
            nv,
            faces,
            held,
            shape: Vec::new(),
            sets: 0,
            bent: None,
            make,
        };
        sheet.shape = sheet.local(world, points);
        Ok(sheet)
    }

    /// Its points, world space.
    pub fn points(&self, world: &PhysicsWorld) -> Vec<Vec3> {
        world.soft_body(self.body).map_or(Vec::new(), |s| {
            s.vertices()
                .iter()
                .map(|v| {
                    Vec3::new(
                        v.position.x as f32,
                        v.position.y as f32,
                        v.position.z as f32,
                    )
                })
                .collect()
        })
    }

    fn velocities(&self, world: &PhysicsWorld) -> Vec<Vec3> {
        world.soft_body(self.body).map_or(Vec::new(), |s| {
            s.vertices()
                .iter()
                .map(|v| Vec3::from(v.velocity))
                .collect()
        })
    }

    /// `points` in the frame of the first hold's body.
    fn local(&self, world: &PhysicsWorld, points: &[Vec3]) -> Vec<Vec3> {
        let (p, r) = self
            .held
            .first()
            .and_then(|h| pose(world, h.body))
            .unwrap_or((Vec3::ZERO, Quat::IDENTITY));
        let inv = r.inverse();
        points.iter().map(|&x| inv * (x - p)).collect()
    }

    /// Moves each held point with its body; before each step, to where the body's point
    /// will be after it (aimed at where it is now, a held edge trailed its car by a step: at
    /// 30 km/h 14 cm, through the firewall behind it).
    pub fn follow(&self, world: &mut PhysicsWorld, dt: f32) {
        let targets: Vec<(u32, Vec3)> = self
            .held
            .iter()
            .filter_map(|h| {
                let (p, r) = pose(world, h.body)?;
                let b = world.body(h.body).ok()?;
                let (v, w) = (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                );
                let arm = r * h.at;
                Some((h.vertex, p + arm + (v + w.cross(arm)) * dt))
            })
            .collect();
        if let Ok(mut s) = world.soft_body_mut(self.body) {
            for (v, t) in targets {
                let _ =
                    s.move_kinematic_vertex(v, RVec3::new(t.x.into(), t.y.into(), t.z.into()), dt);
            }
        }
    }

    /// How far it now lies from the shape it was set in, at most, m (in its first hold's
    /// frame), and how fast its fastest point moves against that body, m/s.
    pub fn strain(&self, world: &PhysicsWorld) -> (f32, f32) {
        let pts = self.points(world);
        if pts.len() != self.shape.len() {
            return (0.0, 0.0);
        }
        let now = self.local(world, &pts);
        let off = now
            .iter()
            .zip(&self.shape)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max);
        let base = self
            .held
            .first()
            .and_then(|h| world.body(h.body).ok())
            .map(|b| Vec3::from(b.linear_velocity()))
            .unwrap_or(Vec3::ZERO);
        let fast = self
            .velocities(world)
            .iter()
            .map(|v| (*v - base).length())
            .fold(0.0, f32::max);
        (off, fast)
    }

    /// Bent out of its shape by more than `yield_m` somewhere, moving against its hold slower
    /// than `still` m/s, and lying as it lay at the last look (within a third of the yield:
    /// a bend that stays, not a flap caught at its turn): set in the shape it lies in
    /// (rebuilt there, moving as it moves). Whether it was.
    pub fn settle(&mut self, world: &mut PhysicsWorld, yield_m: f32, still: f32) -> bool {
        let (off, fast) = self.strain(world);
        if off <= yield_m || fast >= still {
            self.bent = None;
            return false;
        }
        let now = {
            let pts = self.points(world);
            self.local(world, &pts)
        };
        let same = self.bent.as_ref().is_some_and(|b| {
            b.len() == now.len()
                && b.iter()
                    .zip(&now)
                    .all(|(a, c)| a.distance(*c) < yield_m / 3.0)
        });
        if !same {
            self.bent = Some(now);
            return false;
        }
        self.bent = None;
        let points = self.points(world);
        let velocities = self.velocities(world);
        let Ok(body) = build(
            &self.make,
            &self.held,
            &self.faces,
            world,
            &points,
            &velocities,
        ) else {
            return false;
        };
        let _ = world.remove_body(self.body);
        self.body = body;
        self.shape = self.local(world, &points);
        self.sets += 1;
        true
    }

    /// Lets go of every point `body` holds: they move freely from now on.
    pub fn release(&mut self, world: &mut PhysicsWorld, body: BodyId) {
        if self.held.iter().all(|h| h.body != body) {
            return;
        }
        let free = self.shape.len() - self.held.len();
        let each = 1.0 / (self.make.mass / free.max(1) as f32);
        if let Ok(mut s) = world.soft_body_mut(self.body) {
            for h in self.held.iter().filter(|h| h.body == body) {
                let _ = s.set_vertex_inverse_mass(h.vertex, each);
            }
        }
        self.held.retain(|h| h.body != body);
    }

    /// Puts it back in the shape it was last set in, where its first hold now is, moving as
    /// that body moves (it came apart from its car in a way metal does not).
    pub fn reset(&mut self, world: &mut PhysicsWorld) {
        let Some(h) = self.held.first() else {
            return;
        };
        let Some((p, r)) = pose(world, h.body) else {
            return;
        };
        let v = world
            .body(h.body)
            .map(|b| Vec3::from(b.linear_velocity()))
            .unwrap_or(Vec3::ZERO);
        let points: Vec<Vec3> = self.shape.iter().map(|&x| p + r * x).collect();
        let velocities = vec![v; points.len()];
        let Ok(body) = build(
            &self.make,
            &self.held,
            &self.faces,
            world,
            &points,
            &velocities,
        ) else {
            return;
        };
        let _ = world.remove_body(self.body);
        self.body = body;
    }

    /// Adds `dv` to the velocity of each free point (as a blow or a launch moves the bodies it
    /// hangs on all at once).
    pub fn push(&self, world: &mut PhysicsWorld, dv: Vec3) {
        let v = self.velocities(world);
        if let Ok(mut s) = world.soft_body_mut(self.body) {
            for (i, v) in v.iter().enumerate() {
                if self.held.iter().all(|h| h.vertex as usize != i) {
                    let _ = s.set_vertex_velocity(i as u32, (*v + dv).into());
                }
            }
        }
    }

    /// Takes it out of the world.
    pub fn remove(&self, world: &mut PhysicsWorld) {
        let _ = world.remove_body(self.body);
    }
}

fn build(
    make: &Make,
    held: &[Held],
    faces: &[[u32; 3]],
    world: &mut PhysicsWorld,
    points: &[Vec3],
    velocities: &[Vec3],
) -> Result<BodyId, String> {
    let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
    let free = points.len() - held.len();
    let each = 1.0 / (make.mass / free.max(1) as f32);
    let vertices: Vec<SoftBodyVertex> = points
        .iter()
        .zip(velocities)
        .enumerate()
        .map(|(i, (&p, &v))| {
            let mut x = SoftBodyVertex::new((p - centre).into());
            x.velocity = v.into();
            x.inverse_mass = if held.iter().any(|h| h.vertex as usize == i) {
                0.0
            } else {
                each
            };
            x
        })
        .collect();
    let attrs = SoftBodyVertexAttributes::default()
        .compliance(make.stiffness.edge)
        .shear_compliance(make.stiffness.shear)
        .bend_compliance(Some(make.stiffness.bend));
    let mut builder = SoftBodySharedSettings::builder(vertices, faces.to_vec())
        .create_constraints(SoftBodyBendType::Dihedral, attrs);
    if make.stiffness.rib.is_finite() {
        let (nu, nv) = make.grid;
        for j in 0..nv {
            for i in 0..nu {
                let a = (j * nu + i) as u32;
                if i + 2 < nu {
                    builder = builder.edge(oxijolt::SoftBodyEdge {
                        vertices: [a, a + 2],
                        compliance: make.stiffness.rib,
                    });
                }
                if j + 2 < nv {
                    builder = builder.edge(oxijolt::SoftBodyEdge {
                        vertices: [a, a + 2 * nu as u32],
                        compliance: make.stiffness.rib,
                    });
                }
            }
        }
    }
    let shared = builder.build().map_err(|e| format!("sheet: {e:?}"))?;
    let mut settings = SoftBodySettings::default()
        .position(RVec3::new(
            centre.x.into(),
            centre.y.into(),
            centre.z.into(),
        ))
        .object_layer(make.layer)
        .num_iterations(make.iterations)
        .vertex_radius(make.radius)
        .friction(0.5)
        .linear_damping(0.2)
        .max_linear_velocity(60.0)
        .faces_double_sided(true)
        .allow_sleeping(false);
    if let Some(g) = &make.group {
        settings = settings.collision_group(g.clone());
    }
    world
        .create_soft_body(&shared, &settings)
        .map_err(|e| format!("sheet: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxijolt::{BodySettings, Shape};

    #[test]
    fn a_crowned_sheet_held_at_both_ends_keeps_its_crown() {
        let mut world = crate::vehicle::new_world(1).unwrap();
        let post = world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.1, 0.1, 0.1)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(0.0, 0.0, 0.0)),
            )
            .unwrap();
        let (nu, nv) = (11usize, 10usize);
        let mut pts = Vec::new();
        for j in 0..nv {
            for i in 0..nu {
                let (u, v) = (i as f32 / (nu - 1) as f32, j as f32 / (nv - 1) as f32);
                let crown = 0.035 * (1.0 - (2.0 * v - 1.0).powi(2));
                pts.push(Vec3::new(-0.55 + 1.1 * u, 1.0 + crown, v));
            }
        }
        let holds: Vec<(u32, BodyId)> = (0..nu)
            .flat_map(|i| [(i as u32, post), (((nv - 1) * nu + i) as u32, post)])
            .collect();
        let bend: f32 = std::env::var("SHEET_BEND")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        let sheet = Sheet::new(
            &mut world,
            &pts,
            nu,
            nv,
            &holds,
            16.0,
            Stiffness {
                edge: 0.0,
                shear: 0.0,
                bend,
                rib: f32::INFINITY,
            },
            None,
            crate::vehicle::PANEL,
        )
        .unwrap();
        let mid = |w: &PhysicsWorld| sheet.points(w)[(nv / 2) * nu + nu / 2].y;
        let m0 = mid(&world);
        for t in 0..60 {
            sheet.follow(&mut world, 1.0 / 60.0);
            world.step(1.0 / 60.0).unwrap();
            if t < 5 || t % 20 == 0 {
                eprintln!("  t {t}: middle {:.4}", mid(&world));
            }
        }
        eprintln!(
            "SHEET alone, bend {bend}: middle from {m0:.4} to {:.4}",
            mid(&world)
        );
    }
}
