//! The court house at work (D-146; the building is `city::court`). Its solids are made at the very
//! end of the first step (`make_court`), after the works yard's machines, so every body made before
//! is made as it was.
//!
//! E on one of its kiosks (`Use::Court`) sends that player alone the part of the world's settings
//! the kiosk shows (`open_court`: the rows of its group as the lab's settings page has them, D-75,
//! value, default, range, what it does and when a change takes hold), and the page draws them.
//!
//! D-146's addition (the owner, 2026-11-11: "i think all switches in court room now available to
//! everyone, like the sun switch", then of gorymatter.com: "yes let's allow visitors on public site
//! to change (still need an invite key) but do a review for any potential security or denial of
//! service vulnerabilities"): every player in the game may change them there, as anyone may throw
//! the sun switch, through the game's own socket (`court_ask`, `{"court": {...}}`), while standing
//! at that kiosk in the hall: a setting of that kiosk's group that takes hold without a restart (the
//! night's clock at THE WORLD's, the lot's cars made fresh at VEHICLES'). One that takes a restart is
//! shown and never changed here. A player on gorymatter.com is in the game at all only through the
//! router's invite gate (`crates/router`'s `public`: every connection's first head is judged before
//! any build is reached, a WebSocket's too). Since anyone with the word can change the world:
//!
//! - **A layer, not the file** (`settings::Live::court_set`): a kiosk's change lies over the
//!   owner's settings in memory and is never written to `settings.json`; it is gone at a restart and
//!   once the server has stood empty `EMPTY_FOR` (`court_tick`), and the owner's own change of a
//!   setting takes the kiosk's change of it away.
//! - **Caps** (`kiosk_range`): a kiosk holds many settings tighter than the settings page does, to
//!   what the server's step and memory bear and so nothing piles up for ever.
//! - **Rate** (`Rate`): a person's changes some seconds apart and a few a minute (fewer from the
//!   public site), a cap a minute for the whole server, the lot made fresh rarely; a person is their
//!   address (salted and hashed, `client_of`), so coming back in does not start them afresh. The
//!   socket drops court messages that are too long or come too fast (`main.rs`'s `session`).
//! - **Validated**: the message's fields and types are fixed (`deny_unknown_fields`), its key one of
//!   the kiosk's, its value a finite number held to the ranges.
//! - **Told and kept**: each change is a line in the server's log, an event every page shows as
//!   text (`rule`), and a line of `court.jsonl` in the state folder (the last `JSONL_KEEP`, written
//!   off the game's thread); the last `REMEMBER` are listed on the lab's settings page, where the
//!   owner alone can undo them (`court_undo`), put every setting back to its default, or close the
//!   kiosks (`court_closed`; `GORYMATTER_COURT_CLOSED=1` in the server's environment holds them
//!   closed whatever it says).
//!
//! The lab's settings page (`POST /lab/settings`) and its owner-only gate (`settings::may`) are as
//! they were.

use super::*;
use serde::Deserialize;
use std::hash::{Hash, Hasher};
use std::io::Write as _;
use std::sync::OnceLock;

/// How near a kiosk's screen a player must stand to change its settings, along the ground (m):
/// within reach of it, as E is (`usable::USE_REACH`), with a little room.
const AT_KIOSK: f32 = 2.5;
/// The rate (ticks, counts): a person's changes at least `every` apart and at most `minute` a
/// minute, the tailnet's and the public site's; everyone's at most `SERVER_MINUTE` a minute; the
/// lot's cars made fresh at most once in `LOT_EVERY`.
const TAILNET: Rate = Rate {
    every: 3 * 60,
    minute: 10,
};
const PUBLIC: Rate = Rate {
    every: 5 * 60,
    minute: 5,
};
const SERVER_MINUTE: usize = 30;
const LOT_EVERY: u64 = 120 * 60;
const MINUTE: u64 = 60 * 60;
/// How long the server stands empty before the kiosks' changes go (ticks).
pub(crate) const EMPTY_FOR: u64 = 10 * 60 * 60;
/// How many changes the court house remembers (for the owner's undo), and how many lines
/// `court.jsonl` keeps.
pub(crate) const REMEMBER: usize = 50;
const JSONL_KEEP: usize = 1000;
/// The longest court message the socket reads (bytes) and the least time between two from one
/// page (ms): anything longer or sooner is dropped there, unread.
pub(crate) const MESSAGE_MOST: usize = 256;
pub(crate) const MESSAGE_GAP_MS: u64 = 200;

/// A person's rate.
struct Rate {
    every: u64,
    minute: usize,
}

/// Why a kiosk only reads (shown on the page), and what it says when it may change them.
pub(crate) const READ_ONLY: &str = "The court house's kiosks only read the rules just now.";
pub(crate) const OPEN: &str = "Anyone in the game may change these here, the ones that take hold without a restart; they last until the server restarts or stands empty a while.";
pub(crate) const TOO_SOON: &str = "Too many changes just now; try again in a few seconds.";

/// Whether the server's environment holds the kiosks read-only (`GORYMATTER_COURT_CLOSED=1`).
pub(crate) fn closed_from_env() -> bool {
    std::env::var("GORYMATTER_COURT_CLOSED").is_ok_and(|v| v.trim() == "1")
}

/// Who asked, as the socket knows them: from the public site (no tailnet stamp) or not, and their
/// address salted and hashed (none: not known, and the player's id stands for them).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct From {
    pub(crate) public: bool,
    pub(crate) client: Option<u64>,
}

/// The salt for hashing addresses: kept in the state folder (`court.salt`, made once from the
/// system's random source) so a person is the same across restarts; a test's is fixed.
fn salt() -> u64 {
    static SALT: OnceLock<u64> = OnceLock::new();
    *SALT.get_or_init(|| {
        if cfg!(test) {
            return 0x5eed;
        }
        let path = state_dir().map(|d| d.join("court.salt"));
        if let Some(p) = &path
            && let Ok(t) = std::fs::read_to_string(p)
            && let Ok(v) = u64::from_str_radix(t.trim(), 16)
        {
            return v;
        }
        let mut b = [0u8; 8];
        let fresh = std::fs::File::open("/dev/urandom")
            .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b))
            .is_ok();
        let v = if fresh {
            u64::from_le_bytes(b)
        } else {
            std::process::id() as u64 ^ 0x9e37_79b9_7f4a_7c15
        };
        if let Some(p) = &path {
            let _ = std::fs::write(p, format!("{v:016x}"));
        }
        v
    })
}

/// The state folder, where the court house's log and salt are kept (none in a test).
fn state_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    std::env::var_os("GORYMATTER_STATE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// An address salted and hashed (never kept as it is).
pub(crate) fn hashed(addr: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    salt().hash(&mut h);
    addr.trim().to_ascii_lowercase().hash(&mut h);
    h.finish()
}

/// Who a socket's first head says it is: the tailnet peer the router stamped, else the address
/// Cloudflare saw (`CF-Connecting-IP`, which the router's public listener passes on and which only
/// the tunnel on this machine reaches), hashed; none.
pub(crate) fn client_of(head: &settings::Head) -> Option<u64> {
    if let Some(ip) = head.stamped() {
        return Some(hashed(&ip.to_string()));
    }
    head.header("cf-connecting-ip")
        .filter(|v| !v.is_empty() && v.len() <= 64)
        .map(hashed)
}

/// The range a kiosk holds a setting to where it is tighter than the settings page's (min, max):
/// what the public server bears (D-146's addition; the measures and the reasons are in the
/// decision). Every default is inside its range.
pub(crate) fn kiosk_range(k: settings::K) -> Option<(f32, f32)> {
    use settings::K;
    Some(match k {
        // (the horde: its size, how fast it refills, how many plan their way, how far they come)
        K::Horde => (0.0, HORDE_MOST),
        K::RiseEvery => (2.0, 60.0),
        K::SmartShare => (0.0, 0.5),
        K::Aggro => (10.0, 150.0),
        K::TurnSecs => (10.0, 60.0),
        // (the dead and the wrecks always clear, and not many lie about)
        K::RemainsMost => (0.0, 40.0),
        K::DeadLies => (1.0, 60.0),
        K::DeadClear => (5.0, 120.0),
        K::WrecksClear => (5.0, 120.0),
        // (a fresh spider or police car not every few seconds)
        K::SpiderAgain => (30.0, 600.0),
        K::CopAgain => (10.0, 300.0),
        // (how far a sound draws the horde: twice its default at most)
        K::HearPistol => (0.0, 240.0),
        K::HearShotgun => (0.0, 300.0),
        K::HearRifle => (0.0, 300.0),
        K::HearIdle => (0.0, 80.0),
        K::HearRevs => (0.0, 200.0),
        K::HearCrash => (0.0, 300.0),
        K::HearBlast => (0.0, 400.0),
        K::HearGore => (0.0, 120.0),
        K::HearKnock => (0.0, 60.0),
        // (blasts no bigger than a quarter more, nothing blown up by a round or two)
        K::BlastScale => (0.25, 1.25),
        K::BarrelShots => (3.0, 30.0),
        K::EngineShots => (4.0, 60.0),
        K::RamFrom => (80.0, 250.0),
        K::GunAgain => (20.0, 300.0),
        // (still a game to play: you see, you fall, you come back, it takes a while to kill)
        K::Fog => (0.0005, 0.008),
        K::Gravity => (10.0, 30.0),
        K::DeadFor => (2.0, 15.0),
        K::ShockKills => (3.0, 40.0),
        K::ShockKillsSpider => (5.0, 60.0),
        K::DumpHoist => (50.0, 400.0),
        K::DumpTip => (1.0, 20.0),
        // (how much blood every page draws: the family's weaker machines)
        K::Gore => (0.0, 2.0),
        // (the vehicles that drive themselves: no more than the world's defaults, D-147, D-148;
        // a car abandoned no sooner than 5 minutes)
        K::Cabs => (0.0, 2.0),
        K::TowTrucks => (0.0, 1.0),
        K::AbandonedAfter => (5.0, 120.0),
        _ => return None,
    })
}

/// The most zombies a kiosk keeps in the town: the settings page's own top, which the step bears
/// with the kiosks' other tops (measured, D-146's addition: 13.7 ms of CPU a step).
pub(crate) const HORDE_MOST: f32 = 24.0;

/// A change at a kiosk as the page sends it over the game's socket: `{"court": {"kiosk": 7,
/// "key": "fog", "value": 0.004}}`, `{"court": {"kiosk": 7, "key": "fog", "reset": true}}`,
/// `{"court": {"kiosk": 7, "night": 0.3}}` or `{"court": {"kiosk": 5, "do": "respawn-lot"}}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Said {
    pub(crate) court: Ask,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ask {
    pub(crate) kiosk: usize,
    #[serde(default)]
    pub(crate) key: Option<String>,
    #[serde(default)]
    pub(crate) value: Option<f64>,
    #[serde(default)]
    pub(crate) reset: bool,
    #[serde(default)]
    pub(crate) night: Option<f64>,
    #[serde(default, rename = "do")]
    pub(crate) act: Option<String>,
}

/// A change made at a kiosk, remembered: when, by whom (their id, name, the person they are for
/// the rate, from the public site or not), which setting (or `night`, `respawn-lot`), from what to
/// what.
#[derive(Clone, Debug)]
pub(crate) struct Changed {
    pub(crate) tick: u64,
    pub(crate) id: u32,
    pub(crate) who: String,
    pub(crate) person: u64,
    pub(crate) public: bool,
    pub(crate) key: &'static str,
    pub(crate) old: f32,
    pub(crate) new: f32,
}

/// `court.jsonl`'s writer: a thread of its own, so the game's step never waits on the disk; it
/// appends each line and, past `JSONL_KEEP` and a tenth, keeps the last `JSONL_KEEP`.
fn jsonl(line: String) {
    static TX: OnceLock<Option<std::sync::Mutex<Sender<String>>>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let path = state_dir()?.join("court.jsonl");
        let (tx, rx) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            let mut lines = std::fs::read_to_string(&path)
                .map(|t| t.lines().count())
                .unwrap_or(0);
            for l in rx {
                let ok = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .and_then(|mut f| writeln!(f, "{l}"));
                if ok.is_err() {
                    continue;
                }
                lines += 1;
                if lines > JSONL_KEEP + JSONL_KEEP / 10
                    && let Ok(t) = std::fs::read_to_string(&path)
                {
                    let all: Vec<&str> = t.lines().collect();
                    let keep = &all[all.len().saturating_sub(JSONL_KEEP)..];
                    let tmp = path.with_extension("jsonl.tmp");
                    if std::fs::write(&tmp, keep.join("\n") + "\n").is_ok()
                        && std::fs::rename(&tmp, &path).is_ok()
                    {
                        lines = keep.len();
                    }
                }
            }
        });
        Some(std::sync::Mutex::new(tx))
    });
    if let Some(tx) = tx
        && let Ok(tx) = tx.lock()
    {
        let _ = tx.send(line);
    }
}

impl Game {
    /// The court house's solids (`city::City::court_parts`, the last of the places made last), as
    /// static compounds: made at the end of the first step, after everything else.
    pub(crate) fn make_court(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_COURT=1` leaves its bodies out, for comparing a scene whose dice they turn)
        if std::env::var_os("PLAY_NO_COURT").is_some() || self.city.court.is_none() {
            return Ok(());
        }
        let end = self.city.parts.len() - self.city.track_parts;
        let start = end - self.city.court_parts;
        let mut shapes = Vec::new();
        for p in &self.city.parts[start..end] {
            if let Some(s) = breakables::static_shape(p)? {
                shapes.push(s);
            }
        }
        let n = shapes.len();
        self.compounds(shapes)?;
        println!("play: the court house: {n} solid parts");
        Ok(())
    }

    /// Whether the kiosks change settings: unless the owner closed them (the setting, or the
    /// server's environment), for everyone in the game.
    pub(crate) fn court_may(&self) -> bool {
        !(self.court_closed || self.settings.on(settings::K::CourtClosed))
    }

    /// Once a tick: the server empty `EMPTY_FOR`, the kiosks' changes go (the owner's settings
    /// again).
    pub(crate) fn court_tick(&mut self) {
        if !self.players.is_empty() {
            self.court_empty = None;
            return;
        }
        let since = *self.court_empty.get_or_insert(self.tick);
        if self.tick.saturating_sub(since) >= EMPTY_FOR {
            self.court_empty = Some(self.tick);
            let before = self.settings.v;
            if self.settings.court_clear() {
                println!("play: court: the server stood empty; the court house's changes are gone");
                self.settings_applied(before);
            }
        }
    }

    /// The court house's kiosk `i` looked at with E by player `k`: its part of the world's
    /// settings, to that player alone (`{"t": "court"}`): its board, its group's rows as the
    /// settings page has them with the kiosk's own range where tighter (`kmin`, `kmax`), the
    /// night's clock, whether they may be changed here, and what was said of the last change made
    /// (`said`).
    pub(crate) fn open_court(&mut self, k: usize, i: usize) {
        self.court_answer(k, i, None);
    }

    fn court_answer(&mut self, k: usize, i: usize, said: Option<String>) {
        let Some(kiosk) = self.city.court.as_ref().and_then(|c| c.kiosks.get(i)) else {
            return;
        };
        let (title, sub, group) = city::KIOSKS[kiosk.n];
        let view = self.settings.view();
        let rows: Vec<Value> = view["settings"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|r| r["group"] == group)
                    .map(|r| {
                        let mut r = r.clone();
                        let range = settings::SPECS
                            .iter()
                            .find(|s| r["key"] == s.key)
                            .and_then(|s| kiosk_range(s.k));
                        if let Some((lo, hi)) = range {
                            r["kmin"] = json!(lo);
                            r["kmax"] = json!(hi);
                        }
                        r
                    })
                    .collect()
            })
            .unwrap_or_default();
        let may = self.court_may();
        let mut msg = json!({
            "t": "court",
            "kiosk": i,
            "title": title,
            "sub": sub,
            "group": group,
            "rows": rows,
            "night": view["night"],
            "may": may,
            "why": if may { OPEN } else { READ_ONLY },
        });
        if let Some(s) = said {
            msg["said"] = json!(s);
        }
        let _ = self.players[k].tx.send(Out::Text(msg.to_string()));
    }

    /// A change asked at a kiosk by player `id` over the game's socket (`from`: who they are): made
    /// if the kiosks are open, the player stands at that kiosk, the person is within the rate, and
    /// it is one of its group's settings that take hold without a restart; logged, remembered,
    /// told to everyone (`rule`), and the kiosk's rows sent back to them with what was said. A
    /// refusal is a short answer (`court-said`), not the rows again.
    pub(crate) fn court_ask(&mut self, id: u32, ask: Ask, from: From) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        if ask.kiosk >= city::KIOSKS.len() {
            return;
        }
        match self.court_change(k, &ask, from) {
            Ok(said) => self.court_answer(k, ask.kiosk, Some(said)),
            Err(why) => {
                // (a refusal by the rate is not logged: a burst would fill the log)
                if why != TOO_SOON {
                    println!(
                        "play: court: {} asked at kiosk {}, refused ({why})",
                        self.players[k].name, ask.kiosk
                    );
                }
                let msg = json!({"t": "court-said", "kiosk": ask.kiosk, "said": why});
                let _ = self.players[k].tx.send(Out::Text(msg.to_string()));
            }
        }
    }

    /// Whether `person` may make another change now (the rate), and the lot too if `lot`.
    fn court_rate(&self, person: u64, public: bool, lot: bool) -> bool {
        let now = self.tick;
        let rate = if public { PUBLIC } else { TAILNET };
        let within = |c: &Changed, t: u64| now.saturating_sub(c.tick) < t;
        let theirs: Vec<&Changed> = self
            .court_log
            .iter()
            .filter(|c| c.person == person)
            .collect();
        if theirs.iter().any(|c| within(c, rate.every)) {
            return false;
        }
        if theirs.iter().filter(|c| within(c, MINUTE)).count() >= rate.minute {
            return false;
        }
        if self.court_log.iter().filter(|c| within(c, MINUTE)).count() >= SERVER_MINUTE {
            return false;
        }
        !(lot
            && self
                .court_log
                .iter()
                .any(|c| c.key == "respawn-lot" && within(c, LOT_EVERY)))
    }

    /// Remembers a change (the last `REMEMBER`), and writes it to `court.jsonl`.
    fn court_keep(&mut self, c: Changed) {
        let line = json!({
            "time": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            "id": c.id, "name": c.who, "public": c.public,
            "person": format!("{:016x}", c.person),
            "key": c.key, "old": c.old, "new": c.new,
        });
        jsonl(line.to_string());
        self.court_log.push_back(c);
        while self.court_log.len() > REMEMBER {
            self.court_log.pop_front();
        }
    }

    /// The change itself (see `court_ask`): what is told to everyone, or why not.
    pub(crate) fn court_change(
        &mut self,
        k: usize,
        ask: &Ask,
        from: From,
    ) -> Result<String, &'static str> {
        let kiosk = self
            .city
            .court
            .as_ref()
            .and_then(|c| c.kiosks.get(ask.kiosk))
            .cloned()
            .ok_or("There is no such kiosk.")?;
        if !self.court_may() {
            return Err(READ_ONLY);
        }
        // (on foot, standing at that kiosk)
        let at = Vec3::from(kiosk.screen);
        let near = matches!(self.players[k].mode, Mode::Walk)
            && self.look_of(k).is_some_and(|(eye, _)| {
                (eye - at).with_y(0.0).length() <= AT_KIOSK && (eye.y - at.y).abs() < 2.0
            });
        if !near {
            return Err("Stand at the kiosk to change its rules.");
        }
        let (title, _, group) = city::KIOSKS[kiosk.n];
        let who = self.players[k].name.clone();
        let id = self.players[k].id;
        // (the person: their address hashed, else this player)
        let person = from.client.unwrap_or(0xffff_0000_0000 | id as u64);
        let lot = ask.act.as_deref() == Some("respawn-lot");
        if !self.court_rate(person, from.public, lot) {
            return Err(TOO_SOON);
        }
        let tick = self.tick;
        let keep = |key, old, new| Changed {
            tick,
            id,
            who: who.clone(),
            person,
            public: from.public,
            key,
            old,
            new,
        };
        let text = if let Some(key) = ask.key.as_deref() {
            let spec = settings::SPECS
                .iter()
                .find(|s| s.key == key && s.group == group)
                .ok_or("That rule is not at this kiosk.")?;
            if spec.applies == settings::Applies::Restart {
                return Err("That rule takes a restart, so it is not changed here.");
            }
            let want = if ask.reset {
                spec.default
            } else {
                let v = ask.value.ok_or("A value is needed.")? as f32;
                spec.clamp(v).ok_or("Not a number this rule takes.")?
            };
            // (and the kiosk's own range where it is tighter)
            let want = match kiosk_range(spec.k) {
                Some((lo, hi)) => spec.clamp(want.clamp(lo, hi)).unwrap_or(want),
                None => want,
            };
            let old = self.settings.get(spec.k);
            if old == want {
                return Err("It is that already.");
            }
            let c = keep(spec.key, old, want);
            let before = self.settings.v;
            self.settings.court_set(spec.k, want);
            self.settings_applied(before);
            let new = self.settings.get(spec.k);
            println!(
                "play: court: {who} set {} {old} → {new} at the court house ({title})",
                spec.key
            );
            self.court_keep(c);
            format!(
                "{who} set {} to {} at the court house",
                spec.label,
                shown(spec, new)
            )
        } else if let Some(t) = ask.night {
            if group != "World" {
                return Err("The night's clock is set at THE WORLD's kiosk.");
            }
            if !t.is_finite() {
                return Err("Not a number this rule takes.");
            }
            let old = self.settings.moon as f32;
            self.settings.moon = t.clamp(0.0, 1.0);
            self.settings.sky_due = true;
            let new = self.settings.moon as f32;
            println!(
                "play: court: {who} set the night's clock {old:.3} → {new:.3} at the court house ({title})"
            );
            let c = keep("night", old, new);
            self.court_keep(c);
            format!("{who} set the night's clock at the court house")
        } else if lot {
            if group != "Vehicles" {
                return Err("The lot's cars are made fresh at VEHICLES' kiosk.");
            }
            // (only the bays whose own car still stands in them: none someone drove off)
            let (fresh, _) = self.fresh_lot_of(true);
            println!(
                "play: court: {who} made {fresh} of the lot's cars fresh at the court house ({title})"
            );
            let c = keep("respawn-lot", 0.0, fresh as f32);
            self.court_keep(c);
            format!("{who} made the dealership's cars fresh at the court house")
        } else {
            return Err("Nothing to change.");
        };
        self.event("rule", at, json!({"by": id, "text": text}));
        Ok(text)
    }

    /// The changes remembered, newest first, for the lab's settings page: when (seconds ago), by
    /// whom, from the public site or not, which setting, from what to what; and whether the kiosks
    /// are closed, and by the server's environment.
    pub(crate) fn court_changes(&self) -> Value {
        let rows: Vec<Value> = self
            .court_log
            .iter()
            .rev()
            .map(|c| {
                json!({
                    "ago": (self.tick.saturating_sub(c.tick) as f32 * DT).round(),
                    "who": c.who, "public": c.public, "key": c.key, "old": c.old, "new": c.new,
                })
            })
            .collect();
        json!({"changes": rows, "closed": !self.court_may(), "closed_by_env": self.court_closed})
    }

    /// The owner's undo, from the lab's settings page (its gate): every setting a kiosk changed
    /// goes back to the owner's (the kiosks' layer taken away); the night's clock and the lot are
    /// left. What was said.
    pub(crate) fn court_undo(&mut self) -> String {
        let n = settings::SPECS
            .iter()
            .filter(|s| self.settings.court_has(s.k))
            .count();
        let before = self.settings.v;
        self.settings.court_clear();
        self.settings_applied(before);
        self.court_log.clear();
        println!("play: court: the owner undid the court house's changes ({n} settings back)");
        format!("{n} settings changed at the court house put back as they were")
    }
}

/// A setting's value as a person reads it: on or off, or the number to its step and its unit.
fn shown(spec: &settings::Spec, v: f32) -> String {
    match spec.kind {
        settings::Kind::Bool => if v >= 0.5 { "on" } else { "off" }.into(),
        _ => {
            let places = if spec.step >= 1.0 {
                0
            } else {
                (-spec.step.log10() - 1e-6).ceil().clamp(0.0, 4.0) as usize
            };
            let n = format!("{v:.places$}");
            if spec.unit.is_empty() {
                n
            } else {
                format!("{n} {}", spec.unit)
            }
        }
    }
}
