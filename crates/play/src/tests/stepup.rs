//! The step-up in the town (D-108): what the town has to step up onto, and how the walks do there
//! with the hand-over in.
//!
//!     cargo test -p play --release stepup_places -- --ignored --nocapture

use super::smart::list;
use super::*;
use crate::smart::{CELL, cell_of, centre};

/// A raised place: the cells along its edge, its rise over the ground before it, where.
#[derive(Clone, Debug)]
pub(crate) struct Raised {
    /// The cells on top along the edge, and the cell below each (where a zombie walks up from).
    pub(crate) tops: Vec<((i32, i32), (i32, i32))>,
    pub(crate) low: f32,
    pub(crate) high: f32,
    pub(crate) mid: Vec3,
    /// The city part's surface under its middle (what it is), if one is.
    pub(crate) what: String,
}

/// Every place in town `seed` whose floor stands `low` to `high` m over an open cell beside it, a
/// sharp step (level a cell on either side: not a slope),
/// as the smart zombies' map sees the town (`Nav`), within `half` m of the middle; edges of
/// `least` cells or more.
pub(crate) fn raised_places(
    g: &mut Game,
    low: f32,
    high: f32,
    half: f32,
    least: usize,
) -> Vec<Raised> {
    let (a, b) = (
        cell_of(Vec3::new(-half, 0.0, -half)),
        cell_of(Vec3::new(half, 0.0, half)),
    );
    let mut floor: HashMap<(i32, i32), f32> = HashMap::new();
    for cz in a.1..=b.1 {
        for cx in a.0..=b.0 {
            let (f, cost) = g.nav.cell_now(&g.world, centre((cx, cz)));
            if cost > 0 {
                floor.insert((cx, cz), f);
            }
        }
    }
    // (an edge: a cell on top and the open one before it, side by side)
    let mut tops: HashMap<(i32, i32), ((i32, i32), f32)> = HashMap::new();
    for (&c, &f) in &floor {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (c.0 + dx, c.1 + dz);
            if let Some(&fl) = floor.get(&n) {
                let rise = f - fl;
                // (sharp, not a slope: level a cell on either side of the edge)
                let level =
                    |a: (i32, i32), b: f32| floor.get(&a).is_some_and(|g| (g - b).abs() < 0.04);
                let sharp = level((c.0 - dx, c.1 - dz), f) && level((n.0 + dx, n.1 + dz), fl);
                if sharp && (low..=high).contains(&rise) && tops.get(&c).is_none_or(|t| t.1 < rise)
                {
                    tops.insert(c, (n, rise));
                }
            }
        }
    }
    // (joined where they touch, corners too)
    let mut seen: HashMap<(i32, i32), bool> = HashMap::new();
    let mut keys: Vec<(i32, i32)> = tops.keys().copied().collect();
    keys.sort();
    let mut out = Vec::new();
    for k in keys {
        if seen.contains_key(&k) {
            continue;
        }
        let mut group = vec![k];
        seen.insert(k, true);
        let mut i = 0;
        while i < group.len() {
            let c = group[i];
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let n = (c.0 + dx, c.1 + dz);
                    if tops.contains_key(&n) && !seen.contains_key(&n) {
                        seen.insert(n, true);
                        group.push(n);
                    }
                }
            }
            i += 1;
        }
        if group.len() < least {
            continue;
        }
        let rises: Vec<f32> = group.iter().map(|c| tops[c].1).collect();
        let mid = group.iter().fold(Vec3::ZERO, |s, c| s + centre(*c)) / group.len() as f32;
        let what = g
            .city
            .parts
            .iter()
            .find_map(|p| match p {
                city::Part::Box { b, s, .. }
                    if (b[0]..=b[3]).contains(&mid.x)
                        && (b[2]..=b[5]).contains(&mid.z)
                        && b[4] < 1.0 =>
                {
                    Some(format!("{s} {:.2} high", b[4]))
                }
                _ => None,
            })
            .unwrap_or_default();
        out.push(Raised {
            tops: group.iter().map(|c| (*c, tops[c].0)).collect(),
            low: rises.iter().copied().fold(f32::MAX, f32::min),
            high: rises.iter().copied().fold(0.0, f32::max),
            mid,
            what,
        });
    }
    out.sort_by(|a, b| b.tops.len().cmp(&a.tops.len()));
    out
}

#[test]
#[ignore = "slow: the whole town's map; cargo test --release stepup_places -- --ignored --nocapture"]
fn stepup_places() {
    let seed: u32 = list("STEP_SEED", "1987")[0];
    let half: f32 = list("STEP_HALF", "260")[0];
    // (`STEP_RAISED=0`: the town without its raised places, D-116, as it was before them)
    let raised = std::env::var("STEP_RAISED").map_or(true, |v| v != "0");
    let c = city::generate(seed);
    let c = if raised { c } else { without_raised(c) };
    let mut g = Game::with_city(seed, &repo_root(), c).unwrap();
    g.step();
    eprintln!(
        "STEP the town {seed}{}: half {:.0} m, scanned {half:.0} m about its middle",
        if raised {
            ""
        } else {
            " without its raised places"
        },
        g.city.half
    );
    // (`STEP_AT=x,z,...`: the city's parts within 2 m of each point, to say what is there)
    let at: Vec<f32> = list("STEP_AT", "");
    for p in at.chunks(2).filter(|p| p.len() == 2) {
        for part in &g.city.parts {
            let near = |x0: f32, z0: f32, x1: f32, z1: f32| {
                p[0] > x0 - 2.0 && p[0] < x1 + 2.0 && p[1] > z0 - 2.0 && p[1] < z1 + 2.0
            };
            match part {
                city::Part::Box { b, s, .. } if near(b[0], b[2], b[3], b[5]) && b[1] < 1.5 => {
                    eprintln!("STEP near ({:.1}, {:.1}): box {s} {b:?}", p[0], p[1]);
                }
                city::Part::Rbox { c, h, s, .. }
                    if near(c[0] - h[0], c[2] - h[2], c[0] + h[0], c[2] + h[2])
                        && c[1] - h[1] < 1.5 =>
                {
                    eprintln!(
                        "STEP near ({:.1}, {:.1}): rbox {s} centre {c:?} half {h:?}",
                        p[0], p[1]
                    );
                }
                city::Part::Cyl { x, y, z, r, .. } if near(*x - r, *z - r, *x + r, *z + r) => {
                    eprintln!(
                        "STEP near ({:.1}, {:.1}): cyl at ({x:.1}, {y:.2}, {z:.1}) r {r:.2}",
                        p[0], p[1]
                    );
                }
                _ => {}
            }
        }
    }
    if !at.is_empty() {
        for (w, yaw) in &g.city.wrecks {
            if at
                .chunks(2)
                .any(|p| p.len() == 2 && (w.x - p[0]).hypot(w.z - p[1]) < 4.0)
            {
                eprintln!("STEP a wreck at ({:.1}, {:.1}), yaw {yaw:.2}", w.x, w.z);
            }
        }
        return;
    }
    for (low, high) in [(0.21, 0.249), (0.25, 0.65), (0.65, 1.5)] {
        let found = raised_places(&mut g, low, high, half, 3);
        eprintln!(
            "STEP {low:.2} to {high:.2} m: {} places with 3 cells or more of edge ({:.1} m)",
            found.len(),
            3.0 * CELL
        );
        // (by height: each place by the highest rise along its edge)
        let bins = [
            (0.21, 0.25),
            (0.25, 0.35),
            (0.35, 0.45),
            (0.45, 0.55),
            (0.55, 0.65),
            (0.65, 1.5),
        ];
        let counts: Vec<String> = bins
            .iter()
            .filter(|(a, b)| *a >= low - 1e-3 && *b <= high + 0.01)
            .map(|&(a, b)| {
                let n = found.iter().filter(|r| r.high >= a && r.high < b).count();
                format!("{a:.2} to {b:.2} m: {n}")
            })
            .collect();
        eprintln!("STEP   by height: {}", counts.join("; "));
        for r in found.iter().take(40) {
            eprintln!(
                "STEP   at ({:.1}, {:.1}): {} cells of edge, rises {:.2} to {:.2} m; {}",
                r.mid.x,
                r.mid.z,
                r.tops.len(),
                r.low,
                r.high,
                r.what
            );
        }
    }
}

// ---------------------------------------------------------------- the hand-over (D-108)

use super::smart::{block, make_smart, pelvis, put, quiet, zombie};
use crate::spider::tests::AT;

/// A zombie on `walk` at the far floor's `AT` + `aside` across, 6 m before a step `high` m up,
/// 8 m across and 10 deep, walking to you standing 5.5 m up on it, `secs` s, with `climbers` as
/// the world's setting (0 none, 2 every zombie), smart or not: whether it got up on the step (its
/// middle 0.3 m past the face, standing: the pelvis over it as high as standing on it), its
/// step-ups begun and ended up on it, and its falls.
pub(crate) fn up_the_step(
    walk: &str,
    aside: f32,
    high: f32,
    secs: f32,
    climbers: f32,
    smart: bool,
) -> (bool, u32, u32, u32) {
    up_the_step_as(walk, aside, high, secs, climbers, smart, false)
}

/// As `up_the_step`, of the kind a measure names when `measured` (`zombie_measured`).
fn up_the_step_as(
    walk: &str,
    aside: f32,
    high: f32,
    secs: f32,
    climbers: f32,
    smart: bool,
    measured: bool,
) -> (bool, u32, u32, u32) {
    let mut g = quiet();
    block(
        &mut g,
        AT + Vec3::new(0.0, high / 2.0, 5.0),
        Vec3::new(4.0, high / 2.0, 5.0),
    );
    let you = AT + Vec3::Z * 5.5;
    put(&mut g, you);
    let z = if measured {
        super::smart::zombie_measured(&mut g, AT + Vec3::new(aside, 0.0, -6.0), 0.0, walk)
    } else {
        zombie(&mut g, AT + Vec3::new(aside, 0.0, -6.0), 0.0, walk)
    };
    g.settings.set_for_test(settings::K::Climbers, climbers);
    if smart {
        make_smart(&mut g, z);
    }
    let mut up = false;
    for _ in 0..(secs / DT) as u64 {
        g.step();
        let Some(br) = g.zombies[z].brain.as_ref() else {
            break;
        };
        let p = pelvis(&g, z);
        if p.z > AT.z + 0.3 && p.y > high + 0.7 && br.now == brain::Now::Skill {
            up = true;
        }
        if up {
            break;
        }
    }
    let br = g.zombies[z].brain.as_ref();
    (
        up,
        br.map_or(0, |b| b.steps),
        br.map_or(0, |b| b.stepped),
        br.map_or(0, |b| b.falls),
    )
}

/// The 16_15 walker at a 0.4 m step from three places across: with the hand-over (every zombie
/// steps up, the default) it gets up on the step in most; without (nobody steps up), never, and it
/// never hands over (D-89: none of ten got over a 0.4 m step).
#[test]
fn a_walking_zombie_steps_up_what_its_walk_cannot() {
    let asides = [-1.0, 0.0, 1.0];
    let with: Vec<(bool, u32, u32, u32)> = asides
        .iter()
        .map(|&a| up_the_step("walk-16_15-kerb", a, 0.4, 15.0, 2.0, false))
        .collect();
    let without = up_the_step("walk-16_15-kerb", 0.0, 0.4, 15.0, 0.0, false);
    eprintln!(
        "STEPUP a 0.4 m step, the 16_15 walker, (up, step-ups, ended up, falls): with {with:?}; without {without:?}"
    );
    assert!(
        with.iter().filter(|w| w.0).count() >= 2,
        "with the hand-over it got up on the step in most"
    );
    assert!(
        with.iter().all(|w| w.1 >= 1),
        "it handed over at every place"
    );
    assert!(
        !without.0 && without.1 == 0,
        "without, it neither hands over nor gets up"
    );
}

/// The hand-over measured wider than `a_walking_zombie_steps_up_what_its_walk_cannot`'s three
/// places (D-186's addition): each walk (`STEPUP_WALKS`: the city zombie's 16_15 and 104_02 walks,
/// each as trained on slopes and as trained before, by name or by file) at a step of each height (`STEPUP_HIGHS`, 0.3,0.4,0.5) from each place across
/// (`STEPUP_ASIDES`, -1.5 to 1.5 every 0.25), every zombie stepping up, 15 s: per walk and height,
/// how many got up on it, handed over at all, ended up, and fell. `ZOMBIE_KIND` another kind
/// (`zombie_measured`).
#[test]
#[ignore = "slow: cargo test --release stepup_hand_over_measured -- --ignored --nocapture"]
fn stepup_hand_over_measured() {
    let walks: Vec<String> = std::env::var("STEPUP_WALKS")
        .unwrap_or_else(|_| {
            "walk-16_15-kerb,policies/city-zombie/walk-16_15-slope.gmpl,walk-104_02-r100-slope,\
             policies/city-zombie/walk-104_02-r100-kerb.gmpl"
                .into()
        })
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let highs: Vec<f32> = list("STEPUP_HIGHS", "0.3,0.4,0.5");
    let asides: Vec<f32> = list(
        "STEPUP_ASIDES",
        "-1.5,-1.25,-1,-0.75,-0.5,-0.25,0,0.25,0.5,0.75,1,1.25,1.5",
    );
    let mut jobs = Vec::new();
    for w in &walks {
        for &h in &highs {
            for &a in &asides {
                jobs.push((w.as_str(), h, a));
            }
        }
    }
    let res = pool(&jobs, |&(w, h, a)| {
        up_the_step_as(w, a, h, 15.0, 2.0, false, true)
    });
    for w in &walks {
        for &h in &highs {
            let rows: Vec<_> = jobs
                .iter()
                .zip(&res)
                .filter(|(j, _)| j.0 == w.as_str() && j.1 == h)
                .map(|(_, r)| *r)
                .collect();
            eprintln!(
                "HANDOVER {w} at {h:.2} m from {} places: up {}, handed over {}, ended up {}, fell in {} ({} falls)",
                rows.len(),
                rows.iter().filter(|r| r.0).count(),
                rows.iter().filter(|r| r.1 >= 1).count(),
                rows.iter().filter(|r| r.2 >= 1).count(),
                rows.iter().filter(|r| r.3 >= 1).count(),
                rows.iter().map(|r| r.3).sum::<u32>(),
            );
        }
    }
}

/// The get-ups the brain hands a fallen zombie to, measured (D-186's addition): a city zombie on
/// each walk (`GETUP_WALKS`, the two the town deals) walking at you 20 m off on the far floor,
/// shoved at the chest after 2 s from each of 12 ways round at each of `GETUP_SHOVES` (150,250)
/// N·s, watched 20 s: per way it lay at its first get-up, how many, how many were on their feet
/// again (the brain's first up) within 15 s of the shove, and the seconds that took. `ZOMBIE_KIND`
/// another kind (`zombie_measured`).
#[test]
#[ignore = "slow: cargo test --release getup_lie_measured -- --ignored --nocapture"]
fn getup_lie_measured() {
    let walks: Vec<String> = std::env::var("GETUP_WALKS")
        .unwrap_or_else(|_| "walk-16_15-kerb,walk-104_02-r100-slope".into())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let shoves: Vec<f32> = list("GETUP_SHOVES", "150,250");
    let mut jobs = Vec::new();
    for w in &walks {
        for &n in &shoves {
            for k in 0..12 {
                jobs.push((w.as_str(), n, k));
            }
        }
    }
    let res = pool(&jobs, |&(w, n, k)| {
        let mut g = quiet();
        let you = AT + Vec3::Z * 20.0;
        put(&mut g, you);
        let z = super::smart::zombie_measured(&mut g, AT, 0.0, w);
        for _ in 0..120 {
            g.step();
        }
        let a = k as f32 * std::f32::consts::TAU / 12.0;
        let chest = g.zombies[z].body.parts[h::CHEST];
        if let Ok(mut b) = g.world.body_mut(chest) {
            let _ = b.add_impulse((Vec3::new(a.sin(), 0.0, a.cos()) * n).into());
        }
        let (mut lay, mut up) = (None, None);
        for t in 0..(20.0 / DT) as u64 {
            g.step();
            if super::smart::feet(&g).is_some_and(|p| p.distance(you) > 1.0)
                && g.players[0].mode == Mode::Walk
            {
                put(&mut g, you);
            }
            let Some(br) = g.zombies[z].brain.as_ref() else {
                break;
            };
            if lay.is_none() && br.now == brain::Now::GettingUp {
                lay = br.lay;
            }
            if up.is_none() && br.ups >= 1 {
                up = Some(t as f32 * DT);
            }
        }
        (lay, up)
    });
    for w in &walks {
        for lie in [
            None,
            Some(brain::Lie::Back),
            Some(brain::Lie::Front),
            Some(brain::Lie::Side),
        ] {
            let rows: Vec<_> = jobs
                .iter()
                .zip(&res)
                .filter(|(j, r)| j.0 == w.as_str() && r.0 == lie)
                .map(|(_, r)| r.1)
                .collect();
            let ups: Vec<f32> = rows
                .iter()
                .flatten()
                .copied()
                .filter(|t| *t < 15.0)
                .collect();
            eprintln!(
                "GETUPLIE {w} {}: {} runs, up within 15 s {} (mean {:.1} s), up within 20 s {}",
                lie.map_or("not fallen (no get-up)", |l| l.word()),
                rows.len(),
                ups.len(),
                ups.iter().sum::<f32>() / ups.len().max(1) as f32,
                rows.iter().filter(|r| r.is_some()).count(),
            );
        }
    }
}

/// The body of a city zombie standing on the far floor at `AT` facing +z, settled, with what
/// `make` puts before it; what it would step up onto along +z, looking out to `far` m.
fn seen_with(make: impl Fn(&mut Game), far: f32) -> Option<crate::stepup::Seen> {
    let mut g = quiet();
    make(&mut g);
    let z = zombie(&mut g, AT, 0.0, "walk-16_15-kerb");
    for _ in 0..60 {
        g.step();
    }
    let state = State::read(&g.world, &g.zombies[z].body);
    let facing = (control::heading(&state) * Vec3::Z).with_y(0.0);
    crate::stepup::look(&g.world, &state, facing, far)
}

/// What it sees: a sharp 0.4 m step 1.5 m ahead is a step (at its height and distance, its way up
/// straight ahead); a 0.15 m kerb, a 1 m block, a slope and a bar too shallow for both feet are
/// not, nor a step seen askew past what its feet cover.
#[test]
fn a_step_is_seen_and_a_kerb_a_wall_a_slope_and_a_bar_are_not() {
    let face = |high: f32, depth: f32| {
        move |g: &mut Game| {
            block(
                g,
                AT + Vec3::new(0.0, high / 2.0, 1.5 + depth / 2.0),
                Vec3::new(3.0, high / 2.0, depth / 2.0),
            );
        }
    };
    let step = seen_with(face(0.4, 3.0), 2.0);
    let kerb = seen_with(face(0.15, 3.0), 2.0);
    let wall = seen_with(face(1.0, 3.0), 2.0);
    let bar = seen_with(face(0.4, 0.3), 2.0);
    let slope = seen_with(
        |g: &mut Game| {
            // (a ramp rising 0.6 m over 2 m, its foot 1 m ahead)
            let a = (0.6f32 / 2.0).atan();
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(3.0, 0.5, 1.2)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(AT + Vec3::new(0.0, 0.3 - 0.5 * a.cos(), 2.0)))
                        .rotation(Quat::from_rotation_x(-a).into())
                        .friction(0.9),
                )
                .unwrap();
        },
        2.0,
    );
    eprintln!(
        "STEPUP seen: a 0.4 m step {:?}; a kerb {}, a wall {}, a bar {}, a slope {}",
        step.map(|s| (s.dist, s.rise, s.up)),
        kerb.is_some(),
        wall.is_some(),
        bar.is_some(),
        slope.is_some()
    );
    let s = step.expect("the step is seen");
    assert!((s.rise - 0.4).abs() < 0.03, "at its height");
    assert!((s.dist - 1.5).abs() < 0.25, "at its distance");
    assert!(s.up.z > 0.95, "its way up straight ahead");
    assert!(kerb.is_none() && wall.is_none() && bar.is_none() && slope.is_none());
}

/// The smart zombies' map (D-89) with the hand-over in: a plan from the floor to the top of a
/// sharp 0.4 m step goes up it while they step up, and not when nobody does (the map's 0.2 m as it
/// was); a ramp's side that steep is never a way up.
#[test]
fn a_climbers_plan_goes_up_a_step() {
    let mut g = quiet();
    block(
        &mut g,
        AT + Vec3::new(0.0, 0.2, 5.0),
        Vec3::new(4.0, 0.2, 5.0),
    );
    g.step();
    let from = AT + Vec3::Z * -6.0;
    let to = AT + Vec3::new(0.0, 0.4, 5.5);
    let mut plan = |g: &mut Game, climb: f32| {
        g.nav.climb = climb;
        let mut route = None;
        for _ in 0..400 {
            route = crate::smart::plan(
                &mut g.nav,
                &g.world,
                g.tick,
                from,
                to,
                &[],
                &[],
                None,
                12_000,
                &[],
            );
            if route.is_some() {
                break;
            }
            g.nav.work(&g.world, g.tick);
            g.tick += 1;
        }
        route.expect("a plan")
    };
    let up = plan(&mut g, crate::smart::CLIMB);
    let not = plan(&mut g, crate::smart::STEP);
    eprintln!(
        "STEPUP plans to the top of a 0.4 m step: stepping up, reached {} by {:?}; not, reached {}",
        up.reached,
        up.points
            .iter()
            .map(|p| ((p.x - AT.x) * 10.0).round() / 10.0)
            .zip(
                up.points
                    .iter()
                    .map(|p| ((p.z - AT.z) * 10.0).round() / 10.0)
            )
            .collect::<Vec<_>>(),
        not.reached
    );
    assert!(up.reached, "stepping up, the plan goes up the step");
    assert!(!not.reached, "not, it finds no way up");
}

/// What the hand-over costs the server (D-108's addition), on this thread's CPU (`LAB_JOBS=single`
/// keeps the world's jobs on it): ms a step with every zombie stepping up and with none, in two
/// scenes. At the step: `STEP_COST_N` (8) city zombies, the two walks in turn, 2.5 m apart in a row
/// 6 m before a sharp 0.4 m step 40 m across, walking to you standing 5.5 m up on it, 20 s. In the
/// town: seed 1987 keeping `STEP_COST_HORDE` (24, the most the setting allows) zombies, you where
/// you start, 60 s. And what the looking itself took.
#[test]
#[ignore = "slow: STEP_COST_N=8 cargo test --release stepup_cost -- --ignored --nocapture"]
fn stepup_cost() {
    use crate::smart::cpu_ns;
    let n: usize = list("STEP_COST_N", "8")[0];
    let horde: usize = list("STEP_COST_HORDE", "24")[0];
    let secs: f32 = list("STEP_COST_SECS", "20")[0];
    let town_secs: f32 = list("STEP_COST_TOWN_SECS", "60")[0];
    let walks = ["walk-16_15-kerb", "walk-104_02-r100-slope"];
    let stats = |times: &mut Vec<f64>| {
        times.sort_by(|a, b| a.total_cmp(b));
        let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
        let p99 = times[((times.len() as f64 * 0.99) as usize).min(times.len() - 1)];
        (mean, p99, times.last().copied().unwrap_or(0.0))
    };
    for climbers in [2.0, 0.0] {
        // at the step
        let mut g = quiet();
        block(
            &mut g,
            AT + Vec3::new(0.0, 0.2, 5.0),
            Vec3::new(20.0, 0.2, 5.0),
        );
        put(&mut g, AT + Vec3::Z * 5.5);
        let zs: Vec<usize> = (0..n)
            .map(|i| {
                let x = (i as f32 - (n as f32 - 1.0) / 2.0) * 2.5;
                zombie(&mut g, AT + Vec3::new(x, 0.0, -6.0), 0.0, walks[i % 2])
            })
            .collect();
        g.settings.set_for_test(settings::K::Climbers, climbers);
        crate::stepup::cost_taken();
        let mut times = Vec::new();
        for _ in 0..(secs / DT) as u64 {
            let c0 = cpu_ns();
            g.step();
            times.push(cpu_ns().saturating_sub(c0) as f64 / 1e6);
            if crate::tests::smart::feet(&g).is_some_and(|p| p.distance(AT + Vec3::Z * 5.5) > 1.0)
                && g.players[0].mode == Mode::Walk
            {
                put(&mut g, AT + Vec3::Z * 5.5);
            }
        }
        let (look_ns, looks) = crate::stepup::cost_taken();
        let steps: u32 = zs
            .iter()
            .filter_map(|&z| g.zombies.get(z).and_then(|z| z.brain.as_ref()))
            .map(|b| b.steps)
            .sum();
        let (mean, p99, most) = stats(&mut times);
        eprintln!(
            "STEPCOST at the step, {n} zombies, climbers {climbers}: CPU ms a step mean {mean:.2}, 99th centile {p99:.2}, most {most:.2}; looks {looks} taking {:.1} µs each on average, {:.3} ms a step; step-ups {steps}",
            look_ns as f64 / 1e3 / looks.max(1) as f64,
            look_ns as f64 / 1e6 / times.len().max(1) as f64
        );
        // the town as it is
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.settings.v.0[settings::K::Horde as usize] = horde as f32;
        g.horde = horde;
        g.settings.set_for_test(settings::K::Climbers, climbers);
        crate::stepup::cost_taken();
        let mut times = Vec::new();
        for _ in 0..(town_secs / DT) as u64 {
            let c0 = cpu_ns();
            g.step();
            times.push(cpu_ns().saturating_sub(c0) as f64 / 1e6);
        }
        let (look_ns, looks) = crate::stepup::cost_taken();
        let steps: u32 = g
            .zombies
            .iter()
            .filter_map(|z| z.brain.as_ref())
            .map(|b| b.steps)
            .sum();
        let (mean, p99, most) = stats(&mut times);
        eprintln!(
            "STEPCOST the town, {horde} kept ({} now), climbers {climbers}: CPU ms a step mean {mean:.2}, 99th centile {p99:.2}, most {most:.2}; looks {looks} taking {:.1} µs each on average, {:.3} ms a step; step-ups {steps}",
            g.zombies.len(),
            look_ns as f64 / 1e3 / looks.max(1) as f64,
            look_ns as f64 / 1e6 / times.len().max(1) as f64
        );
    }
}

/// Getting up on a raised floor (D-108's addition: zombies seen lying on the slab they stepped up
/// onto): a city zombie standing on the far floor, or on a static slab `STEP_SLAB` m high (0.4)
/// and 10 m across, shoved over at its chest (`STEP_SHOVE` N·s, 200) four ways; seconds until it
/// is up again (or none in `STEP_SECS`, 30), with you `STEP_YOU` m (none when unset) in front of it.
#[test]
#[ignore = "cargo test --release getup_on_a_slab -- --ignored --nocapture"]
fn getup_on_a_slab() {
    let high: f32 = list("STEP_SLAB", "0.4")[0];
    let shove: f32 = list("STEP_SHOVE", "200")[0];
    let secs: f32 = list("STEP_SECS", "30")[0];
    let you: Vec<f32> = list("STEP_YOU", "");
    for on in [0.0, high] {
        let mut out = Vec::new();
        for k in 0..4 {
            let mut g = quiet();
            if on > 0.0 {
                block(
                    &mut g,
                    AT + Vec3::new(0.0, on / 2.0, 0.0),
                    Vec3::new(5.0, on / 2.0, 5.0),
                );
            }
            match you.first() {
                Some(&d) => put(&mut g, AT + Vec3::new(0.0, on, d)),
                None => put(&mut g, AT + Vec3::new(0.0, 0.0, 40.0)),
            }
            let z = zombie(&mut g, AT + Vec3::Y * on, 0.0, "walk-16_15-kerb");
            for _ in 0..90 {
                g.step();
            }
            let a = k as f32 * std::f32::consts::FRAC_PI_2;
            let chest = g.zombies[z].body.parts[h::CHEST];
            if let Ok(mut b) = g.world.body_mut(chest) {
                let _ = b.add_impulse((Vec3::new(a.sin(), 0.1, a.cos()) * shove).into());
            }
            let ups0 = g.zombies[z].brain.as_ref().map_or(0, |b| b.ups);
            let falls0 = g.zombies[z].brain.as_ref().map_or(0, |b| b.falls);
            let mut up = None;
            let mut fell = false;
            for t in 0..(secs / DT) as u64 {
                g.step();
                let Some(br) = g.zombies[z].brain.as_ref() else {
                    break;
                };
                fell |= br.falls > falls0;
                if br.ups > ups0 {
                    up = Some(t as f32 * DT);
                    break;
                }
            }
            out.push((fell, up.map(|u| (u * 10.0).round() / 10.0)));
        }
        eprintln!("GETUP on {on:.2} m: (fell, up after s) {out:?}");
    }
}

/// The filmed scene (demo/scenarios/specs/stepup-*.json) as a test: the town, a slab 0.4 m high
/// across the horde's street (`PLAY_STEP=-40,31,4,3,0.4`), you on it at (-38.5, 30), one city zombie
/// (`STEP_WALK`, smart with `STEP_SMART=1`, size `STEP_SIZE` 1.05) at the horde's first place;
/// its brain every second (`STEP_SECS`, 45).
#[test]
#[ignore = "cargo test --release stepup_scene -- --ignored --nocapture"]
fn stepup_scene() {
    let walk = std::env::var("STEP_WALK").unwrap_or_else(|_| "walk-16_15-kerb".into());
    let smart = std::env::var("STEP_SMART").is_ok_and(|v| v == "1");
    let size: f32 = list("STEP_SIZE", "1.05")[0];
    let secs: f32 = list("STEP_SECS", "45")[0];
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    // (`STEP_AT=x,z` the slab's middle, `STEP_YOU=x,z` you, `STEP_FROM=x,z` the zombie: the
    // scene as filmed when unset)
    let at: Vec<f32> = list("STEP_AT", "-40,31");
    let you: Vec<f32> = list("STEP_YOU", "-38.5,30");
    let from: Vec<f32> = list("STEP_FROM", "-37,45");
    block(
        &mut g,
        Vec3::new(at[0], 0.1, at[1]),
        Vec3::new(4.0, 0.3, 3.0),
    );
    let you = Vec3::new(you[0], 0.4, you[1]);
    put(&mut g, you);
    let w = crate::tests::smart::walk_of(&mut g, &walk);
    let var = Variant {
        size,
        ..Variant::default()
    };
    g.spawn_zombie_as(
        0,
        w,
        var,
        false,
        Vec3::new(from[0], 0.0, from[1]),
        std::f32::consts::PI,
    )
    .expect("a zombie");
    let z = g.zombies.len() - 1;
    if smart {
        make_smart(&mut g, z);
    }
    // (what is loose about the slab and the way to it)
    let window: Vec<f32> = list("STEP_WINDOW", "-50,24,-30,48");
    for th in g.things_in(
        Vec3::new(window[0], 0.0, window[1]),
        Vec3::new(window[2], 0.0, window[3]),
    ) {
        eprintln!("SCENE loose: {:?}", th.rect);
    }
    for t in 1..=(secs / DT) as u64 {
        g.step();
        if crate::tests::smart::feet(&g).is_some_and(|p| p.distance(you) > 1.0)
            && g.players[0].mode == Mode::Walk
        {
            put(&mut g, you);
        }
        let Some(br) = g.zombies[z].brain.as_ref() else {
            eprintln!("SCENE {:.1} s: its brain is gone", t as f32 * DT);
            break;
        };
        // (`STEP_LOOK=from,to` s: what it sees ahead each 4 ticks between)
        let look: Vec<f32> = list("STEP_LOOK", "");
        if look.len() == 2 && (look[0]..look[1]).contains(&(t as f32 * DT)) && t % 4 == 0 {
            let state = State::read(&g.world, &g.zombies[z].body);
            let heading = (control::heading(&state) * Vec3::Z)
                .with_y(0.0)
                .normalize_or_zero();
            let seen = crate::stepup::look(&g.world, &state, br.wish, crate::stepup::SQUARE_FAR);
            eprintln!(
                "SCENE {:.2} s: pelvis ({:.2}, {:.2}) wish ({:.2}, {:.2}) heading.wish {:.2} sees {:?} square {:?}",
                t as f32 * DT,
                state.pos[h::PELVIS].x,
                state.pos[h::PELVIS].z,
                br.wish.x,
                br.wish.z,
                heading.dot(br.wish.with_y(0.0).normalize_or_zero()),
                seen.map(|s| (s.dist, s.up)),
                g.zombies[z].wits.mind.as_ref().and_then(|m| m.square)
            );
        }
        if t % 30 == 0 {
            let p = pelvis(&g, z);
            eprintln!(
                "SCENE {:.1} s: pelvis ({:.2}, {:.2}, {:.2}) want {:?} now {:?} code {} falls {} ups {} lay {:?} steps {} up {} fell {} stunned {} settle {} wish ({:.2}, {:.2}) grabbed {:.1} order {:?} route {:?}",
                t as f32 * DT,
                p.x,
                p.y,
                p.z,
                br.want,
                br.now,
                br.code(),
                br.falls,
                br.ups,
                br.lay,
                br.steps,
                br.stepped,
                br.step_falls,
                g.zombies[z].stunned > g.tick,
                g.zombies[z].settle,
                br.wish.x,
                br.wish.z,
                g.players[0].grabbed,
                g.zombies[z].wits.mind.as_ref().map(|m| m.order),
                g.zombies[z].wits.mind.as_ref().map(|m| m
                    .route
                    .points
                    .iter()
                    .map(|q| ((q.x * 10.0).round() / 10.0, (q.z * 10.0).round() / 10.0))
                    .collect::<Vec<_>>())
            );
        }
    }
}

// ---------------------------------------------------------------- the town's raised places (D-116)

/// Get-ups to try in the city zombie's brain in place of its own (D-116's addition, the edge
/// get-ups' morning measure): `GETUP_FRONT` (its get-up from the front, `getup_front`) and
/// `GETUP_BACK` (from the back, `getup`), each a `.gmpl` path under the repo; zombies made after
/// this get them.
pub(crate) fn try_getups(g: &mut Game) {
    for (var, k) in [("GETUP_BACK", 3), ("GETUP_FRONT", 4)] {
        let Ok(path) = std::env::var(var) else {
            continue;
        };
        let p = Policy::load(&repo_root().join(&path)).unwrap_or_else(|e| panic!("{var}: {e}"));
        let p: &'static Policy = Box::leak(Box::new(p));
        if let Some(feet) = g.kits[0].skills.feet.as_mut() {
            feet[k] = p;
        }
    }
}

/// The town `c` without its raised places (D-116): as it was made before them (the dealership's
/// parts and the race track's, after them, kept, D-128, D-129).
pub(crate) fn without_raised(mut c: city::City) -> city::City {
    let n = c.parts.len() - c.track_parts - c.last_parts;
    let dealer: Vec<city::Part> = c.parts.drain(n..).collect();
    c.parts.truncate(n - c.raised_parts);
    c.parts.extend(dealer);
    c.raised_parts = 0;
    c.raised.clear();
    c
}

use super::smart::{clear, holds, pool};

/// The smart zombies' map of the town (D-89) sees its raised places (D-116): from 4 m out before
/// each one's first face to where one stands on its top, a plan goes up it while zombies step up
/// (the map's `smart::CLIMB`) and finds no way up when nobody does (its 0.2 m step).
#[test]
fn a_climbers_plan_goes_up_the_towns_raised_places() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    clear(&mut g);
    g.step();
    let marks = g.city.raised.clone();
    assert!(!marks.is_empty());
    let mut plan = |g: &mut Game, from: Vec3, to: Vec3, climb: f32| {
        g.nav.climb = climb;
        for _ in 0..2000 {
            if let Some(r) = crate::smart::plan(
                &mut g.nav,
                &g.world,
                g.tick,
                from,
                to,
                &[],
                &[],
                None,
                12_000,
                &[],
            ) {
                return r.reached;
            }
            g.nav.work(&g.world, g.tick);
            g.tick += 1;
        }
        panic!("no plan from {from} to {to}");
    };
    let (mut up, mut not) = (Vec::new(), Vec::new());
    for m in &marks {
        let from = m.face.with_y(0.0) + m.out * 4.0;
        let to = m.stand();
        if plan(&mut g, from, to, crate::smart::CLIMB) {
            up.push(m.kind.name());
        } else {
            eprintln!(
                "STEPUP no way up {:?} at ({:.1}, {:.1})",
                m.kind, m.face.x, m.face.z
            );
        }
        if plan(&mut g, from, to, crate::smart::STEP) {
            not.push(m.kind.name());
        }
    }
    eprintln!(
        "STEPUP the town 1987's {} raised places: a climber's plan goes up {} of them; with the map's 0.2 m step, {} ({not:?})",
        marks.len(),
        up.len(),
        not.len()
    );
    assert_eq!(up.len(), marks.len(), "a way up every one");
    assert!(not.is_empty(), "none without stepping up");
}

/// A place a standing body fits (a capsule 1.8 m tall), from `at` toward `back` (a unit) by half
/// metres, at most `most` m; `at` if none.
fn fits(g: &Game, at: Vec3, back: Vec3, most: f32) -> Vec3 {
    const HEIGHT: f32 = 1.8;
    const RADIUS: f32 = 0.35;
    let capsule = Shape::new_capsule(HEIGHT / 2.0 - RADIUS, RADIUS).expect("a capsule");
    let n = (most / 0.5) as i32;
    for k in 0..=n {
        let p = at + back * (0.5 * k as f32);
        let floor = g.floor_at(p.x, p.z, 3.0);
        let q = oxijolt::CollideShape::new(
            &capsule,
            (p.with_y(floor) + Vec3::Y * (HEIGHT / 2.0 + 0.05)).into(),
            Quat::IDENTITY.into(),
        );
        if g.world
            .collide_shape(&q, &QueryFilter::new())
            .is_ok_and(|hits| hits.is_empty())
        {
            return p.with_y(floor);
        }
    }
    at
}

/// What one zombie did coming at a raised place in the town.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AtPlace {
    /// Seconds to stand on its first top (its middle 0.3 m past the face, its pelvis 0.7 m over
    /// that top), and to take hold of you on it.
    pub(crate) up: Option<f32>,
    pub(crate) took: Option<f32>,
    pub(crate) falls: u32,
    pub(crate) steps: u32,
    pub(crate) stepped: u32,
    pub(crate) step_falls: u32,
    /// The stuck rule took it (D-61).
    pub(crate) stuck_died: bool,
    /// Seconds it lay or was getting up, and watched.
    pub(crate) down: f32,
    pub(crate) secs: f32,
    /// How far from you it started (m).
    pub(crate) from: f32,
}

/// The town of `seed` quiet (the horde away, the spiders told to stand), you standing on its
/// raised place `k` (`RaisedMark::stand`), a zombie on `walk` set `out` m out before its first face
/// (`aside` m along it; moved back toward the face till a standing body fits), facing it, `secs` s,
/// with `climbers` as the world's setting, smart or not.
#[allow(clippy::too_many_arguments)]
pub(crate) fn at_a_place(
    seed: u32,
    k: usize,
    walk: &str,
    out: f32,
    aside: f32,
    secs: f32,
    climbers: f32,
    smart: bool,
) -> AtPlace {
    let mut g = Game::new(seed, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    clear(&mut g);
    try_getups(&mut g);
    // (the raised places are made at the first step)
    g.step();
    let m = g.city.raised[k].clone();
    let you = m.stand();
    put(&mut g, you);
    let along = Vec3::new(-m.out.z, 0.0, m.out.x);
    let want = m.face.with_y(0.0) + m.out * out + along * aside;
    let start = fits(&g, want, -m.out, (out - 2.0).max(0.0));
    let yaw = (-m.out.x).atan2(-m.out.z);
    let z = zombie(&mut g, start, yaw, walk);
    g.settings.set_for_test(settings::K::Climbers, climbers);
    if smart {
        make_smart(&mut g, z);
    }
    let first = m.ground + m.rises[0];
    let mut a = AtPlace {
        from: (start - you).with_y(0.0).length(),
        ..AtPlace::default()
    };
    for t in 1..=(secs / DT) as u64 {
        g.step();
        a.secs = t as f32 * DT;
        if super::smart::feet(&g).is_some_and(|p| p.distance(you) > 1.0)
            && g.players[0].mode == Mode::Walk
        {
            put(&mut g, you);
        }
        let Some(br) = g.zombies[z].brain.as_ref() else {
            a.stuck_died = true;
            break;
        };
        a.falls = br.falls;
        (a.steps, a.stepped, a.step_falls) = (br.steps, br.stepped, br.step_falls);
        if br.now != brain::Now::Skill {
            a.down += DT;
        }
        let p = pelvis(&g, z);
        if a.up.is_none() && (p - m.face).dot(-m.out) > 0.3 && p.y > first + 0.7 {
            a.up = Some(a.secs);
        }
        if holds(&g, z) {
            a.took = Some(a.secs);
            break;
        }
    }
    a
}

/// D-89's climbing measure in the town (D-116): a zombie coming at each of the town's raised places
/// you stand on, from `TOWN_CLIMB_OUT` (6) m out before it, `TOWN_CLIMB_SECS` (40) s, both walks
/// (`CLIMB_WALKS`), with every zombie stepping up and with nobody (`TOWN_CLIMB_CLIMBERS`, 2,0), in
/// the towns of `TOWN_CLIMB_SEEDS` (1987,7,2026), `TOWN_CLIMB_EACH` (2) places of each kind a town
/// (the first the generator made), `TOWN_CLIMB_ASIDES` (0) m along the face; `CLIMB_SMART=1` for
/// smart ones. Each row: runs, got up on it, took hold, falls, falls a minute, the share of the time
/// down, died stuck, step-ups (ended up, fell).
#[test]
#[ignore = "slow: TOWN_CLIMB_OUT=6 cargo test --release town_climb_measured -- --ignored --nocapture"]
fn town_climb_measured() {
    let seeds: Vec<u32> = list("TOWN_CLIMB_SEEDS", "1987,7,2026");
    let walks: Vec<String> = std::env::var("CLIMB_WALKS")
        .unwrap_or_else(|_| "walk-16_15-kerb,walk-104_02-r100-slope".into())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let out: f32 = list("TOWN_CLIMB_OUT", "6")[0];
    let secs: f32 = list("TOWN_CLIMB_SECS", "40")[0];
    let each: usize = list("TOWN_CLIMB_EACH", "2")[0];
    let climbers: Vec<f32> = list("TOWN_CLIMB_CLIMBERS", "2,0");
    let asides: Vec<f32> = list("TOWN_CLIMB_ASIDES", "0");
    let smart = std::env::var("CLIMB_SMART").is_ok_and(|v| v == "1");
    // (the places: the first `each` of every kind in each town)
    let mut places: Vec<(u32, usize, city::RaisedKind, f32)> = Vec::new();
    for &seed in &seeds {
        let c = city::generate(seed);
        let mut n: HashMap<&str, usize> = HashMap::new();
        for (k, m) in c.raised.iter().enumerate() {
            let c = n.entry(m.kind.name()).or_default();
            if *c < each {
                *c += 1;
                places.push((seed, k, m.kind, m.height()));
            }
        }
    }
    let mut jobs = Vec::new();
    for &(seed, k, kind, high) in &places {
        for w in &walks {
            for &cl in &climbers {
                for &a in &asides {
                    jobs.push((seed, k, kind, high, w.as_str(), cl, a));
                }
            }
        }
    }
    eprintln!(
        "TOWN climbing: {} places, {} runs, {out} m out, {secs} s, smart {smart}",
        places.len(),
        jobs.len()
    );
    let res = pool(&jobs, |&(seed, k, kind, high, w, cl, a)| {
        let r = at_a_place(seed, k, w, out, a, secs, cl, smart);
        eprintln!(
            "TOWNRUN: seed {seed} {} {k} ({high:.2} m) {w} climbers {cl} aside {a}: from {:.1} m, up {:?}, took hold {:?}, falls {}, down {:.1} s of {:.1}, died stuck {}, step-ups {} (up {}, fell {})",
            kind.name(),
            r.from,
            r.up,
            r.took,
            r.falls,
            r.down,
            r.secs,
            r.stuck_died,
            r.steps,
            r.stepped,
            r.step_falls
        );
        r
    });
    eprintln!(
        "TOWN: kind | walk | climbers | runs | got up | took hold | falls | falls a minute | down | died stuck | step-ups | ended up | fell stepping"
    );
    use city::RaisedKind as K;
    let seen = [
        K::Stoop,
        K::Porch,
        K::Planter,
        K::Bed,
        K::BusStop,
        K::DockSteps,
    ];
    let row = |label: &str, w: &str, cl: f32, rs: Vec<&AtPlace>| {
        if rs.is_empty() {
            return;
        }
        let secs: f32 = rs.iter().map(|r| r.secs).sum();
        let falls: u32 = rs.iter().map(|r| r.falls).sum();
        let down: f32 = rs.iter().map(|r| r.down).sum();
        eprintln!(
            "TOWN: {label} | {w} | {cl} | {} | {} | {} | {} | {:.2} | {:.0}% | {} | {} | {} | {}",
            rs.len(),
            rs.iter().filter(|r| r.up.is_some()).count(),
            rs.iter().filter(|r| r.took.is_some()).count(),
            falls,
            falls as f32 / (secs / 60.0).max(1e-3),
            100.0 * down / secs.max(1e-3),
            rs.iter().filter(|r| r.stuck_died).count(),
            rs.iter().map(|r| r.steps).sum::<u32>(),
            rs.iter().map(|r| r.stepped).sum::<u32>(),
            rs.iter().map(|r| r.step_falls).sum::<u32>(),
        );
    };
    for w in &walks {
        for &cl in &climbers {
            for &kind in &seen {
                let rs: Vec<&AtPlace> = jobs
                    .iter()
                    .zip(&res)
                    .filter(|(j, _)| j.2 == kind && j.4 == w && j.5 == cl)
                    .map(|(_, r)| r)
                    .collect();
                row(kind.name(), w, cl, rs);
            }
            let rs: Vec<&AtPlace> = jobs
                .iter()
                .zip(&res)
                .filter(|(j, _)| j.4 == w && j.5 == cl)
                .map(|(_, r)| r)
                .collect();
            row("all", w, cl, rs);
        }
    }
}

/// A zombie fallen at the foot of a face (D-108's "not yet"): on the far floor, a step
/// `STEP_FACE_H` (0.4) m high, 8 m across and 10 deep, the zombie standing `STEP_FACE_D` (0.5) m
/// before its face facing it (or its back to it, `STEP_FACE_BACK=1`), shoved at the chest
/// `STEP_SHOVE` (200) N·s in `STEP_WAYS` (eight) ways, `STEP_SECS` (30) s each: fell, up after s,
/// died stuck, how it lay. And on the open floor, for the same shoves. `GETUP_FRONT` and
/// `GETUP_BACK` try other get-ups (`try_getups`).
#[test]
#[ignore = "cargo test --release getup_at_a_face -- --ignored --nocapture"]
fn getup_at_a_face() {
    let high: f32 = list("STEP_FACE_H", "0.4")[0];
    let d: f32 = list("STEP_FACE_D", "0.5")[0];
    let shove: f32 = list("STEP_SHOVE", "200")[0];
    let secs: f32 = list("STEP_SECS", "30")[0];
    let back = std::env::var("STEP_FACE_BACK").is_ok_and(|v| v == "1");
    let ways: usize = list("STEP_WAYS", "8")[0];
    let mut jobs = Vec::new();
    for face in [true, false] {
        for k in 0..ways {
            jobs.push((face, k));
        }
    }
    let res = pool(&jobs, |&(face, k)| {
        let mut g = quiet();
        if face {
            block(
                &mut g,
                AT + Vec3::new(0.0, high / 2.0, 5.0),
                Vec3::new(4.0, high / 2.0, 5.0),
            );
        }
        put(
            &mut g,
            AT + Vec3::new(0.0, if face { high } else { 0.0 }, 40.0),
        );
        let yaw = if back { std::f32::consts::PI } else { 0.0 };
        try_getups(&mut g);
        let z = zombie(&mut g, AT + Vec3::new(0.0, 0.0, -d), yaw, "walk-16_15-kerb");
        // (it stands where it is: nobody near to walk to)
        g.settings.set_for_test(settings::K::Climbers, 0.0);
        for _ in 0..90 {
            g.step();
        }
        let a = k as f32 * std::f32::consts::TAU / ways as f32;
        let chest = g.zombies[z].body.parts[h::CHEST];
        if let Ok(mut b) = g.world.body_mut(chest) {
            let _ = b.add_impulse((Vec3::new(a.sin(), 0.1, a.cos()) * shove).into());
        }
        let (ups0, falls0) = g.zombies[z]
            .brain
            .as_ref()
            .map_or((0, 0), |b| (b.ups, b.falls));
        let mut out = (false, None, false, None);
        for t in 0..(secs / DT) as u64 {
            g.step();
            let Some(br) = g.zombies[z].brain.as_ref() else {
                out.2 = true;
                break;
            };
            out.0 |= br.falls > falls0;
            if out.3.is_none() {
                out.3 = br.lay.map(|l| l.word());
            }
            if br.ups > ups0 {
                out.1 = Some((t as f32 * DT * 10.0).round() / 10.0);
                break;
            }
        }
        out
    });
    for face in [true, false] {
        let rs: Vec<_> = jobs
            .iter()
            .zip(&res)
            .filter(|(j, _)| j.0 == face)
            .map(|(_, r)| *r)
            .collect();
        let ups: Vec<f32> = rs.iter().filter_map(|r| r.1).collect();
        eprintln!(
            "GETUP {} {}: fell {} of {}, up in {} (mean {:.1} s), died stuck {}; (fell, up after s, died, lay) {rs:?}",
            if face {
                "at the foot of a"
            } else {
                "on the open floor, no"
            },
            if face {
                format!("{high:.2} m face {d:.1} m ahead")
            } else {
                "face".into()
            },
            rs.iter().filter(|r| r.0).count(),
            rs.len(),
            ups.len(),
            ups.iter().sum::<f32>() / ups.len().max(1) as f32,
            rs.iter().filter(|r| r.2).count(),
        );
    }
}

/// A zombie walking at a sharp step with nobody stepping up (D-89's step, `TRACE_H` 0.45 m, the
/// player 5.5 m up on it, the zombie 6 m before it `TRACE_ASIDE` across, on `TRACE_WALK`), traced
/// every half second for `TRACE_SECS` (40): its brain's state, how it lay, its pelvis and head
/// (across, up, along from the face), its chest's uprightness, its feet's and forearms' heights
/// and places along.
#[test]
#[ignore = "a trace: cargo test --release getup_trace -- --ignored --nocapture"]
fn getup_trace() {
    let high: f32 = list("TRACE_H", "0.45")[0];
    let aside: f32 = list("TRACE_ASIDE", "0")[0];
    let secs: f32 = list("TRACE_SECS", "40")[0];
    let climbers: f32 = list("TRACE_CLIMBERS", "0")[0];
    let walk = std::env::var("TRACE_WALK").unwrap_or_else(|_| "walk-16_15-kerb".into());
    let mut g = quiet();
    block(
        &mut g,
        AT + Vec3::new(0.0, high / 2.0, 5.0),
        Vec3::new(4.0, high / 2.0, 5.0),
    );
    let you = AT + Vec3::Z * 5.5;
    put(&mut g, you);
    try_getups(&mut g);
    let z = zombie(&mut g, AT + Vec3::new(aside, 0.0, -6.0), 0.0, &walk);
    g.settings.set_for_test(settings::K::Climbers, climbers);
    let mut was = (brain::Now::Skill, 0u32, 0u32);
    for t in 1..=(secs / DT) as u64 {
        g.step();
        if super::smart::feet(&g).is_some_and(|p| p.distance(you) > 1.0)
            && g.players[0].mode == Mode::Walk
        {
            put(&mut g, you);
        }
        let Some(br) = g.zombies[z].brain.as_ref() else {
            eprintln!("TRACE {:.1} s: gone (the stuck rule)", t as f32 * DT);
            break;
        };
        let s = State::read(&g.world, &g.zombies[z].body);
        let rel = |p: Vec3| ((p.x - AT.x) * 100.0).round() / 100.0;
        let now = (br.now, br.falls, br.ups);
        if t % 30 == 0 || now != was {
            let p = s.pos[h::PELVIS];
            let hd = s.pos[h::HEAD];
            eprintln!(
                "TRACE {:.1} s: {:?} lay {:?} falls {} ups {}; pelvis ({}, {:.2}, {:.2}) head ({}, {:.2}, {:.2}) upright {:.2}; feet up {:.2} {:.2}, feet along {:.2} {:.2}; forearms ({:.2}, {:.2}) ({:.2}, {:.2})",
                t as f32 * DT,
                br.now,
                br.lay.map(|l| l.word()),
                br.falls,
                br.ups,
                rel(p),
                p.y,
                p.z - AT.z,
                rel(hd),
                hd.y,
                hd.z - AT.z,
                s.upright(),
                s.pos[h::FOOT_L].y,
                s.pos[h::FOOT_R].y,
                s.pos[h::FOOT_L].z - AT.z,
                s.pos[h::FOOT_R].z - AT.z,
                s.pos[h::FOREARM_L].y,
                s.pos[h::FOREARM_L].z - AT.z,
                s.pos[h::FOREARM_R].y,
                s.pos[h::FOREARM_R].z - AT.z,
            );
            was = now;
        }
        if holds(&g, z) {
            eprintln!("TRACE {:.1} s: took hold", t as f32 * DT);
            break;
        }
    }
}

/// A smart zombie reaches from a step's foot for someone standing on its top within reach of it,
/// rather than stepping up (D-116's addition): on the far floor, a 0.4 m step 8 m across, you on
/// it 0.5 m in from its face, a smart city zombie on the 16_15 walk 6 m before it, 15 s. With the
/// rule it begins no step-up; with it off (`Tune::reach`), it steps up as D-108 had it; a dumb one
/// steps up either way.
#[test]
fn a_smart_zombie_reaches_from_the_foot() {
    let run = |smart: bool, reach: bool| {
        let mut g = quiet();
        block(
            &mut g,
            AT + Vec3::new(0.0, 0.2, 5.0),
            Vec3::new(4.0, 0.2, 5.0),
        );
        let you = AT + Vec3::Z * 0.5;
        put(&mut g, you);
        let z = zombie(
            &mut g,
            AT + Vec3::new(0.0, 0.0, -6.0),
            0.0,
            "walk-16_15-kerb",
        );
        g.settings.set_for_test(settings::K::Climbers, 2.0);
        if smart {
            make_smart(&mut g, z);
        }
        g.smart_tune.reach = reach;
        let mut took = None;
        for t in 1..=(15.0 / DT) as u64 {
            g.step();
            if super::smart::feet(&g).is_some_and(|p| p.distance(you) > 1.0)
                && g.players[0].mode == Mode::Walk
            {
                put(&mut g, you);
            }
            if g.zombies[z].brain.is_none() {
                break;
            }
            if holds(&g, z) {
                took = Some(t as f32 * DT);
                break;
            }
        }
        let steps = g.zombies[z].brain.as_ref().map_or(0, |b| b.steps);
        (steps, took)
    };
    let (smart_reach, smart_climb, dumb) = (run(true, true), run(true, false), run(false, true));
    eprintln!(
        "STEPUP you 0.5 m onto a 0.4 m step, (step-ups begun, took hold at s): smart, reaching {smart_reach:?}; smart, the rule off {smart_climb:?}; dumb {dumb:?}"
    );
    assert_eq!(smart_reach.0, 0, "a smart one reaches, it does not step up");
    assert!(smart_climb.0 >= 1, "with the rule off it steps up");
    assert!(dumb.0 >= 1, "a dumb one steps up regardless");
}
