//! Webs (D-184), measured: a player held and struggling, the sword cutting them free, a car tearing
//! through, a motorbike caught, a bat caught and eaten, a zombie held, a spider spinning, the cost.
//!
//!     cargo test -p play --release webs -- --nocapture

use super::*;
use crate::spider::tests::{AT, far_game};
use crate::tests::smart::{feet, put};
use crate::webs::{Holder, WEB_HEIGHTS, web_pattern};

/// Two walls 4 m tall and 1 m thick on the far floor, `gap` m apart across x, their middle `ahead`
/// m along +z from `AT`, and a web of spider `spider` between them (as `web_sites` lays one across
/// an alley): the web's index.
pub(crate) fn web_between(g: &mut Game, gap: f32, ahead: f32, spider: usize) -> usize {
    web_at(g, AT + Vec3::Z * ahead, gap, 4.0, spider)
}

/// Two walls `tall` m tall and 1 m thick standing on the ground at `c`, `gap` m apart across x,
/// and a web of spider `spider` between them as `web_sites` lays one: the web's index.
pub(crate) fn web_at(g: &mut Game, c: Vec3, gap: f32, tall: f32, spider: usize) -> usize {
    for side in [1.0f32, -1.0] {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.5, tall / 2.0, 3.0)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(c + Vec3::new(side * (gap / 2.0 + 0.5), tall / 2.0, 0.0)))
                    .friction(0.9),
            )
            .unwrap();
    }
    let l: Vec<Vec3> = WEB_HEIGHTS
        .iter()
        .map(|&h| c + Vec3::new(-gap / 2.0, h, 0.0))
        .collect();
    let r: Vec<Vec3> = WEB_HEIGHTS
        .iter()
        .map(|&h| c + Vec3::new(gap / 2.0, h, 0.0))
        .collect();
    g.make_web(spider, &web_pattern(&l, &r, c.y), true);
    g.webs.list.len() - 1
}

/// Strands of web `w` holding something, and parted.
fn counts(g: &Game, w: usize) -> (usize, usize) {
    let web = &g.webs.list[w];
    (
        web.strands
            .iter()
            .filter(|s| s.on.is_some() && s.parted.is_none())
            .count(),
        web.strands.iter().filter(|s| s.parted.is_some()).count(),
    )
}

/// A player walking (W) at a web across a 4 m gap from 4 m off, `secs`; `cut_at`: their blade swept
/// across the web then. Each second where they are along +z, and the strands holding and parted.
pub(crate) fn walk_in(secs: f32, cut_at: Option<f32>) -> (Game, Vec<(f32, f32, usize, usize)>) {
    walk_in_with(secs, cut_at, false)
}

/// `walk_in`, the world's `web_creep` on or off.
pub(crate) fn walk_in_with(
    secs: f32,
    cut_at: Option<f32>,
    creep: bool,
) -> (Game, Vec<(f32, f32, usize, usize)>) {
    let mut g = far_game();
    g.settings
        .set_for_test(crate::settings::K::WebCreep, creep as u8 as f32);
    let w = web_between(&mut g, 4.0, 4.0, 0);
    put(&mut g, AT);
    let mut out = Vec::new();
    for t in 0..(secs / DT) as u64 {
        let p = &mut g.players[0];
        p.input.yaw = std::f32::consts::PI; // (facing +z)
        p.input.f = 1.0;
        if cut_at.is_some_and(|c| (t as f32 * DT - c).abs() < DT / 2.0) {
            // (the blade swept across between them and the web behind them, upright, in one tick)
            let f = feet(&g).unwrap_or(AT);
            let a = f + Vec3::new(-1.5, 0.2, -0.3);
            let b = f + Vec3::new(1.5, 0.2, -0.3);
            let id = g.players[0].id;
            g.cut_webs(&[a, a + Vec3::Y * 2.0], &[b, b + Vec3::Y * 2.0], id);
        }
        g.step();
        g.events.clear();
        if t % 60 == 59 {
            let f = feet(&g).unwrap_or(AT);
            let (on, gone) = counts(&g, w);
            out.push(((t + 1) as f32 * DT, f.z - AT.z, on, gone));
        }
    }
    (g, out)
}

/// `model` driven square into a web across a 6 m gap 8 m ahead at `kmh` (someone at its wheel, the
/// gas shut):
/// its speed through it (km/h, 0.5 s before and each half second after), the strands parted and
/// still trailing, and how far it got past.
pub(crate) fn drive_in(model: &'static str, kmh: f32) -> (Vec<f32>, usize, usize, f32, f32) {
    let mut g = far_game();
    let w = web_between(&mut g, 6.0, 8.0, 0);
    let slot = {
        let old = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
        let group = g.vehs[old].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        crate::tune(&mut file);
        g.despawn_vehicle(old);
        g.spawn_vehicle(
            model,
            file,
            group,
            AT + Vec3::new(0.0, 0.6, 0.0),
            0.0,
            false,
            None,
        )
        .unwrap()
    };
    g.enter_running(0, slot).expect("in it");
    crate::tests::crash::launch(&mut g, slot, Vec3::Z * kmh / 3.6);
    let mut speeds = Vec::new();
    for t in 0..(6.0 / DT) as u64 {
        // (the gas shut: what it brings is what it has)
        g.players[0].input.f = 0.0;
        g.step();
        g.events.clear();
        if t % 30 == 29 {
            let v = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).z * 3.6);
            speeds.push(v);
        }
    }
    let (on, gone) = counts(&g, w);
    let z = pose(&g.world, g.vehs[slot].built.chassis).map_or(0.0, |p| p.0.z - AT.z);
    (speeds, gone, on, z - 8.0, mass_of(&g, slot))
}

/// What it weighs with whoever rides it (kg): its bodies' and its seats'.
fn mass_of(g: &Game, slot: usize) -> f32 {
    let v = &g.vehs[slot];
    std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .chain(v.seat.as_ref().map(|s| s.body))
        .filter_map(|b| g.world.body(b).ok().and_then(|b| b.mass()))
        .sum()
}

/// Vehicles into a web (`WEB_RUNS`: `model:kmh,...`, else the table's), each line its speed each
/// half second, the strands parted and holding it, how far past the web it got.
fn vehicles_into_webs() {
    let runs: Vec<(String, f32)> = std::env::var("WEB_RUNS")
        .unwrap_or_else(|_| {
            "sedan:10,sedan:20,sedan:30,sedan:40,motorbike:10,motorbike:15,motorbike:20,motorbike:25,motorbike:30,motorbike:35,motorbike:40,ebike:10,ebike:15,ebike:20,ebike:25"
                .to_string()
        })
        .split(',')
        .filter_map(|r| {
            let (m, k) = r.split_once(':')?;
            Some((m.to_string(), k.parse().ok()?))
        })
        .collect();
    for (model, kmh) in runs {
        let model: &'static str = Box::leak(model.into_boxed_str());
        let (speeds, gone, on, past, kg) = drive_in(model, kmh);
        eprintln!(
            "WEB a {model} ({kg:.0} kg) at {kmh} km/h: speed each half second {speeds:.1?}; strands parted {gone}, still holding it {on}; {past:.1} m past the web"
        );
    }
}

/// The vehicles' table alone (D-184): `WEB_RUNS`, `WEB_K`, `WEB_C`, `WEB_BREAKS`.
#[test]
#[ignore]
fn webs_vehicles_measured() {
    vehicles_into_webs();
}

/// D-184 (the owner, 2026-11-15: "webs should be strong enough to catch a player or a bike until
/// you cut it. you don't need to be able to walk through one"): walking into a web holds you, still
/// held 10 s on, walking all the while; the sword cuts you free at once and you walk on.
#[test]
fn a_web_holds_a_player_and_the_sword_cuts_them_free() {
    let (_, held) = walk_in(10.0, None);
    let (_, cut) = walk_in(6.0, Some(3.0));
    eprintln!("WEB player: {held:?}; cut at 3 s: {cut:?}");
    // (it reaches the web at about 2 s on its 4 m and is held there)
    let end = held.last().unwrap();
    assert!(held[2].2 > 0, "nothing held them: {held:?}");
    assert!(end.2 > 0 && end.3 == 0, "they got out: {held:?}");
    assert!(end.1 < 4.0 + 3.0, "they went through: {held:?}");
    let n = held.len();
    assert!(
        held[n - 1].1 - held[n - 5].1 < 0.3,
        "they kept going: {held:?}"
    );
    let after = cut.last().unwrap();
    assert_eq!(after.2, 0, "the sword did not cut them free: {cut:?}");
    assert!(after.1 > 5.0, "they did not walk on: {cut:?}");
}

/// D-184 (the owner: "cars tear through, bikes don't"): a motorbike at 30 km/h is held by a web,
/// a sedan at 40 km/h tears through it.
#[test]
fn a_web_holds_a_bike_and_a_car_tears_through() {
    let (bike, bike_parted, bike_on, bike_past, _) = drive_in("motorbike", 30.0);
    let (car, car_parted, _, car_past, _) = drive_in("sedan", 40.0);
    eprintln!(
        "WEB a motorbike at 30 km/h: {bike:.1?}, {bike_parted} parted, {bike_on} holding, {bike_past:.1} m past; a sedan at 40 km/h: {car:.1?}, {car_parted} parted, {car_past:.1} m past"
    );
    assert!(bike_on > 0 && bike_past < 2.0, "the bike went through");
    assert!(bike.last().unwrap().abs() < 2.0, "the bike is still going");
    assert!(car_past > 10.0, "the car did not tear through");
}

/// D-184 (the coordinator, 2026-11-15: "a strand still parts at its own force, so whatever really
/// exceeds it frees you"): a round through a strand cuts it; a fist's energy does not part a slack
/// one.
#[test]
fn a_round_cuts_a_strand_and_a_fist_does_not() {
    let mut g = far_game();
    let w = web_between(&mut g, 6.0, 4.0, 0);
    let id = g.players[0].id;
    let c = AT + Vec3::Z * 4.0;
    // (across the lowest strand, 0.6 m up, and the next, 1.4 m up, square to the web)
    let shot = g.rounds_on_webs(
        c + Vec3::new(1.0, 0.6, -3.0),
        &[c + Vec3::new(1.0, 0.6, 3.0)],
        id,
    );
    let fist = g.fist_on_webs(
        c + Vec3::new(-1.0, 1.4, -0.6),
        c + Vec3::new(-1.0, 1.4, 0.3),
        id,
    );
    let s = &g.webs.list[w].strands;
    eprintln!(
        "WEB a round across the strand 0.6 m up: {shot} cut; a fist into the one 1.4 m up: {fist} parted"
    );
    assert!(
        s[0].parted.is_some() && shot >= 1,
        "the round did not cut it"
    );
    assert!(s[1].parted.is_none() && fist == 0, "the fist parted it");
}

/// Every web measure (D-184): a player, the sword, cars and bikes, a zombie.
#[test]
#[ignore]
fn webs_measured() {
    for creep in [false, true] {
        let (_, held) = walk_in_with(16.0, None, creep);
        for (t, z, on, gone) in &held {
            eprintln!(
                "WEB a player walking in (the glue creeping {creep}), {t:.0} s: {z:.2} m along (the web at 4), {on} strands holding, {gone} parted"
            );
        }
    }
    let (_, cut) = walk_in(6.0, Some(3.0));
    eprintln!("WEB the sword at 3 s: {cut:?}");
    for (half, secs, pitches) in [
        (100.0, 0.5, vec![-0.3]),
        (100.0, 0.5, vec![-0.5, 0.0, 0.4]),
        (60.0, 0.4, vec![-0.5, 0.0, 0.4, -0.2]),
        (100.0, 0.5, crate::webdemo::SWINGS.to_vec()),
    ] {
        let (before, after, cut, past) = sword_out(half, secs, &pitches);
        eprintln!(
            "WEB the sword swung round {half:.0} degrees either side, a swing each {secs} s, the look up by {pitches:?} rad in turn, stuck at 4 s: {before} strands holding before, {after:?} after each swing, {cut} parted by the blade; {past:.2} m past the web 4 s on"
        );
    }
    vehicles_into_webs();
    for j in [0usize, 1, 2] {
        let r = bat_run(j, 20.0);
        eprintln!(
            "WEB a bat into the strand {} m up: {r:?}",
            crate::webs::WEB_HEIGHTS[j]
        );
    }
    let zsecs: f32 = std::env::var("WEB_ZSECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90.0);
    for n in [1usize, 4] {
        let (each, past, said) = zombies_in(n, zsecs);
        for (t, z, on, gone) in &each {
            eprintln!(
                "WEB {n} zombie(s) at a player past the web, {t:.0} s: the first's pelvis {z:.2} m along (the web at 4), {on} strands holding, {gone} parted"
            );
        }
        eprintln!(
            "WEB {n} zombie(s): past the web (pelvis 1 m beyond) at {past:.1?} s; the stuck rule (dry) would have killed {} (at {said:.1?} s)",
            said.len()
        );
    }
    let helis: Vec<(f32, f32)> = std::env::var("WEB_HELI")
        .unwrap_or_else(|_| "10:0.6,20:0.6,40:0.6,20:1.6".to_string())
        .split(',')
        .filter_map(|r| {
            let (k, l) = r.split_once(':')?;
            Some((k.parse().ok()?, l.parse().ok()?))
        })
        .collect();
    for (kmh, lift) in helis {
        let (speeds, heights, gone, on, rotor, wrecked, past) = heli_in(kmh, lift);
        eprintln!(
            "WEB the helicopter at {kmh} km/h, its skids {lift} m up: speed each half second {speeds:.1?}; its middle's height {heights:.2?}; strands parted {gone}, holding {on}; rotor on {rotor}, wrecked {wrecked}; {past:.1} m past the web"
        );
    }
}

/// The town's horde taken away, its spiders left as they are; the player `away` m from both
/// spiders' lairs at least (or as far as the town allows).
fn town_quiet(layout: Option<crate::city::layouts::Layout>, away: f32) -> Game {
    let mut g = match layout {
        None => Game::new(1987, &repo_root()).expect("a game"),
        Some(l) => Game::new_layout(1987, l, &repo_root()).expect("a game"),
    };
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    for z in std::mem::take(&mut g.zombies) {
        for &part in &z.body.parts {
            if let Some(o) = g.objs.iter().position(|o| o.alive && o.body == Some(part)) {
                g.objs[o].alive = false;
                g.removed.push(o);
            }
        }
        let _ = g.world.remove_ragdoll(z.body.id);
    }
    g.horde = 0;
    g.step();
    // (a test's game has none unless it asks: the town's two, made as the game makes them)
    g.make_n_spiders(2);
    let lairs: Vec<Vec3> = g.spiders.iter().map(|s| s.wits.lair).collect();
    let mut best = (f32::MIN, Vec3::ZERO);
    for i in -12..=12 {
        for k in -12..=12 {
            let p = Vec3::new(i as f32 * 20.0, 0.0, k as f32 * 20.0);
            let d = lairs.iter().map(|l| l.distance(p)).fold(f32::MAX, f32::min);
            if d > best.0 && !g.in_solid(p.with_y(g.floor_at(p.x, p.z, 30.0) + 1.0)) {
                best = (d, p);
            }
            if d > away && best.0 >= away {
                break;
            }
        }
    }
    put(&mut g, best.1);
    g
}

/// What the town's spiders have spun: each spider's webs, strands laid of all.
fn spun(g: &Game) -> Vec<Vec<(usize, usize)>> {
    (0..g.spiders.len())
        .map(|i| {
            g.webs
                .list
                .iter()
                .filter(|w| w.spider == i)
                .map(|w| (w.strands.iter().filter(|s| s.laid).count(), w.strands.len()))
                .collect()
        })
        .collect()
}

/// D-184: in seed 1987's town, nobody near, each spider goes to a place across its alley and
/// spins a web there.
#[test]
fn idle_spiders_spin_webs_across_their_alleys() {
    let mut g = town_quiet(None, 80.0);
    assert_eq!(g.spiders.len(), 2, "the town's two spiders");
    let mut done = None;
    for t in 0..(120.0 / DT) as u64 {
        g.step();
        g.events.clear();
        let s = spun(&g);
        if s.iter().all(|w| w.iter().any(|(l, n)| l == n && *n > 0)) {
            done = Some((t + 1) as f32 * DT);
            break;
        }
    }
    eprintln!(
        "WEB the town's spiders: {:?}, each with a web done at {done:?} s",
        spun(&g)
    );
    assert!(
        done.is_some(),
        "not every spider spun a web: {:?}",
        spun(&g)
    );
}

/// The town's webs (D-184), grid and avenue: where each spider's alley is and the places across
/// it, a web spun at each in turn; then every web up, the webs' cost a tick (nobody near, and a
/// player stuck in one) and what they send the pages.
#[test]
#[ignore]
fn webs_town_measured() {
    use crate::city::layouts::Layout;
    for layout in [None, Some(Layout::Avenue)] {
        let name = if layout.is_some() { "avenue" } else { "grid" };
        let mut g = town_quiet(layout, 80.0);
        let me = feet(&g).unwrap_or(Vec3::ZERO);
        for i in 0..g.spiders.len() {
            let lair = g.spiders[i].wits.lair;
            let alley = g
                .city
                .alleys
                .iter()
                .map(|a| a.middle().distance(lair))
                .fold(f32::MAX, f32::min);
            let sites = g.web_sites(i);
            let widths: Vec<f32> = sites.iter().map(|s| s[0].0.distance(s[0].1)).collect();
            eprintln!(
                "WEB {name}: spider {i}'s lair ({:.1}, {:.1}), its alley's middle {alley:.1} m off ({} alleys), {} places across it, {widths:.2?} m wide; the player {:.0} m off",
                lair.x,
                lair.z,
                g.city.alleys.len(),
                sites.len(),
                me.distance(lair)
            );
        }
        let mut said = 0;
        let mut web_bytes = 0usize;
        for t in 0..(150.0 / DT) as u64 {
            g.step();
            web_bytes += g
                .events
                .iter()
                .filter(|e| e["k"] == "web")
                .map(|e| e.to_string().len())
                .sum::<usize>();
            g.events.clear();
            if t % 600 == 599 {
                let s = spun(&g);
                eprintln!("WEB {name} {:.0} s: spun {s:?}", (t + 1) as f32 * DT);
                said += 1;
            }
        }
        let _ = said;
        eprintln!(
            "WEB {name}: the spinning sent {web_bytes} bytes of web events in 150 s ({:.0} B/s)",
            web_bytes as f32 / 150.0
        );
        // every web up
        for i in 0..g.spiders.len() {
            let have: Vec<Vec3> = g.webs.list.iter().map(|w| w.centre()).collect();
            for site in g.web_sites(i) {
                let c = site.iter().fold(Vec3::ZERO, |a, (p, q)| a + *p + *q)
                    / (2.0 * site.len() as f32);
                if have.iter().any(|h| h.distance(c) < 2.0) {
                    continue;
                }
                g.make_web(i, &site, true);
            }
        }
        for w in &mut g.webs.list {
            for s in &mut w.strands {
                s.laid = true;
            }
        }
        let welcome = g.webs_json().to_string().len();
        let n = g.webs.list.len();
        let strands: usize = g.webs.list.iter().map(|w| w.strands.len()).sum();
        g.webs.cost = (0.0, 0);
        for _ in 0..(20.0 / DT) as u64 {
            g.step();
            g.events.clear();
        }
        let asleep = g.webs.cost.0 / g.webs.cost.1.max(1) as f64;
        // (the player walked into the first web from 3 m short of it, square to it, 20 s)
        let (a, b) = (g.webs.list[0].strands[0].a, g.webs.list[0].strands[0].b);
        let across = (b - a).with_y(0.0).normalize_or_zero();
        let into = Vec3::new(-across.z, 0.0, across.x);
        let c = g.webs.list[0].centre().with_y(0.0);
        put(&mut g, c - into * 3.0);
        let yaw = (-into.x).atan2(-into.z);
        g.webs.cost = (0.0, 0);
        let mut bytes = 0usize;
        let mut most_held = 0;
        for _ in 0..(20.0 / DT) as u64 {
            g.players[0].input.yaw = yaw;
            g.players[0].input.f = 1.0;
            g.step();
            bytes += g
                .events
                .iter()
                .filter(|e| e["k"] == "web")
                .map(|e| e.to_string().len())
                .sum::<usize>();
            g.events.clear();
            most_held = most_held.max(g.webs.held.values().map(|h| h.1).max().unwrap_or(0));
        }
        let stuck = g.webs.cost.0 / g.webs.cost.1.max(1) as f64;
        eprintln!(
            "WEB {name}: every web up, {n} webs of {strands} strands: the welcome's webs {welcome} bytes; the webs' cost {asleep:.1} µs a tick with nobody near, {stuck:.1} µs with the player walking into one (at most {most_held} strands holding them), its web events {bytes} bytes in 20 s ({:.0} B/s)",
            bytes as f32 / 20.0
        );
    }
}

/// What a bat let out at a web did, each tick watched: when it was caught (s), how many strands
/// held it then, when it was eaten (s) and where the spider's middle was.
#[derive(Debug, Default)]
#[allow(dead_code)]
struct BatRun {
    caught: Option<f32>,
    holding: usize,
    eaten: Option<f32>,
    dead_in_web: bool,
    spider_from: f32,
    spider_end: f32,
}

/// On the far floor (bats made, the player far off in the town): a web across a 6 m gap 8 m
/// ahead, a spider standing 3.2 m short of it facing it, and a bat let out 1 m short of it at
/// horizontal strand `j` (0.6, 1.4, 2.2 or 3 m up), a little below it and off its middle, flying
/// at it at 6 m/s; `secs`.
fn bat_run(j: usize, secs: f32) -> BatRun {
    use crate::bats::Doing;
    let mut g = far_game();
    g.bats.on = true;
    g.step();
    let w = web_between(&mut g, 6.0, 8.0, 0);
    let st = &g.webs.list[w].strands[j];
    let p = st.a.lerp(st.b, 0.4) - Vec3::Y * 0.03;
    g.spawn_spider(Vec3::new(p.x, 0.0, p.z - 3.2), 0.0)
        .expect("a spider");
    let i = g.spiders.len() - 1;
    g.webs.list[w].spider = i;
    for _ in 0..60 {
        g.step();
        g.events.clear();
    }
    let bat = (0..g.bats.list.len())
        .find(|&k| matches!(g.bats.list[k].doing, Doing::Hang | Doing::Inside))
        .expect("a bat at home");
    g.bat_flung(bat, p - Vec3::Z, Vec3::Z * 6.0);
    let body = g.bats.list[bat].body.expect("its body");
    let mut out = BatRun {
        spider_from: g.spiders[i].spider.torso_state(&g.world).0.distance(p),
        ..BatRun::default()
    };
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        let now = (t + 1) as f32 * DT;
        let held = g.webs.list[w]
            .strands
            .iter()
            .filter(|s| s.parted.is_none() && s.on.is_some_and(|o| o.0 == Holder::Body(body)))
            .count();
        if out.caught.is_none() && held > 0 {
            out.caught = Some(now);
            out.holding = held;
            let at = pose(&g.world, body).map_or(Vec3::ZERO, |q| q.0);
            eprintln!(
                "WEB the bat caught at {now:.2} s, {held} strands, at ({:.2}, {:.2}, {:.2}) m from the web's middle",
                at.x - p.x,
                at.y,
                at.z - p.z
            );
        }
        if out.eaten.is_none() && matches!(g.bats.list[bat].doing, Doing::Dead(_)) {
            out.eaten = Some(now);
            out.dead_in_web = held > 0;
        }
    }
    out.spider_end = g.spiders[i].spider.torso_state(&g.world).0.distance(p);
    out
}

/// D-184: a bat flying into a web sticks; the spider, called by its web shaking, comes up to it
/// and eats it (the bat dies), and the dead bat hangs there.
#[test]
fn a_bat_in_a_web_is_caught_and_eaten() {
    let r = bat_run(0, 12.0);
    eprintln!("WEB a bat into the strand 0.6 m up: {r:?}");
    assert!(r.caught.is_some(), "the web did not catch it: {r:?}");
    assert!(r.eaten.is_some(), "the spider did not eat it: {r:?}");
    assert!(r.dead_in_web, "it was not in the web when it died: {r:?}");
}

/// A zombie (or `n` abreast, 1.2 m apart) walking at a player 10 m past a web across a 6 m gap
/// 4 m ahead, `secs`, the stuck rule dry (D-61: what it would have done written down): each
/// second the first zombie's pelvis along +z, the strands holding and parted; when each got past
/// the web (its pelvis 1 m beyond), and the rule's verdicts.
fn zombies_in(n: usize, secs: f32) -> (Vec<(f32, f32, usize, usize)>, Vec<Option<f32>>, Vec<f32>) {
    let mut g = far_game();
    crate::tests::smart::clear(&mut g);
    let w = web_between(&mut g, 6.0, 4.0, 0);
    put(&mut g, AT + Vec3::Z * 14.0);
    g.watch.dry = true;
    let zs: Vec<usize> = (0..n)
        .map(|k| {
            let x = (k as f32 - (n as f32 - 1.0) / 2.0) * 1.2;
            g.spawn_zombie_of(0, AT + Vec3::X * x, 0.0)
                .expect("a zombie");
            g.zombies.len() - 1
        })
        .collect();
    let mut out = Vec::new();
    let mut past = vec![None; n];
    let t0 = g.tick as f32 * DT;
    for t in 0..(secs / DT) as u64 {
        g.players[0].input.yaw = 0.0;
        g.step();
        g.events.clear();
        let now = (t + 1) as f32 * DT;
        for (k, &z) in zs.iter().enumerate() {
            let pel = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
            if past[k].is_none() && pel.z > AT.z + 5.0 {
                past[k] = Some(now);
            }
        }
        if t % 60 == 59 {
            let pel = State::read(&g.world, &g.zombies[zs[0]].body).pos[h::PELVIS];
            let (on, gone) = counts(&g, w);
            out.push((now, pel.z - AT.z, on, gone));
        }
    }
    let said = g
        .watch
        .said
        .iter()
        .map(|v| v.tick as f32 * DT - t0)
        .collect();
    (out, past, said)
}

/// The helicopter on its own floor, its rotor at speed, hovering with its skids `lift` m up
/// (the assist holding it), then set going at `kmh` along +z 8 m short of a web spun across a
/// 12 m gap between walls 6 m tall (wider than its rotor, 8.5 m): its speed each half second
/// (km/h), its height each half second, the strands parted and holding, its rotor's state, and
/// how far past the web it got.
fn heli_in(kmh: f32, lift: f32) -> (Vec<f32>, Vec<f32>, usize, usize, bool, bool, f32) {
    use crate::tests::heli::{heli_floor, heli_state, hold};
    let (mut g, slot) = heli_floor();
    // (the rotor up to its speed, then up to `lift` and holding)
    let mut t = 0.0;
    while t < 60.0 && heli_state(&g, slot).3.omega * 60.0 / std::f32::consts::TAU < 399.0 {
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], DT, |_| {});
        t += DT;
    }
    let mut t = 0.0;
    while t < 10.0 && heli_state(&g, slot).3.clearance.is_none_or(|c| c < lift) {
        hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], DT, |_| {});
        t += DT;
    }
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 3.0, |_| {});
    let (p0, _, _, _) = heli_state(&g, slot);
    let web_c = p0.with_y(0.0) + Vec3::Z * 8.0;
    let w = web_at(&mut g, web_c, 12.0, 6.0, 0);
    crate::tests::crash::launch(&mut g, slot, Vec3::Z * kmh / 3.6);
    let (mut speeds, mut heights) = (Vec::new(), Vec::new());
    let mut said = false;
    for k in 0..(8.0 / DT) as u64 {
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], DT, |_| {});
        if !said && !g.rotor_on(slot) {
            said = true;
            let (p, _, q, o) = heli_state(&g, slot);
            let held = g.webs.list[w]
                .strands
                .iter()
                .filter(|s| s.on.is_some() && s.parted.is_none())
                .count();
            let rotor = g.vehs[slot].built.heli.as_ref().map(|h| h.rotor);
            let on_rotor = rotor.is_some_and(|r| {
                let b = g.vehs[slot].built.panels[r].body;
                g.webs.list[w]
                    .strands
                    .iter()
                    .any(|s| s.on.is_some_and(|o| o.0 == Holder::Body(b)))
            });
            eprintln!(
                "WEB the helicopter at {kmh} km/h: its rotor off at {:.2} s, its middle at {:.2} m up, {:.2} m past the web and {:.2} m to its side, its up {:.2?}, clearance {:?}; {held} strands holding it (one on the rotor: {on_rotor}); events {:?}",
                (k + 1) as f32 * DT,
                p.y,
                p.z - web_c.z,
                p.x - web_c.x,
                q * Vec3::Y,
                o.clearance,
                g.events
                    .iter()
                    .map(|e| e["k"].as_str().unwrap_or("").to_string())
                    .filter(|k| k != "web")
                    .collect::<Vec<_>>()
            );
        }
        g.events.clear();
        if k % 30 == 29 {
            let (p, v, _, _) = heli_state(&g, slot);
            speeds.push(v.z * 3.6);
            heights.push(p.y);
        }
    }
    let (on, gone) = counts(&g, w);
    let z = heli_state(&g, slot).0.z - web_c.z;
    (
        speeds,
        heights,
        gone,
        on,
        g.rotor_on(slot),
        g.wrecked(slot),
        z,
    )
}

/// A player with the sword lit walking (W) into a web across a 4 m gap from 4 m off; from 4 s,
/// stuck, they swing it round from `half` degrees to their left to as far to their right and back,
/// a swing each `secs_swing` s, their look up by each of `pitches` in turn (radians); then walk on
/// 4 s more. The strands holding before the swings and after each, the strands the blade parted,
/// and how far past the web they got.
fn sword_out(half: f32, secs_swing: f32, pitches: &[f32]) -> (usize, Vec<usize>, usize, f32) {
    let mut g = far_game();
    let w = web_between(&mut g, 4.0, 4.0, 0);
    put(&mut g, AT);
    g.give_wand(0, crate::Tool::Sword);
    let yaw0 = std::f32::consts::PI; // (facing +z)
    let mut before = 0;
    let mut after = Vec::new();
    let swing = (secs_swing / DT) as u64;
    let start = (4.0 / DT) as u64;
    let n = pitches.len() as u64;
    for t in 0..(start + swing * n + (4.0 / DT) as u64) {
        let i = &mut g.players[0].input;
        i.grab = true;
        i.f = 1.0;
        let k = t.saturating_sub(start) / swing.max(1);
        i.pitch = pitches[(k as usize).min(pitches.len() - 1)];
        i.yaw = if t >= start && k < n {
            let q = (t - start - k * swing) as f32 / swing as f32;
            // (left to right, then right to left)
            let q = if k % 2 == 0 { q } else { 1.0 - q };
            yaw0 + (half - 2.0 * half * q).to_radians()
        } else {
            yaw0
        };
        if t == start {
            before = counts(&g, w).0;
        }
        if t > start && (t - start) % swing == 0 && after.len() < pitches.len() {
            after.push(counts(&g, w).0);
        }
        g.step();
        g.events.clear();
    }
    let cut = g.webs.parted.iter().filter(|p| p.1 == "blade").count();
    let z = feet(&g).map_or(0.0, |f| f.z - AT.z - 4.0);
    (before, after, cut, z)
}
