//! D-201's fix: the whole-town driver (the cabs', the tow trucks', the police's, the roadster's: its
//! roads always hilly, `Roads::whole`) stops for a static block in its lane and for a closed road,
//! on the level and up a hill. As shipped it drove into both at full speed: its look took a static
//! hit no higher than 0.4 m off the floor a ray found under it for the road rising, and on a low
//! block's top that floor is the top. Now the road's height ahead is known from what the town was
//! built from (`Game::road_level`). And a road that truly rises is still driven at full speed.
//!
//!     cargo test -p play --release blocks_ -- --test-threads=3 --nocapture

use super::*;
use crate::autodrive::{Driver, Goal, Roads, What, right_of};

/// The far floor's level pad (a static box 400 m wide, 1.5 km long, at x 1000), out of the town.
const PAD: Vec3 = Vec3::new(1000.0, 0.0, -600.0);

/// What is set in the road: a block in the lane (a wreck's size, 2 by 1.6 by 4.6 m) or a barrier
/// kerb to kerb (1.2 m high, 0.6 m thick).
#[derive(Clone, Copy, Debug, PartialEq)]
enum In {
    Block,
    Closed,
}

/// How a run ended: whether it touched what was in the road, how far short of it it stood still
/// longest (m, from its nose), and whether it got past.
#[derive(Debug)]
struct Ended {
    touched: bool,
    short: Option<f32>,
    past: bool,
    secs: f32,
}

fn game(hills: bool) -> Game {
    let mut g = if hills {
        let city = city::generate_town(1987, city::layouts::Layout::Grid, city::hills::ON);
        Game::with_city(1987, &repo_root(), city).expect("a game")
    } else {
        Game::new(1987, &repo_root()).expect("a game")
    };
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    if !hills {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 750.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(PAD.x, -1.0, PAD.z))
                    .friction(0.9),
            )
            .unwrap();
    }
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

/// The steepest straight run up a street of the hilly town: its start (on the ground, in the lane
/// `keep` m right of the middle), its way, how far it climbs in `len` m.
fn uphill(g: &Game, keep: f32, len: f32) -> (Vec3, Vec3, f32) {
    let r = Roads::town(&g.city);
    let mut best = (Vec3::ZERO, Vec3::Z, f32::NEG_INFINITY);
    for &[a, b] in &r.edges {
        for (p, q) in [(r.nodes[a], r.nodes[b]), (r.nodes[b], r.nodes[a])] {
            let u = (q - p).with_y(0.0).normalize_or_zero();
            let span = (q - p).with_y(0.0).length();
            // (from 15 m past a junction, the run `len` m long on along the street)
            let mut s = 15.0;
            while s < span {
                let from = p + u * s + right_of(u) * keep;
                let to = from + u * len;
                // (all of it and the 30 m after within the grid's streets)
                let end = from + u * (len + 30.0);
                if from.x.abs().max(from.z.abs()) > 130.0 || end.x.abs().max(end.z.abs()) > 130.0 {
                    s += 5.0;
                    continue;
                }
                let climb = g.ground_at(to.x, to.z) - g.ground_at(from.x, from.z);
                if climb > best.2 {
                    best = (from.with_y(g.ground_at(from.x, from.z)), u, climb);
                }
                s += 5.0;
            }
        }
    }
    best
}

/// `model` driven by the whole-town driver along `from` + `way` toward a point `len` m on, with
/// `what` set `at` m on in its lane (or across the road); on the level pad or up the hilly town's
/// steepest street.
fn drive(model: &str, hills: bool, what: Option<In>, at: f32, angle: f32) -> (Ended, f32, bool) {
    let mut g = game(hills);
    let keep = crate::cab::KEEP_RIGHT;
    let len = 150.0;
    let (start, way) = if hills {
        let (s, u, climb) = uphill(&g, keep, len);
        println!("BLOCKS hill: from {s:.1} climbing {climb:.2} m in {len} m");
        (s, u)
    } else {
        let u = Quat::from_rotation_y(angle.to_radians()) * Vec3::Z;
        (PAD - u * 150.0 + right_of(u) * keep, u)
    };
    // (up the hill the street's way is the street's: the block itself turned by `angle` instead)
    let yaw = if hills { angle.to_radians() } else { 0.0 };
    let mid = start - right_of(way) * keep;
    // its roads: one street through it, hilly as the whole town's are
    let mut roads = Roads::default();
    let a = roads.node(mid - way * 20.0);
    let b = roads.node(mid + way * (len + 30.0));
    roads.join(a, b, city::STREET / 2.0);
    roads.patrolled = 2;
    roads.hilly = true;
    // what is in its way, static, on the ground
    let mut thing = None;
    if let Some(w) = what {
        let p = start + way * at;
        let (c, half) = match w {
            In::Block => (p, Vec3::new(1.0, 0.8, 2.3)),
            In::Closed => (mid + way * at, Vec3::new(city::STREET / 2.0, 0.6, 0.3)),
        };
        let y = g.ground_at(c.x, c.z);
        let body = g
            .world
            .create_body(
                &Shape::new_box(half.into()).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(c.x, y + half.y, c.z))
                    .rotation(
                        (Quat::from_rotation_y(yaw) * Quat::from_rotation_arc(Vec3::Z, way)).into(),
                    )
                    .friction(0.9),
            )
            .unwrap();
        thing = Some((body, c, half));
    }
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    let slot = g.vehs.len();
    let name: &'static str = if model == "cab" { "cab" } else { "sedan" };
    let heading = way.x.atan2(way.z).to_degrees();
    let floor = g.floor_at(start.x, start.z, start.y + 3.0);
    let slot = g
        .spawn_vehicle(
            name,
            file,
            slot as u32 + 1,
            start.with_y(floor),
            heading,
            false,
            None,
        )
        .unwrap();
    g.vehs[slot].ign.run = ignition::Run::On;
    g.vehs[slot].ign.parked = false;
    g.set_gear(slot, 1);
    for _ in 0..30 {
        g.step();
    }
    let mut d = Driver::whole(
        Goal::To(mid + way * len + right_of(way) * keep),
        crate::cab::CRUISE,
        crate::cab::TOP,
        keep,
        crate::cab::CORNER,
        7,
    );
    let (lo, hi) = g.vehs[slot].bounds;
    let half_w = lo.x.abs().max(hi.x.abs());
    let mut ended = Ended {
        touched: false,
        short: None,
        past: false,
        secs: 0.0,
    };
    let mut top: f32 = 0.0;
    let mut thing_seen = false;
    let mut t = 0.0;
    while t < 60.0 {
        let c = g.auto_drive(slot, &mut d, &roads);
        g.auto_command(slot, c);
        g.step();
        t += DT;
        let (pos, rot) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let speed = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(rot * Vec3::Z));
        top = top.max(speed);
        if d.ahead.is_some_and(|a| a.what == What::Thing) {
            thing_seen = true;
        }
        let along = (pos - start).with_y(0.0).dot(way);
        if let Some((body, c, half)) = thing {
            // (touched: its body's hull within 5 cm of the vehicle's chassis or panels)
            let gap = (c - pos).with_y(0.0).dot(way) - half.z - hi.z;
            let across = (c - pos).with_y(0.0).dot(right_of(way)).abs();
            let long = half.z * 2.0 + (hi.z - lo.z);
            if gap < 0.05 && gap > -long && across < half.x + half_w + 0.05 {
                ended.touched = true;
            }
            if speed.abs() < 0.1 && gap > 0.0 {
                ended.short = Some(gap);
            }
            if gap < -long {
                ended.past = true;
            }
            let _ = body;
        }
        if ended.touched || along > len - 5.0 || d.arrived {
            break;
        }
        // (a closed road: stopped short and held 5 s is all it can do)
        if what == Some(In::Closed) && ended.short.is_some() && d.blocked() > 5.0 {
            break;
        }
    }
    ended.secs = t;
    (ended, top, thing_seen)
}

/// The road's angles on the pad, and the block's turn up the hill (degrees): where a hit lands on
/// a block's faces moves with them, and the driver as shipped took some for the road and not others.
const ANGLES: [f32; 4] = [0.0, 7.0, 23.0, -41.0];

fn cases(model: &str) -> Vec<String> {
    let mut bad = Vec::new();
    for hills in [false, true] {
        for what in [In::Block, In::Closed] {
            for angle in ANGLES {
                let angle = if hills { angle / 4.0 } else { angle };
                let (e, top, _) = drive(model, hills, Some(what), 70.0, angle);
                let ok = !e.touched
                    && match what {
                        In::Block => e.past,
                        In::Closed => e.short.is_some_and(|s| s > 0.5),
                    };
                let name = format!(
                    "{model} {} {what:?} {angle:.0} deg",
                    if hills { "hill" } else { "level" }
                );
                println!(
                    "BLOCKS {name}: touched {}, stood {} short, past {}, {:.1} s, top {:.1} mph -> {}",
                    e.touched,
                    e.short.map_or("never".into(), |s| format!("{s:.2} m")),
                    e.past,
                    e.secs,
                    top * 2.23694,
                    if ok { "ok" } else { "BAD" }
                );
                if !ok {
                    bad.push(name);
                }
            }
        }
    }
    bad
}

/// The sedan with the whole-town driver: a block in its lane it goes round, a closed road it stops
/// short of and holds, never touching either, on the level (the road at four angles) and up the
/// hilly town's steepest street (the block turned four ways).
#[test]
fn blocks_the_sedan_stops_or_goes_round() {
    let bad = cases("sedan");
    assert!(bad.is_empty(), "{bad:?}");
}

/// The cybercab, the same.
#[test]
fn blocks_the_cab_stops_or_goes_round() {
    let bad = cases("cab");
    assert!(bad.is_empty(), "{bad:?}");
}

/// Up the hilly town's steepest street with nothing in the way, and on the level, the whole-town
/// driver reaches its cruise (within 10%) and never finds anything in its way: the road rising is
/// never a block.
#[test]
fn blocks_a_rising_road_is_driven_at_full_speed() {
    for model in ["sedan", "cab"] {
        for hills in [false, true] {
            let (e, top, seen) = drive(model, hills, None, 0.0, 0.0);
            println!(
                "BLOCKS {model} {} clear: top {:.1} mph (cruise {:.1}), anything in its way {seen}, {:.1} s",
                if hills { "hill" } else { "level" },
                top * 2.23694,
                crate::cab::CRUISE * 2.23694,
                e.secs
            );
            assert!(!seen, "{model}: the road read as in its way");
            assert!(
                top > crate::cab::CRUISE * 0.9,
                "{model}: top {:.1} m/s",
                top
            );
        }
    }
}
