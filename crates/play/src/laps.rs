//! Lap times on the race track, and the records that last (D-135; the owner, on the sandbox
//! plan's fifth question, D-124: "records, leader board").
//!
//! - **A lap** starts and ends when a player crosses the start line in the race's direction
//!   (west over it, `city::Track::crossed`), driving a vehicle (its middle) or on foot (their
//!   body), and counts only if they passed the checkpoint at the middle of every corner on the
//!   way, in the race's order (`city::Track::checkpoints`: north-west, south-west, south-east,
//!   north-east). A checkpoint is a line across the whole of the ring at the corner's middle,
//!   from the sound wall to the closing wall, so a car anywhere on the track's side of the
//!   sound wall crosses it; going in at a gate, across the highway and out at another misses the
//!   corners between, and the lap does not count. Crossing a checkpoint back un-passes it;
//!   crossing the line back calls the lap off.
//! - **Timed in the game's ticks** (60 a second), from the tick the line was crossed to the tick
//!   it was crossed again: exact, and the same at any frame rate or server load.
//! - **Classes**: a record is per vehicle model, and on foot is a class of its own. A lap is the
//!   driver's, in what they drove the whole way: getting out, into another, dying or being moved
//!   more than `JUMP` m in a tick (a respawn, the eraser, a reset) calls it off. Riders do not lap.
//! - **No helicopter** (D-136; the owner: "no racing helicopters"): flying one is no lap, and a
//!   helicopter's lap in a records file is not read.
//! - **Records that last**: the best lap of each name in each model, and the last lap set, in
//!   `laps.json` in the state folder (`GORYMATTER_STATE`, or `GORYMATTER_LAPS` named outright).
//!   Unlike the wrecks (D-130), they outlast a restart and a deploy. A lap keeps the name the
//!   player goes by (as the deaths board has it, D-72), the model, the ticks and the date (UTC).
//!   A player who has not named themselves ("player N") is kept on this server's boards only,
//!   never in the file. The overall top list is the fastest of those bests: one row a name and
//!   model, so one driver in one car cannot fill the board.
//! - **Written whole**: under a lock, the file read again (the other release's laps, during a
//!   deploy's overlap, D-33), these merged in, a temp file written and renamed over it, so a
//!   crash never leaves it torn; one that does not read is set aside as `laps.json.bad`. With
//!   no state folder the records are kept in memory only, which is what the tests and a plain
//!   `cargo run` get: in a test only `GORYMATTER_LAPS` names a file.
//! - **The boards**: the leaderboard and the timing tower by the line (`city/laps.rs`), screens
//!   on the laps and timing feeds (`play::screen`); the billboard downtown shows the lap record
//!   in the free row over its standing numbers. `PLAY_NO_LAP_BOARDS=1` leaves their two bodies
//!   out, for a dice comparison.

use super::*;
use screen::{COLS, LINES, Row, fit, ink};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::time::SystemTime;

/// Ticks a second (`DT`).
const RATE: u64 = 60;
/// A move this far in a tick is no driving or running (a respawn, the eraser, a reset): the lap
/// under way is called off, as the counters leave such a move out of the distances (D-77).
const JUMP: f32 = 5.0;
/// What laps nothing (D-136: "no racing helicopters").
const NO_LAPS: [&str; 1] = [crate::heli::MODEL];
/// How often a server looks whether the other release wrote the file (5 s), as the stats do.
const SYNC_EVERY: u64 = 300;
/// The leaderboard's rows, and the timing tower's laps under way.
pub(crate) const TOP: usize = 10;
const UNDER_WAY: usize = 8;
/// The by-vehicle page's rows.
const MODELS_A_PAGE: usize = 15;
/// What a lap on foot is kept under, as a vehicle's model.
pub(crate) const FOOT: &str = "foot";

/// A lap set: who (the name they go by), in what (a vehicle's model, or `FOOT`), how long
/// (ticks), and when (the date, UTC, and the moment, ms since 1970).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lap {
    pub name: String,
    pub model: String,
    pub ticks: u64,
    pub date: String,
    pub at: u64,
}

impl Lap {
    /// From the file: a name cleaned as a player's own is, a plain model, whole ticks; none if
    /// any of those is missing.
    fn read(v: &Value) -> Option<Lap> {
        let name = clean_name(v.get("name")?.as_str()?)?;
        let model = v.get("model")?.as_str()?;
        let plain = !model.is_empty()
            && model.len() <= 16
            && model
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        let ticks = v.get("ticks")?.as_u64().filter(|t| *t > 0)?;
        if NO_LAPS.contains(&model) {
            return None;
        }
        let date = v
            .get("date")
            .and_then(Value::as_str)
            .filter(|d| d.len() <= 10 && d.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
            .unwrap_or("")
            .to_string();
        let at = v.get("at").and_then(Value::as_u64).unwrap_or(0);
        plain.then(|| Lap {
            name,
            model: model.to_string(),
            ticks,
            date,
            at,
        })
    }

    fn json(&self) -> Value {
        json!({
            "name": self.name,
            "model": self.model,
            "ticks": self.ticks,
            "time": lap_time(self.ticks),
            "date": self.date,
            "at": self.at,
        })
    }

    fn key(&self) -> (String, String) {
        (self.name.clone(), self.model.clone())
    }

    /// Faster than `o`: fewer ticks, then set first, then by name.
    fn beats(&self, o: &Lap) -> bool {
        (self.ticks, self.at, &self.name) < (o.ticks, o.at, &o.name)
    }
}

/// A lap's time as the boards show it, minutes, seconds and hundredths ("1:23.45"), from its
/// ticks (a tick is a hundredth and two thirds, so no two lap times read the same).
pub(crate) fn lap_time(ticks: u64) -> String {
    let cs = (ticks * 100 + RATE / 2) / RATE;
    format!("{}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// A lap under way's time so far, in whole seconds ("1:05").
fn running_time(ticks: u64) -> String {
    let s = ticks / RATE;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A model as the boards name it, short enough for their columns (11 characters).
pub(crate) fn label(model: &str) -> &str {
    match model {
        FOOT => "on foot",
        "jeep2" => "jeep v2",
        "jeep3" => "jeep v3",
        "jeep4" => "jeep v4",
        "police" => "police car",
        // (D-145's addition)
        "roadcop" => "police roadster",
        "cyber" => "cyber truck",
        "tuktuk" => "tuk tuk",
        "muscle" => "muscle car",
        "hatch" => "hatchback",
        "rally" => "rally car",
        "van" => "cargo van",
        "trackcar" => "track car",
        "bus" => "school bus",
        "ebike" => "e-bike",
        "dump" => "dump truck",
        "dozer" => "bulldozer",
        "roller" => "steamroller",
        "trash" => "trash truck",
        "loader" => "front loader",
        other => other,
    }
}

/// Today (UTC) as "YYYY-MM-DD", and the moment, ms since 1970: a record's date. The wall clock
/// is read for this alone; the lap itself is timed in ticks.
pub(crate) fn today() -> (String, u64) {
    let ms = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let (y, m, d) = civil((ms / 86_400_000) as i64);
    (format!("{y:04}-{m:02}-{d:02}"), ms)
}

/// The date `days` after 1970-01-01 (the proleptic Gregorian calendar's).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// What a player is lapping in, to tell when that changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ride {
    Foot,
    /// A Jolt vehicle, by its chassis.
    Jolt(BodyId),
    /// A beam car, by its slot and how many times it has been made new.
    Beam(usize, u32),
}

/// A player's lap under way: what in, where they were last tick, the tick the lap began (none:
/// not on one, until they cross the line forward), and how many of the checkpoints they have
/// passed in turn.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub ride: Ride,
    pub model: &'static str,
    pub at: Vec3,
    pub start: Option<u64>,
    pub next: usize,
    /// Where it was before this tick's move, and whether this tick's move crossed the line
    /// (forward, and at what share of the move): what the race reads (D-136).
    pub prev: Vec3,
    pub crossed: Option<(bool, f32)>,
    /// In a race from the grid (D-136): its lap began at the go, and its next crossing forward is
    /// its start, not a lap.
    pub grid: bool,
}

impl Run {
    pub(crate) fn new(ride: Ride, model: &'static str, at: Vec3) -> Run {
        Run {
            ride,
            model,
            at,
            start: None,
            next: 0,
            prev: at,
            crossed: None,
            grid: false,
        }
    }

    /// This tick: in `ride` (`model`) at `to`, at tick `tick`; a finished lap's ticks. A
    /// change of ride or a jump calls the lap off and starts afresh from here.
    pub(crate) fn moved(
        &mut self,
        c: &city::City,
        ride: Ride,
        model: &'static str,
        to: Vec3,
        tick: u64,
    ) -> Option<u64> {
        if ride != self.ride || model != self.model || self.at.distance(to) > JUMP {
            *self = Run::new(ride, model, to);
            return None;
        }
        self.advance(c, to, tick)
    }

    /// The move from where it was to `to` at tick `tick`, against the checkpoints and the line.
    pub(crate) fn advance(&mut self, c: &city::City, to: Vec3, tick: u64) -> Option<u64> {
        let from = std::mem::replace(&mut self.at, to);
        self.prev = from;
        self.crossed = None;
        let track = c.track.as_ref()?;
        let n = track.checkpoints.len();
        for (i, cp) in track.checkpoints.iter().enumerate() {
            let Some((fwd, _)) = city::crossing(cp.line, cp.forward, from, to) else {
                continue;
            };
            if fwd {
                if i == self.next {
                    self.next += 1;
                } else if i == 0 && self.next == n {
                    // (round again without crossing the line: beside it, off the track)
                    self.start = None;
                    self.next = 1;
                }
            } else if self.next == i + 1 {
                self.next = i;
            }
        }
        let (fwd, at) = track.crossed_at(from, to)?;
        let share = ((at - from).length() / (to - from).length().max(1e-6)).clamp(0.0, 1.0);
        self.crossed = Some((fwd, share));
        // (off the grid in a race: this crossing is its start, its lap begun at the go, D-136)
        if fwd && self.grid {
            self.grid = false;
            return None;
        }
        self.grid = false;
        if !fwd {
            self.start = None;
            self.next = 0;
            return None;
        }
        let done = match self.start {
            Some(s) if self.next == n => Some(tick - s),
            _ => None,
        };
        self.start = Some(tick);
        self.next = 0;
        done
    }
}

/// Where the records are kept: `GORYMATTER_LAPS`, else `laps.json` in `GORYMATTER_STATE`; none
/// (memory only) with neither, and in a test unless it names `GORYMATTER_LAPS` outright, so no
/// test ever writes a live state folder.
pub(crate) fn path_from_env() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    path_in(var("GORYMATTER_LAPS"), var("GORYMATTER_STATE"), cfg!(test))
}

fn path_in(named: Option<OsString>, state: Option<OsString>, test: bool) -> Option<PathBuf> {
    let named = named.map(PathBuf::from);
    if test {
        return named;
    }
    named.or_else(|| state.map(|s| PathBuf::from(s).join("laps.json")))
}

/// The bests by name and model, and the last lap set.
type Kept = (BTreeMap<(String, String), Lap>, Option<Lap>);

/// The file's laps: none if there is no file, an error if it does not read.
fn read_file(path: &Path) -> Result<Option<Kept>, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let best = v
        .get("best")
        .and_then(Value::as_array)
        .ok_or("no \"best\" in it")?;
    let mut out: BTreeMap<(String, String), Lap> = BTreeMap::new();
    for lap in best.iter().filter_map(Lap::read) {
        keep(&mut out, lap);
    }
    let last = v.get("last").and_then(Lap::read);
    Ok(Some((out, last)))
}

/// `lap` into `to` if it is the best of its name and model there.
fn keep(to: &mut BTreeMap<(String, String), Lap>, lap: Lap) {
    match to.get(&lap.key()) {
        Some(o) if !lap.beats(o) => {}
        _ => {
            to.insert(lap.key(), lap);
        }
    }
}

/// The later of two last laps.
fn later(a: Option<Lap>, b: Option<Lap>) -> Option<Lap> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.at >= a.at { b } else { a }),
        (a, b) => a.or(b),
    }
}

/// The race track's records (D-135).
#[derive(Default)]
pub(crate) struct Records {
    /// The file; none: memory only.
    path: Option<PathBuf>,
    /// The bests and the last lap as the file held them when last read or written.
    disk: BTreeMap<(String, String), Lap>,
    last_disk: Option<Lap>,
    /// Named players' bests set here and not yet in the file, and the last lap set here (kept to
    /// try again if a write fails).
    pending: BTreeMap<(String, String), Lap>,
    pending_last: Option<Lap>,
    /// The unnamed players' bests: this server's boards only.
    session: BTreeMap<(String, String), Lap>,
    /// The last lap set here, named or not.
    last_here: Option<Lap>,
    /// The file's modified time and length when last read or written.
    seen: Option<(SystemTime, u64)>,
}

impl Records {
    /// The records kept at `path` (none: memory only).
    pub(crate) fn open(path: Option<PathBuf>) -> Records {
        let mut r = Records {
            path,
            ..Records::default()
        };
        if let Some(path) = &r.path {
            match read_file(path) {
                Ok(k) => {
                    let (disk, last) = k.unwrap_or_default();
                    println!(
                        "play: lap records kept in {} ({} bests)",
                        path.display(),
                        disk.len()
                    );
                    r.disk = disk;
                    r.last_disk = last;
                }
                Err(e) => eprintln!(
                    "play: {} does not read ({e}); it is set aside at the next lap",
                    path.display()
                ),
            }
            r.seen = stats::stamp(path);
        } else {
            println!(
                "play: lap records kept in memory only (no GORYMATTER_LAPS or GORYMATTER_STATE)"
            );
        }
        r
    }

    /// A lap set; `own` if its player named themselves (only those are kept in the file).
    pub(crate) fn lap(&mut self, lap: Lap, own: bool) {
        self.last_here = Some(lap.clone());
        if !own {
            keep(&mut self.session, lap);
            return;
        }
        self.pending_last = Some(lap.clone());
        keep(&mut self.pending, lap);
        if let Err(e) = self.flush() {
            eprintln!("play: lap records not written ({e}); kept to try again");
        }
    }

    /// What was set here into the file: under the lock, the file read again, these merged in,
    /// a temp file written and renamed over it.
    pub(crate) fn flush(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            for (_, lap) in std::mem::take(&mut self.pending) {
                keep(&mut self.disk, lap);
            }
            self.last_disk = later(self.last_disk.take(), self.pending_last.take());
            return Ok(());
        };
        if self.pending.is_empty() && self.pending_last.is_none() {
            return Ok(());
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(stats::with_suffix(&path, ".lock"))?;
        lock.lock()?;
        let (mut best, last) = match read_file(&path) {
            Ok(k) => k.unwrap_or_default(),
            Err(e) => {
                let bad = stats::with_suffix(&path, ".bad");
                eprintln!(
                    "play: {} did not read ({e}); set aside as {}",
                    path.display(),
                    bad.display()
                );
                fs::rename(&path, &bad)?;
                Kept::default()
            }
        };
        for lap in self.pending.values() {
            keep(&mut best, lap.clone());
        }
        let last = later(last, self.pending_last.clone());
        let mut rows: Vec<&Lap> = best.values().collect();
        rows.sort_by(|a, b| (a.ticks, a.at, &a.name).cmp(&(b.ticks, b.at, &b.name)));
        let text = serde_json::to_string_pretty(&json!({
            "version": 1,
            "best": rows.iter().map(|l| l.json()).collect::<Vec<_>>(),
            "last": last.as_ref().map(Lap::json),
        }))
        .map_err(io::Error::other)?;
        stats::write_whole(&path, &text)?;
        self.seen = stats::stamp(&path);
        self.disk = best;
        self.last_disk = last;
        self.pending.clear();
        self.pending_last = None;
        drop(lock);
        Ok(())
    }

    /// Reads the file again if it changed since this server last read or wrote it (the other
    /// release's laps).
    pub(crate) fn sync(&mut self) {
        let Some(path) = &self.path else { return };
        let now = stats::stamp(path);
        if now == self.seen {
            return;
        }
        // (half a file never happens, the writes are renamed into place; one that does not read
        // is left to the next write)
        if let Ok(k) = read_file(path) {
            let (disk, last) = k.unwrap_or_default();
            self.disk = disk;
            self.last_disk = last;
            self.seen = now;
        }
    }

    /// Every best (the file's, set here since, the unnamed's here), fastest first.
    pub(crate) fn bests(&self) -> Vec<Lap> {
        let mut all = self.disk.clone();
        for lap in self.pending.values().chain(self.session.values()) {
            keep(&mut all, lap.clone());
        }
        let mut rows: Vec<Lap> = all.into_values().collect();
        rows.sort_by(|a, b| (a.ticks, a.at, &a.name).cmp(&(b.ticks, b.at, &b.name)));
        rows
    }

    /// The fastest lap in each model, fastest first.
    pub(crate) fn by_model(&self) -> Vec<Lap> {
        let mut seen: Vec<String> = Vec::new();
        self.bests()
            .into_iter()
            .filter(|l| {
                let first = !seen.contains(&l.model);
                if first {
                    seen.push(l.model.clone());
                }
                first
            })
            .collect()
    }

    /// `name`'s best in `model`.
    pub(crate) fn best_of(&self, name: &str, model: &str) -> Option<Lap> {
        self.bests()
            .into_iter()
            .find(|l| l.name == name && l.model == model)
    }

    /// The last lap set: here, or as the file has it, whichever is later.
    pub(crate) fn last(&self) -> Option<Lap> {
        later(
            later(self.last_disk.clone(), self.pending_last.clone()),
            self.last_here.clone(),
        )
    }
}

impl Game {
    /// The race track's leaderboard and timing tower (`city/laps.rs`), made at the first step
    /// after everything else, the helicopter included, so every body made before them is made as
    /// it was; each a thing held at its foot with a screen on its feed. `PLAY_NO_TRACK=1` leaves
    /// them out with the track.
    pub(crate) fn make_lap_boards(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let things = std::mem::take(&mut self.lap_things);
        // (`PLAY_NO_LAP_BOARDS=1` leaves them out, for comparing a scene whose dice their two
        // bodies turn, as `PLAY_NO_DUMP` does the dump truck, D-133)
        if std::env::var_os("PLAY_NO_TRACK").is_some()
            || std::env::var_os("PLAY_NO_LAP_BOARDS").is_some()
        {
            return Ok(());
        }
        for t in things {
            let i = self.build_thing(&t, None)?;
            let feed = match t.kind {
                city::Thing::LapBoard => screen::Feed::Laps,
                city::Thing::TimingTower => screen::Feed::Timing,
                city::Thing::StartGantry => screen::Feed::Lights,
                _ => screen::Feed::PhotoTop,
            };
            let first = self.screens.len();
            self.hang_screens(&t, self.things[i].body, feed)?;
            // (the photo board's second screen is the finish from the side, D-136)
            if t.kind == city::Thing::PhotoBoard {
                if let Some(s) = self.screens.get_mut(first + 1) {
                    s.feed = screen::Feed::PhotoSide;
                }
            }
        }
        // (and the race's two switches after them, D-136)
        self.make_race_switches()?;
        // (and the cars of the car park by the dealership, parked, D-136's addition; the sedan
        // that left it for the fountain where players start first, in the turn it had there,
        // D-140)
        let parked: Vec<_> = self
            .city
            .start_cars
            .iter()
            .cloned()
            .chain(
                self.city
                    .pits
                    .as_ref()
                    .map(|p| p.parked.clone())
                    .unwrap_or_default(),
            )
            .collect();
        for (model, at, heading) in parked {
            let bay = city::Bay {
                model,
                name: model,
                at,
                heading,
                spot: at,
                lines: None,
            };
            self.lot_vehicle(&bay, self.vehs.len())?;
        }
        Ok(())
    }

    /// Each tick: each player's move against the start line and the checkpoints, driving (a
    /// Jolt vehicle or a beam car they drive) or on foot; a lap finished is kept.
    pub(crate) fn tend_laps(&mut self) {
        if self.tick % SYNC_EVERY == 0 {
            self.records.sync();
        }
        if self.gates.is_empty() {
            return;
        }
        let mut done = Vec::new();
        let mut here = Vec::with_capacity(self.players.len());
        for p in &self.players {
            here.push(p.id);
            let now: Option<(Ride, &'static str, Vec3)> = match p.mode {
                Mode::Walk => p
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| (Ride::Foot, FOOT, Vec3::from(c.position()))),
                Mode::Drive { veh }
                    if self
                        .vehs
                        .get(veh)
                        .is_some_and(|v| v.driver == Some(p.id) && !NO_LAPS.contains(&v.model)) =>
                {
                    let v = &self.vehs[veh];
                    pose(&self.world, v.built.chassis)
                        .map(|q| (Ride::Jolt(v.built.chassis), v.model, q.0))
                }
                Mode::Beam { car } if self.beams.get(car).is_some_and(|b| !b.gone) => {
                    let b = &self.beams[car];
                    Some((Ride::Beam(car, b.life), b.model, b.body.frame().0))
                }
                _ => None,
            };
            let Some((ride, model, at)) = now else {
                self.lap_runs.remove(&p.id);
                continue;
            };
            match self.lap_runs.get_mut(&p.id) {
                Some(r) => {
                    if let Some(ticks) = r.moved(&self.city, ride, model, at, self.tick) {
                        done.push((p.id, model, ticks));
                    }
                }
                None => {
                    self.lap_runs.insert(p.id, Run::new(ride, model, at));
                }
            }
        }
        self.lap_runs.retain(|id, _| here.contains(id));
        for &(id, model, ticks) in &done {
            self.lap_done(id, model, ticks);
        }
        // (and the race, D-136)
        self.race_tick(&done);
    }

    /// The player with id `id` finished a lap in `model` in `ticks`: kept under their name.
    fn lap_done(&mut self, id: u32, model: &str, ticks: u64) {
        let Some((name, own)) = self.credited(Some(id)) else {
            return;
        };
        let before = self.records.best_of(&name, model);
        let (date, at) = today();
        self.records.lap(
            Lap {
                name: name.clone(),
                model: model.to_string(),
                ticks,
                date,
                at,
            },
            own,
        );
        println!(
            "play: {name} lapped the race track {} in {} ({ticks} ticks){}",
            label(model),
            lap_time(ticks),
            match before {
                Some(b) if b.ticks <= ticks => format!(", best {}", lap_time(b.ticks)),
                Some(b) => format!(", a best by {}", lap_time(b.ticks - ticks)),
                None => ", the first".into(),
            }
        );
    }

    /// The leaderboard's pages (D-135): the fastest laps (`TOP`, one row a name and model), then
    /// each model's record, `MODELS_A_PAGE` a page.
    pub(crate) fn laps_pages(&self) -> Vec<Vec<Row>> {
        use ink::*;
        let bests = self.records.bests();
        let models = self.records.by_model();
        let n = 1 + models.len().div_ceil(MODELS_A_PAGE).max(1);
        let title = |right: &str| (PINK, format!(" GORY MATTER{:>w$}", right, w = COLS - 12));
        let lap_m = self.city.track.as_ref().map_or(0.0, |t| t.lap);
        let foot = (
            BRIGHT_GREEN,
            format!(" A LAP: {} M, ALL FOUR CORNERS", thousands(lap_m)),
        );
        let footer = |page: usize| {
            let left = " WEST OVER THE LINE TO START";
            let right = format!("{page}/{n}");
            (
                DARK,
                format!(
                    "{left}{}{right}",
                    " ".repeat(COLS.saturating_sub(left.len() + right.len()))
                ),
            )
        };
        let finish = |mut rows: Vec<Row>, page: usize| -> Vec<Row> {
            while rows.len() < LINES - 2 {
                rows.push((BLACK, String::new()));
            }
            rows.truncate(LINES - 2);
            rows.push(foot.clone());
            rows.push(footer(page));
            rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()
        };
        let mut pages = Vec::with_capacity(n);
        let mut rows = vec![
            title("FASTEST LAPS"),
            (
                BRIGHT_CYAN,
                format!("  #  {:<13} {:<11} {:>9}", "NAME", "VEHICLE", "TIME"),
            ),
        ];
        if bests.is_empty() {
            rows.push((DARK, "  no laps yet".into()));
        }
        for (k, l) in bests.iter().take(TOP).enumerate() {
            let c = if k == 0 { YELLOW } else { WHITE };
            rows.push((
                c,
                format!(
                    " {:>2}  {:<13} {:<11} {:>9}",
                    k + 1,
                    cut(&l.name, 13),
                    label(&l.model),
                    lap_time(l.ticks)
                ),
            ));
        }
        pages.push(finish(rows, 1));
        for (p, chunk) in models
            .chunks(MODELS_A_PAGE)
            .chain(models.is_empty().then_some(&[][..]))
            .enumerate()
        {
            let mut rows = vec![
                title("RECORD BY VEHICLE"),
                (
                    BRIGHT_CYAN,
                    format!("  {:<11}  {:<13}  {:>9}", "VEHICLE", "NAME", "TIME"),
                ),
            ];
            if chunk.is_empty() {
                rows.push((DARK, "  no laps yet".into()));
            }
            for l in chunk {
                rows.push((
                    WHITE,
                    format!(
                        "  {:<11}  {:<13}  {:>9}",
                        label(&l.model),
                        cut(&l.name, 13),
                        lap_time(l.ticks)
                    ),
                ));
            }
            pages.push(finish(rows, p + 2));
        }
        pages
    }

    /// The timing tower's page (D-135): the laps under way (their names, what in, the corners
    /// passed, the time so far), the last lap set and its driver's best in it, the lap record.
    pub(crate) fn timing_pages(&self) -> Vec<Vec<Row>> {
        use ink::*;
        let n = self.city.track.as_ref().map_or(0, |t| t.checkpoints.len());
        let mut rows: Vec<Row> = vec![
            (PINK, format!(" GORY MATTER{:>w$}", "TIMING", w = COLS - 12)),
            (BRIGHT_CYAN, " ON A LAP".into()),
            (
                DARK,
                format!(
                    "  {:<13} {:<11} {:>4}  {:>6}",
                    "NAME", "VEHICLE", "CNR", "TIME"
                ),
            ),
        ];
        let mut under: Vec<(&Run, String)> = self
            .lap_runs
            .iter()
            .filter(|(_, r)| r.start.is_some())
            .filter_map(|(id, r)| {
                let p = self.players.iter().find(|p| p.id == *id)?;
                Some((r, p.name.clone()))
            })
            .collect();
        // (furthest round first: the most corners, then the longest under way)
        under.sort_by_key(|(r, name)| (std::cmp::Reverse(r.next), r.start, name.clone()));
        if under.is_empty() {
            rows.push((DARK, "  nobody on a lap".into()));
        }
        for (r, name) in under.iter().take(UNDER_WAY) {
            let so_far = self.tick.saturating_sub(r.start.unwrap_or(self.tick));
            rows.push((
                WHITE,
                format!(
                    "  {:<13} {:<11} {:>4}  {:>6}",
                    cut(name, 13),
                    label(r.model),
                    format!("{}/{n}", r.next),
                    running_time(so_far)
                ),
            ));
        }
        while rows.len() < 11 {
            rows.push((BLACK, String::new()));
        }
        // (the race, if one is on or just over, D-136)
        rows.push(self.race_line().unwrap_or((ink::BLACK, String::new())));
        let record = self.records.bests().into_iter().next();
        let line = |l: &Lap| {
            format!(
                "  {:<13} {:<11} {:>12}",
                cut(&l.name, 13),
                label(&l.model),
                lap_time(l.ticks)
            )
        };
        rows.push((BRIGHT_CYAN, " LAST LAP".into()));
        match self.records.last() {
            Some(l) => {
                let is_record = record.as_ref() == Some(&l);
                rows.push((if is_record { YELLOW } else { WHITE }, line(&l)));
                if let Some(b) = self.records.best_of(&l.name, &l.model) {
                    rows.push((
                        DARK,
                        format!("  {:<25} {:>12}", "best in it", lap_time(b.ticks)),
                    ));
                }
            }
            None => rows.push((DARK, "  none yet".into())),
        }
        while rows.len() < 16 {
            rows.push((BLACK, String::new()));
        }
        rows.push((BRIGHT_CYAN, " LAP RECORD".into()));
        rows.push(match &record {
            Some(l) => (YELLOW, line(l)),
            None => (DARK, "  none yet".into()),
        });
        while rows.len() < LINES - 1 {
            rows.push((BLACK, String::new()));
        }
        let lap_m = self.city.track.as_ref().map_or(0.0, |t| t.lap);
        rows.push((
            DARK,
            format!(" A LAP: {} M, WEST OVER THE LINE", thousands(lap_m)),
        ));
        vec![rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()]
    }

    /// The lap record as a row for the billboard downtown (D-135), if there is one.
    pub(crate) fn lap_record_row(&self) -> Option<Row> {
        let l = self.records.bests().into_iter().next()?;
        Some((
            ink::CYAN,
            fit(
                format!(
                    " LAP RECORD {} {}, {}",
                    lap_time(l.ticks),
                    l.name,
                    label(&l.model)
                ),
                COLS,
            ),
        ))
    }

    /// The records as boards for the lab's stats page (D-76's `/lab/stats.json`): the fastest
    /// laps, and each model's record.
    pub(crate) fn laps_lab(&self) -> Vec<Value> {
        let bests = self.records.bests();
        let row = |first: &str, second: &str, l: &Lap| {
            json!([first, second, lap_time(l.ticks), l.date.clone()])
        };
        vec![
            json!({
                "title": "Fastest laps",
                "note": "The race track's laps (D-135), one row a name and vehicle, fastest first. Named players are kept across deploys; \"player N\" only on this server.",
                "first": "name",
                "columns": ["vehicle", "time", "date"],
                "rows": bests.iter().map(|l| row(&l.name, label(&l.model), l)).collect::<Vec<_>>(),
            }),
            json!({
                "title": "Lap record by vehicle",
                "first": "vehicle",
                "columns": ["name", "time", "date"],
                "rows": self.records.by_model().iter().map(|l| row(label(&l.model), &l.name, l)).collect::<Vec<_>>(),
            }),
        ]
    }
}

/// `s` cut to `n` characters.
fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// A length to the metre with a comma every three figures ("2,280").
fn thousands(m: f32) -> String {
    let s = format!("{:.0}", m.max(0.0));
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A folder of its own under `train/runs/` (gitignored), emptied first.
    pub(crate) fn scratch(name: &str) -> PathBuf {
        let dir = repo_root()
            .join("train/runs")
            .join(format!("laps-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// The track's middle line round the ring the race's way, densely: its points (on the
    /// ground) and how far along each is from the north straight's start of the ring's list.
    pub(crate) fn middle(c: &city::City) -> (Vec<Vec3>, Vec<f32>, f32) {
        let h0 = c.half + city::HW_VERGE;
        let ring = city::ring(h0, city::TRACK_IN + city::TRACK_WIDTH / 2.0, 1.0, 1.0);
        let mut pts = vec![ring[0].0];
        let mut s = vec![0.0];
        for (a, b, _) in &ring {
            let _ = a;
            s.push(s.last().unwrap() + pts.last().unwrap().distance(*b));
            pts.push(*b);
        }
        let total = *s.last().unwrap();
        (pts, s, total)
    }

    /// The point `at` m along the middle line (any number: round and round), on the ground.
    pub(crate) fn point(m: &(Vec<Vec3>, Vec<f32>, f32), at: f32) -> Vec3 {
        let (pts, s, total) = m;
        let u = at.rem_euclid(*total);
        let i = s.partition_point(|v| *v <= u).clamp(1, pts.len() - 1);
        let k = (u - s[i - 1]) / (s[i] - s[i - 1]).max(1e-6);
        pts[i - 1].lerp(pts[i], k)
    }

    /// How far along the middle line the start line is.
    pub(crate) fn line_at(c: &city::City, m: &(Vec<Vec3>, Vec<f32>, f32)) -> f32 {
        let tr = c.track.as_ref().unwrap();
        let mid = (tr.line[0] + tr.line[1]) / 2.0;
        let (pts, s, _) = m;
        let i = (0..pts.len())
            .min_by(|&a, &b| pts[a].distance(mid).total_cmp(&pts[b].distance(mid)))
            .unwrap();
        s[i]
    }

    /// Points `step` m apart along the middle line from `from` m to `to` m along it, at their
    /// surface's height plus `up`.
    pub(crate) fn along(
        c: &city::City,
        m: &(Vec<Vec3>, Vec<f32>, f32),
        from: f32,
        to: f32,
        step: f32,
        up: f32,
    ) -> Vec<Vec3> {
        let n = ((to - from) / step).ceil() as usize;
        (0..=n)
            .map(|i| {
                let p = point(m, from + (to - from) * i as f32 / n as f32);
                p + Vec3::Y * (c.track_y(p) + up)
            })
            .collect()
    }

    /// A run fed `path` a point a tick from tick 1, in a sedan: each lap it finished, its ticks
    /// and the tick it ended.
    fn feed(c: &city::City, path: &[Vec3], ride: Ride, model: &'static str) -> Vec<(u64, u64)> {
        let mut r = Run::new(ride, model, path[0]);
        let mut out = Vec::new();
        for (t, p) in path.iter().enumerate().skip(1) {
            if let Some(ticks) = r.moved(c, ride, model, *p, t as u64) {
                out.push((ticks, t as u64));
            }
        }
        out
    }

    /// The ticks at which `path` crossed the start line's x going west on the track's band
    /// (worked out here, apart from the track's own `crossed`).
    fn line_ticks(c: &city::City, path: &[Vec3]) -> Vec<u64> {
        let tr = c.track.as_ref().unwrap();
        let x = tr.line[0].x;
        let (z0, z1) = (
            tr.line[0].z.min(tr.line[1].z),
            tr.line[0].z.max(tr.line[1].z),
        );
        (1..path.len())
            .filter(|&t| {
                let (a, b) = (path[t - 1], path[t]);
                a.x >= x && b.x < x && (z0..=z1).contains(&b.z)
            })
            .map(|t| t as u64)
            .collect()
    }

    const CAR: Ride = Ride::Foot;

    /// A lap round the middle line, 0.7 m a tick (151 km/h): counted once, its ticks those from
    /// one crossing of the line to the next; the checkpoints are the four corners' in the race's
    /// order.
    #[test]
    fn a_lap_round_the_middle_line_is_counted() {
        let c = city::generate(1987);
        let tr = c.track.as_ref().unwrap();
        let corners: Vec<usize> = tr.checkpoints.iter().map(|cp| cp.corner).collect();
        assert_eq!(corners, [1, 2, 3, 0]);
        let m = middle(&c);
        let at = line_at(&c, &m);
        let path = along(&c, &m, at - 30.0, at + m.2 + 30.0, 0.7, 0.5);
        let laps = feed(&c, &path, CAR, "sedan");
        let crossed = line_ticks(&c, &path);
        println!(
            "LAPS: a lap of {:.1} m at 0.7 m a tick: {laps:?}, the line crossed at ticks {crossed:?}",
            m.2
        );
        assert_eq!(crossed.len(), 2);
        assert_eq!(laps, [(crossed[1] - crossed[0], crossed[1])]);
        assert_eq!(lap_time(laps[0].0), lap_time(crossed[1] - crossed[0]));
    }

    /// In at the west gate, across the town and out at the east one: the south-west and the
    /// south-east corners missed, the lap is not counted; the same start round every corner is.
    #[test]
    fn a_shortcut_through_the_gates_is_not_counted() {
        let c = city::generate(1987);
        let tr = c.track.as_ref().unwrap();
        let m = middle(&c);
        let at = line_at(&c, &m);
        let west = tr.gates.iter().find(|g| g.name == "west").unwrap().mid;
        let east = tr.gates.iter().find(|g| g.name == "east").unwrap().mid;
        // (how far along the middle line each gate is)
        let near = |p: Vec3| {
            let (pts, s, _) = &m;
            let i = (0..pts.len())
                .min_by(|&a, &b| {
                    pts[a]
                        .with_y(0.0)
                        .distance(p.with_y(0.0))
                        .total_cmp(&pts[b].with_y(0.0).distance(p.with_y(0.0)))
                })
                .unwrap();
            s[i]
        };
        let (sw, se) = (near(west), near(east));
        let mut path = along(&c, &m, at - 30.0, sw, 0.7, 0.5);
        let (a, b) = (*path.last().unwrap(), point(&m, se) + Vec3::Y * 0.5);
        let n = (a.distance(b) / 0.7).ceil() as usize;
        path.extend((1..=n).map(|i| a.lerp(b, i as f32 / n as f32)));
        let back = if se < at { at } else { at + m.2 };
        path.extend(along(&c, &m, se, back + 30.0, 0.7, 0.5).into_iter().skip(1));
        let laps = feed(&c, &path, CAR, "sedan");
        let crossed = line_ticks(&c, &path);
        println!(
            "LAPS: the shortcut, {} ticks, the line crossed at {crossed:?}: laps {laps:?}",
            path.len()
        );
        assert_eq!(crossed.len(), 2, "over the line twice");
        assert!(laps.is_empty(), "the shortcut counted: {laps:?}");
        // and round all four corners from the same start, it is
        let full = along(&c, &m, at - 30.0, at + m.2 + 30.0, 0.7, 0.5);
        assert_eq!(feed(&c, &full, CAR, "sedan").len(), 1);
    }

    /// The whole lap the wrong way round: nothing counted. Over the line forward, back over it
    /// and forward again, then round: one lap, timed from the last forward crossing.
    #[test]
    fn a_reverse_crossing_is_not_counted() {
        let c = city::generate(1987);
        let m = middle(&c);
        let at = line_at(&c, &m);
        let mut path = along(&c, &m, at - 30.0, at + m.2 + 30.0, 0.7, 0.5);
        path.reverse();
        let laps = feed(&c, &path, CAR, "sedan");
        assert!(laps.is_empty(), "backwards counted: {laps:?}");
        // forward 10 m over, back 10 m, forward again, round
        let mut path = along(&c, &m, at - 10.0, at + 10.0, 0.7, 0.5);
        path.extend(
            along(&c, &m, at + 10.0, at - 10.0, 0.7, 0.5)
                .into_iter()
                .skip(1),
        );
        path.extend(
            along(&c, &m, at - 10.0, at + m.2 + 10.0, 0.7, 0.5)
                .into_iter()
                .skip(1),
        );
        let laps = feed(&c, &path, CAR, "sedan");
        let crossed = line_ticks(&c, &path);
        println!(
            "LAPS: over, back, over and round: the line crossed west at {crossed:?}, laps {laps:?}"
        );
        assert_eq!(crossed.len(), 3);
        assert_eq!(laps, [(crossed[2] - crossed[1], crossed[2])]);
    }

    /// Called off by a jump of more than `JUMP` m in a tick (a respawn, the eraser), by a change
    /// of what it is driven in, and by going round beside the line: the next whole lap counts.
    #[test]
    fn a_lap_is_called_off_by_a_jump_or_a_change_of_ride() {
        let c = city::generate(1987);
        let m = middle(&c);
        let at = line_at(&c, &m);
        let mut path = along(&c, &m, at - 30.0, at + 600.0, 0.7, 0.5);
        path.extend(along(&c, &m, at + 640.0, at + 2.0 * m.2 + 30.0, 0.7, 0.5));
        let laps = feed(&c, &path, CAR, "sedan");
        println!("LAPS: a jump of 40 m a third of the way round: {laps:?}");
        assert_eq!(laps.len(), 1, "only the lap after the jump");
        let full = along(&c, &m, at - 30.0, at + m.2 + 30.0, 0.7, 0.5);
        let mut r = Run::new(CAR, "sedan", full[0]);
        let mut done = Vec::new();
        for (t, p) in full.iter().enumerate().skip(1) {
            let (ride, model) = if t > full.len() / 2 {
                (Ride::Beam(0, 1), "jeep3")
            } else {
                (CAR, "sedan")
            };
            done.extend(r.moved(&c, ride, model, *p, t as u64));
        }
        assert!(done.is_empty(), "a lap in two rides: {done:?}");
    }

    /// No helicopter laps (D-136): a pilot flying round the course low is on no lap, and a
    /// helicopter's lap in a records file is not read.
    #[test]
    fn no_helicopter_laps() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let id = joined(&mut g, "Ann");
        g.step();
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == crate::heli::MODEL)
            .expect("the helicopter");
        let k = g.players.iter().position(|p| p.id == id).unwrap();
        g.enter_running(k, slot).expect("in it");
        g.tend_laps();
        assert!(matches!(g.players[k].mode, Mode::Drive { .. }));
        assert!(!g.lap_runs.contains_key(&id), "a helicopter on a lap");
        let v =
            json!({"name": "Ann", "model": "heli", "ticks": 5000, "date": "2026-11-08", "at": 1});
        assert!(Lap::read(&v).is_none());
        let v =
            json!({"name": "Ann", "model": "sedan", "ticks": 5000, "date": "2026-11-08", "at": 1});
        assert!(Lap::read(&v).is_some());
    }

    #[test]
    fn lap_times_read_to_the_hundredth() {
        assert_eq!(lap_time(1), "0:00.02");
        assert_eq!(lap_time(60), "0:01.00");
        assert_eq!(lap_time(3061), "0:51.02");
        assert_eq!(lap_time(3062), "0:51.03");
        assert_eq!(lap_time(60 * 83 + 27), "1:23.45");
        assert_eq!(running_time(60 * 65 + 59), "1:05");
        assert_eq!(thousands(2279.6), "2,280");
        // (no two tick counts read the same)
        let all: Vec<String> = (1..2000).map(lap_time).collect();
        assert!(all.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_017), (2000, 3, 1));
        assert_eq!(civil(19_782), (2024, 2, 29));
        assert_eq!(civil(20_399), (2025, 11, 7));
        assert_eq!(civil(20_765), (2026, 11, 8));
        assert!(today().0.len() == 10 && today().0.starts_with("20"));
    }

    /// The records' file in a test is only one a test names: never the live state folder.
    #[test]
    fn no_test_writes_the_live_state_folder() {
        let state = Some(OsString::from("/srv/state"));
        assert_eq!(path_in(None, state.clone(), true), None);
        assert_eq!(
            path_in(Some("/tmp/x/laps.json".into()), state.clone(), true),
            Some(PathBuf::from("/tmp/x/laps.json"))
        );
        assert_eq!(
            path_in(None, state.clone(), false),
            Some(PathBuf::from("/srv/state/laps.json"))
        );
        assert_eq!(path_in(None, None, false), None);
        // (and a game, as the tests make one, keeps its records in memory)
        let g = Game::new(1987, &repo_root()).expect("a game");
        assert!(g.records.path.is_none());
    }

    fn lap(name: &str, model: &str, ticks: u64, at: u64) -> Lap {
        Lap {
            name: name.into(),
            model: model.into(),
            ticks,
            date: "2026-11-08".into(),
            at,
        }
    }

    /// Kept: the best of each name in each model; the unnamed off the file; two servers on one
    /// file (a deploy's overlap) each adding theirs; the overall list fastest first, one row a
    /// name and model; the last lap the latest.
    #[test]
    fn the_records_keep_each_best_and_two_servers_share_them() {
        let dir = scratch("share");
        let path = dir.join("laps.json");
        let mut a = Records::open(Some(path.clone()));
        let mut b = Records::open(Some(path.clone()));
        a.lap(lap("Ann", "sedan", 3500, 1), true);
        a.lap(lap("Ann", "sedan", 3400, 2), true);
        a.lap(lap("Ann", "sedan", 3600, 3), true);
        b.lap(lap("Bo", "muscle", 3300, 4), true);
        b.lap(lap("Ann", "foot", 20_000, 5), true);
        a.lap(lap("player 3", "sedan", 3000, 6), false);
        let c = Records::open(Some(path.clone()));
        let rows: Vec<(String, String, u64)> = c
            .bests()
            .into_iter()
            .map(|l| (l.name, l.model, l.ticks))
            .collect();
        assert_eq!(
            rows,
            [
                ("Bo".into(), "muscle".into(), 3300),
                ("Ann".into(), "sedan".into(), 3400),
                ("Ann".into(), "foot".into(), 20_000),
            ]
        );
        assert_eq!(c.last().map(|l| l.at), Some(5));
        // the unnamed lap on a's boards only, and a's last lap is its own
        assert_eq!(a.bests()[0].name, "player 3");
        assert_eq!(a.last().map(|l| l.at), Some(6));
        // a sees b's laps once it looks
        a.sync();
        assert_eq!(a.bests().len(), 4);
        assert_eq!(a.by_model().len(), 3);
        // the file as written: bests fastest first, each with its time and date
        let v: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["best"][0]["name"], "Bo");
        assert_eq!(v["best"][0]["time"], lap_time(3300));
        assert_eq!(v["best"][0]["date"], "2026-11-08");
        assert!(
            !fs::read_to_string(&path).unwrap().contains("player 3"),
            "an unnamed lap in the file"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The file is written whole: a reader never finds half of one while a writer writes again
    /// and again, no temp file is left, a stale one from a crash changes nothing, and one that
    /// does not read is set aside and kept.
    #[test]
    fn the_file_is_written_safely() {
        let dir = scratch("whole");
        let path = dir.join("laps.json");
        fs::create_dir_all(&dir).unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let (path, stop) = (path.clone(), stop.clone());
            std::thread::spawn(move || {
                let (mut reads, mut torn) = (0, 0);
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    if let Ok(t) = fs::read_to_string(&path) {
                        reads += 1;
                        if serde_json::from_str::<Value>(&t).is_err() {
                            torn += 1;
                        }
                    }
                }
                (reads, torn)
            })
        };
        let mut w = Records::open(Some(path.clone()));
        for i in 0..300u64 {
            w.lap(
                lap(&format!("Driver {}", i % 40), "sedan", 9000 - i, i),
                true,
            );
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let (reads, torn) = reader.join().unwrap();
        println!("LAPS FILE: 300 writes, {reads} reads alongside, {torn} torn");
        assert!(reads > 0 && torn == 0);
        let left: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp"))
            .collect();
        assert!(left.is_empty(), "temp files left: {left:?}");
        // a stale temp file from a crash beside it changes nothing
        fs::write(stats::with_suffix(&path, ".tmp-999999"), "{\"best\": [").unwrap();
        let r = Records::open(Some(path.clone()));
        assert_eq!(r.bests().len(), 40);
        assert_eq!(r.bests()[0].ticks, 9000 - 299);
        // one that does not read: set aside at the next lap, kept as it was
        fs::write(&path, "{not json").unwrap();
        let mut b = Records::open(Some(path.clone()));
        assert!(b.bests().is_empty());
        b.lap(lap("Ann", "sedan", 4000, 1), true);
        assert_eq!(
            fs::read_to_string(stats::with_suffix(&path, ".bad")).unwrap(),
            "{not json"
        );
        assert_eq!(Records::open(Some(path)).bests().len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A player joined and named.
    pub(crate) fn joined(g: &mut Game, name: &str) -> u32 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        let id = g.join(tx);
        g.set_name(id, name, None);
        id
    }

    /// A lap set in a game whose records are kept in a state folder outlasts it: a new game
    /// made from the same folder has it, on its leaderboard too.
    #[test]
    fn the_records_outlast_a_new_game_from_the_same_state_folder() {
        let dir = scratch("restart");
        let path = path_in(None, Some(dir.clone().into_os_string()), false).unwrap();
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.records = Records::open(Some(path.clone()));
        let ann = joined(&mut g, "Ann");
        let unnamed = {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx)
        };
        g.lap_done(ann, "sedan", 3456);
        g.lap_done(ann, FOOT, 25_000);
        g.lap_done(unnamed, "muscle", 3000);
        assert_eq!(g.records.bests().len(), 3);
        drop(g);
        let mut h = Game::new(1987, &repo_root()).expect("a game again");
        h.records = Records::open(Some(path.clone()));
        let rows: Vec<(String, String, u64)> = h
            .records
            .bests()
            .into_iter()
            .map(|l| (l.name, l.model, l.ticks))
            .collect();
        println!("LAPS: after the restart {rows:?}");
        assert_eq!(
            rows,
            [
                ("Ann".into(), "sedan".into(), 3456),
                ("Ann".into(), FOOT.into(), 25_000)
            ]
        );
        let page = &h.laps_pages()[0];
        assert!(page[2].1.contains("Ann") && page[2].1.ends_with(&lap_time(3456)));
        let _ = fs::remove_dir_all(&dir);
    }

    /// The boards' rows: the leaderboard's fastest ten (the first in yellow) and its page of each
    /// vehicle's record; the timing tower's laps under way, the last lap and its driver's best,
    /// the record; the billboard downtown's lap record over its standing numbers; every row in
    /// the screen, each screen on its feed after the first step, its rows sent.
    #[test]
    fn the_boards_rows() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let ann = joined(&mut g, "Ann");
        let bo = joined(&mut g, "Bo");
        // no laps yet
        let empty = g.laps_pages();
        assert!(empty[0][2].1.contains("no laps yet"));
        assert!(g.timing_pages()[0][3].1.contains("nobody on a lap"));
        g.step();
        let feeds: Vec<screen::Feed> = g.screens.iter().map(|s| s.feed).collect();
        assert_eq!(
            feeds,
            [
                screen::Feed::Deaths,
                screen::Feed::Laps,
                screen::Feed::Timing,
                // (the gantry's board and the two low on its legs, D-136's addition)
                screen::Feed::Lights,
                screen::Feed::Lights,
                screen::Feed::Lights,
                screen::Feed::PhotoTop,
                screen::Feed::PhotoSide
            ]
        );
        // twelve bests, two of them Ann's in two models
        for (i, model) in [
            "sedan", "muscle", "police", "mini", "hatch", "wagon", "saloon", "rally", "pickup",
            "van", "cyber", "tuktuk",
        ]
        .iter()
        .enumerate()
        {
            let who = if i % 2 == 0 { "Bo" } else { "Cy" };
            g.records
                .lap(lap(who, model, 3100 + 37 * i as u64, i as u64), true);
        }
        g.records.lap(lap("Ann", "sedan", 3050, 20), true);
        g.records.lap(lap("Ann", "rally", 6000, 21), true);
        // Bo on a lap in the sedan, two corners round, 41 s in; Ann not yet on one
        let at = g.body_at(g.vehs[0].built.chassis);
        g.lap_runs.insert(
            bo,
            Run {
                start: Some(g.tick),
                next: 2,
                ..Run::new(Ride::Foot, "sedan", at)
            },
        );
        g.lap_runs.insert(ann, Run::new(Ride::Foot, FOOT, at));
        // (41.5 s on: the game's clock moved by hand, nothing stepped)
        g.tick += 41 * 60 + 30;
        let pages = g.laps_pages();
        for (p, rows) in pages.iter().enumerate() {
            for (c, t) in rows {
                eprintln!("LAPS BOARD {} {c:>2} |{t:<40}|", p + 1);
            }
        }
        assert_eq!(pages.len(), 2);
        let top = &pages[0];
        assert_eq!(top.len(), LINES);
        assert!(top[0].1.contains("FASTEST LAPS"));
        assert_eq!(top[2].0, ink::YELLOW);
        assert_eq!(
            top[2].1,
            format!("  1  {:<13} {:<11} {:>9}", "Ann", "sedan", "0:50.83")
        );
        assert!(top[11].1.starts_with(" 10  "));
        assert!(top[12].1.is_empty(), "more than ten: {:?}", top[12]);
        assert!(top[LINES - 1].1.ends_with("1/2"));
        let models = &pages[1];
        assert!(models[0].1.contains("RECORD BY VEHICLE"));
        assert!(models[2].1.contains("sedan") && models[2].1.contains("Ann"));
        assert_eq!(
            models.iter().filter(|(_, t)| t.contains("Bo")).count(),
            5,
            "Bo's five models but the sedan, which Ann holds"
        );
        let timing = g.timing_pages();
        for (c, t) in &timing[0] {
            eprintln!("TIMING {c:>2} |{t:<40}|");
        }
        let t = &timing[0];
        assert_eq!(t.len(), LINES);
        assert_eq!(
            t[3].1,
            format!("  {:<13} {:<11} {:>4}  {:>6}", "Bo", "sedan", "2/4", "0:41")
        );
        assert!(
            t.iter().all(|(_, s)| !s.contains("on foot")),
            "Ann on foot is on no lap yet"
        );
        assert!(t[13].1.contains("Ann") && t[13].1.contains("rally car"));
        assert!(t[14].1.contains("best in it") && t[14].1.ends_with("1:40.00"));
        assert!(t[17].1.contains("Ann") && t[17].1.ends_with("0:50.83"));
        for rows in pages.iter().chain(&timing) {
            assert!(
                rows.iter()
                    .all(|(c, s)| *c < 16 && s.chars().count() <= COLS)
            );
        }
        // the billboard downtown: the record over the standing numbers
        let deaths = &g.deaths_pages(&["Ann", "Bo"])[0];
        assert_eq!(deaths.len(), LINES);
        assert!(
            deaths[LINES - 3]
                .1
                .starts_with(" LAP RECORD 0:50.83 Ann, sedan")
        );
        assert!(deaths[LINES - 2].1.contains("ZOMBIES"));
        // each screen's rows sent within a second
        let n = g.events.len();
        for _ in 0..60 {
            g.step();
        }
        let sent: Vec<i64> = g.events[n..]
            .iter()
            .filter(|e| e["k"] == "screen")
            .filter_map(|e| e["i"].as_i64())
            .collect();
        assert!(sent.contains(&1) && sent.contains(&2), "{sent:?}");
        assert!(g.screens[1].rows[2].1.contains("Ann"));
        // and the lab's stats page lists the records
        let lab = g.laps_lab();
        assert_eq!(lab[0]["rows"][0][0], "Ann");
        assert_eq!(lab[0]["rows"][0][2], "0:50.83");
        assert_eq!(lab[1]["rows"].as_array().map(Vec::len), Some(12));
    }
}
