//! The town that changes every day (D-176): a plot re-made takes away its lots and stands its own
//! town, cleanly (bodies, things, cars, lights); a player in a plot holds it a day; the day is
//! kept across a restart; day 0 is the town as generated.
//!
//!     cargo test -p play --release town_ -- --test-threads=3
//!     cargo test -p play --release town_overhead -- --ignored --nocapture   (the pictures)
//!     cargo test -p play --release town_remake_cost -- --ignored --nocapture (the measures)

use super::*;
use crate::city::{Owner, Part, Plan, daily};

/// A game stepped once (the alleys' walls and the raised places are made at the first step).
fn game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    g
}

/// The plot that changes first, and its seed on day 1.
fn first_plot() -> (usize, u32) {
    let p = Plan::after(1987, 28, 1);
    let k = (0..28).find(|&k| p.plots[k].since == 1).unwrap();
    (k, p.plots[k].seed)
}

/// Player `k` set down on foot at `at` (the floor there).
fn put(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on foot");
    let y = g.floor_at(at.x, at.z, at.y + 2.0);
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(at.x, y + 0.05, at.z))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// A static body under (x, z): the height of what a ray down from 60 m first meets.
fn roof_at(g: &Game, x: f32, z: f32) -> f32 {
    g.floor_at(x, z, 60.0)
}

/// D-176: frozen at day 0 the town is the town as generated, to the byte, and nothing is re-made.
#[test]
fn town_day_0_is_the_town_as_generated() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let before = g.city_json.clone();
    let bodies = g.world.body_count();
    g.town_begin(Some(0), None);
    assert_eq!(g.town.log.len(), 0);
    assert_eq!(g.city_json, before);
    assert_eq!(g.world.body_count(), bodies);
    assert!(!g.city_json.contains("\"plots\""));
    // (and a game with no clock never changes as it runs)
    for _ in 0..30 {
        g.step();
    }
    assert_eq!(g.town.plan.day, 0);
    assert!(g.town.queue.is_empty() && !g.town.changed);
}

/// D-176: a plot re-made takes away every lot as generated that touches it, whole (its parts
/// tombstoned with no body left, its lights out, its things, barrels and parked cars gone), and
/// stands its own town there: static bodies, things, lights on the ends of the town's, drawn as
/// the plot's; the world runs on with it, nothing thrown about.
#[test]
fn town_a_plot_remade_takes_its_lots_and_stands_its_own() {
    let mut g = game();
    let (k, seed) = first_plot();
    let rect = g.plots()[k].rect;
    let lots = daily::lots_on(&g.city, rect);
    assert!(!lots.is_empty());
    let mine: Vec<Owner> = lots.iter().map(|&i| Owner::Lot(i as u16)).collect();
    let things_before = g
        .things
        .iter()
        .filter(|f| f.owner.is_some_and(|o| mine.contains(&o)))
        .count();
    let lights_before = g.city.lights.len();
    let r = g.remake_plot(k, seed);
    println!("TOWN REMAKE {r:?}");
    assert_eq!(r.lots, lots.len());
    assert_eq!(r.things_gone >= things_before, true);
    for &i in &lots {
        assert!(g.city.lots[i].gone);
        let m = &g.city.lots[i].made;
        for j in m.parts.0..m.parts.1 {
            assert!(matches!(g.city.parts[j], Part::Gone), "lot {i} part {j}");
            assert!(
                !g.town.bodies.contains_key(&j),
                "lot {i} part {j} kept its body"
            );
        }
        assert!(
            g.city.lights[m.lights.0..m.lights.1]
                .iter()
                .all(|l| l.i == 0.0)
        );
    }
    assert!(
        !g.things
            .iter()
            .any(|f| f.owner.is_some_and(|o| mine.contains(&o)))
    );
    assert!(
        !g.barrels
            .iter()
            .any(|b| b.owner.is_some_and(|o| mine.contains(&o)))
    );
    // its own: drawn as the plot's, its lights the town's last, its things its own
    let f = &g.city.plots[k];
    assert_eq!(f.parts.len(), r.parts_made);
    assert!(r.parts_made > 0 && r.bodies_made > 0);
    let (l0, l1) = g.town.plot_lights[k];
    assert_eq!((l0, l1 > l0 || r.kind == "ruins"), (lights_before, true));
    assert_eq!(
        g.things
            .iter()
            .filter(|t| t.owner == Some(Owner::Plot(k as u16)))
            .count()
            + g.barrels
                .iter()
                .filter(|b| b.owner == Some(Owner::Plot(k as u16)))
                .count(),
        r.things_made
    );
    for t in g
        .things
        .iter()
        .filter(|t| t.owner == Some(Owner::Plot(k as u16)))
    {
        assert!(t.own_lights.iter().all(|&i| i >= l0 && i < l1));
    }
    // the page's town says so
    let city: Value = serde_json::from_str(&{
        g.town_told(None);
        g.city_json.clone()
    })
    .unwrap_or(Value::Null);
    let _ = city;
    let json: Value = serde_json::from_str(&serde_json::to_string(&g.city).unwrap()).unwrap();
    assert_eq!(
        json["plots"][k]["parts"].as_array().unwrap().len(),
        r.parts_made
    );
    assert!(
        json["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["k"] == "gone")
    );
    assert!(
        g.events
            .iter()
            .any(|e| e["k"] == "town" && e["city"].is_object())
    );
    // the world runs on: what the plot made settles, nothing flies off
    for _ in 0..240 {
        g.step();
    }
    let fast: Vec<String> = g
        .things
        .iter()
        .filter(|t| t.owner == Some(Owner::Plot(k as u16)))
        .filter_map(|t| {
            let b = g.world.body(t.body).ok()?;
            let v = Vec3::from(b.linear_velocity()).length();
            (v > 1.0).then(|| format!("{} at {v:.2} m/s", t.kind.name()))
        })
        .collect();
    assert!(fast.is_empty(), "still moving after 4 s: {fast:?}");
    // the roofs over the plot are its own: at its middle, what stands is its town's or open
    let mid = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
    println!(
        "TOWN plot {k} ({}) middle's top {:.2} m",
        r.kind,
        roof_at(&g, mid.0, mid.1)
    );
}

/// D-176: a player standing in the plot due today holds it: another plot changes in its place,
/// and the held one goes first the next day, once the player has left it.
#[test]
fn town_a_player_in_a_plot_holds_it_a_day() {
    let mut g = game();
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    let due = g.town.plan.order()[0];
    let r = g.plots()[due].rect;
    let mid = Vec3::new((r[0] + r[2]) / 2.0, 0.0, (r[1] + r[3]) / 2.0);
    // (on top of whatever stands there)
    let at = mid.with_y(g.floor_at(mid.x, mid.z, 60.0) + 1.0);
    put(&mut g, 0, at);
    g.step();
    assert_eq!(g.plot_held(due), Some("a player"));
    // a day passes
    g.town.plan.clock = Some(100);
    g.town.clock = Some(101);
    g.step();
    let today: Vec<usize> = g.town.queue.iter().map(|q| q.0).collect();
    println!("TOWN held {due}; today {today:?}");
    assert_eq!(today.len(), daily::PER_DAY);
    assert!(!today.contains(&due));
    // (each plot over two ticks)
    for _ in 0..2 * daily::PER_DAY + 1 {
        g.step();
    }
    assert!(g.town.queue.is_empty() && g.town.changed);
    assert_eq!(g.town.plan.plots[due].seed, 0);
    // the player walks off it; the next day it goes first
    let away = Vec3::from(g.city.start);
    put(&mut g, 0, away.with_y(away.y + 1.0));
    g.step();
    assert_eq!(g.plot_held(due), None);
    g.town.clock = Some(102);
    g.step();
    assert!(
        g.town.queue.iter().any(|q| q.0 == due),
        "{:?}",
        g.town.queue
    );
}

/// D-176: the day and each plot's seed are kept: a server started again on the same day makes the
/// same town, plot for plot; started days later it catches up those days first.
#[test]
fn town_day_survives_a_restart() {
    let dir = std::env::temp_dir().join(format!("gm-town-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("town.json");
    let _ = std::fs::remove_file(&path);
    let mut a = Game::new(1987, &repo_root()).expect("a game");
    a.town.path = Some(path.clone());
    a.town_begin(None, Some(1000));
    assert_eq!((a.town.plan.day, a.town.plan.clock), (0, Some(1000)));
    // three days pass as it runs
    a.town.clock = Some(1003);
    for _ in 0..20 {
        a.step();
    }
    assert_eq!(a.town.plan.day, 3);
    assert_eq!(a.town.log.len(), 3 * daily::PER_DAY);
    let kept: Plan = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(kept, a.town.plan);
    // started again the same day: the same town
    let mut b = Game::new(1987, &repo_root()).expect("a game");
    b.town.path = Some(path.clone());
    b.town_begin(None, Some(1003));
    assert_eq!(b.town.plan, a.town.plan);
    let plots = |g: &Game| serde_json::to_string(&g.city.plots).unwrap();
    assert_eq!(plots(&b), plots(&a));
    let gone = |g: &Game| {
        g.city
            .parts
            .iter()
            .filter(|p| matches!(p, Part::Gone))
            .count()
    };
    assert_eq!(gone(&b), gone(&a));
    // started two days later: two more days, as if it had run
    let mut c = Game::new(1987, &repo_root()).expect("a game");
    c.town.path = Some(path.clone());
    c.town_begin(None, Some(1005));
    assert_eq!(c.town.plan.day, 5);
    assert_eq!(
        c.town.plan,
        Plan {
            clock: Some(1005),
            ..Plan::after(1987, 28, 5)
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// D-176: the page draws the plots' towns after the town's own parts and leaves out what is gone;
/// a `town` event makes it fetch the new town and swap it in once baked.
#[test]
fn town_the_page_draws_the_plots_and_swaps_on_a_new_day() {
    let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).unwrap();
    for needle in [
        "function mergeTown(C)",
        "C.parts.concat(...plots.map((f) => f.parts)).filter((p) => p.k !== 'gone')",
        "if (e.k === 'town') { garageAt = e.garage || null; townRemade(e); return; }",
        "fetch('/world/' + e.world + '.json')",
        "buildCity(city, true)",
        "dropMeshes(townSwap); townSwap = null;",
        // (what it builds goes into the scene, hidden while a swap waits: never itself again)
        "const show = (m) => { if (townSwap) m.visible = false; scene.add(m); cityBuilt.push(m); };",
    ] {
        assert!(page.contains(needle), "the page has no {needle}");
    }
}

/// The overhead pictures (D-176): the town on frozen days 0, 7 and 14, from above, every solid by
/// its height, the re-made plots outlined by the day they changed; PPM files in
/// `train/runs/city/` for `train/runs/city/overhead.sh` to make PNGs of.
#[test]
#[ignore = "pictures: cargo test town_overhead -- --ignored --nocapture"]
fn town_overhead() {
    let out = repo_root().join("train/runs/city");
    std::fs::create_dir_all(&out).unwrap();
    let days: Vec<u32> = std::env::var("TOWN_DAYS")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![0, 7, 14]);
    // (`TOWN_LAYOUT=avenue` for a layout's, D-180)
    let layout = std::env::var("TOWN_LAYOUT")
        .ok()
        .and_then(|v| city::layouts::Layout::named(&v))
        .unwrap_or_default();
    // (`TOWN_TURN=1` the town turned a quarter inside the ring, D-180's stage 4b; its name then
    // says so)
    let turn: u8 = std::env::var("TOWN_TURN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    // (`TOWN_HOSPITAL=1..3` the hospital's block on another site, D-180's stage 4b addition)
    let hospital: u8 = std::env::var("TOWN_HOSPITAL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    for day in days {
        let mut g = Game::new_placed(1987, layout, turn, hospital, &repo_root()).expect("a game");
        g.step();
        g.town_begin(Some(day), None);
        let img = overhead(&g, day);
        let turned = if turn > 0 {
            format!("-turn{turn}")
        } else {
            String::new()
        } + &if hospital > 0 {
            format!("-hospital{hospital}")
        } else {
            String::new()
        };
        let frame = if std::env::var_os("TOWN_FRAME").is_some() {
            "-townframe"
        } else {
            ""
        };
        let path = out.join(format!(
            "overhead-{}{turned}{frame}-day{day:02}.ppm",
            layout.name()
        ));
        std::fs::write(&path, img).unwrap();
        println!(
            "TOWN OVERHEAD day {day}: {} plots re-made, kinds {:?} -> {}",
            g.town.log.len(),
            g.town.log.iter().map(|r| r.kind).collect::<Vec<_>>(),
            path.display()
        );
    }
}

/// The town from above as a PPM: x east to the right, z north up, `PX` pixels a metre over
/// `SPAN` m either way of the middle.
#[allow(non_snake_case)]
fn overhead(g: &Game, day: u32) -> Vec<u8> {
    // (`TOWN_SPAN=300` for the outskirts too, D-180's stage 4)
    let wide = std::env::var("TOWN_SPAN")
        .ok()
        .and_then(|v| v.parse::<f32>().ok());
    let SPAN: f32 = wide.unwrap_or(145.0);
    let PX: f32 = if wide.is_some() { 2.0 } else { 4.0 };
    let n = (2.0 * SPAN * PX) as usize;
    let mut img = vec![[34u8, 34, 38]; n * n];
    // (`TOWN_FRAME=1`: drawn in the town's own frame, D-180's stage 4b: the town as at turn 0, the
    // ring round it turned the other way, so a picture shows where the track and the district
    // stand from the town)
    let frame = if std::env::var_os("TOWN_FRAME").is_some() {
        g.city.sites.town_site()
    } else {
        city::sites::Site::HOME
    };
    let undo = frame.undo();
    let to_px = |x: f32, z: f32| {
        let p = undo.point(Vec3::new(x, 0.0, z));
        ((p.x + SPAN) * PX, (SPAN - p.z) * PX)
    };
    // what stands, lowest first, each its footprint filled
    struct Fp {
        pts: Vec<(f32, f32)>,
        top: f32,
        rgb: [u8; 3],
    }
    let colour = |s: &str, top: f32| -> [u8; 3] {
        let shade = |c: [u8; 3]| {
            let k = (0.55 + (top / 60.0).min(1.0) * 0.6).min(1.15);
            [
                (c[0] as f32 * k).min(255.0) as u8,
                (c[1] as f32 * k).min(255.0) as u8,
                (c[2] as f32 * k).min(255.0) as u8,
            ]
        };
        match s {
            "sidewalk" => [92, 92, 96],
            "grass" | "tree" => [58, 104, 52],
            "dirt" | "earth" => [96, 78, 56],
            "lot" | "asphalt" => [52, 52, 56],
            "stripe" | "paint" => [190, 190, 160],
            "terrazzo" | "marble" | "concrete" => [150, 146, 136],
            "brick" => [140, 74, 60],
            "rubble" => [110, 100, 90],
            // (the page's facades' colours, D-94's palette)
            s if s.starts_with("facade") || s.starts_with("trim") => {
                const FA: [[u8; 3]; 8] = [
                    [0x8a, 0x85, 0x7a],
                    [0x76, 0x70, 0x69],
                    [0x9b, 0x91, 0x82],
                    [0x6e, 0x67, 0x5e],
                    [0xa3, 0x9c, 0x8c],
                    [0x5f, 0x5a, 0x53],
                    [0x8c, 0x7b, 0x66],
                    [0xb0, 0xa5, 0x8f],
                ];
                let i = s
                    .trim_start_matches(|c: char| c.is_alphabetic())
                    .parse::<usize>()
                    .unwrap_or(0);
                shade(FA[i % 8])
            }
            "roof" => shade([85, 82, 77]),
            _ => shade([120, 120, 128]),
        }
    };
    let mut fps: Vec<Fp> = Vec::new();
    let mut add = |p: &Part| match p {
        Part::Box { b, s, .. } => fps.push(Fp {
            pts: vec![(b[0], b[2]), (b[3], b[2]), (b[3], b[5]), (b[0], b[5])],
            top: b[4],
            rgb: colour(s, b[4]),
        }),
        Part::Rbox { c, h, q, s, .. } => {
            let q = Quat::from_xyzw(q[0], q[1], q[2], q[3]);
            let pts = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .iter()
                .map(|(a, b)| {
                    let p = Vec3::from(*c) + q * Vec3::new(a * h[0], 0.0, b * h[2]);
                    (p.x, p.z)
                })
                .collect();
            fps.push(Fp {
                pts,
                top: c[1] + h[1],
                rgb: colour(s, c[1] + h[1]),
            });
        }
        Part::Quad { p0, u, v, n, s, .. } if n[1] > 0.9 => fps.push(Fp {
            pts: vec![
                (p0[0], p0[2]),
                (p0[0] + u[0], p0[2] + u[2]),
                (p0[0] + u[0] + v[0], p0[2] + u[2] + v[2]),
                (p0[0] + v[0], p0[2] + v[2]),
            ],
            top: p0[1],
            rgb: colour(s, p0[1]),
        }),
        // (a surface's triangles: a layout's sidewalks and islands, D-180)
        Part::Surface { v, t, lift, s } => {
            for tri in t {
                let p = tri.map(|k| v[k as usize]);
                let top = p.iter().fold(f32::MIN, |m, q| m.max(q[1])) + lift;
                fps.push(Fp {
                    pts: p.iter().map(|q| (q[0], q[2])).collect(),
                    top,
                    rgb: colour(s, top),
                });
            }
        }
        Part::Cyl {
            x, z, r, y, h, s, ..
        } => fps.push(Fp {
            pts: (0..12)
                .map(|k| {
                    let a = k as f32 / 12.0 * std::f32::consts::TAU;
                    (x + a.cos() * r, z + a.sin() * r)
                })
                .collect(),
            top: y + h,
            rgb: colour(s, y + h),
        }),
        _ => {}
    };
    for p in &g.city.parts {
        add(p);
    }
    for f in &g.city.plots {
        for p in &f.parts {
            add(p);
        }
    }
    // (on hills, D-186: each by its height over the ground under it)
    if let Some(hills) = &g.city.hills {
        for f in fps.iter_mut() {
            let m = f.pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
            let k = f.pts.len().max(1) as f32;
            f.top -= hills.height(m.0 / k, m.1 / k);
        }
    }
    fps.sort_by(|a, b| a.top.total_cmp(&b.top));
    for f in &fps {
        // (its shadow first, cast south-east by its height: the taller over the lower)
        let shade_by = if f.top > 1.0 { f.top * 0.35 } else { 0.0 };
        for pass in [true, false] {
            if pass && shade_by == 0.0 {
                continue;
            }
            let pts: Vec<(f32, f32)> = f
                .pts
                .iter()
                .map(|&(x, z)| {
                    if pass {
                        to_px(x + shade_by, z - shade_by)
                    } else {
                        to_px(x, z)
                    }
                })
                .collect();
            let (x0, x1) = pts
                .iter()
                .fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
            let (y0, y1) = pts
                .iter()
                .fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
            let inside = |px: f32, py: f32| {
                let mut c = false;
                let mut j = pts.len() - 1;
                for i in 0..pts.len() {
                    let (a, b) = (pts[i], pts[j]);
                    if (a.1 > py) != (b.1 > py) && px < (b.0 - a.0) * (py - a.1) / (b.1 - a.1) + a.0
                    {
                        c = !c;
                    }
                    j = i;
                }
                c
            };
            for py in (y0.max(0.0) as usize)..(y1.min(n as f32 - 1.0) as usize + 1) {
                for px in (x0.max(0.0) as usize)..(x1.min(n as f32 - 1.0) as usize + 1) {
                    if inside(px as f32 + 0.5, py as f32 + 0.5) {
                        let p = &mut img[py * n + px];
                        *p = if pass {
                            [
                                (p[0] as f32 * 0.62) as u8,
                                (p[1] as f32 * 0.62) as u8,
                                (p[2] as f32 * 0.66) as u8,
                            ]
                        } else {
                            f.rgb
                        };
                    }
                }
            }
        }
    }
    // what moves and breaks, dots; vehicles, a car's footprint in yellow
    let mut dot = |x: f32, z: f32, r: i32, c: [u8; 3]| {
        let (px, py) = to_px(x, z);
        for dy in -r..=r {
            for dx in -r..=r {
                let (a, b) = (px as i32 + dx, py as i32 + dy);
                if a >= 0 && b >= 0 && (a as usize) < n && (b as usize) < n {
                    img[b as usize * n + a as usize] = c;
                }
            }
        }
    };
    for t in &g.things {
        if let Some((p, _)) = pose(&g.world, t.body) {
            let c = match t.kind {
                city::Thing::Tree => [70, 150, 60],
                city::Thing::Bench => [160, 110, 60],
                _ => [200, 200, 210],
            };
            dot(p.x, p.z, 1, c);
        }
    }
    for v in &g.vehs {
        if let Some((p, _)) = pose(&g.world, v.built.chassis) {
            dot(p.x, p.z, 4, [230, 200, 60]);
        }
    }
    // (`TOWN_MARK=1`: home and the hospital marked, D-180's stage 4b, second addition: a cyan ring
    // round home, where the hospital's doors stand at home, and a red one round its doors where they
    // stand now, each 12 m across, and the start a white dot)
    if std::env::var_os("TOWN_MARK").is_some()
        && let Some(h) = &g.city.hospital
    {
        let site = g.city.sites.hospital;
        let now = Vec3::from(h.doors);
        let home = site.undo().point(now);
        let start = Vec3::from(g.city.start);
        let mut ring = |c: Vec3, rgb: [u8; 3]| {
            for k in 0..240 {
                let a = k as f32 / 240.0 * std::f32::consts::TAU;
                for r in [11.0f32, 12.0, 13.0] {
                    dot(c.x + a.cos() * r, c.z + a.sin() * r, 1, rgb);
                }
            }
        };
        ring(home, [60, 230, 255]);
        ring(now, [255, 60, 60]);
        dot(start.x, start.z, 3, [255, 255, 255]);
    }
    // the hills (D-186): up warmer, down bluer, and a line every quarter metre of height (up gold,
    // down blue), every metre brighter (none at the level it always had)
    if let Some(hills) = &g.city.hills {
        let world = |px: usize, py: usize| {
            let p = frame.point(Vec3::new(px as f32 / PX - SPAN, 0.0, SPAN - py as f32 / PX));
            (p.x, p.z)
        };
        for py in 0..n {
            for px in 0..n {
                let (x, z) = world(px, py);
                let h = hills.height(x, z);
                let add = if h >= 0.0 {
                    [28.0 * h, 16.0 * h, 0.0]
                } else {
                    [0.0, 10.0 * -h, 40.0 * -h]
                };
                let c = &mut img[py * n + px];
                for (ch, a) in c.iter_mut().zip(add) {
                    *ch = (*ch as f32 + a).clamp(0.0, 255.0) as u8;
                }
            }
        }
        let band = |px: usize, py: usize| {
            let (x, z) = world(px, py);
            (hills.height(x, z) / 0.25).floor() as i32
        };
        for py in 0..n - 1 {
            for px in 0..n - 1 {
                let b = band(px, py);
                let (r, d) = (band(px + 1, py), band(px, py + 1));
                let line = b.max(r).max(d);
                if (b != r || b != d) && line != 0 {
                    let whole = line % 4 == 0;
                    img[py * n + px] = match (line > 0, whole) {
                        (true, true) => [250, 210, 90],
                        (true, false) => [170, 140, 70],
                        (false, true) => [120, 170, 250],
                        (false, false) => [80, 120, 190],
                    };
                }
            }
        }
    }
    // the re-made plots outlined, the day each changed from blue (long ago) to red (today)
    let rects: Vec<[f32; 4]> = g.plots().iter().map(|p| p.rect).collect();
    // (a layout's plots in their frames, D-180: each corner a dot, in white)
    for p in g.plots().iter().filter(|p| !p.is_square()) {
        for q in p.outline() {
            let (x, y) = to_px(q[0], q[1]);
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    let (a, b) = (x as i32 + dx, y as i32 + dy);
                    if a >= 0 && b >= 0 && (a as usize) < n && (b as usize) < n {
                        img[b as usize * n + a as usize] = [235, 235, 240];
                    }
                }
            }
        }
    }
    for (k, pd) in g.town.plan.plots.iter().enumerate() {
        if pd.seed == 0 || !g.plots()[k].is_square() {
            continue;
        }
        let t = if day == 0 {
            1.0
        } else {
            pd.since as f32 / day as f32
        };
        let c = [(60.0 + 195.0 * t) as u8, 80, (255.0 - 195.0 * t) as u8];
        // (its corners ticked, 3 m each way, in the colour of its day)
        let r = rects[k];
        let (a, b) = (to_px(r[0] + 0.3, r[3] - 0.3), to_px(r[2] - 0.3, r[1] + 0.3));
        let tick = (3.0 * PX) as usize;
        let (ax, ay, bx, by) = (
            a.0.min(b.0).max(0.0) as usize,
            a.1.min(b.1).max(0.0) as usize,
            a.0.max(b.0).max(tick as f32) as usize,
            a.1.max(b.1).max(tick as f32) as usize,
        );
        for t in 0..tick {
            for w in 0..2 {
                for (px, py) in [
                    (ax + t, ay + w),
                    (bx - t, ay + w),
                    (ax + t, by - w),
                    (bx - t, by - w),
                    (ax + w, ay + t),
                    (bx - w, ay + t),
                    (ax + w, by - t),
                    (bx - w, by - t),
                ] {
                    if px < n && py < n {
                        img[py * n + px] = c;
                    }
                }
            }
        }
    }
    let mut out = format!("P6\n{n} {n}\n255\n").into_bytes();
    for p in img {
        out.extend_from_slice(&p);
    }
    out
}

/// What re-making a plot costs (D-176): each of a fortnight's plots re-made in a running town,
/// the time to generate it, take the old away and make the new (wall clock, this machine shared),
/// bodies before and after; then the step's time over 600 ticks before the change and after.
#[test]
#[ignore = "a measure: cargo test town_remake_cost -- --ignored --nocapture"]
fn town_remake_cost() {
    let mut g = game();
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    let step_ms = |g: &mut Game, n: usize| {
        let t = std::time::Instant::now();
        for _ in 0..n {
            g.step();
        }
        t.elapsed().as_secs_f64() * 1000.0 / n as f64
    };
    for _ in 0..120 {
        g.step();
    }
    let before = step_ms(&mut g, 600);
    let bodies0 = g.world.body_count();
    let plan = Plan::after(1987, 28, 14);
    let mut order: Vec<usize> = (0..28).collect();
    order.sort_by_key(|&k| plan.plots[k].since);
    let mut most = 0.0f64;
    for k in order {
        let r = g.remake_plot(k, plan.plots[k].seed);
        let ms = (r.gen_us + r.gone_us + r.made_us) / 1000.0;
        most = most.max(ms);
        println!(
            "TOWN COST plot {k:2} day {:2} {:16} gen {:6.2} ms, gone {:6.2} ms, made {:6.2} ms; lots {}, parts gone {:4}, bodies gone {:4}, things gone {:3}, cars gone {}, parts made {:4}, bodies made {:4}, things made {:3}, cars made {}; bodies {} -> {}",
            plan.plots[k].since,
            r.kind,
            r.gen_us / 1000.0,
            r.gone_us / 1000.0,
            r.made_us / 1000.0,
            r.lots,
            r.parts_gone,
            r.bodies_gone,
            r.things_gone,
            r.cars_gone,
            r.parts_made,
            r.bodies_made,
            r.things_made,
            r.cars_made,
            r.bodies_before,
            r.bodies_after
        );
        g.step();
    }
    // what a server's game thread does to hand the new town off (its world file is written on
    // another thread)
    let t = std::time::Instant::now();
    let city = g.city.clone();
    let handoff = t.elapsed().as_secs_f64() * 1000.0;
    let meshes = serde_json::to_string(&g.meshes_json(0)).unwrap_or_default();
    let t = std::time::Instant::now();
    let json = serde_json::to_string(&city).unwrap();
    let ser = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "TOWN COST handing the town off (a copy of it): {handoff:.1} ms; written off the thread {ser:.1} ms (the meshes kept from the first file, {:.1} MB)",
        meshes.len() as f64 / 1e6
    );
    let t = std::time::Instant::now();
    g.den.light = dark::LightMap::new(&g.city);
    let light = t.elapsed().as_secs_f64() * 1000.0;
    for _ in 0..240 {
        g.step();
    }
    let after = step_ms(&mut g, 600);
    println!(
        "TOWN COST most {most:.2} ms a plot; bodies {bodies0} -> {}; the town written {ser:.1} ms ({:.1} MB); the light map made {light:.2} ms; a step {before:.2} ms before, {after:.2} ms after",
        g.world.body_count(),
        json.len() as f64 / 1e6
    );
}

/// D-176 with D-177: a town thing a player despawned from a plot re-made today is forgotten (its
/// place is another town now), and one despawned elsewhere comes back where it stood at the day's
/// change, in its place among the town's things though the plot's own went out of the list.
#[test]
fn town_a_thing_despawned_from_a_remade_plot_stays_gone() {
    let mut g = game();
    let today = Plan::after(1987, 28, 1);
    let due: Vec<usize> = (0..28).filter(|&k| today.plots[k].since == 1).collect();
    let areas: Vec<Vec<[f32; 2]>> = due.iter().flat_map(|&k| g.plot_area(k)).collect();
    let in_today = |p: Vec3| crate::daily::on_area(&areas, p);
    let free = |g: &Game, want: bool| {
        (0..g.things.len()).find(|&i| {
            let f = &g.things[i];
            f.weld.is_none()
                && g.objs[f.obj].alive
                && pose(&g.world, f.body).is_some_and(|(p, _)| in_today(p) == want)
        })
    };
    let on = free(&g, true).expect("a loose thing on a plot due today");
    let off = free(&g, false).expect("a loose thing elsewhere");
    let (on_at, off_at) = (
        pose(&g.world, g.things[on].body).unwrap().0,
        pose(&g.world, g.things[off].body).unwrap().0,
    );
    let off_kind = g.things[off].kind;
    for i in [off, on] {
        let t = g.take_thing_for_test(g.things[i].obj);
        g.spells.back.push(t);
    }
    // the day passes: its two plots re-made over two ticks each, then the spells' hook
    g.town.plan.clock = Some(100);
    g.town.clock = Some(101);
    for _ in 0..2 * daily::PER_DAY + 1 {
        g.step();
    }
    assert!(g.town.queue.is_empty() && g.town.log.len() == daily::PER_DAY);
    let near = |g: &Game, p: Vec3| -> Option<city::Thing> {
        g.things
            .iter()
            .find(|f| {
                g.objs[f.obj].alive
                    && pose(&g.world, f.body).is_some_and(|(q, _)| q.distance(p) < 0.05)
            })
            .map(|f| f.kind)
    };
    let back = near(&g, off_at);
    let ghost = near(&g, on_at).is_some();
    println!(
        "TOWN SPELLS: a {} despawned off today's plots back {:?}; one despawned on them back {ghost}; {} waiting",
        off_kind.name(),
        back,
        g.spells.back.len()
    );
    assert_eq!(back, Some(off_kind));
    assert!(!ghost);
    assert!(g.spells.back.is_empty());
}
