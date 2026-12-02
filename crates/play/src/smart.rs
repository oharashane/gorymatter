//! Smart zombies (D-89). The owner, 2026-11-04: "let's improve the zombies individually first, i
//! think we're need to make some smarter, some zombies that are dumb and trip over obvious stuff
//! is funny, but to keep a challenge other zombies should see that and find new routes, perhaps
//! climb, probe weaknesses, etc".
//!
//! - **Born smart or dumb.** Each zombie made is drawn smart with the world's `smart_share` (a
//!   quarter to start), from a stream of the seed's own, so every other draw is as it was. A dumb
//!   one walks straight at whoever it is after, as every zombie did; a smart one plans.
//! - **The map** (`Nav`): the town's solid structure as a walk grid of `CELL` m, looked at from
//!   the physics world itself (the static layer: buildings, walls, kerbs, the hospital, the
//!   wrecks), a tile of `TILE` cells at a time, only where a smart one needs it, at most
//!   `CELLS_A_TICK` cells a tick. A cell is open when the ground under it is found and nothing
//!   solid stands in the body's column above it; a step between two cells higher than `STEP` (what
//!   a zombie gets over, measured: step 5 of D-89) cannot be walked; a cell beside one that cannot
//!   costs more (`NEAR_WALL`), so a route keeps off walls.
//! - **Routes** (`plan`): A* over the grid in a window about the zombie and its target, at most
//!   `PLANS_A_TICK` plans and `EXPAND_MOST` cells a tick between them (the rest wait their turn),
//!   each smart one again every `REPLAN` s or when its target has moved `MOVED` m; a plan waits
//!   for the grid along its way. What moves (cars, crates, anything loose) is seen live as each
//!   plan is made, by its bounds, and costs `LIVE` a cell to go through: a way round it is taken
//!   unless it is far longer. A route is pulled straight where the grid sees from one point to the
//!   next, kept while clear unless a new one is much shorter (`KEEP`), and followed from its
//!   nearest point toward a point `AHEAD` m on; the wish turns at `TURN` rad/s at most.
//! - **Watching** (`watch_falls`): a zombie that falls on its feet is seen to fall by each smart
//!   one within `SEE` m that faces it (`FACING`) with nothing of the town's solid structure between
//!   their heads and its middle (no telepathy), and by itself. It remembers what was there: the
//!   spot, and whatever stood proud of the ground along its last second's way, a narrow thing
//!   whole by its bounds (`NARROW`, `LONG`); for `REMEMBER` s that costs it `HAZARD` a cell.
//! - **Probing** (`Probe`): when the best way to its target goes through something loose (no way
//!   round), it goes to it and pushes at it in turn at up to `SPOTS` places along it, `SPACING` m
//!   apart, `PUSH_FOR` s each, and notices how far what it pushed moved; the first place that
//!   gives `GIVES` m, or the one that gave most, is where it goes back to and keeps pushing, until
//!   a way through opens.
//! - **The tell**: a smart one that turns off the straight way to take a route stands a moment to
//!   look first (`LOOK` s, its wish toward its target and then the way it chose), at most every
//!   `LOOK_AGAIN` s; and before it starts probing.
//!
//! - **Intercepting** (D-105, `meet`): one that sees a player moving faster than `MEET_FROM` m/s
//!   heads for where they will be, not where they are: where its own pace meets theirs on their
//!   course, at most `LEAD_MOST` s and `LEAD_FAR` m ahead of them and less as they turn; going
//!   faster than it can catch, where they pass it nearest. The point moves as they turn, and it
//!   plans again when it has moved `MOVED` m.
//! - **Surrounding** (D-105, `ring_goals`): smart ones after the same player share out the ways
//!   round them: on a ring, each keeps to its own side and those that come from one side spread
//!   out to `SPREAD` apart round the player (at most a full ring between them), going round to a
//!   point `RING_R` m from them that way until within `RING_NEAR` m; round where they will be
//!   when one of them sees them move. Dumb ones beeline.
//! - **Hearing** (D-105, `hear.rs`): one with nobody in its reach that hears a sound goes to where
//!   it was heard (`Wits::heard`).
//!
//! It steers only by its brain's wish and the gait it asks for (D-03): nothing is placed, slid or
//! turned by hand. The hospital's refuge steers over it there (D-86).

use super::*;
use std::collections::BinaryHeap;

/// The grid's cell, m.
pub(crate) const CELL: f32 = 0.5;
/// A tile's side, cells.
const TILE: i32 = 16;
/// The grid's extent, tiles: x from `-ORIGIN` tiles, z the same, `TILES_X` by `TILES_Z` (−512 to
/// 1,536 m east, −512 to 512 m north: the town and the far floor the tests use).
const ORIGIN: i32 = 64;
const TILES_X: i32 = 256;
const TILES_Z: i32 = 128;
/// A cell is looked at down its middle from this height (m: over a zombie's head) to `BOTTOM`.
/// A canopy over head height is not seen.
const TOP: f32 = 2.0;
const BOTTOM: f32 = -3.0;
/// The body's column checked over a cell's floor (m).
const COLUMN_GAP: f32 = 0.03;
const COLUMN: f32 = 1.7;
/// The highest step between two cells a zombie is sent over (m). Measured (D-89 step 5), a
/// zombie walking at a sharp step up got onto it 10 of 10 times at 0.1 m, 9 at 0.15, 7 at 0.2, 3
/// at 0.25 and 0.3, none at 0.4; a step over `STEP_DEAR` costs `STEP_COST` more.
pub(crate) const STEP: f32 = 0.2;
const STEP_DEAR: f32 = 0.15;
const STEP_COST: u32 = 60;
/// The highest step up a smart zombie that steps up (D-108, `stepup`) is sent over (m), from
/// `stepup::LOW`: what its step-up got onto in the town's measure (D-108's addition). Only a sharp
/// step (level a cell before it and a cell past it), crossed square along the grid, and costing
/// `CLIMB_COST` more (a way round up to 8 m longer is taken instead); a slope that steep is not
/// climbed, and a step between `STEP` and `stepup::LOW` is neither walked nor stepped up.
pub(crate) const CLIMB: f32 = 0.5;
const CLIMB_COST: u32 = 160;
/// A climber may be sent down a sharp step as deep as `CLIMB` too, at `DROP_COST` more (as much as
/// where it saw a fall): walking off one 0.25 to 0.6 m deep, the walks fell 7 to 18 times in 10
/// crossings (D-108's addition), and there is no step down, so it is a way down taken only when
/// there is no other; without it, one that stepped up onto a place with no other way down would be
/// held there.
const DROP_COST: u32 = 300;
/// A cell's cost to walk into (tenths): open, beside one shut or a step it cannot take, a cell
/// further off (within `RING`): a route keeps 1 to 1.5 m off a wall where it can (a walker 0.75 m
/// off a wall fell beside it three times, its arms swinging).
pub(crate) const OPEN: u32 = 10;
const NEAR_WALL: [u32; 3] = [40, 25, 15];
const RING: i32 = 3;
/// Extra cost of a cell something loose stands in, and one remembered as where someone fell.
const LIVE: u32 = 300;
const HAZARD: u32 = 300;
/// Loose things are seen this much bigger than their bounds (m: a body's half width).
const INFLATE: f32 = 0.3;
/// A loose thing lower than this over the ground (m) is not in the way; nor one whose bounds
/// start this high over it (overhead).
const LIVE_LOW: f32 = 0.25;
const LIVE_HIGH: f32 = 1.6;
/// Near its start and its goal (m) nothing loose counts: it may be touching something, and its
/// target may stand by a car.
const FREE_START: f32 = 1.0;
const FREE_GOAL: f32 = 1.5;
/// A plan's window: about its start and goal, this much more (m), at most `WINDOW_MOST` m a side.
pub(crate) const MARGIN: f32 = 24.0;
pub(crate) const WINDOW_MOST: f32 = 160.0;
/// Most cells the plans of one tick open between them (in the town, 24,000 opened for a goal no
/// route reached took 5 ms; a plan opened 1,755 on average, in 358 µs), and the fewest a plan
/// is begun with; plans a tick; cells of the grid looked at a tick (a tile with its ring is 484),
/// tiles waiting to be.
const EXPAND_MOST: u32 = 12_000;
const EXPAND_LEAST: u32 = 2_000;
const PLANS_A_TICK: usize = 2;
const CELLS_A_TICK: u32 = 128;
const WANTED_MOST: usize = 160;
/// A plan begins once the grid is looked at along its way and this far either side (m).
const ALONG: f32 = 16.0;
/// Plans again every this long (s), sooner when its target has moved `MOVED` m from where it
/// planned to.
const REPLAN: f32 = 2.0;
const MOVED: f32 = 3.0;
/// The search's guess of the cost left is the distance left at this many times an open cell's
/// cost: a route found may be a little longer than the shortest, found opening fewer cells.
const GREED: u32 = 2;
/// A route is pulled straight within `PULL_FAR` cells of its start, a leg at most `PULL_MOST`
/// cells; beyond, it keeps every `PULL_STEP`th cell.
const PULL_FAR: usize = 120;
const PULL_MOST: usize = 48;
const PULL_STEP: usize = 4;
/// A new route is taken over the one it follows, still clear, only when it is shorter than
/// this share of it.
const KEEP: f32 = 0.8;
/// Within this of its target (m) it walks straight at them, as a dumb one does.
const CLOSE: f32 = 2.5;
/// The wish aims this far along the route from its nearest point (m).
const AHEAD: f32 = 1.5;
/// The fastest its wish turns toward the way along its route, rad/s (`Tune::turn`); setting off
/// (from a look, or up again after a fall) it turns from the way its chest faces. Measured round
/// D-61's wall (D-89, 22 approaches each): at 1.5 rad/s, D-86's pace, the walkers swung wide into
/// the wall, 2 died stuck; at once none did, nor at 3 rad/s, which fell least. Turned about at once,
/// a walker fell (D-86).
pub(crate) const TURN: f32 = 3.0;
/// Not having gone `STALL_MOVE` m in `STALL_FOR` s on its feet following a route, it remembers
/// the cells just ahead as in the way for `BUMPED_FOR` s.
const STALL_FOR: f32 = 4.0;
const STALL_MOVE: f32 = 0.8;
const BUMPED_FOR: f32 = 20.0;
/// It sees a fall this far off (m), within this of the way its chest faces (cosine: 110°).
pub(crate) const SEE: f32 = 30.0;
pub(crate) const FACING: f32 = -0.34;
/// What it remembers of a fall, and for how long (s); the most remembered at once.
const REMEMBER: f32 = 60.0;
const MEMORY_MOST: usize = 12;
/// The spot of a fall, remembered as cells within this of its last second's way (m).
const SPOT: f32 = 1.0;
/// What stood this much proud of the ground it walked on (m) is what tripped it, looked for
/// every `TRIP_LOOK` m along its last second's way from `TRIP_BEFORE` before it to `TRIP_AFTER`
/// past where it fell, and `TRIP_SIDE` either side (m); remembered whole when it is `NARROW` m
/// across at most and `LONG` m long.
const PROUD: f32 = 0.04;
const TRIP_LOOK: f32 = 0.1;
const TRIP_BEFORE: f32 = 0.75;
const TRIP_AFTER: f32 = 0.5;
const TRIP_SIDE: f32 = 0.3;
const NARROW: f32 = 1.5;
const LONG: f32 = 30.0;
/// Stands to look this long (s), at most every `LOOK_AGAIN` s, when its route turns off the
/// straight way by more than `LOOK_TURN` (cosine: 50°).
const LOOK: f32 = 1.0;
const LOOK_AGAIN: f32 = 10.0;
const LOOK_TURN: f32 = 0.64;
/// Probing: begun within `PROBE_NEAR` m of what is in its way; up to `SPOTS` places `SPACING` m
/// apart within `PROBE_REACH` m of where its route meets it, nearest first; going to each along a
/// route at most `GO_MOST` s, pushing `PUSH_FOR` s; a place whose things moved `GIVES` m is the
/// weak point at once, else the one whose things moved most (pushed 3 s in D-89's pen, a 10 kg
/// crate between 200 kg ones moved 2.7 cm, the heavy ones under 2 mm; with five places, 8 s to
/// get to each, 4 s pushing and 0.15 m to give, it chose a place in 5 of 16 approaches within
/// 90 s, 79 s in on average); it looks again after `PROBE_AGAIN` s of pushing at the one it
/// chose. Its clock stands while it is down.
const PROBE_NEAR: f32 = 5.0;
const SPOTS: usize = 4;
const SPACING: f32 = 1.5;
const PROBE_REACH: f32 = 8.0;
const GO_MOST: f32 = 6.0;
/// Not at the place to push at when its time to get there is up, it pushes only within this (m).
const NEAR_SPOT: f32 = 1.5;
const PUSH_FOR: f32 = 3.0;
const GIVES: f32 = 0.05;
const PROBE_AGAIN: f32 = 20.0;
/// Intercepting (D-105): a player moving faster than `MEET_FROM` m/s, seen (nothing of the town's
/// solid structure between its head and their chest, looked at every `SIGHT_EVERY` ticks), is met
/// at most `LEAD_MOST` s and `LEAD_FAR` m ahead of where they are, as far as they keep their course:
/// their motion smoothed over about `COURSE_EASE` ticks is their course, over `STEP_EASE` ticks how
/// they move now, and the lead shrinks as the two part (zigzagging across in front of it at 45°
/// every 1.5 s, a player was met worse than chased while the lead followed each leg; D-105 has the
/// leads measured). Its own pace is how fast it went over its last second, at least `PACE_LEAST`
/// m/s.
const MEET_FROM: f32 = 1.0;
pub(crate) const LEAD_MOST: f32 = 6.0;
pub(crate) const LEAD_FAR: f32 = 24.0;
const SIGHT_EVERY: u64 = 15;
const PACE_LEAST: f32 = 0.8;
const PACE_MOST: f32 = 3.0;
const COURSE_EASE: f32 = 90.0;
const STEP_EASE: f32 = 15.0;
/// Surrounding (D-105): the ring's spacing round the player (rad; at most a full ring between them
/// all), its radius and how near the player (m) it closes in from; D-100's spiders' flank for a
/// comparison (rad off the way the pack comes, m).
pub(crate) const SPREAD: f32 = 2.0 * std::f32::consts::PI / 3.0;
pub(crate) const RING_R: f32 = 6.0;
pub(crate) const RING_NEAR: f32 = 8.0;
const FLANK_ANGLE: f32 = 1.2;
const FLANK_R: f32 = 9.0;
const FLANK_NEAR: f32 = 10.0;

/// How smart ones after one player share out the ways round them (D-105).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum Surround {
    /// Each its own way, as D-89 had it.
    Off,
    /// As D-100's spiders flank: each to a point `FLANK_R` m from them, `FLANK_ANGLE` off the way
    /// the pack comes, on its own side (the middle one of three straight on).
    Flank,
    /// Spread round a ring (`SPREAD`, `RING_R`).
    Ring,
}

/// Knobs a test turns (the game runs with the defaults).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tune {
    /// The fastest the wish turns (rad/s); infinite: at once.
    pub(crate) turn: f32,
    /// Stands to look before a turn off the straight way.
    pub(crate) look: bool,
    /// Learns from falls it sees.
    pub(crate) learn: bool,
    /// Probes what is in its way.
    pub(crate) probe: bool,
    /// Heads for where a moving player will be (D-105).
    pub(crate) meet: bool,
    /// Shares out the ways round a player with the others after them (D-105).
    pub(crate) surround: Surround,
    /// The ring's spacing (rad) and radius (m), and the lead's limits (s, m).
    pub(crate) spread: f32,
    pub(crate) ring: f32,
    pub(crate) lead_most: f32,
    pub(crate) lead_far: f32,
    /// Hears sounds (D-105; dumb ones too), and a smart one passes what it heard to the smart
    /// ones that see it.
    pub(crate) hear: bool,
    pub(crate) relay: bool,
    /// Risen zombies hear beyond the aggro too (D-107); off, they hunt from `HUNT` m and hear
    /// nothing, as D-105 had them.
    pub(crate) risers: bool,
    /// Reaches from a step's foot for whoever stands on its top within reach of it, rather than
    /// stepping up (D-116's addition, `stepup::reach_from_foot`); off, it steps up as D-108 had.
    pub(crate) reach: bool,
    /// The game before D-179: each zombie after the nearest player within its reach, seen or not
    /// (`eyes::Game::look`); off, only whoever it sees or feels.
    pub(crate) telepathy: bool,
    /// A zombie after something groans and snarls for the others to hear (D-179); off, no zombie's
    /// voice draws another.
    pub(crate) groans: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Tune {
            turn: TURN,
            look: true,
            learn: true,
            probe: true,
            meet: true,
            surround: Surround::Ring,
            spread: SPREAD,
            ring: RING_R,
            lead_most: LEAD_MOST,
            lead_far: LEAD_FAR,
            hear: true,
            relay: true,
            risers: true,
            reach: true,
            telepathy: false,
            groans: true,
        }
    }
}

// ---------------------------------------------------------------- the map

/// A tile: each cell's floor (cm) and cost (0: shut).
struct Tile {
    floor: Vec<i16>,
    cost: Vec<u8>,
}

/// A tile being looked at, a few cells a tick: its slot, each cell looked at so far (with its
/// ring), and the next.
struct Job {
    slot: usize,
    raw: Vec<Option<f32>>,
}

/// The walk grid, built where it is needed, `CELLS_A_TICK` cells a tick.
pub(crate) struct Nav {
    tiles: Vec<Option<Box<Tile>>>,
    /// The tile being looked at, those wanted next (in turn), the cells left this tick and the
    /// tick.
    job: Option<Job>,
    wanted: VecDeque<usize>,
    budget: u32,
    budget_tick: u64,
    /// Tiles looked at in all.
    pub(crate) tiles_built: u32,
    column: Option<Shape>,
    search: Search,
    /// How much room each cell has (a spider's fit, D-100): per tile, the cells (rings, at most
    /// `ROOM_MOST`) to the nearest one it cannot walk to; worked out from the tile and those about
    /// it once they are looked at.
    rooms: Vec<Option<Box<[u8]>>>,
    /// The highest step up a zombie's plan goes over (m): `STEP`, or `CLIMB` while the smart ones
    /// step up (D-108; the game sets it each tick from its `Climbers` setting).
    pub(crate) climb: f32,
}

/// The most room a cell is given (cells: 3 m).
pub(crate) const ROOM_MOST: u8 = 6;

impl Default for Nav {
    fn default() -> Self {
        Nav {
            tiles: (0..TILES_X * TILES_Z).map(|_| None).collect(),
            job: None,
            wanted: VecDeque::new(),
            budget: 0,
            budget_tick: u64::MAX,
            tiles_built: 0,
            climb: STEP,
            column: None,
            search: Search::default(),
            rooms: (0..TILES_X * TILES_Z).map(|_| None).collect(),
        }
    }
}

/// A cell by its place in the world.
pub(crate) fn cell_of(p: Vec3) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32)
}

/// A cell's middle on the ground (y 0).
pub(crate) fn centre(c: (i32, i32)) -> Vec3 {
    Vec3::new((c.0 as f32 + 0.5) * CELL, 0.0, (c.1 as f32 + 0.5) * CELL)
}

/// The tile a cell is in, as a slot, and its place in the tile.
fn slot(c: (i32, i32)) -> Option<(usize, usize)> {
    let (tx, tz) = (c.0.div_euclid(TILE) + ORIGIN, c.1.div_euclid(TILE) + ORIGIN);
    if !(0..TILES_X).contains(&tx) || !(0..TILES_Z).contains(&tz) {
        return None;
    }
    let (ix, iz) = (c.0.rem_euclid(TILE), c.1.rem_euclid(TILE));
    Some(((tz * TILES_X + tx) as usize, (iz * TILE + ix) as usize))
}

/// What one cell is: its floor if it is open. A ray down its middle finds the floor (starting in
/// something solid, it is shut), and the body's column over the floor, from `STEP` and
/// `COLUMN_GAP` up, `COLUMN` tall and as wide as the cell, must be clear of anything solid (a
/// thin wall, a post, a low ceiling).
fn look(world: &PhysicsWorld, column: &Shape, c: (i32, i32)) -> Option<f32> {
    let m = centre(c);
    let statics = [oxijolt::ObjectLayer::NON_MOVING];
    let filter = QueryFilter::new().object_layers(&statics);
    let ray = oxijolt::RayCast::new(
        RVec3::new(m.x, TOP, m.z),
        oxijolt::Vec3::new(0.0, BOTTOM - TOP, 0.0),
    );
    let hit = world.cast_ray(&ray, &filter).ok().flatten()?;
    if hit.fraction <= 0.0 {
        return None;
    }
    let floor = TOP - hit.distance;
    let mid = floor + STEP + COLUMN_GAP + COLUMN / 2.0;
    let q = oxijolt::CollideShape::new(column, RVec3::new(m.x, mid, m.z), Quat::IDENTITY.into());
    match world.collide_shape(&q, &filter) {
        Ok(h) if h.is_empty() => Some(floor),
        _ => None,
    }
}

impl Nav {
    /// A cell: its floor (m) and cost, 0 shut; `None` when its tile is not looked at yet (it is
    /// wanted, and looked at as this tick's cells allow).
    pub(crate) fn get(
        &mut self,
        world: &PhysicsWorld,
        tick: u64,
        c: (i32, i32),
    ) -> Option<(f32, u32)> {
        let Some((s, i)) = slot(c) else {
            return Some((0.0, 0));
        };
        if self.tiles[s].is_none() {
            self.want(s);
            self.work(world, tick);
        }
        let t = self.tiles[s].as_ref()?;
        Some((t.floor[i] as f32 / 100.0, t.cost[i] as u32))
    }

    /// Whether the tiles along the way from `a` to `b` (as far as a plan's window reaches), and
    /// `ALONG` m either side, are looked at; those that are not are wanted, nearest first.
    pub(crate) fn ready_along(&mut self, a: Vec3, b: Vec3) -> bool {
        let d = (b - a).with_y(0.0);
        let d = d.normalize_or_zero() * d.length().min(WINDOW_MOST / 2.0);
        let side = d.normalize_or_zero().cross(Vec3::Y);
        let tile = TILE as f32 * CELL;
        let n = (d.length() / tile).ceil() as i32 + 1;
        let w = (ALONG / tile).ceil() as i32;
        let mut ready = true;
        for k in 0..=n {
            let p = a + d * (k as f32 / n as f32);
            for j in -w..=w {
                let c = cell_of(p + side * (j as f32 * tile));
                if let Some((s, _)) = slot(c) {
                    if self.tiles[s].is_none() {
                        ready = false;
                        let waiting = self.job.as_ref().is_some_and(|q| q.slot == s)
                            || self.wanted.contains(&s);
                        if !waiting && self.wanted.len() < WANTED_MOST {
                            self.wanted.push_back(s);
                        }
                    }
                }
            }
        }
        ready
    }

    /// The tile of cell `c` wanted after those already wanted, if it is not looked at yet.
    pub(crate) fn want_later(&mut self, c: (i32, i32)) {
        if let Some((s, _)) = slot(c) {
            let waiting =
                self.job.as_ref().is_some_and(|j| j.slot == s) || self.wanted.contains(&s);
            if self.tiles[s].is_none() && !waiting && self.wanted.len() < WANTED_MOST {
                self.wanted.push_back(s);
            }
        }
    }

    fn want(&mut self, s: usize) {
        if self.job.as_ref().is_some_and(|j| j.slot == s) || self.wanted.contains(&s) {
            return;
        }
        // (the latest wanted first: a plan waiting on it)
        self.wanted.push_front(s);
        if self.wanted.len() > WANTED_MOST {
            self.wanted.pop_back();
        }
    }

    /// Looks at wanted tiles' cells, as many as are left this tick.
    pub(crate) fn work(&mut self, world: &PhysicsWorld, tick: u64) {
        if self.budget_tick != tick {
            self.budget_tick = tick;
            self.budget = CELLS_A_TICK;
        }
        if self.budget == 0 || (self.job.is_none() && self.wanted.is_empty()) {
            return;
        }
        let column = self.column.take().unwrap_or_else(|| {
            let half = CELL / 2.0 - 0.001;
            Shape::new_box(oxijolt::Vec3::new(half, COLUMN / 2.0, half)).expect("a column")
        });
        let n = TILE + 2 * RING;
        while self.budget > 0 {
            if self.job.is_none() {
                let Some(s) = self.wanted.pop_front() else {
                    break;
                };
                if self.tiles[s].is_some() {
                    continue;
                }
                self.job = Some(Job {
                    slot: s,
                    raw: Vec::with_capacity((n * n) as usize),
                });
            }
            let job = self.job.as_mut().unwrap();
            let (tx, tz) = (
                (job.slot as i32 % TILES_X) - ORIGIN,
                (job.slot as i32 / TILES_X) - ORIGIN,
            );
            let (x0, z0) = (tx * TILE - RING, tz * TILE - RING);
            while job.raw.len() < (n * n) as usize && self.budget > 0 {
                let k = job.raw.len() as i32;
                job.raw.push(look(world, &column, (x0 + k % n, z0 + k / n)));
                self.budget -= 1;
            }
            if job.raw.len() == (n * n) as usize {
                let job = self.job.take().unwrap();
                self.finish(job);
            }
        }
        self.column = Some(column);
    }

    /// How much room cell `c` has: the rings of cells about it (`ROOM_MOST` at most) to the nearest
    /// one shut or a step it cannot take; `None` while a tile about it waits to be looked at (it
    /// is wanted).
    pub(crate) fn room(&mut self, world: &PhysicsWorld, tick: u64, c: (i32, i32)) -> Option<u8> {
        let Some((s, i)) = slot(c) else {
            return Some(0);
        };
        if self.rooms[s].is_none() {
            self.work_room(world, tick, s)?;
        }
        self.rooms[s].as_ref().map(|r| r[i])
    }

    /// How much room cell `c` has, if it is worked out.
    pub(crate) fn room_known(&self, c: (i32, i32)) -> Option<u8> {
        let (s, i) = slot(c)?;
        self.rooms[s].as_ref().map(|r| r[i])
    }

    /// Tile `s`'s room, once it and the tiles about it are looked at (those not yet are wanted).
    fn work_room(&mut self, world: &PhysicsWorld, tick: u64, s: usize) -> Option<()> {
        let (tx, tz) = (s as i32 % TILES_X, s as i32 / TILES_X);
        let mut ready = true;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (x, z) = (tx + dx, tz + dz);
                if !(0..TILES_X).contains(&x) || !(0..TILES_Z).contains(&z) {
                    continue;
                }
                let k = (z * TILES_X + x) as usize;
                if self.tiles[k].is_none() {
                    self.want(k);
                    ready = false;
                }
            }
        }
        if !ready {
            self.work(world, tick);
            return None;
        }
        let (x0, z0) = ((tx - ORIGIN) * TILE, (tz - ORIGIN) * TILE);
        let mut room = vec![0u8; (TILE * TILE) as usize].into_boxed_slice();
        for iz in 0..TILE {
            for ix in 0..TILE {
                let c = (x0 + ix, z0 + iz);
                let Some((f, cost)) = self.known(c) else {
                    continue;
                };
                // (the map's cost says the rings out to `RING`; beyond, they are looked through)
                let r = match cost {
                    0 => 0,
                    k if k > OPEN => NEAR_WALL
                        .iter()
                        .position(|&w| w == k)
                        .map_or(1, |p| p as u8 + 1),
                    _ => (RING + 1..=ROOM_MOST as i32)
                        .find(|&r| {
                            (-r..=r).any(|d| {
                                [(d, -r), (d, r), (-r, d), (r, d)].iter().any(|&(dx, dz)| {
                                    self.known((c.0 + dx, c.1 + dz))
                                        .is_none_or(|(g, k)| k == 0 || (g - f).abs() > STEP)
                                })
                            })
                        })
                        .map_or(ROOM_MOST, |r| r as u8),
                };
                room[(iz * TILE + ix) as usize] = r;
            }
        }
        self.rooms[s] = Some(room);
        Some(())
    }

    /// The tiles over `r` (x0, z0, x1, z1) and a tile round it forgotten, to be looked at again
    /// when next wanted (D-176: a plot re-made), with their room and any look at one under way.
    pub(crate) fn forget(&mut self, r: [f32; 4]) {
        let (a, b) = (
            cell_of(Vec3::new(r[0], 0.0, r[1])),
            cell_of(Vec3::new(r[2], 0.0, r[3])),
        );
        let (tx0, tz0) = (a.0.div_euclid(TILE) - 1, a.1.div_euclid(TILE) - 1);
        let (tx1, tz1) = (b.0.div_euclid(TILE) + 1, b.1.div_euclid(TILE) + 1);
        for tz in tz0..=tz1 {
            for tx in tx0..=tx1 {
                let (x, z) = (tx + ORIGIN, tz + ORIGIN);
                if !(0..TILES_X).contains(&x) || !(0..TILES_Z).contains(&z) {
                    continue;
                }
                let s = (z * TILES_X + x) as usize;
                self.tiles[s] = None;
                self.rooms[s] = None;
                if self.job.as_ref().is_some_and(|j| j.slot == s) {
                    self.job = None;
                }
            }
        }
    }

    /// A cell, if its tile is looked at.
    pub(crate) fn known(&self, c: (i32, i32)) -> Option<(f32, u32)> {
        let (s, i) = slot(c)?;
        let t = self.tiles[s].as_ref()?;
        Some((t.floor[i] as f32 / 100.0, t.cost[i] as u32))
    }

    /// A tile looked at whole now (tests).
    #[cfg(test)]
    fn build(&mut self, world: &PhysicsWorld, s: usize) {
        let column = self.column.get_or_insert_with(|| {
            let half = CELL / 2.0 - 0.001;
            Shape::new_box(oxijolt::Vec3::new(half, COLUMN / 2.0, half)).expect("a column")
        });
        let (tx, tz) = ((s as i32 % TILES_X) - ORIGIN, (s as i32 / TILES_X) - ORIGIN);
        let (x0, z0) = (tx * TILE - RING, tz * TILE - RING);
        let n = TILE + 2 * RING;
        let raw: Vec<Option<f32>> = (0..n * n)
            .map(|k| look(world, column, (x0 + k % n, z0 + k / n)))
            .collect();
        self.finish(Job { slot: s, raw });
    }

    /// A tile's cells looked at, each and a ring of `RING` about it: each cell's floor and cost.
    fn finish(&mut self, job: Job) {
        let (s, raw) = (job.slot, job.raw);
        let n = TILE + 2 * RING;
        let mut t = Tile {
            floor: vec![0; (TILE * TILE) as usize],
            cost: vec![0; (TILE * TILE) as usize],
        };
        for iz in 0..TILE {
            for ix in 0..TILE {
                let k = ((iz + RING) * n + ix + RING) as usize;
                let i = (iz * TILE + ix) as usize;
                let Some(f) = raw[k] else { continue };
                t.floor[i] = (f * 100.0).round() as i16;
                // (the nearest cell it cannot walk to, in rings about it)
                let near = (1..=RING).find(|&r| {
                    (-r..=r).any(|dz: i32| {
                        (-r..=r).any(|dx: i32| {
                            let o = raw[((iz + RING + dz) * n + ix + RING + dx) as usize];
                            o.is_none_or(|g| (g - f).abs() > STEP)
                        })
                    })
                });
                t.cost[i] = near.map_or(OPEN, |r| NEAR_WALL[r as usize - 1]) as u8;
            }
        }
        self.tiles[s] = Some(Box::new(t));
        self.tiles_built += 1;
    }
}

// ---------------------------------------------------------------- planning

/// What stands in a plan's window: loose things by cell (each one's index + 1), what the zombie
/// remembers (cost), over the window.
#[derive(Default)]
struct Search {
    x0: i32,
    z0: i32,
    w: i32,
    h: i32,
    round: u32,
    stamp: Vec<u32>,
    shut: Vec<u32>,
    g: Vec<u32>,
    from: Vec<u32>,
    live: Vec<u8>,
    mind: Vec<u16>,
    heap: BinaryHeap<std::cmp::Reverse<(u32, u32)>>,
}

impl Search {
    fn size(&mut self, x0: i32, z0: i32, w: i32, h: i32) {
        self.x0 = x0;
        self.z0 = z0;
        self.w = w;
        self.h = h;
        let n = (w * h) as usize;
        if self.stamp.len() < n {
            self.stamp.resize(n, 0);
            self.shut.resize(n, 0);
            self.g.resize(n, 0);
            self.from.resize(n, 0);
        }
        self.live.clear();
        self.live.resize(n, 0);
        self.mind.clear();
        self.mind.resize(n, 0);
        self.round = self.round.wrapping_add(1);
        if self.round == 0 {
            self.stamp.iter_mut().for_each(|s| *s = 0);
            self.shut.iter_mut().for_each(|s| *s = 0);
            self.round = 1;
        }
        self.heap.clear();
    }

    fn index(&self, c: (i32, i32)) -> Option<usize> {
        let (x, z) = (c.0 - self.x0, c.1 - self.z0);
        ((0..self.w).contains(&x) && (0..self.h).contains(&z)).then(|| (z * self.w + x) as usize)
    }

    fn cell(&self, i: usize) -> (i32, i32) {
        (self.x0 + (i as i32 % self.w), self.z0 + (i as i32 / self.w))
    }
}

/// A loose thing in the way: its body and its bounds along the ground (x0, z0, x1, z1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thing {
    pub(crate) body: BodyId,
    pub(crate) rect: [f32; 4],
}

/// A plan's result.
#[derive(Clone, Debug, Default)]
pub(crate) struct Route {
    /// Waypoints, pulled straight; the last is the goal, or the nearest to it found.
    pub(crate) points: Vec<Vec3>,
    /// It reached its goal (not only the nearest cell found).
    pub(crate) reached: bool,
    /// The first cell along it where something loose stands, and which things.
    pub(crate) through: Option<Vec3>,
    /// The straight way was clear.
    pub(crate) straight: bool,
    /// Where it was planned from.
    pub(crate) start: Vec3,
    /// Cells the search opened.
    pub(crate) opened: u32,
}

/// Remembered: cells, until a tick.
#[derive(Clone, Debug)]
pub(crate) struct Memory {
    pub(crate) cells: Vec<(i32, i32)>,
    pub(crate) until: u64,
}

/// Who a plan is for (D-100): what each cell costs it to walk into, and what a straight line may
/// cross. A zombie (`Upright`) walks the map as it is; a spider (`prowl`) is wider and hates light.
pub(crate) trait Fit {
    /// What walking into cell `c` costs (the map's cost there, `cost`, open): `Some(None)` not for
    /// it, `None` while a tile it needs waits.
    fn enter(
        &mut self,
        nav: &mut Nav,
        world: &PhysicsWorld,
        tick: u64,
        c: (i32, i32),
        cost: u32,
    ) -> Option<Option<u32>>;
    /// Whether a straight line may pass open cell `c` (its ends' cells aside; `strict`: as a route
    /// is pulled straight, else as the straight way is tried).
    fn cross(&mut self, nav: &Nav, c: (i32, i32), cost: u32, strict: bool) -> bool;
    /// A straight line from `a` to `b` is about to be looked along.
    fn line(&mut self, _a: Vec3, _b: Vec3) {}
    /// Whether a plan that meets a tile not looked at yet waits for it (else it plans round it
    /// as shut for now, and the tile is wanted).
    fn patient(&self) -> bool {
        true
    }
    /// The highest step up it is sent over (m; the step-up's, D-108, from `stepup::LOW`).
    fn climb(&self, _nav: &Nav) -> f32 {
        STEP
    }
}

/// Whether a step of `rise` m (up, or down when less than 0) between two cells is taken by one
/// sent up steps to `climb`: walked up to `STEP` either way, stepped up from `stepup::LOW` (the
/// map's floors are to the centimetre) to `climb`, and down as deep as `climb`.
fn takes(rise: f32, climb: f32) -> bool {
    rise.abs() <= STEP
        || (climb > STEP
            && ((stepup::LOW - 0.005..=climb).contains(&rise) || (-climb..=0.0).contains(&rise)))
}

/// A zombie's fit: the map's costs, and a pulled route kept off the walls.
pub(crate) struct Upright;

impl Fit for Upright {
    fn enter(
        &mut self,
        _: &mut Nav,
        _: &PhysicsWorld,
        _: u64,
        _: (i32, i32),
        cost: u32,
    ) -> Option<Option<u32>> {
        Some(Some(cost))
    }

    fn cross(&mut self, _: &Nav, _: (i32, i32), cost: u32, strict: bool) -> bool {
        !strict || cost <= OPEN
    }

    fn climb(&self, nav: &Nav) -> f32 {
        nav.climb
    }
}

/// Plans from `from` to `to` for a mind that remembers `memory`, with `things` loose in the
/// window: `None` while tiles it needs wait for a later tick.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan(
    nav: &mut Nav,
    world: &PhysicsWorld,
    tick: u64,
    from: Vec3,
    to: Vec3,
    things: &[Thing],
    memory: &[Memory],
    old: Option<&[Vec3]>,
    most: u32,
    avoid: &[[f32; 4]],
) -> Option<Route> {
    plan_for(
        &mut Upright,
        nav,
        world,
        tick,
        from,
        to,
        things,
        memory,
        old,
        most,
        avoid,
        MARGIN,
    )
}

/// `plan` for whoever `fit` says, its window `margin` m about its start and goal.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_for<F: Fit>(
    fit: &mut F,
    nav: &mut Nav,
    world: &PhysicsWorld,
    tick: u64,
    from: Vec3,
    to: Vec3,
    things: &[Thing],
    memory: &[Memory],
    old: Option<&[Vec3]>,
    most: u32,
    avoid: &[[f32; 4]],
    margin: f32,
) -> Option<Route> {
    let (s, g) = (cell_of(from), cell_of(to));
    let lo = from.min(to) - Vec3::splat(margin);
    let hi = from.max(to) + Vec3::splat(margin);
    // (clipped about its start when far: it goes as far as the window toward the goal)
    let half = WINDOW_MOST / 2.0;
    let lo = lo.max(from - Vec3::splat(half));
    let hi = hi.min(from + Vec3::splat(half));
    let (x0, z0) = cell_of(lo);
    let (x1, z1) = cell_of(hi);
    let mut search = std::mem::take(&mut nav.search);
    search.size(x0, z0, x1 - x0 + 1, z1 - z0 + 1);
    // what is loose in the window, and what it remembers
    for (k, t) in things.iter().enumerate() {
        let (a, b) = (
            cell_of(Vec3::new(t.rect[0] - INFLATE, 0.0, t.rect[1] - INFLATE)),
            cell_of(Vec3::new(t.rect[2] + INFLATE, 0.0, t.rect[3] + INFLATE)),
        );
        for cz in a.1.max(z0)..=b.1.min(z1) {
            for cx in a.0.max(x0)..=b.0.min(x1) {
                let c = centre((cx, cz));
                if c.distance(from.with_y(0.0)) < FREE_START
                    || c.distance(to.with_y(0.0)) < FREE_GOAL
                {
                    continue;
                }
                let i = search.index((cx, cz)).unwrap();
                search.live[i] = (k + 1).min(250) as u8;
            }
        }
    }
    for m in memory.iter().filter(|m| m.until > tick) {
        for &c in &m.cells {
            if let Some(i) = search.index(c) {
                search.mind[i] = search.mind[i].saturating_add(HAZARD as u16);
            }
        }
    }
    // (the hospital's refuge, which steers creatures out of it, D-86: routes go round it)
    for r in avoid {
        let (a, b) = (
            cell_of(Vec3::new(r[0].min(r[2]), 0.0, r[1].min(r[3]))),
            cell_of(Vec3::new(r[0].max(r[2]), 0.0, r[1].max(r[3]))),
        );
        for cz in a.1.max(z0)..=b.1.min(z1) {
            for cx in a.0.max(x0)..=b.0.min(x1) {
                if let Some(i) = search.index((cx, cz)) {
                    search.mind[i] = search.mind[i].saturating_add(LIVE as u16);
                }
            }
        }
    }
    let goal_in = search.index(g);
    let mut r = astar(fit, nav, world, tick, &mut search, s, g, goal_in, most);
    // (the route it has kept while it is still clear and the new one is not much shorter: from
    // the middle of a wall the two ways round cost about the same, and a zombie that swapped
    // between them turned about, again and again, and fell)
    if let (Some(new), Some(old)) = (r.as_ref(), old.filter(|o| !o.is_empty())) {
        let len = |pts: &[Vec3]| -> f32 {
            let mut at = from;
            let mut l = 0.0;
            for p in pts {
                l += (*p - at).with_y(0.0).length();
                at = *p;
            }
            l
        };
        let mut clear = true;
        let mut at = from;
        for p in old {
            // (and none of its points where something loose stands or that it remembers: a
            // route through crates is cell by cell, each leg's ends its own points)
            let here = search.index(cell_of(*p));
            if !clear_between(fit, nav, &search, at, *p, true)
                || here.is_some_and(|i| search.live[i] != 0 || search.mind[i] != 0)
            {
                clear = false;
                break;
            }
            at = *p;
        }
        if clear && !new.straight && len(&new.points) > KEEP * len(old) {
            r = Some(Route {
                points: old.to_vec(),
                reached: true,
                through: None,
                straight: false,
                start: from,
                opened: new.opened,
            });
        }
    }
    nav.search = search;
    r
}

/// The way along cells between two points is clear: each open and off the walls (`loose`: walls
/// allowed), steps it can take, nothing loose, nothing remembered (the two ends' cells aside).
fn clear_between<F: Fit>(
    fit: &mut F,
    nav: &Nav,
    search: &Search,
    a: Vec3,
    b: Vec3,
    loose: bool,
) -> bool {
    fit.line(a, b);
    let d = (b - a).with_y(0.0);
    let len = d.length();
    let n = (len / (CELL * 0.5)).ceil().max(1.0) as i32;
    let (ca, cb) = (cell_of(a), cell_of(b));
    let mut last: Option<f32> = None;
    for k in 0..=n {
        let p = a + d * (k as f32 / n as f32);
        let c = cell_of(p);
        let ends = c == ca || c == cb;
        let Some((f, cost)) = nav.known(c) else {
            return false;
        };
        if cost == 0 || (!ends && !fit.cross(nav, c, cost, !loose)) {
            return false;
        }
        if last.is_some_and(|l| (l - f).abs() > STEP) {
            return false;
        }
        last = Some(f);
        if let Some(i) = search.index(c) {
            if !ends && (search.live[i] != 0 || search.mind[i] != 0) {
                return false;
            }
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn astar<F: Fit>(
    fit: &mut F,
    nav: &mut Nav,
    world: &PhysicsWorld,
    tick: u64,
    sr: &mut Search,
    s: (i32, i32),
    g: (i32, i32),
    goal_in: Option<usize>,
    most: u32,
) -> Option<Route> {
    let start = sr.index(s)?;
    let round = sr.round;
    // (the distance left at `GREED` times the cheapest cell: the costs by walls made a plain A*
    // open every cell of its window before it reached a shop's door)
    let h = |c: (i32, i32)| -> u32 {
        let (dx, dz) = ((c.0 - g.0).unsigned_abs(), (c.1 - g.1).unsigned_abs());
        let (a, b) = (dx.max(dz), dx.min(dz));
        GREED * (OPEN * (a - b) + OPEN * 14 / 10 * b)
    };
    // the straight way first: clear, it is the route
    let (from, to) = (centre(s), centre(g));
    // (every tile along it looked at, within this tick's tiles)
    let n = ((to - from).length() / (CELL * 0.5)).ceil() as i32;
    let mut seen_all = true;
    for k in (0..=n.max(1)).filter(|_| goal_in.is_some()) {
        let p = from + (to - from) * (k as f32 / n.max(1) as f32);
        if nav.get(world, tick, cell_of(p)).is_none() {
            seen_all = false;
            break;
        }
    }
    if !seen_all {
        return None;
    }
    if goal_in.is_some() && clear_between(fit, nav, sr, from, to, true) {
        let floor = nav.known(g).map_or(0.0, |c| c.0);
        return Some(Route {
            points: vec![to.with_y(floor)],
            reached: true,
            through: None,
            straight: true,
            start: from,
            opened: 0,
        });
    }
    sr.stamp[start] = round;
    sr.g[start] = 0;
    sr.from[start] = start as u32;
    sr.heap.push(std::cmp::Reverse((h(s), start as u32)));
    let mut best = (h(s), start);
    let mut opened = 0u32;
    let mut found = None;
    const WAYS: [(i32, i32); 8] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ];
    while let Some(std::cmp::Reverse((_, i))) = sr.heap.pop() {
        let i = i as usize;
        if sr.shut[i] == round {
            continue;
        }
        sr.shut[i] = round;
        if Some(i) == goal_in {
            found = Some(i);
            break;
        }
        opened += 1;
        if opened > most {
            break;
        }
        let c = sr.cell(i);
        let hc = h(c);
        if hc < best.0 {
            best = (hc, i);
        }
        let Some((fc, _)) = nav.get(world, tick, c) else {
            return None;
        };
        for (k, &(dx, dz)) in WAYS.iter().enumerate() {
            let n = (c.0 + dx, c.1 + dz);
            let Some(j) = sr.index(n) else { continue };
            if sr.shut[j] == round {
                continue;
            }
            let Some((fnext, cost)) = nav.get(world, tick, n) else {
                if fit.patient() {
                    return None;
                }
                continue;
            };
            if cost == 0 || !takes(fnext - fc, fit.climb(nav)) {
                continue;
            }
            // (a step up to be stepped up, or down, D-108: square along the grid and sharp, the
            // cell before it level with this one and the one past it with its top)
            let climbs = fnext - fc > STEP;
            let drops = fc - fnext > STEP;
            if climbs || drops {
                let level = |nav: &mut Nav, c: (i32, i32), f: f32| {
                    nav.get(world, tick, c)
                        .is_some_and(|(g, k)| k > 0 && (g - f).abs() < 0.04)
                };
                if k >= 4
                    || !level(nav, (c.0 - dx, c.1 - dz), fc)
                    || !level(nav, (n.0 + dx, n.1 + dz), fnext)
                {
                    continue;
                }
            }
            if k >= 4 {
                // (no corner cut: both cells beside the diagonal open, with steps it takes)
                let mut ok = true;
                for side in [(c.0 + dx, c.1), (c.0, c.1 + dz)] {
                    match nav.get(world, tick, side) {
                        None if fit.patient() => return None,
                        None => ok = false,
                        Some((f, cs)) => {
                            if cs == 0 || (f - fc).abs() > STEP || (f - fnext).abs() > STEP {
                                ok = false;
                            }
                        }
                    }
                }
                if !ok {
                    continue;
                }
            }
            let cost = match fit.enter(nav, world, tick, n, cost) {
                None if fit.patient() => return None,
                None => continue,
                Some(None) => continue,
                Some(Some(v)) => v,
            };
            let mut step = cost + if sr.live[j] != 0 { LIVE } else { 0 } + sr.mind[j] as u32;
            if (fnext - fc).abs() > STEP_DEAR {
                step += STEP_COST;
            }
            if climbs {
                step += CLIMB_COST;
            }
            if drops {
                step += DROP_COST;
            }
            if k >= 4 {
                step = step * 14 / 10;
            }
            let gj = sr.g[i] + step;
            if sr.stamp[j] != round || gj < sr.g[j] {
                sr.stamp[j] = round;
                sr.g[j] = gj;
                sr.from[j] = i as u32;
                sr.heap.push(std::cmp::Reverse((gj + h(n), j as u32)));
            }
        }
    }
    let reached = found.is_some();
    let end = found.unwrap_or(best.1);
    // back along the cells
    let mut cells = vec![end];
    let mut k = end;
    while k != start {
        k = sr.from[k] as usize;
        cells.push(k);
        if cells.len() > 100_000 {
            break;
        }
    }
    cells.reverse();
    let through = cells
        .iter()
        .find(|&&i| sr.live[i] != 0)
        .map(|&i| centre(sr.cell(i)));
    // pulled straight: from each point, the farthest cell along it in a clear line
    let at = |i: usize| -> Vec3 {
        let c = sr.cell(i);
        centre(c).with_y(nav.known(c).map_or(0.0, |f| f.0))
    };
    // (within `PULL_FAR` cells of the start: beyond, every `PULL_STEP`th cell, planned again
    // before it gets there; and no farther than `PULL_MOST` cells a leg, the farthest clear one
    // found by halving: pulled from every cell to the route's end, beside walls where no line was
    // clear, one plan took 156 ms)
    let mut points = Vec::new();
    let mut a = 0usize;
    while a + 1 < cells.len() {
        if a >= PULL_FAR {
            a = (a + PULL_STEP).min(cells.len() - 1);
            points.push(at(cells[a]));
            continue;
        }
        let hi = (a + PULL_MOST).min(cells.len() - 1);
        let mut clear = |k: usize| clear_between(fit, nav, sr, at(cells[a]), at(cells[k]), false);
        let b = if clear(hi) {
            hi
        } else {
            let (mut lo, mut up) = (a + 1, hi);
            while up - lo > 1 {
                let mid = (lo + up) / 2;
                if clear(mid) {
                    lo = mid;
                } else {
                    up = mid;
                }
            }
            lo
        };
        points.push(at(cells[b]));
        a = b;
    }
    if points.is_empty() {
        points.push(at(end));
    }
    Some(Route {
        points,
        reached,
        through,
        straight: false,
        start: from,
        opened,
    })
}

// ---------------------------------------------------------------- a zombie's wits

/// What every zombie has for the others to watch: its falls as last counted, and where its
/// middle was over the last second (every quarter).
#[derive(Clone, Debug, Default)]
pub(crate) struct Wits {
    pub(crate) falls: u32,
    trail: [Vec3; 4],
    /// A smart one's mind; none for a dumb one.
    pub(crate) mind: Option<Box<Mind>>,
    /// A sound it heard with nobody in its reach, which it goes to (D-105; smart or dumb), and
    /// the last place it went to one and when it got there (D-107).
    pub(crate) heard: Option<crate::hear::Heard>,
    pub(crate) been: Option<(Vec3, u64)>,
    /// Come to where it heard or last saw someone and found nobody, it searches round there
    /// (spawnzs2): the place and since when (`hear::SEARCH_FOR`).
    pub(crate) searching: Option<(Vec3, u64)>,
}

impl Wits {
    pub(crate) fn smart() -> Self {
        Wits {
            mind: Some(Box::default()),
            ..Default::default()
        }
    }

    pub(crate) fn is_smart(&self) -> bool {
        self.mind.is_some()
    }

    /// How fast it went over its last second (m/s along the ground), from its trail.
    pub(crate) fn pace(&self) -> f32 {
        if self.trail[0] == Vec3::ZERO {
            return 0.0;
        }
        (self.trail[3] - self.trail[0]).with_y(0.0).length() / (45.0 * DT)
    }

    /// Standing still on purpose while it hunts (looking, or between pushes): the stuck rule
    /// counts it as hunting (D-61).
    pub(crate) fn hunting_still(&self) -> bool {
        self.mind
            .as_ref()
            .is_some_and(|m| matches!(m.order, Order::Look(_)))
    }
}

/// What the smart ones make of the players they may be after (D-105): each one's place last tick,
/// how fast they move now and their course (smoothed over `STEP_EASE` and `COURSE_EASE` ticks);
/// matched tick to tick by place (within 2 m: a car at 120 km/h moves half a metre a tick).
#[derive(Clone, Debug, Default)]
pub(crate) struct Sight {
    motion: Vec<(Vec3, Vec3, Vec3)>,
}

/// A target's course (m/s along the ground) and how steadily they keep it (1: their motion now is
/// their course; 0: it differs from it by as much as the course itself).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Course {
    pub(crate) v: Vec3,
    pub(crate) steady: f32,
}

/// What a smart one does this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Order {
    /// Straight at its target, as a dumb one.
    #[default]
    Chase,
    /// This way, along its route or at what it pushes.
    Way(Vec3),
    /// Standing, looking this way.
    Look(Vec3),
}

/// A probe's place: where it stands, which way it pushes, the point it pushes at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
    pub(crate) stand: Vec3,
    pub(crate) way: Vec3,
    pub(crate) point: Vec3,
}

#[derive(Clone, Debug)]
pub(crate) enum Phase {
    /// Going to spot `at` since a tick.
    Go(u64),
    /// Pushing since a tick, what was there and where.
    Push(u64, Vec<(BodyId, Vec3)>),
}

/// Pushing at what is in its way, place by place.
#[derive(Clone, Debug)]
pub(crate) struct Probe {
    pub(crate) bodies: Vec<BodyId>,
    pub(crate) spots: Vec<Spot>,
    pub(crate) gave: Vec<f32>,
    pub(crate) at: usize,
    pub(crate) phase: Phase,
    /// The spot it chose, and since when.
    pub(crate) chose: Option<(usize, u64)>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Mind {
    pub(crate) route: Route,
    /// The leg of its route it is on (leg 0 from where it planned to the first point).
    leg: usize,
    /// Where its target was when it planned, and when it plans next.
    goal: Vec3,
    due: u64,
    /// Standing to look until a tick, the two ways it looks, and when it last looked.
    look_until: u64,
    look_ways: (Vec3, Vec3),
    looked: Option<u64>,
    pub(crate) memory: Vec<Memory>,
    pub(crate) probe: Option<Probe>,
    /// Where it was when it last made way, and when.
    made_way: (Vec3, u64),
    pub(crate) order: Order,
    /// Where it heads for instead of at its target (D-105): where a moving player will be, or its
    /// place round them; and whether it saw its target when it last looked, and when that was.
    pub(crate) aim: Option<Vec3>,
    pub(crate) sees: bool,
    sight_at: u64,
    /// Squaring up to a step it saw ahead (D-108, `stepup::square`): the step's way up, until a
    /// tick.
    pub(crate) square: Option<(Vec3, u64)>,
    /// What it did, for the tests: plans made, looks, falls seen, probes begun; ticks it headed
    /// for where its target would be, and for its place round them (D-105).
    pub(crate) plans: u32,
    pub(crate) looks: u32,
    pub(crate) learned: u32,
    pub(crate) probes: u32,
    pub(crate) meets: u32,
    pub(crate) slots: u32,
}

impl Probe {
    /// The place it is going to, while it goes to one.
    fn going_to(&self) -> Option<Vec3> {
        match self.phase {
            Phase::Go(_) => Some(self.spots[self.chose.map_or(self.at, |c| c.0)].stand),
            Phase::Push(..) => None,
        }
    }
}

impl Mind {
    /// Where to aim along its route from `at`: the nearest point of its route on the leg it is on
    /// or the next two, then `AHEAD` m further along. (Steered at each point in turn, a walker
    /// that passed 1.3 m wide of one turned back for it, looped, and walked into the wall.)
    fn follow(&mut self, at: Vec3) -> Vec3 {
        follow(&self.route, &mut self.leg, at, AHEAD)
    }
}

/// Where to aim along `route` from `at`: the nearest point of it on the leg `leg` or the next
/// two (`leg` set to that leg), then `ahead` m further along.
pub(crate) fn follow(route: &Route, leg: &mut usize, at: Vec3, ahead: f32) -> Vec3 {
    {
        let pts = &route.points;
        let p = |i: usize| if i == 0 { route.start } else { pts[i - 1] };
        let legs = pts.len();
        let flat = at.with_y(0.0);
        let mut best = (f32::MAX, (*leg).min(legs - 1), Vec3::ZERO);
        for j in (*leg).min(legs - 1)..(*leg + 3).min(legs) {
            let (a, b) = (p(j).with_y(0.0), p(j + 1).with_y(0.0));
            let d = b - a;
            let t = if d.length_squared() > 1e-6 {
                ((flat - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let q = a + d * t;
            let dist = (flat - q).length();
            if dist < best.0 {
                best = (dist, j, q);
            }
        }
        *leg = best.1;
        let (mut j, mut q, mut left) = (best.1, best.2, ahead);
        loop {
            let end = p(j + 1).with_y(0.0);
            let l = (end - q).length();
            if l >= left || j + 1 >= legs {
                return q + (end - q).normalize_or_zero() * left.min(l);
            }
            left -= l;
            q = end;
            j += 1;
        }
    }
}

/// A fall seen this tick: who, where its middle was and where it was a second before.
#[derive(Clone, Copy, Debug)]
struct Fall {
    who: usize,
    at: Vec3,
    from: Vec3,
}

#[cfg(test)]
thread_local! {
    /// `smart`'s time on this thread: the most in one tick, all of it, the ticks (µs).
    static COST: std::cell::Cell<(f64, f64, u32)> = const { std::cell::Cell::new((0.0, 0.0, 0)) };
}

/// This thread's time on the CPU so far (ns), from `/proc/thread-self/schedstat`.
#[cfg(test)]
pub(crate) fn cpu_ns() -> u64 {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

/// The most and the mean `smart` took a tick on the CPU since last asked (µs), and starts again.
#[cfg(test)]
pub(crate) fn cost_taken() -> (f64, f64) {
    COST.with(|c| {
        let (most, all, n) = c.replace((0.0, 0.0, 0));
        (most, all / n.max(1) as f64)
    })
}

impl Game {
    /// Whether the next zombie made is smart: the world's share, from the seed (D-89).
    pub(crate) fn smart_draw(&mut self) -> bool {
        let share = self.settings.get(settings::K::SmartShare);
        let r = &mut self.smart_rng;
        *r ^= *r << 13;
        *r ^= *r >> 17;
        *r ^= *r << 5;
        share > 0.0 && (*r % 10_000) as f32 / 10_000.0 < share
    }

    /// What is loose in the box from `lo` to `hi`: everything that moves but bodies (zombies,
    /// players, the spider), a lamp's post by its foot (its arm hangs over the street); and the
    /// town's things that move and break (D-102) as the crates are, the rubble and the benches by
    /// their bounds, a floodlight's, a signal's, a mast's pole and a tree's trunk by its foot while
    /// it stands (what hangs on walls is over their heads). The spiders see the same, wider
    /// (D-100).
    pub(crate) fn things_in(&self, lo: Vec3, hi: Vec3) -> Vec<Thing> {
        let flesh: HashSet<BodyId> = self.flesh().into_iter().collect();
        let posts: HashSet<BodyId> = self.posts.iter().map(|p| p.body).collect();
        let feet: HashMap<BodyId, &[Vec3]> = self
            .things
            .iter()
            .filter(|f| f.weld.is_some() && !f.feet.is_empty())
            .map(|f| (f.body, f.feet.as_slice()))
            .collect();
        let mut out = Vec::new();
        for (body, a, b) in self
            .world
            .movable_bounds_in(RVec3::new(lo.x, -5.0, lo.z), RVec3::new(hi.x, 30.0, hi.z))
        {
            if flesh.contains(&body) {
                continue;
            }
            let (a, b) = (Vec3::from(a), Vec3::from(b));
            if let Some(feet) = feet.get(&body) {
                for p in feet.iter() {
                    out.push(Thing {
                        body,
                        rect: [p.x - 0.25, p.z - 0.25, p.x + 0.25, p.z + 0.25],
                    });
                }
                continue;
            }
            if posts.contains(&body) {
                if let Some((p, _)) = pose(&self.world, body) {
                    out.push(Thing {
                        body,
                        rect: [p.x - 0.2, p.z - 0.2, p.x + 0.2, p.z + 0.2],
                    });
                }
                continue;
            }
            // (the ground under it from the map where it is looked at, else the street's)
            let mid = Vec3::new((a.x + b.x) * 0.5, 0.0, (a.z + b.z) * 0.5);
            let ground = self.nav.known(cell_of(mid)).map_or(0.0, |c| c.0);
            if b.y < ground + LIVE_LOW || a.y > ground + LIVE_HIGH {
                continue;
            }
            out.push(Thing {
                body,
                rect: [a.x, a.z, b.x, b.z],
            });
        }
        out
    }

    /// The smart zombies' thinking for this tick, before the brains drive (`zombies`): every
    /// zombie's fall watched, routes planned in turn, probes tended, and each smart one's order.
    /// `targets` are those the zombies may be after (outside the refuge), `aggro` a town zombie's
    /// reach.
    pub(crate) fn smart_tick(&mut self, targets: &[Vec3], aggro: f32) {
        #[cfg(test)]
        let cpu0 = cpu_ns();
        let tick = self.tick;
        let tune = self.smart_tune;
        // falls: every zombie on its feet that falls, seen by the smart ones that face it
        let mut falls: Vec<Fall> = Vec::new();
        for (i, z) in self.zombies.iter_mut().enumerate() {
            let Some(br) = z.brain.as_ref() else { continue };
            let Some((at, _)) = pose(&self.world, z.body.parts[h::PELVIS]) else {
                continue;
            };
            if br.falls > z.wits.falls {
                z.wits.falls = br.falls;
                let from = z.wits.trail[0];
                let from = if from == Vec3::ZERO { at } else { from };
                falls.push(Fall { who: i, at, from });
            }
            if tick % 15 == 0 {
                z.wits.trail.rotate_left(1);
                z.wits.trail[3] = at;
            }
        }
        if tune.learn && !falls.is_empty() && self.zombies.iter().any(|z| z.wits.is_smart()) {
            self.watch_falls(&falls);
        }
        // who each smart one is after (a player in its reach, else a sound it heard, D-105)
        let motion = self.target_motion(targets);
        let mut after: Vec<(usize, Vec3, Vec3, Option<usize>)> = Vec::new();
        for (i, z) in self.zombies.iter_mut().enumerate() {
            let heard = z.wits.heard.filter(|_| tune.hear).map(|h| h.at);
            let reach = z.reach(aggro);
            let Some(m) = z.wits.mind.as_mut() else {
                continue;
            };
            m.memory.retain(|k| k.until > tick);
            m.aim = None;
            let Some(br) = z.brain.as_ref() else { continue };
            if z.settle > 0 || br.want == Gait::Crawl {
                m.order = Order::Chase;
                continue;
            }
            // (at a car's window it goes round the car by its own way, D-101)
            if self.windows.jobs.contains_key(&z.body.parts[h::PELVIS]) {
                m.order = Order::Chase;
                m.probe = None;
                continue;
            }
            let Some((at, _)) = pose(&self.world, z.body.parts[h::PELVIS]) else {
                continue;
            };
            // (whoever it sees or feels, D-179; before, the nearest within its reach)
            let _ = reach;
            let found = z
                .eyes
                .on
                .filter(|s| s.t < targets.len())
                .map(|s| (targets[s.t], Some(s.t)));
            // (held by a caster under an order, its goal first, D-211)
            let ordered = self.herd.goal(i).map(|g| (g.to, None));
            let Some((t, who)) = ordered.or(found).or(heard.map(|h| (h, None))) else {
                m.order = Order::Chase;
                m.probe = None;
                continue;
            };
            if (t - at).with_y(0.0).length() < CLOSE {
                m.order = Order::Chase;
                m.probe = None;
                continue;
            }
            after.push((i, at, t, who));
        }
        // where each heads for: its place round its target with others after them, else where
        // a moving target it sees will be (D-105)
        let aims = self.aims(&after, targets, &motion);
        // which want a plan
        let mut want: Vec<(u64, usize, Vec3, Vec3)> = Vec::new();
        let mut active: Vec<(usize, Vec3, Vec3)> = Vec::new();
        for (&(i, at, t, _), aim) in after.iter().zip(aims) {
            let m = self.zombies[i].wits.mind.as_mut().unwrap();
            m.aim = aim;
            let t = aim.unwrap_or(t);
            // (going to a place to push at, it plans its way there: walked at it straight, one
            // that fell by the end of the pen's wall came up outside it and never got back)
            let t = m.probe.as_ref().and_then(Probe::going_to).unwrap_or(t);
            let moved = (t - m.goal).with_y(0.0).length() > MOVED;
            if m.due <= tick || moved || m.route.points.is_empty() {
                want.push((m.due.min(tick), i, at, t));
            }
            active.push((i, at, t));
        }
        // plans, the longest waiting first, `PLANS_A_TICK` a tick, `EXPAND_MOST` cells between
        // them
        want.sort_by_key(|w| (w.0, w.1));
        let mut planned = 0;
        let mut left = EXPAND_MOST;
        let refuge = self.refuge_rects();
        for &(_, i, at, t) in &want {
            if planned >= PLANS_A_TICK || left < EXPAND_LEAST {
                break;
            }
            // (the grid along its way looked at first: until it is, it waits its turn and the
            // tiles are wanted; a plan that met a tile not looked at yet, and gave up, was begun
            // again by every zombie waiting, each tick, and a tick took 85 ms)
            if !self.nav.ready_along(at, t) {
                continue;
            }
            // (the plan's own window: about both, clipped about it)
            let half = Vec3::splat(WINDOW_MOST / 2.0);
            let window = (
                (at.min(t) - Vec3::splat(MARGIN)).max(at - half),
                (at.max(t) + Vec3::splat(MARGIN)).min(at + half),
            );
            let things = self.things_in(window.0, window.1);
            let (memory, old) =
                self.zombies[i]
                    .wits
                    .mind
                    .as_ref()
                    .map_or((Vec::new(), Vec::new()), |m| {
                        // (the rest of the route it follows, while its target is where it was)
                        let keep = !m.route.straight && (t - m.goal).with_y(0.0).length() <= MOVED;
                        let old = if keep {
                            m.route.points[m.leg.min(m.route.points.len())..].to_vec()
                        } else {
                            Vec::new()
                        };
                        (m.memory.clone(), old)
                    });
            let Some(route) = plan(
                &mut self.nav,
                &self.world,
                tick,
                at,
                t,
                &things,
                &memory,
                Some(&old),
                left,
                &refuge,
            ) else {
                // (a tile to look at first, off its way: it plans again next tick, and nobody
                // else does this tick)
                break;
            };
            planned += 1;
            left = left.saturating_sub(route.opened);
            let m = self.zombies[i].wits.mind.as_mut().unwrap();
            m.plans += 1;
            m.goal = t;
            m.due = tick + (REPLAN / DT) as u64;
            // (the look: a route that turns off the straight way)
            let first = route.points.first().copied().unwrap_or(t);
            let straight = (t - at).with_y(0.0).normalize_or_zero();
            let way = (first - at).with_y(0.0).normalize_or_zero();
            let was_detour = !m.route.straight && !m.route.points.is_empty();
            if tune.look
                && !route.straight
                && !was_detour
                && way.dot(straight) < LOOK_TURN
                && m.looked
                    .is_none_or(|l| tick >= l + (LOOK_AGAIN / DT) as u64)
            {
                m.look_until = tick + (LOOK / DT) as u64;
                m.look_ways = (straight, way);
                m.looked = Some(tick);
                m.looks += 1;
            }
            // (something loose in the way and no way round: push at it; a route to a place to
            // push at changes no probe)
            let to_spot = m.probe.as_ref().and_then(Probe::going_to).is_some();
            match route.through {
                _ if to_spot => {}
                Some(p) if tune.probe && (p - at).with_y(0.0).length() < PROBE_NEAR => {
                    if m.probe.is_none() {
                        let probe = self.probe_for(at, p, &things);
                        let m = self.zombies[i].wits.mind.as_mut().unwrap();
                        if let Some(pr) = probe {
                            m.probes += 1;
                            m.probe = Some(pr);
                            if tune.look
                                && m.looked
                                    .is_none_or(|l| tick >= l + (LOOK_AGAIN / DT) as u64)
                            {
                                m.look_until = tick + (LOOK / DT) as u64;
                                m.look_ways = (straight, way);
                                m.looked = Some(tick);
                                m.looks += 1;
                            }
                        }
                    }
                }
                Some(_) => {}
                None => m.probe = None,
            }
            let m = self.zombies[i].wits.mind.as_mut().unwrap();
            m.route = route;
            m.route.start = at;
            m.leg = 0;
        }
        // (the grid looked at ahead of need: about each smart one and on its way to its target)
        let tile = TILE as f32 * CELL;
        for &(_, at, t) in &active {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    self.nav
                        .want_later(cell_of(at + Vec3::new(dx as f32, 0.0, dz as f32) * tile));
                }
            }
            let d = (t - at).with_y(0.0);
            let n = (d.length() / tile).ceil().max(1.0) as i32;
            for k in 0..=n {
                self.nav.want_later(cell_of(at + d * (k as f32 / n as f32)));
            }
        }
        self.nav.work(&self.world, tick);
        // each smart one's order
        for (k, at, _) in active {
            let on_feet = self.zombies[k]
                .brain
                .as_ref()
                .is_some_and(|b| b.now == brain::Now::Skill);
            let order = self.order_for(k, at, on_feet);
            self.zombies[k].wits.mind.as_mut().unwrap().order = order;
        }
        #[cfg(test)]
        {
            // (what it cost this thread on the CPU, not the wall's time: the machine is shared,
            // and a tick waiting for a CPU is not a tick working)
            let us = cpu_ns().saturating_sub(cpu0) as f64 / 1000.0;
            COST.with(|c| {
                let (most, all, n) = c.get();
                c.set((most.max(us), all + us, n + 1));
            });
        }
    }

    /// Each of `targets`' course and how steadily they keep it (D-105).
    fn target_motion(&mut self, targets: &[Vec3]) -> Vec<Course> {
        let was = std::mem::take(&mut self.sight.motion);
        let (kc, ks) = (1.0 / COURSE_EASE, 1.0 / STEP_EASE);
        let mut out = Vec::with_capacity(targets.len());
        for &t in targets {
            let (now, course) = was
                .iter()
                .filter(|(p, _, _)| p.distance(t) < 2.0)
                .min_by(|a, b| a.0.distance(t).total_cmp(&b.0.distance(t)))
                .map_or((Vec3::ZERO, Vec3::ZERO), |&(p, now, course)| {
                    let v = ((t - p) / DT).with_y(0.0);
                    (now + (v - now) * ks, course + (v - course) * kc)
                });
            let steady = 1.0 - (now - course).length() / course.length().max(MEET_FROM);
            out.push(Course {
                v: course,
                steady: steady.clamp(0.0, 1.0),
            });
            self.sight.motion.push((t, now, course));
        }
        out
    }

    /// Where each of `after` (smart zombie, where it is, its target, which player that is) heads
    /// for instead of at its target (D-105): its place round them when others are after them too
    /// (`Tune::surround`), else where they will be when they move and it sees them (`meet`).
    fn aims(
        &mut self,
        after: &[(usize, Vec3, Vec3, Option<usize>)],
        targets: &[Vec3],
        motion: &[Course],
    ) -> Vec<Option<Vec3>> {
        let tune = self.smart_tune;
        let tick = self.tick;
        let mut out = vec![None; after.len()];
        // (whether each sees its target, looked at every `SIGHT_EVERY` ticks)
        for &(i, _, t, who) in after {
            if who.is_none() || !tune.meet {
                continue;
            }
            let z = &self.zombies[i];
            let m = z.wits.mind.as_ref().unwrap();
            if m.sight_at != 0 && tick < m.sight_at + SIGHT_EVERY {
                continue;
            }
            let head = pose(&self.world, z.body.parts[h::HEAD]).map_or(t, |p| p.0);
            let sees = self.clear_sight(head, t + Vec3::Y * 1.3);
            let m = self.zombies[i].wits.mind.as_mut().unwrap();
            m.sees = sees;
            m.sight_at = tick;
        }
        // surrounding: the smart ones after each player, round where they will be if one of them
        // sees them move (as far ahead as the pack is from them at its pace, within the lead's
        // limits), else round where they are
        if tune.surround != Surround::Off {
            for k in 0..targets.len() {
                let pack: Vec<usize> = (0..after.len())
                    .filter(|&j| after[j].3 == Some(k))
                    .collect();
                if pack.len() < 2 {
                    continue;
                }
                let t = targets[k];
                let at: Vec<Vec3> = pack.iter().map(|&j| after[j].1).collect();
                let seen = pack.iter().any(|&j| {
                    self.zombies[after[j].0]
                        .wits
                        .mind
                        .as_ref()
                        .is_some_and(|m| m.sees)
                });
                let (v, steady) = (motion[k].v, motion[k].steady);
                let centre = if tune.meet && seen && v.length() >= MEET_FROM && steady > 0.0 {
                    let gap = at
                        .iter()
                        .map(|a| (*a - t).with_y(0.0).length())
                        .sum::<f32>()
                        / at.len() as f32;
                    let pace = pack
                        .iter()
                        .map(|&j| {
                            self.zombies[after[j].0]
                                .wits
                                .pace()
                                .clamp(PACE_LEAST, PACE_MOST)
                        })
                        .sum::<f32>()
                        / pack.len() as f32;
                    let lead = (gap / pace)
                        .min(tune.lead_most * steady)
                        .min(tune.lead_far * steady / v.length());
                    t + v * lead
                } else {
                    t
                };
                let goals = match tune.surround {
                    Surround::Ring => ring_goals(centre, &at, tune.spread, tune.ring),
                    _ => flank_goals(centre, &at),
                };
                for ((&j, g), a) in pack.iter().zip(goals).zip(&at) {
                    // (within reach of them, it goes for them)
                    if (*a - t).with_y(0.0).length() < CLOSE + 1.5 {
                        continue;
                    }
                    if let Some(g) = g {
                        out[j] = self.open_cell_near(g);
                    }
                }
            }
        }
        // intercepting: a moving player it sees, when it has no place round them to go to
        for (j, &(i, at, t, who)) in after.iter().enumerate() {
            let Some(k) = who else { continue };
            if out[j].is_some() {
                self.zombies[i].wits.mind.as_mut().unwrap().slots += 1;
                continue;
            }
            let sees = self.zombies[i].wits.mind.as_ref().unwrap().sees;
            let Course { v, steady } = motion[k];
            if !tune.meet || !sees || v.length() < MEET_FROM || steady <= 0.0 {
                continue;
            }
            let pace = self.zombies[i].wits.pace().clamp(PACE_LEAST, PACE_MOST);
            let (most, far) = (tune.lead_most * steady, tune.lead_far * steady);
            let Some(p) = meet(at, t, v, pace, most, far) else {
                continue;
            };
            // (where they will be, if it can stand there: else at them)
            if let Some(p) = self.open_cell_near(p) {
                out[j] = Some(p);
                self.zombies[i].wits.mind.as_mut().unwrap().meets += 1;
            }
        }
        out
    }

    /// Whether nothing of the town's solid structure stands between `a` and `b`.
    pub(crate) fn clear_sight(&self, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        if d.length() < 0.05 {
            return true;
        }
        let statics = [oxijolt::ObjectLayer::NON_MOVING];
        let ray = oxijolt::RayCast::new(v3(a), d.into());
        self.world
            .cast_ray(&ray, &QueryFilter::new().object_layers(&statics))
            .ok()
            .flatten()
            .is_none()
    }

    /// An open cell of the walk grid at `p` or within 3 m of it, nearest first, keeping off walls
    /// where it can; none if there is none or the grid there is not looked at yet (it is wanted).
    pub(crate) fn open_cell_near(&mut self, p: Vec3) -> Option<Vec3> {
        let c = cell_of(p);
        let mut best: Option<((i32, i32), u32)> = None;
        for r in 0..=6i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    let n = (c.0 + dx, c.1 + dz);
                    let Some((_, cost)) = self.nav.known(n) else {
                        self.nav.want_later(n);
                        return None;
                    };
                    if cost > 0 && best.is_none_or(|b| cost < b.1) {
                        best = Some((n, cost));
                    }
                }
            }
            // (the nearest ring with an open cell, its cell farthest from a wall)
            if best.is_some() {
                break;
            }
        }
        let (n, _) = best?;
        Some(centre(n).with_y(self.nav.known(n).map_or(p.y, |f| f.0)))
    }

    /// What smart zombie `k` at `at` does now.
    fn order_for(&mut self, k: usize, at: Vec3, on_feet: bool) -> Order {
        let tick = self.tick;
        let m = self.zombies[k].wits.mind.as_mut().unwrap();
        if m.goal == Vec3::ZERO {
            return Order::Chase;
        }
        if tick < m.look_until {
            let half = m.look_until - (LOOK / DT / 2.0) as u64;
            return Order::Look(if tick < half {
                m.look_ways.0
            } else {
                m.look_ways.1
            });
        }
        // probing
        if let Some(order) = self.probe_order(k, at, on_feet) {
            return order;
        }
        let m = self.zombies[k].wits.mind.as_mut().unwrap();
        if m.route.straight || m.route.points.is_empty() {
            m.made_way = (at, tick);
            // (straight for where it heads instead, D-105)
            return match m.aim.map(|a| (a - at).with_y(0.0)) {
                Some(w) if w.length() > 0.3 => Order::Way(w.normalize()),
                _ => Order::Chase,
            };
        }
        // along the route: from the nearest point of it, toward a point `AHEAD` on
        let aim = m.follow(at);
        // (no way made in a while on its feet: what is just ahead is in the way)
        if !on_feet || (at - m.made_way.0).with_y(0.0).length() > STALL_MOVE {
            m.made_way = (at, tick);
        } else if tick >= m.made_way.1 + (STALL_FOR / DT) as u64 {
            let ahead = at + (aim - at).with_y(0.0).normalize_or_zero() * 0.7;
            let c = cell_of(ahead);
            let cells: Vec<(i32, i32)> = (-1..=1)
                .flat_map(|dz| (-1..=1).map(move |dx| (c.0 + dx, c.1 + dz)))
                .collect();
            m.memory.push(Memory {
                cells,
                until: tick + (BUMPED_FOR / DT) as u64,
            });
            if m.memory.len() > MEMORY_MOST {
                m.memory.remove(0);
            }
            m.made_way = (at, tick);
            m.due = tick;
        }
        let way = (aim - at).with_y(0.0);
        if way.length() < 0.05 {
            return Order::Chase;
        }
        Order::Way(way.normalize())
    }

    /// The falls this tick, seen by each smart zombie that faces them with nothing solid
    /// between, and by the one that fell: each remembers what was there.
    fn watch_falls(&mut self, falls: &[Fall]) {
        let tick = self.tick;
        let statics = [oxijolt::ObjectLayer::NON_MOVING];
        for f in falls {
            let mut seers = Vec::new();
            for (k, z) in self.zombies.iter().enumerate() {
                if !z.wits.is_smart() || z.brain.is_none() {
                    continue;
                }
                if k == f.who {
                    seers.push(k);
                    continue;
                }
                let st = State::read(&self.world, &z.body);
                let head = st.pos[h::HEAD];
                let to = (f.at - head).with_y(0.0);
                if to.length() > SEE {
                    continue;
                }
                let facing = (st.rot[h::CHEST] * Vec3::Z).with_y(0.0).normalize_or_zero();
                if facing.dot(to.normalize_or_zero()) < FACING {
                    continue;
                }
                let d = f.at - head;
                if d.length() < 0.05 {
                    continue;
                }
                let ray = oxijolt::RayCast::new(v3(head), d.into());
                let blocked = self
                    .world
                    .cast_ray(&ray, &QueryFilter::new().object_layers(&statics))
                    .ok()
                    .flatten()
                    .is_some();
                if !blocked {
                    seers.push(k);
                }
            }
            if seers.is_empty() {
                continue;
            }
            let cells = self.what_tripped(f);
            for k in seers {
                let m = self.zombies[k].wits.mind.as_mut().unwrap();
                m.memory.push(Memory {
                    cells: cells.clone(),
                    until: tick + (REMEMBER / DT) as u64,
                });
                if m.memory.len() > MEMORY_MOST {
                    m.memory.remove(0);
                }
                m.learned += 1;
                m.due = tick;
            }
        }
    }

    /// Every body's part that is flesh: the zombies', the spider's, the players' (their inner
    /// bodies), in order.
    fn flesh(&self) -> Vec<BodyId> {
        let mut v: Vec<BodyId> = self
            .zombies
            .iter()
            .flat_map(|z| z.body.parts.iter().copied())
            .chain(
                self.objs
                    .iter()
                    .filter(|o| o.mat == "flesh")
                    .filter_map(|o| o.body),
            )
            .chain(
                self.players
                    .iter()
                    .filter_map(|p| p.character)
                    .filter_map(|c| self.world.character(c).ok().and_then(|c| c.inner_body())),
            )
            .collect();
        v.sort();
        v.dedup();
        v
    }

    /// The cells of what a fall was over: the spot (cells within `SPOT` of its last second's
    /// way), and whatever stood proud of the ground it walked on along that way (looked at every
    /// `TRIP_LOOK` m, from `TRIP_BEFORE` m before it to `TRIP_AFTER` m past where it fell, and
    /// `TRIP_SIDE` m either side): a narrow thing (`NARROW` m across at most, `LONG` m long) all
    /// of it, as far as it goes, by its bounds; anything wider (the sidewalk a kerb lifts, a car)
    /// only where it was.
    fn what_tripped(&self, f: &Fall) -> Vec<(i32, i32)> {
        let (a, b) = (f.from, f.at);
        let d = (b - a).with_y(0.0);
        let seg = |p: Vec3| -> f32 {
            let t = if d.length_squared() > 1e-6 {
                ((p - a).with_y(0.0).dot(d) / d.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (p - (a + d * t)).with_y(0.0).length()
        };
        let lo = a.min(b) - Vec3::splat(SPOT + CELL);
        let hi = a.max(b) + Vec3::splat(SPOT + CELL);
        let (c0, c1) = (cell_of(lo), cell_of(hi));
        let mut cells: Vec<(i32, i32)> = Vec::new();
        for cz in c0.1..=c1.1 {
            for cx in c0.0..=c1.0 {
                if seg(centre((cx, cz))) <= SPOT {
                    cells.push((cx, cz));
                }
            }
        }
        // what stood proud along its way
        let along = d.try_normalize().unwrap_or(Vec3::Z);
        let side = along.cross(Vec3::Y);
        let flesh = self.flesh();
        let filter = QueryFilter::new().exclude_bodies(&flesh);
        // (the rays start over the higher of where it walked from and where it fell, and the
        // ground it walked on is the lowest they find: measured from under where it walked from,
        // a zombie shoved over just past the bar had walked from on top of it, the bar was
        // level with that, and only the spot was remembered)
        let top = self
            .floor_at(a.x, a.z, a.y)
            .max(self.floor_at(b.x, b.z, b.y))
            + 1.0;
        let (p0, p1) = (a - along * TRIP_BEFORE, b + along * TRIP_AFTER);
        let n = ((p1 - p0).with_y(0.0).length() / TRIP_LOOK).ceil().max(1.0) as i32;
        let mut hits: Vec<(f32, BodyId)> = Vec::new();
        for k in 0..=n {
            let p = p0 + (p1 - p0) * (k as f32 / n as f32);
            for s in [-TRIP_SIDE, 0.0, TRIP_SIDE] {
                let q = p + side * s;
                let ray = oxijolt::RayCast::new(
                    RVec3::new(q.x, top, q.z),
                    oxijolt::Vec3::new(0.0, -1.5, 0.0),
                );
                if let Some(hit) = self.world.cast_ray(&ray, &filter).ok().flatten() {
                    if hit.fraction > 0.0 {
                        hits.push((top - hit.distance, hit.body));
                    }
                }
            }
        }
        let floor = hits.iter().map(|h| h.0).fold(f32::INFINITY, f32::min);
        let mut trippers: Vec<BodyId> = Vec::new();
        for &(y, body) in &hits {
            if y > floor + PROUD && !trippers.contains(&body) {
                trippers.push(body);
            }
        }
        for body in trippers {
            let Some((lo, hi)) = self.world.body_bounds(body) else {
                continue;
            };
            let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
            let (w, l) = (hi.x - lo.x, hi.z - lo.z);
            if w.min(l) > NARROW || w.max(l) > LONG {
                continue;
            }
            let (ta, tb) = (
                cell_of(lo - Vec3::splat(INFLATE)),
                cell_of(hi + Vec3::splat(INFLATE)),
            );
            for cz in ta.1..=tb.1 {
                for cx in ta.0..=tb.0 {
                    if !cells.contains(&(cx, cz)) {
                        cells.push((cx, cz));
                    }
                }
            }
        }
        cells
    }

    /// A probe of what stands at `p` on a zombie's route from `at`: the loose things there, and
    /// up to `SPOTS` places along their side facing it to push at.
    fn probe_for(&self, at: Vec3, p: Vec3, things: &[Thing]) -> Option<Probe> {
        let inflate = |t: &Thing| {
            [
                t.rect[0] - INFLATE,
                t.rect[1] - INFLATE,
                t.rect[2] + INFLATE,
                t.rect[3] + INFLATE,
            ]
        };
        let inside =
            |r: &[f32; 4], q: Vec3| q.x >= r[0] && q.x <= r[2] && q.z >= r[1] && q.z <= r[3];
        // the things at p, and those touching them, within reach of it
        let mut set: Vec<usize> = things
            .iter()
            .enumerate()
            .filter(|(_, t)| inside(&inflate(t), p))
            .map(|(k, _)| k)
            .collect();
        if set.is_empty() {
            return None;
        }
        let mut grew = true;
        while grew {
            grew = false;
            for (k, t) in things.iter().enumerate() {
                if set.contains(&k) {
                    continue;
                }
                let r = inflate(t);
                let mid = Vec3::new((r[0] + r[2]) * 0.5, 0.0, (r[1] + r[3]) * 0.5);
                if mid.distance(p.with_y(0.0)) > PROBE_REACH {
                    continue;
                }
                let touches = set.iter().any(|&j| {
                    let q = inflate(&things[j]);
                    r[0] <= q[2] && q[0] <= r[2] && r[1] <= q[3] && q[1] <= r[3]
                });
                if touches {
                    set.push(k);
                    grew = true;
                }
            }
        }
        set.sort();
        // the cells just outside them on its side, open, in reach of where its route met them
        let shut = |c: (i32, i32)| {
            let q = centre(c);
            set.iter().any(|&k| inside(&inflate(&things[k]), q))
        };
        let lo = set.iter().fold(Vec3::splat(f32::MAX), |m, &k| {
            let r = inflate(&things[k]);
            m.min(Vec3::new(r[0], 0.0, r[1]))
        }) - Vec3::splat(CELL);
        let hi = set.iter().fold(Vec3::splat(f32::MIN), |m, &k| {
            let r = inflate(&things[k]);
            m.max(Vec3::new(r[2], 0.0, r[3]))
        }) + Vec3::splat(CELL);
        let (c0, c1) = (cell_of(lo), cell_of(hi));
        let toward = (at - p).with_y(0.0);
        let mut front: Vec<(f32, Vec3, Vec3)> = Vec::new();
        for cz in c0.1..=c1.1 {
            for cx in c0.0..=c1.0 {
                let c = (cx, cz);
                if shut(c) || self.nav.known(c).is_none_or(|k| k.1 == 0) {
                    continue;
                }
                let q = centre(c);
                if (q - p).with_y(0.0).length() > PROBE_REACH
                    || (q - p).with_y(0.0).dot(toward) < -0.25
                {
                    continue;
                }
                let mut way = Vec3::ZERO;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if shut((cx + dx, cz + dz)) {
                        way += Vec3::new(dx as f32, 0.0, dz as f32);
                    }
                }
                if way == Vec3::ZERO {
                    continue;
                }
                front.push(((q - p).with_y(0.0).length(), q, way.normalize()));
            }
        }
        front.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut spots: Vec<Spot> = Vec::new();
        for (_, q, way) in front {
            if spots.len() >= SPOTS {
                break;
            }
            if spots.iter().any(|s| s.point.distance(q) < SPACING) {
                continue;
            }
            spots.push(Spot {
                stand: q - way * 0.3,
                way,
                point: q,
            });
        }
        if spots.is_empty() {
            return None;
        }
        // (tried nearest first, then the nearest of the rest to the last: it goes along the front)
        let mut order: Vec<Spot> = Vec::with_capacity(spots.len());
        let mut from = at;
        while !spots.is_empty() {
            let k = (0..spots.len())
                .min_by(|&a, &b| {
                    (spots[a].stand - from)
                        .with_y(0.0)
                        .length()
                        .total_cmp(&(spots[b].stand - from).with_y(0.0).length())
                })
                .unwrap();
            let s = spots.remove(k);
            from = s.stand;
            order.push(s);
        }
        let spots = order;
        Some(Probe {
            bodies: set.iter().map(|&k| things[k].body).collect(),
            gave: vec![0.0; spots.len()],
            spots,
            at: 0,
            phase: Phase::Go(self.tick),
            chose: None,
        })
    }

    /// Where the things a probe pushes at stand.
    fn probe_places(&self, bodies: &[BodyId], near: Vec3) -> Vec<(BodyId, Vec3)> {
        bodies
            .iter()
            .filter_map(|&b| pose(&self.world, b).map(|(p, _)| (b, p)))
            .filter(|(_, p)| (*p - near).with_y(0.0).length() < 2.0)
            .collect()
    }

    /// A probing zombie's order, its probe moved on as it goes; none when it is not probing.
    fn probe_order(&mut self, k: usize, at: Vec3, on_feet: bool) -> Option<Order> {
        let tick = self.tick;
        let mut pr = self.zombies[k].wits.mind.as_mut()?.probe.take()?;
        // (its clock stands while it is down or getting up: lying there it pushes nothing)
        if !on_feet {
            match &mut pr.phase {
                Phase::Go(since) | Phase::Push(since, _) => *since += 1,
            }
            if let Some(c) = pr.chose.as_mut() {
                c.1 += 1;
            }
        }
        let spot_was = pr.going_to();
        let order = loop {
            let spot = pr.spots[pr.chose.map_or(pr.at, |c| c.0)];
            match pr.phase.clone() {
                Phase::Go(since) => {
                    let to = (spot.stand - at).with_y(0.0);
                    if to.length() < 0.5 {
                        let places = self.probe_places(&pr.bodies, spot.point);
                        pr.phase = Phase::Push(tick, places);
                        continue;
                    }
                    if tick >= since + (GO_MOST / DT) as u64 {
                        // (not there in time: pushed from where it stood, it walked away across
                        // the floor; near enough it pushes, else that place is passed over)
                        if to.length() < NEAR_SPOT {
                            let places = self.probe_places(&pr.bodies, spot.point);
                            pr.phase = Phase::Push(tick, places);
                            continue;
                        }
                        if pr.chose.is_some() || pr.at + 1 >= pr.spots.len() {
                            let best = (0..pr.spots.len())
                                .max_by(|a, b| pr.gave[*a].total_cmp(&pr.gave[*b]).then(b.cmp(a)))
                                .unwrap_or(0);
                            pr.chose = Some((best, tick));
                        } else {
                            pr.at += 1;
                        }
                        pr.phase = Phase::Go(tick);
                        continue;
                    }
                    // (along its route there when it planned one to it, else straight at it)
                    let m = self.zombies[k].wits.mind.as_mut().unwrap();
                    if !m.route.straight
                        && !m.route.points.is_empty()
                        && (m.goal - spot.stand).with_y(0.0).length() < 0.1
                    {
                        let aim = m.follow(at);
                        let way = (aim - at).with_y(0.0);
                        if way.length() > 0.05 {
                            break Order::Way(way.normalize());
                        }
                    }
                    break Order::Way(to.normalize());
                }
                Phase::Push(since, places) => {
                    if pr.chose.is_some() {
                        // (the weak point: pushed at until a way opens; after `PROBE_AGAIN` s
                        // the probe is dropped and the next plan looks again)
                        if tick >= pr.chose.unwrap().1 + (PROBE_AGAIN / DT) as u64 {
                            let m = self.zombies[k].wits.mind.as_mut().unwrap();
                            m.due = tick;
                            return Some(Order::Way(spot.way));
                        }
                        break Order::Way(spot.way);
                    }
                    if tick < since + (PUSH_FOR / DT) as u64 {
                        break Order::Way(spot.way);
                    }
                    let gave = places
                        .iter()
                        .filter_map(|(b, p0)| {
                            pose(&self.world, *b).map(|(p, _)| (p - *p0).with_y(0.0).length())
                        })
                        .fold(0.0f32, f32::max);
                    pr.gave[pr.at] = gave;
                    if gave >= GIVES || pr.at + 1 >= pr.spots.len() {
                        let best = (0..pr.spots.len())
                            .max_by(|a, b| pr.gave[*a].total_cmp(&pr.gave[*b]).then(b.cmp(a)))
                            .unwrap_or(0);
                        pr.chose = Some((best, tick));
                    } else {
                        pr.at += 1;
                    }
                    pr.phase = Phase::Go(tick);
                    continue;
                }
            }
        };
        // (a new place to go to: a route there now)
        let m = self.zombies[k].wits.mind.as_mut().unwrap();
        if pr.going_to().is_some() && pr.going_to() != spot_was {
            m.due = tick;
        }
        m.probe = Some(pr);
        Some(order)
    }
}

/// A smart zombie's wish for the chase from its order, and whether it walks (or stands to look):
/// `d` toward its target, `wish` as it was. `None`: as a dumb one (straight at them, walking or
/// running as it would), which it is within `CLOSE` of them.
pub(crate) fn steer(
    wits: &Wits,
    wish: Vec3,
    d: Vec3,
    facing: Option<Vec3>,
    tune: &Tune,
) -> Option<(Vec3, bool)> {
    let m = wits.mind.as_ref()?;
    let (way, walks) = match m.order {
        // (straight at them, still turning at its pace until it is close)
        Order::Chase if d.with_y(0.0).length() > CLOSE => (d.with_y(0.0).normalize_or_zero(), true),
        Order::Chase => return None,
        Order::Way(w) => (w, true),
        Order::Look(w) => (w, false),
    };
    // (setting off, from the way it faces)
    let from = facing
        .map(|f| f.with_y(0.0))
        .filter(|f| f.length() > 0.3)
        .map_or(wish, |f| f.normalize());
    Some((turned(from, way, tune.turn * DT), walks))
}

/// Where a zombie at `at` going `pace` m/s heads for to meet a target at `p` moving `v` (D-105):
/// where they will be when its pace brings it to them, at most `most` s and `far` m ahead of them;
/// when they go faster than it can catch them, where they will be when they pass it nearest. None
/// when they are going away faster than it can follow: it goes at them.
pub(crate) fn meet(at: Vec3, p: Vec3, v: Vec3, pace: f32, most: f32, far: f32) -> Option<Vec3> {
    let d = (p - at).with_y(0.0);
    let v = v.with_y(0.0);
    let s = pace.max(0.1);
    let vv = v.length_squared();
    if vv < 1e-4 {
        return None;
    }
    // (|d + v t| = s t: the first time its pace meets theirs)
    let (a, b, c) = (vv - s * s, 2.0 * d.dot(v), d.length_squared());
    let met = if a.abs() < 1e-4 {
        (b < 0.0).then(|| -c / b)
    } else {
        let disc = b * b - 4.0 * a * c;
        (disc >= 0.0)
            .then(|| {
                let r = disc.sqrt();
                let (t1, t2) = ((-b - r) / (2.0 * a), (-b + r) / (2.0 * a));
                [t1.min(t2), t1.max(t2)].into_iter().find(|t| *t > 0.0)
            })
            .flatten()
    };
    let t = match met {
        Some(t) => t,
        None => {
            // (faster than it: of the two ways that bring it nearest as they pass, the nearer;
            // its way `u` against theirs, `w` theirs seen from it)
            let speed = vv.sqrt();
            let k = (s / speed).min(1.0);
            let ahead = v / speed;
            let side = Vec3::new(-ahead.z, 0.0, ahead.x);
            [1.0f32, -1.0]
                .into_iter()
                .map(|sg| {
                    let u = (ahead * k + side * (sg * (1.0 - k * k).sqrt())) * s;
                    let w = u - v;
                    let when = d.dot(w) / w.length_squared().max(1e-6);
                    ((d - w * when).length(), when)
                })
                .filter(|x| x.1 > 0.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))?
                .1
        }
    };
    Some(p + v * t.min(most).min(far / vv.sqrt()))
}

/// The bearing of `p` from `t` (rad, along the ground: 0 is +x, a quarter turn +z).
fn bearing(t: Vec3, p: Vec3) -> f32 {
    (p.z - t.z).atan2(p.x - t.x)
}

/// `a` wrapped into −π..π.
fn wrap(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    (a + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI
}

/// The ways round a target at `t` for a pack at `at` (D-105): each keeps the bearing it comes
/// from but those nearer than `spread` to the next are moved apart, as little as they can be
/// (pooled adjacent violators: the least squares with every gap at least `spread`), at most a
/// full ring between them all, cut where the pack leaves the widest gap.
pub(crate) fn ring_ways(t: Vec3, at: &[Vec3], spread: f32) -> Vec<f32> {
    let n = at.len();
    if n < 2 {
        return at.iter().map(|p| bearing(t, *p)).collect();
    }
    let g = spread.min(std::f32::consts::TAU / n as f32);
    let mut order: Vec<(f32, usize)> = at
        .iter()
        .enumerate()
        .map(|(i, p)| (bearing(t, *p), i))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // (begun after the widest gap, so the pack's bearings run on without a wrap)
    let widest = (0..n)
        .max_by(|&a, &b| {
            let gap = |j: usize| {
                let next = order[(j + 1) % n].0
                    + if j + 1 == n {
                        std::f32::consts::TAU
                    } else {
                        0.0
                    };
                next - order[j].0
            };
            gap(a).total_cmp(&gap(b))
        })
        .unwrap();
    let first = (widest + 1) % n;
    let mut theta: Vec<f32> = Vec::with_capacity(n);
    for j in 0..n {
        let a = order[(first + j) % n].0;
        let a = if j > 0 && a < theta[j - 1] {
            a + std::f32::consts::TAU
        } else {
            a
        };
        theta.push(a);
    }
    // (the bearings less their places in line at `g` apart, made never to fall: pooled where they
    // do, each pool at its mean)
    let y: Vec<f32> = theta
        .iter()
        .enumerate()
        .map(|(j, a)| a - j as f32 * g)
        .collect();
    let mut pools: Vec<(f32, usize)> = Vec::new();
    for &v in &y {
        pools.push((v, 1));
        while pools.len() > 1 {
            let (b, nb) = pools[pools.len() - 1];
            let (a, na) = pools[pools.len() - 2];
            if a <= b {
                break;
            }
            pools.pop();
            let l = pools.len();
            pools[l - 1] = ((a * na as f32 + b * nb as f32) / (na + nb) as f32, na + nb);
        }
    }
    let mut out = vec![0.0; n];
    let mut j = 0;
    for (v, count) in pools {
        for _ in 0..count {
            out[order[(first + j) % n].1] = wrap(v + j as f32 * g);
            j += 1;
        }
    }
    out
}

/// Where each of a pack at `at` heads for round a target at `t` on a ring of `ring` m (D-105):
/// none for one that closes in (on its way round within a fifth of a turn, and within
/// `RING_NEAR` m; or within `CLOSE` + 1.5 m whatever its way). On its way round, it walks to the
/// ring where it meets it and round it toward its place, as round something it must not cut
/// through, a point 2 m on.
pub(crate) fn ring_goals(t: Vec3, at: &[Vec3], spread: f32, ring: f32) -> Vec<Option<Vec3>> {
    let ways = ring_ways(t, at, spread);
    let dir = |a: f32| Vec3::new(a.cos(), 0.0, a.sin());
    at.iter()
        .zip(ways)
        .map(|(&p, phi)| {
            let gap = (p - t).with_y(0.0).length();
            let theta = bearing(t, p);
            let off = wrap(phi - theta);
            if gap < CLOSE + 1.5 || (off.abs() < 0.35 && gap < RING_NEAR) {
                return None;
            }
            let place = t + dir(phi) * ring;
            if off.abs() < 0.35 {
                return Some(place);
            }
            // (round the ring: from outside it, to where its tangent meets it, a little on; on
            // or inside it, a point along it 2 m on, never past its place)
            let tangent = if gap > ring { (ring / gap).acos() } else { 0.0 };
            if off.abs() <= tangent {
                return Some(place);
            }
            let turn = (tangent + 2.0 / ring).min(off.abs());
            Some(t + dir(theta + off.signum() * turn) * ring)
        })
        .collect()
}

/// D-100's spiders' flank for a pack at `at` after a target at `t`: each to a point `FLANK_R` m
/// from them, `FLANK_ANGLE` off the way the pack comes on its own side (the middle one of three
/// straight on), until within `FLANK_NEAR`.
pub(crate) fn flank_goals(t: Vec3, at: &[Vec3]) -> Vec<Option<Vec3>> {
    let n = at.len();
    let mid = at.iter().copied().sum::<Vec3>() / n as f32;
    let way = (mid - t).with_y(0.0).normalize_or_zero();
    let mut by: Vec<(f32, usize)> = at
        .iter()
        .enumerate()
        .map(|(i, p)| (way.cross(*p - t).y, i))
        .collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut out = vec![None; n];
    for (r, &(_, i)) in by.iter().enumerate() {
        let sign: f32 = if n == 2 {
            if r == 0 { -1.0 } else { 1.0 }
        } else {
            -1.0 + 2.0 * r as f32 / (n - 1) as f32
        };
        if (at[i] - t).with_y(0.0).length() > FLANK_NEAR {
            out[i] = Some(t + Quat::from_rotation_y(sign.round() * FLANK_ANGLE) * way * FLANK_R);
        }
    }
    out
}

/// `from` turned toward `to` (along the ground) by at most `most` radians.
pub(crate) fn turned(from: Vec3, to: Vec3, most: f32) -> Vec3 {
    if !most.is_finite() {
        return to.with_y(0.0).normalize_or_zero();
    }
    refuge::Refuge::turned(from, to, most)
}

#[cfg(test)]
impl Nav {
    /// The grid about `at`, `half` m each way, as text: `#` shut, `+` near a wall, `.` open, `^`
    /// a floor over `STEP` above `at`'s; and the µs each tile took to look at.
    pub(crate) fn picture(
        &mut self,
        world: &PhysicsWorld,
        at: Vec3,
        half: f32,
        stride: usize,
    ) -> (String, f64) {
        let (a, b) = (
            cell_of(at - Vec3::splat(half)),
            cell_of(at + Vec3::splat(half)),
        );
        let base = {
            let t0 = Instant::now();
            let before = self.tiles_built;
            for cz in (a.1 - TILE..=b.1 + TILE).step_by(TILE as usize) {
                for cx in (a.0 - TILE..=b.0 + TILE).step_by(TILE as usize) {
                    if let Some((s, _)) = slot((cx, cz)) {
                        if self.tiles[s].is_none() {
                            self.build(world, s);
                        }
                    }
                }
            }
            let n = (self.tiles_built - before).max(1);
            (
                t0.elapsed().as_secs_f64() * 1e6 / n as f64,
                self.known(cell_of(at)).map_or(0.0, |c| c.0),
            )
        };
        let mut out = String::new();
        for cz in (a.1..=b.1).rev().step_by(stride) {
            for cx in (a.0..=b.0).step_by(stride) {
                let ch = match self.get(world, 0, (cx, cz)) {
                    None => '?',
                    Some((_, 0)) => '#',
                    Some((f, _)) if f > base.1 + STEP => '^',
                    Some((f, _)) if f > base.1 + 0.05 => '-',
                    Some((_, c)) if c > OPEN => '+',
                    _ => '.',
                };
                out.push(ch);
            }
            out.push('\n');
        }
        (out, base.0)
    }
}

#[cfg(test)]
impl Nav {
    /// A cell at `p`, its tile looked at now if it was not (floor m, cost).
    pub(crate) fn cell_now(&mut self, world: &PhysicsWorld, p: Vec3) -> (f32, u32) {
        let c = cell_of(p);
        let (s, _) = slot(c).expect("in the grid");
        if self.tiles[s].is_none() {
            self.build(world, s);
        }
        self.known(c).unwrap()
    }
}
