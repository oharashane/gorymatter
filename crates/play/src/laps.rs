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
//! - **Records that last** (D-157; the owner: "track records need to be saved as basically who
//!   was able to get the fastest lap per car"): each model's record, its fastest lap ever and
//!   who set it, whoever they are (a "player N" who never named themselves too, under that
//!   name), and each named player's best in each model and the last lap set, in `laps.json` in
//!   the state folder (`GORYMATTER_STATE`, or `GORYMATTER_LAPS` named outright). A record is
//!   taken only by a faster lap in its model. Unlike the wrecks (D-130), they outlast a restart
//!   and a deploy. A lap keeps the name the player goes by (as the deaths board has it, D-72),
//!   the model, the ticks and the date (UTC). An unnamed player's own bests stay on this
//!   server's boards only (D-135). A lap that takes its model's record is said to everyone (a
//!   `record` event the page shows as a bubble before your eyes).
//! - **Written whole**: under a lock, the file read again (the other release's laps, during a
//!   deploy's overlap, D-33), these merged in, a temp file written and renamed over it, so a
//!   crash never leaves it torn; one that does not read is set aside as `laps.json.bad`. With
//!   no state folder the records are kept in memory only, which is what the tests and a plain
//!   `cargo run` get: in a test only `GORYMATTER_LAPS` names a file.
//! - **The boards**: the leaderboard and the timing tower by the line (`city/laps.rs`), screens
//!   on the laps and timing feeds (`play::screen`): the leaderboard lists each car's record
//!   (D-157), the timing tower the laps under way, the last lap and the record in its car; the
//!   billboard downtown shows each car's record in turn in the free row over its standing
//!   numbers. `PLAY_NO_LAP_BOARDS=1` leaves their two bodies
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
pub(crate) const NO_LAPS: [&str; 2] = [crate::heli::MODEL, crate::gunship::MODEL];
/// How often a server looks whether the other release wrote the file (5 s), as the stats do.
const SYNC_EVERY: u64 = 300;
/// The timing tower's laps under way.
const UNDER_WAY: usize = 8;
/// How near the record board a player stands for their bests to be on it (m, D-157).
const NEAR_BOARD: f32 = 30.0;
/// The leaderboard's cars a page (D-157).
const CARS_A_PAGE: usize = screen::LINES - 4;
/// Who an old record set under "player N" is shown as (D-157's addition).
pub(crate) const UNKNOWN: &str = "unknown";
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
        // (a record kept under "player N", before every player had a name of their own, is nobody's
        // now: D-157's additions)
        let name = match name.strip_prefix("player ") {
            Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                UNKNOWN.to_string()
            }
            _ => name,
        };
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
        // (D-191)
        "cybercop" => "police cyber truck",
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
        "tow" => "tow truck",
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

/// What the file keeps: each model's record (its fastest lap ever, whoever set it, named or not,
/// D-157), the bests by name and model (named players only, D-135), and the last lap set.
#[derive(Clone, Debug, Default)]
struct Kept {
    records: BTreeMap<String, Lap>,
    best: BTreeMap<(String, String), Lap>,
    last: Option<Lap>,
}

impl Kept {
    fn is_empty(&self) -> bool {
        self.records.is_empty() && self.best.is_empty() && self.last.is_none()
    }

    /// `o` merged in: each record and best the faster, the later last lap.
    fn merge(&mut self, o: &Kept) {
        for lap in o.records.values() {
            record(&mut self.records, lap.clone());
        }
        for lap in o.best.values() {
            keep(&mut self.best, lap.clone());
        }
        self.last = later(self.last.take(), o.last.clone());
    }
}

/// The file's laps: none if there is no file, an error if it does not read. A file from before
/// D-157 has no records: each model's fastest best is its record, as its leaderboard showed it.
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
    let mut out = Kept::default();
    for lap in best.iter().filter_map(Lap::read) {
        record(&mut out.records, lap.clone());
        keep(&mut out.best, lap);
    }
    for lap in v
        .get("records")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Lap::read)
    {
        record(&mut out.records, lap);
    }
    out.last = v.get("last").and_then(Lap::read);
    Ok(Some(out))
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

/// `lap` into `to` if it is the fastest in its model there (D-157): true if it went in. Only a
/// faster lap takes a record; one as fast, set later, does not.
fn record(to: &mut BTreeMap<String, Lap>, lap: Lap) -> bool {
    match to.get(&lap.model) {
        Some(o) if !lap.beats(o) => false,
        _ => {
            to.insert(lap.model.clone(), lap);
            true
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

/// Laps fastest first: fewer ticks, then set first, then by name.
fn fastest_first(rows: &mut [Lap]) {
    rows.sort_by(|a, b| (a.ticks, a.at, &a.name).cmp(&(b.ticks, b.at, &b.name)));
}

/// The race track's records (D-135; one a model, D-157).
#[derive(Default)]
pub(crate) struct Records {
    /// The file; none: memory only.
    path: Option<PathBuf>,
    /// What the file held when last read or written (its records only ever merged into: a
    /// record is never lost to a release that wrote the file without them, during a deploy's
    /// overlap).
    disk: Kept,
    /// Set here and not yet in the file (kept to try again if a write fails): the records any
    /// lap here took, named players' bests, their last lap.
    pending: Kept,
    /// The unnamed players' bests: this server's boards only (D-72), never in the file.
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
                    let k = k.unwrap_or_default();
                    println!(
                        "play: lap records kept in {} ({} cars' records, {} bests)",
                        path.display(),
                        k.records.len(),
                        k.best.len()
                    );
                    r.disk = k;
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

    /// A lap set; `own` if its player named themselves (only their bests and last lap are kept
    /// in the file; a record is kept whoever set it, D-157). True if it took its model's record
    /// (the first lap in a model takes it too).
    pub(crate) fn lap(&mut self, lap: Lap, own: bool) -> bool {
        self.last_here = Some(lap.clone());
        let new = self.record(&lap.model).is_none_or(|r| lap.beats(&r));
        if new {
            record(&mut self.pending.records, lap.clone());
        }
        if own {
            self.pending.last = later(self.pending.last.take(), Some(lap.clone()));
            keep(&mut self.pending.best, lap);
        } else {
            keep(&mut self.session, lap);
        }
        if let Err(e) = self.flush() {
            eprintln!("play: lap records not written ({e}); kept to try again");
        }
        new
    }

    /// What was set here into the file: under the lock, the file read again, these merged in,
    /// a temp file written and renamed over it.
    pub(crate) fn flush(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            let pending = std::mem::take(&mut self.pending);
            self.disk.merge(&pending);
            return Ok(());
        };
        if self.pending.is_empty() {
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
        let mut kept = match read_file(&path) {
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
        // (the records this server knew, too: a release from before D-157 writes none)
        for lap in self.disk.records.values() {
            record(&mut kept.records, lap.clone());
        }
        kept.merge(&self.pending);
        let mut records: Vec<Lap> = kept.records.values().cloned().collect();
        fastest_first(&mut records);
        let mut best: Vec<Lap> = kept.best.values().cloned().collect();
        fastest_first(&mut best);
        let text = serde_json::to_string_pretty(&json!({
            "version": 2,
            "records": records.iter().map(Lap::json).collect::<Vec<_>>(),
            "best": best.iter().map(Lap::json).collect::<Vec<_>>(),
            "last": kept.last.as_ref().map(Lap::json),
        }))
        .map_err(io::Error::other)?;
        stats::write_whole(&path, &text)?;
        self.seen = stats::stamp(&path);
        self.disk = kept;
        self.pending = Kept::default();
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
            let mut k = k.unwrap_or_default();
            for lap in self.disk.records.values() {
                record(&mut k.records, lap.clone());
            }
            self.disk = k;
            self.seen = now;
        }
    }

    /// Every best (the file's, set here since, the unnamed's here), fastest first.
    pub(crate) fn bests(&self) -> Vec<Lap> {
        let mut all = self.disk.best.clone();
        for lap in self.pending.best.values().chain(self.session.values()) {
            keep(&mut all, lap.clone());
        }
        let mut rows: Vec<Lap> = all.into_values().collect();
        fastest_first(&mut rows);
        rows
    }

    /// Each model's record (D-157): its fastest lap ever and who set it, fastest first; a model
    /// never lapped is not among them.
    pub(crate) fn by_model(&self) -> Vec<Lap> {
        let mut all = self.disk.records.clone();
        for lap in self.pending.records.values() {
            record(&mut all, lap.clone());
        }
        let mut rows: Vec<Lap> = all.into_values().collect();
        fastest_first(&mut rows);
        rows
    }

    /// `model`'s record.
    pub(crate) fn record(&self, model: &str) -> Option<Lap> {
        let a = self.disk.records.get(model);
        let b = self.pending.records.get(model);
        match (a, b) {
            (Some(a), Some(b)) => Some(if b.beats(a) { b } else { a }.clone()),
            (a, b) => a.or(b).cloned(),
        }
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
            later(self.disk.last.clone(), self.pending.last.clone()),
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

    /// The lap records' small board behind the start switch (D-157), made at the end of the first
    /// step after everything else, so every body made before it is made as it was; a thing held at
    /// its feet with a screen on the laps feed, the last screen. Left out with the other boards
    /// (`PLAY_NO_TRACK`, `PLAY_NO_LAP_BOARDS`).
    pub(crate) fn make_record_board(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let things = std::mem::take(&mut self.record_things);
        if std::env::var_os("PLAY_NO_TRACK").is_some()
            || std::env::var_os("PLAY_NO_LAP_BOARDS").is_some()
        {
            return Ok(());
        }
        for t in things {
            let i = self.build_thing(&t, None)?;
            self.hang_screens(&t, self.things[i].body, screen::Feed::Records)?;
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
        // (the robot racing, D-173: its lap run by its own id, its laps on no record)
        let robot = self.rival.racer.is_some();
        if robot {
            here.push(crate::rival::ROBOT_ID);
            if let Some(d) = self.robot_lap() {
                done.push(d);
            }
        }
        self.lap_runs.retain(|id, _| here.contains(id));
        for &(id, model, ticks) in &done {
            self.lap_done(id, model, ticks);
        }
        // (and the race, D-136)
        self.race_tick(&done);
    }

    /// The player with id `id` finished a lap in `model` in `ticks`: kept under their name; a
    /// lap that takes its model's record is said to everyone (D-157).
    pub(crate) fn lap_done(&mut self, id: u32, model: &str, ticks: u64) {
        let Some((name, own)) = self.credited(Some(id)) else {
            return;
        };
        let before = self.records.best_of(&name, model);
        let was = self.records.record(model);
        let (date, at) = today();
        let lap = Lap {
            name: name.clone(),
            model: model.to_string(),
            ticks,
            date,
            at,
        };
        let new = self.records.lap(lap, own);
        println!(
            "play: {name} lapped the race track {} in {} ({ticks} ticks){}{}",
            label(model),
            lap_time(ticks),
            match before {
                Some(b) if b.ticks <= ticks => format!(", best {}", lap_time(b.ticks)),
                Some(b) => format!(", a best by {}", lap_time(b.ticks - ticks)),
                None => ", the first".into(),
            },
            if new { ", the record" } else { "" }
        );
        if new {
            // (the track's boards flash it, D-178)
            self.shows.record = Some(
                screen::Play::new("lap-record", self.tick)
                    .with("name", name.to_uppercase())
                    .with("car", label(model).to_uppercase())
                    .with("time", lap_time(ticks))
                    .with(
                        "was",
                        was.as_ref()
                            .map_or("NONE".to_string(), |w| lap_time(w.ticks)),
                    ),
            );
            let text = record_news(&name, model, ticks, was.as_ref());
            println!("play: {text}");
            let at = self
                .city
                .track
                .as_ref()
                .map_or(Vec3::ZERO, |t| (t.line[0] + t.line[1]) / 2.0);
            self.event(
                "record",
                at,
                json!({
                    "text": text,
                    "by": id,
                    "model": model,
                    "ticks": ticks,
                    "was": was.as_ref().map(|w| w.ticks),
                }),
            );
        }
    }

    /// The leaderboard's pages (D-157; the owner: "track records need to be saved as basically
    /// who was able to get the fastest lap per car"): each car's record, its fastest lap ever,
    /// who set it and when, fastest first, `CARS_A_PAGE` a page; a car never lapped is not
    /// listed, and on foot is a class of its own.
    pub(crate) fn laps_pages(&self) -> Vec<Vec<Row>> {
        use ink::*;
        let models = self.records.by_model();
        let n = models.len().div_ceil(CARS_A_PAGE).max(1);
        let title = |right: &str| (PINK, format!(" GORY MATTER{:>w$}", right, w = COLS - 12));
        let lap_m = self.city.track.as_ref().map_or(0.0, |t| t.lap);
        let foot = (BRIGHT_GREEN, " EACH CAR'S FASTEST LAP EVER, AND WHO".into());
        let footer = |page: usize| {
            let left = format!(" A LAP: {} M, WEST OVER THE LINE", thousands(lap_m));
            let right = format!("{page}/{n}");
            (
                DARK,
                format!(
                    "{left}{}{right}",
                    " ".repeat(COLS.saturating_sub(left.len() + right.len()))
                ),
            )
        };
        let mut pages = Vec::with_capacity(n);
        for (p, chunk) in models
            .chunks(CARS_A_PAGE)
            .chain(models.is_empty().then_some(&[][..]))
            .enumerate()
        {
            let mut rows = vec![
                title("LAP RECORDS"),
                (
                    BRIGHT_CYAN,
                    format!(
                        " {:<12} {:<12} {:>7} {:>5}",
                        "CAR", "HELD BY", "TIME", "SET"
                    ),
                ),
            ];
            if chunk.is_empty() {
                rows.push((DARK, " no laps yet".into()));
            }
            for (k, l) in chunk.iter().enumerate() {
                let c = if p == 0 && k == 0 { YELLOW } else { WHITE };
                rows.push((c, record_row(l)));
            }
            while rows.len() < LINES - 2 {
                rows.push((BLACK, String::new()));
            }
            rows.push(foot.clone());
            rows.push(footer(p + 1));
            pages.push(rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect());
        }
        pages
    }

    /// The record board's pages (D-157): each car's record, as the leaderboard's, then the bests
    /// of the players within `NEAR_BOARD` m of it (the owner: "yes let's keep personal bests as
    /// well"), each player's cars fastest first, the players by name.
    pub(crate) fn record_board_pages(&self) -> Vec<Vec<Row>> {
        use ink::*;
        let mut pages = self.laps_pages();
        let at = self
            .city
            .record_board
            .as_ref()
            .map_or(Vec3::ZERO, |b| b.anchor);
        let mut near: Vec<String> = (0..self.players.len())
            .filter(|&k| {
                self.player_at(k)
                    .is_some_and(|p| p.with_y(0.0).distance(at.with_y(0.0)) < NEAR_BOARD)
            })
            .map(|k| self.players[k].name.clone())
            .collect();
        near.sort();
        near.dedup();
        let bests = self.records.bests();
        let mut rows: Vec<Row> = vec![
            (
                PINK,
                format!(" GORY MATTER{:>w$}", "YOUR BESTS", w = COLS - 12),
            ),
            (
                BRIGHT_CYAN,
                format!(" {:<12} {:<12} {:>7} {:>5}", "NAME", "CAR", "TIME", "SET"),
            ),
        ];
        let mut any = false;
        for name in &near {
            for l in bests.iter().filter(|l| &l.name == name) {
                // (a best that is the car's record in yellow)
                let c = if self.records.record(&l.model).as_ref() == Some(l) {
                    YELLOW
                } else {
                    WHITE
                };
                let day = l.date.get(5..10).unwrap_or("");
                rows.push((
                    c,
                    format!(
                        " {:<12} {:<12} {:>7} {:>5}",
                        cut(&l.name, 12),
                        label(&l.model),
                        lap_time(l.ticks),
                        day
                    ),
                ));
                any = true;
            }
        }
        if !any {
            rows.push((DARK, " nobody here has a lap yet".into()));
        }
        rows.truncate(LINES - 2);
        while rows.len() < LINES - 2 {
            rows.push((BLACK, String::new()));
        }
        rows.push((BRIGHT_GREEN, " THE BESTS OF WHOEVER STANDS HERE".into()));
        let n = pages.len() + 1;
        let left = " STAND BY THE SWITCH TO SEE YOURS";
        let right = format!("{n}/{n}");
        rows.push((
            DARK,
            format!(
                "{left}{}{right}",
                " ".repeat(COLS.saturating_sub(left.len() + right.len()))
            ),
        ));
        // (the records' pages count this one too)
        for page in &mut pages {
            if let Some(last) = page.last_mut() {
                if let Some(cut_at) = last.1.rfind(' ') {
                    let p: Vec<&str> = last.1[cut_at + 1..].split('/').collect();
                    if p.len() == 2 {
                        let left = last.1[..cut_at + 1].trim_end().to_string();
                        let right = format!("{}/{n}", p[0]);
                        last.1 = format!(
                            "{left}{}{right}",
                            " ".repeat(COLS.saturating_sub(left.len() + right.len()))
                        );
                    }
                }
            }
        }
        pages.push(rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect());
        pages
    }

    /// The timing tower's page (D-135): the laps under way (their names, what in, the corners
    /// passed, the time so far), the last lap set and its driver's best in it, and the record in
    /// that car (D-157).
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
                // (the robot racing too, D-173)
                if *id == crate::rival::ROBOT_ID {
                    return Some((r, crate::rival::ROBOT_NAME.to_string()));
                }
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
        let line = |l: &Lap| {
            format!(
                "  {:<13} {:<11} {:>12}",
                cut(&l.name, 13),
                label(&l.model),
                lap_time(l.ticks)
            )
        };
        rows.push((BRIGHT_CYAN, " LAST LAP".into()));
        let last = self.records.last();
        // (the record in the car of the last lap; with none set yet, the fastest of them all)
        let record = match &last {
            Some(l) => self.records.record(&l.model),
            None => self.records.by_model().into_iter().next(),
        };
        match &last {
            Some(l) => {
                let is_record = record.as_ref() == Some(l);
                rows.push((if is_record { YELLOW } else { WHITE }, line(l)));
                if is_record {
                    rows.push((YELLOW, "  the car's record".into()));
                } else if let Some(b) = self.records.best_of(&l.name, &l.model) {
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
        match &record {
            Some(l) => {
                rows.push((
                    BRIGHT_CYAN,
                    format!(" RECORD {}", record_in(&l.model).to_uppercase()),
                ));
                rows.push((YELLOW, line(l)));
            }
            None => {
                rows.push((BRIGHT_CYAN, " LAP RECORDS".into()));
                rows.push((DARK, "  none yet".into()));
            }
        }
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

    /// A lap record as a row for the billboard downtown (D-135), if there is one: each car's in
    /// turn (D-157), the next at each turn of the board's pages.
    pub(crate) fn lap_record_row(&self) -> Option<Row> {
        let models = self.records.by_model();
        if models.is_empty() {
            return None;
        }
        let l = &models[(self.tick / screen::PAGE_TICKS) as usize % models.len()];
        Some((
            ink::CYAN,
            fit(
                format!(
                    " {} RECORD {} {}",
                    label(&l.model).to_uppercase(),
                    lap_time(l.ticks),
                    l.name
                ),
                COLS,
            ),
        ))
    }

    /// The records as boards for the lab's stats page (D-76's `/lab/stats.json`): each car's
    /// record (D-157), then each named player's best in each car.
    pub(crate) fn laps_lab(&self) -> Vec<Value> {
        let row = |first: &str, second: &str, l: &Lap| {
            json!([first, second, lap_time(l.ticks), l.date.clone()])
        };
        vec![
            json!({
                "title": "Lap record by car",
                "note": "The race track's records (D-157): each car's fastest lap ever and who set it, fastest first, kept across deploys whoever set it.",
                "first": "car",
                "columns": ["held by", "time", "date"],
                "rows": self.records.by_model().iter().map(|l| row(label(&l.model), &l.name, l)).collect::<Vec<_>>(),
            }),
            json!({
                "title": "Personal bests",
                "note": "Each name's best lap in each car (D-135), fastest first. Named players are kept across deploys; \"player N\" only on this server.",
                "first": "name",
                "columns": ["car", "time", "date"],
                "rows": self.records.bests().iter().map(|l| row(&l.name, label(&l.model), l)).collect::<Vec<_>>(),
            }),
        ]
    }
}

/// "in the sedan", "on foot": where a record was set, as the boards and the news say it.
pub(crate) fn record_in(model: &str) -> String {
    if model == FOOT {
        label(model).to_string()
    } else {
        format!("in the {}", label(model))
    }
}

/// A record's row on the leaderboard: the car, who holds it, its time and the day it was set
/// (month and day).
fn record_row(l: &Lap) -> String {
    let day = l.date.get(5..10).unwrap_or("");
    format!(
        " {:<12} {:<12} {:>7} {:>5}",
        label(&l.model),
        cut(&l.name, 12),
        lap_time(l.ticks),
        day
    )
}

/// What everyone is told when a lap takes its car's record (D-157).
pub(crate) fn record_news(name: &str, model: &str, ticks: u64, was: Option<&Lap>) -> String {
    match was {
        Some(w) => format!(
            "New lap record {}: {name} {}, {} faster than {}",
            record_in(model),
            lap_time(ticks),
            lap_time(w.ticks.saturating_sub(ticks)),
            w.name
        ),
        None => format!(
            "First lap record {}: {name} {}",
            record_in(model),
            lap_time(ticks)
        ),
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

    /// Kept: the best of each name in each model, the unnamed's bests off the file but their
    /// record in it (D-157); two servers on one file (a deploy's overlap) each adding theirs;
    /// the bests fastest first, one row a name and model; the last lap the latest.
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
        a.lap(lap("Neon Wrench", "sedan", 3000, 6), false);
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
        // the sedan's record is the unnamed lap's, in the file for the next server too
        let held: Vec<(String, String, u64)> = c
            .by_model()
            .into_iter()
            .map(|l| (l.model, l.name, l.ticks))
            .collect();
        assert_eq!(
            held,
            [
                ("sedan".into(), "Neon Wrench".into(), 3000),
                ("muscle".into(), "Bo".into(), 3300),
                ("foot".into(), "Ann".into(), 20_000),
            ]
        );
        // the unnamed lap's best on a's boards only, and a's last lap is its own
        assert_eq!(a.bests()[0].name, "Neon Wrench");
        assert_eq!(a.last().map(|l| l.at), Some(6));
        // a sees b's laps once it looks
        a.sync();
        assert_eq!(a.bests().len(), 4);
        assert_eq!(a.by_model().len(), 3);
        // the file as written: records and bests fastest first, each with its time and date;
        // the unnamed only among the records
        let v: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["version"], 2);
        assert_eq!(v["records"][0]["name"], "Neon Wrench");
        assert_eq!(v["records"][0]["model"], "sedan");
        assert_eq!(v["best"][0]["name"], "Bo");
        assert_eq!(v["best"][0]["time"], lap_time(3300));
        assert_eq!(v["best"][0]["date"], "2026-11-08");
        assert!(
            v["best"]
                .as_array()
                .unwrap()
                .iter()
                .all(|l| l["name"] != "Neon Wrench"),
            "an unnamed best in the file"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// One record a car (D-157): the first lap in a car takes its record; a slower lap in it, by
    /// anyone, does not, nor one as fast set later; a faster one does, whoever sets it; a lap in
    /// another car leaves it be. It is kept in the file and read back; a file from before D-157
    /// (bests alone) gives each car's fastest best as its record; and a release that writes the
    /// file without records (one from before) loses none of them.
    #[test]
    fn a_cars_record_is_taken_only_by_a_faster_lap_in_it() {
        let dir = scratch("record");
        let path = dir.join("laps.json");
        let mut r = Records::open(Some(path.clone()));
        let holder = |r: &Records, m: &str| r.record(m).map(|l| (l.name, l.ticks));
        assert!(
            r.lap(lap("Ann", "sedan", 4000, 1), true),
            "the first takes it"
        );
        assert!(!r.lap(lap("Bo", "sedan", 4100, 2), true), "slower");
        assert!(!r.lap(lap("Bo", "sedan", 4000, 3), true), "as fast, later");
        assert_eq!(holder(&r, "sedan"), Some(("Ann".into(), 4000)));
        assert!(
            r.lap(lap("Bo", "muscle", 3000, 4), true),
            "another car's first"
        );
        assert_eq!(holder(&r, "sedan"), Some(("Ann".into(), 4000)));
        assert!(
            r.lap(lap("Chrome Possum", "sedan", 3990, 5), false),
            "faster"
        );
        assert_eq!(holder(&r, "sedan"), Some(("Chrome Possum".into(), 3990)));
        assert!(
            !r.lap(lap("Ann", "sedan", 3995, 6), true),
            "her best, not the record"
        );
        assert_eq!(r.best_of("Ann", "sedan").map(|l| l.ticks), Some(3995));
        assert!(r.lap(lap("Cy", "sedan", 3800, 7), true));
        assert!(
            r.lap(lap("Ann", FOOT, 30_000, 8), true),
            "on foot, its own class"
        );
        // saved and read back: the same records, in a new server
        let back = Records::open(Some(path.clone()));
        let held = |r: &Records| -> Vec<(String, String, u64, String)> {
            r.by_model()
                .into_iter()
                .map(|l| (l.model, l.name, l.ticks, l.date))
                .collect()
        };
        let want: Vec<(String, String, u64, String)> = vec![
            ("muscle".into(), "Bo".into(), 3000, "2026-11-08".into()),
            ("sedan".into(), "Cy".into(), 3800, "2026-11-08".into()),
            (FOOT.into(), "Ann".into(), 30_000, "2026-11-08".into()),
        ];
        assert_eq!(held(&r), want);
        assert_eq!(held(&back), want);
        // a file from before D-157: its bests' fastest in each car are the records
        let old = dir.join("old.json");
        fs::write(
            &old,
            json!({"version": 1, "best": [
                lap("Ann", "sedan", 3500, 1).json(),
                lap("Bo", "sedan", 3400, 2).json(),
                lap("Bo", "rally", 3300, 3).json(),
            ], "records": [lap("player 7", "van", 5100, 4).json()], "last": null})
            .to_string(),
        )
        .unwrap();
        let o = Records::open(Some(old.clone()));
        let held_old: Vec<(String, String)> = o
            .by_model()
            .into_iter()
            .map(|l| (l.model, l.name))
            .collect();
        assert_eq!(
            held_old,
            [
                ("rally".into(), "Bo".into()),
                ("sedan".into(), "Bo".into()),
                // (a record kept under "player N", from before names were needed, is nobody's now)
                ("van".into(), UNKNOWN.into())
            ]
        );
        // a release from before D-157 writes the file with bests alone: the records this server
        // knew are written back at its next lap, the unnamed one's among them
        let mut s = Records::open(Some(path.clone()));
        s.lap(lap("Turbo Gecko", "van", 5000, 9), false);
        fs::write(
            &path,
            json!({"version": 1, "best": [lap("Ann", "sedan", 3995, 6).json()], "last": null})
                .to_string(),
        )
        .unwrap();
        s.sync();
        assert_eq!(s.record("van").map(|l| l.name), Some("Turbo Gecko".into()));
        s.lap(lap("Ann", "wagon", 4400, 10), true);
        let again = Records::open(Some(path.clone()));
        assert_eq!(
            again.record("van").map(|l| l.name),
            Some("Turbo Gecko".into())
        );
        assert_eq!(again.record("sedan").map(|l| l.name), Some("Cy".into()));
        assert_eq!(again.by_model().len(), 5);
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

    /// A lap that takes its car's record is said to everyone (D-157): a `record` event, which
    /// every page is sent, with what the bubble says; a lap that does not take one, none.
    #[test]
    fn a_new_record_is_said_to_everyone() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let ann = joined(&mut g, "Ann");
        let bo = joined(&mut g, "Bo");
        let said = |g: &mut Game| -> Vec<String> {
            g.events
                .drain(..)
                .filter(|e| e["k"] == "record")
                .filter_map(|e| e["text"].as_str().map(String::from))
                .collect()
        };
        g.events.clear();
        g.lap_done(ann, "sedan", 4000);
        assert_eq!(said(&mut g), ["First lap record in the sedan: Ann 1:06.67"]);
        g.lap_done(bo, "sedan", 4100);
        assert!(said(&mut g).is_empty(), "slower, no record");
        g.lap_done(bo, "sedan", 3900);
        assert_eq!(
            said(&mut g),
            ["New lap record in the sedan: Bo 1:05.00, 0:01.67 faster than Ann"]
        );
        g.lap_done(ann, FOOT, 30_000);
        assert_eq!(said(&mut g), ["First lap record on foot: Ann 8:20.00"]);
        assert_eq!(g.records.record("sedan").map(|l| l.name), Some("Bo".into()));
    }

    /// A lap set in a game whose records are kept in a state folder outlasts it: a new game
    /// made from the same folder has it, on its leaderboard too; an unnamed player's best does
    /// not, but the record it took does (D-157).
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
        // and each car's record, the unnamed player's muscle car's too (D-157), on its
        // leaderboard fastest first
        let held: Vec<(String, String, u64)> = h
            .records
            .by_model()
            .into_iter()
            .map(|l| (l.model, l.name, l.ticks))
            .collect();
        assert_eq!(
            held,
            [
                // (a test's player joined with no name, as no page's can be: its record is nobody's)
                ("muscle".into(), UNKNOWN.into(), 3000),
                ("sedan".into(), "Ann".into(), 3456),
                (FOOT.into(), "Ann".into(), 25_000)
            ]
        );
        let page = &h.laps_pages()[0];
        assert!(page[2].1.contains("muscle car") && page[2].1.contains(&lap_time(3000)));
        assert!(page[3].1.contains("Ann") && page[3].1.contains(&lap_time(3456)));
        let _ = fs::remove_dir_all(&dir);
    }

    /// The boards' rows: the leaderboard's cars, each with its record's holder, time and day
    /// (D-157; the fastest in yellow); the timing tower's laps under way, the last lap and its
    /// driver's best, the record in that car; the billboard downtown's cars' records in turn
    /// over its standing numbers; every row in the screen, each screen on its feed after the
    /// first step, its rows sent.
    #[test]
    fn the_boards_rows() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let ann = joined(&mut g, "Ann");
        let bo = joined(&mut g, "Bo");
        // no laps yet
        let empty = g.laps_pages();
        assert_eq!(empty.len(), 1);
        assert!(empty[0][2].1.contains("no laps yet"));
        assert!(g.timing_pages()[0][17].1.contains("none yet"));
        assert!(g.lap_record_row().is_none());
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
                screen::Feed::PhotoSide,
                // (the record board behind the start switch, D-157)
                screen::Feed::Records,
                // (the robot race's board by the pit lane, D-173)
                screen::Feed::Rival,
                // (the robots' broadcast after it, D-178: the court house's roof, the hospital's
                // front, two highway gantries a screen each way)
                screen::Feed::Broadcast(crate::show::Spot::Court),
                screen::Feed::Broadcast(crate::show::Spot::Hospital),
                screen::Feed::Broadcast(crate::show::Spot::Highway),
                screen::Feed::Broadcast(crate::show::Spot::Highway),
                screen::Feed::Broadcast(crate::show::Spot::Highway),
                screen::Feed::Broadcast(crate::show::Spot::Highway),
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
        assert_eq!(pages.len(), 1, "twelve cars on one page");
        let top = &pages[0];
        assert_eq!(top.len(), LINES);
        assert!(top[0].1.contains("LAP RECORDS"));
        // one row a car, its record's holder: the sedan Ann's (her 0:50.83 beat Bo's), fastest
        // first and in yellow
        assert_eq!(top[2].0, ink::YELLOW);
        assert_eq!(
            top[2].1,
            format!(
                " {:<12} {:<12} {:>7} {:>5}",
                "sedan", "Ann", "0:50.83", "11-08"
            )
        );
        assert!(top[3].1.starts_with(" muscle car   Cy "), "{:?}", top[3]);
        assert!(top[13].1.starts_with(" tuk tuk "), "{:?}", top[13]);
        assert!(top[14].1.is_empty(), "more than twelve: {:?}", top[14]);
        assert_eq!(
            top.iter().filter(|(_, t)| t.contains(" Bo ")).count(),
            5,
            "Bo's five cars but the sedan, which Ann holds"
        );
        assert_eq!(
            top.iter()
                .filter(|(_, t)| t.starts_with(" rally car "))
                .count(),
            1,
            "the rally car once, Cy's, not Ann's slower lap in it"
        );
        assert!(top[LINES - 1].1.ends_with("1/1"));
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
        // the last lap (Ann's in the rally car), her best in it, and the rally car's record
        assert!(t[13].1.contains("Ann") && t[13].1.contains("rally car"));
        assert!(t[14].1.contains("best in it") && t[14].1.ends_with("1:40.00"));
        assert_eq!(t[16].1, " RECORD IN THE RALLY CAR");
        assert!(t[17].1.contains("Cy") && t[17].1.ends_with(&lap_time(3100 + 37 * 7)));
        for rows in pages.iter().chain(&timing) {
            assert!(
                rows.iter()
                    .all(|(c, s)| *c < 16 && s.chars().count() <= COLS)
            );
        }
        // the record board behind the start switch (D-157): the records, then the bests of whoever
        // stands near it: Ann set down by it, Bo far off
        let ka = g.players.iter().position(|p| p.id == ann).unwrap();
        let near = g.city.record_board.as_ref().unwrap().anchor + Vec3::new(0.0, 1.0, 5.0);
        g.set_down(ka, near);
        let rb = g.record_board_pages();
        for (p, rows) in rb.iter().enumerate() {
            for (c, t) in rows {
                eprintln!("RECORD BOARD {} {c:>2} |{t:<40}|", p + 1);
            }
        }
        assert_eq!(rb.len(), 2);
        assert_eq!(rb[0], {
            let mut p = pages[0].clone();
            p[LINES - 1].1 = p[LINES - 1].1.replace("1/1", "1/2");
            p
        });
        let yours = &rb[1];
        assert!(yours[0].1.contains("YOUR BESTS"));
        assert_eq!(yours.len(), LINES);
        // her sedan (the car's record, in yellow) and her rally car; nothing of Bo's or Cy's
        assert_eq!(yours[2].0, ink::YELLOW);
        assert!(yours[2].1.starts_with(" Ann          sedan ") && yours[2].1.contains("0:50.83"));
        assert!(
            yours[3].1.starts_with(" Ann          rally car ") && yours[3].1.contains("1:40.00")
        );
        assert_eq!(yours[3].0, ink::WHITE);
        assert!(yours[4].1.is_empty());
        assert!(yours[LINES - 1].1.ends_with("2/2"));
        // nobody near: it says so
        g.set_down(ka, near + Vec3::new(0.0, 0.0, 200.0));
        assert!(
            g.record_board_pages()[1][2]
                .1
                .contains("nobody here has a lap yet")
        );
        // the billboard downtown: a car's record over the standing numbers, the next car's at
        // each turn of its pages
        let models = g.records.by_model();
        let k = (g.tick / screen::PAGE_TICKS) as usize % models.len();
        let deaths = &g.deaths_pages(&["Ann", "Bo"])[0];
        assert_eq!(deaths.len(), LINES);
        assert_eq!(
            deaths[LINES - 3].1,
            format!(
                " {} RECORD {} {}",
                label(&models[k].model).to_uppercase(),
                lap_time(models[k].ticks),
                models[k].name
            )
        );
        assert!(deaths[LINES - 2].1.contains("ZOMBIES"));
        let t0 = g.tick;
        g.tick += screen::PAGE_TICKS;
        let next = &g.deaths_pages(&["Ann", "Bo"])[0];
        assert!(
            next[LINES - 3]
                .1
                .contains(&lap_time(models[(k + 1) % 12].ticks))
        );
        g.tick = 12 * 10 * screen::PAGE_TICKS;
        assert_eq!(
            g.deaths_pages(&["Ann", "Bo"])[0][LINES - 3].1,
            " SEDAN RECORD 0:50.83 Ann"
        );
        g.tick = t0;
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
        // and the lab's stats page lists the records, a car a row, then the bests
        let lab = g.laps_lab();
        assert_eq!(lab[0]["rows"][0][0], "sedan");
        assert_eq!(lab[0]["rows"][0][1], "Ann");
        assert_eq!(lab[0]["rows"][0][2], "0:50.83");
        assert_eq!(lab[0]["rows"].as_array().map(Vec::len), Some(12));
        assert_eq!(lab[1]["rows"][0][0], "Ann");
        assert_eq!(lab[1]["rows"].as_array().map(Vec::len), Some(14));
    }
}
