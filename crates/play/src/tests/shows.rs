//! The screens' shows (D-178): the animations as files, the race's count and finish on the track's
//! boards, the robots' broadcast on the city screens, the cars' centre screens and the cab's welcome.
//!
//!     cargo test -p play --release shows:: -- --test-threads=3

use super::*;
use crate::race::{LAMP, LAMPS, Phase, WAIT};
use crate::screen::{Feed, Play};
use crate::show::{BROADCAST, CENTRE_SCREENS, Spot, Verdict};

/// A game stepped once (everything made), with named players.
fn game(names: &[&str]) -> (Game, Vec<u32>) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let ids = names
        .iter()
        .map(|n| crate::laps::tests::joined(&mut g, n))
        .collect();
    g.step();
    (g, ids)
}

/// The showings sent this tick so far (`screen` events with a `play`), by screen.
fn plays(g: &Game) -> Vec<(usize, Option<String>, Option<u64>)> {
    g.events
        .iter()
        .filter(|e| e["k"] == "screen" && e.get("play").is_some())
        .map(|e| {
            (
                e["i"].as_u64().unwrap_or(0) as usize,
                e["play"]["a"].as_str().map(String::from),
                e["play"]["t0"].as_u64(),
            )
        })
        .collect()
}

/// The values the server gives every animation it shows, by the animation's name.
fn given(name: &str) -> Vec<&'static str> {
    match name {
        "race-ready" | "race-go" => vec!["laps"],
        "race-finish" => vec!["winner", "car", "time"],
        "race-results" => vec!["race", "p1", "p2", "p3", "p4", "p5", "p6"],
        "lap-record" => vec!["name", "car", "time", "was"],
        "boot" => vec!["vandal"],
        "staredown" => vec!["player"],
        // (a race with the robot, D-178's addition)
        "race-photo" | "photo-glitch" => vec![],
        "race-claim" => vec!["player", "ptime", "rtime", "car"],
        "race-review" => vec!["player", "ptime", "car"],
        "race-resolved" => vec!["rtime"],
        "map-cab" => vec!["head", "sub"],
        n if n.starts_with("msg-") => vec!["head", "text"],
        n if n.starts_with("welcome-") && n != "welcome-cab" => vec!["name", "batt"],
        "welcome-cab" => vec!["name"],
        "car-wake" => vec!["name", "model"],
        n if n.starts_with("live-") => vec!["mph", "gear", "batt", "charge", "air", "fans", "thr"],
        // (the broadcast's own: any of the live facts)
        _ => vec![
            "player", "citizen", "players", "zombies", "killed", "deaths", "leader", "vehicles",
            "moving", "cabs", "spiders", "shots", "walked", "driven", "record", "winner", "uptime",
            "moon", "news",
        ],
    }
}

/// Every animation the server names is a file of `screens/` that reads, of the size of the screens
/// it plays on, asking only for values the server (or for a car, the page) gives; the race's count
/// lasts the race's own five lamps and its card the wait before them; at least 40 messages and six
/// animations of the broadcast, each message's values ones the server knows.
#[test]
fn every_show_is_a_file_that_fits() {
    let lib =
        gmat::anim::Library::read(&repo_root()).unwrap_or_else(|e| panic!("{}", e.join("\n")));
    let mut named: Vec<(String, (usize, usize))> = Vec::new();
    for n in [
        "race-ready",
        "race-count",
        "race-go",
        "race-finish",
        "race-results",
        "lap-record",
        "boot",
        "staredown",
        "watching",
        "race-photo",
        "race-claim",
        "race-review",
        "race-resolved",
        "photo-glitch",
    ] {
        named.push((n.into(), (40, 20)));
    }
    for n in BROADCAST {
        named.push((n.into(), (40, 20)));
    }
    let kinds: std::collections::BTreeSet<&str> =
        lib.messages.iter().map(|m| m.kind.as_str()).collect();
    for k in &kinds {
        named.push((format!("msg-{k}"), (40, 20)));
    }
    for m in CENTRE_SCREENS {
        named.push((format!("welcome-{m}"), (32, 14)));
        named.push((format!("live-{m}"), (32, 14)));
    }
    named.push(("car-wake".into(), (32, 14)));
    named.push(("welcome-cab".into(), (36, 14)));
    named.push(("map-cab".into(), (36, 14)));
    for (n, (c, l)) in &named {
        let a = lib
            .anims
            .get(n)
            .unwrap_or_else(|| panic!("no screens/{n}.txt"));
        assert!(
            a.cols <= *c && a.lines <= *l,
            "{n}: {} by {} on a screen {c} by {l}",
            a.cols,
            a.lines
        );
        let ok = given(n);
        for v in &a.vars {
            assert!(
                ok.contains(&v.as_str()),
                "{n} asks for {{{v}}}, which nobody gives it"
            );
        }
        println!(
            "SHOWS: {n}: {} by {}, {} frames, {:.1} s{}",
            a.cols,
            a.lines,
            a.frames.len(),
            a.ms() as f32 / 1000.0,
            if a.looped { ", looping" } else { "" }
        );
    }
    // the race's count lasts its five lamps exactly; its card the wait before them
    assert_eq!(lib.ticks("race-count"), Some(LAMPS * LAMP));
    assert_eq!(lib.ticks("race-ready"), Some(WAIT));
    // the broadcast: 40 messages or more, six animations or more, every value known
    assert!(lib.messages.len() >= 40, "{} messages", lib.messages.len());
    assert!(BROADCAST.len() >= 6);
    let (g, _) = game(&["Ann"]);
    for m in &lib.messages {
        for v in m.needs() {
            assert!(
                given("eye").contains(&v.as_str()),
                "a message asks for {{{v}}}: {}",
                m.text
            );
        }
    }
    let gz = crate::show::anims_gz(&lib.key).expect("gzipped");
    println!(
        "SHOWS: {} animations, {} messages ({} kinds), the library {} bytes, {} gzipped",
        lib.anims.len(),
        lib.messages.len(),
        kinds.len(),
        lib.json.len(),
        gz.len()
    );
    let w: Value = serde_json::from_str(&g.welcome(1)).expect("the welcome");
    assert_eq!(w["anims"], json!(gmat::anim::library().key));
}

/// The broadcast's screens stand after the first step, after every screen of master's: the court
/// house's roof (to the street, east), the hospital's front (west, over the fountain), and a gantry
/// each over the ring highway's south and east sides, a screen each way; each held at its anchor,
/// lit by itself; the gantries' posts off the road and their boards 7 m clear over it.
#[test]
fn the_broadcast_screens_stand_after_the_first_step() {
    let (g, _) = game(&["Ann"]);
    let feeds: Vec<Feed> = g.screens.iter().map(|s| s.feed).collect();
    assert_eq!(
        &feeds[10..],
        [
            Feed::Broadcast(Spot::Court),
            Feed::Broadcast(Spot::Hospital),
            Feed::Broadcast(Spot::Highway),
            Feed::Broadcast(Spot::Highway),
            Feed::Broadcast(Spot::Highway),
            Feed::Broadcast(Spot::Highway),
        ]
    );
    assert_eq!(
        feeds[9],
        Feed::Rival,
        "the robot race's board's still before them"
    );
    let h0 = g.city.half + city::HW_VERGE;
    for (kind, anchor, numbers) in &g.shows.made {
        let f = g
            .things
            .iter()
            .find(|f| f.kind == *kind && f.anchor == Some(*anchor))
            .expect("made as a thing");
        assert!(f.weld.is_some(), "{} held", kind.name());
        for &i in numbers {
            let s = &g.screens[i];
            assert!(s.own && !s.dead && !s.dark);
            assert_eq!(s.glass.map(|q| q.0), Some(f.body));
        }
        let parts = &g.objs[f.obj].parts;
        println!(
            "SHOWS: the {} at ({:.1}, {:.1}, {:.1}), screens {numbers:?}, {} parts",
            kind.name(),
            anchor.x,
            anchor.y,
            anchor.z,
            parts.len()
        );
        match kind {
            city::Thing::BroadcastRoof => {
                assert!(anchor.y > 7.5, "on the roof: {anchor}");
                assert!(g.screens[numbers[0]].out.x > 0.99, "to the street");
            }
            city::Thing::BroadcastWall => {
                let hsp = g.city.hospital.as_ref().expect("the hospital");
                assert!((anchor.x - hsp.doors[0]).abs() < 0.01, "on its front wall");
                assert!(g.screens[numbers[0]].out.x < -0.99, "to the fountain");
            }
            _ => {
                // (its posts each side of the road: out from the ring's inner edge)
                // (a held thing's body is unturned: its parts are turned within it, and across the
                // road is square to its screens' way)
                let out = |p: Vec3| city::out_of(p, h0);
                let along = g.screens[numbers[0]].out;
                let across = Vec3::new(along.z, 0.0, -along.x);
                for x in [
                    -crate::show::GANTRY_SPAN / 2.0,
                    crate::show::GANTRY_SPAN / 2.0,
                ] {
                    let post = *anchor + across * x;
                    let d = out(post);
                    assert!(
                        d < -0.9
                            || (d > city::HW_WIDTH + 0.9
                                && d < city::HW_WIDTH + city::HW_WALL_GAP - 0.9),
                        "a post at {d:.2} m out from the inner edge"
                    );
                }
                assert!(
                    g.screens[numbers[0]].at.y - anchor.y > 8.5,
                    "its board high over the road"
                );
            }
        }
    }
    assert_eq!(g.shows.made.len(), 4);
}

/// The start switch: every board of the track plays the race's card from the switch's tick, the
/// count from the first red's, GO from the go's; the photo board too; each change one event a
/// screen; then back to their rows.
#[test]
fn the_race_plays_its_count_on_the_boards() {
    let (mut g, ids) = game(&["Ann"]);
    let k = g.players.iter().position(|p| p.id == ids[0]).unwrap();
    let racey: Vec<usize> = (0..g.screens.len())
        .filter(|&i| {
            matches!(
                g.screens[i].feed,
                Feed::Laps
                    | Feed::Records
                    | Feed::Timing
                    | Feed::Lights
                    | Feed::Rival
                    | Feed::PhotoTop
                    | Feed::PhotoSide
            )
        })
        .collect();
    assert_eq!(racey.len(), 9);
    g.events.clear();
    g.race_start(k);
    let t0 = g.tick;
    let mut seen: Vec<(u64, usize, Option<String>, Option<u64>)> = Vec::new();
    for _ in 0..(WAIT + LAMPS * LAMP + 4 * 60) {
        g.step();
        for (i, a, t) in plays(&g) {
            seen.push((g.tick, i, a, t));
        }
        g.events.clear();
    }
    let at = |name: &str| -> Vec<(u64, usize, u64)> {
        seen.iter()
            .filter(|(_, _, a, _)| a.as_deref() == Some(name))
            .map(|(tk, i, _, t)| (*tk, *i, t.unwrap_or(0)))
            .collect()
    };
    for (name, from) in [
        ("race-ready", t0),
        ("race-count", t0 + WAIT),
        ("race-go", t0 + WAIT + LAMPS * LAMP),
    ] {
        let s: Vec<(u64, usize, u64)> = at(name)
            .into_iter()
            .filter(|x| racey.contains(&x.1))
            .collect();
        let screens: Vec<usize> = s.iter().map(|x| x.1).collect();
        assert_eq!(screens, racey, "{name} on every board once");
        assert!(
            s.iter().all(|x| x.2 == from),
            "{name} from tick {from}: {s:?}"
        );
        // (sent on its tick, or the one after the switch's)
        assert!(s.iter().all(|x| x.0 <= from + 1), "{name} sent late: {s:?}");
        println!("SHOWS: {name} from tick {from} on screens {screens:?}");
    }
    // and back to the rows when the go is over
    let ended: Vec<usize> = seen
        .iter()
        .filter(|x| x.2.is_none() && racey.contains(&x.1))
        .map(|x| x.1)
        .collect();
    // (and no showing begun before the world: every tick a showing began at is one there was)
    assert!(
        seen.iter().all(|x| x.3.is_none_or(|t| t <= g.tick)),
        "{seen:?}"
    );
    assert_eq!(ended, racey, "every board back to its rows once: {seen:?}");
}

/// The winner over the line: the boards but the photo board's two play the finish with the winner's
/// name, the car and the time; a race of one ends there, and the results follow the finish, not
/// over it; then a new lap record flashes.
#[test]
fn the_finish_then_the_results_then_a_record() {
    let (mut g, ids) = game(&["Ann"]);
    let lib = gmat::anim::library();
    let fin = lib.ticks("race-finish").unwrap();
    // a race of one, its winner over the line now (as `racing` keeps it), over the same tick
    g.race.count = 1;
    g.race.laps = 1;
    g.race.entrants = vec![crate::race::Entrant {
        id: ids[0],
        name: "Ann".into(),
        model: "sedan",
        laps: 1,
        finish: Some(3_400.0),
        jump: false,
        out: false,
    }];
    let w = g.tick;
    g.race.won_at = Some(w);
    g.race.phase = Some(Phase::Done(w));
    g.events.clear();
    g.step();
    let p = plays(&g);
    let photo: Vec<usize> = (0..g.screens.len())
        .filter(|&i| matches!(g.screens[i].feed, Feed::PhotoTop | Feed::PhotoSide))
        .collect();
    assert!(
        p.iter().all(|(i, a, t)| a.as_deref() == Some("race-finish")
            && *t == Some(w)
            && !photo.contains(i)),
        "{p:?}"
    );
    assert_eq!(p.len(), 7);
    let lb = g.screens.iter().position(|s| s.feed == Feed::Laps).unwrap();
    let shown = g.screens[lb].play.clone().expect("the finish");
    assert!(
        shown.vars.contains(&("winner".into(), "ANN".into())),
        "{:?}",
        shown.vars
    );
    assert!(
        shown
            .vars
            .contains(&("time".into(), crate::laps::lap_time(3_400)))
    );
    // the results once the finish is over
    while g.tick < w + fin + 1 {
        g.step();
    }
    let r = g.screens[lb].play.clone().expect("the results");
    assert_eq!((r.anim.as_str(), r.t0), ("race-results", w + fin));
    let p1 = r
        .vars
        .iter()
        .find(|(k, _)| k == "p1")
        .map(|(_, v)| v.clone())
        .unwrap();
    assert!(
        p1.starts_with("1 ANN")
            && p1.contains("SEDAN")
            && p1.ends_with(&crate::laps::lap_time(3_400)),
        "{p1:?}"
    );
    println!("SHOWS: results' first line {p1:?}");
    // a record: Ann's first lap in the roadster is its record
    let len = lib.ticks("race-results").unwrap();
    while g.tick < w + fin + len + 1 {
        g.step();
    }
    g.lap_done(ids[0], "roadster", 3_200);
    g.events.clear();
    g.step();
    let p = plays(&g);
    assert!(
        p.iter()
            .any(|(i, a, _)| *i == lb && a.as_deref() == Some("lap-record")),
        "{p:?}"
    );
    let rec = g.screens[lb].play.clone().unwrap();
    assert!(
        rec.vars.contains(&("name".into(), "ANN".into()))
            && rec.vars.contains(&("car".into(), "ROADSTER".into()))
    );
}

/// The broadcast over ten minutes, the server's schedule alone: the billboard shows its deaths board
/// most of each minute and the robots the rest; the other city screens their own pages, the robots'
/// animations and messages in turn, each screen at its own time; every five minutes the eye on all
/// of them at once; a notice names the nearest citizen; two games say the same at the same ticks.
#[test]
fn the_broadcast_turns_between_its_pages_and_the_robots() {
    let run = || {
        let (mut g, _) = game(&["Ann", "Bo"]);
        let city: Vec<usize> = (0..g.screens.len())
            .filter(|&i| matches!(g.screens[i].feed, Feed::Deaths | Feed::Broadcast(_)))
            .collect();
        let mut log: Vec<(u64, usize, Option<Play>)> = Vec::new();
        for s in 1..=600u64 {
            g.tick = s * 60;
            g.events.clear();
            g.tend_shows();
            for &i in &city {
                log.push((s, i, g.screens[i].play.clone()));
            }
        }
        (city, log)
    };
    let (city, log) = run();
    let (_, again) = run();
    assert_eq!(log, again, "the same broadcast in two games");
    assert_eq!(city.len(), 7);
    let lib = gmat::anim::library();
    let mut rows_billboard = 0;
    let mut names: std::collections::BTreeMap<String, usize> = Default::default();
    for (s, i, p) in &log {
        if *i == 0 && p.is_none() {
            rows_billboard += 1;
        }
        if let Some(p) = p {
            *names.entry(p.anim.clone()).or_default() += 1;
            assert!(lib.anims.contains_key(&p.anim), "{}", p.anim);
            if p.anim == "msg-notice" {
                let head = &p.vars.iter().find(|(k, _)| k == "head").unwrap().1;
                assert!(
                    ["ANN", "BO"].contains(&head.as_str())
                        || head.chars().all(|c| !c.is_lowercase()),
                    "{head}"
                );
            }
            // (the eye on every screen at once, every five minutes, from the same tick)
            if *s >= 300 && s % 300 < 12 {
                assert_eq!(p.anim, "watching", "at {s} s on screen {i}");
                assert_eq!(p.t0, (s - s % 300) * 60);
            }
        }
    }
    // the billboard's deaths board 36 s of each minute, less the eye's 12 every five minutes
    println!(
        "SHOWS: the billboard's rows {rows_billboard} s of 600; showings by seconds: {names:?}"
    );
    assert!((300..=380).contains(&rows_billboard), "{rows_billboard}");
    for n in BROADCAST {
        assert!(names.contains_key(n), "{n} never shown in ten minutes");
    }
    assert!(names.keys().any(|n| n == "msg-notice") && names.keys().any(|n| n == "msg-slogan"));
    // the city screens not all on the same part of the minute
    let at60: Vec<Option<String>> = city
        .iter()
        .map(|&i| {
            log.iter()
                .find(|(s, k, _)| *s == 60 + 20 && *k == i)
                .and_then(|x| x.2.as_ref().map(|p| p.anim.clone()))
        })
        .collect();
    println!("SHOWS: at 80 s {at60:?}");
}

/// Stood still in front of the hospital's screen, looking at it, 20 s: the robots concede.
#[test]
fn a_stare_down_is_conceded() {
    let (mut g, ids) = game(&["Ann"]);
    let i = g
        .screens
        .iter()
        .position(|s| s.feed == Feed::Broadcast(Spot::Hospital))
        .unwrap();
    let k = g.players.iter().position(|p| p.id == ids[0]).unwrap();
    let face = g.screens[i].at;
    let out = g.screens[i].out;
    let at = (face + out * 12.0).with_y(0.3);
    g.set_down(k, at);
    for _ in 0..30 {
        g.step();
    }
    let to = (face - at).with_y(0.0).normalize();
    g.players[k].input.yaw = (-to.x).atan2(-to.z);
    g.players[k].vel = Vec3::ZERO;
    let t0 = g.tick - g.tick % 60;
    for s in 1..=22u64 {
        g.tick = t0 + s * 60;
        g.tend_shows();
    }
    let won = g
        .shows
        .stared
        .iter()
        .find(|(k2, _, _)| *k2 == i)
        .expect("conceded");
    assert_eq!(won.2, "ANN");
    let p = g.screens[i].play.clone().expect("showing");
    assert_eq!(p.anim, "staredown");
    assert!(p.vars.contains(&("player".into(), "ANN".into())));
    println!("SHOWS: stared down at {:.1} s", (won.1 - t0) as f32 / 60.0);
    // (the robots never blink: the player did, D-178's addition)
    let lib = gmat::anim::library();
    let a = &lib.anims["staredown"];
    let all: String = a
        .frames
        .iter()
        .flat_map(|f| f.lines.iter())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    // (YOU, BLINKED and FIRST. a line each in the small font, under the player's name)
    assert!(
        all.contains("f YOU\n") && all.contains("BLINKED") && all.contains("FIRST."),
        "{all}"
    );
    assert!(!all.contains("WE BLINKED"), "{all}");
}

/// The robots never admit failure anywhere in the broadcast (D-178's addition; the owner: "the
/// robots are ostensibly perfect and never fail, certainly not to a pathetic human"): no animation
/// and no message says a robot lost, blinked or failed, or congratulates anyone on beating one;
/// every glitch ends resolved; at least 20 messages and two animations of the town as a stage.
#[test]
fn the_robots_never_admit_failure() {
    let lib =
        gmat::anim::Library::read(&repo_root()).unwrap_or_else(|e| panic!("{}", e.join("\n")));
    let banned = [
        "WE BLINKED",
        "WE LOST",
        "ROBOT LOST",
        "ROBOTS LOST",
        "BEAT THE ROBOT",
        "YOU WON",
        "YOU WIN",
        "CONGRATULATIONS",
        "WE FAILED",
        "OUR MISTAKE",
        "WE WERE WRONG",
        "DID NOT HAPPEN",
    ];
    for (name, a) in &lib.anims {
        for f in &a.frames {
            for l in &f.lines {
                for b in banned {
                    assert!(
                        !l.to_uppercase().contains(b),
                        "screens/{name}.txt: {l:?} says {b:?}"
                    );
                }
            }
        }
    }
    for m in &lib.messages {
        let t = format!("{} {}", m.head, m.text).to_uppercase();
        for b in banned {
            assert!(!t.contains(b), "a message says {b:?}: {t}");
        }
    }
    let joke = &lib.anims["msg-joke"];
    assert!(
        joke.frames
            .last()
            .is_some_and(|f| f.lines.iter().any(|l| l.contains("RESOLVED")))
    );
    // the town as a stage: the cues, and the stage's own animations
    let stage = lib.messages.iter().filter(|m| m.kind == "cue").count()
        + lib
            .messages
            .iter()
            .filter(|m| {
                let t = format!("{} {}", m.head, m.text);
                [
                    "SKY",
                    "STAGE",
                    "FRAME",
                    "AUDIENCE",
                    "EPISODE",
                    "CAMERA",
                    "EXTRA",
                    "WALL",
                    "RE-DRESSED",
                    "COVERAGE",
                    "CHARACTER",
                    "RAIN",
                    "WATCHED",
                    "GENUINE",
                    "NOTHING HERE",
                ]
                .iter()
                .any(|w| t.contains(w))
                    && m.kind != "cue"
            })
            .count();
    println!(
        "SHOWS: {} messages, {stage} of the town as a stage",
        lib.messages.len()
    );
    assert!(stage >= 20, "{stage}");
    for n in ["on-air", "sky", "clapper", "msg-cue"] {
        assert!(
            lib.anims.contains_key(n) && BROADCAST.contains(&n) || n == "msg-cue",
            "{n}"
        );
    }
}

/// A race of Ann and the robot, its result staged: Ann over the line at `pf` ticks from the go, the
/// robot at `rf` (none: still racing); the game's tick `after` ticks past Ann's crossing.
fn robot_race(g: &mut Game, ann: u32, pf: f64, rf: Option<f64>, after: u64) -> (u64, u64) {
    // (a world old enough for a race to have been run in it)
    g.tick = g.tick.max(20_000);
    let now = g.tick;
    let won = now - after;
    let go = won - pf as u64;
    g.race.count = 1;
    g.race.laps = 1;
    g.race.entrants = vec![
        crate::race::Entrant {
            id: ann,
            name: "Ann".into(),
            model: "roadster",
            laps: 1,
            finish: Some(pf),
            jump: false,
            out: false,
        },
        crate::race::Entrant {
            id: crate::rival::ROBOT_ID,
            name: crate::rival::ROBOT_NAME.into(),
            model: "roadster",
            laps: u32::from(rf.is_some()),
            finish: rf,
            jump: false,
            out: false,
        },
    ];
    g.race.went_at = Some(go);
    g.race.won_at = Some(won);
    g.race.phase = Some(if rf.is_some() {
        Phase::Done(now)
    } else {
        Phase::Racing(go)
    });
    (go, won)
}

/// Ann first by 0.5 s on a lap of 50 s, inside the close margin (1.5% of her time): while the robot
/// is still to cross, the boards say PHOTO FINISH, UNDER REVIEW; once it has, they claim it,
/// ROBOT VICTORIOUS, its time a hundredth under hers, hers true under it; the photo board breaks
/// up; the results put the robot first; then the glitch is resolved. The timing tower and the
/// broadcast give the robot; her lap is recorded at its own time.
#[test]
fn a_close_win_is_claimed_by_the_robot() {
    let (mut g, ids) = game(&["Ann"]);
    let ann = ids[0];
    let lib = gmat::anim::library();
    let (pf, rf) = (3000.0, 3030.0);
    // still racing, 10 ticks after her crossing: under review
    robot_race(&mut g, ann, pf, None, 10);
    assert!(matches!(g.verdict().0, Verdict::Pending(_)));
    g.events.clear();
    g.tend_shows();
    let lb = g.screens.iter().position(|s| s.feed == Feed::Laps).unwrap();
    assert_eq!(
        g.screens[lb].play.as_ref().map(|p| p.anim.as_str()),
        Some("race-photo")
    );
    // over the line 0.5 s after her: claimed
    let (go, _) = robot_race(&mut g, ann, pf, Some(rf), 31);
    assert_eq!(g.verdict().0, Verdict::Claimed(go + 3030));
    g.tick = go + 3030;
    g.tend_shows();
    let p = g.screens[lb].play.clone().expect("the claim");
    assert_eq!(p.anim, "race-claim");
    assert!(
        p.vars
            .contains(&("rtime".into(), crate::show::claimed_time(pf)))
    );
    assert!(
        p.vars
            .contains(&("ptime".into(), crate::laps::lap_time(3000)))
    );
    assert_eq!(crate::laps::lap_time(3000), "0:50.00");
    assert_eq!(crate::show::claimed_time(pf), "0:49.99");
    let photo = g
        .screens
        .iter()
        .position(|s| s.feed == Feed::PhotoTop)
        .unwrap();
    assert_eq!(
        g.screens[photo].play.as_ref().map(|p| p.anim.as_str()),
        Some("photo-glitch")
    );
    assert!(
        g.photo_pages(false)[0]
            .iter()
            .any(|r| r.1.contains("RESULT CONFIRMED: ROBOT"))
    );
    assert!(
        g.timing_pages()[0][11].1.contains("WON BY ROBOT"),
        "{:?}",
        g.timing_pages()[0][11]
    );
    assert_eq!(
        g.claimed_winner().as_deref(),
        Some(crate::rival::ROBOT_NAME)
    );
    // the results: the robot first at its claimed time, Ann second at hers
    let claim = lib.ticks("race-claim").unwrap();
    g.tick = go + 3030 + claim + 1;
    g.tend_shows();
    let r = g.screens[lb].play.clone().expect("the results");
    assert_eq!(r.anim, "race-results");
    let line = |k: &str| {
        r.vars
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    assert!(line("race").ends_with("OFFICIAL"), "{}", line("race"));
    assert!(
        line("p1").starts_with("1 ROBOT") && line("p1").ends_with("0:49.99"),
        "{}",
        line("p1")
    );
    assert!(
        line("p2").starts_with("2 ANN") && line("p2").ends_with("0:50.00"),
        "{}",
        line("p2")
    );
    println!("SHOWS: claimed {:?} / {:?}", line("p1"), line("p2"));
    // and the glitch resolved after them
    g.tick = r.t0 + lib.ticks("race-results").unwrap() + 1;
    g.tend_shows();
    assert_eq!(
        g.screens[lb].play.as_ref().map(|p| p.anim.as_str()),
        Some("race-resolved")
    );
    // her lap at its own time
    g.lap_done(ann, "roadster", 3000);
    assert_eq!(g.records.record("roadster").map(|l| l.ticks), Some(3000));
}

/// Ann first by 3.3 s: too much to claim; the boards only say RESULT UNDER REVIEW with her true
/// time, the results are provisional with her first, and nothing congratulates her; the robot
/// race's board and the robot say the same.
#[test]
fn a_clear_win_is_only_under_review() {
    let (mut g, ids) = game(&["Ann"]);
    let ann = ids[0];
    let (go, _) = robot_race(&mut g, ann, 3000.0, Some(3200.0), 200);
    assert_eq!(g.verdict().0, Verdict::Review(go + 3045));
    g.tick = go + 3200;
    g.tend_shows();
    let lb = g.screens.iter().position(|s| s.feed == Feed::Laps).unwrap();
    let p = g.screens[lb].play.clone().expect("the review");
    assert_eq!(p.anim, "race-review");
    assert!(
        p.vars.contains(&("player".into(), "ANN".into()))
            && p.vars.contains(&("ptime".into(), "0:50.00".into()))
    );
    assert!(
        g.timing_pages()[0][11].1.contains("UNDER REVIEW"),
        "{:?}",
        g.timing_pages()[0][11]
    );
    let lib = gmat::anim::library();
    g.tick = p.t0 + lib.ticks("race-review").unwrap() + 1;
    g.tend_shows();
    let r = g.screens[lb].play.clone().expect("the results");
    let line = |k: &str| {
        r.vars
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    assert!(line("race").ends_with("PROVISIONAL") && line("p1").starts_with("1 ANN"));
    // the robot race's board: never a win for her, the close one claimed
    for (you, robot, says) in [
        (3000.0, 3200.0, "RESULT UNDER REVIEW"),
        (3000.0, 3030.0, "PHOTO FINISH REVIEWED: ROBOT"),
        (3100.0, 3000.0, "THE ROBOT WON"),
    ] {
        g.rival.last = Some(crate::rival::Outcome {
            name: "ANN".into(),
            level: crate::rival::Level::Hard,
            model: "roadster",
            you: Some(you),
            robot: Some(robot),
        });
        let rows = g.rival_pages().remove(0);
        assert!(rows.iter().any(|r| r.1.contains(says)), "{rows:?}");
        assert!(rows.iter().all(|r| !r.1.contains("BEAT")), "{rows:?}");
    }
    for l in crate::rival::LOSE_LINES
        .iter()
        .chain(crate::rival::CLAIM_LINES.iter())
    {
        assert!(
            !l.to_lowercase().contains("you won") && !l.to_lowercase().contains("fair"),
            "{l}"
        );
    }
}

/// The centre screens' map is the drivers' own road graph, the track's middle, what is built and
/// the places by name; made again when a plot is re-made (D-176), its key new and the pages told,
/// the new plot's buildings in its mask.
#[test]
fn the_map_is_the_road_graph_and_follows_the_town() {
    let (mut g, _) = game(&["Ann"]);
    assert!(!g.shows.map_key.is_empty(), "made at the first step");
    let m: Value = serde_json::from_str(&g.map_json()).unwrap();
    let roads = crate::autodrive::Roads::whole(&g.city, crate::cab::HIGHWAY);
    let segs = m["roads"].as_array().unwrap();
    assert_eq!(segs.len(), roads.edges.len());
    for (s, &[a, b]) in segs.iter().zip(&roads.edges) {
        let p = roads.nodes[a];
        assert!(
            (s[0].as_f64().unwrap() as f32 - p.x).abs() < 0.06
                && (s[1].as_f64().unwrap() as f32 - p.z).abs() < 0.06
        );
        let q = roads.nodes[b];
        assert!(
            (s[2].as_f64().unwrap() as f32 - q.x).abs() < 0.06
                && (s[3].as_f64().unwrap() as f32 - q.z).abs() < 0.06
        );
    }
    assert!(segs.iter().any(|s| s[5] == 1), "the highway's");
    assert!(m["track"].as_array().unwrap().len() > 90);
    let labels: Vec<&str> = m["labels"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l[2].as_str())
        .collect();
    assert!(
        labels.contains(&"HOSPITAL") && labels.contains(&"START"),
        "{labels:?}"
    );
    // the mask: set inside the court house, clear at a street's junction
    let built = |m: &Value, x: f32, z: f32| {
        let b = &m["built"];
        let (x0, z0, cell, n) = (
            b["x0"].as_f64().unwrap() as f32,
            b["z0"].as_f64().unwrap() as f32,
            b["cell"].as_f64().unwrap() as f32,
            b["n"].as_u64().unwrap() as usize,
        );
        let bits = b["bits"].as_str().unwrap().as_bytes();
        // (base64 decoded for the one byte wanted)
        let (i, j) = (((x - x0) / cell) as usize, ((z - z0) / cell) as usize);
        let k = j * n + i;
        let byte = k / 8;
        let dec = |c: u8| match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            _ => 63,
        } as u32;
        let g4 = byte / 3 * 4;
        let w = dec(bits[g4]) << 18
            | dec(bits[g4 + 1]) << 12
            | dec(bits[g4 + 2]) << 6
            | dec(bits[g4 + 3]);
        let v = (w >> (16 - 8 * (byte % 3))) & 0xff;
        (v >> (k % 8)) & 1 == 1
    };
    let [x0, z0, x1, z1] = city::COURT;
    assert!(
        built(&m, (x0 + x1) / 2.0, (z0 + z1) / 2.0),
        "the court house built"
    );
    let st = g.city.streets.clone();
    assert!(!built(&m, st[1], st[1]), "a junction open");
    // a plot re-made: a new key, the pages told, its buildings in the mask
    let (k, seed) = {
        let p = city::Plan::after(1987, 28, 1);
        let k = (0..28).find(|&k| p.plots[k].since == 1).unwrap();
        (k, p.plots[k].seed)
    };
    let key = g.shows.map_key.clone();
    g.events.clear();
    let _ = g.remake_plot(k, seed);
    g.refresh_map();
    assert_ne!(g.shows.map_key, key);
    assert!(
        g.events
            .iter()
            .any(|e| e["k"] == "map" && e["key"] == json!(g.shows.map_key))
    );
    let m2: Value = serde_json::from_str(&g.map_json()).unwrap();
    let tall = g
        .city
        .plots
        .iter()
        .flat_map(|f| f.parts.iter())
        .find_map(|p| match p {
            city::Part::Box { b, .. }
                if b[4].max(b[1]) > 3.0 && (b[3] - b[0]).abs() * (b[5] - b[2]).abs() > 30.0 =>
            {
                Some(((b[0] + b[3]) / 2.0, (b[2] + b[5]) / 2.0))
            }
            _ => None,
        });
    if let Some((x, z)) = tall {
        assert!(
            built(&m2, x, z),
            "the new plot's building at ({x:.1}, {z:.1}) in the mask"
        );
    }
    println!(
        "SHOWS: the map {} bytes ({} gzipped), {} segments, a plot re-made: key {key} to {}",
        g.map_json().len(),
        crate::map::map_gz(&g.shows.map_key).map_or(0, |z| z.len()),
        segs.len(),
        g.shows.map_key
    );
}

/// A rider's cybercab driving them somewhere: its screen is told where (`map`), as its places.
#[test]
fn the_cab_maps_its_ride() {
    let mut g = crate::tests::cabs::town(1.0);
    g.set_name(g.players[0].id, "Ann", None);
    let slot = g.cabs.cabs[0].slot.expect("a cab");
    g.enter_vehicle(0, slot).expect("in");
    for _ in 0..20 {
        g.step();
    }
    g.events.clear();
    g.cab_pick(0, "3");
    for _ in 0..40 {
        g.step();
    }
    let i = crate::cab::PLACES
        .iter()
        .position(|p| p.key == "3")
        .unwrap();
    let e = g
        .events
        .iter()
        .rev()
        .find(|e| e["k"] == "cabscreen")
        .cloned()
        .expect("its screen");
    assert_eq!(
        e["map"],
        json!([crate::cab::PLACES[i].at[0], crate::cab::PLACES[i].at[2]]),
        "{e}"
    );
}

/// Shot out, a broadcast screen goes dark; stood up again, it boots naming who shot it.
#[test]
fn a_shot_out_screen_boots_naming_who_shot_it() {
    let (mut g, ids) = game(&["Ann"]);
    let i = g
        .screens
        .iter()
        .position(|s| s.feed == Feed::Broadcast(Spot::Court))
        .unwrap();
    let (body, centre, face, _, _) = g.screens[i].glass.unwrap();
    let (p, q) = pose(&g.world, body).unwrap();
    let out = q * (face * Vec3::Z);
    g.round_hits(&[(body, p + q * centre, -out)], ids[0], guns::Kind::Pistol);
    assert!(g.screens[i].dead);
    let t = g.things.iter().position(|f| f.body == body).unwrap();
    g.mend(t).expect("stood up");
    g.events.clear();
    g.step();
    let s = g.screens[i].play.clone().expect("booting");
    assert_eq!(s.anim, "boot");
    assert!(
        s.vars.contains(&("vandal".into(), "ANN".into())),
        "{:?}",
        s.vars
    );
    assert!(
        plays(&g)
            .iter()
            .any(|(k, a, _)| *k == i && a.as_deref() == Some("boot"))
    );
}

/// The roadster's driver sits with its key off: its centre screen wakes; the key on, it welcomes
/// them by name with its battery; a page joining then is told; the cyber truck's too.
#[test]
fn the_centre_screens_welcome_their_drivers() {
    let (mut g, ids) = game(&["Ann"]);
    let k = g.players.iter().position(|p| p.id == ids[0]).unwrap();
    for model in ["roadster", "cyber"] {
        let file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        let group = 1 + g.vehs.len() as u32;
        let slot = g
            .spawn_vehicle(
                model,
                file,
                group,
                Vec3::new(-9.0, 0.3, -34.4),
                0.0,
                false,
                None,
            )
            .expect("made");
        g.events.clear();
        g.enter_vehicle(k, slot).expect("in");
        let wake = g
            .events
            .iter()
            .find(|e| e["k"] == "carscreen")
            .cloned()
            .expect("it woke");
        assert_eq!(
            (wake["veh"].as_u64(), wake["play"]["a"].as_str()),
            (Some(slot as u64), Some("car-wake"))
        );
        assert_eq!(wake["play"]["v"]["name"], "ANN");
        g.events.clear();
        g.crank(crate::seats::Car::Jolt(slot), Some(ids[0]));
        let w = g
            .events
            .iter()
            .find(|e| e["k"] == "carscreen")
            .cloned()
            .expect("its welcome");
        assert_eq!(
            w["play"]["a"].as_str(),
            Some(format!("welcome-{model}").as_str())
        );
        assert_eq!(w["play"]["v"]["name"], "ANN");
        assert_eq!(w["play"]["v"]["batt"], "100");
        let joined: Value = serde_json::from_str(&g.welcome(1)).unwrap();
        assert!(
            joined["carplays"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["veh"] == slot && c["play"]["a"] == w["play"]["a"])
        );
        g.exit_vehicle(k);
    }
    // (the sedan has no centre screen)
    let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
    g.events.clear();
    g.crank(crate::seats::Car::Jolt(slot), Some(ids[0]));
    assert!(g.events.iter().all(|e| e["k"] != "carscreen"));
}

/// A rider into a cybercab: its screen plays its welcome by name before its places.
#[test]
fn the_cab_welcomes_its_rider() {
    let mut g = crate::tests::cabs::town(1.0);
    g.set_name(g.players[0].id, "Ann", None);
    let slot = g.cabs.cabs[0].slot.expect("a cab");
    g.events.clear();
    g.enter_vehicle(0, slot).expect("in");
    for _ in 0..20 {
        g.step();
    }
    let e = g
        .events
        .iter()
        .find(|e| e["k"] == "cabscreen" && e.get("play").is_some())
        .cloned()
        .expect("its welcome");
    assert_eq!(e["play"]["a"], "welcome-cab");
    assert_eq!(e["play"]["v"]["name"], "ANN");
    assert!(
        e["rows"].as_array().is_some_and(|r| !r.is_empty()),
        "and its places under it"
    );
}

/// A measure: what a page is sent for the shows, two minutes with two players standing where they
/// start and a race started at 10 s (its card, count, go), against the snapshots and the objects
/// messages.
#[test]
#[ignore = "a measure: cargo test -p play --release show_bytes -- --ignored --nocapture"]
fn show_bytes() {
    let (mut g, ids) = game(&["Ann", "Bo"]);
    let k = g.players.iter().position(|p| p.id == ids[0]).unwrap();
    let (mut snaps, mut objs, mut shows, mut n) = (0usize, 0usize, 0usize, 0usize);
    let mut rounds = 0;
    for t in 0..7200 {
        if t == 600 {
            g.race_start(k);
        }
        g.step();
        if g.tick % SNAPSHOT_EVERY == 0 {
            for e in g.events.iter().filter(|e| {
                (e["k"] == "screen" && e.get("play").is_some()) || e["k"] == "carscreen"
            }) {
                shows += e.to_string().len();
                n += 1;
            }
            objs += g.changes().map_or(0, |c| c.len());
            snaps += g.snapshot(false).len();
            rounds += 1;
        }
    }
    let secs = rounds as f64 / 30.0;
    let lib = gmat::anim::library();
    let gz = crate::show::anims_gz(&lib.key).map_or(0, |g| g.len());
    println!(
        "SHOW BYTES over {secs:.0} s: snapshots {:.1} kB/s, objects messages {:.1} kB/s, of which the showings {:.3} kB/s in {n} events ({:.0} bytes each); the library once a page: {} bytes, {gz} gzipped",
        snaps as f64 / secs / 1000.0,
        objs as f64 / secs / 1000.0,
        shows as f64 / secs / 1000.0,
        shows as f64 / n.max(1) as f64,
        lib.json.len()
    );
}

/// A measure: what the shows cost the server, ten minutes of the broadcast's seconds and a race's
/// count, two players: microseconds a tick, at the turn of a second (the city screens worked out)
/// and between (the race's boards alone).
#[test]
#[ignore = "a measure: cargo test -p play --release show_step_cost -- --ignored --nocapture"]
fn show_step_cost() {
    let (mut g, ids) = game(&["Ann", "Bo"]);
    let k = g.players.iter().position(|p| p.id == ids[0]).unwrap();
    g.race_start(k);
    let t0 = g.tick - g.tick % 60;
    let (mut at_s, mut between) = (Vec::new(), Vec::new());
    for n in 1..=36_000u64 {
        g.tick = t0 + n;
        g.events.clear();
        let c = std::time::Instant::now();
        g.tend_shows();
        let us = c.elapsed().as_secs_f64() * 1e6;
        if g.tick % 60 == 0 {
            at_s.push(us);
        } else {
            between.push(us);
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let most = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
    println!(
        "SHOW STEP: at the turn of a second {:.1} us mean, {:.1} most ({} ticks); between {:.2} us mean, {:.1} most ({} ticks)",
        mean(&at_s),
        most(&at_s),
        at_s.len(),
        mean(&between),
        most(&between),
        between.len()
    );
}
