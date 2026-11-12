//! Rope and winch (D-14): one building block for towing, a crane's hook, a helicopter's
//! sling and a trailer's hitch. A rope is Jolt's distance constraint with no shortest length,
//! so it pulls when taut and goes slack, never pushes. It snaps when its tension passes its
//! rating. A winch changes its length at a set speed and stalls when reeling in would take
//! more than its pull: the motor's limit, not a script.
//!
//! oxijolt ties no constraint to a ragdoll's part (the ragdoll removes its own bodies, and a
//! constraint would outlive them), so a rope with a body's end pulls by impulses instead:
//! before each step, equal and opposite impulses at its two ends take out the speed at which
//! they part past its length, and a fifth of the overshoot. The same tension, applied outside
//! Jolt's solver once a step rather than inside it twenty times.

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, BodySettings, ConstraintId, DistanceConstraint, DistanceConstraintSettings,
    DistanceRange, PhysicsWorld, RVec3, Shape,
};

use lab::replay::{Kind, Recorder};
use lab::world::DT;

/// Where a rope's end is tied: a fixed point in the world, or a point on a body, given in
/// the body's own frame.
#[derive(Clone, Copy)]
pub enum Anchor {
    World(Vec3),
    On(BodyId, Vec3),
}

/// Pieces a rope is drawn in.
const SEGMENTS: usize = 14;
const DRAWN_RADIUS: f32 = 0.025;
/// The shortest a winch reels a rope in to, metres.
const SHORTEST: f32 = 0.3;

/// How a rope pulls: through Jolt's solver, by impulses of its own, or not at all.
#[derive(Clone, Copy)]
enum Link {
    Solver(ConstraintId<DistanceConstraint>),
    Impulses,
    Snapped,
}

pub struct Rope {
    pub id: String,
    ends: [Anchor; 2],
    link: Link,
    pub length: f32,
    /// Tension it snaps at, N (infinite for a rope with no rating).
    breaks: f32,
    /// The winch: reeling speed now (m/s, negative in) and the most it pulls, N.
    pub speed: f32,
    pull: f32,
    /// Tension in the last step, N.
    pub tension: f32,
    drawn: Vec<usize>,
}

impl Anchor {
    pub fn point(&self, world: &PhysicsWorld) -> Vec3 {
        match *self {
            Anchor::World(p) => p,
            Anchor::On(id, local) => match world.body(id) {
                Ok(b) => Vec3::from(b.position()) + Quat::from(b.rotation()) * local,
                Err(_) => Vec3::NAN,
            },
        }
    }
}

impl Rope {
    /// Ties a rope between two anchors, `length` long (its span now when not given), snapping
    /// above `breaks` N, with a winch that pulls at most `pull` N.
    #[allow(clippy::too_many_arguments)]
    pub fn tie(
        world: &mut PhysicsWorld,
        rec: &mut Recorder,
        id: &str,
        ends: [Anchor; 2],
        length: Option<f32>,
        breaks: Option<f32>,
        pull: f32,
    ) -> Result<Rope, Box<dyn std::error::Error>> {
        let points = [ends[0].point(world), ends[1].point(world)];
        let length = length
            .unwrap_or(points[0].distance(points[1]))
            .max(SHORTEST);
        let on_ragdoll = ends.iter().any(|e| match e {
            Anchor::On(id, _) => world.ragdoll_of_body(*id).is_some(),
            Anchor::World(_) => false,
        });
        // A world end is tied to a static post of its own that nothing collides with.
        let mut body = |end: &Anchor, p: Vec3| -> Result<BodyId, Box<dyn std::error::Error>> {
            Ok(match end {
                Anchor::On(id, _) => *id,
                Anchor::World(_) => world.create_body(
                    &Shape::new_sphere(0.05)?,
                    &BodySettings::new_static()
                        .position(RVec3::new(p.x, p.y, p.z))
                        .sensor(true),
                )?,
            })
        };
        let link = if on_ragdoll {
            Link::Impulses
        } else {
            let a = body(&ends[0], points[0])?;
            let b = body(&ends[1], points[1])?;
            Link::Solver(
                world.create_constraint(
                    a,
                    b,
                    &DistanceConstraintSettings::new(
                        RVec3::new(points[0].x, points[0].y, points[0].z),
                        RVec3::new(points[1].x, points[1].y, points[1].z),
                    )
                    .range(DistanceRange::Range {
                        min: 0.0,
                        max: length,
                    }),
                )?,
            )
        };
        // Pieces of a fixed length (a replay's shapes keep their size), a fourteenth of the
        // rope as tied: they overlap as a winch reels in, part as it reels out.
        let piece = length / SEGMENTS as f32 / 2.0;
        let drawn = (0..SEGMENTS)
            .map(|_| rec.posed(Kind::Cylinder, [piece, DRAWN_RADIUS, 0.0], 8))
            .collect();
        Ok(Rope {
            id: id.to_string(),
            ends,
            link,
            length,
            breaks: breaks.unwrap_or(f32::INFINITY),
            speed: 0.0,
            pull,
            tension: 0.0,
            drawn,
        })
    }

    /// Cuts it: it pulls no more.
    pub fn cut(&mut self, world: &mut PhysicsWorld) {
        if let Link::Solver(weld) = self.link {
            let _ = world.remove_constraint(weld);
        }
        self.link = Link::Snapped;
    }

    /// Its length set outright (m, no shorter than a winch reels in to), in Jolt's constraint too.
    pub fn set_length(&mut self, world: &mut PhysicsWorld, length: f32) {
        self.length = length.max(SHORTEST);
        if let Link::Solver(weld) = self.link {
            if let Ok(mut c) = world.constraint_mut(weld) {
                let _ = c.set_distance(0.0, self.length);
            }
        }
    }

    /// Where its two ends are tied.
    pub fn ends(&self) -> [Anchor; 2] {
        self.ends
    }

    pub fn broken(&self) -> bool {
        matches!(self.link, Link::Snapped)
    }

    /// Before a step: a rope that pulls by impulses applies this step's.
    pub fn before_step(&mut self, world: &mut PhysicsWorld) {
        if !matches!(self.link, Link::Impulses) {
            return;
        }
        let (pa, pb) = (self.ends[0].point(world), self.ends[1].point(world));
        let d = pb - pa;
        let span = d.length();
        self.tension = 0.0;
        if span <= self.length || span < 1e-4 {
            return;
        }
        let n = d / span;
        // Each end's mass and its point's velocity; a world end does not move.
        let read = |end: &Anchor, p: Vec3| -> (f32, Vec3) {
            match end {
                Anchor::World(_) => (f32::INFINITY, Vec3::ZERO),
                Anchor::On(id, _) => match world.body(*id) {
                    Ok(b) => {
                        let v = Vec3::from(b.linear_velocity())
                            + Vec3::from(b.angular_velocity()).cross(p - Vec3::from(b.position()));
                        (b.mass().unwrap_or(f32::INFINITY), v)
                    }
                    Err(_) => (f32::INFINITY, Vec3::ZERO),
                },
            }
        };
        let (ma, va) = read(&self.ends[0], pa);
        let (mb, vb) = read(&self.ends[1], pb);
        let inverse = 1.0 / ma + 1.0 / mb;
        if inverse <= 0.0 {
            return;
        }
        let parting = (vb - va).dot(n) + 0.2 * (span - self.length) / DT;
        // The ends' turning is not in the effective mass; four fifths of the impulse keeps
        // that from overshooting.
        let j = parting.max(0.0) / inverse * 0.8;
        if j <= 0.0 {
            return;
        }
        for (end, p, sign) in [(&self.ends[0], pa, 1.0), (&self.ends[1], pb, -1.0)] {
            if let Anchor::On(id, _) = end {
                if let Ok(mut b) = world.body_mut(*id) {
                    let _ =
                        b.add_impulse_at_point((n * j * sign).into(), RVec3::new(p.x, p.y, p.z));
                }
            }
        }
        self.tension = j / DT;
    }

    /// After a step: the tension read, the rope snapped if it passed its rating (returning
    /// the tension that did it), and the winch's length for the next step.
    pub fn after_step(&mut self, world: &mut PhysicsWorld) -> Option<f32> {
        let weld = match self.link {
            Link::Snapped => return None,
            Link::Solver(weld) => {
                self.tension = world
                    .constraint(weld)
                    .map(|c| c.total_lambda_position().abs() / DT)
                    .unwrap_or(0.0);
                Some(weld)
            }
            Link::Impulses => None,
        };
        if self.tension > self.breaks {
            if let Some(weld) = weld {
                let _ = world.remove_constraint(weld);
            }
            self.link = Link::Snapped;
            return Some(self.tension);
        }
        if self.speed != 0.0 {
            // Reeling in against more than the winch can pull, it stalls.
            let stalled = self.speed < 0.0 && self.tension > self.pull;
            if !stalled {
                self.length = (self.length + self.speed * DT).max(SHORTEST);
                if let Some(weld) = weld {
                    if let Ok(mut c) = world.constraint_mut(weld) {
                        let _ = c.set_distance(0.0, self.length);
                    }
                }
            }
        }
        None
    }

    /// The metres between its ends now.
    pub fn span(&self, world: &PhysicsWorld) -> f32 {
        self.ends[0]
            .point(world)
            .distance(self.ends[1].point(world))
    }

    /// Draws the rope into the recorder: straight when taut, hanging in a parabola of its
    /// length when slack, and nothing once snapped.
    pub fn pose(&self, world: &PhysicsWorld, rec: &mut Recorder) {
        let (a, b) = (self.ends[0].point(world), self.ends[1].point(world));
        if self.broken() || !a.is_finite() || !b.is_finite() {
            for h in &self.drawn {
                rec.set_pose(*h, Vec3::new(0.0, -100.0, 0.0), Quat::IDENTITY);
            }
            return;
        }
        let span = a.distance(b);
        // A parabola's sag for a chord `span` and an arc `length`: d ≈ √(3·S·(L − S) / 8).
        let sag = (3.0 * span * (self.length - span).max(0.0) / 8.0).sqrt();
        let at = |u: f32| a.lerp(b, u) - Vec3::Y * (4.0 * sag * u * (1.0 - u));
        for (k, h) in self.drawn.iter().enumerate() {
            let (p, q) = (
                at(k as f32 / SEGMENTS as f32),
                at((k + 1) as f32 / SEGMENTS as f32),
            );
            let d = (q - p).normalize_or(Vec3::Y);
            rec.set_pose(*h, (p + q) / 2.0, Quat::from_rotation_arc(Vec3::Y, d));
        }
    }

    pub fn get(&self, world: &PhysicsWorld, q: &str) -> f32 {
        match q {
            "length" => self.length,
            "tension" => self.tension,
            "span" => self.span(world),
            "broken" => self.broken() as u8 as f32,
            _ => f32::NAN,
        }
    }
}

pub const ROPE_QUANTITIES: &[&str] = &["length", "tension", "span", "broken"];
