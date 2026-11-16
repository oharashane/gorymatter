//! D-131: the corner building walked through, from its doors up its stair to the roof; the
//! showroom's two cars driven out of its door and home again; the police round the building, each
//! coming back where it stood.

use super::*;
use crate::city::{CORNER, HomeKind};
use crate::comeback::Kind;

/// A game with one player, stepped once (the corner building, the late police and the showroom's
/// cars are made at the first step), and a floor 3 km long at x 1000 to take cars to.
fn game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    g
}

fn feet(g: &Game) -> Vec3 {
    g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
        .expect("on foot")
}

/// Player 0 set down at `at` (on whatever floor is under it), still.
fn put(g: &mut Game, at: Vec3) {
    let floor = g.floor_at(at.x, at.z, at.y + 1.5);
    let cid = g.players[0].character.expect("a character");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(at.with_y(floor + 0.05)))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    for _ in 0..20 {
        g.step();
    }
}

/// W held toward each of `points` in turn (along the ground), each within 0.5 m or `secs` gone:
/// how many were reached, and where the feet ended.
fn walk(g: &mut Game, points: &[Vec3], secs: f32) -> (usize, Vec3) {
    let mut reached = 0;
    'points: for p in points {
        for _ in 0..(secs / DT).round() as usize {
            let d = (*p - feet(g)).with_y(0.0);
            if d.length() < 0.5 {
                reached += 1;
                continue 'points;
            }
            g.players[0].input.yaw = (-d.x).atan2(-d.z);
            g.players[0].input.f = 1.0;
            g.step();
        }
        break;
    }
    g.players[0].input.f = 0.0;
    for _ in 0..10 {
        g.step();
    }
    (reached, feet(g))
}

fn xz(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

#[test]
fn the_corner_building_is_walked_through() {
    // "corner store and restaurant on first floor, small apts upstairs, walk out roof on top": in
    // at the store's door and down its aisle; in at the restaurant's; in at the stair's door, up a
    // floor, along the corridor into a flat; up again to the roof and out of the stair's head
    let mut g = game();
    let [x0, z0, x1, _] = CORNER;
    let mut rows = Vec::new();
    // the store, from the street you start in
    put(&mut g, xz(x0 - 3.0, -24.6));
    let store = [xz(x0 + 1.5, -24.6), xz(-17.5, -24.6)];
    let (n, end) = walk(&mut g, &store, 8.0);
    rows.push(("into the store and down its aisle", n, store.len(), end));
    // the restaurant, from the cross street
    put(&mut g, xz(-10.0, z0 - 3.0));
    let rest = [xz(-10.0, z0 + 1.5), xz(-10.0, -21.5)];
    let (n, end) = walk(&mut g, &rest, 8.0);
    rows.push(("into the restaurant to its counter", n, rest.len(), end));
    // the stair, from the open paving east: a storey is the east flight south, across the half
    // landing, the west flight north
    put(&mut g, xz(x1 + 3.0, -22.1));
    let storey = [
        xz(-0.6, -22.2),
        xz(-0.6, -27.4),
        xz(-3.2, -27.4),
        xz(-3.2, -22.2),
    ];
    let mut up: Vec<Vec3> = vec![xz(x1 - 1.0, -22.1)];
    up.extend(storey);
    let (n, end) = walk(&mut g, &up, 8.0);
    rows.push(("in at the stair's door and up a floor", n, up.len(), end));
    let first = end.y;
    let flat = [xz(-6.0, -22.4), xz(-17.8, -22.4), xz(-17.8, -25.2)];
    let (n, end) = walk(&mut g, &flat, 10.0);
    rows.push(("along the corridor into a flat", n, flat.len(), end));
    let in_flat = end;
    let back = [xz(-17.8, -22.4), xz(-6.0, -22.4), xz(-3.2, -22.2)];
    let (n0, _) = walk(&mut g, &back, 10.0);
    let mut roof: Vec<Vec3> = storey.to_vec();
    roof.extend(storey);
    roof.push(xz(-8.0, -22.4));
    let (n, end) = walk(&mut g, &roof, 8.0);
    rows.push((
        "back to the landing, up two floors and out onto the roof",
        n0 + n,
        back.len() + roof.len(),
        end,
    ));
    for (what, n, of, end) in &rows {
        println!(
            "CORNER {what}: {n} of {of} points, the feet at ({:.2}, {:.2}, {:.2})",
            end.x, end.y, end.z
        );
    }
    for (what, n, of, _) in &rows {
        assert_eq!(n, of, "{what}");
    }
    // (the first floor's 3.75 m over the ground, the roof's 10.23, D-131: over the ground floor
    // just inside the stair's door, which on hills may stand up steps from the paving outside,
    // D-186's addition; on the level the two are one)
    let ground = g.floor_at(x1 - 1.0, -22.1, 1.0);
    println!(
        "CORNER the first floor's landing {:.2} m over the street, the flat {:.2}, the roof {:.2}",
        first - ground,
        in_flat.y - ground,
        rows[4].3.y - ground
    );
    assert!((first - ground - 3.6).abs() < 0.3, "the first floor");
    assert!((rows[4].3.y - ground - 10.08).abs() < 0.3, "the roof");
}

/// The home of `model` (D-131) and the slot standing there.
fn home_car(g: &Game, model: &str) -> (usize, city::Home, usize) {
    let i = g
        .city
        .homes
        .iter()
        .position(|h| h.model == model)
        .expect("a home");
    let slot = g.home_cars[i].expect("its car");
    (i, g.city.homes[i].clone(), slot)
}

#[test]
fn the_showroom_cars_drive_out_of_its_door_and_come_home() {
    // "let's put the beamer and the challenger in the show room for now": each stands in the
    // showroom, parked and asleep; driven out of its door; taken away, a fresh one at home a
    // minute after
    for model in ["muscle", "saloon"] {
        let mut g = game();
        // (asleep once settled, as the lot's cars, D-41's addition)
        for _ in 0..180 {
            g.step();
        }
        let (_, h, slot) = home_car(&g, model);
        assert_eq!(h.kind, HomeKind::Showroom);
        let sr = city::SHOWROOM;
        let (p, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let inside = p.x > sr[0] && p.x < sr[2] && p.z > sr[1] && p.z < sr[3];
        let off = (p - Vec3::from(h.at)).with_y(0.0).length();
        let v = &g.vehs[slot];
        let parked = v.ign.run == ignition::Run::Off && v.gear == 1;
        let asleep = g.world.body(v.built.chassis).is_ok_and(|b| !b.is_active());
        // driven out: to the door, through it, onto the street
        g.enter_running(0, slot).unwrap();
        let door = (sr[1] + sr[3]) / 2.0;
        let path = [
            xz(sr[2] - 3.0, door),
            xz(sr[2] + 4.0, door),
            xz(sr[2] + 9.0, door),
        ];
        let mut k = 0;
        let mut out_at = None;
        for t in 0..(25.0 / DT) as usize {
            let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            if (path[k] - p).with_y(0.0).length() < 1.5 {
                k += 1;
                if k == path.len() {
                    out_at = Some(t as f32 * DT);
                    break;
                }
            }
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let want = (path[k] - p).with_y(0.0).normalize_or_zero();
            let err = f.cross(want).y.atan2(f.dot(want));
            let speed = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map(|b| Vec3::from(b.linear_velocity()).length())
                .unwrap_or(0.0);
            g.players[0].input.s = (-err / 0.35).clamp(-1.0, 1.0);
            g.players[0].input.f = if speed > 3.0 { 0.0 } else { 0.5 };
            g.step();
        }
        g.players[0].input.f = 0.0;
        g.players[0].input.s = 0.0;
        g.out_by_door(0);
        // taken: a fresh one at home a minute after it went more than 5 m from it
        let c = g
            .comebacks
            .iter()
            .position(|c| {
                c.kind == Kind::Car && c.at.distance(Vec3::from(h.at).with_y(c.at.y)) < 0.5
            })
            .expect("its home watched");
        let made0 = g.comebacks[c].made;
        let mut back = None;
        for t in 0..(75.0 / DT) as usize {
            g.step();
            if g.comebacks[c].made > made0 {
                back = Some(t as f32 * DT);
                break;
            }
        }
        let fresh = g.comebacks[c].home[0];
        let (fp, _) = pose(&g.world, g.vehs[fresh].built.chassis).unwrap();
        println!(
            "SHOWROOM {model}: in the showroom {inside}, {off:.2} m from its place, parked {parked}, asleep {asleep}; driven out of the door in {out_at:?} s; a fresh one at home {back:?} s after, {:.2} m from its place",
            (fp - Vec3::from(h.at)).with_y(0.0).length()
        );
        assert!(inside && off < 0.6 && parked && asleep, "{model} at home");
        assert!(out_at.is_some(), "{model} not driven out");
        assert!(back.is_some(), "{model} not made again");
    }
}

#[test]
fn the_police_stand_round_the_tower_and_each_comes_back_where_it_stood() {
    // "some police cars surrounding a bldg": three or more round the town's tallest building,
    // their lights flashing and their sirens off (D-137: "police cars should leave their lights
    // on"); one wrecked and left, a new one stands where it stood (D-31's rule, now
    // each car's own place: the nearest clear spot to it, the wreck still there) and the others
    // stay at theirs (the blast shoves the nearest, 7.5 m off, a little)
    let mut g = game();
    let homes: Vec<(usize, city::Home)> = g
        .city
        .homes
        .iter()
        .enumerate()
        .filter(|(_, h)| h.kind == HomeKind::Police)
        .map(|(i, h)| (i, h.clone()))
        .collect();
    let cars: Vec<usize> = homes
        .iter()
        .map(|(i, _)| g.home_cars[*i].expect("a car"))
        .collect();
    let mut placed = Vec::new();
    for (&(_, ref h), &s) in homes.iter().zip(&cars) {
        let (p, r) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
        let f = r * Vec3::Z;
        placed.push((
            (p - Vec3::from(h.at)).with_y(0.0).length(),
            ((f.x.atan2(f.z).to_degrees() - h.heading + 540.0) % 360.0 - 180.0).abs(),
            {
                let list = g.vehicles_json(true);
                let v = &list[s];
                (v["lights"] == true, v["siren"] == true)
            },
        ));
    }
    println!("POLICE: {} round the building: {placed:?}", homes.len());
    assert!(homes.len() >= 3);
    assert!(
        placed
            .iter()
            .all(|(d, a, (lights, siren))| *d < 0.6 && *a < 5.0 && *lights && !siren)
    );
    // the second one wrecked (blown up), nobody in it
    let (_, h) = homes[1].clone();
    let wreck = cars[1];
    g.blow_up_vehicle(wreck, None);
    let wait = g.settings.ticks(settings::K::CopAgain) as f32 * DT;
    let n0 = g.vehs.len();
    let mut new_at = None;
    for t in 0..((wait + 5.0) / DT) as usize {
        g.step();
        let fresh = (0..g.vehs.len()).find(|&s| {
            s != wreck
                && !cars.contains(&s)
                && g.vehs[s].model == "police"
                && pose(&g.world, g.vehs[s].built.chassis).is_some()
                && !g.vehs[s].replaced
                && (s >= n0 || g.vehs[s].wrecked.is_none())
                && pose(&g.world, g.vehs[s].built.chassis)
                    .is_some_and(|(p, _)| (p - Vec3::from(h.at)).with_y(0.0).length() < 8.0)
        });
        if let Some(s) = fresh {
            new_at = Some((t as f32 * DT, s));
            break;
        }
    }
    let (secs, s) = new_at.expect("no new police car");
    let (p, _) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
    let from_home = (p - Vec3::from(h.at)).with_y(0.0).length();
    let others: Vec<f32> = homes
        .iter()
        .zip(&cars)
        .filter(|(_, c)| **c != wreck)
        .map(|((_, h), &c)| {
            (g.body_at(g.vehs[c].built.chassis) - Vec3::from(h.at))
                .with_y(0.0)
                .length()
        })
        .collect();
    println!(
        "POLICE: one wrecked: a new one {secs:.2} s later, {from_home:.2} m from where it stood (the wreck still there), the others {others:.2?} m from theirs"
    );
    assert!(from_home < 8.0 && others.iter().all(|d| *d < 1.5));
}
