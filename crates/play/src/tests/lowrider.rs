//! The lowrider (D-141): its rams pumped up and let down, its nose hopped by a hard tap at the front
//! until its front wheels leave the road, three wheels with the back and one side up, its switch
//! box, its home at the corner building's kerb.
//!
//! `cargo test -p play --release lowrider_rams -- --ignored --nocapture` prints the measures.

use super::*;
use crate::lowrider::{ALL, BACK, FRONT, LATCH, LEFT, MODEL, RIGHT, Switches};
use gmat::powered::Valve;

/// Where every measure here starts: on a floor of its own, 400 m wide and 3 km long, facing +z.
const START: Vec3 = Vec3::new(1000.0, 0.0, -1400.0);

/// A game on a floor of its own (the town's friction), its first step taken, with `players`
/// joined.
fn floor(players: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..players {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    g
}

/// The lowrider's file as the game tunes it (`LOWRIDER_FILE`: another file in its place).
fn file() -> VehicleFile {
    let path = std::env::var("LOWRIDER_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| repo_root().join(vehicle::model_path(MODEL)));
    let mut f = vehicle::load(&path).unwrap();
    tune(&mut f);
    f
}

/// A game with player 0 at the wheel of a fresh lowrider at `START`, its engine running, settled
/// 2.5 s: the game and its slot.
fn at_the_wheel() -> (Game, usize) {
    let mut g = floor(1);
    let slot = g.vehs.len();
    let slot = g
        .spawn_vehicle(MODEL, file(), slot as u32 + 1, START, 0.0, false, None)
        .unwrap();
    for _ in 0..120 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    (g, slot)
}

/// How it stands this tick: its frame's middle's height over the floor, its nose's and tail's
/// (the bumpers' middles), each tyre's lowest point over the floor and whether it touches, its
/// pitch (nose up positive) and roll (left side up positive), degrees, and each ram's travel out.
#[derive(Debug, Clone, Copy, Default)]
struct Stance {
    frame: f32,
    nose: f32,
    tail: f32,
    tyres: [f32; 4],
    touch: [bool; 4],
    pitch: f32,
    roll: f32,
    rams: [f32; 4],
}

fn stance(g: &Game, slot: usize) -> Stance {
    let v = &g.vehs[slot];
    let (p, r) = pose(&g.world, v.built.chassis).unwrap();
    let at = |id: &str| {
        let f = v.file.panels.iter().find(|q| q.id == id).unwrap();
        (p + r * Vec3::from(f.at)).y
    };
    let mut s = Stance {
        frame: p.y,
        nose: at("front_bumper"),
        tail: at("rear_bumper"),
        ..Stance::default()
    };
    if let Ride::Car(id) = v.built.vehicle
        && let Ok(c) = g.world.vehicle(id)
    {
        for i in 0..4 {
            let (q, _) = c.wheel_world_transform(i as u32).unwrap();
            s.tyres[i] = q.y as f32 - v.file.wheels.radius;
            s.touch[i] = c.wheel(i as u32).is_some_and(|w| w.contact.is_some());
        }
    }
    let f = r * Vec3::Z;
    let left = r * Vec3::X;
    s.pitch = f.y.asin().to_degrees();
    s.roll = left.y.asin().to_degrees();
    for (i, ram) in v.built.rams.iter().enumerate().take(4) {
        s.rams[i] = ram.out;
    }
    s
}

/// `ticks` with player 0 holding `held`; each tick's stance.
fn hold(g: &mut Game, slot: usize, held: u8, ticks: usize) -> Vec<Stance> {
    g.players[0].input.hyd = held;
    (0..ticks)
        .map(|_| {
            g.step();
            stance(g, slot)
        })
        .collect()
}

/// What a hop did: the highest the front tyres' lowest points rose over the floor (m) and for how
/// long both were off it (s), the nose's highest rise over where it stood laid (m) and the most
/// pitch (deg).
#[derive(Debug, Clone, Copy)]
struct Hop {
    wheels_up: f32,
    off_for: f32,
    nose_up: f32,
    pitch: f32,
}

/// From laid, F tapped for `secs` (or held), then 3 s to come down.
fn hop(g: &mut Game, slot: usize, secs: f32) -> Hop {
    let laid = stance(g, slot);
    let mut all = hold(g, slot, FRONT, (secs / DT).round() as usize);
    all.extend(hold(g, slot, 0, 180));
    let mut h = Hop {
        wheels_up: 0.0,
        off_for: 0.0,
        nose_up: 0.0,
        pitch: 0.0,
    };
    for s in &all {
        h.wheels_up = h.wheels_up.max(s.tyres[0].min(s.tyres[1]));
        if !s.touch[0] && !s.touch[1] {
            h.off_for += DT;
        }
        h.nose_up = h.nose_up.max(s.nose - laid.nose);
        h.pitch = h.pitch.max(s.pitch);
    }
    h
}

fn show(s: &Stance) -> String {
    format!(
        "frame {:.3} m, nose {:.3}, tail {:.3}, tyres' feet {:?}, touching {:?}, pitch {:.1}°, roll {:.1}°, rams {:?}",
        s.frame,
        s.nose,
        s.tail,
        s.tyres.map(|t| (t * 1000.0).round() / 1000.0),
        s.touch,
        s.pitch,
        s.roll,
        s.rams.map(|t| (t * 1000.0).round() / 1000.0)
    )
}

/// Laid; all four pumped up (L held) and the time it took; left up; let down (L tapped) and the
/// time it took; the front hopped by taps of each length; three hops in time with the bounce; three
/// wheels standing and driven at 8 km/h.
#[test]
#[ignore = "a measure: cargo test -p play --release lowrider_rams -- --ignored --nocapture"]
fn lowrider_rams() {
    let (mut g, slot) = at_the_wheel();
    let laid = stance(&g, slot);
    let loads: Vec<f32> = match g.vehs[slot].built.vehicle {
        Ride::Car(id) => g
            .world
            .vehicle(id)
            .map(|c| {
                c.wheels()
                    .iter()
                    .map(|w| w.suspension_lambda / DT)
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    println!(
        "LOWRIDER laid: {}; springs' loads {:?} N, {:.3} of it on the front wheels",
        show(&laid),
        loads.iter().map(|l| l.round()).collect::<Vec<_>>(),
        (loads[0] + loads[1]) / loads.iter().sum::<f32>()
    );
    // pumped up: L held until it stands still, the time until its frame is within 1 cm of its top
    let up = hold(&mut g, slot, ALL, 90);
    let top = up.iter().map(|s| s.frame).fold(f32::MIN, f32::max);
    let settled = hold(&mut g, slot, 0, 120);
    let pumped = *settled.last().unwrap();
    let pump_time = up
        .iter()
        .position(|s| s.frame >= pumped.frame - 0.01)
        .map_or(f32::NAN, |k| (k + 1) as f32 * DT);
    let rams_out = up
        .iter()
        .position(|s| s.rams.iter().all(|&r| r >= 0.249))
        .map_or(f32::NAN, |k| (k + 1) as f32 * DT);
    println!(
        "LOWRIDER pumped (L held 1.5 s, let go, 2 s on): {}; the rams all out in {rams_out:.2} s, the frame within 1 cm of where it settled in {pump_time:.2} s, its highest {top:.3} m",
        show(&pumped)
    );
    // let down: L tapped
    let down = {
        let mut v = hold(&mut g, slot, ALL, 3);
        v.extend(hold(&mut g, slot, 0, 240));
        v
    };
    let laid2 = *down.last().unwrap();
    let down_time = down
        .iter()
        .position(|s| s.frame <= laid2.frame + 0.01)
        .map_or(f32::NAN, |k| (k + 1) as f32 * DT);
    println!(
        "LOWRIDER let down (L tapped): {}; within 1 cm of laid in {down_time:.2} s",
        show(&laid2)
    );
    // hops: F pressed for each length, from laid (the longest held past `LATCH`: it stays up)
    for secs in [0.05, 0.1, 0.15, 0.2, 0.3, 1.0] {
        let h = hop(&mut g, slot, secs);
        println!(
            "LOWRIDER hop, F pressed {secs:.2} s: the front tyres up {:.3} m at most, both off the road {:.2} s, the nose up {:.3} m, pitch {:.1}°; then the front rams {:?}",
            h.wheels_up,
            h.off_for,
            h.nose_up,
            h.pitch,
            &stance(&g, slot).rams[..2]
        );
        if secs > LATCH as f32 * DT {
            let _ = hold(&mut g, slot, FRONT, 3);
            let _ = hold(&mut g, slot, 0, 180);
        }
    }
    // in time with the bounce: F tapped 0.3 s each time the nose, back on the road, stops going
    // down, five times; each hop's highest front tyres
    let mut lifts = Vec::new();
    for _ in 0..5 {
        let mut all = hold(&mut g, slot, FRONT, 18);
        let mut k = 0;
        let mut landed = false;
        loop {
            all.extend(hold(&mut g, slot, 0, 1));
            k += 1;
            let s = *all.last().unwrap();
            let was = all[all.len() - 2];
            landed |= s.touch[0] && s.touch[1] && k > 3;
            if (landed && s.nose >= was.nose) || k > 240 {
                break;
            }
        }
        lifts.push(
            all.iter()
                .map(|s| s.tyres[0].min(s.tyres[1]))
                .fold(0.0f32, f32::max),
        );
    }
    println!("LOWRIDER five hops in time, F tapped 0.3 s as the nose bottoms out: {lifts:?}");
    let _ = hold(&mut g, slot, 0, 240);
    // the whole car: L tapped 0.15 s from laid
    let laid3 = stance(&g, slot);
    let mut all = hold(&mut g, slot, ALL, 9);
    all.extend(hold(&mut g, slot, 0, 180));
    let up = all
        .iter()
        .map(|s| s.tyres.iter().copied().fold(f32::MAX, f32::min))
        .fold(0.0f32, f32::max);
    let frame = all.iter().map(|s| s.frame).fold(0.0f32, f32::max) - laid3.frame;
    println!(
        "LOWRIDER L tapped 0.15 s: all four tyres off the road up to {up:.3} m, the frame up {frame:.3} m"
    );
    // three wheels: the back and the left side held up
    let _ = hold(&mut g, slot, BACK | LEFT, 60);
    let three = hold(&mut g, slot, 0, 180);
    let t = *three.last().unwrap();
    println!(
        "LOWRIDER three wheels (B and Z held 1 s, let go, 3 s on): {}",
        show(&t)
    );
    // driven at 8 km/h on them, 6 s
    let mut lifted = 0usize;
    let mut low = f32::MAX;
    for k in 0..360 {
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let v = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let speed = v.dot(r * Vec3::Z);
        g.players[0].input.f = ((8.0 / 3.6 - speed) * 1.5).clamp(-1.0, 0.6);
        g.step();
        let s = stance(&g, slot);
        if k > 60 {
            if !s.touch[1] {
                lifted += 1;
            }
            low = low.min(s.tyres[1]);
        }
    }
    g.players[0].input.f = 0.0;
    println!(
        "LOWRIDER three wheels at 8 km/h: the right front off the road {:.0}% of 5 s, its tyre's lowest {low:.3} m; {}",
        100.0 * lifted as f32 / 300.0,
        show(&stance(&g, slot))
    );
}

#[test]
fn the_switch_box_holds_taps_and_lets_down() {
    // held past `LATCH` and let go, its corners stay up; tapped, they come down; pressed again over
    // corners that were up, down; the back and the left side up leave the right front down
    let mut s = Switches::default();
    let run = |s: &mut Switches, held: u8, n: u32| {
        let mut v = [Valve::Hold; 4];
        for _ in 0..n {
            v = s.tick(held);
        }
        v
    };
    assert_eq!(run(&mut s, ALL, LATCH), [Valve::Pump; 4]);
    assert_eq!(run(&mut s, 0, 1), [Valve::Hold; 4], "held long: up");
    run(&mut s, FRONT, 3);
    assert_eq!(
        run(&mut s, 0, 1),
        [Valve::Dump, Valve::Dump, Valve::Hold, Valve::Hold],
        "the front tapped over corners up: down"
    );
    run(&mut s, ALL, 3);
    assert_eq!(run(&mut s, 0, 1), [Valve::Dump; 4], "tapped: down");
    run(&mut s, FRONT, 5);
    assert_eq!(run(&mut s, 0, 1), [Valve::Dump; 4], "a hop: straight down");
    run(&mut s, BACK | LEFT, LATCH + 5);
    assert_eq!(
        run(&mut s, 0, 1),
        [Valve::Hold, Valve::Dump, Valve::Hold, Valve::Hold],
        "three wheels"
    );
    assert_eq!(
        run(&mut s, RIGHT, 2),
        [Valve::Hold, Valve::Pump, Valve::Hold, Valve::Pump],
        "the right side pumped, the left held"
    );
}

#[test]
fn the_lowrider_pumps_up_hops_and_stands_on_three_wheels() {
    // from laid, L held lifts the frame by most of the rams' stroke and it stays up let go; tapped
    // it comes down; a tap at the front throws the nose until both front tyres leave the road; the
    // back and the left side up, the right front tyre hangs off the road
    let (mut g, slot) = at_the_wheel();
    let laid = stance(&g, slot);
    let _ = hold(&mut g, slot, ALL, 60);
    let up = *hold(&mut g, slot, 0, 120).last().unwrap();
    let _ = hold(&mut g, slot, ALL, 3);
    let down = *hold(&mut g, slot, 0, 180).last().unwrap();
    let small = hop(&mut g, slot, 0.1);
    let h = hop(&mut g, slot, 0.3);
    let _ = hold(&mut g, slot, BACK | LEFT, 60);
    let three = *hold(&mut g, slot, 0, 180).last().unwrap();
    println!(
        "LOWRIDER laid {:.3} m, pumped {:.3} m, let down {:.3} m; F pressed 0.1 s, the front tyres up {:.3} m; 0.3 s, up {:.3} m, off {:.2} s, the nose up {:.3} m; three wheels: {}",
        laid.frame,
        up.frame,
        down.frame,
        small.wheels_up,
        h.wheels_up,
        h.off_for,
        h.nose_up,
        show(&three)
    );
    assert!(
        up.frame - laid.frame > 0.2 && up.touch.iter().all(|&t| t),
        "pumped up"
    );
    assert!((down.frame - laid.frame).abs() < 0.01, "let down");
    assert!(
        h.wheels_up > 0.1 && h.off_for > 0.2,
        "a hop off the front tyres"
    );
    assert!(
        h.wheels_up > small.wheels_up + 0.05,
        "held longer, a bigger hop"
    );
    assert!(
        !three.touch[1]
            && three.tyres[1] > 0.05
            && three.touch[0]
            && three.touch[2]
            && three.touch[3],
        "three wheels"
    );
}

/// The lowrider's home and its slot.
fn home_lowrider(g: &Game) -> (city::Home, usize) {
    let i = g
        .city
        .homes
        .iter()
        .position(|h| h.kind == city::HomeKind::Lowrider)
        .expect("a home");
    (g.city.homes[i].clone(), g.home_cars[i].expect("its car"))
}

#[test]
fn the_lowrider_waits_at_the_corner_building_and_comes_home() {
    // at the kerb of the cross street in front of the corner building, facing east, parked and
    // asleep; nothing else in its place; driven off and left, a fresh one at home a minute after
    let mut g = floor(1);
    for _ in 0..180 {
        g.step();
    }
    let (h, slot) = home_lowrider(&g);
    assert_eq!(g.lowrider_slot(), Some(slot));
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let off = (p - Vec3::from(h.at)).with_y(0.0).length();
    let upright = (r * Vec3::Y).y;
    let f = r * Vec3::Z;
    let [x0, z0, x1, _] = city::CORNER;
    let v = &g.vehs[slot];
    let parked = v.ign.run == ignition::Run::Off && v.gear == 1;
    let asleep = g.world.body(v.built.chassis).is_ok_and(|b| !b.is_active());
    println!(
        "LOWRIDER at home ({:.1}, {:.1}): {off:.2} m from its place, upright {upright:.3}, {:.1} m south of the corner building's front, facing ({:.2}, {:.2}), parked {parked}, asleep {asleep}",
        h.at[0],
        h.at[2],
        z0 - p.z,
        f.x,
        f.z
    );
    assert!(off < 0.3 && upright > 0.99 && parked && asleep, "at home");
    assert!(
        p.x > x0 && p.x < x1 && z0 - p.z > 3.0 && z0 - p.z < 8.0,
        "in front of it"
    );
    assert!(f.x > 0.99, "facing east");
    // nothing else in its place: no body but its own from 0.15 m over the road to over its roof,
    // its bumpers and half a metre more all round
    let floor_y = g.floor_at(h.at[0], h.at[2], 3.0);
    let q = Quat::from_rotation_y(h.heading.to_radians());
    let probe_shape = Shape::new_box(oxijolt::Vec3::new(1.01 + 0.5, 0.7, 2.82 + 0.5)).unwrap();
    let mid = Vec3::from(h.at) - q * Vec3::Z * 0.15;
    let probe =
        oxijolt::CollideShape::new(&probe_shape, v3(mid.with_y(floor_y + 0.15 + 0.7)), q.into());
    let own: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
        .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
        .collect();
    let others: Vec<BodyId> = g
        .world
        .collide_shape(&probe, &QueryFilter::new())
        .unwrap_or_default()
        .iter()
        .map(|hit| hit.body)
        .filter(|b| !own.contains(b))
        .collect();
    println!("LOWRIDER its place: {} other bodies in it", others.len());
    assert!(others.is_empty(), "something else at its place: {others:?}");
    // driven off 10 m and left
    g.enter_running(0, slot).unwrap();
    let mut k = 0;
    while (g.body_at(g.vehs[slot].built.chassis) - p)
        .with_y(0.0)
        .length()
        < 10.0
        && k < 900
    {
        super::busroll::drive(&mut g, slot, 15.0, 0.0);
        k += 1;
    }
    for _ in 0..120 {
        g.players[0].input.f = -1.0;
        g.step();
    }
    g.players[0].input.f = 0.0;
    g.out_by_door(0);
    let c = g
        .comebacks
        .iter()
        .position(|c| {
            c.kind == crate::comeback::Kind::Car
                && c.at.distance(Vec3::from(h.at).with_y(c.at.y)) < 0.5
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
        "LOWRIDER driven {:.1} m off; a fresh one at home {back:?} s after, {:.2} m from its place, {} lowriders in the world",
        (g.body_at(g.vehs[slot].built.chassis) - p)
            .with_y(0.0)
            .length(),
        (fp - Vec3::from(h.at)).with_y(0.0).length(),
        (0..g.vehs.len())
            .filter(|&s| g.vehs[s].model == MODEL && g.standing(s))
            .count()
    );
    assert!(back.is_some(), "not made again");
    assert_eq!(g.lowrider_slot(), Some(fresh));
}

/// The wheel turned to `s` of its lock at `kmh`, laid or pumped up (L held 1 s first), held 4 s:
/// the most roll (deg), whether any wheel left the road, upright at the end.
fn turn(kmh: f32, s: f32, pumped: bool) -> (f32, bool, bool) {
    let (mut g, slot) = at_the_wheel();
    if pumped {
        let _ = hold(&mut g, slot, ALL, 60);
        let _ = hold(&mut g, slot, 0, 30);
    }
    for _ in 0..(20.0 / DT) as usize {
        super::busroll::drive(&mut g, slot, kmh, 0.0);
        if super::semi::forward(&g, slot) * 3.6 > kmh - 1.0 {
            break;
        }
    }
    let (mut roll, mut lifted) = (0.0f32, false);
    for _ in 0..(4.0 / DT) as usize {
        super::busroll::drive(&mut g, slot, kmh, s);
        let st = stance(&g, slot);
        roll = roll.max(st.roll.abs());
        lifted |= st.touch.iter().any(|&t| !t);
    }
    let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    (roll, lifted, (r * Vec3::Y).y > 0.7)
}

/// Turns at 30, 50 and 70 km/h, half and whole lock, laid and pumped up.
#[test]
#[ignore = "a measure: cargo test -p play --release lowrider_turns -- --ignored --nocapture"]
fn lowrider_turns() {
    for pumped in [false, true] {
        for kmh in [30.0, 50.0, 70.0] {
            for s in [0.5, 1.0] {
                let (roll, lifted, up) = turn(kmh, s, pumped);
                println!(
                    "LOWRIDER {} at {kmh} km/h, {s} of the lock: roll {roll:.1}° at most, a wheel off the road {lifted}, upright {up}",
                    if pumped { "pumped" } else { "laid" }
                );
            }
        }
    }
}

/// Each tick of `held` for `ticks`: the `pump` and `dump` events the game made, in order.
fn heard(g: &mut Game, slot: usize, held: u8, ticks: usize) -> Vec<Value> {
    g.players[0].input.hyd = held;
    let mut out = Vec::new();
    for _ in 0..ticks {
        g.events.clear();
        g.step();
        out.extend(
            g.events
                .iter()
                .filter(|e| (e["k"] == "pump" || e["k"] == "dump") && e["veh"] == slot)
                .cloned(),
        );
        let _ = stance(g, slot);
    }
    out
}

#[test]
fn the_pumps_are_heard_while_the_rams_pump_and_the_valves_when_they_dump() {
    // (D-141's addition: "i want a pump sound") the pumps by what the rams do, not by the keys:
    // standing, nothing; F held, two pumping, their motors coming up to speed, then nothing once
    // the rams are out though F is still held; F tapped, a dump of two; L held, four pumping; L
    // tapped, a dump of four
    let (mut g, slot) = at_the_wheel();
    let quiet = heard(&mut g, slot, 0, 30);
    let front = heard(&mut g, slot, FRONT, 40);
    let _ = heard(&mut g, slot, 0, 30);
    let front_down = {
        let mut v = heard(&mut g, slot, FRONT, 2);
        v.extend(heard(&mut g, slot, 0, 60));
        v
    };
    let all = heard(&mut g, slot, ALL, 40);
    let _ = heard(&mut g, slot, 0, 30);
    let down = {
        let mut v = heard(&mut g, slot, ALL, 2);
        v.extend(heard(&mut g, slot, 0, 30));
        v
    };
    let n = |e: &Value| e["n"].as_u64().unwrap_or(0);
    let spins: Vec<f64> = front
        .iter()
        .filter(|e| e["k"] == "pump" && n(e) > 0)
        .map(|e| e["spin"].as_f64().unwrap_or(0.0))
        .collect();
    println!(
        "LOWRIDER heard: standing {}; F held {:?}; F tapped {:?}; L held {:?}; L tapped {:?}",
        quiet.len(),
        front
            .iter()
            .map(|e| (e["k"].clone(), n(e)))
            .collect::<Vec<_>>(),
        front_down
            .iter()
            .map(|e| (e["k"].clone(), n(e)))
            .collect::<Vec<_>>(),
        all.iter()
            .map(|e| (e["k"].clone(), n(e)))
            .collect::<Vec<_>>(),
        down.iter()
            .map(|e| (e["k"].clone(), n(e)))
            .collect::<Vec<_>>()
    );
    assert!(quiet.is_empty(), "nothing standing");
    assert!(
        front.iter().any(|e| e["k"] == "pump" && n(e) == 2),
        "the front two pumping"
    );
    assert!(
        spins.len() >= 2 && spins.windows(2).all(|w| w[1] >= w[0]) && spins[0] < 0.5,
        "their motors coming up: {spins:?}"
    );
    assert!(
        front.last().is_some_and(|e| e["k"] == "pump" && n(e) == 0),
        "quiet once the rams are out"
    );
    assert!(
        front_down.iter().filter(|e| e["k"] == "dump").count() == 1
            && front_down.iter().any(|e| e["k"] == "dump" && n(e) == 2),
        "a dump of two, heard once"
    );
    assert!(
        all.iter().any(|e| e["k"] == "pump" && n(e) == 4),
        "four pumping"
    );
    assert!(
        down.iter().any(|e| e["k"] == "dump" && n(e) == 4),
        "a dump of four"
    );
}
