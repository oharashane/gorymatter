//! The bare hands and the car doors (D-172): a punch, the grab, 1 between the hands and the gun, a
//! car's door opened by E and got in by E again, eased into the seat, an occupied seat never emptied
//! by E, someone pulled out by hand or by the gravity wand.

use super::*;
use crate::hands::{Occupant, fist_impulse};
use crate::seats::Car;

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with `n` players joined, the horde and the spiders sent away, a step taken.
fn floor(n: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

fn feet(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map_or(Vec3::splat(f32::NAN), |c| Vec3::from(c.position()))
}

fn eye(g: &Game, k: usize) -> Vec3 {
    feet(g, k) + Vec3::Y * (HEIGHT - 0.18)
}

/// Player `k` stood with their feet at `at`, still, facing along `yaw` (0: -z).
fn stand_at(g: &mut Game, k: usize, at: Vec3, yaw: f32) {
    let cid = g.players[k].character.expect("on their feet");
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(v3(at))
        .expect("moved");
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    g.players[k].vel = Vec3::ZERO;
    g.players[k].input.yaw = yaw;
    g.players[k].input.pitch = 0.0;
}

/// Player `k` looking from their eyes at `at`.
fn aim(g: &mut Game, k: usize, at: Vec3) {
    let d = at - eye(g, k);
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

/// A tap of the left button by player `k`: down a tick, then up.
fn tap(g: &mut Game, k: usize) {
    g.players[k].input.grab = true;
    g.players[k].input.clicks += 1;
    g.step();
    g.players[k].input.grab = false;
    g.step();
}

fn steps(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.step();
    }
}

fn pelvis(g: &Game, z: usize) -> (Vec3, Vec3) {
    let s = State::read(&g.world, &g.zombies[z].body);
    (s.pos[h::PELVIS], s.vel[h::PELVIS])
}

/// What one punch at a zombie's chest does, against the same zombie left alone: the impulse given,
/// how far back its pelvis was 0.5 s on (m, along the punch), its quickest back (m/s), and whether it
/// fell (its pelvis under 0.55 m within 2 s).
fn punch_zombie(punch: bool) -> (f32, f32, f32, bool) {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT, 0.0);
    g.spawn_zombie(AT - Vec3::Z * 0.95, 0.0).expect("a zombie");
    let z = g.zombies.len() - 1;
    // (it stands and turns to you; not long enough to take hold)
    steps(&mut g, 20);
    let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
    aim(&mut g, 0, chest);
    let look = {
        let i = g.players[0].input;
        Vec3::new(-i.yaw.sin(), 0.0, -i.yaw.cos())
    };
    let start = pelvis(&g, z).0;
    let part = g.zombies[z].body.parts[h::CHEST];
    let impulse = fist_impulse(g.struck_mass_for_test(part));
    if punch {
        tap(&mut g, 0);
    } else {
        steps(&mut g, 2);
    }
    let (mut back, mut fastest, mut fell) = (0.0f32, 0.0f32, false);
    for t in 0..120 {
        g.step();
        let (p, v) = pelvis(&g, z);
        fastest = fastest.max(v.dot(look));
        if t == 30 {
            back = (p - start).dot(look);
        }
        fell |= p.y < 0.55;
    }
    (impulse, back, fastest, fell)
}

/// D-172: a punch (the left tapped) at a standing zombie's chest, a player, a wall and a parked car:
/// what each takes, measured.
#[test]
fn a_punch_lands_where_you_look() {
    let (impulse, back, fastest, fell) = punch_zombie(true);
    let (_, back0, fastest0, fell0) = punch_zombie(false);
    println!(
        "PUNCH a zombie's chest: {impulse:.1} N·s; its pelvis 0.5 s on {back:.3} m back (left alone \
         {back0:.3}), at most {fastest:.2} m/s back (alone {fastest0:.2}); fell {fell} (alone {fell0})"
    );
    assert!(
        impulse > 15.0 && impulse < FIST_MASS_SPEED,
        "the fist's impulse on its chest"
    );
    assert!(
        back > back0 + 0.02,
        "a punch drives it back: {back:.3} against {back0:.3}"
    );

    // a player on foot 0.7 m ahead: pushed over their 80 kg, nothing else
    let mut g = floor(2);
    stand_at(&mut g, 0, AT, 0.0);
    stand_at(&mut g, 1, AT - Vec3::Z * 0.75, 0.0);
    steps(&mut g, 10);
    let chest = feet(&g, 1) + Vec3::Y * 1.3;
    aim(&mut g, 0, chest);
    let before = feet(&g, 1);
    g.events.clear();
    tap(&mut g, 0);
    let mut quickest = 0.0f32;
    for _ in 0..60 {
        g.step();
        quickest = quickest.max(g.players[1].went.with_y(0.0).length());
    }
    let moved = (feet(&g, 1) - before).with_y(0.0).length();
    let landed = g
        .events
        .iter()
        .any(|e| e["k"] == "punch" && e["what"] == "player");
    let alive = g.players[1].mode == Mode::Walk;
    println!(
        "PUNCH a player: {:.1} N·s, at most {quickest:.2} m/s ({:.1} mph), moved {moved:.3} m in 1 s, \
         still on foot {alive}",
        fist_impulse(PLAYER_MASS),
        quickest * 2.237
    );
    assert!(landed && alive && moved > 0.0);

    // a wall: nothing moves; a parked sedan: its share
    let mut g = floor(1);
    stand_at(&mut g, 0, AT, 0.0);
    let wall = g
        .world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(2.0, 2.0, 0.2)).unwrap(),
            &BodySettings::new_static().position(RVec3::new(AT.x, 2.0, AT.z - 0.9)),
        )
        .unwrap();
    steps(&mut g, 5);
    aim(&mut g, 0, AT + Vec3::new(0.0, 1.4, -0.7));
    g.events.clear();
    tap(&mut g, 0);
    steps(&mut g, 10);
    let on_wall = g
        .events
        .iter()
        .any(|e| e["k"] == "punch" && e["what"] == "wall");
    let _ = g.world.remove_body(wall);
    println!("PUNCH a wall: landed {on_wall}, nothing given");
    assert!(on_wall);
    let mut g = floor(1);
    let slot = sedan_at(&mut g, AT + Vec3::new(1.6, 0.0, 0.0));
    stand_at(&mut g, 0, AT, 0.0);
    steps(&mut g, 30);
    let chassis = g.vehs[slot].built.chassis;
    let side = pose(&g.world, chassis).unwrap().0 + Vec3::new(-0.9, 0.2, 0.0);
    aim(&mut g, 0, side);
    let car_mass = g.struck_mass_for_test(chassis);
    let v0 = Vec3::from(g.world.body(chassis).unwrap().linear_velocity());
    tap(&mut g, 0);
    steps(&mut g, 5);
    let v1 = Vec3::from(g.world.body(chassis).unwrap().linear_velocity());
    println!(
        "PUNCH a parked sedan ({car_mass:.0} kg): {:.2} N·s, its speed changed {:.4} m/s",
        fist_impulse(car_mass),
        (v1 - v0).length()
    );
}

const FIST_MASS_SPEED: f32 = crate::hands::FIST_MASS * crate::hands::FIST_SPEED;

/// A dynamic box of `kg` on the floor at `at`, half a metre a side.
fn crate_at(g: &mut Game, at: Vec3, kg: f32) -> BodyId {
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.25, 0.25, 0.25)).unwrap(),
            &BodySettings::new_dynamic()
                .position(RVec3::new(at.x, 0.26, at.z))
                .mass(kg)
                .friction(0.6),
        )
        .unwrap()
}

/// A zombie dead at `at`: its motors off and its brain gone, pushed over, lying 2 s on; its index.
fn dead_zombie(g: &mut Game, at: Vec3) -> usize {
    g.spawn_zombie(at, 0.0).expect("a zombie");
    let z = g.zombies.len() - 1;
    if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
        r.stop_motors();
    }
    g.zombies[z].brain = None;
    g.zombies[z].settle = 0;
    let chest = g.zombies[z].body.parts[h::CHEST];
    let c = pose(&g.world, chest).unwrap().0;
    g.knock(chest, c, Vec3::new(30.0, 0.0, 0.0));
    steps(g, 120);
    z
}

/// D-172, and its addition (each hand its own): boxes taken in one hand (the left) and in both; a
/// dead zombie dragged by its forearm in one hand and in both, walking backwards; let go.
#[test]
fn the_grab_holds_with_your_strength() {
    for (kg, both) in [
        (30.0f32, false),
        (60.0, false),
        (60.0, true),
        (90.0, true),
        (150.0, true),
    ] {
        let mut g = floor(1);
        stand_at(&mut g, 0, AT, 0.0);
        let b = crate_at(&mut g, AT - Vec3::Z * 1.2, kg);
        steps(&mut g, 10);
        aim(&mut g, 0, AT + Vec3::new(0.0, 0.4, -1.0));
        g.players[0].input.grab = true;
        steps(&mut g, 20);
        if both {
            g.players[0].input.rgrab = true;
            steps(&mut g, 20);
        }
        let hands = g.players[0].bare.hands;
        let held = hands[0].held == Some(b) && (!both || hands[1].held == Some(b));
        let point = hands[0].point;
        // (looking a little down ahead, a second)
        g.players[0].input.pitch = -0.3;
        steps(&mut g, 60);
        let y = pose(&g.world, b).unwrap().0.y;
        println!(
            "GRAB a {kg:.0} kg box in {}: held {held}, {}; its middle {y:.2} m up after 1 s (on the floor 0.25)",
            if both { "both hands" } else { "the left hand" },
            if point {
                "by its point"
            } else {
                "carried by its middle"
            }
        );
        assert!(held, "the {kg} kg box taken");
        if kg <= 30.0 {
            assert!(!point && y > 1.0, "carried in one hand");
        }
        // (let go)
        g.players[0].input.grab = false;
        g.players[0].input.rgrab = false;
        steps(&mut g, 2);
        assert!(g.players[0].held.is_none(), "let go");
    }
    // a dead zombie dragged by its right forearm, walking backwards 3 s, in one hand and in both
    let mut rows = Vec::new();
    for both in [false, true] {
        let mut g = floor(1);
        stand_at(&mut g, 0, AT, 0.0);
        let z = dead_zombie(&mut g, AT - Vec3::Z * 1.6);
        let parts = g.zombies[z].body.parts.clone();
        let mass: f32 = parts
            .iter()
            .filter_map(|&b| g.world.body(b).ok().and_then(|b| b.mass()))
            .sum();
        let arm = State::read(&g.world, &g.zombies[z].body).pos[h::FOREARM_R];
        stand_at(&mut g, 0, arm.with_y(0.0) + Vec3::Z * 1.0, 0.0);
        steps(&mut g, 5);
        let arm = State::read(&g.world, &g.zombies[z].body).pos[h::FOREARM_R];
        aim(&mut g, 0, arm);
        g.players[0].input.grab = true;
        steps(&mut g, 20);
        if both {
            // (the right on it too, looking at it where it is as it comes up)
            g.players[0].input.rgrab = true;
            for _ in 0..20 {
                let arm = State::read(&g.world, &g.zombies[z].body).pos[h::FOREARM_R];
                aim(&mut g, 0, arm);
                g.step();
            }
        }
        let hands = g.players[0].bare.hands;
        let took = hands[0].held == Some(parts[h::FOREARM_R])
            && hands[0].point
            && (!both || hands[1].held.is_some());
        let from = pelvis(&g, z).0;
        let mut most_up = 0.0f32;
        g.players[0].input.f = -1.0;
        let mut held_secs = 0.0;
        for _ in 0..180 {
            g.step();
            if g.players[0].held.is_some() {
                held_secs += DT;
            }
            most_up = most_up.max(State::read(&g.world, &g.zombies[z].body).pos[h::FOREARM_R].y);
        }
        g.players[0].input.f = 0.0;
        let dragged = (pelvis(&g, z).0 - from).with_y(0.0).length();
        println!(
            "GRAB a dead zombie ({mass:.0} kg) by its forearm in {}: took it {took}; walking backwards \
             3 s it was held {held_secs:.2} s, its pelvis dragged {dragged:.2} m, its forearm at most \
             {most_up:.2} m up",
            if both { "both hands" } else { "the left hand" }
        );
        assert!(took, "the forearm taken by its point");
        assert!(dragged > 0.5, "dragged {dragged:.2} m");
        rows.push(dragged);
    }
    assert!(
        rows[0] < rows[1],
        "one hand drags slower than two: {rows:?}"
    );
}

/// The sedan made again at `at`, facing +z, parked; its slot.
fn sedan_at(g: &mut Game, at: Vec3) -> usize {
    model_at(g, "sedan", at)
}

fn model_at(g: &mut Game, model: &'static str, at: Vec3) -> usize {
    if !g.vehs.iter().any(|v| v.model == model) {
        g.step();
    }
    let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle(model, file, group, at, 0.0, false, None)
        .unwrap();
    slot
}

/// Player `k` stood 1.1 m out from car `slot`'s seat `seat` (none: the driver's), looking at its
/// door's middle.
fn at_the_door(g: &mut Game, k: usize, slot: usize, seat: Option<usize>) {
    let car = Car::Jolt(slot);
    let (cp, cr) = g.car_pose(car).unwrap();
    let door = g.door_at(car, seat);
    let out = cr.inverse() * (door - cp);
    let stand = cp + cr * Vec3::new(out.x + out.x.signum() * 1.0, 0.0, out.z);
    stand_at(g, k, stand.with_y(0.05), 0.0);
    steps(g, 3);
    g.look_at(k, door);
}

/// Player `k` stood 1 m out from car `slot`'s door `i`'s opening (the door's middle as it hung shut),
/// on its side.
fn in_the_doorway(g: &mut Game, k: usize, slot: usize, i: usize) {
    let (cp, cr) = g.car_pose(Car::Jolt(slot)).unwrap();
    let at = g.vehs[slot].built.panels[i].at;
    let stand = cp + cr * Vec3::new(at.x + at.x.signum() * 1.0, 0.0, at.z);
    stand_at(g, k, stand.with_y(0.05), 0.0);
    steps(g, 3);
}

fn door_angle(g: &Game, slot: usize, i: usize) -> f32 {
    g.vehs[slot].built.panels[i]
        .hinge_angle(&g.world)
        .unwrap_or(0.0)
        .to_degrees()
}

/// D-172: E on the sedan's shut driver's door opens it on its hinge; E again gets you in, your body
/// brought into the seat over half a second; the door swung shut and latched behind you; E out by it,
/// and it opens and stays open. Which cars have doors to open.
#[test]
fn e_opens_the_door_and_again_gets_you_in() {
    // the cars with doors that open: a latched hinged door at the driver's seat
    let mut g = floor(1);
    let mut with: Vec<&str> = Vec::new();
    let mut without: Vec<&str> = Vec::new();
    let models: Vec<&'static str> = g.vehs.iter().map(|v| v.model).collect();
    let mut seen = std::collections::BTreeSet::new();
    for (slot, m) in models.into_iter().enumerate() {
        if !seen.insert(m) {
            continue;
        }
        if g.seat_door(slot, None).is_some() {
            with.push(m);
        } else {
            without.push(m);
        }
    }
    println!("DOORS that open by E: {with:?}; none: {without:?}");
    let slot = sedan_at(&mut g, AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    at_the_door(&mut g, 0, slot, None);
    let door = g.seat_door(slot, None).expect("the driver's door");
    assert!(g.door_shut(slot, door), "shut to begin with");
    assert_eq!(
        g.usable(0),
        Some(crate::usable::Use::CarDoor { slot, panel: door }),
        "E on the shut door opens it"
    );
    g.events.clear();
    crate::seats::tests::press_e(&mut g, 0);
    let opened = g.events.iter().any(|e| e["k"] == "door_open");
    let mut angles = Vec::new();
    for t in 1..=60 {
        g.step();
        if [15, 30, 60].contains(&t) {
            angles.push(door_angle(&g, slot, door));
        }
    }
    println!("DOOR the sedan's driver's door after E: {angles:.1?} degrees at 0.25, 0.5, 1 s");
    assert!(opened && !g.door_shut(slot, door));
    assert!(angles[2].abs() > 45.0, "swung open: {angles:?}");
    assert!(g.players[0].mode == Mode::Walk, "the first E only opens it");
    // E again: in, eased
    g.look_at(0, g.door_at(Car::Jolt(slot), None));
    assert!(matches!(
        g.usable(0),
        Some(crate::usable::Use::Drive { slot: s, door: None }) if s == slot
    ));
    let stood = g.players[0].stride.pose.as_ref().unwrap()[h::CHEST].0;
    crate::seats::tests::press_e(&mut g, 0);
    assert!(
        g.players[0].mode == Mode::Drive { veh: slot },
        "E again: in"
    );
    let mut chest = Vec::new();
    let mut acts = Vec::new();
    for t in 0..=40 {
        if [0, 8, 15, 23, 29, 40].contains(&t) {
            chest.push(g.players[0].stride.pose.as_ref().unwrap()[h::CHEST].0);
            acts.push(g.players[0].hands.act & 15);
        }
        g.step();
    }
    let seated = *chest.last().unwrap();
    let way: Vec<f32> = chest
        .iter()
        .map(|c| 1.0 - c.distance(seated) / stood.distance(seated).max(1e-3))
        .collect();
    println!(
        "ENTRY the chest from where it stood ({:.2} m from the seat): {:.2?} of the way at 0, 0.13, 0.25, \
         0.38, 0.48, 0.67 s; the hands' act {acts:?} (12 getting in)",
        stood.distance(seated),
        way
    );
    assert!(
        way[0] < 0.25 && way[2] > 0.3 && way[2] < 0.8,
        "brought in over half a second: {way:?}"
    );
    assert_eq!(acts[0], crate::arms::ENTER);
    assert_ne!(acts[5], crate::arms::ENTER);
    // the door shut and latched behind you
    let mut shut_at = None;
    for t in 0..180 {
        if g.door_shut(slot, door) {
            shut_at = Some(t);
            break;
        }
        g.step();
    }
    println!(
        "DOOR latched again {:?} ticks after the entry ended",
        shut_at
    );
    assert!(shut_at.is_some(), "the door swung shut and latched");
    // out by E: the door opens, and swings shut behind you
    steps(&mut g, 30);
    g.out_by_door(0);
    assert!(g.players[0].mode == Mode::Walk);
    steps(&mut g, 45);
    let open = door_angle(&g, slot, door);
    let mut shut_out = None;
    for t in 45..300 {
        if g.door_shut(slot, door) {
            shut_out = Some(t);
            break;
        }
        g.step();
    }
    println!(
        "DOOR out by E: the door at {open:.1} degrees 0.75 s on, latched again {shut_out:?} ticks on"
    );
    assert!(open.abs() > 30.0, "opened getting out");
    assert!(shut_out.is_some(), "shut again behind you");
}

/// D-172: someone in the seat is never moved by E: the door opens, E again does nothing; held by the
/// collar (their seat's body) and pulled away from, they come out, thrown from the seat as a crash
/// throws them; then E gets you in. The gravity wand pulls one out at once.
#[test]
fn an_occupied_seat_is_never_emptied_by_e() {
    let mut g = floor(2);
    let slot = sedan_at(&mut g, AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    g.enter_vehicle(1, slot).expect("player 1 in");
    steps(&mut g, 30);
    assert_eq!(
        g.seat_occupant(Car::Jolt(slot), None),
        Some(Occupant::Player(g.players[1].id))
    );
    at_the_door(&mut g, 0, slot, None);
    let door = g.seat_door(slot, None).unwrap();
    crate::seats::tests::press_e(&mut g, 0);
    steps(&mut g, 45);
    assert!(!g.door_shut(slot, door), "E opened the occupied car's door");
    g.look_at(0, g.door_at(Car::Jolt(slot), None));
    let offered = g.usable(0);
    crate::seats::tests::press_e(&mut g, 0);
    steps(&mut g, 5);
    assert_eq!(offered, None, "nothing for E at a taken seat");
    assert!(
        g.players[1].mode == Mode::Drive { veh: slot },
        "E never empties it"
    );
    assert!(g.players[0].mode == Mode::Walk);
    // by the collar: their shoulder as it is drawn, through the open door from before its opening
    let seat = g.vehs[slot].seat.as_ref().unwrap().body;
    in_the_doorway(&mut g, 0, slot, door);
    let collar = g.players[1].stride.pose.as_ref().unwrap()[h::FOREARM_L].0;
    aim(&mut g, 0, collar);
    g.players[0].input.grab = true;
    steps(&mut g, 16);
    let took = g.players[0].held == Some(seat);
    // pulled away: stepping back from the car
    let (cp, cr) = g.car_pose(Car::Jolt(slot)).unwrap();
    let away = (cr * Vec3::X).with_y(0.0).normalize();
    let mut out_at = None;
    for t in 0..120 {
        let me = feet(&g, 0);
        let d = me - cp;
        let f = d.with_y(0.0).normalize();
        // (walking straight out from the car, looking at what the hand holds)
        let yaw = g.players[0].input.yaw;
        let back = -Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        g.players[0].input.f = if back.dot(f) > 0.0 { -1.0 } else { 1.0 };
        let _ = away;
        g.step();
        if out_at.is_none() && matches!(g.players[1].mode, Mode::Thrown { .. }) {
            out_at = Some(t);
        }
        if out_at.is_some_and(|o| t > o + 30) {
            break;
        }
    }
    g.players[0].input.f = 0.0;
    g.players[0].input.grab = false;
    let still_held_after = g.players[0].held.is_some();
    println!(
        "PULL the driver: taken by the collar {took}; out after {:?} ticks of pulling; the seat free {}",
        out_at,
        g.seat_free(Car::Jolt(slot), None)
    );
    assert!(took, "the hand took the seated driver");
    assert!(out_at.is_some(), "pulled out");
    assert!(g.seat_free(Car::Jolt(slot), None));
    let _ = still_held_after;
    // then E: in
    steps(&mut g, 30);
    at_the_door(&mut g, 0, slot, None);
    crate::seats::tests::press_e(&mut g, 0);
    if g.players[0].mode == Mode::Walk {
        // (its door swung to while you pulled: E opens it, E again)
        steps(&mut g, 20);
        g.look_at(0, g.door_at(Car::Jolt(slot), None));
        crate::seats::tests::press_e(&mut g, 0);
    }
    assert!(
        g.players[0].mode == Mode::Drive { veh: slot },
        "then E gets you in"
    );
    // the gravity wand: player 0 out, player 1 back at the wheel after getting up
    steps(&mut g, 400);
    let mut g = floor(2);
    let slot = sedan_at(&mut g, AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    g.enter_vehicle(1, slot).expect("player 1 in");
    steps(&mut g, 30);
    at_the_door(&mut g, 0, slot, None);
    crate::seats::tests::press_e(&mut g, 0);
    steps(&mut g, 45);
    g.give_wand(0, crate::Tool::Beam);
    g.players[0].slot = 3;
    g.players[0].input.slot = 3;
    steps(&mut g, 2);
    let seat = g.vehs[slot].seat.as_ref().unwrap().body;
    let door = g.seat_door(slot, None).unwrap();
    in_the_doorway(&mut g, 0, slot, door);
    let collar = g.players[1].stride.pose.as_ref().unwrap()[h::FOREARM_L].0;
    aim(&mut g, 0, collar);
    g.players[0].input.grab = true;
    let mut out_at = None;
    for t in 0..40 {
        g.step();
        if out_at.is_none() && matches!(g.players[1].mode, Mode::Thrown { .. }) {
            out_at = Some(t);
        }
    }
    let held = g.players[0].held == Some(seat);
    println!(
        "PULL by the gravity wand: out after {out_at:?} ticks of the button held; held by it {held}"
    );
    assert!(
        out_at.is_some() && held,
        "the wand pulled them out and holds them"
    );
}

/// D-172's 1 with one gun a player (D-174): 1 again goes from the gun to the bare hands, the gun put
/// away (worn: drawn on the body for the others), and back; what the hands held let go as the gun
/// comes out.
#[test]
fn one_goes_between_the_gun_and_the_hands() {
    use crate::guns::{Gun, Kind};
    for kind in Kind::ALL {
        let mut g = floor(1);
        g.players[0].gun = Some(Gun::full(kind));
        g.players[0].slot = 1;
        g.players[0].input.slot = 1;
        steps(&mut g, 2);
        let mut seen = Vec::new();
        for _ in 0..4 {
            let p = &g.players[0];
            seen.push((
                crate::arms::held_code(1, p.gun, None),
                p.arms.slung.map(|g| g.kind.spec().tool),
                g.wears(0).0,
            ));
            g.players[0].input.swaps += 1;
            steps(&mut g, 2);
        }
        let code = kind.spec().tool;
        println!(
            "ONE {}: on each press of 1 (in hand, put away, worn): {seen:?}",
            kind.spec().name
        );
        assert_eq!(
            seen,
            vec![
                (code, None, 0),
                (0, Some(code), code),
                (code, None, 0),
                (0, Some(code), code)
            ]
        );
    }
}

/// D-172: a car with no doors is got into by one E, as before (the jeep).
#[test]
fn a_doorless_car_is_one_e() {
    let mut g = floor(1);
    let slot = model_at(&mut g, "jeep", AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    assert!(g.seat_door(slot, None).is_none());
    at_the_door(&mut g, 0, slot, None);
    crate::seats::tests::press_e(&mut g, 0);
    assert!(g.players[0].mode == Mode::Drive { veh: slot });
}

/// D-172's measure: a punch's impulse at a standing zombie's chest for three fists (kg and m/s: an
/// Olympic boxer's mean 2.9 kg at 9.1 m/s, Walilko 2005, and above), each at six zombies a few ticks
/// apart in their walk: how far back each went 0.5 s on against the same zombie left alone, and
/// how many fell.
#[test]
#[ignore = "a measure: cargo test punch_measured -- --ignored --nocapture"]
fn punch_measured() {
    for (fm, fv) in [(3.0f32, 8.0f32), (2.9, 9.1), (4.0, 9.0), (5.0, 9.0)] {
        let mut rows = Vec::new();
        for wait in [12usize, 16, 20, 24, 28, 32] {
            let mut one = |punch: bool| {
                let mut g = floor(1);
                stand_at(&mut g, 0, AT, 0.0);
                g.spawn_zombie(AT - Vec3::Z * 1.0, 0.0).expect("a zombie");
                let z = g.zombies.len() - 1;
                steps(&mut g, wait);
                let part = g.zombies[z].body.parts[h::CHEST];
                let chest = pose(&g.world, part).unwrap().0;
                let look = (chest - eye(&g, 0)).normalize();
                let m = g.struck_mass_for_test(part);
                let j = fm * fv * m / (fm + m);
                let start = pelvis(&g, z).0;
                if punch {
                    g.knock(part, chest, look * j);
                }
                let flat = look.with_y(0.0).normalize();
                let (mut back, mut fell) = (0.0f32, false);
                for t in 0..120 {
                    g.step();
                    let (p, _) = pelvis(&g, z);
                    if t == 30 {
                        back = (p - start).dot(flat);
                    }
                    fell |= p.y < 0.55;
                }
                (j, back, fell)
            };
            let (j, back, fell) = one(true);
            let (_, alone, fell0) = one(false);
            rows.push((j, back - alone, fell, fell0));
        }
        let fell = rows.iter().filter(|r| r.2).count();
        let fell0 = rows.iter().filter(|r| r.3).count();
        let backs: Vec<f32> = rows.iter().map(|r| r.1).collect();
        println!(
            "PUNCH {fm} kg at {fv} m/s: {:.1} N·s at the chest; back 0.5 s on, against left alone: \
             {backs:.2?} m; fell {fell} of 6 (left alone {fell0})",
            rows[0].0
        );
    }
}

/// A tap of the right button by player `k`: down a tick, then up (the right hand's jab).
fn rtap(g: &mut Game, k: usize) {
    g.players[k].input.rgrab = true;
    g.players[k].input.rclicks += 1;
    g.step();
    g.players[k].input.rgrab = false;
    g.step();
}

/// D-172's addition: the left hand holds a live zombie; the right jabs it while the left holds on.
#[test]
fn one_hand_holds_a_zombie_the_other_jabs_it() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT, 0.0);
    g.spawn_zombie(AT - Vec3::Z * 0.95, 0.0).expect("a zombie");
    let z = g.zombies.len() - 1;
    steps(&mut g, 10);
    let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
    aim(&mut g, 0, chest);
    g.players[0].input.grab = true;
    steps(&mut g, 14);
    let left = g.players[0].bare.hands[0];
    let holds = left.held.is_some_and(|b| g.zombie_of(b) == Some(z));
    let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
    aim(&mut g, 0, chest);
    let before = State::read(&g.world, &g.zombies[z].body).vel[h::CHEST];
    g.events.clear();
    rtap(&mut g, 0);
    steps(&mut g, 6);
    let after = State::read(&g.world, &g.zombies[z].body).vel[h::CHEST];
    let jab = g.events.iter().find(|e| e["k"] == "punch").map(|e| {
        (
            e["hand"].as_str().unwrap_or("").to_string(),
            e["what"].as_str().unwrap_or("").to_string(),
        )
    });
    let still = g.players[0].bare.hands[0]
        .held
        .is_some_and(|b| g.zombie_of(b) == Some(z));
    println!(
        "HOLD AND JAB: the left took the zombie {holds}; the right's jab {jab:?}, its chest's speed changed \
         {:.2} m/s; the left still holding {still}",
        (after - before).length()
    );
    assert!(holds, "the left hand holds the zombie");
    assert_eq!(
        jab,
        Some(("right".to_string(), "zombie".to_string())),
        "the right jabbed it"
    );
    assert!(still, "the left held on through the right's jab");
}

/// D-172's addition: each hand's jab comes from its own side: a light box on a post straight ahead
/// is pushed away from the hand that jabs it.
#[test]
fn each_hand_jabs_from_its_own_side() {
    let mut across = Vec::new();
    for s in 0..2usize {
        let mut g = floor(1);
        stand_at(&mut g, 0, AT, 0.0);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.1, 0.6, 0.1)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(AT.x, 0.6, AT.z - 0.7)),
            )
            .unwrap();
        let b = g
            .world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.1, 0.1, 0.1)).unwrap(),
                &BodySettings::new_dynamic()
                    .position(RVec3::new(AT.x, 1.31, AT.z - 0.7))
                    .mass(4.0)
                    .friction(0.6),
            )
            .unwrap();
        steps(&mut g, 10);
        aim(&mut g, 0, Vec3::new(AT.x, 1.31, AT.z - 0.7));
        g.events.clear();
        if s == 0 {
            tap(&mut g, 0);
        } else {
            rtap(&mut g, 0);
        }
        steps(&mut g, 6);
        let v = Vec3::from(g.world.body(b).unwrap().linear_velocity());
        let hand = g
            .events
            .iter()
            .find(|e| e["k"] == "punch")
            .and_then(|e| e["hand"].as_str().map(str::to_string));
        println!(
            "JAB SIDE: the {} hand's jab on a 4 kg box ahead: {hand:?}, the box at {:.2} m/s ahead and {:.2} m/s to the right",
            if s == 0 { "left" } else { "right" },
            -v.z,
            v.x
        );
        assert_eq!(hand.as_deref(), Some(if s == 0 { "left" } else { "right" }));
        across.push(v.x);
    }
    assert!(
        across[0] > 0.05 && across[1] < -0.05,
        "each from its own side: {across:?}"
    );
}

/// What the thing a throw is measured on is: a 30 kg crate on the floor, a zombie dead on it, or a
/// live one standing; where to look to take it, and its middle (the crate's, the zombie's pelvis).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thrown {
    Crate,
    Dead,
    Live,
}

/// The far floor with player 0 at `AT` facing -z and `what` before them; how to find it.
fn thrown_set(what: Thrown) -> (Game, Box<dyn Fn(&Game) -> Vec3>) {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT, 0.0);
    match what {
        Thrown::Crate => {
            let b = crate_at(&mut g, AT - Vec3::Z * 1.1, 30.0);
            steps(&mut g, 10);
            (g, Box::new(move |g: &Game| pose(&g.world, b).unwrap().0))
        }
        Thrown::Dead => {
            let z = dead_zombie(&mut g, AT - Vec3::Z * 1.4);
            (g, Box::new(move |g: &Game| pelvis(g, z).0))
        }
        Thrown::Live => {
            g.spawn_zombie(AT - Vec3::Z * 1.2, 0.0).expect("a zombie");
            let z = g.zombies.len() - 1;
            steps(&mut g, 10);
            (g, Box::new(move |g: &Game| pelvis(g, z).0))
        }
    }
}

/// Where to take `what`: the crate's top, the dead's chest, the living's chest.
fn take_at(g: &Game, what: Thrown, middle: Vec3) -> Vec3 {
    match what {
        Thrown::Crate => middle + Vec3::Y * 0.2,
        _ => {
            let z = g.zombies.len() - 1;
            State::read(&g.world, &g.zombies[z].body).pos[h::CHEST]
        }
    }
}

/// `what` taken and thrown ahead about level: by both hands (the left let go first, looking a little
/// down, their throw tipped up), or by the gravity wand's grab and a right click (its least fling,
/// looking level). The speed given (hands) and how far its
/// middle went along the ground from where it was at the throw to where it lay 4 s on (m).
fn throw_measure(what: Thrown, wand: bool) -> (f32, f32) {
    let (mut g, middle) = thrown_set(what);
    if wand {
        g.give_wand(0, crate::Tool::Beam);
        g.players[0].slot = 3;
        g.players[0].input.slot = 3;
        steps(&mut g, 2);
    }
    let at = take_at(&g, what, middle(&g));
    aim(&mut g, 0, at);
    g.players[0].input.grab = true;
    steps(&mut g, 16);
    if !wand {
        g.players[0].input.rgrab = true;
        steps(&mut g, 16);
    }
    // (looking a little down ahead, the hands bring it up before you as far as they can, their throw
    // tipped up from there; the wand, which flings along your look, held level before you)
    g.players[0].input.pitch = if wand { 0.0 } else { -0.3 };
    steps(&mut g, 20);
    let from = middle(&g);
    g.events.clear();
    if wand {
        g.players[0].input.throws += 1;
        g.step();
    } else {
        g.players[0].input.grab = false;
        g.step();
        g.players[0].input.rgrab = false;
    }
    let throw = g.events.iter().find(|e| e["k"] == "throw").cloned();
    steps(&mut g, 240);
    let went = (middle(&g) - from).with_y(0.0).length();
    assert!(
        throw.is_some(),
        "{what:?} thrown ({})",
        if wand { "the wand" } else { "both hands" }
    );
    let speed = throw.and_then(|e| e["speed"].as_f64()).unwrap_or(0.0) as f32;
    (speed, went)
}

/// D-172's addition: both hands on one thing, the first let go throws it, clearly less far than the
/// gravity wand's least fling of the same thing: a crate, a dead zombie, a live one.
#[test]
fn both_hands_throw_it_less_far_than_the_wand() {
    let ft = |m: f32| m * 3.281;
    for what in [Thrown::Crate, Thrown::Dead, Thrown::Live] {
        let (speed, hands) = throw_measure(what, false);
        let (_, wand) = throw_measure(what, true);
        println!(
            "THROW {what:?}: both hands at {speed:.2} m/s, {hands:.2} m ({:.0} ft); the gravity wand's least fling {wand:.2} m ({:.0} ft)",
            ft(hands),
            ft(wand)
        );
        assert!(hands > 0.5, "{what:?}: thrown, {hands:.2} m");
        assert!(
            hands < wand / 2.0,
            "{what:?}: {hands:.2} m, the wand {wand:.2} m"
        );
    }
}

/// D-172's addition (the owner: "you should be able to pull people out of cars with just your
/// hands"): one hand pulls a body left dead in a parked sedan's driver's seat (D-171) out through
/// its open door, as it pulls a living driver; then the seat is free.
#[test]
fn one_hand_pulls_the_dead_out_of_a_seat() {
    let mut g = floor(2);
    let slot = sedan_at(&mut g, AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    g.enter_vehicle(1, slot).expect("player 1 in");
    steps(&mut g, 30);
    g.kill_aboard(1, crate::stats::Cause::Car);
    steps(&mut g, 60);
    let car = Car::Jolt(slot);
    let body = match g.seat_occupant(car, None) {
        Some(Occupant::Body(b)) => b,
        other => panic!("a body in the seat: {other:?}"),
    };
    at_the_door(&mut g, 0, slot, None);
    crate::seats::tests::press_e(&mut g, 0);
    steps(&mut g, 45);
    let door = g.seat_door(slot, None).unwrap();
    in_the_doorway(&mut g, 0, slot, door);
    // (by its front, through the opening: the seat it slumps in is behind the door's)
    let (c, r) = pose(&g.world, body).unwrap();
    aim(&mut g, 0, c + r * Vec3::new(0.0, 0.05, 0.16));
    g.players[0].input.grab = true;
    steps(&mut g, 16);
    let took = g.players[0].bare.hands[0].held == Some(body);
    let (cp, _) = g.car_pose(car).unwrap();
    let mut out_at = None;
    for t in 0..150 {
        let f = (feet(&g, 0) - cp).with_y(0.0).normalize();
        let yaw = g.players[0].input.yaw;
        let back = -Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        g.players[0].input.f = if back.dot(f) > 0.0 { -1.0 } else { 1.0 };
        g.step();
        if out_at.is_none() && g.seat_free(car, None) {
            out_at = Some(t);
        }
    }
    g.players[0].input.f = 0.0;
    let held = g.players[0].bare.hands[0].held.is_some();
    println!(
        "PULL the dead in one hand: taken {took}; out after {out_at:?} ticks of pulling; still in the hand {held}"
    );
    assert!(took, "the hand took the body in the seat");
    assert!(out_at.is_some(), "pulled out, the seat free");
}

/// D-172's addition: the cyber truck's front doorways are cut out of its hull, closed only by its
/// doors: shut, a hand reaches nobody in it (D-86's seal); open, a hand takes its driver through the
/// doorway and pulls them out.
#[test]
fn a_hand_reaches_into_the_cyber_truck_only_through_its_open_door() {
    let mut g = floor(2);
    let slot = model_at(&mut g, "cyber", AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    g.enter_vehicle(1, slot).expect("player 1 in");
    steps(&mut g, 30);
    let car = Car::Jolt(slot);
    let door = g
        .seat_door(slot, None)
        .expect("the cyber truck's driver's door");
    let _ = door;
    let reach = |g: &mut Game| {
        // (1.9 m out from its middle, a little behind the doorway, clear of the door as it swings
        // out ahead; looking in at the driver's middle, under the beltline)
        let (cp, cr) = g.car_pose(car).unwrap();
        stand_at(g, 0, (cp + cr * Vec3::new(1.9, 0.0, 0.1)).with_y(0.05), 0.0);
        steps(g, 3);
        let at = g.players[1].stride.pose.as_ref().unwrap()[h::ABDOMEN].0;
        aim(g, 0, at);
        g.players[0].input.grab = true;
        steps(g, 16);
        let took = g.players[0].bare.hands[0].held;
        let seat = g.vehs[slot].seat.as_ref().map(|s| s.body);
        let what = took.map(|b| {
            if b == g.vehs[slot].built.chassis {
                "the hull".to_string()
            } else if let Some(p) = g.vehs[slot].built.panels.iter().find(|p| p.body == b) {
                p.id.clone()
            } else if Some(b) == seat {
                "the driver".to_string()
            } else {
                format!("{b:?}")
            }
        });
        (what, took.is_some() && took == seat)
    };
    let (shut_took, shut_driver) = reach(&mut g);
    g.players[0].input.grab = false;
    steps(&mut g, 4);
    let sealed = g.doors_all_shut(slot);
    // open: E at its door
    at_the_door(&mut g, 0, slot, None);
    crate::seats::tests::press_e(&mut g, 0);
    steps(&mut g, 45);
    let (open_took, open_driver) = reach(&mut g);
    let (cp, _) = g.car_pose(car).unwrap();
    let mut out_at = None;
    for t in 0..150 {
        let f = (feet(&g, 0) - cp).with_y(0.0).normalize();
        let yaw = g.players[0].input.yaw;
        let back = -Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        g.players[0].input.f = if back.dot(f) > 0.0 { -1.0 } else { 1.0 };
        g.step();
        if out_at.is_none() && matches!(g.players[1].mode, Mode::Thrown { .. }) {
            out_at = Some(t);
        }
    }
    g.players[0].input.f = 0.0;
    println!(
        "CYBER doorway: shut (sealed {sealed}), the hand took {shut_took:?}, the driver {shut_driver}; \
         open, the hand took the driver {open_driver} ({open_took:?}), out after {out_at:?} ticks of pulling"
    );
    assert!(sealed && !shut_driver, "shut, nobody in it reached");
    assert!(
        open_driver,
        "open, the hand takes the driver through the doorway"
    );
    assert!(out_at.is_some(), "pulled out of the cyber truck");
}
