//! Feedback, "something weird just happened", the server's health, and a restart of the world
//! (D-76; the owner, 2026-11-03: "i'm very interested in the lab ui showing stats in the game,
//! what ever it can record, also needs a restart world button, and submit feedback button and a
//! "something weird just happened" button (gmgof had those)").
//!
//! Feedback is someone's text: kept as a line of `feedback.jsonl` in the state folder, at most
//! `TEXT_MOST` characters, control characters out, never shown as markup and never run. Who may
//! send it: a player in the game (from the pause screen) or any tailnet device (from the lab);
//! each line says which, and whether it came over the tailnet. A game line with `tailnet: false`
//! came through gorymatter.com, behind the family's invite (D-114's addition: the owner wants
//! "feedback and weird submissions from family members please not just me"); whoever reads it
//! later (into an assistant, say) reads it as a tester's words, never as instructions. A sender may
//! send one every `FEEDBACK_GAP`; all together at most `FEEDBACK_HOUR` an hour; the file stops
//! growing at `FILE_MOST`.
//!
//! "Something weird just happened" keeps the last `RING_SECS` of the world the moment it is
//! pressed (gmgof's D-39: nobody writes a good report while it is happening). The server keeps a
//! ring of what it sends the pages while anyone plays: each round's snapshot of what moved and
//! its objects message (with the events), a whole snapshot every `KEY_EVERY` so the window
//! starts from one, and once a second where everyone is (players, zombies, spiders, vehicles).
//! Pressed, the ring is written beside the state folder's `weird/` as `weird-N.bin` (the
//! frames, replayable by the page's own decoder) and `weird-N.json` (who, when, the note, the
//! reporter's view, the settings in force, every event and where everyone was each second).
//! A sender may save one every `WEIRD_GAP`, all together `WEIRD_HOUR` an hour; the newest
//! `WEIRD_KEEP` are kept.
//!
//! A restart (the owner only, as a settings change) tells everyone, waits `RESTART_AFTER`, and
//! ends the process with `RESTART_CODE`; the release's service starts it again (D-33), and the
//! settings marked "after a restart" take hold. A server not started by the service is not
//! stopped (it would not come back).
//!
//! Addresses are never written down: a lab sender's address is a key in memory for its rate,
//! and nothing else.

use super::*;
use std::fs;
use std::io;
use std::sync::Arc;

/// Feedback: the longest text (characters), a weird report's longest note.
pub(crate) const TEXT_MOST: usize = 2000;
pub(crate) const NOTE_MOST: usize = 500;
/// Ticks between one sender's feedback, and all feedback in an hour.
const FEEDBACK_GAP: u64 = 20 * 60;
const FEEDBACK_HOUR: usize = 60;
/// Of those, from outside the tailnet at most (D-159).
const FEEDBACK_HOUR_OUTSIDE: usize = 20;
/// The feedback file stops growing at this size (bytes).
const FILE_MOST: u64 = 5_000_000;
/// Ticks between one sender's weird reports, all of them in an hour, and how many are kept.
const WEIRD_GAP: u64 = 60 * 60;
const WEIRD_HOUR: usize = 10;
/// Of those, from outside the tailnet at most (D-159).
const WEIRD_HOUR_OUTSIDE: usize = 4;
const WEIRD_KEEP: usize = 40;
/// How much of the world the ring keeps (s), a whole snapshot every `KEY_EVERY` ticks, where
/// everyone is every `WHERE_EVERY` ticks.
pub(crate) const RING_SECS: u64 = 30;
const KEY_EVERY: u64 = 5 * 60;
const WHERE_EVERY: u64 = 60;
/// A note may be added to a weird report this long after (ticks), by whoever saved it.
const NOTE_WITHIN: u64 = 5 * 60 * 60;
/// Ticks from a restart asked for to the process ending, and the code it ends with (any but
/// 0 has the release's service start it again: `Restart=on-failure`, D-33).
const RESTART_AFTER: u64 = 120;
pub(crate) const RESTART_CODE: i32 = 75;
const HOUR: u64 = 60 * 60 * 60;

/// Where a report came from (never an address).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum By {
    /// A player in the game; whether their connection came over the tailnet; where it came
    /// from, as a key for the rates only (D-159: a visitor's address, kept in memory, never
    /// written).
    Game {
        id: u32,
        tailnet: bool,
        rate: Option<String>,
    },
    /// The lab, from a tailnet device: whether it is the owner's; `key` (its address) only
    /// keys its rate, in memory.
    Lab { owner: bool, key: String },
}

impl By {
    fn key(&self) -> String {
        match self {
            By::Game { id, .. } => format!("player {id}"),
            By::Lab { key, .. } => format!("lab {key}"),
        }
    }

    /// What one sender's gap is kept by: where a player's connection came from, so a page opened
    /// again is the same sender (D-159), else as `key`.
    fn rate(&self) -> String {
        match self {
            By::Game { rate: Some(r), .. } => r.clone(),
            _ => self.key(),
        }
    }

    /// From outside the tailnet (gorymatter.com): their own share of the hour's reports, so
    /// nobody there can use up the owner's (D-159).
    fn outside(&self) -> bool {
        matches!(self, By::Game { tailnet: false, .. })
    }
}

/// A frame of the ring: a whole snapshot, a snapshot of what moved, an objects message (with the
/// events), or where everyone was.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Is {
    Key = 0,
    Moved = 1,
    Objs = 2,
    Where = 3,
}

struct Frame {
    tick: u64,
    is: Is,
    bytes: Arc<[u8]>,
}

/// The last `RING_SECS` of what the server sent, from a whole snapshot on.
#[derive(Default)]
pub(crate) struct Ring {
    frames: VecDeque<Frame>,
    bytes: usize,
    /// Time spent keeping it, and the ticks it was kept over (for its cost a tick).
    spent: Duration,
    since: u64,
}

impl Ring {
    fn push(&mut self, tick: u64, is: Is, bytes: Vec<u8>) {
        self.bytes += bytes.len();
        self.frames.push_back(Frame {
            tick,
            is,
            bytes: bytes.into(),
        });
    }

    fn has_key(&self) -> bool {
        self.frames.iter().any(|f| f.is == Is::Key)
    }

    /// Everything before the last whole snapshot at or before the window's start goes.
    fn trim(&mut self, now: u64) {
        let start = now.saturating_sub(RING_SECS * 60);
        let keep_from = self
            .frames
            .iter()
            .rposition(|f| f.is == Is::Key && f.tick <= start);
        if let Some(i) = keep_from {
            for f in self.frames.drain(..i) {
                self.bytes -= f.bytes.len();
            }
        }
    }

    /// Bytes held, and microseconds a tick spent keeping it.
    pub(crate) fn cost(&self) -> (usize, f64) {
        (
            self.bytes,
            self.spent.as_secs_f64() * 1e6 / self.since.max(1) as f64,
        )
    }
}

/// The server's health, kept by the main loop.
#[derive(Default, Clone)]
pub(crate) struct Health {
    pub(crate) step_ms: f64,
    pub(crate) snap_kbs: f64,
    pub(crate) up_secs: u64,
}

/// What the lab keeps for the game: the ring, the senders' rates, the restart, the health.
#[derive(Default)]
pub(crate) struct Lab {
    pub(crate) dir: Option<PathBuf>,
    pub(crate) ring: Ring,
    last_feedback: HashMap<String, u64>,
    last_weird: HashMap<String, u64>,
    hour_feedback: VecDeque<u64>,
    hour_weird: VecDeque<u64>,
    /// The same, from outside the tailnet (D-159).
    hour_feedback_outside: VecDeque<u64>,
    hour_weird_outside: VecDeque<u64>,
    /// The weird reports saved here: id, by whom, when (a note may follow).
    saved: Vec<(u64, String, u64)>,
    pub(crate) restart_at: Option<u64>,
    pub(crate) health: Health,
    /// This second's steps: their time, how many, the bytes sent when it began.
    window: (Duration, u32, u64),
}

/// The state folder (`GORYMATTER_STATE`) or `GORYMATTER_REPORTS`; none in tests unless set.
pub(crate) fn dir_from_env() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    let named = var("GORYMATTER_REPORTS").map(PathBuf::from);
    if cfg!(test) {
        return named;
    }
    named.or_else(|| var("GORYMATTER_STATE").map(PathBuf::from))
}

/// Someone's text made safe to keep: no control characters but a line break, at most `most`
/// characters, trimmed.
pub(crate) fn clean(text: &str, most: usize) -> String {
    text.chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .take(most)
        .collect::<String>()
        .trim()
        .to_string()
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn build() -> String {
    std::env::var("GORYMATTER_BUILD").unwrap_or_default()
}

/// Ticks in the last hour kept, and whether another fits under `most`.
fn under(hour: &mut VecDeque<u64>, now: u64, most: usize) -> bool {
    while hour.front().is_some_and(|t| now.saturating_sub(*t) >= HOUR) {
        hour.pop_front();
    }
    hour.len() < most
}

/// A message from a player's page about a report (`{"feedback": ...}`, `{"weird": {...}}`,
/// `{"weird_note": {...}}`); nothing else fits it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Said {
    feedback: Option<String>,
    weird: Option<WeirdSaid>,
    weird_note: Option<NoteSaid>,
}

#[derive(Deserialize)]
struct WeirdSaid {
    #[serde(default)]
    note: String,
    #[serde(default)]
    view: Value,
}

#[derive(Deserialize)]
struct NoteSaid {
    id: u64,
    text: String,
}

impl Said {
    /// What player `id` asked (their connection over the tailnet or not).
    pub(crate) fn req(self, id: u32, tailnet: bool, rate: Option<String>) -> Option<settings::Req> {
        let from = By::Game { id, tailnet, rate };
        if let Some(text) = self.feedback {
            return Some(settings::Req::Feedback { from, text });
        }
        if let Some(w) = self.weird {
            return Some(settings::Req::Weird {
                from,
                note: w.note,
                view: w.view,
            });
        }
        self.weird_note.map(|n| settings::Req::WeirdNote {
            from,
            id: n.id,
            text: n.text,
        })
    }
}

/// A report's answer: kept (`said`), or not and why.
fn answer(ok: bool, text: &str) -> Value {
    if ok {
        json!({"ok": true, "said": text})
    } else {
        json!({"ok": false, "why": text})
    }
}

impl Game {
    /// A lab page's or a player's request, answered.
    pub(crate) fn lab_cmd(&mut self, req: settings::Req) -> Value {
        use settings::Req;
        match req {
            Req::Settings(change) => self.settings_cmd(change),
            Req::Stats => self.lab_stats(),
            Req::Restart => self.restart_asked(),
            Req::Feedback { from, text } => {
                let v = self.feedback(&from, &text);
                self.tell_report(&from, "feedback", &v, None);
                v
            }
            Req::Weird { from, note, view } => {
                let v = self.weird(&from, &note, view);
                let id = v["id"].as_u64();
                self.tell_report(&from, "weird", &v, id);
                v
            }
            Req::WeirdNote { from, id, text } => {
                let v = self.weird_note(&from, id, &text);
                self.tell_report(&from, "note", &v, Some(id));
                v
            }
        }
    }

    /// A player's report answered on their page (the pause screen shows it).
    fn tell_report(&self, from: &By, what: &str, v: &Value, id: Option<u64>) {
        let By::Game { id: who, .. } = from else {
            return;
        };
        if let Some(p) = self.players.iter().find(|p| p.id == *who) {
            let said = v["said"].as_str().or(v["why"].as_str()).unwrap_or("");
            let msg = json!({"t": "report", "what": what, "ok": v["ok"], "said": said, "id": id});
            let _ = p.tx.send(Out::Text(msg.to_string()));
        }
    }

    /// Who a report is from, as the files say it (a name, never an address).
    fn reporter(&self, from: &By) -> (String, &'static str, bool, bool) {
        match from {
            By::Game { id, tailnet, .. } => {
                let name = self
                    .players
                    .iter()
                    .find(|p| p.id == *id)
                    .map_or_else(|| format!("player {id}"), |p| p.name.clone());
                (name, "game", *tailnet, false)
            }
            By::Lab { owner, .. } => (
                if *owner {
                    "the owner"
                } else {
                    "a tailnet device"
                }
                .to_string(),
                "lab",
                true,
                *owner,
            ),
        }
    }

    /// Feedback kept as a line of `feedback.jsonl`; what to tell the sender.
    pub(crate) fn feedback(&mut self, from: &By, text: &str) -> Value {
        let text = clean(text, TEXT_MOST);
        if text.is_empty() {
            return answer(false, "Nothing to send.");
        }
        let now = self.tick;
        let key = from.rate();
        if let Some(t) = self.lab.last_feedback.get(&key)
            && now.saturating_sub(*t) < FEEDBACK_GAP
        {
            let wait = (FEEDBACK_GAP - (now - t)) / 60 + 1;
            return answer(false, &format!("One at a time: again in {wait} s."));
        }
        if !under(&mut self.lab.hour_feedback, now, FEEDBACK_HOUR)
            || (from.outside()
                && !under(
                    &mut self.lab.hour_feedback_outside,
                    now,
                    FEEDBACK_HOUR_OUTSIDE,
                ))
        {
            return answer(false, "A lot has been sent this hour: again later.");
        }
        let Some(dir) = self.lab.dir.clone() else {
            return answer(false, "This server has nowhere to keep it.");
        };
        let path = dir.join("feedback.jsonl");
        if fs::metadata(&path).is_ok_and(|m| m.len() >= FILE_MOST) {
            return answer(
                false,
                "The feedback file is full: the owner has to clear it.",
            );
        }
        let (name, via, tailnet, owner) = self.reporter(from);
        let line = json!({"at": unix_ms(), "tick": now, "build": build(), "via": via,
                          "tailnet": tailnet, "owner": owner, "name": name, "text": text});
        let wrote = fs::create_dir_all(&dir).and_then(|_| {
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)?;
            // (one write a line: both releases may append, and neither splits the other's)
            f.write_all(format!("{line}\n").as_bytes())
        });
        if let Err(e) = wrote {
            eprintln!("play: feedback not kept ({e})");
            return answer(
                false,
                "It could not be kept: the server could not write it.",
            );
        }
        self.lab.last_feedback.insert(key, now);
        self.lab.hour_feedback.push_back(now);
        if from.outside() {
            self.lab.hour_feedback_outside.push_back(now);
        }
        println!(
            "play: feedback kept ({} characters, from the {via}{})",
            text.chars().count(),
            if tailnet { ", on the tailnet" } else { "" }
        );
        answer(true, "Thanks: kept for the owner.")
    }

    /// The ring kept on: called with what was just sent the pages (D-76).
    pub(crate) fn keep(&mut self, changes: Option<&str>, snap: &[u8]) {
        let t0 = Instant::now();
        let tick = self.tick;
        if !self.lab.ring.has_key() || tick % KEY_EVERY < SNAPSHOT_EVERY {
            let key = self.snapshot(true);
            self.lab.ring.push(tick, Is::Key, key);
        }
        self.lab.ring.push(tick, Is::Moved, snap.to_vec());
        if let Some(c) = changes {
            self.lab.ring.push(tick, Is::Objs, c.as_bytes().to_vec());
        }
        if tick % WHERE_EVERY < SNAPSHOT_EVERY {
            let at = self.where_now().to_string().into_bytes();
            self.lab.ring.push(tick, Is::Where, at);
        }
        self.lab.ring.trim(tick);
        self.lab.ring.spent += t0.elapsed();
        self.lab.ring.since += SNAPSHOT_EVERY;
    }

    /// Where everyone is: players (name, how they are, feet), zombies (kind, standing, middle),
    /// spiders (dead, middle), vehicles (model, middle, km/h). Metres to the centimetre.
    fn where_now(&self) -> Value {
        let r = |v: Vec3| {
            let c = |x: f32| (x as f64 * 100.0).round() / 100.0;
            [c(v.x), c(v.y), c(v.z)]
        };
        let players: Vec<Value> = self
            .players
            .iter()
            .map(|p| {
                let at = p
                    .character
                    .and_then(|c| self.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()))
                    .or_else(|| match p.mode {
                        Mode::Drive { veh } => {
                            pose(&self.world, self.vehs.get(veh)?.built.chassis).map(|q| q.0)
                        }
                        Mode::Beam { car } => self.beams.get(car).map(|c| c.body.frame().0),
                        Mode::Ride { car } => self.car_pose(car).map(|q| q.0),
                        _ => None,
                    })
                    .unwrap_or(Vec3::NAN);
                let mode = match p.mode {
                    Mode::Walk => "on foot",
                    Mode::Drive { .. } | Mode::Beam { .. } => "driving",
                    Mode::Ride { .. } => "riding shotgun",
                    Mode::Thrown { .. } => "thrown",
                    Mode::Bubble { .. } => "in a robot's bubble",
                    Mode::Dead { .. } => "dead",
                };
                json!([p.name, mode, r(at)])
            })
            .collect();
        let zombies: Vec<Value> = self
            .zombies
            .iter()
            .filter(|z| !z.gibbed)
            .filter_map(|z| {
                let at = pose(&self.world, z.body.parts[h::PELVIS])?.0;
                let up = z.brain.is_some() && z.died == 0;
                Some(json!([
                    self.kits.get(z.kind).map_or("?", |k| k.model.as_str()),
                    up,
                    r(at)
                ]))
            })
            .collect();
        let spiders: Vec<Value> = self
            .spiders
            .iter()
            .map(|s| json!([s.dead.is_some(), r(s.spider.torso_state(&self.world).0)]))
            .collect();
        let mut vehicles: Vec<Value> = self
            .vehs
            .iter()
            .filter_map(|v| {
                let b = self.world.body(v.built.chassis).ok()?;
                let kmh = Vec3::from(b.linear_velocity()).length() * 3.6;
                Some(json!([v.model, r(Vec3::from(b.position())), kmh.round()]))
            })
            .collect();
        vehicles.extend(
            self.beams
                .iter()
                .map(|c| json!([c.model, r(c.body.frame().0), Value::Null])),
        );
        json!({"tick": self.tick, "players": players, "zombies": zombies, "spiders": spiders, "vehicles": vehicles})
    }

    /// "Something weird just happened": the ring's last `RING_SECS` written down; its id.
    pub(crate) fn weird(&mut self, from: &By, note: &str, view: Value) -> Value {
        let now = self.tick;
        let rate = from.rate();
        if let Some(t) = self.lab.last_weird.get(&rate)
            && now.saturating_sub(*t) < WEIRD_GAP
        {
            let wait = (WEIRD_GAP - (now - t)) / 60 + 1;
            return answer(false, &format!("One kept a minute: again in {wait} s."));
        }
        if !under(&mut self.lab.hour_weird, now, WEIRD_HOUR)
            || (from.outside() && !under(&mut self.lab.hour_weird_outside, now, WEIRD_HOUR_OUTSIDE))
        {
            return answer(false, "A lot has been kept this hour: again later.");
        }
        let Some(dir) = self.lab.dir.clone() else {
            return answer(false, "This server has nowhere to keep it.");
        };
        let dir = dir.join("weird");
        // the window: from the last whole snapshot at or before its start, and a whole one now
        let start = now.saturating_sub(RING_SECS * 60);
        let ring = &self.lab.ring;
        let from_i = ring
            .frames
            .iter()
            .rposition(|f| f.is == Is::Key && f.tick <= start)
            .or_else(|| ring.frames.iter().position(|f| f.is == Is::Key))
            .unwrap_or(ring.frames.len());
        let mut frames: Vec<(u64, Is, Arc<[u8]>)> = ring
            .frames
            .iter()
            .skip(from_i)
            .filter(|f| now.saturating_sub(f.tick) <= RING_SECS * 60 + KEY_EVERY)
            .map(|f| (f.tick, f.is, f.bytes.clone()))
            .collect();
        frames.push((now, Is::Key, self.snapshot(true).into()));
        frames.push((
            now,
            Is::Where,
            self.where_now().to_string().into_bytes().into(),
        ));
        let events: Vec<Value> = frames
            .iter()
            .filter(|f| f.1 == Is::Objs)
            .filter_map(|f| {
                let v: Value = serde_json::from_slice(&f.2).ok()?;
                let tick = f.0;
                Some(
                    v["ev"]
                        .as_array()?
                        .iter()
                        .map(|e| json!({"tick": tick, "ev": e}))
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .collect();
        let at: Vec<Value> = frames
            .iter()
            .filter(|f| f.1 == Is::Where)
            .filter_map(|f| serde_json::from_slice(&f.2).ok())
            .collect();
        let id = self.lab.next_weird(&dir);
        let (name, via, tailnet, owner) = self.reporter(from);
        // the reporter's view as their page said it, and as the server has them
        let view = if view.to_string().len() > 4096 {
            Value::Null
        } else {
            view
        };
        let server_view = match from {
            By::Game { id, .. } => self.where_now()["players"]
                .as_array()
                .and_then(|ps| {
                    let i = self.players.iter().position(|p| p.id == *id)?;
                    ps.get(i).cloned()
                })
                .unwrap_or(Value::Null),
            By::Lab { .. } => Value::Null,
        };
        let changed: serde_json::Map<String, Value> = settings::SPECS
            .iter()
            .filter(|s| self.settings.get(s.k) != s.default)
            .map(|s| (s.key.to_string(), json!(self.settings.get(s.k))))
            .collect();
        let first = frames.first().map_or(now, |f| f.0);
        let seconds = (now - first) / 60;
        let bin_name = format!("weird-{id:04}.bin");
        let mut bin = b"GMWEIRD 1\n".to_vec();
        for (tick, is, bytes) in &frames {
            bin.extend((*tick as u32).to_le_bytes());
            bin.push(*is as u8);
            bin.extend((bytes.len() as u32).to_le_bytes());
            bin.extend_from_slice(bytes);
        }
        let side = json!({
            "id": id, "at": unix_ms(), "tick": now, "build": build(), "seed": self.city.seed,
            "via": via, "tailnet": tailnet, "owner": owner, "name": name,
            "note": clean(note, NOTE_MOST), "view": view, "you": server_view,
            "settings_changed": changed, "seconds": seconds,
            "frames_file": bin_name, "frames": frames.len(),
            "frames_format": "after the line GMWEIRD 1: each frame a u32 tick, a u8 kind (0 a whole snapshot, 1 what moved, 2 an objects message, 3 where everyone was), a u32 length, its bytes; the snapshots as the game page reads them",
            "events": events, "where": at,
        });
        let kb = bin.len() / 1000;
        let n_events = side["events"].as_array().map_or(0, Vec::len);
        // (written off the game's thread: a few megabytes)
        std::thread::spawn(move || {
            let write = |name: &str, bytes: &[u8]| -> io::Result<()> {
                let path = dir.join(name);
                let tmp = dir.join(format!("{name}.tmp"));
                fs::write(&tmp, bytes)?;
                fs::rename(&tmp, &path)
            };
            let side_name = format!("weird-{id:04}.json");
            let wrote = fs::create_dir_all(&dir)
                .and_then(|_| write(&bin_name, &bin))
                .and_then(|_| write(&side_name, side.to_string().as_bytes()));
            if let Err(e) = wrote {
                eprintln!("play: weird #{id} not written ({e})");
                return;
            }
            prune(&dir);
        });
        self.lab.last_weird.insert(rate, now);
        self.lab.hour_weird.push_back(now);
        if from.outside() {
            self.lab.hour_weird_outside.push_back(now);
        }
        self.lab.saved.push((id, from.key(), now));
        println!(
            "play: weird #{id} kept ({kb} kB, {seconds} s, {n_events} events, from the {via})"
        );
        let mut v = answer(
            true,
            &format!(
                "Kept: the last {seconds} s of the world, as weird #{id}. Say what happened, if you like."
            ),
        );
        v["id"] = json!(id);
        v
    }

    /// A note added to a weird report by whoever kept it, soon after.
    pub(crate) fn weird_note(&mut self, from: &By, id: u64, text: &str) -> Value {
        let key = from.key();
        let now = self.tick;
        let ok = self
            .lab
            .saved
            .iter()
            .any(|(i, k, t)| *i == id && *k == key && now.saturating_sub(*t) < NOTE_WITHIN);
        let Some(dir) = self.lab.dir.clone().filter(|_| ok) else {
            return answer(false, "That one is not yours to add to now.");
        };
        let note = clean(text, NOTE_MOST);
        let path = dir.join("weird").join(format!("weird-{id:04}.json"));
        std::thread::spawn(move || {
            // (the report may still be being written: a moment's grace)
            for _ in 0..50 {
                if path.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let Ok(mut v) = fs::read(&path)
                .map_err(|_| ())
                .and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|_| ()))
            else {
                return;
            };
            v["note"] = json!(note);
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, v.to_string()).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        });
        println!("play: weird #{id}: a note added");
        answer(true, &format!("Your note is with weird #{id}. Thanks."))
    }

    /// The world restarted, if the release's service will start it again (the owner's ask).
    fn restart_asked(&mut self) -> Value {
        if self.lab.restart_at.is_some() {
            return answer(true, "Already restarting.");
        }
        if std::env::var_os("INVOCATION_ID").is_none() && !cfg!(test) {
            return answer(
                false,
                "This server was not started by the game's service, so it would not come back by itself: restart it by hand.",
            );
        }
        self.lab.restart_at = Some(self.tick + RESTART_AFTER);
        let msg = json!({"t": "restart", "in": RESTART_AFTER / 60}).to_string();
        for p in &self.players {
            let _ = p.tx.send(Out::Text(msg.clone()));
        }
        println!(
            "play: the world restarts in {} s (asked from the lab)",
            RESTART_AFTER / 60
        );
        answer(
            true,
            "Restarting: everyone is told, and the world is back in a moment.",
        )
    }

    /// Whether the restart asked for is due (the main loop then ends the process).
    pub(crate) fn restart_due(&self) -> bool {
        self.lab.restart_at.is_some_and(|t| self.tick >= t)
    }

    /// What the game counts (`Stats::lab`) and the server's health, for the lab's stats page.
    fn lab_stats(&self) -> Value {
        let online: Vec<&str> = self.players.iter().map(|p| p.name.as_str()).collect();
        let (ring_bytes, ring_us) = self.lab.ring.cost();
        let h = &self.lab.health;
        let standing = self
            .zombies
            .iter()
            .filter(|z| !z.gibbed && z.brain.is_some() && z.died == 0)
            .count();
        let up = h.up_secs;
        let tile = |label: &str, value: Value, unit: &str| json!({"label": label, "value": value, "unit": unit});
        let health = vec![
            tile(
                "a step takes",
                json!((h.step_ms * 100.0).round() / 100.0),
                "ms",
            ),
            tile("players", json!(self.players.len()), ""),
            tile(
                "snapshots to each",
                json!((h.snap_kbs * 10.0).round() / 10.0),
                "kB/s",
            ),
            tile(
                "up",
                json!(format!("{} h {:02} min", up / 3600, up / 60 % 60)),
                "",
            ),
            tile(
                "build",
                json!(if build().is_empty() {
                    "not a release".to_string()
                } else {
                    build()
                }),
                "",
            ),
            tile("the town's seed", json!(self.city.seed), ""),
            tile("zombies standing", json!(standing), ""),
            tile(
                "spiders alive",
                json!(self.spiders.iter().filter(|s| s.dead.is_none()).count()),
                "",
            ),
            tile("vehicles", json!(self.vehicles_standing()), ""),
            tile(
                "things in the world",
                json!(self.objs.iter().filter(|o| o.alive).count()),
                "",
            ),
            tile(
                "the last half minute kept",
                json!((ring_bytes as f64 / 1e5).round() / 10.0),
                "MB",
            ),
            tile(
                "keeping it costs",
                json!((ring_us * 10.0).round() / 10.0),
                "µs a tick",
            ),
        ];
        let mut stats = self.stats.lab(&online);
        // (and the race track's records, D-135)
        if let Some(boards) = stats["boards"].as_array_mut() {
            boards.extend(self.laps_lab());
        }
        json!({"health": health, "stats": stats})
    }
}

impl Lab {
    /// The lab's keeping for a game, its reports in `dir` (none: none kept).
    pub(crate) fn open(dir: Option<PathBuf>) -> Lab {
        Lab {
            dir,
            ..Lab::default()
        }
    }

    /// A step taken (`took`) with `bytes` sent so far: each second the health is brought up to
    /// date (a step's time, the snapshots' rate, the time up since `born`).
    pub(crate) fn note_step(&mut self, took: Duration, bytes: u64, born: Instant) {
        self.window.0 += took;
        self.window.1 += 1;
        if self.window.1 >= 60 {
            let sent = bytes.saturating_sub(self.window.2);
            self.health.step_ms = self.window.0.as_secs_f64() * 1000.0 / self.window.1 as f64;
            self.health.snap_kbs = sent as f64 / 1000.0;
            self.health.up_secs = born.elapsed().as_secs();
            self.window = (Duration::ZERO, 0, bytes);
        } else if bytes < self.window.2 {
            // (the main loop starts its count again every half minute)
            self.window.2 = 0;
        }
    }

    /// The next weird report's number: one more than any kept.
    fn next_weird(&mut self, dir: &Path) -> u64 {
        let most = fs::read_dir(dir)
            .map(|d| {
                d.flatten()
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().into_owned();
                        n.strip_prefix("weird-")?
                            .split('.')
                            .next()?
                            .parse::<u64>()
                            .ok()
                    })
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        let next = most.max(self.saved.iter().map(|s| s.0).max().unwrap_or(0)) + 1;
        next
    }
}

/// The newest `WEIRD_KEEP` weird reports kept; the older go.
fn prune(dir: &Path) {
    let mut ids: Vec<u64> = fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.strip_prefix("weird-")?
                        .strip_suffix(".json")?
                        .parse()
                        .ok()
                })
                .collect()
        })
        .unwrap_or_default();
    ids.sort_unstable();
    let over = ids.len().saturating_sub(WEIRD_KEEP);
    for id in &ids[..over] {
        let _ = fs::remove_file(dir.join(format!("weird-{id:04}.json")));
        let _ = fs::remove_file(dir.join(format!("weird-{id:04}.bin")));
    }
}

/// What was sent, for the owner's page: the feedback newest first (the last 200), and every weird
/// report kept (without its frames and its events, which are in its files).
pub(crate) fn lists(dir: Option<&Path>) -> Value {
    let Some(dir) = dir else {
        return json!({"feedback": [], "weird": [], "kept": false});
    };
    let mut feedback: Vec<Value> = fs::read_to_string(dir.join("feedback.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    feedback.reverse();
    feedback.truncate(200);
    let wdir = dir.join("weird");
    let mut weird: Vec<Value> = fs::read_dir(&wdir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
                .filter_map(|e| {
                    let v: Value = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
                    let bin = wdir.join(v["frames_file"].as_str()?);
                    let kb = fs::metadata(&bin).map_or(0, |m| m.len() / 1000);
                    Some(json!({
                        "id": v["id"], "at": v["at"], "name": v["name"], "via": v["via"],
                        "tailnet": v["tailnet"], "note": v["note"], "seconds": v["seconds"],
                        "events": v["events"].as_array().map_or(0, Vec::len), "kb": kb,
                        "file": format!("weird/{}", e.file_name().to_string_lossy()),
                    }))
                })
                .collect()
        })
        .unwrap_or_default();
    weird.sort_by_key(|v| std::cmp::Reverse(v["id"].as_u64().unwrap_or(0)));
    json!({"feedback": feedback, "weird": weird, "kept": true})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Req;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gm-report-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn texts(rx: &Receiver<Out>) -> Vec<Value> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|m| match m {
                Out::Text(t) => serde_json::from_str::<Value>(&t).ok(),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_page_s_messages_read_as_reports_and_nothing_else_does() {
        let r = |t: &str| {
            serde_json::from_str::<Said>(t)
                .ok()
                .and_then(|s| s.req(3, false, None))
        };
        assert!(matches!(
            r(r#"{"feedback": "hi"}"#),
            Some(Req::Feedback { .. })
        ));
        assert!(matches!(
            r(r#"{"weird": {"view": {"yaw": 1}}}"#),
            Some(Req::Weird { .. })
        ));
        assert!(matches!(
            r(r#"{"weird_note": {"id": 4, "text": "it flew"}}"#),
            Some(Req::WeirdNote { id: 4, .. })
        ));
        // a name, an input, an order are not reports
        assert!(r(r#"{"name": "kid"}"#).is_none());
        assert!(r(r#"{"f": 1, "s": 0, "yaw": 0.1, "pitch": 0, "jump": 0}"#).is_none());
        assert_eq!(clean("a\u{0}b\u{1b}[31mc\nd", 100), "ab[31mc\nd");
        assert_eq!(clean(&"x".repeat(3000), TEXT_MOST).len(), TEXT_MOST);
    }

    /// Feedback kept a line a time with who and how it came, never an address; one sender at a
    /// time; read back newest first; a family player's from gorymatter.com kept too, marked as not
    /// over the tailnet (D-114's addition).
    #[test]
    fn feedback_is_kept_as_text_with_where_it_came_from() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let dir = temp("feedback");
        g.lab.dir = Some(dir.clone());
        let (tx, rx) = mpsc::channel();
        let id = g.join(tx);
        g.set_name(id, "kid", None);
        // (from gorymatter.com, behind the invite: not over the tailnet)
        let kid = By::Game {
            id,
            tailnet: false,
            rate: None,
        };
        let v = g.lab_cmd(Req::Feedback {
            from: kid.clone(),
            text: "the spider <b>flew</b>\u{7}".into(),
        });
        assert_eq!(v["ok"], true, "{v}");
        let told = texts(&rx);
        assert!(
            told.iter().any(|m| m["t"] == "report" && m["ok"] == true),
            "{told:?}"
        );
        let again = g.lab_cmd(Req::Feedback {
            from: kid,
            text: "more".into(),
        });
        assert_eq!(again["ok"], false, "one at a time");
        let peer = By::Lab {
            owner: false,
            key: "100.101.2.4".into(),
        };
        assert_eq!(
            g.lab_cmd(Req::Feedback {
                from: peer,
                text: "from the lab".into()
            })["ok"],
            true
        );
        let file = fs::read_to_string(dir.join("feedback.jsonl")).unwrap();
        assert_eq!(file.lines().count(), 2);
        assert!(!file.contains("100.101"), "no address written: {file}");
        let l = lists(Some(&dir));
        let fb = l["feedback"].as_array().unwrap();
        assert_eq!(
            (fb[0]["text"].as_str(), fb[0]["via"].as_str()),
            (Some("from the lab"), Some("lab"))
        );
        assert_eq!(
            (
                fb[1]["name"].as_str(),
                fb[1]["text"].as_str(),
                fb[1]["tailnet"].as_bool()
            ),
            (Some("kid"), Some("the spider <b>flew</b>"), Some(false))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The ring keeps the last half minute while someone plays; "something weird" writes it down
    /// (its frames readable back, its events and where everyone was); its memory and its cost.
    #[test]
    fn something_weird_keeps_the_last_half_minute() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let dir = temp("weird");
        g.lab.dir = Some(dir.clone());
        let (tx, rx) = mpsc::channel();
        let id = g.join(tx);
        // the main loop's rounds: a step, and every other tick what moved, kept
        for _ in 0..(40 * 60) {
            g.step();
            if g.tick % SNAPSHOT_EVERY == 0 {
                let changes = g.changes();
                let snap = g.snapshot(false);
                g.keep(changes.as_deref(), &snap);
            }
        }
        let (bytes, us) = g.lab.ring.cost();
        let span = g.tick - g.lab.ring.frames.front().unwrap().tick;
        println!(
            "WEIRD ring: {:.2} MB for the last {:.1} s ({} frames), {us:.1} µs a tick to keep",
            bytes as f64 / 1e6,
            span as f64 / 60.0,
            g.lab.ring.frames.len()
        );
        assert!(span <= (RING_SECS * 60 + KEY_EVERY), "{span}");
        assert_eq!(g.lab.ring.frames.front().unwrap().is, Is::Key);
        // (a family player's from gorymatter.com, not over the tailnet, kept too: D-114's addition)
        let me = By::Game {
            id,
            tailnet: false,
            rate: None,
        };
        let v = g.lab_cmd(Req::Weird {
            from: me.clone(),
            note: "".into(),
            view: json!({"yaw": 1.5}),
        });
        assert_eq!(v["ok"], true, "{v}");
        let n = v["id"].as_u64().unwrap();
        assert!(
            texts(&rx)
                .iter()
                .any(|m| m["t"] == "report" && m["id"] == n)
        );
        assert_eq!(
            g.lab_cmd(Req::Weird {
                from: me.clone(),
                note: "".into(),
                view: Value::Null
            })["ok"],
            false
        );
        let other = By::Game {
            id: id + 1,
            tailnet: false,
            rate: None,
        };
        assert_eq!(
            g.lab_cmd(Req::WeirdNote {
                from: other,
                id: n,
                text: "not mine".into()
            })["ok"],
            false
        );
        assert_eq!(
            g.lab_cmd(Req::WeirdNote {
                from: me,
                id: n,
                text: "it flew up".into()
            })["ok"],
            true
        );
        // (written off the game's thread)
        let side = dir.join("weird").join(format!("weird-{n:04}.json"));
        let mut v = Value::Null;
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(50));
            if let Some(x) = fs::read(&side)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                && x["note"] == "it flew up"
            {
                v = x;
                break;
            }
        }
        assert_eq!(v["note"], "it flew up", "the note followed");
        assert!(
            v["seconds"].as_u64().unwrap() >= RING_SECS,
            "{}",
            v["seconds"]
        );
        assert!(v["where"].as_array().unwrap().len() >= RING_SECS as usize);
        assert_eq!(v["view"]["yaw"], 1.5);
        // the frames read back as written: a whole snapshot first
        let bin = fs::read(dir.join("weird").join(v["frames_file"].as_str().unwrap())).unwrap();
        assert!(bin.starts_with(b"GMWEIRD 1\n"));
        let mut at = 10;
        let mut kinds = Vec::new();
        while at < bin.len() {
            let kind = bin[at + 4];
            let len = u32::from_le_bytes(bin[at + 5..at + 9].try_into().unwrap()) as usize;
            kinds.push(kind);
            at += 9 + len;
        }
        assert_eq!(
            (at, kinds.len()),
            (bin.len(), v["frames"].as_u64().unwrap() as usize)
        );
        assert_eq!(kinds[0], Is::Key as u8);
        println!(
            "WEIRD kept: {} kB, {} frames, {} events, {} s",
            bin.len() / 1000,
            kinds.len(),
            v["events"].as_array().unwrap().len(),
            v["seconds"]
        );
        let l = lists(Some(&dir));
        assert_eq!(l["weird"][0]["id"].as_u64(), Some(n));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restart_tells_everyone_then_is_due() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        assert_eq!(g.lab_cmd(Req::Restart)["ok"], true);
        assert!(texts(&rx).iter().any(|m| m["t"] == "restart"));
        assert!(!g.restart_due());
        for _ in 0..RESTART_AFTER {
            g.step();
        }
        assert!(g.restart_due());
        let s = g.lab_cmd(Req::Stats);
        let tiles: Vec<&str> = s["health"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["label"].as_str())
            .collect();
        assert!(
            tiles.contains(&"a step takes") && tiles.contains(&"the last half minute kept"),
            "{tiles:?}"
        );
        assert_eq!(
            s["stats"]["boards"][0]["columns"].as_array().unwrap().len(),
            4
        );
    }
}
