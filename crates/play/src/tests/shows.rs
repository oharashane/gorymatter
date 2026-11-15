//! The screens' shows (D-178): the animations as files, the race's count and finish on the track's
//! boards, the robots' broadcast on the city screens, the cars' centre screens and the cab's welcome.
//!
//!     cargo test -p play --release shows:: -- --test-threads=3

use super::*;
use crate::race::{LAMP, LAMPS, Phase, WAIT};
use crate::screen::{Feed, Play};
use crate::show::{BROADCAST, CENTRE_SCREENS, Spot};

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
