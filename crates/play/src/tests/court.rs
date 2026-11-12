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
        .filter(|v| v["t"] == "court")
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
    let mut groups: Vec<&str> = SPECS.iter().map(|s| s.group).collect();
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

/// A change asked at kiosk `i` as the page sends it.
fn ask(g: &mut Game, i: usize, json: &str) {
    let mut v: Value = serde_json::from_str(json).unwrap();
    v["kiosk"] = json!(i);
    let a: crate::court::Ask = serde_json::from_value(v).expect("a court ask");
    let id = g.players[0].id;
    g.court_ask(id, a);
}

/// The `rule` events since the last look, their text.
fn rules(g: &mut Game) -> Vec<String> {
    std::mem::take(&mut g.events)
        .into_iter()
        .filter(|e| e["k"] == "rule")
        .filter_map(|e| e["text"].as_str().map(String::from))
        .collect()
}

/// D-146's addition (the owner: "i think all switches in court room now available to everyone,
/// like the sun switch"): a player who is not the owner, in the game on the tailnet, changes a
/// setting that takes hold now at the kiosk they stand at; it is changed, logged, told to everyone,
/// and the kiosk's rows come back with the new value; back to its default the same way. The same
/// player at the same kiosk is refused a setting that takes a restart, and one of another kiosk's.
#[test]
fn anyone_at_a_kiosk_changes_a_live_rule_but_not_one_that_takes_a_restart() {
    let (mut g, rx) = game();
    g.players[0].tailnet = true;
    g.players[0].name = "kid".into();
    at_kiosk(&mut g, &rx, 0);
    assert_eq!(city::KIOSKS[0].2, "Horde");
    let before = g.settings.get(K::Horde);
    rules(&mut g);
    ask(&mut g, 0, r#"{"key": "horde", "value": 12}"#);
    assert_eq!(g.settings.get(K::Horde), 12.0, "from {before}");
    let told = rules(&mut g);
    println!("COURT told: {told:?}");
    assert_eq!(
        told,
        vec!["kid set zombies to keep to 12 at the court house".to_string()]
    );
    let m = courts(&rx).pop().expect("the kiosk's rows again");
    assert_eq!(m["may"], true);
    let horde = m["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "horde")
        .cloned()
        .unwrap();
    assert_eq!(horde["value"].as_f64(), Some(12.0));
    // out of its range: held to it
    ask(&mut g, 0, r#"{"key": "bite_after", "value": 99}"#);
    assert_eq!(g.settings.get(K::BiteAfter), 5.0);
    // back to its default
    ask(&mut g, 0, r#"{"key": "horde", "reset": true}"#);
    assert_eq!(g.settings.get(K::Horde), before);
    // a setting that takes a restart, and another kiosk's: refused, nothing changed
    rules(&mut g);
    let start = g.settings.get(K::HordeStart);
    ask(&mut g, 0, r#"{"key": "horde_start", "value": 2}"#);
    assert_eq!(g.settings.get(K::HordeStart), start);
    let m = courts(&rx).pop().unwrap();
    println!("COURT a restart's: {}", m["said"]);
    assert!(m["said"].as_str().unwrap().contains("restart"));
    let fog = g.settings.get(K::Fog);
    ask(&mut g, 0, r#"{"key": "fog", "value": 0.01}"#);
    assert_eq!(g.settings.get(K::Fog), fog);
    assert!(rules(&mut g).is_empty(), "nothing told");
}

/// From outside the tailnet (gorymatter.com's listener never stamps, D-114) the kiosks only read,
/// unless the server was started with `GORYMATTER_COURT_OPEN=1`; and away from the kiosk nobody
/// changes anything.
#[test]
fn from_outside_the_tailnet_the_kiosks_only_read_unless_opened() {
    let (mut g, rx) = game();
    assert!(!g.court_open, "off unless the server is started with it");
    g.players[0].tailnet = false;
    at_kiosk(&mut g, &rx, 7);
    assert_eq!(city::KIOSKS[7].2, "World");
    g.players[0].input.act += 1;
    g.step();
    let m = courts(&rx).pop().expect("the kiosk's rows");
    assert_eq!(m["may"], false, "read-only");
    let fog = g.settings.get(K::Fog);
    ask(&mut g, 7, r#"{"key": "fog", "value": 0.006}"#);
    assert_eq!(g.settings.get(K::Fog), fog, "refused");
    let m = courts(&rx).pop().unwrap();
    assert_eq!(m["said"].as_str(), Some(crate::court::READ_ONLY));
    // opened for everyone: changed
    g.court_open = true;
    ask(&mut g, 7, r#"{"key": "fog", "value": 0.006}"#);
    assert!((g.settings.get(K::Fog) - 0.006).abs() < 1e-6);
    // the night's clock, at THE WORLD's kiosk
    ask(&mut g, 7, r#"{"night": 0.8}"#);
    assert!((g.settings.moon - 0.8).abs() < 0.01, "{}", g.settings.moon);
    // from the hall's far end: refused
    let court = g.city.court.clone().unwrap();
    put(&mut g, court.switch.x + 3.0, court.switch.z);
    ask(&mut g, 7, r#"{"key": "fog", "reset": true}"#);
    assert!(
        (g.settings.get(K::Fog) - 0.006).abs() < 1e-6,
        "not at the kiosk"
    );
}

/// The page's kiosk sends a change only over the game's socket as `{"court": ...}`, never to the
/// lab's settings route, whose owner-only gate is as it was.
#[test]
fn the_kiosks_change_settings_over_the_game_socket() {
    let page =
        std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).expect("the page");
    let start = page.find("function openCourt").expect("the kiosk's menu");
    let end = page[start..].find("function closeCourt").expect("its end") + start;
    let code = &page[start..end];
    assert!(!code.contains("fetch("), "no request of the lab's");
    assert!(code.contains("ws.send(JSON.stringify({ court:"));
}
