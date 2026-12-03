//! Spells on key 6 (D-177). The owner, 2026-11-14: spells yes, "spawning, despawning, dark-magic
//! editing (LLM/MCP changing attributes), fire. Hold on water.", and of the wand: "it's just one wand
//! for all spells, if you lose your wand ... you lose it for all the other spell stuff". No money,
//! mining or crafting.
//!
//! - **The list** (`SPELLS`): 6 with the wand in hand is the spell wand (its code 6 in the snapshot);
//!   the page shows the list, 6 again goes to the next spell that is ready (as 1 goes between the gun
//!   and the hands), the wheel picks what to spawn, and the left button casts where you look (from
//!   the wand's tip). The page sends the pick with its input (`Input::spell`, `Input::what`): a cast
//!   is player input, applied at the tick it comes (D-14). Dark magic is listed, not ready; fire is
//!   ready since D-188 (`fire::cast_fire`: the first thing the look meets catches, if it burns).
//!   Without the wand (never had one, lost it, or the sword thrown and not back) 6 does nothing, as
//!   2 to 5 (D-169).
//! - **Spawn** (`cast_spawn`): what is picked from the list built from the data files at start
//!   (`Spells::made`): `things/*.toml` that stand free (no weld to the world, no lamp, screen or fire
//!   of the town's) and `vehicles/*.toml` but those in `NOT_SPAWNED`. Made where you look within
//!   `REACH`, on a surface facing up (a vehicle on the ground), clear of players, bodies and walls,
//!   with a puff. Each caster has at most `SPAWN_MOST` in the world: the next takes the oldest nobody
//!   holds or is in away with a puff (all in use, none is made). What is made is an ordinary thing or
//!   vehicle anyone may use (a vehicle parked, off).
//! - **Despawn** (`cast_despawn`): what you look at within `REACH` vanishes with a puff, if it is a
//!   loose thing or an empty vehicle; never a player, an occupied vehicle, anything held to the world
//!   (buildings, a thing on its weld) or the boards. Anyone's spawned thing goes for good and counts
//!   for nobody; a world thing is kept in the caster's list (`Caster::taken`, at most
//!   `DESPAWN_MOST`: the next brings the earliest back where it stood) and comes back by its home's
//!   rules (`comeback.rs`: a fresh one at home a minute on) or at the next daily change
//!   (`Game::spells_daily`, the hook for D-176's daily step).
//! - **Creatures** (D-177's addition; the owner, 2026-11-15: "zombies and spiders should be
//!   spawnable, and they should be in berserk/run mode quickly / eventually is fine"): the list ends
//!   with each kind of zombie the town has and the spider (`Spells::add_creatures`). One is made
//!   where you look as a thing is, set down clear of everything (`zombie_room`, `spider_room`; a
//!   spider on the ground only, its legs spread), and `BERSERK_AFTER` s on it is berserk: a zombie
//!   runs at the nearest player wherever they are, a spider goes for them as D-187's does at a car
//!   (at their car if they sit in one, else at them on foot), its eyes hot. They count among the
//!   caster's ten, and the world holds at most `ZOMBIES_MOST` spawned zombies and `SPIDERS_MOST`
//!   spawned spiders (their cost measured, play's `tests/spawnzs.rs`); a cast past either says so.
//!   Despawn takes anyone's spawned creature away for good, alive or dead; a dead spider spawned
//!   lies its while and is taken away rather than standing again. The town's own are not taken.
//! - **Casters** are kept by name (a page's player is named, D-157), so a page that comes back keeps
//!   its own and its caps; casts come at most every `CAST_GAP` (D-159).

use super::*;
use std::collections::VecDeque;

/// The spells on key 6 in the list's order, and whether each is ready (the rest show "later").
pub(crate) const SPELLS: [(&str, bool); 6] = [
    ("spawn", true),
    ("despawn", true),
    ("dark magic", true),
    ("fire", true),
    ("herd", true),
    ("hack", true),
];
/// The spells' numbers as the page sends them (`Input::spell`, 1 the first of `SPELLS`).
pub(crate) const SPAWN: u8 = 1;
pub(crate) const DESPAWN: u8 = 2;
/// The fire spell (D-188): what the look meets catches, if it can burn (`fire::cast_fire`).
pub(crate) const FIRE: u8 = 4;
/// The most things one caster has spawned in the world at once, and the most world things one has
/// despawned at once (the brief's 10 each).
pub(crate) const SPAWN_MOST: usize = 10;
pub(crate) const DESPAWN_MOST: usize = 10;
/// How far a spell reaches from the eye (m).
pub(crate) const REACH: f32 = 30.0;
/// A cast at most every this many ticks (0.5 s; D-159).
pub(crate) const CAST_GAP: u64 = 30;
/// A spawned zombie or spider is berserk this long after it is cast (s; the brief's "within a few
/// seconds", D-177's addition): a zombie stands up and looks about first, a spider stands.
pub(crate) const BERSERK_AFTER: f32 = 2.0;
/// The most spawned zombies living in the world at once, and spawned spiders (living or lying
/// dead), whoever spawned them (D-177's addition; from what each costs a step, `tests/spawnzs.rs`).
pub(crate) const ZOMBIES_MOST: usize = 20;
pub(crate) const SPIDERS_MOST: usize = 4;
/// What a cast past those says (the numbers as above).
pub(crate) const ZOMBIES_FULL: &str = "20 spawned zombies at most: that many are out";
pub(crate) const SPIDERS_FULL: &str = "4 spawned spiders at most: that many are out";
/// The spawned spider's file name in the list.
pub(crate) const SPIDER: &str = "spider";
/// The witch's row in the list (D-213).
pub(crate) const WITCH: &str = "witch";
/// A surface faces up enough to set something on when its normal's up is at least this (45°).
const SURFACE_UP: f32 = 0.7;
/// A thing is made this far over the surface it is cast at, and falls onto it (m).
const ABOVE: f32 = 0.03;
/// What a thing may sink into the static world where it is made and still be made (m): a kerb's
/// slope under one corner.
const SINK_MOST: f32 = 0.02;
/// Looked at every so many ticks: spawned things gone by other means, a home's fresh one back, a
/// thing waiting for its place to clear.
const EVERY: u64 = 30;
/// The vehicle files not in the spawn list, and why.
pub(crate) const NOT_SPAWNED: [(&str, &str); 6] = [
    (
        "cab",
        "the cybercab drives itself and has no wheel or pedals (D-148)",
    ),
    ("roadcop", "the police roadster is on no list (D-145)"),
    (
        "cybercop",
        "the police cyber truck is the robots' own (D-191)",
    ),
    (
        "limo_rear",
        "the limo's back half: the limo is made whole, both halves welded",
    ),
    (
        "trailer",
        "no engine: the 18-wheeler is made with its own trailer",
    ),
    ("utility", "no engine: the hitch kit's trailer (D-158)"),
];

/// What a spawnable is made from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Thing,
    Vehicle,
    /// A zombie of the kind whose model is the row's file (D-177's addition).
    Zombie,
    Spider,
    /// The witch (D-213): she comes there, one at most.
    Witch,
}

impl Kind {
    /// What the page calls it (the puff's size).
    pub(crate) fn word(self) -> &'static str {
        match self {
            Kind::Thing => "thing",
            Kind::Vehicle => "vehicle",
            Kind::Zombie => "zombie",
            Kind::Spider => "spider",
            Kind::Witch => "witch",
        }
    }
}

/// One row of the spawn list: its file's name, what the file calls it, and its kind.
#[derive(Clone, Debug)]
pub(crate) struct Spawnable {
    pub(crate) file: &'static str,
    pub(crate) name: String,
    pub(crate) kind: Kind,
}

/// What a spell made and is still in the world: a thing (its object) or a vehicle's slots (the
/// limo's two halves, the 18-wheeler's tractor and trailer).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Made {
    Thing(usize),
    Vehicles(Vec<usize>),
    /// A zombie by its serial, a spider by its (D-177's addition): their places in the lists move.
    Zombie(u64),
    Spider(u32),
}

#[derive(Clone, Debug)]
pub(crate) struct Spawned {
    pub(crate) made: Made,
    pub(crate) what: &'static str,
}

/// A world thing a spell took away: what makes it again, and where it stood.
#[derive(Clone)]
pub(crate) struct Taken {
    pub(crate) took: Took,
    pub(crate) at: Vec3,
}

#[derive(Clone)]
pub(crate) enum Took {
    /// A loose thing: its drawn parts (its shapes are those with a colour slot), its sound, whether
    /// the page lets it rest, its mass and friction, its turn, the inset its shapes were drawn in
    /// by, and the town's thing (`things`) it was, if one.
    Thing {
        parts: Vec<Vis>,
        mat: &'static str,
        rests: bool,
        mass: f32,
        friction: f32,
        rot: Quat,
        inset: f32,
        fixture: Option<usize>,
        /// Held to the world where it stood when taken (a tree, a board, a lamp; spawnzs2): welded
        /// at its anchor again when it comes back.
        welded: bool,
    },
    /// A vehicle (or the limo's halves, or the rig's tractor and trailer): its slots, its model,
    /// paint and factory numbers, the way it faced (degrees).
    Vehicles {
        slots: Vec<usize>,
        model: &'static str,
        paint: Option<String>,
        spec: Option<factory::Spec>,
        heading: f32,
    },
}

/// One caster's spells: by name, what they have spawned (oldest first), the world things they have
/// despawned (earliest first), and when they last cast.
#[derive(Default)]
pub(crate) struct Caster {
    pub(crate) name: String,
    pub(crate) spawned: VecDeque<Spawned>,
    pub(crate) taken: VecDeque<Taken>,
    pub(crate) cast_at: Option<u64>,
}

/// The world's spells: the spawn list, the casters, what waits to come back, the vehicle slots
/// spells emptied (for the next spawned vehicle).
#[derive(Default)]
pub(crate) struct Spells {
    pub(crate) list: Vec<Spawnable>,
    pub(crate) casters: Vec<Caster>,
    pub(crate) back: Vec<Taken>,
    pub(crate) free: Vec<usize>,
    /// The town's spiders a spell took away: when each one's next stands in a lair of its own
    /// (spawnzs2; the world's `spider_again` on, as after a death).
    pub(crate) spiders_due: Vec<u64>,
}

/// Why a cast did nothing (the page shows the words in its list, the caster alone).
type Refused = &'static str;

impl Spells {
    /// The spawn list from the data files under `root`: the free things (`things/*.toml` with no
    /// weld to the world and none of the town's lamp, screen or fire), then the vehicles
    /// (`vehicles/*.toml` but `NOT_SPAWNED`), each in its file's name's order.
    pub(crate) fn made(root: &Path) -> Spells {
        let names = |dir: &str| -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(root.join(dir))
                .map(|d| {
                    d.flatten()
                        .filter_map(|e| {
                            let n = e.file_name().to_string_lossy().into_owned();
                            n.strip_suffix(".toml").map(str::to_string)
                        })
                        .collect()
                })
                .unwrap_or_default();
            v.sort();
            v
        };
        let mut list = Vec::new();
        for n in names("things") {
            let Ok(f) = thing::load(&root.join(thing::model_path(&n))) else {
                continue;
            };
            if f.hold().is_some()
                || f.lamp().is_some()
                || f.screen().is_some()
                || f.burns().is_some()
            {
                continue;
            }
            list.push(Spawnable {
                file: Box::leak(n.into_boxed_str()),
                name: f.name.clone(),
                kind: Kind::Thing,
            });
        }
        for n in names("vehicles") {
            if NOT_SPAWNED.iter().any(|(m, _)| *m == n) {
                continue;
            }
            let Ok(f) = vehicle::load(&root.join(vehicle::model_path(&n))) else {
                continue;
            };
            // (the 18-wheeler is the tractor's file: it comes with its trailer)
            let name = if n == "semi" {
                "18-wheeler".to_string()
            } else {
                f.name.clone()
            };
            list.push(Spawnable {
                file: Box::leak(n.into_boxed_str()),
                name,
                kind: Kind::Vehicle,
            });
        }
        Spells {
            list,
            ..Spells::default()
        }
    }

    /// The creatures at the end of the list (D-177's addition): each zombie kind the town has by
    /// its model (`zombies`, the kits' order) and the spider.
    pub(crate) fn add_creatures(&mut self, zombies: &[String]) {
        for m in zombies {
            let name = match m.as_str() {
                "city-zombie" => "city zombie".to_string(),
                "city-zombie-strong" => "strong zombie".to_string(),
                other => other.replace('-', " "),
            };
            self.list.push(Spawnable {
                file: Box::leak(m.clone().into_boxed_str()),
                name,
                kind: Kind::Zombie,
            });
        }
        self.list.push(Spawnable {
            file: SPIDER,
            name: SPIDER.to_string(),
            kind: Kind::Spider,
        });
        // (the witch, to call her for a test or a look, D-213)
        self.list.push(Spawnable {
            file: WITCH,
            name: WITCH.to_string(),
            kind: Kind::Witch,
        });
    }

    /// The list as the page takes it (`{"t": "spells"}`).
    pub(crate) fn json(&self) -> String {
        json!({
            "t": "spells",
            "spells": SPELLS.iter().map(|(n, ready)| json!({"name": n, "ready": ready})).collect::<Vec<_>>(),
            "spawn": self.list.iter().map(|s| json!({
                "file": s.file,
                "name": s.name,
                "kind": s.kind.word(),
            })).collect::<Vec<_>>(),
            "spawn_most": SPAWN_MOST,
            "despawn_most": DESPAWN_MOST,
        })
        .to_string()
    }

    /// Whoever spawned `m`, and which of theirs it is.
    fn spawned_by(&self, m: &Made) -> Option<(usize, usize)> {
        self.casters.iter().enumerate().find_map(|(c, k)| {
            k.spawned
                .iter()
                .position(|s| match (&s.made, m) {
                    (Made::Thing(a), Made::Thing(b)) => a == b,
                    (Made::Vehicles(a), Made::Vehicles(b)) => a.iter().any(|s| b.contains(s)),
                    (Made::Zombie(a), Made::Zombie(b)) => a == b,
                    (Made::Spider(a), Made::Spider(b)) => a == b,
                    _ => false,
                })
                .map(|i| (c, i))
        })
    }
}

/// What a ray met (`spell_target`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    Vehicle(usize),
    Thing(usize),
    /// A zombie by its serial, a spider by its (D-177's addition; any, spawned or the town's, since
    /// spawnzs2).
    Zombie(u64),
    Spider(u32),
    /// What despawn takes since spawnzs2 (the owner, 2026-11-23: "despawn should remove anything
    /// including town zombies"), each gone for good: a black robot (its index), a beam car, the
    /// dead (a body lying, a piece, a body in a seat), a fire barrel, a lamp's post, a gun or a wand
    /// lying, a wheel knocked off.
    Robot(usize),
    Beam(usize),
    Corpse(usize),
    Piece(usize),
    Seated(usize),
    Barrel(usize),
    Post(usize),
    Gun(usize),
    Wand(usize),
    Wheel(usize),
}

impl Game {
    /// The caster player `k` is (by their name), made if new.
    pub(crate) fn caster_of(&mut self, k: usize) -> usize {
        let name = self.players[k].name.clone();
        match self.spells.casters.iter().position(|c| c.name == name) {
            Some(c) => c,
            None => {
                self.spells.casters.push(Caster {
                    name,
                    ..Caster::default()
                });
                self.spells.casters.len() - 1
            }
        }
    }

    /// Player `k`'s page told how many they have out and gone, and why a cast did nothing, if it did.
    pub(crate) fn tell_spells(&mut self, k: usize, why: Option<&str>) {
        let c = self.caster_of(k);
        let (out, gone) = (
            self.spells.casters[c].spawned.len(),
            self.spells.casters[c].taken.len(),
        );
        let mut m = json!({"t": "spells_mine", "spawned": out, "taken": gone});
        if let Some(w) = why {
            m["why"] = json!(w);
        }
        let _ = self.players[k].tx.send(Out::Text(m.to_string()));
    }

    /// Player `k` holding the spell wand (6, D-177), each tick: a click casts the spell picked.
    pub(crate) fn spell_wand(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let input = self.players[k].input;
        let p = &mut self.players[k];
        // (its other buttons do nothing yet: seen and forgotten)
        p.thrown = input.throws;
        p.reloads = input.reloads;
        p.stows = input.stows;
        p.ext = 0.0;
        p.blade = None;
        let click = input.clicks != p.clicks;
        p.clicks = input.clicks;
        // (the hack, D-212: held on a robot, each tick)
        if input.spell == hack::HACK {
            self.hack_hold(k, eye, look, input.grab);
            return;
        }
        if !click {
            return;
        }
        let tick = self.tick;
        let c = self.caster_of(k);
        if self.spells.casters[c]
            .cast_at
            .is_some_and(|t| tick < t + CAST_GAP)
        {
            return;
        }
        self.spells.casters[c].cast_at = Some(tick);
        let done = match input.spell {
            SPAWN => self.cast_spawn(k, eye, look, input.what as usize),
            DESPAWN => self.cast_despawn(k, eye, look),
            FIRE => self.cast_fire(k, eye, look),
            // (the herd, D-211: the zombies in a circle where you look become yours)
            herd::HERD => self.cast_herd(k, eye, look),
            // (dark magic, D-203: the click opens the page's text box; its words come by themselves)
            darkmagic::DARK => return,
            n if (n as usize) <= SPELLS.len() && n > 0 => Err("not yet: later"),
            _ => Err("pick a spell"),
        };
        if let Err(why) = done {
            let id = self.players[k].id;
            let at = self.wand_tip(k).unwrap_or(eye + look * 0.6);
            self.event("spell_fizzle", at, json!({"by": id, "why": why}));
        }
        self.tell_spells(k, done.err());
    }

    /// What a spell cast by player `k` along `look` meets within `REACH`: the body, the point, the
    /// surface's normal and how far; none when nothing (the car they ride in left out).
    pub(crate) fn spell_ray(
        &self,
        k: usize,
        eye: Vec3,
        look: Vec3,
    ) -> Option<(BodyId, Vec3, Vec3, f32)> {
        let own = self.own_bodies(k);
        let filter = seats::tool_filter(&own);
        let ray = oxijolt::RayCast::new(v3(eye), (look * REACH).into());
        let hit = self.world.cast_ray(&ray, &filter).ok().flatten()?;
        let point = eye + look * REACH * hit.fraction;
        Some((
            hit.body,
            point,
            Vec3::from(hit.normal),
            REACH * hit.fraction,
        ))
    }

    /// Whether another player stands along `look` from `eye` nearer than `far`: their body as an
    /// upright capsule from their feet to their head.
    pub(crate) fn player_in_the_way(&self, k: usize, eye: Vec3, look: Vec3, far: f32) -> bool {
        self.player_on_look(k, eye, look, far).is_some()
    }

    /// The nearest other player on foot along `look` from `eye` nearer than `far`, and how far
    /// along (m).
    pub(crate) fn player_on_look(
        &self,
        k: usize,
        eye: Vec3,
        look: Vec3,
        far: f32,
    ) -> Option<(usize, f32)> {
        let steps = (far / 0.1).ceil().max(1.0) as usize;
        (0..self.players.len())
            .filter_map(|j| {
                if j == k || self.players[j].mode != Mode::Walk {
                    return None;
                }
                let feet = self.players[j]
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()))?;
                // the nearest points of the look's segment and the body's axis, sampled finely
                (0..=steps).find_map(|i| {
                    let d = far * i as f32 / steps as f32;
                    let p = eye + look * d;
                    let up = (p.y - feet.y).clamp(0.0, HEIGHT);
                    (p.distance(feet + Vec3::Y * up) < RADIUS + 0.05).then_some((j, d))
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Where a spell's trail leaves: the wand's tip (D-106), or just before the eye.
    fn spell_from(&self, k: usize, eye: Vec3, look: Vec3) -> Vec3 {
        self.wand_tip(k).unwrap_or(eye + look * 0.6)
    }

    /// Spawn (D-177): row `what` of the list made where player `k` looks.
    fn cast_spawn(&mut self, k: usize, eye: Vec3, look: Vec3, what: usize) -> Result<(), Refused> {
        let Some(s) = self.spells.list.get(what).cloned() else {
            return Err("pick what to spawn");
        };
        let Some((body, point, normal, far)) = self.spell_ray(k, eye, look) else {
            return Err("nothing there within reach");
        };
        if self.player_in_the_way(k, eye, look, far) {
            return Err("someone is in the way");
        }
        if normal.y < SURFACE_UP {
            return Err("aim at the ground or a surface");
        }
        if !self.room_to_spawn(k) {
            return Err("all yours are in use");
        }
        let yaw = self.players[k].input.yaw;
        let from = self.spell_from(k, eye, look);
        let id = self.players[k].id;
        let made = match s.kind {
            Kind::Thing => {
                let file = things().get(s.file).map_err(|_| "its file did not load")?;
                let built = file.build(&[]).map_err(|_| "its file did not load")?;
                // (its foot on the surface, a little over it, turned to face you)
                let low = built
                    .iter()
                    .map(|b| {
                        let m = glam::Mat3::from_quat(b.rot);
                        b.centre.y
                            - (m.x_axis.y.abs() * b.half.x
                                + m.y_axis.y.abs() * b.half.y
                                + m.z_axis.y.abs() * b.half.z)
                    })
                    .fold(f32::MAX, f32::min);
                let rot = Quat::from_rotation_y(yaw);
                let at = point + Vec3::Y * (ABOVE - low);
                if !self.thing_room(&built, at, rot) {
                    return Err("no room there");
                }
                self.make_room_for(k);
                let o = self
                    .spawn_loose(s.file, at, rot, &[], true)
                    .map_err(|_| "it could not be made")?;
                Made::Thing(o)
            }
            Kind::Vehicle => {
                let fixed = self
                    .world
                    .body(body)
                    .is_ok_and(|b| b.motion_type() == MotionType::Static);
                if !fixed {
                    return Err("a vehicle goes on the ground");
                }
                // (its nose the way you look, its middle where you look)
                let heading = (yaw + std::f32::consts::PI).to_degrees();
                let parts = self.group_places(s.file, point, heading);
                if parts.is_empty() {
                    return Err("its file did not load");
                }
                if !parts
                    .iter()
                    .all(|(f, at)| self.vehicle_room(f, *at, heading))
                {
                    return Err("no room there");
                }
                self.make_room_for(k);
                let slots = self
                    .spawn_group(s.file, parts[0].1, heading)
                    .map_err(|_| "it could not be made")?;
                Made::Vehicles(slots)
            }
            Kind::Zombie => {
                if self.refuge().is_some_and(|r| r.has(point)) {
                    return Err("never in the hospital");
                }
                let out = self
                    .zombies
                    .iter()
                    .filter(|z| z.berserk_at.is_some() && z.brain.is_some())
                    .count();
                if out >= ZOMBIES_MOST {
                    return Err(ZOMBIES_FULL);
                }
                let kind = self
                    .kits
                    .iter()
                    .position(|kit| kit.model == s.file)
                    .ok_or("its kind did not load")?;
                // (its feet on the surface, a little over it, facing you)
                let feet = point + Vec3::Y * ABOVE;
                if !self.zombie_room(feet) {
                    return Err("no room there");
                }
                self.make_room_for(k);
                self.spawn_zombie_of(kind, feet, yaw)
                    .map_err(|_| "it could not be made")?;
                let at = self.tick + (BERSERK_AFTER / DT).round() as u64;
                let z = self.zombies.last_mut().ok_or("it could not be made")?;
                z.berserk_at = Some(at);
                // (not a runner before its moment: berserk, it runs anyway)
                z.runner = false;
                Made::Zombie(z.serial)
            }
            Kind::Witch => {
                // (she comes where you cast, if the world has her and she is not here already,
                // D-213; never in the hospital, never beyond the highway)
                if !self.witch_on() {
                    return Err("the witch is off in this world");
                }
                if self.witch.witch.is_some() {
                    return Err("she is here already");
                }
                if self.refuge().is_some_and(|r| r.has(point))
                    || city::out_of(point, self.city.half + city::HW_VERGE) > -2.0
                {
                    return Err("not there");
                }
                let feet = point + Vec3::Y * ABOVE;
                self.witch_comes(feet, yaw + std::f32::consts::PI)
                    .map_err(|_| "she could not come")?;
                self.event(
                    "spell",
                    from,
                    json!({"by": id, "spell": "spawn", "to": [point.x, point.y, point.z]}),
                );
                self.event(
                    "spawned",
                    point,
                    json!({"by": id, "what": s.file, "kind": s.kind.word()}),
                );
                println!("play: player {id} called the witch");
                return Ok(());
            }
            Kind::Spider => {
                if self.refuge().is_some_and(|r| r.has(point)) {
                    return Err("never in the hospital");
                }
                let fixed = self
                    .world
                    .body(body)
                    .is_ok_and(|b| b.motion_type() == MotionType::Static);
                if !fixed {
                    return Err("a spider goes on the ground");
                }
                let out = self
                    .spiders
                    .iter()
                    .filter(|h| h.berserk_at.is_some())
                    .count();
                if out >= SPIDERS_MOST {
                    return Err(SPIDERS_FULL);
                }
                let feet = point + Vec3::Y * ABOVE;
                if !self.spider_room(feet) {
                    return Err("no room there");
                }
                self.make_room_for(k);
                self.spawn_spider(feet, yaw)
                    .map_err(|_| "it could not be made")?;
                let at = self.tick + (BERSERK_AFTER / DT).round() as u64;
                let h = self.spiders.last_mut().ok_or("it could not be made")?;
                h.berserk_at = Some(at);
                Made::Spider(h.serial)
            }
        };
        let at = self.made_at(&made);
        let c = self.caster_of(k);
        self.spells.casters[c].spawned.push_back(Spawned {
            made: made.clone(),
            what: s.file,
        });
        self.event(
            "spell",
            from,
            json!({"by": id, "spell": "spawn", "to": [at.x, at.y, at.z]}),
        );
        self.event(
            "spawned",
            at,
            json!({"by": id, "what": s.file, "kind": s.kind.word()}),
        );
        println!(
            "play: player {id} spawned a {} at ({:.1}, {:.1}, {:.1})",
            s.file, at.x, at.y, at.z
        );
        Ok(())
    }

    /// Whether player `k` may spawn one more: under `SPAWN_MOST`, or one of theirs nobody is in or on
    /// (or holds) to take away.
    fn room_to_spawn(&mut self, k: usize) -> bool {
        let c = self.caster_of(k);
        self.spells.casters[c].spawned.len() < SPAWN_MOST
            || self.spells.casters[c]
                .spawned
                .iter()
                .any(|s| !self.made_in_use(&s.made))
    }

    /// Whether anyone is in or on what a spell made (a vehicle), or holds it (a thing).
    fn made_in_use(&self, m: &Made) -> bool {
        match m {
            Made::Thing(o) => self.objs[*o]
                .body
                .is_some_and(|b| self.players.iter().any(|p| p.held == Some(b))),
            Made::Vehicles(slots) => slots
                .iter()
                .any(|&s| self.standing(s) && !self.vehicle_empty(s)),
            // (nobody is in or on a creature, or holds one)
            Made::Zombie(_) | Made::Spider(_) => false,
        }
    }

    /// Before player `k`'s next spawn: at `SPAWN_MOST`, their oldest that nobody is in or holds taken
    /// away with a puff.
    fn make_room_for(&mut self, k: usize) {
        let c = self.caster_of(k);
        while self.spells.casters[c].spawned.len() >= SPAWN_MOST {
            let Some(i) = (0..self.spells.casters[c].spawned.len())
                .find(|&i| !self.made_in_use(&self.spells.casters[c].spawned[i].made))
            else {
                break;
            };
            let old = self.spells.casters[c]
                .spawned
                .remove(i)
                .expect("a spawned thing");
            let by = self.players[k].id;
            self.vanish(&old.made, "oldest", by);
        }
    }

    /// Where something a spell made stands now (its middle; a vehicle's first chassis).
    fn made_at(&self, m: &Made) -> Vec3 {
        match m {
            Made::Thing(o) => self.objs[*o].body.map_or(Vec3::ZERO, |b| self.body_at(b)),
            Made::Vehicles(s) => s
                .first()
                .map_or(Vec3::ZERO, |&s| self.body_at(self.vehs[s].built.chassis)),
            Made::Zombie(s) => self
                .zombies
                .iter()
                .find(|z| z.serial == *s)
                .map_or(Vec3::ZERO, |z| self.body_at(z.body.parts[h::PELVIS])),
            Made::Spider(s) => self
                .spiders
                .iter()
                .find(|h| h.serial == *s)
                .map_or(Vec3::ZERO, |h| h.spider.torso_state(&self.world).0),
        }
    }

    /// Whether a zombie stood with its feet at `feet` stands in nothing (D-177's addition): a box
    /// the size of the biggest built (the strong zombie's, `STRONG_SIZE`) from just over its feet to
    /// over its head meets no body that moves and the static world no more than `SINK_MOST`, and no
    /// player stands in it.
    pub(crate) fn zombie_room(&self, feet: Vec3) -> bool {
        let half = Vec3::new(0.35, 0.95, 0.35) * STRONG_SIZE;
        let centre = feet + Vec3::Y * (0.05 + half.y);
        self.box_clear(centre, half, Quat::IDENTITY)
    }

    /// Whether a spider stood with its feet about `feet` stands in nothing (D-177's addition): an
    /// upright cylinder as wide as its legs spread at rest (the town's build) from 0.2 m over the
    /// ground (a kerb under a foot is let be) to over its back meets no body that moves and the
    /// static world no more than `SINK_MOST`, and no player stands in it.
    pub(crate) fn spider_room(&self, feet: Vec3) -> bool {
        let Ok(build) = spider::Walker::town().map(|w| w.town_build()) else {
            return false;
        };
        let reach = (0..lab::spider::LEGS)
            .map(|l| build.rest_foot(l).with_y(0.0).length())
            .fold(0.0, f32::max)
            + build.tibia.1;
        let (low, high) = (0.2, build.rest_height + 0.45);
        let half_h = (high - low) / 2.0;
        let Ok(shape) = Shape::new_cylinder(half_h, reach) else {
            return false;
        };
        let centre = feet + Vec3::Y * (low + half_h);
        if !self.shape_clear(&shape, centre, Quat::IDENTITY) {
            return false;
        }
        let r = Vec3::new(reach, half_h, reach);
        self.no_player_in(centre - r, centre + r)
    }

    /// Whether a box of half sizes `half` at `centre` turned `rot` meets no body that moves and the
    /// static world no more than `SINK_MOST`, and no player stands in its outline.
    fn box_clear(&self, centre: Vec3, half: Vec3, rot: Quat) -> bool {
        let Ok(shape) = Shape::new_box(half.into()) else {
            return false;
        };
        if !self.shape_clear(&shape, centre, rot) {
            return false;
        }
        let m = glam::Mat3::from_quat(rot);
        let ext = Vec3::new(
            m.x_axis.x.abs() * half.x + m.y_axis.x.abs() * half.y + m.z_axis.x.abs() * half.z,
            m.x_axis.y.abs() * half.x + m.y_axis.y.abs() * half.y + m.z_axis.y.abs() * half.z,
            m.x_axis.z.abs() * half.x + m.y_axis.z.abs() * half.y + m.z_axis.z.abs() * half.z,
        );
        self.no_player_in(centre - ext, centre + ext)
    }

    /// Whether `shape` at `centre` turned `rot` meets no body that moves and the static world no
    /// more than `SINK_MOST`.
    fn shape_clear(&self, shape: &Shape, centre: Vec3, rot: Quat) -> bool {
        let probe = oxijolt::CollideShape::new(shape, v3(centre), rot.into());
        self.world
            .collide_shape(&probe, &QueryFilter::new())
            .unwrap_or_default()
            .iter()
            .all(|h| {
                self.world
                    .body(h.body)
                    .is_ok_and(|b| b.motion_type() == MotionType::Static)
                    && h.penetration_depth <= SINK_MOST
            })
    }

    /// Whether no player on foot stands within the box from `lo` to `hi` (their feet within it, a
    /// body's width over, their height overlapping it): players on foot are not bodies.
    fn no_player_in(&self, lo: Vec3, hi: Vec3) -> bool {
        !self.players.iter().any(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
                .is_some_and(|f| {
                    f.x > lo.x - RADIUS
                        && f.x < hi.x + RADIUS
                        && f.z > lo.z - RADIUS
                        && f.z < hi.z + RADIUS
                        && f.y < hi.y
                        && f.y + HEIGHT > lo.y
                })
        })
    }

    /// Zombie `z` taken out of the world and the list for good (a spawned one despawned, D-177's
    /// addition), as the eraser takes one but quietly: the spell's puff is its going.
    fn forget_zombie(&mut self, z: usize) {
        let body = self.zombies.remove(z).body;
        let objs: Vec<usize> = (0..self.objs.len())
            .filter(|&o| {
                self.objs[o].alive && self.objs[o].body.is_some_and(|b| body.parts.contains(&b))
            })
            .collect();
        self.erase_body_quiet(body, objs);
    }

    /// Whether `built` (a thing's parts about its origin) made at `at` turned `rot` stands in
    /// nothing: no body that moves, the static world no more than `SINK_MOST`, no player.
    fn thing_room(&self, built: &[thing::Built], at: Vec3, rot: Quat) -> bool {
        let Ok(shape) = thing::compound(built, 0.0) else {
            return false;
        };
        let probe = oxijolt::CollideShape::new(&shape, v3(at), rot.into());
        let hits = self
            .world
            .collide_shape(&probe, &QueryFilter::new())
            .unwrap_or_default();
        for h in &hits {
            let fixed = self
                .world
                .body(h.body)
                .is_ok_and(|b| b.motion_type() == MotionType::Static);
            if !fixed || h.penetration_depth > SINK_MOST {
                return false;
            }
        }
        // (players on foot are not bodies: their feet within its outline, a body's width over)
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for b in built {
            for sx in [-1.0, 1.0] {
                for sy in [-1.0, 1.0] {
                    for sz in [-1.0, 1.0] {
                        let p = at + rot * (b.centre + b.rot * (b.half * Vec3::new(sx, sy, sz)));
                        lo = lo.min(p);
                        hi = hi.max(p);
                    }
                }
            }
        }
        !self.players.iter().any(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
                .is_some_and(|f| {
                    f.x > lo.x - RADIUS
                        && f.x < hi.x + RADIUS
                        && f.z > lo.z - RADIUS
                        && f.z < hi.z + RADIUS
                        && f.y < hi.y
                        && f.y + HEIGHT > lo.y
                })
        })
    }

    /// Whether a vehicle of `file` made at `at` (on the ground) facing `heading` stands in nothing:
    /// `place_clear`'s outline clear of what moves and of players, and its body clear of walls (the
    /// static world from half a metre over the ground to its top).
    fn vehicle_room(&self, file: &VehicleFile, at: Vec3, heading: f32) -> bool {
        if !self.place_clear(at, heading, file) {
            return false;
        }
        let q = Quat::from_rotation_y(heading.to_radians());
        let (mut hx, mut hz) = (file.chassis.size[0] / 2.0, file.chassis.size[2] / 2.0);
        let mut top = file.chassis.size[1] / 2.0;
        for p in &file.panels {
            hx = hx.max(p.at[0].abs() + p.size[0] / 2.0);
            hz = hz.max(p.at[2].abs() + p.size[2] / 2.0);
            top = top.max(p.at[1] + p.size[1] / 2.0);
        }
        let w = &file.wheels;
        let rise = w.radius + w.suspension[1] - w.attach + 0.02;
        let floor = self.floor_at(at.x, at.z, at.y + 2.0);
        let (low, high) = (floor + 0.5, floor + rise + top);
        if high <= low {
            return true;
        }
        let half = Vec3::new(hx, (high - low) / 2.0, hz);
        let Ok(shape) = Shape::new_box(half.into()) else {
            return false;
        };
        let centre = at.with_y(low + half.y);
        let probe = oxijolt::CollideShape::new(&shape, v3(centre), q.into());
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        self.world
            .collide_shape(&probe, &QueryFilter::new().object_layers(&layers))
            .unwrap_or_default()
            .is_empty()
    }

    /// The files of model `model` as a spell makes it and where each stands, its middle at `point`
    /// facing `heading`: the limo's two halves, the 18-wheeler's tractor and trailer, else one.
    fn group_places(&self, model: &str, point: Vec3, heading: f32) -> Vec<(VehicleFile, Vec3)> {
        let load = |m: &str| -> Option<VehicleFile> {
            let mut f = vehicle::load(&self.root.join(vehicle::model_path(m))).ok()?;
            tune(&mut f);
            Some(f)
        };
        let q = Quat::from_rotation_y(heading.to_radians());
        let behind = |off: Vec3| q * off.with_y(0.0);
        let two = |a: &str, b: &str, back: Vec3| -> Vec<(VehicleFile, Vec3)> {
            let (Some(fa), Some(fb)) = (load(a), load(b)) else {
                return Vec::new();
            };
            let front = point - behind(back) / 2.0;
            vec![(fa, front), (fb, front + behind(back))]
        };
        match model {
            m if m == limo::FRONT => two(
                limo::FRONT,
                limo::REAR,
                limo::JOINT_FRONT - limo::JOINT_REAR,
            ),
            "semi" => two("semi", "trailer", semi::FIFTH_WHEEL - semi::KINGPIN),
            m => load(m).map(|f| vec![(f, point)]).unwrap_or_default(),
        }
    }

    /// A free vehicle slot of the spells' (none standing in it), taken off the list.
    fn free_slot(&mut self) -> Option<usize> {
        let i = (0..self.spells.free.len()).find(|&i| !self.standing(self.spells.free[i]))?;
        Some(self.spells.free.remove(i))
    }

    /// Model `model` made at `at` facing `heading`, parked and off: its slots (the limo's halves,
    /// the rig's tractor and trailer).
    pub(crate) fn spawn_group(
        &mut self,
        model: &'static str,
        at: Vec3,
        heading: f32,
    ) -> Result<Vec<usize>, Box<dyn std::error::Error>> {
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let at = at.with_y(floor);
        if model == limo::FRONT {
            // (its back half in the slot after its front half's: two free ones together, else new)
            let pair = self.spells.free.iter().copied().find(|&f| {
                self.spells.free.contains(&(f + 1)) && !self.standing(f) && !self.standing(f + 1)
            });
            let (f, r) = match pair {
                Some(f) => {
                    self.spells.free.retain(|&s| s != f && s != f + 1);
                    (f, f + 1)
                }
                None => (self.vehs.len(), self.vehs.len() + 1),
            };
            let (f, r) = self.limo_into(f, r, at, heading)?;
            return Ok(vec![f, r]);
        }
        if model == "semi" {
            let (a, b) = (self.free_slot(), self.free_slot());
            let (t, r) = match (a, b) {
                (Some(t), Some(r)) => self.respawn_rig_at(t, r, at, heading),
                (a, b) => {
                    self.spells.free.extend(a.into_iter().chain(b));
                    self.spawn_rig(at, heading)?
                }
            };
            return Ok(vec![t, r]);
        }
        let slot = self.free_slot().unwrap_or(self.vehs.len());
        let bay = city::Bay {
            model,
            name: model,
            at: [at.x, at.y, at.z],
            heading,
            spot: [at.x, at.y, at.z],
            lines: None,
        };
        let s = self.lot_vehicle(&bay, slot)?;
        if model == "police" {
            self.vehs[s].siren = false;
        }
        Ok(vec![s])
    }

    /// Something a spell made taken out of the world with a puff (`why`: "oldest", "despawned"),
    /// for good; a vehicle's slots kept for the next spawned one.
    fn vanish(&mut self, m: &Made, why: &str, by: u32) {
        let at = self.made_at(m);
        match m {
            Made::Thing(o) => {
                if !self.objs[*o].alive {
                    return;
                }
                self.let_go_of_obj(*o);
                self.remove_obj(*o);
            }
            Made::Vehicles(slots) => {
                let standing: Vec<usize> = slots
                    .iter()
                    .copied()
                    .filter(|&s| self.standing(s))
                    .collect();
                if standing.is_empty() {
                    return;
                }
                for &s in &standing {
                    self.let_go_of_vehicle(s);
                    self.despawn_vehicle(s);
                    self.vehs[s].ign = crate::ignition::Ignition::parked();
                }
                self.spells.free.extend(standing);
            }
            Made::Zombie(s) => {
                let Some(z) = self.zombies.iter().position(|z| z.serial == *s) else {
                    return;
                };
                self.forget_zombie(z);
            }
            Made::Spider(s) => {
                let Some(i) = self.spiders.iter().position(|h| h.serial == *s) else {
                    return;
                };
                self.forget_spider(i);
            }
        }
        self.event(
            "vanished",
            at,
            json!({"by": by, "why": why, "kind": made_kind(m)}),
        );
    }

    /// Whatever anyone holds of object `o` let go (the hands, the wand's grab, a selection).
    fn let_go_of_obj(&mut self, o: usize) {
        let Some(b) = self.objs[o].body else {
            return;
        };
        for p in self.players.iter_mut() {
            if p.held == Some(b) {
                p.held = None;
                p.rigid = false;
            }
            p.selected.retain(|s| *s != b);
        }
    }

    /// Whatever anyone holds of vehicle `s` let go.
    fn let_go_of_vehicle(&mut self, s: usize) {
        let mut bodies = vec![self.vehs[s].built.chassis];
        bodies.extend(self.vehs[s].built.panels.iter().map(|p| p.body));
        for p in self.players.iter_mut() {
            if p.held.is_some_and(|b| bodies.contains(&b)) {
                p.held = None;
                p.rigid = false;
            }
            p.selected.retain(|b| !bodies.contains(b));
            if p.grip.is_some() {
                p.grip = None;
            }
        }
    }

    /// What a ray meets that a despawn may take, or why not: anything that moves but a player
    /// (spawnzs2; the owner, 2026-11-23: "despawn should remove anything including town zombies").
    /// Refused still: a player ("never a player"), what stands fast (buildings, the ground: "it is
    /// held fast"), and what is not a thing: the range's steel, what flies (a thrown sword, a pulse,
    /// an eraser's ball), what is fading out already.
    pub(crate) fn spell_target(&self, k: usize, eye: Vec3, look: Vec3) -> Result<Target, Refused> {
        let hit = self.spell_ray(k, eye, look);
        let far = hit.map_or(REACH, |h| h.3);
        if self.player_in_the_way(k, eye, look, far) {
            return Err("never a player");
        }
        // (a beam car has no body of Jolt's: its frame near the look, nearer than what it meets)
        if let Some(c) = self.beam_on_look(k, eye, look, far) {
            return Ok(Target::Beam(c));
        }
        let Some((body, _, _, _)) = hit else {
            return Err("nothing there within reach");
        };
        let Ok(b) = self.world.body(body) else {
            return Err("nothing there");
        };
        if b.motion_type() != MotionType::Dynamic {
            return Err("it is held fast");
        }
        if let Some(s) = self.vehs.iter().position(|v| {
            v.built.chassis == body
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == body && p.weld.is_some())
                || v.seat.as_ref().is_some_and(|s| s.body == body)
        }) {
            return Ok(Target::Vehicle(s));
        }
        if let Some(z) = self.zombies.iter().find(|z| z.body.parts.contains(&body)) {
            return Ok(Target::Zombie(z.serial));
        }
        if let Some(h) = self.spiders.iter().find(|h| {
            let sp = &h.spider;
            [sp.torso, sp.abdomen].contains(&body) || sp.segments.contains(&body)
        }) {
            return Ok(Target::Spider(h.serial));
        }
        if let Some(t) = self
            .troopers
            .list
            .iter()
            .position(|t| t.body.parts.contains(&body))
        {
            return Ok(Target::Robot(t));
        }
        // (the witch: no spell takes her, D-213)
        if self.witch_part(body) {
            return Err("she will not go");
        }
        if let Some(c) = self.corpses.iter().position(|c| c.parts.contains(&body)) {
            return Ok(Target::Corpse(c));
        }
        if let Some(p) = self.pieces.iter().position(|c| c.parts.contains(&body)) {
            return Ok(Target::Piece(p));
        }
        if let Some(i) = self.crash.seated.iter().position(|s| s.body == body) {
            return Ok(Target::Seated(i));
        }
        if let Some(i) = self.barrels.iter().position(|b| b.body == body) {
            return Ok(Target::Barrel(i));
        }
        if let Some(i) = self.posts.iter().position(|p| p.body == body) {
            return Ok(Target::Post(i));
        }
        let obj_body = |o: usize| self.objs.get(o).and_then(|o| o.body);
        if let Some(i) = self.guns.iter().position(|g| obj_body(g.0) == Some(body)) {
            return Ok(Target::Gun(i));
        }
        if let Some(i) = self.loose.iter().position(|w| w.body == body) {
            return Ok(Target::Wand(i));
        }
        if let Some(i) = self.wheels.loose.iter().position(|w| w.body == body) {
            return Ok(Target::Wheel(i));
        }
        if self.range.plates.iter().any(|p| p.body == body) {
            return Err("not the range's steel");
        }
        if self.thrown.iter().any(|t| t.body == body)
            || self.pulses.iter().any(|p| p.body == body)
            || self.balls.iter().any(|b| b.body == body)
        {
            return Err("not what flies");
        }
        if self.fading_parts().any(|b| b == body) {
            return Err("it is going already");
        }
        let Some(o) = self
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(body))
        else {
            return Err("not that");
        };
        let ob = &self.objs[o];
        if ob.puppet.is_some() {
            return Err("never a player");
        }
        if let Some((slot, _)) = ob.sheet {
            return Ok(Target::Vehicle(slot));
        }
        if let Some(car) = ob.mesh {
            return Ok(Target::Beam(car));
        }
        if let Some(s) = self
            .vehs
            .iter()
            .position(|v| v.objs.contains(&o) || v.built.panels.iter().any(|p| p.body == body))
        {
            return Ok(Target::Vehicle(s));
        }
        if ob.fixed.is_some() {
            return Err("it is held fast");
        }
        Ok(Target::Thing(o))
    }

    /// The beam car standing across the look from `eye` along `look` within `far` (its frame's
    /// middle within `BEAM_NEAR` m of the line), nearest along it; none for the one player `k` sits
    /// in.
    fn beam_on_look(&self, k: usize, eye: Vec3, look: Vec3, far: f32) -> Option<usize> {
        const BEAM_NEAR: f32 = 1.4;
        let mine = match self.players[k].mode {
            Mode::Beam { car } => Some(car),
            _ => None,
        };
        (0..self.beams.len())
            .filter(|&c| !self.beams[c].gone && Some(c) != mine)
            .filter_map(|c| {
                let p = self.beams[c].body.frame().0;
                let along = (p - eye).dot(look);
                (along > 0.0 && along < far && (eye + look * along).distance(p) < BEAM_NEAR)
                    .then_some((c, along))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| c)
    }

    /// Where target `t` is (for the spell's trail and its puff).
    fn target_place(&self, t: Target) -> Vec3 {
        let obj_at = |o: usize| {
            self.objs
                .get(o)
                .and_then(|o| o.body)
                .map(|b| self.body_at(b))
        };
        match t {
            Target::Robot(i) => self
                .troopers
                .list
                .get(i)
                .map(|t| self.body_at(t.body.parts[h::PELVIS])),
            Target::Beam(c) => self.beams.get(c).map(|c| c.body.frame().0),
            Target::Corpse(c) => self
                .corpses
                .get(c)
                .and_then(|b| b.parts.first())
                .map(|&b| self.body_at(b)),
            Target::Piece(c) => self
                .pieces
                .get(c)
                .and_then(|b| b.parts.first())
                .map(|&b| self.body_at(b)),
            Target::Seated(i) => self.crash.seated.get(i).map(|s| self.body_at(s.body)),
            Target::Barrel(i) => self.barrels.get(i).map(|b| self.body_at(b.body)),
            Target::Post(i) => self.posts.get(i).map(|p| self.body_at(p.body)),
            Target::Gun(i) => self.guns.get(i).and_then(|g| obj_at(g.0)),
            Target::Wand(i) => self.loose.get(i).map(|w| self.body_at(w.body)),
            Target::Wheel(i) => self.wheels.loose.get(i).map(|w| self.body_at(w.body)),
            Target::Thing(o) => obj_at(o),
            Target::Vehicle(s) => Some(self.body_at(self.vehs[s].built.chassis)),
            Target::Zombie(_) | Target::Spider(_) => None,
        }
        .unwrap_or(Vec3::ZERO)
    }

    /// Target `t`, one of those a despawn takes for good (spawnzs2), out of the world: its kind for
    /// the puff.
    fn despawn_other(&mut self, t: Target) -> &'static str {
        match t {
            Target::Robot(i) => {
                self.robot_despawned(i);
                "robot"
            }
            Target::Beam(c) => {
                for k in 0..self.players.len() {
                    if self.players[k].mode == (Mode::Beam { car: c }) {
                        self.exit_beam(k);
                    }
                }
                self.clear_beam(c);
                "vehicle"
            }
            Target::Corpse(c) => {
                let body = self.corpses.remove(c);
                let objs = self.objs_of(&body.parts);
                // (whoever still watches from it looks from where it was, as the eraser has it)
                for p in self.players.iter_mut() {
                    if let Mode::Dead { obj, t } = p.mode
                        && objs.contains(&obj)
                    {
                        p.mode = Mode::Dead { obj: usize::MAX, t };
                    }
                }
                self.erase_body_quiet(body, objs);
                "body"
            }
            Target::Piece(c) => {
                let body = self.pieces.remove(c);
                let objs = self.objs_of(&body.parts);
                self.erase_body_quiet(body, objs);
                "body"
            }
            Target::Seated(i) => {
                let s = self.crash.seated.remove(i);
                self.seated_gone(s);
                "body"
            }
            Target::Barrel(i) => {
                let b = self.barrels.remove(i);
                self.let_go_of(b.body);
                self.remove_obj(b.obj);
                "thing"
            }
            Target::Post(i) => {
                // (kept, to stand again unseen after its while, D-177's third addition)
                let gone = self.post_gone(i);
                self.posts_gone.push(gone);
                if let Some(w) = self.posts[i].weld.take() {
                    let _ = self.world.remove_constraint(w);
                }
                let lights = std::mem::take(&mut self.posts[i].lights);
                self.dead_lights.extend(&lights);
                let (obj, body) = (self.posts[i].obj, self.posts[i].body);
                let at = self.body_at(body);
                // (its lamps out on every page, as when it goes down)
                self.event_unheard("post_down", at, json!({"obj": obj, "lights": lights}));
                self.let_go_of(body);
                self.remove_obj(obj);
                self.posts.remove(i);
                "thing"
            }
            Target::Gun(i) => {
                let o = self.guns[i].0;
                self.guns.remove(i);
                if let Some(b) = self.objs[o].body {
                    self.let_go_of(b);
                }
                self.remove_obj(o);
                "thing"
            }
            Target::Wand(i) => {
                self.wand_gone(i, "despawned");
                "thing"
            }
            Target::Wheel(i) => {
                let w = self.wheels.loose.remove(i);
                self.wheels.fits.retain(|f| f.body != w.body);
                self.let_go_of(w.body);
                self.remove_obj(w.obj);
                "thing"
            }
            Target::Thing(_) | Target::Vehicle(_) | Target::Zombie(_) | Target::Spider(_) => {
                "thing"
            }
        }
    }

    /// The live objects drawing bodies `parts`.
    fn objs_of(&self, parts: &[BodyId]) -> Vec<usize> {
        (0..self.objs.len())
            .filter(|&o| {
                self.objs[o].alive && self.objs[o].body.is_some_and(|b| parts.contains(&b))
            })
            .collect()
    }

    /// Whether vehicle `s` is empty: nobody driving, riding or standing on it (nor on the other half
    /// of a limo joined to it), no body left in a seat, no robot at its wheel, nothing driving it.
    pub(crate) fn vehicle_empty(&self, s: usize) -> bool {
        let v = &self.vehs[s];
        !self.manned(s)
            && !self.crash.seated.iter().any(|x| {
                x.slot == s && x.chassis == v.built.chassis && !x.pulled && x.fading.is_none()
            })
            && !self.robot_in(s)
            && !self.auto.contains_key(&s)
            && v.auto_seat != autodrive::AutoSeat::On
            && v.model != cab::MODEL
    }

    /// Vehicle `s` with what is joined to it: the limo's other half, the rig's tractor or trailer.
    fn group_of(&self, s: usize) -> Vec<usize> {
        if let Some(l) = self.limo_of(s) {
            return vec![l.front, l.rear];
        }
        if let Some((t, r)) = self.coupled(s) {
            return vec![t, r];
        }
        vec![s]
    }

    /// Despawn (D-177): what player `k` looks at vanishes, if a spell may take it.
    fn cast_despawn(&mut self, k: usize, eye: Vec3, look: Vec3) -> Result<(), Refused> {
        let target = self.spell_target(k, eye, look)?;
        let id = self.players[k].id;
        let from = self.spell_from(k, eye, look);
        let made = match target {
            Target::Thing(o) => Made::Thing(o),
            Target::Zombie(s) => Made::Zombie(s),
            Target::Spider(s) => Made::Spider(s),
            Target::Vehicle(s) => Made::Vehicles(self.group_of(s)),
            other => {
                // (gone for good, spawnzs2: the robots, the beam cars, the dead, the barrels, the
                // lamps' posts, guns, wands and wheels lying)
                let at = self.target_place(other);
                self.event(
                    "spell",
                    from,
                    json!({"by": id, "spell": "despawn", "to": [at.x, at.y, at.z]}),
                );
                let kind = self.despawn_other(other);
                self.event(
                    "vanished",
                    at,
                    json!({"by": id, "why": "despawned", "kind": kind}),
                );
                println!("play: player {id} despawned {other:?}");
                return Ok(());
            }
        };
        let at = self.made_at(&made);
        self.event(
            "spell",
            from,
            json!({"by": id, "spell": "despawn", "to": [at.x, at.y, at.z]}),
        );
        // (a vehicle someone is in: they get out first, spawnzs2; its riders and the dead in its
        // seats go with it as the eraser has it)
        if let Made::Vehicles(group) = &made {
            for &s in group {
                for j in 0..self.players.len() {
                    if self.players[j].mode == (Mode::Drive { veh: s }) {
                        self.exit_vehicle(j);
                    }
                }
            }
        }
        // anyone's spawned thing: gone for good, counted for nobody
        if let Some((c, i)) = self.spells.spawned_by(&made) {
            let s = self.spells.casters[c]
                .spawned
                .remove(i)
                .expect("a spawned thing");
            self.vanish(&s.made, "despawned", id);
            println!("play: player {id} despawned a spawned {}", s.what);
            return Ok(());
        }
        // a creature not on anyone's list (the town's, or a spawned one dead since): gone for good;
        // the town's spider stands again in a lair of its own after its while, as after a death
        if matches!(made, Made::Zombie(_) | Made::Spider(_)) {
            let town_spider = matches!(made, Made::Spider(n)
                if self.spiders.iter().any(|h| h.serial == n && h.berserk_at.is_none()));
            self.vanish(&made, "despawned", id);
            if town_spider {
                let due = self.tick + self.settings.ticks(settings::K::SpiderAgain);
                self.spells.spiders_due.push(due);
            }
            println!("play: player {id} despawned a creature");
            return Ok(());
        }
        // a world thing: kept in the caster's list, the earliest back past `DESPAWN_MOST`
        let made_was = made.clone();
        let taken = match made {
            Made::Thing(o) => self.take_thing(o),
            Made::Vehicles(slots) => self.take_vehicles(&slots),
            Made::Zombie(_) | Made::Spider(_) => None,
        };
        let Some(taken) = taken else {
            return Err("it could not be taken");
        };
        self.event(
            "vanished",
            at,
            json!({"by": id, "why": "despawned", "kind": made_kind(&made_was)}),
        );
        println!(
            "play: player {id} despawned a {} at ({:.1}, {:.1}, {:.1})",
            taken.name(),
            at.x,
            at.y,
            at.z
        );
        let c = self.caster_of(k);
        self.spells.casters[c].taken.push_back(taken);
        while self.spells.casters[c].taken.len() > DESPAWN_MOST {
            let Some(first) = self.spells.casters[c].taken.pop_front() else {
                break;
            };
            if !self.bring_back(&first) {
                self.spells.back.push(first);
            }
        }
        Ok(())
    }

    /// World object `o` taken out of the world, kept to be made again where it lies.
    fn take_thing(&mut self, o: usize) -> Option<Taken> {
        let body = self.objs[o].body?;
        let (at, rot, mass, friction) = {
            let b = self.world.body(body).ok()?;
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                b.mass().unwrap_or(1.0),
                b.friction(),
            )
        };
        let fixture = self.things.iter().position(|f| f.obj == o);
        // (one held to the world: its weld let go and its lamps out, spawnzs2)
        let mut welded = false;
        if let Some(i) = fixture
            && let Some(w) = self.things[i].weld.take()
        {
            let _ = self.world.remove_constraint(w);
            welded = true;
            let lights = std::mem::take(&mut self.things[i].lights);
            self.dead_lights.extend(&lights);
            let kind = self.things[i].kind.name();
            let mat = self.objs[o].mat;
            self.event_unheard(
                "gave",
                at,
                json!({"obj": o, "kind": kind, "lights": lights, "mat": mat}),
            );
            self.let_go_of(body);
            self.flesh_contacts.release(body);
        }
        let ob = &self.objs[o];
        let took = Took::Thing {
            parts: ob.parts.clone(),
            mat: ob.mat,
            rests: ob.thing,
            mass,
            friction,
            rot,
            inset: if fixture.is_some() {
                breakables::INSET
            } else {
                0.0
            },
            fixture,
            welded,
        };
        self.let_go_of_obj(o);
        self.remove_obj(o);
        Some(Taken { took, at })
    }

    /// World vehicles `slots` (one, or a limo's halves, or a rig) taken out of the world, kept to be
    /// made again where the first stands now.
    fn take_vehicles(&mut self, slots: &[usize]) -> Option<Taken> {
        let first = *slots.first()?;
        let (p, r) = pose(&self.world, self.vehs[first].built.chassis)?;
        let fwd = r * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z).to_degrees();
        let at = p.with_y(self.floor_at(p.x, p.z, p.y + 1.0));
        let v = &self.vehs[first];
        let took = Took::Vehicles {
            slots: slots.to_vec(),
            model: v.model,
            paint: v.paint.clone(),
            spec: v.spec,
            heading,
        };
        for &s in slots {
            if self.standing(s) {
                self.let_go_of_vehicle(s);
                self.despawn_vehicle(s);
                // (back, it is made new, parked and off, D-96)
                self.vehs[s].ign = crate::ignition::Ignition::parked();
            }
        }
        Some(Taken { took, at })
    }

    /// A taken world thing made again where it stood, with a puff: true once it is back (or came
    /// back by its home's rules meanwhile), false while its place is not clear.
    fn bring_back(&mut self, t: &Taken) -> bool {
        match &t.took {
            Took::Thing {
                parts,
                mat,
                rests,
                mass,
                friction,
                rot,
                inset,
                fixture,
                welded,
            } => {
                let Ok(shape) = shape_of_parts(parts, *inset) else {
                    return true;
                };
                // (not into anything that moves, nor a player)
                let probe = oxijolt::CollideShape::new(&shape, v3(t.at), (*rot).into());
                let blocked = self
                    .world
                    .collide_shape(&probe, &QueryFilter::new())
                    .unwrap_or_default()
                    .iter()
                    .any(|h| {
                        self.world
                            .body(h.body)
                            .is_ok_and(|b| b.motion_type() != MotionType::Static)
                    })
                    || self.players.iter().any(|p| {
                        p.character
                            .and_then(|c| self.world.character(c).ok())
                            .is_some_and(|c| {
                                (Vec3::from(c.position()) + Vec3::Y * 0.9).distance(t.at) < 1.0
                            })
                    });
                if blocked {
                    return false;
                }
                let Ok(body) = self.world.create_body(
                    &shape,
                    &BodySettings::new_dynamic()
                        .position(v3(t.at))
                        .rotation((*rot).into())
                        .mass(*mass)
                        .friction(*friction)
                        .motion_quality(MotionQuality::LinearCast),
                ) else {
                    return true;
                };
                let o = self.add_obj(Some(body), None, parts.clone());
                self.objs[o].mat = mat;
                self.objs[o].thing = *rests;
                if let Some(i) = *fixture
                    && i < self.things.len()
                {
                    self.things[i].body = body;
                    self.things[i].obj = o;
                    // (held where it stood again, its lamps lit, spawnzs2)
                    if *welded
                        && self.things[i].anchor.is_some()
                        && let Err(e) = self.mend(i)
                    {
                        eprintln!("play: a despawned thing back on its weld: {e}");
                    }
                }
                self.event("came_back", t.at, json!({"what": "thing", "kind": "thing"}));
                true
            }
            Took::Vehicles {
                slots,
                model,
                paint,
                spec,
                heading,
            } => {
                // (back by its home's rules, or its slots used since: nothing to do)
                if slots.iter().any(|&s| self.standing(s)) {
                    return true;
                }
                let places = self.group_places(model, t.at, *heading);
                if places.is_empty() {
                    return true;
                }
                // (the places as they stood: the first where it was, the rest behind it)
                let shift = t.at - places[0].1;
                if !places
                    .iter()
                    .all(|(f, at)| self.place_clear(*at + shift, *heading, f))
                {
                    return false;
                }
                let made = match (slots.as_slice(), *model) {
                    ([f, r], m) if m == limo::FRONT => self
                        .limo_painted(*f, *r, t.at, *heading, paint.clone())
                        .is_ok(),
                    ([a, b], "semi") => {
                        self.respawn_rig_at_painted(*a, *b, t.at, *heading, paint.clone());
                        true
                    }
                    ([s, ..], m) => {
                        let bay = city::Bay {
                            model: m,
                            name: m,
                            at: [t.at.x, t.at.y, t.at.z],
                            heading: *heading,
                            spot: [t.at.x, t.at.y, t.at.z],
                            lines: None,
                        };
                        match self.lot_vehicle_spec(&bay, *s, paint.clone(), *spec) {
                            Ok(s) => {
                                if m == "police" {
                                    self.vehs[s].siren = false;
                                }
                                true
                            }
                            Err(e) => {
                                eprintln!("play: a despawned {m} back: {e}");
                                true
                            }
                        }
                    }
                    _ => true,
                };
                if made {
                    self.event(
                        "came_back",
                        t.at,
                        json!({"what": model, "slot": slots[0], "kind": "vehicle"}),
                    );
                    println!("play: a despawned {model} is back (slots {slots:?})");
                }
                true
            }
        }
    }

    /// Every `EVERY` ticks: spawned things gone by other means let go of, world vehicles back by
    /// their homes' rules let go of, and what waits for its place tried again.
    pub(crate) fn spells_tick(&mut self) {
        if self.tick % EVERY != 0 {
            return;
        }
        for c in 0..self.spells.casters.len() {
            let spawned = std::mem::take(&mut self.spells.casters[c].spawned);
            let kept: VecDeque<Spawned> = spawned
                .into_iter()
                .filter(|s| match &s.made {
                    Made::Thing(o) => self.objs.get(*o).is_some_and(|o| o.alive),
                    Made::Vehicles(slots) => slots.iter().any(|&s| self.standing(s)),
                    // (a creature dead is no longer one of yours: it lies as the town's dead do)
                    Made::Zombie(z) => self
                        .zombies
                        .iter()
                        .any(|x| x.serial == *z && x.brain.is_some()),
                    Made::Spider(n) => self
                        .spiders
                        .iter()
                        .any(|h| h.serial == *n && h.dead.is_none()),
                })
                .collect();
            self.spells.casters[c].spawned = kept;
            let taken = std::mem::take(&mut self.spells.casters[c].taken);
            let kept: VecDeque<Taken> = taken
                .into_iter()
                .filter(|t| match &t.took {
                    Took::Vehicles { slots, .. } => !slots.iter().any(|&s| self.standing(s)),
                    Took::Thing { .. } => true,
                })
                .collect();
            self.spells.casters[c].taken = kept;
        }
        // (the town's spiders a spell took away: the next stands in a lair of its own, spawnzs2)
        let tick = self.tick;
        let due: Vec<usize> = (0..self.spells.spiders_due.len())
            .filter(|&i| self.spells.spiders_due[i] <= tick)
            .collect();
        for &i in due.iter().rev() {
            if self.town_spider_anew() {
                self.spells.spiders_due.remove(i);
            } else {
                self.spells.spiders_due[i] = tick + (5.0 / DT) as u64;
            }
        }
        let back = std::mem::take(&mut self.spells.back);
        let mut wait = Vec::new();
        for t in back {
            if !self.bring_back(&t) {
                wait.push(t);
            }
        }
        self.spells.back = wait;
    }

    /// The daily change's hook (D-176, D-177: a despawned world thing "comes back ... at the next
    /// daily change"): what was taken from a place the change made again (`remade` of where it stood)
    /// is forgotten, everything else every caster has taken comes back (or waits for its place).
    /// Called by D-176's daily step when the day's plots are re-made (`Game::day_tick`).
    pub(crate) fn spells_daily(&mut self, remade: &dyn Fn(Vec3) -> bool) {
        let mut all: Vec<Taken> = Vec::new();
        for c in self.spells.casters.iter_mut() {
            all.extend(c.taken.drain(..));
        }
        all.append(&mut self.spells.back);
        for t in all {
            if remade(t.at) {
                continue;
            }
            if !self.bring_back(&t) {
                self.spells.back.push(t);
            }
        }
    }
}

#[cfg(test)]
impl Game {
    /// Tests: world object `o` taken as a despawn takes it.
    pub(crate) fn take_thing_for_test(&mut self, o: usize) -> Taken {
        self.take_thing(o).expect("taken")
    }
}

impl Taken {
    /// What it was, for the log.
    fn name(&self) -> &'static str {
        match &self.took {
            Took::Thing { .. } => "thing",
            Took::Vehicles { model, .. } => model,
        }
    }
}

/// What the page's puff is sized for: a thing or a vehicle.
fn made_kind(m: &Made) -> &'static str {
    match m {
        Made::Thing(_) => "thing",
        Made::Vehicles(_) => "vehicle",
        Made::Zombie(_) => "zombie",
        Made::Spider(_) => "spider",
    }
}

/// A thing's shape from its drawn parts (those with a colour slot `s`: a box by its half sizes, a
/// cylinder by its half height and radius), each drawn in by `inset` (never under 2 cm), about its
/// body's origin.
fn shape_of_parts(parts: &[Vis], inset: f32) -> Result<Shape, Box<dyn std::error::Error>> {
    let mut shapes = Vec::new();
    let mut places = Vec::new();
    for v in parts {
        if v.colour.get("s").is_none() {
            continue;
        }
        let s = match v.kind {
            "box" => {
                let h = (Vec3::from(v.dims) - Vec3::splat(inset)).max(Vec3::splat(0.02));
                Shape::new_box(h.into())?
            }
            "cyl" => {
                Shape::new_cylinder((v.dims[0] - inset).max(0.02), (v.dims[1] - inset).max(0.02))?
            }
            _ => continue,
        };
        shapes.push(s);
        places.push((v.at, v.rot));
    }
    if shapes.is_empty() {
        return Err("no shapes".into());
    }
    if shapes.len() == 1 && places[0].0.length() < 1e-6 && places[0].1 == Quat::IDENTITY {
        return Ok(shapes.remove(0));
    }
    let children: Vec<oxijolt::CompoundChild> = shapes
        .iter()
        .zip(&places)
        .map(|(shape, (at, rot))| oxijolt::CompoundChild {
            shape,
            position: (*at).into(),
            rotation: (*rot).into(),
            user_data: 0,
        })
        .collect();
    Ok(Shape::new_compound(&children)?)
}
