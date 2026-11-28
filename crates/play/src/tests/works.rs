//! The works yard's machines (D-142): the bulldozer's blade on its levers, its turning on the spot,
//! what it pushes; the machines at their homes and coming back; their measures. The measures are
//! ignored and print (`WORKS ...`); the tests assert.

use super::busroll::at_the_wheel;
use super::*;
use crate::works::{DOZER, KEY_LOWER, KEY_RAISE, ROLLER};

fn steps(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// The lowest point of panel `id` of vehicle `slot` over the ground (y), from its box as it stands.
fn lowest(g: &Game, slot: usize, id: &str) -> f32 {
    let v = &g.vehs[slot];
    let p = v.built.panels.iter().find(|p| p.id == id).unwrap();
    let half = Vec3::from(v.file.panels.iter().find(|q| q.id == id).unwrap().size) / 2.0;
    let (at, r) = pose(&g.world, p.body).unwrap();
    let mut low = f32::MAX;
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                low = low.min((at + r * (half * Vec3::new(sx, sy, sz))).y);
            }
        }
    }
    low
}

/// Where vehicle `slot`'s chassis is, which way it faces (degrees, 0 along +Z, 90 along +X) and
/// its speed (km/h).
fn place(g: &Game, slot: usize) -> (Vec3, f32, f32) {
    let b = g.world.body(g.vehs[slot].built.chassis).unwrap();
    let (p, r) = (Vec3::from(b.position()), Quat::from(b.rotation()));
    let f = r * Vec3::Z;
    (
        p,
        f.x.atan2(f.z).to_degrees(),
        Vec3::from(b.linear_velocity()).length() * 3.6,
    )
}

/// The turn between two headings, degrees, −180 to 180.
fn turn(from: f32, to: f32) -> f32 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

/// A car of `model` parked `ahead` m in front of machine `slot`, turned `heading` degrees, on its
/// springs a second; its slot.
fn park_ahead(g: &mut Game, slot: usize, model: &'static str, ahead: f32, heading: f32) -> usize {
    park_ahead_with(g, slot, model, ahead, heading, true)
}

/// `park_ahead`, its cabin cage (D-202 step two) kept as its file has it or left out (`caged`).
fn park_ahead_with(
    g: &mut Game,
    slot: usize,
    model: &'static str,
    ahead: f32,
    heading: f32,
    caged: bool,
) -> usize {
    let (p, h, _) = place(g, slot);
    let r = Quat::from_rotation_y(h.to_radians());
    let at = (p + r * Vec3::Z * ahead).with_y(0.0);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    if !caged {
        file.cage = None;
    }
    let group = g.vehs.len() as u32 + 1;
    let car = g
        .spawn_vehicle(model, file, group, at, h + heading, false, None)
        .unwrap();
    steps(g, 1.0);
    car
}

/// The bulldozer's blade on its levers: X held raises it to its top stop, let go it holds; Z held
/// lowers it to its bottom stop (into the ground), X again back up.
#[test]
fn the_bulldozer_blade_rises_and_falls_on_its_levers() {
    let (mut g, slot) = at_the_wheel(DOZER);
    steps(&mut g, 1.0);
    let start = (
        g.tool_angle(slot, "blade").unwrap(),
        lowest(&g, slot, "blade"),
    );
    g.players[0].input.work = KEY_RAISE;
    steps(&mut g, 1.0);
    g.players[0].input.work = 0;
    steps(&mut g, 1.0);
    let part = (
        g.tool_angle(slot, "blade").unwrap(),
        lowest(&g, slot, "blade"),
    );
    steps(&mut g, 2.0);
    let held = g.tool_angle(slot, "blade").unwrap();
    g.players[0].input.work = KEY_RAISE;
    steps(&mut g, 4.0);
    let up = (
        g.tool_angle(slot, "blade").unwrap(),
        lowest(&g, slot, "blade"),
    );
    g.players[0].input.work = KEY_LOWER;
    steps(&mut g, 5.0);
    let down = (
        g.tool_angle(slot, "blade").unwrap(),
        lowest(&g, slot, "blade"),
    );
    let (body, _, _) = place(&g, slot);
    g.players[0].input.work = 0;
    println!(
        "WORKS BLADE: at {:.2}° its edge {:.3} m up; X 1 s, let go: {:.2}° ({:.3} m), 2 s on {held:.2}°; X 4 s: {:.2}° ({:.3} m); Z 5 s: {:.2}° ({:.3} m), the hull's middle {:.3} m up",
        start.0, start.1, part.0, part.1, up.0, up.1, down.0, down.1, body.y
    );
    assert!(start.1 > 0.0 && start.1 < 0.15, "its edge at the ground");
    assert!(part.0 > 5.0 && part.0 < 20.0, "partway up");
    assert!((held - part.0).abs() < 0.5, "held where it was let go");
    assert!(up.0 > 23.0 && up.1 > 1.0, "up");
    assert!(down.0 < -3.0, "down into the ground");
}

/// The bulldozer turns on the spot: stopped in first with the steering held over, its driver gives
/// it the throttle and its tracks turn against each other.
#[test]
fn the_bulldozer_turns_on_the_spot() {
    let (mut g, slot) = at_the_wheel(DOZER);
    steps(&mut g, 1.0);
    let (p0, h0, _) = place(&g, slot);
    g.players[0].input.s = 1.0;
    // (the heading added up a tick at a time: it may go round more than once)
    let (mut turned, mut h, mut most) = (0.0, h0, 0.0f32);
    for _ in 0..(6.0 / DT) as usize {
        g.step();
        let (p, now, _) = place(&g, slot);
        turned += turn(h, now);
        h = now;
        most = most.max((p - p0).with_y(0.0).length());
    }
    g.players[0].input.s = 0.0;
    println!(
        "WORKS PIVOT: the steering held right 6 s at a stop: turned {turned:.1}° ({:.1}°/s), its middle at most {most:.2} m from where it was",
        turned / 6.0
    );
    assert!(turned < -90.0, "turned right");
    assert!(most < 1.5, "on the spot");
}

/// The bulldozer, blade down, in first with W held, shoves a parked sedan side on along the floor.
#[test]
fn the_bulldozer_pushes_a_sedan() {
    let (mut g, slot) = at_the_wheel(DOZER);
    steps(&mut g, 1.0);
    let car = park_ahead(&mut g, slot, "sedan", 5.5, 90.0);
    let (c0, _, _) = place(&g, car);
    g.players[0].input.f = 1.0;
    steps(&mut g, 10.0);
    g.players[0].input.f = 0.0;
    let (c1, _, _) = place(&g, car);
    let (d1, _, kmh) = place(&g, slot);
    let shoved = (c1 - c0).with_y(0.0).length();
    println!(
        "WORKS PUSH SEDAN: 10 s of W in first: the sedan shoved {shoved:.2} m, the dozer at {kmh:.2} km/h, {:.2} m behind it",
        (c1 - d1).with_y(0.0).length()
    );
    assert!(shoved > 4.0, "shoved");
}

/// The machines stand in the works yard, parked, and come home as the plow does: driven off its
/// place, the bulldozer is made again there a minute after it is left.
#[test]
fn the_machines_wait_in_the_works_yard_and_come_home() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    for _ in 0..180 {
        g.step();
    }
    let yard = city::WORKS_YARD;
    let mut slots = Vec::new();
    for (model, _, at, heading, _) in city::WORKS {
        let i = g
            .city
            .homes
            .iter()
            .position(|h| h.model == model)
            .expect("its home");
        assert_eq!(g.city.homes[i].kind, city::HomeKind::Works);
        let slot = g.home_cars[i].expect("made at its home");
        let (p, h, _) = place(&g, slot);
        let off = (p - Vec3::new(at[0], p.y, at[1])).length();
        let v = &g.vehs[slot];
        let parked = v.ign.run == ignition::Run::Off;
        println!(
            "WORKS HOME {model}: slot {slot} of {}, {off:.3} m and {:.2}° off its place, parked {parked}",
            g.vehs.len(),
            turn(heading, h)
        );
        assert!(off < 0.3 && turn(heading, h).abs() < 1.0, "{model} at home");
        assert!(
            p.x > yard[0] && p.x < yard[2] && p.z > yard[1] && p.z < yard[3],
            "{model} in the yard"
        );
        assert!(parked, "{model} parked");
        slots.push((slot, i));
    }
    // (its lamps' lights, the town's, D-142's addition)
    let lit = g
        .city
        .lights
        .iter()
        .filter(|l| {
            l.x > yard[0] - 2.0 && l.x < yard[2] + 2.0 && l.z > yard[1] - 2.0 && l.z < yard[3] + 2.0
        })
        .count();
    println!("WORKS LIGHTS: {lit} of the town's lights over the yard");
    assert_eq!(lit, city::WORKS_LAMPS.len(), "its lamps lit");
    // (the last vehicles made, after the race track's car park's, but the pit garage's ready cars,
    // D-156, the stretch limo's two halves, D-155, the junk yard's second monster truck, D-147 (a
    // test's game makes no tow truck, and no cybercab, D-148, made after everything in a server), and
    // the roadster, D-145)
    let first = slots.iter().map(|s| s.0).min().unwrap();
    let yard = g
        .city
        .homes
        .iter()
        .filter(|h| h.kind == city::HomeKind::Yard)
        .count();
    assert_eq!(
        first,
        g.vehs.len() - slots.len() - crate::ready::SPOTS.len() - 2 - yard - 1,
        "made last of all but the pit garage's ready cars, the limo, the junk yard's and the roadster"
    );
    assert_eq!(g.vehs[g.vehs.len() - 1].model, crate::roadster::MODEL);
    // the bulldozer taken: driven off its place
    let (slot, i) = slots[0];
    let home = Vec3::from(g.city.homes[i].at);
    let c = g
        .comebacks
        .iter()
        .position(|c| {
            c.kind == crate::comeback::Kind::Car && c.at.distance(home.with_y(c.at.y)) < 0.5
        })
        .expect("its home watched");
    let made0 = g.comebacks[c].made;
    g.enter_running(0, slot).unwrap();
    g.players[0].input.f = 1.0;
    steps(&mut g, 12.0);
    g.players[0].input.f = 0.0;
    let away = (place(&g, slot).0 - home).with_y(0.0).length();
    g.out_by_door(0);
    let mut back = None;
    for t in 0..(75.0 / DT) as usize {
        g.step();
        if g.comebacks[c].made > made0 {
            back = Some(t as f32 * DT);
            break;
        }
    }
    let fresh = g.comebacks[c].home[0];
    let fresh_off = (place(&g, fresh).0 - home).with_y(0.0).length();
    println!(
        "WORKS COMEBACK: the bulldozer driven {away:.1} m off, a fresh one at home {back:?} s after it was left, {fresh_off:.3} m from its place"
    );
    assert!(away > 5.0, "driven off");
    assert!(back.is_some_and(|t| t > 50.0 && t < 70.0), "came back");
    assert!(fresh_off < 0.3, "at its place");
}

/// A zombie `ahead` m in front of machine `slot`, standing and facing it; its index.
fn zombie_ahead(g: &mut Game, slot: usize, ahead: f32) -> usize {
    let (p, h, _) = place(g, slot);
    let r = Quat::from_rotation_y(h.to_radians());
    let feet = (p + r * Vec3::Z * ahead).with_y(0.0);
    g.spawn_zombie_of(0, feet, (h + 180.0).to_radians())
        .unwrap();
    g.zombies.len() - 1
}

/// The steamroller in low, W held, at a zombie `ahead` m in its way, standing or dead on the ground:
/// what it bore on the body (N, the most), when it was dead and when flattened (s after W).
fn roller_over_zombie(dead: bool) -> (f32, Option<f32>, Option<f32>) {
    let (mut g, slot) = at_the_wheel(ROLLER);
    steps(&mut g, 1.0);
    let z = zombie_ahead(&mut g, slot, 8.0);
    if dead {
        if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
            r.stop_motors();
        }
        g.zombies[z].brain = None;
        steps(&mut g, 2.0);
    }
    let parts = g.zombies[z].body.parts.clone();
    let flats0 = g.flats.len();
    g.players[0].input.f = 1.0;
    let (mut most, mut dead_at, mut flat_at) = (0.0f32, None, None);
    for t in 0..(14.0 / DT) as usize {
        g.step();
        for (b, n, _) in g.vehicle_loads() {
            if parts.contains(&b) {
                most = most.max(n);
            }
        }
        let alive = g
            .zombies
            .iter()
            .position(|zb| zb.body.parts == parts)
            .is_some_and(|i| g.zombie_alive(i));
        if dead_at.is_none() && !alive {
            dead_at = Some(t as f32 * DT);
        }
        if flat_at.is_none() && g.flats.len() > flats0 {
            flat_at = Some(t as f32 * DT);
        }
    }
    (most, dead_at, flat_at)
}

/// The steamroller in low, W held, meets a zombie standing in its way: knocked down under its drum,
/// the drum's weight on it (more than `roadkill::FLATTEN`) flattens it, and it is dead (D-142's
/// addition: "steamroller shouldnt crush boxes, but should flatten zombies").
#[test]
fn the_steamroller_flattens_a_zombie_in_its_way() {
    let (most, dead_at, flat_at) = roller_over_zombie(false);
    println!(
        "WORKS ROLLER ZOMBIE: dead {dead_at:?} s after W, flattened {flat_at:?} s after W, the most the drum or a tyre bore on it {most:.0} N"
    );
    assert!(dead_at.is_some() && flat_at.is_some(), "flattened and dead");
    assert!(most > crate::roadkill::FLATTEN, "by its weight");
}

/// The same with a zombie dead on the ground: flattened.
#[test]
fn the_steamroller_flattens_the_dead() {
    let (most, _, flat_at) = roller_over_zombie(true);
    println!(
        "WORKS ROLLER DEAD: flattened {flat_at:?} s after W, the most the drum or a tyre bore on it {most:.0} N"
    );
    assert!(
        flat_at.is_some() && most > crate::roadkill::FLATTEN,
        "flattened"
    );
}

/// The steamroller in low, W held 14 s, at a town crate (a 1 m wooden box of 30 kg) 8 m ahead: it
/// shoves it along before its drum, upright and whole (nothing in the game breaks a crate), and does
/// not climb it.
#[test]
fn the_steamroller_shoves_a_crate_and_leaves_it_whole() {
    let (mut g, slot) = at_the_wheel(ROLLER);
    steps(&mut g, 1.0);
    let (p0, h, _) = place(&g, slot);
    let r = Quat::from_rotation_y(h.to_radians());
    let ahead = (p0 + r * Vec3::Z * 8.0).with_y(0.5);
    let c = super::smart::crate_at(&mut g, ahead, 30.0);
    steps(&mut g, 1.0);
    g.players[0].input.f = 1.0;
    let mut rise: f32 = 0.0;
    for _ in 0..(14.0 / DT) as usize {
        g.step();
        rise = rise.max(place(&g, slot).0.y - p0.y);
    }
    g.players[0].input.f = 0.0;
    let (cp, cr) = pose(&g.world, c).unwrap();
    let (p1, _, _) = place(&g, slot);
    let shoved = (cp - ahead).with_y(0.0).length();
    let before = (cp - p1).dot(r * Vec3::Z);
    // (on a face: one of its axes upright)
    let flat = [Vec3::X, Vec3::Y, Vec3::Z]
        .iter()
        .map(|&a| (cr * a).y.abs())
        .fold(0.0f32, f32::max);
    println!(
        "WORKS ROLLER CRATE: shoved {shoved:.2} m, {before:.2} m ahead of the roller's middle, resting on a face {flat:.2} (1 flat), {:.2} m up, the roller's frame up {rise:.2} m at most",
        cp.y
    );
    assert!(shoved > 5.0 && before > 3.0, "shoved before its drum");
    assert!(
        flat > 0.9 && cp.y < 0.7 && rise < 0.2,
        "on the ground, not climbed"
    );
}

/// The steamroller in low, W held, up the works yard's loading ramp and off its top onto a sedan
/// parked nose to it: its drum rolls over the bonnet onto the roof, whose welds give under its weight
/// (the game's rule for a panel, D-132). (On the flat it shoves a car along: its drum meets a car's
/// nose at its axle's height, square on.)
#[test]
fn the_steamroller_flattens_a_sedan() {
    roller_over_a_sedan(false);
}

/// The same with the sedan carrying its cabin cage (D-202 step two), as every sedan in the game
/// does. Ignored at the owner's word, 2026-11-28: "monster truck should crush the sedan, steam
/// roller optional, it might not be big enough". Measured (softcar2-on, the 1.10 sedan): plain, the
/// roof comes off 10.0 s after W and the roller goes on 27.2 m; caged, the roller stops on the cabin
/// at 15.6 m and the roof stays on, 29 of its 39 panels left.
#[test]
#[ignore = "the owner, 2026-11-28: steam roller optional over a caged sedan (D-202)"]
fn the_steamroller_flattens_a_caged_sedan() {
    roller_over_a_sedan(true);
}

/// `the_steamroller_flattens_a_sedan`, the sedan caged as the game has it or plain (its file's
/// `[cage]` left out).
fn roller_over_a_sedan(caged: bool) {
    let (mut g, slot) = at_the_wheel(ROLLER);
    steps(&mut g, 1.0);
    let (p, h, _) = place(&g, slot);
    let r = Quat::from_rotation_y(h.to_radians());
    g.make_ramp((p + r * Vec3::Z * 5.0).with_y(0.0), h).unwrap();
    let [_, slope, _, top] = crate::works::RAMP;
    let car = park_ahead_with(
        &mut g,
        slot,
        "sedan",
        5.0 + slope + top + 0.3 + 2.25,
        180.0,
        caged,
    );
    let panels0 = g.vehs[car]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_some())
        .count();
    let (start, _, _) = place(&g, slot);
    g.players[0].input.f = 1.0;
    let (mut top, mut roof_off) = (start.y, None);
    for t in 0..(20.0 / DT) as usize {
        g.step();
        top = top.max(place(&g, slot).0.y);
        let roof = g.vehs[car]
            .built
            .panels
            .iter()
            .find(|p| p.id == "roof")
            .is_some_and(|p| p.weld.is_some());
        if roof_off.is_none() && !roof {
            roof_off = Some(t as f32 * DT);
        }
    }
    g.players[0].input.f = 0.0;
    let panels1 = g.vehs[car]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_some())
        .count();
    let (end, _, _) = place(&g, slot);
    println!(
        "WORKS ROLLER SEDAN: the roller's frame rose {:.2} m at most; the sedan's roof off {roof_off:?} s after W; its panels on {panels0} before, {panels1} after; the roller {:.1} m on",
        top - start.y,
        (end - start).with_y(0.0).length()
    );
    assert!(top - start.y > 0.5, "up on the car");
    assert!(roof_off.is_some(), "its roof torn off");
}

// ------------------------------------------------------------------------------------- measures

/// Each wheel's place and what it carries (N).
fn wheel_loads<K: oxijolt::VehicleKind>(c: &oxijolt::VehicleRef<'_, K>) -> Vec<(Vec3, f32)> {
    (0..c.wheel_count())
        .filter_map(|i| {
            let w = c.wheel(i)?;
            let (p, _) = c.wheel_world_transform(i)?;
            Some((Vec3::new(p.x, p.y, p.z), w.suspension_lambda / DT))
        })
        .collect()
}

/// Machine `slot`'s size as it stands: its length, width and height over its bodies' boxes and its
/// wheels' cylinders (m); its mass (kg) and its centre of mass's height; and what its wheels carry,
/// the front pair's (the first `front` wheels) and the rest's (kN).
fn size_of(g: &Game, slot: usize, front: usize) -> ([f32; 3], f32, f32, f32, f32) {
    let v = &g.vehs[slot];
    let (cp, cr) = pose(&g.world, v.built.chassis).unwrap();
    let inv = cr.inverse();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut take = |p: Vec3| {
        let q = inv * (p - cp);
        lo = lo.min(q);
        hi = hi.max(q);
    };
    let corners = |at: Vec3, r: Quat, half: Vec3, take: &mut dyn FnMut(Vec3)| {
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    take(at + r * (half * Vec3::new(sx, sy, sz)));
                }
            }
        }
    };
    corners(cp, cr, Vec3::from(v.file.chassis.size) / 2.0, &mut take);
    let (mut mass, mut moment) = (0.0, 0.0);
    let cm = g.world.body(v.built.chassis).unwrap().mass().unwrap();
    mass += cm;
    moment += cm * (cp + cr * Vec3::from(v.file.chassis.centre_of_mass)).y;
    for p in v.built.panels.iter().filter(|p| p.weld.is_some()) {
        let f = v.file.panels.iter().find(|q| q.id == p.id).unwrap();
        let (at, r) = pose(&g.world, p.body).unwrap();
        corners(at, r, Vec3::from(f.size) / 2.0, &mut take);
        if let Some(m) = g.world.body(p.body).ok().and_then(|b| b.mass()) {
            mass += m;
            moment += m * at.y;
        }
    }
    let (mut ahead, mut behind) = (0.0, 0.0);
    let wheels = match v.built.vehicle {
        Ride::Car(id) => g
            .world
            .vehicle(id)
            .map(|c| wheel_loads(&c))
            .unwrap_or_default(),
        Ride::Tracked(id) => g
            .world
            .vehicle(id)
            .map(|c| wheel_loads(&c))
            .unwrap_or_default(),
        Ride::Bike(_) => Vec::new(),
    };
    for (i, (p, n)) in wheels.iter().enumerate() {
        let (r, w) = v.file.wheel_size(i);
        corners(*p, cr, Vec3::new(w / 2.0, r, r), &mut take);
        // (a wheel ahead of the frame's middle, or the first `front`)
        if (front == 0 && (inv * (*p - cp)).z > 0.0) || i < front {
            ahead += n;
        } else {
            behind += n;
        }
    }
    (
        // (its height over the floor it stands on, level: the floor's top at y = 0)
        [hi.z - lo.z, hi.x - lo.x, cp.y + hi.y],
        mass,
        moment / mass,
        ahead / 1000.0,
        behind / 1000.0,
    )
}

/// W held from a standstill, a gear up whenever the road turns its engine to its rated speed: the
/// speed after `secs`, the time to `marks` km/h; then S held from there, the distance to a stop.
fn pace_of(g: &mut Game, slot: usize, secs: f32, marks: &[f32]) -> String {
    let (start, _, _) = place(g, slot);
    let rated = g.vehs[slot].file.engine.rated.unwrap_or(f32::MAX);
    let top = g.vehs[slot].file.gearbox.ratios.len() as i32;
    let mut hit = vec![None; marks.len()];
    let mut wait = 0u32;
    let mut most: f32 = 0.0;
    for t in 0..(secs / DT) as usize {
        let v = &g.vehs[slot];
        let up = v.revs > rated * 0.98 && v.gear < top && wait == 0;
        g.players[0].input.f = if up { 0.0 } else { 1.0 };
        if up {
            g.players[0].input.ups += 1;
            wait = 40;
        }
        wait = wait.saturating_sub(1);
        g.step();
        let (_, _, kmh) = place(g, slot);
        most = most.max(kmh);
        for (k, m) in marks.iter().enumerate() {
            if hit[k].is_none() && kmh >= *m {
                hit[k] = Some(t as f32 * DT);
            }
        }
    }
    let (_, _, from) = place(g, slot);
    let (p0, _, _) = place(g, slot);
    g.players[0].input.f = -1.0;
    let mut stop = None;
    for t in 0..(10.0 / DT) as usize {
        g.step();
        if place(g, slot).2 < 0.3 {
            stop = Some(t as f32 * DT);
            break;
        }
    }
    g.players[0].input.f = 0.0;
    let (p1, _, _) = place(g, slot);
    format!(
        "{most:.2} km/h at most in {secs} s (gear {}), {} ; from {from:.2} km/h, S held: stopped {:.2} m on in {stop:?} s; {:.1} m travelled",
        g.vehs[slot].gear,
        marks
            .iter()
            .zip(&hit)
            .map(|(m, h)| format!("0 to {m} km/h {h:?} s"))
            .collect::<Vec<_>>()
            .join(", "),
        (p1 - p0).with_y(0.0).length(),
        (p1 - start).with_y(0.0).length()
    )
}

/// The wheel held over at a crawl in first: the circle its middle draws (m across).
fn circle_of(g: &mut Game, slot: usize) -> f32 {
    g.players[0].input.s = 1.0;
    g.players[0].input.f = 0.4;
    steps(g, 4.0);
    let mut pts = Vec::new();
    for _ in 0..(14.0 / DT) as usize {
        g.step();
        pts.push(place(g, slot).0.with_y(0.0));
    }
    g.players[0].input.s = 0.0;
    g.players[0].input.f = 0.0;
    // (the widest span between any two points of the path)
    let mut most: f32 = 0.0;
    for a in pts.iter().step_by(6) {
        for b in pts.iter().step_by(6) {
            most = most.max(a.distance(*b));
        }
    }
    most
}

/// The machines' figures as a magazine prints them: size, weight, where it stands, its pace, its
/// stopping and its circle.
#[test]
#[ignore = "a measure: cargo test -p play --release works_specs -- --ignored --nocapture"]
fn works_specs() {
    for (model, front, marks) in [
        (DOZER, 0, &[3.0f32, 6.0][..]),
        (ROLLER, 2, &[5.0, 10.0][..]),
    ] {
        let (mut g, slot) = at_the_wheel(model);
        steps(&mut g, 2.0);
        let (size, mass, com, ahead, behind) = size_of(&g, slot, front);
        let (body, _, _) = place(&g, slot);
        println!(
            "WORKS SPEC {model}: {:.2} m long, {:.2} wide, {:.2} high; {mass:.0} kg, its centre of mass {com:.3} m up, its frame's middle {:.3} m up; its front {} carry {ahead:.1} kN, the rest {behind:.1} kN ({:.1}% ahead)",
            size[0],
            size[1],
            size[2],
            body.y,
            if model == DOZER {
                "road wheels ahead of its middle"
            } else {
                "wheels"
            },
            100.0 * ahead / (ahead + behind)
        );
        println!("WORKS PACE {model}: {}", pace_of(&mut g, slot, 40.0, marks));
        let (mut g, slot) = at_the_wheel(model);
        steps(&mut g, 1.0);
        println!(
            "WORKS CIRCLE {model}: {:.2} m across its middle's path",
            circle_of(&mut g, slot)
        );
    }
}

/// The most the bulldozer shoves: a block of steel 2 m wide, 1 m deep and 1 m high on the floor
/// (its friction 0.6) in front of its blade, the blade down, W held in first 10 s; moved more than
/// a metre or not, halved between masses to the nearest 250 kg.
#[test]
#[ignore = "a measure: cargo test -p play --release works_dozer_push -- --ignored --nocapture"]
fn works_dozer_push() {
    let shove = |kg: f32| {
        let (mut g, slot) = at_the_wheel(DOZER);
        steps(&mut g, 1.0);
        let (p, h, _) = place(&g, slot);
        let r = Quat::from_rotation_y(h.to_radians());
        let at = (p + r * Vec3::Z * 3.2).with_y(0.5);
        let block = g
            .world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(1.0, 0.5, 0.5)).unwrap(),
                &BodySettings::new_dynamic()
                    .position(RVec3::new(at.x, at.y, at.z))
                    .rotation(r.into())
                    .mass(kg)
                    .friction(0.6),
            )
            .unwrap();
        steps(&mut g, 1.0);
        let b0 = pose(&g.world, block).unwrap().0;
        g.players[0].input.f = 1.0;
        steps(&mut g, 10.0);
        let moved = (pose(&g.world, block).unwrap().0 - b0).with_y(0.0).length();
        println!("WORKS SHOVE: {kg:.0} kg moved {moved:.2} m in 10 s");
        moved > 1.0
    };
    let (mut yes, mut no) = (1000.0f32, 40000.0f32);
    assert!(shove(yes));
    if shove(no) {
        println!("WORKS SHOVE: 40,000 kg moved");
        return;
    }
    while no - yes > 250.0 {
        let mid = ((yes + no) / 2.0 / 250.0).round() * 250.0;
        if shove(mid) {
            yes = mid;
        } else {
            no = mid;
        }
    }
    println!("WORKS SHOVE MOST: {yes:.0} kg moved, {no:.0} kg not");
}

/// The steamroller in low, W held 14 s, at what lies 8 m ahead: a town crate (a 1 m wooden box of
/// 30 kg), a zombie walking at it, one dead on the ground. What becomes of each, the most a tyre or
/// the drum bore on the body, and how high the roller's frame rose (D-142's addition).
#[test]
#[ignore = "a measure: cargo test -p play --release works_roller_over -- --ignored --nocapture"]
fn works_roller_over() {
    for what in ["crate", "walking", "dead"] {
        let (mut g, slot) = at_the_wheel(ROLLER);
        steps(&mut g, 1.0);
        let (p0, h, _) = place(&g, slot);
        let r = Quat::from_rotation_y(h.to_radians());
        let ahead = (p0 + r * Vec3::Z * 8.0).with_y(0.0);
        let flats0 = g.flats.len();
        let (mut crate_body, mut z) = (None, None);
        match what {
            "crate" => crate_body = Some(super::smart::crate_at(&mut g, ahead.with_y(0.5), 30.0)),
            _ => {
                g.spawn_zombie_of(0, ahead, (h + 180.0).to_radians())
                    .unwrap();
                let zi = g.zombies.len() - 1;
                if what == "dead" {
                    if let Ok(mut rr) = g.world.ragdoll_mut(g.zombies[zi].body.id) {
                        rr.stop_motors();
                    }
                    g.zombies[zi].brain = None;
                }
                z = Some((zi, g.zombies[zi].body.parts.clone()));
            }
        }
        steps(&mut g, 2.0);
        g.players[0].input.f = 1.0;
        let (mut most, mut rise, mut dead_at) = (0.0f32, 0.0f32, None);
        for t in 0..(14.0 / DT) as usize {
            g.step();
            rise = rise.max(place(&g, slot).0.y - p0.y);
            if let Some((zi, parts)) = &z {
                for (b, n, _) in g.vehicle_loads() {
                    if parts.contains(&b) {
                        most = most.max(n);
                    }
                }
                let alive = g
                    .zombies
                    .iter()
                    .position(|zb| zb.body.parts == *parts)
                    .is_some_and(|i| g.zombie_alive(i));
                let _ = zi;
                if dead_at.is_none() && !alive {
                    dead_at = Some(t as f32 * DT);
                }
            }
        }
        g.players[0].input.f = 0.0;
        let (p1, _, _) = place(&g, slot);
        let fwd = r * Vec3::Z;
        match what {
            "crate" => {
                let (c, cr) = pose(&g.world, crate_body.unwrap()).unwrap();
                println!(
                    "WORKS OVER crate: the crate {:.2} m from where it stood, {:.2} m ahead of the roller's middle at the end, its top {:.2} up (1 upright), {:.2} m up; the roller's frame rose {rise:.2} m at most, {:.1} m on",
                    (c - ahead).with_y(0.0).length(),
                    (c - p1).dot(fwd),
                    (cr * Vec3::Y).y,
                    c.y,
                    (p1 - p0).with_y(0.0).length()
                );
            }
            _ => {
                let (_, parts) = z.unwrap();
                let pelvis = pose(&g.world, parts[h::PELVIS]).map(|q| q.0);
                let still = pelvis.is_some();
                println!(
                    "WORKS OVER {what}: dead {dead_at:?} s after W; the most borne on it {most:.0} N; flattened {} (flat bodies {} before, {} after); its body still a body {still}, its pelvis {:?}; the roller's frame rose {rise:.2} m at most, {:.1} m on",
                    g.flats.len() > flats0,
                    flats0,
                    g.flats.len(),
                    pelvis.map(|q| format!(
                        "{:.2} m up, {:.2} m from where it lay",
                        q.y,
                        (q - ahead).with_y(0.0).length()
                    )),
                    (p1 - p0).with_y(0.0).length()
                );
            }
        }
    }
}
