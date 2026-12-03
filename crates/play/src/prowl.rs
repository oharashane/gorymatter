//! The spiders' wits (D-100). The owner, 2026-11-04: "spiders need to be a lot smarter, they
//! seem to get stuck on everything which actually makes them harder to kill because they are
//! constantly shielded. and spiders should spawn in a couple dark alleys, and mostly prefer
//! darkness"; after the smart zombies, "weak probing is fine for now, we'll create other
//! creatures (spiders) who will be a lot smarter". D-18: "Huge spiders: car-sized hunters that
//! climb anything, hate light and string webs."
//!
//! - **Routes.** A spider plans its way on the smart zombies' walk grid with their A* (D-89),
//!   fitted to it (`Leggy`): its feet stand 2.2 m out from its middle, so a cell with less room
//!   than `ROOM_HARD` rings is not for it and one with less than the most costs more
//!   (`ROOM_COST`); cars and crates are seen `WIDER` m wider; a pulled-straight leg keeps more
//!   room. It plans again every `REPLAN` s or when its goal moves `MOVED` m, follows a point
//!   `AHEAD` m along, and when it makes no way for `STALL_FOR` s the cells just ahead are in its
//!   way for a while, as a smart zombie's are.
//! - **Darkness.** Every cell costs more the more it is lit (`dark::LightMap`, the lamps as the
//!   page bakes them): a fully lit cell (`LIT`) costs `light_hunt` more of a cell's walk while it
//!   hunts and `light_idle` while it is idle. A straight line is not taken through light brighter
//!   than its ends. Idle, it stays in the dark; standing lit, it goes to the nearest dark place
//!   (home to its alley if none is near).
//! - **Waiting in the dark.** A target standing in light (`BRIGHT`) within `AMBUSH` m is waited
//!   for in the nearest dark place `WAIT_NEAR`..`WAIT_FAR` m from them, at most `WAIT_MOST` s,
//!   until they come within `POUNCE` m or leave the light; then it comes, and does not wait again
//!   for `WAIT_AGAIN` s.
//! - **Flanking.** Two or more after one target come from their own sides: each to a point
//!   `FLANK_R` m from the target, `FLANK_ANGLE` off the way they come, until within `FLANK_NEAR`;
//!   not when they already come from sides a right angle apart or more (D-107).
//! - **Cutting off.** A target moving faster than `CUT_FROM` m/s is met where it will be, at most
//!   `LEAD_MOST` s ahead.
//! - **Backing off.** Shot at (a round passing within `SHOT_NEAR` m of its body), it goes to a
//!   dark place `BACK_TO` m from the shooter and comes back `BACK_FOR` s after the shot; not
//!   again within `BACK_AGAIN` s.
//!
//! It steers only by the way and the speed its walk is told (D-03). The hospital's refuge steers
//! over it there (D-86), and a command a test holds (`told`) over everything.

use super::*;
use smart::{Fit, Memory, Route, Thing, cell_of, centre};
use std::collections::BinaryHeap;

/// A fully lit cell (the light map's units) for its cost; a lit cell costs this share of a
/// cell's walk more for each of `light_hunt` and `light_idle` (D-18: "hate light"; measured,
/// D-100).
const LIT: f32 = 0.5;
pub(crate) const LIGHT_HUNT: f32 = 1.0;
pub(crate) const LIGHT_IDLE: f32 = 4.0;
/// Room (rings of cells, `smart::ROOM_MOST` at most): under `ROOM_HARD` a spider does not go
/// (its feet stand 2.2 m out from its middle, D-100), and each ring short of the most costs
/// `ROOM_COST` (tenths of a cell's walk); a leg pulled straight keeps `ROOM_PULL`.
const ROOM_HARD: u8 = 3;
const ROOM_COST: [u32; 7] = [0, 0, 0, 60, 25, 8, 0];
/// What room costs a spider that squeezes (D-182): pulled in, it walked through walls 3 m apart
/// as readily as 4 (`spiders2_gaps`), so a narrow way is dear only a little.
const ROOM_COST_SQUEEZED: [u32; 7] = [0, 0, 0, 25, 8, 2, 0];
const ROOM_PULL: u8 = 5;
/// Near where it plans from and its goal (m) a tight cell is let through at a cost: it may stand
/// in one, and its bite reaches a player standing by a wall.
const FREE_START: f32 = 2.5;
const FREE_GOAL: f32 = 2.5;
const TIGHT_COST: u32 = 150;
/// Cars and crates seen this much wider for a spider than for a zombie (m).
const WIDER: f32 = 1.7;
/// Planning: again every `REPLAN` s or when its goal has moved `MOVED` m; at most `PLANS_A_TICK`
/// plans a tick opening `EXPAND` cells between them; the wish aims `AHEAD` m along its route.
const REPLAN: f32 = 1.5;
/// A plan's window reaches this far about its start and goal (m): round a block (60 m and a
/// street 22 m wide) from its middle (a zombie's reaches 24).
const MARGIN: f32 = 44.0;
const MOVED: f32 = 3.0;
const PLANS_A_TICK: usize = 2;
const EXPAND: u32 = 10_000;
const AHEAD: f32 = 3.0;
/// Not having gone `STALL_MOVE` m in `STALL_FOR` s following a route, the cells just ahead are
/// in its way for `BUMPED_FOR` s.
const STALL_FOR: f32 = 3.0;
const STALL_MOVE: f32 = 1.0;
const BUMPED_FOR: f32 = 20.0;
const MEMORY_MOST: usize = 12;
/// Idle, standing lit: to the nearest dark place with `HIDE_ROOM` rings of room within `HIDE_LOOK`
/// m (home to its alley if there is none), at `PROWL` of its top speed; in the dark it stays.
const PROWL: f32 = 0.5;
const HIDE_ROOM: u8 = 4;
const HIDE_LOOK: f32 = 40.0;
const FLOOD_MOST: usize = 12_000;
/// Idle, the walk grid within this of it is looked at, a few cells a tick, for when someone
/// comes (m).
const WARM: f32 = 72.0;
/// The dark place looked for is darker than this share of `dark::DARK`, and an idle spider is
/// there within `ARRIVE` m.
const DEEP: f32 = 0.5;
const ARRIVE: f32 = 1.0;
/// It is where it was going within this (m).
const THERE: f32 = 2.5;
/// Waiting in the dark (above).
const BRIGHT: f32 = 0.3;
const AMBUSH: f32 = 25.0;
const POUNCE: f32 = 6.0;
const WAIT_NEAR: f32 = 6.0;
const WAIT_FAR: f32 = 16.0;
const WAIT_MOST: f32 = 8.0;
const WAIT_AGAIN: f32 = 15.0;
/// Flanking (above).
const FLANK_ANGLE: f32 = 1.2;
const FLANK_R: f32 = 9.0;
const FLANK_NEAR: f32 = 10.0;
/// Cutting off (above); its pace for the lead (m/s, its walk's top).
const CUT_FROM: f32 = 1.0;
const LEAD_MOST: f32 = 4.0;
const PACE: f32 = 3.0;
/// Backing off (above).
const SHOT_NEAR: f32 = 2.0;
const BACK_TO: f32 = 18.0;
const BACK_FOR: f32 = 7.0;
const BACK_AGAIN: f32 = 12.0;
/// A lair another spider stands within this of (m) is taken.
const LAIR_TAKEN: f32 = 6.0;
/// Stalled on its route, it backs out this long (s) before it takes the new way (D-182); stalled
/// again within `STALL_AGAIN_NEAR` m and `STALL_AGAIN_FOR` s of the last, the cells about where it
/// meant to go are in its way `BUMPED_AGAIN` s and twice as wide.
pub(crate) const BACK_OUT: f32 = 1.5;
const STALL_AGAIN_NEAR: f32 = 4.0;
const STALL_AGAIN_FOR: f32 = 30.0;
const BUMPED_AGAIN: f32 = 60.0;

/// Knobs a test turns (the game runs with the defaults): `wits` off is the spider as it was
/// (straight at the nearest player, standing when nobody is near), `alleys` off places it as it
/// was (open ground 60 to 80 m from the start).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tune {
    pub(crate) wits: bool,
    pub(crate) light_hunt: f32,
    pub(crate) light_idle: f32,
    pub(crate) wait: bool,
    pub(crate) flank: bool,
    pub(crate) cut: bool,
    pub(crate) back: bool,
    pub(crate) alleys: bool,
    /// Squeezing (D-182): legs pulled in where there is little room or a leg presses on a wall,
    /// and backing out when stalled.
    pub(crate) squeeze: bool,
    /// Berserk at a moving car with people in it (D-182, `rage`).
    pub(crate) rage: bool,
    /// Berserk, a roof its climbing did not tear off pulled off on purpose after a while at the car
    /// (D-187's addition, `rip`; D-187's grip and pull from beside the car never landed and is gone),
    /// and the head brought in through an opening by its legs, poised (D-187, `poise`); both off:
    /// berserk as D-182 had it.
    pub(crate) rip: bool,
    pub(crate) poised: bool,
    /// How long it is at a car with the roof still on before it pulls the roof off on purpose (s,
    /// `rip::PULL_AFTER`; a scene or a test that starts there sets 0).
    pub(crate) pull_after: f32,
    /// Berserk at a car with someone in it and no way in near them, it tears the door by them off
    /// first (D-208, `tear`; the owner, 2026-11-27: "rips the door off, rips the roof off if needed,
    /// rips anything to get to the player"); `PLAY_SPIDER_TEAR=0` off: the glass and the roof as
    /// before.
    pub(crate) tear: bool,
    /// Its physical moves (D-209, `moves`; the owner, 2026-11-28): debris cleared, zombies in its way
    /// torn apart, the berserk menu; `PLAY_SPIDER_MOVES=0` off. `car_moves`, the car among them
    /// (`PLAY_SPIDER_CAR_MOVES`).
    pub(crate) moves: bool,
    pub(crate) car_moves: bool,
    /// The car flipped onto someone standing beside it (D-209's third addition, `moves::Kind::Flip`):
    /// on in the berserk menu at its weight since the owner's "keep and enable the flip even if it
    /// doesn't work all the time" (2026-11-29); `PLAY_SPIDER_CAR_FLIP=0` off (through the menu it
    /// reaches its stand square to the car about half the time, and only the crush rule kills).
    pub(crate) car_flip: bool,
    /// After someone up out of its reach on foot (on a ledge, a roof, a car), it climbs the face
    /// between them the learned way (D-187's second addition, `wall::Learn`); off: it hunts as
    /// before, from the ground.
    pub(crate) climb_up: bool,
    /// Relentless (D-208's sixth addition; the owner, 2026-11-29: "yes, if player is still alive, it
    /// should be relentless"): a spider berserk at a car keeps whoever sat in it as its quarry through
    /// everything (thrown, out, running, into another car), by sight and sound, until they are dead
    /// or lost; `PLAY_SPIDER_RELENTLESS=0` off: the car alone, as before.
    pub(crate) relentless: bool,
    /// Once the door is off, whoever sits by the doorway gripped by a front foot and dragged out
    /// through it (D-208's sixth addition, `drag`); `PLAY_SPIDER_DRAG=0` off: the bite as before.
    pub(crate) drag: bool,
    /// At a car whose door held, it keeps at it while they are alive inside: a foot stabbed
    /// through the glass, kicks at the door, a club beaten on the cab, then a reach through the
    /// way in (D-208's ninth addition, `persist`); `PLAY_SPIDER_PERSIST=0` off: the roof and the
    /// bite as before.
    pub(crate) persist: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Tune {
            wits: true,
            light_hunt: LIGHT_HUNT,
            light_idle: LIGHT_IDLE,
            wait: true,
            flank: true,
            cut: true,
            back: true,
            alleys: true,
            // (`PLAY_SPIDER_TODAY` in a test build: the spider before D-182's wits, for a measure)
            squeeze: !(cfg!(test) && std::env::var("PLAY_SPIDER_TODAY").is_ok()),
            rage: !(cfg!(test) && std::env::var("PLAY_SPIDER_TODAY").is_ok()),
            rip: true,
            poised: true,
            pull_after: crate::rip::PULL_AFTER,
            tear: std::env::var("PLAY_SPIDER_TEAR").map_or(true, |v| v.trim() != "0"),
            moves: std::env::var("PLAY_SPIDER_MOVES").map_or(true, |v| v.trim() != "0"),
            car_moves: std::env::var("PLAY_SPIDER_CAR_MOVES").is_ok_and(|v| v.trim() == "1"),
            car_flip: std::env::var("PLAY_SPIDER_CAR_FLIP").map_or(true, |v| v.trim() != "0"),
            // (off: the first night's pick crumpled at the wall's foot in the town, D-187's second
            // addition; on since D-187's ninth addition, the owner's "let's try the new spider climb out too"; `PLAY_SPIDER_CLIMB_UP=0` off)
            climb_up: std::env::var("PLAY_SPIDER_CLIMB_UP").map_or(true, |v| v.trim() != "0"),
            relentless: std::env::var("PLAY_SPIDER_RELENTLESS").map_or(true, |v| v.trim() != "0"),
            drag: std::env::var("PLAY_SPIDER_DRAG").map_or(true, |v| v.trim() != "0"),
            persist: std::env::var("PLAY_SPIDER_PERSIST").map_or(true, |v| v.trim() != "0"),
        }
    }
}

/// What a spider is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Mode {
    /// Standing: nobody near, home and in the dark.
    #[default]
    Still,
    /// Going home, or to a dark place, nobody near.
    Lurk(Vec3),
    /// After its target, along its route to them.
    Hunt,
    /// After its target from its side, by this point.
    Flank(Vec3),
    /// After its target where they will be.
    Cut(Vec3),
    /// Waiting for its lit target in this dark place.
    Wait(Vec3),
    /// Backing off from a shot to this dark place.
    Back(Vec3),
    /// Holding where its way to its target ends: there is no way to them.
    Hold(Vec3),
}

impl Mode {
    /// Hiding on purpose (waiting in the dark, backing off, holding where its way ends): not
    /// shielded by chance.
    pub(crate) fn hiding(&self) -> bool {
        matches!(self, Mode::Wait(_) | Mode::Back(_) | Mode::Hold(_))
    }
}

/// A spider's wits.
#[derive(Clone, Debug, Default)]
pub(crate) struct Wits {
    pub(crate) mode: Mode,
    pub(crate) route: Route,
    leg: usize,
    /// Where it planned to, when it plans next, and where it was when it last made way.
    goal: Vec3,
    due: u64,
    made_way: (Vec3, u64),
    memory: Vec<Memory>,
    /// Its alley (or where it was put).
    pub(crate) lair: Vec3,
    /// Waiting: until a tick, and not again before one.
    wait_until: u64,
    wait_again: u64,
    /// A shot it has not answered (from where, the tick); backing off until a tick, and not again
    /// before one.
    shot: Option<(Vec3, u64)>,
    back_until: u64,
    back_again: u64,
    /// The dark place it is going to, and for what goal it was found.
    hide: Option<(Vec3, Vec3)>,
    /// Backing out of where it stalled until this tick, and where and when it last stalled
    /// (D-182).
    pub(crate) back_out: u64,
    last_stall: Option<(Vec3, u64)>,
    /// What it knows of the players (spawnzs2; the owner, 2026-11-23: "all creatures should use
    /// sight and sound to see player"): the one it sees or feels now (the player's index), when it
    /// looks again, and a sound it heard or where it last saw someone (the place, since when).
    pub(crate) sensed: Option<usize>,
    look_next: u64,
    pub(crate) heard: Option<(Vec3, u64)>,
    /// Where it last made a metre of way going to it (place, tick), and where it went and found
    /// nothing lately (a sound there not heard again for `BEEN_FOR` s).
    heard_way: (Vec3, u64),
    been: Option<(Vec3, u64)>,
    /// Searching round where it heard or last saw someone, found nobody there: the place and until
    /// when (`SEARCH_FOR`).
    pub(crate) search: Option<(Vec3, u64)>,
    /// Whether `heard` is where it last sensed someone rather than a sound: a spider with a quarry
    /// goes there before any sound it hears (D-208's sixth addition: an engine left running at the
    /// car drew it back from where it last saw a driver run to).
    pub(crate) seen: bool,
    /// For the tests: times it saw or felt someone it had not, lost them, heard something.
    pub(crate) saw: u32,
    pub(crate) lost: u32,
    pub(crate) heard_n: u32,
    /// What it did, for the tests.
    pub(crate) plans: u32,
    pub(crate) waits: u32,
    pub(crate) backs: u32,
    pub(crate) stalls: u32,
}

impl Wits {
    pub(crate) fn at(lair: Vec3) -> Self {
        Wits {
            lair,
            ..Default::default()
        }
    }

    /// Where it last sensed someone, standing at `pos` now, at `tick`: it goes there (D-208's sixth
    /// addition: the quarry just out of the car it was at).
    pub(crate) fn remember(&mut self, at: Vec3, pos: Vec3, tick: u64) {
        self.heard = Some((at, tick));
        self.heard_way = (pos, tick);
        self.search = None;
        self.seen = true;
    }
}

/// A spider's fit on the walk grid: wide, and hating light by `w`.
struct Leggy<'a> {
    light: &'a mut dark::LightMap,
    w: f32,
    squeeze: bool,
    start: Vec3,
    goal: Vec3,
    cap: f32,
}

impl Leggy<'_> {
    /// What a cell costs to walk into, by its room and its light; `None`: not for it.
    fn cost(&mut self, c: (i32, i32), room: u8) -> Option<u32> {
        let tight = room < ROOM_HARD;
        if tight && (room == 0 || !self.free(c)) {
            return None;
        }
        let table = if self.squeeze {
            &ROOM_COST_SQUEEZED
        } else {
            &ROOM_COST
        };
        let mut k = smart::OPEN + table[room as usize] + if tight { TIGHT_COST } else { 0 };
        if self.w > 0.0 {
            let lit = (self.light.at(centre(c)) / LIT).min(1.0);
            k += (self.w * lit * smart::OPEN as f32).round() as u32;
        }
        Some(k)
    }
}

impl Leggy<'_> {
    /// Whether cell `c` is near its start or its goal, where a tight cell is let through.
    fn free(&self, c: (i32, i32)) -> bool {
        let m = centre(c);
        m.distance(self.start.with_y(0.0)) <= FREE_START
            || m.distance(self.goal.with_y(0.0)) <= FREE_GOAL
    }
}

impl Fit for Leggy<'_> {
    fn enter(
        &mut self,
        nav: &mut smart::Nav,
        world: &PhysicsWorld,
        tick: u64,
        c: (i32, i32),
        _cost: u32,
    ) -> Option<Option<u32>> {
        let room = nav.room(world, tick, c)?;
        Some(self.cost(c, room))
    }

    fn cross(&mut self, nav: &smart::Nav, c: (i32, i32), _cost: u32, strict: bool) -> bool {
        let need = if self.free(c) {
            1
        } else if strict {
            ROOM_PULL
        } else {
            ROOM_HARD
        };
        nav.room_known(c).is_some_and(|r| r >= need)
            && (self.w == 0.0 || self.light.at(centre(c)) <= self.cap)
    }

    fn patient(&self) -> bool {
        // (planned round what is not looked at yet, as shut for now: waiting for every tile of
        // its wider window, it stood seconds walking into what was before it)
        false
    }

    fn line(&mut self, a: Vec3, b: Vec3) {
        // (not through light brighter than its ends)
        self.cap = self.light.at(a).max(self.light.at(b)).max(2.0 * dark::DARK) * 1.25;
    }
}

#[cfg(test)]
thread_local! {
    /// `spiders`' time on this thread's CPU: all of it, the ticks, the most in one (µs).
    static COST: std::cell::Cell<(f64, u32, f64)> = const { std::cell::Cell::new((0.0, 0, 0.0)) };
}

/// `spiders`' time on the CPU a tick so far (µs: all, ticks, most), and starts again.
#[cfg(test)]
pub(crate) fn cost_taken() -> (f64, u32, f64) {
    COST.with(|c| c.replace((0.0, 0, 0.0)))
}

/// `spiders` took `us` on the CPU this tick.
#[cfg(test)]
pub(crate) fn cost(us: f64) {
    COST.with(|c| {
        let (all, n, most) = c.get();
        c.set((all + us, n + 1, most.max(us)));
    });
}

/// What the spiders know of the town: how lit it is, how each player moves; their plans this
/// tick, and the knobs a test turns.
pub(crate) struct Den {
    pub(crate) light: dark::LightMap,
    /// Each player's place and velocity, as last seen (smoothed).
    motion: Vec<Option<(Vec3, Vec3)>>,
    budget: (u64, usize, u32),
    pub(crate) tune: Tune,
}

impl Den {
    pub(crate) fn new(city: &city::City) -> Self {
        Den {
            light: dark::LightMap::new(city),
            motion: Vec::new(),
            budget: (u64::MAX, 0, 0),
            tune: Tune::default(),
        }
    }
}

/// A spider sees a player this far (m: as far as it hunted, D-100), any way it faces (eight eyes),
/// in any light, while nothing of the town's structure, no vehicle and nothing loose stands between
/// its eyes and their chest; one it sees it keeps seeing to `SEE_KEEP` times that. It feels anyone
/// within `FEEL` of its middle (`FEEL_UP` up or down: its legs spread 2.3 m). It looks every
/// `LOOK_EVERY` ticks, at one it sees every `WATCH_EVERY`. A sound or the place it lost someone it
/// goes to, letting it go there (within `THERE_SOUND`) or after `LISTEN_FOR` s.
pub(crate) const SEE: f32 = 50.0;
const SEE_KEEP: f32 = 1.25;
pub(crate) const FEEL: f32 = 3.0;
const FEEL_UP: f32 = 2.5;
const LOOK_EVERY: u64 = 15;
const WATCH_EVERY: u64 = 6;
const LISTEN_FOR: f32 = 30.0;
const THERE_SOUND: f32 = 3.0;
/// Going to a sound and making no metre of way in `HEARD_STALL` s, it lets it go; a place it let
/// go is not gone to again for `BEEN_FOR` s (within `BEEN_NEAR` m of it): an engine left running is
/// heard every half second (the zombies' D-107).
const HEARD_STALL: f32 = 8.0;
/// Come to where it heard or last saw someone and found nobody, it searches round there this long
/// (s), going to points `SEARCH_R` m round it in turn, `SEARCH_EACH` s each.
const SEARCH_FOR: f32 = 10.0;
const SEARCH_R: f32 = 5.0;
const SEARCH_EACH: f32 = 2.0;
const BEEN_FOR: f32 = 15.0;
const BEEN_NEAR: f32 = 4.0;

/// A player a spider may hunt: where, how fast they move.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Prey {
    pub(crate) at: Vec3,
    pub(crate) vel: Vec3,
    /// Which player.
    pub(crate) k: usize,
    /// Down: thrown (from a seat, off a bike, knocked down), their body lying or tumbling where
    /// `at` is. Only a spider that has them for its quarry senses them so (D-208's sixth addition:
    /// relentless); the rest find them again when they stand.
    pub(crate) down: bool,
}

/// The way from `a` to `b` along the ground (a unit vector; zero if they are one place).
fn flat_dir(a: Vec3, b: Vec3) -> Vec3 {
    (b - a).with_y(0.0).normalize_or_zero()
}

/// The nearest a segment from `a` to `b` comes to `p` (m).
fn past(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    let d = b - a;
    let t = if d.length_squared() > 1e-6 {
        ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + d * t).distance(p)
}

impl Game {
    /// Each player's place (on foot, or the car they drive), and how fast it moves (smoothed over
    /// a few ticks): the spiders' prey.
    pub(crate) fn prey(&mut self) -> Vec<Prey> {
        let n = self.players.len();
        self.den.motion.resize(n, None);
        let mut out = Vec::new();
        for k in 0..n {
            // (thrown, their body: hunted only by a spider whose quarry they are, D-208's sixth
            // addition)
            let down = match self.players[k].mode {
                crate::Mode::Thrown { body, .. } => pose(&self.world, body).map(|p| p.0),
                _ => None,
            };
            let Some(at) = self.player_spot(k).or(down) else {
                self.den.motion[k] = None;
                continue;
            };
            let vel = match self.den.motion[k] {
                Some((was, v)) if was.distance(at) < 2.0 => {
                    let now = (at - was).with_y(0.0) / DT;
                    v + (now - v) * 0.15
                }
                _ => Vec3::ZERO,
            };
            self.den.motion[k] = Some((at, vel));
            out.push(Prey {
                at,
                vel,
                k,
                down: down.is_some(),
            });
        }
        out
    }

    /// Spider `i`'s plan from `from` to `to`, hating light by `w`, if one is due and this tick's
    /// plans allow (a plan waits for the grid along its way). Whether it planned.
    fn spider_plan(&mut self, i: usize, from: Vec3, to: Vec3, w: f32, force: bool) -> bool {
        let tick = self.tick;
        let wits = &self.spiders[i].wits;
        let moved = (to - wits.goal).with_y(0.0).length() > MOVED;
        if !(force || moved || wits.due <= tick || wits.route.points.is_empty()) {
            return false;
        }
        if self.den.budget.0 != tick {
            self.den.budget = (tick, 0, EXPAND);
        }
        if self.den.budget.1 >= PLANS_A_TICK || self.den.budget.2 < EXPAND / 4 {
            return false;
        }
        if !self.nav.ready_along(from, to) {
            self.nav.work(&self.world, tick);
            return false;
        }
        let half = Vec3::splat(smart::WINDOW_MOST / 2.0);
        let lo = (from.min(to) - Vec3::splat(MARGIN)).max(from - half);
        let hi = (from.max(to) + Vec3::splat(MARGIN)).min(from + half);
        let mine: HashSet<BodyId> = self.spiders[i]
            .spider
            .segments
            .iter()
            .copied()
            .chain([self.spiders[i].spider.torso, self.spiders[i].spider.abdomen])
            .collect();
        let things: Vec<Thing> = self
            .things_in(lo, hi)
            .into_iter()
            .filter(|t| !mine.contains(&t.body))
            .map(|t| Thing {
                body: t.body,
                rect: [
                    t.rect[0] - WIDER,
                    t.rect[1] - WIDER,
                    t.rect[2] + WIDER,
                    t.rect[3] + WIDER,
                ],
            })
            .collect();
        let refuge = self.refuge_rects();
        let wits = &self.spiders[i].wits;
        // (the route it follows kept while clear, if it got there: one to the nearest it could
        // get was kept for ever, the spider walking into what stopped it)
        let keep = !wits.route.straight
            && wits.route.reached
            && (to - wits.goal).with_y(0.0).length() <= MOVED;
        let old: Vec<Vec3> = if keep {
            wits.route.points[wits.leg.min(wits.route.points.len())..].to_vec()
        } else {
            Vec::new()
        };
        let memory = wits.memory.clone();
        let mut fit = Leggy {
            squeeze: self.den.tune.squeeze,
            light: &mut self.den.light,
            w,
            start: from,
            goal: to,
            cap: f32::MAX,
        };
        let Some(route) = smart::plan_for(
            &mut fit,
            &mut self.nav,
            &self.world,
            tick,
            from,
            to,
            &things,
            &memory,
            Some(&old),
            self.den.budget.2,
            &refuge,
            MARGIN,
        ) else {
            self.nav.work(&self.world, tick);
            return false;
        };
        self.den.budget.1 += 1;
        self.den.budget.2 = self.den.budget.2.saturating_sub(route.opened);
        let w = &mut self.spiders[i].wits;
        w.plans += 1;
        w.goal = to;
        w.due = tick + (REPLAN / DT) as u64;
        w.route = route;
        w.route.start = from;
        w.leg = 0;
        true
    }

    /// Which way spider `i` at `at` goes along its route to `goal` (straight at it when the
    /// straight way was clear, or before its first plan); no way made for a while, the cells just
    /// ahead are in its way.
    fn spider_way(&mut self, i: usize, at: Vec3, goal: Vec3) -> Vec3 {
        let tick = self.tick;
        // (short of three legs or more it cannot walk out of anything: it does not back out, and
        // D-61's rule still finds it stuck)
        let maimed = self.spiders[i].legs_lost >= 3;
        let w = &mut self.spiders[i].wits;
        if w.route.points.is_empty() || w.route.straight {
            w.made_way = (at, tick);
            return flat_dir(at, goal);
        }
        let aim = smart::follow(&w.route, &mut w.leg, at, AHEAD);
        if (at - w.made_way.0).with_y(0.0).length() > STALL_MOVE {
            w.made_way = (at, tick);
        } else if tick >= w.made_way.1 + (STALL_FOR / DT) as u64 {
            let ahead = at + flat_dir(at, aim) * 2.5;
            let c = cell_of(ahead);
            // (stalled again where it stalled lately: that way is shut wider and longer, and it
            // tries another, D-182)
            let again = self.den.tune.squeeze
                && w.last_stall.is_some_and(|(p, t)| {
                    p.distance(at) < STALL_AGAIN_NEAR && tick < t + (STALL_AGAIN_FOR / DT) as u64
                });
            let r: i32 = if again { 4 } else { 2 };
            let cells: Vec<(i32, i32)> = (-r..=r)
                .flat_map(|dz| (-r..=r).map(move |dx| (c.0 + dx, c.1 + dz)))
                .collect();
            let secs = if again { BUMPED_AGAIN } else { BUMPED_FOR };
            w.last_stall = Some((at, tick));
            w.memory.push(Memory {
                cells,
                until: tick + (secs / DT) as u64,
            });
            if w.memory.len() > MEMORY_MOST {
                w.memory.remove(0);
            }
            w.made_way = (at, tick);
            w.due = tick;
            w.stalls += 1;
            // (truly stuck: it backs out a little before it tries the new way, D-182)
            if self.den.tune.squeeze && !maimed {
                w.back_out = tick + (BACK_OUT / DT) as u64;
            }
        }
        let d = flat_dir(at, aim);
        if d == Vec3::ZERO {
            flat_dir(at, goal)
        } else {
            d
        }
    }

    /// The nearest place to `from` that `ok` takes (a cell's middle) with `HIDE_ROOM` of room and
    /// in the dark, the way there hating light by `w`, within `HIDE_LOOK` m: `Ok(None)` if there is
    /// none, `Err` while the grid there waits to be looked at (it is wanted).
    fn find_dark(
        &mut self,
        from: Vec3,
        w: f32,
        ok: &dyn Fn(Vec3) -> bool,
    ) -> Result<Option<Vec3>, ()> {
        let tick = self.tick;
        let s = cell_of(from);
        let mut best: HashMap<(i32, i32), u32> = HashMap::new();
        let mut heap = BinaryHeap::new();
        heap.push(std::cmp::Reverse((0u32, s.0, s.1)));
        best.insert(s, 0);
        let mut fit = Leggy {
            squeeze: self.den.tune.squeeze,
            light: &mut self.den.light,
            w,
            start: from,
            goal: from,
            cap: f32::MAX,
        };
        let mut opened = 0;
        while let Some(std::cmp::Reverse((g, x, z))) = heap.pop() {
            let c = (x, z);
            if best.get(&c).is_some_and(|b| *b < g) {
                continue;
            }
            let p = centre(c);
            let (f, _) = self.nav.get(&self.world, tick, c).ok_or(())?;
            let room = self.nav.room(&self.world, tick, c).ok_or(())?;
            // (deep in the dark: its middle stops a little short of the place)
            if room >= HIDE_ROOM && fit.light.at(p) < dark::DARK * DEEP && ok(p) {
                return Ok(Some(p.with_y(f)));
            }
            opened += 1;
            if opened > FLOOD_MOST {
                return Ok(None);
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (x + dx, z + dz);
                if centre(n).distance(from.with_y(0.0)) > HIDE_LOOK {
                    continue;
                }
                let (fnext, cost) = self.nav.get(&self.world, tick, n).ok_or(())?;
                if cost == 0 || (fnext - f).abs() > smart::STEP {
                    continue;
                }
                let r = self.nav.room(&self.world, tick, n).ok_or(())?;
                let Some(k) = fit.cost(n, r) else { continue };
                let gn = g + k;
                if best.get(&n).is_none_or(|b| gn < *b) {
                    best.insert(n, gn);
                    heap.push(std::cmp::Reverse((gn, n.0, n.1)));
                }
            }
        }
        Ok(None)
    }

    /// A shot's rounds from `eye` to `ends`: each living spider a round passed within `SHOT_NEAR`
    /// m of notes it, to back off from (D-100).
    pub(crate) fn rounds_past_spiders(&mut self, eye: Vec3, ends: &[Vec3]) {
        let tick = self.tick;
        for s in self.spiders.iter_mut().filter(|s| s.dead.is_none()) {
            let body: Vec<Vec3> = [s.spider.torso, s.spider.abdomen]
                .iter()
                .filter_map(|b| pose(&self.world, *b).map(|p| p.0))
                .collect();
            if ends
                .iter()
                .any(|e| body.iter().any(|p| past(eye, *e, *p) < SHOT_NEAR))
            {
                s.wits.shot = Some((eye, tick));
            }
        }
    }

    /// Spider `i` at `at` deciding, with `prey` the one it hunts (none: nobody near) and `side`
    /// its flank (-1, 0 or 1; none when it hunts alone): the way it is told and how fast (a share
    /// of its top speed).
    pub(crate) fn prowl(
        &mut self,
        i: usize,
        at: Vec3,
        prey: Option<Prey>,
        side: Option<(f32, Vec3)>,
    ) -> (Vec3, f32) {
        let tick = self.tick;
        let tune = self.den.tune;
        let close = |d: f32| {
            crate::spider::CLOSE_SPEED
                + (1.0 - crate::spider::CLOSE_SPEED) * (d / crate::spider::FULL_FROM).min(1.0)
        };
        self.spiders[i].wits.memory.retain(|m| m.until > tick);
        let Some(p) = prey else {
            // nobody near: home along the dark, or into the dark; the grid about it looked at
            // meanwhile, for when someone comes
            self.spiders[i].wits.shot = None;
            if tick % 30 == 0 {
                let tile = 8.0;
                let r = (WARM / tile).ceil() as i32;
                for dz in -r..=r {
                    for dx in -r..=r {
                        let q = at + Vec3::new(dx as f32, 0.0, dz as f32) * tile;
                        if (q - at).length() <= WARM {
                            self.nav.want_later(cell_of(q));
                        }
                    }
                }
            }
            // (in the dark it stays; lit, to the nearest dark place, or home if there is none
            // near: walked home across the lit town from wherever it lost its prey, a spider set
            // down in the dark spent less than a third of its time there, D-100)
            let lair = self.spiders[i].wits.lair;
            let goal = if self.den.light.dark(at) {
                self.spiders[i].wits.hide = None;
                None
            } else {
                let kept = self.spiders[i]
                    .wits
                    .hide
                    .map(|h| h.0)
                    .filter(|h| (*h - at).with_y(0.0).length() <= HIDE_LOOK);
                match kept {
                    Some(h) => Some(h),
                    None => match self.find_dark(at, tune.light_idle, &|_| true) {
                        Ok(found) => {
                            let h = found.unwrap_or(lair);
                            self.spiders[i].wits.hide = Some((h, at));
                            Some(h)
                        }
                        Err(()) => None,
                    },
                }
            };
            // (on until its middle is in the dark: stopped short of the place found, a spider stood
            // at a lamp pool's edge, lit)
            let Some(goal) = goal.filter(|g| (*g - at).with_y(0.0).length() > ARRIVE) else {
                self.spiders[i].wits.mode = Mode::Still;
                return (self.spiders[i].dir, 0.0);
            };
            self.spiders[i].wits.mode = Mode::Lurk(goal);
            self.spider_plan(i, at, goal, tune.light_idle, false);
            return (self.spider_way(i, at, goal), PROWL);
        };
        let gap = (p.at - at).with_y(0.0).length();
        // shot at: back off into the dark, then come again
        if let Some((from, when)) = self.spiders[i].wits.shot.take() {
            let w = &mut self.spiders[i].wits;
            if tune.back && tick >= w.back_again {
                w.back_until = when + (BACK_FOR / DT) as u64;
                w.back_again = when + (BACK_AGAIN / DT) as u64;
                w.backs += 1;
                let far = |q: Vec3| (q - from).with_y(0.0).length() >= BACK_TO;
                let spot = self
                    .find_dark(at, tune.light_hunt, &far)
                    .ok()
                    .flatten()
                    .unwrap_or(at + flat_dir(from, at) * BACK_TO);
                self.spiders[i].wits.mode = Mode::Back(spot);
            }
        }
        if let Mode::Back(spot) = self.spiders[i].wits.mode {
            if tick < self.spiders[i].wits.back_until {
                if (spot - at).with_y(0.0).length() <= THERE {
                    return (flat_dir(at, p.at), 0.0);
                }
                self.spider_plan(i, at, spot, tune.light_hunt, false);
                return (self.spider_way(i, at, spot), 1.0);
            }
            self.spiders[i].wits.mode = Mode::Hunt;
        }
        // its target in the light: waited for in the dark near them, a while
        let lit = self.den.light.at(p.at) >= BRIGHT;
        let w = &self.spiders[i].wits;
        let waiting = matches!(w.mode, Mode::Wait(_));
        if tune.wait && lit && gap < AMBUSH && gap > POUNCE {
            if !waiting && tick >= w.wait_again {
                let near = |q: Vec3| {
                    let d = (q - p.at).with_y(0.0).length();
                    (WAIT_NEAR..=WAIT_FAR).contains(&d)
                };
                match self.find_dark(at, tune.light_hunt, &near) {
                    Ok(Some(spot)) => {
                        let w = &mut self.spiders[i].wits;
                        w.mode = Mode::Wait(spot);
                        w.wait_until = tick + (WAIT_MOST / DT) as u64;
                        w.waits += 1;
                    }
                    // (nowhere dark near them: it comes, and looks again later)
                    Ok(None) => {
                        self.spiders[i].wits.wait_again = tick + (WAIT_AGAIN / DT) as u64;
                    }
                    Err(()) => {}
                }
            }
            if let Mode::Wait(spot) = self.spiders[i].wits.mode {
                if tick < self.spiders[i].wits.wait_until {
                    if (spot - at).with_y(0.0).length() <= THERE {
                        return (flat_dir(at, p.at), 0.0);
                    }
                    self.spider_plan(i, at, spot, tune.light_hunt, false);
                    return (self.spider_way(i, at, spot), 1.0);
                }
            }
        }
        if waiting {
            let w = &mut self.spiders[i].wits;
            w.wait_again = tick + (WAIT_AGAIN / DT) as u64;
            w.mode = Mode::Hunt;
        }
        // from its side, or where they will be, or at them
        let mut goal = p.at;
        let mut mode = Mode::Hunt;
        if let Some((sign, from)) = side.filter(|_| tune.flank && gap > FLANK_NEAR) {
            let way = flat_dir(p.at, from);
            let f = p.at + Quat::from_rotation_y(sign * FLANK_ANGLE) * way * FLANK_R;
            if let Some(f) = self.open_near(f) {
                goal = f;
                mode = Mode::Flank(f);
            }
        } else if tune.cut && p.vel.length() > CUT_FROM && gap > POUNCE {
            let mut lead = (gap / PACE).min(LEAD_MOST);
            let mut ahead = p.at + p.vel * lead;
            for _ in 0..2 {
                lead = ((ahead - at).with_y(0.0).length() / PACE).min(LEAD_MOST);
                ahead = p.at + p.vel * lead;
            }
            if let Some(a) = self.open_near(ahead) {
                goal = a;
                mode = Mode::Cut(a);
            }
        }
        self.spiders[i].wits.mode = mode;
        self.spider_plan(i, at, goal, tune.light_hunt, false);
        // (no way to them: at the nearest it can get, it waits there)
        let r = &self.spiders[i].wits.route;
        if !r.reached && !r.straight && gap > crate::stuck::NEAR {
            if let Some(end) = r.points.last().copied() {
                if (end - at).with_y(0.0).length() <= THERE {
                    self.spiders[i].wits.mode = Mode::Hold(end);
                    return (flat_dir(at, p.at), 0.0);
                }
            }
        }
        (self.spider_way(i, at, goal), close(gap))
    }

    /// Spider `i` at `at`, spawned and berserk (D-177's addition; the owner, 2026-11-15: "zombies and
    /// spiders should be spawnable, and they should be in berserk/run mode quickly"), after someone
    /// on foot at `goal`: its eyes hot, and at them along a route that takes no account of the
    /// light (no waiting in the dark, no flanking, no backing off when shot at), coming on as its
    /// hunt does (`CLOSE_SPEED` near, full speed from `FULL_FROM`). With the wits off, straight at
    /// them.
    pub(crate) fn berserk_way(&mut self, i: usize, at: Vec3, goal: Vec3) -> (Vec3, f32) {
        self.berserk_eyes(i);
        let gap = (goal - at).with_y(0.0).length();
        let speed = crate::spider::CLOSE_SPEED
            + (1.0 - crate::spider::CLOSE_SPEED) * (gap / crate::spider::FULL_FROM).min(1.0);
        if !self.den.tune.wits {
            return (flat_dir(at, goal), speed);
        }
        let w = &mut self.spiders[i].wits;
        w.mode = Mode::Hunt;
        w.shot = None;
        self.spider_plan(i, at, goal, 0.0, false);
        // (no way to them: at the nearest it can get, it holds there, as its hunt does)
        let r = &self.spiders[i].wits.route;
        if !r.reached && !r.straight && gap > crate::stuck::NEAR {
            if let Some(end) = r.points.last().copied() {
                if (end - at).with_y(0.0).length() <= THERE {
                    self.spiders[i].wits.mode = Mode::Hold(end);
                    return (flat_dir(at, goal), 0.0);
                }
            }
        }
        (self.spider_way(i, at, goal), speed)
    }

    /// Before the spiders decide, each tick (spawnzs2; the owner, 2026-11-23: "all creatures should
    /// use sight and sound to see player"): who each living spider sees or feels of `prey` (those
    /// outside the hospital's refuge), and what it hears of this tick's sounds while it senses
    /// nobody; losing someone, the place it last saw them is a sound it goes to.
    pub(crate) fn spider_senses(&mut self, prey: &[Prey]) {
        let tick = self.tick;
        let noises = std::mem::take(&mut self.ears.last);
        let walls = self.settings.get(crate::settings::K::HearWalls);
        let refuge = self.refuge();
        let mut told: Vec<(usize, Vec3, Vec3)> = Vec::new();
        let out: Vec<&Prey> = prey
            .iter()
            .filter(|p| !refuge.is_some_and(|r| r.has(p.at)))
            .collect();
        for i in 0..self.spiders.len() {
            let s = &self.spiders[i];
            if s.dead.is_some() || s.told.is_some() {
                self.spiders[i].wits.sensed = None;
                continue;
            }
            let (pos, rot, _, _) = s.spider.torso_state(&self.world);
            if !pos.is_finite() {
                continue;
            }
            let eye = pos + rot * Vec3::new(0.0, 0.12, lab::spider::CEPH_HALF.z);
            let was = s.wits.sensed;
            let flat = |p: &Prey| (p.at - pos).with_y(0.0).length();
            // (with a quarry it has them alone in mind, and senses them down as well: D-208's sixth
            // addition; else nobody down)
            let quarry = s
                .rage
                .quarry
                .and_then(|id| self.players.iter().position(|p| p.id == id));
            let out: Vec<&Prey> = out
                .iter()
                .copied()
                .filter(|p| match quarry {
                    Some(q) => p.k == q,
                    None => !p.down,
                })
                .collect();
            // touch: anyone within its legs' reach
            let felt = out
                .iter()
                .filter(|p| flat(p) < FEEL && (p.at.y - pos.y).abs() < FEEL_UP)
                .min_by(|a, b| flat(a).total_cmp(&flat(b)))
                .map(|p| p.k);
            let mut now = felt;
            if now.is_none() {
                let keeps = was.filter(|k| out.iter().any(|p| p.k == *k));
                if tick < s.wits.look_next {
                    // (between looks: one it sees is followed where they are now)
                    now = keeps;
                } else {
                    let mut order: Vec<&Prey> = out
                        .iter()
                        .copied()
                        .filter(|p| {
                            flat(p) <= SEE * if Some(p.k) == keeps { SEE_KEEP } else { 1.0 }
                        })
                        .collect();
                    order.sort_by(|a, b| {
                        let first = |p: &Prey| Some(p.k) == keeps;
                        first(b).cmp(&first(a)).then(flat(a).total_cmp(&flat(b)))
                    });
                    let mine: Vec<BodyId> = [s.spider.torso, s.spider.abdomen]
                        .into_iter()
                        .chain(s.spider.segments.iter().copied())
                        .collect();
                    for p in order {
                        let (chest, mut skip) = self.chest_of(p.k, p.at);
                        skip.extend(mine.iter().copied());
                        // (any of them it can see: their chest, or their head over a car's roof)
                        let head = (self.players[p.k].character.is_some())
                            .then(|| p.at + Vec3::Y * (HEIGHT - 0.1));
                        if self.sees_point(eye, chest, &skip)
                            || head.is_some_and(|h| self.sees_point(eye, h, &skip))
                        {
                            now = Some(p.k);
                            break;
                        }
                    }
                    self.spiders[i].wits.look_next = tick
                        + if now.is_some() {
                            WATCH_EVERY
                        } else {
                            LOOK_EVERY
                        };
                }
            }
            let w = &mut self.spiders[i].wits;
            if now.is_some() && now != was {
                w.saw += 1;
            }
            if let (Some(k), None) = (was, now) {
                // (lost: to where it last saw them)
                if let Some(p) = prey.iter().find(|p| p.k == k) {
                    w.heard = Some((p.at, tick));
                    w.heard_way = (pos, tick);
                    w.seen = true;
                    w.lost += 1;
                }
            }
            w.sensed = now;
            if now.is_some() {
                w.heard = None;
                w.seen = false;
                w.search = None;
                continue;
            }
            // a sound heard there, long enough, or no way made to it: let go
            if (pos - w.heard_way.0).with_y(0.0).length() > 1.0 {
                w.heard_way = (pos, tick);
            }
            if let Some((at, since)) = w.heard
                && ((at - pos).with_y(0.0).length() < THERE_SOUND
                    || tick >= since + (LISTEN_FOR / DT) as u64
                    || tick >= w.heard_way.1.max(since) + (HEARD_STALL / DT) as u64)
            {
                // (there, nobody: it searches round it a while)
                if (at - pos).with_y(0.0).length() < THERE_SOUND {
                    w.search = Some((at, tick + (SEARCH_FOR / DT) as u64));
                }
                w.heard = None;
                w.seen = false;
                w.been = Some((at, tick));
            }
            if w.search.is_some_and(|(_, until)| tick >= until) {
                w.search = None;
            }
            let been = w.been.filter(|b| tick < b.1 + (BEEN_FOR / DT) as u64);
            // what it hears now: the nearest sound that reaches it (walls muffle)
            let heard = noises
                .iter()
                .filter(|n| !been.is_some_and(|b| b.0.distance(n.at) < BEEN_NEAR))
                .filter(|n| {
                    let d = (n.at - pos).with_y(0.0).length();
                    d <= n.reach
                        && (d <= n.reach * walls || self.clear_sight(n.at + Vec3::Y * 0.3, eye))
                })
                .min_by(|a, b| {
                    (a.at - pos)
                        .with_y(0.0)
                        .length()
                        .total_cmp(&(b.at - pos).with_y(0.0).length())
                })
                .map(|n| {
                    #[cfg(test)]
                    if std::env::var("SPAWNZS2_TRACE").is_ok() {
                        eprintln!(
                            "TRACE spider {i} heard {} at {:?}, {:.0} m",
                            n.what, n.at, n.reach
                        );
                    }
                    n.at
                });
            // (a spider with a quarry goes first to where it last sensed them, D-208's sixth
            // addition)
            let keeps = quarry.is_some() && {
                let w = &self.spiders[i].wits;
                w.seen && w.heard.is_some()
            };
            if let Some(at) = heard.filter(|_| !keeps) {
                let w = &mut self.spiders[i].wits;
                w.seen = false;
                if w.heard.is_none() {
                    w.heard_way = (pos, tick);
                }
                w.heard = Some((at, tick));
                w.search = None;
                w.heard_n += 1;
                told.push((i, at, eye));
            }
        }
        // (one that heard something shows it to the spiders that see it and sense nobody, as the
        // smart zombies pass on what they heard, D-105: no telepathy, and only once)
        for (i, at, eye) in told {
            for j in 0..self.spiders.len() {
                let o = &self.spiders[j];
                if j == i || o.dead.is_some() || o.told.is_some() || o.wits.sensed.is_some() {
                    continue;
                }
                if o.wits.heard.is_some() {
                    continue;
                }
                let (p, q, _, _) = o.spider.torso_state(&self.world);
                let other = p + q * Vec3::new(0.0, 0.12, lab::spider::CEPH_HALF.z);
                if other.distance(eye) <= SEE && self.clear_sight(eye, other) {
                    let w = &mut self.spiders[j].wits;
                    w.heard = Some((at, tick));
                    w.heard_way = (p, tick);
                    w.search = None;
                    w.heard_n += 1;
                }
            }
        }
    }

    /// Where spider `i` goes searching now (spawnzs2): round the place it searches, a point in
    /// turn; none while it searches nowhere.
    pub(crate) fn search_point(&self, i: usize) -> Option<Vec3> {
        let (at, until) = self.spiders[i].wits.search?;
        let left = until.saturating_sub(self.tick) as f32 * DT;
        let n = ((SEARCH_FOR - left) / SEARCH_EACH).floor();
        let a = n * std::f32::consts::FRAC_PI_2 + i as f32;
        Some(at + Vec3::new(a.sin(), 0.0, a.cos()) * SEARCH_R)
    }

    /// Where a spider looks at player `k` standing at `at` (their chest on foot; a car's middle), and
    /// what its look passes through (their own bodies: the car they sit in, their character's).
    pub(crate) fn chest_of(&self, k: usize, at: Vec3) -> (Vec3, Vec<BodyId>) {
        let p = &self.players[k];
        match p.character {
            Some(c) => {
                let inner = self.world.character(c).ok().and_then(|c| c.inner_body());
                (
                    at + Vec3::Y * crate::eyes::CHEST,
                    inner.into_iter().collect(),
                )
            }
            None => {
                let mut skip = self.own_bodies(k);
                if let Some(crate::seats::Car::Jolt(slot)) = self.aboard(k) {
                    skip.extend(self.car_bodies(slot));
                }
                // (down: their body itself, a little over its middle, D-208's sixth addition)
                if let crate::Mode::Thrown { body, .. } = p.mode {
                    skip.push(body);
                    return (at + Vec3::Y * 0.2, skip);
                }
                (at + Vec3::Y * 0.5, skip)
            }
        }
    }

    /// Spider `i` at `at` going to a sound it heard (or where it last saw someone) at `goal`, along
    /// its route hating light by `w` (spawnzs2): the way.
    pub(crate) fn seek_way(&mut self, i: usize, at: Vec3, goal: Vec3, w: f32) -> Vec3 {
        if !self.den.tune.wits {
            return flat_dir(at, goal);
        }
        self.spiders[i].wits.mode = Mode::Hunt;
        self.spider_plan(i, at, goal, w, false);
        self.spider_way(i, at, goal)
    }

    /// A cell near `p` (within 4 m) a spider fits, if the grid there is looked at.
    fn open_near(&mut self, p: Vec3) -> Option<Vec3> {
        let c = cell_of(p);
        for r in 0..=8i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    let n = (c.0 + dx, c.1 + dz);
                    if self.nav.room_known(n).is_some_and(|k| k >= HIDE_ROOM) {
                        return Some(centre(n).with_y(self.nav.known(n).map_or(0.0, |f| f.0)));
                    }
                }
            }
        }
        None
    }

    /// A dark alley's place for a spider (its middle, and facing along it toward the end nearer
    /// the town's middle), the alleys in turn: one no other spider stands within `LAIR_TAKEN` m of
    /// (`taken`), the farthest from every player (`away`) and at least `crate::spider::PLACE_FROM`
    /// from them if one is; a second spider in one alley stands a quarter of it from its middle.
    /// None with the alleys off (a test) or none free.
    pub(crate) fn lair_for(&self, taken: &[Vec3], away: &[Vec3]) -> Option<(Vec3, f32)> {
        if !self.den.tune.alleys {
            return None;
        }
        let mut spots: Vec<(Vec3, Vec3)> = Vec::new();
        for a in &self.city.alleys {
            let along = (a.ends[1] - a.ends[0]).with_y(0.0);
            // (facing the end nearer the middle of town)
            let way = if a.ends[1].length() < a.ends[0].length() {
                along.normalize_or_zero()
            } else {
                -along.normalize_or_zero()
            };
            spots.push((a.middle(), way));
        }
        for a in &self.city.alleys {
            let along = a.ends[1] - a.ends[0];
            if along.length() >= 2.0 * LAIR_TAKEN {
                let way = if a.ends[1].length() < a.ends[0].length() {
                    along.normalize_or_zero()
                } else {
                    -along.normalize_or_zero()
                };
                spots.push((a.middle() + way * (along.length() / 4.0), way));
            }
        }
        let free: Vec<(Vec3, Vec3)> = spots
            .into_iter()
            .filter(|(p, _)| {
                taken
                    .iter()
                    .all(|t| (*t - *p).with_y(0.0).length() > LAIR_TAKEN)
            })
            .collect();
        let far = |p: Vec3| {
            away.iter()
                .map(|q| (*q - p).with_y(0.0).length())
                .fold(f32::INFINITY, f32::min)
        };
        let pick = free
            .iter()
            .find(|(p, _)| far(*p) >= crate::spider::PLACE_FROM)
            .or_else(|| free.iter().max_by(|a, b| far(a.0).total_cmp(&far(b.0))))?;
        Some((pick.0, pick.1.x.atan2(pick.1.z)))
    }

    /// Where no spider is made: the car lot's ground and the hospital's refuge (D-86).
    pub(crate) fn spider_avoid(&self) -> Vec<[f32; 4]> {
        self.city
            .lot
            .as_ref()
            .map_or(Vec::new(), |l| l.ground.clone())
            .into_iter()
            .chain(self.refuge_rects())
            .collect()
    }
}

impl Game {
    /// The alleys' walls (`city::AlleyMark`), static, as the city's boxes are, made at the first
    /// step, after everything the town and a scene make, so every body made before them is made
    /// as it was (D-100: made with the town, after the hospital's, they moved every body a test
    /// made after along, and the walled-off zombie of D-61 no longer died there).
    pub(crate) fn make_alleys(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let n = self.city.alley_parts;
        // (the raised places come after them, D-116)
        let len = self.city.parts.len()
            - self.city.track_parts
            - self.city.last_parts
            - self.city.raised_parts;
        for j in len - n..len {
            if let city::Part::Box { b, .. } = &self.city.parts[j] {
                let half = Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
                let c = Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
                let body = self.world.create_body(
                    &Shape::new_box(half.max(Vec3::splat(0.02)).into())?,
                    &BodySettings::new_static().position(v3(c)).friction(0.8),
                )?;
                // (a plot re-made takes it away, D-176)
                self.town.bodies.insert(j, body);
            }
        }
        Ok(())
    }
}
