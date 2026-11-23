//! The gravity wand's right button, the eraser (D-95; the owner: "i think it should hold to
//! charge for a while and become an eraser bfg9000 blast, it gets sent out and anything it gets
//! close to, gets zapped out of existence, good for cleanup", then "the grav right click hold
//! should be more like 5 seconds long, watching it grow brighter, but fizzle if released before
//! ready. and if you hold onto it for 10s without letting go, it blows yourself up as if
//! bfg-ing yourself and everything around you").
//!
//! Held, it charges `READY` s (the page draws the wand growing brighter). Let go sooner and it
//! fizzles. Let go once charged and a ball leaves the wand along your look at `SPEED` m/s, a
//! body untouched by its weight that lasts `LIFE` s; each tick before the step, everything that
//! moves within `REACH` m of it (`Game::erasable`) is taken out of the world: zombies whole,
//! limbs and remains, dead players' bodies, crates and loose pieces, vehicles (their occupants
//! with them), the spider, players (who die, leave no body and start again). The world stops
//! it, and it goes off there. Held to `SELF_AT` s, it goes off in your hand: you and everything
//! within `SELF_REACH` m. No cooldown but the charge. A Jolt vehicle erased is made again new
//! where it first stood after `CARS_BACK` s (if nothing has filled its slot), as a wrecked
//! police car is replaced (D-31) and the shop makes cars again (D-36); the spider erased is
//! stood up again away from everyone at once, as its own death's `spider_again` does.

use super::*;

/// Seconds held before it is ready, and before it goes off in your hand.
pub(crate) const READY: f32 = 5.0;
pub(crate) const SELF_AT: f32 = 10.0;
/// The ball: its speed (m/s), how long it lasts (s), its radius (m), what it erases within
/// (m); what going off in your hand erases within (m).
pub(crate) const SPEED: f32 = 6.0;
pub(crate) const LIFE: f32 = 7.0;
const RADIUS: f32 = 0.35;
pub(crate) const REACH: f32 = 2.5;
pub(crate) const SELF_REACH: f32 = 6.0;
/// An erased vehicle is made again after this long, s.
pub(crate) const CARS_BACK: f32 = 30.0;
/// The ball leaves its maker alone this long (s): it starts in their hand.
const MAKER_SAFE: f32 = 1.0;

/// A ball in flight: whose (id), its body and drawn object, the tick it left, what it has
/// erased.
pub(crate) struct Ball {
    pub(crate) by: u32,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) from: u64,
    pub(crate) erased: u32,
}

/// A vehicle erased: its slot, model, paint, where it first stood (its floor's point and
/// heading in degrees), and the tick it is due back.
pub(crate) struct Gone {
    pub(crate) slot: usize,
    pub(crate) model: &'static str,
    pub(crate) paint: Option<String>,
    pub(crate) home: (Vec3, f32),
    pub(crate) due: u64,
    /// The factory's numbers it had (D-149; D-156's addition: they come back with it).
    pub(crate) spec: Option<crate::factory::Spec>,
}

/// What an eraser takes: a zombie, remains, a dead player's body, a vehicle, the spider, a
/// loose thing (its object), a player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Erasable {
    Zombie(usize),
    Piece(usize),
    Corpse(usize),
    Vehicle(usize),
    Spider(usize),
    Thing(usize),
    Player(usize),
}

impl Game {
    /// Player `k`'s right button with the gravity wand, `held` whether it is down (D-95).
    pub(crate) fn eraser_button(&mut self, k: usize, eye: Vec3, look: Vec3, held: bool) {
        let tick = self.tick;
        let id = self.players[k].id;
        let h = &mut self.players[k].hand;
        if !held {
            h.spent = false;
            let Some(from) = h.erase_from.take() else {
                return;
            };
            let t = (tick - from) as f32 * DT;
            if t >= READY {
                self.ball(k, eye, look);
            } else {
                let at = self.wand_tip(k).unwrap_or(eye);
                self.event("fizzle", at, json!({"by": id, "t": t}));
            }
            return;
        }
        if h.spent {
            return;
        }
        let from = *h.erase_from.get_or_insert(tick);
        if from == tick {
            let at = self.wand_tip(k).unwrap_or(eye);
            self.event("erase_charge", at, json!({"by": id}));
        }
        let t = (tick - from) as f32 * DT;
        if (tick - from) == (READY / DT).round() as u64 {
            let at = self.wand_tip(k).unwrap_or(eye);
            self.event("erase_ready", at, json!({"by": id}));
        }
        if t >= SELF_AT {
            let h = &mut self.players[k].hand;
            h.erase_from = None;
            h.spent = true;
            println!("play: player {id}'s eraser went off in their hand");
            self.event(
                "erase_blast",
                eye,
                json!({"by": id, "r": SELF_REACH, "self": true}),
            );
            let n = self.erase_round(eye, SELF_REACH, None, id);
            println!("play: it erased {n}");
        }
    }

    /// Player `k`'s eraser let go charged: the ball along `look`.
    fn ball(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let by = self.players[k].id;
        // (from the wand's tip toward where your line of sight meets, D-106)
        let (at, look) = self.from_the_tip(k, eye, look, SPEED * LIFE, 0.9);
        let Ok(shape) = Shape::new_sphere(RADIUS) else {
            return;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .linear_velocity((look * SPEED).into())
                .mass(5.0)
                .gravity_factor(0.0)
                .motion_quality(MotionQuality::LinearCast)
                .allow_sleeping(false),
        ) else {
            return;
        };
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "ball",
                dims: [RADIUS, REACH, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"fx": "eraser", "who": by}),
            }],
        );
        self.balls.push(Ball {
            by,
            body,
            obj,
            from: self.tick,
            erased: 0,
        });
        self.event("erase_ball", at, json!({"by": by, "r": REACH}));
        println!("play: player {by} let an eraser go");
    }

    /// Each tick before the step: each ball erases what is near it, goes off on the world, or
    /// fades at the end of its life; erased vehicles come back when due.
    pub(crate) fn balls(&mut self) {
        let mut i = 0;
        while i < self.balls.len() {
            let (by, body, from) = (self.balls[i].by, self.balls[i].body, self.balls[i].from);
            let Some((at, vel)) = self
                .world
                .body(body)
                .ok()
                .map(|b| (Vec3::from(b.position()), Vec3::from(b.linear_velocity())))
            else {
                self.balls.remove(i);
                continue;
            };
            let age = (self.tick - from) as f32 * DT;
            let maker = (age < MAKER_SAFE)
                .then(|| self.players.iter().position(|p| p.id == by))
                .flatten();
            let n = self.erase_round(at, REACH, maker, by);
            self.balls[i].erased += n;
            // the world ahead: it goes off there
            let ahead = vel.normalize_or(Vec3::Z) * (vel.length() * DT * 1.5 + RADIUS);
            let ray = oxijolt::RayCast::new(v3(at), ahead.into());
            let layers = [oxijolt::ObjectLayer::NON_MOVING];
            let wall = self
                .world
                .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
                .ok()
                .flatten()
                .is_some();
            if wall || age > LIFE {
                let erased = self.balls[i].erased;
                self.event(
                    "erase_blast",
                    at,
                    json!({"by": by, "r": REACH, "wall": wall, "erased": erased}),
                );
                if wall {
                    let more = self.erase_round(at, REACH, None, by);
                    self.balls[i].erased += more;
                }
                println!(
                    "play: player {by}'s eraser {} after {age:.1} s, {} erased",
                    if wall {
                        "went off on the world"
                    } else {
                        "faded"
                    },
                    self.balls[i].erased
                );
                let b = self.balls.remove(i);
                self.remove_obj(b.obj);
                continue;
            }
            // (it keeps its pace: a body it brushes does not slow it)
            if let Ok(mut b) = self.world.body_mut(body) {
                let want = vel.normalize_or(Vec3::Z) * SPEED;
                let _ = b.add_impulse(((want - vel) * 5.0).into());
            }
            i += 1;
        }
        self.cars_back();
    }

    /// What moves within `r` of `at`: each thing the eraser takes, once (`but`: a player left
    /// alone).
    pub(crate) fn erasable(&self, at: Vec3, r: f32, but: Option<usize>) -> Vec<Erasable> {
        let mut out: Vec<Erasable> = Vec::new();
        let add = |e: Erasable, out: &mut Vec<Erasable>| {
            if !out.contains(&e) {
                out.push(e);
            }
        };
        let mut skip = self.erase_skip();
        // (nor, while it leaves, the car its maker rides in)
        if let Some(k) = but {
            skip.extend(self.own_bodies(k));
        }
        let hits = Shape::new_sphere(r)
            .ok()
            .and_then(|s| {
                let q = oxijolt::CollideShape::new(&s, v3(at), oxijolt::Quat::IDENTITY);
                self.world.collide_shape(&q, &QueryFilter::new()).ok()
            })
            .unwrap_or_default();
        let mut bodies: Vec<BodyId> = Vec::new();
        for h in hits {
            if !bodies.contains(&h.body) {
                bodies.push(h.body);
            }
        }
        for b in bodies {
            if skip.contains(&b) {
                continue;
            }
            let moves = self
                .world
                .body(b)
                .is_ok_and(|x| x.motion_type() == MotionType::Dynamic);
            if !moves {
                continue;
            }
            if let Some(z) = self.zombies.iter().position(|z| z.body.parts.contains(&b)) {
                add(Erasable::Zombie(z), &mut out);
            } else if let Some(p) = self.pieces.iter().position(|q| q.parts.contains(&b)) {
                add(Erasable::Piece(p), &mut out);
            } else if let Some(c) = self.corpses.iter().position(|q| q.parts.contains(&b)) {
                add(Erasable::Corpse(c), &mut out);
            } else if let Some(s) = self.vehs.iter().position(|v| {
                v.built.chassis == b
                    || v.built
                        .panels
                        .iter()
                        .any(|p| p.body == b && p.weld.is_some())
                    || v.seat.as_ref().is_some_and(|s| s.body == b)
            }) {
                add(Erasable::Vehicle(s), &mut out);
            } else if let Some(i) = self.spiders.iter().position(|h| {
                let sp = &h.spider;
                [sp.torso, sp.abdomen].contains(&b) || sp.segments.contains(&b)
            }) {
                add(Erasable::Spider(i), &mut out);
            } else if let Some(o) = self.objs.iter().position(|o| {
                o.alive && o.body == Some(b) && o.puppet.is_none() && o.fixed.is_none()
            }) {
                add(Erasable::Thing(o), &mut out);
            }
        }
        // players on foot whose body is within it (anywhere from their feet to their head)
        for (j, p) in self.players.iter().enumerate() {
            if Some(j) == but || p.mode != Mode::Walk {
                continue;
            }
            let Some(feet) = p
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
            else {
                continue;
            };
            let up = (at.y - feet.y).clamp(0.0, HEIGHT);
            if (feet + Vec3::Y * up).distance(at) < r + 0.3 {
                add(Erasable::Player(j), &mut out);
            }
        }
        out
    }

    /// What the eraser never takes though it moves: the barrels, the lamps' posts, guns and wands
    /// lying, the range's steel, swords and pulses in flight, the balls themselves.
    fn erase_skip(&self) -> Vec<BodyId> {
        let obj_body = |o: usize| self.objs.get(o).and_then(|o| o.body);
        self.barrels
            .iter()
            .map(|b| b.body)
            .chain(self.posts.iter().map(|p| p.body))
            .chain(self.guns.iter().filter_map(|g| obj_body(g.0)))
            .chain(self.range.plates.iter().map(|p| p.body))
            .chain(self.thrown.iter().map(|t| t.body))
            // (and the wands lying loose, D-169)
            .chain(self.loose_bodies())
            .chain(self.pulses.iter().map(|p| p.body))
            .chain(self.balls.iter().map(|b| b.body))
            // (a body fading out is already going, D-130's addition)
            .chain(self.fading_parts())
            .collect()
    }

    /// Everything erasable within `r` of `at` taken out of the world, by player `by` (`but`: a
    /// player left alone); how many things.
    pub(crate) fn erase_round(&mut self, at: Vec3, r: f32, but: Option<usize>, by: u32) -> u32 {
        let found = self.erasable(at, r, but);
        if found.is_empty() {
            return 0;
        }
        let n = found.len() as u32;
        // vehicles first (their people come out of them, and are erased standing), then players;
        // the rest by kind from the highest index down, so the lower ones stay where they are
        let mut order = found.clone();
        order.sort_by_key(|e| match *e {
            Erasable::Vehicle(s) => (0, usize::MAX - s),
            Erasable::Player(j) => (1, usize::MAX - j),
            Erasable::Spider(i) => (2, usize::MAX - i),
            Erasable::Zombie(z) => (3, usize::MAX - z),
            Erasable::Piece(p) => (4, usize::MAX - p),
            Erasable::Corpse(c) => (5, usize::MAX - c),
            Erasable::Thing(o) => (6, usize::MAX - o),
        });
        for e in order {
            self.erase(e, by);
        }
        // whoever stood in a vehicle just erased
        if found.iter().any(|e| matches!(e, Erasable::Vehicle(_))) {
            for e in self.erasable(at, r, but) {
                if let Erasable::Player(j) = e {
                    self.erase(Erasable::Player(j), by);
                }
            }
        }
        n
    }

    /// One thing taken out of the world by player `by`'s eraser.
    pub(crate) fn erase(&mut self, e: Erasable, by: u32) {
        let gone_objs = |g: &Game, bodies: &[BodyId]| -> Vec<usize> {
            (0..g.objs.len())
                .filter(|&i| g.objs[i].alive && g.objs[i].body.is_some_and(|b| bodies.contains(&b)))
                .collect()
        };
        match e {
            Erasable::Zombie(z) => {
                let was = self.zombie_alive(z);
                self.tally_zombie_gone(was, by);
                let body = self.zombies.remove(z).body;
                let objs = gone_objs(self, &body.parts);
                self.erase_body(body, objs);
            }
            Erasable::Piece(p) => {
                let body = self.pieces.remove(p);
                let objs = gone_objs(self, &body.parts);
                self.erase_body(body, objs);
            }
            Erasable::Corpse(c) => {
                // (whoever is still watching from it looks from where it was)
                let body = self.corpses.remove(c);
                let objs = gone_objs(self, &body.parts);
                for p in self.players.iter_mut() {
                    if let Mode::Dead { obj, t } = p.mode
                        && objs.contains(&obj)
                    {
                        p.mode = Mode::Dead { obj: usize::MAX, t };
                    }
                }
                self.erase_body(body, objs);
            }
            Erasable::Vehicle(slot) => self.erase_vehicle(slot),
            // (one a spell spawned is gone for good, D-177's addition)
            Erasable::Spider(i) if self.spiders[i].berserk_at.is_some() => {
                let at = self.spiders[i].spider.torso_state(&self.world).0;
                self.event("erased", at, json!({"what": "spider"}));
                self.forget_spider(i);
            }
            Erasable::Spider(i) => {
                if self.spiders[i].dead.is_none() {
                    self.spider_dies(i, Vec3::ZERO, 0.0, json!(by));
                }
                let at = self.spiders[i].spider.torso_state(&self.world).0;
                self.event("erased", at, json!({"what": "spider"}));
                let away: Vec<Vec3> = self
                    .players
                    .iter()
                    .filter_map(|p| p.character)
                    .filter_map(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()))
                    .collect();
                self.spider_again(i, &away);
            }
            Erasable::Thing(o) => {
                let at = self.objs[o].body.map_or(Vec3::ZERO, |b| self.body_at(b));
                for p in self.players.iter_mut() {
                    if p.held == self.objs[o].body {
                        p.held = None;
                        p.rigid = false;
                    }
                }
                self.event("erased", at, json!({"what": "thing", "objs": [o]}));
                self.remove_obj(o);
            }
            Erasable::Player(j) => {
                let id = self.players[j].id;
                let at = self.players[j]
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map_or(Vec3::ZERO, |c| Vec3::from(c.position()) + Vec3::Y);
                self.event("erased", at, json!({"what": "player", "who": id, "by": by}));
                println!("play: player {by}'s eraser erased player {id}");
                let bodies = self.corpses.len();
                self.kill_aboard(j, Cause::Other);
                // (no body left: it was erased with them)
                if self.corpses.len() > bodies {
                    let body = self.corpses.remove(bodies);
                    let objs = gone_objs(self, &body.parts);
                    if let Mode::Dead { t, .. } = self.players[j].mode {
                        self.players[j].mode = Mode::Dead { obj: usize::MAX, t };
                    }
                    self.erase_body_quiet(body, objs);
                }
            }
        }
    }

    fn tally_zombie_gone(&mut self, was: bool, by: u32) {
        if was {
            self.tally(Some(by), "zombies_other", 1.0);
        }
    }

    /// A ragdoll and its drawn objects out of the world, the page told.
    fn erase_body(&mut self, body: h::Body, objs: Vec<usize>) {
        let at = body.parts.first().map_or(Vec3::ZERO, |&b| self.body_at(b));
        self.event("erased", at, json!({"what": "body", "objs": objs}));
        self.erase_body_quiet(body, objs);
    }

    pub(crate) fn erase_body_quiet(&mut self, body: h::Body, objs: Vec<usize>) {
        for p in self.players.iter_mut() {
            if p.held.is_some_and(|b| body.parts.contains(&b)) {
                p.held = None;
                p.rigid = false;
            }
            p.selected.retain(|b| !body.parts.contains(b));
        }
        for o in objs {
            if let Some(ob) = self.objs.get_mut(o)
                && ob.alive
            {
                ob.alive = false;
                self.removed.push(o);
            }
        }
        if let Err(e) = self.world.remove_ragdoll(body.id) {
            eprintln!("play: erasing a body: {e}");
        }
    }

    /// Vehicle `slot` erased: whoever drives or rides it out first, then it is taken out of
    /// the world, due back where it first stood.
    pub(crate) fn erase_vehicle(&mut self, slot: usize) {
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        for k in 0..self.players.len() {
            if self.players[k].mode == (Mode::Drive { veh: slot }) {
                self.exit_vehicle(k);
            }
            if self.players[k]
                .held
                .is_some_and(|b| b == self.vehs[slot].built.chassis)
            {
                self.players[k].held = None;
                self.players[k].rigid = false;
            }
        }
        let fwd = r * Vec3::Z;
        let here = (
            p.with_y(self.floor_at(p.x, p.z, p.y + 1.0)),
            fwd.x.atan2(fwd.z).to_degrees(),
        );
        let home = self.homes.get(slot).copied().flatten().unwrap_or(here);
        let (model, paint) = (self.vehs[slot].model, self.vehs[slot].paint.clone());
        let spec = self.vehs[slot].spec;
        let objs = self.vehs[slot].objs.clone();
        self.event(
            "erased",
            p,
            json!({"what": "vehicle", "model": model, "objs": objs}),
        );
        println!("play: a {model} was erased (slot {slot})");
        self.despawn_vehicle(slot);
        // (its engine with it: back, it is made new, parked and off, D-96)
        self.vehs[slot].ign = crate::ignition::Ignition::parked();
        self.gone.retain(|g| g.slot != slot);
        self.gone.push(Gone {
            slot,
            model,
            paint,
            home,
            due: self.tick + (CARS_BACK / DT).round() as u64,
            spec,
        });
    }

    /// Whether a vehicle of `file` made at `at` facing `heading` would stand in nothing that moves
    /// and no player on foot: its outline (its chassis and panels across the ground, 0.3 m more
    /// each way), from just over the ground to 1.4 m up.
    pub(crate) fn place_clear(&self, at: Vec3, heading: f32, file: &VehicleFile) -> bool {
        let q = Quat::from_rotation_y(heading.to_radians());
        let (mut hx, mut hz) = (file.chassis.size[0] / 2.0, file.chassis.size[2] / 2.0);
        for p in &file.panels {
            hx = hx.max(p.at[0].abs() + p.size[0] / 2.0);
            hz = hz.max(p.at[2].abs() + p.size[2] / 2.0);
        }
        let half = Vec3::new(hx + 0.3, 0.7, hz + 0.3);
        let floor = self.floor_at(at.x, at.z, at.y + 2.0);
        let centre = at.with_y(floor) + Vec3::Y * (half.y + 0.15);
        let Ok(shape) = Shape::new_box(half.into()) else {
            return false;
        };
        let probe = oxijolt::CollideShape::new(&shape, v3(centre), q.into());
        let hits = self
            .world
            .collide_shape(&probe, &QueryFilter::new())
            .unwrap_or_default();
        if hits.iter().any(|h| {
            self.world
                .body(h.body)
                .is_ok_and(|b| b.motion_type() != MotionType::Static)
        }) {
            return false;
        }
        // (players on foot are not bodies)
        !self.players.iter().any(|p| {
            p.character
                .and_then(|ch| self.world.character(ch).ok())
                .map(|ch| q.inverse() * (Vec3::from(ch.position()) - centre))
                .is_some_and(|l| {
                    l.x.abs() < half.x + 0.4 && l.z.abs() < half.z + 0.4 && l.y.abs() < 2.0
                })
        })
    }

    /// Erased vehicles due back: each made again new where it first stood, unless its slot has
    /// been filled since (the car lot's F, the police's replacement), once nothing stands there.
    fn cars_back(&mut self) {
        if self.tick % 30 != 0 {
            return;
        }
        let tick = self.tick;
        let due: Vec<usize> = (0..self.gone.len())
            .filter(|&i| self.gone[i].due <= tick)
            .collect();
        for i in due.into_iter().rev() {
            let g = self.gone.remove(i);
            if pose(&self.world, self.vehs[g.slot].built.chassis).is_some() {
                continue;
            }
            // (the 18-wheeler comes back whole, coupled, D-112)
            if self.rig_back(g.model) {
                continue;
            }
            // (the stretch limo too, both halves welded, D-155)
            if self.limo_back(g.model) {
                continue;
            }
            // (an e-bike erased from its rack comes back locked in it, D-119)
            if let Some(r) = (g.model == "ebike")
                .then(|| self.rack_at(g.home.0))
                .flatten()
            {
                match self.rack_bike(r, g.slot) {
                    Ok(slot) => {
                        let at = g.home.0;
                        self.event("car_back", at, json!({"model": g.model, "slot": slot}));
                    }
                    Err(e) => eprintln!("play: an erased e-bike back: {e}"),
                }
                continue;
            }
            let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(g.model))) else {
                continue;
            };
            tune(&mut file);
            // (the factory's numbers it had, D-156's addition)
            if let Some(s) = g.spec {
                s.apply(&mut file);
            }
            let group = self.vehs[g.slot].group;
            let (at, heading) = g.home;
            // (not into anything: while a vehicle, a crate, a creature or a player stands where it
            // would go, it waits and is looked at again a second on, D-140's fourth addition; the
            // owner: "by the hospital, the jeep is spawning on top of the motorcycle")
            if !self.place_clear(at, heading, &file) {
                self.gone.push(Gone {
                    due: tick + (1.0 / DT) as u64,
                    ..g
                });
                continue;
            }
            let floor = self.floor_at(at.x, at.z, at.y + 1.5);
            match self.spawn_vehicle(
                g.model,
                file,
                group,
                at.with_y(floor),
                heading,
                false,
                g.paint,
            ) {
                Ok(slot) => {
                    if g.model == "police" {
                        self.vehs[slot].siren = false;
                    }
                    self.vehs[slot].spec = g.spec;
                    println!("play: an erased {} is back (slot {slot})", g.model);
                    self.event("car_back", at, json!({"model": g.model, "slot": slot}));
                }
                Err(e) => eprintln!("play: an erased {} back: {e}", g.model),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wand::tests::{aim, crate_at, eye, put, world_of};
    use std::time::Instant;

    fn count(g: &Game, k: &str) -> usize {
        g.events.iter().filter(|e| e["k"] == k).count()
    }

    /// The right button held `secs` s (or until `stop` says so), let go: the events seen.
    fn hold_right(g: &mut Game, ticks: u64) -> Vec<Value> {
        g.events.clear();
        g.players[0].input.beam = true;
        let mut seen = Vec::new();
        for _ in 0..ticks {
            g.step();
            seen.append(&mut g.events);
        }
        g.players[0].input.beam = false;
        g.step();
        seen.append(&mut g.events);
        seen
    }

    /// `model` from the lot set down new at `at`, facing +z: its slot.
    fn place(g: &mut Game, model: &str, at: Vec3) -> usize {
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == model)
            .expect("one in the lot");
        let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&g.root.join(vehicle::model_path(m))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(m, file, group, at, 0.0, false, None)
            .unwrap()
    }

    /// D-95: let go before `READY` it fizzles; held to it, it is ready, and let go a ball leaves
    /// along your look at `SPEED`.
    #[test]
    fn the_eraser_charges_fizzles_and_goes() {
        let (mut g, floor) = world_of(1);
        let ahead = eye(&g) + Vec3::new(0.0, 0.0, 10.0);
        aim(&mut g, ahead);
        let early = hold_right(&mut g, 180);
        let fizzled = early.iter().filter(|e| e["k"] == "fizzle").count();
        let balls_early = g.balls.len();
        for _ in 0..30 {
            g.step();
        }
        g.events.clear();
        g.players[0].input.beam = true;
        let (mut ready, mut t) = (None, 0u64);
        while ready.is_none() && t < 700 {
            g.step();
            t += 1;
            if count(&g, "erase_ready") > 0 {
                ready = Some(t as f32 * DT);
            }
            g.events.clear();
        }
        g.players[0].input.beam = false;
        g.step();
        let went = g.balls.len();
        let mut speed = 0.0;
        for _ in 0..30 {
            g.step();
        }
        if let Some(b) = g.balls.first() {
            speed = g
                .world
                .body(b.body)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        }
        println!(
            "ERASER let go at 3 s: {fizzled} fizzle, {balls_early} balls; held, ready after {ready:?} s; let go then: {went} ball, going {speed:.2} m/s half a second on"
        );
        assert_eq!((fizzled, balls_early, went), (1, 0, 1));
        assert!(ready.is_some_and(|r| (r - READY).abs() < 0.05));
        assert!((speed - SPEED).abs() < 0.3);
        let _ = floor;
    }

    /// D-95: a ball sent down a row of things erases every one it passes near: a zombie, a
    /// crate, a limb lying off another, a parked car, another player and the spider; the car
    /// comes back where it first stood after `CARS_BACK` s.
    #[test]
    fn the_eraser_erases_what_it_passes_and_cars_come_back() {
        let (mut g, floor) = world_of(2);
        // charged first (5 s held), the row set down while it is ready, let go 1 s later: so
        // nothing has walked off the line while it charged
        let ahead = eye(&g) + Vec3::new(0.0, -0.4, 10.0);
        aim(&mut g, ahead);
        g.players[0].input.beam = true;
        for _ in 0..((READY / DT) as u64) {
            g.step();
        }
        g.spawn_zombie(floor + Vec3::new(0.8, 0.0, 6.0), 0.0)
            .expect("a zombie");
        let z0 = g.zombies.len() - 1;
        let crate_body = crate_at(&mut g, floor + Vec3::new(-1.0, 0.0, 9.0));
        g.spawn_zombie(floor + Vec3::new(1.0, 0.0, 12.0), 0.0)
            .expect("a zombie");
        let z1 = g.zombies.len() - 1;
        g.cut_zombie(z1, h::UPPER_ARM_L).expect("an arm off");
        let piece = g.pieces.len() - 1;
        let piece_body = g.pieces[piece].parts[h::UPPER_ARM_L];
        let slot = place(&mut g, "sedan", floor + Vec3::new(0.0, 0.02, 17.0));
        let home = g.homes[slot].expect("the sedan's spot");
        // (left running by someone, D-96: it comes back parked and off all the same)
        g.vehs[slot].ign.run = crate::ignition::Run::On;
        g.vehs[slot].ign.parked = false;
        put(&mut g, 1, floor + Vec3::new(-1.0, 0.0, 22.0));
        g.spawn_spider(floor + Vec3::new(0.0, 0.0, 27.0), std::f32::consts::PI)
            .expect("a spider");
        let sp = g.spiders.len() - 1;
        g.spiders[sp].told = Some((Vec3::Z, 0.0));
        let spider_at = pose(&g.world, g.spiders[sp].spider.torso).expect("it").0;
        let zombie_bodies: Vec<BodyId> = [z0, z1]
            .iter()
            .map(|&z| g.zombies[z].body.parts[h::PELVIS])
            .collect();
        let zombies_before = g.zombies.len();
        g.events.clear();
        g.players[0].input.beam = false;
        g.step();
        assert_eq!(count(&g, "erase_ball"), 1);
        let (other, mut player_erased, mut car_went) = (g.players[1].id, false, None);
        let mut erased: Vec<String> = Vec::new();
        for _ in 0..((LIFE + 0.5) / DT) as u64 {
            g.step();
            for e in g.events.iter().filter(|e| e["k"] == "erased") {
                erased.push(e["what"].as_str().unwrap_or("?").to_string());
                player_erased |= e["who"] == other;
                if e["what"] == "vehicle" && car_went.is_none() {
                    car_went = Some(g.tick);
                }
            }
            g.events.clear();
        }
        let gone_zombies = zombie_bodies
            .iter()
            .filter(|&&p| !g.zombies.iter().any(|z| z.body.parts[h::PELVIS] == p))
            .count();
        let crate_gone = g.world.body(crate_body).is_err();
        // (the limb made one solid body once it lay still, D-168's additions: followed)
        let piece_gone = g.world.body(g.follow(piece_body)).is_err();
        let car_gone = pose(&g.world, g.vehs[slot].built.chassis).is_none();
        let player_body = g.corpses.len();
        let spider_moved =
            pose(&g.world, g.spiders[sp].spider.torso).map_or(0.0, |p| p.0.distance(spider_at));
        let me = g.players[0].mode == Mode::Walk;
        println!(
            "ERASER down a row: erased {} things ({:?}); zombies {gone_zombies} of 2 gone ({zombies_before} -> {}), the crate {crate_gone}, the limb {piece_gone}, the sedan {car_gone}, the other player erased {player_erased}, leaving {player_body} bodies, the spider stood up again {spider_moved:.0} m off; you whole {me}",
            erased.len(),
            erased,
            g.zombies.len()
        );
        assert!(gone_zombies == 2 && crate_gone && piece_gone && car_gone);
        assert!(player_erased && player_body == 0 && spider_moved > 5.0 && me);
        // the sedan comes back where it first stood
        let went = car_went.expect("the sedan erased");
        let mut back = None;
        while back.is_none() && g.tick < went + ((CARS_BACK + 2.0) / DT) as u64 {
            g.step();
            if let Some((p, _)) = pose(&g.world, g.vehs[slot].built.chassis) {
                back = Some(((g.tick - went) as f32 * DT, p));
            }
        }
        let (secs, at) = back.expect("the sedan came back");
        let off = g.vehs[slot].ign.run == crate::ignition::Run::Off && g.vehs[slot].ign.parked;
        println!(
            "ERASER the sedan back {secs:.1} s after it was erased, where it first stood ({:.1}, {:.1}): it stands at ({:.1}, {:.1}), parked and off {off}",
            home.0.x, home.0.z, at.x, at.z
        );
        assert!((at - home.0).with_y(0.0).length() < 1.5 && secs >= CARS_BACK - 0.01);
        assert!(off, "it came back running (D-96)");
    }

    /// D-95: held 10 s it goes off in your hand: you and what is round you, erased.
    #[test]
    fn held_ten_seconds_it_goes_off_in_your_hand() {
        let (mut g, floor) = world_of(1);
        g.spawn_zombie(floor + Vec3::new(2.0, 0.0, 4.0), 0.0)
            .expect("a zombie");
        let crate_body = crate_at(&mut g, floor + Vec3::new(-2.0, 0.0, 3.0));
        let zombies = g.zombies.len();
        let bodies = g.corpses.len();
        let ahead = eye(&g) + Vec3::new(0.0, 0.0, 10.0);
        aim(&mut g, ahead);
        g.events.clear();
        g.players[0].input.beam = true;
        let mut went = None;
        for t in 0..((SELF_AT + 1.0) / DT) as u64 {
            g.step();
            if went.is_none() && count(&g, "erase_blast") > 0 {
                went = Some((t + 1) as f32 * DT);
            }
            g.events.clear();
        }
        let dead = matches!(g.players[0].mode, Mode::Dead { .. });
        println!(
            "ERASER held: went off in the hand after {went:?} s; you dead {dead}, bodies {} (were {bodies}); zombies {} (were {zombies}); the crate gone {}",
            g.corpses.len(),
            g.zombies.len(),
            g.world.body(crate_body).is_err()
        );
        assert!(went.is_some_and(|w| (w - SELF_AT).abs() < 0.05));
        assert!(dead && g.corpses.len() == bodies && g.zombies.len() < zombies);
        assert!(g.world.body(crate_body).is_err());
    }

    /// D-95: the server's step while a ball goes through a crowd of 30 zombies, against the
    /// same crowd with none (ms a step).
    #[test]
    #[ignore = "slow: two crowds of 30 for 8 s each; cargo test eraser_step -- --ignored --nocapture"]
    fn eraser_step_cost_through_a_crowd() {
        let (mut out, mut window): (Vec<f64>, Option<(usize, usize)>) = (Vec::new(), None);
        for ball in [true, false] {
            let (mut g, floor) = world_of(1);
            for i in 0..30 {
                let (x, z) = ((i % 6) as f32 * 1.2 - 3.0, 12.0 + (i / 6) as f32 * 1.2);
                g.spawn_zombie(floor + Vec3::new(x, 0.0, z), std::f32::consts::PI)
                    .expect("a zombie");
            }
            for _ in 0..60 {
                g.step();
            }
            let ahead = eye(&g) + Vec3::new(0.0, -0.4, 10.0);
            aim(&mut g, ahead);
            g.players[0].input.beam = ball;
            for _ in 0..((READY / DT) as u64 + 2) {
                g.step();
            }
            g.players[0].input.beam = false;
            let mut times = Vec::new();
            let (mut erased, mut first, mut last) = (0, None, None);
            for t in 0..((LIFE + 0.5) / DT) as usize {
                let t0 = Instant::now();
                g.step();
                times.push(t0.elapsed().as_secs_f64() * 1000.0);
                let n = count(&g, "erased");
                if n > 0 {
                    first = first.or(Some(t));
                    last = Some(t);
                }
                erased += n;
                g.events.clear();
            }
            // (the window the ball erased in, the first to the last thing it took; the same
            // seconds without one)
            if let (Some(a), Some(b)) = (first, last) {
                window = Some((a, b));
            }
            if let Some((a, b)) = window {
                let w = &times[a..=b];
                let m = w.iter().sum::<f64>() / w.len() as f64;
                println!(
                    "ERASER {} while a ball went through the crowd ({:.2} to {:.2} s after it left): a step {m:.2} ms on average, {:.2} at most",
                    if ball {
                        "with it"
                    } else {
                        "with none, the same seconds"
                    },
                    a as f32 * DT,
                    b as f32 * DT,
                    w.iter().copied().fold(0.0, f64::max)
                );
                out.push(m);
            }
            let n = times.len() as f64;
            let mean = times.iter().sum::<f64>() / n;
            let most = times.iter().copied().fold(0.0, f64::max);
            let mut sorted = times.clone();
            sorted.sort_by(f64::total_cmp);
            println!(
                "ERASER {} through a crowd of 30: a step {mean:.2} ms on average, {:.2} at the 90th, {most:.2} at most, over {} steps; {erased} erased; {} zombies left",
                if ball { "a ball" } else { "no ball" },
                sorted[(n * 0.9) as usize],
                times.len(),
                g.zombies.len()
            );
            out.push(mean);
        }
        assert!(out.len() == 4 && out[0] < out[3] * 3.0);
    }
}
