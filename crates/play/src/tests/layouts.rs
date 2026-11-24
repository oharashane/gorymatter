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
    let c = b.regenerated(t + 16 * DAY).expect("the next town");
    turns.push(c.city.sites.town);
    assert_eq!(c.city.layout, Layout::Crescent);
    assert!(c.city.seed != 1987 && c.city.seed != kept.town);
    assert_eq!(c.town.log.len(), c.plots().len(), "its plots made");
    let crescent = c.city.seed;
    let o = c.regenerated(t + 24 * DAY).expect("the next town");
    turns.push(o.city.sites.town);
    assert_eq!(o.city.layout, Layout::OldTown);
    assert_eq!(o.town.log.len(), o.plots().len(), "its plots made");
    let old = o.city.seed;
    // (then the diagonal and the quarter, D-180's stage 4 addition; each town turned on inside the
    // ring from the last, never as it stood, stage 4b)
    let di = o.regenerated(t + 32 * DAY).expect("the next town");
    turns.push(di.city.sites.town);
    assert_eq!(di.city.layout, Layout::Diagonal);
    assert_eq!(di.town.log.len(), di.plots().len(), "its plots made");
    let dia = di.city.seed;
    let q = di.regenerated(t + 40 * DAY).expect("the next town");
    turns.push(q.city.sites.town);
    assert_eq!(q.city.layout, Layout::Quarter);
    assert_eq!(q.town.log.len(), q.plots().len(), "its plots made");
    assert!(turns.windows(2).all(|w| w[0] != w[1]), "turns {turns:?}");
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
    for layout in Layout::ALL {
        let base = city::generate_layout_turned(1987, city::HW_BANK, true, layout, 0);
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
            let c = city::generate_layout_turned(1987, city::HW_BANK, true, layout, turn);
            let town = city::sites::Site::turned(turn);
            assert_eq!(c.sites.town, turn);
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
