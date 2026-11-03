//! Lamps on a beam car's skin (D-64): drawn, never simulated. Each corner of a lamp is a
//! [`Mark`], a point held at a fixed place across a quad of the body's own points, so the lamp
//! moves, tilts and crumples with the panel it is on. Nothing meets them and the solver never
//! sees them: the car drives and crashes as it did without them.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{BeamBody, Builder, Face};

/// How far a lamp stands off its panel, m (so the two are not drawn in the same place).
const LIFT: f32 = 0.012;

/// A point drawn on a quad of the body's points.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// The quad's points, in order round it.
    pub q: [u32; 4],
    /// Where across it, 0 to 1: `u` from `q[0]` toward `q[1]`, `v` from `q[0]` toward `q[3]`.
    pub uv: [f32; 2],
    /// How far off it, m, along (q[2] - q[0]) × (q[3] - q[1]) (negative: the other way).
    pub lift: f32,
}

impl Mark {
    fn at(&self, pts: &[Vec3]) -> Vec3 {
        let [a, b, c, d] = self.q.map(|i| pts[i as usize]);
        let [u, v] = self.uv;
        let p =
            a * ((1.0 - u) * (1.0 - v)) + b * (u * (1.0 - v)) + c * (u * v) + d * ((1.0 - u) * v);
        p + (c - a).cross(d - b).normalize_or_zero() * self.lift
    }
}

impl Builder {
    /// A lamp drawn on quad `q` (a rectangle as built, its points in order round it) on its
    /// face toward `out`: centred at `at`, `half` its half sizes along the quad's first side
    /// and its last; a rectangle for `sides` 4, otherwise that many sides round an ellipse.
    pub fn lamp(
        &mut self,
        q: [u32; 4],
        at: [f32; 3],
        half: [f32; 2],
        sides: usize,
        out: [f32; 3],
        colour: &str,
    ) {
        let [a, b, c, d] = q.map(|i| self.nodes[i as usize].x);
        let (eu, ev) = (b - a, d - a);
        let (du, dv) = (eu.normalize(), ev.normalize());
        let lift = if (c - a).cross(d - b).dot(Vec3::from(out)) >= 0.0 {
            LIFT
        } else {
            -LIFT
        };
        let first = self.marks.len() as u32;
        for k in 0..sides {
            let (x, y) = if sides == 4 {
                ([1.0, -1.0, -1.0, 1.0][k], [1.0, 1.0, -1.0, -1.0][k])
            } else {
                let t = k as f32 / sides as f32 * TAU;
                (t.cos(), t.sin())
            };
            let p = Vec3::from(at) + du * (x * half[0]) + dv * (y * half[1]) - a;
            self.marks.push(Mark {
                q,
                uv: [
                    p.dot(eu) / eu.length_squared(),
                    p.dot(ev) / ev.length_squared(),
                ],
                lift,
            });
        }
        let colour = self.colour(colour);
        for k in 1..sides as u32 - 1 {
            self.decals.push(Face {
                n: [first, first + k, first + k + 1],
                colour,
            });
        }
    }
}

impl BeamBody {
    /// Its points as drawn: `pts`, its own (as [`BeamBody::local_points`] or `shape` gives
    /// them), then its marks' on them.
    pub fn drawn(&self, pts: &[Vec3]) -> Vec<Vec3> {
        let mut out = pts.to_vec();
        out.extend(self.marks.iter().map(|m| m.at(pts)));
        out
    }

    /// Its points as drawn now, in its frame.
    pub fn drawn_points(&self) -> Vec<Vec3> {
        self.drawn(&self.local_points())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BeamBody, jeep3, jeep4};
    use crate::vehicle::new_world;
    use glam::Vec3;
    use oxijolt::{BodySettings, PhysicsWorld, RVec3, Shape};

    const DT: f32 = 1.0 / 60.0;

    fn world(wall_z: f32) -> PhysicsWorld {
        let mut w = new_world(2).expect("a world");
        let ground = Shape::new_box(oxijolt::Vec3::new(300.0, 1.0, 300.0)).expect("a box");
        w.create_body(
            &ground,
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .expect("the ground");
        let s = Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)).expect("a box");
        w.create_body(
            &s,
            &BodySettings::new_static().position(RVec3::new(0.0, 1.5, (wall_z + 0.5).into())),
        )
        .expect("a wall");
        w
    }

    /// Each lamp of `colour`'s middle in `pts` (its drawn points), left first.
    fn lamps(j: &BeamBody, colour: &str, pts: &[Vec3]) -> Vec<Vec3> {
        let c = j
            .colours
            .iter()
            .position(|n| n == colour)
            .expect("the colour") as u8;
        let mut ids: Vec<u32> = j
            .decals
            .iter()
            .filter(|f| f.colour == c)
            .flat_map(|f| f.n)
            .collect();
        ids.sort();
        ids.dedup();
        let drawn = j.drawn(&j.shape);
        [1.0f32, -1.0]
            .iter()
            .map(|s| {
                let side: Vec<Vec3> = ids
                    .iter()
                    .filter(|&&i| drawn[i as usize].x * s > 0.0)
                    .map(|&i| pts[i as usize])
                    .collect();
                side.iter().sum::<Vec3>() / side.len() as f32
            })
            .collect()
    }

    fn mean(j: &BeamBody, names: &[&str], pts: &[Vec3]) -> Vec3 {
        names
            .iter()
            .map(|n| pts[j.names[*n] as usize])
            .sum::<Vec3>()
            / names.len() as f32
    }

    /// Both beam jeeps' lamps: drawn just off the grille and the tailgate, the marks after the
    /// body's own points; into a wall at 50 km/h each headlamp goes back as far as its part of
    /// the grille does.
    #[test]
    fn the_beam_jeeps_lamps_ride_their_panels() {
        for (name, build) in [
            ("jeep3", jeep3 as fn(Vec3, f32) -> BeamBody),
            ("jeep4", jeep4 as fn(Vec3, f32) -> BeamBody),
        ] {
            let mut j = build(Vec3::ZERO, 0.0);
            let grille = ["gll", "glr", "ghl", "ghr"];
            let tail = ["tfl4", "tfr4", "ttl4", "ttr4"];
            let built = j.drawn(&j.shape);
            let own = j.nodes.len();
            assert_eq!(built.len(), own + j.marks.len());
            assert!(j.decals.iter().all(|f| {
                f.n.iter()
                    .all(|&i| (i as usize) >= own && (i as usize) < built.len())
            }));
            let head0 = lamps(&j, "lamp_head", &built);
            let tail0 = lamps(&j, "lamp_tail", &built);
            let (g0, t0) = (mean(&j, &grille, &built), mean(&j, &tail, &built));
            println!(
                "LAMPS {name}: {} marks, {} triangles; headlamps at {:.3} and {:.3} (the grille's middle {:.3}), tail lamps at {:.3} and {:.3} (the tailgate's {:.3}), in its frame",
                j.marks.len(),
                j.decals.len(),
                head0[0],
                head0[1],
                g0,
                tail0[0],
                tail0[1],
                t0
            );
            for h in &head0 {
                assert!(
                    (h.z - g0.z - 0.012).abs() < 0.002,
                    "a headlamp off its grille"
                );
            }
            for t in &tail0 {
                assert!(
                    (t0.z - t.z - 0.012).abs() < 0.002,
                    "a tail lamp off its tailgate"
                );
            }
            // into a wall at 50 km/h
            let mut w = world(4.0);
            for _ in 0..60 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
            }
            let v = 50.0 / 3.6;
            for n in &mut j.nodes {
                n.v += Vec3::Z * v;
            }
            for wh in &mut j.wheels {
                wh.spin = v / wh.radius;
            }
            for _ in 0..240 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
            }
            let now = j.drawn_points();
            let head = lamps(&j, "lamp_head", &now);
            let back = |a: Vec3, b: Vec3| a.z - b.z;
            // (each corner of the grille goes back by its own amount: a lamp goes back as far
            // as its part of the grille, between the least and the most of them)
            let corners: Vec<f32> = grille
                .iter()
                .map(|n| back(built[j.names[*n] as usize], now[j.names[*n] as usize]))
                .collect();
            let lo = corners.iter().copied().fold(f32::MAX, f32::min);
            let hi = corners.iter().copied().fold(f32::MIN, f32::max);
            println!(
                "LAMPS {name} after 50 km/h into a wall: the grille's corners {lo:.3} to {hi:.3} m back, the headlamps {:.3} and {:.3} m back",
                back(head0[0], head[0]),
                back(head0[1], head[1]),
            );
            assert!(hi > 0.1, "the grille not pushed back");
            for k in 0..2 {
                let b = back(head0[k], head[k]);
                assert!(
                    b > lo - 0.02 && b < hi + 0.02,
                    "a headlamp not where its grille is"
                );
            }
        }
    }
}
