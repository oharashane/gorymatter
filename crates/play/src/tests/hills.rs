//! Gentle hills (D-186, a proof of concept): the town on its hills holds together and what moves in
//! it keeps going.
//!
//!     cargo test -p play --release hills_ -- --test-threads=3 --nocapture

use super::*;

/// A game on the hills of the town of `seed` (as `layout`), stepped once.
fn hilly(seed: u32, layout: city::layouts::Layout) -> Game {
    let city = city::generate_town(seed, layout, true);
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
            let city = city::generate_town(seed, layout, false);
            let mut g = Game::with_city(seed, &repo_root(), city).expect("a game");
            g.step();
            g
        };
        let g = hilly(seed, layout);
        let hills = g.city.hills.clone().expect("hills");
        let inside = |x: f32, z: f32, pad: f32| {
            g.city
                .foot
                .iter()
                .any(|f| x > f[0] - pad && x < f[2] + pad && z > f[1] - pad && z < f[3] + pad)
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
        let level = city::generate_town(1987, layout, false);
        let hilly = city::generate_town(1987, layout, true);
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
