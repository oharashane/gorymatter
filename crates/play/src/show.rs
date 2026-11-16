//! Shows on the screens (D-178; the owner, 2026-11-15: "let's utilize these awesome screens in
//! game for some ascii art, and ascii animations, and let's go all out with this, the tesla cars
//! need a screen in center (like the cyber cab already does) that shows some welcome animations,
//! and the race track screens need some animations for when the race starts and ends, like in
//! mario kart, and the city screens need some hl2 big brother watching you and techno fascist
//! messages from the robots").
//!
//! - **Animations are text files** (`screens/*.txt`, `gmat::anim`): frames, their times, their
//!   colours, values to fill in. The pages are given the folder once, gzipped (`/anims/<key>.json`,
//!   a new key and an `anims` event when a file changes), and a showing is only its name, the tick
//!   it began and its values (`screen::Play`): each page plays the frames from the server's tick.
//! - **The race's**: from the start switch, every board of the track (the gantry and its low
//!   lights, the leaderboard, the timing tower, the record board, the robot race's board, the photo
//!   board until the finish) plays the race's own count: `race-ready` the 5 s before the reds,
//!   `race-count` with the reds (READY and SET, then 3, 2, 1 big, the lamps lighting one a second as
//!   the gantry's always have), `race-go` at the go; as the winner crosses, `race-finish` (a
//!   chequered flag, the winner's name big, the time, a celebration), and as the race ends
//!   `race-results` (the places and times). A new lap record flashes `lap-record` on them.
//! - **The robots' broadcast**: the billboard downtown and the screens made here at the first step
//!   (the court house's roof, the hospital's front over the fountain where players start, two
//!   gantries over the ring highway, a screen each way on each) turn between their own pages and
//!   the robots': an animation (the watching eye that turns to the nearest player, a robot's face,
//!   a citizen scan, the compliance index, the tower, the stand-by card, a news ticker), then a
//!   message from `screens/broadcast.txt` with the world's live numbers filled in. Every five
//!   minutes every city screen shows the eye at once. The deaths board keeps most of the
//!   billboard's minute.
//! - **The Tesla-like cars' centre screens** (the roadster, the police roadster, the cyber truck):
//!   the page draws a screen in the middle of the dash; the server says when to play a welcome on
//!   it (the key on: `welcome-<model>` with the driver's name and the battery; getting in with it
//!   off: `car-wake`), and the page draws the car's own read-outs from the snapshot after. The
//!   cybercab's screen plays `welcome-cab` as a rider gets in, before its list of places.
//! - **Shot out**, a screen goes dark; one that stands itself up again a minute later boots
//!   (`boot`), naming who shot it. Stood still in front of a broadcast screen staring it down for
//!   20 s, a player gets the robots' `staredown`.
//!
//! Nothing here draws from the game's random numbers: every choice is a hash of the tick's minute
//! and the screen's number.

use super::*;
use screen::{COLS, Feed, LINES, Play, Row, fit, ink};

/// The models with a screen in the middle of the dash (the cybercab's is its own, D-148).
pub(crate) const CENTRE_SCREENS: [&str; 3] = ["roadster", "roadcop", "cyber"];

/// Where a broadcast screen stands, for its own pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// On the court house's roof, to the street.
    Court,
    /// On the hospital's front, over the fountain where players start.
    Hospital,
    /// On a gantry over the ring highway, one each way.
    Highway,
}

/// The broadcast's animations between its messages (each `screens/<name>.txt`).
pub(crate) const BROADCAST: [&str; 10] = [
    "eye",
    "robot",
    "scan",
    "compliance",
    "tower",
    "standby",
    "ticker",
    // (the town as a stage, D-178's addition; the owner: "a truman show vibe too")
    "on-air",
    "sky",
    "clapper",
];
/// The broadcast's minute: when each part of it shows, seconds into it (from, to), on the
/// billboard and on the other city screens.
const BILLBOARD_PARTS: [(u64, u64, Part); 2] = [(36, 46, Part::Anim), (46, 60, Part::Message)];
const SCREEN_PARTS: [(u64, u64, Part); 3] = [
    (16, 27, Part::Anim),
    (27, 39, Part::Message),
    (48, 60, Part::Message),
];
const MINUTE: u64 = 60;
/// Every city screen shows the eye at once this often, for this long (s).
const SIMULCAST: u64 = 300;
const SIMULCAST_FOR: u64 = 12;
/// A stare-down: within this far (m) in front of a broadcast screen, still, looking at it within
/// this angle (degrees), this long (s).
const STARE_NEAR: f32 = 25.0;
const STARE_CONE: f32 = 12.0;
const STARE_FOR: u64 = 20;
/// The nearest player is named on a screen within this far (m).
const NAME_NEAR: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Anim,
    Message,
}

/// What the shows keep.
#[derive(Default)]
pub(crate) struct Shows {
    /// The last new lap record's flash.
    pub(crate) record: Option<Play>,
    /// The last race's winner, for the broadcast.
    pub(crate) last_winner: Option<String>,
    /// The centre screens' showings, by vehicle.
    pub(crate) cars: Vec<(usize, Play)>,
    /// Screens stood up again, and when (their `boot`).
    pub(crate) booted: Vec<(usize, u64)>,
    /// Who last shot each screen out (its number, their id).
    pub(crate) vandals: Vec<(usize, u32)>,
    /// Who is staring which screen down since when (the screen, their id, the tick); and the
    /// stare-downs won (the screen, the tick, their name).
    pub(crate) stares: Vec<(usize, u32, u64)>,
    pub(crate) stared: Vec<(usize, u64, String)>,
    /// The centre screens' map's key as last made (D-178's addition, `map.rs`).
    pub(crate) map_key: String,
    /// The broadcast screens' things as made at the first step (for the tests).
    pub(crate) made: Vec<(city::Thing, Vec3, Vec<usize>)>,
}

/// How a race with the robot came out, as the boards tell it (D-178's addition).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Verdict {
    /// No robot in it, or nobody over the line yet: as it was.
    Plain,
    /// The robot over the line first.
    Robot,
    /// A player over the line first and the robot not yet: the review's end at this tick.
    Pending(u64),
    /// A player first by no more than `CLOSE` of their time: the robot claims the win, from the
    /// tick it crossed.
    Claimed(u64),
    /// A player first by more: the result under review, from this tick. Never a congratulation.
    Review(u64),
}

/// A player's win over the robot that the robot claims (D-178's addition): by no more than this
/// share of the player's time (1.5%: 0.75 s on a lap of 50 s, the roadster's on hard; 2.25 s over
/// three laps of 150 s).
pub(crate) const CLOSE: f64 = 0.015;

/// The time the robot claims, a hundredth under the player's `ticks` (as `laps::lap_time` reads).
pub(crate) fn claimed_time(ticks: f64) -> String {
    let cs = ((ticks * 100.0 / 60.0).round() as i64 - 1).max(0) as u64;
    format!("{}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// A hash of a few numbers (FNV-1a over their bytes): the broadcast's choices.
fn mix(parts: &[u64]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts {
        for b in p.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// Whether a feed is the race track's, and whether it shows the race's end (the photo board's
/// screens show the photo then).
fn racey(feed: Feed) -> Option<bool> {
    match feed {
        Feed::Laps | Feed::Records | Feed::Timing | Feed::Lights | Feed::Rival => Some(true),
        Feed::PhotoTop | Feed::PhotoSide => Some(false),
        _ => None,
    }
}

impl Game {
    /// Each tick (from `tend_screens`): every screen's showing, the race's on its tick and the
    /// city's each second; a change sent to everyone as a `screen` event with its `play`. The
    /// library read again when a file of `screens/` changed (each 10 s), and the pages told.
    pub(crate) fn tend_shows(&mut self) {
        if self.tick % 600 == 0 {
            if let Some(l) = gmat::anim::refresh() {
                println!(
                    "play: screens/ read again: {} animations, {} messages",
                    l.anims.len(),
                    l.messages.len()
                );
                self.event("anims", Vec3::ZERO, json!({"key": l.key}));
            }
        }
        if self.tick % 60 == 0 {
            self.tend_stares();
            self.shows.cars.retain(|(_, p)| p.running(self.tick));
            let tick = self.tick;
            self.shows.booted.retain(|(_, t)| tick < t + 60 * 30);
        }
        if self.screens.is_empty() {
            return;
        }
        let race = self.race_show();
        let second = self.tick % 60 == 0;
        for i in 0..self.screens.len() {
            let s = &self.screens[i];
            if s.dead || s.dark {
                continue;
            }
            let city = matches!(s.feed, Feed::Deaths | Feed::Broadcast(_));
            let booted = self.shows.booted.iter().any(|(k, _)| *k == i);
            if !(racey(s.feed).is_some() || (city && second) || booted) {
                continue;
            }
            let want = self.want_play(i, &race);
            let cur = &self.screens[i].play;
            let changed = match (cur, &want) {
                (None, None) => false,
                (Some(a), Some(b)) => !a.same(b),
                _ => true,
            };
            if changed {
                let at = self.screens[i].at;
                let msg = json!({"i": i, "play": want.as_ref().map_or(Value::Null, |p| p.json())});
                self.screens[i].play = want;
                self.event("screen", at, msg);
            }
        }
    }

    /// What screen `i` should show now over its rows, if anything.
    fn want_play(&self, i: usize, race: &(Option<Play>, Option<Play>)) -> Option<Play> {
        let cur = self.screens[i].play.as_ref();
        let s = &self.screens[i];
        // stood up again: it boots first
        if let Some(&(_, t)) = self.shows.booted.iter().rev().find(|(k, _)| *k == i) {
            let vandal = self
                .shows
                .vandals
                .iter()
                .find(|(k, _)| *k == i)
                .and_then(|(_, by)| self.players.iter().find(|p| p.id == *by))
                .map_or("PERSON OR PERSONS UNKNOWN".to_string(), |p| {
                    p.name.to_uppercase()
                });
            let p = Play::new("boot", t).with("vandal", vandal);
            if p.running(self.tick) {
                return Some(p);
            }
        }
        match racey(s.feed) {
            Some(true) => race.0.clone(),
            Some(false) => race.1.clone(),
            None if matches!(s.feed, Feed::Deaths | Feed::Broadcast(_)) => self.city_show(i, cur),
            None => None,
        }
    }

    /// How a race with the robot came out, as the boards tell it (D-178's addition; the owner,
    /// 2026-11-15: "even races, it should always record real times for players but i'd be ok with
    /// robots cheating, in case of a close finish, claiming that it won, and any evidence otherwise
    /// was just a glitch that had been resolved"): the verdict, the first over the line and the
    /// robot (indices into the race's entrants).
    pub(crate) fn verdict(&self) -> (Verdict, Option<usize>, Option<usize>) {
        let r = &self.race;
        let first = (0..r.entrants.len())
            .filter(|&i| r.entrants[i].finish.is_some())
            .min_by(|&a, &b| {
                r.entrants[a]
                    .finish
                    .unwrap_or(f64::MAX)
                    .total_cmp(&r.entrants[b].finish.unwrap_or(f64::MAX))
            });
        let robot = r
            .entrants
            .iter()
            .position(|e| e.id == crate::rival::ROBOT_ID);
        let (Some(f), Some(rb), Some(go)) = (first, robot, r.went_at) else {
            return (Verdict::Plain, first, robot);
        };
        if f == rb {
            return (Verdict::Robot, first, robot);
        }
        let pf = r.entrants[f].finish.unwrap_or(0.0);
        let margin = pf * CLOSE;
        let deadline = go + (pf + margin).ceil() as u64;
        let e = &r.entrants[rb];
        let v = match e.finish.filter(|_| !e.out) {
            Some(rf) if rf - pf <= margin => Verdict::Claimed(go + rf.ceil() as u64),
            Some(_) => Verdict::Review(deadline),
            // (crashed out: nothing to claim with)
            None if e.out => Verdict::Review(r.won_at.unwrap_or(deadline)),
            None if self.tick < deadline => Verdict::Pending(deadline),
            None => Verdict::Review(deadline),
        };
        (v, first, robot)
    }

    /// The race's winner as the boards and the broadcast give it: the robot's claim stands.
    pub(crate) fn claimed_winner(&self) -> Option<String> {
        let (v, first, robot) = self.verdict();
        let i = match v {
            Verdict::Robot | Verdict::Claimed(_) => robot,
            _ => first,
        }?;
        Some(self.race.entrants[i].name.clone())
    }

    /// The race's showings on the track's boards now: the boards' and the photo board's (the same
    /// before the go; after it the photo board shows its photo, or, while the robot's claim stands,
    /// the photo breaking up).
    fn race_show(&self) -> (Option<Play>, Option<Play>) {
        use race::Phase;
        let tick = self.tick;
        let r = &self.race;
        let lib = gmat::anim::library();
        let len = |n: &str| lib.ticks(n).unwrap_or(0);
        let laps = |n: u32| format!("{n} {}", if n == 1 { "LAP" } else { "LAPS" });
        let (verdict, first, _) = self.verdict();
        let t = |f: f64| laps::lap_time(f.round() as u64);
        // the winner's finish: as it was; a review (a player first, the robot awaited); the robot's
        // claim; or under review
        let finish = r.won_at.zip(first).map(|(w, f)| {
            let e = &r.entrants[f];
            let pf = e.finish.unwrap_or(0.0);
            let car = laps::label(e.model).to_uppercase();
            match verdict {
                Verdict::Pending(_) => Play::new("race-photo", w),
                Verdict::Claimed(at) => Play::new("race-claim", at)
                    .with("player", e.name.to_uppercase())
                    .with("ptime", t(pf))
                    .with("rtime", claimed_time(pf))
                    .with("car", car),
                Verdict::Review(at) => Play::new("race-review", at)
                    .with("player", e.name.to_uppercase())
                    .with("ptime", t(pf))
                    .with("car", car),
                Verdict::Plain | Verdict::Robot => Play::new("race-finish", w)
                    .with("winner", e.name.to_uppercase())
                    .with("car", car)
                    .with("time", t(pf)),
            }
        });
        let claimed = matches!(verdict, Verdict::Claimed(_));
        let claim_at = match verdict {
            Verdict::Claimed(at) => at,
            _ => 0,
        };
        let glitch = || claimed.then(|| Play::new("photo-glitch", claim_at));
        let both = |p: Play| (Some(p.clone()), Some(p));
        let shown = match r.phase() {
            Phase::Waiting(t0) => {
                let n = if r.robot {
                    self.rival_laps()
                } else {
                    self.next_laps()
                };
                both(Play::new("race-ready", t0).with("laps", laps(n)))
            }
            Phase::Lights(l0) => both(Play::new("race-count", l0)),
            Phase::Racing(go) => {
                let p = Play::new("race-go", go).with("laps", laps(r.laps));
                if p.running(tick) {
                    both(p)
                } else {
                    // (a pending review loops until it is decided; a finish from its own tick)
                    let f = finish
                        .filter(|p| tick >= p.t0 && (p.anim == "race-photo" || p.running(tick)));
                    (f, glitch().filter(|_| tick >= claim_at))
                }
            }
            Phase::Done(d) => {
                // (the finish plays out first: a race of one ends as its winner crosses)
                if let Some(f) = finish.as_ref().filter(|p| p.running(tick)) {
                    return (Some(f.clone()), glitch());
                }
                let from = finish.as_ref().map_or(d, |f| d.max(f.t0 + len(&f.anim)));
                let title = match verdict {
                    Verdict::Claimed(_) => format!("RACE {} · OFFICIAL", r.count),
                    Verdict::Review(_) => format!("RACE {} · PROVISIONAL", r.count),
                    _ => format!("RACE {}", r.count),
                };
                let mut p = Play::new("race-results", from).with("race", title);
                let mut order = self.race_order_pub();
                // (the robot's claim: first, a hundredth under the player it claims to have beaten)
                if let (true, Some(f)) = (claimed, first) {
                    if let Some(k) = order
                        .iter()
                        .position(|&i| r.entrants[i].id == crate::rival::ROBOT_ID)
                    {
                        let rb = order.remove(k);
                        let at = order.iter().position(|&i| i == f).unwrap_or(0);
                        order.insert(at, rb);
                    }
                }
                let first_time = first.and_then(|f| r.entrants[f].finish).unwrap_or(0.0);
                for k in 0..6 {
                    let line = match order.get(k).map(|&i| &r.entrants[i]) {
                        Some(e) => {
                            let time = match e.finish {
                                _ if claimed && e.id == crate::rival::ROBOT_ID => {
                                    claimed_time(first_time)
                                }
                                Some(f) => t(f),
                                None if e.out => "OUT".into(),
                                None => "DNF".into(),
                            };
                            format!(
                                "{} {:<12} {:<11} {:>8}",
                                k + 1,
                                fit(e.name.to_uppercase(), 12),
                                fit(laps::label(e.model).to_uppercase(), 11),
                                time
                            )
                        }
                        None => String::new(),
                    };
                    p = p.with(&format!("p{}", k + 1), line);
                }
                if p.running(tick) {
                    (Some(p), glitch())
                } else if claimed {
                    // (and then the glitch that never was, resolved)
                    let q = Play::new("race-resolved", from + len("race-results"))
                        .with("rtime", claimed_time(first_time));
                    if q.running(tick) {
                        (Some(q), glitch())
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                }
            }
            // (the reds out on nobody: the boards say GO all the same, and that nobody went)
            Phase::Idle => match r
                .went_at
                .map(|w| Play::new("race-go", w).with("laps", "NOBODY ON THE GRID"))
                .filter(|p| p.running(tick))
            {
                Some(p) => both(p),
                None => (None, None),
            },
        };
        if shown.0.is_some() {
            return shown;
        }
        let rec = self
            .shows
            .record
            .as_ref()
            .filter(|p| p.running(tick))
            .cloned();
        (rec, shown.1)
    }

    /// The robots' broadcast on city screen `i` now: an animation or a message in its part of the
    /// minute, the eye on every screen at once every `SIMULCAST` s, a stare-down won; else its own
    /// rows.
    fn city_show(&self, i: usize, cur: Option<&Play>) -> Option<Play> {
        let lib = gmat::anim::library();
        let s = self.tick / 60;
        if let Some((_, t, name)) = self.shows.stared.iter().rev().find(|(k, _, _)| *k == i) {
            let p = Play::new("staredown", *t).with("player", name.clone());
            if p.running(self.tick) {
                return Some(p);
            }
        }
        if s >= SIMULCAST && s % SIMULCAST < SIMULCAST_FOR {
            let t0 = (s - s % SIMULCAST) * 60;
            return Some(self.anim_play("watching", t0, i, &lib));
        }
        let (parts, off): (&[(u64, u64, Part)], u64) = match self.screens[i].feed {
            Feed::Deaths => (&BILLBOARD_PARTS, 0),
            _ => (&SCREEN_PARTS, (i as u64 * 23) % MINUTE),
        };
        let t = s + off;
        let (minute, at) = (t / MINUTE, t % MINUTE);
        let &(from, _, part) = parts.iter().find(|(a, b, _)| (*a..*b).contains(&at))?;
        // (a part begun before the world did began with it)
        let start = s.saturating_sub(at - from);
        let t0 = start * 60;
        // (the part's showing chosen at its start stands until the part ends: its message's values
        // are taken once)
        if let Some(c) = cur.filter(|c| {
            c.t0 == t0
                && match part {
                    Part::Anim => BROADCAST.contains(&c.anim.as_str()),
                    Part::Message => c.anim.starts_with("msg-"),
                }
        }) {
            return Some(c.clone());
        }
        let seed = mix(&[minute, i as u64, from]);
        match part {
            Part::Anim => {
                let names: Vec<&str> = BROADCAST
                    .iter()
                    .copied()
                    .filter(|n| lib.anims.contains_key(*n))
                    .collect();
                if names.is_empty() {
                    return None;
                }
                let mut name = names[(seed % names.len() as u64) as usize];
                // (for pictures, `PLAY_BROADCAST_DEMO=eye`: that one every time)
                let forced = std::env::var("PLAY_BROADCAST_DEMO").ok();
                if let Some(f) = forced.as_deref().filter(|f| lib.anims.contains_key(*f)) {
                    name = f;
                }
                Some(self.anim_play(name, t0, i, &lib))
            }
            Part::Message => {
                let ok: Vec<&gmat::anim::Message> = lib
                    .messages
                    .iter()
                    .filter(|m| m.needs().iter().all(|v| self.fact(v, i).is_some()))
                    .filter(|m| m.kind != "joke" || seed % 7 == 0)
                    .collect();
                if ok.is_empty() {
                    return None;
                }
                let m = ok[(seed / 7 % ok.len() as u64) as usize];
                let fill = |text: &str| {
                    let mut out = text.to_string();
                    for v in gmat::anim::placeholders(text) {
                        let val = self.fact(&v, i).unwrap_or_default();
                        out = out.replace(&format!("{{{v}}}"), &val);
                    }
                    out
                };
                Some(
                    Play::new(&format!("msg-{}", m.kind), t0)
                        .with("head", fill(&m.head))
                        .with("text", fill(&m.text)),
                )
            }
        }
    }

    /// Animation `name` from `t0` on screen `i`, given the values its file asks for.
    fn anim_play(&self, name: &str, t0: u64, i: usize, lib: &gmat::anim::Library) -> Play {
        let mut p = Play::new(name, t0);
        if let Some(a) = lib.anims.get(name) {
            for v in &a.vars {
                p = p.with(v, self.fact(v, i).unwrap_or_default());
            }
        }
        p
    }

    /// A live number or name for the broadcast, as screen `i` would say it; none if there is
    /// nothing to say (no one here, no race run yet).
    pub(crate) fn fact(&self, name: &str, i: usize) -> Option<String> {
        // (the counters and the board only for the values that need them: both are copied whole)
        let w = |k: &str| self.stats.counts().world.get(k).copied().unwrap_or(0.0);
        let board = || self.stats.board(&[]);
        Some(match name {
            "player" => self.nearest_name(i)?,
            "citizen" => self
                .nearest_name(i)
                .unwrap_or_else(|| "CITIZEN".to_string()),
            "players" => self.players.len().to_string(),
            "zombies" => self
                .zombies
                .iter()
                .filter(|z| !z.gibbed && z.brain.is_some() && z.died == 0)
                .count()
                .to_string(),
            "killed" => {
                let counts = self.stats.counts();
                let n: f64 = [
                    "zombies_car",
                    "zombies_gun",
                    "zombies_sword",
                    "zombies_blast",
                    "zombies_stuck",
                    "zombies_other",
                ]
                .iter()
                .map(|k| counts.world.get(*k).copied().unwrap_or(0.0))
                .sum();
                format!("{n:.0}")
            }
            "deaths" => board()
                .iter()
                .map(|(_, d)| d.total() as u64)
                .sum::<u64>()
                .to_string(),
            "leader" => board()
                .iter()
                .find(|(_, d)| d.total() > 0)
                .map(|(n, _)| n.to_uppercase())?,
            "vehicles" => self.vehicles_standing().to_string(),
            "moving" => self
                .vehs
                .iter()
                .filter(|v| {
                    self.world
                        .body(v.built.chassis)
                        .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() > 2.0)
                })
                .count()
                .to_string(),
            "cabs" => self
                .cabs
                .cabs
                .iter()
                .filter(|c| c.slot.is_some())
                .count()
                .to_string(),
            "spiders" => self
                .spiders
                .iter()
                .filter(|s| s.dead.is_none())
                .count()
                .to_string(),
            "shots" => format!("{:.0}", w("shots")),
            "walked" => format!("{:.1}", w("walked_m") / 1000.0),
            "driven" => format!("{:.1}", w("driven_m") / 1000.0),
            "record" => {
                let l = self.records.by_model().into_iter().next()?;
                format!(
                    "{} {} BY {}",
                    laps::label(&l.model).to_uppercase(),
                    laps::lap_time(l.ticks),
                    l.name.to_uppercase()
                )
            }
            "winner" => self.shows.last_winner.clone()?.to_uppercase(),
            "uptime" => (self.lab.health.up_secs / 3600).to_string(),
            "moon" => if self.settings.moon < 0.6 {
                "UP"
            } else {
                "DOWN"
            }
            .to_string(),
            "news" => {
                let mut v = vec![
                    format!(
                        "{} CITIZENS PRESENT",
                        self.fact("players", i).unwrap_or_default()
                    ),
                    format!(
                        "{} ZOMBIES AT LARGE",
                        self.fact("zombies", i).unwrap_or_default()
                    ),
                    format!(
                        "{} RETIRED SINCE RECORDS BEGAN",
                        self.fact("killed", i).unwrap_or_default()
                    ),
                    format!(
                        "{} VEHICLES ON FILE, {} IN MOTION",
                        self.fact("vehicles", i).unwrap_or_default(),
                        self.fact("moving", i).unwrap_or_default()
                    ),
                    format!(
                        "{} CITIZEN DEATHS RECORDED, ALL FORGIVEN",
                        self.fact("deaths", i).unwrap_or_default()
                    ),
                ];
                if let Some(r) = self.fact("record", i) {
                    v.push(format!("FASTEST LAP: {r}"));
                }
                if let Some(wn) = self.fact("winner", i) {
                    v.push(format!("LAST RACE WON BY {wn}"));
                }
                v.push(format!(
                    "{} SHOTS FIRED, EACH ONE NOTED",
                    self.fact("shots", i).unwrap_or_default()
                ));
                v.join("  +++  ")
            }
            _ => return None,
        })
    }

    /// The name of the player nearest screen `i` within `NAME_NEAR` m, upper case; else the first
    /// named player here by name; none with nobody here.
    fn nearest_name(&self, i: usize) -> Option<String> {
        let at = self.screens.get(i).map_or(Vec3::ZERO, |s| s.at);
        let near = (0..self.players.len())
            .filter_map(|k| self.player_at(k).map(|p| (k, p.distance(at))))
            .filter(|&(_, d)| d < NAME_NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
            .map(|(k, _)| k);
        let k = near.or_else(|| {
            (0..self.players.len()).min_by(|&a, &b| self.players[a].name.cmp(&self.players[b].name))
        })?;
        Some(self.players[k].name.to_uppercase())
    }

    /// Once a second: who stands still in front of a broadcast screen looking at it; held
    /// `STARE_FOR` s, the robots concede (`staredown`).
    fn tend_stares(&mut self) {
        let mut now: Vec<(usize, u32)> = Vec::new();
        for (i, s) in self.screens.iter().enumerate() {
            if s.dead || s.dark || !matches!(s.feed, Feed::Broadcast(_) | Feed::Deaths) {
                continue;
            }
            for k in 0..self.players.len() {
                let p = &self.players[k];
                if !matches!(p.mode, Mode::Walk) || p.vel.with_y(0.0).length() > 0.3 {
                    continue;
                }
                let Some(at) = self.player_at(k) else {
                    continue;
                };
                let to = (s.at - at).with_y(0.0);
                let d = to.length();
                if d > STARE_NEAR || d < 1.0 || s.out.dot(-to / d) < 0.3 {
                    continue;
                }
                let look = Vec3::new(-p.input.yaw.sin(), 0.0, -p.input.yaw.cos());
                if look.dot(to / d) > STARE_CONE.to_radians().cos() {
                    now.push((i, p.id));
                }
            }
        }
        let tick = self.tick;
        self.shows
            .stares
            .retain(|(i, id, _)| now.contains(&(*i, *id)));
        for (i, id) in now {
            if !self
                .shows
                .stares
                .iter()
                .any(|(a, b, _)| *a == i && *b == id)
            {
                self.shows.stares.push((i, id, tick));
            }
        }
        let won: Vec<(usize, u32)> = self
            .shows
            .stares
            .iter()
            .filter(|(_, _, t)| tick >= t + STARE_FOR * 60)
            .map(|(i, id, _)| (*i, *id))
            .collect();
        for (i, id) in won {
            self.shows.stares.retain(|(a, b, _)| !(*a == i && *b == id));
            let name = self
                .players
                .iter()
                .find(|p| p.id == id)
                .map_or(String::new(), |p| p.name.to_uppercase());
            println!("play: {name} stared down screen {i}");
            self.shows.stared.retain(|(k, _, _)| *k != i);
            self.shows.stared.push((i, tick, name));
        }
    }

    // ------------------------------------------------------------ the cars' centre screens
    /// Vehicle `slot`'s centre screen plays `p` (an event to everyone, kept for a page joining).
    pub(crate) fn car_play(&mut self, slot: usize, p: Play) {
        self.shows.cars.retain(|(s, _)| *s != slot);
        let at = self.body_at(self.vehs[slot].built.chassis);
        self.event("carscreen", at, json!({"veh": slot, "play": p.json()}));
        self.shows.cars.push((slot, p));
    }

    /// The key on in vehicle `slot` by player `by`: a car with a centre screen plays its welcome,
    /// with the driver's name and its battery.
    pub(crate) fn car_welcome(&mut self, slot: usize, by: Option<u32>) {
        let model = self.vehs[slot].model;
        if !CENTRE_SCREENS.contains(&model) {
            return;
        }
        let Some(name) = by.and_then(|id| self.players.iter().find(|p| p.id == id)) else {
            return;
        };
        let name = name.name.to_uppercase();
        let batt = (self.vehs[slot].battery.charge * 100.0).round() as i32;
        let p = Play::new(&format!("welcome-{model}"), self.tick)
            .with("name", name)
            .with("batt", batt.to_string());
        self.car_play(slot, p);
    }

    /// Player `k` sat at the wheel of vehicle `slot`: one with a centre screen wakes (its key off)
    /// or welcomes them (its motor already on).
    pub(crate) fn car_seated(&mut self, k: usize, slot: usize) {
        let model = self.vehs[slot].model;
        if !CENTRE_SCREENS.contains(&model) {
            return;
        }
        let id = self.players[k].id;
        if self.vehs[slot].ign.run == ignition::Run::Off {
            let p = Play::new("car-wake", self.tick)
                .with("name", self.players[k].name.to_uppercase())
                .with("model", laps::label(model).to_uppercase());
            self.car_play(slot, p);
        } else {
            self.car_welcome(slot, Some(id));
        }
    }

    /// The centre screens' showings still running, as a page joining reads them.
    pub(crate) fn car_plays_json(&self) -> Value {
        Value::Array(
            self.shows
                .cars
                .iter()
                .filter(|(_, p)| p.running(self.tick))
                .map(|(s, p)| json!({"veh": s, "play": p.json()}))
                .collect(),
        )
    }

    // ------------------------------------------------------------ the broadcast's own pages
    /// A broadcast screen's own pages: the court house's notices, the hospital's admissions, the
    /// highway's traffic.
    pub(crate) fn broadcast_pages(&self, spot: Spot) -> Vec<Vec<Row>> {
        use ink::*;
        let title = |right: &str| {
            (
                PINK,
                format!(" CITY OF GORY MATTER{:>w$}", right, w = COLS - 20),
            )
        };
        let line = |label: &str, v: String| (WHITE, format!("  {:<26}{:>10}", label, v));
        let f = |k: &str| self.fact(k, usize::MAX).unwrap_or_else(|| "-".into());
        let mut rows: Vec<Row> = Vec::new();
        match spot {
            Spot::Court => {
                rows.push(title("NOTICES"));
                rows.push((BRIGHT_CYAN, " THE ADMINISTRATION REPORTS".into()));
                rows.push((BLACK, String::new()));
                rows.push(line("citizens present", f("players")));
                rows.push(line("zombies at large", f("zombies")));
                rows.push(line("zombies retired", f("killed")));
                rows.push(line("spiders tolerated", f("spiders")));
                rows.push(line("vehicles on file", f("vehicles")));
                rows.push(line("cybercabs in service", f("cabs")));
                rows.push(line("hours of order", f("uptime")));
                rows.push(line("the moon", f("moon")));
                rows.push((BLACK, String::new()));
                rows.push((BRIGHT_CYAN, " THE RULES ARE INSIDE".into()));
                rows.push((GREY, "  any citizen may change them".into()));
                rows.push((GREY, "  every change is appreciated".into()));
            }
            Spot::Hospital => {
                rows.push(title("ADMISSIONS"));
                rows.push((BRIGHT_CYAN, " TONIGHT'S PATIENTS".into()));
                rows.push((BLACK, String::new()));
                let board = self.stats.board(&[]);
                let mut all = stats::Deaths::default();
                for (_, d) in &board {
                    all = stats::Deaths {
                        creature: all.creature.saturating_add(d.creature),
                        car: all.car.saturating_add(d.car),
                        gun: all.gun.saturating_add(d.gun),
                        other: all.other.saturating_add(d.other),
                    };
                }
                rows.push(line("bitten or torn", all.creature.to_string()));
                rows.push(line("struck by vehicles", all.car.to_string()));
                rows.push(line("shot", all.gun.to_string()));
                rows.push(line("other misadventure", all.other.to_string()));
                rows.push(line("all of it", all.total().to_string()));
                rows.push((BLACK, String::new()));
                rows.push((
                    YELLOW,
                    format!(
                        "  FREQUENT PATIENT: {}",
                        self.fact("leader", usize::MAX)
                            .unwrap_or_else(|| "NONE".into())
                    ),
                ));
                rows.push((BLACK, String::new()));
                rows.push((BRIGHT_GREEN, " BEDS AVAILABLE: ALL OF THEM".into()));
                rows.push((GREY, "  the dead start again inside".into()));
                rows.push((GREY, "  helipad on the roof heals".into()));
            }
            Spot::Highway => {
                rows.push(title("TRAFFIC"));
                rows.push((BRIGHT_CYAN, " THE RING ROAD".into()));
                rows.push((BLACK, String::new()));
                rows.push(line("vehicles in motion", f("moving")));
                rows.push(line("vehicles on file", f("vehicles")));
                rows.push(line("cybercabs in service", f("cabs")));
                rows.push(line("zombies on foot", f("zombies")));
                rows.push((BLACK, String::new()));
                rows.push((YELLOW, " SPEED LIMIT: ENFORCED".into()));
                rows.push((GREY, "  by the self-driving vehicles".into()));
                rows.push((BLACK, String::new()));
                rows.push((BRIGHT_CYAN, " FASTEST LAP ON THE TRACK".into()));
                rows.push((
                    WHITE,
                    format!(
                        "  {}",
                        self.fact("record", usize::MAX)
                            .unwrap_or_else(|| "none yet".into())
                    ),
                ));
            }
        }
        while rows.len() < LINES - 1 {
            rows.push((BLACK, String::new()));
        }
        rows.truncate(LINES - 1);
        rows.push((DARK, " THE CITY THANKS YOU FOR YOUR CALM".into()));
        vec![rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()]
    }

    // ------------------------------------------------------------ the broadcast's screens
    /// The broadcast's screens (see the module's note), made at the end of the first step after
    /// everything else, the robot race's board included, so every body made before them is made as
    /// it was: the court house's roof, the hospital's front, two gantries over the ring highway.
    /// `PLAY_NO_BROADCAST=1` leaves them out.
    pub(crate) fn make_broadcast(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_BROADCAST").is_some() {
            return Ok(());
        }
        // the court house's roof: a screen on two short legs over its front wall, to the street
        // (where the court house's block's site set it down, D-180's stage 4)
        let [_, z0, x1, z1] = city::COURT;
        let site = self.city.sites.court;
        let roof = site.point(Vec3::new(x1 + 2.0, 0.0, (z0 + z1) / 2.0));
        let y = self.floor_at(roof.x, roof.z, 30.0);
        self.broadcast_thing(
            city::Thing::BroadcastRoof,
            roof.with_y(y),
            site.way(Vec3::X),
            &[(0.0, 4.3, 0.36)],
            [6.4, 4.8],
            Spot::Court,
        )?;
        // the hospital's front, south of its name, over the fountain where players start
        if let Some(h) = self.city.hospital.clone() {
            let out = Vec3::new(-h.facing.sin(), 0.0, -h.facing.cos());
            let at = Vec3::new(h.doors[0], 6.9, h.doors[2]) - Vec3::new(out.z, 0.0, -out.x) * 7.5;
            self.broadcast_thing(
                city::Thing::BroadcastWall,
                at,
                out,
                &[(0.0, 0.0, 0.42)],
                [4.8, 3.6],
                Spot::Hospital,
            )?;
        }
        // two gantries over the ring highway, away from the north straight's bridge and its gates
        {
            let (n, _) = city::start_side();
            let h0 = self.city.half + city::HW_VERGE;
            for side in [-n, Vec3::new(n.z, 0.0, -n.x)] {
                let along = Vec3::new(side.z, 0.0, -side.x);
                let mid = side * (h0 + city::HW_WIDTH / 2.0 + 0.45);
                let Some(at) = [60.0f32, 70.0, 50.0, 80.0, 40.0]
                    .iter()
                    .map(|&d| mid + along * d)
                    .find(|&p| self.gantry_clear(p, side))
                else {
                    println!("play: no clear place for a highway gantry on side {side:?}");
                    continue;
                };
                let y = self.floor_at(at.x, at.z, 3.0);
                self.broadcast_thing(
                    city::Thing::HighwayGantry,
                    at.with_y(y),
                    along,
                    &[(0.0, 9.6, 0.32), (0.0, 9.6, -0.32)],
                    [4.8, 3.6],
                    Spot::Highway,
                )?;
            }
        }
        Ok(())
    }

    /// Whether a highway gantry's posts at `at` across `side` stand clear of everything the town
    /// made there (a lamp's post, a sign, a wall).
    fn gantry_clear(&self, at: Vec3, side: Vec3) -> bool {
        let half = GANTRY_SPAN / 2.0;
        [-half, half].iter().all(|&a| {
            let p = at + side * a + Vec3::Y * 4.0;
            let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(0.6, 3.5, 0.6)) else {
                return false;
            };
            let q = oxijolt::CollideShape::new(&shape, v3(p), Quat::IDENTITY.into());
            self.world
                .collide_shape(&q, &QueryFilter::new())
                .map_or(false, |h| h.is_empty())
        })
    }

    /// One broadcast thing of `kind` held at `anchor` facing `out` (flat), its screens at
    /// (across, up, out) in its own frame each `wh` m, on `spot`'s feed.
    fn broadcast_thing(
        &mut self,
        kind: city::Thing,
        anchor: Vec3,
        out: Vec3,
        faces: &[(f32, f32, f32)],
        [w, h]: [f32; 2],
        spot: Spot,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let turn = Quat::from_rotation_y(out.x.atan2(out.z));
        let file = gmat::thing::library().get(kind.file())?;
        let built = file.build(&[])?;
        let shapes: Vec<city::Shaped> = built
            .iter()
            .map(|b| city::Shaped {
                centre: anchor + turn * b.centre,
                half: b.half,
                rot: turn * b.rot,
                cyl: b.cyl,
                slot: b.colour.clone(),
            })
            .collect();
        let mut numbers = Vec::new();
        let signs: Vec<city::Sign> = faces
            .iter()
            .map(|&(a, y, z)| {
                let face = anchor + turn * Vec3::new(a, y, z);
                // (a face toward -z in its frame looks the other way)
                let n = if z < 0.0 { -out } else { out };
                let number = self.screens.len() + numbers.len();
                numbers.push(number);
                city::Sign {
                    x: face.x,
                    y: face.y,
                    z: face.z,
                    nx: n.x,
                    nz: n.z,
                    w,
                    h,
                    text: String::new(),
                    color: "#5ad0ff".into(),
                    state: "screen".into(),
                    ch: city::STEADY,
                    sub: String::new(),
                    screen: Some(number),
                }
            })
            .collect();
        let t = city::ThingProp {
            kind,
            anchor: Some(anchor),
            last: false,
            shapes,
            glows: Vec::new(),
            halos: Vec::new(),
            lights: Vec::new(),
            signs,
            // (on fixed buildings, never on a re-made plot, D-176)
            owner: None,
        };
        let i = self.build_thing(&t, None)?;
        self.hang_screens(&t, self.things[i].body, Feed::Broadcast(spot))?;
        self.shows.made.push((kind, anchor, numbers));
        Ok(())
    }

    /// The race's finishers in order, then those out (for the shows).
    pub(crate) fn race_order_pub(&self) -> Vec<usize> {
        let mut o: Vec<usize> = (0..self.race.entrants.len()).collect();
        o.sort_by(|&a, &b| {
            let (x, y) = (&self.race.entrants[a], &self.race.entrants[b]);
            match (x.finish, y.finish) {
                (Some(p), Some(q)) => p.total_cmp(&q),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => y.laps.cmp(&x.laps),
            }
        });
        o
    }
}

/// A highway gantry's posts apart (m, as `things/highway-gantry.toml`'s `span`): the road's 19.5 m,
/// 1.5 m of verge inside it and 2.4 m to the space between its barrier and the sound wall.
pub(crate) const GANTRY_SPAN: f32 = 23.4;

/// The library as the pages read it, gzipped, if `key` is its key now (made once a key).
pub(crate) fn anims_gz(key: &str) -> Option<std::sync::Arc<Vec<u8>>> {
    use std::io::Write as _;
    static GZ: std::sync::Mutex<Option<(String, std::sync::Arc<Vec<u8>>)>> =
        std::sync::Mutex::new(None);
    let lib = gmat::anim::library();
    if lib.key != key {
        return None;
    }
    let mut g = GZ.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, gz)) = g.as_ref() {
        if k == key {
            return Some(gz.clone());
        }
    }
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(lib.json.as_bytes()).ok()?;
    let gz = std::sync::Arc::new(e.finish().ok()?);
    *g = Some((key.to_string(), gz.clone()));
    Some(gz)
}

impl Game {
    /// For pictures (D-178): `PLAY_WELCOME_DEMO=x,z,heading,model[,secs]` puts the first player at
    /// the wheel of a new `model` at x, z facing `heading` (degrees, 0 along +z) `secs` (5) after
    /// they joined, its key off (its screen wakes), and turns its key on with their hand 3 s later
    /// (its welcome); `cab` for the model gets them into the first cybercab at its rank instead.
    pub(crate) fn welcome_demo(&mut self) {
        static SLOT: std::sync::atomic::AtomicUsize =
            std::sync::atomic::AtomicUsize::new(usize::MAX);
        // (its seconds count from the first player's join, so a page slow to load is there)
        static FIRST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
        if self.players.is_empty() {
            return;
        }
        let first = match FIRST.load(std::sync::atomic::Ordering::Relaxed) {
            u64::MAX => {
                FIRST.store(self.tick, std::sync::atomic::Ordering::Relaxed);
                self.tick
            }
            f => f,
        };
        let since = self.tick - first;
        // (for pictures of the eye, `PLAY_EYE_DEMO=x,z`: the first player set down there at 3 s)
        if let Ok(v) = std::env::var("PLAY_EYE_DEMO") {
            let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if let (Some(&x), Some(&z), 180) = (n.first(), n.get(1), since) {
                let y = self.floor_at(x, z, 3.0);
                self.set_down(0, Vec3::new(x, y + 0.2, z));
                println!("play: the eye demo: the first player set down at {x}, {z}");
            }
        }
        let Ok(v) = std::env::var("PLAY_WELCOME_DEMO") else {
            return;
        };
        let p: Vec<&str> = v.split(',').map(str::trim).collect();
        let num = |i: usize| p.get(i).and_then(|s| s.parse::<f32>().ok());
        let (Some(x), Some(z), Some(heading), Some(model)) = (num(0), num(1), num(2), p.get(3))
        else {
            return;
        };
        let secs = num(4).unwrap_or(5.0);
        let at_tick = (secs * 60.0) as u64;
        // (a cybercab: the first one, at its rank, gets the player in as a rider gets in)
        if since == at_tick && *model == "cab" {
            if let Some(slot) = self.cabs.cabs.first().and_then(|c| c.slot) {
                if let Err(e) = self.enter_vehicle(0, slot) {
                    eprintln!("play: the welcome demo: {e}");
                }
                println!("play: the welcome demo: in the first cybercab");
            }
            return;
        }
        if since == at_tick {
            let m: &'static str = Box::leak(model.to_string().into_boxed_str());
            let Ok(file) = vehicle::load(&self.root.join(vehicle::model_path(m))) else {
                return;
            };
            let at = Vec3::new(x, self.floor_at(x, z, 3.0), z);
            let group = 1 + self.vehs.len() as u32;
            match self.spawn_vehicle(m, file, group, at, heading, false, None) {
                Ok(slot) => {
                    SLOT.store(slot, std::sync::atomic::Ordering::Relaxed);
                    if let Err(e) = self.enter_vehicle(0, slot) {
                        eprintln!("play: the welcome demo: {e}");
                    }
                    println!("play: the welcome demo: in the {m} at {x}, {z}, its key off");
                }
                Err(e) => eprintln!("play: the welcome demo: {e}"),
            }
        }
        if since == at_tick + 180 {
            let slot = SLOT.load(std::sync::atomic::Ordering::Relaxed);
            if slot < self.vehs.len() {
                let id = self.players[0].id;
                self.crank(seats::Car::Jolt(slot), Some(id));
                println!("play: the welcome demo: the key on");
            }
        }
        // (`PLAY_WELCOME_DRIVE=1`: 8 s after the key it is handed over to drive itself, for a
        // picture of its map on the move, D-178's addition)
        if since == at_tick + 660 && std::env::var_os("PLAY_WELCOME_DRIVE").is_some() {
            let slot = SLOT.load(std::sync::atomic::Ordering::Relaxed);
            if slot < self.vehs.len() {
                self.allow_self_drive(slot, true);
                println!("play: the welcome demo: handed over to drive itself");
            }
        }
    }
}
