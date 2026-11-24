//! The layouts' streets (D-180): the drivers' roads reach every kerb, home, cab rank, manhole and
//! place as the town's shapes stand, on the road and off the sidewalks, in the grid and in each
//! layout; a street that runs into a block, or anything solid left standing in a lane, fails here.
//!
//!     cargo test -p play --release streets -- --test-threads=3

use super::*;
use crate::autodrive::Roads;
use crate::city::{HomeKind, streets as st};

/// How far a point is from the nearest of the town's blocks' outlines (m; negative inside one).
fn from_blocks(c: &city::City, p: Vec3) -> f32 {
    from_polys(&c.outlines(), p)
}

/// How far a point is from the nearest of `polys` (m; negative inside one).
fn from_polys(polys: &[Vec<[f32; 2]>], p: Vec3) -> f32 {
    let q = [p.x, p.z];
    let mut best = f32::MAX;
    for poly in polys {
        let n = poly.len();
        let mut d = f32::MAX;
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [q[0] - a[0], q[1] - a[1]]);
            let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9))
                .clamp(0.0, 1.0);
            let (dx, dz) = (q[0] - (a[0] + ab[0] * t), q[1] - (a[1] + ab[1] * t));
            d = d.min(dx.hypot(dz));
        }
        let d = if st::in_poly(poly, q) { -d } else { d };
        best = best.min(d);
    }
    best
}

/// Whether every node of `r` is reached from node 0 along its edges.
fn connected(r: &Roads) -> bool {
    let mut seen = vec![false; r.nodes.len()];
    let mut todo = vec![0usize];
    seen[0] = true;
    while let Some(k) = todo.pop() {
        for &[a, b] in &r.edges {
            for (x, y) in [(a, b), (b, a)] {
                if x == k && !seen[y] {
                    seen[y] = true;
                    todo.push(y);
                }
            }
        }
    }
    seen.iter().all(|s| *s)
}

/// The nearest point to `p` on any of `r`'s edges, how far, and that edge's half width.
fn nearest(r: &Roads, p: Vec3) -> (Vec3, f32, f32) {
    let p0 = p.with_y(0.0);
    let mut best = (Vec3::ZERO, f32::MAX, 0.0);
    for (e, &[a, b]) in r.edges.iter().enumerate() {
        let (pa, pb) = (r.nodes[a].with_y(0.0), r.nodes[b].with_y(0.0));
        let d = pb - pa;
        let t = ((p0 - pa).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let q = pa + d * t;
        let dist = q.distance(p0);
        if dist < best.1 {
            best = (q, dist, r.half[e]);
        }
    }
    best
}

/// D-180: in six towns, the drivers' roads (the whole town's: the cabs', the tow trucks', the
/// roadster's; the trash trucks' with their depot; the factory's deliveries') are each one piece;
/// every stretch of the town's streets runs on the road from kerb to kerb (each side's
/// lane a metre and a half in from its edge clear of every block's sidewalk); and every home at a
/// kerb (the police, the bus, the lowrider, the limo), every cab rank and every manhole is beside
/// a road and on the road, off the sidewalks. Fails if a bend pushed a road into a block.
#[test]
fn streets_the_drivers_roads_reach_every_kerb_home_rank_and_place() {
    reach(city::layouts::Layout::Grid);
}

/// The same of the avenue (D-180), and its lanes clear: nothing solid standing in them but the
/// cars left there.
#[test]
fn streets_the_avenue_reaches_every_kerb_home_rank_and_place() {
    reach(city::layouts::Layout::Avenue);
}

/// The same of the crescent (D-180's stage 2).
#[test]
fn streets_the_crescent_reaches_every_kerb_home_rank_and_place() {
    reach(city::layouts::Layout::Crescent);
}

/// The same of the old town (D-180's stage 3).
#[test]
fn streets_the_old_town_reaches_every_kerb_home_rank_and_place() {
    reach(city::layouts::Layout::OldTown);
}

/// The same of the diagonal (D-180's stage 4 addition).
#[test]
fn streets_the_diagonal_reaches_every_kerb_home_rank_and_place() {
    reach(city::layouts::Layout::Diagonal);
}

/// The same of the quarter (D-180's stage 4 addition).
#[test]
fn streets_the_quarter_reaches_every_kerb_home_rank_and_place() {
    reach(city::layouts::Layout::Quarter);
}

/// D-180's stage 4b: every layout turned each of the three other ways inside the ring, in two
/// towns, as the four above: the roads one piece, the trash trucks' and the factory's too, the
/// lanes clear of the sidewalks, every kerb home, rank and manhole on the roads.
#[test]
fn streets_every_layout_reaches_everything_at_every_turn() {
    // (and the hospital's block on another of its sites in each town, D-180's stage 4b addition:
    // in the town of 1987 on the site after the turn's, in the town of 7 three on, so every layout
    // has the hospital on each of its four sites twice over its four turns)
    for layout in city::layouts::Layout::ALL {
        for turn in 0..4u8 {
            reach_placed(layout, turn, (turn + 1) % 4, &[1987]);
            reach_placed(layout, turn, (turn + 3) % 4, &[7]);
        }
    }
}

fn reach(layout: city::layouts::Layout) {
    reach_turned(layout, 0, &[1987u32, 7, 1, 2, 3, 42]);
}

fn reach_turned(layout: city::layouts::Layout, turn: u8, seeds: &[u32]) {
    reach_placed(layout, turn, 0, seeds);
}

fn reach_placed(layout: city::layouts::Layout, turn: u8, hospital: u8, seeds: &[u32]) {
    let grid = layout == city::layouts::Layout::Grid;
    for &seed in seeds {
        let mut g = Game::new_placed(seed, layout, turn, hospital, &repo_root()).expect("a game");
        g.step();
        if !grid {
            g.town_begin(Some(0), None);
            g.step();
        }
        let cars: Vec<Vec3> = g
            .vehs
            .iter()
            .filter_map(|v| pose(&g.world, v.built.chassis).map(|p| p.0))
            .chain(g.city.wrecks.iter().map(|w| w.0))
            .chain(g.city.cars.iter().map(|k| k.at))
            .collect();
        let c = &g.city;
        let whole = Roads::whole(c, 30.0);
        let trash = crate::trash::roads(c);
        let factory = crate::factory::roads(c);
        assert!(
            connected(&whole),
            "seed {seed}: the whole town's roads in pieces"
        );
        assert!(
            connected(&trash),
            "seed {seed}: the trash trucks' roads in pieces"
        );
        assert!(
            connected(&factory),
            "seed {seed}: the factory's roads in pieces"
        );
        // every town stretch, its lanes clear of the blocks' sidewalks
        let town = Roads::town(c);
        let mut worst = f32::MAX;
        let mut samples = 0;
        for (e, &[a, b]) in town.edges.iter().enumerate() {
            let (pa, pb) = (town.nodes[a], town.nodes[b]);
            let len = pa.distance(pb);
            let u = (pb - pa) / len;
            let side = Vec3::new(-u.z, 0.0, u.x);
            let road = (town.half[e] - city::SIDEWALK).min(city::STREET / 2.0 - city::SIDEWALK);
            // (away from the crossings, where the corners' round kerbs are)
            let mut s = city::STREET / 2.0 + 1.0;
            while s < len - city::STREET / 2.0 - 1.0 {
                for lane in [road - 1.5, -(road - 1.5), 0.0] {
                    let p = pa + u * s + side * lane;
                    // (an island paved a metre in from the road's edge)
                    let island = from_polys(&c.layout_islands, p);
                    assert!(
                        island >= 1.0 + 1.5 - 0.05,
                        "seed {seed}: the road at ({:.1}, {:.1}) is {island:.2} m from an island",
                        p.x,
                        p.z
                    );
                    // (nothing solid standing in a layout's lanes, but the cars left there)
                    if !grid
                        && cars
                            .iter()
                            .all(|k| k.with_y(0.0).distance(p.with_y(0.0)) > 3.5)
                    {
                        let top = g.floor_at(p.x, p.z, 4.0) - g.ground_at(p.x, p.z);
                        assert!(
                            top < 0.2,
                            "seed {seed}: something {top:.2} m high in the road at ({:.1}, {:.1})",
                            p.x,
                            p.z
                        );
                    }
                    let d = from_blocks(c, p);
                    worst = worst.min(d - city::SIDEWALK);
                    samples += 1;
                    assert!(
                        d >= city::SIDEWALK - 0.05,
                        "seed {seed}: the road at ({:.1}, {:.1}) is {:.2} m from a block's outline, on its sidewalk",
                        p.x,
                        p.z,
                        d
                    );
                }
                s += 2.0;
            }
        }
        // the homes at a kerb, the cab ranks, the manholes
        let mut points: Vec<(String, Vec3)> = c
            .homes
            .iter()
            .filter(|h| {
                matches!(
                    h.kind,
                    HomeKind::Police | HomeKind::Bus | HomeKind::Lowrider | HomeKind::Limo
                )
            })
            .map(|h| (h.name.to_string(), Vec3::from(h.at)))
            .collect();
        for (i, (at, _)) in crate::cab::ranks(c).iter().enumerate() {
            points.push((format!("cab rank {i}"), Vec3::from(*at)));
        }
        for (i, s) in g.sources.iter().enumerate() {
            points.push((format!("manhole {i}"), *s));
        }
        // (and the cabs' stops, the hospital's and the fountain's among them where its site has
        // them, D-180's stage 4b addition)
        for (i, p) in crate::cab::PLACES.iter().enumerate() {
            let (at, _) = crate::cab::place_at(c, i);
            points.push((p.name.to_lowercase(), Vec3::from(at)));
        }
        if seed == 1987 && turn == 0 {
            println!(
                "STREETS {} homes {:?}, {} manholes, {} vehicles",
                layout.name(),
                c.homes
                    .iter()
                    .map(|h| (h.name.to_string(), format!("{:?}", h.kind)))
                    .collect::<Vec<_>>(),
                g.sources.len(),
                g.vehs.len()
            );
        }
        for (what, p) in &points {
            let (_, dist, half) = nearest(&whole, *p);
            assert!(
                dist <= half + 0.5,
                "seed {seed}: the {what} at ({:.1}, {:.1}) is {dist:.1} m off the roads",
                p.x,
                p.z
            );
            let d = from_blocks(c, *p);
            assert!(
                d >= city::SIDEWALK - 0.6,
                "seed {seed}: the {what} at ({:.1}, {:.1}) is {d:.2} m from a block's outline",
                p.x,
                p.z
            );
        }
        println!(
            "STREETS {} turned {turn} hospital {hospital} seed {seed}: the whole town's roads {} nodes and {} edges, one piece; {samples} points along the town's stretches, the nearest {worst:.2} m clear of a sidewalk; {} homes, ranks and manholes on the roads",
            layout.name(),
            whole.nodes.len(),
            whole.edges.len(),
            points.len()
        );
    }
}
