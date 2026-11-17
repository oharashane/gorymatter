//! Gentle hills (D-186, a proof of concept): the town on its hills holds together and what moves in
//! it keeps going.
//!
//!     cargo test -p play --release hills_ -- --test-threads=3 --nocapture

use super::*;

/// A game on the hills of the town of `seed` (as `layout`), stepped once: a metre high
/// (`hills::ON`, D-186's addition).
fn hilly(seed: u32, layout: city::layouts::Layout) -> Game {
    let city = city::generate_town(seed, layout, city::hills::ON);
    let mut g = Game::with_city(seed, &repo_root(), city).expect("a game");
    g.step();
    g
}

/// D-186: everything stands on the hills as it stood on the level. In each layout (seed 1987, and the
/// grid of seed 7), on a grid every 3 m over the town, outside the buildings: the floor a ray down
/// meets, over the hills' ground there, against the level town's floor at the same place (within
/// 5 cm at all but a few: a thing set down whole on a slope stands a little off it at one side, and
/// the garage, which wants level ground, may stand elsewhere). And
/// every building's lowest box reaches down to the ground under its footprint (nothing hangs over a
/// gap); how far its floor stands over or under the ground at its walls (the step at a door).
#[test]
fn hills_the_town_stands_on_its_ground() {
    use city::layouts::Layout;
    for (seed, layout) in [
        (1987u32, Layout::Grid),
        (7, Layout::Grid),
        (1987, Layout::Avenue),
        (1987, Layout::Crescent),
        (1987, Layout::OldTown),
    ] {
        let level = {
            let city = city::generate_town(seed, layout, 0.0);
            let mut g = Game::with_city(seed, &repo_root(), city).expect("a game");
            g.step();
            g
        };
        let g = hilly(seed, layout);
        let hills = g.city.hills.clone().expect("hills");
        // (outside the buildings, and the rooms and the steps before their doors, D-186's addition)
        let inside = |x: f32, z: f32, pad: f32| {
            g.city
                .foot
                .iter()
                .any(|f| x > f[0] - pad && x < f[2] + pad && z > f[1] - pad && z < f[3] + pad)
                || g.city.rooms.iter().any(|r| {
                    let f = r.rect;
                    let pad = pad + 2.0;
                    x > f[0] - pad && x < f[2] + pad && z > f[1] - pad && z < f[3] + pad
                })
        };
        let (mut n, mut close, mut worst) = (0, 0, (0.0f32, 0.0f32, 0.0f32));
        // (off the half-metre lines the town is laid out on, so no point falls on an edge)
        let mut x = -125.63f32;
        while x <= 126.0 {
            let mut z = -125.63f32;
            while z <= 126.0 {
                let was = level.floor_at(x, z, 4.0);
                if was <= 0.5 && !inside(x, z, 0.5) {
                    let now = g.floor_at(x, z, 4.0) - hills.height(x, z);
                    let off = (now - was).abs();
                    n += 1;
                    if off < 0.05 {
                        close += 1;
                    } else if off > worst.0 {
                        worst = (off, x, z);
                    }
                }
                z += 3.0;
            }
            x += 3.0;
        }
        // the buildings' feet
        let (mut hanging, mut steps) = (0, Vec::new());
        for f in &g.city.foot {
            let (lo, _) = hills.range(*f);
            let lowest = g
                .city
                .parts
                .iter()
                .filter_map(|p| match p {
                    city::Part::Box { b, .. }
                        if b[0] >= f[0] - 0.05
                            && b[3] <= f[2] + 0.05
                            && b[2] >= f[1] - 0.05
                            && b[5] <= f[3] + 0.05 =>
                    {
                        Some(b[1])
                    }
                    _ => None,
                })
                .fold(f32::MAX, f32::min);
            if lowest < f32::MAX && lowest > lo + 0.05 {
                hanging += 1;
            }
            let set = hills.height((f[0] + f[2]) / 2.0, (f[1] + f[3]) / 2.0);
            let mut most = 0.0f32;
            for k in 0..=8 {
                let t = k as f32 / 8.0;
                for (px, pz) in [
                    (f[0] + (f[2] - f[0]) * t, f[1]),
                    (f[0] + (f[2] - f[0]) * t, f[3]),
                    (f[0], f[1] + (f[3] - f[1]) * t),
                    (f[2], f[1] + (f[3] - f[1]) * t),
                ] {
                    most = most.max((hills.height(px, pz) - set).abs());
                }
            }
            steps.push(most);
        }
        steps.sort_by(f32::total_cmp);
        let mid = steps.get(steps.len() / 2).copied().unwrap_or(0.0);
        let top = steps.last().copied().unwrap_or(0.0);
        println!(
            "HILLS seed {seed} {layout:?}: the town's file {:.0} kB on the level, {:.0} kB on the hills",
            level.city_json.len() as f64 / 1000.0,
            g.city_json.len() as f64 / 1000.0
        );
        println!(
            "HILLS seed {seed} {layout:?}: {close} of {n} points on the ground within 5 cm of the level town's (the worst {:.2} m at ({:.0}, {:.0})); {} buildings, {hanging} over a gap; the ground at a building's walls from its floor: half within {mid:.2} m, the most {top:.2} m",
            worst.0,
            worst.1,
            worst.2,
            g.city.foot.len()
        );
        assert!(
            close as f32 >= 0.97 * n as f32,
            "seed {seed} {layout:?}: {close} of {n} within 5 cm"
        );
        assert_eq!(hanging, 0, "seed {seed} {layout:?}: buildings over a gap");
    }
}

/// D-186: a plot's buildings stand whole on the hills: in each layout (seed 1987), every plot made
/// with a day's seed, on the level and on the hills; each standing box (a building's walls, floors,
/// roof; not a thing, not a flat laid over the ground) inside one of the plot's footprints went up
/// or down by as much as every other in it (a building set down whole, not box by box). A turned
/// plot's footprints are known only as the boxes round them, which may take in a wall or a sign of
/// the plot's that is no building's: all but a few.
#[test]
fn hills_a_plots_buildings_stand_whole() {
    use city::layouts::Layout;
    for layout in [
        Layout::Grid,
        Layout::Avenue,
        Layout::Crescent,
        Layout::OldTown,
    ] {
        let level = city::generate_town(1987, layout, 0.0);
        let hilly = city::generate_town(1987, layout, city::hills::ON);
        let plots = city::daily::plot_list(&level);
        let (mut feet, mut whole, mut worst) = (0, 0, 0.0f32);
        for k in 0..plots.len() {
            let seed = city::daily::Plan::seed_for(1987, 1, k);
            let a = city::daily::plot_town(&level, k, seed);
            let b = city::daily::plot_town(&hilly, k, seed);
            assert_eq!(a.parts.len(), b.parts.len());
            let centre = |p: &city::Part| match p {
                city::Part::Box { b, .. } => Some((
                    Vec3::new((b[0] + b[3]) / 2.0, b[4], (b[2] + b[5]) / 2.0),
                    b[4] - b[1] > 0.35,
                )),
                // (its top: a box's footing reaching down to the ground moves its middle, not its
                // top)
                city::Part::Rbox { c, h, q, .. } => {
                    let r = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
                    let up = (r * Vec3::X).y.abs() * h[0]
                        + (r * Vec3::Y).y.abs() * h[1]
                        + (r * Vec3::Z).y.abs() * h[2];
                    Some((
                        Vec3::new(c[0], c[1] + up, c[2]),
                        h[0].min(h[1]).min(h[2]) > 0.15,
                    ))
                }
                _ => None,
            };
            // (a turned plot's footprints are the boxes round them, and may overlap: a part in
            // two is left out)
            let within = |f: &[f32; 4], p: Vec3| {
                p.x > f[0] + 0.3 && p.x < f[2] - 0.3 && p.z > f[1] + 0.3 && p.z < f[3] - 0.3
            };
            for f in &a.foot {
                let mut ups = Vec::new();
                for (p, q) in a.parts.iter().zip(&b.parts) {
                    let (Some((pa, standing)), Some((pb, _))) = (centre(p), centre(q)) else {
                        continue;
                    };
                    if standing
                        && within(f, pa)
                        && a.foot.iter().filter(|g| within(g, pa)).count() == 1
                    {
                        ups.push(pb.y - pa.y);
                    }
                }
                if ups.len() < 2 {
                    continue;
                }
                feet += 1;
                let spread = ups.iter().cloned().fold(f32::MIN, f32::max)
                    - ups.iter().cloned().fold(f32::MAX, f32::min);
                worst = worst.max(spread);
                if spread < 0.01 {
                    whole += 1;
                }
            }
        }
        println!(
            "HILLS {layout:?}: {} plots; {whole} of {feet} footprints with their standing boxes all set down at one height (the most apart {worst:.3} m)",
            plots.len()
        );
        assert!(
            // (a turned plot's footprint, the box round it, may take in a part of the plot's that
            // is no building's: all but a few)
            whole as f32 >= 0.85 * feet as f32,
            "{layout:?}: {whole} of {feet}"
        );
    }
}

/// The drawn floor at `p` (x, z) nearest the height `near`, within a metre of it: an upward flat in
/// a floor's colour (a shop's tiles, the corner building's lino, the court house's terrazzo) among
/// `parts`, or a surface of one (a floor laid over the ground, or one drawn with its steps).
fn drawn_floor(parts: &[&[city::Part]], p: Vec3, near: f32) -> Option<f32> {
    const FLOORS: [&str; 5] = ["tile", "shopfloor", "lino", "terrazzo", "marble"];
    let mut best: Option<f32> = None;
    let mut take = |y: f32| {
        if (y - near).abs() < 1.0 && best.is_none_or(|b| (y - near).abs() < (b - near).abs()) {
            best = Some(y);
        }
    };
    for list in parts {
        for part in list.iter() {
            match part {
                city::Part::Quad { p0, u, v, n, s, .. }
                    if n[1] > 0.99 && FLOORS.contains(&s.as_str()) =>
                {
                    let (o, u, v) = (Vec3::from(*p0), Vec3::from(*u), Vec3::from(*v));
                    let det = u.x * v.z - u.z * v.x;
                    if det.abs() < 1e-6 {
                        continue;
                    }
                    let (dx, dz) = (p.x - o.x, p.z - o.z);
                    let a = (dx * v.z - dz * v.x) / det;
                    let b = (u.x * dz - u.z * dx) / det;
                    if (0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b) {
                        take(o.y + u.y * a + v.y * b);
                    }
                }
                city::Part::Surface { v, t, s, .. } if FLOORS.contains(&s.as_str()) => {
                    for tri in t {
                        let [a, b, c] = tri.map(|i| Vec3::from(v[i as usize]));
                        // (only what faces up: a step's riser and sides are not a floor)
                        if (b - a).cross(c - a).normalize_or_zero().y < 0.99 {
                            continue;
                        }
                        let det = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
                        if det.abs() < 1e-9 {
                            continue;
                        }
                        let l1 = ((p.x - a.x) * (c.z - a.z) - (c.x - a.x) * (p.z - a.z)) / det;
                        let l2 = ((b.x - a.x) * (p.z - a.z) - (p.x - a.x) * (b.z - a.z)) / det;
                        if l1 >= -1e-4 && l2 >= -1e-4 && l1 + l2 <= 1.0 + 1e-4 {
                            take(a.y + (b.y - a.y) * l1 + (c.y - a.y) * l2);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    best
}

/// D-186's addition (the owner, 2026-11-16: doors "need to meet street, so either level or create
/// foot steps/porches"): at every door of every room in the hills' reach (the shops, the corner
/// building, the burger place, the court house, a layout's plots' shops), on the town of each of
/// seeds 1987 and 7 in each of the four layouts, at `hills::ON` (1 m; `PLAY_HILLS=m` another
/// height): the doorway's floor as drawn just inside it over the street just outside it (past any
/// steps built), the largest riser walking in from 1.2 m out past the steps to a metre inside (the
/// floor walked on, a ray down every 5 cm), and just inside the door how far the floor walked on
/// stands from the floor drawn. With the doors on, every riser walked over is at most 0.2 m, every
/// door with no steps is within 5 cm of its street, and inside, the floor walked on is the floor
/// drawn. `PLAY_HILLS_DOORS=0` measures the town as D-186 laid it; `DOORS_LEVEL=1` the level town.
///
///     cargo test -p play --release hills_doors -- --ignored --nocapture --test-threads=1
#[test]
#[ignore]
fn hills_doors_meet_the_street() {
    use city::layouts::Layout;
    let high = std::env::var("PLAY_HILLS")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or(city::hills::ON);
    let high = if std::env::var("DOORS_LEVEL").is_ok_and(|v| v == "1") {
        0.0
    } else {
        high
    };
    let towns: Vec<(u32, Layout)> = match std::env::var("DOORS_TOWNS") {
        Ok(v) if v == "quick" => vec![(1987, Layout::Grid)],
        // (`seed:layout,...`: grid, avenue, crescent, old)
        Ok(v) if v.contains(':') => v
            .split(',')
            .filter_map(|t| {
                let (a, b) = t.split_once(':')?;
                let l = match b.trim() {
                    "avenue" => Layout::Avenue,
                    "crescent" => Layout::Crescent,
                    "old" => Layout::OldTown,
                    _ => Layout::Grid,
                };
                Some((a.trim().parse().ok()?, l))
            })
            .collect(),
        _ => [1987u32, 7]
            .iter()
            .flat_map(|&s| {
                [
                    Layout::Grid,
                    Layout::Avenue,
                    Layout::Crescent,
                    Layout::OldTown,
                ]
                .map(|l| (s, l))
            })
            .collect(),
    };
    for (seed, layout) in towns {
        let city = city::generate_town(seed, layout, high);
        let mut g = Game::with_city(seed, &repo_root(), city).expect("a game");
        g.step();
        if layout != Layout::Grid {
            g.town_begin(Some(0), None);
        }
        let doors_on = g.city.hills.as_ref().is_some_and(|h| h.doors);
        // every room: the town's, and each plot's as made today (a layout's)
        let mut rooms: Vec<city::hills::Room> = g.city.rooms.clone();
        if layout != Layout::Grid {
            for k in 0..g.plots().len() {
                let seed_k = city::daily::Plan::seed_for(seed, 0, k);
                rooms.extend(city::daily::plot_town(&g.city, k, seed_k).rooms);
            }
        }
        let mut parts: Vec<&[city::Part]> = vec![&g.city.parts];
        for f in &g.city.plots {
            parts.push(&f.parts);
        }
        let reach = city::hills::REACH;
        let (mut gaps, mut risers, mut inside) = (Vec::new(), Vec::new(), Vec::new());
        let (mut level, mut stepped, mut undrawn, mut step_rises) = (0, 0, 0, Vec::new());
        let mut worst = (0.0f32, Vec3::ZERO);
        for room in &rooms {
            for d in &room.doors {
                if d.at.x.abs() >= reach || d.at.z.abs() >= reach {
                    continue;
                }
                let deep = if d.steps.is_empty() {
                    0.0
                } else {
                    0.6 + (d.steps.len() - 1) as f32 * 0.32
                };
                let foot = d.at.with_y(0.0);
                let street = foot + d.out * (d.reach + deep + 0.3);
                let walk_street = g.floor_at(street.x, street.z, 1.5);
                let p_in = foot - d.out * 0.5;
                let walk_in = g.floor_at(p_in.x, p_in.z, 1.5);
                let Some(drawn) = drawn_floor(&parts, p_in, walk_in) else {
                    println!(
                        "DOOR at ({:.1}, {:.1}) out ({:.2}, {:.2}): no floor drawn within a metre of the floor walked on just inside ({:.2} m; from 3 m up {:.2} m); its room set {:?} up, {:?} in its frame {:?}",
                        d.at.x,
                        d.at.z,
                        d.out.x,
                        d.out.z,
                        walk_in,
                        g.floor_at(p_in.x, p_in.z, 3.0),
                        room.up,
                        room.rect,
                        room.frame
                    );
                    for list in &parts {
                        for part in list.iter() {
                            if let city::Part::Quad { p0, u, v, s, .. } = part {
                                let m = Vec3::from(*p0) + (Vec3::from(*u) + Vec3::from(*v)) * 0.5;
                                if m.with_y(0.0).distance(p_in.with_y(0.0)) < 6.0
                                    && ["tile", "shopfloor"].contains(&s.as_str())
                                {
                                    println!(
                                        "DOOR   a {s} flat about ({:.1}, {:.2}, {:.1}), {:.1} by {:.1} m",
                                        m.x,
                                        m.y,
                                        m.z,
                                        Vec3::from(*u).length(),
                                        Vec3::from(*v).length()
                                    );
                                }
                            }
                            if let city::Part::Surface { v, s, .. } = part
                                && ["tile", "shopfloor"].contains(&s.as_str())
                                && v.iter().any(|q| {
                                    Vec3::new(q[0], 0.0, q[2]).distance(p_in.with_y(0.0)) < 4.0
                                })
                            {
                                println!("DOOR   a {s} surface of {} points", v.len());
                            }
                        }
                    }
                    continue;
                };
                // (over the doorway's own height on the level: the court house's up its steps)
                let own = d.at.y - city::KERB_HEIGHT;
                gaps.push(drawn - 0.022 - walk_street - own);
                inside.push((drawn - 0.022 - walk_in).abs());
                // walking in
                let (from, to) = (d.reach + deep + 1.2, -1.0f32);
                let n = ((from - to) / 0.05).round() as usize;
                let mut last: Option<f32> = None;
                let mut rise = 0.0f32;
                // (a little off the half-centimetre lines the town is built on: a ray straight
                // down a seam between two boxes, the court house's steps', meets neither)
                for k in 0..=n {
                    let o = from - (from - to) * k as f32 / n as f32 + 0.013;
                    let p = foot + d.out * o + d.along() * 0.011;
                    let y = g.floor_at(p.x, p.z, 1.5);
                    if let Some(l) = last {
                        if y - l > 0.21 && std::env::var("DOORS_DUMP").is_ok_and(|v| v == "1") {
                            println!(
                                "DOOR RISE at ({:.2}, {:.2}): {l:.3} to {y:.3}, the ground {:.3}",
                                p.x,
                                p.z,
                                g.ground_at(p.x, p.z)
                            );
                        }
                        rise = rise.max(y - l);
                    }
                    last = Some(y);
                }
                risers.push(rise);
                if std::env::var("DOORS_DUMP").is_ok_and(|v| v == "1") {
                    println!(
                        "DOOR at ({:.1}, {:.1}) out ({:.0}, {:.0}) wide {:.1}: the floor over the street {:.3} m, steps {:?}, the largest riser walking in {:.3} m, inside off {:.3} m",
                        d.at.x,
                        d.at.z,
                        d.out.x,
                        d.out.z,
                        d.wide,
                        drawn - 0.022 - walk_street - own,
                        d.steps,
                        rise,
                        (drawn - 0.022 - walk_in).abs()
                    );
                }
                if rise > worst.0 {
                    worst = (rise, d.at);
                }
                if d.steps.is_empty() {
                    level += 1;
                } else {
                    stepped += 1;
                    step_rises.extend(d.steps.iter().copied());
                    if !d.drawn {
                        undrawn += 1;
                    }
                }
            }
        }
        let stats = |v: &mut Vec<f32>| {
            v.sort_by(f32::total_cmp);
            let mid = v.get(v.len() / 2).copied().unwrap_or(0.0);
            let lo = v.first().copied().unwrap_or(0.0);
            let hi = v.last().copied().unwrap_or(0.0);
            (lo, mid, hi)
        };
        let (glo, gmid, ghi) = stats(&mut gaps);
        let (_, rmid, rhi) = stats(&mut risers);
        let (_, imid, ihi) = stats(&mut inside);
        let (slo, _, shi) = stats(&mut step_rises);
        let mode = if high == 0.0 {
            "level".to_string()
        } else if doors_on {
            format!("{high} m hills, doors")
        } else {
            format!("{high} m hills as D-186 laid them")
        };
        println!(
            "DOORS seed {seed} {layout:?} ({mode}): {} doors in the hills' reach; the doorway's floor over the street outside: from {glo:.2} to {ghi:.2} m, half within {gmid:.2}; level with it (5 cm) {level}, steps before {stepped} ({} risers, {slo:.2} to {shi:.2} m, {undrawn} not drawn); the largest riser walking in: half within {rmid:.2} m, the most {rhi:.2} m (at {:.1}, {:.1}); just inside, the floor walked on off the floor drawn: half within {imid:.3} m, the most {ihi:.3} m",
            gaps.len(),
            step_rises.len(),
            worst.1.x,
            worst.1.z,
        );
        if doors_on && high > 0.0 {
            assert!(
                rhi <= 0.205,
                "seed {seed} {layout:?}: a riser of {rhi:.3} m"
            );
            assert!(ihi <= 0.03, "seed {seed} {layout:?}: inside {ihi:.3} m off");
            assert_eq!(undrawn, 0, "seed {seed} {layout:?}: steps not drawn");
        }
    }
}

/// D-186's finding, traced (its addition): idle zombies far from the player, asleep in Jolt, woken
/// by a touch on hills (55 in a minute against none on the level). The far ones' sleep test's
/// town (seed 1987, one player at the start, the horde), a minute: each time a part of a sleeping
/// zombie is found awake in Jolt, what it touches (every body within 5 cm of the part: whose, its
/// layer, awake or not, moving or static) and how it moves.
///
///     PLAY_HILLS=1 cargo test -p play --release hills_wake_probe -- --ignored --nocapture
#[test]
#[ignore]
fn hills_wake_probe() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let secs: f32 = crate::tests::smart::list("WAKE_SECS", "60")[0];
    let mut told = 0;
    let mut asleep_before: Vec<bool> = vec![false; g.zombies.len()];
    for t in 0..(secs / DT) as usize {
        // (who is asleep before this step, and which of their parts wake in it)
        for (z, a) in asleep_before.iter_mut().enumerate() {
            *a = g.zombies.get(z).is_some_and(|zz| zz.nap.asleep);
        }
        g.step();
        for z in 0..g.zombies.len().min(asleep_before.len()) {
            if !asleep_before[z] {
                continue;
            }
            let parts = g.zombies[z].body.parts.clone();
            let awake: Vec<usize> = (0..parts.len())
                .filter(|&k| g.world.body(parts[k]).is_ok_and(|b| b.is_active()))
                .collect();
            if awake.is_empty() || told >= 40 {
                continue;
            }
            told += 1;
            for &k in awake.iter().take(3) {
                let b = parts[k];
                let (p, v) = {
                    let body = g.world.body(b).unwrap();
                    (
                        Vec3::from(body.position()),
                        Vec3::from(body.linear_velocity()),
                    )
                };
                let probe = Shape::new_sphere(0.35).unwrap();
                let q = oxijolt::CollideShape::new(&probe, v3(p), Quat::IDENTITY.into());
                let hits = g
                    .world
                    .collide_shape(&q, &QueryFilter::new())
                    .unwrap_or_default();
                let mut seen: Vec<String> = Vec::new();
                for hit in hits {
                    if parts.contains(&hit.body) {
                        continue;
                    }
                    let Ok(hb) = g.world.body(hit.body) else {
                        continue;
                    };
                    let whose = if let Some(o) = g
                        .zombies
                        .iter()
                        .position(|zz| zz.body.parts.contains(&hit.body))
                    {
                        format!("zombie {o}")
                    } else if g.vehs.iter().any(|v| {
                        v.built.chassis == hit.body
                            || v.built.panels.iter().any(|p| p.body == hit.body)
                    }) {
                        "a vehicle".to_string()
                    } else if hit.body == g.ground {
                        "the ground".to_string()
                    } else {
                        format!("body {:?}", hit.body)
                    };
                    let s = format!(
                        "{whose} layer {:?} {:?} active {} depth {:.3}",
                        hit.object_layer,
                        hb.motion_type(),
                        hb.is_active(),
                        hit.penetration_depth
                    );
                    if !seen.contains(&s) {
                        seen.push(s);
                    }
                }
                println!(
                    "WAKE t={:.2} zombie {z} part {k} awake ({} of {} parts) at ({:.2}, {:.2}, {:.2}) over the ground {:.3}, moving {:.3} m/s; touching: {seen:?}",
                    t as f32 * DT,
                    awake.len(),
                    parts.len(),
                    p.x,
                    p.y,
                    p.z,
                    p.y - g.ground_at(p.x, p.z),
                    v.length()
                );
            }
        }
    }
    println!("WAKE the zombies' sleep {:?}", g.naps);
}

/// A probe (D-186's addition): what stands at the court house's steps on hills (seed `PROBE_SEED`,
/// 7 unless given): the rooms near it and every box of the town's under 2 m there.
///
///     cargo test -p play --release hills_steps_probe -- --ignored --nocapture
#[test]
#[ignore]
fn hills_steps_probe() {
    let seed: u32 = crate::tests::smart::list("PROBE_SEED", "7")[0];
    let c = city::generate_town(seed, city::layouts::Layout::Grid, city::hills::ON);
    for r in &c.rooms {
        if r.rect[0] < -50.0 && r.rect[2] > -70.0 && r.rect[1] < 0.0 && r.rect[3] > -30.0 {
            println!(
                "ROOM {:?} floor {} up {:?} doors {}",
                r.rect,
                r.floor,
                r.up,
                r.doors.len()
            );
        }
    }
    for (i, p) in c.parts.iter().enumerate() {
        if let city::Part::Box { b, s, .. } = p
            && b[3] > -62.0
            && b[0] < -56.0
            && b[5] > -11.0
            && b[2] < -8.0
            && b[1] < 3.0
        {
            println!("BOX {i} {s} {:?}", b);
        }
        if let city::Part::Surface { v, s, .. } = p
            && v.iter()
                .any(|q| q[0] > -62.0 && q[0] < -56.0 && q[2] > -11.0 && q[2] < -8.0 && q[1] < 3.0)
            && v.len() < 400
        {
            println!("SURFACE {i} {s} {} points", v.len());
        }
    }
    if let Some(h) = &c.hills {
        println!(
            "GROUND at the foot {:.3}, at the hall's back {:.3}",
            h.height(-58.0, -9.7),
            h.height(-99.0, -15.0)
        );
    }
}

/// A probe (D-186's addition): the floor walked on along a line in the game on hills (seed
/// `PROBE_SEED`, `PROBE_LAYOUT` grid/avenue/crescent/old, from `PROBE_FROM=x,z` to `PROBE_TO=x,z`),
/// every 0.1 m, and the static bodies a ray down meets there.
///
///     cargo test -p play --release hills_line_probe -- --ignored --nocapture
#[test]
#[ignore]
fn hills_line_probe() {
    use city::layouts::Layout;
    let seed: u32 = crate::tests::smart::list("PROBE_SEED", "7")[0];
    let layout = match std::env::var("PROBE_LAYOUT").unwrap_or_default().as_str() {
        "avenue" => Layout::Avenue,
        "crescent" => Layout::Crescent,
        "old" => Layout::OldTown,
        _ => Layout::Grid,
    };
    let from: Vec<f32> = crate::tests::smart::list("PROBE_FROM", "-56,-9.7");
    let to: Vec<f32> = crate::tests::smart::list("PROBE_TO", "-68,-9.7");
    let c = city::generate_town(seed, layout, city::hills::ON);
    let mut g = Game::with_city(seed, &repo_root(), c).expect("a game");
    g.step();
    if layout != Layout::Grid {
        g.town_begin(Some(0), None);
    }
    let (a, b) = (
        Vec3::new(from[0], 0.0, from[1]),
        Vec3::new(to[0], 0.0, to[1]),
    );
    let n = (a.distance(b) / 0.1).ceil() as usize;
    let mut last = None;
    for k in 0..=n {
        let p = a + (b - a) * (k as f32 / n as f32);
        let y = g.floor_at(p.x, p.z, 1.5);
        let ray = oxijolt::RayCast::new(
            RVec3::new(p.x, y + 0.05, p.z),
            oxijolt::Vec3::new(0.0, -0.2, 0.0),
        );
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        let hit = g
            .world
            .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
            .ok()
            .flatten()
            .map(|h| format!("{:?}", h.body));
        let jump = last.map_or(0.0, |l: f32| y - l);
        last = Some(y);
        println!(
            "LINE ({:.2}, {:.2}): the floor {:.3} (ground {:.3}){} on {:?}",
            p.x,
            p.z,
            y,
            g.ground_at(p.x, p.z),
            if jump.abs() > 0.1 {
                format!(", a step of {jump:.3}")
            } else {
                String::new()
            },
            hit
        );
    }
}
