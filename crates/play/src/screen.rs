//! Screens (D-126; the owner, 2026-11-07: "let's move the death score and some stats to a
//! billboard downtown"): the first is the billboard's (`city::billboard`), showing the deaths
//! board (D-72) and a few of the world's numbers; a TV or a terminal could be another.
//!
//! - **A screen** is a thing with a place, a size in character cells (`cols` by `lines`) and a
//!   feed (`Feed`): what it shows. Its content is rows of text, each with a colour of the page's
//!   sixteen (`ink`), never pixels: the page draws them on a canvas texture with its retro
//!   treatment (a low picture, scanlines, a glow) on the sign of state `screen` that carries the
//!   screen's number (`Sign::screen`), which rides on the billboard's body.
//! - **Only when they change**: once a second the rows are made again from the feed and compared
//!   with what was sent; a difference goes to every page as a `screen` event in the round's
//!   objects message (so the ring and a weird report keep it, D-76), and a page joining gets every
//!   screen's rows in its welcome. A feed that does not fit one screen is cut into pages that
//!   turn every `PAGE_TICKS` (10 s).
//! - **The deaths feed**: pages of the board (a name a row, most deaths first, `NAMES_A_PAGE` a
//!   page, the world's standing numbers under them) and a page of tonight's numbers: zombies
//!   standing, spiders alive, vehicles, players, how long the world has been up, the moon; the
//!   deaths of all time by cause; the tally (zombies killed, shots and hits, distances).
//! - **Shot out**: a round on the billboard's glass (`screen_shot`, from `round_hits`) kills the
//!   screen: a `tear` event with its number (the page's sparks and glass, and it draws the screen
//!   dark), and nothing more is sent for it. The billboard knocked down (its weld giving, D-102)
//!   puts its light out, and the page draws the screen dark with it.

use super::*;

/// A screen's cells: columns across and lines down (the page's picture is 8 by 12 px a cell,
/// 320 by 240).
pub(crate) const COLS: usize = 40;
pub(crate) const LINES: usize = 20;
/// Pages turn every this many ticks (10 s); the rows are made again every this many (1 s).
pub(crate) const PAGE_TICKS: u64 = 600;
const LOOK_EVERY: u64 = 60;
/// The deaths board's names a page.
const NAMES_A_PAGE: usize = 15;

/// The page's sixteen colours, by index (CGA's).
#[allow(dead_code)]
pub(crate) mod ink {
    pub const BLACK: u8 = 0;
    pub const BLUE: u8 = 1;
    pub const GREEN: u8 = 2;
    pub const CYAN: u8 = 3;
    pub const RED: u8 = 4;
    pub const MAGENTA: u8 = 5;
    pub const BROWN: u8 = 6;
    pub const GREY: u8 = 7;
    pub const DARK: u8 = 8;
    pub const BRIGHT_BLUE: u8 = 9;
    pub const BRIGHT_GREEN: u8 = 10;
    pub const BRIGHT_CYAN: u8 = 11;
    pub const BRIGHT_RED: u8 = 12;
    pub const PINK: u8 = 13;
    pub const YELLOW: u8 = 14;
    pub const WHITE: u8 = 15;
}

/// What a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feed {
    /// The deaths board and tonight's numbers.
    Deaths,
    /// The race track's fastest laps and each vehicle's record (D-135, the leaderboard).
    Laps,
    /// Each car's record, then the bests of the players standing near (D-157, the record board
    /// behind the start switch).
    Records,
    /// The race track's laps under way, the last lap set and the record (D-135, the timing
    /// tower).
    Timing,
    /// The race's start lights (D-136, the gantry over the line), looked at every tick.
    Lights,
    /// The photo finish from above and from the side (D-136, the board before race control).
    PhotoTop,
    PhotoSide,
    /// The robot race's board by the pit lane (D-173).
    Rival,
    /// A screen of the robots' broadcast on a building or over the highway (D-178): its own pages
    /// between the robots' animations and messages (`show.rs`).
    Broadcast(crate::show::Spot),
}

/// A showing on a screen (D-178): an animation of `screens/` by name, the tick it began and the
/// values it shows; the pages play its frames themselves from the tick, so a showing is sent once.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Play {
    pub(crate) anim: String,
    pub(crate) t0: u64,
    pub(crate) vars: Vec<(String, String)>,
}

impl Play {
    pub(crate) fn new(anim: &str, t0: u64) -> Play {
        Play {
            anim: anim.to_string(),
            t0,
            vars: Vec::new(),
        }
    }
    /// With value `k` (the animation's `{k}`).
    pub(crate) fn with(mut self, k: &str, v: impl Into<String>) -> Play {
        self.vars.push((k.to_string(), v.into()));
        self
    }
    /// The same showing: the same animation from the same tick (its values were taken then).
    pub(crate) fn same(&self, o: &Play) -> bool {
        self.anim == o.anim && self.t0 == o.t0
    }
    /// Still showing at `tick` (one that loops always is; one with no file never).
    pub(crate) fn running(&self, tick: u64) -> bool {
        gmat::anim::library()
            .ticks(&self.anim)
            .is_some_and(|n| tick >= self.t0 && tick < self.t0.saturating_add(n))
    }
    /// As the page reads it: `{"a": name, "t0": tick, "v": {k: v}}`.
    pub(crate) fn json(&self) -> Value {
        let v: serde_json::Map<String, Value> = self
            .vars
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        json!({"a": self.anim, "t0": self.t0, "v": v})
    }
}

/// A row: its colour (`ink`) and its text, at most `cols` characters.
pub(crate) type Row = (u8, String);

/// A screen in the world.
pub(crate) struct Screen {
    pub(crate) feed: Feed,
    pub(crate) cols: usize,
    pub(crate) lines: usize,
    /// Its face's middle as made, for its events.
    pub(crate) at: Vec3,
    /// The rows as last sent.
    pub(crate) rows: Vec<Row>,
    /// Which page of the feed is up.
    pub(crate) page: usize,
    /// Shot out: dark, and nothing more sent.
    pub(crate) dead: bool,
    /// The body it is drawn on, and its glass in that body's frame: the middle, the face's turn
    /// (x across, y up, z out of the face), half its width and half its height.
    pub(crate) glass: Option<(BodyId, Vec3, Quat, f32, f32)>,
    /// What it shows over its rows (D-178), as last sent.
    pub(crate) play: Option<Play>,
    /// The way its face looks (flat), for the broadcast's notices and its stare (D-178).
    pub(crate) out: Vec3,
    /// Lit by itself, not by a light of the town's (D-178's screens, made at the first step): dark
    /// on the page once its thing falls, told by a `screen` event (`dark`).
    pub(crate) own: bool,
    pub(crate) dark: bool,
}

/// `s` cut to `n` characters.
pub(crate) fn fit(s: String, n: usize) -> String {
    if s.chars().count() <= n {
        s
    } else {
        s.chars().take(n).collect()
    }
}

/// The rows as the page reads them: `[[colour, text], ...]`.
pub(crate) fn rows_json(rows: &[Row]) -> Value {
    Value::Array(rows.iter().map(|(c, t)| json!([c, t])).collect())
}

impl Game {
    /// The billboard (D-126), made at the first step after the raised places: the thing, held at
    /// its feet, and a screen for each sign of state `screen` on it.
    pub(crate) fn make_billboard(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        for t in std::mem::take(&mut self.billboard) {
            let i = self.build_thing(&t, None)?;
            self.hang_screens(&t, self.things[i].body, Feed::Deaths)?;
        }
        Ok(())
    }

    /// A screen on `feed` for each sign of state `screen` on thing `t`, made as `body`, held at
    /// its anchor (the billboard, D-126; the race track's boards, D-135).
    pub(crate) fn hang_screens(
        &mut self,
        t: &city::ThingProp,
        body: BodyId,
        feed: Feed,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // (its screen's size is its file's, D-127: its `screen` behaviour)
        let (cols, lines) = gmat::thing::library()
            .get(t.kind.file())?
            .screen()
            .ok_or_else(|| format!("things/{}.toml: no screen behaviour", t.kind.file()))?;
        // (held at its anchor: the body's origin is the anchor, unturned)
        let origin = t.anchor.unwrap_or(Vec3::ZERO);
        for s in t.signs.iter().filter(|s| s.screen.is_some()) {
            let k = s.screen.unwrap_or(0);
            if k != self.screens.len() {
                return Err(
                    format!("screen {k} made out of turn ({} made)", self.screens.len()).into(),
                );
            }
            let at = Vec3::new(s.x, s.y, s.z);
            self.screens.push(Screen {
                feed,
                cols,
                lines,
                at,
                rows: Vec::new(),
                page: usize::MAX,
                dead: false,
                glass: Some((
                    body,
                    at - origin,
                    Quat::from_rotation_y(s.nx.atan2(s.nz)),
                    s.w / 2.0,
                    s.h / 2.0,
                )),
                play: None,
                out: Vec3::new(s.nx, 0.0, s.nz).normalize_or_zero(),
                own: t.lights.is_empty(),
                dark: false,
            });
        }
        println!(
            "play: the {} at ({:.1}, {:.1}), {} screen(s)",
            t.kind.name(),
            origin.x,
            origin.z,
            self.screens.len()
        );
        Ok(())
    }

    /// Each tick: once a second every live screen's rows are made again and, changed, sent to
    /// everyone as a `screen` event.
    pub(crate) fn tend_screens(&mut self) {
        // (the shows over the rows, D-178: the race's on its tick, the broadcast's each second)
        self.tend_shows();
        // (the start lights are looked at every tick, so each lamp lights on its tick, D-136)
        let every = self.tick % LOOK_EVERY == 0;
        if self.screens.is_empty()
            || !(every || self.screens.iter().any(|s| s.feed == Feed::Lights))
        {
            return;
        }
        let online: Vec<String> = self.players.iter().map(|p| p.name.clone()).collect();
        let online: Vec<&str> = online.iter().map(String::as_str).collect();
        for i in 0..self.screens.len() {
            if self.screens[i].dead || !(every || self.screens[i].feed == Feed::Lights) {
                continue;
            }
            // (knocked down, its light is out and the page draws it dark: nothing more to say; one
            // lit by itself is told dark, D-178)
            if let Some((body, ..)) = self.screens[i].glass {
                if self
                    .things
                    .iter()
                    .any(|f| f.body == body && f.weld.is_none())
                {
                    if self.screens[i].own && !self.screens[i].dark {
                        self.screens[i].dark = true;
                        self.screens[i].play = None;
                        let at = self.screens[i].at;
                        self.event("screen", at, json!({"i": i, "dark": true}));
                    }
                    continue;
                }
            }
            let pages = self.pages(self.screens[i].feed, &online);
            let n = pages.len().max(1);
            let page = (self.tick / PAGE_TICKS) as usize % n;
            let rows = pages.into_iter().nth(page).unwrap_or_default();
            if rows != self.screens[i].rows {
                let at = self.screens[i].at;
                self.screens[i].rows = rows;
                self.screens[i].page = page;
                let msg = json!({"i": i, "rows": rows_json(&self.screens[i].rows)});
                self.event("screen", at, msg);
            }
        }
    }

    /// Every screen as a page joining reads it.
    pub(crate) fn screens_json(&self) -> Value {
        Value::Array(
            self.screens
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let mut o = json!({"i": i, "cols": s.cols, "lines": s.lines, "dead": s.dead || s.dark, "rows": rows_json(&s.rows)});
                    // (and what it shows over them, still running, D-178)
                    if let Some(p) = s.play.as_ref().filter(|p| p.running(self.tick)) {
                        o["play"] = p.json();
                    }
                    o
                })
                .collect(),
        )
    }

    /// A round struck `body` at `at`: if that is a live screen's glass, it is shot out (a
    /// `tear` event with the screen's number; the screen dark and silent from here), and true.
    pub(crate) fn screen_shot(&mut self, body: BodyId, at: Vec3, by: u32) -> bool {
        let Some((p, q)) = pose(&self.world, body) else {
            return false;
        };
        let hit = (0..self.screens.len()).find(|&i| {
            let s = &self.screens[i];
            let Some((b, centre, face, hw, hh)) = s.glass else {
                return false;
            };
            if b != body || s.dead {
                return false;
            }
            let local = q.inverse() * (at - p);
            let d = face.inverse() * (local - centre);
            d.x.abs() <= hw + 0.05 && d.y.abs() <= hh + 0.05 && d.z.abs() <= 0.4
        });
        let Some(i) = hit else {
            return false;
        };
        self.screens[i].dead = true;
        self.screens[i].rows.clear();
        self.screens[i].play = None;
        // (who shot it, for the notice when it stands again, D-178)
        self.shows.vandals.retain(|(k, _)| *k != i);
        self.shows.vandals.push((i, by));
        println!("play: the billboard's screen {i} shot out");
        self.event("tear", at, json!({"screen": i, "by": by}));
        true
    }

    /// The pages of `feed`, each `LINES` rows of at most `COLS` characters.
    fn pages(&self, feed: Feed, online: &[&str]) -> Vec<Vec<Row>> {
        match feed {
            Feed::Deaths => self.deaths_pages(online),
            Feed::Laps => self.laps_pages(),
            Feed::Records => self.record_board_pages(),
            Feed::Timing => self.timing_pages(),
            Feed::Lights => self.lights_pages(),
            Feed::PhotoTop => self.photo_pages(false),
            Feed::PhotoSide => self.photo_pages(true),
            Feed::Rival => self.rival_pages(),
            Feed::Broadcast(spot) => self.broadcast_pages(spot),
        }
    }

    /// The deaths board, `NAMES_A_PAGE` names a page, then tonight's numbers.
    pub(crate) fn deaths_pages(&self, online: &[&str]) -> Vec<Vec<Row>> {
        use ink::*;
        let board = self.stats.board(online);
        let n = board.len().div_ceil(NAMES_A_PAGE).max(1);
        let total = n + 1;
        let title = |right: &str| (PINK, format!(" GORY MATTER{:>w$}", right, w = COLS - 12));
        let cols = |a: &str, b: &str, c: &str, d: &str, e: &str, f: &str| {
            format!(" {:<16}{:>4}{:>4}{:>4}{:>4}{:>5}", a, b, c, d, e, f)
        };
        let world = self.world_row();
        // (the lap record in the row over the standing numbers, which the names never reach,
        // D-135)
        let record = self.lap_record_row();
        let mut pages = Vec::with_capacity(total);
        for p in 0..n {
            let mut rows: Vec<Row> = Vec::with_capacity(LINES);
            rows.push(title("DEATHS BY NAME"));
            rows.push((BRIGHT_CYAN, cols("NAME", "CRE", "CAR", "GUN", "OTH", "ALL")));
            if board.is_empty() {
                rows.push((DARK, " nobody has died yet".into()));
            }
            let from = p * NAMES_A_PAGE;
            for (k, (name, d)) in board.iter().skip(from).take(NAMES_A_PAGE).enumerate() {
                // (most deaths is best, the owner: the leader in yellow)
                let c = if p == 0 && k == 0 && d.total() > 0 {
                    YELLOW
                } else {
                    WHITE
                };
                let name: String = name.chars().take(16).collect();
                rows.push((
                    c,
                    cols(
                        &name,
                        &d.creature.to_string(),
                        &d.car.to_string(),
                        &d.gun.to_string(),
                        &d.other.to_string(),
                        &d.total().to_string(),
                    ),
                ));
            }
            while rows.len() < LINES - 3 {
                rows.push((BLACK, String::new()));
            }
            rows.push(record.clone().unwrap_or((BLACK, String::new())));
            rows.push((BRIGHT_GREEN, world.clone()));
            rows.push(self.footer_row(p + 1, total));
            pages.push(rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect());
        }
        pages.push(self.tonight_page(total));
        pages
    }

    /// Zombies standing, spiders alive and vehicles, one row.
    fn world_row(&self) -> String {
        let standing = self
            .zombies
            .iter()
            .filter(|z| !z.gibbed && z.brain.is_some() && z.died == 0)
            .count();
        let spiders = self.spiders.iter().filter(|s| s.dead.is_none()).count();
        let vehicles = self.vehicles_standing();
        format!(" ZOMBIES {standing}   SPIDERS {spiders}   VEHICLES {vehicles}")
    }

    /// The moon, how long the world has been up, and which page this is.
    fn footer_row(&self, page: usize, total: usize) -> Row {
        // (the page's moon is up for the first 0.6 of the night, `UP_SHARE`)
        let moon = if self.settings.moon < 0.6 {
            "MOON UP"
        } else {
            "MOON DOWN"
        };
        let up = self.lab.health.up_secs;
        let left = format!(" {moon:<12}UP {} h {:02} min", up / 3600, up / 60 % 60);
        let right = format!("{page}/{total}");
        let pad = COLS.saturating_sub(left.chars().count() + right.len());
        (ink::DARK, format!("{left}{}{right}", " ".repeat(pad)))
    }

    /// Tonight's numbers: the world, the deaths of all time by cause, the tally.
    fn tonight_page(&self, total: usize) -> Vec<Row> {
        use ink::*;
        let line = |label: &str, v: String| (WHITE, format!("  {:<24}{:>12}", label, v));
        let standing = self
            .zombies
            .iter()
            .filter(|z| !z.gibbed && z.brain.is_some() && z.died == 0)
            .count();
        let spiders = self.spiders.iter().filter(|s| s.dead.is_none()).count();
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
        let counts = self.stats.counts();
        let w = |k: &str| counts.world.get(k).copied().unwrap_or(0.0);
        let zombies: f64 = [
            "zombies_car",
            "zombies_gun",
            "zombies_sword",
            "zombies_blast",
            "zombies_stuck",
            "zombies_other",
        ]
        .iter()
        .map(|k| w(k))
        .sum();
        let km = |m: f64| format!("{:.1} km", m / 1000.0);
        let mut rows: Vec<Row> = vec![
            (
                PINK,
                format!(" GORY MATTER{:>w$}", "TONIGHT", w = COLS - 12),
            ),
            (BRIGHT_CYAN, " THE WORLD".into()),
            line("zombies standing", standing.to_string()),
            line("spiders alive", spiders.to_string()),
            line("vehicles", self.vehicles_standing().to_string()),
            line("players here", self.players.len().to_string()),
            (BLACK, String::new()),
            (BRIGHT_CYAN, " DEATHS, ALL TIME".into()),
            line("by a creature", all.creature.to_string()),
            line("by a car", all.car.to_string()),
            line("by a gun", all.gun.to_string()),
            line("otherwise", all.other.to_string()),
            (BLACK, String::new()),
            (BRIGHT_CYAN, " THE TALLY".into()),
            line("zombies killed", format!("{zombies:.0}")),
            line("shots fired", format!("{:.0}", w("shots"))),
            line("shots that struck", format!("{:.0}", w("hits"))),
            line("walked", km(w("walked_m"))),
            line("driven", km(w("driven_m"))),
        ];
        rows.truncate(LINES - 1);
        while rows.len() < LINES - 1 {
            rows.push((BLACK, String::new()));
        }
        rows.push(self.footer_row(total, total));
        rows.into_iter().map(|(c, t)| (c, fit(t, COLS))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city::Thing;

    fn joined(g: &mut Game, name: &str) -> usize {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        let id = g.join(tx);
        g.set_name(id, name, None);
        g.players.iter().position(|p| p.id == id).expect("joined")
    }

    /// The billboard's `screen` events (its screen is the first; the race track's leaderboard
    /// and timing tower are the next two, D-135).
    fn screen_events(g: &Game) -> Vec<Value> {
        g.events
            .iter()
            .filter(|e| e["k"] == "screen" && e["i"] == 0)
            .cloned()
            .collect()
    }

    /// The billboard stands after the first step, a thing held at its feet with two feet for
    /// the smart zombies' map and one screen; its rows carry a named player with no deaths, then
    /// one under "other" once they die, each change one `screen` event; the rows fit the screen;
    /// at ten seconds the page turns to tonight's numbers.
    #[test]
    fn the_billboards_rows_change_when_a_death_is_recorded() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let k = joined(&mut g, "Ann");
        assert!(g.screens.is_empty(), "no screen before the first step");
        g.step();
        // (the billboard's, then the race track's leaderboard and timing tower, D-135, its start
        // lights (the board's and the two low on the gantry's legs, D-136's addition), its
        // photo board's two, D-136, and the record board behind the start switch, D-157)
        let feeds: Vec<Feed> = g.screens.iter().map(|s| s.feed).collect();
        assert_eq!(
            feeds,
            [
                Feed::Deaths,
                Feed::Laps,
                Feed::Timing,
                Feed::Lights,
                Feed::Lights,
                Feed::Lights,
                Feed::PhotoTop,
                Feed::PhotoSide,
                // (the lap records' board behind the start switch, D-157)
                Feed::Records,
                // (the robot race's board by the pit lane, the last body of the first step, D-173)
                Feed::Rival,
                // (the robots' broadcast after it, D-178: the court house's roof, the hospital's
                // front, two highway gantries a screen each way)
                Feed::Broadcast(crate::show::Spot::Court),
                Feed::Broadcast(crate::show::Spot::Hospital),
                Feed::Broadcast(crate::show::Spot::Highway),
                Feed::Broadcast(crate::show::Spot::Highway),
                Feed::Broadcast(crate::show::Spot::Highway),
                Feed::Broadcast(crate::show::Spot::Highway),
            ]
        );
        let f = g
            .things
            .iter()
            .find(|f| f.kind == Thing::Billboard)
            .expect("the billboard among the things");
        assert!(f.weld.is_some() && f.feet.len() == 2, "held at two feet");
        let (body, ..) = g.screens[0].glass.expect("glass on the body");
        assert_eq!(body, f.body);
        // the rows, at the first second
        while g.tick % LOOK_EVERY != 0 {
            g.step();
        }
        let rows = g.screens[0].rows.clone();
        assert_eq!(rows.len(), LINES, "{rows:?}");
        assert!(
            rows.iter()
                .all(|(c, t)| *c < 16 && t.chars().count() <= COLS)
        );
        assert!(rows[0].1.contains("DEATHS BY NAME"), "{:?}", rows[0]);
        let ann = rows
            .iter()
            .find(|(_, t)| t.contains("Ann"))
            .expect("Ann's row");
        assert!(ann.1.ends_with("   0   0   0   0    0"), "{:?}", ann);
        assert!(
            rows[LINES - 2].1.contains("ZOMBIES "),
            "{:?}",
            rows[LINES - 2]
        );
        assert!(rows[LINES - 1].1.ends_with("1/2"), "{:?}", rows[LINES - 1]);
        assert_eq!(screen_events(&g).len(), 1);
        eprintln!("SCREEN page 1:");
        for (c, t) in &rows {
            eprintln!("SCREEN {c:>2} |{t:<40}|");
        }
        // a death: counted under other, on the screen within a second
        g.kill(k, Cause::Other).expect("killed");
        for _ in 0..LOOK_EVERY {
            g.step();
        }
        let rows2 = g.screens[0].rows.clone();
        assert_ne!(rows, rows2, "the rows did not change");
        let ann = rows2
            .iter()
            .find(|(_, t)| t.contains("Ann"))
            .expect("Ann's row");
        assert!(ann.1.ends_with("   0   0   0   1    1"), "{:?}", ann);
        assert_eq!(ann.0, ink::YELLOW, "the leader in yellow");
        assert_eq!(screen_events(&g).len(), 2);
        // the pages turn at ten seconds
        while g.tick < PAGE_TICKS {
            g.step();
        }
        let rows3 = g.screens[0].rows.clone();
        assert!(rows3[0].1.contains("TONIGHT"), "{:?}", rows3[0]);
        assert!(
            rows3
                .iter()
                .any(|(_, t)| t.contains("otherwise") && t.ends_with('1')),
            "{rows3:?}"
        );
        assert!(rows3[LINES - 1].1.ends_with("2/2"));
        eprintln!("SCREEN page 2:");
        for (c, t) in &rows3 {
            eprintln!("SCREEN {c:>2} |{t:<40}|");
        }
        // every event is one screen's rows, as the page reads them
        for e in screen_events(&g) {
            assert_eq!(e["i"], 0);
            assert_eq!(e["rows"].as_array().map_or(0, Vec::len), LINES);
        }
        // and the welcome carries them
        let w: Value = serde_json::from_str(&g.welcome(1)).expect("the welcome");
        assert_eq!(w["screens"][0]["cols"], COLS);
        assert_eq!(
            w["screens"][0]["rows"].as_array().map_or(0, Vec::len),
            LINES
        );
    }

    /// A round on the billboard's glass shoots it out: a `tear` event with the screen's number,
    /// the screen dark and silent after; a round on a post does not.
    #[test]
    fn a_round_shoots_the_glass_out() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let _ = joined(&mut g, "Bo");
        while g.tick < LOOK_EVERY {
            g.step();
        }
        let (body, centre, face, _, _) = g.screens[0].glass.expect("glass");
        let (p, q) = pose(&g.world, body).expect("the billboard's pose");
        let out = q * (face * Vec3::Z);
        // a post first: the screen stands
        let foot = g
            .things
            .iter()
            .find(|f| f.kind == Thing::Billboard)
            .map(|f| f.feet[0])
            .expect("a foot");
        g.round_hits(
            &[(body, foot + Vec3::Y * 1.5 + out * 0.15, -out)],
            1,
            guns::Kind::Pistol,
        );
        assert!(!g.screens[0].dead && !g.screens[0].rows.is_empty());
        assert!(g.events.iter().all(|e| e["k"] != "tear"));
        // the glass: shot out
        let at = p + q * centre;
        g.round_hits(&[(body, at, -out)], 1, guns::Kind::Pistol);
        assert!(g.screens[0].dead && g.screens[0].rows.is_empty());
        let tear = g
            .events
            .iter()
            .find(|e| e["k"] == "tear")
            .expect("a tear event");
        assert_eq!(tear["screen"], 0);
        let n = screen_events(&g).len();
        for _ in 0..PAGE_TICKS {
            g.step();
        }
        assert_eq!(screen_events(&g).len(), n, "a dead screen sent rows");
        let w: Value = serde_json::from_str(&g.welcome(1)).expect("the welcome");
        assert_eq!(w["screens"][0]["dead"], true);
    }

    /// The pause screen carries no deaths board (D-126): the board in the game is the one Tab
    /// holds up, and the billboard's.
    #[test]
    fn the_pause_page_carries_no_deaths_board() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        let lock = &page[page.find("id=\"lock\"").expect("the pause screen")
            ..page.find("id=\"help-pop\"").expect("the help")];
        assert!(!lock.contains("board"), "a board on the pause screen");
        assert!(
            !page.contains(".lock .board"),
            "the pause screen's board style"
        );
        assert_eq!(
            page.matches("className = 'board").count(),
            1,
            "one board in the game, the one Tab holds up"
        );
        assert!(page.contains("className = 'board board-tab'"));
        assert!(
            page.contains("e.k === 'screen'"),
            "the page takes the screens' rows"
        );
    }

    /// A measure: what a page is sent a second with the billboard's rows standing and with them
    /// changing, 60 s with one player standing where they start.
    #[test]
    #[ignore = "a measure: cargo test screen_bytes -- --ignored --nocapture"]
    fn screen_bytes() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let _ = joined(&mut g, "Ann");
        let (mut snaps, mut objs, mut screen, mut changes) = (0usize, 0usize, 0usize, 0usize);
        let mut rounds = 0;
        for _ in 0..3600 {
            g.step();
            if g.tick % SNAPSHOT_EVERY == 0 {
                for e in screen_events(&g) {
                    screen += e.to_string().len();
                    changes += 1;
                }
                objs += g.changes().map_or(0, |c| c.len());
                snaps += g.snapshot(false).len();
                rounds += 1;
            }
        }
        let secs = rounds as f64 / 30.0;
        eprintln!(
            "SCREEN BYTES over {secs:.0} s: snapshots {:.1} kB/s, objects messages {:.1} kB/s, of which the billboard's rows {:.3} kB/s in {changes} changes ({:.0} bytes each); without the rows {:.1} kB/s, with them {:.1} kB/s",
            snaps as f64 / secs / 1000.0,
            objs as f64 / secs / 1000.0,
            screen as f64 / secs / 1000.0,
            screen as f64 / changes.max(1) as f64,
            (snaps + objs - screen) as f64 / secs / 1000.0,
            (snaps + objs) as f64 / secs / 1000.0
        );
    }
}
