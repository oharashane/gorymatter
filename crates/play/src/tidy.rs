//! Wrecks and the dead clear out (D-130; the owner, on the sandbox plan's ninth question:
//! "wrecks and dead should eventually clear out, after a long time, and through restarts", and
//! read back as keeping them across a restart, "wrecks should not outlast a restart").
//!
//! **A restart clears them.** Nothing of a running world is kept: the state folder holds the
//! settings, the deaths and the counters, the feedback and the reports, and a server starting
//! (a deploy, the lab's restart, the service bringing it back) makes the town afresh in
//! `Game::new`, with no wreck and no body in it.
//!
//! **While a world runs they age out.** Each wreck (a vehicle as D-31 has a police car badly
//! damaged, `Game::wrecked`: blown up, its engine dead, or `COP_LOST` of its panels off) and each
//! of the dead (a zombie's remains, a dead player's body, every severed part: `pieces` and
//! `corpses`) has a clock. Every `EVERY` ticks one look goes over them all:
//!
//! - **Touched, its clock starts again.** Hit by a round or a blade since the last look
//!   (`Tidy::hit`, from `round_hits` and `strike`); in use (driven, ridden or stood on; held by the
//!   hands or the wand's grab or line, picked out or carried by the contraption wand, tied by the
//!   connector wand, a player thrown from it); moved more than `MOVED` m or turned more than
//!   `TURNED` since the last look (a push, a shove by a car, a blast); or a wreck that lost
//!   another panel. A wreck that is whole again (the repair bay) has no clock.
//! - **Left long enough** (the world's `wrecks_clear` and `dead_clear`, minutes; 0: never), it
//!   goes, but only unseen: no player within `NEAR` m of any of it, and none looking toward it
//!   nearer than the fog lets anything through (`seen_from`). If that takes a long time, it
//!   waits. A wreck goes with the panels it shed, wherever they lie (they are its), so those
//!   are looked for too. Nothing is shown going: the objects just leave the page's world.
//!
//! Left alone: the beam jeeps (there is no taking one out of the world: the car lot's E and the
//! dealership's terminal make the same car new, and there are at most six), a living spider's
//! severed legs (its own bodies, put back on it when it dies and is replaced, D-57: a dead
//! spider is replaced after `spider_again`), a bitten body before it rises (D-84), broken props'
//! pieces, and the blood the pages draw (theirs alone: a page draws a new world only by loading
//! again, which it does by itself at the lab's restart and at a newer build, D-33).

use super::*;

/// The world's `wrecks_clear` and `dead_clear` as the game starts, minutes (the owner's "after a
/// long time").
pub(crate) const WRECKS_MIN: f32 = 30.0;
pub(crate) const DEAD_MIN: f32 = 30.0;
/// Ticks between looks (2 s).
pub(crate) const EVERY: u64 = 120;
/// Further than this from one look to the next (m), or turned further (rad), it was moved.
pub(crate) const MOVED: f32 = 0.25;
pub(crate) const TURNED: f32 = std::f32::consts::PI / 12.0;
/// Nothing goes with a player this near any of it (m): as near as the homes' rule keeps one that
/// vanishes from anyone's eyes (`comeback::NEAR`).
pub(crate) const NEAR: f32 = comeback::NEAR;
/// The fog lets through this share of a thing's light at the depth where it is unseen: one step
/// of 255 (`seen_depth`).
const FOG_LEFT: f32 = 1.0 / 255.0;
/// A body going (D-130's addition; the owner: "bodies can disappear, but lets fade them out slowly
/// (like into the ground, and into translucency) so they arent jarring") takes this long (s): it
/// sinks into the ground at an even speed and every page draws it fainter, gone at the end.
pub(crate) const FADE_SECS: f32 = 8.0;
/// It sinks as far as its highest part stands over the ground under it, at least this far (m), so
/// its last part goes under as it fades to nothing (sunk 0.15 m deeper, a body lying flat was all
/// but under the ground less than halfway through, the rest of the fade faint bits).
const SINK_LEAST: f32 = 0.2;
/// What moves within this of a fading body's reach (m), looked for every `NEAR_EVERY` ticks,
/// meets it (`FleshContacts::near_sinking`): a car at 30 m/s comes 2.5 m nearer in that time.
const NEAR_SINK: f32 = 4.0;
const NEAR_EVERY: u64 = 5;

/// What a clock times: a vehicle's slot and the chassis it had (a slot made again is another
/// vehicle), a beam car and how many times it has been made (D-130's addition), or a body by its
/// first part.
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Wreck(usize, BodyId),
    Beam(usize, u32),
    Body(BodyId),
}

/// One clock: what it times, the tick it last started, where its reference body lay at the last
/// look, and how many panels a wreck had on.
#[derive(Clone, Copy, Debug)]
struct Clock {
    what: What,
    since: u64,
    at: Vec3,
    rot: Quat,
    on: usize,
}

/// One wreck or body as a look finds it: what, its reference body's pose, the spheres any of it
/// is within (middle, radius), the bodies that are it, whether it is in use, its panels on.
struct Found {
    what: What,
    at: Vec3,
    rot: Quat,
    spheres: Vec<(Vec3, f32)>,
    bodies: Vec<BodyId>,
    used: bool,
    on: usize,
}

/// A body fading out (D-130's addition): its body and objects, the tick it goes, and how fast it
/// sinks (m/s).
pub(crate) struct Fading {
    pub(crate) body: h::Body,
    pub(crate) objs: Vec<usize>,
    pub(crate) until: u64,
    pub(crate) sink: f32,
    /// Whether it sinks (a body fading where it lies inside a trash truck does not, D-143).
    pub(crate) sinks: bool,
}

/// Bodies players made (the contraption wand's templates taken out, D-23) kept at once, by
/// everyone and by one player (D-159: each take of a template made its pieces anew, up to
/// `SELECT_MOST` a take, one a tick, and nothing cleared them). Past either, the oldest nobody has
/// in hand goes to make room; with no room to make, the take is refused.
pub(crate) const MADE_MOST: usize = 300;
pub(crate) const MADE_EACH: usize = 120;
/// One template taken out a player every this many ticks (1 s).
pub(crate) const TAKE_GAP: u64 = 60;
/// Guns dropped by the dead (`drop_guns`) lying about at once, and how long one lies untouched
/// (ticks, 10 min) before it goes once nobody is near it or looking its way (D-159: nothing
/// cleared them).
pub(crate) const DROPPED_MOST: usize = 24;
pub(crate) const DROPPED_LIES: u64 = 10 * 60 * 60;

/// A body a player made, or a gun the dead dropped (D-159): its object and body, who made it
/// (none for a gun), and its clock: when it last moved or was in use, and where it lay then.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Made {
    pub(crate) obj: usize,
    pub(crate) body: BodyId,
    pub(crate) by: Option<u32>,
    since: u64,
    at: Vec3,
}

/// What the tidying keeps between looks.
pub(crate) struct Tidy {
    /// What players made and the guns dropped, oldest first (D-159).
    pub(crate) made: Vec<Made>,
    pub(crate) dropped: Vec<Made>,
    clocks: Vec<Clock>,
    /// The bodies fading out now.
    pub(crate) fading: Vec<Fading>,
    /// Bodies hit by a round or a blade since the last look.
    hits: Vec<BodyId>,
    /// How near a player keeps a thing (m): `NEAR`, but a test's.
    pub(crate) near: f32,
    /// Wrecks and bodies cleared so far (for the tests and the log).
    pub(crate) wrecks: u32,
    pub(crate) bodies: u32,
}

impl Default for Tidy {
    fn default() -> Self {
        Tidy {
            made: Vec::new(),
            dropped: Vec::new(),
            clocks: Vec::new(),
            fading: Vec::new(),
            hits: Vec::new(),
            near: NEAR,
            wrecks: 0,
            bodies: 0,
        }
    }
}

impl Tidy {
    /// `body` hit by a round or a blade: its clock starts again at the next look.
    pub(crate) fn hit(&mut self, body: BodyId) {
        if !self.hits.contains(&body) {
            self.hits.push(body);
        }
    }

    /// The dead body timed by its first part `old` is now one body, `new` (a severed piece made
    /// solid, D-168's additions): its clock and a hit on it carried over, not started again.
    pub(crate) fn same_body(&mut self, old: &[BodyId], new: BodyId) {
        for c in self.clocks.iter_mut() {
            if matches!(c.what, What::Body(b) if old.contains(&b)) {
                c.what = What::Body(new);
            }
        }
        for h in self.hits.iter_mut() {
            if old.contains(h) {
                *h = new;
            }
        }
    }
}

/// The depth along a view (m) past which the fog leaves less than `FOG_LEFT` of anything: the
/// page's fog is three.js's `FogExp2`, which leaves exp(-(density × depth)²) (its depth the view's,
/// not the distance), so it is √(ln 255) / density, 692 m at the world's 0.0034 per m.
pub(crate) fn seen_depth(fog: f32) -> f32 {
    (-FOG_LEFT.ln()).sqrt() / fog.max(1e-6)
}

/// Whether a sphere (middle, radius) is seen from a view: an eye, and the way it looks (none:
/// every way, a view that turns round its body). Within `near` of the eye, always; else in front
/// of it (its depth along the look more than its radius behind the eye) and nearer than the
/// fog's `depth`. In front is the whole half of the world the look faces: the page's view is
/// 72 degrees high and as wide as the screen, 52 degrees either side on a 16:9 screen, and the
/// rest is for a head that turns.
fn seen_from(eye: Vec3, look: Option<Vec3>, near: f32, depth: f32, (at, r): (Vec3, f32)) -> bool {
    let d = at - eye;
    if d.length() < near + r {
        return true;
    }
    match look {
        Some(dir) => {
            let along = d.dot(dir);
            along > -r && along < depth + r
        }
        None => d.length() < depth + r,
    }
}

impl Game {
    /// Whether vehicle `slot` is a wreck: as D-31 has a police car badly damaged, blown up, its
    /// engine dead, or `COP_LOST` of its panels off; or a helicopter whose rotor is off its mast
    /// (D-134: it cannot fly).
    pub(crate) fn wrecked(&self, slot: usize) -> bool {
        let v = &self.vehs[slot];
        let lost = v.built.panels.iter().filter(|p| p.weld.is_none()).count() as f32;
        v.burning
            || v.engine <= 0.0
            || lost >= COP_LOST * v.built.panels.len().max(1) as f32
            || (crate::heli::is_heli(v.model) && !self.rotor_on(slot))
    }

    /// Whether beam car `c` is a wreck by the same rule (D-130's addition): its engine blown or
    /// dead, or `COP_LOST` of its beams torn; one cleared away is not.
    pub(crate) fn beam_wrecked(&self, c: usize) -> bool {
        let b = &self.beams[c];
        let torn = b.body.broken as f32 >= COP_LOST * b.body.beams.len().max(1) as f32;
        !b.gone && (b.body.blown || b.body.engine() <= 0.0 || torn)
    }

    /// The Jolt vehicles standing in the world and the beam cars (the billboard's and the lab's
    /// count): a slot whose vehicle was taken away (erased, cleared) is not one.
    pub(crate) fn vehicles_standing(&self) -> usize {
        (0..self.vehs.len()).filter(|&s| self.standing(s)).count()
            + self.beams.iter().filter(|c| !c.gone).count()
    }

    /// A body taken out of the world slowly (D-130's addition): out of the remains or the bodies
    /// at once, let go of by whatever held it, it loses the ground under it and sinks into it at
    /// an even speed for `FADE_SECS`, as every page draws it fainter, and then goes as the eraser
    /// takes a body (`erase_body_quiet`). While it sinks it is a body as it was, but for the
    /// ground and whatever is under it, which it passes through (`FleshContacts::sink`): what
    /// rests on it rides down with it, and a car or a player shoves it as they did.
    pub(crate) fn fade_body(&mut self, body: h::Body) {
        self.fade_body_where(body, true);
    }

    /// `fade_body`, sinking or not: a body in a trash truck's body fades where it lies, on its
    /// floor, unseen (D-143), and its blood fades with it all the same.
    pub(crate) fn fade_body_where(&mut self, body: h::Body, sinks: bool) {
        let objs: Vec<usize> = (0..self.objs.len())
            .filter(|&i| {
                self.objs[i].alive && self.objs[i].body.is_some_and(|b| body.parts.contains(&b))
            })
            .collect();
        for p in self.players.iter_mut() {
            if p.held.is_some_and(|b| body.parts.contains(&b)) {
                p.held = None;
                p.rigid = false;
            }
            p.selected.retain(|b| !body.parts.contains(b));
            if p.carry
                .as_ref()
                .is_some_and(|c| c.pieces.iter().any(|q| body.parts.contains(&q.0)))
            {
                p.carry = None;
            }
            if p.line
                .as_ref()
                .and_then(|l| l.on)
                .is_some_and(|on| body.parts.contains(&on.body))
            {
                p.line = None;
            }
        }
        self.gore.forget(&body.parts);
        if let Ok(mut r) = self.world.ragdoll_mut(body.id) {
            r.stop_motors();
        }
        // as deep as its highest part stands over the ground under it
        let mut deep = 0.0f32;
        for (i, &b) in body.parts.iter().enumerate() {
            let Some((p, _)) = pose(&self.world, b) else {
                continue;
            };
            if body.spec.parts[i].cut {
                continue;
            }
            let reach = match body.spec.parts[i].geometry {
                h::Geometry::Capsule {
                    half_height,
                    radius,
                } => half_height + radius,
                h::Geometry::Box(h) => h.length(),
            };
            let floor = self.floor_at(p.x, p.z, p.y + 0.5);
            deep = deep.max(p.y + reach - floor);
        }
        let deep = deep.max(SINK_LEAST);
        for &b in &body.parts {
            if let Ok(mut bm) = self.world.body_mut(b) {
                let _ = bm.set_allow_sleeping(false);
                bm.activate();
            }
        }
        if sinks {
            self.flesh_contacts.sink(&body.parts);
        }
        let at = body.parts.first().map_or(Vec3::ZERO, |&b| self.body_at(b));
        self.event(
            "fade",
            at,
            json!({"objs": objs, "secs": FADE_SECS, "left": FADE_SECS}),
        );
        let until = self.tick + (FADE_SECS / DT).round() as u64;
        self.tidy.fading.push(Fading {
            body,
            objs,
            until,
            sink: deep / FADE_SECS,
            sinks,
        });
        self.near_sinking();
    }

    /// The things that move near the fading bodies, for the contact listener: each body's reach
    /// and `NEAR_SINK` more, those not fading themselves.
    fn near_sinking(&mut self) {
        let parts: std::collections::HashSet<BodyId> = self.fading_parts().collect();
        let mut near = std::collections::HashSet::new();
        for f in &self.tidy.fading {
            let pts: Vec<Vec3> = f
                .body
                .parts
                .iter()
                .filter_map(|&b| pose(&self.world, b).map(|p| p.0))
                .collect();
            if pts.is_empty() {
                continue;
            }
            let mid = pts.iter().sum::<Vec3>() / pts.len() as f32;
            let r = pts.iter().map(|p| p.distance(mid)).fold(0.0, f32::max) + NEAR_SINK;
            let Ok(s) = Shape::new_sphere(r) else {
                continue;
            };
            let q = oxijolt::CollideShape::new(&s, v3(mid), oxijolt::Quat::IDENTITY);
            for h in self
                .world
                .collide_shape(&q, &QueryFilter::new())
                .unwrap_or_default()
            {
                if parts.contains(&h.body) {
                    continue;
                }
                if self
                    .world
                    .body(h.body)
                    .is_ok_and(|b| b.motion_type() == MotionType::Dynamic)
                {
                    near.insert(h.body);
                }
            }
        }
        self.flesh_contacts.near_sinking(near);
    }

    /// Each tick before the step: every fading body sinks at its speed (each part told to go
    /// down no faster than it, gravity's tick taken into account, unless something sends it
    /// up), and those whose time is up go.
    pub(crate) fn fades_tick(&mut self) {
        if self.tidy.fading.is_empty() {
            return;
        }
        let tick = self.tick;
        if tick % NEAR_EVERY == 0 {
            self.near_sinking();
        }
        let mut i = 0;
        while i < self.tidy.fading.len() {
            if tick < self.tidy.fading[i].until {
                let f = &self.tidy.fading[i];
                let parts: &[BodyId] = if f.sinks { &f.body.parts } else { &[] };
                for &b in parts {
                    if let Ok(mut bm) = self.world.body_mut(b) {
                        let v = Vec3::from(bm.linear_velocity());
                        if v.y <= 0.0 {
                            let _ = bm.set_linear_velocity(
                                Vec3::new(v.x, -f.sink + GRAVITY * DT, v.z).into(),
                            );
                        }
                    }
                }
                i += 1;
                continue;
            }
            let f = self.tidy.fading.remove(i);
            self.flesh_contacts.unsink(&f.body.parts);
            let objs: Vec<usize> = f
                .objs
                .iter()
                .copied()
                .filter(|&o| self.objs.get(o).is_some_and(|o| o.alive))
                .collect();
            // (whoever still watches from it looks from where it was, as the eraser's)
            for p in self.players.iter_mut() {
                if let Mode::Dead { obj, t } = p.mode
                    && f.objs.contains(&obj)
                {
                    p.mode = Mode::Dead { obj: usize::MAX, t };
                }
            }
            self.erase_body_quiet(f.body, objs);
        }
        if self.tidy.fading.is_empty() {
            self.flesh_contacts.near_sinking(Default::default());
        }
    }

    /// How a fading object stands, for the page: the fade's seconds and those left.
    pub(crate) fn fade_of(&self, obj: usize) -> Option<(f32, f32)> {
        let f = self.tidy.fading.iter().find(|f| f.objs.contains(&obj))?;
        Some((FADE_SECS, f.until.saturating_sub(self.tick) as f32 * DT))
    }

    /// For pictures and the page's measure, `PLAY_FADE_DEMO=x,z,n,die,fade[,again]` (D-130's
    /// addition): `die` s in, `n` zombies stand in rows round (x, z), 1.6 m apart, and lose their
    /// heads where they stand (D-130's second addition: so they bleed); `fade` s in, every dead zombie and every piece of one starts fading; with
    /// `again`, the same every `again` s.
    pub(crate) fn fade_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<[f32; 6]>> = std::sync::OnceLock::new();
        let Some([x, z, n, die, fade, again]) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_FADE_DEMO").ok()?;
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            match f[..] {
                [x, z, n, die, fade] => Some([x, z, n, die, fade, 0.0]),
                [x, z, n, die, fade, again] => Some([x, z, n, die, fade, again]),
                _ => {
                    eprintln!("play: PLAY_FADE_DEMO is x,z,n,die,fade[,again], not {v:?}");
                    None
                }
            }
        }) else {
            return;
        };
        let ticks = |s: f32| (s / DT).round() as u64;
        let at = |s: f32| match ticks(again) {
            0 => self.tick == ticks(s),
            every => self.tick >= ticks(s) && (self.tick - ticks(s)) % every == 0,
        };
        let (dies, fades) = (at(die), at(fade));
        if dies {
            let n = n.max(0.0) as usize;
            let side = (n as f32).sqrt().ceil().max(1.0) as usize;
            for i in 0..n {
                let (r, c) = ((i / side) as f32, (i % side) as f32);
                let half = (side as f32 - 1.0) * 0.8;
                let (px, pz) = (x + c * 1.6 - half, z + r * 1.6 - half);
                let feet = Vec3::new(px, self.floor_at(px, pz, 2.0), pz);
                if let Err(e) = self.spawn_zombie_of(0, feet, i as f32 * 0.7) {
                    eprintln!("play: PLAY_FADE_DEMO: {e}");
                    continue;
                }
                let z = self.zombies.len() - 1;
                self.zombies[z].settle = 0;
                // (its head off, so it bleeds as one killed does, D-130's second addition)
                let head = self.zombies[z].body.parts[h::HEAD];
                let at = self.body_at(head);
                let e = self.cut_news(&self.zombies[z].body, h::HEAD, at, Vec3::X, None);
                self.event("cut", at, e);
                if let Err(e) = self.cut_zombie(z, h::HEAD) {
                    eprintln!("play: PLAY_FADE_DEMO: {e}");
                }
                if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                    r.stop_motors();
                }
            }
            println!("play: PLAY_FADE_DEMO: {n} zombies dropped dead round ({x:.0}, {z:.0})");
        }
        if fades {
            let mut bodies: Vec<h::Body> = std::mem::take(&mut self.pieces);
            let mut i = 0;
            while i < self.zombies.len() {
                if self.zombies[i].brain.is_none() {
                    bodies.push(self.zombies.remove(i).body);
                } else {
                    i += 1;
                }
            }
            let n = bodies.len();
            for b in bodies {
                self.fade_body(b);
            }
            println!("play: PLAY_FADE_DEMO: {n} bodies fading");
        }
    }

    /// The bodies of everything fading (the eraser leaves them).
    pub(crate) fn fading_parts(&self) -> impl Iterator<Item = BodyId> + '_ {
        self.tidy
            .fading
            .iter()
            .flat_map(|f| f.body.parts.iter().copied())
    }

    /// Where player `k` sees from and the way they look (none: every way); none at all if that
    /// is not known (nothing goes then).
    fn view_for_tidy(&self, k: usize) -> Option<(Vec3, Option<Vec3>)> {
        let p = &self.players[k];
        let yaw_pitch = || wand::view(p.input.yaw, p.input.pitch) * Vec3::NEG_Z;
        match p.mode {
            Mode::Walk | Mode::Ride { .. } => {
                let (eye, dir) = self.look_of(k)?;
                Some((eye, Some(dir)))
            }
            // at the wheel the view is the car's, turned by where they look in it (the page's)
            Mode::Drive { veh } => {
                let (at, rot) = pose(&self.world, self.vehs.get(veh)?.built.chassis)?;
                let [yaw, pitch] = p.input.look;
                let dir = rot
                    * Quat::from_rotation_y(std::f32::consts::PI + yaw)
                    * Quat::from_rotation_x(pitch)
                    * Vec3::NEG_Z;
                Some((at + rot * Vec3::Y * 1.2, Some(dir)))
            }
            Mode::Beam { car } => Some((self.beams.get(car)?.body.frame().0, None)),
            Mode::Thrown { body, .. } | Mode::Bubble { body, .. } => {
                Some((pose(&self.world, body)?.0, Some(yaw_pitch())))
            }
            // dead, the view circles their body
            Mode::Dead { obj, .. } => {
                let b = self.objs.get(obj).filter(|o| o.alive)?.body?;
                Some((pose(&self.world, b)?.0, None))
            }
        }
    }

    /// The bodies players have in hand or in use: held, gripped by the wand's line or its grab,
    /// picked out or carried by the contraption wand, tied by the connector wand, thrown with.
    fn bodies_in_use(&self) -> Vec<BodyId> {
        let mut used = self.bodies_in_hand();
        for l in &self.links {
            for e in &l.ends {
                if let Anchor::On(b, _) = e {
                    used.push(*b);
                }
            }
        }
        used.sort();
        used.dedup();
        used
    }

    /// The same but the connector's ties (D-159: a contraption's own ties are part of it).
    pub(crate) fn bodies_in_hand(&self) -> Vec<BodyId> {
        let mut used: Vec<BodyId> = Vec::new();
        for p in &self.players {
            used.extend(p.held);
            used.extend(p.selected.iter().copied());
            if let Some(c) = &p.carry {
                used.extend(c.pieces.iter().map(|q| q.0));
            }
            if let Some(on) = p.line.as_ref().and_then(|l| l.on) {
                used.push(on.body);
            }
            if let Some(b) = p.hand.shock.as_ref().and_then(|s| s.part) {
                used.push(b);
            }
            if let Mode::Thrown { body, .. } = p.mode {
                used.push(body);
            }
        }
        used.sort();
        used.dedup();
        used
    }

    // ---------------------------------------------------------------- what players make (D-159)

    /// Whether `m` is still in the world as it was made.
    fn standing_made(&self, m: &Made) -> bool {
        self.objs
            .get(m.obj)
            .is_some_and(|o| o.alive && o.body == Some(m.body))
    }

    /// Room for `n` more bodies made by player `by`: the oldest made (theirs first, then
    /// anyone's) that nobody has in hand go until there is room under `MADE_EACH` and
    /// `MADE_MOST`; false if there cannot be (all in hand, or `n` more than the caps).
    pub(crate) fn room_to_make(&mut self, by: u32, n: usize) -> bool {
        self.tidy.made.retain(|m| {
            self.objs
                .get(m.obj)
                .is_some_and(|o| o.alive && o.body == Some(m.body))
        });
        if n > MADE_EACH {
            return false;
        }
        let held = self.bodies_in_hand();
        let free = |g: &Game, m: &Made| held.binary_search(&m.body).is_err() && g.standing_made(m);
        let mine = |m: &Made| m.by == Some(by);
        let count_mine = |g: &Game| g.tidy.made.iter().filter(|m| mine(m)).count();
        // what can go, oldest first: theirs for their own cap, anyone's for everyone's
        let theirs: Vec<Made> = self
            .tidy
            .made
            .iter()
            .filter(|m| mine(m) && free(self, m))
            .copied()
            .collect();
        let over_mine = (count_mine(self) + n).saturating_sub(MADE_EACH);
        if over_mine > theirs.len() {
            return false;
        }
        let mut gone: Vec<usize> = theirs.iter().take(over_mine).map(|m| m.obj).collect();
        let left = self.tidy.made.len() - gone.len();
        let over_all = (left + n).saturating_sub(MADE_MOST);
        let anyone: Vec<usize> = self
            .tidy
            .made
            .iter()
            .filter(|m| free(self, m) && !gone.contains(&m.obj))
            .map(|m| m.obj)
            .collect();
        if over_all > anyone.len() {
            return false;
        }
        gone.extend(anyone.into_iter().take(over_all));
        if !gone.is_empty() {
            println!(
                "play: {} things players made taken away for player {by}'s new {n} (the oldest, past the caps)",
                gone.len()
            );
        }
        for obj in gone {
            if let Some(i) = self.tidy.made.iter().position(|m| m.obj == obj) {
                let m = self.tidy.made.remove(i);
                self.clear_made(&m);
            }
        }
        true
    }

    /// A body player `by` made just now (none: a gun dropped by the dead).
    pub(crate) fn note_made(&mut self, obj: usize, by: Option<u32>) {
        let Some(body) = self.objs.get(obj).and_then(|o| o.body) else {
            return;
        };
        let at = self.body_at(body);
        let m = Made {
            obj,
            body,
            by,
            since: self.tick,
            at,
        };
        if by.is_some() {
            self.tidy.made.push(m);
        } else {
            self.tidy.dropped.push(m);
        }
    }

    /// One thing made or dropped taken out of the world, quietly, and its ties with it.
    fn clear_made(&mut self, m: &Made) {
        if !self.standing_made(m) {
            return;
        }
        let tied: Vec<usize> = self
            .links
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.ends
                    .iter()
                    .any(|e| matches!(e, Anchor::On(b, _) if *b == m.body))
            })
            .map(|(i, _)| i)
            .collect();
        for i in tied.into_iter().rev() {
            let l = self.links.remove(i);
            self.unlink(l);
        }
        if let Some(i) = self.guns.iter().position(|g| g.0 == m.obj) {
            self.guns.remove(i);
        }
        self.remove_obj(m.obj);
    }

    /// Every `EVERY` ticks: what players made and the guns dropped, those gone forgotten; their
    /// clocks started again when moved or in hand; past `DROPPED_MOST` the oldest guns go; and
    /// those left long enough (made things the world's `wrecks_clear`, guns `DROPPED_LIES`) go
    /// once nobody sees them (D-159).
    pub(crate) fn tidy_made(&mut self) {
        if self.tick % EVERY != 0 || (self.tidy.made.is_empty() && self.tidy.dropped.is_empty()) {
            return;
        }
        let tick = self.tick;
        let held = self.bodies_in_hand();
        let mut made = std::mem::take(&mut self.tidy.made);
        let mut dropped = std::mem::take(&mut self.tidy.dropped);
        for list in [&mut made, &mut dropped] {
            list.retain(|m| self.standing_made(m));
            for m in list.iter_mut() {
                let now = self.body_at(m.body);
                if held.binary_search(&m.body).is_ok() || now.distance(m.at) > MOVED {
                    m.since = tick;
                    m.at = now;
                }
            }
        }
        // (past the guns' cap, the oldest nobody holds)
        let mut gone: Vec<Made> = Vec::new();
        while dropped.len() > DROPPED_MOST {
            match dropped
                .iter()
                .position(|m| held.binary_search(&m.body).is_err())
            {
                Some(i) => gone.push(dropped.remove(i)),
                None => break,
            }
        }
        let wrecks = self.settings.get(settings::K::WrecksClear);
        let made_after = (wrecks > 0.0).then(|| (wrecks * 60.0 / DT).round().max(1.0) as u64);
        let due = |m: &Made, after: Option<u64>| after.is_some_and(|a| tick >= m.since + a);
        let mut views = Vec::with_capacity(self.players.len());
        let mut known = true;
        for k in 0..self.players.len() {
            match self.view_for_tidy(k) {
                Some(v) => views.push(v),
                None => known = false,
            }
        }
        if known {
            let depth = seen_depth(self.settings.get(settings::K::Fog));
            let near = self.tidy.near;
            let unseen = |g: &Game, m: &Made| {
                let at = g.body_at(m.body);
                !views
                    .iter()
                    .any(|&(eye, look)| seen_from(eye, look, near, depth, (at, 1.0)))
            };
            for (list, after) in [(&mut made, made_after), (&mut dropped, Some(DROPPED_LIES))] {
                let mut i = 0;
                while i < list.len() {
                    if due(&list[i], after) && unseen(self, &list[i]) {
                        gone.push(list.remove(i));
                    } else {
                        i += 1;
                    }
                }
            }
        }
        for m in &gone {
            self.clear_made(m);
        }
        if !gone.is_empty() {
            println!(
                "play: {} things players made or guns dropped cleared (past their caps or left long, unseen)",
                gone.len()
            );
        }
        self.tidy.made = made;
        self.tidy.dropped = dropped;
    }

    /// Every wreck and every body of the dead as this look finds them, in a fixed order: the
    /// vehicles by slot, the remains and severed parts, the players' bodies.
    fn tidy_found(&self) -> Vec<Found> {
        let used = self.bodies_in_use();
        let in_use = |b: &BodyId| used.binary_search(b).is_ok();
        let mut out = Vec::new();
        let gone: Vec<usize> = self.gone.iter().map(|g| g.slot).collect();
        for s in 0..self.vehs.len() {
            // (one the junk yard holds or a tow truck takes is theirs, D-147: the tidying is the
            // backstop for the wrecks no tow truck reaches)
            if gone.contains(&s) || !self.standing(s) || !self.wrecked(s) || self.junk_keeps(s) {
                continue;
            }
            let v = &self.vehs[s];
            let Some((at, rot)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            let (lo, hi) = v.bounds;
            let mid = (lo + hi) * 0.5;
            let mut spheres = vec![(at + rot * mid, (hi - lo).length() * 0.5)];
            let mut bodies = vec![v.built.chassis];
            for p in &v.built.panels {
                bodies.push(p.body);
                if p.weld.is_some() {
                    continue;
                }
                // (a panel it shed goes with it, wherever it lies)
                if let Some((pa, _)) = pose(&self.world, p.body) {
                    let r = v
                        .file
                        .panels
                        .iter()
                        .find(|f| f.id == p.id)
                        .map_or(1.0, |f| Vec3::from(f.size).length() * 0.5);
                    spheres.push((pa, r));
                }
            }
            // (someone dead in its seat keeps it too, D-171: they stay there until pulled out or
            // their time is up, and the wreck with them; fire2, where a fire first killed someone
            // in a wreck's seat)
            let dead_aboard = self.crash.seated.iter().any(|d| {
                d.slot == s && d.chassis == v.built.chassis && !d.pulled && d.fading.is_none()
            });
            let used = self.occupied(s) || dead_aboard || bodies.iter().any(in_use);
            let on = v.built.panels.iter().filter(|p| p.weld.is_some()).count();
            out.push(Found {
                what: What::Wreck(s, v.built.chassis),
                at,
                rot,
                spheres,
                bodies,
                used,
                on,
            });
        }
        // the beam jeeps (D-130's addition, the owner: "wrecked beam jeeps should get cleaned up
        // like the others"): wrecked by the same rule, their beams in a panel's place
        for c in 0..self.beams.len() {
            if !self.beam_wrecked(c) {
                continue;
            }
            let b = &self.beams[c];
            let (at, rot) = b.body.frame();
            let r = b
                .body
                .nodes
                .iter()
                .map(|n| n.x.distance(at))
                .fold(0.0, f32::max)
                + 0.3;
            let used = b.driver.is_some()
                || self.riders.iter().any(|q| q.car == seats::Car::Beam(c))
                || self
                    .players
                    .iter()
                    .any(|p| p.grip.as_ref().is_some_and(|g| g.0 == c));
            out.push(Found {
                what: What::Beam(c, b.life),
                at,
                rot,
                spheres: vec![(at, r)],
                bodies: Vec::new(),
                used,
                on: b.body.broken as usize,
            });
        }
        // (a bitten body lying before it rises is not one of the dead, D-84)
        let turning: Vec<BodyId> = self
            .turnings
            .iter()
            .filter_map(|t| self.objs.get(t.pelvis()).and_then(|o| o.body))
            .collect();
        for body in self.pieces.iter().chain(self.corpses.iter()) {
            if body.parts.iter().any(|b| turning.contains(b)) {
                continue;
            }
            let whole: Vec<(BodyId, Vec3, Quat)> = body
                .parts
                .iter()
                .enumerate()
                .filter(|(i, _)| !body.spec.parts[*i].cut)
                .filter_map(|(_, &b)| pose(&self.world, b).map(|(p, q)| (b, p, q)))
                .collect();
            let Some(&(_, at, rot)) = whole.first() else {
                continue;
            };
            let mid = whole.iter().map(|w| w.1).sum::<Vec3>() / whole.len() as f32;
            let r = whole.iter().map(|w| w.1.distance(mid)).fold(0.0, f32::max) + 0.4;
            out.push(Found {
                what: What::Body(body.parts[0]),
                at,
                rot,
                spheres: vec![(mid, r)],
                bodies: body.parts.clone(),
                used: body.parts.iter().any(in_use),
                on: 0,
            });
        }
        out
    }

    /// One look over the wrecks and the dead (every `EVERY` ticks): clocks started for the new
    /// ones and again for those touched; those left long enough and unseen taken out of the
    /// world.
    pub(crate) fn tidy_up(&mut self) {
        if self.tick % EVERY != 0 {
            return;
        }
        let tick = self.tick;
        let found = self.tidy_found();
        let hits = std::mem::take(&mut self.tidy.hits);
        let mut clocks = Vec::with_capacity(found.len());
        for f in &found {
            let was = self.tidy.clocks.iter().find(|c| c.what == f.what).copied();
            // (a wreck that lost another panel; a beam car another beam)
            let worse = |c: &Clock| match f.what {
                What::Beam(..) => f.on != c.on,
                _ => f.on < c.on,
            };
            let touched = f.used
                || f.bodies.iter().any(|b| hits.contains(b))
                || was.is_some_and(|c| {
                    c.at.distance(f.at) > MOVED || c.rot.angle_between(f.rot) > TURNED || worse(&c)
                });
            let since = match was {
                Some(c) if !touched => c.since,
                _ => tick,
            };
            clocks.push(Clock {
                what: f.what,
                since,
                at: f.at,
                rot: f.rot,
                on: f.on,
            });
        }
        self.tidy.clocks = clocks;
        // what has lain long enough
        let limit = |k: settings::K| -> Option<u64> {
            let m = self.settings.get(k);
            (m > 0.0).then(|| (m * 60.0 / DT).round().max(1.0) as u64)
        };
        let (wrecks, dead) = (
            limit(settings::K::WrecksClear),
            limit(settings::K::DeadClear),
        );
        let due: Vec<usize> = (0..found.len())
            .filter(|&i| {
                let after = match found[i].what {
                    What::Wreck(..) | What::Beam(..) => wrecks,
                    What::Body(_) => dead,
                };
                after.is_some_and(|a| tick >= self.tidy.clocks[i].since + a)
            })
            .collect();
        if due.is_empty() {
            return;
        }
        // nobody sees it go
        let mut views = Vec::with_capacity(self.players.len());
        for k in 0..self.players.len() {
            match self.view_for_tidy(k) {
                Some(v) => views.push(v),
                None => return,
            }
        }
        let depth = seen_depth(self.settings.get(settings::K::Fog));
        let near = self.tidy.near;
        let unseen: Vec<What> = due
            .into_iter()
            .filter(|&i| {
                !found[i].spheres.iter().any(|&s| {
                    views
                        .iter()
                        .any(|&(eye, look)| seen_from(eye, look, near, depth, s))
                })
            })
            .map(|i| found[i].what)
            .collect();
        for what in unseen {
            self.clear_one(what);
            self.tidy.clocks.retain(|c| c.what != what);
        }
    }

    /// One wreck taken out of the world, quietly (its objects leave the page's world), or one body
    /// set fading out (`fade_body`).
    fn clear_one(&mut self, what: What) {
        match what {
            What::Wreck(slot, _) => {
                let (model, at) = (
                    self.vehs[slot].model,
                    self.body_at(self.vehs[slot].built.chassis),
                );
                println!(
                    "play: a wrecked {model} cleared at ({:.0}, {:.0}) (slot {slot}), left untouched and unseen",
                    at.x, at.z
                );
                self.despawn_vehicle(slot);
                // (made again later it is made new: parked and off, D-96; the repair bay's
                // count for it goes with it)
                self.vehs[slot].ign = ignition::Ignition::parked();
                self.repairing.remove(&slot);
                self.tidy.wrecks += 1;
            }
            What::Beam(c, _) => {
                let (model, at) = (self.beams[c].model, self.beams[c].body.frame().0);
                println!(
                    "play: a wrecked {model} cleared at ({:.0}, {:.0}) (beam car {c}), left untouched and unseen",
                    at.x, at.z
                );
                self.clear_beam(c);
                self.tidy.wrecks += 1;
            }
            What::Body(first) => {
                let body = if let Some(i) = self.pieces.iter().position(|b| b.parts[0] == first) {
                    self.pieces.remove(i)
                } else if let Some(i) = self.corpses.iter().position(|b| b.parts[0] == first) {
                    self.corpses.remove(i)
                } else {
                    return;
                };
                self.fade_body(body);
                self.tidy.bodies += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spider::tests::AT;
    use crate::tests::smart::{clear, quiet};

    /// Player 0 standing at `feet` (on the far floor) looking toward `to` (level).
    fn stand(g: &mut Game, k: usize, feet: Vec3, to: Vec3) {
        let cid = g.players[k].character.expect("a character");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(feet.with_y(0.05)))
            .unwrap();
        g.players[k].vel = Vec3::ZERO;
        let d = to - feet;
        g.players[k].input.yaw = (-d.x).atan2(-d.z);
        g.players[k].input.pitch = 0.0;
    }

    /// A game on the far floor, nobody but player 0, the times short: wrecks and the dead clear
    /// after `secs` s.
    fn scene(secs: f32) -> Game {
        let mut g = quiet();
        g.settings
            .set_for_test(settings::K::WrecksClear, secs / 60.0);
        g.settings.set_for_test(settings::K::DeadClear, secs / 60.0);
        g.settings.set_for_test(settings::K::DeadLies, 1.0);
        stand(&mut g, 0, AT, AT - Vec3::Z);
        for _ in 0..10 {
            g.step();
        }
        g
    }

    /// A sedan of the town's set down whole at `at` facing +z, settled half a second: its slot.
    fn sedan(g: &mut Game, at: Vec3) -> usize {
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&g.root.join(vehicle::model_path(m))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle(m, file, group, at, 0.0, false, None)
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        slot
    }

    /// A sedan set down at `at`, then blown up: its slot.
    fn wreck_at(g: &mut Game, at: Vec3) -> usize {
        let slot = sedan(g, at);
        g.blow_up_vehicle(slot, None);
        slot
    }

    /// Steps until `gone` says so or `secs` pass: the seconds it took.
    fn until(g: &mut Game, secs: f32, gone: impl Fn(&Game) -> bool) -> Option<f32> {
        let from = g.tick;
        while g.tick < from + (secs / DT) as u64 {
            g.step();
            g.events.clear();
            if gone(g) {
                return Some((g.tick - from) as f32 * DT);
            }
        }
        None
    }

    fn standing(g: &Game, slot: usize) -> bool {
        pose(&g.world, g.vehs[slot].built.chassis).is_some()
    }

    /// D-130: the fog's depth past which nothing is seen, at the world's fog.
    #[test]
    fn the_fog_hides_everything_past_its_depth() {
        let fog = settings::SPECS[settings::K::Fog as usize].default;
        let d = seen_depth(fog);
        let left = (-(fog * d).powi(2)).exp();
        println!(
            "TIDY: at the world's fog {fog} per m, a thing {d:.0} m deep in a view keeps {:.4} of its light ({:.2} of 255)",
            left,
            left * 255.0
        );
        assert!((left * 255.0 - 1.0).abs() < 1e-3);
        // in front within it, seen; behind, or past it, not
        let eye = Vec3::ZERO;
        let s = |at: Vec3| seen_from(eye, Some(Vec3::Z), NEAR, d, (at, 1.0));
        assert!(s(Vec3::new(0.0, 0.0, 100.0)) && s(Vec3::new(300.0, 0.0, 10.0)));
        assert!(!s(Vec3::new(0.0, 0.0, -100.0)) && !s(Vec3::new(0.0, 0.0, d + 5.0)));
        assert!(s(Vec3::new(0.0, 0.0, -10.0)), "within NEAR behind is seen");
    }

    /// Where the wrecks are set down: 120 m behind player 0 (a blast throws a sedan's panels far,
    /// `a_wreck_clears_when_nobody_sees_it` says how far, and the wreck waits for every one of
    /// them to be unseen).
    const W: Vec3 = Vec3::new(AT.x, 0.0, AT.z + 120.0);

    /// D-130: a wreck nobody is near or looking at goes after its time with the panels it shed;
    /// nothing else of the world goes, and the snapshot and the vehicles' list are as they should
    /// be.
    #[test]
    fn a_wreck_clears_when_nobody_sees_it() {
        let mut g = scene(3.0);
        let slot = wreck_at(&mut g, W);
        let objs = g.vehs[slot].objs.clone();
        let panels: Vec<BodyId> = g.vehs[slot].built.panels.iter().map(|p| p.body).collect();
        let wrecked = g.wrecked(slot);
        let others = g.vehicles_standing() - 1;
        // (how far the blast threw its panels, three seconds on)
        for _ in 0..180 {
            g.step();
        }
        let middle = g.body_at(g.vehs[slot].built.chassis);
        let farthest = panels
            .iter()
            .map(|&b| g.body_at(b).distance(middle))
            .fold(0.0, f32::max);
        let took = until(&mut g, 20.0, |g| !standing(g, slot)).map(|t| t + 3.0);
        let panels_gone = panels.iter().all(|&b| g.world.body(b).is_err());
        let objs_gone = objs.iter().all(|&o| !g.objs[o].alive);
        let told = objs.iter().all(|o| g.removed.contains(o));
        println!(
            "TIDY: a sedan blown up 120 m behind you (wrecked {wrecked}, {} panels, the farthest {farthest:.1} m from its middle three seconds on), cleared after {took:?} s: its panels gone {panels_gone}, its objects gone {objs_gone} (for the page {told}); vehicles standing {} (others {others})",
            panels.len(),
            g.vehicles_standing()
        );
        assert!(wrecked && took.is_some_and(|t| t >= 3.0) && panels_gone && objs_gone);
        assert_eq!(g.vehicles_standing(), others);
        assert_eq!(g.tidy.wrecks, 1);
        // what the page is sent still reads: the objects gone in the next message, the vehicles'
        // list by slot as before
        let changes: Value = serde_json::from_str(&g.changes().expect("a message")).unwrap();
        let removed: Vec<usize> = changes["remove"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_u64().map(|v| v as usize))
            .collect();
        assert!(objs.iter().all(|o| removed.contains(o)));
        let full = g.snapshot(true);
        let list = g.vehicles_json(true);
        assert!(!full.is_empty() && list.len() == g.vehs.len() + g.beams.len());
    }

    /// D-130: a wreck stays while a player is near it (or the panels it shed), whichever way
    /// they look, and while one far off looks toward it; turned away, it goes.
    #[test]
    fn a_wreck_stays_while_someone_is_near_or_looking() {
        let mut g = scene(3.0);
        let slot = wreck_at(&mut g, W);
        for _ in 0..60 {
            g.step();
        }
        // 20 m off, looking away
        stand(&mut g, 0, W + Vec3::X * 20.0, W + Vec3::X * 40.0);
        let near = until(&mut g, 10.0, |g| !standing(g, slot));
        // 120 m off, looking at it
        stand(&mut g, 0, AT, W);
        let looking = until(&mut g, 10.0, |g| !standing(g, slot));
        // and 300 m off looking at it: still within the fog's depth
        stand(&mut g, 0, W + Vec3::X * 300.0, W);
        let far = until(&mut g, 6.0, |g| !standing(g, slot));
        // turned away
        stand(&mut g, 0, AT, AT - Vec3::Z);
        let away = until(&mut g, 6.0, |g| !standing(g, slot));
        println!(
            "TIDY: a wreck with you 20 m off looking away: gone {near:?}; 120 m off looking at it: {looking:?}; 300 m off looking at it: {far:?}; turned away: gone after {away:?} s"
        );
        assert!(near.is_none() && looking.is_none() && far.is_none());
        assert!(away.is_some_and(|t| t <= 2.0 + DT), "it was due: one look");
    }

    /// D-130: a wreck someone sits in never goes: its clock starts again at every look while
    /// they are in it (they see it too, from inside); out and away, it goes after its time.
    #[test]
    fn an_occupied_wreck_never_goes() {
        let mut g = scene(3.0);
        // (the tidying alone: a blown-up car burns since D-188, and whoever sits in it burns to
        // death in its seat, which `a_wreck_with_the_dead_in_its_seat_stays` measures, fire2)
        g.fire.off = true;
        let slot = wreck_at(&mut g, W);
        for _ in 0..120 {
            g.step();
        }
        // in at the wheel, looking back
        g.enter_vehicle(0, slot).expect("in");
        g.players[0].input.look = [2.2, 0.0];
        let wrecked = g.wrecked(slot);
        let inside = until(&mut g, 10.0, |g| !standing(g, slot));
        let driving = g.players[0].mode == Mode::Drive { veh: slot };
        let age = g
            .tidy
            .clocks
            .iter()
            .find(|c| matches!(c.what, What::Wreck(s, _) if s == slot))
            .map(|c| g.tick - c.since);
        // out, and away from it
        g.exit_vehicle(0);
        stand(&mut g, 0, AT, AT - Vec3::Z);
        let out = until(&mut g, 10.0, |g| !standing(g, slot));
        println!(
            "TIDY: a wreck (wrecked {wrecked}) with you at its wheel 10 s: gone {inside:?}, still driving it {driving}, its clock {age:?} ticks old; out and 120 m off looking away: gone after {out:?} s"
        );
        assert!(wrecked && driving && inside.is_none());
        assert!(age.is_some_and(|a| a <= EVERY));
        assert!(out.is_some_and(|t| t >= 3.0 - EVERY as f32 * DT));
    }

    /// fire2: a wreck burning with someone at its wheel: they burn to death in the seat, and the
    /// wreck stays with them in it (D-171: the dead stay in their seat until pulled out or their
    /// time is up), however long it is unseen.
    #[test]
    fn a_wreck_with_the_dead_in_its_seat_stays() {
        let mut g = scene(3.0);
        let slot = wreck_at(&mut g, W);
        for _ in 0..120 {
            g.step();
        }
        g.enter_vehicle(0, slot).expect("in");
        g.players[0].input.look = [2.2, 0.0];
        let died = until(&mut g, 30.0, |g| {
            matches!(g.players[0].mode, Mode::Dead { .. })
        });
        let seated = g.crash.seated.iter().any(|d| d.slot == slot);
        // unseen 10 s after: still there
        let gone = until(&mut g, 10.0, |g| !standing(g, slot));
        println!(
            "TIDY: a burning wreck with you at its wheel: dead after {died:?} s, your body in its seat {seated}; gone in the 10 s after {gone:?}"
        );
        assert!(died.is_some() && seated);
        assert!(gone.is_none(), "the wreck went with the dead in it");
    }

    /// D-130: hit by a round, a wreck's clock starts again; shoved, again.
    #[test]
    fn touching_a_wreck_starts_its_clock_again() {
        let mut g = scene(6.0);
        let slot = wreck_at(&mut g, W);
        // settled, then shot at 4 s
        for _ in 0..((4.0 / DT) as u64) {
            g.step();
        }
        let chassis = g.vehs[slot].built.chassis;
        let at = g.body_at(chassis);
        g.shot_hit(chassis, at + Vec3::Y * 0.3, Vec3::Z, g.players[0].id);
        let shot = g.tick;
        let after_shot = until(&mut g, 20.0, |g| !standing(g, slot));
        let shot_secs = after_shot.unwrap_or(f32::MAX);
        // another, shoved at 4 s
        let slot2 = wreck_at(&mut g, W + Vec3::X * 80.0);
        for _ in 0..((4.0 / DT) as u64) {
            g.step();
        }
        let c2 = g.vehs[slot2].built.chassis;
        if let Ok(mut b) = g.world.body_mut(c2) {
            b.activate();
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(5.0, 0.0, 0.0));
        }
        let pushed = g.tick;
        let after_push = until(&mut g, 20.0, |g| !standing(g, slot2));
        println!(
            "TIDY: a wreck shot 4 s into its 6: gone {after_shot:?} s after the shot (tick {shot}); another sent sideways at 5 m/s 4 s into its 6 (tick {pushed}): gone {after_push:?} s after"
        );
        // (its clock started again at the first look after: gone at that look's tick and 6 s)
        let look = EVERY as f32 * DT;
        assert!(shot_secs > 6.0 && shot_secs <= 6.0 + look + DT);
        assert!(after_push.is_some_and(|t| t > 6.0 && t <= 6.0 + 2.0 * look + DT));
    }

    /// D-130: a wreck welded to the world by the connector wand stays while it is tied; untied,
    /// it goes after its time.
    #[test]
    fn a_tied_wreck_stays() {
        let mut g = scene(3.0);
        let slot = wreck_at(&mut g, W);
        for _ in 0..120 {
            g.step();
        }
        let chassis = g.vehs[slot].built.chassis;
        let at = g.body_at(chassis);
        g.link(Anchor::On(chassis, Vec3::ZERO), Anchor::World(at), true)
            .expect("welded");
        let tied = until(&mut g, 8.0, |g| !standing(g, slot));
        let l = g.links.remove(0);
        g.unlink(l);
        let untied = until(&mut g, 8.0, |g| !standing(g, slot));
        println!(
            "TIDY: a wreck welded to the ground: gone {tied:?}; the weld taken off: gone after {untied:?} s"
        );
        assert!(tied.is_none());
        assert!(untied.is_some_and(|t| t >= 3.0 - EVERY as f32 * DT));
    }

    /// D-130: a dead zombie and its severed arm go after their time, unseen; they stay while you
    /// look and come back to the clock when hit; the horde's count is not touched.
    #[test]
    fn a_dead_zombie_and_its_parts_clear() {
        let mut g = scene(3.0);
        let at = AT + Vec3::new(0.0, 0.0, 45.0);
        g.spawn_zombie(at, 0.0).expect("a zombie");
        let z = g.zombies.len() - 1;
        g.cut_zombie(z, h::UPPER_ARM_L).expect("an arm off");
        g.cut_zombie(z, h::HEAD).expect("its head off");
        // (the arm: the piece that kept the left upper arm and not the pelvis; found by what it
        // kept, as a piece at rest is made one body, D-168's additions)
        let is_arm = |b: &h::Body| !b.spec.parts[h::UPPER_ARM_L].cut && b.spec.parts[h::PELVIS].cut;
        // (dead, it lies `dead_lies` as a zombie, then is remains)
        for _ in 0..((1.5 / DT) as u64) {
            g.step();
        }
        let (remains, horde) = (g.pieces.len(), g.horde);
        let mut bodies: Vec<BodyId> = g.pieces.iter().flat_map(|b| b.parts.clone()).collect();
        // looked at, they stay
        stand(&mut g, 0, AT, at);
        let looked = until(&mut g, 6.0, |g| g.pieces.len() < remains);
        // turned away, shot first (the arm): the arm's clock starts again
        stand(&mut g, 0, AT, AT - Vec3::Z);
        let arm_part = g
            .pieces
            .iter()
            .find(|b| is_arm(b))
            .map(|b| b.parts[h::UPPER_ARM_L])
            .expect("the arm's own part");
        let arm_at = g.body_at(arm_part);
        bodies.extend(g.pieces.iter().flat_map(|b| b.parts.clone()));
        g.shot_hit(arm_part, arm_at, Vec3::Z, g.players[0].id);
        let first = until(&mut g, 10.0, |g| g.pieces.len() < remains);
        let arm_left = g.pieces.iter().any(|b| is_arm(b));
        let all = until(&mut g, 10.0, |g| g.pieces.is_empty());
        // (each fades out for `FADE_SECS` once it goes, D-130's addition)
        let fading = g.tidy.fading.len();
        let faded = until(&mut g, FADE_SECS + 1.0, |g| g.tidy.fading.is_empty());
        let gone = bodies.iter().all(|&b| g.world.body(b).is_err());
        println!(
            "TIDY: a dead zombie and its arm ({remains} remains): looked at, gone {looked:?}; turned away, the arm shot: the first gone after {first:?} s (the arm left {arm_left}), all after {all:?} more, {fading} fading then, faded {faded:?} s later; their bodies gone {gone}; the horde {} (was {horde})",
            g.horde
        );
        assert!(remains >= 2 && looked.is_none() && first.is_some() && arm_left);
        assert!(all.is_some() && fading >= 1 && faded.is_some() && gone && g.horde == horde);
        assert_eq!(g.tidy.bodies as usize, remains);
    }

    /// D-130: a dead player's body stays while they watch it, and while another has it picked
    /// out with the contraption wand; then, unseen, it goes.
    #[test]
    fn a_dead_players_body_clears_and_a_held_part_stays() {
        let mut g = scene(3.0);
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        let at = AT + Vec3::new(0.0, 0.0, 45.0);
        stand(&mut g, 1, at, at + Vec3::Z);
        for _ in 0..30 {
            g.step();
        }
        let bodies = g.corpses.len();
        g.kill_as(1, Cause::Other, false).expect("killed");
        assert_eq!(g.corpses.len(), bodies + 1);
        let corpse = g.corpses[bodies].parts.clone();
        let board = g.stats.board(&[]);
        // dead, they watch it, so it stays; then they are back (in the town's hospital)
        let while_dead = until(&mut g, 3.5, |g| g.corpses.len() == bodies);
        let back = until(&mut g, 10.0, |g| g.players[1].mode == Mode::Walk);
        // its arm picked out by player 0's contraption wand (D-23), the rest let lie: it stays
        g.players[0].selected.push(corpse[h::FOREARM_R]);
        let held = until(&mut g, 6.0, |g| g.corpses.len() == bodies);
        g.players[0].selected.clear();
        let gone = until(&mut g, 6.0, |g| g.corpses.len() == bodies);
        let faded = until(&mut g, FADE_SECS + 1.0, |g| g.tidy.fading.is_empty());
        let parts_gone = corpse.iter().all(|&b| g.world.body(b).is_err());
        println!(
            "TIDY: a player's body 45 m behind you: while they watched it gone {while_dead:?}; they were back after {back:?} s; its arm picked out, gone {held:?}; let go, gone after {gone:?} s, faded {faded:?} s after that, its parts gone {parts_gone}"
        );
        assert!(while_dead.is_none() && back.is_some() && held.is_none());
        assert!(gone.is_some() && faded.is_some() && parts_gone);
        // the deaths board is the stats', not the bodies': as it was
        assert_eq!(g.stats.board(&[]), board);
    }

    /// A dead zombie lying on the far floor at `at`, settled: its remains, taken out of the list
    /// so nothing else of the game has them.
    fn dead_body(g: &mut Game, at: Vec3) -> h::Body {
        g.spawn_zombie(at, 0.0).expect("a zombie");
        let z = g.zombies.len() - 1;
        if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
            r.stop_motors();
        }
        g.zombies[z].brain = None;
        g.zombies[z].settle = 0;
        let pelvis = g.zombies[z].body.parts[h::PELVIS];
        // (lying `dead_lies`, then remains)
        for _ in 0..((3.0 / DT) as u64) {
            g.step();
        }
        let i = g
            .pieces
            .iter()
            .position(|b| b.parts[h::PELVIS] == pelvis)
            .expect("its remains");
        g.pieces.remove(i)
    }

    /// The highest point of a body's parts above the floor (m), its parts' middles' lowest, and
    /// its pelvis's height.
    fn heights(g: &Game, body: &h::Body) -> (f32, f32, f32) {
        let mut top = f32::MIN;
        let mut low = f32::MAX;
        for (i, &b) in body.parts.iter().enumerate() {
            if body.spec.parts[i].cut {
                continue;
            }
            let Some((p, _)) = pose(&g.world, b) else {
                continue;
            };
            let reach = match body.spec.parts[i].geometry {
                h::Geometry::Capsule {
                    half_height,
                    radius,
                } => half_height + radius,
                h::Geometry::Box(h) => h.length(),
            };
            top = top.max(p.y + reach);
            low = low.min(p.y);
        }
        let pelvis = g.body_at(body.parts[h::PELVIS]);
        (top, low, pelvis.y)
    }

    /// D-130's addition: a body going sinks into the ground at an even speed over `FADE_SECS` and
    /// every page is told to draw it fainter over the same time (the event, and the objects as a
    /// page joining then is sent them); at the end it is gone from the world and the pages.
    #[test]
    fn a_body_going_sinks_into_the_ground_and_fades() {
        let mut g = scene(600.0);
        let body = dead_body(&mut g, AT + Vec3::new(0.0, 0.0, 40.0));
        let parts = body.parts.clone();
        let objs: Vec<usize> = (0..g.objs.len())
            .filter(|&i| g.objs[i].alive && g.objs[i].body.is_some_and(|b| parts.contains(&b)))
            .collect();
        let before = heights(&g, &body);
        g.events.clear();
        g.fade_body(body);
        let told = g.events.iter().find(|e| e["k"] == "fade").map(|e| {
            (
                e["objs"].as_array().map_or(0, |a| a.len()),
                e["secs"].clone(),
            )
        });
        let sink = g.tidy.fading[0].sink;
        let mut at = Vec::new();
        let quarter = (FADE_SECS / 4.0 / DT).round() as u64;
        for q in 1..=4 {
            for _ in 0..(quarter - u64::from(q == 4)) {
                g.step();
            }
            at.push(heights(&g, &g.tidy.fading[0].body));
        }
        let joining = g.obj_json(objs[0]);
        g.step();
        let gone = parts.iter().all(|&b| g.world.body(b).is_err())
            && objs
                .iter()
                .all(|&o| !g.objs[o].alive && g.removed.contains(&o));
        let fmt = |h: &(f32, f32, f32)| format!("top {:.2}, pelvis {:.2}", h.0, h.2);
        println!(
            "TIDY FADE: a dead zombie set fading: told {told:?}, sinking {sink:.3} m/s; before {}; a quarter on {}, half {}, three quarters {}, the last tick {}; a page joining then is sent {}; gone after {FADE_SECS} s {gone}",
            fmt(&before),
            fmt(&at[0]),
            fmt(&at[1]),
            fmt(&at[2]),
            fmt(&at[3]),
            joining["fade"]
        );
        assert_eq!(told, Some((objs.len(), json!(FADE_SECS))));
        // down by its sinking every quarter (within 2 cm), its top under the floor at the end
        let drop = |a: &(f32, f32, f32), b: &(f32, f32, f32)| a.2 - b.2;
        let quarter = sink * FADE_SECS / 4.0;
        assert!(
            (drop(&before, &at[0]) - quarter).abs() < 0.02,
            "{before:?} {at:?}"
        );
        assert!((drop(&at[0], &at[1]) - quarter).abs() < 0.02, "{at:?}");
        assert!(
            at[3].0 < 0.02,
            "its top {} over the floor at the end",
            at[3].0
        );
        assert!(joining["fade"][1].as_f64().is_some_and(|l| l < 0.1));
        assert!(gone);
    }

    /// D-130's addition: what rests on a fading body rides down with it and comes to rest on the
    /// ground (no drop through a ghost); three quarters through, little of the body stands up.
    #[test]
    fn what_rests_on_a_fading_body_rides_down_with_it() {
        let mut g = scene(600.0);
        let at = AT + Vec3::new(0.0, 0.0, 40.0);
        let body = dead_body(&mut g, at);
        // a crate set on its chest
        let chest = g.body_at(body.parts[h::CHEST]);
        let i = g
            .objs
            .iter()
            .position(|o| o.alive && o.mat == "wood")
            .expect("a crate");
        let crate_body = g.objs[i].body.expect("its body");
        if let Ok(mut b) = g.world.body_mut(crate_body) {
            let _ = b.set_position_and_rotation(
                v3(chest + Vec3::Y * 0.75),
                oxijolt::Quat::IDENTITY,
                oxijolt::Activation::Activate,
            );
            let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
        }
        for _ in 0..120 {
            g.step();
        }
        let on_it = g.body_at(crate_body).y;
        g.fade_body(body);
        let mut fastest = 0.0f32;
        let mut tops = Vec::new();
        for t in 0..((FADE_SECS / DT) as u64 + 60) {
            g.step();
            let v = g
                .world
                .body(crate_body)
                .map_or(0.0, |b| -b.linear_velocity().y);
            fastest = fastest.max(v);
            if t == (FADE_SECS * 0.75 / DT) as u64 {
                tops.push(heights(&g, &g.tidy.fading[0].body).0);
            }
        }
        let after = g.body_at(crate_body).y;
        println!(
            "TIDY FADE: a 1 m crate resting on a fading body: its middle at {on_it:.2} m on it, {after:.2} m after (on the floor); falling at most {fastest:.2} m/s on the way; the body's top three quarters through the fade {:.2} m over the floor",
            tops[0]
        );
        // (a crate is a metre on a side: on the floor its middle is half a metre up)
        assert!(on_it > 0.7 && (after - 0.5).abs() < 0.05);
        assert!(fastest < 1.0, "it fell {fastest} m/s");
        assert!(
            tops[0] < 0.15,
            "three quarters through, its top {} m up",
            tops[0]
        );
    }

    /// D-130's addition: past `remains_most` the oldest remains fade out rather than vanish.
    #[test]
    fn past_the_remains_limit_the_oldest_fades() {
        let mut g = scene(600.0);
        g.settings.set_for_test(settings::K::RemainsMost, 2.0);
        for k in 0..3 {
            g.spawn_zombie(AT + Vec3::new(k as f32 * 2.0, 0.0, 40.0), 0.0)
                .expect("a zombie");
            let z = g.zombies.len() - 1;
            if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
                r.stop_motors();
            }
            g.zombies[z].brain = None;
            g.zombies[z].settle = 0;
        }
        for _ in 0..((1.5 / DT) as u64) {
            g.step();
        }
        let (pieces, fading) = (g.pieces.len(), g.tidy.fading.len());
        let faded = until(&mut g, FADE_SECS + 1.0, |g| g.tidy.fading.is_empty());
        println!(
            "TIDY FADE: three remains at a limit of two: {pieces} kept, {fading} fading; it went {faded:?} s later"
        );
        assert_eq!((pieces, fading), (2, 1));
        assert!(faded.is_some());
    }

    /// D-130's addition: a wrecked beam jeep clears as the others do, leaving the world and the
    /// pages; the car lot's E makes it new in its bay, and it drives.
    #[test]
    fn a_wrecked_beam_jeep_clears_and_comes_back_new() {
        let mut g = scene(3.0);
        let (bay, c) = g
            .lot
            .iter()
            .enumerate()
            .find_map(|(i, l)| match l {
                Some(crate::lot::LotCar::Beam(c)) => Some((i, *c)),
                _ => None,
            })
            .expect("a beam jeep in the lot");
        g.reset_beam(c, W, 0.0);
        for _ in 0..30 {
            g.step();
        }
        g.blow_up_beam(None, c);
        let wrecked = g.beam_wrecked(c);
        let standing = g.vehicles_standing();
        let objs = std::iter::once(g.beams[c].obj)
            .chain(g.beams[c].wheels.iter().copied())
            .collect::<Vec<_>>();
        let cleared = until(&mut g, 20.0, |g| g.beams[c].gone);
        let objs_gone = objs
            .iter()
            .all(|&o| !g.objs[o].alive && g.removed.contains(&o));
        let fewer = g.vehicles_standing();
        // held to the world's step a while: it is not stepped, nothing meets it
        let parked = g.beams[c].body.frame().0;
        for _ in 0..60 {
            g.step();
        }
        let still = g.beams[c].body.frame().0.distance(parked);
        // E at its bay: made new there
        g.removed.clear();
        g.added.clear();
        let made = g.fresh_bay(bay);
        let back = !g.beams[c].gone
            && objs
                .iter()
                .all(|&o| g.objs[o].alive && g.added.contains(&o));
        let home = g.beams[c].body.frame().0;
        for _ in 0..30 {
            g.step();
        }
        // and driven 3 s
        g.enter_beam_running(0, c);
        let from = g.beams[c].body.frame().0;
        g.players[0].input.f = 1.0;
        for _ in 0..((3.0 / DT) as u64) {
            g.step();
        }
        g.players[0].input.f = 0.0;
        let went = g.beams[c].body.frame().0.distance(from);
        println!(
            "TIDY: the lot's {} blown up 120 m behind you (wrecked {wrecked}): cleared after {cleared:?} s, its objects gone {objs_gone}, vehicles standing {fewer} (were {standing}), parked {still:.3} m from where it was kept a second on; E at its bay: {made:?}, back {back} at ({:.1}, {:.1}); driven 3 s it went {went:.1} m",
            g.beams[c].model, home.x, home.z
        );
        assert!(wrecked && cleared.is_some() && objs_gone && fewer + 1 == standing);
        assert!(still < 1e-3 && made.is_ok() && back && went > 5.0);
        assert_eq!(g.vehicles_standing(), standing);
    }

    /// D-130: the police car's wreck cleared, the next one wrecked is replaced as D-31 has it, in
    /// the cleared wreck's slot.
    #[test]
    fn the_police_car_is_replaced_after_its_wreck_cleared() {
        let mut g = scene(3.0);
        g.settings.set_for_test(settings::K::CopAgain, 5.0);
        let police: Vec<usize> = (0..g.vehs.len())
            .filter(|&s| g.vehs[s].model == "police" && standing(&g, s))
            .filter(|s| !g.lot_slots().contains(s))
            .collect();
        let cop = police[0];
        let (group, slots) = (g.vehs[cop].group, g.vehs.len());
        let mut file = vehicle::load(&g.root.join(vehicle::model_path("police"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(cop);
        let cop = g
            .spawn_vehicle("police", file, group, W, 0.0, false, None)
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.blow_up_vehicle(cop, None);
        // replaced after `cop_again`, the wreck cleared after its time (in town or not)
        let new = until(&mut g, 10.0, |g| g.vehs.len() > slots);
        let cleared = until(&mut g, 10.0, |g| !standing(g, cop));
        let fresh = g.vehs.len() - 1;
        // the new one wrecked (in the middle of town): the next takes the cleared wreck's slot
        // (two at most)
        g.blow_up_vehicle(fresh, None);
        let again = until(&mut g, 10.0, |g| {
            standing(g, cop) && g.vehs[cop].engine > 0.0
        });
        println!(
            "TIDY: the police car wrecked: replaced after {new:?} s, its wreck cleared after {cleared:?} more; the new one wrecked: one stands in the cleared slot after {again:?} s; {} slots (were {slots})",
            g.vehs.len()
        );
        assert!(new.is_some() && cleared.is_some() && again.is_some());
        assert_eq!(g.vehs.len(), slots + 1);
    }

    /// D-130: what a look costs (µs, the median and the most of 200): the town as it starts with
    /// eight players, then with 30 zombies' remains, the eight players' bodies and 12 wrecks
    /// (nothing due); and the one look that clears what is due and unseen.
    #[test]
    #[ignore = "a measure: cargo test -p play --release tidy_cost -- --ignored --nocapture"]
    fn tidy_cost() {
        use std::time::Instant;
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..8 {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        for _ in 0..120 {
            g.step();
        }
        let looks = |g: &mut Game, n: usize| -> (f64, f64) {
            let mut t: Vec<f64> = (0..n)
                .map(|_| {
                    g.tick = (g.tick / EVERY + 1) * EVERY;
                    let t0 = Instant::now();
                    g.tidy_up();
                    t0.elapsed().as_secs_f64() * 1e6
                })
                .collect();
            t.sort_by(f64::total_cmp);
            (t[n / 2], t[n - 1])
        };
        let empty = looks(&mut g, 200);
        g.settings.set_for_test(settings::K::DeadLies, 1.0);
        for i in 0..30 {
            let at = AT + Vec3::new((i % 6) as f32 * 3.0, 0.0, (i / 6) as f32 * 3.0);
            g.spawn_zombie(at, 0.0).expect("a zombie");
            let z = g.zombies.len() - 1;
            g.cut_zombie(z, h::HEAD).expect("its head off");
        }
        for k in 0..8 {
            g.kill_as(k, Cause::Other, false).expect("killed");
        }
        let cars: Vec<usize> = (0..g.vehs.len())
            .filter(|&s| standing(&g, s) && !g.wrecked(s))
            .take(12)
            .collect();
        for &s in &cars {
            g.blow_up_vehicle(s, None);
        }
        for _ in 0..150 {
            g.step();
        }
        let wrecks = (0..g.vehs.len())
            .filter(|&s| standing(&g, s) && g.wrecked(s))
            .count();
        let (pieces, bodies) = (g.pieces.len(), g.corpses.len());
        let loaded = looks(&mut g, 200);
        g.settings.set_for_test(settings::K::WrecksClear, 0.001);
        g.settings.set_for_test(settings::K::DeadClear, 0.001);
        g.tick = (g.tick / EVERY + 1) * EVERY + 600;
        let t0 = Instant::now();
        g.tidy_up();
        let clearing = t0.elapsed().as_secs_f64() * 1e6;
        println!(
            "TIDY COST: a look with nothing to look at {:.1} µs (most {:.1}); with {pieces} remains and pieces, {bodies} players' bodies, {wrecks} wrecks and 8 players {:.1} µs (most {:.1}); the look that cleared {} wrecks and {} bodies {clearing:.0} µs, leaving {} pieces (the town's horde, killed by the blasts, in the dead players' sight) and {} players' bodies (watched by their players); a look is every {EVERY} steps",
            empty.0,
            empty.1,
            loaded.0,
            loaded.1,
            g.tidy.wrecks,
            g.tidy.bodies,
            g.pieces.len(),
            g.corpses.len()
        );
    }

    /// D-130: a restart is a new game: none of a world's wrecks and none of its dead are in it.
    #[test]
    fn a_new_game_has_no_wrecks_and_no_dead() {
        let mut g = scene(600.0);
        wreck_at(&mut g, W);
        g.spawn_zombie(AT + Vec3::new(5.0, 0.0, 30.0), 0.0)
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        g.cut_zombie(z, h::HEAD).expect("its head off");
        g.kill_as(0, Cause::Other, false).expect("killed");
        for _ in 0..((1.5 / DT) as u64) {
            g.step();
        }
        let (wrecks, dead) = (
            (0..g.vehs.len())
                .filter(|&s| standing(&g, s) && g.wrecked(s))
                .count(),
            g.pieces.len() + g.corpses.len(),
        );
        let mut fresh = Game::new(1987, &repo_root()).expect("a game");
        clear(&mut fresh);
        for _ in 0..10 {
            fresh.step();
        }
        let fresh_wrecks = (0..fresh.vehs.len())
            .filter(|&s| standing(&fresh, s) && fresh.wrecked(s))
            .count();
        println!(
            "TIDY: a world with {wrecks} wreck and {dead} dead bodies and pieces; a new game: {fresh_wrecks} wrecks, {} pieces, {} bodies",
            fresh.pieces.len(),
            fresh.corpses.len()
        );
        assert!(wrecks == 1 && dead >= 2);
        assert!(fresh_wrecks == 0 && fresh.pieces.is_empty() && fresh.corpses.is_empty());
    }
}
