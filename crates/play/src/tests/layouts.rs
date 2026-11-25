//! The layouts in rotation (D-180): a layout's plots stand turned in their frames and change by the
//! day as the grid's do; the whole town is made again as the next layout from a fresh seed a week
//! on, or 48 hours after anyone was last on, only while nobody is on, keeping what the players keep.
//!
//!     cargo test -p play --release layout_ -- --test-threads=3

use super::*;
use crate::city::layouts::Layout;
use crate::city::{Owner, Part, Plan, daily};

const DAY: i64 = 86_400;
const HOUR: i64 = 3_600;

/// A town that began at `since`, someone last on at `seen`.
fn plan_at(since: i64, seen: i64) -> Plan {
    Plan {
        since,
        seen,
        base: 1987,
        ..Plan::new(1987, 28)
    }
}

/// D-180: due a week on from when the town began, or 48 hours on from when anyone was last on,
/// never before the rotation's bookkeeping began.
#[test]
fn layout_regen_is_due_a_week_on_or_48_hours_empty() {
    let t = 1_800_000_000;
    assert!(!daily::regen_due(&plan_at(0, 0), t + 30 * DAY));
    // nobody since it began
    assert!(!daily::regen_due(&plan_at(t, t), t + 47 * HOUR));
    assert!(daily::regen_due(&plan_at(t, t), t + 48 * HOUR));
    // someone on every day: the week
    assert!(!daily::regen_due(&plan_at(t, t + 6 * DAY), t + 7 * DAY - 1));
    assert!(daily::regen_due(&plan_at(t, t + 6 * DAY), t + 7 * DAY));
    // someone on two days ago less an hour
    assert!(!daily::regen_due(
        &plan_at(t, t + 3 * DAY + HOUR),
        t + 5 * DAY
    ));
    assert!(daily::regen_due(&plan_at(t, t + 3 * DAY), t + 5 * DAY));
    // a fresh seed each time, never the last
    let s = daily::regen_seed(1987, t);
    assert!(s != 1987 && s > 0 && s != daily::regen_seed(1987, t + 1));
}

/// D-180: the server starts as the kept plan's layout and seed when its rotation began from the
/// world's seed; the grid of the world's seed when frozen, when the world's seed changed, or with
/// nothing kept; a scene's asked layout of the world's seed.
#[test]
fn layout_the_server_starts_as_the_kept_town() {
    let kept = Plan {
        layout: Layout::Avenue,
        since: 5,
        seen: 5,
        base: 1987,
        ..Plan::new(4242, 17)
    };
    assert_eq!(
        crate::daily::town_to_start(1987, false, None, Some(&kept)),
        (4242, Layout::Avenue)
    );
    assert_eq!(
        crate::daily::town_to_start(1987, true, None, Some(&kept)),
        (1987, Layout::Grid)
    );
    assert_eq!(
        crate::daily::town_to_start(7, false, None, Some(&kept)),
        (7, Layout::Grid)
    );
    assert_eq!(
        crate::daily::town_to_start(1987, false, None, None),
        (1987, Layout::Grid)
    );
    assert_eq!(
        crate::daily::town_to_start(1987, false, Some(Layout::Avenue), None),
        (1987, Layout::Avenue)
    );
}

/// D-180: the avenue's plots are made as it starts, each turned into its frame and standing inside
/// it; what they made settles; a turned plot made again takes its own town away and stands a new
/// one in the same frame.
#[test]
fn layout_the_avenue_plots_stand_in_their_frames_and_change() {
    plots_stand(Layout::Avenue);
}

/// D-180's stage 2: the same of the crescent's, its plots along the curved street among them.
#[test]
fn layout_the_crescent_plots_stand_in_their_frames_and_change() {
    plots_stand(Layout::Crescent);
}

/// D-180's stage 3: the same of the old town's.
#[test]
fn layout_the_old_town_plots_stand_in_their_frames_and_change() {
    plots_stand(Layout::OldTown);
}

/// D-180's stage 4 addition: the same of the diagonal's, every plot turned off square.
#[test]
fn layout_the_diagonal_plots_stand_in_their_frames_and_change() {
    plots_stand(Layout::Diagonal);
}

/// D-180's stage 4 addition: the same of the quarter's, its houses and terraces among them.
#[test]
fn layout_the_quarter_plots_stand_in_their_frames_and_change() {
    plots_stand(Layout::Quarter);
}

fn plots_stand(layout: Layout) {
    let mut g = Game::new_layout(1987, layout, &repo_root()).expect("a game");
    g.step();
    g.town_begin(Some(0), None);
    let plots = g.plots();
    assert_eq!(g.town.log.len(), plots.len(), "every plot made at day 0");
    assert_eq!(g.city.plots.len(), plots.len());
    let turned: Vec<usize> = (0..plots.len())
        .filter(|&k| !plots[k].is_square())
        .collect();
    assert!(!turned.is_empty());
    // each plot's parts inside its frame's rect (a metre and a half's room for what hangs over)
    let inside = |k: usize, f: &crate::city::Frag| {
        let p = plots[k];
        let mut worst = 0.0f32;
        for part in &f.parts {
            let at = match part {
                Part::Box { b, .. } => Vec3::new(b[0] + b[3], 0.0, b[2] + b[5]) * 0.5,
                Part::Rbox { c, .. } => Vec3::from(*c),
                Part::Cyl { x, z, .. } | Part::Cone { x, z, .. } => Vec3::new(*x, 0.0, *z),
                _ => continue,
            };
            let l = p.local(at);
            let r = p.rect;
            let out = (r[0] - l[0])
                .max(l[0] - r[2])
                .max(r[1] - l[1])
                .max(l[1] - r[3]);
            worst = worst.max(out);
        }
        worst
    };
    for (k, f) in g.city.plots.iter().enumerate() {
        let out = inside(k, f);
        assert!(out <= 1.5, "plot {k} has a part {out:.2} m outside it");
    }
    let bodies: usize = g.town.plot_bodies.iter().map(|b| b.len()).sum();
    assert!(bodies > 0);
    // (a ruin's rubble a little longer: 12 s at most)
    let moving = |g: &Game| {
        g.things
            .iter()
            .filter(|t| matches!(t.owner, Some(Owner::Plot(_))))
            .any(|t| {
                g.world
                    .body(t.body)
                    .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() > 1.0)
            })
    };
    let mut settled = 0;
    for k in 0..720 {
        g.step();
        if k >= 239 && !moving(&g) {
            settled = k + 1;
            break;
        }
    }
    println!(
        "LAYOUT {}: its plots' things settled in {:.1} s",
        layout.name(),
        settled as f32 * DT
    );
    let fast: Vec<String> = g
        .things
        .iter()
        .filter(|t| matches!(t.owner, Some(Owner::Plot(_))))
        .filter_map(|t| {
            let b = g.world.body(t.body).ok()?;
            let v = Vec3::from(b.linear_velocity()).length();
            let at = Vec3::from(b.position());
            (v > 1.0).then(|| {
                format!(
                    "{} at {v:.2} m/s at ({:.1}, {:.2}, {:.1}) of plot {:?}",
                    t.kind.name(),
                    at.x,
                    at.y,
                    at.z,
                    t.owner
                )
            })
        })
        .collect();
    assert!(fast.is_empty(), "still moving after 12 s: {fast:?}");
    // a turned plot made again
    let k = turned[0];
    let before: Vec<BodyId> = g.town.plot_bodies[k].clone();
    let r = g.remake_plot(k, 0xdead_beef);
    assert!(r.parts_made > 0, "{r:?}");
    for b in &before {
        assert!(
            !g.town.plot_bodies[k].contains(b),
            "plot {k} kept an old body"
        );
    }
    assert!(inside(k, &g.city.plots[k]) <= 1.5);
    println!(
        "LAYOUT {}: {} plots ({} turned), {bodies} bodies; plot {k} made again as {}",
        layout.name(),
        plots.len(),
        turned.len(),
        r.kind
    );
}

/// D-180: a full regeneration makes the next layout from a fresh seed, its plots made, its plan
/// begun anew (its pins gone) and kept; the deaths board, the lap records and the world's settings
/// carried over; started again, the server is that town; the rotation goes on to the crescent and
/// the old town and comes round to the grid.
#[test]
fn layout_a_full_regen_makes_the_next_layout_and_keeps_the_records() {
    let dir = std::env::temp_dir().join(format!("gm-regen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("town.json");
    let _ = std::fs::remove_file(&path);
    let t = 1_800_000_000i64;
    let mut a = Game::new(1987, &repo_root()).expect("a game");
    a.town.path = Some(path.clone());
    a.town_begin(None, Some(crate::daily::clock_day(t)));
    a.town_since(1987, t);
    a.town.plan.pinned.push(3);
    a.records.lap(
        crate::laps::Lap {
            name: "shane".into(),
            model: "sedan".into(),
            ticks: 4321,
            date: "2026-11-15".into(),
            at: 1,
        },
        true,
    );
    a.stats.died("shane", true, crate::stats::Cause::Creature);
    let deaths = |g: &Game| -> u64 { g.stats.board(&[]).iter().map(|(_, d)| d.total()).sum() };
    let died = deaths(&a);
    assert!(died > 0);
    let horde = a.settings.n(settings::K::Horde);
    assert!(!a.town_regen_due(t + DAY, crate::daily::REGEN_EMPTY_FOR));
    assert!(!a.town_regen_due(t + 8 * DAY, 0), "nobody on long enough");
    assert!(a.town_regen_due(t + 8 * DAY, crate::daily::REGEN_EMPTY_FOR));
    let mut b = a.regenerated(t + 8 * DAY).expect("the next town");
    assert_eq!(b.city.layout, Layout::Avenue);
    assert_ne!(b.city.seed, 1987);
    assert_eq!(b.town.plan.layout, Layout::Avenue);
    assert_eq!(b.town.plan.town, b.city.seed);
    assert_eq!(
        (b.town.plan.since, b.town.plan.day, b.town.plan.base),
        (t + 8 * DAY, 0, 1987)
    );
    assert!(b.town.plan.pinned.is_empty());
    assert_eq!(b.town.log.len(), b.plots().len(), "its plots made");
    assert_eq!(b.records.record("sedan").map(|l| l.ticks), Some(4321));
    assert_eq!(deaths(&b), died);
    assert_eq!(b.settings.n(settings::K::Horde), horde);
    b.step();
    // kept: started again, that town
    let kept: Plan = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(kept, b.town.plan);
    assert_eq!(
        crate::daily::town_to_start(1987, false, None, Some(&kept)),
        (b.city.seed, Layout::Avenue)
    );
    // then the crescent, the old town, and round to the grid, each from another fresh seed
    let mut turns = vec![b.city.sites.town];
    // (and the hospital's site and its doors' distance from the factory, D-180's stage 4b addition)
    let placed = |g: &Game| {
        let d = Vec3::from(g.city.hospital.as_ref().unwrap().doors)
            .with_y(0.0)
            .distance(rect_middle(city::FACTORY));
        (g.town.plan.hospital, d)
    };
    let mut hospitals = vec![placed(&b)];
    let c = b.regenerated(t + 16 * DAY).expect("the next town");
    turns.push(c.city.sites.town);
    hospitals.push(placed(&c));
    assert_eq!(c.city.layout, Layout::Crescent);
    assert!(c.city.seed != 1987 && c.city.seed != kept.town);
    assert_eq!(c.town.log.len(), c.plots().len(), "its plots made");
    let crescent = c.city.seed;
    let o = c.regenerated(t + 24 * DAY).expect("the next town");
    turns.push(o.city.sites.town);
    hospitals.push(placed(&o));
    assert_eq!(o.city.layout, Layout::OldTown);
    assert_eq!(o.town.log.len(), o.plots().len(), "its plots made");
    let old = o.city.seed;
    // (then the diagonal and the quarter, D-180's stage 4 addition; each town turned on inside the
    // ring from the last, never as it stood, stage 4b)
    let di = o.regenerated(t + 32 * DAY).expect("the next town");
    turns.push(di.city.sites.town);
    hospitals.push(placed(&di));
    assert_eq!(di.city.layout, Layout::Diagonal);
    assert_eq!(di.town.log.len(), di.plots().len(), "its plots made");
    let dia = di.city.seed;
    let q = di.regenerated(t + 40 * DAY).expect("the next town");
    turns.push(q.city.sites.town);
    hospitals.push(placed(&q));
    assert_eq!(q.city.layout, Layout::Quarter);
    assert_eq!(q.town.log.len(), q.plots().len(), "its plots made");
    assert!(turns.windows(2).all(|w| w[0] != w[1]), "turns {turns:?}");
    assert!(
        hospitals.windows(2).all(|w| w[0].0 != w[1].0),
        "the hospital's sites {hospitals:?}"
    );
    println!(
        "LAYOUT regen: the hospital's site and its doors' distance from the factory, town by town: {}",
        hospitals
            .iter()
            .map(|(k, d)| format!("site {k} {d:.0} m"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert_ne!(
        turns[0], 0,
        "the grid of 1987 turned 0, the avenue on from it"
    );
    assert_eq!(q.town.plan.turn, q.city.sites.town);
    let qua = q.city.seed;
    let d = q.regenerated(t + 48 * DAY).expect("the next town");
    assert_eq!(d.city.layout, Layout::Grid);
    assert!(![1987, kept.town, crescent, old, dia, qua].contains(&d.city.seed));
    println!(
        "LAYOUT regen: the grid of 1987, then the avenue of {}, the crescent of {crescent}, the old town of {old}, the diagonal of {dia}, the quarter of {qua}, the grid of {}; turned {turns:?} then {}",
        kept.town, d.city.seed, d.city.sites.town
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The middle of a rect (x0, z0, x1, z1) on the ground.
fn rect_middle(r: [f32; 4]) -> Vec3 {
    Vec3::new((r[0] + r[2]) / 2.0, 0.0, (r[1] + r[3]) / 2.0)
}

/// D-180's stage 4b: every layout turned each way inside the ring. The ring stands as it was: the
/// highway, the race track and its pits (every part made from the highway on but what the town's
/// places, alleys, raised places and police set down, the same; the start line, the timing line
/// and the checkpoints the same, so the lap records stand), the north district with the spawn and
/// the hospital, the factory and the dealership, so what belongs together stays together (the
/// hospital's doors by the start, the factory by the pits' garage, the dealership by the factory,
/// measured). The town turned whole: every part made before the highway is turn 0's turned, its
/// places (the burger place's window, the court house's block) where the turn set them, nothing
/// of it outside the town's square.
#[test]
fn layout_every_layout_turns_inside_the_ring() {
    for (layout, seed) in Layout::ALL.into_iter().flat_map(|l| [(l, 1987u32), (l, 7)]) {
        let base = city::generate_layout_turned(seed, city::HW_BANK, true, layout, 0);
        let near = |c: &city::City| {
            let h = c.hospital.as_ref().expect("the hospital");
            let pits = c.pits.as_ref().expect("the pits");
            let dealer = c.dealer.as_ref().expect("the dealership");
            let factory = rect_middle(city::FACTORY);
            (
                Vec3::from(h.doors)
                    .with_y(0.0)
                    .distance(Vec3::from(c.start).with_y(0.0)),
                factory.distance(Vec3::from(pits.pad).with_y(0.0)),
                rect_middle(dealer.ground).distance(factory),
            )
        };
        let (doors, garage, dealer) = near(&base);
        println!(
            "TURNS {}: the hospital's doors {doors:.1} m from the start, the factory's middle {garage:.1} m from the pits' pad, the dealership's {dealer:.1} m from the factory's",
            layout.name()
        );
        for turn in 1..4u8 {
            let c = city::generate_layout_turned(seed, city::HW_BANK, true, layout, turn);
            let town = city::sites::Site::turned(turn);
            assert_eq!(c.sites.town, turn);
            // (every glowing triangle whole: none torn across the town by a corner left behind)
            let longest = c
                .emis
                .iter()
                .flat_map(|e| e.p.chunks(9))
                .map(|t| {
                    let v = [
                        Vec3::new(t[0], t[1], t[2]),
                        Vec3::new(t[3], t[4], t[5]),
                        Vec3::new(t[6], t[7], t[8]),
                    ];
                    v[0].distance(v[1])
                        .max(v[1].distance(v[2]))
                        .max(v[2].distance(v[0]))
                })
                .fold(0.0f32, f32::max);
            let longest0 = base
                .emis
                .iter()
                .flat_map(|e| e.p.chunks(9))
                .map(|t| {
                    let v = [
                        Vec3::new(t[0], t[1], t[2]),
                        Vec3::new(t[3], t[4], t[5]),
                        Vec3::new(t[6], t[7], t[8]),
                    ];
                    v[0].distance(v[1])
                        .max(v[1].distance(v[2]))
                        .max(v[2].distance(v[0]))
                })
                .fold(0.0f32, f32::max);
            assert!(
                (longest - longest0).abs() < 1e-2,
                "{} turned {turn}: a glowing triangle {longest:.1} m long, at turn 0 {longest0:.1}",
                layout.name()
            );
            // (the billboard stands at every turn where it stood at turn 0)
            assert_eq!(
                c.billboard.is_some(),
                base.billboard.is_some(),
                "{} turned {turn}: the billboard",
                layout.name()
            );
            // the ring as it was
            assert_eq!(
                near(&c),
                (doors, garage, dealer),
                "{} turned {turn}",
                layout.name()
            );
            let (t0, t1) = (base.track.as_ref().unwrap(), c.track.as_ref().unwrap());
            assert_eq!(t0.line, t1.line);
            assert_eq!(t0.timing, t1.timing);
            assert_eq!(t0.lap, t1.lap);
            for (a, b) in t0.checkpoints.iter().zip(&t1.checkpoints) {
                assert_eq!(a.line, b.line);
            }
            assert_eq!(c.track_parts, base.track_parts);
            let (n0, n1) = (base.parts.len(), c.parts.len());
            assert_eq!(
                serde_json::to_string(&base.parts[n0 - base.track_parts..]).unwrap(),
                serde_json::to_string(&c.parts[n1 - c.track_parts..]).unwrap(),
                "{} turned {turn}: the track",
                layout.name()
            );
            assert_eq!(base.town_parts, c.town_parts);
            assert_eq!(
                serde_json::to_string(&base.parts[c.town_parts..c.town_parts + 200]).unwrap(),
                serde_json::to_string(&c.parts[c.town_parts..c.town_parts + 200]).unwrap(),
                "{} turned {turn}: the highway",
                layout.name()
            );
            // the town turned whole
            let h = c.half + 0.01;
            let mut turned = 0;
            for (a, b) in base.parts[..base.town_parts]
                .iter()
                .zip(&c.parts[..c.town_parts])
            {
                let (Part::Box { b: p, .. }, Part::Box { b: q, .. }) = (a, b) else {
                    continue;
                };
                let mid = Vec3::new(p[0] + p[3], 0.0, p[2] + p[5]) * 0.5;
                if mid.x.abs() > h || mid.z.abs() > h {
                    // (what the places made out in the district in the town's order)
                    assert_eq!(p, q);
                    continue;
                }
                let want = town.bx(*p);
                assert!(
                    (0..6).all(|i| (want[i] - q[i]).abs() < 1e-3),
                    "{} turned {turn}: {p:?} came out {q:?}, not {want:?}",
                    layout.name()
                );
                turned += 1;
            }
            let (d0, d1) = (base.diner.as_ref().unwrap(), c.diner.as_ref().unwrap());
            assert!(Vec3::from(town.at(d0.window)).distance(Vec3::from(d1.window)) < 1e-3);
            assert_eq!(c.sites.court, base.sites.court.then(town));
            assert_eq!(c.sites.middle, base.sites.middle.then(town));
            println!(
                "TURNS {} turned {turn}: {turned} of the town's boxes turned, the ring as it was; the court house's block at {:?}",
                layout.name(),
                c.sites.court.rect(city::PLACES_BLOCK)
            );
        }
    }
}

/// D-180's stage 4b and its new layouts: what each layout costs at each turn, the town of 1987:
/// how long the city takes to generate and the game to be made, and a step's cost over 200 steps
/// with nobody on. A measure, printed.
#[test]
#[ignore = "a measure: cargo test layout_cost -- --ignored --nocapture --test-threads=1"]
fn layout_cost() {
    for layout in Layout::ALL {
        for turn in 0..4u8 {
            let t = std::time::Instant::now();
            let c = city::generate_town_turned(1987, layout, turn, crate::hills_high());
            let gen_ms = t.elapsed().as_secs_f64() * 1e3;
            let parts = c.parts.len();
            let t = std::time::Instant::now();
            let mut g = Game::new_town(1987, layout, turn, &repo_root()).expect("a game");
            g.step();
            g.town_begin(Some(0), None);
            let made_ms = t.elapsed().as_secs_f64() * 1e3;
            for _ in 0..50 {
                g.step();
            }
            let t = std::time::Instant::now();
            for _ in 0..200 {
                g.step();
            }
            let step_ms = t.elapsed().as_secs_f64() * 1e3 / 200.0;
            println!(
                "COST {} turned {turn}: generated in {gen_ms:.0} ms ({parts} parts), the game made with its plots in {made_ms:.0} ms, {} bodies, a step {step_ms:.2} ms",
                layout.name(),
                g.world.body_count()
            );
        }
    }
}

/// D-180's stage 4b addition (the owner, 2026-11-23: "spawn and hospital move as their own piece
/// yes"): the hospital's block on each of its four sites, every layout, the towns of 1987 and 7,
/// each at a turn of its own. The block whole: every box of the hospital, its plaza and its car park
/// turn 0's set down on the site to a millimetre, the stairs to the roof, the doors, the lobby, the
/// apron, the bay and the pad with it; players start 22.5 m from the doors wherever they are; the
/// ground it stands on clear of every other solid of the world (the open band west of the town);
/// the ring as it was. Measured: the doors' distance from the factory, the track's pits and its
/// start line on each site.
#[test]
fn layout_the_hospital_stands_whole_on_each_site() {
    let solid_mid = |p: &Part| -> Option<(Vec3, f32)> {
        match p {
            Part::Box { b, .. } if b[4] - b[1] > 0.3 => {
                Some((Vec3::new(b[0] + b[3], 0.0, b[2] + b[5]) * 0.5, b[4] - b[1]))
            }
            Part::Rbox { c, h, .. } if h[1] > 0.15 => {
                Some((Vec3::new(c[0], 0.0, c[2]), 2.0 * h[1]))
            }
            _ => None,
        }
    };
    let inside = |r: [f32; 4], p: Vec3| p.x > r[0] && p.x < r[2] && p.z > r[1] && p.z < r[3];
    let block = city::HOSPITAL_BLOCK;
    let ground = city::HOSPITAL_GROUND;
    for layout in Layout::ALL {
        for (n, seed) in [1987u32, 7].into_iter().enumerate() {
            let turn = (n as u8 * 2 + layout as u8) % 4;
            let home = city::generate_layout_placed(seed, city::HW_BANK, true, layout, turn, 0);
            let factory = rect_middle(city::FACTORY);
            let line = home
                .track
                .as_ref()
                .map(|t| (t.line[0] + t.line[1]) * 0.5)
                .unwrap();
            let pad = Vec3::from(home.pits.as_ref().unwrap().pad).with_y(0.0);
            let h0 = home.hospital.clone().unwrap();
            let start0 = Vec3::from(h0.doors)
                .with_y(0.0)
                .distance(Vec3::from(home.start).with_y(0.0));
            let mut far = Vec::new();
            for k in 0..city::sites::HOSPITAL_SITES.len() as u8 {
                let site = city::sites::hospital_site(k);
                let c = if k == 0 {
                    home.clone()
                } else {
                    city::generate_layout_placed(seed, city::HW_BANK, true, layout, turn, k)
                };
                let h = c.hospital.clone().unwrap();
                let doors = Vec3::from(h.doors).with_y(0.0);
                // the start by the doors wherever they stand
                let start = doors.distance(Vec3::from(c.start).with_y(0.0));
                assert!(
                    (start - start0).abs() < 1e-3,
                    "site {k}: the start {start:.2} m from the doors"
                );
                // its record with it
                assert!(
                    Vec3::from(site.at(h0.doors)).with_y(0.0).distance(doors) < 1e-3,
                    "site {k}: the doors at {doors:?}, not {:?}",
                    site.at(h0.doors)
                );
                assert_eq!(site.rect(h0.lobby), h.lobby);
                assert_eq!(site.rect(h0.apron), h.apron);
                assert_eq!(h0.stairs.len(), h.stairs.len());
                for (a, b) in h0.stairs.iter().zip(&h.stairs) {
                    assert!(site.point(*a).distance(*b) < 1e-3, "site {k}: the stairs");
                }
                assert!(Vec3::from(site.at(h0.pad)).distance(Vec3::from(h.pad)) < 1e-3);
                // its parts with it: the hospital's (counted from the end of its own) set down
                assert_eq!(home.hospital_parts, c.hospital_parts);
                let end = |c: &city::City| {
                    c.parts.len()
                        - c.track_parts
                        - c.last_parts
                        - c.raised_parts
                        - c.alley_parts
                        - c.range_parts
                        - c.charger_parts
                };
                let (e0, e1) = (end(&home), end(&c));
                let (s0, s1) = (e0 - home.hospital_parts, e1 - c.hospital_parts);
                let mut moved = 0;
                for (a, b) in home.parts[s0..e0].iter().zip(&c.parts[s1..e1]) {
                    let (Part::Box { b: p, .. }, Part::Box { b: q, .. }) = (a, b) else {
                        continue;
                    };
                    let mid = Vec3::new(p[0] + p[3], 0.0, p[2] + p[5]) * 0.5;
                    let want = if inside(ground, mid) { site.bx(*p) } else { *p };
                    assert!(
                        (0..6).all(|i| (want[i] - q[i]).abs() < 1e-3),
                        "{} site {k}: {p:?} came out {q:?}, not {want:?}",
                        layout.name()
                    );
                    moved += inside(ground, mid) as usize;
                }
                // the ground it stands on was open: no solid of the world on it but its own
                if k > 0 {
                    let on = site.rect(block);
                    let taken: Vec<String> = home
                        .parts
                        .iter()
                        .filter_map(|p| solid_mid(p))
                        .filter(|(m, _)| inside(on, *m))
                        .map(|(m, t)| format!("({:.1}, {:.1}) {t:.1} m", m.x, m.z))
                        .collect();
                    assert!(
                        taken.is_empty(),
                        "{} site {k}: {taken:?} on its ground",
                        layout.name()
                    );
                }
                // the ring as it was
                assert_eq!(
                    home.track.as_ref().unwrap().line,
                    c.track.as_ref().unwrap().line
                );
                let (df, dp, dl) = (
                    doors.distance(factory),
                    doors.distance(pad),
                    doors.distance(line.with_y(0.0)),
                );
                far.push(df);
                println!(
                    "HOSPITAL {} seed {seed} turned {turn} site {k}: {moved} boxes set down; the doors {df:.0} m from the factory's middle, {dp:.0} m from the pits' pad, {dl:.0} m from the start line; the start {start:.1} m from the doors",
                    layout.name()
                );
            }
            // (each site its own distance from the factory)
            for i in 0..far.len() {
                for j in i + 1..far.len() {
                    assert!((far[i] - far[j]).abs() > 20.0, "sites {i} and {j}: {far:?}");
                }
            }
        }
    }
}

/// D-180's stage 4b, second addition (the owner, 2026-11-25: "hospital should be near home"): every
/// layout, every turn, the towns of 1987 and 7. Each of the four sites measured from home (the
/// hospital's doors as they stand at home, where it and the spawn stood before they moved): how far
/// its doors and the start stand from home's. Then six regenerations from home, as stage 4b's
/// addition chose (by the seed, `regen_hospital_by_seed`) and as now (`regen_hospital`, the nearest
/// valid site to home but the one it had): every site now chosen is valid and within
/// `HOSPITAL_NEAR` of home, its ground clear of every solid of that town, never the same site twice
/// running.
#[test]
fn layout_the_hospital_stays_near_home() {
    use crate::city::sites::{
        HOSPITAL_NEAR, HOSPITAL_SITES, hospital_from_home, hospital_site, hospital_site_valid,
    };
    let n = HOSPITAL_SITES.len() as u8;
    for k in 0..n {
        println!(
            "NEAR site {k}: valid {}, its block {:.0} m from home's",
            hospital_site_valid(k),
            hospital_from_home(k)
        );
    }
    let solid_mid = |p: &Part| -> Option<Vec3> {
        match p {
            Part::Box { b, .. } if b[4] - b[1] > 0.3 => {
                Some(Vec3::new(b[0] + b[3], 0.0, b[2] + b[5]) * 0.5)
            }
            Part::Rbox { c, h, .. } if h[1] > 0.15 => Some(Vec3::new(c[0], 0.0, c[2])),
            _ => None,
        }
    };
    let (mut before_most, mut after_most) = (0.0f32, 0.0f32);
    for layout in Layout::ALL {
        for seed in [1987u32, 7] {
            for turn in 0..4u8 {
                let made: Vec<city::City> = (0..n)
                    .map(|k| {
                        city::generate_layout_placed(seed, city::HW_BANK, true, layout, turn, k)
                    })
                    .collect();
                let home_doors = Vec3::from(made[0].hospital.as_ref().unwrap().doors).with_y(0.0);
                let home_start = Vec3::from(made[0].start).with_y(0.0);
                let doors = |k: u8| {
                    Vec3::from(made[k as usize].hospital.as_ref().unwrap().doors)
                        .with_y(0.0)
                        .distance(home_doors)
                };
                let starts = |k: u8| {
                    Vec3::from(made[k as usize].start)
                        .with_y(0.0)
                        .distance(home_start)
                };
                // six regenerations from home, then and now
                let (mut then, mut now) = (vec![0u8], vec![0u8]);
                for i in 0..6 {
                    let s = daily::regen_seed(seed, 1_800_000_000 + i as i64 * DAY);
                    then.push(daily::regen_hospital_by_seed(*then.last().unwrap(), s));
                    now.push(daily::regen_hospital(*now.last().unwrap(), s));
                }
                for w in now.windows(2) {
                    assert_ne!(w[0], w[1], "the same site twice running: {now:?}");
                }
                for &k in &now {
                    assert!(hospital_site_valid(k));
                    assert!(
                        hospital_from_home(k) <= HOSPITAL_NEAR,
                        "{} site {k}: far from home",
                        layout.name()
                    );
                    // (its ground clear of every other solid of this town)
                    if k > 0 {
                        let on = hospital_site(k).rect(city::HOSPITAL_BLOCK);
                        let taken = made[0]
                            .parts
                            .iter()
                            .filter_map(|p| solid_mid(p))
                            .filter(|m| m.x > on[0] && m.x < on[2] && m.z > on[1] && m.z < on[3])
                            .count();
                        assert_eq!(
                            taken,
                            0,
                            "{} turned {turn} site {k}: {taken} solids on its ground",
                            layout.name()
                        );
                    }
                }
                let far = |v: &[u8]| v.iter().map(|&k| doors(k)).fold(0.0f32, f32::max);
                before_most = before_most.max(far(&then));
                after_most = after_most.max(far(&now));
                println!(
                    "NEAR {} seed {seed} turned {turn}: the doors from home's by site {:.0}, {:.0}, {:.0}, {:.0} m (the start {:.0}, {:.0}, {:.0}, {:.0} m); six regenerations then {then:?}, at most {:.0} m from home; now {now:?}, at most {:.0} m",
                    layout.name(),
                    doors(0),
                    doors(1),
                    doors(2),
                    doors(3),
                    starts(0),
                    starts(1),
                    starts(2),
                    starts(3),
                    far(&then),
                    far(&now)
                );
            }
        }
    }
    println!(
        "NEAR in all: the doors at most {before_most:.0} m from home's then, {after_most:.0} m now"
    );
}
