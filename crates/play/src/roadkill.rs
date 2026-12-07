//! Run over (D-93; the owner, 2026-11-04: "driving over/through a zombie should kill/gib it.
//! cars should still hit some debris/gibs, but i think it should have a slightly less effect,
//! especially bodies, it seems weird that running over a leg, will send a dually truck
//! rolling").
//!
//! - **A tyre on flesh.** Zombies, their pieces and the dead are on flesh's layer
//!   (`vehicle::FLESH`), which no car's wheel stands on: Jolt's wheel stood on a cut leg as on
//!   a rigid step, its suspension acting along the round part's slanted normal (stiffened by up
//!   to ten times for the slant) and damping against the part's own speed. The dually at 30
//!   km/h pressed a 10 kg leg with 102.8 kN from a front wheel that carried 10 to 15 kN on the
//!   road, flung it at up to 32.9 m/s and rolled 8.5°; a beam car's wheel met a body as a step
//!   it could not move. Instead each tyre presses the flesh it overlaps here, softly: as flesh
//!   gives, `FLESH_GIVE` m under the tyre's share of its vehicle's weight, and never more than
//!   that share: the vehicle is held up by it (its upward part), and the flesh is pushed out
//!   from under it along its surface, no faster than clears the overlap in a tick, what it lies
//!   on taking the rest.
//! - **Felt less.** A vehicle meets flesh as if `1 / FLESH_SCALE` times heavier (`FleshContacts`
//!   for Jolt's, `BeamBody::soft` for the beam cars).
//! - **The tyre's weight kills.** A zombie whose trunk or head a tyre bears down on with more
//!   than `CRUSH` N is crushed: dead, its head popped if it was the head. Faster than the gib
//!   speed it comes apart, as before (D-21).

use super::*;

/// Flesh gives this far under a tyre's whole share of its vehicle's weight (m).
pub(crate) const FLESH_GIVE: f32 = 0.06;
/// A tyre bearing down on a zombie's trunk or head harder than this kills it (N), about the
/// weight of 25 kg: at 500 N the motorbike, whose tyres carry least, rode over a crawler at 5 to
/// 15 km/h pressing its trunk or head with 294 to 309 N and left it crawling.
pub(crate) const CRUSH: f32 = 250.0;

/// A body flattened under a tyre (D-142's addition): its flat pieces' bodies and their objects.
pub(crate) struct Flat {
    pub bodies: Vec<BodyId>,
    pub objs: Vec<usize>,
}

/// What the tyres pressed on flesh in the last tick.
#[derive(Default)]
pub(crate) struct Tyres {
    /// Each press: the flesh's body, how hard the tyre bore down on it (N, the downward part
    /// of its press), and the vehicle's driver.
    pub loads: Vec<(BodyId, f32, Option<u32>)>,
    /// Whose tyre each press was, as the page numbers them (a Jolt vehicle's slot, then the
    /// beam cars after them) and which wheel: blood on it and its tracks (D-97).
    pub wheels: Vec<(usize, usize)>,
    shapes: HashMap<(u32, u32), Shape>,
    /// The Jolt vehicles' slots and the beam cars with flesh within `VEHICLE_NEAR` m this
    /// tick: only theirs are asked (most stand nowhere near any).
    near_vehs: Vec<usize>,
    near_beams: Vec<usize>,
    /// Whether the contact listener's sides are empty (nothing near anything).
    sides_clear: bool,
}

/// A vehicle is asked about flesh when one of flesh's bodies is this near its middle (m): the
/// dually's tyres stand 3.5 m from its middle, a body's parts 1.6 m from the one asked by.
const VEHICLE_NEAR: f32 = 8.0;

/// The tyres' soft press is off with `ROADKILL_TYRE=0` (a comparison: the wheels pass through
/// flesh and nothing pushes either way).
fn tyres_off() -> bool {
    std::env::var("ROADKILL_TYRE").is_ok_and(|v| v == "0")
}

/// One tyre this tick: whose (a Jolt vehicle's slot or a beam car's), which wheel, its pose
/// (a cylinder along its local Y), radius and half width, its share of the weight (N), and
/// the driver.
struct Tyre {
    jolt: Option<usize>,
    beam: Option<usize>,
    wheel: usize,
    at: Vec3,
    rot: Quat,
    radius: f32,
    half: f32,
    share: f32,
    driver: Option<u32>,
}

impl Game {
    /// Every tyre's press on the flesh it overlaps, before the cars and the world step.
    pub(crate) fn tyres_on_flesh(&mut self) {
        self.tyres.loads.clear();
        self.tyres.wheels.clear();
        self.tyres.near_vehs.clear();
        self.tyres.near_beams.clear();
        // flesh's bodies, each by one part it still has: none is 3 m from another of its parts
        let near: Vec<Vec3> = self
            .zombies
            .iter()
            .map(|z| &z.body)
            .chain(self.pieces.iter())
            .chain(self.corpses.iter())
            .filter_map(|b| {
                let i = (0..b.parts.len()).find(|&i| !b.spec.parts[i].cut)?;
                pose(&self.world, b.parts[i]).map(|q| q.0)
            })
            .collect();
        let close = |at: Vec3, d: f32| near.iter().any(|p| p.distance_squared(at) < d * d);
        for (slot, v) in self.vehs.iter().enumerate() {
            if pose(&self.world, v.built.chassis).is_some_and(|(c, _)| close(c, VEHICLE_NEAR)) {
                self.tyres.near_vehs.push(slot);
            }
        }
        for (car, c) in self.beams.iter().enumerate() {
            if close(c.body.frame().0, VEHICLE_NEAR) {
                self.tyres.near_beams.push(car);
            }
        }
        if tyres_off() {
            return;
        }
        let g = 9.81;
        let mut tyres = Vec::new();
        for &slot in &self.tyres.near_vehs {
            let v = &self.vehs[slot];
            let n = match v.built.vehicle {
                Ride::Car(id) => self.world.vehicle(id).map(|c| c.wheel_count()),
                Ride::Bike(id) => self.world.vehicle(id).map(|c| c.wheel_count()),
                Ride::Tracked(id) => self.world.vehicle(id).map(|c| c.wheel_count()),
            }
            .unwrap_or(0);
            if n == 0 {
                continue;
            }
            let share = self.struck_mass(v.built.chassis) * g / n as f32;
            for i in 0..n {
                let pose = match v.built.vehicle {
                    Ride::Car(id) => self
                        .world
                        .vehicle(id)
                        .ok()
                        .and_then(|c| c.wheel_world_transform(i)),
                    Ride::Bike(id) => self
                        .world
                        .vehicle(id)
                        .ok()
                        .and_then(|c| c.wheel_world_transform(i)),
                    Ride::Tracked(id) => self
                        .world
                        .vehicle(id)
                        .ok()
                        .and_then(|c| c.wheel_world_transform(i)),
                };
                let Some((p, q)) = pose else {
                    continue;
                };
                tyres.push(Tyre {
                    jolt: Some(slot),
                    beam: None,
                    wheel: i as usize,
                    at: Vec3::from(p),
                    rot: q.into(),
                    // (a front wheel's own size, D-142: the roller's drum)
                    radius: v.file.wheel_size(i as usize).0,
                    half: v.file.wheel_size(i as usize).1 * 0.5,
                    share,
                    driver: v.driver,
                });
            }
        }
        for &car in &self.tyres.near_beams {
            let c = &self.beams[car];
            let n = c.body.wheels.len();
            if n == 0 {
                continue;
            }
            let share = c.body.mass() * g / n as f32;
            for i in 0..n {
                let (at, rot) = c.body.wheel_pose(i);
                let w = &c.body.wheels[i];
                tyres.push(Tyre {
                    jolt: None,
                    beam: Some(car),
                    wheel: i,
                    at,
                    rot,
                    radius: w.radius,
                    half: w.width * 0.5,
                    share,
                    driver: c.driver,
                });
            }
        }
        let layers = [vehicle::FLESH];
        // (a body flattened already holds little more up, D-111's 2026-11-15 addition)
        let flat: HashSet<BodyId> = self
            .flats
            .iter()
            .flat_map(|f| f.bodies.iter().copied())
            .collect();
        for t in tyres {
            if !(t.at.is_finite() && t.radius > 0.05 && t.half > 0.02) {
                continue;
            }
            if !close(t.at, 3.0) {
                continue;
            }
            let key = ((t.half * 1000.0) as u32, (t.radius * 1000.0) as u32);
            if !self.tyres.shapes.contains_key(&key) {
                let Ok(s) = Shape::new_cylinder(t.half, t.radius) else {
                    continue;
                };
                self.tyres.shapes.insert(key, s);
            }
            let Some(shape) = self.tyres.shapes.get(&key) else {
                continue;
            };
            let query = oxijolt::CollideShape::new(shape, v3(t.at), t.rot.into());
            let filter = QueryFilter::new().object_layers(&layers);
            let Ok(mut hits) = self.world.collide_shape(&query, &filter) else {
                continue;
            };
            hits.retain(|h| h.penetration_depth > 0.0 && Vec3::from(h.normal).length() > 0.5);
            hits.sort_by_key(|h| h.body);
            for h in hits {
                let n = Vec3::from(h.normal).normalize();
                let at = Vec3::from(h.point_on_body);
                let f = (t.share / FLESH_GIVE * h.penetration_depth).min(t.share);
                let f = if flat.contains(&h.body) {
                    f.min(flat_holds())
                } else {
                    f
                };
                // the vehicle, held up by the flesh under it (up only: pushed along the slant
                // of a round part, a leg under the motorbike's tyre threw it over sideways)
                let up = Vec3::Y * f * n.y.max(0.0) * DT;
                if let Some(slot) = t.jolt {
                    if let Ok(mut b) = self.world.body_mut(self.vehs[slot].built.chassis) {
                        let _ = b.add_impulse_at_point(up.into(), v3(at));
                    }
                } else if let Some(car) = t.beam {
                    self.beams[car].body.push_wheel(t.wheel, up);
                }
                // the flesh, pushed out from under it as fast as clears the overlap at most
                let m = self
                    .world
                    .body(h.body)
                    .ok()
                    .and_then(|b| b.mass())
                    .unwrap_or(1.0);
                let push = (f * DT).min(m * h.penetration_depth / DT);
                if let Ok(mut b) = self.world.body_mut(h.body) {
                    let _ = b.add_impulse_at_point((-n * push).into(), v3(at));
                }
                self.tyres.loads.push((h.body, f * n.y.max(0.0), t.driver));
                let veh = t.jolt.or(t.beam.map(|c| self.vehs.len() + c)).unwrap_or(0);
                self.tyres.wheels.push((veh, t.wheel));
            }
        }
    }

    /// What the vehicles pressed on the moving bodies under them in the last tick (for the
    /// measures, `tests/roadkill.rs`): each body,
    /// how hard (N) and the driver. The tyres' soft press on flesh (downward), a Jolt wheel's
    /// suspension on whatever else it stands on, and a beam car's wheels and points (its points'
    /// downward push only). A body pressed in several places is listed once for each.
    #[cfg(test)]
    pub(crate) fn vehicle_loads(&self) -> Vec<(BodyId, f32, Option<u32>)> {
        let mut out = self.tyres.loads.clone();
        for v in &self.vehs {
            let wheels = match v.built.vehicle {
                Ride::Car(id) => self.world.vehicle(id).map(|c| c.wheels()),
                Ride::Bike(id) => self.world.vehicle(id).map(|c| c.wheels()),
                Ride::Tracked(id) => self.world.vehicle(id).map(|c| c.wheels()),
            }
            .unwrap_or_default();
            for w in wheels {
                if let Some(c) = w.contact {
                    if w.suspension_lambda > 0.0 {
                        out.push((c.body, w.suspension_lambda / DT, v.driver));
                    }
                }
            }
        }
        for c in &self.beams {
            for (b, imp) in c.body.wheels_pressed() {
                out.push((b, imp.length() / DT, c.driver));
            }
            for (b, imp) in c.body.pushed() {
                if imp.y < 0.0 {
                    out.push((b, -imp.y / DT, c.driver));
                }
            }
        }
        out
    }
}

impl Game {
    /// Zombies a tyre bore down on in the last tick, trunk or head, harder than `CRUSH`: dead,
    /// the head popped if it was the head, counted to the driver as a car's kill.
    pub(crate) fn crushed(&mut self) {
        const TRUNK: [usize; 4] = [h::PELVIS, h::ABDOMEN, h::CHEST, h::HEAD];
        let mut crushed = Vec::new();
        for (z, zb) in self.zombies.iter().enumerate() {
            if zb.gibbed || zb.brain.is_none() {
                continue;
            }
            let mut best: Option<(usize, f32, Option<u32>, Option<(usize, usize)>)> = None;
            for (k, &(b, n, by)) in self.tyres.loads.iter().enumerate() {
                if n <= CRUSH || best.is_some_and(|x| n <= x.1) {
                    continue;
                }
                if let Some(&p) = TRUNK
                    .iter()
                    .find(|&&p| zb.body.parts[p] == b && !zb.body.spec.parts[p].cut)
                {
                    best = Some((p, n, by, self.tyres.wheels.get(k).copied()));
                }
            }
            if let Some(b) = best {
                crushed.push((z, b));
            }
        }
        for (z, (part, n, by, wheel)) in crushed {
            let Some((at, _)) = pose(&self.world, self.zombies[z].body.parts[part]) else {
                continue;
            };
            let was = self.zombie_alive(z);
            println!(
                "play: a zombie was crushed under a tyre, its {} ({n:.0} N)",
                h::PARTS[part].name
            );
            // (whose tyre, for the blood on it and its tracks, D-97)
            let tyre = |e: &mut Value| {
                if let Some((veh, w)) = wheel {
                    e["veh"] = json!(veh);
                    e["wheel"] = json!(w);
                }
            };
            if part == h::HEAD {
                let mut e = self.cut_news(&self.zombies[z].body, part, at, Vec3::NEG_Y, by);
                tyre(&mut e);
                self.event("cut", at, e);
                if let Err(e) = self.cut_zombie(z, part) {
                    eprintln!("play: a head crushed: {e}");
                }
            } else {
                if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                    r.stop_motors();
                }
                self.zombies[z].brain = None;
                let floor = self.floor_under(at);
                let mut e = json!({"part": h::PARTS[part].name, "floor": floor});
                if let Some(by) = by {
                    e["by"] = json!(by);
                }
                tyre(&mut e);
                self.event("crush", at, e);
            }
            self.tally_zombie(z, was, "zombies_car", by);
        }
    }
}

/// A Jolt vehicle's chassis and panels meet flesh with `FLESH_SCALE` of their inverse mass
/// and inertia, as if five times heavier (Jolt's contact settings, set by `FleshContacts`),
/// and a beam car's points the same (`BeamBody::soft`): a corpse or a leg under a car's belly
/// or against its plow is shoved aside, and the car feels it less.
pub(crate) const FLESH_SCALE: f32 = 0.2;

/// The bodies `FleshContacts` tells apart this step: every Jolt vehicle's chassis and panels
/// still on it, and all flesh (zombies, their pieces, the dead).
#[derive(Default)]
struct Sides {
    vehicles: HashSet<BodyId>,
    flesh: HashSet<BodyId>,
}

/// The world's contact listener (D-93): a vehicle against flesh scaled by `FLESH_SCALE` on
/// the vehicle's side. Its sets are written between steps (`Game::flesh_sides`), so what it
/// decides depends only on the contact and data fixed for the step.
#[derive(Default)]
pub(crate) struct FleshContacts {
    sides: std::sync::RwLock<Sides>,
    /// Pairs that pass through each other (D-102): a thing still held where it was made and
    /// what it stood in or against then (the wall it hangs on, the building corner a signal's
    /// pole stood in, the ground). The weld holds it; once it gives, the pair meets again.
    apart: std::sync::RwLock<HashSet<(BodyId, BodyId)>>,
    /// The bodies fading out (D-130's addition) and what moves near them.
    sinking: std::sync::RwLock<Sinking>,
    /// Cage cars' cabin panels and every vehicle's parts (D-202 step two): the two never meet,
    /// a vehicle's parts meet the cage's points instead.
    cabins: std::sync::RwLock<(HashSet<BodyId>, std::sync::Arc<HashSet<BodyId>>)>,
    /// The flesh a vehicle's chassis or panel touched in the step (`Game::run_over` takes it):
    /// a vehicle gibs or takes a limb off only a zombie it met (rpmgib: one passed 2.2 m off
    /// the car's line came apart as its own foot swung within reach of the old distance rule).
    touched: std::sync::Mutex<HashSet<BodyId>>,
    /// A test's bodies whose new contacts are printed (`CONTACT`), with their names.
    #[cfg(test)]
    pub(crate) trace: std::sync::RwLock<std::collections::HashMap<BodyId, String>>,
}

/// A fading body's parts meet only the things that move near it (`near`, found by the game
/// between steps), and of those not one under it: the ground, the town and whatever it lies on
/// (a car's roof, another body) do not hold it up, so it sinks through them; what rests on it
/// or comes at it from the side meets it as before.
#[derive(Default)]
struct Sinking {
    parts: HashSet<BodyId>,
    near: HashSet<BodyId>,
}

/// A contact's normal (body 2 out of body 1) this near straight up or down has the one body
/// under the other (cos 60 degrees).
const UNDER: f32 = 0.5;

/// The scale is off with `ROADKILL_HULL=0` (a comparison).
fn hull_off() -> bool {
    std::env::var("ROADKILL_HULL").is_ok_and(|v| v == "0")
}

impl FleshContacts {
    /// A sinking body's contact with anything but a thing that moves near it and is not under
    /// it reports and does not push (`Sinking`).
    fn sink_through(&self, m: &oxijolt::ContactManifold, s: &mut oxijolt::ContactSettings) {
        let Ok(sinking) = self.sinking.read() else {
            return;
        };
        if sinking.parts.is_empty() {
            return;
        }
        let (a, b) = (m.pair.body1, m.pair.body2);
        // (body 2 out of body 1 downward: body 2 is under body 1)
        let through = if sinking.parts.contains(&a) {
            !sinking.near.contains(&b) || m.normal.y < -UNDER
        } else if sinking.parts.contains(&b) {
            !sinking.near.contains(&a) || m.normal.y > UNDER
        } else {
            false
        };
        if through {
            let _ = s.set_is_sensor(true);
        }
    }

    fn scale(&self, m: &oxijolt::ContactManifold, s: &mut oxijolt::ContactSettings) {
        self.sink_through(m, s);
        let Ok(sides) = self.sides.read() else {
            return;
        };
        let (a, b) = (m.pair.body1, m.pair.body2);
        if sides.vehicles.contains(&a) && sides.flesh.contains(&b) {
            let _ = s.set_inverse_mass_scale1(FLESH_SCALE);
            let _ = s.set_inverse_inertia_scale1(FLESH_SCALE);
            self.touch(b);
        } else if sides.vehicles.contains(&b) && sides.flesh.contains(&a) {
            let _ = s.set_inverse_mass_scale2(FLESH_SCALE);
            let _ = s.set_inverse_inertia_scale2(FLESH_SCALE);
            self.touch(a);
        }
    }

    fn touch(&self, flesh: BodyId) {
        if let Ok(mut t) = self.touched.lock() {
            t.insert(flesh);
        }
    }

    /// The flesh a vehicle touched since the last call (`touched`); `None` while the vehicles'
    /// side of the contacts is not told apart (`ROADKILL_HULL=0`), when nothing can be known.
    pub(crate) fn take_touched(&self) -> Option<HashSet<BodyId>> {
        let t = self
            .touched
            .lock()
            .map(|mut t| std::mem::take(&mut *t))
            .unwrap_or_default();
        (!hull_off()).then_some(t)
    }
}

impl FleshContacts {
    /// The cabin panels and the vehicles' parts that do not meet them (D-202 step two).
    pub(crate) fn set_cabins(
        &self,
        cabins: HashSet<BodyId>,
        parts: std::sync::Arc<HashSet<BodyId>>,
    ) {
        if let Ok(mut c) = self.cabins.write() {
            *c = (cabins, parts);
        }
    }

    /// `a` and `b` pass through each other until `release` (D-102).
    pub(crate) fn keep_apart(&self, a: BodyId, b: BodyId) {
        if let Ok(mut p) = self.apart.write() {
            p.insert((a, b));
        }
    }

    /// `parts` sink through what is under them (D-130's addition), until `unsink`.
    pub(crate) fn sink(&self, parts: &[BodyId]) {
        if let Ok(mut s) = self.sinking.write() {
            s.parts.extend(parts.iter().copied());
        }
    }

    pub(crate) fn unsink(&self, parts: &[BodyId]) {
        if let Ok(mut s) = self.sinking.write() {
            for p in parts {
                s.parts.remove(p);
            }
        }
    }

    /// The things that move near the sinking bodies now.
    pub(crate) fn near_sinking(&self, near: HashSet<BodyId>) {
        if let Ok(mut s) = self.sinking.write() {
            s.near = near;
        }
    }

    /// Everything kept apart from `a` meets it again (D-102).
    pub(crate) fn release(&self, a: BodyId) {
        if let Ok(mut p) = self.apart.write() {
            p.retain(|&(x, y)| x != a && y != a);
        }
    }
}

impl oxijolt::ContactListener for FleshContacts {
    fn contact_validate(&self, c: &oxijolt::ContactCandidate) -> oxijolt::ValidateResult {
        #[cfg(test)]
        if let Ok(t) = self.trace.read()
            && !t.is_empty()
            && [c.body1, c.body2]
                .iter()
                .any(|b| t.get(b).is_some_and(|n| !n.starts_with('~')))
        {
            // (a name starting `~` only names its body)
            let name = |b: &BodyId| t.get(b).cloned().unwrap_or(format!("{b:?}"));
            println!("CONTACT {} with {}", name(&c.body1), name(&c.body2));
        }
        let apart = self.apart.read().is_ok_and(|p| {
            !p.is_empty() && (p.contains(&(c.body1, c.body2)) || p.contains(&(c.body2, c.body1)))
        });
        let cabin = !apart
            && self.cabins.read().is_ok_and(|k| {
                !k.0.is_empty()
                    && ((k.0.contains(&c.body1) && k.1.contains(&c.body2))
                        || (k.0.contains(&c.body2) && k.1.contains(&c.body1)))
            });
        if apart || cabin {
            oxijolt::ValidateResult::RejectAllContactsForThisBodyPair
        } else {
            oxijolt::ValidateResult::AcceptAllContactsForThisBodyPair
        }
    }

    fn contact_added(&self, m: &oxijolt::ContactManifold, s: &mut oxijolt::ContactSettings) {
        self.scale(m, s);
    }

    fn contact_persisted(&self, m: &oxijolt::ContactManifold, s: &mut oxijolt::ContactSettings) {
        self.scale(m, s);
    }
}

impl Game {
    /// The flesh a Jolt vehicle touched in the step (`Game::run_over`): what its chassis and
    /// panels met (`FleshContacts::touched`) and what its wheels stand on, since Jolt's wheels
    /// are casts, not bodies, and meet no listener (the bus's tyres over the horde at the lots'
    /// corner); `None` when nothing can be known (`ROADKILL_HULL=0`).
    pub(crate) fn touched_flesh(&self) -> Option<HashSet<BodyId>> {
        let mut t = self.flesh_contacts.take_touched()?;
        for &slot in &self.tyres.near_vehs {
            let v = &self.vehs[slot];
            let wheels = match v.built.vehicle {
                Ride::Car(id) => self.world.vehicle(id).map(|c| c.wheels()),
                Ride::Bike(id) => self.world.vehicle(id).map(|c| c.wheels()),
                Ride::Tracked(id) => self.world.vehicle(id).map(|c| c.wheels()),
            }
            .unwrap_or_default();
            t.extend(wheels.iter().filter_map(|w| w.contact.map(|c| c.body)));
        }
        Some(t)
    }

    /// The vehicles' bodies and the flesh for the contact listener, before the step.
    pub(crate) fn flesh_sides(&mut self) {
        if hull_off() {
            return;
        }
        // (nothing near anything: the sides emptied once)
        if self.tyres.near_vehs.is_empty() && self.tyres.near_beams.is_empty() {
            if !self.tyres.sides_clear {
                for c in &mut self.beams {
                    c.body.soft.clear();
                }
                if let Ok(mut s) = self.flesh_contacts.sides.write() {
                    s.vehicles.clear();
                    s.flesh.clear();
                }
                self.tyres.sides_clear = true;
            }
            return;
        }
        self.tyres.sides_clear = false;
        let vehicles: HashSet<BodyId> = self
            .tyres
            .near_vehs
            .iter()
            .map(|&slot| &self.vehs[slot])
            .flat_map(|v| {
                std::iter::once(v.built.chassis).chain(
                    v.built
                        .panels
                        .iter()
                        // (but a bed that carries what is put in it, D-133: the dead lying in the
                        // dump truck's bed weigh on it what they weigh)
                        .filter(|p| p.weld.is_some() && !crate::dump::carries(v.model, &p.id))
                        .map(|p| p.body),
                )
            })
            .collect();
        let flesh: HashSet<BodyId> = self
            .zombies
            .iter()
            .map(|z| &z.body)
            .chain(self.pieces.iter())
            .chain(self.corpses.iter())
            .chain(self.tidy.fading.iter().map(|f| &f.body))
            .flat_map(|b| b.parts.iter().copied())
            .collect();
        // (and the beam cars' points meet it as theirs do, D-71, scaled the same way)
        for (car, c) in self.beams.iter_mut().enumerate() {
            if self.tyres.near_beams.contains(&car) {
                c.body.soft = flesh.clone();
                c.body.soft_scale = FLESH_SCALE;
            } else {
                c.body.soft.clear();
            }
        }
        if let Ok(mut s) = self.flesh_contacts.sides.write() {
            s.vehicles = vehicles;
            s.flesh = flesh;
        }
    }
}

/// A tyre bearing down on a body harder than this flattens it (N, D-142's addition; the owner,
/// 2026-11-10: "steamroller shouldnt crush boxes, but should flatten zombies"). A tyre's press is
/// never more than its share of its vehicle's weight, so this says whose tyres flatten: the
/// steamroller's drum (27.8 kN a half), the loaded trailer's (33.9), and since D-111's
/// 2026-11-15 addition the heavy vehicles' too, the bus's (18.4), the dump truck's (13.5), the
/// dozer's road wheels (13.4) and the monster truck's (11.1); no car's (the limo's rear 9.1 at
/// most, the dually 6.6, the sedan 3.0), whose tyres crush as before. It was 20 kN, over the
/// heavy vehicles': a body pinched under the bus's tyre held it up with the tyre's whole share,
/// as a rock would.
pub(crate) const FLATTEN: f32 = 10_000.0;
/// How thin a flattened part lies (half its thickness, m).
const FLAT_HALF: f32 = 0.03;
/// The most a flattened part holds a tyre up (N; D-111's 2026-11-15 addition): it is crushed
/// already, so it holds about what two-thirds of a sedan's tyre carries, and no more under a
/// heavier one. A slab 6 cm thick had held a tyre up as a body does, with up to its whole share:
/// the bus at full lock at 40 km/h over the horde, the bodies flattened, lifted an inside wheel
/// in 7 of 10 starts and rolled in 1; capped, in 2 of 10, at the far kerb, and rolled in none.
pub(crate) const FLAT_HOLDS: f32 = 2_000.0;
/// The most flattened bodies kept in the world; past it the oldest goes.
pub(crate) const FLATS_MOST: usize = 24;
/// The collision groups a flattened body's pieces share (one each, so its pieces never meet each
/// other, as its ragdoll's parts did not): counted on from here, clear of the vehicles' slots.
const FLAT_GROUP: u32 = 1 << 30;

/// `FLATTEN`, or in a test run `ROADKILL_FLATTEN` (N) for a comparison.
fn flatten_bar() -> f32 {
    #[cfg(test)]
    if let Some(n) = std::env::var("ROADKILL_FLATTEN")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return n;
    }
    FLATTEN
}

/// `FLAT_HOLDS`, or in a test run `ROADKILL_FLAT_HOLDS` (N) for a comparison.
fn flat_holds() -> f32 {
    #[cfg(test)]
    if let Some(n) = std::env::var("ROADKILL_FLAT_HOLDS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return n;
    }
    FLAT_HOLDS
}

impl Game {
    /// Bodies a tyre bore down on in the last tick harder than `FLATTEN`, a zombie's (alive or
    /// dead) or the remains': each flattened where it lies (`flatten_body`), a living zombie counted
    /// to the driver as a car's kill. A body under a lighter tyre is as before (`crushed`).
    pub(crate) fn flattened(&mut self) {
        let heavy: Vec<(BodyId, f32, Option<u32>, Option<(usize, usize)>)> = self
            .tyres
            .loads
            .iter()
            .enumerate()
            .filter(|(_, l)| l.1 > flatten_bar())
            .map(|(k, l)| (l.0, l.1, l.2, self.tyres.wheels.get(k).copied()))
            .collect();
        if heavy.is_empty() {
            return;
        }
        let under = |parts: &[BodyId]| {
            heavy
                .iter()
                .filter(|h| parts.contains(&h.0))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .copied()
        };
        // (one that came apart too: what is left of it is the remains, D-111's 2026-11-15
        // addition; skipped before, a trunk under the bus's tyre held it up as a rock would)
        let zs: Vec<(usize, (BodyId, f32, Option<u32>, Option<(usize, usize)>))> =
            (0..self.zombies.len())
                .filter_map(|z| under(&self.zombies[z].body.parts).map(|h| (z, h)))
                .collect();
        for (z, (_, n, by, wheel)) in zs.into_iter().rev() {
            let was = self.zombie_alive(z);
            if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                r.stop_motors();
            }
            self.zombies[z].brain = None;
            self.tally_zombie(z, was, "zombies_car", by);
            let zb = self.zombies.remove(z);
            if let Err(e) = self.flatten_body(zb.body, n, by, wheel) {
                eprintln!("play: a body flattened: {e}");
            }
        }
        let ps: Vec<(usize, (BodyId, f32, Option<u32>, Option<(usize, usize)>))> =
            (0..self.pieces.len())
                .filter_map(|i| under(&self.pieces[i].parts).map(|h| (i, h)))
                .collect();
        for (i, (_, n, by, wheel)) in ps.into_iter().rev() {
            let b = self.pieces.remove(i);
            if let Err(e) = self.flatten_body(b, n, by, wheel) {
                eprintln!("play: remains flattened: {e}");
            }
        }
    }

    /// `body` flattened where it lies under a tyre that bore `n` N on it: each of its parts a flat
    /// slab of the part's own mass in its place and turn, the part's own axis that stands most
    /// upright squashed to `FLAT_HALF` (the drum's weight comes down on it), set on the ground
    /// under it; drawn as the part was, squashed the same way (the page's `squash`), bloodied.
    /// The ragdoll goes; the slabs are free bodies on flesh's layer, a car meets them as it meets
    /// flesh (D-93), and they share a collision group so they never meet each other.
    pub(crate) fn flatten_body(
        &mut self,
        body: h::Body,
        n: f32,
        by: Option<u32>,
        wheel: Option<(usize, usize)>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let objs: Vec<usize> = (0..self.objs.len())
            .filter(|&i| {
                self.objs[i].alive && self.objs[i].body.is_some_and(|b| body.parts.contains(&b))
            })
            .collect();
        let table = GroupFilterTableBuilder::new(1)?.build();
        let group = CollisionGroup::new(&table, FLAT_GROUP + self.flat_count, 0)?;
        self.flat_count = self.flat_count.wrapping_add(1) % (1 << 20);
        let mut flat = Flat {
            bodies: Vec::new(),
            objs: Vec::new(),
        };
        let mut at = None;
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for (i, &part) in body.parts.iter().enumerate() {
            if body.spec.parts[i].cut {
                continue;
            }
            // (a part of a solid piece where it lies in it, its own share of its mass, D-168's
            // additions)
            let Some((p, q)) = self.part_pose(&body, i) else {
                continue;
            };
            let mass = self.part_mass(&body, i).unwrap_or(5.0);
            let half = match body.spec.parts[i].geometry {
                h::Geometry::Capsule {
                    half_height,
                    radius,
                } => Vec3::new(radius, half_height + radius, radius),
                h::Geometry::Box(b) => b,
            };
            // (the part's own axis most upright as it lies is the one the weight squashes)
            let k = (0..3)
                .max_by(|&a, &b| (q * axes[a]).y.abs().total_cmp(&(q * axes[b]).y.abs()))
                .unwrap_or(1);
            let mut thin = half;
            thin[k] = FLAT_HALF.min(half[k]);
            let up = (0..3).map(|j| (q * axes[j]).y.abs() * thin[j]).sum::<f32>();
            let floor = self.floor_under(p);
            let place = Vec3::new(p.x, floor + up + 0.005, p.z);
            at.get_or_insert(place);
            let slab = self.world.create_body(
                &Shape::new_box(thin.into())?,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(place.x, place.y, place.z))
                    .rotation(q.into())
                    .mass(mass)
                    .friction(1.0)
                    .object_layer(vehicle::FLESH)
                    .collision_group(group.clone()),
            )?;
            // (drawn as the part was, squashed along that axis; a solid piece's part by its name,
            // at its own middle, D-168's additions)
            let solid = crate::solid::is_solid(&body);
            let mut vis = objs
                .iter()
                .find(|&&o| {
                    self.objs[o].body == Some(part)
                        && (!solid
                            || self.objs[o]
                                .parts
                                .first()
                                .is_some_and(|v| v.colour["part"] == h::PARTS[i].name))
                })
                .and_then(|&o| self.objs[o].parts.first().cloned())
                .map(|mut v| {
                    if solid {
                        v.at = Vec3::ZERO;
                        v.rot = Quat::IDENTITY;
                    }
                    v
                })
                .unwrap_or(Vis {
                    kind: "box",
                    dims: thin.into(),
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"p": 3}),
                });
            if vis.kind == "mesh" {
                let mut squash = [1.0f32; 3];
                squash[k] = thin[k] / half[k];
                vis.colour["squash"] = json!(squash);
            } else {
                vis.kind = "box";
                vis.dims = thin.into();
            }
            vis.colour["blood"] = json!(1);
            let o = self.add_obj(Some(slab), None, vec![vis]);
            self.objs[o].mat = "flesh";
            flat.bodies.push(slab);
            flat.objs.push(o);
        }
        self.gore.forget(&body.parts);
        self.erase_body_quiet(body, objs);
        let at = at.unwrap_or(Vec3::ZERO);
        println!("play: a body flattened under a tyre ({n:.0} N)");
        let mut e = json!({"part": "flat", "floor": at.y, "flat": true});
        if let Some(by) = by {
            e["by"] = json!(by);
        }
        if let Some((veh, w)) = wheel {
            e["veh"] = json!(veh);
            e["wheel"] = json!(w);
        }
        self.event("crush", at, e);
        self.flats.push_back(flat);
        while self.flats.len() > FLATS_MOST {
            if let Some(old) = self.flats.pop_front() {
                for o in old.objs {
                    self.remove_obj(o);
                }
            }
        }
        Ok(())
    }
}
