//! A severed piece come to rest is made one solid piece (D-168's additions; the owner, 2026-11-14,
//! of the pieces that never slept: "dead pieces that come to rest get simplified to one solid piece
//! and sleep").
//!
//! A piece cut off a body (`cut_body`) is a ragdoll of the whole skeleton: the parts it kept, and
//! the rest cut, sensors that collide with nothing (D-55). Those hang through the floor and swing,
//! and drag the parts it kept along the ground (D-168: a severed head sliding at 0.18 m/s 30 s on);
//! and Jolt never puts a sensor to sleep. So a piece (more parts cut than kept: a head, a hand, an
//! arm, a leg; not a body missing a part) whose kept parts are all slower than `UNDER` m/s, lying
//! on the ground (each kept part's middle within `GROUND` m of the ground under it), for `FOR` s,
//! is made one body: its kept parts as they lie, each a box of its own size (a capsule is round: two
//! arms made one body of their capsules rolled along the floor at 6 cm/s, spinning at 1.1 rad/s, for
//! 18 s, damped or not, `solid_roll_probe`), one compound of them, their mass and their momentum, on
//! flesh's layer as they were; the cut parts gone. Its parts' objects are drawn on that body where each part lay. Then it is a plain
//! body: Jolt puts it to sleep when it rests, and a touch, a tyre, a round or a blast wakes and
//! moves it as one. Nothing anyone holds, carries, has picked out or has a line on is made so.
//!
//! In `pieces` such a piece keeps its record (`h::Body`): every part names the one body, its spec
//! as it was; `Game::part_pose` is where a part of it lies.

use super::*;

/// Slower than this (m/s, each part kept) for this long (s), each within this of the ground (m).
pub(crate) const UNDER: f32 = 0.3;
pub(crate) const FOR: f32 = 1.0;
const GROUND: f32 = 0.6;
/// Looked at every this many ticks.
const EVERY: u64 = 20;
/// A solid piece's angular damping (per second), a part's own.
const SPIN_DAMPING: f32 = 0.2;

/// The solid pieces' parts: for each solid body, each part it kept and where that part lies in it.
#[derive(Default)]
pub(crate) struct Solids {
    pub(crate) parts: HashMap<BodyId, Vec<(usize, Vec3, Quat)>>,
    /// For the tests: each part of a piece made solid, and the body it is now (`Game::follow`).
    #[cfg(test)]
    pub(crate) was: HashMap<BodyId, BodyId>,
    /// Each piece lying slow (by its reference part), since when.
    slow: HashMap<BodyId, u64>,
    /// Pieces made solid since the game began.
    pub(crate) made: u64,
}

/// Whether `b` is a solid piece: one body for every part.
pub(crate) fn is_solid(b: &h::Body) -> bool {
    b.parts.len() > 1 && b.parts.iter().all(|&p| p == b.parts[0])
}

/// Whether `b` is a severed piece: more of its parts cut than kept.
fn is_piece(b: &h::Body) -> bool {
    let cut = b.spec.parts.iter().filter(|p| p.cut).count();
    cut * 2 > b.spec.parts.len()
}

impl Game {
    /// Where part `i` of `body` lies: its own body's place, or within its solid piece.
    pub(crate) fn part_pose(&self, body: &h::Body, i: usize) -> Option<(Vec3, Quat)> {
        let b = *body.parts.get(i)?;
        let (p, q) = pose(&self.world, b)?;
        if !is_solid(body) {
            return Some((p, q));
        }
        let &(_, lp, lq) = self.solids.parts.get(&b)?.iter().find(|x| x.0 == i)?;
        Some((p + q * lp, q * lq))
    }

    /// Part `i` of `body`'s mass (kg): its own body's, or its share in its solid piece.
    pub(crate) fn part_mass(&self, body: &h::Body, i: usize) -> Option<f32> {
        if is_solid(body) {
            return Some(body.spec.mass * body.spec.parts.get(i)?.mass_fraction);
        }
        self.world.body(*body.parts.get(i)?).ok()?.mass()
    }

    /// Every `EVERY` ticks: the pieces lying still enough made solid (the module's note).
    pub(crate) fn solid_tick(&mut self) {
        #[cfg(test)]
        if self.sleep.pieces_off {
            return;
        }
        if !self.tick.is_multiple_of(EVERY) {
            return;
        }
        let tick = self.tick;
        // (what somebody holds, carries, has picked out or has a line on, or a rope is tied to)
        let busy: HashSet<BodyId> = self
            .players
            .iter()
            .flat_map(|p| {
                p.held
                    .into_iter()
                    .chain(p.selected.iter().copied())
                    .chain(p.carry.iter().flat_map(|c| c.pieces.iter().map(|q| q.0)))
                    .chain(p.line.as_ref().and_then(|l| l.on).map(|on| on.body))
            })
            // (and what a zombie holds to put on, D-206)
            .chain(self.reattach_held())
            .chain(self.links.iter().flat_map(|l| {
                l.ends.iter().filter_map(|e| match e {
                    Anchor::On(b, _) => Some(*b),
                    _ => None,
                })
            }))
            .collect();
        let mut make = Vec::new();
        let mut slow = std::mem::take(&mut self.solids.slow);
        for (i, b) in self.pieces.iter().enumerate() {
            if is_solid(b) || !is_piece(b) {
                continue;
            }
            let key = crate::trash::ref_part(b);
            let still = !b.parts.iter().any(|p| busy.contains(p))
                && (0..b.parts.len())
                    .filter(|&k| !b.spec.parts[k].cut)
                    .all(|k| {
                        self.world.body(b.parts[k]).is_ok_and(|x| {
                            let p = Vec3::from(x.position());
                            Vec3::from(x.linear_velocity()).length() < UNDER
                                && p.y - self.floor_at(p.x, p.z, p.y + 0.5) < GROUND
                        })
                    });
            if !still {
                slow.remove(&key);
                continue;
            }
            let since = *slow.entry(key).or_insert(tick);
            if (tick - since) as f32 * DT >= FOR {
                make.push(i);
            }
        }
        if tick % 1800 == 0 {
            slow.retain(|b, _| self.world.body(*b).is_ok());
            self.solids.parts.retain(|b, _| self.world.body(*b).is_ok());
        }
        self.solids.slow = slow;
        for i in make {
            if let Err(e) = self.make_solid(i) {
                eprintln!("play: a piece made solid: {e}");
            }
        }
    }

    /// For a test: body `b`, or if it was a part of a piece made one solid body since, that body
    /// (a test that keeps a severed piece's part across steps follows it so).
    #[cfg(test)]
    pub(crate) fn follow(&self, b: BodyId) -> BodyId {
        let mut b = b;
        while let Some(&n) = self.solids.was.get(&b) {
            if n == b {
                break;
            }
            b = n;
        }
        b
    }

    /// Piece `i` (in `pieces`) made one solid body where it lies (the module's note).
    pub(crate) fn make_solid(&mut self, i: usize) -> Result<(), Box<dyn std::error::Error>> {
        let old = &self.pieces[i];
        let kept: Vec<usize> = (0..old.parts.len())
            .filter(|&k| !old.spec.parts[k].cut)
            .collect();
        let &k0 = kept.first().ok_or("no part kept")?;
        let (p0, q0) = pose(&self.world, old.parts[k0]).ok_or("no pose")?;
        // (each kept part as a box of its own size: a part's capsule is round, and a limb of two
        // made one body rolled on the floor like a log for good, `solid_roll_probe`)
        // (a part cut through by the sword, the stretch of its axis it keeps: its box set along
        // its axis where that is)
        let shapes: Vec<Shape> = old
            .spec
            .parts
            .iter()
            .map(|part| {
                let (lo, hi) = part.span();
                let half_y = (hi - lo) * 0.5;
                match part.geometry {
                    h::Geometry::Capsule { radius, .. } => {
                        Shape::new_box(oxijolt::Vec3::new(radius, half_y.max(0.005), radius))
                    }
                    h::Geometry::Box(half) => {
                        Shape::new_box(oxijolt::Vec3::new(half.x, half_y.max(0.005), half.z))
                    }
                }
            })
            .collect::<Result<_, _>>()?;
        let mid = |k: usize| {
            let (lo, hi) = old.spec.parts[k].span();
            Vec3::new(0.0, (lo + hi) * 0.5, 0.0)
        };
        let (mut mass, mut momentum, mut spin) = (0.0f32, Vec3::ZERO, Vec3::ZERO);
        let mut locals = Vec::new();
        for &k in &kept {
            let b = self.world.body(old.parts[k])?;
            let m = b.mass().unwrap_or(1.0);
            let (p, q) = (Vec3::from(b.position()), Quat::from(b.rotation()));
            mass += m;
            momentum += Vec3::from(b.linear_velocity()) * m;
            spin += Vec3::from(b.angular_velocity()) * m;
            locals.push((k, q0.inverse() * (p - p0), (q0.inverse() * q).normalize()));
        }
        let compound;
        let shape = if kept.len() == 1 && mid(k0) == Vec3::ZERO {
            &shapes[k0]
        } else {
            let children: Vec<oxijolt::CompoundChild<'_>> = locals
                .iter()
                .map(|&(k, lp, lq)| oxijolt::CompoundChild {
                    shape: &shapes[k],
                    position: (lp + lq * mid(k)).into(),
                    rotation: lq.into(),
                    user_data: k as u32,
                })
                .collect();
            compound = Shape::new_compound(&children)?;
            &compound
        };
        let old_parts = old.parts.clone();
        let spec = old.spec.clone();
        self.world.remove_ragdoll(old.id)?;
        let skeleton = oxijolt::Skeleton::new(&[oxijolt::SkeletonJoint {
            name: "piece",
            parent: None,
        }])?;
        let part = oxijolt::RagdollPart {
            shape,
            body: BodySettings::new_dynamic()
                .position(v3(p0))
                .rotation(q0.into())
                .mass(mass)
                .friction(0.9)
                .linear_damping(0.1)
                .angular_damping(SPIN_DAMPING)
                .object_layer(vehicle::FLESH),
            joint: None,
        };
        let settings = oxijolt::RagdollSettings::new(&skeleton, &[part])?;
        let pose0 = oxijolt::SkeletonPose {
            root_offset: p0.into(),
            joints: vec![oxijolt::JointTransform {
                translation: Vec3::ZERO.into(),
                rotation: q0.into(),
            }],
        };
        let id =
            self.world
                .create_ragdoll(&settings, Some(&pose0), oxijolt::Activation::Activate)?;
        let body = *self
            .world
            .ragdoll(id)?
            .body_ids()
            .first()
            .ok_or("a ragdoll with no body")?;
        if let Ok(mut b) = self.world.body_mut(body) {
            let _ = b.set_linear_velocity((momentum / mass.max(1e-3)).into());
            let _ = b.set_angular_velocity((spin / mass.max(1e-3)).into());
        }
        // its parts drawn on the one body where each lay; anything drawn on a cut part goes
        for o in 0..self.objs.len() {
            let Some(was) = self.objs[o].body.filter(|_| self.objs[o].alive) else {
                continue;
            };
            let Some(k) = old_parts.iter().position(|&p| p == was) else {
                continue;
            };
            match locals.iter().find(|x| x.0 == k) {
                Some(&(_, lp, lq)) => {
                    let obj = &mut self.objs[o];
                    obj.body = Some(body);
                    for v in obj.parts.iter_mut() {
                        v.at = lp + lq * v.at;
                        v.rot = lq * v.rot;
                    }
                    self.added.push(o);
                }
                None => {
                    self.objs[o].alive = false;
                    self.removed.push(o);
                }
            }
        }
        self.gore.forget(&old_parts);
        // (the tidying's clock on it goes on, D-130; and the trash trucks keep it as they had it)
        self.tidy.same_body(&old_parts, body);
        self.trash.same_body(&old_parts, body);
        #[cfg(test)]
        for &p in &old_parts {
            self.solids.was.insert(p, body);
        }
        self.solids.parts.insert(body, locals);
        self.solids.made += 1;
        self.pieces[i] = h::Body {
            id,
            parts: vec![body; old_parts.len()],
            spec,
        };
        Ok(())
    }
}
