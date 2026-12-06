//! The robots' electric bubble (D-194; the owner, 2026-11-18: "i think the robot should basically
//! create and electric bubble around the player, freezing them in place. like a special gravity
//! wand, and so pressing e or running is useless, while the robot transports you while in the
//! bubble to the cell. and then release the bubble").
//!
//! - **Made** (`bubble_make`) when a robot captures someone: a base robot's or a police robot's
//!   reach on foot (D-189's grab), a police robot fetching them from their car (D-191), a police
//!   bike riding past them (D-191's grab across the bike, gone). A real body: a sphere `R` across
//!   its middle, of the player's mass, colliding with the world, only moving (it never turns), its
//!   own weight carried by its field; the player's body is gone from the world while in it, and
//!   drawn inside it frozen as it was posed the tick it formed (`Bubble::frozen`), its head still
//!   turning where they look. What hits the bubble hits the bubble: no round, blow, bite or flame
//!   reaches the player in it (`struck_able`, the zombies' and spiders' prey, the fire's players
//!   are on foot or in seats).
//! - **Driven by its robot** (`bubble_tick`), as the gravity wand holds a thing (D-95): each tick
//!   an impulse toward where its robot wants it, moving as that place moves, at most `FORCE`, and
//!   no faster than `FASTEST`; floating `FLOAT` over whatever is under it. A robot on foot walks it
//!   alongside (`ALONGSIDE` from its pelvis, on the side it is on), and waits for it if it falls
//!   behind; a police car or bike tows it `TOW_GAP` behind its tail and slows for it.
//! - **E, running, the gun, the wand, spells and the wheel do nothing** inside: the player has no
//!   body to walk, and E goes nowhere (`act`).
//! - **At the cell** (`bubble_cell`): its robot beside the doorway, the door opened, the bubble is
//!   brought before the doorway, narrows to `SQUEEZE_R` (a capsule within the sphere) and floats
//!   through it to the cell's middle, rounds out, and sets down; the robot shuts the door; latched
//!   with them inside, they are jailed (D-189) and the bubble fades over `FADE` with a crackle and
//!   they stand where it set them down.
//! - **Let go** (`bubble_release`): jailed; its robot wrecked; nobody holding it for `ORPHAN` s.
//!   Robots' bubbles are not broken by what hits them.

use super::*;
use oxijolt::{Activation, AllowedDofs};
use std::collections::BTreeMap;

/// The bubble's radius (m), and narrowed to pass a cell's doorway (1.15 m wide): a capsule of this
/// radius standing as tall as the sphere, inside it, so narrowing never pushes into anything.
pub(crate) const R: f32 = 1.1;
pub(crate) const SQUEEZE_R: f32 = 0.45;
/// It forms from this radius (m, about the player's own) and grows to `R` over `GROW` s, so what
/// stands against them is pushed aside as it grows, not met inside it.
pub(crate) const R0: f32 = 0.4;
pub(crate) const GROW: f32 = 0.6;
/// It grows no nearer the pelvis of the robot holding it than this (m, its body's half width and a
/// little).
const CLEAR: f32 = 0.45;
/// Its bottom floats this far over the ground (m), and set down this far.
pub(crate) const FLOAT: f32 = 0.2;
const SET_DOWN: f32 = 0.03;
/// How hard and how fast its field moves it: the gap closed at `GAIN` a second, its speed at most
/// `FASTEST` (m/s), its push at most `FORCE` (N, about three times its weight).
const GAIN: f32 = 3.0;
const RISE_GAIN: f32 = 5.0;
pub(crate) const FASTEST: f32 = 18.0;
pub(crate) const FORCE: f32 = 2400.0;
/// A robot on foot walks it this far from its pelvis to its middle (m), to its side.
pub(crate) const ALONGSIDE: f32 = 2.1;
/// A vehicle tows it this far behind its tail (m, from the bubble's surface).
pub(crate) const TOW_GAP: f32 = 1.2;
/// A robot on foot stops for it when it is farther than `WAIT` from where it would have it (m), and
/// goes back to it farther than `FETCH`; a vehicle eases off past `EASE` and brakes past `BRAKE`.
pub(crate) const WAIT: f32 = 3.0;
const FETCH: f32 = 8.0;
pub(crate) const EASE: f32 = 5.0;
pub(crate) const BRAKE: f32 = 9.0;
/// A friend's rescue (the owner, 2026-11-18: "launch a crate or car at the robot to release the
/// bubble. or knock you out of the bubble"): a thing coming at the bubble or at the robot holding
/// it faster than `HIT_FROM` (m/s, by its own motion) and touching it: a push of `KNOCK` N·s on the
/// bubble knocks them out of it; of `LOSE` N·s on the robot (across the ground; or on the police
/// vehicle towing it), the robot loses it. Measured (`tests::bubble::rescue_hits_measured`): a crate
/// flung by a click of the wand gave the bubble 203 to 206 N·s and the robot 371 to 372 N·s; a sedan
/// meeting the robot at 4.2 m/s gave it 192 N·s.
pub(crate) const HIT_FROM: f32 = 3.0;
pub(crate) const KNOCK: f32 = 150.0;
pub(crate) const LOSE: f32 = 150.0;
/// What may be coming at it is looked for this far round it (m).
const HIT_LOOK: f32 = 3.0;
/// Escaping after a rescue (the owner: "if you really try resist or escape, termination mode
/// should be triggered"): a player let out of a bubble anywhere but a cell who then goes more than
/// `ESCAPE_FROM` m from where they stood free, while still wanted, is targeted for termination;
/// standing about there they are only caught again. Watched for `ESCAPE_SECS` s.
pub(crate) const ESCAPE_FROM: f32 = 4.0;
const ESCAPE_SECS: f32 = 30.0;
/// A tug of war (the owner, 2026-11-18, Q210: "yes let's look into battling wands"): a friend's
/// gravity wand holding a bubble pulls with its strength times what is left of `WAND_FIELD` (m)
/// from their eye to it; against it the robot's field holds with `FIELD_TUG` N times what is
/// left of `FIELD_REACH` (m) between the bubble and where its robot would have it. Dragged
/// `FIELD_REACH` from there, the robot has lost it. Measured in `tests::bubble::tug_measured`.
pub(crate) const WAND_FIELD: f32 = 12.0;
pub(crate) const FIELD_TUG: f32 = 12_000.0;
pub(crate) const FIELD_REACH: f32 = 4.0;
/// It fades over this (s) as it lets go.
pub(crate) const FADE: f32 = 0.8;
/// With nobody holding it this long (s), it lets go where it is.
pub(crate) const ORPHAN: f32 = 10.0;
/// At a cell: near enough a step's point (m) to go on; given this long (s) from the door's opening
/// before it lets go where it is.
const AT_SPOT: f32 = 0.35;
const CELL_MOST: f32 = 40.0;
/// How far before the doorway it is brought (m, its middle from the doorway's), and how far in
/// past it before it turns for the cell's middle.
const BEFORE: f32 = R + 0.5;
const PAST: f32 = 1.4;
/// The cell's door must stand this far open (degrees) before it goes in (the leaf swung in clear).
const OPEN: f32 = 60.0;

/// A player in a robot's bubble.
pub(crate) struct Bubble {
    pub(crate) who: u32,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) since: u64,
    /// The player's drawn body as it was the tick it formed, each part from the bubble's middle;
    /// the way it faced.
    pub(crate) frozen: Vec<(Vec3, Quat)>,
    pub(crate) facing: Quat,
    /// Where its robot sends it now (none: its robot walks it alongside or tows it), and the step
    /// it is at in a cell (0 before the doorway, 1 through it, 2 to the middle, 3 set down).
    pub(crate) aim: Option<Vec3>,
    pub(crate) stage: u8,
    pub(crate) squeezed: bool,
    /// Let go anywhere but in a cell (a friend's hit, its robot wrecked or its car taken, ...):
    /// what they do then may be escaping (D-194's addition).
    pub(crate) rescued: bool,
    /// Its radius now (growing from `R0` as it forms).
    pub(crate) radius: f32,
    pub(crate) down: bool,
    pub(crate) fading: Option<u64>,
    /// Since when nobody has held it.
    pub(crate) orphan: Option<u64>,
    /// For the tests: the farthest it fell behind where it was sent (m) and its fastest (m/s), each
    /// since it formed; where it was sent this tick.
    pub(crate) lag_most: f32,
    pub(crate) fastest: f32,
    pub(crate) goal: Option<Vec3>,
    /// The player whose wand holds it, and the tick it last did (a tug of war); the farthest it
    /// was dragged from where its robot would have it in one (m), for the tests.
    pub(crate) tug: Option<(u32, u64)>,
    pub(crate) tug_most: f32,
    /// What moved near it and its robot before the step (the body, its velocity, its mass, and
    /// whether it was near the robot rather than the bubble), for what hit them; the hardest hit
    /// each took (N·s given up), for the tests.
    near: Vec<(BodyId, Vec3, f32, bool)>,
    /// Its momentum before the step with its field's push this tick in it, and its holder's across
    /// the ground (N·s): what a hit gave them is how far each is off that after.
    p_before: (Vec3, Vec3),
    pub(crate) hit_most: f32,
    pub(crate) robot_hit_most: f32,
}

/// Every bubble, and what they did.
#[derive(Default)]
pub(crate) struct Bubbles {
    pub(crate) list: Vec<Bubble>,
    pub(crate) made: u32,
    pub(crate) released: u32,
    pub(crate) log: Vec<(u64, u32, String)>,
    /// For pictures (`PLAY_BUBBLE_DEMO`): the step it is at, and since when.
    pub(crate) demo: u8,
    pub(crate) demo_since: u64,
    pub(crate) demo_aim: Vec3,
    pub(crate) demo_look: [f32; 2],
    /// Players let out of a bubble by a rescue, not jailed: where they stood free, and when
    /// (D-194's addition: getting away from there is escaping).
    pub(crate) freed: BTreeMap<u32, (Vec3, u64)>,
}

/// Who holds a bubble this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Holder {
    /// A robot on foot (a trooper's index).
    Robot(usize),
    /// A police unit's vehicle (its index).
    Unit(usize),
}

impl Bubbles {
    fn note(&mut self, tick: u64, who: u32, what: impl Into<String>) {
        let what = what.into();
        println!(
            "play: bubble: player {who}: {what} ({:.1} s)",
            tick as f32 * DT
        );
        self.log.push((tick, who, what));
    }
}

impl Game {
    /// The bubble player `id` is in, if any.
    pub(crate) fn bubble_of(&self, id: u32) -> Option<usize> {
        self.bubbles.list.iter().position(|b| b.who == id)
    }

    /// Whether player `k` is in a bubble.
    pub(crate) fn in_bubble(&self, k: usize) -> bool {
        matches!(self.players[k].mode, Mode::Bubble { .. })
    }

    /// The middle of the bubble player `id` is in.
    pub(crate) fn bubble_at(&self, id: u32) -> Option<Vec3> {
        let b = self.bubbles.list.get(self.bubble_of(id)?)?;
        pose(&self.world, b.body).map(|p| p.0)
    }

    /// Player `k` caught by a robot: a bubble formed round them where they are, frozen as they are
    /// drawn; off whatever they ride, out of their body. `group` keeps it from meeting the vehicle
    /// of that collision group (the police bike or car it forms beside). Whether it formed.
    pub(crate) fn bubble_make(&mut self, k: usize, group: Option<u32>) -> bool {
        let id = self.players[k].id;
        if self.bubble_of(id).is_some() {
            return false;
        }
        let yaw = self.players[k].input.yaw;
        let (feet, facing, vel) = match self.players[k].mode {
            Mode::Walk => {
                let Some(feet) = self.base_player_at(k) else {
                    return false;
                };
                (
                    feet,
                    Quat::from_rotation_y(yaw + std::f32::consts::PI),
                    self.players[k].vel,
                )
            }
            Mode::Drive { veh } => {
                let Some((p, r)) = pose(&self.world, self.vehs[veh].built.chassis) else {
                    return false;
                };
                let v = self
                    .world
                    .body(self.vehs[veh].built.chassis)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                let f = (r * Vec3::Z).with_y(0.0);
                (p, Quat::from_rotation_y(f.x.atan2(f.z)), v)
            }
            Mode::Ride { .. } => {
                let Some(p) = self.base_player_at(k) else {
                    return false;
                };
                (
                    p,
                    Quat::from_rotation_y(yaw + std::f32::consts::PI),
                    Vec3::ZERO,
                )
            }
            _ => return false,
        };
        // (as they are drawn now: walking, astride, seated; else standing where they are)
        let posed = match (self.players[k].stride.pose.clone(), self.pkit.as_ref()) {
            (Some(p), _) if p.len() == h::PART_COUNT => p,
            (_, Some(kit)) => {
                let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
                puppet_pose(&kit.spec, feet, facing, &stand, true)
            }
            _ => Vec::new(),
        };
        // its middle over the middle of that body, lifted clear of the ground under it
        let (lo, hi) = posed.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (c, _)| {
            (lo.min(c.y), hi.max(c.y))
        });
        let mid = match posed.get(h::PELVIS) {
            Some(&(pelvis, _)) => Vec3::new(pelvis.x, (lo + hi) / 2.0, pelvis.z),
            None => feet + Vec3::Y * 0.95,
        };
        let floor = self.floor_at(mid.x, mid.z, mid.y + 0.5);
        let centre = mid.with_y(mid.y.max(floor + R0 + 0.02));
        let frozen: Vec<(Vec3, Quat)> = posed.iter().map(|&(c, r)| (c - mid, r)).collect();
        let Ok(shape) = Shape::new_sphere(R0) else {
            return false;
        };
        let mut settings = BodySettings::new_dynamic()
            .position(v3(centre))
            .linear_velocity(vel.clamp_length_max(FASTEST).into())
            .mass(PLAYER_MASS)
            .friction(0.3)
            .gravity_factor(0.0)
            .allowed_dofs(
                AllowedDofs::TRANSLATION_X
                    | AllowedDofs::TRANSLATION_Y
                    | AllowedDofs::TRANSLATION_Z,
            )
            .motion_quality(MotionQuality::LinearCast)
            .allow_sleeping(false);
        if let Some(g) = group
            && let Ok(table) = GroupFilterTableBuilder::new(1).map(|b| b.build())
            && let Ok(c) = CollisionGroup::new(&table, g, 0)
        {
            settings = settings.collision_group(c);
        }
        let Ok(body) = self.world.create_body(&shape, &settings) else {
            return false;
        };
        // off what they ride, out of their own body
        match self.players[k].mode {
            Mode::Drive { veh } => {
                if self.vehs[veh].file.kind == "bike" {
                    self.unseat(veh);
                    self.vehs[veh].driver = None;
                } else {
                    self.exit_vehicle(k);
                }
            }
            Mode::Ride { .. } => self.leave_shotgun(k),
            _ => {}
        }
        if let Some(c) = self.players[k].character.take() {
            let _ = self.world.remove_character(c);
        }
        // the eye in it at the frozen head's height (the page's camera rides the bubble, D-194)
        let eye = frozen
            .get(h::HEAD)
            .map_or(0.6, |(c, _)| c.y + 0.06)
            .clamp(-R + 0.3, R - 0.1);
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "ball",
                dims: [R, R, R],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"fx": "bubble", "who": id, "eye": eye, "r": R, "sr": SQUEEZE_R}),
            }],
        );
        self.objs[obj].mat = "metal";
        let tick = self.tick;
        let p = &mut self.players[k];
        p.held = None;
        p.grip = None;
        p.line = None;
        p.thrown_from = None;
        p.bailed = false;
        p.grabbed = 0.0;
        p.grabber = None;
        p.vel = Vec3::ZERO;
        p.mode = Mode::Bubble { obj, body };
        p.eye = Some(obj);
        self.bubbles.list.push(Bubble {
            who: id,
            body,
            obj,
            since: tick,
            frozen,
            facing,
            aim: None,
            stage: 0,
            squeezed: false,
            rescued: false,
            radius: R0,
            down: false,
            fading: None,
            orphan: None,
            lag_most: 0.0,
            fastest: 0.0,
            goal: None,
            tug: None,
            tug_most: 0.0,
            near: Vec::new(),
            p_before: (Vec3::ZERO, Vec3::ZERO),
            hit_most: 0.0,
            robot_hit_most: 0.0,
        });
        self.bubbles.made += 1;
        self.base.running.remove(&id);
        self.bubbles
            .note(tick, id, format!("in a robot's bubble at {centre:.1}"));
        self.event(
            "robot_bubble",
            centre,
            json!({"player": id, "obj": obj, "r": R, "r0": R0, "grow": GROW}),
        );
        true
    }

    /// Who holds the bubble player `id` is in: a robot on foot holding them, else a police unit with
    /// them in its custody.
    pub(crate) fn bubble_holder(&self, id: u32) -> Option<Holder> {
        if let Some(t) = self
            .troopers
            .list
            .iter()
            .position(|t| t.brain.as_deref().is_some_and(|b| b.holding == Some(id)))
        {
            return Some(Holder::Robot(t));
        }
        self.police
            .units
            .iter()
            .position(|u| u.custody == Some(id) && u.gone.is_none() && u.slot.is_some())
            .map(Holder::Unit)
    }

    /// Where robot `t` on foot would have its bubble at `at` (its middle on the ground): beside it,
    /// on the side it is on, never before it; and how fast that place moves.
    fn alongside(&self, t: usize, at: Vec3) -> Option<(Vec3, Vec3)> {
        let pelvis = self.troopers.list[t].body.parts[h::PELVIS];
        let (p, r) = pose(&self.world, pelvis)?;
        let v = self
            .world
            .body(pelvis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let yaw = lab::march::yaw_of(r);
        let ahead = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let side = if (at - p).dot(right) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        Some((p.with_y(at.y) + right * side * ALONGSIDE, v.with_y(0.0)))
    }

    /// Where unit `u`'s vehicle tows its bubble: behind its tail; and how fast that moves.
    fn towed(&self, u: usize) -> Option<(Vec3, Vec3)> {
        let slot = self.police.units[u].slot?;
        let v = self.vehs.get(slot)?;
        let b = self.world.body(v.built.chassis).ok()?;
        let (p, r, vel) = (
            Vec3::from(b.position()),
            Quat::from(b.rotation()),
            Vec3::from(b.linear_velocity()),
        );
        let back = (r * Vec3::NEG_Z).with_y(0.0).normalize_or_zero();
        let tail = -v.bounds.0.z.min(0.0);
        Some((p + back * (tail + R + TOW_GAP), vel.with_y(0.0)))
    }

    /// How far the bubble player `id` is in lags behind where its holder would have it (m).
    pub(crate) fn bubble_lag(&self, id: u32) -> f32 {
        let Some(b) = self.bubble_of(id).map(|i| &self.bubbles.list[i]) else {
            return 0.0;
        };
        match (b.goal, pose(&self.world, b.body)) {
            (Some(g), Some((p, _))) => (g - p).with_y(0.0).length(),
            _ => 0.0,
        }
    }

    /// A vehicle towing `who`'s bubble: its command `c` eased off while the bubble lags past `EASE`,
    /// braked past `BRAKE` (moving at `speed`).
    pub(crate) fn bubble_pace(
        &self,
        who: u32,
        mut c: crate::autodrive::Command,
        speed: f32,
    ) -> crate::autodrive::Command {
        let lag = self.bubble_lag(who);
        if lag > BRAKE && speed > 1.0 {
            c.f = -0.6;
        } else if lag > EASE {
            c.f = c.f.min(0.0);
        }
        c
    }

    /// For robot `t` walking somewhere with someone in its bubble: where to walk instead while the
    /// bubble lags (its own place, to wait for it; or back toward it, far behind).
    pub(crate) fn bubble_holds_back(&self, t: usize) -> Option<Vec3> {
        let id = self.troopers.list[t].brain.as_deref()?.holding?;
        let i = self.bubble_of(id)?;
        if self.bubbles.list[i].aim.is_some() {
            return None;
        }
        let at = pose(&self.world, self.bubbles.list[i].body)?.0;
        let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        let lag = self.bubble_lag(id);
        if lag > FETCH {
            Some(at)
        } else if lag > WAIT {
            Some(pelvis)
        } else {
            None
        }
    }

    /// Each bubble this tick, before the step: where its holder sends it, and the push of its field
    /// toward there; faded ones let their player go; one nobody holds a while lets go.
    pub(crate) fn bubble_tick(&mut self) {
        let tick = self.tick;
        self.freed_tick();
        let mut i = 0;
        while i < self.bubbles.list.len() {
            let (who, body) = (self.bubbles.list[i].who, self.bubbles.list[i].body);
            let k = self.players.iter().position(|p| p.id == who);
            let ok = k.is_some_and(
                |k| matches!(self.players[k].mode, Mode::Bubble { body: b, .. } if b == body),
            );
            if !ok {
                // (the player gone, or out by another way: the bubble with them)
                let b = self.bubbles.list.remove(i);
                self.remove_obj(b.obj);
                continue;
            }
            let k = k.expect("a player");
            if let Some(f) = self.bubbles.list[i].fading
                && (tick - f) as f32 * DT >= FADE
            {
                self.bubble_pop(i, k);
                continue;
            }
            let Some((pos, _)) = pose(&self.world, body) else {
                i += 1;
                continue;
            };
            // (growing as it forms: its shape a little bigger every other tick, never into the robot
            // holding it, which it would shove over: it grows as its field draws it clear)
            if self.bubbles.list[i].radius < R && tick % 2 == 0 {
                let secs = (tick - self.bubbles.list[i].since) as f32 * DT;
                let mut r = (R0 + (R - R0) * (secs / GROW)).min(R);
                if let Some(Holder::Robot(t)) = self.bubble_holder(who) {
                    let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
                    r = r.min((pelvis - pos).with_y(0.0).length() - CLEAR);
                }
                let r = if r > R - 0.005 { R } else { r };
                if r > self.bubbles.list[i].radius + 0.004
                    && let Ok(shape) = Shape::new_sphere(r)
                    && self.world.body_mut(body).is_ok_and(|mut b| {
                        b.reset_forces();
                        b.set_shape(&shape, Some(PLAYER_MASS), Activation::Activate)
                            .is_ok()
                    })
                {
                    self.bubbles.list[i].radius = r;
                }
            }
            let vel = self
                .world
                .body(body)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let holder = self.bubble_holder(who);
            let fading = self.bubbles.list[i].fading.is_some();
            let (goal, lead) = match (holder, self.bubbles.list[i].aim) {
                _ if fading => (pos, Vec3::ZERO),
                (_, Some(aim)) => (aim, Vec3::ZERO),
                (Some(Holder::Robot(t)), None) => {
                    if self.troopers.list[t].life == crate::trooper::Life::Up {
                        self.alongside(t, pos).unwrap_or((pos, Vec3::ZERO))
                    } else {
                        // (its robot down: held where it is till it is up)
                        (pos, Vec3::ZERO)
                    }
                }
                (Some(Holder::Unit(u)), None) => self.towed(u).unwrap_or((pos, Vec3::ZERO)),
                (None, _) => (pos, Vec3::ZERO),
            };
            let b = &mut self.bubbles.list[i];
            match holder {
                None if !fading => {
                    let since = *b.orphan.get_or_insert(tick);
                    if (tick - since) as f32 * DT >= ORPHAN {
                        self.bubble_release(who, "nobody held it");
                    }
                }
                _ => b.orphan = None,
            }
            let b = &mut self.bubbles.list[i];
            b.goal = Some(goal.with_y(pos.y));
            b.lag_most = b.lag_most.max((goal - pos).with_y(0.0).length());
            b.fastest = b.fastest.max(vel.length());
            let float = if b.down || fading { SET_DOWN } else { FLOAT };
            let half = if b.squeezed { R } else { b.radius };
            // (floating over what is under it; on it, set down)
            let floor = self.floor_at(pos.x, pos.z, pos.y);
            let want_y = floor + float + half;
            let flat = (lead + (goal - pos).with_y(0.0) * GAIN).clamp_length_max(FASTEST);
            let want = flat.with_y(((want_y - pos.y) * RISE_GAIN).clamp(-3.0, 3.0));
            // (in a tug of war its field holds harder, the less the farther it is dragged)
            let b = &mut self.bubbles.list[i];
            let tugged = b.tug.is_some_and(|(_, t)| tick.saturating_sub(t) <= 2);
            let dragged = (goal.with_y(want_y) - pos).length();
            let by = b.tug.map_or(0, |t| t.0);
            let most = if tugged && holder.is_some() {
                b.tug_most = b.tug_most.max(dragged);
                FIELD_TUG * (1.0 - dragged / FIELD_REACH).max(0.0)
            } else {
                FORCE
            };
            let impulse = ((want - vel) * PLAYER_MASS).clamp_length_max(most * DT);
            if tugged && holder.is_some() && dragged >= FIELD_REACH && !fading {
                match holder {
                    Some(Holder::Robot(t)) => {
                        if let Some(br) = self.troopers.list[t].brain.as_deref_mut() {
                            br.holding = None;
                        }
                    }
                    Some(Holder::Unit(u)) => self.police.units[u].custody = None,
                    None => {}
                }
                self.bubble_release(
                    who,
                    &format!("pulled out of its robot's field by player {by}'s wand"),
                );
            }
            if let Ok(mut bm) = self.world.body_mut(body) {
                bm.activate();
                let _ = bm.add_impulse(impulse.into());
            }
            // what moves near it and its robot, to judge what hits them after the step
            let near = if fading {
                Vec::new()
            } else {
                self.bubble_neighbours(who, body, pos, holder)
            };
            self.bubbles.list[i].near = near;
            let held = self.holder_momentum(holder);
            self.bubbles.list[i].p_before = (vel * PLAYER_MASS + impulse, held);
            i += 1;
        }
    }

    /// The bodies of the robot holding a bubble (its parts) or the vehicle towing it (its chassis and
    /// panels).
    fn holder_bodies(&self, holder: Option<Holder>) -> Vec<BodyId> {
        match holder {
            Some(Holder::Robot(t)) => self.troopers.list[t].body.parts.to_vec(),
            Some(Holder::Unit(u)) => self.police.units[u]
                .slot
                .and_then(|s| self.vehs.get(s))
                .map(|v| {
                    let mut out = vec![v.built.chassis];
                    out.extend(v.built.panels.iter().map(|p| p.body));
                    out
                })
                .unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// What moves within `HIT_LOOK` of bubble `body` at `pos` or of its holder: each body, its
    /// velocity and mass, and whether it is near the holder rather than the bubble (in no order
    /// that matters: only the hardest hit counts).
    fn bubble_neighbours(
        &self,
        who: u32,
        body: BodyId,
        pos: Vec3,
        holder: Option<Holder>,
    ) -> Vec<(BodyId, Vec3, f32, bool)> {
        let mine = self.holder_bodies(holder);
        let held_at = match holder {
            Some(Holder::Robot(t)) => {
                Some(self.body_at(self.troopers.list[t].body.parts[h::PELVIS]))
            }
            Some(Holder::Unit(_)) => mine.first().map(|&b| self.body_at(b)),
            None => None,
        };
        let mut skip = mine.clone();
        skip.push(body);
        let mut out: Vec<(BodyId, Vec3, f32, bool)> = Vec::new();
        let looks = [(Some(pos), false), (held_at, true)];
        for (at, robot) in looks {
            let Some(at) = at else {
                continue;
            };
            let Ok(shape) = Shape::new_sphere(R + HIT_LOOK) else {
                continue;
            };
            let q = oxijolt::CollideShape::new(&shape, v3(at), oxijolt::Quat::IDENTITY);
            let filter = QueryFilter::new().exclude_bodies(&skip);
            for hit in self.world.collide_shape(&q, &filter).unwrap_or_default() {
                let Ok(b) = self.world.body(hit.body) else {
                    continue;
                };
                if b.motion_type() != MotionType::Dynamic
                    || out.iter().any(|o| o.0 == hit.body && o.3 == robot)
                {
                    continue;
                }
                let v = Vec3::from(b.linear_velocity());
                if v.length() < HIT_FROM {
                    continue;
                }
                out.push((hit.body, v, b.mass().unwrap_or(0.0), robot));
            }
        }
        let _ = who;
        out
    }

    /// Whether body `b` is within 5 cm of a sphere of radius `r` at `at`.
    fn touches(&self, b: BodyId, at: Vec3, r: f32) -> bool {
        let Ok(shape) = Shape::new_sphere(r) else {
            return false;
        };
        let q = oxijolt::CollideShape::new(&shape, v3(at), oxijolt::Quat::IDENTITY)
            .max_separation_distance(0.05);
        self.world
            .collide_shape(&q, &QueryFilter::new())
            .unwrap_or_default()
            .iter()
            .any(|h| h.body == b)
    }

    /// The momentum across the ground of what holds a bubble (N·s): its robot's parts, or the
    /// vehicle towing it.
    fn holder_momentum(&self, holder: Option<Holder>) -> Vec3 {
        self.holder_bodies(holder)
            .iter()
            .filter_map(|&b| self.world.body(b).ok())
            .map(|b| Vec3::from(b.linear_velocity()).with_y(0.0) * b.mass().unwrap_or(0.0))
            .sum()
    }

    /// After the step: what hit each bubble or the robot holding it (a friend's rescue). Something
    /// that came at it faster than `HIT_FROM` touched it: the push it took in the step (its
    /// momentum off what it would have been, the bubble's field's own push taken out; the robot's
    /// across the ground, so its weight on the ground is not counted) of `KNOCK` N·s on the
    /// bubble knocks its player out; of `LOSE` N·s on its robot (or its towing vehicle), the robot
    /// loses it.
    pub(crate) fn bubble_after(&mut self) {
        for i in 0..self.bubbles.list.len() {
            if self.bubbles.list[i].fading.is_some() {
                continue;
            }
            let (who, body) = (self.bubbles.list[i].who, self.bubbles.list[i].body);
            let near = std::mem::take(&mut self.bubbles.list[i].near);
            let holder = self.bubble_holder(who);
            let mine = self.holder_bodies(holder);
            let pos = self.body_at(body);
            let (mut hit_bubble, mut hit_robot) = (false, false);
            for (b, before, _mass, robot) in near {
                if self.world.body(b).is_err() {
                    continue;
                }
                let at = self.body_at(b);
                // (touching after the step: within a few centimetres of it, by a shape query, as
                // a swept body's hit leaves no contact behind in Jolt's cache)
                let (touched, target) = if robot {
                    let part = mine.iter().copied().find(|&p| {
                        self.world.were_bodies_in_contact(b, p).unwrap_or(false)
                            || self.touches(b, self.body_at(p), 0.35)
                    });
                    (part.is_some(), part.map_or(at, |p| self.body_at(p)))
                } else {
                    let r = if self.bubbles.list[i].squeezed {
                        SQUEEZE_R
                    } else {
                        self.bubbles.list[i].radius
                    };
                    (
                        self.world.were_bodies_in_contact(b, body).unwrap_or(false)
                            || self.touches(b, pos, r),
                        pos,
                    )
                };
                if !touched {
                    continue;
                }
                let n = (target - at).normalize_or_zero();
                if before.dot(n) < HIT_FROM {
                    continue;
                }
                if robot {
                    hit_robot = true;
                } else {
                    hit_bubble = true;
                }
            }
            let (pb, ph) = self.bubbles.list[i].p_before;
            let vb = self
                .world
                .body(body)
                .map_or(Vec3::ZERO, |x| Vec3::from(x.linear_velocity()));
            let on_bubble = if hit_bubble {
                (vb * PLAYER_MASS - pb).length()
            } else {
                0.0
            };
            let on_robot = if hit_robot {
                (self.holder_momentum(holder) - ph).length()
            } else {
                0.0
            };
            let bb = &mut self.bubbles.list[i];
            bb.hit_most = bb.hit_most.max(on_bubble);
            bb.robot_hit_most = bb.robot_hit_most.max(on_robot);
            if on_bubble < KNOCK && on_robot < LOSE {
                if on_bubble >= 1.0 || on_robot >= 1.0 {
                    let tick = self.tick;
                    self.bubbles.note(
                        tick,
                        who,
                        format!("hit, not hard enough: {on_bubble:.0} N·s on the bubble, {on_robot:.0} N·s on its robot"),
                    );
                }
                continue;
            }
            let why = if on_bubble >= KNOCK {
                format!("knocked out of it by a hit of {on_bubble:.0} N·s")
            } else {
                format!("its robot lost it to a hit of {on_robot:.0} N·s")
            };
            // (its robot holds nobody now; a police vehicle has nobody in tow)
            match holder {
                Some(Holder::Robot(t)) => {
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                        b.holding = None;
                    }
                }
                Some(Holder::Unit(u)) => self.police.units[u].custody = None,
                None => {}
            }
            self.bubble_release(who, &why);
        }
    }

    /// The bubble player `who` is in lets go (`why`): it fades over `FADE`, then they stand.
    pub(crate) fn bubble_release(&mut self, who: u32, why: &str) {
        let tick = self.tick;
        let Some(i) = self.bubble_of(who) else {
            return;
        };
        if self.bubbles.list[i].fading.is_some() {
            return;
        }
        self.bubbles.list[i].fading = Some(tick);
        self.bubbles.list[i].down = true;
        // (let go anywhere but in a cell: what they do next may be escaping)
        self.bubbles.list[i].rescued = why != "jailed";
        let (obj, body) = (self.bubbles.list[i].obj, self.bubbles.list[i].body);
        let at = self.body_at(body);
        self.bubbles.released += 1;
        self.bubbles.note(tick, who, format!("let go: {why}"));
        self.event(
            "bubble_pop",
            at,
            json!({"player": who, "obj": obj, "dur": FADE}),
        );
    }

    /// Bubble `i` faded: gone, its player `k` on their feet where it set them down.
    fn bubble_pop(&mut self, i: usize, k: usize) {
        let b = self.bubbles.list.remove(i);
        let at = self.body_at(b.body);
        let vel = self
            .world
            .body(b.body)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        self.remove_obj(b.obj);
        let floor = self.floor_at(at.x, at.z, at.y);
        let feet = Vec3::new(at.x, floor, at.z);
        self.players[k].character = self.make_character(feet);
        let p = &mut self.players[k];
        p.mode = Mode::Walk;
        p.eye = None;
        p.vel = vel.with_y(0.0).clamp_length_max(1.0);
        p.stride.last = None;
        let tick = self.tick;
        self.bubbles.note(tick, b.who, "on their feet again");
        if b.rescued && !self.base.jailed.contains_key(&b.who) {
            self.bubbles.freed.insert(b.who, (feet, tick));
        }
    }

    /// Player `k`'s bubble gone at once, for a death in it (the pause screen's Respawn, D-194's
    /// addition: "yes respawn should be available at all times"): whatever held it holds nobody,
    /// and they stand where its middle was, their own body back, to die there as on foot.
    pub(crate) fn bubble_burst(&mut self, k: usize) {
        let id = self.players[k].id;
        let Some(i) = self.bubble_of(id) else {
            return;
        };
        match self.bubble_holder(id) {
            Some(Holder::Robot(t)) => {
                if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                    b.holding = None;
                }
            }
            Some(Holder::Unit(u)) => self.police.units[u].custody = None,
            None => {}
        }
        let b = self.bubbles.list.remove(i);
        let at = self.body_at(b.body);
        self.remove_obj(b.obj);
        let floor = self.floor_at(at.x, at.z, at.y);
        self.players[k].character = self.make_character(Vec3::new(at.x, floor, at.z));
        let p = &mut self.players[k];
        p.mode = Mode::Walk;
        p.eye = None;
        p.vel = Vec3::ZERO;
        p.stride.pose = None;
        let tick = self.tick;
        self.bubbles.note(tick, id, "out of it to respawn");
    }

    /// Each player freed by a rescue: caught again, jailed or gone, forgotten; more than
    /// `ESCAPE_FROM` from where they stood free while still wanted, escaping: termination.
    pub(crate) fn freed_tick(&mut self) {
        let tick = self.tick;
        let ids: Vec<u32> = self.bubbles.freed.keys().copied().collect();
        for id in ids {
            let (at, since) = self.bubbles.freed[&id];
            let k = self.players.iter().position(|p| p.id == id);
            let done = k.is_none()
                || self.bubble_of(id).is_some()
                || self.base.jailed.contains_key(&id)
                || self.base.doomed.contains(&id)
                || !self.base.wanted.contains_key(&id)
                || (tick - since) as f32 * DT > ESCAPE_SECS;
            if done {
                self.bubbles.freed.remove(&id);
                continue;
            }
            let Some(now) = k.and_then(|k| self.base_player_at(k)) else {
                continue;
            };
            let gone = (now - at).with_y(0.0).length();
            if gone > ESCAPE_FROM {
                self.bubbles.freed.remove(&id);
                self.bubbles.note(
                    tick,
                    id,
                    format!("escaping: {gone:.1} m from where the bubble let them go"),
                );
                self.doom(id, "escaped after a rescue");
            }
        }
    }

    /// Player `k` in a bubble, drawn: as they were frozen, at its middle, the head turned where they
    /// look (D-192).
    pub(crate) fn bubble_body(&self, k: usize) -> Option<Vec<(Vec3, Quat)>> {
        let id = self.players[k].id;
        let b = self.bubbles.list.get(self.bubble_of(id)?)?;
        let at = pose(&self.world, b.body)?.0;
        let mut posed: Vec<(Vec3, Quat)> = b.frozen.iter().map(|&(c, r)| (at + c, r)).collect();
        let (yaw, pitch) = (self.players[k].input.yaw, self.players[k].input.pitch);
        astride::look_head(&mut posed, b.facing, astride::yaw_in(b.facing, yaw), pitch);
        Some(posed)
    }

    /// Narrows the bubble `i` to pass a doorway (a capsule inside the sphere, so nothing is pushed),
    /// or rounds it out again (only where the sphere has room). Whether it is as asked.
    fn bubble_squeeze(&mut self, i: usize, narrow: bool) -> bool {
        if self.bubbles.list[i].squeezed == narrow {
            return true;
        }
        if self.bubbles.list[i].radius < R {
            return false;
        }
        let body = self.bubbles.list[i].body;
        let at = self.body_at(body);
        if !narrow && !self.bubble_room(at, body) {
            return false;
        }
        let shape = if narrow {
            Shape::new_capsule(R - SQUEEZE_R, SQUEEZE_R)
        } else {
            Shape::new_sphere(R)
        };
        let Ok(shape) = shape else {
            return false;
        };
        let ok = self.world.body_mut(body).is_ok_and(|mut b| {
            b.reset_forces();
            b.set_shape(&shape, Some(PLAYER_MASS), Activation::Activate)
                .is_ok()
        });
        if ok {
            self.bubbles.list[i].squeezed = narrow;
            let (who, obj) = (self.bubbles.list[i].who, self.bubbles.list[i].obj);
            self.event(
                "bubble_squeeze",
                at,
                json!({"player": who, "obj": obj, "narrow": narrow}),
            );
        }
        ok
    }

    /// Whether a sphere of the bubble's size at `at` meets nothing but `me` (and the floor under
    /// it, where it sets down): rays out from its middle, 8 round at three heights and one up, each
    /// as long as its radius.
    fn bubble_room(&self, at: Vec3, me: BodyId) -> bool {
        let skip = [me];
        let filter = seats::tool_filter(&skip);
        let mut dirs = vec![Vec3::Y];
        for e in [-0.6f32, 0.0, 0.6] {
            for n in 0..8 {
                let a = n as f32 * std::f32::consts::TAU / 8.0;
                dirs.push(Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos()));
            }
        }
        dirs.iter().all(|&d| {
            let ray = oxijolt::RayCast::new(v3(at), (d * (R + 0.02)).into());
            self.world.cast_ray(&ray, &filter).ok().flatten().is_none()
        })
    }

    /// Robot `t` at cell `cell` with `who` in its bubble, its door opening since `at` (D-194): the
    /// bubble before the doorway, narrowed through it, to the cell's middle, rounded out and set
    /// down; then the door shut, and once it latches with them inside, jailed and let go. Whether
    /// they are jailed (the robot is done).
    pub(crate) fn bubble_cell(
        &mut self,
        t: usize,
        who: u32,
        cell: usize,
        at: u64,
        base: &city::base::Base,
    ) -> bool {
        let tick = self.tick;
        let (Some(i), Some(c)) = (self.bubble_of(who), base.cells.get(cell)) else {
            return false;
        };
        let body = self.bubbles.list[i].body;
        let pos = self.body_at(body);
        let speed = self
            .world
            .body(body)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        let out = -c.door.out.with_y(0.0).normalize_or_zero();
        let door_mid = c.door.hinge + c.door.along * (c.door.wide / 2.0);
        let middle = Vec3::new(
            (c.inside[0] + c.inside[2]) / 2.0,
            0.0,
            (c.inside[1] + c.inside[3]) / 2.0,
        );
        let open = self.base_door_angle(cell).unwrap_or(0.0);
        let secs = (tick - at) as f32 * DT;
        let near = |p: Vec3| (p - pos).with_y(0.0).length() < AT_SPOT;
        let stage = self.bubbles.list[i].stage;
        if secs > CELL_MOST && stage < 3 {
            // (it would not go in: let go where it is, and the robot after them again)
            self.bubbles.list[i].aim = None;
            self.bubble_release(who, "it would not go into the cell");
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.holding = None;
            }
            return false;
        }
        match stage {
            0 => {
                let spot = door_mid + out * BEFORE;
                self.bubbles.list[i].aim = Some(spot);
                if near(spot) && speed < 0.6 && open > OPEN && self.bubble_squeeze(i, true) {
                    self.bubbles.list[i].stage = 1;
                    self.bubbles
                        .note(tick, who, format!("before cell {cell}'s door, narrowed"));
                }
            }
            1 => {
                let spot = door_mid - out * PAST;
                self.bubbles.list[i].aim = Some(spot);
                if near(spot) {
                    self.bubbles.list[i].stage = 2;
                }
            }
            2 => {
                self.bubbles.list[i].aim = Some(middle);
                if near(middle) && speed < 0.5 && self.bubble_squeeze(i, false) {
                    self.bubbles.list[i].stage = 3;
                    self.bubbles.list[i].down = true;
                    self.bubbles
                        .note(tick, who, format!("in cell {cell}, set down"));
                }
            }
            _ => {
                // set down inside: the door shut; latched with them inside, jailed and let go
                if self.base.doors.get(cell).is_some_and(|d| d.open) {
                    self.set_base_door(cell, false);
                }
                let latched = self.base.doors.get(cell).is_some_and(|d| d.latched);
                let inside = base.cell_at(pos) == Some(cell);
                if latched && inside {
                    if let Some(k) = self.players.iter().position(|p| p.id == who) {
                        self.jail(k, cell, base);
                    }
                    self.bubbles.list[i].aim = None;
                    self.bubble_release(who, "jailed");
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                        b.holding = None;
                    }
                    return true;
                }
            }
        }
        false
    }

    /// For pictures (D-194; `PLAY_BUBBLE_DEMO=rescue|knock`, `PLAY_BASE_DEMO=caught` beside it):
    /// once the first player has been in a robot's bubble `PLAY_BUBBLE_AT` s (6), the second player
    /// (a friend) is brought about 5 m from its robot on its side away from the bubble (rescue), or
    /// from the bubble on its side away from the robot (knock), with the wand; a second on, a crate
    /// before them is flung as a click of the wand flings one (D-79: 0.6 of `FLING`) at the robot's
    /// chest or at the bubble.
    pub(crate) fn bubble_demo(&mut self) {
        let Ok(what) = std::env::var("PLAY_BUBBLE_DEMO") else {
            return;
        };
        if self.players.len() < 2 {
            return;
        }
        if what == "tug" || what == "tugfar" {
            self.tug_demo(what == "tugfar");
            return;
        }
        // (escape: the rescue, then the freed player walking off, D-194's addition)
        if what == "escape" && self.bubbles.demo >= 2 {
            self.escape_demo();
            return;
        }
        if self.bubbles.demo >= 2 {
            return;
        }
        let secs: f32 = std::env::var("PLAY_BUBBLE_AT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6.0);
        let id = self.players[0].id;
        let Some(i) = self.bubble_of(id) else {
            return;
        };
        let Some(Holder::Robot(t)) = self.bubble_holder(id) else {
            return;
        };
        let since = (self.tick - self.bubbles.list[i].since) as f32 * DT;
        let chest = self.body_at(self.troopers.list[t].body.parts[h::CHEST]);
        // (where it will be when the crate gets there, about a third of a second on)
        let bubble = self.body_at(self.bubbles.list[i].body)
            + self
                .world
                .body(self.bubbles.list[i].body)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
                * 0.3;
        let target = if what == "knock" { bubble } else { chest };
        let what = if what == "escape" {
            "rescue".to_string()
        } else {
            what
        };
        if self.bubbles.demo == 0 && since >= secs - 1.0 {
            // the friend brought near, looking at it, the wand in hand
            // (the robot's far side from the bubble for the robot; the bubble's far side for it)
            let off = if what == "knock" {
                bubble - chest
            } else {
                chest - bubble
            }
            .with_y(0.0)
            .normalize_or(Vec3::X);
            // (a way out from it with a clear line, as near the far side as there is one)
            let from0 = if what == "knock" { bubble } else { chest };
            let ways = [
                off,
                Vec3::X,
                Vec3::Z,
                Vec3::NEG_Z,
                Vec3::NEG_X,
                Vec3::new(0.7, 0.0, 0.7),
                Vec3::new(0.7, 0.0, -0.7),
            ];
            let away = ways
                .iter()
                .copied()
                .filter(|&d| {
                    let a = from0.with_y(1.3);
                    self.clear_line(a, a + d * 6.0)
                })
                .max_by(|a, b| a.dot(off).total_cmp(&b.dot(off)))
                .unwrap_or(off);
            let from = if what == "knock" { bubble } else { chest };
            let side = Vec3::new(-away.z, 0.0, away.x);
            let me = from.with_y(0.0) + away * 4.5 + side * if what == "knock" { 0.0 } else { 2.5 };
            let feet = me.with_y(self.floor_at(me.x, me.z, 2.0));
            if let Some(c) = self.players[1].character
                && let Ok(mut ch) = self.world.character_mut(c)
            {
                let _ = ch.set_position(v3(feet + Vec3::Y * 0.05));
            }
            self.give_wand(1, crate::Tool::Beam);
            self.bubbles.demo = 1;
            println!("play: the bubble's demo: the friend brought near ({what})");
            return;
        }
        if self.bubbles.demo == 1 && since >= secs {
            let Some(feet) = self.base_player_at(1) else {
                return;
            };
            let eye = feet + Vec3::Y * (HEIGHT - 0.18);
            let look = (target - eye).normalize_or_zero();
            let at = eye + look * 1.6;
            let Ok(o) = self.spawn_loose("crate", at, Quat::IDENTITY, &[], true) else {
                return;
            };
            let Some(body) = self.objs[o].body else {
                return;
            };
            if let Ok(mut b) = self.world.body_mut(body) {
                let _ = b.set_linear_velocity((look * FLING * 0.6).into());
            }
            self.launched.insert(body, self.tick);
            let by = self.players[1].id;
            self.event("throw", at, json!({"hard": true, "beam": true}));
            self.police_thrown(body, by);
            self.bubbles.demo = 2;
            println!(
                "play: the bubble's demo: the friend's crate flung at the {}",
                if what == "knock" { "bubble" } else { "robot" }
            );
        }
    }

    /// For pictures (`PLAY_BUBBLE_DEMO=escape`): once the crate has freed the first player, they
    /// walk off away from the robot (their page's keys set over by the server's, the demo's way)
    /// until they are targeted, and 3 s more.
    fn escape_demo(&mut self) {
        let id = self.players[0].id;
        if self.players[0].mode != Mode::Walk {
            return;
        }
        let doomed = self.base.doomed.contains(&id);
        if self.bubbles.demo == 2 && self.bubbles.freed.contains_key(&id) {
            self.bubbles.demo = 3;
            println!("play: the bubble's demo: freed, walking off");
        }
        if self.bubbles.demo == 3 && doomed {
            self.bubbles.demo = 4;
            self.bubbles.demo_since = self.tick;
        }
        let walking = self.bubbles.demo == 3
            || (self.bubbles.demo == 4
                && ((self.tick - self.bubbles.demo_since) as f32 * DT) < 3.0);
        if walking {
            let me = self.base_player_at(0).unwrap_or(Vec3::ZERO);
            let robot = self
                .troopers
                .list
                .iter()
                .map(|t| self.body_at(t.body.parts[h::PELVIS]))
                .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
                .unwrap_or(me + Vec3::X);
            let away = (me - robot).with_y(0.0).normalize_or(Vec3::Z);
            let p = &mut self.players[0].input;
            p.yaw = (-away.x).atan2(-away.z);
            p.f = 1.0;
        } else if self.bubbles.demo == 4 {
            self.players[0].input.f = 0.0;
        }
    }

    /// For pictures (`PLAY_BUBBLE_DEMO=tug|tugfar`, with `PLAY_BASE_DEMO=caught`): `PLAY_BUBBLE_AT`
    /// s after the first player is in a robot's bubble, the second (the friend) is brought 3.5 m
    /// (tug) or 9 m (tugfar) from it on its far side from the robot, the wand in hand; a second on
    /// they take hold of it with the wand and walk back from it 4 s (their keys set by the server,
    /// the demo's way), then let go.
    fn tug_demo(&mut self, far: bool) {
        let secs: f32 = std::env::var("PLAY_BUBBLE_AT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6.0);
        let id = self.players[0].id;
        let tick = self.tick;
        if self.bubbles.demo == 0 {
            let Some(i) = self.bubble_of(id) else {
                return;
            };
            let Some(Holder::Robot(t)) = self.bubble_holder(id) else {
                return;
            };
            if ((tick - self.bubbles.list[i].since) as f32 * DT) < secs {
                return;
            }
            let at = self.body_at(self.bubbles.list[i].body);
            let robot = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
            let away = (at - robot).with_y(0.0).normalize_or(Vec3::X);
            let me = at.with_y(0.0) + away * if far { 9.0 } else { 3.5 };
            let feet = me.with_y(self.floor_at(me.x, me.z, 2.0));
            if let Some(c) = self.players[1].character
                && let Ok(mut ch) = self.world.character_mut(c)
            {
                let _ = ch.set_position(v3(feet + Vec3::Y * 0.05));
            }
            self.give_wand(1, crate::Tool::Beam);
            self.players[1].slot = 3;
            self.bubbles.demo_aim = at;
            self.bubbles.demo = 1;
            self.bubbles.demo_since = tick;
            println!(
                "play: the bubble's demo: the friend brought {} m off with the wand",
                if far { 9 } else { 3 }
            );
            return;
        }
        if self.bubbles.demo >= 3 {
            return;
        }
        let s = (tick - self.bubbles.demo_since) as f32 * DT;
        // (looking where the bubble was as they took hold, all along: the wand holds it there)
        if s < 1.0
            && let Some(at) = self.bubble_at(id)
        {
            self.bubbles.demo_aim = at;
        }
        let aim = self.bubbles.demo_aim;
        let Some(feet) = self.base_player_at(1) else {
            return;
        };
        let p = &mut self.players[1];
        p.slot = 3;
        p.input.slot = 3;
        if s < 1.0 {
            let d = aim - (feet + Vec3::Y * (HEIGHT - 0.18));
            p.input.yaw = (-d.x).atan2(-d.z);
            p.input.pitch = d.y.atan2(d.with_y(0.0).length());
        }
        // (the yaw and pitch kept as at the hold after: the page's own are set over)
        if s >= 1.0 && self.bubbles.demo == 1 {
            let d = aim - (feet + Vec3::Y * (HEIGHT - 0.18));
            self.bubbles.demo_look = [(-d.x).atan2(-d.z), d.y.atan2(d.with_y(0.0).length())];
            self.bubbles.demo = 2;
        }
        let p = &mut self.players[1];
        if self.bubbles.demo == 2 {
            p.input.yaw = self.bubbles.demo_look[0];
            p.input.pitch = self.bubbles.demo_look[1];
        }
        p.input.grab = s > 1.0 && s < 6.0;
        p.input.f = if s > 1.6 && s < 6.0 { -1.0 } else { 0.0 };
        if s >= 6.0 {
            self.bubbles.demo = 3;
            println!("play: the bubble's demo: the friend lets go");
        }
    }
}
