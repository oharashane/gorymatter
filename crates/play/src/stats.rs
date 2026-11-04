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

use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::time::SystemTime;

/// What killed a player (D-72).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    /// Bitten: a zombie of any kind, or the spider.
    Creature,
    /// A vehicle: blown up in one or beside one (rammed, its engine over-revved or its fuse
    /// burnt, its nose shot), whatever set it off.
    Car,
    /// Shot, by anyone. (No round kills a player yet: `round_hits` strikes things and zombies.
    /// A round that kills one calls `kill(k, Cause::Gun)`.)
    #[allow(dead_code)]
    Gun,
    /// Everything else: a barrel's blast.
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

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    fs::metadata(path)
        .ok()
        .and_then(|m| Some((m.modified().ok()?, m.len())))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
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
        if let Err(e) = self.flush() {
            eprintln!("play: deaths not written ({e}); kept to try again at the next");
        }
    }

    /// What was counted here into the file: under the lock, the file read again, these added,
    /// a temp file written and renamed over it.
    fn flush(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            for (name, d) in std::mem::take(&mut self.pending) {
                self.disk.entry(name).or_default().plus(&d);
            }
            return Ok(());
        };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(with_suffix(&path, ".lock"))?;
        lock.lock()?;
        let mut now = match read_file(&path) {
            Ok(d) => d.unwrap_or_default(),
            Err(e) => {
                let bad = with_suffix(&path, ".bad");
                eprintln!(
                    "play: {} did not read ({e}); set aside as {}",
                    path.display(),
                    bad.display()
                );
                fs::rename(&path, &bad)?;
                BTreeMap::new()
            }
        };
        for (name, d) in &self.pending {
            now.entry(name.clone()).or_default().plus(d);
        }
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
        let tmp = with_suffix(&path, &format!(".tmp-{}", std::process::id()));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        self.seen = stamp(&path);
        self.disk = now;
        self.pending.clear();
        drop(lock);
        Ok(())
    }

    /// Reads the file again if it changed since this server last read or wrote it (the other
    /// release's deaths); the board is sent again if that changed it.
    pub(crate) fn sync(&mut self) {
        let Some(path) = &self.path else { return };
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
        for (name, d) in self.pending.iter().chain(&self.session) {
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
}

impl Stats {
    /// Everything counted here, for the lab's stats page (D-76): `boards` (a table each: a name,
    /// then a number a column) and `counters` (a group, a label, a number, a unit). The page draws
    /// whatever this lists, so a count added here shows there as it is.
    pub(crate) fn lab(&self, online: &[&str]) -> Value {
        let rows: Vec<Value> = self
            .board(online)
            .into_iter()
            .map(|(name, d)| json!([name, d.creature, d.car, d.gun, d.other]))
            .collect();
        json!({
            "boards": [{
                "title": "Deaths by name",
                "note": "Most first. Named players are kept across deploys; \"player N\" only on this server.",
                "first": "name",
                "columns": ["creature", "car", "gun", "other"],
                "rows": rows,
            }],
            "counters": [],
        })
    }
}

impl Game {
    /// Player `k` died of `cause` (from `kill`, D-72).
    pub(crate) fn count_death(&mut self, k: usize, cause: Cause) {
        let p = &self.players[k];
        let own = p.name != format!("player {}", p.id);
        let name = p.name.clone();
        self.stats.died(&name, own, cause);
    }

    /// Each tick: now and then the file read again for the other release's deaths, and the
    /// board sent to everyone when it changed (a death, a join, a leave, a new name).
    pub(crate) fn tend_stats(&mut self) {
        if self.tick % SYNC_EVERY == 0 {
            self.stats.sync();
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
        assert_eq!(unnamed, format!("player {}", g.players[3].id));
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
        g.spawn_zombie(bite - Vec3::Z * 0.9, 0.0).expect("a zombie");
        for _ in 0..30 {
            g.step();
        }
        let dead = |g: &Game, k: usize| matches!(g.players[k].mode, Mode::Dead { .. });
        // the bite
        let mut t = 0;
        while !dead(&g, 2) && t < 900 {
            g.step();
            t += 1;
        }
        assert!(dead(&g, 2), "Cy was not bitten in 15 s");
        // the car, with Bo at its wheel
        let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("one");
        g.enter_vehicle(1, slot).expect("in the sedan");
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
