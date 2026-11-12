//! Tyres that share their grip on every car (D-110's 2026-11-06 addition; the owner: "not sure
//! about the shared grip tires still, but maybe try it out in some other cars and see"). Each car
//! alone on the fishtail pad (`fishtail::Rig`), with the world's `shared_grip` at none and at every
//! car, driven as a keyboard player drives (W, S, A and D on or off, the hand brake on Space, the
//! paddle up by the dash's revs): full throttle out of a slow turn, braking hard in a turn at 50
//! km/h, a lane change at 80, a turn held at 60, 0 to 60 and 100 km/h, a stop from 50 and a
//! hand-brake turn at 40. Whether any wheel reached its bump stop in the held and the hand-brake
//! turns is counted, as it may confound the comparison (the bus agent's finding, D-111's springs).

use super::fishtail::{Move, Rig, SPUN, Tick, judge};
use super::*;
use crate::settings::K;

/// The cars it was tried on: every one in the town but the bus (another agent's) and the
/// motorbike; the muscle car, which has it already, for comparison; the beam jeep, whose tyre has
/// always shared its grip, against it switched off.
pub(super) const CARS: [&str; 14] = [
    "sedan", "police", "wagon", "hatch", "mini", "dually", "cyber", "jeep4", "tuktuk", "trackcar",
    "semi", "jeep", "jeep2", "muscle",
];

/// The world's setting: 0 none, 2 every car.
pub(super) fn rig(model: &'static str, shared: bool) -> Rig {
    let mut r = Rig::with_settings(
        model,
        &[(K::SharedGrip, if shared { 2.0 } else { 0.0 })],
        |_| {},
    );
    r.by_revs = true;
    r.t = 0.0;
    r
}

/// The speed a car is tried at in place of `kmh`: no more than 0.75 of its top (the tuk tuk's
/// lane change at 60).
fn at_most(model: &str, kmh: f32) -> f32 {
    match model {
        "tuktuk" => kmh.min(60.0),
        _ => kmh,
    }
}

/// The gas (fractional, a setting-up only) that holds `kmh`.
pub(super) fn cruise(r: &Rig, kmh: f32) -> f32 {
    ((kmh - r.forward() * 3.6) * 0.3).clamp(-0.3, 1.0)
}

/// Brought to `kmh` (W, or S to slow), then held there 1.5 s with the wheel centred.
pub(super) fn to_speed(r: &mut Rig, kmh: f32) {
    for _ in 0..(90.0 / DT) as u32 {
        let now = r.forward() * 3.6;
        if (now - kmh).abs() < 1.0 || (now > kmh && now - kmh < 3.0) {
            break;
        }
        r.step(if now > kmh { -1.0 } else { 1.0 }, 0.0);
    }
    for _ in 0..(1.5 / DT) as u32 {
        let f = cruise(r, kmh);
        r.step(f, 0.0);
    }
}

/// How many of its wheels stand on their bump stops now (a Jolt car's; none for a beam car).
fn on_stops(r: &Rig) -> usize {
    if r.beam_index().is_some() {
        return 0;
    }
    let v = &r.g.vehs[r.slot];
    match v.built.vehicle {
        Ride::Car(id) => r.g.world.vehicle(id).map_or(0, |c| {
            c.wheels()
                .iter()
                .filter(|w| w.contact.is_some() && w.hit_hard_point)
                .count()
        }),
        Ride::Bike(_) => 0,
        Ride::Tracked(_) => 0,
    }
}

/// One tick with the hand brake (`hb`) as well as W/S and A/D.
fn step_hb(r: &mut Rig, f: f32, s: f32, hb: bool) -> Tick {
    r.g.players[0].input.hb = hb;
    let t = r.step(f, s);
    r.g.players[0].input.hb = false;
    t
}

/// Its tilt now (deg from upright).
fn tilt(r: &Rig) -> f32 {
    match r.beam_index() {
        Some(c) => {
            let (_, q) = r.g.beams[c].body.frame();
            (q * Vec3::Y).angle_between(Vec3::Y).to_degrees()
        }
        None => pose(&r.g.world, r.g.vehs[r.slot].built.chassis).map_or(0.0, |(_, q)| {
            (q * Vec3::Y).angle_between(Vec3::Y).to_degrees()
        }),
    }
}

/// Signed heading change (deg) from `a` to `b`.
fn turned(a: f32, b: f32) -> f32 {
    let mut d = b - a;
    while d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    while d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d.to_degrees()
}

/// What one car did in each, with the shared grip or without.
#[derive(Debug, Default, Clone)]
pub(super) struct Grip {
    /// out of a slow turn (25 km/h, D held 2 s, then W held, D let go 0.75 s later; 3.75 s from
    /// the W): the most body slip (deg) and yaw (deg/s), the speed it entered at and reached
    pub exit_slip: f32,
    pub exit_yaw: f32,
    pub exit_kmh: (f32, f32),
    /// braking in a turn (50 km/h, D held 1 s, then S held with D to a stop, 5 s at most): the
    /// most body slip (deg), how far it turned while braking (deg), and how far it went (m)
    pub brake_slip: f32,
    pub brake_turned: f32,
    pub brake_m: f32,
    /// the turn it made without braking in the same 1.5 s after the turn-in (deg), for "ploughs"
    pub coast_turned: f32,
    /// a lane change (80 km/h, D 0.5 s, A 0.5 s, W held): its judge
    pub lane: super::fishtail::Verdict,
    pub lane_kmh: f32,
    /// a held turn (60 km/h, D 3 s, W held): its judge, the ticks on a bump stop, the most tilt
    pub held: super::fishtail::Verdict,
    pub held_stops: Stops,
    pub held_tilt: f32,
    /// the same turn with the speed held (the gas fed, not held down): its judge
    pub held_fed: super::fishtail::Verdict,
    /// 0 to 60 and to 100 km/h (s, NaN if not in 60 s), W held
    pub to_60: f32,
    pub to_100: f32,
    /// the most body slip on the way (deg, past 10 km/h): straight, a tyre that spins and shares
    /// its grip holds nothing sideways
    pub accel_slip: f32,
    /// the 18-wheeler's articulation, its trailer against the tractor (deg at most): braking in
    /// the turn, and the hand-brake turn (NaN for the rest)
    pub brake_fold: f32,
    pub hb_fold: f32,
    /// from 50 km/h, S held, straight: metres
    pub stop: f32,
    /// a hand-brake turn (40 km/h, D and Space 1 s, W up, then let go; 4 s): how far it turned
    /// (deg), the most body slip (deg) and yaw (deg/s), the ticks on a bump stop, the most tilt
    pub hb_turned: f32,
    pub hb_slip: f32,
    pub hb_yaw: f32,
    pub hb_stops: Stops,
    pub hb_tilt: f32,
}

/// Its wheels on their bump stops: how many stood on them running straight before a manoeuvre,
/// the most at once during it, out of how many.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Stops {
    pub before: usize,
    pub most: usize,
    pub of: usize,
}

impl Stops {
    fn start(r: &Rig) -> Stops {
        Stops {
            before: on_stops(r),
            most: 0,
            of: r.wheels().len(),
        }
    }
    fn watch(&mut self, r: &Rig) {
        self.most = self.most.max(on_stops(r));
    }
}

impl std::fmt::Display for Stops {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}->{} of {}", self.before, self.most, self.of)
    }
}

/// The 18-wheeler's trailer, coupled behind it.
fn trailer_of(r: &Rig) -> Option<usize> {
    (r.beam_index().is_none() && r.g.vehs[r.slot].model == "semi")
        .then(|| r.g.vehs.iter().position(|v| v.model == "trailer"))
        .flatten()
}

/// Every manoeuvre on `model`, each from a fresh car.
pub(super) fn measure(model: &'static str, shared: bool) -> Grip {
    let mut m = Grip {
        brake_fold: f32::NAN,
        hb_fold: f32::NAN,
        ..Default::default()
    };
    if model == "semi" {
        (m.brake_fold, m.hb_fold) = (0.0, 0.0);
    }
    // out of a slow turn
    {
        let mut r = rig(model, shared);
        to_speed(&mut r, 25.0);
        for _ in 0..(2.0 / DT) as u32 {
            let f = cruise(&r, 25.0);
            r.step(f, 1.0);
        }
        m.exit_kmh.0 = r.forward() * 3.6;
        for i in 0..(3.75 / DT) as u32 {
            let s = if (i as f32) * DT < 0.75 { 1.0 } else { 0.0 };
            let t = r.step(1.0, s);
            if t.kmh > 10.0 {
                m.exit_slip = m.exit_slip.max(t.beta.abs());
            }
            m.exit_yaw = m.exit_yaw.max(t.yaw.abs());
            m.exit_kmh.1 = t.kmh;
        }
    }
    // braking in a turn, and the same turn without the brake
    for brake in [true, false] {
        let mut r = rig(model, shared);
        to_speed(&mut r, 50.0);
        for _ in 0..(1.0 / DT) as u32 {
            let f = cruise(&r, 50.0);
            r.step(f, 1.0);
        }
        let (p0, h0, _) = r.pose();
        let mut h = h0;
        let trailer = trailer_of(&r);
        let ticks = if brake { 5.0 / DT } else { 1.5 / DT } as u32;
        for i in 0..ticks {
            let t = if brake {
                r.step(-1.0, 1.0)
            } else {
                let f = cruise(&r, 50.0);
                r.step(f, 1.0)
            };
            if brake && t.kmh > 10.0 {
                m.brake_slip = m.brake_slip.max(t.beta.abs());
            }
            if let (true, Some(tr)) = (brake, trailer) {
                m.brake_fold = m
                    .brake_fold
                    .max(super::semi::articulation(&r.g, r.slot, tr).abs());
            }
            h = t.heading;
            // (its turn over the first 1.5 s, as the coast's)
            if brake && (i as f32 + 1.0) * DT <= 1.5 {
                m.brake_turned = turned(h0, t.heading);
            }
            if brake && t.kmh < 0.3 {
                break;
            }
        }
        if brake {
            let (p1, _, _) = r.pose();
            m.brake_m = (p1 - p0).with_y(0.0).length();
        } else {
            m.coast_turned = turned(h0, h);
        }
    }
    // a lane change
    {
        let kmh = at_most(model, 80.0);
        let mut r = rig(model, shared);
        to_speed(&mut r, kmh);
        m.lane_kmh = r.forward() * 3.6;
        let mv = Move::Lane(0.5);
        let ticks: Vec<Tick> = (0..(mv.length() / DT).round() as u32)
            .map(|i| {
                let (f, s) = mv.keys(i as f32 * DT);
                r.step(f, s)
            })
            .collect();
        m.lane = judge(mv, &ticks);
    }
    // a held turn
    {
        let mut r = rig(model, shared);
        to_speed(&mut r, 60.0);
        m.held_stops = Stops::start(&r);
        let mv = Move::Held;
        let mut ticks = Vec::new();
        for i in 0..(mv.length() / DT).round() as u32 {
            let (f, s) = mv.keys(i as f32 * DT);
            ticks.push(r.step(f, s));
            m.held_stops.watch(&r);
            m.held_tilt = m.held_tilt.max(tilt(&r));
        }
        m.held = judge(mv, &ticks);
    }
    // the held turn fed the gas to hold 60
    {
        let mut r = rig(model, shared);
        to_speed(&mut r, 60.0);
        let mv = Move::Held;
        let mut ticks = Vec::new();
        for i in 0..(mv.length() / DT).round() as u32 {
            let (_, s) = mv.keys(i as f32 * DT);
            let f = cruise(&r, 60.0);
            ticks.push(r.step(f, s));
        }
        m.held_fed = judge(mv, &ticks);
    }
    // 0 to 60 and 100
    {
        let mut r = rig(model, shared);
        let (mut t60, mut t100) = (f32::NAN, f32::NAN);
        for i in 0..(60.0 / DT) as u32 {
            let t = r.step(1.0, 0.0);
            if t.kmh > 10.0 {
                m.accel_slip = m.accel_slip.max(t.beta.abs());
            }
            let secs = (i + 1) as f32 * DT;
            if t60.is_nan() && t.kmh >= 60.0 {
                t60 = secs;
            }
            if t100.is_nan() && t.kmh >= 100.0 {
                t100 = secs;
                break;
            }
        }
        (m.to_60, m.to_100) = (t60, t100);
    }
    // a stop from 50
    {
        let mut r = rig(model, shared);
        r.up_to(50.0, 60.0);
        let (a, _, _) = r.pose();
        for _ in 0..(10.0 / DT) as usize {
            if r.step(-1.0, 0.0).kmh < 0.3 {
                break;
            }
        }
        let (b, _, _) = r.pose();
        m.stop = (b - a).with_y(0.0).length();
    }
    // a hand-brake turn
    {
        let mut r = rig(model, shared);
        to_speed(&mut r, 40.0);
        m.hb_stops = Stops::start(&r);
        let trailer = trailer_of(&r);
        let (_, h0, _) = r.pose();
        let mut h = h0;
        let mut total = 0.0f32;
        for i in 0..(4.0 / DT) as u32 {
            let pull = (i as f32) * DT < 1.0;
            let t = step_hb(&mut r, 0.0, if pull { 1.0 } else { 0.0 }, pull);
            total += turned(h, t.heading);
            h = t.heading;
            if t.kmh > 5.0 {
                m.hb_slip = m.hb_slip.max(t.beta.abs());
            }
            m.hb_yaw = m.hb_yaw.max(t.yaw.abs());
            m.hb_stops.watch(&r);
            if let Some(tr) = trailer {
                m.hb_fold = m
                    .hb_fold
                    .max(super::semi::articulation(&r.g, r.slot, tr).abs());
            }
            m.hb_tilt = m.hb_tilt.max(tilt(&r));
        }
        m.hb_turned = total.abs();
    }
    m
}

fn nan(x: f32) -> String {
    if x.is_nan() {
        "-".into()
    } else {
        format!("{x:.2}")
    }
}

pub(super) fn fmt_grip(m: &Grip) -> String {
    let settle = |s: f32| {
        if s.is_finite() {
            format!("{s:.2} s")
        } else {
            ">5 s".into()
        }
    };
    format!(
        "exit {:.0}->{:.0} km/h slip {:.1}° yaw {:.1}°/s{} | brake in turn: slip {:.1}°{}, turned {:.1}° in 1.5 s (no brake {:.1}°), {:.1} m | lane at {:.0}: yaw {:.1}°/s slip {:.1}° swings {} settles {}{} | held at 60: yaw {:.1}°/s over {:.0}% slip {:.1}° swings {} settles {}{}, on stops {}, tilt {:.2}° | fed: yaw {:.1}°/s slip {:.1}° swings {}{} | 0-60 {} s, 0-100 {} s, slip {:.1}°{} | stop from 50 {:.1} m | hand brake: turned {:.0}° slip {:.1}° yaw {:.1}°/s, on stops {}, tilt {:.2}°{}",
        m.exit_kmh.0,
        m.exit_kmh.1,
        m.exit_slip,
        m.exit_yaw,
        if m.exit_slip > SPUN { " SPUN" } else { "" },
        m.brake_slip,
        if m.brake_slip > SPUN { " SPUN" } else { "" },
        m.brake_turned,
        m.coast_turned,
        m.brake_m,
        m.lane_kmh,
        m.lane.peak_yaw,
        m.lane.peak_beta,
        m.lane.swings,
        settle(m.lane.settle),
        if m.lane.spun { " SPUN" } else { "" },
        m.held.peak_yaw,
        m.held.over * 100.0,
        m.held.peak_beta,
        m.held.swings,
        settle(m.held.settle),
        if m.held.spun { " SPUN" } else { "" },
        m.held_stops,
        m.held_tilt,
        m.held_fed.peak_yaw,
        m.held_fed.peak_beta,
        m.held_fed.swings,
        if m.held_fed.spun { " SPUN" } else { "" },
        nan(m.to_60),
        nan(m.to_100),
        m.accel_slip,
        if m.accel_slip > SPUN { " SPUN" } else { "" },
        m.stop,
        m.hb_turned,
        m.hb_slip,
        m.hb_yaw,
        m.hb_stops,
        m.hb_tilt,
        if m.hb_fold.is_nan() {
            String::new()
        } else {
            format!(
                " | the rig folded {:.1}° braking in the turn, {:.1}° on the hand brake",
                m.brake_fold, m.hb_fold
            )
        },
    )
}

/// The table (`GRIP_MODEL=sedan,police` for some; `cargo test --release -p play grip_table --
/// --ignored --nocapture`).
#[test]
#[ignore = "a measure: cargo test --release -p play grip_table -- --ignored --nocapture"]
fn grip_table() {
    let only = std::env::var("GRIP_MODEL").ok();
    for model in CARS {
        if only
            .as_deref()
            .is_some_and(|m| !m.split(',').any(|x| x == model))
        {
            continue;
        }
        for shared in [false, true] {
            let clock = std::time::Instant::now();
            let m = measure(model, shared);
            println!(
                "GRIP {model} {}: {} ({:.0} s)",
                if shared { "shared" } else { "own   " },
                fmt_grip(&m),
                clock.elapsed().as_secs_f32()
            );
        }
    }
}

/// The world's shared grip reaches each vehicle as it is made (D-110's addition): at none no
/// car's tyres share their grip (the beam jeeps' neither); at 1, the default, the muscle car's
/// alone among the Jolt cars, as its file says, and the beam jeeps' as they always have; at 2
/// every car's but the bus's and the motorbike's, each on its file's tyre (the 18-wheeler's and
/// its trailer's sliding tyres given up for it).
#[test]
fn the_shared_grip_setting_reaches_the_cars_it_names() {
    for setting in [0.0, 1.0, 2.0] {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        // (the lot's cars made at the first step, D-110, D-113)
        g.step();
        g.settings.set_for_test(K::SharedGrip, setting);
        let mut seen = HashSet::new();
        for slot in 0..g.vehs.len() {
            let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
            if !seen.insert(model) {
                continue;
            }
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            let tyre = file.wheels.shared_tyre;
            let sliding = file.wheels.sliding;
            g.despawn_vehicle(slot);
            g.spawn_vehicle(
                model,
                file,
                group,
                // (in rows of 60: the town's vehicles are more than 66 since D-155 to D-158, and
                // 30 m apart in one row they passed Jolt's 5 km)
                Vec3::new(
                    3000.0 + 30.0 * (slot % 60) as f32,
                    0.0,
                    2000.0 + 40.0 * (slot / 60) as f32,
                ),
                0.0,
                false,
                None,
            )
            .unwrap();
            let w = &g.vehs[slot].file.wheels;
            let want = match setting as i32 {
                0 => false,
                1 => model == "muscle",
                // (nor a bike's, the e-bike's too, D-119; nor a tracked machine's, whose tracks
                // are no tyres, D-142)
                _ => {
                    model != "bus"
                        && g.vehs[slot].file.kind != "bike"
                        && g.vehs[slot].file.kind != "tracked"
                }
            };
            println!(
                "SHARED at {setting}: {model} shares {} (sliding {}, peak along {:?})",
                w.shared_grip, w.sliding, w.peak_along
            );
            assert_eq!(w.shared_grip, want, "{model} at {setting}");
            if want && model != "muscle" {
                assert!(!w.sliding, "{model}: sliding as well");
                if let Some(t) = tyre {
                    assert_eq!(w.peak_along, Some(t.peak_along), "{model}'s tyre");
                }
            } else {
                assert_eq!(w.sliding, sliding, "{model}'s sliding tyres");
            }
        }
        assert!(seen.contains("muscle") && seen.contains("sedan") && seen.contains("semi"));
        for c in 0..g.beams.len() {
            g.reset_beam(c, Vec3::new(-3000.0 - 40.0 * c as f32, 0.0, 2000.0), 0.0);
            let shared = g.beams[c].body.wheels.iter().all(|w| w.shared);
            let none = g.beams[c].body.wheels.iter().all(|w| !w.shared);
            println!("SHARED at {setting}: {} shares {shared}", g.beams[c].model);
            assert!(if setting == 0.0 { none } else { shared });
        }
    }
}

/// The paths, for pictures (`GRIP_MODEL`, the cars; `cargo test --release -p play grip_paths --
/// --ignored --nocapture`): each car's held turn at 60 with W held and its hand-brake turn at 40,
/// with and without, its place and heading every fifth of a second from the keys going down, as
/// `PATH model shared manoeuvre t x z heading` lines.
#[test]
#[ignore = "a measure: cargo test --release -p play grip_paths -- --ignored --nocapture"]
fn grip_paths() {
    let models = std::env::var("GRIP_MODEL").unwrap_or_else(|_| "sedan,hatch,muscle".into());
    for model in CARS {
        if !models.split(',').any(|x| x == model) {
            continue;
        }
        for shared in [false, true] {
            for what in ["held", "handbrake"] {
                let mut r = rig(model, shared);
                to_speed(&mut r, if what == "held" { 60.0 } else { 40.0 });
                let (p0, h0, _) = r.pose();
                let (s0, c0) = h0.sin_cos();
                let mut out = String::new();
                for i in 0..(5.0 / DT) as u32 {
                    let t = i as f32 * DT;
                    if what == "held" {
                        r.step(1.0, if t < 3.0 { 1.0 } else { 0.0 });
                    } else {
                        step_hb(&mut r, 0.0, if t < 1.0 { 1.0 } else { 0.0 }, t < 1.0);
                    }
                    if i % 12 == 0 {
                        let (p, h, _) = r.pose();
                        let d = p - p0;
                        // (in the car's own frame as it began: forward up the page, right to the
                        // right)
                        let (fwd, right) = (d.x * s0 + d.z * c0, -(d.x * c0 - d.z * s0));
                        out += &format!(
                            "PATH {model} {} {what} {t:.2} {right:.2} {fwd:.2} {:.1}\n",
                            shared as u8,
                            turned(h0, h)
                        );
                    }
                }
                print!("{out}");
            }
        }
    }
}
