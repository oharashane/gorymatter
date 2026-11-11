//! The car lot's bays (D-41's addition; the owner, 2026-11-06: "some of the cars in the lot are
//! bunched up and not in their lines/spots"): every vehicle of the lot, once the world has
//! settled, stands inside its own bay's painted lines, its middle on the bay's, with room beside
//! it to open its doors, and touches no other vehicle; a minute on it has not crept from where it
//! was made (awake, the lot's cars crept sideways, D-41's addition); and the same after "respawn
//! the lot". `LOT_SECS` settles for another time than the test's minute; `lot_cars_over_minutes`
//! watches them longer.

use super::*;

/// A box on the ground: (x0, z0, x1, z1).
type Rect = [f32; 4];

/// How far apart two boxes on the ground are (negative: they overlap by that much).
fn gap(a: Rect, b: Rect) -> f32 {
    let dx = (a[0] - b[2]).max(b[0] - a[2]);
    let dz = (a[1] - b[3]).max(b[1] - a[3]);
    if dx > 0.0 && dz > 0.0 {
        dx.hypot(dz)
    } else {
        dx.max(dz)
    }
}

/// What stands in a bay, as its box on the ground (x0, z0, x1, z1): a vehicle's chassis, panels
/// and wheels, or a beam car's points.
fn ground_box(g: &Game, car: lot::LotCar) -> Option<Rect> {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    match car {
        lot::LotCar::Veh(s) => {
            let v = &g.vehs[s];
            let (cp, cr) = pose(&g.world, v.built.chassis)?;
            let bodies =
                std::iter::once(v.built.chassis).chain(v.built.panels.iter().map(|p| p.body));
            for b in bodies {
                if let Some((a, c)) = g.world.body_bounds(b) {
                    let (a, c) = (Vec3::from(a), Vec3::from(c));
                    // (a panel torn off and lying away is not the car's)
                    if ((a + c) / 2.0 - cp).with_y(0.0).length() < 8.0 {
                        lo = lo.min(a);
                        hi = hi.max(c);
                    }
                }
            }
            let (fwd, side) = (cr * Vec3::Z, cr * Vec3::X);
            let (r, w) = (v.file.wheels.radius, v.file.wheels.width / 2.0);
            let wheels = match v.built.vehicle {
                Ride::Car(id) => g.world.vehicle(id).ok().map(|c| {
                    (0..c.wheel_count())
                        .filter_map(|i| c.wheel_world_transform(i))
                        .map(|(p, _)| Vec3::from(p))
                        .collect::<Vec<_>>()
                }),
                Ride::Bike(id) => g.world.vehicle(id).ok().map(|c| {
                    (0..c.wheel_count())
                        .filter_map(|i| c.wheel_world_transform(i))
                        .map(|(p, _)| Vec3::from(p))
                        .collect::<Vec<_>>()
                }),
                Ride::Tracked(id) => g.world.vehicle(id).ok().map(|c| {
                    (0..c.wheel_count())
                        .filter_map(|i| c.wheel_world_transform(i))
                        .map(|(p, _)| Vec3::from(p))
                        .collect::<Vec<_>>()
                }),
            };
            for p in wheels.unwrap_or_default() {
                for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let q = p + fwd * r * a + side * w * b;
                    lo = lo.min(q);
                    hi = hi.max(q);
                }
            }
        }
        lot::LotCar::Beam(c) => (lo, hi) = g.beams[c].body.bounds(0.0),
    }
    Some([lo.x, lo.z, hi.x, hi.z])
}

/// Where a bay's car stands against its bay: its model, its box, how far its box's middle is
/// from its lines' (across and along), how far it is turned from its bay's heading, its margins
/// inside the lines' inner edges (the side toward -x, toward +x, toward -z, toward +z), and its
/// gap to the nearest other vehicle and to the nearest post.
#[derive(Debug)]
struct Stand {
    model: &'static str,
    rect: Rect,
    off: (f32, f32),
    turned: f32,
    margins: [f32; 4],
    beside: (f32, &'static str),
    post: f32,
}

/// Half a painted line's width (`flat` 0.14 m across).
const LINE: f32 = 0.07;

/// Every lot vehicle's stand, the rally car's place at the trailhead left out (it has no lines),
/// printed under `label`.
fn stands(g: &Game, label: &str) -> Vec<Stand> {
    let lot = g.city.lot.clone().expect("the car lot");
    let mut boxes: Vec<(usize, &'static str, Rect)> = Vec::new();
    for (i, b) in lot.bays.iter().enumerate() {
        if let Some(car) = g.lot.get(i).copied().flatten()
            && let Some(r) = ground_box(g, car)
        {
            boxes.push((i, b.model, r));
        }
    }
    // (and every other vehicle in or near the lot: the town's, a terminal's, the e-bikes)
    let mut others: Vec<(&'static str, Rect)> = Vec::new();
    let owned = g.lot_slots();
    for s in 0..g.vehs.len() {
        if owned.contains(&s) || !g.vehs[s].objs.iter().any(|&o| g.objs[o].alive) {
            continue;
        }
        if let Some(r) = ground_box(g, lot::LotCar::Veh(s)) {
            others.push((g.vehs[s].model, r));
        }
    }
    // what stands fixed in the lot: the floodlights' and lamps' poles at their feet (their arms
    // reach out over the bays 7 m up), the crash yard's poles and wall, the charging post
    let mut posts: Vec<Rect> = g
        .posts
        .iter()
        .filter_map(|p| pose(&g.world, p.body))
        .map(|(p, _)| [p.x - 0.1, p.z - 0.1, p.x + 0.1, p.z + 0.1])
        .collect();
    posts.extend(
        lot.poles
            .iter()
            .map(|p| [p[0] - p[2], p[1] - p[2], p[0] + p[2], p[1] + p[2]]),
    );
    posts.push(lot.wall);
    posts.extend(
        g.city
            .chargers
            .iter()
            .map(|c| [c.at[0] - 0.3, c.at[2] - 0.3, c.at[0] + 0.3, c.at[2] + 0.3]),
    );
    println!("LOT {label}:");
    let mut out = Vec::new();
    for &(i, model, r) in &boxes {
        let b = &lot.bays[i];
        let Some(l) = b.lines else {
            continue;
        };
        let Some(car) = g.lot[i] else { continue };
        let heading = match car {
            lot::LotCar::Veh(s) => pose(&g.world, g.vehs[s].built.chassis).map(|(_, q)| q),
            lot::LotCar::Beam(c) => Some(g.beams[c].body.frame().1),
        }
        .map(|q| {
            let f = q * Vec3::Z;
            f.x.atan2(f.z).to_degrees()
        })
        .unwrap_or(f32::NAN);
        let turned = (heading - b.heading + 540.0).rem_euclid(360.0) - 180.0;
        let across_x = b.heading.rem_euclid(180.0) < 45.0;
        let (mx, mz) = (
            (r[0] + r[2]) / 2.0 - (l[0] + l[2]) / 2.0,
            (r[1] + r[3]) / 2.0 - (l[1] + l[3]) / 2.0,
        );
        let off = if across_x { (mx, mz) } else { (mz, mx) };
        let margins = [
            r[0] - (l[0] + LINE),
            (l[2] - LINE) - r[2],
            r[1] - (l[1] + LINE),
            (l[3] - LINE) - r[3],
        ];
        let beside = boxes
            .iter()
            .filter(|o| o.0 != i)
            .map(|o| (gap(r, o.2), o.1))
            .chain(others.iter().map(|o| (gap(r, o.1), o.0)))
            .fold((f32::MAX, ""), |a, b| if b.0 < a.0 { b } else { a });
        let post = posts.iter().map(|&p| gap(r, p)).fold(f32::MAX, f32::min);
        println!(
            "LOT   {model:9} at x {:6.2}..{:6.2} z {:6.2}..{:6.2}; lines x {:6.2}..{:6.2} z {:6.2}..{:6.2}; \
             off {:+.2} across {:+.2} along, turned {:+.1}°; inside by {:.2} {:.2} {:.2} {:.2}; \
             nearest vehicle {:.2} m ({}), post {:.2} m",
            r[0],
            r[2],
            r[1],
            r[3],
            l[0],
            l[2],
            l[1],
            l[3],
            off.0,
            off.1,
            turned,
            margins[0],
            margins[1],
            margins[2],
            margins[3],
            beside.0,
            beside.1,
            post
        );
        out.push(Stand {
            model,
            rect: r,
            off,
            turned,
            margins,
            beside,
            post,
        });
    }
    out
}

fn settle(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// How long to settle: the test's minute, or `LOT_SECS`.
fn settle_secs() -> f32 {
    std::env::var("LOT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60.0)
}

/// What every bay's car must keep, with room to spare: its box's middle within `CENTRED` of its
/// lines' across (the jeeps' boxes stand 0.13 m ahead of their frames, so along is looser), turned
/// no more than `TURNED`, `INSIDE` clear of its lines' inner edges on every side, `DOORS` from
/// the nearest other vehicle (a door opens about a metre), and `POSTS` from a pole, a wall or a
/// charging post.
const CENTRED: f32 = 0.15;
const ALONG: f32 = 0.6;
const TURNED: f32 = 2.0;
const INSIDE: f32 = 0.3;
const DOORS: f32 = 2.0;
const POSTS: f32 = 0.75;
/// How long a fresh car takes to come down on its springs, s, and how far it may move after
/// that in the rest of the minute (awake, the wagon crept 0.37 m in a minute).
const SPRUNG: f32 = 3.0;
const CREPT: f32 = 0.05;

fn judge(g: &Game, label: &str) -> Vec<Stand> {
    let all = stands(g, label);
    let lot = g.city.lot.as_ref().expect("the car lot");
    let lined = lot.bays.iter().filter(|b| b.lines.is_some()).count();
    assert_eq!(all.len(), lined, "{label}: a car in every bay with lines");
    for s in &all {
        let m = s.model;
        assert!(
            s.off.0.abs() < CENTRED,
            "{label}: {m} {:.2} m off its middle across",
            s.off.0
        );
        assert!(
            s.off.1.abs() < ALONG,
            "{label}: {m} {:.2} m off its middle along",
            s.off.1
        );
        assert!(
            s.turned.abs() < TURNED,
            "{label}: {m} turned {:.1}°",
            s.turned
        );
        let least = s.margins.iter().copied().fold(f32::MAX, f32::min);
        assert!(
            least > INSIDE,
            "{label}: {m} only {least:.2} m inside its lines"
        );
        assert!(
            s.beside.0 > DOORS,
            "{label}: {m} {:.2} m from the {}",
            s.beside.0,
            s.beside.1
        );
        assert!(s.post > POSTS, "{label}: {m} {:.2} m from a post", s.post);
    }
    // and no two of the lot's vehicles touch, the rally car at the trailhead too
    let boxes: Vec<(&str, Rect)> = lot
        .bays
        .iter()
        .enumerate()
        .filter_map(|(i, b)| Some((b.model, ground_box(g, g.lot.get(i).copied().flatten()?)?)))
        .collect();
    assert_eq!(boxes.len(), lot.bays.len(), "{label}: a car in every bay");
    for (k, a) in boxes.iter().enumerate() {
        for b in &boxes[k + 1..] {
            assert!(
                gap(a.1, b.1) > 0.0,
                "{label}: the {} and the {} touch",
                a.0,
                b.0
            );
        }
    }
    let least = all.iter().map(|s| s.rect).fold(f32::MAX, |m, r| {
        boxes
            .iter()
            .map(|b| gap(r, b.1))
            .filter(|&d| d > 0.001)
            .fold(m, f32::min)
    });
    let asleep = lot
        .bays
        .iter()
        .enumerate()
        .filter(|(i, _)| match g.lot.get(*i).copied().flatten() {
            Some(lot::LotCar::Veh(s)) => g
                .world
                .body(g.vehs[s].built.chassis)
                .is_ok_and(|b| !b.is_active()),
            _ => false,
        })
        .count();
    println!(
        "LOT {label}: the nearest two of the lot's cars {least:.2} m apart; {asleep} of its Jolt \
         cars asleep"
    );
    all
}

/// How far each car's box has moved between `a` and `b` (the larger of across and along), and
/// the most.
fn crept(a: &[Stand], b: &[Stand], label: &str) {
    let mut most = (0.0f32, "");
    for (x, y) in a.iter().zip(b) {
        assert_eq!(x.model, y.model);
        let d = (0..4)
            .map(|i| (x.rect[i] - y.rect[i]).abs())
            .fold(0.0, f32::max);
        if d > most.0 {
            most = (d, x.model);
        }
        assert!(d < CREPT, "{label}: the {} crept {d:.3} m", x.model);
    }
    println!(
        "LOT {label}: the most any car crept {:.3} m (the {})",
        most.0, most.1
    );
}

#[test]
fn every_lot_car_in_its_own_bay() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    g.step();
    judge(&g, "at the first step");
    // (3 s for each to come down on its springs, then the rest of the minute)
    settle(&mut g, SPRUNG);
    let sprung = judge(&g, "on its springs");
    settle(&mut g, settle_secs() - SPRUNG);
    let settled = judge(&g, "settled");
    crept(&sprung, &settled, "settled");
    let said = g.settings_cmd(Some(settings::Change::RespawnLot));
    println!("LOT respawn the lot: {}", said["said"]);
    g.step();
    judge(&g, "at the respawn");
    settle(&mut g, SPRUNG);
    let sprung = judge(&g, "on its springs after the respawn");
    settle(&mut g, settle_secs() - SPRUNG);
    let again = judge(&g, "settled after the respawn");
    crept(&sprung, &again, "settled after the respawn");
}

/// The lot's cars watched for `LOT_MINUTES` (5): every 30 s, how far each has moved since the
/// first step and whether it sleeps. Ignored; prints.
#[test]
#[ignore]
fn lot_cars_over_minutes() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    g.step();
    let lot = g.city.lot.clone().expect("the car lot");
    let cars: Vec<(lot::LotCar, &str)> = lot
        .bays
        .iter()
        .enumerate()
        .filter_map(|(i, b)| Some((g.lot.get(i).copied().flatten()?, b.model)))
        .collect();
    let at = |g: &Game, c: lot::LotCar| match c {
        lot::LotCar::Veh(s) => pose(&g.world, g.vehs[s].built.chassis).map_or(Vec3::ZERO, |p| p.0),
        lot::LotCar::Beam(b) => g.beams[b].body.frame().0,
    };
    let start: Vec<Vec3> = cars.iter().map(|&(c, _)| at(&g, c)).collect();
    // (and the town's own vehicles, parked awake as they always were, for comparison)
    let owned = g.lot_slots();
    let town: Vec<(usize, Vec3)> = (0..g.vehs.len())
        .filter(|s| !owned.contains(s))
        .filter_map(|s| Some((s, pose(&g.world, g.vehs[s].built.chassis)?.0)))
        .collect();
    let minutes: f32 = std::env::var("LOT_MINUTES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5.0);
    for t in (30..=(minutes * 60.0) as usize).step_by(30) {
        settle(&mut g, 30.0);
        let mut line = format!("LOT {t} s:");
        let mut asleep = 0;
        for (k, &(c, m)) in cars.iter().enumerate() {
            let d = (at(&g, c) - start[k]).with_y(0.0);
            if let lot::LotCar::Veh(s) = c
                && g.world
                    .body(g.vehs[s].built.chassis)
                    .is_ok_and(|b| !b.is_active())
            {
                asleep += 1;
            }
            if d.length() > 0.01 {
                line += &format!(" {m} {:+.2},{:+.2}", d.x, d.z);
            }
        }
        let mut moved: Vec<(f32, &str)> = town
            .iter()
            .filter_map(|&(s, p)| {
                let q = pose(&g.world, g.vehs[s].built.chassis)?.0;
                Some(((q - p).with_y(0.0).length(), g.vehs[s].model))
            })
            .collect();
        moved.sort_by(|a, b| b.0.total_cmp(&a.0));
        let crept = moved.iter().filter(|m| m.0 > 0.05).count();
        println!(
            "{line} ({asleep} asleep); the town's {}: {crept} moved more than 0.05 m, the most {:?}",
            moved.len(),
            &moved[..moved.len().min(4)]
        );
    }
}

/// A finding for later (D-41's addition), ignored: a vehicle taken out of the world in a fresh
/// one's first ticks leaves the fresh one sliding sideways with no grip across. The lot's dually
/// made fresh, then the muscle car taken away in the same tick: the dually slid on at about
/// 2 cm/s; with the muscle car taken away first, or ten ticks later, it stood. "Respawn the lot"
/// takes every car away before it makes any (`Game::fresh_lot`). Since D-131 neither is in the
/// lot: the pickup made fresh and the cargo van taken away. Prints.
#[test]
#[ignore]
fn a_vehicle_taken_away_in_a_fresh_ones_first_ticks() {
    for (label, gap) in [
        ("taken away first", None),
        ("taken away in the same tick", Some(0)),
        ("taken away a tick later", Some(1)),
        ("taken away ten ticks later", Some(10)),
    ] {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        g.step();
        settle(&mut g, 5.0);
        let lot = g.city.lot.clone().expect("the car lot");
        let bay = |m: &str| lot.bays.iter().position(|b| b.model == m).expect("a bay");
        let (dually, muscle) = (bay("pickup"), bay("van"));
        let Some(lot::LotCar::Veh(m)) = g.lot[muscle] else {
            panic!("no van");
        };
        match gap {
            None => {
                g.despawn_vehicle(m);
                g.fresh_bay(dually).expect("a fresh pickup");
            }
            Some(n) => {
                g.fresh_bay(dually).expect("a fresh pickup");
                for _ in 0..n {
                    g.step();
                }
                g.despawn_vehicle(m);
            }
        }
        let Some(lot::LotCar::Veh(d)) = g.lot[dually] else {
            panic!("no pickup");
        };
        settle(&mut g, 1.0);
        let a = pose(&g.world, g.vehs[d].built.chassis).unwrap().0;
        settle(&mut g, 5.0);
        let b = pose(&g.world, g.vehs[d].built.chassis).unwrap().0;
        println!(
            "LOT the van {label}: the fresh pickup moved {:.3} m in 5 s",
            (b - a).with_y(0.0).length()
        );
    }
}
