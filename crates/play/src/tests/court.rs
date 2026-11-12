//! D-146: the court house walked into by its doors and stopped by its glass; E at each of its
//! kiosks shows that part of the world's settings, live, and every part of them is at one kiosk;
//! the page sends a change only where the settings page does, through the settings' own gate.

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

/// The page's kiosk asks the settings whether it may change them and sends a change only to the
/// settings' own route with the settings page's header (D-75's gate decides); the game's socket
/// takes no change of a setting.
#[test]
fn the_kiosks_change_settings_only_through_the_settings_gate() {
    let page =
        std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).expect("the page");
    let start = page.find("function openCourt").expect("the kiosk's menu");
    let end = page[start..].find("function closeCourt").expect("its end") + start;
    let code = &page[start..end];
    assert!(code.contains("fetch('/lab/settings.json'"));
    let posts: Vec<&str> = code
        .match_indices("fetch(")
        .map(|(i, _)| &code[i..])
        .collect();
    assert_eq!(posts.len(), 2, "one read, one change");
    assert!(
        posts[1].starts_with("fetch('/lab/settings', { method: 'POST'")
            && posts[1][..200].contains("'X-Gorymatter-Settings': '1'"),
        "a change as the settings page sends it"
    );
    assert!(!code.contains("ws.send"), "nothing over the game's socket");
}
