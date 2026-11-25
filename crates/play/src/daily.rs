//! The town that changes every day, the game's side (D-176; the owner, 2026-11-14: "i just want
//! the city to be different each day"; it changes at 4 am, a few blocks at a time, the whole town
//! different in about two weeks). What a plot is and what stands on one re-made is
//! `city::daily`'s; here the day is kept, a plot's old bodies go and its new ones are made.
//!
//! - **The day.** The server reads its clock (`clock_day`: days since 1970, each begun at 4 am in
//!   the server's own time) and hands it to the game (`Town::clock`); a new day re-makes the
//!   day's plots (`city::Plan::step`), one plot a tick. The world's `town_day` setting freezes the
//!   town at a day number instead (−1, the default, follows the clock); a test's game never
//!   reads a clock, so it stays the town as generated and the town's prints are as they were.
//! - **Waits.** A plot with a player in it (on foot or in a vehicle there), a vehicle someone or
//!   something drives, or a thing pinned (`Town::pinned`, dark magic's curses later; a plot pinned
//!   whole is the plan's `pinned`) is not re-made that day; it stays the oldest and goes first the
//!   next day, another taking its turn today.
//! - **What goes.** Every lot as generated that touches the plot, whole, and the plot's own town if
//!   it was re-made before: their static parts (tombstoned in the town's list as `Part::Gone`, so
//!   no index moves while the world runs), lights (put out: their strength 0), glowing triangles,
//!   halos and signs; their things (lamps, boards, benches, trees, rubble...), barrels and parked
//!   cars still near where they were parked; the alleys and the raised places standing on them.
//!   What else is in it: zombies, spiders, the dead and pieces are taken away (the horde and the
//!   spiders make up their numbers as they always do); a vehicle nobody drives is erased as the
//!   wand's eraser erases it (one with a home comes back to it; one without, to the kerb beside
//!   the plot); anything loose (crates, guns, wands, things knocked in from the street) is set
//!   down on the sidewalk beside the plot.
//! - **What comes.** The plot's own town (`city::plot_town`): its parts drawn after the town's
//!   (`City::plots`), its lights on the ends of the town's lights, its static bodies, its things,
//!   barrels and cars, its alleys for the spiders. The smart zombies' map forgets the plot's
//!   tiles (and looks again), the spiders' light map is made again, the page is told (`town`
//!   event: it fetches the new world file and draws it, swapping when its light is baked).
//! - **Kept.** `town.json` in the state folder: the day, the clock's day of the last change, each
//!   plot's seed. A restart makes the town as generated and re-makes each plot from its seed
//!   before anyone joins (`Game::town_begin`), the same town.

use super::*;
use crate::city::{Owner, Plan};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The hour the day begins (the owner: "it changes at 4 am").
pub(crate) const CHANGE_HOUR: i64 = 4;

/// One plot re-made: what went, what came, and what it cost (for the log and the measures).
#[derive(Clone, Debug, Default)]
pub(crate) struct Remake {
    pub(crate) plot: usize,
    pub(crate) seed: u32,
    pub(crate) day: u32,
    pub(crate) kind: &'static str,
    pub(crate) lots: usize,
    pub(crate) parts_gone: usize,
    pub(crate) bodies_gone: usize,
    pub(crate) things_gone: usize,
    pub(crate) cars_gone: usize,
    pub(crate) taken: usize,
    pub(crate) set_down: usize,
    pub(crate) parts_made: usize,
    pub(crate) bodies_made: usize,
    pub(crate) things_made: usize,
    pub(crate) cars_made: usize,
    pub(crate) alleys: usize,
    /// Wall-clock microseconds (measured, never read by the simulation): generating the plot,
    /// taking the old away, making the new.
    pub(crate) gen_us: f64,
    pub(crate) gone_us: f64,
    pub(crate) made_us: f64,
    pub(crate) bodies_before: usize,
    pub(crate) bodies_after: usize,
}

/// A plot half re-made: what stood there taken away, its own town generated and waiting to be
/// stood on it (the next tick).
pub(crate) struct Half {
    k: usize,
    f: city::City,
    r: Remake,
    area: Vec<Vec<[f32; 2]>>,
    rehouse: bool,
}

/// The town's days as the game keeps them.
#[derive(Default)]
pub(crate) struct Town {
    pub(crate) plan: Plan,
    /// Where the plan is kept (`town.json`), none in memory only.
    pub(crate) path: Option<PathBuf>,
    /// The clock's day as the server last read it; none: no clock (a test, a frozen town).
    pub(crate) clock: Option<i64>,
    /// Frozen at this day (the world's `town_day` setting).
    pub(crate) frozen: Option<u32>,
    /// The town's static bodies by their part's index (what a plot re-made takes away).
    pub(crate) bodies: HashMap<usize, BodyId>,
    /// Each re-made plot's static bodies and its lights' run in the town's lights.
    pub(crate) plot_bodies: Vec<Vec<BodyId>>,
    pub(crate) plot_lights: Vec<(usize, usize)>,
    /// The parked cars a lot or a plot made: the vehicle's slot, whose, where it was made.
    pub(crate) cars: Vec<(usize, Owner, Vec3)>,
    /// The plots waiting to be re-made today, one a tick, and the day's changes when they are.
    pub(crate) queue: VecDeque<(usize, u32)>,
    /// The page to be told: the town changed since it last was.
    pub(crate) changed: bool,
    /// Things pinned against the change (objects): a plot with one in it waits.
    pub(crate) pinned: BTreeSet<usize>,
    /// Every plot re-made since the server started.
    pub(crate) log: Vec<Remake>,
    /// The plots re-made since the page was last told.
    pub(crate) told: Vec<usize>,
    /// A plot half re-made (taken away this tick, stood the next).
    pub(crate) half: Option<Half>,
    /// What today's plots took away (their areas), for the spells' daily hook (D-177).
    pub(crate) day_areas: Vec<Vec<[f32; 2]>>,
}

/// Whether `at` stood on one of `areas`, the plots re-made today (the spells' daily hook, D-177).
pub(crate) fn block_was_remade(areas: &[Vec<[f32; 2]>], at: Vec3) -> bool {
    on_area(areas, at)
}

/// Whether `p` stands on one of `area`'s outlines (x, z).
pub(crate) fn on_area(area: &[Vec<[f32; 2]>], p: Vec3) -> bool {
    area.iter().any(|a| city::streets::in_poly(a, [p.x, p.z]))
}

/// A rect (x0, z0, x1, z1) as an outline.
fn rect_outline(r: [f32; 4]) -> Vec<[f32; 2]> {
    vec![[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]
}

/// An outline's bounds (x0, z0, x1, z1).
fn bounds(a: &[[f32; 2]]) -> [f32; 4] {
    a.iter()
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |m, p| {
            [
                m[0].min(p[0]),
                m[1].min(p[1]),
                m[2].max(p[0]),
                m[3].max(p[1]),
            ]
        })
}

/// Where the plan is kept: `GORYMATTER_TOWN`, else `town.json` in `GORYMATTER_STATE`; none in tests
/// unless set.
pub(crate) fn path_from_env() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    var("GORYMATTER_TOWN").map(PathBuf::from).or_else(|| {
        (!cfg!(test))
            .then(|| var("GORYMATTER_STATE").map(|s| PathBuf::from(s).join("town.json")))
            .flatten()
    })
}

/// The clock's day at `secs` since 1970 (UTC): days since 1970 in the server's own time, each
/// begun at `CHANGE_HOUR`. The server's time zone is the C library's (`localtime_r`, as `date`
/// reads it): no dependency, a few lines of the platform's own call.
pub(crate) fn clock_day(secs: i64) -> i64 {
    (secs + utc_offset(secs) - CHANGE_HOUR * 3600).div_euclid(86_400)
}

/// The server's offset from UTC at `secs` (s, east positive).
fn utc_offset(secs: i64) -> i64 {
    #[repr(C)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        mday: i32,
        mon: i32,
        year: i32,
        wday: i32,
        yday: i32,
        isdst: i32,
        gmtoff: i64,
        zone: *const std::ffi::c_char,
    }
    unsafe extern "C" {
        fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
    // SAFETY: `localtime_r` writes only into the `Tm` it is given, which is zeroed and laid out as
    // glibc's `struct tm` on 64-bit Linux; it returns null on failure, which is checked.
    let ok = unsafe { !localtime_r(&secs, tm.as_mut_ptr()).is_null() };
    if ok {
        // SAFETY: filled in by the call above.
        unsafe { tm.assume_init().gmtoff }
    } else {
        0
    }
}

/// The clock's day now.
pub(crate) fn today() -> i64 {
    clock_day(now_secs())
}

/// The clock now (seconds since 1970).
pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The plan kept, whatever town it is for (D-180: which layout and seed the server starts in).
pub(crate) fn kept_plan() -> Option<Plan> {
    path_from_env()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Plan>(&t).ok())
}

/// Which town the server starts as (D-180): the layout asked for (`PLAY_TOWN_LAYOUT`, a scene's) of
/// the world's seed; else the kept plan's layout and seed, if its rotation began from the world's
/// seed and the town is not frozen; else the grid of the world's seed.
/// The turn the server starts its town in (D-180's stage 4b): `PLAY_TOWN_TURN`'s (a scene's),
/// else the kept plan's when the town is the kept plan's (`town_to_start`), else none.
pub(crate) fn turn_to_start(seed: u32, frozen: bool, asked: Option<u8>, kept: Option<&Plan>) -> u8 {
    if let Some(t) = asked {
        return t % 4;
    }
    match kept {
        Some(p) if !frozen && p.since > 0 && p.base == seed => p.turn % 4,
        _ => 0,
    }
}

/// The hospital's site the server starts its town with (D-180's stage 4b addition):
/// `PLAY_TOWN_HOSPITAL`'s, else the kept plan's when the town is the kept plan's, else at home.
pub(crate) fn hospital_to_start(
    seed: u32,
    frozen: bool,
    asked: Option<u8>,
    kept: Option<&Plan>,
) -> u8 {
    if let Some(k) = asked {
        return k;
    }
    match kept {
        Some(p) if !frozen && p.since > 0 && p.base == seed => p.hospital,
        _ => 0,
    }
}

pub(crate) fn town_to_start(
    seed: u32,
    frozen: bool,
    asked: Option<city::layouts::Layout>,
    kept: Option<&Plan>,
) -> (u32, city::layouts::Layout) {
    if let Some(l) = asked {
        return (seed, l);
    }
    match kept {
        Some(p) if !frozen && p.since > 0 && p.base == seed => (p.town, p.layout),
        _ => (seed, city::layouts::Layout::Grid),
    }
}

/// A full regeneration waits for the server to have stood empty this long (ticks): the court
/// house's kiosks' ten minutes (D-146), so a page loaded again never finds the town gone.
pub(crate) const REGEN_EMPTY_FOR: u64 = crate::court::EMPTY_FOR;

impl Town {
    /// The plan kept at `path` for the town of `seed` with `n` plots, or a new one (none kept, or
    /// kept for another town).
    fn open(path: Option<&PathBuf>, seed: u32, n: usize) -> Plan {
        let kept = path
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str::<Plan>(&t).ok())
            .filter(|p| p.town == seed && p.plots.len() == n);
        kept.unwrap_or_else(|| Plan::new(seed, n))
    }

    /// The plan written where it is kept (a file beside it renamed over it).
    pub(crate) fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let Ok(text) = serde_json::to_string_pretty(&self.plan) else {
            return;
        };
        let tmp = path.with_extension("json.new");
        if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)) {
            eprintln!("play: the town's days not written ({e})");
        }
    }
}

impl Game {
    /// Someone on at `now` (seconds since 1970): the plan's last time anyone was on, kept once a
    /// minute (D-180's 48 hours count from it).
    pub(crate) fn town_seen(&mut self, now: i64) {
        if self.town.frozen.is_none() && now - self.town.plan.seen >= 60 {
            self.town.plan.seen = now;
            self.town.save();
        }
    }

    /// Whether the town is due its full regeneration at `now` (D-180): not frozen, nobody on for
    /// `REGEN_EMPTY_FOR` ticks (`empty`), and a week on from when it began or 48 hours on from when
    /// anyone was last on.
    pub(crate) fn town_regen_due(&self, now: i64, empty: u64) -> bool {
        self.town.frozen.is_none()
            && self.players.is_empty()
            && empty >= REGEN_EMPTY_FOR
            && city::daily::regen_due(&self.town.plan, now)
    }

    /// The rotation's bookkeeping begun if it has not been (D-180): the world's seed it began from,
    /// and the week and the 48 hours counted from `now`.
    pub(crate) fn town_since(&mut self, base: u32, now: i64) {
        if self.town.frozen.is_none() && self.town.plan.since == 0 {
            self.town.plan.base = base;
            self.town.plan.since = now;
            self.town.plan.seen = now;
            self.town.save();
        }
    }

    /// The town cleared out and made again (D-180): the next layout in the rotation from a fresh
    /// seed, a new game in it, nothing of the old town kept (its pinned plots and curses, its
    /// things, its vehicles, its dead); what the players keep carried over (the deaths board, the
    /// lap records, the world's settings with the court house's kiosks' changes, the lab's notes).
    /// The highway ring, the track, the spawn and the hospital stand where they stood.
    pub(crate) fn regenerated(self, now: i64) -> Result<Game, Box<dyn std::error::Error>> {
        let plan = self.town.plan.clone();
        let (layout, seed) = (plan.layout.next(), city::daily::regen_seed(plan.town, now));
        // (and turned on inside the ring, D-180's stage 4b)
        let turn = city::daily::regen_turn(plan.turn, seed);
        // (and the hospital's block onto another of its sites, D-180's stage 4b addition)
        let hospital = city::daily::regen_hospital(plan.hospital, seed);
        let root = self.root.clone();
        let path = self.town.path.clone();
        // (dark magic's casts go with the old town, D-203: set aside before the new one reads them)
        let casts = self.dark.path.clone();
        crate::darkmagic::wipe(casts.as_deref());
        let (stats, records, settings, lab) = {
            let Game {
                stats,
                records,
                settings,
                lab,
                ..
            } = self;
            (stats, records, settings, lab)
        };
        let mut g = Game::new_placed(seed, layout, turn, hospital, &root)?;
        g.town.path = path;
        g.dark.open(casts);
        let before = g.settings.v;
        g.settings = settings;
        g.settings_applied(before);
        g.stats = stats;
        g.records = records;
        g.lab = lab;
        let n = g.plots().len();
        let today = clock_day(now);
        g.town.plan = Plan {
            layout,
            turn,
            hospital,
            since: now,
            seen: now,
            base: plan.base,
            clock: Some(today),
            ..Plan::new(seed, n)
        };
        g.town.save();
        g.town_begin(None, Some(today));
        Ok(g)
    }

    /// The town's plots (the grid's blocks' quarters; a layout's in their frames, D-180).
    pub(crate) fn plots(&self) -> Vec<city::daily::Plot> {
        city::daily::plot_list(&self.city)
    }

    /// Where plot `k` re-made would take things away (outlines, x and z): the plot and every lot as
    /// generated still standing on it.
    pub(crate) fn plot_area(&self, k: usize) -> Vec<Vec<[f32; 2]>> {
        let p = self.plots()[k];
        let lots = if p.is_square() {
            city::daily::lots_on(&self.city, p.rect)
        } else {
            Vec::new()
        };
        std::iter::once(p.outline())
            .chain(
                lots.into_iter()
                    .map(|i| rect_outline(self.city.lots[i].rect)),
            )
            .collect()
    }

    /// Why plot `k` cannot be re-made now, if it cannot: a player in it, a vehicle driven in it, a
    /// pinned thing in it.
    pub(crate) fn plot_held(&self, k: usize) -> Option<&'static str> {
        let area = self.plot_area(k);
        let in_area = |p: Vec3| on_area(&area, p);
        if (0..self.players.len()).any(|j| self.player_spot(j).is_some_and(in_area)) {
            return Some("a player");
        }
        for (slot, v) in self.vehs.iter().enumerate() {
            let Some((p, _)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            if !in_area(p) {
                continue;
            }
            // (driven: a player at its wheel or riding in it, or a driver of its own)
            if self.plot_driven(slot).is_some() {
                return Some("a vehicle driven");
            }
            // (cast at by dark magic, D-203: it waits as a pinned thing does)
            if self.cast_holds(slot) {
                return Some("a vehicle cast at");
            }
        }
        for &o in &self.town.pinned {
            if let Some(b) = self.objs.get(o).filter(|o| o.alive).and_then(|o| o.body)
                && in_area(self.body_at(b))
            {
                return Some("a pinned thing");
            }
        }
        None
    }

    /// The plots due next and where (for the log and the pictures).
    pub(crate) fn next_plots(&self) -> String {
        let rects = self.plots();
        self.town
            .plan
            .order()
            .into_iter()
            .take(city::daily::PER_DAY)
            .map(|k| {
                let m = rects[k].middle();
                format!("{k} at ({:.0}, {:.0})", m.x, m.z)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Pins a thing (an object) against the daily change, or lets it go (dark magic's casts, D-203).
    pub(crate) fn pin_thing(&mut self, obj: usize, on: bool) {
        if on {
            self.town.pinned.insert(obj);
        } else {
            self.town.pinned.remove(&obj);
        }
    }

    /// Pins plot `k` whole against the daily change, or lets it go (kept with the plan).
    #[allow(dead_code)]
    pub(crate) fn pin_plot(&mut self, k: usize, on: bool) {
        self.town.plan.pinned.retain(|&p| p != k);
        if on {
            self.town.plan.pinned.push(k);
            self.town.plan.pinned.sort();
        }
        self.town.save();
    }

    /// The town at its day before anyone joins (a server, after `Game::new`): the plan kept (or
    /// frozen at `frozen`), its days caught up to the clock's `clock` with nothing in the way, and
    /// every plot re-made since the town as generated made again from its seed, in the order they
    /// were. Nothing at day 0.
    pub(crate) fn town_begin(&mut self, frozen: Option<u32>, clock: Option<i64>) {
        let n = self.plots().len();
        let layout = self.city.layout;
        self.town.frozen = frozen;
        self.town.plan = match frozen {
            Some(d) => Plan {
                layout,
                ..Plan::after(self.city.seed, n, d)
            },
            None => Town::open(self.town.path.as_ref(), self.city.seed, n),
        };
        // (a plan kept for another layout or turn is not this town's, D-180)
        let turn = self.city.sites.town;
        let hospital = city::sites::HOSPITAL_SITES
            .iter()
            .position(|s| *s == self.city.sites.hospital)
            .unwrap_or(0) as u8;
        if self.town.plan.layout != layout
            || (frozen.is_none()
                && (self.town.plan.turn != turn || self.town.plan.hospital != hospital))
        {
            self.town.plan = Plan::new(self.city.seed, n);
        }
        self.town.plan.layout = layout;
        self.town.plan.turn = turn;
        self.town.plan.hospital = hospital;
        if frozen.is_none() {
            if let Some(today) = clock {
                let last = *self.town.plan.clock.get_or_insert(today);
                // (the server was down those days: each one's change made now, nobody in the way)
                for _ in last..today {
                    self.town.plan.step(|_| true);
                }
                self.town.plan.clock = Some(today);
            }
            self.town.clock = clock;
            self.town.save();
        }
        // (a layout's plots have no town as generated, D-180: each made from its day-0 seed unless
        // re-made since)
        let made = layout != city::layouts::Layout::Grid;
        let mut order: Vec<usize> = (0..n)
            .filter(|&k| made || self.town.plan.plots[k].seed != 0)
            .collect();
        order.sort_by_key(|&k| (self.town.plan.plots[k].since, k));
        for k in order {
            let seed = match self.town.plan.plots[k].seed {
                0 => Plan::seed_for(self.city.seed, 0, k),
                s => s,
            };
            let r = self.remake_plot(k, seed);
            self.town.log.push(r);
        }
        if self.town.plan.day > 0 || made {
            self.town_settled();
            self.town.changed = false;
            self.town.told.clear();
            println!(
                "play: the town on day {}: {} plots re-made",
                self.town.plan.day,
                self.town.log.len()
            );
        }
    }

    /// Each tick (`day_tick`): a new day's plots chosen (the clock past the plan's), and the next plot waiting
    /// re-made, one a tick.
    pub(crate) fn day_tick(&mut self) {
        // (a plot re-made over two ticks: what stood there taken away, then its town stood, so
        // neither tick carries both)
        if self.town.half.is_none()
            && let Some((k, seed)) = self.town.queue.pop_front()
        {
            self.town.half = Some(self.remake_clear(k, seed));
            return;
        }
        if let Some(half) = self.town.half.take() {
            let k = half.k;
            let seed = half.r.seed;
            let r = self.remake_make(half);
            println!(
                "play: day {}: plot {k} re-made as {} (seed {seed}): {} lots and {} parts gone, {} parts made, {:.2} ms",
                r.day,
                r.kind,
                r.lots,
                r.parts_gone,
                r.parts_made,
                (r.gen_us + r.gone_us + r.made_us) / 1000.0
            );
            self.town.told.push(k);
            self.town.log.push(r);
            if self.town.queue.is_empty() {
                self.town_settled();
                // (what players despawned comes back, but what stood on a plot re-made today,
                // D-177's hook: its place is another town now)
                let areas = std::mem::take(&mut self.town.day_areas);
                self.spells_daily(&|at| block_was_remade(&areas, at));
                // (and the lamps' posts down or taken stand again, D-177's third addition)
                self.posts_daily();
            }
            return;
        }
        if self.town.frozen.is_some() {
            return;
        }
        let (Some(now), Some(last)) = (self.town.clock, self.town.plan.clock) else {
            return;
        };
        if now <= last {
            return;
        }
        // a new day: its plots, those that can change now
        let free: Vec<bool> = (0..self.plots().len())
            .map(|k| self.plot_held(k).is_none())
            .collect();
        let held: Vec<(usize, &'static str)> = (0..free.len())
            .filter(|&k| !free[k])
            .filter_map(|k| self.plot_held(k).map(|w| (k, w)))
            .collect();
        let changed = self.town.plan.step(|k| free[k]);
        self.town.plan.clock = Some(last + 1);
        self.town.save();
        let day = self.town.plan.day;
        for &(k, why) in &held {
            if self
                .town
                .plan
                .order()
                .iter()
                .take(city::daily::PER_DAY)
                .any(|&o| o == k)
            {
                println!("play: day {day}: plot {k} waits ({why} in it)");
            }
        }
        // (a day that could change nothing still brings back what players despawned, D-177)
        if changed.is_empty() {
            self.spells_daily(&|_| false);
            self.posts_daily();
        }
        for k in changed {
            self.town.queue.push_back((k, self.town.plan.plots[k].seed));
        }
    }

    /// After the day's plots are re-made: the spiders' light map made again (with the plots'
    /// lights and walls) and the town the pages are sent written afresh; the page to be told.
    fn town_settled(&mut self) {
        self.den.light = dark::LightMap::new(&self.city);
        self.den.light.sync(&self.dead_lights);
        // (the bats' colonies on the new plots' alleys, some back in cars, D-181)
        self.bats_town_settled();
        // (a server writes it off its thread with its world file; a test's game, or a server not yet
        // serving, here)
        if self.world_file.is_none() {
            match serde_json::to_string(&self.city) {
                Ok(j) => self.city_json = j,
                Err(e) => eprintln!("play: the town not written for the pages: {e}"),
            }
        }
        self.town.changed = true;
        // (the centre screens' map made again from the town as it is now, D-178's addition)
        self.refresh_map();
    }

    /// The pages told the town changed: its new world file's key (a server), or the town itself
    /// (a test's game, which has no file).
    pub(crate) fn town_told(&mut self, world: Option<String>) {
        let plots = std::mem::take(&mut self.town.told);
        let more = match world {
            Some(key) => json!({"day": self.town.plan.day, "plots": plots, "world": key}),
            None => {
                json!({"day": self.town.plan.day, "plots": plots, "city": serde_json::from_str::<Value>(&self.city_json).unwrap_or(Value::Null)})
            }
        };
        // (and the track car's garage, which may have moved with its plot)
        let mut more = more;
        more["garage"] = self.garage.as_ref().map_or(Value::Null, |g| g.json());
        self.event("town", Vec3::ZERO, more);
        self.town.changed = false;
    }

    /// Plot `k` re-made from `seed` now: what stood there taken away, its own town made.
    pub(crate) fn remake_plot(&mut self, k: usize, seed: u32) -> Remake {
        let half = self.remake_clear(k, seed);
        self.remake_make(half)
    }

    /// The first half of a plot re-made (a tick's work): its town generated, what stood there taken
    /// away; the second (`remake_make`) on the next tick.
    pub(crate) fn remake_clear(&mut self, k: usize, seed: u32) -> Half {
        let mut r = Remake {
            plot: k,
            seed,
            day: self.town.plan.day,
            bodies_before: self.world.body_count() as usize,
            ..Remake::default()
        };
        let t0 = std::time::Instant::now();
        let mut f = city::daily::plot_town(&self.city, k, seed);
        r.kind = city::daily::kind_name(f.plot_kind.unwrap_or(usize::MAX));
        r.gen_us = t0.elapsed().as_secs_f64() * 1e6;
        let t1 = std::time::Instant::now();
        let area = self.plot_area(k);
        self.town.day_areas.extend(area.iter().cloned());
        let rehouse = self.garage_off(&area);
        self.plot_clear(k, &area, &mut r);
        // (the bats hanging on it fly off, D-181)
        self.bats_plot_gone(&area);
        // (and the webs spun on it go, D-184)
        self.webs_plot_gone(&area);
        // (and what burns or has burnt on it, D-188)
        self.fire_plot_gone(&area);
        r.gone_us = t1.elapsed().as_secs_f64() * 1e6;
        Half {
            k,
            f,
            r,
            area,
            rehouse,
        }
    }

    /// The second half of a plot re-made: its town stood on it.
    pub(crate) fn remake_make(&mut self, half: Half) -> Remake {
        let Half {
            k,
            mut f,
            mut r,
            area,
            rehouse,
        } = half;
        let t2 = std::time::Instant::now();
        if let Err(e) = self.plot_make(k, &mut f, &mut r) {
            eprintln!("play: plot {k} not made: {e}");
        }
        // (the track car's garage, if it stood here, built again where there is room, D-110)
        if rehouse && let Some((door_at, out)) = self.garage_spot() {
            if let Err(e) = self.build_garage(door_at, out) {
                eprintln!("play: the garage not built again: {e}");
            }
        }
        // (the smart zombies' map looks again where it changed)
        for a in &area {
            self.nav.forget(bounds(a));
        }
        r.made_us = t2.elapsed().as_secs_f64() * 1e6;
        r.bodies_after = self.world.body_count() as usize;
        r
    }

    /// The track car's lock-up garage (D-110) taken down if it stands on `area`: its walls, its
    /// door and hinge, its home (no fresh track car comes back where it stood) and the track car
    /// parked in it. Whether it was (and is to be built again where there is room).
    fn garage_off(&mut self, area: &[Vec<[f32; 2]>]) -> bool {
        let in_area = |p: Vec3| on_area(area, p);
        let Some(g) = self.garage.as_ref() else {
            return false;
        };
        if !in_area(g.door_at - g.out * 3.0) {
            return false;
        }
        let g = self.garage.take().unwrap();
        if let Some(h) = g.hinge {
            let _ = self.world.remove_constraint(h);
        }
        let objs: Vec<usize> = (0..self.objs.len())
            .filter(|&o| {
                self.objs[o].alive
                    && matches!(self.objs[o].body, Some(b) if b == g.walls || b == g.door)
            })
            .collect();
        for o in objs {
            if let Some(b) = self.objs[o].body {
                self.let_go_of(b);
            }
            self.remove_obj(o);
        }
        if let Some(i) = self
            .comebacks
            .iter()
            .position(|c| c.kind == crate::comeback::Kind::Track)
        {
            let c = self.comebacks.remove(i);
            for &s in c.home.iter().chain(c.taken.iter().flatten()) {
                if let Some(h) = self.homes.get_mut(s) {
                    *h = None;
                }
            }
        }
        if let Some(s) = g.car
            && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|p| in_area(p.0))
            && self.plot_driven(s).is_none()
        {
            self.despawn_vehicle(s);
        }
        println!(
            "play: the garage at ({:.1}, {:.1}) taken down with its plot",
            g.door_at.x, g.door_at.z
        );
        true
    }

    /// Who drives vehicle `slot`, if anyone or anything does.
    fn plot_driven(&self, slot: usize) -> Option<()> {
        let v = &self.vehs[slot];
        (v.driver.is_some()
            || self.players.iter().any(|q| match q.mode {
                Mode::Drive { veh } => veh == slot,
                Mode::Ride { car } => car == seats::Car::Jolt(slot),
                _ => false,
            })
            || self.auto.contains_key(&slot))
        .then_some(())
    }

    /// Everything on plot `k`'s `area` taken away or set aside (see the module's note).
    fn plot_clear(&mut self, k: usize, area: &[Vec<[f32; 2]>], r: &mut Remake) {
        let plot = self.plots()[k];
        let lots = if plot.is_square() {
            city::daily::lots_on(&self.city, plot.rect)
        } else {
            Vec::new()
        };
        r.lots = lots.len();
        let mine: Vec<Owner> = lots
            .iter()
            .map(|&i| Owner::Lot(i as u16))
            .chain(std::iter::once(Owner::Plot(k as u16)))
            .collect();
        // the town's own: each lot's run of parts, lights, glow, halos and signs
        for &i in &lots {
            let m = self.city.lots[i].made.clone();
            for j in m.parts.0..m.parts.1 {
                r.parts_gone += 1;
                if let Some(b) = self.town.bodies.remove(&j) {
                    let _ = self.world.remove_body(b);
                    r.bodies_gone += 1;
                }
                self.city.parts[j] = city::Part::Gone;
            }
            for l in &mut self.city.lights[m.lights.0..m.lights.1] {
                l.i = 0.0;
            }
            for (ch, &(a, b)) in m.emis.iter().enumerate() {
                for v in &mut self.city.emis[ch].p[a * 9..b * 9] {
                    *v = 0.0;
                }
            }
            for (ch, &(a, b)) in m.halos.iter().enumerate() {
                for s in &mut self.city.halos[ch].s[a..b] {
                    *s = 0.0;
                }
            }
            for s in &mut self.city.signs[m.signs.0..m.signs.1] {
                s.state = "gone".into();
                s.text.clear();
            }
            for g in &mut self.city.glow_boxes[m.glows.0..m.glows.1] {
                *g = [0.0; 6];
            }
            self.city.lots[i].gone = true;
        }
        // the plot's own town if it was re-made before
        if let Some(bodies) = self.town.plot_bodies.get_mut(k) {
            for b in std::mem::take(bodies) {
                let _ = self.world.remove_body(b);
                r.bodies_gone += 1;
            }
        }
        if let Some(f) = self.city.plots.get_mut(k) {
            r.parts_gone += f.parts.len();
            *f = city::Frag::default();
        }
        if let Some(&(a, b)) = self.town.plot_lights.get(k) {
            for l in &mut self.city.lights[a..b] {
                l.i = 0.0;
            }
        }
        // the alleys and the raised places standing on it, and their walls and steps
        let len = self.city.parts.len() - self.city.track_parts - self.city.last_parts;
        let raised0 = len - self.city.raised_parts;
        let alley0 = raised0 - self.city.alley_parts;
        let on = |p: &city::Part| {
            let c = match p {
                city::Part::Box { b, .. } => Vec3::new(b[0] + b[3], 0.0, b[2] + b[5]) * 0.5,
                city::Part::Rbox { c, .. } => Vec3::from(*c),
                city::Part::Quad { p0, u, v, .. } => {
                    Vec3::from(*p0) + (Vec3::from(*u) + Vec3::from(*v)) * 0.5
                }
                _ => return false,
            };
            on_area(area, c)
        };
        for j in alley0..len {
            if on(&self.city.parts[j]) {
                if let Some(b) = self.town.bodies.remove(&j) {
                    let _ = self.world.remove_body(b);
                    r.bodies_gone += 1;
                }
                self.city.parts[j] = city::Part::Gone;
                r.parts_gone += 1;
            }
        }
        let in_area = |p: Vec3| on_area(area, p);
        let before = self.city.alleys.len();
        self.city.alleys.retain(|a| !in_area(a.middle()));
        r.alleys = before - self.city.alleys.len();
        self.city.raised.retain(|m| {
            !in_area(Vec3::new(
                (m.rect[0] + m.rect[2]) / 2.0,
                0.0,
                (m.rect[1] + m.rect[3]) / 2.0,
            ))
        });
        // its things and barrels, wherever they lie
        let gone: Vec<usize> = (0..self.things.len())
            .filter(|&i| self.things[i].owner.is_some_and(|o| mine.contains(&o)))
            .collect();
        for &i in &gone {
            let (body, obj) = (self.things[i].body, self.things[i].obj);
            if let Some(w) = self.things[i].weld.take() {
                let _ = self.world.remove_constraint(w);
            }
            self.let_go_of(body);
            self.flesh_contacts.release(body);
            self.town.pinned.remove(&obj);
            self.remove_obj(obj);
        }
        r.things_gone = gone.len();
        let mut i = 0;
        self.things.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
        self.fixtures_gone(&gone);
        let barrels: Vec<usize> = (0..self.barrels.len())
            .filter(|&i| self.barrels[i].owner.is_some_and(|o| mine.contains(&o)))
            .collect();
        for &i in barrels.iter().rev() {
            let b = self.barrels.remove(i);
            self.let_go_of(b.body);
            self.remove_obj(b.obj);
            r.things_gone += 1;
        }
        // its parked cars still where they were made (or anywhere in it)
        let cars: Vec<(usize, Owner, Vec3)> = self
            .town
            .cars
            .iter()
            .copied()
            .filter(|c| mine.contains(&c.1))
            .collect();
        for (slot, _, at) in cars {
            let Some((p, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                continue;
            };
            if (p - at).with_y(0.0).length() < 6.0 || in_area(p) {
                self.despawn_vehicle(slot);
                r.cars_gone += 1;
            }
        }
        self.town.cars.retain(|c| !mine.contains(&c.1));
        // what else is in it
        self.plot_sweep(k, area, r);
    }

    /// Whatever moves on `area` that is not the plot's own: creatures and the dead taken away,
    /// vehicles erased (back home, or to the kerb), anything loose set down on the sidewalk.
    fn plot_sweep(&mut self, k: usize, area: &[Vec<[f32; 2]>], r: &mut Remake) {
        let in_area = |p: Vec3| on_area(area, p);
        // zombies, the dead and the pieces: quietly, as the eraser takes them
        let gone_objs = |g: &Game, bodies: &[BodyId]| -> Vec<usize> {
            (0..g.objs.len())
                .filter(|&i| g.objs[i].alive && g.objs[i].body.is_some_and(|b| bodies.contains(&b)))
                .collect()
        };
        let mut z = self.zombies.len();
        while z > 0 {
            z -= 1;
            let at = self.zombies[z]
                .body
                .parts
                .first()
                .map_or(Vec3::splat(1e9), |&b| self.body_at(b));
            if in_area(at) {
                let body = self.zombies.remove(z).body;
                let objs = gone_objs(self, &body.parts);
                self.erase_body_quiet(body, objs);
                r.taken += 1;
            }
        }
        let mut c = self.corpses.len();
        while c > 0 {
            c -= 1;
            let at = self.corpses[c]
                .parts
                .first()
                .map_or(Vec3::splat(1e9), |&b| self.body_at(b));
            if in_area(at) {
                let body = self.corpses.remove(c);
                let objs = gone_objs(self, &body.parts);
                for p in self.players.iter_mut() {
                    if let Mode::Dead { obj, t } = p.mode
                        && objs.contains(&obj)
                    {
                        p.mode = Mode::Dead { obj: usize::MAX, t };
                    }
                }
                self.erase_body_quiet(body, objs);
                r.taken += 1;
            }
        }
        let mut p = self.pieces.len();
        while p > 0 {
            p -= 1;
            let at = self.pieces[p]
                .parts
                .first()
                .map_or(Vec3::splat(1e9), |&b| self.body_at(b));
            if in_area(at) {
                let body = self.pieces.remove(p);
                let objs = gone_objs(self, &body.parts);
                self.erase_body_quiet(body, objs);
                r.taken += 1;
            }
        }
        // spiders: stood again in a lair of their own, away from everyone
        // (a spawned one is taken away for good, the list a place shorter, D-177's addition)
        let mut i = 0;
        while i < self.spiders.len() {
            let at = self.spiders[i].spider.torso_state(&self.world).0;
            if in_area(at) {
                let n = self.spiders.len();
                self.erase(eraser::Erasable::Spider(i), 0);
                r.taken += 1;
                if self.spiders.len() < n {
                    continue;
                }
            }
            i += 1;
        }
        // vehicles nobody drives (`plot_held` waited for the driven ones)
        for slot in 0..self.vehs.len() {
            let Some((p, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                continue;
            };
            if !in_area(p) {
                continue;
            }
            let homeless = self.homes.get(slot).copied().flatten().is_none();
            let kerb = self.plot_edge(k, p);
            self.erase_vehicle(slot);
            if homeless && let Some(g) = self.gone.iter_mut().find(|g| g.slot == slot) {
                g.home = (kerb.0.with_y(0.0), kerb.1);
            }
            r.taken += 1;
        }
        // anything loose: set down on the sidewalk beside the plot (what stands over the area found
        // by the world's own broad phase, not by looking at every object)
        let mut near: HashSet<BodyId> = HashSet::new();
        for a in area {
            let a = bounds(a);
            let half = Vec3::new((a[2] - a[0]) / 2.0, 40.0, (a[3] - a[1]) / 2.0);
            let c = Vec3::new((a[0] + a[2]) / 2.0, 38.0, (a[1] + a[3]) / 2.0);
            if let Ok(shape) = Shape::new_box(half.into()) {
                let q = oxijolt::CollideShape::new(&shape, v3(c), Quat::IDENTITY.into());
                if let Ok(hits) = self.world.collide_shape(&q, &QueryFilter::new()) {
                    near.extend(hits.iter().map(|h| h.body));
                }
            }
        }
        let skip: HashSet<BodyId> = self
            .vehs
            .iter()
            .flat_map(|v| {
                std::iter::once(v.built.chassis).chain(v.built.panels.iter().map(|p| p.body))
            })
            .collect();
        let mut moved = Vec::new();
        for o in 0..self.objs.len() {
            let ob = &self.objs[o];
            let Some(b) = ob
                .body
                .filter(|_| ob.alive && ob.puppet.is_none() && ob.fixed.is_none())
            else {
                continue;
            };
            if !near.contains(&b)
                || skip.contains(&b)
                || !self
                    .world
                    .body(b)
                    .is_ok_and(|x| x.motion_type() == MotionType::Dynamic)
            {
                continue;
            }
            let at = self.body_at(b);
            if in_area(at) {
                moved.push((b, self.plot_edge(k, at).0));
            }
        }
        for (b, to) in moved {
            self.let_go_of(b);
            if let Ok(mut body) = self.world.body_mut(b) {
                let _ = body.set_position_and_rotation(
                    v3(to + Vec3::Y * 0.8),
                    Quat::IDENTITY.into(),
                    oxijolt::Activation::Activate,
                );
                let _ = body.set_linear_velocity(oxijolt::Vec3::ZERO);
                let _ = body.set_angular_velocity(oxijolt::Vec3::ZERO);
            }
            r.set_down += 1;
        }
    }

    /// The nearest place to `at` on the street side of plot `k`: on the sidewalk beside it, and
    /// facing along the street there (degrees, 0 along +z), for a car its kerb lane.
    fn plot_edge(&self, k: usize, at: Vec3) -> (Vec3, f32) {
        let plot = self.plots()[k];
        // (a layout's plot, D-180: the nearest place 1.5 m out over its block's outline, facing
        // along that side)
        if let Some(poly) = plot.outline.and_then(|i| self.city.layout_blocks.get(i)) {
            let n = poly.len();
            let mut best = (Vec3::ZERO, 0.0, f32::MAX);
            for i in 0..n {
                let (a, b) = (
                    Vec3::new(poly[i][0], 0.0, poly[i][1]),
                    Vec3::new(poly[(i + 1) % n][0], 0.0, poly[(i + 1) % n][1]),
                );
                let d = b - a;
                let t =
                    ((at.with_y(0.0) - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.1, 0.9);
                let u = d.normalize_or_zero();
                let p = a + d * t + Vec3::new(u.z, 0.0, -u.x) * 1.5;
                let dist = p.distance(at.with_y(0.0));
                if dist < best.2 {
                    best = (
                        p.with_y(city::KERB_HEIGHT),
                        u.x.atan2(u.z).to_degrees(),
                        dist,
                    );
                }
            }
            return (best.0, best.1);
        }
        let rect = plot.rect;
        let blk = city::daily::block_of(&self.city, k);
        let mut best = (Vec3::ZERO, 0.0, f32::MAX);
        for s in city::daily::fronts(rect, blk) {
            let (p, heading) = match s {
                "-x" => (
                    Vec3::new(
                        blk[0] - 1.5,
                        city::KERB_HEIGHT,
                        at.z.clamp(rect[1] + 2.0, rect[3] - 2.0),
                    ),
                    0.0,
                ),
                "+x" => (
                    Vec3::new(
                        blk[2] + 1.5,
                        city::KERB_HEIGHT,
                        at.z.clamp(rect[1] + 2.0, rect[3] - 2.0),
                    ),
                    180.0,
                ),
                "-z" => (
                    Vec3::new(
                        at.x.clamp(rect[0] + 2.0, rect[2] - 2.0),
                        city::KERB_HEIGHT,
                        blk[1] - 1.5,
                    ),
                    270.0,
                ),
                _ => (
                    Vec3::new(
                        at.x.clamp(rect[0] + 2.0, rect[2] - 2.0),
                        city::KERB_HEIGHT,
                        blk[3] + 1.5,
                    ),
                    90.0,
                ),
            };
            let d = (p - at).with_y(0.0).length();
            if d < best.2 {
                best = (p, heading, d);
            }
        }
        (best.0, best.1)
    }

    /// The town's things at `gone` (indices, rising) taken out of `things`: what the spells keep of
    /// a despawned town thing (D-177: its index among `things`, to be made again in its place)
    /// follows the indices after them down, and one of those gone is forgotten (its plot is another
    /// town now).
    fn fixtures_gone(&mut self, gone: &[usize]) {
        let fix = |i: usize| -> Option<usize> {
            match gone.binary_search(&i) {
                Ok(_) => None,
                Err(before) => Some(i - before),
            }
        };
        let keep = |t: &mut crate::spells::Taken| match &mut t.took {
            crate::spells::Took::Thing {
                fixture: Some(i), ..
            } => match fix(*i) {
                Some(n) => {
                    *i = n;
                    true
                }
                None => false,
            },
            _ => true,
        };
        for c in self.spells.casters.iter_mut() {
            c.taken.retain_mut(keep);
        }
        self.spells.back.retain_mut(keep);
    }

    /// Whoever holds body `b` lets it go.
    pub(crate) fn let_go_of(&mut self, b: BodyId) {
        for p in self.players.iter_mut() {
            if p.held == Some(b) {
                p.held = None;
                p.rigid = false;
            }
            p.selected.retain(|s| *s != b);
        }
    }

    /// Plot `k`'s own town (`f`, made by `city::plot_town`) stood on it: drawn after the town's
    /// parts, its lights on the ends of the town's, its static bodies, things, barrels, cars and
    /// alleys made.
    fn plot_make(
        &mut self,
        k: usize,
        f: &mut city::City,
        r: &mut Remake,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let n = self.plots().len();
        let props = city::take_props(f);
        let l0 = self.city.lights.len();
        self.city.lights.extend(f.lights.drain(..));
        let l1 = self.city.lights.len();
        if self.town.plot_lights.len() < n {
            self.town.plot_lights.resize(n, (0, 0));
            self.town.plot_bodies.resize(n, Vec::new());
        }
        self.town.plot_lights[k] = (l0, l1);
        // its static bodies
        let mut bodies = Vec::new();
        for p in &f.parts {
            if let Some((shape, c, q)) = breakables::static_shape(p)? {
                bodies.push(
                    self.world.create_body(
                        &shape,
                        &BodySettings::new_static()
                            .position(v3(c))
                            .rotation(q.into())
                            .friction(0.8),
                    )?,
                );
            }
        }
        // (and the hulls under its flats, where the town has hills, D-186: 64 to a static compound,
        // as the town's are)
        for chunk in f.solids.chunks(64) {
            let mut hulls = Vec::with_capacity(chunk.len());
            for pts in chunk {
                let o = pts.iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p)) / pts.len() as f32;
                let local: Vec<oxijolt::Vec3> =
                    pts.iter().map(|p| (Vec3::from(*p) - o).into()).collect();
                hulls.push((Shape::new_convex_hull_with_convex_radius(&local, 0.02)?, o));
            }
            let centre = hulls.iter().fold(Vec3::ZERO, |a, h| a + h.1) / hulls.len() as f32;
            let children: Vec<oxijolt::CompoundChild> = hulls
                .iter()
                .map(|(shape, o)| oxijolt::CompoundChild {
                    shape,
                    position: (*o - centre).into(),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                })
                .collect();
            bodies.push(
                self.world.create_body(
                    &Shape::new_compound(&children)?,
                    &BodySettings::new_static()
                        .position(v3(centre))
                        .friction(0.8),
                )?,
            );
        }
        r.parts_made = f.parts.len();
        r.bodies_made = bodies.len();
        self.town.plot_bodies[k] = bodies;
        if self.city.plots.len() < n {
            self.city.plots.resize(n, city::Frag::default());
        }
        self.city.plots[k] = city::Frag {
            parts: std::mem::take(&mut f.parts),
            emis: std::mem::take(&mut f.emis),
            halos: std::mem::take(&mut f.halos),
            signs: std::mem::take(&mut f.signs),
        };
        // its things: held ones welded where they stand, free ones awake to settle where they fell
        for mut t in props.things {
            t.lights = t.lights.iter().map(|i| i + l0).collect();
            t.owner = Some(Owner::Plot(k as u16));
            if t.shapes.is_empty() {
                continue;
            }
            let i = self.build_thing(&t, None)?;
            if t.anchor.is_none()
                && let Ok(mut b) = self.world.body_mut(self.things[i].body)
            {
                b.activate();
            }
            r.things_made += 1;
        }
        for b in props.barrels {
            let b = city::Barrel {
                light: b.light.map(|i| i + l0),
                owner: Some(Owner::Plot(k as u16)),
                ..b
            };
            self.make_plot_barrel(&b)?;
            r.things_made += 1;
        }
        // its parked cars, as the town's are (a sedan, a wagon or a hatch, in its own paint)
        let models = town_cars(&f.cars);
        for (car, &model) in f.cars.iter().zip(&models) {
            let mut file = vehicle::load(&self.root.join(vehicle::model_path(model)))
                .map_err(|e| e.join("; "))?;
            tune(&mut file);
            let fwd = Quat::from_rotation_y(car.yaw) * Vec3::X;
            let heading = fwd.x.atan2(fwd.z).to_degrees();
            let group = 1 + self.vehs.len() as u32;
            let slot = self.spawn_vehicle(
                model,
                file,
                group,
                car.at,
                heading,
                false,
                Some(retro::town_paint(model, &car.slot)),
            )?;
            self.town.cars.push((slot, Owner::Plot(k as u16), car.at));
            r.cars_made += 1;
        }
        r.alleys = f.alleys.len();
        self.city.alleys.append(&mut f.alleys);
        Ok(())
    }

    /// A fire barrel of a plot re-made, as the town's are made (`Game::with_city`): its drum from
    /// its file, standing level and clear of everything near where it was drawn, asleep.
    fn make_plot_barrel(&mut self, b: &city::Barrel) -> Result<(), Box<dyn std::error::Error>> {
        let barrel = things().get("barrel")?;
        let drum_built = barrel.build(&[])?;
        let drum = thing::compound(&drum_built, 0.0)?;
        let (drum_half, drum_at) = drum_built
            .first()
            .map(|b| (b.half, b.centre))
            .ok_or("things/barrel.toml: no part")?;
        let (smothers, moved) = barrel.burns().unwrap_or((f32::INFINITY, f32::INFINITY));
        let (boom, burst_dv, armed_dv) =
            barrel
                .explodes()
                .unwrap_or((0.0, f32::INFINITY, f32::INFINITY));
        let drawn = b.at + drum_at;
        let floor = self.floor_at(drawn.x, drawn.z, drawn.y + 0.6);
        let home = drawn.with_y(floor + drum_half.y + 0.01);
        let body = self.world.create_body(
            &drum,
            &BodySettings::new_dynamic()
                .position(v3(home))
                .mass(barrel.mass_of(&drum_built))
                .friction(barrel.friction)
                .motion_quality(MotionQuality::LinearCast)
                .activation(oxijolt::Activation::DontActivate),
        )?;
        let id = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "cyl",
                dims: [drum_half.y, drum_half.x, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"s": drum_built[0].colour, "fire": b.ch, "light": b.light}),
            }],
        );
        self.objs[id].mat = barrel.material();
        self.barrels.push(BarrelState {
            obj: id,
            body,
            home,
            light: b.light,
            burning: barrel.burns().is_some(),
            tipped: 0,
            smothers: (smothers * 60.0).min(u32::MAX as f32) as u32,
            moved,
            boom,
            burst_dv,
            armed_dv,
            shots: 0,
            last: Vec3::ZERO,
            armed: 0,
            owner: b.owner,
        });
        Ok(())
    }
}
