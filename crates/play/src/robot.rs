//! The robot driver (D-154; the owner, 2026-11-11: "search up the robot taxi driver from the old
//! total recall movie, i want something like that to drive/operate some of the self driving cars
//! (trash, tow, crane, mcdonalds drive through), and let's give him a face that looks like trump.
//! you can shoot and damage the robot (smoke, small debris, sparks) but it self heals quickly";
//! "teslas self driving don't need a robot driver"; "maybe a robot that teleports away when you
//! click e on them?"; and "the johnny can trump head should spin around and make silly animations
//! when it talks").
//!
//! A mannequin's torso in a chauffeur's cap and jacket, its moulded face a caricature, sitting
//! where a driver sits, its gloved hands on the wheel's rim turning with it, its head turning to
//! look at whoever is near now and then and spinning round when it talks. It is **drawn** (the
//! page builds it from the vehicle's seat and wheel, `DASH`), not a body: what is physical is
//! what a round does to it. A round that meets its head or its torso (`round_meets_robot`, after
//! the glass in front of it) stops there, throws sparks and smoke, knocks its head askew and
//! breaks off a few small pieces that are real bodies (`Bit`), which fade after a few seconds.
//! It heals itself: `HEAL_WAIT` s after the last hit its hurt and its head's tilt go back at a
//! steady rate, whole again `HEAL_WAIT + HEAL_SECS` s after the worst. It never dies, never
//! leaves its seat for damage, and a shot robot keeps driving.
//!
//! **Switching it on** is one line where a self-driving vehicle is made: `self.give_robot(slot)`
//! (a robot that drives it whenever nobody is at its wheel: it blinks away as a player gets in
//! and blinks back once they are out), or `self.valet(slot, Some(to))` (a delivery: it drives the
//! car to `to` on the town's roads and waits there; E on its door and it blinks away for good,
//! the car yours). `self.window_robot(feet, facing)` stands one behind a counter (the
//! drive-through's, D-36). Not in the cybercab or the roadster (the owner: "teslas self driving
//! don't need a robot driver").
//!
//! The page is told each robot shown in every snapshot (`robots_sent`, after the lasers): where
//! it is (a vehicle's slot, or a place and a heading), the wheel's turn, where its head looks,
//! its hurt, its head's tilt, a serving arm, and the silly animation it is doing as it talks
//! (`Talk`). What it says is a `say` event carrying its id, so the bubble rides over its head.

use super::*;
use crate::autodrive::{Driver, Goal, Roads};

/// After the last hit this long (s) it starts to heal, and from the worst (hurt 1, the head
/// `ASKEW_MOST` over) it is whole `HEAL_SECS` s later: hurt and tilt go back at a steady rate.
pub(crate) const HEAL_WAIT: f32 = 1.0;
pub(crate) const HEAL_SECS: f32 = 6.0;
/// What a round adds to its hurt (0 whole, 1 the most): at the head, at the torso.
const HURT_HEAD: f32 = 0.4;
const HURT_BODY: f32 = 0.25;
/// How far a round at the head knocks it over (rad, each way, drawn from the dice), and the most.
const KNOCK: f32 = 0.35;
pub(crate) const ASKEW_MOST: f32 = 0.6;
/// The small pieces a hit breaks off: how many a round (the most a shot), how big (half a side, m)
/// and heavy (kg), how long they lie before they fade (s) and the fade (s); the most about at once.
const BITS_A_ROUND: [u32; 2] = [1, 2];
const BITS_A_SHOT: u32 = 4;
const BIT_HALF: [f32; 2] = [0.012, 0.03];
const BIT_MASS: f32 = 0.08;
pub(crate) const BIT_SECS: f32 = 5.0;
const BIT_FADE: f32 = 1.5;
const BITS_MOST: usize = 40;
/// Vacated, a driver's seat gets a new robot (blinking in) this long (s) after the player is out.
const BACK_AFTER: f32 = 1.5;
/// Pulled out (D-154's addition): its body's mass (kg), how far out of the driver's door from its
/// eyes (m), how hard it is thrown clear (m/s); haywire this long (s) before it blows itself up, a
/// jolt every `TWITCH_EVERY` ticks of up to `TWITCH` N·s (more as it goes); the blast's reach (m;
/// `explode`'s, the barrels' and the cars' are 11) and the pieces it flings; the page's number for
/// the haywire animation.
const PULLED_KG: f32 = 40.0;
const PULL_OUT: f32 = 1.15;
const PULL_SPEED: f32 = 2.5;
pub(crate) const HAYWIRE_SECS: f32 = 4.0;
const TWITCH_EVERY: u64 = 9;
const TWITCH: f32 = 60.0;
pub(crate) const ROBOT_BOOM: f32 = 2.0;
const BOOM_BITS: u32 = 6;
pub(crate) const HAYWIRE: u8 = 9;
/// Its head: a sphere about this point (m, in its own frame: x its left, y up, z ahead, from its
/// eyes), and its torso as three spheres down its middle.
pub(crate) const HEAD_AT: Vec3 = Vec3::new(0.0, 0.02, -0.09);
pub(crate) const HEAD_R: f32 = 0.14;
pub(crate) const TORSO: [Vec3; 3] = [
    Vec3::new(0.0, -0.3, -0.13),
    Vec3::new(0.0, -0.48, -0.13),
    Vec3::new(0.0, -0.64, -0.12),
];
pub(crate) const TORSO_R: f32 = 0.19;
/// Its eyes over the feet of one standing behind a counter (m): on a post, the torso alone.
pub(crate) const WINDOW_EYE: f32 = 1.72;
/// Who it looks at: players within this (m); a look held 1.5 to 3 s, picked again every 2 to 5 s;
/// how far its head turns (rad).
const LOOK_NEAR: f32 = 20.0;
const YAW_MOST: f32 = 1.3;
const PITCH_MOST: f32 = 0.5;
/// It chatters to a player within this (m), once in `CHAT_EVERY` s at most; an "ouch" at most
/// every `OUCH_EVERY` s; a player in its way, at most every `WAY_EVERY` s.
const CHAT_NEAR: f32 = 8.0;
const CHAT_EVERY: f32 = 15.0;
const OUCH_EVERY: f32 = 4.0;
const WAY_EVERY: f32 = 6.0;
/// A player in its way: this far ahead of its nose at most, and this far past its side (m).
const WAY_AHEAD: f32 = 14.0;
const WAY_SIDE: f32 = 0.6;
/// A line's silly animation lasts this long (s; the page's `TALK_SECS`).
pub(crate) const TALK_SECS: f32 = 2.6;
/// The silly animations, as the page numbers them: a full turn of the head, two, a bobble, a
/// tilt from side to side, an owl's look back and forth.
pub(crate) const ANIMS: u8 = 5;

/// What it says (short, harmless, cheerful; Johnny Cab's spirit, nobody's words).
const CHAT: [&str; 6] = [
    "Hello there! Lovely day for a drive.",
    "Clean streets. Beautiful streets.",
    "I am a very good driver. Everybody says so.",
    "Tremendous trash today. The best trash.",
    "Have a wonderful day!",
    "Buckle up! Safety first.",
];
const OUCH: [&str; 5] = [
    "Ouch! Please do not shoot the driver.",
    "Hey! That was rude. Very rude.",
    "Sparks! I love sparks. Not these ones.",
    "My face! My beautiful face!",
    "I felt that. Rerouting. Kidding!",
];
const HEALED: [&str; 3] = [
    "All better! Good as new.",
    "Self-repair complete. Beautiful.",
    "Fixed! Nobody fixes like me.",
];
const IN_WAY: [&str; 5] = [
    "Beep beep! Coming through!",
    "Excuse me! You are in my lane.",
    "I don't brake for pedestrians!",
    "Honk honk! I always win at chicken.",
    "Move it, pal! Have a nice day!",
];
const READY: [&str; 4] = [
    "Your car is ready! Press E. It's yours.",
    "Delivered! A tremendous car. Press E.",
    "Your ride has arrived! Beautiful, isn't it?",
    "Car's here! Hop in, hop in!",
];
const ON_WAY: [&str; 3] = [
    "Special delivery! Coming through!",
    "On my way with a beautiful car!",
    "Delivering! Nobody delivers like me.",
];
const PULLED: [&str; 4] = [
    "Hey! Hands off the uniform!",
    "Unhand me! I have a schedule!",
    "Whoa whoa whoa! Put me down!",
    "Rude! Very rude! Error!",
];
const FAILING: [&str; 4] = [
    "Error! Error! Does not compute!",
    "Self-destruct engaged. Bye-bye!",
    "Warning! Overheating! Tremendously!",
    "I'll be back... in a new truck!",
];
const OPERATOR: [&str; 3] = [
    "Mind your head! Cars coming through.",
    "I lift cars. Tremendous cars.",
    "Another one for the press!",
];
/// The robot racing (D-173): what it chats to a player near it on the grid.
const RACER: [&str; 4] = [
    "I am a very good driver. Everybody says so.",
    "Nice car. Mine is faster.",
    "Buckle up! Safety first.",
    "I never brake. Almost never.",
];
const WINDOW: [&str; 3] = [
    "Welcome! Thank you for choosing the drive-through.",
    "Drive up to the window, please!",
    "Hungry? Pull up, pull up!",
];

/// Where a robot is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mount {
    /// In vehicle `slot`'s driver's seat (that chassis: a vehicle made again in the slot is not it).
    Seat { slot: usize, chassis: BodyId },
    /// Behind a counter: its eyes here, facing `facing` (radians about y; 0 faces +z).
    Fixed { eye: Vec3, facing: f32 },
    /// Riding a machine's body on its post (the junk yard's crane, D-147): its eyes at `eye` in the
    /// body's frame, facing `facing` there.
    Body {
        body: BodyId,
        eye: Vec3,
        facing: f32,
    },
    /// Pulled out of a seat (D-154's addition): a body of its own on the road, its frame the
    /// body's (its eyes at the body's origin, as in a seat).
    Loose { body: BodyId },
}

/// What it is there for.
#[derive(Clone, Debug)]
pub(crate) enum Role {
    /// It drives the vehicle whenever nobody is at its wheel; out of the way while someone is.
    Driver,
    /// A delivery: driven to its place by `driver` (none: it waits where it is); taken, it goes.
    Valet { driver: Option<Driver> },
    /// At a window (the drive-through's).
    Window,
    /// Working a machine (the junk yard's crane).
    Operator,
    /// Pulled out of its seat (since the tick, by whom): it fritzes and goes haywire, then blows
    /// itself up (`HAYWIRE_SECS`).
    Haywire { since: u64, by: Option<u32> },
    /// Racing a player round the race track (D-173, `rival.rs`): it drives whenever nobody is at
    /// its wheel; pulled out, the car is the player's and it does not come back.
    Racer,
    /// A black robot at a police car's wheel (D-191, `police.rs`): drawn black, says nothing;
    /// pulled out, it comes out a trooper (D-183), never blown up.
    Police,
}

/// One robot.
pub(crate) struct Robot {
    pub(crate) id: u16,
    pub(crate) mount: Mount,
    pub(crate) role: Role,
    /// In its seat now; and the tick it was last vacated.
    pub(crate) present: bool,
    pub(crate) left_at: u64,
    /// Its hurt (0 whole, 1 the most), its head's tilt (roll, pitch; rad), the tick of the last hit
    /// and the worst hurt since it was last whole.
    pub(crate) hurt: f32,
    pub(crate) askew: [f32; 2],
    pub(crate) hit_at: Option<u64>,
    /// Where its head looks (yaw, pitch; rad in its own frame), until when, and the next pick.
    pub(crate) look: [f32; 2],
    look_until: u64,
    next_look: u64,
    /// The wheel's turn its driver asked last (−1 to 1, + right) and when.
    pub(crate) steer: f32,
    steer_tick: u64,
    /// A window robot's arm out (0 to 1) and its look at a car it serves, set by the window.
    pub(crate) arm: f32,
    pub(crate) serve_look: Option<f32>,
    /// What it last said and when, the silly animation it does as it says it, and each kind of
    /// line's last time.
    pub(crate) talk: Option<(u64, u8)>,
    said: u32,
    chat_at: Option<u64>,
    ouch_at: Option<u64>,
    way_at: Option<u64>,
    /// The blades that struck it lately (the player's id, the tick): a blade strikes it again only
    /// `saber::BLADE_AGAIN` ticks on, one pass through it one stroke.
    blades: Vec<(u32, u64)>,
}

/// A small piece broken off a robot: its object and the tick it fades.
pub(crate) struct Bit {
    pub(crate) obj: usize,
    pub(crate) fades: u64,
    pub(crate) faded: bool,
}

/// The robots and what has broken off them.
#[derive(Default)]
pub(crate) struct Robots {
    pub(crate) list: Vec<Robot>,
    pub(crate) bits: Vec<Bit>,
    next_id: u16,
    /// The town's roads for the deliveries' drivers, made the first time one asks.
    roads: Option<Roads>,
    dice: u32,
    /// Counted: rounds that met a robot, pieces broken off, blinks.
    pub(crate) hits: u32,
    pub(crate) broken: u32,
    pub(crate) blinks: u32,
    /// Pulled out of a seat, blown up, struck by a blade (D-154's addition).
    pub(crate) pulled: u32,
    pub(crate) blown: u32,
    pub(crate) cuts: u32,
}

impl Robots {
    /// The dice (xorshift: the same each run, D-04), −1 to 1.
    fn draw(&mut self) -> f32 {
        let mut x = self.dice.max(0x9e37_79b9);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.dice = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// The robot in vehicle `slot`'s seat, if any.
    pub(crate) fn in_seat(&self, slot: usize) -> Option<usize> {
        self.list
            .iter()
            .position(|r| matches!(r.mount, Mount::Seat { slot: s, .. } if s == slot))
    }

    pub(crate) fn add(&mut self, mount: Mount, role: Role, tick: u64) -> usize {
        self.next_id = self.next_id.wrapping_add(1);
        self.list.push(Robot {
            id: self.next_id,
            mount,
            role,
            present: true,
            left_at: tick,
            hurt: 0.0,
            askew: [0.0; 2],
            hit_at: None,
            look: [0.0; 2],
            look_until: 0,
            next_look: tick + 60,
            steer: 0.0,
            steer_tick: 0,
            arm: 0.0,
            serve_look: None,
            talk: None,
            said: 0,
            chat_at: None,
            ouch_at: None,
            way_at: None,
            blades: Vec::new(),
        });
        self.list.len() - 1
    }
}

/// The models no robot sits in: the Teslas (the owner: "teslas self driving don't need a robot
/// driver": the cybercab, D-148, the roadster, the cyber truck), and the tuk tuk, steered by bars,
/// not a wheel (as the bikes are).
pub(crate) const NO_ROBOT: [&str; 4] = ["cab", "roadster", "cyber", "tuktuk"];

/// Whether a robot sits in vehicle `v` when it drives itself.
pub(crate) fn sits_in(v: &Veh) -> bool {
    v.file.kind != "bike" && !NO_ROBOT.contains(&v.model)
}

/// Where a ray from `p` along `d` (unit) first enters a sphere about `c` of radius `r`: the
/// distance along it, if it does.
fn ray_sphere(p: Vec3, d: Vec3, c: Vec3, r: f32) -> Option<f32> {
    let m = p - c;
    let b = m.dot(d);
    let q = m.length_squared() - r * r;
    if q > 0.0 && b > 0.0 {
        return None;
    }
    let disc = b * b - q;
    if disc < 0.0 {
        return None;
    }
    Some((-b - disc.sqrt()).max(0.0))
}

impl Game {
    /// A robot drives vehicle `slot` whenever nobody is at its wheel (D-154): the one line a
    /// self-driving vehicle's file of code adds where it is made. Again for the same vehicle, the
    /// one it has.
    pub(crate) fn give_robot(&mut self, slot: usize) {
        let Some(v) = self.vehs.get(slot) else {
            return;
        };
        let chassis = v.built.chassis;
        if let Some(i) = self.robots.in_seat(slot) {
            if matches!(self.robots.list[i].mount, Mount::Seat { chassis: c, .. } if c == chassis) {
                return;
            }
            self.robots.list.remove(i);
        }
        let tick = self.tick;
        let i = self
            .robots
            .add(Mount::Seat { slot, chassis }, Role::Driver, tick);
        self.robots.list[i].present = v.driver.is_none();
    }

    /// A delivery (D-154): a robot at vehicle `slot`'s wheel drives it to `to` along the town's
    /// roads and waits there, its engine running (`None`: something else drives it, as the
    /// factory's deliveries are driven, D-149, or it waits where it stands), saying the car is ready to whoever comes near; E on its door and the robot blinks
    /// away, the car the player's.
    pub(crate) fn valet(&mut self, slot: usize, to: Option<Vec3>) {
        let Some(v) = self.vehs.get(slot) else {
            return;
        };
        let chassis = v.built.chassis;
        if let Some(i) = self.robots.in_seat(slot) {
            self.robots.list.remove(i);
        }
        let driver = to.map(|to| {
            if self.robots.roads.is_none() {
                self.robots.roads = Some(Roads::town(&self.city));
            }
            Driver::new(
                Goal::To(to),
                crate::trash::CRUISE,
                crate::trash::KEEP_RIGHT,
                31 + slot as u32,
            )
        });
        // (driven in by its own robot: its engine running; a delivery something else drives, the
        // factory's, D-149, as that leaves it)
        if driver.is_some() {
            let v = &mut self.vehs[slot];
            v.ign.run = ignition::Run::On;
            v.ign.parked = false;
        }
        let tick = self.tick;
        self.robots
            .add(Mount::Seat { slot, chassis }, Role::Valet { driver }, tick);
    }

    /// A robot behind a counter (D-154): its feet at `feet`, facing `facing` (radians about y, 0
    /// facing +z). Its index.
    pub(crate) fn window_robot(&mut self, feet: Vec3, facing: f32) -> usize {
        let tick = self.tick;
        self.robots.add(
            Mount::Fixed {
                eye: feet + Vec3::Y * WINDOW_EYE,
                facing,
            },
            Role::Window,
            tick,
        )
    }

    /// A robot on a machine (D-154; the owner's "crane"): standing on its post on `body`, its eyes
    /// at `eye` in the body's frame, facing `facing` (radians about the body's y). Its index.
    pub(crate) fn robot_on(&mut self, body: BodyId, eye: Vec3, facing: f32) -> usize {
        let tick = self.tick;
        self.robots
            .add(Mount::Body { body, eye, facing }, Role::Operator, tick)
    }

    /// Robot `i`'s frame: its eyes in the world and its turn (x its left, y up, z ahead), if it is
    /// anywhere now.
    pub(crate) fn robot_frame(&self, i: usize) -> Option<(Vec3, Quat)> {
        match self.robots.list.get(i)?.mount {
            Mount::Seat { slot, chassis } => {
                let v = self.vehs.get(slot)?;
                if v.built.chassis != chassis {
                    return None;
                }
                let (p, r) = pose(&self.world, chassis)?;
                Some((p + r * robot_eye(v), r))
            }
            Mount::Fixed { eye, facing } => Some((eye, Quat::from_rotation_y(facing))),
            Mount::Body { body, eye, facing } => {
                let (p, r) = pose(&self.world, body)?;
                Some((p + r * eye, r * Quat::from_rotation_y(facing)))
            }
            Mount::Loose { body } => pose(&self.world, body),
        }
    }

    /// A vehicle's driver out of the way of a player getting in (D-154's addition; the owner:
    /// "maybe you need to pull out the robot to get it out of the car instead of disappearing on e
    /// key"): it is pulled out of the seat, a body of its own (`pull_out`) flung out of the
    /// driver's door onto the road, where it goes haywire and blows itself up. A driver's seat gets
    /// a new robot `BACK_AFTER` s after the player is out again; a delivery's is the player's.
    pub(crate) fn robot_makes_way(&mut self, slot: usize, by: Option<u32>) {
        let Some(i) = self.robots.in_seat(slot) else {
            return;
        };
        if !self.robots.list[i].present {
            return;
        }
        // (a police car's black robot: out a trooper after whoever pulled it out, D-191)
        if matches!(self.robots.list[i].role, Role::Police) {
            self.police_robot_pulled(slot, by);
            return;
        }
        let tick = self.tick;
        let valet = matches!(self.robots.list[i].role, Role::Valet { .. } | Role::Racer);
        let frame = self.robot_frame(i);
        let (hurt, askew) = (self.robots.list[i].hurt, self.robots.list[i].askew);
        if valet {
            println!(
                "play: a delivery's or a racer's robot pulled out, the car taken (slot {slot})"
            );
            self.robots.list.remove(i);
        } else {
            let r = &mut self.robots.list[i];
            r.present = false;
            r.left_at = tick;
            r.talk = None;
        }
        if let Some((eye, rot)) = frame {
            self.pull_out(slot, eye, rot, by, hurt, askew);
            // (a robot driver pulled out provokes the base's robots, D-189)
            if let Some(by) = by {
                self.provoke(by, "pulled a robot driver out", eye);
            }
        }
    }

    /// The robot from vehicle `slot`'s seat (its eyes at `eye`, turned `rot`) as a body of its own:
    /// its head, its torso and its lap as boxes and a ball, `PULLED_KG`, out of the driver's door
    /// (the vehicle's left) and thrown clear of it with the vehicle's own speed, the pull and a
    /// turn; haywire from now.
    fn pull_out(
        &mut self,
        slot: usize,
        eye: Vec3,
        rot: Quat,
        by: Option<u32>,
        hurt: f32,
        askew: [f32; 2],
    ) {
        let side = rot * Vec3::X;
        let at = eye + side * PULL_OUT + Vec3::Y * 0.1;
        let vel = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
            + side * PULL_SPEED
            + Vec3::Y * 1.2;
        let spin = Vec3::new(self.robots.draw(), self.robots.draw(), self.robots.draw()) * 3.0;
        let parts: Vec<(Vec3, Shape)> = [
            (HEAD_AT, Shape::new_sphere(HEAD_R)),
            (
                Vec3::new(0.0, -0.44, -0.13),
                Shape::new_box(oxijolt::Vec3::new(0.2, 0.24, 0.12)),
            ),
            (
                Vec3::new(0.0, -0.79, 0.04),
                Shape::new_box(oxijolt::Vec3::new(0.19, 0.065, 0.21)),
            ),
        ]
        .into_iter()
        .filter_map(|(c, sh)| sh.ok().map(|sh| (c, sh)))
        .collect();
        let children: Vec<oxijolt::CompoundChild> = parts
            .iter()
            .map(|(c, sh)| oxijolt::CompoundChild {
                shape: sh,
                position: (*c).into(),
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            })
            .collect();
        let Ok(shape) = Shape::new_compound(&children) else {
            return;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(rot.into())
                .linear_velocity(vel.into())
                .angular_velocity(spin.into())
                .mass(PULLED_KG)
                .friction(0.7)
                .allow_sleeping(false)
                .motion_quality(MotionQuality::LinearCast),
        ) else {
            return;
        };
        let tick = self.tick;
        let i = self.robots.add(
            Mount::Loose { body },
            Role::Haywire { since: tick, by },
            tick,
        );
        let r = &mut self.robots.list[i];
        (r.hurt, r.askew) = (hurt, askew);
        let id = r.id;
        self.robots.pulled += 1;
        self.event("robot_pulled", at, json!({"robot": id, "by": by}));
        let line = PULLED[self.robots.pulled as usize % PULLED.len()];
        self.robot_says(i, line);
    }

    /// Haywire robot `i` (pulled out at `since`): it twitches (a jolt at a point of it now and
    /// then), says it is failing, and at `HAYWIRE_SECS` blows itself up. Whether it is gone.
    fn robot_haywire(&mut self, i: usize, since: u64, by: Option<u32>) -> bool {
        let tick = self.tick;
        let Mount::Loose { body } = self.robots.list[i].mount else {
            return false;
        };
        let secs = (tick - since) as f32 * DT;
        if secs >= HAYWIRE_SECS {
            self.robot_blows(i, body, by);
            return true;
        }
        // a jolt now and then, harder as it goes, at a point of it off its middle
        if (tick - since) % TWITCH_EVERY == 0 && secs > 0.4 {
            let k = 0.5 + secs / HAYWIRE_SECS;
            let j = Vec3::new(
                self.robots.draw(),
                self.robots.draw().abs(),
                self.robots.draw(),
            );
            let off = Vec3::new(self.robots.draw(), self.robots.draw(), self.robots.draw()) * 0.3;
            if let Some((p, _)) = pose(&self.world, body) {
                if let Ok(mut b) = self.world.body_mut(body) {
                    b.activate();
                }
                gmat::push::push_at(&mut self.world, body, j * TWITCH * k, p + off);
            }
            if let Some((e, _)) = self.robot_frame(i) {
                let id = self.robots.list[i].id;
                self.event("robot_fritz", e, json!({"robot": id}));
            }
        }
        // (its last words, once, a second and a half before)
        if tick - since == ((HAYWIRE_SECS - 1.5) / DT) as u64 {
            let n = self.robots.pulled as usize;
            self.robot_says(i, FAILING[n % FAILING.len()]);
        }
        false
    }

    /// Haywire robot `i` (its body `body`) blows itself up: a small blast by the game's own
    /// (`explode`, `ROBOT_BOOM` m), a few pieces flung, its body gone.
    fn robot_blows(&mut self, i: usize, body: BodyId, by: Option<u32>) {
        let at = self
            .robot_frame(i)
            .map_or(self.body_at(body), |(e, r)| e + r * TORSO[1]);
        let id = self.robots.list[i].id;
        self.robots.list.remove(i);
        let _ = self.world.remove_body(body);
        for _ in 0..BOOM_BITS {
            let d = Vec3::new(self.robots.draw(), self.robots.draw(), self.robots.draw())
                .normalize_or(Vec3::Y);
            let head = self.robots.draw() > 0.0;
            self.robot_bit(at + d * 0.1, -d, head);
        }
        self.robots.blown += 1;
        println!("play: a pulled-out robot blew itself up");
        self.event("robot_boom", at, json!({"robot": id}));
        self.explode(at, ROBOT_BOOM, by, crate::stats::Cause::Other);
    }

    /// A blade's sweep this tick (each of its points from where it was to where it is) by the
    /// player with id `by` through the robots (D-154's addition; the owner: "melee hits should
    /// work like bullets"): each robot it passes through is struck where it first met it, as a
    /// round strikes it, once a stroke.
    pub(crate) fn blade_on_robots(&mut self, by: u32, sweeps: &[(Vec3, Vec3)]) {
        let tick = self.tick;
        let mut hits: Vec<(usize, Vec3, Vec3, bool)> = Vec::new();
        for &(a, b) in sweeps {
            let d = b - a;
            if d.length() < 1e-3 {
                continue;
            }
            if let Some((i, _, at, head)) = self.round_meets_robot(a, d, 0.0, 1.0)
                && !hits.iter().any(|h| h.0 == i)
                && !self.robots.list[i]
                    .blades
                    .iter()
                    .any(|&(p, t)| p == by && tick < t + crate::saber::BLADE_AGAIN)
            {
                hits.push((i, at, d.normalize(), head));
            }
        }
        for h in &hits {
            let r = &mut self.robots.list[h.0];
            r.blades
                .retain(|&(_, t)| tick < t + crate::saber::BLADE_AGAIN);
            r.blades.push((by, tick));
        }
        if !hits.is_empty() {
            self.robots.cuts += hits.len() as u32;
            self.rounds_on_robots(&hits, by);
        }
    }

    /// Robot `i` says `line` (a bubble over its head) and does a silly animation picked from the
    /// dice as it does.
    fn robot_says(&mut self, i: usize, line: &str) {
        let Some((e, r)) = self.robot_frame(i) else {
            return;
        };
        let anim = ((self.robots.draw() + 1.0) * 0.5 * ANIMS as f32).min(ANIMS as f32 - 1.0) as u8;
        let tick = self.tick;
        let rb = &mut self.robots.list[i];
        rb.talk = Some((tick, anim));
        rb.said += 1;
        let id = rb.id;
        self.event(
            "say",
            e + r * HEAD_AT + Vec3::Y * 0.25,
            json!({"text": line, "robot": id}),
        );
    }

    /// Robot `i` says `line` (the robot racing's own lines, D-173).
    pub(crate) fn robot_says_line(&mut self, i: usize, line: &str) {
        self.robot_says(i, line);
        self.robots.list[i].chat_at = Some(self.tick);
    }

    /// Robot `i` says a line from `lines`, the next one round.
    fn robot_says_from(&mut self, i: usize, lines: &[&str]) {
        let n = self.robots.list[i].said as usize;
        self.robot_says(i, lines[n % lines.len()]);
    }

    /// The window's robot says `line` (the drive-through's own lines, D-36).
    pub(crate) fn window_says(&mut self, line: &str) {
        if let Some(i) = self
            .robots
            .list
            .iter()
            .position(|r| matches!(r.role, Role::Window))
        {
            self.robot_says(i, line);
            self.robots.list[i].chat_at = Some(self.tick);
        }
    }

    /// The window's robot's arm out (0 to 1) and its look at the car it serves (rad), for its pose.
    pub(crate) fn window_pose(&mut self, arm: f32, look: Option<f32>) {
        for r in self.robots.list.iter_mut() {
            if matches!(r.role, Role::Window) {
                r.arm = arm;
                r.serve_look = look;
            }
        }
    }

    /// A driver's wheel for the robot in vehicle `slot` to turn (`auto_command`).
    pub(crate) fn robot_steer(&mut self, slot: usize, s: f32) {
        let tick = self.tick;
        if let Some(i) = self.robots.in_seat(slot) {
            let r = &mut self.robots.list[i];
            r.steer = s.clamp(-1.0, 1.0);
            r.steer_tick = tick;
        }
    }

    /// Whether a round from `eye` along `ray` (between its shares `from` and `upto`) meets a robot
    /// shown: the robot, the share, where, and whether at its head.
    pub(crate) fn round_meets_robot(
        &self,
        eye: Vec3,
        ray: Vec3,
        from: f32,
        upto: f32,
    ) -> Option<(usize, f32, Vec3, bool)> {
        let len = ray.length();
        if len <= 0.0 {
            return None;
        }
        let d = ray / len;
        let mut best: Option<(usize, f32, Vec3, bool)> = None;
        for i in 0..self.robots.list.len() {
            if !self.robots.list[i].present {
                continue;
            }
            let Some((e, r)) = self.robot_frame(i) else {
                continue;
            };
            // (a quick look first: nowhere near the line, nothing)
            let mid = e + r * Vec3::new(0.0, -0.3, -0.1);
            let along = (mid - eye).dot(d).clamp(0.0, len);
            if (eye + d * along).distance(mid) > 0.7 {
                continue;
            }
            let parts = std::iter::once((r * HEAD_AT, HEAD_R, true))
                .chain(TORSO.iter().map(|&c| (r * c, TORSO_R, false)));
            for (c, rad, head) in parts {
                if let Some(t) = ray_sphere(eye, d, e + c, rad) {
                    let s = t / len;
                    if s >= from && s <= upto && best.is_none_or(|b| s < b.1) {
                        best = Some((i, s, eye + d * t, head));
                    }
                }
            }
        }
        best
    }

    /// One shot's rounds that met robots (the robot, where, along what, at its head), from the
    /// player with id `by`: sparks, smoke and small pieces, hurt and its head knocked askew.
    pub(crate) fn rounds_on_robots(&mut self, hits: &[(usize, Vec3, Vec3, bool)], by: u32) {
        let tick = self.tick;
        let mut bits_left = BITS_A_SHOT;
        let mut struck: Vec<usize> = Vec::new();
        for &(i, at, dir, head) in hits {
            if i >= self.robots.list.len() {
                continue;
            }
            self.robots.hits += 1;
            let knock = [self.robots.draw() * KNOCK, self.robots.draw() * KNOCK];
            let r = &mut self.robots.list[i];
            r.hurt = (r.hurt + if head { HURT_HEAD } else { HURT_BODY }).min(1.0);
            if head {
                r.askew[0] = (r.askew[0] + knock[0]).clamp(-ASKEW_MOST, ASKEW_MOST);
                r.askew[1] = (r.askew[1] + knock[1]).clamp(-ASKEW_MOST, ASKEW_MOST);
            }
            r.hit_at = Some(tick);
            let (id, hurt) = (r.id, r.hurt);
            self.event(
                "robot_hit",
                at,
                json!({"robot": id, "by": by, "head": head, "hurt": (hurt * 100.0).round() / 100.0,
                       "d": [dir.x, dir.y, dir.z]}),
            );
            let n = BITS_A_ROUND[0]
                + ((self.robots.draw() + 1.0)
                    * 0.5
                    * (BITS_A_ROUND[1] - BITS_A_ROUND[0] + 1) as f32) as u32;
            for _ in 0..n.min(bits_left) {
                self.robot_bit(at, dir, head);
                bits_left -= 1;
            }
            if !struck.contains(&i) {
                struck.push(i);
            }
            // (a police car's black robot struck: an attack on the robots, D-189's provocation,
            // anywhere, D-191)
            if matches!(self.robots.list[i].role, Role::Police) {
                self.provoke(by, "struck a police robot", at);
            }
        }
        for i in struck {
            let r = &self.robots.list[i];
            if r.ouch_at
                .is_none_or(|t| (tick - t) as f32 * DT >= OUCH_EVERY)
            {
                self.robots.list[i].ouch_at = Some(tick);
                self.robot_says_from(i, &OUCH);
            }
        }
    }

    /// A small piece broken off a robot where a round struck it: a real body, flung back off the
    /// strike and up, spinning; it fades after `BIT_SECS` s.
    fn robot_bit(&mut self, at: Vec3, dir: Vec3, head: bool) {
        if self.robots.bits.len() >= BITS_MOST {
            return;
        }
        let k = (self.robots.draw() + 1.0) * 0.5;
        let half = BIT_HALF[0] + (BIT_HALF[1] - BIT_HALF[0]) * k;
        let dims = [half, half * 0.6, half * 0.8];
        let side = Vec3::new(self.robots.draw(), 0.0, self.robots.draw());
        let vel = -dir * 1.5 + side * 1.8 + Vec3::Y * (1.5 + k * 1.5);
        let spin = Vec3::new(
            self.robots.draw() * 20.0,
            self.robots.draw() * 20.0,
            self.robots.draw() * 20.0,
        );
        // (a piece of its face, its chrome, or its jacket)
        let colour = match (head, (k * 3.0) as u32) {
            (true, 0) => "#e8914f",
            (true, 1) => "#efce62",
            (_, 0) | (_, 1) => "#b9bec7",
            _ => "#262c44",
        };
        let Ok(shape) = Shape::new_box(oxijolt::Vec3::from(dims)) else {
            return;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at - dir * 0.05))
                .linear_velocity(vel.into())
                .angular_velocity(spin.into())
                .mass(BIT_MASS)
                .friction(0.6)
                .motion_quality(MotionQuality::LinearCast),
        ) else {
            return;
        };
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "box",
                dims,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"hex": colour}),
            }],
        );
        self.objs[obj].mat = "metal";
        self.robots.broken += 1;
        self.robots.bits.push(Bit {
            obj,
            fades: self.tick + (BIT_SECS / DT).round() as u64,
            faded: false,
        });
    }

    /// Each tick (before the vehicles are driven): the deliveries' drivers, who sits where, who
    /// each looks at and what each says, healing, and the pieces fading and gone.
    pub(crate) fn robots_tick(&mut self) {
        let tick = self.tick;
        // (a robot whose vehicle is gone from its slot goes with it, or whose machine is gone)
        let vehs = &self.vehs;
        let world = &self.world;
        self.robots.list.retain(|r| match r.mount {
            Mount::Seat { slot, chassis } => {
                vehs.get(slot).is_some_and(|v| v.built.chassis == chassis)
            }
            Mount::Fixed { .. } => true,
            Mount::Body { body, .. } | Mount::Loose { body } => world.body(body).is_ok(),
        });
        let spots: Vec<(u32, Vec3)> = (0..self.players.len())
            .filter(|&k| !matches!(self.players[k].mode, Mode::Dead { .. }))
            .filter_map(|k| {
                let lift = if self.players[k].character.is_some() {
                    1.5
                } else {
                    1.2
                };
                self.player_spot(k)
                    .map(|p| (self.players[k].id, p + Vec3::Y * lift))
            })
            .collect();
        // (someone at a wheel a robot sat at: it makes way, a valet for good)
        let manned: Vec<usize> = self
            .robots
            .list
            .iter()
            .filter(|r| r.present)
            .filter_map(|r| match r.mount {
                Mount::Seat { slot, .. } if self.vehs[slot].driver.is_some() => Some(slot),
                _ => None,
            })
            .collect();
        for slot in manned {
            let by = self.vehs[slot].driver;
            self.robot_makes_way(slot, by);
        }
        // (the pulled-out ones twitching, and blowing up: from the end, as one goes)
        let mut i = self.robots.list.len();
        while i > 0 {
            i -= 1;
            if let Role::Haywire { since, by } = self.robots.list[i].role {
                self.robot_haywire(i, since, by);
            }
        }
        for i in 0..self.robots.list.len() {
            // who sits where
            if let Mount::Seat { slot, .. } = self.robots.list[i].mount {
                let manned = self.vehs[slot].driver.is_some();
                // (away while anyone is at the wheel: its time back counts from when they are out)
                if manned {
                    self.robots.list[i].left_at = tick;
                }
                let r = &self.robots.list[i];
                if !manned
                    && !r.present
                    && matches!(r.role, Role::Driver)
                    && (tick - r.left_at) as f32 * DT >= BACK_AFTER
                {
                    self.robots.list[i].present = true;
                    self.robots.blinks += 1;
                    let id = self.robots.list[i].id;
                    if let Some((e, rot)) = self.robot_frame(i) {
                        self.event(
                            "robot_blink",
                            e + rot * HEAD_AT,
                            json!({"robot": id, "out": false}),
                        );
                    }
                }
                // a delivery driven to its place
                let present = self.robots.list[i].present;
                let driver = match &mut self.robots.list[i].role {
                    Role::Valet { driver, .. } if present => driver.take(),
                    _ => None,
                };
                if let Some(mut d) = driver {
                    let roads = self.robots.roads.take().unwrap_or_default();
                    let c = self.auto_drive(slot, &mut d, &roads);
                    self.robots.roads = Some(roads);
                    self.auto_command(slot, c);
                    if let Role::Valet { driver, .. } = &mut self.robots.list[i].role {
                        *driver = Some(d);
                    }
                }
            }
            if !self.robots.list[i].present {
                continue;
            }
            self.robot_heals(i);
            if matches!(self.robots.list[i].role, Role::Haywire { .. }) {
                continue;
            }
            self.robot_looks(i, &spots);
            self.robot_chats(i, &spots);
        }
        // the pieces broken off: faded, then gone
        let mut gone = Vec::new();
        for (n, b) in self.robots.bits.iter_mut().enumerate() {
            if !b.faded && tick >= b.fades {
                b.faded = true;
                let obj = b.obj;
                self.events
                    .push(json!({"k": "fade", "at": [0.0, 0.0, 0.0], "objs": [obj],
                                        "secs": BIT_FADE, "left": BIT_FADE}));
            } else if b.faded && tick >= b.fades + (BIT_FADE / DT).round() as u64 {
                gone.push(n);
            }
        }
        for n in gone.into_iter().rev() {
            let b = self.robots.bits.remove(n);
            self.remove_obj(b.obj);
        }
    }

    /// Robot `i` heals: `HEAL_WAIT` s after the last hit its hurt and its head's tilt go back at
    /// a steady rate (whole from the worst in `HEAL_SECS` s); whole again, it says so.
    fn robot_heals(&mut self, i: usize) {
        let tick = self.tick;
        let r = &mut self.robots.list[i];
        let Some(hit) = r.hit_at else {
            return;
        };
        if ((tick - hit) as f32 * DT) < HEAL_WAIT {
            return;
        }
        r.hurt = (r.hurt - DT / HEAL_SECS).max(0.0);
        let step = ASKEW_MOST * DT / HEAL_SECS;
        for a in r.askew.iter_mut() {
            *a = if a.abs() <= step {
                0.0
            } else {
                *a - step * a.signum()
            };
        }
        if r.hurt == 0.0 && r.askew == [0.0; 2] {
            r.hit_at = None;
            let secs = (tick - hit) as f32 * DT;
            println!("play: a robot healed, whole {secs:.2} s after its last hit");
            let id = r.id;
            if let Some((e, rot)) = self.robot_frame(i) {
                self.event(
                    "robot_healed",
                    e + rot * HEAD_AT,
                    json!({"robot": id, "secs": secs}),
                );
            }
            self.robot_says_from(i, &HEALED);
        }
    }

    /// Robot `i` looks about: now and then at the nearest player within `LOOK_NEAR` m for a
    /// moment, else ahead; a window's at the car it serves.
    fn robot_looks(&mut self, i: usize, spots: &[(u32, Vec3)]) {
        let tick = self.tick;
        let Some((e, rot)) = self.robot_frame(i) else {
            return;
        };
        if let Some(l) = self.robots.list[i].serve_look {
            self.robots.list[i].look = [l, -0.1];
            return;
        }
        let talking = self.robots.list[i]
            .talk
            .is_some_and(|(t, _)| ((tick - t) as f32 * DT) < TALK_SECS);
        if tick < self.robots.list[i].next_look && !talking {
            if tick >= self.robots.list[i].look_until {
                self.robots.list[i].look = [0.0, 0.0];
            }
            return;
        }
        let near = spots
            .iter()
            .map(|&(_, p)| p)
            .filter(|p| p.distance(e) < LOOK_NEAR)
            .min_by(|a, b| a.distance(e).total_cmp(&b.distance(e)));
        let roll = self.robots.draw();
        let hold = 1.5 + (self.robots.draw() + 1.0) * 0.75;
        let again = 2.0 + (self.robots.draw() + 1.0) * 1.5;
        let r = &mut self.robots.list[i];
        r.next_look = tick + (again / DT) as u64;
        r.look_until = tick + (hold / DT) as u64;
        r.look = match near {
            Some(p) if roll > -0.4 || talking => {
                let l = rot.inverse() * (p - e);
                let yaw = l.x.atan2(l.z).clamp(-YAW_MOST, YAW_MOST);
                let pitch =
                    l.y.atan2(l.with_y(0.0).length())
                        .clamp(-PITCH_MOST, PITCH_MOST);
                [yaw, pitch]
            }
            // (no one near: a glance aside now and then)
            _ => [roll * 0.4, 0.0],
        };
    }

    /// Robot `i` chatters: a line to a player near now and then (a delivery says the car is
    /// ready, a window welcomes), and a cheeky one with a honk at a player in its way.
    fn robot_chats(&mut self, i: usize, spots: &[(u32, Vec3)]) {
        let tick = self.tick;
        // (the black robots say nothing, D-191)
        if matches!(self.robots.list[i].role, Role::Police) {
            return;
        }
        let Some((e, _)) = self.robot_frame(i) else {
            return;
        };
        let since = |t: Option<u64>| t.map_or(f32::MAX, |t| (tick - t) as f32 * DT);
        let r = &self.robots.list[i];
        let busy = r
            .talk
            .is_some_and(|(t, _)| ((tick - t) as f32 * DT) < TALK_SECS);
        if busy {
            return;
        }
        // a player on foot in its way on the road, the vehicle moving: a honk and a cheeky line
        // (it drives on: the owner's self-driving vehicles go through players, D-148)
        if let Mount::Seat { slot, chassis } = r.mount
            && since(r.way_at) >= WAY_EVERY
            && self.player_in_way(slot, chassis)
        {
            self.robots.list[i].way_at = Some(tick);
            self.robots.list[i].chat_at = Some(tick);
            let id = self.robots.list[i].id;
            self.event("robot_honk", e, json!({"robot": id}));
            self.robot_says_from(i, &IN_WAY);
            return;
        }
        let r = &self.robots.list[i];
        let near = spots.iter().any(|&(_, p)| p.distance(e) < CHAT_NEAR);
        if !near || since(r.chat_at) < CHAT_EVERY {
            return;
        }
        // (a delivery on its way says so; stopped, that the car is ready)
        let moving = match r.mount {
            Mount::Seat { chassis, .. } => self
                .world
                .body(chassis)
                .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() > 0.5),
            Mount::Fixed { .. } | Mount::Body { .. } => false,
            Mount::Loose { .. } => true,
        };
        let lines: &[&str] = match &r.role {
            Role::Valet { .. } if moving => &ON_WAY,
            Role::Valet { .. } => &READY,
            Role::Window => &WINDOW,
            Role::Operator => &OPERATOR,
            Role::Driver | Role::Haywire { .. } => &CHAT,
            Role::Racer => &RACER,
            Role::Police => return,
        };
        self.robots.list[i].chat_at = Some(tick);
        self.robot_says_from(i, lines);
    }

    /// Whether a player on foot stands in vehicle `slot`'s way as it drives: ahead of its nose
    /// within `WAY_AHEAD` m, no further to the side than its half width and `WAY_SIDE` m, it
    /// moving forward faster than 2 m/s.
    fn player_in_way(&self, slot: usize, chassis: BodyId) -> bool {
        let Some((p, r)) = pose(&self.world, chassis) else {
            return false;
        };
        let fwd = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let speed = self
            .world
            .body(chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(fwd));
        if speed < 2.0 {
            return false;
        }
        let (lo, hi) = self.vehs[slot].bounds;
        let half = (hi.x - lo.x) / 2.0 + WAY_SIDE;
        let side = Vec3::new(fwd.z, 0.0, -fwd.x);
        self.players.iter().any(|q| {
            let Some(at) = q
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
            else {
                return false;
            };
            let rel = (at - p).with_y(0.0);
            let along = rel.dot(fwd) - hi.z;
            along > 0.0 && along < WAY_AHEAD && rel.dot(side).abs() < half
        })
    }

    /// Each robot shown, for the page (after the lasers' length, the snapshot's last): its id
    /// (u16), where (0 and a vehicle's slot as u16, or 1 and its eyes and heading as four f32),
    /// the wheel's turn, its look's yaw and pitch (i8s), its hurt (u8), its head's roll and pitch
    /// (i8s), a window's arm (u8), the ticks since it began talking (u8, 255 not talking) and the
    /// animation; its length last.
    pub(crate) fn robots_sent(&self) -> Vec<u8> {
        let tick = self.tick;
        let q8 = |x: f32, most: f32| ((x / most).clamp(-1.0, 1.0) * 127.0).round() as i8 as u8;
        let mut rows: Vec<u8> = Vec::new();
        let mut n = 0u8;
        for r in self.robots.list.iter().filter(|r| r.present) {
            if n == 255 {
                break;
            }
            match r.mount {
                Mount::Seat { slot, chassis } => {
                    // (a black robot at a police car's wheel is drawn as its own body, seated,
                    // `police_pose`, D-191's addition)
                    if self.world.body(chassis).is_err() || matches!(r.role, Role::Police) {
                        continue;
                    }
                    rows.extend(r.id.to_le_bytes());
                    // (a black robot at a police car's wheel is drawn as one, 3, D-191)
                    rows.push(if matches!(r.role, Role::Police) { 3 } else { 0 });
                    rows.extend((slot as u16).to_le_bytes());
                }
                Mount::Fixed { eye, facing } => {
                    rows.extend(r.id.to_le_bytes());
                    rows.push(1);
                    for f in [eye.x, eye.y, eye.z, facing] {
                        rows.extend(f.to_le_bytes());
                    }
                }
                // (on a machine: as one behind a counter, where the machine has it now)
                // (pulled out, D-154's addition: where its body is and how it lies, 2 and seven f32)
                Mount::Loose { body } => {
                    let Some((p, q)) = pose(&self.world, body) else {
                        continue;
                    };
                    rows.extend(r.id.to_le_bytes());
                    rows.push(2);
                    for f in [p.x, p.y, p.z, q.x, q.y, q.z, q.w] {
                        rows.extend(f.to_le_bytes());
                    }
                }
                Mount::Body { body, eye, facing } => {
                    let Some((p, q)) = pose(&self.world, body) else {
                        continue;
                    };
                    let at = p + q * eye;
                    let ahead = q * Quat::from_rotation_y(facing) * Vec3::Z;
                    rows.extend(r.id.to_le_bytes());
                    rows.push(1);
                    for f in [at.x, at.y, at.z, ahead.x.atan2(ahead.z)] {
                        rows.extend(f.to_le_bytes());
                    }
                }
            }
            let steer = if tick.saturating_sub(r.steer_tick) <= 2 {
                r.steer
            } else {
                0.0
            };
            rows.push(q8(steer, 1.0));
            rows.push(q8(r.look[0], YAW_MOST));
            rows.push(q8(r.look[1], PITCH_MOST));
            rows.push((r.hurt.clamp(0.0, 1.0) * 255.0).round() as u8);
            rows.push(q8(r.askew[0], ASKEW_MOST));
            rows.push(q8(r.askew[1], ASKEW_MOST));
            rows.push((r.arm.clamp(0.0, 1.0) * 255.0).round() as u8);
            let (talk, anim) = match (&r.role, r.talk) {
                // (haywire: the ticks/2 since it was pulled out and the page's `HAYWIRE` animation)
                (Role::Haywire { since, .. }, _) => (((tick - since) / 2).min(254) as u8, HAYWIRE),
                (_, Some((t, a))) if ((tick - t) as f32 * DT) < TALK_SECS => {
                    (((tick - t) / 2).min(254) as u8, a)
                }
                _ => (255, 0),
            };
            rows.push(talk);
            rows.push(anim);
            n += 1;
        }
        let mut out = vec![n];
        out.extend(rows);
        let len = out.len() as u16;
        out.extend(len.to_le_bytes());
        out
    }
}

impl Game {
    /// For pictures (D-154): `PLAY_VALET_DEMO=model,x,z,heading,to_x,to_z[,secs]` sets a vehicle
    /// down at (x, z) facing `heading` (degrees) `secs` s in (3 by default) and hands it to a
    /// delivery's robot, which drives it to (to_x, to_z) and waits.
    pub(crate) fn valet_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<(&'static str, [f32; 6])>> =
            std::sync::OnceLock::new();
        let Some((model, [x, z, heading, tx, tz, secs])) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_VALET_DEMO").ok()?;
            let parts: Vec<&str> = v.split(',').map(str::trim).collect();
            let model = shop::SHOP_MODELS
                .iter()
                .map(|m| m.0)
                .find(|&m| Some(&m) == parts.first())?;
            let f: Vec<f32> = parts[1..].iter().filter_map(|s| s.parse().ok()).collect();
            match f[..] {
                [x, z, h, tx, tz] => Some((model, [x, z, h, tx, tz, 3.0])),
                [x, z, h, tx, tz, s] => Some((model, [x, z, h, tx, tz, s])),
                _ => {
                    eprintln!(
                        "play: PLAY_VALET_DEMO is model,x,z,heading,to_x,to_z[,secs], not {v:?}"
                    );
                    None
                }
            }
        }) else {
            return;
        };
        if self.tick != (secs / DT).round() as u64 {
            return;
        }
        let made = (|| -> Result<usize, Box<dyn std::error::Error>> {
            let mut file = vehicle::load(&self.root.join(vehicle::model_path(model)))
                .map_err(|e| e.join("; "))?;
            tune(&mut file);
            let floor = self.floor_at(x, z, 3.0);
            let slot = self.vehs.len();
            self.spawn_vehicle(
                model,
                file,
                slot as u32 + 1,
                Vec3::new(x, floor, z),
                heading,
                false,
                crate::fastcars::paint_of(model),
            )
        })();
        match made {
            Ok(slot) => {
                self.valet(slot, Some(Vec3::new(tx, 0.0, tz)));
                println!(
                    "play: a delivery ({model}) on its way to ({tx:.0}, {tz:.0}), slot {slot}"
                );
            }
            Err(e) => eprintln!("play: PLAY_VALET_DEMO: {e}"),
        }
    }

    /// For pictures (D-154): `PLAY_ROBOT_SHOOT=start,every,count[,robot]` has the first player
    /// fire a pistol at a robot's head from where they stand, by the
    /// gun's own path (the glass it passes breaks), `count` times `every` s from `start` s.
    pub(crate) fn robot_shoot_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<[f32; 4]>> = std::sync::OnceLock::new();
        let Some([start, every, count, which]) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_ROBOT_SHOOT").ok()?;
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            match f[..] {
                [s, e, n] => Some([s, e, n, 0.0]),
                [s, e, n, r] => Some([s, e, n, r]),
                _ => {
                    eprintln!("play: PLAY_ROBOT_SHOOT is start,every,count[,robot], not {v:?}");
                    None
                }
            }
        }) else {
            return;
        };
        let (s, e) = (
            (start / DT).round() as u64,
            ((every / DT).round() as u64).max(1),
        );
        if self.tick < s || (self.tick - s) % e != 0 || (self.tick - s) / e >= count as u64 {
            return;
        }
        let n = (self.tick - s) / e;
        let i = which as usize;
        if self.players.is_empty() || i >= self.robots.list.len() {
            return;
        }
        let (Some(eye), Some((at, rot))) = (self.hand_eye(0), self.robot_frame(i)) else {
            return;
        };
        // (at its head, a little about it each time: through a side window its torso is behind the
        // door's steel)
        let aim = HEAD_AT + Vec3::new(0.0, [0.0, -0.05, 0.03, -0.02][n as usize % 4], 0.0);
        let dir = (at + rot * aim - eye).normalize_or_zero();
        self.players[0].input.aim = true;
        self.fire(0, eye, dir, guns::Gun::pistol());
    }
}

/// Where a snapshot's sections before the robots' end (the robots' section is its last but the
/// flats' and what the players wear, D-154, D-165, D-174): the tests that read the sections back
/// from the end start here.
#[cfg(test)]
pub(crate) fn before_robots(snap: &[u8]) -> usize {
    let back = |n: usize| n - 2 - u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize;
    back(back(crate::guns::before_wears(snap)))
}

/// Where a robot's eyes are in vehicle `v`'s chassis frame: a driver's (the seat body's place on
/// the file's `seat_l`, and `seats::eye_on_seat`), the page's `DASH` eye.
pub(crate) fn robot_eye(v: &Veh) -> Vec3 {
    let seat = v
        .file
        .panels
        .iter()
        .find(|p| p.id == "seat_l")
        .map(|p| Vec3::from(p.at) + Vec3::Y * (p.size[1] / 2.0 + DRIVER_HALF[1]))
        .unwrap_or(Vec3::from(SEAT));
    seat + seats::eye_on_seat(v.model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_a_sphere_where_it_enters() {
        let t = ray_sphere(Vec3::ZERO, Vec3::Z, Vec3::new(0.0, 0.0, 5.0), 1.0);
        assert!(t.is_some_and(|t| (t - 4.0).abs() < 1e-5), "{t:?}");
        assert!(ray_sphere(Vec3::ZERO, Vec3::Z, Vec3::new(2.0, 0.0, 5.0), 1.0).is_none());
        assert!(ray_sphere(Vec3::ZERO, Vec3::Z, Vec3::new(0.0, 0.0, -5.0), 1.0).is_none());
    }
}
