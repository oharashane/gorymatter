//! The black robots' attack helicopter (D-205; the owner, 2026-11-14: "a black attack helicopter
//! with dual chain guns", D-191's "later stage"; 2026-11-23, on the queue: "proceed with the rest").
//! Its body and its flight are `vehicles/gunship.toml` and `gmat::heli`, as the helicopter's are
//! (D-134): a rigid body lifted by its rotor's thrust along its disc, turned by its tail rotor,
//! dragged by the air, its rotor a body spun on a hinge by its engine. Behind the world's
//! `gunship` setting, on since the owner saw its films ("attack helicopter great", 2026-11-26);
//! `PLAY_GUNSHIP=1` makes it whatever the setting; a test's game makes it only if it sets
//! `g.gunship.on` (and `g.base.on`).
//!
//! - **Where it lives**: on its pad in the base's north yard (`city::base::HELIPAD`), made at the
//!   end of the first step after the robots' traffic, the last bodies of all (`make_gunship`); off,
//!   its hand brake on, asleep in Jolt (D-168) until it is used. Its two robots sit in it, drawn as
//!   the base robots' own body (D-191's `police_pose`, D-192's rule): the gunner in front, the pilot
//!   behind.
//! - **When it flies** (`Job`): only while anyone is targeted for termination (D-189's `doom`, the
//!   top of the robots' ladder; the owner, 2026-11-27: "super deadly, only used at the max"; a long
//!   chase no longer brings it up), its engine is started and it lifts off to hunt them: the robots know where everyone is (D-177's second
//!   addition). After `SORTIE` s in the air, or `LOST_FOR` s with nobody to hunt, it flies home and
//!   lands on its pad; it may go again after `TURNAROUND` s there.
//! - **Flown by its pilot through the controls** (`gunship_keys`): the same keys a player's hands
//!   give the helicopter's assist (D-134's `Pilot`: W and S a climb asked, the mouse a tilt asked,
//!   A and D a turn asked), worked out each tick from where it wants to be, never a push of its own:
//!   a speed toward its goal that it can stop from (`BRAKE`), the tilt that speeds it there, its
//!   nose at its target or along its way, its height over the roofs ahead by `CLEAR`.
//! - **Hunting**: it holds off at `STANDOFF` m across and `ABOVE` m over its target's ground (and
//!   `CLEAR` over every roof near), at the place on that ring nearest it from which its target can be
//!   seen (nothing static between: `Game::clear_line`); with none, it waits at the nearest. Seeing
//!   its target keeps them wanted (D-189's minute starts again).
//! - **The guns** (`gunship_guns`): two chain guns side by side in a chin turret, turned by its
//!   gunner at `SLEW` within its stops, each firing the rifle's round (7.62×51 mm, 850 m/s, D-198's
//!   flying rounds) at `RPM` a gun, a gun at a time, `SPREAD` either way off the barrel; only at
//!   someone targeted for termination, seen for `LOCK` s, within `RANGE`, the turret on the lead within `ON_AIM`; in bursts of
//!   `BURST` s and `PAUSE` s between. What its rounds do is what the rifle's do.
//! - **Hurt** (`gunship_struck`): its armour takes rounds anywhere but four places, each with what
//!   it takes in the rounds of D-30's count (a rifle round 3, a pistol round 1): its fuel cell under
//!   its belly (`FUEL_TAKES`, one rifle round: its engines stop, its fuel gushes out alight and its
//!   engine bay burns; the owner, 2026-11-27: "only one rifle shot should bring it down, but it
//!   should be only the fuel part"), its engines
//!   (`ENGINE_TAKES`: they stop and catch fire, its rotor runs down and it falls), its tail rotor
//!   (`TAIL_TAKES`: torn off, nothing holds its nose against the rotor's torque and it spins) and its
//!   tail boom (`BOOM_TAKES`: torn off with the tail rotor, the fin and the stabiliser). Shooting it
//!   is an attack on the robots (D-191's Q185); bringing it down kills its robots: termination.
//! - **Crashes** are what its physics does with it: blades that strike snap by their metal (D-134),
//!   the welds its file gives, a crash's fire (D-188). Wrecked (no rotor, its engines dead on the
//!   ground, or a wreck by D-130's rule), its robots stay dead in their seats; a fresh one stands on
//!   the pad `AGAIN` s later, out of every player's sight.
//! - **Stolen** (`gunship_taken`): landed, a player who gets into its pilot's seat by its door (E,
//!   D-172) takes it; its two robots are thrown out on foot after them (an attack: they are wanted).
//!   Flown as the helicopter is (W, S, the mouse, A, D), its guns on the left button along its nose.
//!   Left `LEFT_FOR` s, a fresh one comes home to the pad as the helicopter does.

use super::*;
use crate::base::{Brain, Duty, Task};
use gmat::heli::Keys;

/// The model's name, as its file and the game call it.
pub(crate) const MODEL: &str = "gunship";
/// Its paint: black, the base's bikes' near-black (D-189) a shade bluer.
pub(crate) const PAINT: &str = "#16171a";

/// In the air this long, it goes home (s); with nobody to hunt this long, home too.
pub(crate) const SORTIE: f32 = 300.0;
pub(crate) const LOST_FOR: f32 = 20.0;
/// On the pad this long after a landing before it may go again (s).
pub(crate) const TURNAROUND: f32 = 60.0;
/// Its hunting place: this far across from its target and this high over its target's ground
/// (m); over every roof near it and ahead by `CLEAR`; its height going anywhere else over the
/// ground under it (`CRUISE`).
pub(crate) const STANDOFF: f32 = 90.0;
pub(crate) const ABOVE: f32 = 35.0;
pub(crate) const CLEAR: f32 = 15.0;
pub(crate) const CRUISE: f32 = 45.0;
/// Its rays down for roofs start this high (m): over the world's edge's unseen fence, so that is
/// seen too; a place whose top is over `OUT_OF_WORLD` is past the edge, never a place to hunt from.
const LOOK_FROM: f32 = 150.0;
const OUT_OF_WORLD: f32 = 90.0;
/// How far beside its way it looks for roofs (m): past its rotor's tips.
const SIDE_LOOK: f32 = 8.0;
/// How far under their chest a shot must also see them (m): their middle.
const SHOT_LOW: f32 = 0.5;
/// How far its robots see (m).
pub(crate) const SIGHT: f32 = 400.0;
/// The places round the ring it looks from, and how often it looks again (ticks).
const RING: usize = 16;
const LOOK_EVERY: u64 = 20;
/// Its pilot's asks of the assist: the most tilt (degrees) and climb (m/s); the speed it flies
/// at most (m/s) and the slowing it plans on (m/s²); the gain from a speed lacking to a lean (1/s).
pub(crate) const TILT_MOST: f32 = 25.0;
pub(crate) const CLIMB_ASK: f32 = 8.0;
pub(crate) const TOP: f32 = 60.0;
pub(crate) const BRAKE: f32 = 2.5;
const K_POS: f32 = 0.35;
/// The climb asked for each metre under the height it wants (1/s).
const K_CLIMB: f32 = 0.3;
const K_VEL: f32 = 0.5;
/// Its nose: the turn asked for each radian off the heading it wants (rad/s, the assist's most
/// 45 degrees a second).
const K_TURN: f32 = 1.6;
/// Lifted off this high over the pad before it goes anywhere (m).
const LIFT: f32 = 12.0;
/// The chain guns: rounds a minute each, how far a round may land off the barrel's line (rad,
/// each way), the turret's turn (rad/s) and stops (yaw either way, pitch down and up, rad), how
/// near the lead it must be to fire (rad), how long its target must be seen first (s), how far it
/// fires (m), its bursts and the pauses between (s).
pub(crate) const RPM: f32 = 600.0;
pub(crate) const SPREAD: f32 = 0.004;
pub(crate) const SLEW: f32 = 1.6;
pub(crate) const YAW_STOP: f32 = 1.92;
pub(crate) const PITCH_STOPS: [f32; 2] = [-1.05, 0.21];
pub(crate) const ON_AIM: f32 = 0.03;
pub(crate) const LOCK: f32 = 1.0;
pub(crate) const RANGE: f32 = 300.0;
pub(crate) const BURST: f32 = 1.5;
pub(crate) const PAUSE: f32 = 2.5;
/// A player's trigger held this long overheats them; this long to cool (s).
const HOT_AFTER: f32 = 3.0;
const COOL: f32 = 2.0;
/// The turret's pivot in the chassis's frame, its two guns either side of it and their muzzles
/// along them (m), and the turret's rest (yaw, pitch) flown by a player.
const PIVOT: Vec3 = Vec3::new(0.0, -0.33, 2.5);
const GUN_SIDE: f32 = 0.17;
const MUZZLE: f32 = 1.3;
const REST: [f32; 2] = [0.0, -0.04];
/// What its four weak places take, in rounds of D-30's count (a rifle round 3, a pistol round 1):
/// its engines (a round anywhere in its armour, the cockpit's glass among it, counts `ARMOUR` of
/// itself toward them: they are behind it), its tail rotor, its tail boom, its fuel cell (one
/// rifle round, the owner's word of 2026-11-27).
pub(crate) const ENGINE_TAKES: f32 = 30.0;
pub(crate) const TAIL_TAKES: f32 = 9.0;
pub(crate) const BOOM_TAKES: f32 = 36.0;
pub(crate) const FUEL_TAKES: f32 = 3.0;
/// Its engine bay's share alight when its fuel is shot (an engine shot out lights 0.3).
const FUEL_FIRE: f32 = 0.6;
pub(crate) const ARMOUR: f32 = 0.5;
/// A fresh one stands on the pad this long after it was wrecked (s); one a player left, this long
/// after (s); nobody within this of the pad, and none in sight within `SEEN_FAR` (m).
pub(crate) const AGAIN: f32 = 180.0;
pub(crate) const LEFT_FOR: f32 = 60.0;
const PAD_CLEAR: f32 = 30.0;
const SEEN_FAR: f32 = 120.0;
/// Whoever hit it within this (s) brought it down.
const BLAME: f32 = 30.0;

/// What it is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Job {
    /// On its pad, off (since the tick it landed, for its turnaround; none, never flown).
    Parked { since: Option<u64> },
    /// After player `who`: firing on them (targeted), or only shadowing them (a test's `forced`).
    Hunt { who: u32, fire: bool },
    /// Home to its pad and down on it.
    Home,
    /// A player has it.
    Stolen,
    /// Wrecked.
    Down,
}

/// The attack helicopter.
pub(crate) struct Ship {
    pub(crate) slot: usize,
    pub(crate) chassis: BodyId,
    pub(crate) job: Job,
    /// Its robots aboard, drawn (`shown`: the pilot's parts, then the gunner's).
    pub(crate) crew: bool,
    pub(crate) shown: Vec<usize>,
    /// The turret and its guns drawn (the ring, the left gun, the right gun).
    pub(crate) guns: Vec<usize>,
    /// The turret's aim against the nose (yaw left, pitch up; rad).
    pub(crate) aim: [f32; 2],
    /// This tick's keys from its pilot, for the assist.
    pub(crate) keys: Keys,
    /// Its bursts: firing since the tick, quiet until the tick, rounds due, the next gun.
    burst_from: Option<u64>,
    quiet_until: u64,
    due: f32,
    next_gun: usize,
    /// Its target seen since the tick; last seen.
    pub(crate) seen_since: Option<u64>,
    pub(crate) seen_at: u64,
    /// Both guns see their chest and their middle this tick; where its gunner aims (the lead).
    clear_shot: bool,
    lead: Option<Vec3>,
    /// Up since the tick; with nobody to hunt since the tick.
    pub(crate) up_since: u64,
    idle_since: Option<u64>,
    /// Its hunting place and when it was chosen; its goal's height over the roofs, and when.
    pub(crate) post: Option<(Vec3, bool)>,
    post_at: u64,
    floor_ahead: (f32, u64),
    /// What its four weak places have taken (D-30's count): its engines, its tail rotor, its boom,
    /// its fuel cell.
    pub(crate) taken: [f32; 4],
    pub(crate) engines_dead: bool,
    /// Its fuel cell shot through.
    pub(crate) fuel_out: bool,
    /// Who hit it last, and when (a round, a blow).
    pub(crate) hit_by: Option<(u32, u64)>,
    /// A player's trigger: held since the tick, overheated until the tick.
    held_since: Option<u64>,
    hot_until: u64,
    /// Left by a player since the tick.
    left_since: Option<u64>,
}

/// What the game keeps of it.
#[derive(Default)]
pub(crate) struct Gunships {
    /// Whether the game makes it (the world's `gunship` setting, or `PLAY_GUNSHIP`; a test's game
    /// if it sets this before its first step).
    pub(crate) on: bool,
    pub(crate) made: bool,
    pub(crate) ship: Option<Ship>,
    /// Gone (wrecked, or left by whoever took it) since the tick: a fresh one later.
    pub(crate) gone: Option<u64>,
    /// Its shots' numbers lately, for what they struck (`gunship_landed`).
    shots: std::collections::VecDeque<u32>,
    /// Counted, for the measures: rounds fired, rounds that met a player, rounds that met a
    /// vehicle; sorties flown; times brought down.
    pub(crate) fired: u32,
    pub(crate) on_players: u32,
    pub(crate) on_vehicles: u32,
    pub(crate) sorties: u32,
    pub(crate) downed: u32,
    /// What happened (the tick, what), for the tests and the log.
    pub(crate) log: Vec<(u64, String)>,
    /// For tests and pictures: never fire; a target given outright (fired on or shadowed).
    pub(crate) hold_fire: bool,
    pub(crate) forced: Option<(u32, bool)>,
    /// For a measure: the assist's asks left as the test sets them.
    pub(crate) measuring: bool,
    /// For a measure: flown to this place (facing that), whoever is targeted.
    pub(crate) test_goal: Option<(Vec3, Option<Vec3>)>,
    /// For a measure: no height kept over roofs (flown straight into what is there).
    pub(crate) no_clear: bool,
    /// For pictures: when the first player joined, whether the scene has begun, the rifle's shots.
    pub(crate) demo_join: Option<u64>,
    pub(crate) demo_done: bool,
    pub(crate) demo_shots: u32,
    pub(crate) rng: u64,
    /// Hacked by a player (D-212): who, its orders, the network's purge.
    pub(crate) hack: Option<crate::hack::Hacked>,
}

impl Gunships {
    fn note(&mut self, tick: u64, what: impl Into<String>) {
        let what = what.into();
        println!(
            "play: the attack helicopter t={:.1}: {what}",
            tick as f32 * DT
        );
        self.log.push((tick, what));
    }

    /// A number from -1 to 1, its own (the game's dice are left alone).
    fn draw(&mut self) -> f32 {
        let mut x = self.rng.max(0x9e37_79b9_7f4a_7c15);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) as f32
    }
}

fn wrap(a: f32) -> f32 {
    a - (a / std::f32::consts::TAU).round() * std::f32::consts::TAU
}

/// Its turret's turn against the chassis for an aim (yaw left, pitch up).
fn turret_rot(aim: [f32; 2]) -> Quat {
    Quat::from_rotation_y(aim[0]) * Quat::from_rotation_x(-aim[1])
}

impl Game {
    /// Whether the world makes the attack helicopter (its `gunship` setting, `PLAY_GUNSHIP=1`).
    fn gunship_wanted(&self) -> bool {
        self.gunship.on
            || (!cfg!(test)
                && (self.settings.get(settings::K::Gunship) > 0.5
                    || std::env::var_os("PLAY_GUNSHIP").is_some()))
    }

    /// The attack helicopter on its pad at the end of the first step, after the robots' traffic:
    /// the last bodies of all, so every body made before is made as it was. Its pad's paint with it.
    pub(crate) fn make_gunship(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.gunship.made || !self.gunship_wanted() || !self.base.made {
            return Ok(());
        }
        let Some(b) = self.city.base.clone() else {
            return Ok(());
        };
        self.gunship.made = true;
        self.gunship.rng = 0x5eed_0205;
        let (at, half, heading) = b.pad;
        let floor = self.floor_at(at.x, at.z, 3.0);
        self.make_pad(&city::Helipad {
            at: [at.x, floor, at.z],
            half,
            heading,
            name: "base",
            heals: false,
        });
        self.gunship_anew()?;
        Ok(())
    }

    /// A fresh one on its pad, off, asleep, its robots in it.
    fn gunship_anew(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(b) = self.city.base.clone() else {
            return Ok(());
        };
        let (at, _, heading) = b.pad;
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(MODEL))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        // (asleep in Jolt until it is used, D-168)
        file.chassis.sleeps = true;
        let floor = self.floor_at(at.x, at.z, 3.0);
        let slot = self.vehs.len();
        let slot = self.spawn_vehicle(
            MODEL,
            file,
            slot as u32 + 1,
            at.with_y(floor),
            heading,
            false,
            Some(PAINT.into()),
        )?;
        let chassis = self.vehs[slot].built.chassis;
        let tick = self.tick;
        self.gunship.ship = Some(Ship {
            slot,
            chassis,
            job: Job::Parked { since: None },
            crew: true,
            shown: Vec::new(),
            guns: Vec::new(),
            aim: REST,
            keys: Keys::default(),
            burst_from: None,
            quiet_until: 0,
            due: 0.0,
            next_gun: 0,
            seen_since: None,
            seen_at: 0,
            clear_shot: false,
            lead: None,
            up_since: tick,
            idle_since: None,
            post: None,
            post_at: 0,
            floor_ahead: (0.0, 0),
            taken: [0.0; 4],
            engines_dead: false,
            fuel_out: false,
            hit_by: None,
            held_since: None,
            hot_until: 0,
            left_since: None,
        });
        self.gunship.gone = None;
        self.gunship_draw_guns();
        self.gunship.note(
            tick,
            format!("on its pad at ({:.0}, {:.0}), slot {slot}", at.x, at.z),
        );
        Ok(())
    }

    /// Its turret and guns drawn, as objects placed each tick (`gunship_pose`).
    fn gunship_draw_guns(&mut self) {
        let Some(s) = self.gunship.ship.as_ref() else {
            return;
        };
        if !s.guns.is_empty() {
            return;
        }
        let along = Quat::from_rotation_arc(Vec3::Y, Vec3::Z);
        let dark = json!({"hex": "#1c1d20"});
        let ring = self.add_obj(
            None,
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: [0.24, 0.1, 0.22],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                },
                Vis {
                    kind: "box",
                    dims: [0.12, 0.08, 0.2],
                    at: Vec3::new(0.0, 0.0, 0.3),
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                },
            ],
        );
        let mut guns = vec![ring];
        for side in [1.0f32, -1.0] {
            let g = self.add_obj(
                None,
                None,
                vec![
                    // (the receiver and its feed, the barrel's jacket, the barrel and its muzzle)
                    Vis {
                        kind: "box",
                        dims: [0.06, 0.07, 0.2],
                        at: Vec3::new(0.0, 0.0, 0.15),
                        rot: Quat::IDENTITY,
                        colour: dark.clone(),
                    },
                    Vis {
                        kind: "cyl",
                        dims: [0.3, 0.035, 0.0],
                        at: Vec3::new(0.0, 0.0, 0.62),
                        rot: along,
                        colour: json!({"hex": "#26272b"}),
                    },
                    Vis {
                        kind: "cyl",
                        dims: [0.22, 0.016, 0.0],
                        at: Vec3::new(0.0, 0.0, 1.1),
                        rot: along,
                        colour: json!({"hex": "#101113"}),
                    },
                ],
            );
            self.objs[g].mat = "metal";
            let _ = side;
            guns.push(g);
        }
        if let Some(s) = self.gunship.ship.as_mut() {
            s.guns = guns;
        }
    }

    /// Whether its robots fly vehicle `slot` this tick: their asks of the assist (tilt, climb).
    pub(crate) fn gunship_flies(&self, slot: usize) -> Option<(f32, f32)> {
        let s = self.gunship.ship.as_ref()?;
        (s.slot == slot
            && s.crew
            && matches!(s.job, Job::Hunt { .. } | Job::Home)
            && self.vehs[slot].driver.is_none())
        .then_some((TILT_MOST, CLIMB_ASK))
    }

    /// Its keys for this tick (`fly_heli`'s, when its robots fly it).
    pub(crate) fn gunship_keys_now(&self, slot: usize) -> Option<Keys> {
        let s = self.gunship.ship.as_ref()?;
        (s.slot == slot).then_some(s.keys)
    }

    /// Who it goes after: anyone targeted for termination (fired on), nearest first; nobody else
    /// (the owner, 2026-11-27: "super deadly, only used at the max"). For a test, given.
    fn gunship_target(&self, from: Vec3) -> Option<(u32, bool)> {
        if let Some(f) = self.gunship.forced {
            return self.players.iter().any(|p| p.id == f.0).then_some(f);
        }
        let mut best: Option<(f32, u32)> = None;
        for k in 0..self.players.len() {
            let id = self.players[k].id;
            let Some(at) = self.base_player_at(k) else {
                continue;
            };
            if !self.base.doomed.contains(&id) {
                continue;
            }
            let d = at.distance(from);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, id));
            }
        }
        best.map(|b| (b.1, true))
    }

    /// Every tick before the engines are driven: what it does, its pilot's keys, its gunner's
    /// guns; a fresh one when its time comes.
    pub(crate) fn gunship_tick(&mut self) {
        if !self.gunship.made {
            return;
        }
        let tick = self.tick;
        // ---- a fresh one, its time come and nobody to see it come
        if let Some(since) = self.gunship.gone {
            let wait = match self.gunship.ship.as_ref().map(|s| s.job) {
                Some(Job::Stolen) => LEFT_FOR,
                _ => AGAIN,
            };
            if (tick - since) as f32 * DT >= wait && self.gunship_pad_unseen() {
                if let Some(s) = self.gunship.ship.take() {
                    self.gunship_unshow(s);
                }
                if let Err(e) = self.gunship_anew() {
                    eprintln!("play: the attack helicopter: {e}");
                    self.gunship.gone = Some(tick);
                }
            }
            if self.gunship.gone.is_some() {
                return;
            }
        }
        let Some(s) = self.gunship.ship.as_ref() else {
            return;
        };
        let slot = s.slot;
        let ok = self.standing(slot) && self.vehs[slot].built.chassis == s.chassis;
        if !ok {
            if let Some(s) = self.gunship.ship.as_mut() {
                s.job = Job::Down;
                s.crew = false;
            }
            self.gunship.gone = Some(tick);
            return;
        }
        // ---- a player at its controls: theirs
        if let Some(id) = self.vehs[slot].driver {
            let fire = self
                .players
                .iter()
                .position(|p| p.id == id)
                .filter(|&k| self.players[k].mode == Mode::Drive { veh: slot })
                .map(|k| (k, self.players[k].input.fire));
            if let Some(s) = self.gunship.ship.as_mut() {
                s.job = Job::Stolen;
                s.left_since = None;
            }
            if let Some((k, fire)) = fire {
                self.gunship_player_guns(k, fire);
            }
            return;
        }
        // ---- its engines dead: they stay so
        if s.engines_dead && self.vehs[slot].ign.running() {
            self.vehs[slot].ign.run = ignition::Run::Stalled;
        }
        // ---- wrecked: its robots dead in their seats
        if s.job != Job::Down && self.gunship_wrecked(slot) {
            let by = s
                .hit_by
                .filter(|&(_, at)| (tick - at) as f32 * DT <= BLAME)
                .map(|h| h.0);
            if let Some(s) = self.gunship.ship.as_mut() {
                s.job = Job::Down;
            }
            self.gunship.downed += 1;
            self.gunship.gone = Some(tick);
            let at = self.body_at(self.vehs[slot].built.chassis);
            self.gunship.note(tick, "wrecked, its robots dead");
            self.event("gunship_down", at, json!({"veh": slot, "by": by}));
            if let Some(id) = by {
                self.doom(id, "brought down the robots' attack helicopter");
            }
            return;
        }
        let job = s.job;
        match job {
            Job::Down => {}
            Job::Stolen => {
                // (left where its taker got out: a fresh one comes home)
                let s = self.gunship.ship.as_mut().unwrap();
                if s.left_since.is_none() {
                    s.left_since = Some(tick);
                    self.gunship.gone = Some(tick);
                }
            }
            Job::Parked { since } => {
                if !self.gunship.ship.as_ref().unwrap().crew
                    || since.is_some_and(|t0| (tick - t0) as f32 * DT < TURNAROUND)
                {
                    return;
                }
                // (its rotor run down after a landing: parked by the world, to sleep, D-168)
                if !self.vehs[slot].ign.parked
                    && !self.vehs[slot].ign.running()
                    && self.vehs[slot]
                        .built
                        .heli
                        .as_ref()
                        .is_some_and(|h| h.out.omega.abs() < 0.5)
                {
                    self.vehs[slot].ign.parked = true;
                }
                let at = self.body_at(self.vehs[slot].built.chassis);
                if let Some(h) = self.gunship.hack.as_ref() {
                    // (hacked, D-212: up for any order of its hacker's)
                    if !h.orders.is_empty() {
                        let (who, fire) = self.gunship_hack_target().unwrap_or((u32::MAX, false));
                        self.gunship_up(slot, who, fire);
                    }
                } else if let Some((who, fire)) = self.gunship_target(at) {
                    self.gunship_up(slot, who, fire);
                } else if self.gunship.test_goal.is_some() {
                    self.gunship_up(slot, u32::MAX, false);
                }
            }
            Job::Hunt { .. } | Job::Home => self.gunship_flying(slot),
        }
    }

    /// Whether it is a wreck: its rotor gone, a wreck by D-130's rule, or down with its engines dead.
    fn gunship_wrecked(&self, slot: usize) -> bool {
        if self.wrecked(slot) {
            return true;
        }
        let s = self.gunship.ship.as_ref();
        let dead = s.is_some_and(|s| s.engines_dead);
        let still = self
            .world
            .body(self.vehs[slot].built.chassis)
            .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() < 0.5);
        let on_ground = self.vehs[slot]
            .built
            .heli
            .as_ref()
            .and_then(|h| h.out.clearance)
            .is_none_or(|c| c < 0.5);
        let up =
            pose(&self.world, self.vehs[slot].built.chassis).map_or(1.0, |p| (p.1 * Vec3::Y).y);
        (dead && still && on_ground) || (still && up < 0.5)
    }

    /// Nobody within `PAD_CLEAR` of the pad, nor seeing it within `SEEN_FAR`, and nothing on it.
    fn gunship_pad_unseen(&self) -> bool {
        let Some(b) = self.city.base.as_ref() else {
            return false;
        };
        let pad = b.pad.0 + Vec3::Y * 2.0;
        let seen = (0..self.players.len())
            .filter_map(|k| self.base_player_at(k))
            .any(|p| {
                p.distance(pad) < PAD_CLEAR
                    || (p.distance(pad) < SEEN_FAR && self.clear_line(p + Vec3::Y * 1.5, pad))
            });
        let own = self.gunship.ship.as_ref().map(|s| s.slot);
        let blocked = self.vehs.iter().enumerate().any(|(i, v)| {
            Some(i) != own
                && pose(&self.world, v.built.chassis)
                    .is_some_and(|p| p.0.with_y(0.0).distance(pad.with_y(0.0)) < b.pad.1)
        });
        !seen && !blocked
    }

    /// Up after `who`: its engines started (the robots turn the key), its rotor spun up.
    fn gunship_up(&mut self, slot: usize, who: u32, fire: bool) {
        let tick = self.tick;
        self.vehs[slot].ign.parked = false;
        if matches!(
            self.vehs[slot].ign.run,
            ignition::Run::Off | ignition::Run::Stalled
        ) {
            self.crank(seats::Car::Jolt(slot), None);
        }
        self.wake_vehicle(slot);
        let s = self.gunship.ship.as_mut().unwrap();
        s.job = Job::Hunt { who, fire };
        s.up_since = tick;
        s.idle_since = None;
        s.post = None;
        s.seen_since = None;
        self.gunship.sorties += 1;
        self.gunship.note(
            tick,
            format!(
                "up after player {who} ({})",
                if fire { "targeted" } else { "shadowed" }
            ),
        );
    }

    /// One tick of flying under its robots: its job, where it wants to be, its keys, its guns.
    fn gunship_flying(&mut self, slot: usize) {
        let tick = self.tick;
        let Some((p, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let s = self.gunship.ship.as_ref().unwrap();
        let job = s.job;
        // ---- who now: the job kept, changed, or given up
        let hacked = self.gunship.hack.is_some();
        let target = self.gunship_target(p);
        let target = if hacked {
            // (hacked, D-212: who its hacker sends it at, nobody else)
            self.gunship_hack_target()
        } else if self.gunship.test_goal.is_some() {
            Some((u32::MAX, false))
        } else {
            target
        };
        let mut job = match (job, target) {
            (Job::Hunt { .. }, Some((who, fire))) => Job::Hunt { who, fire },
            (Job::Home, Some((who, fire))) if (tick - s.up_since) as f32 * DT < SORTIE => {
                Job::Hunt { who, fire }
            }
            (j, _) => j,
        };
        if hacked {
            // (hacked: up for as long as it is its hacker's, after whom they say or nobody)
            let (who, fire) = target.unwrap_or((u32::MAX, false));
            job = Job::Hunt { who, fire };
        } else if matches!(job, Job::Hunt { .. }) {
            let s = self.gunship.ship.as_mut().unwrap();
            if target.is_none() {
                let since = *s.idle_since.get_or_insert(tick);
                if (tick - since) as f32 * DT >= LOST_FOR {
                    job = Job::Home;
                }
            } else {
                s.idle_since = None;
            }
            if (tick - s.up_since) as f32 * DT >= SORTIE {
                job = Job::Home;
            }
        }
        if job != self.gunship.ship.as_ref().unwrap().job {
            let what = match job {
                Job::Home => "home to its pad".to_string(),
                Job::Hunt { who, .. } => format!("after player {who}"),
                _ => String::new(),
            };
            self.gunship.note(tick, what);
            let s = self.gunship.ship.as_mut().unwrap();
            s.job = job;
            s.post = None;
            s.seen_since = None;
        }
        // ---- where it wants to be, and which way it faces
        let pad = self.city.base.as_ref().map(|b| b.pad).unwrap();
        let pad_floor = self.floor_at(pad.0.x, pad.0.z, 3.0);
        let clearance = self.vehs[slot]
            .built
            .heli
            .as_ref()
            .and_then(|h| h.out.clearance)
            .unwrap_or(100.0);
        let hack_goal = if hacked {
            Some(self.gunship_hack_goal(p))
        } else {
            None
        };
        let (goal, face, down) = match job {
            _ if hack_goal.is_some_and(|g| g.is_some()) => {
                let (g, f) = hack_goal.flatten().unwrap();
                (g, f, false)
            }
            _ if self.gunship.test_goal.is_some() => {
                let (g, f) = self.gunship.test_goal.unwrap();
                (g, f, false)
            }
            Job::Hunt { who, fire } => {
                let (goal, face) = self.gunship_hunt(slot, who, fire, p);
                (goal, face, false)
            }
            _ => {
                let to = pad.0.with_y(pad_floor);
                let flat = p.with_y(0.0).distance(to.with_y(0.0));
                let v = self
                    .world
                    .body(self.vehs[slot].built.chassis)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                let over = flat < 3.0 && v.with_y(0.0).length() < 1.5;
                let face = if flat > 25.0 {
                    Some(to)
                } else {
                    // (down facing as it stands on the pad: nose south)
                    let h = pad.2.to_radians();
                    Some(p + Vec3::new(h.sin(), 0.0, h.cos()) * 50.0)
                };
                let high = if over {
                    to.y
                } else {
                    to.y + CRUISE.min(flat * 0.6 + 6.0)
                };
                (to.with_y(high), face, over)
            }
        };
        // ---- lifted off first, straight up, before it goes anywhere
        let lifting = clearance < LIFT && !down && p.distance(pad.0.with_y(p.y)) < 10.0;
        let goal_flat = if lifting { p } else { goal };
        let want_y = if down || self.gunship.no_clear {
            goal.y
        } else {
            goal.y.max(self.gunship_floor_ahead(slot, p, goal) + CLEAR)
        };
        let keys = self.gunship_keys(slot, goal_flat.with_y(want_y), face, down);
        if let Some(s) = self.gunship.ship.as_mut() {
            s.keys = keys;
        }
        // (driven by its own: woken, D-168)
        self.auto.insert(
            slot,
            Input {
                f: keys.f,
                s: keys.s,
                stick: keys.stick,
                ..Input::default()
            },
        );
        // ---- landed on the pad: off, and parked once its rotor has run down
        if job == Job::Home && down {
            let landed = self.vehs[slot]
                .built
                .heli
                .as_ref()
                .and_then(|h| h.out.clearance)
                .is_some_and(|c| c < 0.08);
            if landed && self.vehs[slot].ign.running() {
                self.switch_off(seats::Car::Jolt(slot), None);
                let s = self.gunship.ship.as_mut().unwrap();
                s.job = Job::Parked { since: Some(tick) };
                s.aim = REST;
                self.gunship
                    .note(tick, "landed on its pad, its engines off");
            }
        }
        self.gunship_guns(slot, rot);
    }

    /// The highest roof or ground under its way from `p` to `goal` and round both (m), looked at
    /// again every 10 ticks.
    fn gunship_floor_ahead(&mut self, slot: usize, p: Vec3, goal: Vec3) -> f32 {
        let tick = self.tick;
        if let Some(s) = self.gunship.ship.as_ref()
            && tick < s.floor_ahead.1 + 10
            && s.floor_ahead.1 > 0
        {
            return s.floor_ahead.0;
        }
        let v = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let mut top = f32::MIN;
        let mut look = |x: f32, z: f32, g: &Game| {
            top = top.max(g.floor_at(x, z, LOOK_FROM));
        };
        // (along its way at most 150 m on, every 10 m, and 8 m either side: its rotor is 11 m across
        // and a tower beside its line is struck by its blades' tips)
        let way = (goal - p).with_y(0.0);
        let len = way.length().min(150.0);
        let dir = way.normalize_or_zero();
        let side = Vec3::new(-dir.z, 0.0, dir.x) * SIDE_LOOK;
        let n = (len / 10.0).ceil() as usize;
        for i in 0..=n {
            let q = p + dir * (len * i as f32 / n.max(1) as f32);
            for o in [Vec3::ZERO, side, -side] {
                look(q.x + o.x, q.z + o.z, self);
            }
        }
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU;
            look(p.x + a.cos() * SIDE_LOOK, p.z + a.sin() * SIDE_LOOK, self);
        }
        for t in [1.0f32, 2.0, 4.0] {
            let q = p + v.with_y(0.0) * t;
            look(q.x, q.z, self);
        }
        for (dx, dz) in [(0.0, 0.0), (8.0, 0.0), (-8.0, 0.0), (0.0, 8.0), (0.0, -8.0)] {
            look(goal.x + dx, goal.z + dz, self);
        }
        if let Some(s) = self.gunship.ship.as_mut() {
            s.floor_ahead = (top, tick);
        }
        top
    }

    /// Where it hunts `who` from (its place, and what it faces), and whether it sees them: on the
    /// ring round them `STANDOFF` m across, the nearest place from which nothing static stands
    /// between it and them; with none, the nearest. Seeing them keeps them wanted.
    fn gunship_hunt(&mut self, slot: usize, who: u32, fire: bool, p: Vec3) -> (Vec3, Option<Vec3>) {
        let tick = self.tick;
        let Some(k) = self.players.iter().position(|q| q.id == who) else {
            return (p, None);
        };
        let Some(at) = self.base_player_at(k) else {
            return (p, None);
        };
        let (chest, theirs) = self.chest_of(k, at);
        let ground = self.floor_at(at.x, at.z, at.y + 1.0);
        let high = ground + ABOVE;
        let s = self.gunship.ship.as_ref().unwrap();
        let fresh = s.post.is_none() || tick >= s.post_at + LOOK_EVERY;
        if fresh {
            // (far off: the ring's nearest place; near: the nearest place it sees them from)
            let away = (p - at).with_y(0.0);
            let base = away.z.atan2(away.x);
            let mut best: Option<(f32, Vec3, bool)> = None;
            for i in 0..RING {
                let a = base + (i as f32 / RING as f32) * std::f32::consts::TAU;
                let q = at.with_y(high) + Vec3::new(a.cos(), 0.0, a.sin()) * STANDOFF;
                let mut roof = self.floor_at(q.x, q.z, LOOK_FROM);
                for (dx, dz) in [
                    (SIDE_LOOK, 0.0),
                    (-SIDE_LOOK, 0.0),
                    (0.0, SIDE_LOOK),
                    (0.0, -SIDE_LOOK),
                ] {
                    roof = roof.max(self.floor_at(q.x + dx, q.z + dz, LOOK_FROM));
                }
                // (not past the world's edge: its unseen fence, 120 m high, `track::EDGE_FENCE`)
                if roof > OUT_OF_WORLD {
                    continue;
                }
                let q = q.with_y(q.y.max(roof + CLEAR));
                // (their chest and round it seen, not a sliver of them past a corner)
                let sees = self.gunship_sees_wide(slot, q, chest, &theirs);
                let cost = q.distance(p) + if sees { 0.0 } else { 1.0e4 };
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, q, sees));
                }
            }
            let (_, q, sees) = best.unwrap();
            let s = self.gunship.ship.as_mut().unwrap();
            s.post = Some((q, sees));
            s.post_at = tick;
        }
        let (post, _) = self.gunship.ship.as_ref().unwrap().post.unwrap();
        // (seen from where it is: its gunner's eye, the turret)
        let sees_now = self.gunship_muzzle(slot, 0).is_some_and(|(m, _)| {
            m.distance(chest) < SIGHT && self.gunship_sees(slot, m, chest, &theirs)
        });
        // (a clear shot: their chest and middle seen from both guns)
        let clear = sees_now
            && (0..2).all(|side| {
                self.gunship_muzzle(slot, side)
                    .is_some_and(|(m, _)| self.gunship_sees_wide(slot, m, chest, &theirs))
            });
        let s = self.gunship.ship.as_mut().unwrap();
        s.clear_shot = clear;
        if sees_now {
            s.seen_since.get_or_insert(tick);
            s.seen_at = tick;
            if let Some(w) = self.base.wanted.get_mut(&who) {
                w.seen = tick;
                w.at = at;
            }
        } else {
            s.seen_since = None;
        }
        let near = p.with_y(0.0).distance(at.with_y(0.0)) < STANDOFF * 2.5;
        let _ = fire;
        (post, if near { Some(at) } else { Some(post) })
    }

    /// Its pilot's keys to bring it to `goal` (at its height), its nose toward `face`, through the
    /// assist (D-134's `Pilot`): a speed toward the goal it can stop from, the tilt that gets it
    /// there, a turn toward its heading, a climb toward the height. `down`: settle onto the pad.
    fn gunship_keys(&self, slot: usize, goal: Vec3, face: Option<Vec3>, down: bool) -> Keys {
        let Ok(b) = self.world.body(self.vehs[slot].built.chassis) else {
            return Keys::default();
        };
        let (p, v, r) = (
            Vec3::from(b.position()),
            Vec3::from(b.linear_velocity()),
            Quat::from(b.rotation()),
        );
        let fwd = r * Vec3::Z;
        let yaw = fwd.x.atan2(fwd.z);
        // ---- across: the speed wanted, the speed lacking, the lean that makes it up
        let off = (goal - p).with_y(0.0);
        let d = off.length();
        let speed = (K_POS * d).min((2.0 * BRAKE * d).sqrt()).min(TOP);
        let want = off.normalize_or_zero() * speed;
        let g = gmat::heli::G;
        let most = TILT_MOST.to_radians();
        let acc = ((want - v.with_y(0.0)) * K_VEL).clamp_length_max(g * most.tan());
        let (hf, hl) = (
            Vec3::new(yaw.sin(), 0.0, yaw.cos()),
            Vec3::new(yaw.cos(), 0.0, -yaw.sin()),
        );
        let lean_fwd = (acc.dot(hf) / g).atan();
        let lean_right = (-acc.dot(hl) / g).atan();
        let stick = [
            (lean_right / most).clamp(-1.0, 1.0),
            (lean_fwd / most).clamp(-1.0, 1.0),
        ];
        // ---- its nose
        let s = match face {
            Some(f) if (f - p).with_y(0.0).length() > 2.0 => {
                let to = (f - p).with_y(0.0);
                let err = wrap(to.x.atan2(to.z) - yaw);
                let most = gmat::heli::YAW_MOST.to_radians();
                (-(K_TURN * err) / most).clamp(-1.0, 1.0)
            }
            _ => 0.0,
        };
        // ---- up and down
        let f = if down {
            -1.0
        } else {
            let want_vy = ((goal.y - p.y) * K_CLIMB).clamp(-gmat::heli::SINK, CLIMB_ASK);
            if want_vy >= 0.0 {
                want_vy / CLIMB_ASK
            } else {
                want_vy / gmat::heli::SINK
            }
        };
        Keys { f, s, stick }
    }

    /// Whether nothing stands between `from` and `to` (anything a round meets: the town, a car, a
    /// thing; not its own bodies, nor `theirs`, nor what is within half a metre of `to`).
    fn gunship_sees(&self, slot: usize, from: Vec3, to: Vec3, theirs: &[BodyId]) -> bool {
        let d = to - from;
        let len = d.length();
        if len < 0.01 {
            return true;
        }
        let v = &self.vehs[slot];
        let mut skip: Vec<BodyId> = v.built.panels.iter().map(|p| p.body).collect();
        skip.push(v.built.chassis);
        skip.extend_from_slice(theirs);
        let ray = oxijolt::RayCast::new(v3(from), d.into());
        match self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&skip))
        {
            Ok(Some(hit)) => hit.fraction * len >= len - 0.5,
            Ok(None) => true,
            Err(_) => false,
        }
    }

    /// Whether a burst from `from` would reach them past what stands near the line: their chest,
    /// their middle (`SHOT_LOW` under it) and either side of their chest as far as its rounds may
    /// scatter there (`SPREAD` each way, half a metre at least), all seen.
    fn gunship_sees_wide(&self, slot: usize, from: Vec3, chest: Vec3, theirs: &[BodyId]) -> bool {
        let d = chest - from;
        let side = Vec3::new(-d.z, 0.0, d.x).normalize_or_zero() * (SPREAD * d.length()).max(0.5);
        [
            chest,
            chest - Vec3::Y * SHOT_LOW,
            chest + side,
            chest - side,
        ]
        .iter()
        .all(|&to| self.gunship_sees(slot, from, to, theirs))
    }

    /// Gun `side`'s muzzle (0 its left, 1 its right) and the way its barrel points now.
    pub(crate) fn gunship_muzzle(&self, slot: usize, side: usize) -> Option<(Vec3, Vec3)> {
        let s = self.gunship.ship.as_ref()?;
        let (cp, cr) = pose(&self.world, self.vehs.get(slot)?.built.chassis)?;
        let tr = cr * turret_rot(s.aim);
        let x = if side == 0 { GUN_SIDE } else { -GUN_SIDE };
        let m = cp + cr * PIVOT + tr * Vec3::new(x, 0.0, MUZZLE);
        Some((m, tr * Vec3::Z))
    }

    /// Its gunner's guns this tick: the turret turned toward the lead on its target, and bursts at
    /// someone targeted, seen long enough, in range and on aim.
    fn gunship_guns(&mut self, slot: usize, cr: Quat) {
        let tick = self.tick;
        let s = self.gunship.ship.as_ref().unwrap();
        let (who, fire) = match s.job {
            Job::Hunt { who, fire } => (who, fire),
            _ => {
                self.gunship.ship.as_mut().unwrap().lead = None;
                self.gunship_turn_turret(slot, cr, None);
                return;
            }
        };
        let Some(k) = self.players.iter().position(|q| q.id == who) else {
            return;
        };
        let Some((_, at, vel, _, _)) = self.target_of(who) else {
            self.gunship_turn_turret(slot, cr, None);
            return;
        };
        // (their chest as their body is drawn, else where it stands)
        let (chest, _) = self.chest_of(k, at);
        let chest = self.players[k]
            .stride
            .pose
            .as_ref()
            .filter(|_| matches!(self.players[k].mode, Mode::Walk))
            .map_or(chest, |q| (q[h::CHEST].0 + q[h::ABDOMEN].0) / 2.0);
        let Some((m0, _)) = self.gunship_muzzle(slot, 0) else {
            return;
        };
        // the lead: where they will be when a round gets there, lifted by its fall from the zero
        let spec = guns::Kind::Rifle.spec();
        let mut lead = chest;
        for _ in 0..2 {
            let t = lead.distance(m0) / spec.speed;
            lead = chest + vel * t;
        }
        let d = lead.distance(m0);
        lead.y += crate::flight::drop_at(spec, d);
        let on = self.gunship_turn_turret(slot, cr, Some(lead));
        if let Some(s) = self.gunship.ship.as_mut() {
            s.lead = Some(lead);
        }
        let s = self.gunship.ship.as_ref().unwrap();
        let seen_long = s
            .seen_since
            .is_some_and(|t0| (tick - t0) as f32 * DT >= LOCK);
        let crew = s.crew && !s.engines_dead;
        let shoot = fire
            && s.clear_shot
            && crew
            && !self.gunship.hold_fire
            && seen_long
            && on
            && d <= RANGE
            && self.base.doomed.contains(&who);
        self.gunship_bursts(slot, shoot, None);
    }

    /// The turret turned toward `to` (or its rest) at `SLEW`, within its stops: whether it is on it.
    fn gunship_turn_turret(&mut self, slot: usize, cr: Quat, to: Option<Vec3>) -> bool {
        let Some((cp, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let want = match to {
            Some(t) => {
                let d = cr.inverse() * (t - (cp + cr * PIVOT));
                let len = d.length().max(0.01);
                [d.x.atan2(d.z), (d.y / len).clamp(-1.0, 1.0).asin()]
            }
            None => REST,
        };
        let within =
            want[0].abs() <= YAW_STOP && want[1] >= PITCH_STOPS[0] && want[1] <= PITCH_STOPS[1];
        let goal = [
            want[0].clamp(-YAW_STOP, YAW_STOP),
            want[1].clamp(PITCH_STOPS[0], PITCH_STOPS[1]),
        ];
        let step = SLEW * DT;
        let Some(s) = self.gunship.ship.as_mut() else {
            return false;
        };
        for i in 0..2 {
            s.aim[i] += (goal[i] - s.aim[i]).clamp(-step, step);
        }
        let off = (s.aim[0] - want[0]).abs().max((s.aim[1] - want[1]).abs());
        within && off <= ON_AIM
    }

    /// Its guns' bursts: firing while `shoot` holds, `BURST` s at most, then `PAUSE` s quiet;
    /// fired by player `k` when a player flies it (none: its gunner).
    fn gunship_bursts(&mut self, slot: usize, shoot: bool, k: Option<usize>) {
        let tick = self.tick;
        let s = self.gunship.ship.as_mut().unwrap();
        if !shoot || tick < s.quiet_until {
            if s.burst_from.take().is_some() && k.is_none() {
                s.quiet_until = tick + (PAUSE / DT) as u64;
            }
            s.due = 0.0;
            return;
        }
        let from = *s.burst_from.get_or_insert(tick);
        if k.is_none() && (tick - from) as f32 * DT >= BURST {
            s.burst_from = None;
            s.quiet_until = tick + (PAUSE / DT) as u64;
            s.due = 0.0;
            return;
        }
        // (two guns, a gun at a time)
        s.due += 2.0 * RPM / 60.0 * DT;
        while self.gunship.ship.as_ref().unwrap().due >= 1.0 {
            let s = self.gunship.ship.as_mut().unwrap();
            s.due -= 1.0;
            let side = s.next_gun;
            s.next_gun = 1 - side;
            self.gunship_fire(slot, side, k);
        }
    }

    /// One round from gun `side`, along its barrel and up to `SPREAD` off it: the rifle's round
    /// (D-198), flown from this tick; the gun's kick on the airframe.
    fn gunship_fire(&mut self, slot: usize, side: usize, k: Option<usize>) {
        let Some((muzzle, barrel)) = self.gunship_muzzle(slot, side) else {
            return;
        };
        // (its two guns harmonised on where its gunner aims: each barrel's line crosses the turret's
        // at the lead, as a twin mount's are set to converge, while the turret is on it)
        let dir = match self.gunship.ship.as_ref().and_then(|s| s.lead) {
            Some(lead) if (lead - muzzle).normalize_or_zero().dot(barrel) > ON_AIM.cos() => {
                (lead - muzzle).normalize_or_zero()
            }
            _ => barrel,
        };
        let (a, b) = (self.gunship.draw(), self.gunship.draw());
        let right = dir.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(dir).normalize_or_zero();
        let dir = (dir + right * (a * SPREAD) + up * (b * SPREAD)).normalize();
        let v = &self.vehs[slot];
        let mut skip = vec![v.built.chassis];
        skip.extend(v.built.panels.iter().map(|p| p.body));
        skip.extend(v.seat.as_ref().map(|s| s.body));
        skip.extend(
            self.riders
                .iter()
                .filter(|r| r.car == seats::Car::Jolt(slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        );
        let chassis = v.built.chassis;
        let spec = guns::Kind::Rifle.spec();
        let (shot, vels) = self.launch(k, muzzle, &[dir], guns::Kind::Rifle, skip, None);
        self.gunship.shots.push_back(shot);
        while self.gunship.shots.len() > 256 {
            self.gunship.shots.pop_front();
        }
        self.gunship.fired += 1;
        if let Some(k) = k {
            let id = self.players[k].id;
            self.tally(Some(id), "shots", 1.0);
        }
        self.knock(chassis, muzzle, -dir * spec.push * crate::flight::GAS);
        let r = |p: Vec3| [p.x, p.y, p.z];
        let side_way = if side == 0 { right * -1.0 } else { right };
        let by = k.map(|k| self.players[k].id);
        self.event(
            "chaingun",
            muzzle,
            json!({"veh": slot, "by": by, "s": shot, "o": r(muzzle), "v": r(vels[0]), "dir": r(dir), "side": r(side_way)}),
        );
    }

    /// A player flying it: its guns on the left button (`fire`) along its nose, the turret at its
    /// rest; held `HOT_AFTER` s they overheat and rest `COOL` s.
    fn gunship_player_guns(&mut self, k: usize, fire: bool) {
        let tick = self.tick;
        let Some(slot) = self.gunship.ship.as_ref().map(|s| s.slot) else {
            return;
        };
        let Some((_, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        self.gunship_turn_turret(slot, cr, None);
        let s = self.gunship.ship.as_mut().unwrap();
        s.lead = None;
        let hot = tick < s.hot_until;
        let fire = fire && !hot;
        if fire {
            let since = *s.held_since.get_or_insert(tick);
            if (tick - since) as f32 * DT >= HOT_AFTER {
                s.hot_until = tick + (COOL / DT) as u64;
                s.held_since = None;
                let at = self.body_at(self.vehs[slot].built.chassis);
                self.event("overheat", at, json!({"veh": slot}));
                return;
            }
        } else {
            s.held_since = None;
        }
        self.gunship_bursts(slot, fire, Some(k));
    }

    /// A round of D-30's count `counts` (a rifle round 3) struck `body` at `at`, by player `by`
    /// (`u32::MAX` nobody): if it is the attack helicopter's, what its weak places have taken, and
    /// an attack on the robots.
    pub(crate) fn gunship_struck(&mut self, body: BodyId, at: Vec3, counts: u32, by: u32) {
        let Some(s) = self.gunship.ship.as_ref() else {
            return;
        };
        let slot = s.slot;
        let Some(v) = self.vehs.get(slot) else {
            return;
        };
        let part = if v.built.chassis == body {
            Some("chassis".to_string())
        } else {
            v.built
                .panels
                .iter()
                .find(|p| p.body == body && p.weld.is_some())
                .map(|p| p.id.clone())
        };
        let Some(part) = part else {
            return;
        };
        let tick = self.tick;
        let player = by != u32::MAX && self.players.iter().any(|p| p.id == by);
        if player {
            self.gunship.ship.as_mut().unwrap().hit_by = Some((by, tick));
            if self.gunship.ship.as_ref().unwrap().crew {
                self.provoke(by, "shot the robots' attack helicopter", at);
            }
        }
        // (the rotor is not met by rounds: its layer meets nothing, D-134)
        let (which, share) = match part.as_str() {
            "engine" | "mast" => (0, 1.0),
            "tail_rotor" => (1, 1.0),
            "tail_boom" | "fin" | "stab" | "ventral" => (2, 1.0),
            "fuel_tank" => (3, 1.0),
            _ => (0, ARMOUR),
        };
        let s = self.gunship.ship.as_mut().unwrap();
        s.taken[which] += counts as f32 * share;
        let taken = s.taken[which];
        let need = [ENGINE_TAKES, TAIL_TAKES, BOOM_TAKES, FUEL_TAKES][which];
        if taken < need {
            return;
        }
        match which {
            0 if !s.engines_dead => {
                s.engines_dead = true;
                self.vehs[slot].ign.run = ignition::Run::Stalled;
                self.gunship
                    .note(tick, format!("its engines shot out ({taken} of {need})"));
                self.event("engine", at, json!({"veh": slot, "why": "stall"}));
                // (they burn, D-188's engine bay)
                self.fire_engine_shot(slot, 0.3);
            }
            1 => self.gunship_tear(slot, "tail_rotor", taken, need),
            2 => self.gunship_tear(slot, "tail_boom", taken, need),
            3 if !s.fuel_out => {
                s.fuel_out = true;
                s.engines_dead = true;
                self.vehs[slot].ign.run = ignition::Run::Stalled;
                self.gunship
                    .note(tick, format!("its fuel cell shot ({taken} of {need})"));
                self.event("engine", at, json!({"veh": slot, "why": "fuel"}));
                // (its fuel gushes out alight, D-188's tank, and its engine bay catches)
                self.fire_fuel_shot(slot, FUEL_FIRE, player.then_some(by));
            }
            _ => {}
        }
    }

    /// Its panel `id` torn off by what rounds took (`taken` of `need`).
    fn gunship_tear(&mut self, slot: usize, id: &str, taken: f32, need: f32) {
        let tick = self.tick;
        let Some(i) = self.vehs[slot]
            .built
            .panels
            .iter()
            .position(|p| p.id == id && p.weld.is_some())
        else {
            return;
        };
        let body = self.vehs[slot].built.panels[i].body;
        let v = &mut self.vehs[slot];
        v.built.panels[i].detach(&mut self.world);
        let at = self.body_at(body);
        self.gunship
            .note(tick, format!("its {id} shot off ({taken} of {need})"));
        self.event("tear", at, json!({"panel": id, "veh": slot}));
        // (nothing holds its nose against the rotor's torque: its robots cut its engines to stop
        // the spin, as a pilot does who loses his tail rotor, and it comes down without power)
        if let Some(s) = self.gunship.ship.as_mut()
            && !s.engines_dead
            && s.crew
        {
            s.engines_dead = true;
            self.vehs[slot].ign.run = ignition::Run::Stalled;
            self.gunship.note(tick, "its robots cut its engines");
        }
    }

    /// Shot `shot`'s rounds came down: on players `players`, on vehicles' bodies `bodies` (for the
    /// measures: how many of its rounds met someone, or a vehicle).
    pub(crate) fn gunship_landed(&mut self, shot: u32, players: usize, bodies: &[BodyId]) {
        if !self.gunship.shots.contains(&shot) {
            return;
        }
        if players > 0 {
            self.gunship.on_players += players as u32;
        }
        let own = self.gunship.ship.as_ref().map(|s| s.slot);
        let cars = bodies
            .iter()
            .filter(|&&b| {
                self.vehs.iter().enumerate().any(|(i, v)| {
                    Some(i) != own && (v.built.chassis == b || v.by_body.contains_key(&b))
                })
            })
            .count();
        self.gunship.on_vehicles += cars as u32;
    }

    /// A player got into its pilot's seat (`heli_seated`): it is theirs; its robots thrown out on
    /// foot after them, and they are wanted (an attack, D-191's Q185).
    pub(crate) fn gunship_taken(&mut self, k: usize, slot: usize) {
        let Some(s) = self.gunship.ship.as_ref() else {
            return;
        };
        if s.slot != slot {
            return;
        }
        let tick = self.tick;
        let id = self.players[k].id;
        let crew = s.crew;
        let s = self.gunship.ship.as_mut().unwrap();
        s.job = Job::Stolen;
        s.crew = false;
        s.left_since = None;
        if !crew {
            return;
        }
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let pad = self.city.base.as_ref().map(|b| b.pad.0).unwrap_or(p);
        for side in [1.0f32, -1.0] {
            let out = p + r * Vec3::new(side * 2.2, 0.0, 1.0);
            let feet = out.with_y(self.floor_at(out.x, out.z, p.y + 1.0) + 0.02);
            let fwd = r * Vec3::Z;
            match self.spawn_trooper_with(
                feet,
                fwd.x.atan2(fwd.z),
                lab::march::Style::MARCH,
                crate::trooper::Kind::Trooper,
                crate::base::ARMS,
            ) {
                Ok(t) => {
                    let mut brain = Brain::new(Duty::Guard {
                        at: pad + r * Vec3::new(side * 9.0, 0.0, 0.0),
                        facing: fwd.x.atan2(fwd.z),
                    });
                    brain.task = Task::Chase { who: id };
                    self.troopers.list[t].brain = Some(Box::new(brain));
                }
                Err(e) => eprintln!("play: the attack helicopter's robot out: {e}"),
            }
        }
        self.gunship.note(
            tick,
            format!("taken by player {id}, its robots out after them"),
        );
        self.provoke(id, "took the robots' attack helicopter", p);
    }

    /// After the step: its robots drawn in their seats, its turret and guns where they turn.
    pub(crate) fn gunship_pose(&mut self) {
        if !self.gunship.made {
            return;
        }
        let Some(s) = self.gunship.ship.as_ref() else {
            return;
        };
        let slot = s.slot;
        if !self.standing(slot) || self.vehs[slot].built.chassis != s.chassis {
            if let Some(s) = self.gunship.ship.take() {
                self.gunship_unshow(s);
            }
            return;
        }
        let Some((cp, cr)) = pose(&self.world, s.chassis) else {
            return;
        };
        // the turret and its guns
        let tr = cr * turret_rot(s.aim);
        let pivot = cp + cr * PIVOT;
        let ring_rot = cr * Quat::from_rotation_y(s.aim[0]);
        let places = [
            (pivot, ring_rot),
            (pivot + tr * Vec3::new(GUN_SIDE, 0.0, 0.0), tr),
            (pivot + tr * Vec3::new(-GUN_SIDE, 0.0, 0.0), tr),
        ];
        for (&o, p) in s.guns.iter().zip(places) {
            if let Some(ob) = self.objs.get_mut(o) {
                ob.fixed = Some(p);
            }
        }
        // its robots, while aboard (dead in their seats in a wreck)
        let crew = s.crew || (s.job == Job::Down && s.shown.len() > 0);
        if !crew {
            let shown = std::mem::take(&mut self.gunship.ship.as_mut().unwrap().shown);
            for o in shown {
                self.remove_obj(o);
            }
            return;
        }
        let Ok(spec) = self.trooper_spec(crate::trooper::Kind::Trooper) else {
            return;
        };
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        let seats = [
            self.seat_place(slot, None),
            self.passenger_seat_n(seats::Car::Jolt(slot), 0),
        ];
        let mut posed = Vec::new();
        for seat in seats.into_iter().flatten() {
            posed.extend(crate::police::robot_seated(&spec, &stand, seat, MODEL));
        }
        if self.gunship.ship.as_ref().unwrap().shown.is_empty() {
            let mut objs = self.posed_robot_objs(&spec);
            objs.extend(self.posed_robot_objs(&spec));
            self.gunship.ship.as_mut().unwrap().shown = objs;
        }
        let shown = self.gunship.ship.as_ref().unwrap().shown.clone();
        for (&o, p) in shown.iter().zip(posed) {
            if let Some(ob) = self.objs.get_mut(o) {
                ob.fixed = Some(p);
            }
        }
    }

    /// Its drawn robots, turret and guns taken away.
    fn gunship_unshow(&mut self, s: Ship) {
        for o in s.shown.into_iter().chain(s.guns) {
            self.remove_obj(o);
        }
    }
}

/// For pictures (`PLAY_GUNSHIP_DEMO`, the clock from the first player's joining, `PLAY_GUNSHIP_AT`
/// s on, 6 unless given): `hunt`, the first player targeted for termination; `down`, the same with
/// its guns held, and once it has seen them `DOWN_AFTER` s from its hunting place, a rifle in their
/// hands fired every `DOWN_EVERY` s at its engines, led, until it is down (the rounds the rifle's,
/// flown as every round is, D-198); `tail`, the same at its tail rotor; `fuel`, the same at its fuel
/// cell, until its fuel is out.
const DOWN_AFTER: f32 = 6.0;
const DOWN_EVERY: f32 = 0.75;

impl Game {
    pub(crate) fn gunship_demo(&mut self) {
        let Ok(what) = std::env::var("PLAY_GUNSHIP_DEMO") else {
            return;
        };
        if !self.gunship.made || self.players.is_empty() {
            return;
        }
        let at: f32 = std::env::var("PLAY_GUNSHIP_AT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6.0);
        let joined = *self.gunship.demo_join.get_or_insert(self.tick);
        let t = (self.tick - joined) as f32 * DT;
        if t < at {
            return;
        }
        let id = self.players[0].id;
        if !self.gunship.demo_done {
            self.gunship.demo_done = true;
            if what != "hunt" {
                self.gunship.hold_fire = true;
                self.players[0].gun = Some(guns::Gun::full(guns::Kind::Rifle));
                self.players[0].slot = 1;
            }
            self.doom(id, "the attack helicopter's demo");
            println!("play: the attack helicopter's demo: {what}, player {id} targeted");
            return;
        }
        if what == "hunt" {
            return;
        }
        // the rifle at its engines (or its tail rotor), once it has watched them a while
        let Some(s) = self.gunship.ship.as_ref() else {
            return;
        };
        if s.job == Job::Down
            || (what == "fuel" && s.fuel_out)
            || self.tick % (DOWN_EVERY / DT).round() as u64 != 0
        {
            return;
        }
        let watched = s
            .seen_since
            .is_some_and(|t0| (self.tick - t0) as f32 * DT >= DOWN_AFTER);
        if !watched && self.gunship.demo_shots == 0 {
            return;
        }
        let slot = s.slot;
        let part = match what.as_str() {
            "tail" => "tail_rotor",
            "fuel" => "fuel_tank",
            _ => "engine",
        };
        let Some(aim) = self.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == part && p.weld.is_some())
            .map(|p| p.body)
            .or(Some(self.vehs[slot].built.chassis))
            .map(|b| self.body_at(b))
        else {
            return;
        };
        let Some(feet) = self.base_player_at(0) else {
            return;
        };
        let eye = feet + Vec3::Y * (HEIGHT - 0.18);
        let vel = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let spec = guns::Kind::Rifle.spec();
        let t_fly = aim.distance(eye) / spec.speed;
        let lead = aim + vel * t_fly + Vec3::Y * crate::flight::drop_at(spec, aim.distance(eye));
        let look = (lead - eye).normalize_or_zero();
        let (yaw, pitch) = ((-look.x).atan2(-look.z), look.y.asin());
        let input = &mut self.players[0].input;
        input.aim = true;
        input.yaw = yaw;
        input.pitch = pitch;
        input.aimed = Some([yaw, pitch]);
        let gun = guns::Gun::full(guns::Kind::Rifle);
        self.players[0].gun = Some(gun);
        self.fire(0, eye, look, gun);
        self.gunship.demo_shots += 1;
        println!(
            "play: the attack helicopter's demo: shot {} at its {part}",
            self.gunship.demo_shots
        );
    }
}
