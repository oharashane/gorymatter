//! D-146: the court house walked into by its doors and stopped by its glass; E at each of its
//! kiosks shows that part of the world's settings, live, and every part of them is at one kiosk.
//! D-146's addition: anyone at a kiosk changes its live settings over the game's socket, never one
//! that takes a restart; from outside the tailnet only with the server's `GORYMATTER_COURT_OPEN`.

use super::*;
use crate::settings::{Change, K, SPECS};
use crate::usable::Use;

/// A game with one player, stepped once (the court house is made at the end of the first step).
fn game() -> (Game, Receiver<Out>) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    g.join(tx);
    g.step();
    (g, rx)
}

fn feet(g: &Game) -> Vec3 {
    g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .expect("on foot")
}

/// Player 0 set down at (x, z) on whatever floor is under it, still.
fn put(g: &mut Game, x: f32, z: f32) {
    let floor = g.floor_at(x, z, 3.0);
    let cid = g.players[0].character.expect("a character");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(Vec3::new(x, floor + 0.05, z)))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    for _ in 0..20 {
        g.step();
    }
}

/// W held toward each of `points` (x, z) in turn, each within 0.5 m or `secs` gone: how many were
/// reached, and where the feet ended.
fn walk(g: &mut Game, points: &[(f32, f32)], secs: f32) -> (usize, Vec3) {
    let mut reached = 0;
    'points: for &(x, z) in points {
        for _ in 0..(secs / DT).round() as usize {
            let d = (Vec3::new(x, 0.0, z) - feet(g)).with_y(0.0);
            if d.length() < 0.5 {
                reached += 1;
                continue 'points;
            }
            g.players[0].input.yaw = (-d.x).atan2(-d.z);
            g.players[0].input.f = 1.0;
            g.step();
        }
        break;
    }
    g.players[0].input.f = 0.0;
    for _ in 0..10 {
        g.step();
    }
    (reached, feet(g))
}

/// The `court` messages sent since `rx` was last drained.
fn courts(rx: &Receiver<Out>) -> Vec<Value> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|m| match m {
            Out::Text(t) => serde_json::from_str::<Value>(&t).ok(),
            _ => None,
        })
        .filter(|v| v["t"] == "court" || v["t"] == "court-said")
        .collect()
}

/// Up the steps from the pavement, through each of the three doorways into the hall, its floor
/// four steps over the street; where the glass front is not a door, it stops you.
#[test]
fn the_court_house_is_walked_into_by_its_doors_and_its_glass_holds() {
    let (mut g, _rx) = game();
    let court = g.city.court.clone().expect("the court house");
    let street = g.floor_at(-56.0, -15.0, 3.0);
    let mut rows = Vec::new();
    for door in &court.doors {
        put(&mut g, -56.0, door.z);
        let path = [(-64.0, door.z), (-70.0, door.z), (-74.0, door.z)];
        let (n, end) = walk(&mut g, &path, 8.0);
        println!(
            "COURT through the doorway at z {:.1}: {n} of {} points, the feet at ({:.2}, {:.2}, {:.2}), {:.2} m over the street",
            door.z,
            path.len(),
            end.x,
            end.y,
            end.z,
            end.y - street
        );
        rows.push((n, path.len(), end));
    }
    for (n, of, end) in &rows {
        assert_eq!(n, of, "walked in");
        assert!(
            (end.y - court.floor).abs() < 0.1,
            "on the hall's floor: {end}"
        );
    }
    // (a pane: walked at, the feet stay outside the front's line)
    put(&mut g, -56.0, -23.0);
    let (n, end) = walk(&mut g, &[(-72.0, -23.0)], 6.0);
    println!("COURT at a pane: the feet stopped at x {:.2}", end.x);
    assert_eq!(n, 0);
    assert!(end.x > city::COURT[2], "through the glass: {end}");
}

/// Each kiosk looked at with E sends you its part of the world's settings, the very rows the
/// settings page has, values as they are now (a change shows at the next look); every part of the
/// settings is at one kiosk and only one.
#[test]
fn e_at_each_kiosk_shows_its_part_of_the_rules() {
    let (mut g, rx) = game();
    let court = g.city.court.clone().expect("the court house");
    assert_eq!(court.kiosks.len(), city::KIOSKS.len());
    // (but the owner's switch for the kiosks themselves, which no kiosk shows, D-146's addition, and
    // the model dark magic asks, which costs money, D-203; and the triage switches, the owner's
    // alone, D-214)
    let mut groups: Vec<&str> = SPECS
        .iter()
        .map(|s| s.group)
        .filter(|g| *g != "Court house" && *g != "Dark magic" && *g != "Triage")
        .collect();
    groups.dedup();
    groups.sort();
    groups.dedup();
    let mut shown: Vec<&str> = city::KIOSKS.iter().map(|k| k.2).collect();
    shown.sort();
    assert_eq!(shown, groups, "every part of the settings at one kiosk");
    for (i, q) in court.kiosks.iter().enumerate() {
        let screen = Vec3::from(q.screen);
        put(&mut g, screen.x, screen.z + q.face * 1.1);
        g.look_at(0, screen);
        g.step();
        assert_eq!(g.usable(0), Some(Use::Court(i)), "kiosk {i}");
        courts(&rx);
        g.players[0].input.act += 1;
        g.step();
        let got = courts(&rx);
        assert_eq!(got.len(), 1, "kiosk {i}: one answer");
        let m = &got[0];
        let (title, _, group) = city::KIOSKS[q.n];
        assert_eq!(
            (m["title"].as_str(), m["group"].as_str()),
            (Some(title), Some(group))
        );
        let rows = m["rows"].as_array().expect("rows");
        let want = SPECS.iter().filter(|s| s.group == group).count();
        assert!(
            want > 0 && rows.len() == want,
            "kiosk {i}: {} rows",
            rows.len()
        );
        assert!(
            rows.iter()
                .all(|r| r["group"] == group && r["what"].is_string())
        );
        let live = rows.iter().filter(|r| r["applies"] != "restart").count();
        println!(
            "COURT kiosk {i} {title}: {} rows, {live} changed without a restart",
            rows.len()
        );
    }
    // live: a change made through the settings shows at the next look
    let q = &court.kiosks[0];
    let screen = Vec3::from(q.screen);
    put(&mut g, screen.x, screen.z + q.face * 1.1);
    g.look_at(0, screen);
    g.step();
    g.settings_cmd(Some(Change::Set(vec![(K::BiteAfter, 2.5)])));
    courts(&rx);
    g.players[0].input.act += 1;
    g.step();
    let m = courts(&rx).pop().expect("an answer");
    let bite = m["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "bite_after")
        .expect("the bite's row")
        .clone();
    assert_eq!(bite["value"].as_f64(), Some(2.5));
}

/// Player 0 stood before kiosk `i`, looking at its screen, its message drained.
fn at_kiosk(g: &mut Game, rx: &Receiver<Out>, i: usize) {
    let q = g.city.court.as_ref().unwrap().kiosks[i].clone();
    let screen = Vec3::from(q.screen);
    put(g, screen.x, screen.z + q.face * 1.1);
    g.look_at(0, screen);
    g.step();
    courts(rx);
}

/// A visitor from the public site, as the socket knows them (`client`: their hashed address).
fn visitor(client: u64) -> crate::court::From {
    crate::court::From {
        public: true,
        client: Some(client),
    }
}

/// A change asked at kiosk `i` as the page sends it, by player 0 as visitor 1.
fn ask(g: &mut Game, i: usize, json: &str) {
    ask_from(g, i, json, visitor(1));
}

fn ask_from(g: &mut Game, i: usize, json: &str, from: crate::court::From) {
    let mut v: Value = serde_json::from_str(json).unwrap();
    v["kiosk"] = json!(i);
    let a: crate::court::Ask = serde_json::from_value(v).expect("a court ask");
    let id = g.players[0].id;
    g.court_ask(id, a, from);
}

/// The `rule` events since the last look, their text.
fn rules(g: &mut Game) -> Vec<String> {
    std::mem::take(&mut g.events)
        .into_iter()
        .filter(|e| e["k"] == "rule")
        .filter_map(|e| e["text"].as_str().map(String::from))
        .collect()
}

/// Steps `secs` of the game (the court house's rate: one change a visitor every 5 s).
fn wait(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// D-146's addition (the owner: "i think all switches in court room now available to everyone,
/// like the sun switch"; then of the public site: "yes let's allow visitors on public site to
/// change"): a visitor from the public site, not the owner, changes a setting that takes hold now
/// at the kiosk they stand at; it is changed, remembered, told to everyone, and the kiosk's rows
/// come back with the new value. Held to the kiosk's own range where tighter; a setting that takes
/// a restart and another kiosk's are refused with a short answer; from the hall's middle nothing
/// changes.
#[test]
fn anyone_at_a_kiosk_changes_a_live_rule_but_not_one_that_takes_a_restart() {
    let (mut g, rx) = game();
    g.players[0].name = "kid".into();
    at_kiosk(&mut g, &rx, 0);
    assert_eq!(city::KIOSKS[0].2, "Horde");
    let before = g.settings.get(K::Horde);
    rules(&mut g);
    ask(&mut g, 0, r#"{"key": "horde", "value": 10}"#);
    assert_eq!(g.settings.get(K::Horde), 10.0, "from {before}");
    let told = rules(&mut g);
    println!("COURT told: {told:?}");
    assert_eq!(
        told,
        vec!["kid set zombies to keep to 10 at the court house".to_string()]
    );
    let m = courts(&rx).pop().expect("the kiosk's rows again");
    assert_eq!(
        (m["t"].as_str(), m["may"].as_bool()),
        (Some("court"), Some(true))
    );
    let horde = m["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "horde")
        .cloned()
        .unwrap();
    assert_eq!(horde["value"].as_f64(), Some(10.0));
    assert_eq!(horde["court"], true, "as the kiosk set it");
    assert_eq!(
        horde["kmax"].as_f64(),
        Some(crate::court::HORDE_MOST as f64)
    );
    // past the kiosk's own range: held to it (the settings page's goes to 300 m)
    wait(&mut g, 5.1);
    ask(&mut g, 0, r#"{"key": "aggro", "value": 300}"#);
    assert_eq!(g.settings.get(K::Aggro), 150.0);
    // a setting that takes a restart, and another kiosk's: refused with a short answer, nothing
    // changed or told
    wait(&mut g, 5.1);
    rules(&mut g);
    courts(&rx);
    let start = g.settings.get(K::HordeStart);
    ask(&mut g, 0, r#"{"key": "horde_start", "value": 2}"#);
    assert_eq!(g.settings.get(K::HordeStart), start);
    let m = courts(&rx).pop().unwrap();
    println!("COURT a restart's: {m}");
    assert_eq!(m["t"], "court-said");
    assert!(m["said"].as_str().unwrap().contains("restart"));
    assert!(m.get("rows").is_none(), "not the rows again");
    let fog = g.settings.get(K::Fog);
    ask(&mut g, 0, r#"{"key": "fog", "value": 0.01}"#);
    assert_eq!(g.settings.get(K::Fog), fog);
    assert!(rules(&mut g).is_empty(), "nothing told");
    // from the hall's middle: refused
    let court = g.city.court.clone().unwrap();
    put(&mut g, court.switch.x + 3.0, court.switch.z);
    ask(&mut g, 0, r#"{"key": "horde", "reset": true}"#);
    assert_eq!(g.settings.get(K::Horde), 10.0, "not at the kiosk");
}

/// The rate: a visitor's second change within 5 s is refused (as the same person coming back in
/// as another player: their address is the same), and after it made; a tailnet player's within
/// 3 s; past the whole server's 30 a minute everyone is refused. The owner's switch (the
/// `court_closed` setting) and the server's environment (`GORYMATTER_COURT_CLOSED=1`) each make
/// every kiosk read only.
#[test]
fn the_kiosks_keep_a_rate_and_close_on_the_owner_s_switch() {
    let (mut g, rx) = game();
    assert!(!g.court_closed && g.court_may(), "open unless closed");
    at_kiosk(&mut g, &rx, 7);
    assert_eq!(city::KIOSKS[7].2, "World");
    ask(&mut g, 7, r#"{"key": "fog", "value": 0.006}"#);
    assert!((g.settings.get(K::Fog) - 0.006).abs() < 1e-6);
    wait(&mut g, 2.0);
    courts(&rx);
    // (the same address as another player: the same person)
    let id = g.players[0].id;
    g.players[0].id = id + 77;
    ask(&mut g, 7, r#"{"key": "fog", "value": 0.007}"#);
    g.players[0].id = id;
    assert!((g.settings.get(K::Fog) - 0.006).abs() < 1e-6, "too soon");
    assert_eq!(
        courts(&rx).pop().unwrap()["said"].as_str(),
        Some(crate::court::TOO_SOON)
    );
    // another visitor at once: made
    ask_from(&mut g, 7, r#"{"night": 0.8}"#, visitor(2));
    assert!((g.settings.moon - 0.8).abs() < 0.01, "{}", g.settings.moon);
    // a tailnet player: 3 s apart
    let tail = crate::court::From {
        public: false,
        client: Some(3),
    };
    ask_from(&mut g, 7, r#"{"key": "fog", "value": 0.005}"#, tail);
    wait(&mut g, 3.1);
    ask_from(&mut g, 7, r#"{"key": "fog", "value": 0.004}"#, tail);
    assert!((g.settings.get(K::Fog) - 0.004).abs() < 1e-6);
    // the whole server's minute full (others' changes): refused
    wait(&mut g, 5.1);
    for i in 0..30 {
        g.court_log.push_back(crate::court::Changed {
            tick: g.tick,
            id: 1000 + i,
            who: format!("other {i}"),
            person: 1000 + i as u64,
            public: true,
            key: "fog",
            old: 0.0,
            new: 0.0,
        });
    }
    ask(&mut g, 7, r#"{"key": "fog", "reset": true}"#);
    assert!(
        (g.settings.get(K::Fog) - 0.004).abs() < 1e-6,
        "the server's minute"
    );
    g.court_log.clear();
    // the owner's switch, from the settings page
    g.settings_cmd(Some(Change::Set(vec![(K::CourtClosed, 1.0)])));
    courts(&rx);
    ask(&mut g, 7, r#"{"key": "fog", "reset": true}"#);
    assert!((g.settings.get(K::Fog) - 0.004).abs() < 1e-6, "closed");
    assert_eq!(
        courts(&rx).pop().unwrap()["said"].as_str(),
        Some(crate::court::READ_ONLY)
    );
    // and no kiosk shows the switch, so none changes it
    assert!(city::KIOSKS.iter().all(|k| k.2 != "Court house"));
    g.settings_cmd(Some(Change::Set(vec![(K::CourtClosed, 0.0)])));
    g.court_closed = true;
    ask(&mut g, 7, r#"{"key": "fog", "reset": true}"#);
    assert!(
        (g.settings.get(K::Fog) - 0.004).abs() < 1e-6,
        "closed by the environment"
    );
}

/// The kiosks' changes lie over the owner's settings in memory: never written to the settings
/// file; the owner's own change of a setting takes the kiosk's away; the owner's undo puts them all
/// back; and once the server has stood empty a while they are gone by themselves. The changes are
/// listed in the lab's settings view.
#[test]
fn the_kiosks_changes_are_a_layer_the_owner_undoes() {
    let (mut g, rx) = game();
    let dir = std::env::temp_dir().join(format!("court-layer-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("settings.json");
    let _ = std::fs::remove_file(&file);
    g.settings = crate::settings::Live::open(Some(file.clone()));
    g.players[0].name = "kid".into();
    at_kiosk(&mut g, &rx, 0);
    let (horde, bite) = (g.settings.get(K::Horde), g.settings.get(K::BiteAfter));
    ask(&mut g, 0, r#"{"key": "horde", "value": 3}"#);
    wait(&mut g, 5.1);
    ask(&mut g, 0, r#"{"key": "bite_after", "value": 4}"#);
    assert_eq!(
        (g.settings.get(K::Horde), g.settings.get(K::BiteAfter)),
        (3.0, 4.0)
    );
    assert!(!file.exists(), "nothing written to the settings file");
    let v = g.settings_cmd(None);
    let listed = v["court"]["changes"]
        .as_array()
        .expect("the changes listed")
        .clone();
    println!("COURT listed: {listed:?}");
    assert_eq!(listed.len(), 2);
    assert_eq!(
        (
            listed[0]["who"].as_str(),
            listed[0]["key"].as_str(),
            listed[0]["public"].as_bool()
        ),
        (Some("kid"), Some("bite_after"), Some(true))
    );
    // the owner sets the bite: theirs holds, written; the kiosk's horde still lies over it
    g.settings_cmd(Some(Change::Set(vec![(K::BiteAfter, 2.0)])));
    assert_eq!(g.settings.get(K::BiteAfter), 2.0);
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("bite_after")
    );
    assert!(!std::fs::read_to_string(&file).unwrap().contains("horde"));
    // the owner's undo
    let v = g.settings_cmd(Some(
        crate::settings::change_of(br#"{"do": "court-undo"}"#).unwrap(),
    ));
    println!("COURT undo: {}", v["said"]);
    assert_eq!(
        (g.settings.get(K::Horde), g.settings.get(K::BiteAfter)),
        (horde, 2.0)
    );
    assert!(v["court"]["changes"].as_array().unwrap().is_empty());
    let _ = bite;
    // the server empty a while: the kiosks' changes go by themselves
    wait(&mut g, 5.1);
    ask(&mut g, 0, r#"{"key": "horde", "value": 4}"#);
    assert_eq!(g.settings.get(K::Horde), 4.0);
    let id = g.players[0].id;
    g.leave(id);
    g.step();
    // (ten minutes on: the game's clock moved on by them, nobody in it)
    g.court_empty = Some(g.tick);
    g.tick += crate::court::EMPTY_FOR;
    g.step();
    assert_eq!(
        g.settings.get(K::Horde),
        horde,
        "gone once the server stood empty"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The socket's court message: its fields and types fixed (an unknown field, a value that is not a
/// number, a kiosk that is not a number: not a court message at all); a person is their address
/// salted and hashed, from the router's stamp or Cloudflare's header; the page sends a change only
/// over the game's socket, never to the lab's route, and shows the line told to everyone as text.
#[test]
fn the_kiosks_change_settings_over_the_game_socket() {
    use crate::court::Said;
    let ok = |t: &str| serde_json::from_str::<Said>(t).is_ok();
    assert!(ok(r#"{"court": {"kiosk": 0, "key": "horde", "value": 3}}"#));
    assert!(ok(r#"{"court": {"kiosk": 7, "night": 0.3}}"#));
    assert!(!ok(
        r#"{"court": {"kiosk": 0, "key": "horde", "value": "3"}}"#
    ));
    assert!(!ok(
        r#"{"court": {"kiosk": 0, "key": "horde", "value": 3, "as": "owner"}}"#
    ));
    assert!(!ok(r#"{"court": {"kiosk": "0", "key": "horde"}}"#));
    assert!(!ok(r#"{"court": {"kiosk": -1}}"#));
    assert!(!ok(r#"{"court": {"kiosk": 0}, "set": {"horde": 24}}"#));
    // (and a cab's pick, D-148, is never a court message, nor a court message a pick: a message
    // naming both is not a court message)
    let pick = |t: &str| serde_json::from_str::<crate::cab::Pick>(t).is_ok();
    assert!(!ok(r#"{"cab": "3"}"#) && pick(r#"{"cab": "3"}"#));
    assert!(!pick(
        r#"{"court": {"kiosk": 0, "key": "horde", "value": 3}}"#
    ));
    assert!(!ok(
        r#"{"court": {"kiosk": 0, "key": "horde", "value": 3}, "cab": "3"}"#
    ));
    let head = |extra: &str| {
        crate::settings::Head::parse(
            format!("GET /ws HTTP/1.1\r\nHost: g\r\nUpgrade: websocket\r\n{extra}\r\n").as_bytes(),
        )
        .unwrap()
    };
    let a = crate::court::client_of(&head("CF-Connecting-IP: 203.0.113.9\r\n"));
    let b = crate::court::client_of(&head("CF-Connecting-IP: 203.0.113.9\r\n"));
    let c = crate::court::client_of(&head("CF-Connecting-IP: 203.0.113.10\r\n"));
    assert!(a.is_some() && a == b && a != c);
    assert_eq!(crate::court::client_of(&head("")), None);
    assert_ne!(a, Some(0), "hashed, not kept");
    let page =
        std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).expect("the page");
    let start = page.find("function openCourt").expect("the kiosk's menu");
    let end = page[start..].find("function closeCourt").expect("its end") + start;
    let code = &page[start..end];
    assert!(!code.contains("fetch("), "no request of the lab's");
    assert!(code.contains("ws.send(JSON.stringify({ court:"));
    let told = &page[page.find("function ruleSaid").expect("the line told")..];
    let told = &told[..told.find("\n}").unwrap()];
    assert!(
        told.contains("el.textContent =") && !told.contains("innerHTML"),
        "{told}"
    );
}

/// The kiosks' caps measured (D-146's addition): the town's server step with the settings in
/// `COURT_MEASURE` (`key=value,...`, as the settings take them; none: the defaults), one player
/// standing where players start, `COURT_WARM` s to let the horde rise and come (40), then
/// `COURT_SECS` s measured (30): the process's CPU a step (all its threads, from /proc, as
/// `step_time`), the wall's, the bodies, the zombies standing, and the memory the process holds.
///     COURT_MEASURE=horde=24,rise_every=1 cargo test -p play --release kiosk_caps_measured -- --ignored --nocapture
#[test]
#[ignore = "a measure: COURT_MEASURE=key=value,... cargo test -p play --release kiosk_caps_measured -- --ignored --nocapture"]
fn kiosk_caps_measured() {
    let (mut g, _rx) = game();
    let list = std::env::var("COURT_MEASURE").unwrap_or_default();
    for kv in list.split(',').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').expect("key=value");
        let spec = SPECS.iter().find(|s| s.key == k).expect("a setting");
        let v: f32 = v.parse().expect("a number");
        g.settings_cmd(Some(Change::Set(vec![(spec.k, v)])));
    }
    let secs = |var: &str, d: f32| {
        std::env::var(var)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    wait(&mut g, secs("COURT_WARM", 40.0));
    let cpu = || {
        std::fs::read_to_string("/proc/self/stat").map_or(0.0, |s| {
            let f: Vec<&str> = s
                .rsplit(')')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            (tick(11) + tick(12)) * 10.0
        })
    };
    let rss = || {
        std::fs::read_to_string("/proc/self/statm").map_or(0.0, |s| {
            s.split_whitespace()
                .nth(1)
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0)
                * 4096.0
                / 1e6
        })
    };
    let n = (secs("COURT_SECS", 30.0) / DT).round() as usize;
    let (t0, c0) = (std::time::Instant::now(), cpu());
    let mut zombies = 0;
    let mut most = 0;
    for _ in 0..n {
        g.step();
        zombies += g.zombies.len();
        most = most.max(g.zombies.len());
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let c = (cpu() - c0) / n as f64;
    println!(
        "CAPS [{list}]: {c:.2} ms of CPU a step ({ms:.2} ms of wall), {} bodies, {:.1} zombies on average ({most} at most), {:.0} MB held",
        g.world.body_count(),
        zombies as f64 / n as f64,
        rss()
    );
}
