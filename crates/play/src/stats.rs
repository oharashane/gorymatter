//! Deaths by name (D-72; the owner, 2026-11-03: "let's add player stats, but at the moment i
//! only want to track deaths (most =best): creature, car, gun, other").
//!
//! Every death goes through `Game::kill` with its `Cause` and is counted under the name the
//! player goes by. The counts are kept in a small JSON file, `GORYMATTER_STATS` if set, else
//! `stats.json` in `GORYMATTER_STATE` (the releases' state folder, D-33); with neither they
//! are kept in memory only, which is what the tests and a plain `cargo run` get. A missing
//! file is an empty board; one that does not read is set aside as `stats.json.bad` at the next
//! write and the board starts again.
//!
//! During a deploy two releases run side by side, both counting (D-33). Each write takes a
//! lock (`stats.json.lock`), reads the file again, adds what this server counted since its last
//! write, and writes a temp file renamed over it, so neither overwrites the other's counts;
//! every `SYNC_EVERY` ticks each server looks whether the file changed, so both boards agree.
//!
//! A player who has not named themselves ("player N", N the connection's number) is counted
//! on this server's board only, never in the file: the number is not a person.
//!
//! The board (every name in the file and everyone on the server now, most deaths first) goes
//! to the players when it changes, not with every snapshot: `{"t": "stats", "rows": [[name,
//! creature, car, gun, other], ...]}`.
//!
//! More counters (D-77), by name and for the whole world, for the lab's stats page: `COUNTERS`
//! lists them in one place, each with its unit and what it counts. They are kept beside the
//! deaths in `counts.json` (`{"players": {name: {key: n}}, "world": {key: n}}`), written the same
//! way under the same lock, at each death and every `WRITE_EVERY` ticks; a key this build does
//! not know is kept as it is. `stats.json` stays as D-72 wrote it, so a D-72 build running beside
//! this one during a deploy keeps adding deaths without dropping the counters. The lab's stats
//! page (`/lab/stats.json`, D-76) shows all of it from `Stats::lab`. Nobody is credited with a
//! player's death (D-77: "possible but not rewarded"): there is no counter of players killed.

use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::sync::mpsc;
use std::time::SystemTime;

/// What killed a player (D-72).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    /// Bitten: a zombie of any kind, or the spider.
    Creature,
    /// A vehicle: blown up in one or beside one (rammed, its engine over-revved or its fuse
    /// burnt, its nose shot), whatever set it off.
    Car,
    /// Shot, by anyone (D-84: `wounds::rounds_on_players`; an injury by a round, at its end).
    Gun,
    /// Everything else: a barrel's blast, the sword (D-83).
    Other,
}

impl Cause {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Cause::Creature => "creature",
            Cause::Car => "car",
            Cause::Gun => "gun",
            Cause::Other => "other",
        }
    }
}

/// One name's deaths by cause.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Deaths {
    pub(crate) creature: u32,
    pub(crate) car: u32,
    pub(crate) gun: u32,
    pub(crate) other: u32,
}

impl Deaths {
    fn add(&mut self, cause: Cause) {
        let n = match cause {
            Cause::Creature => &mut self.creature,
            Cause::Car => &mut self.car,
            Cause::Gun => &mut self.gun,
            Cause::Other => &mut self.other,
        };
        *n = n.saturating_add(1);
    }

    fn plus(&mut self, o: &Deaths) {
        self.creature = self.creature.saturating_add(o.creature);
        self.car = self.car.saturating_add(o.car);
        self.gun = self.gun.saturating_add(o.gun);
        self.other = self.other.saturating_add(o.other);
    }

    pub(crate) fn total(&self) -> u64 {
        self.creature as u64 + self.car as u64 + self.gun as u64 + self.other as u64
    }

    /// From the file: each count a whole number (anything else 0, at most `u32::MAX`).
    fn read(v: &Value) -> Deaths {
        let n = |k: &str| {
            v.get(k)
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(u32::MAX as u64) as u32
        };
        Deaths {
            creature: n("creature"),
            car: n("car"),
            gun: n("gun"),
            other: n("other"),
        }
    }
}

/// How often a server looks whether the other release wrote the file, ticks (5 s).
const SYNC_EVERY: u64 = 300;
/// How often what was counted is written (besides at each death), ticks (10 s).
const WRITE_EVERY: u64 = 600;
/// How often the distances and the time played are added up by name, ticks (1 s).
const FOLD_EVERY: u64 = 60;
/// A name is written to the files once it has been held this long (ticks, 60 s) or died under
/// (D-159: every name held across a second's tally was kept for good, so a page renaming itself
/// wrote a name a second); until then its counts stay on this server, as an unnamed player's do.
pub(crate) const KEEP_AFTER: u64 = 60 * 60;
/// Names each file keeps at most: past it, those with the least (time played, then everything
/// else; deaths in `stats.json`) are dropped at the write (D-159).
pub(crate) const NAMES_MOST: usize = 200;
/// Names this server keeps of its own (unnamed and not yet kept) at most: past it, those not
/// playing now with the least go (D-159).
pub(crate) const SESSION_MOST: usize = 100;

/// Every counter kept besides deaths (D-77), in the order the lab's stats page lists them
/// (`Stats::lab`): its key (in `counts.json`), its group, its column on the group's board by
/// name, what it counts, its unit, and whether it can be anyone's doing. Each is counted by name
/// for the player whose doing it was, where there is one, and for the world always.
pub(crate) const COUNTERS: &[(&str, &str, &str, &str, &str, bool)] = &[
    (
        "zombies_car",
        "Zombies killed",
        "vehicle",
        "with a vehicle",
        "",
        true,
    ),
    (
        "zombies_gun",
        "Zombies killed",
        "gun",
        "with a gun",
        "",
        true,
    ),
    (
        "zombies_sword",
        "Zombies killed",
        "sword",
        "with the sword",
        "",
        true,
    ),
    (
        "zombies_blast",
        "Zombies killed",
        "blast",
        "by a blast",
        "",
        true,
    ),
    (
        "zombies_stuck",
        "Zombies killed",
        "stuck",
        "by the stuck rule (nobody's)",
        "",
        false,
    ),
    (
        "zombies_other",
        "Zombies killed",
        "thrown",
        "by a heavy thing thrown",
        "",
        true,
    ),
    ("spiders_killed", "Spiders", "killed", "killed", "", true),
    ("spider_legs", "Spiders", "legs", "legs taken", "", true),
    ("shots", "Shooting", "shots", "shots fired", "", true),
    (
        "hits",
        "Shooting",
        "hits",
        "shots that struck a zombie, a spider, a player or a range target",
        "",
        true,
    ),
    (
        "sword_hits",
        "The sword",
        "players struck",
        "blade strokes and zaps that struck another player (D-83)",
        "",
        true,
    ),
    ("walked_m", "Getting about", "walked m", "walked", "m", true),
    ("driven_m", "Getting about", "driven m", "driven", "m", true),
    (
        "played_s",
        "Getting about",
        "played s",
        "time played",
        "s",
        true,
    ),
    (
        "cars_wrecked",
        "Wrecking",
        "vehicles",
        "vehicles blown up",
        "",
        true,
    ),
    (
        "engines_blown",
        "Wrecking",
        "engines",
        "engines blown",
        "",
        true,
    ),
    (
        "posts_down",
        "Wrecking",
        "lamp posts",
        "lamp posts knocked down",
        "",
        true,
    ),
    (
        "cheeseburgers",
        "The drive-through",
        "cheeseburgers",
        "cheeseburgers handed over (nothing eats them yet)",
        "",
        true,
    ),
];

/// A row of counters by key.
type Row = BTreeMap<String, f64>;

/// The counters (D-77): by name, and the world's.
#[derive(Default, Clone, PartialEq, Debug)]
pub(crate) struct Counts {
    pub(crate) players: BTreeMap<String, Row>,
    pub(crate) world: Row,
}

fn add_row(to: &mut Row, from: &Row) {
    for (k, v) in from {
        *to.entry(k.clone()).or_default() += v;
    }
}

/// A counter's key as kept: lower-case letters, digits and `_`, at most 32.
fn plain_key(k: &str) -> bool {
    !k.is_empty()
        && k.len() <= 32
        && k.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A count as written: whole numbers as integers, the rest to a hundredth.
fn num(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 9.0e15 {
        json!(v as i64)
    } else {
        json!((v * 100.0).round() / 100.0)
    }
}

impl Counts {
    fn is_empty(&self) -> bool {
        self.players.is_empty() && self.world.is_empty()
    }

    fn plus(&mut self, o: &Counts) {
        for (name, row) in &o.players {
            add_row(self.players.entry(name.clone()).or_default(), row);
        }
        add_row(&mut self.world, &o.world);
    }

    /// From `counts.json`: none if there is none, an error if it does not read. Names cleaned as
    /// a player's own are, keys kept if plain, counts if finite and not below 0.
    fn read(path: &Path) -> Result<Option<Counts>, String> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if !v.is_object() {
            return Err("not an object".into());
        }
        let row = |r: &Value| -> Row {
            r.as_object()
                .map(|o| {
                    o.iter()
                        .filter(|(k, _)| plain_key(k))
                        .filter_map(|(k, n)| {
                            let n = n.as_f64().filter(|n| n.is_finite() && *n >= 0.0)?;
                            Some((k.clone(), n))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut out = Counts {
            world: row(&v["world"]),
            ..Counts::default()
        };
        if let Some(players) = v["players"].as_object() {
            for (name, r) in players {
                if let Some(name) = clean_name(name) {
                    add_row(out.players.entry(name).or_default(), &row(r));
                }
            }
        }
        Ok(Some(out))
    }

    fn json(&self) -> Value {
        let row = |r: &Row| -> Value {
            Value::Object(r.iter().map(|(k, v)| (k.clone(), num(*v))).collect())
        };
        json!({
            "version": 1,
            "players": Value::Object(self.players.iter().map(|(n, r)| (n.clone(), row(r))).collect()),
            "world": row(&self.world),
        })
    }
}

/// A player on this server (by id), for what is counted every tick: where they were and how
/// (on foot 0, at a wheel 1), and what they walked, drove and played since it was last added up.
#[derive(Default)]
struct Live {
    at: Option<(Vec3, u8)>,
    walked: f64,
    driven: f64,
    played: f64,
}

/// The deaths kept and counted (D-72).
#[derive(Default)]
pub(crate) struct Stats {
    /// The file; none: memory only.
    path: Option<PathBuf>,
    /// What the file held when last read or written.
    disk: BTreeMap<String, Deaths>,
    /// Deaths counted here and not yet in the file (kept for the next try if a write fails).
    pending: BTreeMap<String, Deaths>,
    /// Deaths of players with no name of their own: this server's board only.
    session: BTreeMap<String, Deaths>,
    /// The file's modified time and length when last read or written.
    seen: Option<(SystemTime, u64)>,
    /// The board changed since it was last sent.
    pub(crate) dirty: bool,
    /// The counters (D-77): as `counts.json` held them, counted here and not yet written, the
    /// unnamed players' (this server's only), and the file's time and length as last seen.
    counts_disk: Counts,
    counts_pending: Counts,
    counts_session: BTreeMap<String, Row>,
    counts_seen: Option<(SystemTime, u64)>,
    live: BTreeMap<u32, Live>,
    /// The thread that writes the files (D-159: the writes took the lock, read, wrote and
    /// synced on the game's thread every 10 s and at every death), and what it has not yet
    /// written; none: written here (the tests, a release retiring).
    writer: Option<Writer>,
}

/// What one write adds to the files: the deaths and the counters counted since the last.
#[derive(Clone, Default)]
struct Job {
    deaths: BTreeMap<String, Deaths>,
    counts: Counts,
}

impl Job {
    fn plus(&mut self, o: Job) {
        for (name, d) in o.deaths {
            self.deaths.entry(name).or_default().plus(&d);
        }
        self.counts.plus(&o.counts);
    }
}

/// What a write found: the files as they now stand (each if it was written), or the job back.
enum Done {
    Wrote {
        deaths: Option<(BTreeMap<String, Deaths>, Option<(SystemTime, u64)>)>,
        counts: Option<(Counts, Option<(SystemTime, u64)>)>,
    },
    Failed(Job, String),
}

/// The writing thread's ends, and the jobs it has (oldest first).
struct Writer {
    jobs: mpsc::Sender<Job>,
    /// How many jobs each write took, and what it found.
    done: mpsc::Receiver<(usize, Done)>,
    inflight: VecDeque<Job>,
}

/// Where the counts are kept: `GORYMATTER_STATS`, else `stats.json` in `GORYMATTER_STATE`;
/// none (memory only) when neither is set.
pub(crate) fn path_from_env() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    var("GORYMATTER_STATS")
        .map(PathBuf::from)
        .or_else(|| var("GORYMATTER_STATE").map(|s| PathBuf::from(s).join("stats.json")))
}

/// The file's counts by name: none if there is no file, an error if it does not read. Names
/// are cleaned as a player's own are (`clean_name`); one left empty is dropped, two that clean
/// to the same name are added together.
fn read_file(path: &Path) -> Result<Option<BTreeMap<String, Deaths>>, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let deaths = v
        .get("deaths")
        .and_then(Value::as_object)
        .ok_or("no \"deaths\" in it")?;
    let mut out: BTreeMap<String, Deaths> = BTreeMap::new();
    for (name, d) in deaths {
        if let Some(name) = clean_name(name) {
            out.entry(name).or_default().plus(&Deaths::read(d));
        }
    }
    Ok(Some(out))
}

pub(crate) fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    fs::metadata(path)
        .ok()
        .and_then(|m| Some((m.modified().ok()?, m.len())))
}

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// The counters' file beside the deaths' (`counts.json`).
fn counts_path(path: &Path) -> PathBuf {
    path.with_file_name("counts.json")
}

/// `text` into `path` whole: a temp file beside it, renamed over it.
pub(crate) fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let tmp = with_suffix(path, &format!(".tmp-{}", std::process::id()));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// The names past `NAMES_MOST` with the least, by `size`, dropped (D-159).
fn prune<T>(map: &mut BTreeMap<String, T>, size: impl Fn(&T) -> f64) {
    if map.len() <= NAMES_MOST {
        return;
    }
    let mut v: Vec<(f64, String)> = map.iter().map(|(n, t)| (size(t), n.clone())).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let over = map.len() - NAMES_MOST;
    for (_, n) in v.into_iter().take(over) {
        map.remove(&n);
    }
}

/// One write: under the lock, each file with something to add read again, it added, the names
/// past `NAMES_MOST` with the least dropped, a temp file written and renamed over it.
fn write_files(path: &Path, job: &Job) -> io::Result<Done> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(with_suffix(path, ".lock"))?;
    lock.lock()?;
    let mut counts_out = None;
    if !job.counts.is_empty() {
        let cpath = counts_path(path);
        let mut now = match Counts::read(&cpath) {
            Ok(c) => c.unwrap_or_default(),
            Err(e) => {
                let bad = with_suffix(&cpath, ".bad");
                eprintln!(
                    "play: {} did not read ({e}); set aside as {}",
                    cpath.display(),
                    bad.display()
                );
                fs::rename(&cpath, &bad)?;
                Counts::default()
            }
        };
        now.plus(&job.counts);
        // (by time played, then all else counted)
        prune(&mut now.players, |r| {
            r.get("played_s").copied().unwrap_or(0.0) * 1e6 + r.values().sum::<f64>()
        });
        let text = serde_json::to_string_pretty(&now.json()).map_err(io::Error::other)?;
        write_whole(&cpath, &text)?;
        counts_out = Some((now, stamp(&cpath)));
    }
    let mut deaths_out = None;
    if !job.deaths.is_empty() {
        let mut now = match read_file(path) {
            Ok(d) => d.unwrap_or_default(),
            Err(e) => {
                let bad = with_suffix(path, ".bad");
                eprintln!(
                    "play: {} did not read ({e}); set aside as {}",
                    path.display(),
                    bad.display()
                );
                fs::rename(path, &bad)?;
                BTreeMap::new()
            }
        };
        for (name, d) in &job.deaths {
            now.entry(name.clone()).or_default().plus(d);
        }
        prune(&mut now, |d| d.total() as f64);
        let deaths: serde_json::Map<String, Value> = now
            .iter()
            .map(|(name, d)| {
                (
                    name.clone(),
                    json!({"creature": d.creature, "car": d.car, "gun": d.gun, "other": d.other}),
                )
            })
            .collect();
        let text = serde_json::to_string_pretty(&json!({"version": 1, "deaths": deaths}))
            .map_err(io::Error::other)?;
        write_whole(path, &text)?;
        deaths_out = Some((now, stamp(path)));
    }
    drop(lock);
    Ok(Done::Wrote {
        deaths: deaths_out,
        counts: counts_out,
    })
}

impl Stats {
    /// The counts kept at `path` (none: memory only).
    pub(crate) fn open(path: Option<PathBuf>) -> Stats {
        let mut s = Stats {
            path,
            ..Stats::default()
        };
        if let Some(path) = &s.path {
            match read_file(path) {
                Ok(d) => {
                    s.disk = d.unwrap_or_default();
                    println!(
                        "play: deaths kept in {} ({} names)",
                        path.display(),
                        s.disk.len()
                    );
                }
                Err(e) => eprintln!(
                    "play: {} does not read ({e}); it is set aside at the first death",
                    path.display()
                ),
            }
            s.seen = stamp(path);
            let cpath = counts_path(path);
            match Counts::read(&cpath) {
                Ok(c) => s.counts_disk = c.unwrap_or_default(),
                Err(e) => eprintln!(
                    "play: {} does not read ({e}); it is set aside at the next write",
                    cpath.display()
                ),
            }
            s.counts_seen = stamp(&cpath);
        } else {
            println!("play: deaths kept in memory only (no GORYMATTER_STATS or GORYMATTER_STATE)");
        }
        s
    }

    /// A death of `name` by `cause`; `own` if the player named themselves (only those are kept
    /// in the file).
    pub(crate) fn died(&mut self, name: &str, own: bool, cause: Cause) {
        self.dirty = true;
        if !own {
            self.session.entry(name.to_string()).or_default().add(cause);
            return;
        }
        self.pending.entry(name.to_string()).or_default().add(cause);
        self.flush_soon();
    }

    /// What was counted here into the file: under the lock, the file read again, these added,
    /// a temp file written and renamed over it. Here, on this thread (`flush_soon` hands it to
    /// the writer).
    fn flush(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            for (name, d) in std::mem::take(&mut self.pending) {
                self.disk.entry(name).or_default().plus(&d);
            }
            let c = std::mem::take(&mut self.counts_pending);
            self.counts_disk.plus(&c);
            return Ok(());
        };
        if self.pending.is_empty() && self.counts_pending.is_empty() {
            return Ok(());
        }
        let job = Job {
            deaths: std::mem::take(&mut self.pending),
            counts: std::mem::take(&mut self.counts_pending),
        };
        match write_files(&path, &job) {
            Ok(done) => {
                self.took(done);
                Ok(())
            }
            Err(e) => {
                self.give_back(job);
                Err(e)
            }
        }
    }

    /// What a write found taken as the files now stand.
    fn took(&mut self, done: Done) {
        match done {
            Done::Wrote { deaths, counts } => {
                if let Some((d, seen)) = deaths {
                    self.disk = d;
                    self.seen = seen;
                }
                if let Some((c, seen)) = counts {
                    self.counts_disk = c;
                    self.counts_seen = seen;
                }
            }
            Done::Failed(job, e) => {
                eprintln!("play: stats not written ({e}); kept to try again");
                self.give_back(job);
            }
        }
    }

    /// A job not written, counted again for the next write.
    fn give_back(&mut self, job: Job) {
        for (name, d) in job.deaths {
            self.pending.entry(name).or_default().plus(&d);
        }
        self.counts_pending.plus(&job.counts);
    }

    /// The files written from now on by a thread of their own (D-159).
    pub(crate) fn write_off_thread(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let (jobs, rx) = mpsc::channel::<Job>();
        let (tx, done) = mpsc::channel::<(usize, Done)>();
        let spawned = std::thread::Builder::new()
            .name("stats".into())
            .spawn(move || {
                // (the jobs waiting, written as one: a burst of deaths is one write)
                while let Ok(mut job) = rx.recv() {
                    let mut n = 1;
                    while let Ok(more) = rx.try_recv() {
                        job.plus(more);
                        n += 1;
                    }
                    let d = match write_files(&path, &job) {
                        Ok(d) => d,
                        Err(e) => Done::Failed(job, e.to_string()),
                    };
                    if tx.send((n, d)).is_err() {
                        break;
                    }
                }
            });
        if spawned.is_ok() {
            self.writer = Some(Writer {
                jobs,
                done,
                inflight: VecDeque::new(),
            });
        }
    }

    /// What was counted handed to the writer (here if there is none).
    pub(crate) fn flush_soon(&mut self) {
        let Some(w) = self.writer.as_mut() else {
            if let Err(e) = self.flush() {
                eprintln!("play: stats not written ({e}); kept to try again");
            }
            return;
        };
        if self.pending.is_empty() && self.counts_pending.is_empty() {
            return;
        }
        let job = Job {
            deaths: std::mem::take(&mut self.pending),
            counts: std::mem::take(&mut self.counts_pending),
        };
        w.inflight.push_back(job.clone());
        if w.jobs.send(job).is_err() {
            let job = w.inflight.pop_back().unwrap_or_default();
            self.writer = None;
            self.give_back(job);
        }
    }

    /// What the writer has done since, taken (each tick).
    pub(crate) fn poll(&mut self) {
        loop {
            let Some(w) = self.writer.as_mut() else {
                return;
            };
            let Ok((n, d)) = w.done.try_recv() else {
                return;
            };
            for _ in 0..n {
                w.inflight.pop_front();
            }
            self.took(d);
        }
    }

    /// Until the writer has written what it has (at most `wait`); true if it has.
    pub(crate) fn settle(&mut self, wait: Duration) -> bool {
        let until = std::time::Instant::now() + wait;
        loop {
            self.poll();
            if self.writer.as_ref().is_none_or(|w| w.inflight.is_empty()) {
                return true;
            }
            if std::time::Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The deaths and counters handed to the writer and not yet written (on the boards meanwhile).
    fn inflight(&self) -> impl Iterator<Item = &Job> {
        self.writer.iter().flat_map(|w| w.inflight.iter())
    }

    /// Past `SESSION_MOST` names of this server's own, those not in `online` with the least go.
    fn prune_session(&mut self, online: &[&str]) {
        if self.session.len() > SESSION_MOST {
            let mut v: Vec<(u64, String)> = self
                .session
                .iter()
                .filter(|(n, _)| !online.contains(&n.as_str()))
                .map(|(n, d)| (d.total(), n.clone()))
                .collect();
            v.sort();
            let over = self.session.len() - SESSION_MOST;
            for (_, n) in v.into_iter().take(over) {
                self.session.remove(&n);
            }
        }
        if self.counts_session.len() > SESSION_MOST {
            let mut v: Vec<(f64, String)> = self
                .counts_session
                .iter()
                .filter(|(n, _)| !online.contains(&n.as_str()))
                .map(|(n, r)| (r.values().sum::<f64>(), n.clone()))
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            let over = self.counts_session.len() - SESSION_MOST;
            for (_, n) in v.into_iter().take(over) {
                self.counts_session.remove(&n);
            }
        }
    }

    /// `name`'s counts on this server moved to what is written: their name is kept now
    /// (`KEEP_AFTER`, D-159).
    pub(crate) fn keep_name(&mut self, name: &str) {
        if let Some(row) = self.counts_session.remove(name) {
            add_row(
                self.counts_pending
                    .players
                    .entry(name.to_string())
                    .or_default(),
                &row,
            );
        }
        if let Some(d) = self.session.remove(name) {
            self.pending.entry(name.to_string()).or_default().plus(&d);
        }
        self.dirty = true;
    }

    /// Reads the file again if it changed since this server last read or wrote it (the other
    /// release's deaths); the board is sent again if that changed it.
    pub(crate) fn sync(&mut self) {
        let Some(path) = &self.path else { return };
        let cpath = counts_path(path);
        let now = stamp(&cpath);
        if now != self.counts_seen {
            if let Ok(c) = Counts::read(&cpath) {
                self.counts_disk = c.unwrap_or_default();
                self.counts_seen = now;
            }
        }
        let now = stamp(path);
        if now == self.seen {
            return;
        }
        let disk = match read_file(path) {
            Ok(d) => d.unwrap_or_default(),
            // (half a file never happens, the writes are renamed into place; one that does not
            // read is left to the next write)
            Err(_) => return,
        };
        self.seen = now;
        if disk != self.disk {
            self.disk = disk;
            self.dirty = true;
        }
    }

    /// Every name kept or counted here, and everyone in `online` (none yet: all 0), most
    /// deaths first, then by name.
    pub(crate) fn board(&self, online: &[&str]) -> Vec<(String, Deaths)> {
        let mut all: BTreeMap<String, Deaths> = self.disk.clone();
        let inflight = self.inflight().flat_map(|j| j.deaths.iter());
        for (name, d) in self.pending.iter().chain(&self.session).chain(inflight) {
            all.entry(name.clone()).or_default().plus(d);
        }
        for name in online {
            all.entry(name.to_string()).or_default();
        }
        let mut rows: Vec<(String, Deaths)> = all.into_iter().collect();
        rows.sort_by(|a, b| {
            b.1.total()
                .cmp(&a.1.total())
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
                .then_with(|| a.0.cmp(&b.0))
        });
        rows
    }

    /// The board as the page reads it.
    pub(crate) fn message(&self, online: &[&str]) -> String {
        let rows: Vec<Value> = self
            .board(online)
            .into_iter()
            .map(|(name, d)| json!([name, d.creature, d.car, d.gun, d.other]))
            .collect();
        json!({"t": "stats", "rows": rows}).to_string()
    }

    /// `v` more of counter `key` (D-77) for the world, and for `who` (a name, and whether it is
    /// their own: only those are written; an unnamed one's stay on this server).
    pub(crate) fn count(&mut self, who: Option<(&str, bool)>, key: &str, v: f64) {
        if !(v.is_finite() && v > 0.0) {
            return;
        }
        *self
            .counts_pending
            .world
            .entry(key.to_string())
            .or_default() += v;
        let row = match who {
            Some((name, true)) => self
                .counts_pending
                .players
                .entry(name.to_string())
                .or_default(),
            Some((name, false)) => self.counts_session.entry(name.to_string()).or_default(),
            None => return,
        };
        *row.entry(key.to_string()).or_default() += v;
    }

    /// The counters as they stand: the file's, what this server counted since, the unnamed's.
    pub(crate) fn counts(&self) -> Counts {
        let mut c = self.counts_disk.clone();
        c.plus(&self.counts_pending);
        for j in self.inflight() {
            c.plus(&j.counts);
        }
        for (name, row) in &self.counts_session {
            add_row(c.players.entry(name.clone()).or_default(), row);
        }
        c
    }
}

impl Stats {
    /// Everything counted here, for the lab's stats page (D-76): `boards` (a table each: a name,
    /// then a number a column) and `counters` (a group, a label, a number, a unit). The page draws
    /// whatever this lists, so a count added here shows there as it is.
    pub(crate) fn lab(&self, online: &[&str]) -> Value {
        let board = self.board(online);
        let rows: Vec<Value> = board
            .iter()
            .map(|(name, d)| json!([name, d.creature, d.car, d.gun, d.other]))
            .collect();
        let mut boards = vec![json!({
            "title": "Deaths by name",
            "note": "Most first. Named players are kept across deploys; \"player N\" only on this server. Nobody is credited with a player's death (D-77).",
            "first": "name",
            "columns": ["creature", "car", "gun", "other"],
            "rows": rows,
        })];
        // (D-77) a board a group, of the names with any of it, most first; the world's as
        // counters, its deaths first
        let counts = self.counts();
        let mut groups: Vec<&str> = Vec::new();
        for c in COUNTERS {
            if !groups.contains(&c.1) {
                groups.push(c.1);
            }
        }
        for group in &groups {
            let cols: Vec<_> = COUNTERS.iter().filter(|c| c.1 == *group && c.5).collect();
            let mut named: Vec<(&String, Vec<f64>)> = counts
                .players
                .iter()
                .map(|(name, row)| {
                    let v = cols
                        .iter()
                        .map(|c| row.get(c.0).copied().unwrap_or(0.0))
                        .collect();
                    (name, v)
                })
                .filter(|(_, v): &(&String, Vec<f64>)| v.iter().any(|x| *x > 0.0))
                .collect();
            named.sort_by(|a, b| {
                b.1[0]
                    .total_cmp(&a.1[0])
                    .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            });
            let rows: Vec<Value> = named
                .into_iter()
                .map(|(name, v)| {
                    let mut r = vec![json!(name)];
                    r.extend(v.into_iter().map(num));
                    Value::Array(r)
                })
                .collect();
            boards.push(json!({
                "title": format!("{group} by name"),
                "first": "name",
                "columns": cols.iter().map(|c| c.2).collect::<Vec<_>>(),
                "rows": rows,
            }));
        }
        let mut all = Deaths::default();
        for (_, d) in &board {
            all.plus(d);
        }
        let mut counters = vec![
            ("by a creature", all.creature),
            ("by a car", all.car),
            ("by a gun", all.gun),
            ("otherwise", all.other),
        ]
        .into_iter()
        .map(|(label, n)| json!({"group": "Deaths, the whole world", "label": label, "value": n, "unit": ""}))
        .collect::<Vec<_>>();
        for c in COUNTERS {
            let v = counts.world.get(c.0).copied().unwrap_or(0.0);
            counters.push(json!({"group": format!("{}, the whole world", c.1), "label": c.3, "value": num(v), "unit": c.4}));
        }
        json!({"boards": boards, "counters": counters})
    }
}

impl Game {
    /// The name the player with id `by` goes by, and whether they named themselves.
    pub(crate) fn credited(&self, by: Option<u32>) -> Option<(String, bool)> {
        let p = self.players.iter().find(|p| Some(p.id) == by)?;
        Some((p.name.clone(), p.named))
    }

    /// Player `k`'s own name kept from now on (D-159): what it counted here so far with it.
    pub(crate) fn keep_name(&mut self, k: usize) {
        let p = &mut self.players[k];
        if p.name_kept || !p.named {
            return;
        }
        p.name_kept = true;
        let name = p.name.clone();
        self.stats.keep_name(&name);
    }

    /// `v` more of counter `key` (D-77), credited to the player with id `by` if any.
    pub(crate) fn tally(&mut self, by: Option<u32>, key: &str, v: f64) {
        // (their name written to the files once it is kept: held `KEEP_AFTER` or died under,
        // D-159; until then counted on this server's board)
        let who = self
            .players
            .iter()
            .find(|p| Some(p.id) == by)
            .map(|p| (p.name.clone(), p.named && p.name_kept));
        self.stats
            .count(who.as_ref().map(|(n, own)| (n.as_str(), *own)), key, v);
    }

    /// Whether zombie `z` is alive: a brain, in one piece.
    pub(crate) fn zombie_alive(&self, z: usize) -> bool {
        self.zombies
            .get(z)
            .is_some_and(|z| z.brain.is_some() && !z.gibbed)
    }

    /// Zombie `z`, alive before, counted under `key` (`zombies_gun`, ...) if it is dead now.
    pub(crate) fn tally_zombie(&mut self, z: usize, was: bool, key: &str, by: Option<u32>) {
        if was && !self.zombie_alive(z) {
            self.tally(by, key, 1.0);
        }
    }

    /// Whoever drives the vehicle nearest `at` within `near` m (a Jolt one or a beam one).
    pub(crate) fn driver_near(&self, at: Vec3, near: f32) -> Option<u32> {
        let jolt = self.vehs.iter().filter_map(|v| {
            let p = pose(&self.world, v.built.chassis)?.0;
            Some((p.distance(at), v.driver))
        });
        let beam = self
            .beams
            .iter()
            .map(|c| (c.body.frame().0.distance(at), c.driver));
        jolt.chain(beam)
            .filter(|(d, _)| *d < near)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .and_then(|(_, driver)| driver)
    }

    /// What was walked, driven and played since last added up, by name; departed players'
    /// to the world only.
    fn fold_live(&mut self) {
        // (a name held `KEEP_AFTER` is kept, D-159)
        let tick = self.tick;
        for k in 0..self.players.len() {
            if self.players[k]
                .named_at
                .is_some_and(|t| tick >= t + KEEP_AFTER)
            {
                self.keep_name(k);
            }
        }
        let live = std::mem::take(&mut self.stats.live);
        for (id, l) in live {
            let here = self.players.iter().any(|p| p.id == id);
            // (one not yet named, a moment after joining or for good, is added up when named,
            // or to the world alone when they leave: "player N" is not a person; one named
            // whose name is not kept yet is added up on this server's board, D-159)
            let unnamed = self.players.iter().any(|p| p.id == id && !p.named);
            if here && unnamed {
                self.stats.live.insert(id, l);
                continue;
            }
            let by = Some(id);
            self.tally(by, "walked_m", l.walked);
            self.tally(by, "driven_m", l.driven);
            self.tally(by, "played_s", l.played);
            if here {
                self.stats.live.insert(
                    id,
                    Live {
                        at: l.at,
                        ..Live::default()
                    },
                );
            }
        }
    }

    /// Everything counted written now (a release retiring).
    pub(crate) fn save_stats(&mut self) {
        self.fold_live();
        // (what the writer has first, then the rest here)
        self.stats.settle(Duration::from_secs(5));
        if let Err(e) = self.stats.flush() {
            eprintln!("play: stats not written ({e})");
        }
    }

    /// Player `k` died of `cause` (from `kill`, D-72).
    pub(crate) fn count_death(&mut self, k: usize, cause: Cause) {
        // (a death keeps the name it came under, D-159)
        self.keep_name(k);
        let p = &self.players[k];
        let own = p.named;
        let name = p.name.clone();
        self.stats.died(&name, own, cause);
    }

    /// Each tick: now and then the file read again for the other release's deaths, and the
    /// board sent to everyone when it changed (a death, a join, a leave, a new name).
    pub(crate) fn tend_stats(&mut self) {
        self.stats.poll();
        if self.tick % SYNC_EVERY == 0 {
            self.stats.sync();
        }
        // where each player went, on foot or at a wheel, and the time (D-77)
        for p in &self.players {
            let now = match p.mode {
                Mode::Walk => p
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| (Vec3::from(c.position()), 0)),
                Mode::Drive { veh } => {
                    pose(&self.world, self.vehs[veh].built.chassis).map(|q| (q.0, 1))
                }
                Mode::Beam { car } => Some((self.beams[car].body.frame().0, 1)),
                _ => None,
            };
            let l = self.stats.live.entry(p.id).or_default();
            l.played += DT as f64;
            if let (Some((a, was)), Some((b, how))) = (l.at, now) {
                // (flat; nothing counted across a jump of 5 m in a tick: a respawn, a reset)
                let d = a.with_y(0.0).distance(b.with_y(0.0)) as f64;
                if was == how && d < 5.0 {
                    if how == 0 {
                        l.walked += d;
                    } else {
                        l.driven += d;
                    }
                }
            }
            l.at = now;
        }
        if self.tick % FOLD_EVERY == 0 {
            self.fold_live();
            let online: Vec<&str> = self.players.iter().map(|p| p.name.as_str()).collect();
            self.stats.prune_session(&online);
        }
        if self.tick % WRITE_EVERY == 0 {
            self.stats.flush_soon();
        }
        if !self.stats.dirty || self.players.is_empty() {
            return;
        }
        self.stats.dirty = false;
        let online: Vec<&str> = self.players.iter().map(|p| p.name.as_str()).collect();
        let msg = self.stats.message(&online);
        for p in &self.players {
            let _ = p.tx.send(Out::Text(msg.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under `train/runs/` (gitignored), emptied first.
    fn scratch(name: &str) -> PathBuf {
        let dir = repo_root()
            .join("train/runs")
            .join(format!("stats-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn deaths_count_by_cause_most_first_and_unnamed_stay_off_the_file() {
        let mut s = Stats::open(None);
        s.died("Ann", true, Cause::Car);
        s.died("Bo", true, Cause::Creature);
        s.died("Bo", true, Cause::Gun);
        s.died("player 3", false, Cause::Other);
        let board = s.board(&["Cy", "Ann"]);
        let names: Vec<&str> = board.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(names, ["Bo", "Ann", "player 3", "Cy"]);
        assert_eq!(
            board[0].1,
            Deaths {
                creature: 1,
                gun: 1,
                ..Deaths::default()
            }
        );
        assert_eq!(board[3].1.total(), 0);
        assert!(s.disk.contains_key("Bo") && !s.disk.contains_key("player 3"));
        let msg: Value = serde_json::from_str(&s.message(&[])).unwrap();
        assert_eq!(msg["t"], "stats");
        assert_eq!(msg["rows"][0], json!(["Bo", 1, 0, 1, 0]));
    }

    /// Kept across a restart; two servers on one file (a deploy's overlap, D-33) both add to
    /// it, each sees the other's after a sync; a file that does not read is set aside; the
    /// folder is made if missing.
    #[test]
    fn the_file_outlives_a_restart_and_two_servers_share_it() {
        let dir = scratch("share");
        let path = dir.join("state/stats.json");
        let mut a = Stats::open(Some(path.clone()));
        let mut b = Stats::open(Some(path.clone()));
        a.died("Shane", true, Cause::Car);
        b.died("Shane", true, Cause::Creature);
        b.died("Ann", true, Cause::Gun);
        a.died("player 1", false, Cause::Car);
        let c = Stats::open(Some(path.clone()));
        let shane = Deaths {
            creature: 1,
            car: 1,
            ..Deaths::default()
        };
        assert_eq!(c.disk.get("Shane"), Some(&shane));
        assert_eq!(c.disk.get("Ann").map(Deaths::total), Some(1));
        assert!(!c.disk.contains_key("player 1"));
        // a sees b's deaths once it looks
        a.dirty = false;
        a.sync();
        assert!(a.dirty);
        assert_eq!(a.board(&[])[0], ("Shane".to_string(), shane));
        // names in the file are cleaned as a player's are; odd counts read as 0
        fs::write(
            &path,
            r#"{"version":1,"deaths":{"<b>Ann</b>":{"car":2,"gun":"x"},"   ":{"car":5}}}"#,
        )
        .unwrap();
        let d = Stats::open(Some(path.clone()));
        assert_eq!(
            d.board(&[]),
            [(
                "bAnnb".to_string(),
                Deaths {
                    car: 2,
                    ..Deaths::default()
                }
            )]
        );
        // a file that does not read: an empty board, set aside at the next write
        fs::write(&path, "{not json").unwrap();
        let mut e = Stats::open(Some(path.clone()));
        assert!(e.board(&[]).is_empty());
        e.died("Shane", true, Cause::Other);
        assert_eq!(
            fs::read_to_string(with_suffix(&path, ".bad")).unwrap(),
            "{not json"
        );
        let f = Stats::open(Some(path.clone()));
        assert_eq!(f.board(&[]).len(), 1);
        assert_eq!(f.disk["Shane"].other, 1);
        // a missing file: an empty board, and nothing written until a death
        fs::remove_file(&path).unwrap();
        let g = Stats::open(Some(path.clone()));
        assert!(g.board(&[]).is_empty() && !path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// The kill paths count under their causes, by name: a zombie's bite (creature), a car
    /// blown up with you at its wheel (car), a barrel's blast (other, for the unnamed too, on
    /// this server's board only). The board goes out when it changes and not otherwise.
    #[test]
    fn each_death_is_counted_under_its_cause() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let mut rxs = Vec::new();
        for _ in 0..4 {
            let (tx, rx) = mpsc::channel();
            rxs.push(rx);
            g.join(tx);
        }
        for (k, name) in ["Ann", "Bo", "Cy"].iter().enumerate() {
            let id = g.players[k].id;
            g.set_name(id, name, None);
        }
        let unnamed = g.players[3].name.clone();
        assert!(
            !g.players[3].named && unnamed == format!("player {}", g.players[3].id),
            "{unnamed}"
        );
        // away from the town and its horde: a floor of its own
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let put = |g: &mut Game, k: usize, to: Vec3| {
            let cid = g.players[k].character.unwrap();
            g.world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(to.with_y(0.05)))
                .unwrap();
            g.players[k].vel = Vec3::ZERO;
        };
        let (bite, car, barrel) = (
            Vec3::new(1000.0, 0.0, 0.0),
            Vec3::new(1000.0, 0.0, 30.0),
            Vec3::new(1000.0, 0.0, -30.0),
        );
        put(&mut g, 2, bite);
        put(&mut g, 1, car + Vec3::new(-3.0, 0.0, 0.0));
        put(&mut g, 0, barrel + Vec3::new(1.0, 0.0, 0.0));
        put(&mut g, 3, barrel + Vec3::new(-1.0, 0.0, 0.0));
        let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("one");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, car, 0.0, false, None)
            .unwrap();
        // (D-185's bite is contact: the zombie of the bite tests' standing scene, 16_15-kerb walking
        // in from 2.5 m, Cy facing it; set down 0.9 m off, the town's next walk dealt, 104_02-kerb
        // fell over her before its head reached her and lay at her feet, its get-up running into
        // her, D-186's fifth addition)
        let walk = g.kits[0]
            .walks
            .iter()
            .position(|w| w.0 == "walk-16_15-kerb")
            .expect("the walk");
        g.spawn_zombie_as(
            0,
            walk,
            Variant::default(),
            false,
            bite - Vec3::Z * 2.5,
            0.0,
        )
        .expect("a zombie");
        for _ in 0..30 {
            g.step();
        }
        let dead = |g: &Game, k: usize| matches!(g.players[k].mode, Mode::Dead { .. });
        // the bite (it turns them in the world's `turn_secs`, 20 s, D-139)
        let mut t = 0;
        while !dead(&g, 2) && t < 1800 {
            g.step();
            t += 1;
        }
        assert!(dead(&g, 2), "Cy was not bitten and turned in 30 s");
        // the car, with Bo at its wheel
        let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("one");
        g.enter_running(1, slot).expect("in the sedan");
        g.blow_up_vehicle(slot, None);
        // the barrel, between Ann and the unnamed
        let b = g.barrels[0].body;
        g.world
            .body_mut(b)
            .unwrap()
            .set_position(v3(barrel + Vec3::Y * 0.5), oxijolt::Activation::Activate)
            .unwrap();
        g.burst_barrel(0, None);
        g.step();
        assert!((0..4).all(|k| dead(&g, k)), "all four dead");
        let row = |name: &str| {
            g.stats
                .board(&[])
                .into_iter()
                .find(|r| r.0 == name)
                .map(|r| r.1)
                .unwrap_or_default()
        };
        let one = |c: Cause| {
            let mut d = Deaths::default();
            d.add(c);
            d
        };
        assert_eq!(row("Cy"), one(Cause::Creature));
        assert_eq!(row("Bo"), one(Cause::Car));
        assert_eq!(row("Ann"), one(Cause::Other));
        assert_eq!(row(&unnamed), one(Cause::Other));
        assert!(!g.stats.disk.contains_key(&unnamed));
        // what Ann's page was sent: the board after the last death, and none since
        let boards = |rx: &Receiver<Out>| {
            rx.try_iter()
                .filter_map(|o| match o {
                    Out::Text(t) => serde_json::from_str::<Value>(&t).ok(),
                    Out::Bin(_) => None,
                })
                .filter(|m| m["t"] == "stats")
                .collect::<Vec<_>>()
        };
        let sent = boards(&rxs[0]);
        let last = sent.last().expect("a board");
        assert_eq!(last["rows"].as_array().map(Vec::len), Some(4));
        assert_eq!(
            last["rows"][0][4], 1,
            "most first, a tie by name: Ann's other"
        );
        for _ in 0..120 {
            g.step();
        }
        let idle = boards(&rxs[0]).len();
        println!(
            "STATS: the bite took {t} ticks; boards sent to Ann {}, then over 120 ticks with nothing new {idle}",
            sent.len()
        );
        assert_eq!(idle, 0, "the board is sent when it changes, not every tick");
    }

    /// D-77's counters in the file: kept beside the deaths in `counts.json`, by name and for
    /// the world; two servers add to it; a key this build does not know is kept; a D-72
    /// directory (deaths only) loads, and a D-72 server's write of `stats.json` leaves the
    /// counters alone; a bad file is set aside.
    #[test]
    fn the_counters_are_kept_beside_the_deaths() {
        let dir = scratch("counts");
        let path = dir.join("stats.json");
        fs::create_dir_all(&dir).unwrap();
        // as D-72 left it
        fs::write(
            &path,
            r#"{"version":1,"deaths":{"Shane":{"creature":2,"car":0,"gun":0,"other":0}}}"#,
        )
        .unwrap();
        let mut a = Stats::open(Some(path.clone()));
        let mut b = Stats::open(Some(path.clone()));
        assert_eq!(a.board(&[])[0].1.creature, 2);
        a.count(Some(("Shane", true)), "walked_m", 12.5);
        a.count(None, "zombies_stuck", 1.0);
        a.count(Some(("player 2", false)), "shots", 3.0);
        a.flush().unwrap();
        b.count(Some(("Shane", true)), "walked_m", 2.5);
        b.count(Some(("Ann", true)), "cheeseburgers", 1.0);
        b.flush().unwrap();
        let c = Stats::open(Some(path.clone()));
        let counts = c.counts();
        assert_eq!(counts.players["Shane"]["walked_m"], 15.0);
        assert_eq!(counts.players["Ann"]["cheeseburgers"], 1.0);
        assert!(!counts.players.contains_key("player 2"));
        assert_eq!(counts.world["walked_m"], 15.0);
        assert_eq!(counts.world["shots"], 3.0);
        assert_eq!(counts.world["zombies_stuck"], 1.0);
        // the deaths file is as D-72 wrote it, and a D-72 server's write of it (deaths only)
        // leaves the counters as they are
        let deaths: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(deaths.get("players").is_none() && deaths["deaths"]["Shane"]["creature"] == 2);
        fs::write(
            &path,
            r#"{"version":1,"deaths":{"Shane":{"creature":3,"car":0,"gun":0,"other":0}}}"#,
        )
        .unwrap();
        let d = Stats::open(Some(path.clone()));
        assert_eq!(d.board(&[])[0].1.creature, 3);
        assert_eq!(d.counts().players["Shane"]["walked_m"], 15.0);
        // a key from a later build is kept through this one's write
        let cpath = counts_path(&path);
        let mut v: Value = serde_json::from_str(&fs::read_to_string(&cpath).unwrap()).unwrap();
        v["world"]["later_thing"] = json!(7);
        fs::write(&cpath, v.to_string()).unwrap();
        let mut e = Stats::open(Some(path.clone()));
        e.count(None, "shots", 1.0);
        e.flush().unwrap();
        let w = Stats::open(Some(path.clone())).counts().world;
        assert_eq!((w["later_thing"], w["shots"]), (7.0, 4.0));
        // a bad one set aside, the counting starting again
        fs::write(&cpath, "[1, 2").unwrap();
        let mut f = Stats::open(Some(path.clone()));
        f.count(None, "shots", 1.0);
        f.flush().unwrap();
        assert_eq!(
            fs::read_to_string(with_suffix(&cpath, ".bad")).unwrap(),
            "[1, 2"
        );
        assert_eq!(Stats::open(Some(path)).counts().world["shots"], 1.0);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The counters through the game: a pistol round takes a zombie's head off (the shooter's
    /// zombie by gun, a shot and a hit), a car blown up by the same player (a wreck), walking
    /// (metres) and the time played; `/stats.json`'s answer lists the counters and each name.
    #[test]
    fn the_counters_count_through_the_game() {
        let mut g = crate::guns::tests::armed(Gun::pistol(), 6.0);
        let id = g.players[0].id;
        g.set_name(id, "Ann", None);
        let z = g.zombies.len() - 1;
        let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
        crate::guns::tests::shoot_at(&mut g, head);
        assert!(!g.zombie_alive(z), "its head off");
        // (the sedan furthest from Ann: its blast is not for her)
        let me = crate::guns::tests::feet(&g);
        let slot = (0..g.vehs.len())
            .filter(|&s| g.vehs[s].model == "sedan")
            .max_by(|&a, &b| {
                let d = |s: usize| g.body_at(g.vehs[s].built.chassis).distance(me);
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        g.blow_up_vehicle(slot, Some(id));
        // walking 2 s
        g.players[0].input.aim = false;
        g.players[0].input.f = 1.0;
        for _ in 0..120 {
            g.step();
        }
        let counts = g.stats.counts();
        let c = &counts.players["Ann"];
        println!("STATS COUNTS: Ann {c:?}; world {:?}", counts.world);
        assert_eq!(c["zombies_gun"], 1.0);
        assert_eq!((c["shots"], c["hits"]), (1.0, 1.0));
        assert_eq!(c["cars_wrecked"], 1.0);
        assert!(c["walked_m"] > 2.0);
        // (added up each second, hers from when she joined: named Ann a second in)
        assert!(c["played_s"] > 2.5);
        assert!(!counts.players.keys().any(|n| n.starts_with("player ")));
        assert_eq!(counts.world["zombies_gun"], 1.0);
        // the lab's stats page: the deaths board, a board a group, every counter for the world
        let lab = g.stats.lab(&["Ann"]);
        let boards = lab["boards"].as_array().unwrap();
        let titles: Vec<&str> = boards
            .iter()
            .map(|b| b["title"].as_str().unwrap())
            .collect();
        println!("STATS LAB: boards {titles:?}");
        assert_eq!(titles[0], "Deaths by name");
        let zombies = boards
            .iter()
            .find(|b| b["title"] == "Zombies killed by name")
            .unwrap();
        assert_eq!(
            zombies["columns"],
            json!(["vehicle", "gun", "sword", "blast", "thrown"])
        );
        assert_eq!(zombies["rows"][0], json!(["Ann", 0, 1, 0, 0, 0]));
        assert_eq!(
            lab["counters"].as_array().unwrap().len(),
            COUNTERS.len() + 4
        );
    }

    /// Two servers writing at once lose nothing: each write is made under the lock from the
    /// file as it is then.
    #[test]
    fn two_servers_writing_at_once_lose_nothing() {
        let dir = scratch("race");
        let path = dir.join("stats.json");
        let each = 100;
        let run = |cause: Cause| {
            let path = path.clone();
            std::thread::spawn(move || {
                let mut s = Stats::open(Some(path));
                for _ in 0..each {
                    s.died("Shane", true, cause);
                }
            })
        };
        let (x, y) = (run(Cause::Car), run(Cause::Creature));
        x.join().unwrap();
        y.join().unwrap();
        let s = Stats::open(Some(path));
        assert_eq!(
            s.disk["Shane"],
            Deaths {
                creature: each,
                car: each,
                ..Deaths::default()
            }
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
