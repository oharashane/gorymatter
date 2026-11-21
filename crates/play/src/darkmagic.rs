//! Dark magic (D-203): the third spell on 6. The owner, 2026-11-01 (D-23): "point at something
//! (a zombie), tell the agent what to do with it, and the spell comes out of the wand and makes it
//! happen"; D-127: "dark magic (an LLM pointed at a thing) edits files, not code"; 2026-11-21: "if
//! the spell cast has a target on screen then it only applies to what you are pointing at / but
//! some spells you can apply from anywhere and therefore apply to all instances, to the
//! definitions themselves", "we should have the ability for some changes to be permanent, but
//! perhaps only after a publish step, otherwise in game should be considered a sandbox", "anyone
//! can cast dark magic, not everyone can publish and make things permanent (only me)", "no speech
//! to text, text box is great".
//!
//! - **A cast** is a few `{field, value}` changes (`gmat::cast`: each field a number in a vehicle,
//!   thing or creature file, with its range) to one **target**: the thing the wand points at
//!   (`Scope::One`: a vehicle, a loose thing, a zombie; only the fields that change a thing already
//!   in the world), or with nothing pointed at, a **kind** (`Scope::Kind`: every police car, every
//!   city zombie, and every one made after; any field of its file).
//! - **Typed**: 6 to dark magic, the left button opens a text box on the page, Enter sends the words
//!   (`{"dark": {"words": ...}}`, its own bucket, D-159). The game finds what the wand points at
//!   then, packs a bundle (the words, the target's file and fields, or the kinds and their fields)
//!   and hands it to **the caster** (`Caster`: a small service beside the release, on loopback,
//!   `GORYMATTER_CASTER`), on a thread of its own: nothing waits in the step. An answer later than
//!   `ANSWER_TICKS` fizzles.
//! - **Untrusted answers**: whatever the caster says is data. `check` holds it to the target's own
//!   fields, at most `cast::CHANGES_MOST` of them, each value inside its range and within
//!   `cast::MOVE_MOST` of its file's (`cast::allowed`); anything else is refused with its reason.
//! - **Applied at the next tick** as a recorded command (D-14, D-159): kept in the cast layer with
//!   what each field was, written to the state folder's `casts.jsonl`, told to every page (a line,
//!   the spell's trail). The layer lasts until the server restarts. A field's value on a thing is
//!   the latest live cast's that reaches it, else its file's; a kind's casts are put on every one
//!   made after (`kind_file`, `thing_numbers`, `zombie_rates`).
//! - **Undo**: the caster types `/undo` in the box (their latest live cast) or `/undo N`; the owner
//!   lifts any from the settings page (owner only, D-75's gate). Undoing works out every value
//!   again from what is left.
//! - **Publish** (owner only, through the settings page's gate): the casts picked are written into
//!   their kinds' files on a new branch `publish/<date>-<n>` of the repo `GORYMATTER_PUBLISH_REPO`,
//!   off its master, by git's plumbing (no working tree touched, nothing pushed, master never
//!   moved): `publish_branch`. A cast at one thing publishes as the default for its kind.
//! - **Caps**: one cast in flight and one every `DARK_GAP` per caster, `LIVE_EACH` live casts each,
//!   `LIVE_MOST` in all; words at most `WORDS_MOST` characters.
//! - **The step**: nothing is looked at while no cast waits (`dark_tick` returns at once), and a
//!   spawn looks up its kind in an empty list.

use super::*;
use gmat::cast::{self, Field, Format};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender};

/// Dark magic's number in the spell list (`spells::SPELLS`, 1 the first).
pub(crate) const DARK: u8 = 3;
/// At most this many characters of words.
pub(crate) const WORDS_MOST: usize = 300;
/// A caster casts at most every this many ticks (5 s).
pub(crate) const DARK_GAP: u64 = 300;
/// An answer later than this many ticks after the words (20 s) fizzles.
pub(crate) const ANSWER_TICKS: u64 = 1200;
/// Live casts at once: each caster's, and everyone's.
pub(crate) const LIVE_EACH: usize = 10;
pub(crate) const LIVE_MOST: usize = 60;
/// The casts kept (live and lifted) for the lists; older lifted ones are let go.
const KEPT_MOST: usize = 200;
/// The largest answer read from the caster (bytes).
pub(crate) const ANSWER_MOST: usize = 16 * 1024;
/// The most of a file's text put in a bundle (bytes).
const TEXT_MOST: usize = 24 * 1024;
/// What the page shows of a caster's line (characters).
const SAY_MOST: usize = 160;

/// One thing in the world a cast may reach: a vehicle (its slot and the serial it was made with,
/// so a fresh one in the slot is another), a loose thing (its object: objects are never reused),
/// a zombie (its serial).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Inst {
    Vehicle { slot: usize, serial: u64 },
    Thing { obj: usize },
    Zombie { serial: u64 },
}

/// What a cast reaches: one thing (of its format and kind), or a kind and every one of it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Scope {
    One(Inst, Format, String),
    Kind(Format, String),
}

impl Scope {
    pub(crate) fn kind(&self) -> (Format, &str) {
        match self {
            Scope::One(_, f, k) | Scope::Kind(f, k) => (*f, k.as_str()),
        }
    }
}

/// One field a cast changed: to what, and what it was just before.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    pub(crate) key: &'static str,
    pub(crate) value: f32,
    pub(crate) was: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Cast {
    pub(crate) id: u32,
    /// Who cast it (their name, D-157), and their player id then.
    pub(crate) by: String,
    pub(crate) by_id: u32,
    /// Who cast it as the server knows them, never the name they show (`caster_key`): what decides
    /// whose a cast is for `/undo`, the caps and the gap.
    pub(crate) key: String,
    pub(crate) tick: u64,
    pub(crate) words: String,
    /// The caster's one line, the model that answered and what it cost (US dollars).
    pub(crate) say: String,
    pub(crate) model: String,
    pub(crate) cost: f32,
    pub(crate) scope: Scope,
    /// What it reached, as the lists say it ("the police car", "every city-zombie").
    pub(crate) what: String,
    pub(crate) changes: Vec<Change>,
    pub(crate) live: bool,
    /// Lifted: by whom, or why ("gone with its thing").
    pub(crate) lifted: Option<String>,
    /// Published on this branch.
    pub(crate) published: Option<String>,
    /// The cast in the history it came from, and how: repeat, restore or tweak.
    pub(crate) from: Option<(u32, String)>,
}

/// Where the words go: no caster (the server has none), the service on loopback, or answers
/// recorded by words (the tests': words with none never answer).
#[derive(Clone)]
pub(crate) enum Caster {
    Off,
    Http(String),
    Recorded(Arc<Vec<(String, String)>>),
}

impl Caster {
    /// `GORYMATTER_CASTER=host:port` on loopback, else none (a test's is none until it sets one).
    pub(crate) fn from_env() -> Caster {
        if cfg!(test) {
            return Caster::Off;
        }
        match std::env::var("GORYMATTER_CASTER") {
            Ok(a) if loopback(&a) => Caster::Http(a.trim().to_string()),
            Ok(a) if !a.trim().is_empty() => {
                eprintln!("play: dark magic: GORYMATTER_CASTER must be on loopback; none used");
                Caster::Off
            }
            _ => Caster::Off,
        }
    }
}

/// Who a caster is as the server knows them (the court house's identity, D-146's addition, the one
/// the socket was opened with: the router's tailnet stamp, else the address Cloudflare saw, salted and
/// hashed, never kept as it is), else the player's id for this connection alone. Never their name,
/// which anyone may change to anyone's.
pub(crate) fn caster_key(client: Option<u64>, id: u32) -> String {
    match client {
        Some(c) => format!("c{c:016x}"),
        None => format!("p{id}"),
    }
}

/// How a line names the model that answered: "sonnet 5.5" for one of `MODELS`, else as it came
/// ("qwen (local)", "recorded", "history").
pub(crate) fn model_label(model: &str) -> String {
    match MODELS.iter().find(|(id, _)| *id == model) {
        Some((_, label)) => label.to_string(),
        None if model.is_empty() => "no model named".into(),
        None => model.to_string(),
    }
}

/// Whether `addr` is `127.0.0.1:PORT`, `localhost:PORT` or `[::1]:PORT`.
pub(crate) fn loopback(addr: &str) -> bool {
    let a = addr.trim();
    let Some((host, port)) = a.rsplit_once(':') else {
        return false;
    };
    port.parse::<u16>().is_ok_and(|p| p > 0) && matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

/// A cast waiting on the caster.
struct Pending {
    id: u32,
    by: String,
    by_id: u32,
    key: String,
    words: String,
    asked: u64,
    target: Option<(Inst, Format, String)>,
    what: String,
}

/// A kind's numbers as its file had them when the server started (`Dark::made`), its name and
/// what it is.
#[derive(Clone, Debug)]
pub(crate) struct Base {
    pub(crate) name: String,
    pub(crate) about: String,
    pub(crate) fields: Vec<(&'static Field, f32)>,
}

/// The world's dark magic.
pub(crate) struct Dark {
    pub(crate) casts: Vec<Cast>,
    next: u32,
    pending: Vec<Pending>,
    /// Checked answers, applied at the tick given.
    due: Vec<(u64, Cast)>,
    pub(crate) caster: Caster,
    tx: Sender<(u32, Result<String, String>)>,
    rx: Receiver<(u32, Result<String, String>)>,
    /// When each caster (by name) last sent words.
    last: BTreeMap<String, u64>,
    serial: u64,
    /// Every kind's file numbers at the start.
    pub(crate) bases: BTreeMap<(Format, String), Base>,
    /// The loose things' kinds by object, and each one's file numbers as made (before any cast).
    things: BTreeMap<usize, String>,
    inst_base: BTreeMap<Inst, Vec<(&'static str, f32)>>,
    /// The casts' list changed since the pages were last told.
    pub(crate) told: bool,
    /// The cast history (`cast-history.jsonl` beside `town.json`; none in a test unless set): every
    /// cast's row, kept for good, its outcome brought up to date (`Row`); and the live casts read
    /// from it, put back at the first tick (once the town's things are all made).
    pub(crate) path: Option<PathBuf>,
    pub(crate) history: Vec<Row>,
    pub(crate) restore: Vec<Value>,
}

/// One cast in the history (the owner, 2026-11-21: "casts should be stored in a history table, for
/// undoing, but also for digging back out of history after a restart"): the cast as it was made
/// (`v`: its id, time, caster, words, target, changes, model, cost, and what it came from) and its
/// outcome now: applied (live), refused, fizzled, undone, wiped (by the town's regeneration) or
/// gone (what it was at went); and the branch it was published on.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) v: Value,
    pub(crate) outcome: String,
    pub(crate) published: Option<String>,
}

impl Row {
    pub(crate) fn id(&self) -> u32 {
        self.v["id"].as_u64().unwrap_or(0) as u32
    }

    pub(crate) fn view(&self) -> Value {
        let mut v = self.v.clone();
        v["outcome"] = json!(self.outcome);
        v["published"] = json!(self.published);
        v
    }
}

/// One line of the history folded in: a cast's row, or a later word on one (undone, wiped, gone,
/// published).
pub(crate) fn fold_event(rows: &mut Vec<Row>, v: &Value) {
    let id = v["id"].as_u64().unwrap_or(0) as u32;
    match v["e"].as_str() {
        Some("cast") => rows.push(Row {
            v: v.clone(),
            outcome: v["outcome"].as_str().unwrap_or("applied").to_string(),
            published: None,
        }),
        Some(e @ ("undone" | "wiped" | "gone")) => {
            if let Some(r) = rows
                .iter_mut()
                .rev()
                .find(|r| r.id() == id && r.outcome == "applied")
            {
                r.outcome = e.to_string();
            }
        }
        Some("published") => {
            if let Some(r) = rows.iter_mut().rev().find(|r| r.id() == id) {
                r.published = v["branch"].as_str().map(str::to_string);
            }
        }
        _ => {}
    }
}

/// Where a cast's target is, as its history row keeps it (none: a kind).
fn one_of(scope: &Scope) -> Value {
    match scope {
        Scope::Kind(..) => Value::Null,
        Scope::One(Inst::Vehicle { slot, .. }, ..) => json!({"vehicle": slot}),
        Scope::One(Inst::Thing { obj }, ..) => json!({"thing": obj}),
        Scope::One(Inst::Zombie { serial }, ..) => json!({"zombie": serial}),
    }
}

/// A cast's history row: who, the words, the target, the changes (field, was, now), the model and
/// its cost, what it came from, the outcome.
fn cast_row(c: &Cast, outcome: &str, why: Option<&str>) -> Value {
    let (f, kind) = c.scope.kind();
    let mut v = json!({
        "e": "cast", "id": c.id, "tick": c.tick, "by": c.by, "key": c.key, "words": c.words, "say": c.say,
        "model": c.model, "cost": c.cost, "what": c.what, "format": f.name(), "kind": kind,
        "one": one_of(&c.scope),
        "changes": c.changes.iter().map(|x| json!([x.key, x.was, x.value])).collect::<Vec<_>>(),
        "outcome": outcome,
    });
    if let Some((id, how)) = &c.from {
        v["from"] = json!({"id": id, "how": how});
    }
    if let Some(w) = why {
        v["why"] = json!(w);
    }
    v
}

/// The history in the file at `path` (none: empty). A line that does not read is skipped.
pub(crate) fn read_history(path: &Path) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Ok(text) = std::fs::read_to_string(path) {
        for line in text.lines() {
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                fold_event(&mut rows, &v);
            }
        }
    }
    rows
}

/// A line appended to the history's file.
fn append(path: &Path, v: &Value) {
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{v}");
    }
}

/// Seconds since 1970 (a history row's time: what the owner reads back, never the step's).
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The models dark magic may ask (the `dark_model` setting's 0, 1, 2), and how the page names each.
pub(crate) const MODELS: [(&str, &str); 3] = [
    ("claude-sonnet-5-5", "sonnet 5.5"),
    ("claude-opus-5-5", "opus 5.5"),
    ("claude-haiku-5-5", "haiku 5.5"),
];

/// Where the cast history is kept: `GORYMATTER_CASTS`, else `cast-history.jsonl` in
/// `GORYMATTER_STATE` (beside the town's `town.json`); none in a test.
pub(crate) fn path_from_env() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    var("GORYMATTER_CASTS")
        .map(PathBuf::from)
        .or_else(|| var("GORYMATTER_STATE").map(|s| PathBuf::from(s).join("cast-history.jsonl")))
}

/// Every live cast in the history at `path` marked wiped (the town's full regeneration, D-180: the
/// owner, "casts not until a restart but until the world resets"); the rows themselves kept.
pub(crate) fn wipe(path: Option<&Path>) {
    let Some(p) = path else {
        return;
    };
    let live: Vec<u32> = read_history(p)
        .iter()
        .filter(|r| r.outcome == "applied")
        .map(Row::id)
        .collect();
    let t = now_secs();
    for id in &live {
        append(p, &json!({"e": "wiped", "id": id, "t": t}));
    }
    println!(
        "play: dark magic: {} live casts wiped with the town",
        live.len()
    );
}

impl Dark {
    /// The kinds from the files under `root`: every vehicle and thing file (spawnable or not; the
    /// town's own are kinds too), and every creature brain file with a stand.
    pub(crate) fn made(root: &Path) -> Dark {
        let (tx, rx) = mpsc::channel();
        let path = path_from_env();
        let history = path.as_deref().map(read_history).unwrap_or_default();
        let restore: Vec<Value> = history
            .iter()
            .filter(|r| r.outcome == "applied")
            .map(|r| r.v.clone())
            .collect();
        let next = history.iter().map(Row::id).max().unwrap_or(0) + 1;
        let mut bases = BTreeMap::new();
        let names = |dir: &str| -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(root.join(dir))
                .map(|d| {
                    d.flatten()
                        .filter_map(|e| {
                            let n = e.file_name().to_string_lossy().into_owned();
                            n.strip_suffix(".toml").map(str::to_string)
                        })
                        .collect()
                })
                .unwrap_or_default();
            v.sort();
            v
        };
        for n in names("vehicles") {
            if let Ok(f) = vehicle::load(&root.join(vehicle::model_path(&n))) {
                let fields = cast::vehicle_fields(&f)
                    .into_iter()
                    .filter_map(|x| cast::vehicle_get(&f, x.key).map(|v| (x, v)))
                    .collect();
                bases.insert(
                    (Format::Vehicle, n.clone()),
                    Base {
                        name: f.name.clone(),
                        about: f.about.clone(),
                        fields,
                    },
                );
            }
        }
        for n in names("things") {
            if let Ok(f) = thing::load(&root.join(thing::model_path(&n))) {
                let fields = cast::thing_fields(&f)
                    .into_iter()
                    .filter_map(|x| cast::thing_get(&f, x.key).map(|v| (x, v)))
                    .collect();
                bases.insert(
                    (Format::Thing, n.clone()),
                    Base {
                        name: f.name.clone(),
                        about: f.about.clone(),
                        fields,
                    },
                );
            }
        }
        let mut models: Vec<String> = std::fs::read_dir(root.join("policies"))
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().join("brain.toml").exists())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        models.sort();
        for m in models {
            let Ok(text) = std::fs::read_to_string(root.join(Format::Brain.path(&m))) else {
                continue;
            };
            let Ok(b) = brain::parse(&text) else {
                continue;
            };
            let fields = cast::BRAIN
                .iter()
                .filter_map(|x| cast::brain_get(&b, x.key).map(|v| (x, v)))
                .collect();
            bases.insert(
                (Format::Brain, m.clone()),
                Base {
                    name: m.clone(),
                    about: String::new(),
                    fields,
                },
            );
        }
        Dark {
            casts: Vec::new(),
            next,
            pending: Vec::new(),
            due: Vec::new(),
            caster: Caster::from_env(),
            tx,
            rx,
            last: BTreeMap::new(),
            serial: 0,
            bases,
            things: BTreeMap::new(),
            inst_base: BTreeMap::new(),
            told: false,
            path,
            history,
            restore,
        }
    }

    /// The history at `path` taken as this game's (a server's at start, a test's, the next town's
    /// after the regeneration): its rows, the live ones to put back, the next cast's number.
    pub(crate) fn open(&mut self, path: Option<PathBuf>) {
        self.history = path.as_deref().map(read_history).unwrap_or_default();
        self.restore = self
            .history
            .iter()
            .filter(|r| r.outcome == "applied")
            .map(|r| r.v.clone())
            .collect();
        self.next = self
            .next
            .max(self.history.iter().map(Row::id).max().unwrap_or(0) + 1);
        self.path = path;
    }

    /// A line of the history: appended to its file (if it has one) and folded into the rows.
    pub(crate) fn record(&mut self, mut v: Value) {
        v["t"] = json!(now_secs());
        if let Some(p) = &self.path {
            append(p, &v);
        }
        fold_event(&mut self.history, &v);
    }

    /// The history's latest rows, newest first (at most `n`).
    pub(crate) fn history_view(&self, n: usize) -> Value {
        Value::Array(self.history.iter().rev().take(n).map(Row::view).collect())
    }

    /// The row of cast `id`.
    pub(crate) fn row(&self, id: u32) -> Option<&Row> {
        self.history.iter().rev().find(|r| r.id() == id)
    }

    /// A serial for a vehicle or a zombie made now.
    pub(crate) fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    /// Whether any cast is live (a spawn's quick look).
    pub(crate) fn any_live(&self) -> bool {
        self.casts.iter().any(|c| c.live)
    }

    /// The latest live kind cast's value of `key` for kind `kind`, if one.
    pub(crate) fn kind_value(&self, f: Format, kind: &str, key: &str) -> Option<f32> {
        self.casts
            .iter()
            .rev()
            .filter(|c| c.live)
            .find_map(|c| match &c.scope {
                Scope::Kind(cf, ck) if *cf == f && ck == kind => {
                    c.changes.iter().find(|x| x.key == key).map(|x| x.value)
                }
                _ => None,
            })
    }

    /// The value of `key` on one thing: the latest live cast that reaches it (at it, or at its
    /// kind), else `base`.
    fn value_at(&self, inst: Inst, f: Format, kind: &str, key: &str, base: f32) -> f32 {
        self.casts
            .iter()
            .rev()
            .filter(|c| c.live)
            .find_map(|c| {
                let reaches = match &c.scope {
                    Scope::One(i, _, _) => *i == inst,
                    Scope::Kind(cf, ck) => *cf == f && ck == kind,
                };
                reaches
                    .then(|| c.changes.iter().find(|x| x.key == key).map(|x| x.value))
                    .flatten()
            })
            .unwrap_or(base)
    }

    /// A kind's file value of `key` at the start.
    pub(crate) fn base_value(&self, f: Format, kind: &str, key: &str) -> Option<f32> {
        self.bases
            .get(&(f, kind.to_string()))
            .and_then(|b| b.fields.iter().find(|(x, _)| x.key == key).map(|(_, v)| *v))
    }

    /// One thing's own value of `key` before any cast (as it was made), else its kind's.
    fn own_base(&self, inst: Inst, f: Format, kind: &str, key: &str) -> f32 {
        self.inst_base
            .get(&inst)
            .and_then(|v| v.iter().find(|(k, _)| *k == key).map(|(_, x)| *x))
            .or_else(|| self.base_value(f, kind, key))
            .unwrap_or(0.0)
    }

    /// The casts as the lists show them, newest first (at most `n`).
    pub(crate) fn view(&self, n: usize) -> Value {
        Value::Array(
            self.casts
                .iter()
                .rev()
                .take(n)
                .map(|c| {
                    let (f, k) = c.scope.kind();
                    json!({
                        "id": c.id, "by": c.by, "words": c.words, "say": c.say, "model": c.model, "cost": c.cost,
                        "what": c.what, "scope": if matches!(c.scope, Scope::One(..)) { "one" } else { "kind" },
                        "format": f.name(), "kind": k, "file": f.path(k),
                        "changes": c.changes.iter().map(|x| json!({"key": x.key, "was": x.was, "value": x.value})).collect::<Vec<_>>(),
                        "live": c.live, "lifted": c.lifted, "published": c.published, "tick": c.tick,
                    })
                })
                .collect(),
        )
    }
}

/// What the caster answered, as the game reads it (any other key is ignored).
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    ok: Option<bool>,
    #[serde(default)]
    why: Option<String>,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    changes: Vec<Value>,
    #[serde(default)]
    say: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    cost_usd: Option<f64>,
    /// A cast in the history this one comes from (0: none), and how: "repeat", "restore", "tweak".
    #[serde(default)]
    from_id: Option<u64>,
    #[serde(default)]
    how: Option<String>,
}

/// Text from outside made plain: no control characters, at most `most` characters.
pub(crate) fn plain(s: &str, most: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(most)
        .collect::<String>()
        .trim()
        .to_string()
}

/// A word of the caster's to its player: the page shows it in the spell list.
fn told(why: &str) -> String {
    plain(why, SAY_MOST)
}

impl Game {
    /// The fields one thing has and their values now, its kind's file values, and its format and
    /// kind; none if it is gone.
    fn inst_fields(&self, inst: Inst) -> Option<(Format, String, Vec<(&'static Field, f32, f32)>)> {
        let (f, kind) = self.inst_kind(inst)?;
        let base = self.dark.bases.get(&(f, kind.clone()))?;
        let rows = base
            .fields
            .iter()
            .map(|(x, _)| {
                let own = self.dark.own_base(inst, f, &kind, x.key);
                (*x, self.dark.value_at(inst, f, &kind, x.key, own), own)
            })
            .collect();
        Some((f, kind, rows))
    }

    /// One thing's format and kind, if it is still in the world.
    pub(crate) fn inst_kind(&self, inst: Inst) -> Option<(Format, String)> {
        match inst {
            Inst::Vehicle { slot, serial } => {
                let v = self.vehs.get(slot)?;
                (v.serial == serial && self.standing(slot))
                    .then(|| (Format::Vehicle, v.model.to_string()))
            }
            Inst::Thing { obj } => {
                let o = self.objs.get(obj)?;
                if !o.alive {
                    return None;
                }
                self.dark
                    .things
                    .get(&obj)
                    .map(|k| (Format::Thing, k.clone()))
            }
            Inst::Zombie { serial } => {
                let z = self.zombies.iter().find(|z| z.serial == serial)?;
                Some((Format::Brain, self.kits.get(z.kind)?.model.clone()))
            }
        }
    }

    /// Every thing of a kind in the world now.
    fn insts_of(&self, f: Format, kind: &str) -> Vec<Inst> {
        match f {
            Format::Vehicle => self
                .vehs
                .iter()
                .enumerate()
                .filter(|(s, v)| v.model == kind && self.standing(*s))
                .map(|(slot, v)| Inst::Vehicle {
                    slot,
                    serial: v.serial,
                })
                .collect(),
            Format::Thing => self
                .dark
                .things
                .iter()
                .filter(|(o, k)| k.as_str() == kind && self.objs.get(**o).is_some_and(|o| o.alive))
                .map(|(o, _)| Inst::Thing { obj: *o })
                .collect(),
            Format::Brain => self
                .zombies
                .iter()
                .filter(|z| self.kits.get(z.kind).is_some_and(|k| k.model == kind))
                .map(|z| Inst::Zombie { serial: z.serial })
                .collect(),
        }
    }

    /// What one thing is called in a line ("the police car").
    fn inst_name(&self, inst: Inst) -> String {
        let Some((f, kind)) = self.inst_kind(inst) else {
            return "something".into();
        };
        let name = self
            .dark
            .bases
            .get(&(f, kind.clone()))
            .map(|b| b.name.clone())
            .unwrap_or(kind);
        match inst {
            Inst::Zombie { .. } => format!("a {name}"),
            _ => format!("the {name}"),
        }
    }

    /// What player `k`'s wand points at that a cast may reach: a vehicle, a loose thing made from a
    /// file, a zombie; none (a cast at a kind).
    fn dark_aim(&self, k: usize) -> Option<Inst> {
        let eye = self.hand_eye(k)?;
        let input = self.players[k].input;
        let (yaw, pitch) = (input.yaw, input.pitch.clamp(-1.5, 1.5));
        let look = Vec3::new(
            -yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        let (body, _, _, far) = self.spell_ray(k, eye, look)?;
        if self.player_in_the_way(k, eye, look, far) {
            return None;
        }
        if let Some(slot) = self.vehs.iter().position(|v| {
            v.built.chassis == body
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == body && p.weld.is_some())
                || v.seat.as_ref().is_some_and(|s| s.body == body)
        }) {
            return Some(Inst::Vehicle {
                slot,
                serial: self.vehs[slot].serial,
            });
        }
        if let Some(z) = self.zombies.iter().find(|z| z.body.parts.contains(&body)) {
            return Some(Inst::Zombie { serial: z.serial });
        }
        let o = self
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(body))?;
        self.dark
            .things
            .contains_key(&o)
            .then_some(Inst::Thing { obj: o })
    }

    /// A few facts about one thing for the caster (its speed, its mass now; a zombie's gait).
    fn inst_facts(&self, inst: Inst) -> Value {
        match inst {
            Inst::Vehicle { slot, .. } => {
                let v = &self.vehs[slot];
                let (mass, vel) = self
                    .world
                    .body(v.built.chassis)
                    .map(|b| (b.mass().unwrap_or(0.0), Vec3::from(b.linear_velocity())))
                    .unwrap_or((0.0, Vec3::ZERO));
                json!({"chassis_mass_kg": mass, "speed_m_s": vel.length(), "driven": v.driver.is_some()})
            }
            Inst::Thing { obj } => {
                let (mass, friction) = self.objs[obj]
                    .body
                    .and_then(|b| self.world.body(b).ok())
                    .map(|b| (b.mass().unwrap_or(0.0), b.friction()))
                    .unwrap_or((0.0, 0.0));
                json!({"mass_kg": mass, "friction": friction})
            }
            Inst::Zombie { serial } => match self.zombies.iter().find(|z| z.serial == serial) {
                Some(z) => json!({
                    "runner": z.runner,
                    "rates_now": z.brain.as_ref().map(|b| b.rates()),
                    "its_build": [z.var.walk_rate, z.var.run_rate],
                    "hunting": z.hunts,
                }),
                None => Value::Null,
            },
        }
    }

    /// The fields as the bundle lists them.
    fn field_rows(rows: &[(&'static Field, f32, f32)], live_only: bool) -> Vec<Value> {
        rows.iter()
            .filter(|(f, _, _)| !live_only || f.live)
            .map(|(f, now, file)| {
                let (lo, hi) = cast::reach(f, *file);
                json!({"key": f.key, "unit": f.unit, "now": now, "file": file, "min": lo, "max": hi,
                       "live": f.live, "about": f.about})
            })
            .collect()
    }

    /// Player `k`'s words (`{"dark": {"words": ...}}`): `/undo` lifts their latest live cast,
    /// `/undo N` cast N if theirs; anything else is a cast, at what the wand points at, or with
    /// nothing pointed at, at a kind.
    pub(crate) fn dark_words(&mut self, id: u32, client: Option<u64>, words: &str) {
        let key = caster_key(client, id);
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        let words = plain(words, WORDS_MOST);
        let (wand, spell, name) = {
            let p = &self.players[k];
            (
                p.wand == Some(Tool::Spell) && p.has_wand && !p.sword_away && p.slot == 6,
                p.input.spell,
                p.name.clone(),
            )
        };
        if !wand {
            return self.dark_fizzle(k, "dark magic needs the wand on 6");
        }
        if spell != DARK {
            return self.dark_fizzle(k, "pick dark magic first");
        }
        if words.is_empty() {
            return self.dark_fizzle(k, "say what the spell does");
        }
        if let Some(rest) = words.strip_prefix("/undo") {
            let which = rest.trim().parse::<u32>().ok();
            let mine = self
                .dark
                .casts
                .iter()
                .rev()
                .find(|c| c.live && c.key == key && which.is_none_or(|n| n == c.id))
                .map(|c| c.id);
            match mine {
                Some(c) => {
                    self.dark_lift(c, &name);
                    self.tell_dark(k, &format!("cast {c} lifted"));
                }
                None => self.dark_fizzle(k, "none of yours to lift"),
            }
            return;
        }
        // `/repeat N`, `/restore N`: a cast from the history as it was, at what the wand points at
        // or at what it was cast at; no model asked
        let direct = ["/repeat", "/restore"].iter().find_map(|c| {
            words
                .strip_prefix(c)
                .and_then(|r| r.trim().parse::<u32>().ok())
                .map(|n| (&c[1..], n))
        });
        let tick = self.tick;
        if self.dark.pending.iter().any(|q| q.key == key) {
            return self.dark_fizzle(k, "your last spell is still coming");
        }
        if self
            .dark
            .last
            .get(&key)
            .is_some_and(|t| tick < t + DARK_GAP)
        {
            return self.dark_fizzle(k, "too soon: one every 5 s");
        }
        let live: Vec<&Cast> = self.dark.casts.iter().filter(|c| c.live).collect();
        if live.iter().filter(|c| c.key == key).count() >= LIVE_EACH {
            return self.dark_fizzle(k, "you have 10 live: /undo one");
        }
        if live.len() >= LIVE_MOST {
            return self.dark_fizzle(k, "too many spells are live");
        }
        if direct.is_none() && matches!(self.dark.caster, Caster::Off) {
            return self.dark_fizzle(k, "the magic is not here (no caster on this server)");
        }
        self.dark.last.insert(key.clone(), tick);
        let id_cast = self.dark.next;
        self.dark.next += 1;
        let aim = self.dark_aim(k);
        let (bundle, target, what) = match aim.and_then(|i| self.inst_fields(i).map(|r| (i, r))) {
            Some((inst, (f, kind, rows))) => {
                let path = f.path(&kind);
                let text = std::fs::read_to_string(self.root.join(&path))
                    .map(|t| t.chars().take(TEXT_MOST).collect::<String>())
                    .unwrap_or_default();
                let base = self.dark.bases.get(&(f, kind.clone()));
                let what = self.inst_name(inst);
                let on_it: Vec<Value> = self
                    .dark
                    .casts
                    .iter()
                    .filter(|c| c.live && matches!(&c.scope, Scope::One(i, _, _) if *i == inst))
                    .map(|c| json!({"id": c.id, "words": c.words}))
                    .collect();
                (
                    json!({
                        "v": 1, "id": id_cast, "words": words, "by": name, "scope": "one",
                        "target": {
                            "format": f.name(), "kind": kind, "what": what,
                            "name": base.map(|b| b.name.clone()), "about": base.map(|b| b.about.clone()),
                            "facts": self.inst_facts(inst), "file": path, "text": text,
                            "fields": Self::field_rows(&rows, true), "casts_on_it": on_it,
                        },
                        "rules": {"changes_most": cast::CHANGES_MOST, "move_most": cast::MOVE_MOST},
                        "model": self.dark_model().0,
                    }),
                    Some((inst, f, kind)),
                    what,
                )
            }
            None => {
                let kinds: Vec<Value> = self
                    .dark_kinds()
                    .into_iter()
                    .filter_map(|(f, kind)| {
                        let b = self.dark.bases.get(&(f, kind.clone()))?;
                        let rows: Vec<(&'static Field, f32, f32)> = b
                            .fields
                            .iter()
                            .map(|(x, v)| (*x, self.dark.kind_value(f, &kind, x.key).unwrap_or(*v), *v))
                            .collect();
                        Some(json!({"format": f.name(), "kind": kind, "name": b.name, "about": b.about,
                                    "file": f.path(&kind), "fields": Self::field_rows(&rows, false)}))
                    })
                    .collect();
                (
                    json!({
                        "v": 1, "id": id_cast, "words": words, "by": name, "scope": "kind",
                        "kinds": kinds,
                        "rules": {"changes_most": cast::CHANGES_MOST, "move_most": cast::MOVE_MOST},
                        "model": self.dark_model().0,
                    }),
                    None,
                    String::new(),
                )
            }
        };
        let pending = Pending {
            id: id_cast,
            by: name.clone(),
            by_id: id,
            key: key.clone(),
            words: words.clone(),
            asked: tick,
            target: target.clone(),
            what: what.clone(),
        };
        if let Some((how, n)) = direct {
            let answer = json!({"from_id": n, "how": how, "model": "history"}).to_string();
            match self.check(&pending, &answer) {
                Ok(c) => self.dark.due.push((tick + 1, c)),
                Err(why) => {
                    let row = self.pending_row(&pending, "refused", &told(&why));
                    self.dark.record(row);
                    self.dark_fizzle(k, &told(&why));
                }
            }
            return;
        }
        self.dark.pending.push(pending);
        self.ask_caster(id_cast, &words, bundle);
        println!(
            "play: dark magic: {name} cast {id_cast} at {}",
            if what.is_empty() { "a kind" } else { &what }
        );
        // the wand glows (a spell's trail toward what it points at, or ahead)
        let at = self.wand_tip(k).unwrap_or(Vec3::ZERO);
        self.event(
            "spell",
            at,
            json!({"by": id, "spell": "dark magic", "to": [at.x, at.y, at.z], "glow": true}),
        );
        self.tell_dark(
            k,
            if target.is_some() {
                "the spell is forming..."
            } else {
                "the spell reaches for every one..."
            },
        );
    }

    /// The kinds a cast with nothing pointed at may reach: every vehicle and thing file, and the
    /// zombies' kinds the game has.
    fn dark_kinds(&self) -> Vec<(Format, String)> {
        let mut v: Vec<(Format, String)> = self
            .dark
            .bases
            .keys()
            .filter(|(f, _)| *f != Format::Brain)
            .cloned()
            .collect();
        for kit in &self.kits {
            if self
                .dark
                .bases
                .contains_key(&(Format::Brain, kit.model.clone()))
            {
                v.push((Format::Brain, kit.model.clone()));
            }
        }
        v
    }

    /// The bundle handed to the caster on a thread of its own (or answered from the recorded
    /// answers): nothing in the step waits.
    fn ask_caster(&mut self, id: u32, words: &str, bundle: Value) {
        let tx = self.dark.tx.clone();
        match self.dark.caster.clone() {
            Caster::Off => {
                let _ = tx.send((id, Err("no caster".into())));
            }
            Caster::Recorded(answers) => {
                if let Some((_, a)) = answers.iter().find(|(w, _)| w == words) {
                    let _ = tx.send((id, Ok(a.clone())));
                }
            }
            Caster::Http(addr) => {
                let body = bundle.to_string();
                let _ = std::thread::Builder::new()
                    .name("caster".into())
                    .spawn(move || {
                        let _ = tx.send((id, post(&addr, "/cast", &body)));
                    });
            }
        }
    }

    /// Each tick: the caster's answers checked (a checked one applied at the next tick), the late
    /// ones fizzled, what is due applied. Nothing to look at, nothing done.
    pub(crate) fn dark_tick(&mut self) {
        if !self.dark.restore.is_empty() {
            self.dark_restore();
        }
        if self.dark.pending.is_empty() && self.dark.due.is_empty() {
            if self.dark.told {
                self.dark.told = false;
                self.tell_casts();
            }
            return;
        }
        let tick = self.tick;
        // what is due now
        let mut i = 0;
        while i < self.dark.due.len() {
            if self.dark.due[i].0 <= tick {
                let (_, c) = self.dark.due.remove(i);
                self.dark_apply(c);
            } else {
                i += 1;
            }
        }
        // the caster's answers
        while let Ok((id, answer)) = self.dark.rx.try_recv() {
            let Some(q) = self.dark.pending.iter().position(|p| p.id == id) else {
                // (a late answer: fizzled already)
                continue;
            };
            let p = self.dark.pending.remove(q);
            let k = self.players.iter().position(|x| x.id == p.by_id);
            match answer.and_then(|a| self.check(&p, &a)) {
                Ok(c) => self.dark.due.push((tick + 1, c)),
                Err(why) => {
                    let row = self.pending_row(&p, "refused", &told(&why));
                    self.dark.record(row);
                    println!("play: dark magic: cast {} refused ({})", p.id, told(&why));
                    if let Some(k) = k {
                        self.dark_fizzle(k, &told(&why));
                    }
                }
            }
        }
        // too late
        let late: Vec<Pending> = {
            let (late, keep): (Vec<Pending>, Vec<Pending>) = std::mem::take(&mut self.dark.pending)
                .into_iter()
                .partition(|p| tick >= p.asked + ANSWER_TICKS);
            self.dark.pending = keep;
            late
        };
        for p in late {
            let row = self.pending_row(&p, "fizzled", "no answer in time");
            self.dark.record(row);
            println!(
                "play: dark magic: cast {} fizzled (no answer in time)",
                p.id
            );
            if let Some(k) = self.players.iter().position(|x| x.id == p.by_id) {
                self.dark_fizzle(k, "the spell fizzled: no answer in time");
            }
        }
        if self.dark.told {
            self.dark.told = false;
            self.tell_casts();
        }
    }

    /// The history row of a cast that never took hold: refused or fizzled.
    fn pending_row(&self, p: &Pending, outcome: &str, why: &str) -> Value {
        let (format, kind, one) = match &p.target {
            Some((i, f, k)) => (
                json!(f.name()),
                json!(k),
                one_of(&Scope::One(*i, *f, k.clone())),
            ),
            None => (Value::Null, Value::Null, Value::Null),
        };
        json!({"e": "cast", "id": p.id, "tick": self.tick, "by": p.by, "key": p.key, "words": p.words, "what": p.what,
               "format": format, "kind": kind, "one": one, "changes": [], "outcome": outcome, "why": why})
    }

    /// The caster's answer held to what the target may take; the cast it makes, or why not.
    fn check(&self, p: &Pending, answer: &str) -> Result<Cast, String> {
        if answer.len() > ANSWER_MOST {
            return Err("the answer was too long".into());
        }
        let mut a: Answer =
            serde_json::from_str(answer).map_err(|_| "the answer made no sense".to_string())?;
        // (a cast that comes from one in the history: repeated or restored as it was, or tweaked;
        // the owner, 2026-11-21: "there should be spells that get past spells from history")
        let mut from = None;
        let mut row_scope = None;
        if let Some(n) = a.from_id.filter(|&n| n > 0 && a.ok != Some(false)) {
            let n = n.min(u32::MAX as u64) as u32;
            let how = a.how.clone().unwrap_or_else(|| "repeat".into());
            if !matches!(how.as_str(), "repeat" | "restore" | "tweak") {
                return Err("from the history: repeat, restore or tweak".into());
            }
            let row = self
                .dark
                .row(n)
                .ok_or(format!("no cast {n} in the history"))?;
            match (how.as_str(), row.outcome.as_str()) {
                (_, "refused" | "fizzled") => return Err(format!("cast {n} never took hold")),
                ("restore", "applied") => return Err(format!("cast {n} is still on")),
                _ => {}
            }
            if how != "tweak" {
                a.changes = row.v["changes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|x| json!({"key": x[0], "value": x[2]}))
                    .collect();
            }
            row_scope = Some(self.row_scope(row)?);
            from = Some((n, how));
        }
        if a.ok == Some(false) || a.changes.is_empty() {
            return Err(a
                .why
                .map(|w| plain(&w, SAY_MOST))
                .filter(|w| !w.is_empty())
                .unwrap_or_else(|| "the spell found nothing to change".into()));
        }
        if a.changes.len() > cast::CHANGES_MOST {
            return Err(format!(
                "a spell changes at most {} things",
                cast::CHANGES_MOST
            ));
        }
        let (scope, what) = match (&p.target, row_scope) {
            (Some((inst, f, kind)), rs) => {
                // (the thing must still be there, and the same kind)
                match self.inst_kind(*inst) {
                    Some((f2, k2)) if f2 == *f && k2 == *kind => {}
                    _ => return Err("what it pointed at is gone".into()),
                }
                if let Some(rs) = rs {
                    let (rf, rk) = rs.kind();
                    if (rf, rk) != (*f, kind.as_str()) {
                        return Err(format!(
                            "cast {} was on a {rk}; this is a {kind}",
                            from.as_ref().map_or(0, |f| f.0)
                        ));
                    }
                }
                (Scope::One(*inst, *f, kind.clone()), p.what.clone())
            }
            (None, Some(rs)) => {
                let what = match &rs {
                    Scope::One(i, ..) => self.inst_name(*i),
                    Scope::Kind(f, k) => format!(
                        "every {}",
                        self.dark
                            .bases
                            .get(&(*f, k.clone()))
                            .map_or(k.as_str(), |b| b.name.as_str())
                    ),
                };
                (rs, what)
            }
            (None, None) => {
                let f = a
                    .format
                    .as_deref()
                    .and_then(Format::parse)
                    .ok_or("the answer named no kind of thing")?;
                let kind = a.kind.clone().ok_or("the answer named no kind")?;
                if !self
                    .dark_kinds()
                    .iter()
                    .any(|(f2, k2)| *f2 == f && *k2 == kind)
                {
                    return Err(format!(
                        "there is no {} called {}",
                        f.name(),
                        plain(&kind, 40)
                    ));
                }
                let name = self
                    .dark
                    .bases
                    .get(&(f, kind.clone()))
                    .map(|b| b.name.clone())
                    .unwrap_or(kind.clone());
                (Scope::Kind(f, kind), format!("every {name}"))
            }
        };
        let (f, kind) = scope.kind();
        let base = self
            .dark
            .bases
            .get(&(f, kind.to_string()))
            .ok_or("no such kind")?;
        let mut changes: Vec<Change> = Vec::new();
        for c in &a.changes {
            let key = c
                .get("key")
                .or_else(|| c.get("field"))
                .and_then(Value::as_str)
                .ok_or("a change named no field")?;
            let Some((field, file)) = base.fields.iter().find(|(x, _)| x.key == key) else {
                return Err(format!("{} has no field {}", base.name, plain(key, 40)));
            };
            if matches!(scope, Scope::One(..)) && !field.live {
                return Err(format!(
                    "{} only takes hold on the next one made: cast it with nothing pointed at",
                    field.key
                ));
            }
            if changes.iter().any(|x| x.key == field.key) {
                return Err(format!("{} changed twice", field.key));
            }
            let value = c
                .get("value")
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("{}: not a number", field.key))?;
            let value = value as f32;
            let own = match &scope {
                Scope::One(inst, ..) => self.dark.own_base(*inst, f, kind, field.key),
                Scope::Kind(..) => *file,
            };
            cast::allowed(field, own, value)?;
            changes.push(Change {
                key: field.key,
                value,
                was: 0.0,
            });
        }
        Ok(Cast {
            id: p.id,
            by: p.by.clone(),
            by_id: p.by_id,
            key: p.key.clone(),
            tick: 0,
            words: p.words.clone(),
            say: a.say.map(|s| plain(&s, SAY_MOST)).unwrap_or_default(),
            model: a.model.map(|s| plain(&s, 60)).unwrap_or_default(),
            cost: a
                .cost_usd
                .filter(|c| c.is_finite() && *c >= 0.0)
                .unwrap_or(0.0) as f32,
            scope,
            what,
            changes,
            live: true,
            lifted: None,
            published: None,
            from,
        })
    }

    /// What a cast in the history reached, now: its kind, or the one thing it was at if that is
    /// still in the world and still that kind; why not.
    fn row_scope(&self, row: &Row) -> Result<Scope, String> {
        let v = &row.v;
        let f = v["format"]
            .as_str()
            .and_then(Format::parse)
            .ok_or("a row of no kind")?;
        let kind = v["kind"].as_str().ok_or("a row of no kind")?.to_string();
        let one = &v["one"];
        if one.is_null() {
            return Ok(Scope::Kind(f, kind));
        }
        let gone = || {
            format!(
                "what cast {} was at is gone: point at one like it",
                row.id()
            )
        };
        let inst = if let Some(slot) = one["vehicle"].as_u64() {
            let slot = slot as usize;
            let v = self.vehs.get(slot).ok_or_else(gone)?;
            Inst::Vehicle {
                slot,
                serial: v.serial,
            }
        } else if let Some(obj) = one["thing"].as_u64() {
            Inst::Thing { obj: obj as usize }
        } else if let Some(serial) = one["zombie"].as_u64() {
            Inst::Zombie { serial }
        } else {
            return Err(gone());
        };
        match self.inst_kind(inst) {
            Some((f2, k2)) if f2 == f && k2 == kind => Ok(Scope::One(inst, f, kind)),
            _ => Err(gone()),
        }
    }

    /// Every (thing, field) a cast reaches, with its value now.
    fn reached(&self, scope: &Scope, keys: &[&'static str]) -> Vec<(Inst, &'static str, f32)> {
        let (f, kind) = scope.kind();
        let insts = match scope {
            Scope::One(i, ..) => vec![*i],
            Scope::Kind(..) => self.insts_of(f, kind),
        };
        let mut out = Vec::new();
        for i in insts {
            for &key in keys {
                let own = self.dark.own_base(i, f, kind, key);
                out.push((i, key, self.dark.value_at(i, f, kind, key, own)));
            }
        }
        out
    }

    /// A checked cast applied (at the tick after its answer came): what each field was, the layer,
    /// every thing it reaches changed, the line told and kept.
    pub(crate) fn dark_apply(&mut self, mut c: Cast) {
        let keys: Vec<&'static str> = c.changes.iter().map(|x| x.key).collect();
        // the things it reaches must still be there (one may have gone since its answer came)
        if let Scope::One(inst, ..) = c.scope
            && self.inst_kind(inst).is_none()
        {
            if let Some(k) = self.players.iter().position(|p| p.id == c.by_id) {
                self.dark_fizzle(k, "what it pointed at is gone");
            }
            return;
        }
        // each thing's own numbers as made, kept the first time a cast reaches it
        let (f, kind) = {
            let (f, k) = c.scope.kind();
            (f, k.to_string())
        };
        for (i, _, _) in self.reached(&c.scope, &keys) {
            self.keep_own_base(i);
        }
        let before = self.reached(&c.scope, &keys);
        for x in c.changes.iter_mut() {
            x.was = match &c.scope {
                Scope::One(i, ..) => before
                    .iter()
                    .find(|(j, k, _)| j == i && *k == x.key)
                    .map(|(_, _, v)| *v)
                    .unwrap_or(0.0),
                Scope::Kind(..) => self
                    .dark
                    .kind_value(f, &kind, x.key)
                    .or_else(|| self.dark.base_value(f, &kind, x.key))
                    .unwrap_or(0.0),
            };
        }
        c.tick = self.tick;
        self.dark.casts.push(c.clone());
        let after = self.reached(&c.scope, &keys);
        self.dark_changed(&before, &after);
        // the line every page shows, the spell's trail from the caster's wand
        let list = c
            .changes
            .iter()
            .map(|x| format!("{} {} → {}", x.key, cast::num(x.was), cast::num(x.value)))
            .collect::<Vec<_>>()
            .join(", ");
        // (a field that takes hold on the next one made says so, so nobody thinks it failed)
        let later: Vec<&str> = c
            .changes
            .iter()
            .filter(|x| cast::field(c.scope.kind().0, x.key).is_some_and(|f| !f.live))
            .map(|x| x.key)
            .collect();
        let list = if later.is_empty() {
            list
        } else {
            format!(
                "{list} ({} applies to ones made from now)",
                later.join(" and ")
            )
        };
        // (the model that answered, as its answer says: the owner, "let's be clear what model it's
        // used")
        let model = model_label(&c.model);
        let line = format!("{} cast on {} ({model}): {list}", c.by, c.what);
        println!(
            "play: dark magic: cast {} applied ({}, ${:.4}): {line}",
            c.id,
            if c.model.is_empty() { "?" } else { &c.model },
            c.cost
        );
        let k = self.players.iter().position(|p| p.id == c.by_id);
        let from = k.and_then(|k| self.wand_tip(k)).unwrap_or(Vec3::ZERO);
        let to = match c.scope {
            Scope::One(i, ..) => self.inst_at(i).unwrap_or(from),
            Scope::Kind(..) => from + Vec3::Y * 2.0,
        };
        self.event(
            "spell",
            from,
            json!({"by": c.by_id, "spell": "dark magic", "to": [to.x, to.y, to.z]}),
        );
        self.event("rule", to, json!({"by": c.by_id, "text": line}));
        if let Some(k) = k {
            let cost = if c.cost > 0.0 {
                format!(", ${:.4}", c.cost)
            } else {
                String::new()
            };
            let say = if c.say.is_empty() || !later.is_empty() {
                format!("cast {} ({model}{cost}): {list}", c.id)
            } else {
                format!("cast {} ({model}{cost}): {}", c.id, c.say)
            };
            self.tell_dark(k, &say);
        }
        let row = cast_row(&c, "applied", None);
        self.dark.record(row);
        // (a thing cast at is pinned against the daily change, D-176's hook)
        if let Scope::One(Inst::Thing { obj }, ..) = c.scope {
            self.pin_thing(obj, true);
        }
        // (lifted ones past what is kept let go)
        while self.dark.casts.len() > KEPT_MOST {
            match self.dark.casts.iter().position(|c| !c.live) {
                Some(i) => {
                    self.dark.casts.remove(i);
                }
                None => break,
            }
        }
        self.dark.told = true;
    }

    /// Cast `id` lifted (by its caster, or the owner): every value it reached worked out again
    /// from the casts left, and put on each thing.
    pub(crate) fn dark_lift(&mut self, id: u32, by: &str) -> bool {
        let Some(i) = self.dark.casts.iter().position(|c| c.id == id && c.live) else {
            return false;
        };
        let scope = self.dark.casts[i].scope.clone();
        let keys: Vec<&'static str> = self.dark.casts[i].changes.iter().map(|x| x.key).collect();
        let before = self.reached(&scope, &keys);
        self.dark.casts[i].live = false;
        self.dark.casts[i].lifted = Some(by.to_string());
        let after = self.reached(&scope, &keys);
        self.dark_changed(&before, &after);
        let c = &self.dark.casts[i];
        let line = format!("{by} lifted cast {} ({} on {})", c.id, c.by, c.what);
        println!("play: dark magic: {line}");
        let at = match scope {
            Scope::One(inst, ..) => self.inst_at(inst).unwrap_or(Vec3::ZERO),
            Scope::Kind(..) => Vec3::ZERO,
        };
        self.event("rule", at, json!({"text": line}));
        self.dark.record(json!({"e": "undone", "id": id, "by": by}));
        if let Scope::One(Inst::Thing { obj }, ..) = scope {
            let still = self.dark.casts.iter().any(|c| {
                c.live && matches!(c.scope, Scope::One(Inst::Thing { obj: o }, ..) if o == obj)
            });
            if !still {
                self.pin_thing(obj, false);
            }
        }
        self.dark.told = true;
        true
    }

    /// Every value that moved put on its thing.
    fn dark_changed(
        &mut self,
        before: &[(Inst, &'static str, f32)],
        after: &[(Inst, &'static str, f32)],
    ) {
        for ((i, key, from), (_, _, to)) in before.iter().zip(after) {
            if from != to {
                self.dark_put(*i, key, *from, *to);
            }
        }
    }

    /// Where one thing is (for the spell's trail).
    fn inst_at(&self, inst: Inst) -> Option<Vec3> {
        let body = match inst {
            Inst::Vehicle { slot, .. } => self.vehs.get(slot).map(|v| v.built.chassis),
            Inst::Thing { obj } => self.objs.get(obj).and_then(|o| o.body),
            Inst::Zombie { serial } => self
                .zombies
                .iter()
                .find(|z| z.serial == serial)
                .and_then(|z| z.body.parts.first().copied()),
        }?;
        pose(&self.world, body).map(|(p, _)| p)
    }

    /// One thing's own numbers as it was made, kept before a cast first reaches it.
    fn keep_own_base(&mut self, inst: Inst) {
        if self.dark.inst_base.contains_key(&inst) {
            return;
        }
        let Some((f, kind)) = self.inst_kind(inst) else {
            return;
        };
        let own: Vec<(&'static str, f32)> = match inst {
            // (a vehicle's file as it was made; a kind's live cast at its making is taken out by
            // `spawn_vehicle`, which keeps its own base then)
            Inst::Vehicle { slot, .. } => cast::vehicle_fields(&self.vehs[slot].file)
                .iter()
                .filter_map(|x| cast::vehicle_get(&self.vehs[slot].file, x.key).map(|v| (x.key, v)))
                .collect(),
            _ => match self.dark.bases.get(&(f, kind)) {
                Some(b) => b.fields.iter().map(|(x, v)| (x.key, *v)).collect(),
                None => return,
            },
        };
        self.dark.inst_base.insert(inst, own);
    }

    /// One field of one thing in the world set from `from` to `to`: its body, its tyres, its
    /// springs, its gaits. A field that takes hold only on the next one made changes its file's
    /// numbers here alone.
    fn dark_put(&mut self, inst: Inst, key: &str, from: f32, to: f32) {
        match inst {
            Inst::Vehicle { slot, .. } => {
                let Some(v) = self.vehs.get_mut(slot) else {
                    return;
                };
                cast::vehicle_set(&mut v.file, key, to);
                let chassis = v.built.chassis;
                let panels: Vec<BodyId> = v
                    .built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body)
                    .collect();
                let ride = match &v.built.vehicle {
                    Ride::Car(id) => Ride::Car(*id),
                    Ride::Bike(id) => Ride::Bike(*id),
                    Ride::Tracked(id) => Ride::Tracked(*id),
                };
                let wheels = v.file.wheel_count() as u32;
                match key {
                    "chassis.mass" => {
                        if let Ok(mut b) = self.world.body_mut(chassis) {
                            let _ = b.scale_to_mass(to);
                        }
                    }
                    "chassis.restitution" => {
                        for b in std::iter::once(chassis).chain(panels) {
                            if let Ok(mut b) = self.world.body_mut(b) {
                                let _ = b.set_restitution(to);
                            }
                        }
                    }
                    "wheels.grip" | "wheels.grip_along" | "wheels.frequency" | "wheels.damping" => {
                        let along = key == "wheels.grip_along";
                        let r = if from > 0.0 { to / from } else { 1.0 };
                        match ride {
                            Ride::Car(id) => {
                                if let Ok(mut c) = self.world.vehicle_mut(id) {
                                    wheels_put(&mut c, wheels, key, along, r, to);
                                }
                            }
                            Ride::Bike(id) => {
                                if let Ok(mut c) = self.world.vehicle_mut(id) {
                                    wheels_put(&mut c, wheels, key, along, r, to);
                                }
                            }
                            Ride::Tracked(id) => {
                                if let Ok(mut c) = self.world.vehicle_mut(id) {
                                    wheels_put(&mut c, wheels, key, along, r, to);
                                }
                            }
                        }
                    }
                    // (the brakes and the engine: on the next one made)
                    _ => {}
                }
                // (woken whole, D-168: nothing touched it)
                self.wake_whole(slot);
            }
            Inst::Thing { obj } => {
                let Some(b) = self.objs.get(obj).and_then(|o| o.body) else {
                    return;
                };
                let Ok(mut body) = self.world.body_mut(b) else {
                    return;
                };
                match key {
                    "mass" | "density" => {
                        if let Some(m) = body.mass()
                            && from > 0.0
                        {
                            let _ = body.scale_to_mass(m * to / from);
                        }
                    }
                    "friction" => {
                        let _ = body.set_friction(to);
                    }
                    "restitution" => {
                        let _ = body.set_restitution(to);
                    }
                    _ => {}
                }
                body.activate();
            }
            Inst::Zombie { serial } => {
                let Some(zi) = self.zombies.iter().position(|z| z.serial == serial) else {
                    return;
                };
                let (f, kind) = (
                    Format::Brain,
                    self.kits[self.zombies[zi].kind].model.clone(),
                );
                let own_w = self.dark.own_base(inst, f, &kind, "tune.walk_rate");
                let own_r = self.dark.own_base(inst, f, &kind, "tune.run_rate");
                let mw = if key == "tune.walk_rate" {
                    to
                } else {
                    self.dark.value_at(inst, f, &kind, "tune.walk_rate", own_w)
                };
                let mr = if key == "tune.run_rate" {
                    to
                } else {
                    self.dark.value_at(inst, f, &kind, "tune.run_rate", own_r)
                };
                let z = &mut self.zombies[zi];
                let var = z.var;
                if let Some(b) = z.brain.as_mut() {
                    b.set_rates(var.walk_rate * mw, var.run_rate * mr);
                }
                for &p in &z.body.parts {
                    if let Ok(mut b) = self.world.body_mut(p) {
                        b.activate();
                    }
                }
            }
        }
    }

    /// A vehicle's file with its kind's live casts on it, before it is made (`spawn_vehicle`); its
    /// own numbers as the file had them are kept for its first cast.
    pub(crate) fn kind_file(
        &mut self,
        model: &str,
        file: &mut VehicleFile,
        serial: u64,
        slot: usize,
    ) {
        if !self.dark.any_live() {
            return;
        }
        let mut own = Vec::new();
        for x in cast::vehicle_fields(file) {
            if let Some(v) = self.dark.kind_value(Format::Vehicle, model, x.key) {
                if let Some(o) = cast::vehicle_get(file, x.key) {
                    own.push((x.key, o));
                }
                cast::vehicle_set(file, x.key, v);
            }
        }
        if !own.is_empty() {
            // (the rest of its own numbers are its file's, read when a cast first reaches it)
            for x in cast::vehicle_fields(file) {
                if !own.iter().any(|(k, _)| *k == x.key)
                    && let Some(v) = cast::vehicle_get(file, x.key)
                {
                    own.push((x.key, v));
                }
            }
            self.dark
                .inst_base
                .insert(Inst::Vehicle { slot, serial }, own);
        }
    }

    /// A loose thing's mass, friction and restitution with its kind's live casts on them, from its
    /// file's (`spawn_loose`); its object noted as of that kind.
    pub(crate) fn thing_numbers(
        &mut self,
        name: &str,
        mass: f32,
        friction: f32,
        restitution: f32,
    ) -> (f32, f32, f32) {
        if !self.dark.any_live() {
            return (mass, friction, restitution);
        }
        let get = |key: &str| self.dark.kind_value(Format::Thing, name, key);
        let base = |key: &str| self.dark.base_value(Format::Thing, name, key);
        let mass = match (get("mass"), get("density"), base("density")) {
            (Some(m), _, _) => m,
            (None, Some(d), Some(d0)) if d0 > 0.0 => mass * d / d0,
            _ => mass,
        };
        (
            mass,
            get("friction").unwrap_or(friction),
            get("restitution").unwrap_or(restitution),
        )
    }

    /// Notes object `obj` as a loose thing of kind `name` (a cast may point at it).
    pub(crate) fn note_thing(&mut self, obj: usize, name: &str) {
        self.dark.things.insert(obj, name.to_string());
    }

    /// The multipliers on a zombie of kind `model`'s walk and run, its kind's live casts on its
    /// brain file's.
    pub(crate) fn zombie_rates(&self, model: &str) -> (f32, f32) {
        let base = |k: &str| self.dark.base_value(Format::Brain, model, k).unwrap_or(1.0);
        if !self.dark.any_live() {
            return (base("tune.walk_rate"), base("tune.run_rate"));
        }
        (
            self.dark
                .kind_value(Format::Brain, model, "tune.walk_rate")
                .unwrap_or_else(|| base("tune.walk_rate")),
            self.dark
                .kind_value(Format::Brain, model, "tune.run_rate")
                .unwrap_or_else(|| base("tune.run_rate")),
        )
    }

    /// Player `k` told why their spell did nothing, and the others see it fizzle at the wand.
    fn dark_fizzle(&mut self, k: usize, why: &str) {
        let id = self.players[k].id;
        let at = self.wand_tip(k).unwrap_or(Vec3::ZERO);
        self.event("spell_fizzle", at, json!({"by": id, "why": why}));
        self.tell_dark(k, why);
    }

    /// A line in player `k`'s spell list (the page's `spells_mine` with `why`).
    fn tell_dark(&mut self, k: usize, said: &str) {
        let m = json!({"t": "dark_said", "said": said});
        let _ = self.players[k].tx.send(Out::Text(m.to_string()));
    }

    /// Every page told the casts as they are (the last ten).
    pub(crate) fn tell_casts(&mut self) {
        let m = json!({"t": "casts", "casts": self.dark.view(10), "history": self.dark.history_view(8)})
            .to_string();
        for p in &self.players {
            let _ = p.tx.send(Out::Text(m.clone()));
        }
    }

    /// The casts to publish (`ids`), as the files and the changes to write into them, in the order
    /// they were cast (a later cast's value wins); why not. Every one must exist and not be
    /// published already.
    pub(crate) fn publish_plan(&self, ids: &[u32], words: &str) -> Result<Value, String> {
        if ids.is_empty() {
            return Err("pick the casts to publish".into());
        }
        // (from the history: live, undone or wiped alike, every one that once took hold)
        let mut rows: Vec<&Row> = Vec::new();
        for id in ids {
            let r = self.dark.row(*id).ok_or(format!("no cast {id}"))?;
            if matches!(r.outcome.as_str(), "refused" | "fizzled") {
                return Err(format!("cast {id} never took hold"));
            }
            if r.published.is_some() {
                return Err(format!("cast {id} is published already"));
            }
            rows.push(r);
        }
        rows.sort_by_key(|r| r.id());
        let mut files: BTreeMap<String, (Format, Vec<(&'static str, f32)>)> = BTreeMap::new();
        for r in &rows {
            let f = r.v["format"]
                .as_str()
                .and_then(Format::parse)
                .ok_or("a row of no kind")?;
            let kind = r.v["kind"].as_str().ok_or("a row of no kind")?;
            let e = files.entry(f.path(kind)).or_insert((f, Vec::new()));
            for x in r.v["changes"].as_array().into_iter().flatten() {
                let (Some(key), Some(v)) = (x[0].as_str(), x[2].as_f64()) else {
                    continue;
                };
                let Some(field) = cast::field(f, key) else {
                    continue;
                };
                match e.1.iter_mut().find(|(k, _)| *k == field.key) {
                    Some(old) => old.1 = v as f32,
                    None => e.1.push((field.key, v as f32)),
                }
            }
        }
        Ok(json!({
            "words": plain(words, 500),
            "casts": rows.iter().map(|r| json!({"id": r.id(), "by": r.v["by"], "words": r.v["words"], "what": r.v["what"],
                "default_for_kind": !r.v["one"].is_null(), "outcome": r.outcome,
                "kind": r.v["kind"], "format": r.v["format"], "changes": r.v["changes"]})).collect::<Vec<_>>(),
            "files": files.iter().map(|(p, (f, ch))| json!({"path": p, "format": f.name(),
                "changes": ch.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        }))
    }

    /// The casts `ids` marked published on `branch`.
    pub(crate) fn mark_published(&mut self, ids: &[u32], branch: &str) {
        for c in self.dark.casts.iter_mut() {
            if ids.contains(&c.id) {
                c.published = Some(branch.to_string());
            }
        }
        for id in ids {
            self.dark
                .record(json!({"e": "published", "id": id, "branch": branch}));
        }
        self.dark.told = true;
    }
}

impl Game {
    /// The model dark magic asks (the `dark_model` setting): its id and how the page names it.
    pub(crate) fn dark_model(&self) -> (&'static str, &'static str) {
        let i = (self.settings.get(settings::K::DarkModel).round() as usize).min(MODELS.len() - 1);
        MODELS[i]
    }

    /// Every page told which model dark magic asks (its spell list shows "dark magic · sonnet 5.5").
    pub(crate) fn tell_dark_model(&mut self) {
        let m =
            json!({"t": "dark_model", "label": self.dark_model().1, "model": self.dark_model().0})
                .to_string();
        for p in &self.players {
            let _ = p.tx.send(Out::Text(m.clone()));
        }
    }

    /// The live casts in the history put back (the first tick after a restart or a deploy): a kind's
    /// casts on every one of it, a cast at one vehicle on the one in its slot if it is still that
    /// kind, at one thing on its object if it is still that kind; anything else let go. Told to
    /// nobody (the pages are told the list).
    pub(crate) fn dark_restore(&mut self) {
        let list = std::mem::take(&mut self.dark.restore);
        let mut back = 0;
        let mut gone = Vec::new();
        for c in list {
            let id = c["id"].as_u64().unwrap_or(0) as u32;
            let before = back;
            self.dark_restore_one(&c, &mut back);
            if back == before {
                gone.push(id);
            }
        }
        for id in gone {
            self.dark.record(json!({"e": "gone", "id": id}));
        }
        println!("play: dark magic: {back} casts put back from the history");
        self.dark.told = true;
    }

    /// One live row put back, if it can be (`back` counted).
    fn dark_restore_one(&mut self, c: &Value, back: &mut usize) {
        {
            let (Some(f), Some(kind)) = (
                c["format"].as_str().and_then(Format::parse),
                c["kind"].as_str().map(str::to_string),
            ) else {
                return;
            };
            let id = c["id"].as_u64().unwrap_or(0) as u32;
            self.dark.next = self.dark.next.max(id + 1);
            let scope = match (&c["one"]["vehicle"], &c["one"]["thing"]) {
                (Value::Number(n), _) => {
                    let slot = n.as_u64().unwrap_or(u64::MAX) as usize;
                    match self.vehs.get(slot) {
                        Some(v) if v.model == kind && self.standing(slot) => Scope::One(
                            Inst::Vehicle {
                                slot,
                                serial: v.serial,
                            },
                            f,
                            kind.clone(),
                        ),
                        _ => return,
                    }
                }
                (_, Value::Number(n)) => {
                    let obj = n.as_u64().unwrap_or(u64::MAX) as usize;
                    if self.inst_kind(Inst::Thing { obj }) != Some((f, kind.clone())) {
                        return;
                    }
                    Scope::One(Inst::Thing { obj }, f, kind.clone())
                }
                _ if c["one"].is_null() => Scope::Kind(f, kind.clone()),
                // (a zombie's lasts as long as it does)
                _ => return,
            };
            let Some(base) = self.dark.bases.get(&(f, kind.clone())) else {
                return;
            };
            // (held to the fields and ranges again: the file is the server's, but a field may have
            // left the format since)
            let mut changes = Vec::new();
            for x in c["changes"].as_array().into_iter().flatten() {
                let (Some(key), Some(value)) = (x[0].as_str(), x[2].as_f64()) else {
                    return;
                };
                let Some((field, file)) = base.fields.iter().find(|(f, _)| f.key == key) else {
                    return;
                };
                if cast::allowed(field, *file, value as f32).is_err()
                    && matches!(scope, Scope::Kind(..))
                {
                    return;
                }
                changes.push(Change {
                    key: field.key,
                    value: value as f32,
                    was: x[1].as_f64().unwrap_or(0.0) as f32,
                });
            }
            if changes.is_empty() {
                return;
            }
            let cast = Cast {
                id,
                by: plain(c["by"].as_str().unwrap_or(""), 40),
                by_id: 0,
                key: c["key"].as_str().unwrap_or("").chars().take(24).collect(),
                tick: self.tick,
                words: plain(c["words"].as_str().unwrap_or(""), WORDS_MOST),
                say: plain(c["say"].as_str().unwrap_or(""), SAY_MOST),
                model: plain(c["model"].as_str().unwrap_or(""), 60),
                cost: c["cost"].as_f64().unwrap_or(0.0) as f32,
                what: plain(c["what"].as_str().unwrap_or(""), 80),
                scope: scope.clone(),
                changes,
                live: true,
                lifted: None,
                published: c["published"].as_str().map(str::to_string),
                from: None,
            };
            let keys: Vec<&'static str> = cast.changes.iter().map(|x| x.key).collect();
            for (i, _, _) in self.reached(&scope, &keys) {
                self.keep_own_base(i);
            }
            let before = self.reached(&scope, &keys);
            self.dark.casts.push(cast);
            let after = self.reached(&scope, &keys);
            self.dark_changed(&before, &after);
            if let Scope::One(Inst::Thing { obj }, ..) = scope {
                self.pin_thing(obj, true);
            }
            *back += 1;
        }
    }

    /// Whether a live cast at one vehicle holds vehicle `slot` (the daily change waits for its plot).
    pub(crate) fn cast_holds(&self, slot: usize) -> bool {
        self.dark.casts.iter().any(|c| {
            c.live
                && matches!(c.scope, Scope::One(Inst::Vehicle { slot: s, serial }, ..)
                if s == slot && self.vehs.get(slot).is_some_and(|v| v.serial == serial))
        })
    }

    /// A cast made without a caster (a test's): `scope` and `changes` as an answer would give them,
    /// checked as one is, applied at once.
    #[cfg(test)]
    pub(crate) fn dark_cast_for_test(
        &mut self,
        by: &str,
        scope: Scope,
        changes: &[(&str, f32)],
    ) -> Result<u32, String> {
        let id = self.dark.next;
        self.dark.next += 1;
        let target = match &scope {
            Scope::One(i, f, k) => Some((*i, *f, k.clone())),
            Scope::Kind(..) => None,
        };
        let (f, k) = scope.kind();
        let answer = json!({"format": f.name(), "kind": k,
            "changes": changes.iter().map(|(k, v)| json!({"key": k, "value": v})).collect::<Vec<_>>(),
            "model": "test"});
        let p = Pending {
            id,
            by: by.into(),
            by_id: 0,
            key: format!("t{by}"),
            words: "a test's".into(),
            asked: self.tick,
            what: target
                .as_ref()
                .map(|t| self.inst_name(t.0))
                .unwrap_or_default(),
            target,
        };
        let c = self.check(&p, &answer.to_string())?;
        self.dark_apply(c);
        Ok(id)
    }

    /// A cast from the history (`how`: repeat, restore, tweak as it was) with nothing pointed at, as
    /// `/repeat N` and `/restore N` make one (a test's).
    #[cfg(test)]
    pub(crate) fn dark_cast_from_history_for_test(
        &mut self,
        by: &str,
        n: u32,
        how: &str,
    ) -> Result<u32, String> {
        let id = self.dark.next;
        self.dark.next += 1;
        let p = Pending {
            id,
            by: by.into(),
            by_id: 0,
            key: format!("t{by}"),
            words: format!("/{how} {n}"),
            asked: self.tick,
            what: String::new(),
            target: None,
        };
        let c = self.check(&p, &json!({"from_id": n, "how": how}).to_string())?;
        self.dark_apply(c);
        Ok(id)
    }

    /// A late answer for cast `id` sent as the caster would (a test's).
    #[cfg(test)]
    pub(crate) fn dark_late_for_test(&mut self, answer: &str) {
        let id = self.dark.next.saturating_sub(1);
        let _ = self.dark.tx.send((id, Ok(answer.to_string())));
    }
}

/// A wheeled, motorcycle or tracked vehicle's wheels: their tyres' grip across or along scaled by
/// `r`, their springs' frequency scaled by `r`, or their damping set to `to`.
fn wheels_put<K: oxijolt::VehicleKind>(
    c: &mut oxijolt::VehicleMut<'_, K>,
    wheels: u32,
    key: &str,
    along: bool,
    r: f32,
    to: f32,
) {
    for i in 0..wheels {
        match key {
            "wheels.grip" | "wheels.grip_along" => {
                if let Some(mut t) = c.tyre(i) {
                    let curve = if along { &mut t.along } else { &mut t.across };
                    for p in curve.iter_mut() {
                        p.1 *= r;
                    }
                    let _ = c.set_tyre(i, &t);
                }
            }
            "wheels.frequency" => {
                if let Some((v, d, freq)) = c.suspension_spring(i) {
                    let _ = c.set_suspension_spring(i, v * r, d, freq);
                }
            }
            "wheels.damping" => {
                if let Some((v, _, freq)) = c.suspension_spring(i) {
                    let _ = c.set_suspension_spring(i, v, to, freq);
                }
            }
            _ => {}
        }
    }
}

/// A POST of `body` (JSON) to the caster at `addr` (loopback), its answer's body if it said 200;
/// at most 25 s and `ANSWER_MOST` bytes.
pub(crate) fn post(addr: &str, path: &str, body: &str) -> Result<String, String> {
    use std::io::{Read as _, Write as _};
    if !loopback(addr) {
        return Err("the caster must be on loopback".into());
    }
    let host = addr.replace("localhost", "127.0.0.1");
    let mut s = TcpStream::connect(&host).map_err(|_| "the caster is not answering".to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(25)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(|_| "the caster is not answering".to_string())?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > ANSWER_MOST + 4096 {
                    return Err("the answer was too long".into());
                }
            }
            Err(_) => return Err("the caster took too long".into()),
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or("the caster's answer made no sense")?;
    let status = head.split_whitespace().nth(1).unwrap_or("");
    if status != "200" {
        return Err(format!("the caster said {}", plain(status, 8)));
    }
    Ok(body.to_string())
}

/// The day's date (UTC) as `YYYY-MM-DD`, from the system clock (publishing only, never the step).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    // (Howard Hinnant's civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

/// `git ARGS` in `repo` (with `stdin` if given, and `env`), its output trimmed; why not.
fn git(
    repo: &Path,
    args: &[&str],
    stdin: Option<&[u8]>,
    env: &[(&str, &str)],
) -> Result<String, String> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git did not start: {e}"))?;
    if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(input).map_err(|e| format!("git: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The publish plan (`Game::publish_plan`) written on a new branch `publish/<date>-<n>` of `repo`
/// off `base` (its master): each file as `base` has it with the changes written in
/// (`cast::edit_file`, which checks it reads back and passes its checks), a commit naming the casts
/// and the owner's words. By git's plumbing in a scratch index: the working tree, the real index,
/// master and every other branch are left as they are, and nothing is pushed. The branch's name.
pub(crate) fn publish_branch(repo: &Path, base: &str, plan: &Value) -> Result<String, String> {
    let base_commit = git(
        repo,
        &["rev-parse", "--verify", &format!("{base}^{{commit}}")],
        None,
        &[],
    )?;
    let index = std::env::temp_dir().join(format!(
        "gorymatter-publish-{}-{}.index",
        std::process::id(),
        base_commit.get(..12).unwrap_or("x")
    ));
    let index_s = index.to_string_lossy().to_string();
    let env = [("GIT_INDEX_FILE", index_s.as_str())];
    let result = (|| {
        git(repo, &["read-tree", &base_commit], None, &env)?;
        let files = plan["files"].as_array().ok_or("nothing to publish")?;
        for f in files {
            let path = f["path"].as_str().ok_or("a file with no path")?;
            if path.contains("..") || path.starts_with('/') {
                return Err(format!("{path}: not a data file"));
            }
            let format = f["format"]
                .as_str()
                .and_then(Format::parse)
                .ok_or("a file of no format")?;
            let changes: Vec<(String, f32)> = f["changes"]
                .as_array()
                .ok_or("no changes")?
                .iter()
                .filter_map(|c| Some((c[0].as_str()?.to_string(), c[1].as_f64()? as f32)))
                .collect();
            let text = git(repo, &["show", &format!("{base_commit}:{path}")], None, &[])?;
            let pairs: Vec<(&str, f32)> = changes.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            let edited = cast::edit_file(format, &format!("{text}\n"), &pairs)
                .map_err(|e| format!("{path}: {e}"))?;
            let blob = git(
                repo,
                &["hash-object", "-w", "--stdin"],
                Some(edited.as_bytes()),
                &[],
            )?;
            git(
                repo,
                &[
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    &format!("100644,{blob},{path}"),
                ],
                None,
                &env,
            )?;
        }
        let tree = git(repo, &["write-tree"], None, &env)?;
        let mut msg = format!(
            "Dark magic published: {}\n\n",
            match plan["words"].as_str() {
                Some(w) if !w.is_empty() => w.to_string(),
                _ => "the owner's pick".to_string(),
            }
        );
        for c in plan["casts"].as_array().into_iter().flatten() {
            let changes = c["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    format!(
                        "{} {} -> {}",
                        x[0].as_str().unwrap_or(""),
                        cast::num(x[1].as_f64().unwrap_or(0.0) as f32),
                        cast::num(x[2].as_f64().unwrap_or(0.0) as f32)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            msg.push_str(&format!(
                "- cast {} by {}: \"{}\" on {}{}: {changes}\n",
                c["id"],
                c["by"].as_str().unwrap_or(""),
                c["words"].as_str().unwrap_or(""),
                c["what"].as_str().unwrap_or(""),
                if c["default_for_kind"] == true {
                    format!(
                        ", made the default for every {}",
                        c["kind"].as_str().unwrap_or("")
                    )
                } else {
                    String::new()
                },
            ));
        }
        msg.push_str("\nWritten by the game's publish step (D-203); not merged, not deployed.\n");
        let commit = git(
            repo,
            &["commit-tree", &tree, "-p", &base_commit, "-F", "-"],
            Some(msg.as_bytes()),
            &[],
        )?;
        let day = today();
        let taken = git(
            repo,
            &[
                "for-each-ref",
                "--format=%(refname)",
                &format!("refs/heads/publish/{day}-*"),
            ],
            None,
            &[],
        )?;
        let n = taken.lines().count() + 1;
        let branch = format!("publish/{day}-{n}");
        // (the empty old value: made only if no such branch is there)
        git(
            repo,
            &["update-ref", &format!("refs/heads/{branch}"), &commit, ""],
            None,
            &[],
        )?;
        Ok(branch)
    })();
    let _ = std::fs::remove_file(&index);
    result
}

/// The repo publishing writes its branches in (`GORYMATTER_PUBLISH_REPO`), and its base branch
/// (`GORYMATTER_PUBLISH_BASE`, master); none: publishing is not set up on this server.
pub(crate) fn publish_repo() -> Option<(PathBuf, String)> {
    let repo = std::env::var_os("GORYMATTER_PUBLISH_REPO").filter(|v| !v.is_empty())?;
    let base = std::env::var("GORYMATTER_PUBLISH_BASE")
        .ok()
        .filter(|b| !b.trim().is_empty())
        .unwrap_or_else(|| "master".into());
    Some((PathBuf::from(repo), base))
}
