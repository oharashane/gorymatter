//! What reaches a beam body (`beam::BeamBody`) from outside besides the world's touch: a ray
//! that finds its faces and rods (Jolt's rays never meet it, it is not Jolt's), the gravity
//! wand's hold spread over the points round where it caught, its spin calmed as the wand calms
//! a rigid body's, an impulse on its whole mass, and a blade's sweep through its beams.

use glam::{Mat3, Vec3};

use crate::beam::{BeamBody, Give};

/// Where a hold takes a beam body: the points round where it caught, each with its share of the
/// hold (by its mass and how near it is, the shares summing to 1), and where it caught from
/// their middle, in the body's frame.
#[derive(Clone, Debug)]
pub struct Grip {
    pub nodes: Vec<(u32, f32)>,
    pub off: Vec3,
}

/// The share `s` (0..1) of the way along `o + d·s` where it passes through triangle `t`, either
/// side (Möller and Trumbore's).
fn through_tri(o: Vec3, d: Vec3, t: [Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    let inv = 1.0 / det;
    let s0 = o - t[0];
    let u = s0.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s0.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let s = e2.dot(q) * inv;
    (0.0..=1.0).contains(&s).then_some(s)
}

/// Whether `o + d·s`, s in 0..1, passes through the box `lo`..`hi`.
fn through_box(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..3 {
        if d[k].abs() < 1e-9 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (a, b) = ((lo[k] - o[k]) / d[k], (hi[k] - o[k]) / d[k]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// The nearest points of segments `p1`..`q1` and `p2`..`q2` (Ericson's): the share along each,
/// and the distance between them squared.
fn nearest_between(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (f32, f32, f32) {
    const EPS: f32 = 1e-9;
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let (s, t) = if a <= EPS && e <= EPS {
        (0.0, 0.0)
    } else if a <= EPS {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= EPS {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let s = if den > EPS {
                ((b * f - c * e) / den).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let t = (b * s + f) / e;
            if t < 0.0 {
                ((-c / a).clamp(0.0, 1.0), 0.0)
            } else if t > 1.0 {
                (((b - c) / a).clamp(0.0, 1.0), 1.0)
            } else {
                (s, t)
            }
        }
    };
    let gap = (p1 + d1 * s) - (p2 + d2 * t);
    (s, t, gap.length_squared())
}

impl BeamBody {
    /// Where a ray from `from` along `d` (its length the reach) first meets one of its faces or
    /// rods: the share of `d` gone, and the point. Its box is tried first.
    pub fn ray(&self, from: Vec3, d: Vec3) -> Option<(f32, Vec3)> {
        let (lo, hi) = self.bounds(0.1);
        if !through_box(from, d, lo, hi) {
            return None;
        }
        let x = |i: u32| self.nodes[i as usize].x;
        let mut best: Option<f32> = None;
        for f in &self.faces {
            if let Some(s) = through_tri(from, d, f.n.map(x)) {
                best = Some(best.map_or(s, |b| b.min(s)));
            }
        }
        let len = d.length();
        for r in &self.rods {
            let (s, _, gap2) = nearest_between(from, from + d, x(r.a), x(r.b));
            if gap2 < r.r * r.r && len > 1e-6 {
                let s = (s - (r.r * r.r - gap2).sqrt() / len).max(0.0);
                best = Some(best.map_or(s, |b| b.min(s)));
            }
        }
        best.filter(|s| s.is_finite()).map(|s| (s, from + d * s))
    }

    /// The hold of something taking it at `at`: its points within `radius`, each weighted by
    /// its mass and by nearness (falling smoothly to none at `radius`). If none is that near,
    /// the reach grows to the nearest point's distance and `radius` past it.
    pub fn grip(&self, at: Vec3, radius: f32) -> Option<Grip> {
        let nearest = self
            .nodes
            .iter()
            .filter(|n| n.x.is_finite() && n.m > 0.0)
            .map(|n| n.x.distance(at))
            .fold(f32::INFINITY, f32::min);
        if !nearest.is_finite() || radius <= 0.0 {
            return None;
        }
        let reach = if nearest < radius {
            radius
        } else {
            nearest + radius
        };
        let mut nodes = Vec::new();
        let mut sum = 0.0;
        for (i, n) in self.nodes.iter().enumerate() {
            let d = n.x.distance(at);
            if d >= reach || !n.x.is_finite() || n.m <= 0.0 {
                continue;
            }
            let q = 1.0 - (d / reach) * (d / reach);
            let w = n.m * q * q;
            nodes.push((i as u32, w));
            sum += w;
        }
        if sum <= 0.0 {
            return None;
        }
        for w in &mut nodes {
            w.1 /= sum;
        }
        let mid: Vec3 = nodes
            .iter()
            .map(|&(i, w)| self.nodes[i as usize].x * w)
            .sum();
        let (_, r) = self.frame();
        Some(Grip {
            nodes,
            off: r.inverse() * (at - mid),
        })
    }

    /// Where a grip holds it now, and how fast that point moves (its points' velocities by
    /// their shares).
    pub fn grip_at(&self, g: &Grip) -> (Vec3, Vec3) {
        let (_, r) = self.frame();
        let (mut mid, mut vel) = (Vec3::ZERO, Vec3::ZERO);
        for &(i, w) in &g.nodes {
            let n = &self.nodes[i as usize];
            mid += n.x * w;
            vel += n.v * w;
        }
        (mid + r * g.off, vel)
    }

    /// Pulls on a grip with `f` newtons through the next tick, each of its points its share:
    /// a force over the substeps, as its beams' are, so the hold is not a blow each tick.
    pub fn pull(&mut self, g: &Grip, f: Vec3) {
        if !f.is_finite() {
            return;
        }
        for &(i, w) in &g.nodes {
            self.pulls.push((i, f * w));
        }
    }

    /// Its centre of mass.
    pub fn centre(&self) -> Vec3 {
        self.nodes.iter().map(|n| n.x * n.m).sum::<Vec3>() / self.mass()
    }

    /// Its whole mass's velocity: its momentum over its mass.
    pub fn mean_velocity(&self) -> Vec3 {
        self.nodes.iter().map(|n| n.v * n.m).sum::<Vec3>() / self.mass()
    }

    /// An impulse on its whole mass (N·s), as one at a rigid body's middle: every point's
    /// velocity changed alike, nothing in it stretched.
    pub fn push_all(&mut self, j: Vec3) {
        let m = self.mass();
        if !j.is_finite() || m <= 0.0 {
            return;
        }
        for n in &mut self.nodes {
            n.v += j / m;
        }
    }

    /// Its spin turned down by `share`: the turning it has as a whole (its angular momentum
    /// about its centre of mass over its inertia there) taken off every point by that share, as
    /// a rigid body's angular velocity is scaled. Its momentum is kept.
    pub fn calm_spin(&mut self, share: f32) {
        let m = self.mass();
        if m <= 0.0 {
            return;
        }
        let c = self.centre();
        let v = self.mean_velocity();
        let mut l = Vec3::ZERO;
        let mut inertia = Mat3::ZERO;
        for n in &self.nodes {
            let r = n.x - c;
            l += r.cross(n.v - v) * n.m;
            let outer = Mat3::from_cols(r * r.x, r * r.y, r * r.z);
            inertia += (Mat3::IDENTITY * r.length_squared() - outer) * n.m;
        }
        if inertia.determinant().abs() < 1e-9 {
            return;
        }
        let w = inertia.inverse() * l;
        if !w.is_finite() {
            return;
        }
        for n in &mut self.nodes {
            n.v -= w.cross(n.x - c) * share;
        }
    }

    /// The beams a blade's sweep passes through (the sheet it swept, as triangles): those of
    /// metal not yet broken that can break. Their boxes and the sheet's are tried first.
    pub fn crossing(&self, sheet: &[[Vec3; 3]]) -> Vec<usize> {
        let mut slo = Vec3::splat(f32::INFINITY);
        let mut shi = Vec3::splat(f32::NEG_INFINITY);
        for t in sheet {
            for p in t {
                slo = slo.min(*p);
                shi = shi.max(*p);
            }
        }
        let (lo, hi) = self.bounds(0.0);
        if !slo.is_finite() || shi.cmplt(lo).any() || slo.cmpgt(hi).any() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (k, b) in self.beams.iter().enumerate() {
            if b.broken || b.give != Give::Metal || !b.breaks.is_finite() {
                continue;
            }
            let (pa, pb) = (self.nodes[b.a as usize].x, self.nodes[b.b as usize].x);
            if pa.max(pb).cmplt(slo).any() || pa.min(pb).cmpgt(shi).any() {
                continue;
            }
            if sheet.iter().any(|t| through_tri(pa, pb - pa, *t).is_some()) {
                out.push(k);
            }
        }
        out
    }

    /// Beam `k` cut into: `cut` newtons off the force it breaks at, and the force it bends at
    /// lowered in proportion (a nicked beam gives sooner as well as tearing sooner); left with
    /// none, it breaks. Whether it broke.
    pub fn nick(&mut self, k: usize, cut: f32) -> bool {
        let Some(b) = self.beams.get_mut(k) else {
            return false;
        };
        if b.broken || b.give != Give::Metal || !b.breaks.is_finite() {
            return false;
        }
        if b.breaks <= cut {
            b.broken = true;
            self.broken += 1;
            return true;
        }
        let keep = (b.breaks - cut) / b.breaks;
        b.breaks -= cut;
        b.deform *= keep;
        false
    }

    /// Beam `k`'s middle, where it is now.
    pub fn beam_middle(&self, k: usize) -> Vec3 {
        let b = &self.beams[k];
        (self.nodes[b.a as usize].x + self.nodes[b.b as usize].x) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beam::{Controls, jeep3};
    use crate::vehicle::new_world;
    use oxijolt::{BodySettings, PhysicsWorld, RVec3, Shape};

    const DT: f32 = 1.0 / 60.0;

    fn world() -> PhysicsWorld {
        let mut w = new_world(2).expect("a world");
        let ground = Shape::new_box(oxijolt::Vec3::new(300.0, 1.0, 300.0)).expect("a box");
        w.create_body(
            &ground,
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .expect("the ground");
        w
    }

    /// A jeep3 parked (its brakes on) and stood a second.
    fn parked(w: &mut PhysicsWorld) -> BeamBody {
        let mut j = jeep3(Vec3::ZERO, 0.0);
        j.set_controls(Controls {
            brake: 1.0,
            hand: 1.0,
            ..Default::default()
        });
        for _ in 0..60 {
            j.step(w, DT);
            let _ = w.step(DT).expect("a step");
        }
        j
    }

    #[test]
    fn a_ray_finds_jeep3s_faces_and_rods() {
        let j = jeep3(Vec3::ZERO, 0.0);
        // its left side (x is its left), its roll bar from behind, and over it
        let side = j.ray(Vec3::new(6.0, 0.85, -0.4), Vec3::new(-12.0, 0.0, 0.0));
        let bar = j.ray(Vec3::new(0.0, 1.62, -6.0), Vec3::new(0.0, 0.0, 12.0));
        let over = j.ray(Vec3::new(6.0, 3.0, 0.0), Vec3::new(-12.0, 0.0, 0.0));
        println!("RAY: its side at {side:?}, its roll bar at {bar:?}, over it {over:?}");
        let (_, p) = side.expect("its side");
        assert!((p.x - 0.78).abs() < 0.02, "the tub's side stands at 0.78");
        let (_, p) = bar.expect("its roll bar");
        assert!((p.z + 0.62).abs() < 0.06, "the roll bar's top at -0.62");
        assert!(over.is_none());
    }

    /// The play server's gravity wand (its `BEAM_FORCE`, its servo's gain and fastest) holding
    /// a parked jeep3 by where a ray from `from` along `d` meets it and raising that point
    /// `up` m, for 3 s: through the substeps (`pull`), or as one blow a tick (`kick`).
    struct Held {
        /// The held point's rise and its centre's, m.
        rise: f32,
        centre: f32,
        /// Its lowest tyre's bottom off the ground, m, and its tilt, degrees.
        clear: f32,
        tilt: f32,
        /// Its beams' bends summed, m, and how many broke.
        bent: f32,
        broke: u32,
    }

    fn hold_up(from: Vec3, d: Vec3, up: f32, kick: bool) -> Held {
        const FORCE: f32 = 20000.0;
        let mut w = world();
        let mut j = parked(&mut w);
        let (_, at) = j.ray(from, d).expect("the ray meets it");
        let grip = j.grip(at, 0.7).expect("a grip");
        let c0 = j.centre();
        let p0 = j.grip_at(&grip).0;
        let target = at + Vec3::Y * up;
        for _ in 0..180 {
            let m = j.mass();
            let (p, v) = j.grip_at(&grip);
            let want = ((target - p) * 8.0).clamp_length_max(25.0);
            let imp = ((want - v) * m + Vec3::Y * 9.81 * m * DT).clamp_length_max(FORCE * DT);
            if kick {
                for &(i, s) in &grip.nodes {
                    let n = &mut j.nodes[i as usize];
                    n.v += imp * s / n.m;
                }
            } else {
                j.pull(&grip, imp / DT);
            }
            j.calm_spin(0.03);
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
        }
        assert!(j.nodes.iter().all(|n| n.x.is_finite()));
        let clear = (0..j.wheels.len())
            .map(|i| j.wheel_axes(i).0.y - j.wheels[i].radius)
            .fold(f32::INFINITY, f32::min);
        let (_, r) = j.frame();
        Held {
            rise: j.grip_at(&grip).0.y - p0.y,
            centre: j.centre().y - c0.y,
            clear,
            tilt: (r * Vec3::Y).angle_between(Vec3::Y).to_degrees(),
            bent: j.bent(),
            broke: j.broken,
        }
    }

    #[test]
    fn the_wands_hold_lifts_jeep3_without_tearing_it() {
        let spots = [
            (
                "its left side",
                Vec3::new(6.0, 0.85, -0.4),
                Vec3::new(-12.0, 0.0, 0.0),
            ),
            (
                "its grille",
                Vec3::new(0.0, 0.8, 8.0),
                Vec3::new(0.0, 0.0, -12.0),
            ),
            (
                "its bonnet",
                Vec3::new(0.2, 4.0, 1.25),
                Vec3::new(0.0, -6.0, 0.0),
            ),
            (
                "its roll bar",
                Vec3::new(0.0, 1.62, -6.0),
                Vec3::new(0.0, 0.0, 12.0),
            ),
        ];
        for (name, from, d) in spots {
            let h = hold_up(from, d, 2.5, false);
            let k = hold_up(from, d, 2.5, true);
            println!(
                "HOLD by {name}, raised 2.5 m for 3 s: through the substeps the point rose {:.2} m, its centre {:.2}, its lowest tyre {:.2} m off the ground, tilted {:.0}°, bent {:.4} m in all, {} beams torn; as a blow a tick the point rose {:.2} m, its centre {:.2}, its lowest tyre {:.2} m up, tilted {:.0}°, bent {:.4} m, {} torn",
                h.rise,
                h.centre,
                h.clear,
                h.tilt,
                h.bent,
                h.broke,
                k.rise,
                k.centre,
                k.clear,
                k.tilt,
                k.bent,
                k.broke
            );
            assert!(
                h.rise > 2.0 && h.clear > 0.0,
                "held by {name} it did not rise"
            );
            assert_eq!(h.broke, 0, "held by {name} it tore");
        }
    }

    /// A blade swept across its bonnet midway between its first and second rows of points: a
    /// sheet standing across it in its frame, from under the bonnet's inner layer to over it,
    /// cut `cut` N a pass. The beams it crossed, and how many it cut through.
    fn slash_bonnet(j: &mut BeamBody, cut: f32) -> (usize, usize) {
        let (o, r) = j.frame();
        let built = |n: &str| j.shape[j.names[n] as usize];
        let z = (built("h01").z + built("h11").z) * 0.5;
        let (lo, hi) = (built("u11").y - 0.05, built("h11").y + 0.4);
        let p = |x: f32, y: f32| o + r * Vec3::new(x, y, z);
        let (a, b, c, d) = (p(1.2, hi), p(-1.2, hi), p(-1.2, lo), p(1.2, lo));
        let sheet = [[a, b, c], [a, c, d]];
        let crossed = j.crossing(&sheet);
        let broke = crossed.iter().filter(|&&k| j.nick(k, cut)).count();
        (crossed.len(), broke)
    }

    #[test]
    fn a_blade_across_jeep3s_bonnet_cuts_it_and_it_gives() {
        const CUT: f32 = 150e3;
        // the bonnet cut across between its first and second rows; stood 2 s, then into a
        // wall at 30 km/h, against one not cut
        let run = |cut: bool| {
            let mut w = world();
            let mut j = parked(&mut w);
            let (crossed, broke) = if cut {
                slash_bonnet(&mut j, CUT)
            } else {
                (0, 0)
            };
            let h0 = j.local_points()[j.names["h11"] as usize];
            for _ in 0..120 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
            }
            let sag = h0.y - j.local_points()[j.names["h11"] as usize].y;
            let wall = Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)).expect("a box");
            w.create_body(
                &wall,
                &BodySettings::new_static().position(RVec3::new(0.0, 1.5, 5.0)),
            )
            .expect("a wall");
            j.set_controls(Controls::default());
            for n in &mut j.nodes {
                n.v += Vec3::Z * 30.0 / 3.6;
            }
            for wh in &mut j.wheels {
                wh.spin = 30.0 / 3.6 / wh.radius;
            }
            let torn0 = j.broken;
            let h1 = j.local_points()[j.names["h21"] as usize];
            for _ in 0..180 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
            }
            let h2 = j.local_points()[j.names["h21"] as usize];
            assert!(j.nodes.iter().all(|n| n.x.is_finite()));
            (
                crossed,
                broke,
                sag,
                h1.distance(h2),
                j.broken - torn0,
                j.bent(),
            )
        };
        let (crossed, broke, sag, moved, torn, bent) = run(true);
        let (_, _, sag0, moved0, torn0, bent0) = run(false);
        println!(
            "SLASH across the bonnet: {crossed} beams crossed, {broke} cut; stood 2 s, its middle sank {sag:.3} m (not cut {sag0:.3}); into a wall at 30 km/h its front middle went {moved:.2} m in its frame (not cut {moved0:.2}), {torn} more beams tore (not cut {torn0}), bent {bent:.2} m in all (not cut {bent0:.2})"
        );
        assert!(broke >= 6, "the bonnet's beams across the cut");
        assert!(moved > moved0, "cut, it gave no more than whole");
    }

    #[test]
    fn nicks_take_a_rail_in_passes() {
        // the frame's rails between the axles: how many passes of a 150 kN cut sever one
        let mut j = jeep3(Vec3::ZERO, 0.0);
        let (a, b) = (j.names["rbl4"], j.names["rbl5"]);
        let k = j
            .beams
            .iter()
            .position(|bm| (bm.a, bm.b) == (a, b) || (bm.a, bm.b) == (b, a))
            .expect("the rail's bottom line");
        let mut passes = 0;
        while !j.beams[k].broken && passes < 10 {
            j.nick(k, 150e3);
            passes += 1;
        }
        println!("NICK: the rail's bottom line between the axles cut through in {passes} passes");
        assert!(j.beams[k].broken && passes > 1);
    }
}
