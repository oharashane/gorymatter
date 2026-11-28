//! The dually (D-53): a lifted diesel pickup on six tyres with a V-plow, and the cars it shares
//! the code with, measured as the game drives them.

use super::*;

/// What a car does as the game drives it on the 3 km floor: seconds from a standstill to 100
/// km/h (full gas, a paddle up at 90% of the redline), its top speed (km/h, the most it
/// reaches before its red line in its top gear), and from 100 km/h with S held, the metres
/// and seconds to a stop.
#[derive(Debug)]
struct Numbers {
    to_100: f32,
    top: f32,
    stop_m: f32,
    stop_s: f32,
}

fn numbers(model: &str) -> Numbers {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let top_gear = g
        .vehs
        .iter()
        .find(|v| v.model == model)
        .map_or(5, |v| v.file.gearbox.ratios.len() as i32);
    g.players[0].input.f = 1.0;
    let (mut wait, mut to_100, mut top) = (0u32, f32::NAN, 0.0f32);
    // (the top speed is where it stops gaining in its top gear, under 0.05 km/h in a second,
    // D-160: the most it reached in 60 s read when a speed it only nears crossed a line)
    let (mut limited, mut second_ago) = (0u32, VecDeque::new());
    for t in 1..=3600 {
        g.step();
        g.players[0].input.f = 1.0;
        let d = read(&g);
        // (D-160's look: `NUMBERS_TRACE` prints the run every tick)
        if std::env::var("NUMBERS_TRACE").is_ok() {
            eprintln!(
                "NTRACE {model} t {:.3} kmh {:.3} gear {} road {:.0} wheel {:.0} rpm {:.0} slip {:.4} wait {wait}",
                t as f32 * DT,
                d.speed * 3.6,
                d.gear,
                d.road,
                d.wheel,
                d.rpm,
                d.slip
            );
        }
        if to_100.is_nan() && d.speed * 3.6 >= 100.0 {
            to_100 = t as f32 * DT;
        }
        top = top.max(d.speed * 3.6);
        if d.blown || (d.gear == top_gear && on_red_line(&d, redline)) {
            break;
        }
        if d.gear == top_gear {
            second_ago.push_back(d.speed * 3.6);
            if second_ago.len() > 60 {
                let then = second_ago.pop_front().unwrap_or(0.0);
                if d.speed * 3.6 - then < 0.05 {
                    top = d.speed * 3.6;
                    break;
                }
            }
        }
        wait = wait.saturating_sub(1);
        let up = change_up(&d, redline, &mut limited);
        if up && d.gear < top_gear && wait == 0 {
            // (off the gas for the shift, D-85)
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            wait = 30;
            limited = 0;
        }
    }
    // from 100 km/h, S held
    let (mut g, read) = in_a(model);
    g.players[0].input.f = 1.0;
    let (mut wait, mut limited) = (0u32, 0u32);
    for _ in 0..3600 {
        g.step();
        g.players[0].input.f = 1.0;
        let d = read(&g);
        if d.speed * 3.6 >= 100.0 {
            break;
        }
        wait = wait.saturating_sub(1);
        if change_up(&d, redline, &mut limited) && d.gear < top_gear && wait == 0 {
            limited = 0;
            // (off the gas for the shift, D-85)
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            wait = 30;
        }
    }
    let slot = match g.players[0].mode {
        Mode::Drive { veh } => veh,
        _ => panic!("not driving"),
    };
    let from = g.body_at(g.vehs[slot].built.chassis);
    g.players[0].input.f = -1.0;
    let mut stop_s = f32::NAN;
    for t in 1..=1200 {
        g.step();
        if read(&g).speed.abs() < 0.3 {
            stop_s = t as f32 * DT;
            break;
        }
    }
    let stop_m = (g.body_at(g.vehs[slot].built.chassis) - from)
        .with_y(0.0)
        .length();
    Numbers {
        to_100,
        top,
        stop_m,
        stop_s,
    }
}

#[test]
#[ignore = "a measure: cargo test -p play car_numbers -- --ignored --nocapture"]
fn car_numbers() {
    let models = std::env::var("CAR_NUMBERS").unwrap_or("sedan,police,jeep2".into());
    for m in models.split(',') {
        println!("NUMBERS {m}: {:?}", numbers(m));
    }
}

/// The sedan and the police car, measured with `numbers` on 92441f5, before the dually's six
/// wheels went into the code every car is driven by. With the parked hand brake (D-53) off,
/// both measured the same to the last digit after it; on, a car stands its first half second
/// braked before it is driven, and the police car reached 100 km/h 0.17 s later (7.82 s), the
/// sedan 0.02 s later (9.80 s), their tops and stops within 0.5%.
///
/// Measured again on b3067eb (before D-96): the sedan 10.00 s to 100 km/h, 153.8 km/h at the
/// top, stopped from 100 km/h in 38.35 m and 2.78 s; the police car 7.87 s, 188.3 km/h, 38.86 m,
/// 2.80 s. Since D-96 a car braked to a stop in a high gear lugs and stalls on the way, its idle
/// pushing until it does: the stops below are this branch's, the rest as on b3067eb.
///
/// Taken again for D-160 (the owner: "tests should be made to be as predictable and
/// deterministic as possible"): Jolt built from source with the stamp change, and the test's
/// driver changing up after a moment on the limiter as well as at 0.9 of the red line, its top
/// speed where it stops gaining in top gear. They were the sedan [10.000001, 153.80574,
/// 38.83416, 2.9] and the police car [7.8666673, 188.27965, 39.29054, 2.9]; the police car had
/// read 7.82 or 8.57 s and 187.5 or 180.9 km/h by whether its tyres caught their grip a tick
/// before the end of first and whether its speed in fourth crept past the change-up line.
///
/// Taken again for D-168's parkrest addition (the owner, 2026-11-21: "yes the springs sound
/// good"): both cars stand on springs that carry their whole weight, off their bump stops, and
/// push at their treads' middles. They were the sedan [8.633334, 151.61473, 39.074085,
/// 3.0500002] and the police car [7.4500003, 187.36223, 37.914276, 2.766667].
///
/// Taken again for D-202 step two's cabin frame, on by default (the owner, 2026-11-26: "cabin
/// frame start with sedan"): both cars carry their cabin cages. They were the sedan [8.05,
/// 154.01634, 38.99056, 3.0333335] and the police car [7.3500004, 187.43689, 37.87714, 2.766667];
/// caged, the sedan [8.183333, 152.27184, 38.760315, 2.9] (its stop 0.13 s shorter, 4.4%) and the
/// police car [7.3333335, 186.80841, 37.78188, 2.766667].
///
/// Taken again for the cage's bare points' mass taken off the chassis (D-202 step two's addition,
/// softcar2-on: the caged car weighs what the plain one does). The sedan was [8.183333, 152.27184,
/// 38.760315, 2.9]; now [8.283334, 154.66524, 39.30223, 3.0833335] (its stop 0.18 s longer, 6.3%).
///
/// Taken again for carscale (D-202's carscale addition: the sedan made 1.10 times its size, caged):
/// it was [8.283334, 154.66524, 39.30223, 3.0833335]; now [8.033334, 154.34595, 39.131927,
/// 3.0333335] (to 100 km/h 0.25 s sooner, 3.0%).
#[test]
fn the_cars_drive_as_they_did() {
    for (model, was) in [
        ("sedan", [8.033334f32, 154.34595, 39.131927, 3.0333335]),
        ("police", [7.3333335, 186.80841, 37.78188, 2.766667]),
    ] {
        let n = numbers(model);
        println!("NUMBERS {model}: {n:?}, was {was:?}");
        let now = [n.to_100, n.top, n.stop_m, n.stop_s];
        for (a, b) in now.iter().zip(was) {
            assert!(
                (a - b).abs() <= 0.03 * b.abs(),
                "{model}: {now:?}, was {was:?}"
            );
        }
    }
}

/// A game with player 0 in a fresh dually (as the game tunes it, then `adjust`ed) at one end
/// of a floor 3 km long, facing along it, in first, a second in; its slot and the floor.
fn in_the_dually(adjust: &dyn Fn(&mut VehicleFile)) -> (Game, usize, BodyId) {
    in_the_dually_of(1987, adjust)
}

/// `in_the_dually` in the town of `seed` (D-137: the street test judges three towns together).
fn in_the_dually_of(seed: u32, adjust: &dyn Fn(&mut VehicleFile)) -> (Game, usize, BodyId) {
    let g = Game::new(seed, &repo_root()).expect("a game");
    in_the_dually_in(g, adjust)
}

/// `in_the_dually_of` in a game already made (one given bodies of no account, D-160).
fn in_the_dually_in(mut g: Game, adjust: &dyn Fn(&mut VehicleFile)) -> (Game, usize, BodyId) {
    let (tx, _rx) = mpsc::channel();
    drop(_rx);
    g.join(tx);
    let floor = g
        .world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "dually")
        .expect("the lot's dually");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("dually"))).unwrap();
    tune(&mut file);
    adjust(&mut file);
    g.despawn_vehicle(slot);
    // (D-160's probe: `PROBE_NUDGE=X` starts the truck X m to the side, a knife edge's test)
    let nudge: f32 = std::env::var("PROBE_NUDGE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    g.spawn_vehicle(
        "dually",
        file,
        group,
        Vec3::new(1000.0 + nudge, 0.0, -1450.0),
        0.0,
        false,
        None,
    )
    .unwrap();
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    (g, slot, floor)
}

/// A sedan parked across the truck's line, dead ahead of the plow's point.
const ON_THE_POINT: [(&str, f32, f32); 1] = [("sedan", 0.0, 0.0)];

/// What the dually did down a street with things in its way (`plow`).
#[derive(Debug)]
struct Plowed {
    /// km/h: as its plow reached the first thing, the least from there on, and as its tail
    /// left the last thing 20 m behind.
    before: f32,
    least: f32,
    after: f32,
    /// The most its frame rose above where it rode before the first thing (m), and pitched
    /// nose up (degrees); the ticks one of its wheels stood on something other than the road.
    rose: f32,
    pitched: f32,
    on_top: u32,
    /// The ticks one of its wheels stood on a car (its chassis or a piece still on it, D-160).
    on_car: u32,
    /// What its wheels stood on that was not the road.
    stood_on: Vec<&'static str>,
    /// How far it went from meeting the first thing until that thing was 2.5 m off its line.
    first_off: f32,
    /// Each thing: what it is, where it was left across the street (m from the truck's line,
    /// + to its left), and whether it was cleared to the left or the right, is still being
    /// carried ahead of the plow, or lies in the truck's own track behind it (driven over).
    things: Vec<(&'static str, f32, &'static str)>,
    /// Zombies taken apart, explosions, and whether its driver was still driving at the end.
    gibbed: usize,
    booms: usize,
    driving: bool,
    /// Each blast: the tick, and where against the truck's frame (m ahead of its middle, m to
    /// its left).
    blasts: Vec<(u64, f32, f32)>,
    /// Each car's pieces no longer welded at the end (torn off, or a door unlatched).
    loose: Vec<String>,
}

impl Plowed {
    fn cars(&self, how: &str) -> usize {
        self.things
            .iter()
            .filter(|(k, _, _)| k.starts_with("sedan") || k.starts_with("police"))
            .filter(|(_, _, h)| *h == how)
            .count()
    }

    /// The run in a word, the first of these that holds (D-60's sorting): "killed" (its
    /// driver no longer driving), "stopped" (under 2 km/h once it met the first thing),
    /// "climbed" (a wheel stood on a car, a crate, a barrel or anything else but a zombie,
    /// its flesh, or a piece knocked off a car), "carried" (a car still on the plow or left on
    /// its line), "cleared".
    fn verdict(&self) -> &'static str {
        if !self.driving {
            "killed"
        } else if self.least < 2.0 {
            "stopped"
        } else if self
            .stood_on
            .iter()
            .any(|k| !k.starts_with("zombie") && *k != "flesh" && *k != "a piece off a car")
        {
            "climbed"
        } else if self.cars("carried") + self.cars("under") > 0 {
            "carried"
        } else {
            "cleared"
        }
    }
}

/// The verdicts in the order they are counted.
const VERDICTS: [&str; 5] = ["cleared", "carried", "climbed", "killed", "stopped"];

/// Where a thing in the dually's way is: a vehicle's chassis, a loose body, a zombie.
enum Thing {
    Body(BodyId),
    Zombie(usize),
}

/// A street of sedans and a police car parked across it, three crates, two barrels and three
/// zombies, each (what, m across from the truck's line, m along from the first).
const STREET: [(&str, f32, f32); 12] = [
    ("sedan", 0.0, 0.0),
    ("sedan", 0.7, 25.0),
    ("sedan", -0.7, 50.0),
    ("police", 0.3, 75.0),
    ("crate", -1.1, 100.0),
    ("crate", 0.1, 100.0),
    ("crate", 1.2, 100.0),
    ("barrel", -0.6, 115.0),
    ("barrel", 0.6, 115.0),
    ("zombie", -0.8, 130.0),
    ("zombie", 0.3, 130.0),
    ("zombie", 1.2, 131.0),
];

/// The dually down the 3 km floor at `kmh` (the gas held to it by the speed, a paddle up at
/// 90% of the redline, the wheel kept to the middle of the street) through what `street` lays
/// across its way, the first thing 90 m ahead of it.
fn plow(
    kmh: f32,
    adjust: &dyn Fn(&mut VehicleFile),
    street: &[(&'static str, f32, f32)],
) -> Plowed {
    // (PLOW_SHIFT: every thing this far further left, m, a street a little different)
    let shift: f32 = std::env::var("PLOW_SHIFT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    plow_at(kmh, adjust, street, 1987, shift)
}

/// `plow` in the town of `seed`, the street laid `shift` m further left.
fn plow_at(
    kmh: f32,
    adjust: &dyn Fn(&mut VehicleFile),
    street: &[(&'static str, f32, f32)],
    seed: u32,
    shift: f32,
) -> Plowed {
    let g = Game::new(seed, &repo_root()).expect("a game");
    plow_in(g, seed, kmh, adjust, street, shift, None)
}

/// `plow_at` in a game already made in the town of `seed`, every scene body's state each tick written to `trace`
/// if given (D-160).
fn plow_in(
    g: Game,
    seed: u32,
    kmh: f32,
    adjust: &dyn Fn(&mut VehicleFile),
    street: &[(&'static str, f32, f32)],
    shift: f32,
    mut trace: Option<&mut dyn std::io::Write>,
) -> Plowed {
    let (mut g, slot, floor) = in_the_dually_in(g, adjust);
    let line = 1000.0;
    let z0 = -1360.0;
    let mut crates = (0..g.objs.len())
        .filter(|&i| g.objs[i].alive && g.objs[i].mat == "wood")
        .filter_map(|i| g.objs[i].body)
        .collect::<Vec<_>>()
        .into_iter();
    let mut barrels = (0..g.barrels.len())
        .map(|i| g.barrels[i].body)
        .collect::<Vec<_>>()
        .into_iter();
    let mut things = Vec::new();
    for &(kind, x, z) in street {
        let at = Vec3::new(line + x + shift, 0.0, z0 + z);
        let thing = match kind {
            k if k.starts_with("sedan") || k.starts_with("police") => {
                // (parked across the street, or along it, or at an angle, "sedan@60" turned
                // 60 degrees from along; its hand brake on as every parked car's is; or free,
                // its hand brake off, as the town's were before D-53)
                let model = if kind.starts_with("police") {
                    "police"
                } else {
                    "sedan"
                };
                let heading = match kind.split_once('@') {
                    Some((_, h)) => h.parse().expect("a heading"),
                    None if kind == "sedan along" => 0.0,
                    None => 90.0,
                };
                let s = set_down(&mut g, model, at, heading);
                if kind == "sedan free" {
                    g.vehs[s]
                        .built
                        .set_input(&mut g.world, DriverInput::default());
                }
                Thing::Body(g.vehs[s].built.chassis)
            }
            "crate" | "barrel" => {
                let (b, up) = if kind == "crate" {
                    (crates.next().expect("a crate"), 0.5)
                } else {
                    (barrels.next().expect("a barrel"), 0.46)
                };
                let mut body = g.world.body_mut(b).unwrap();
                let _ = body.set_position(v3(at + Vec3::Y * up), oxijolt::Activation::Activate);
                let _ = body.set_rotation(Quat::IDENTITY.into(), oxijolt::Activation::Activate);
                let _ = body.set_linear_velocity(Vec3::ZERO.into());
                let _ = body.set_angular_velocity(Vec3::ZERO.into());
                Thing::Body(b)
            }
            _ => {
                g.spawn_zombie(at, std::f32::consts::PI).expect("a zombie");
                // (followed by its pelvis's object, which a zombie torn apart keeps)
                let pelvis = g.zombies.last().expect("a zombie").body.parts[h::PELVIS];
                let obj = g
                    .objs
                    .iter()
                    .position(|o| o.alive && o.body == Some(pelvis))
                    .expect("its pelvis drawn");
                Thing::Zombie(obj)
            }
        };
        things.push((kind, thing));
    }
    // (D-160's probe: `PROBE_AFTER_STREET=N` bodies of no account made after the street)
    let after: usize = std::env::var("PROBE_AFTER_STREET")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let cube = Shape::new_box(oxijolt::Vec3::new(0.025, 0.025, 0.025)).unwrap();
    for i in 0..after {
        let _ = g.world.create_body(
            &cube,
            &BodySettings::new_dynamic()
                .position(RVec3::new(-600.0 + 0.2 * i as f32, 0.03, 700.0))
                .mass(0.001)
                .activation(oxijolt::Activation::DontActivate),
        );
    }
    let at_of = |g: &Game, t: &Thing| match t {
        Thing::Body(b) => g.body_at(*b),
        Thing::Zombie(o) => g.objs[*o]
            .body
            .filter(|_| g.objs[*o].alive)
            .map_or(Vec3::NAN, |b| g.body_at(b)),
    };
    let redline = g.vehs[slot].file.engine.rpm[1];
    // (how far ahead of the frame's middle the plow's point is)
    let ahead = g.vehs[slot]
        .file
        .panels
        .iter()
        .filter(|p| p.id.starts_with("plow"))
        .map(|p| {
            let [x, y, z] = p.tilt.map(f32::to_radians);
            let q = Quat::from_euler(glam::EulerRot::XYZ, x, y, z);
            let h = Vec3::from(p.size) / 2.0;
            p.at[2]
                + (q * Vec3::new(h.x, 0.0, 0.0)).z.abs()
                + (q * Vec3::new(0.0, 0.0, h.z)).z.abs()
                + (q * Vec3::new(0.0, h.y, 0.0)).z.abs()
        })
        .fold(0.0f32, f32::max);
    let first = z0 + street.iter().map(|t| t.2).fold(f32::MAX, f32::min);
    let last = z0 + street.iter().map(|t| t.2).fold(f32::MIN, f32::max);
    let target = kmh / 3.6;
    // (PLOW_RUNOUT: metres its tail goes past the last thing, 20 unless given)
    let runout: f32 = std::env::var("PLOW_RUNOUT")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(20.0);
    let (mut before, mut least, mut after) = (f32::NAN, f32::MAX, f32::NAN);
    let (mut ride, mut rides) = ((0.0f32, 0.0f32), 0u32);
    let (mut rose, mut pitched, mut on_top, mut on_car) = (0.0f32, 0.0f32, 0u32, 0u32);
    let mut stood_on: Vec<&'static str> = Vec::new();
    let (mut met, mut first_off) = (0.0f32, f32::NAN);
    let (mut gibbed, mut booms, mut wait) = (0, 0, 0u32);
    let mut blasts = Vec::new();
    // (D-160's probe: `PLOW_HASH=FILE` writes every scene body's state, bit for bit, each tick,
    // with its Jolt id)
    let mut file = std::env::var("PLOW_HASH").ok().map(|f| {
        std::io::BufWriter::new(
            std::fs::File::create(format!("{f}.{seed}.{kmh}")).expect("a trace file"),
        )
    });
    g.events.clear();
    for _ in 0..3600 {
        let Some((p, r)) = pose(&g.world, g.vehs[slot].built.chassis) else {
            break;
        };
        let vel = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let nose = r * Vec3::Z;
        let speed = vel.dot(nose);
        let pitch = nose.y.clamp(-1.0, 1.0).asin().to_degrees();
        let tip = p.z + ahead * nose.z;
        if tip < first - 3.0 {
            ride = (ride.0 + p.y, ride.1 + pitch);
            rides += 1;
        } else {
            let (y0, p0) = (ride.0 / rides as f32, ride.1 / rides as f32);
            if p.y - y0 > rose.max(0.15) && std::env::var("PLOW_TRACE").is_ok() {
                eprintln!(
                    "  ROSE {:.2} m at t {} z {:.1}, on {stood_on:?}",
                    p.y - y0,
                    g.tick,
                    p.z
                );
            }
            rose = rose.max(p.y - y0);
            pitched = pitched.max(pitch - p0);
            if before.is_nan() && tip >= first - 1.0 {
                before = speed * 3.6;
                met = p.z;
            }
            // (the first thing in its way off the plow: 2.5 m to the side of its line)
            if !before.is_nan() && first_off.is_nan() {
                if let Some((_, t)) = things.first() {
                    if (at_of(&g, t).x - line).abs() > 2.5 {
                        first_off = p.z - met;
                    }
                }
            }
            if !before.is_nan() {
                least = least.min(speed * 3.6);
            }
        }
        if p.z - 3.6 > last + runout {
            after = speed * 3.6;
            break;
        }
        // the driver: the gas to the speed, a paddle up near the redline, the wheel to the line
        let input = &mut g.players[0].input;
        input.f = ((target - speed) * 0.8).clamp(0.0, 1.0);
        input.s = (0.4 * (p.x - line) + 2.0 * nose.x.atan2(nose.z)).clamp(-1.0, 1.0);
        let v = &g.vehs[slot];
        let road = v.file.gearbox.ratios[(v.gear.max(1) - 1) as usize]
            * v.file.gearbox.final_ratio
            * speed.abs()
            / v.file.wheels.radius
            * 60.0
            / std::f32::consts::TAU;
        wait = wait.saturating_sub(1);
        if v.gear >= 1 && road > 0.9 * redline && wait == 0 {
            // (off the gas for the shift, D-85)
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            wait = 30;
        }
        if std::env::var("PLOW_TRACE").is_ok() && g.tick % 10 == 0 {
            let near: Vec<String> = things
                .iter()
                .filter_map(|(k, t)| {
                    let q = at_of(&g, t);
                    let yaw = match t {
                        Thing::Body(b) => pose(&g.world, *b).map_or(0.0, |(_, r)| {
                            let f = r * Vec3::Z;
                            f.x.atan2(f.z).to_degrees()
                        }),
                        Thing::Zombie(_) => 0.0,
                    };
                    ((q.z - tip).abs() < 8.0)
                        .then(|| format!("{k} {:.2} {:+.2} yaw {yaw:.0}", q.x - line, q.z - tip))
                })
                .collect();
            let (drive, spin) = match v.built.vehicle {
                Ride::Car(id) => g.world.vehicle(id).map_or((0.0, 0.0), |c| {
                    let w = c.wheels();
                    (
                        w.iter().map(|w| w.longitudinal_lambda).sum::<f32>() / DT,
                        w.iter().map(|w| w.angular_velocity).sum::<f32>() / w.len() as f32
                            * v.file.wheels.radius,
                    )
                }),
                _ => (0.0, 0.0),
            };
            eprintln!(
                "  drive {:.1} kN wheels {:.1} km/h brake {:.2} t {} | y {:.2} z {:.1} x {:.2} {:.1} km/h gear {} rpm {:.0} gas {:.2} steer {:.2} pitch {pitch:.1}; next {near:?}",
                drive / 1000.0,
                spin * 3.6,
                v.built.input.brake,
                g.tick,
                p.y,
                p.z,
                p.x - line,
                speed * 3.6,
                v.gear,
                v.revs,
                g.players[0].input.f,
                g.players[0].input.s
            );
        }
        if let Some(out) = file.as_mut() {
            trace_state(&g, slot, &things, out, true);
        }
        if let Some(out) = trace.as_mut() {
            trace_state(&g, slot, &things, *out, false);
        }
        g.step();
        gibbed += g.events.iter().filter(|e| e["k"] == "gib").count();
        booms += g.events.iter().filter(|e| e["k"] == "boom").count();
        for e in g.events.iter().filter(|e| e["k"] == "boom") {
            let at = Vec3::new(
                e["at"][0].as_f64().unwrap_or(0.0) as f32,
                e["at"][1].as_f64().unwrap_or(0.0) as f32,
                e["at"][2].as_f64().unwrap_or(0.0) as f32,
            );
            let d = r.inverse() * (at - p);
            blasts.push((
                g.tick,
                (d.z * 100.0).round() / 100.0,
                (d.x * 100.0).round() / 100.0,
            ));
        }
        let torn = g.events.iter().any(|e| e["k"] == "gib");
        g.events.clear();
        if let Ride::Car(id) = g.vehs[slot].built.vehicle {
            if let Ok(c) = g.world.vehicle(id) {
                let under: Vec<BodyId> = c
                    .wheels()
                    .iter()
                    .filter_map(|w| w.contact.as_ref().map(|c| c.body))
                    .filter(|b| *b != floor)
                    .collect();
                on_top += !under.is_empty() as u32;
                let mut car_now = false;
                for b in under {
                    let what = things
                        .iter()
                        .find(|(_, t)| match t {
                            // (a car is its chassis and the pieces still on it)
                            Thing::Body(x) => {
                                *x == b
                                    || g.vehs.iter().any(|v| {
                                        v.built.chassis == *x
                                            && v.built
                                                .panels
                                                .iter()
                                                .any(|p| p.body == b && p.weld.is_some())
                                    })
                            }
                            Thing::Zombie(o) => g.zombies.iter().any(|z| {
                                z.body.parts.contains(&b)
                                    && g.objs[*o].body.is_some_and(|p| z.body.parts.contains(&p))
                            }),
                        })
                        .map(|(k, _)| *k)
                        .or_else(|| {
                            // (what a zombie run over came apart into, flung ahead of it)
                            g.pieces
                                .iter()
                                .any(|p| p.parts.contains(&b))
                                .then_some("zombie pieces")
                        })
                        .or_else(|| {
                            // (a piece off a car, torn off or swinging on its hinge: what the
                            // plow knocked off it, not the car; or a piece of another car)
                            g.vehs.iter().find_map(|v| {
                                v.built.panels.iter().find(|p| p.body == b).map(|p| {
                                    if p.weld.is_some() {
                                        "a car's panel"
                                    } else {
                                        "a piece off a car"
                                    }
                                })
                            })
                        })
                        .or_else(|| {
                            g.objs
                                .iter()
                                .find(|o| o.alive && o.body == Some(b))
                                .map(|o| o.mat)
                        })
                        .unwrap_or_else(|| {
                            // (its mass and where it is, to tell what it was)
                            // (a body gone by the end of a tick a zombie came apart in is one
                            // of its parts, swapped for pieces: the run-over rule, D-24)
                            let (m, kind, at) =
                                g.world.body(b).ok().map_or((0.0, "gone", Vec3::ZERO), |x| {
                                    (
                                        x.mass().unwrap_or(0.0),
                                        if x.motion_type() == MotionType::Static {
                                            "static"
                                        } else {
                                            "moving"
                                        },
                                        Vec3::from(x.position()),
                                    )
                                });
                            if kind == "gone" && torn {
                                return "zombie torn apart under it";
                            }
                            Box::leak(
                                format!(
                                    "something else, {kind}, {m:.0} kg at {:.0} {:.1} {:.0}",
                                    at.x, at.y, at.z
                                )
                                .into_boxed_str(),
                            )
                        });
                    car_now |= what.starts_with("sedan") || what.starts_with("police");
                    if !stood_on.contains(&what) {
                        stood_on.push(what);
                    }
                }
                on_car += car_now as u32;
            }
        }
    }
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let tip = p.z + ahead * (r * Vec3::Z).z;
    let loose = g
        .vehs
        .iter()
        .filter(|v| {
            things
                .iter()
                .any(|(_, t)| matches!(t, Thing::Body(b) if *b == v.built.chassis))
        })
        .map(|v| {
            let off: Vec<&str> = v
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .map(|p| p.id.as_str())
                .collect();
            format!("{}: {off:?}", v.model)
        })
        .collect();
    let things = things
        .iter()
        .map(|(kind, t)| {
            let q = at_of(&g, t);
            let across = q.x - line;
            let how = if q.is_nan() {
                "gone"
            } else if q.z > tip - 1.0 && across.abs() < 2.0 {
                "carried"
            } else if across.abs() < 1.25 {
                "under"
            } else if across > 0.0 {
                "left"
            } else {
                "right"
            };
            (*kind, (across * 100.0).round() / 100.0, how)
        })
        .collect();
    Plowed {
        before,
        least,
        after,
        rose,
        pitched,
        on_top,
        on_car,
        stood_on,
        first_off,
        things,
        gibbed,
        booms,
        driving: g.players[0].mode == Mode::Drive { veh: slot },
        blasts,
        loose,
    }
}

/// D-160's probe: each scene body's state bit for bit (the dually and its panels, the street's
/// cars and theirs, the crates, barrels and zombies), a line each, and its Jolt id.
fn trace_state(
    g: &Game,
    slot: usize,
    things: &[(&'static str, Thing)],
    out: &mut dyn std::io::Write,
    ids: bool,
) {
    let mut bodies: Vec<(String, BodyId)> = Vec::new();
    let car = |bodies: &mut Vec<(String, BodyId)>, name: &str, v: &Veh| {
        bodies.push((format!("{name}.chassis"), v.built.chassis));
        for p in &v.built.panels {
            bodies.push((format!("{name}.{}", p.id), p.body));
        }
    };
    car(&mut bodies, "dually", &g.vehs[slot]);
    for (i, (k, t)) in things.iter().enumerate() {
        match t {
            Thing::Body(b) => match g.vehs.iter().find(|v| v.built.chassis == *b) {
                Some(v) => car(&mut bodies, &format!("{i}{k}"), v),
                None => bodies.push((format!("{i}{k}"), *b)),
            },
            Thing::Zombie(o) => {
                if let Some(z) = g
                    .zombies
                    .iter()
                    .find(|z| g.objs[*o].body.is_some_and(|p| z.body.parts.contains(&p)))
                {
                    for (j, b) in z.body.parts.iter().enumerate() {
                        bodies.push((format!("{i}{k}.{j}"), *b));
                    }
                }
            }
        }
    }
    for (name, b) in bodies {
        let Ok(x) = g.world.body(b) else {
            let _ = writeln!(out, "{} {name} gone", g.tick);
            continue;
        };
        let p = Vec3::from(x.position());
        let q = Quat::from(x.rotation());
        let v = Vec3::from(x.linear_velocity());
        let w = Vec3::from(x.angular_velocity());
        let bits: Vec<String> = [
            p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, w.x, w.y, w.z,
        ]
        .iter()
        .map(|f| format!("{:08x}", f.to_bits()))
        .collect();
        let id = if ids {
            format!(" id{}", b.index())
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "{} {name}{id} {} {}",
            g.tick,
            x.is_active() as u8,
            bits.join(" ")
        );
    }
}

/// The dually down `street` at each speed from 30 to 50 km/h by 2, each in a game of its own
/// on a thread of its own: the speed and what the plow did, a line each printed.
fn plow_sweep(name: &str, street: &[(&'static str, f32, f32)]) -> Vec<(f32, Plowed)> {
    let shift: f32 = std::env::var("PLOW_SHIFT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    plow_sweep_at(name, street, 1987, shift)
}

/// `plow_sweep` in the town of `seed`, the street laid `shift` m further left.
fn plow_sweep_at(
    name: &str,
    street: &[(&'static str, f32, f32)],
    seed: u32,
    shift: f32,
) -> Vec<(f32, Plowed)> {
    let runs: Vec<(f32, Plowed)> = std::thread::scope(|s| {
        let runs: Vec<_> = (0..11)
            .map(|i| 30.0 + 2.0 * i as f32)
            .map(|kmh| s.spawn(move || (kmh, plow_at(kmh, &|_| {}, street, seed, shift))))
            .collect();
        runs.into_iter().map(|r| r.join().expect("a run")).collect()
    });
    for (kmh, r) in &runs {
        println!(
            "PLOW {name} at {kmh} km/h: {}, {:.1} km/h meeting the first thing, {:.1} at the least, {:.1} leaving; the first thing off its line in {:.1} m; rose {:.2} m, pitched {:.1} deg, {} ticks a wheel on {:?}; {} zombies apart, {} blasts {:?}; {:?}; off the cars {:?}",
            r.verdict(),
            r.before,
            r.least,
            r.after,
            r.first_off,
            r.rose,
            r.pitched,
            r.on_top,
            r.stood_on,
            r.gibbed,
            r.booms,
            r.blasts,
            r.things,
            r.loose
        );
    }
    let counts: Vec<String> = VERDICTS
        .iter()
        .map(|v| {
            format!(
                "{v} {}",
                runs.iter().filter(|r| r.1.verdict() == *v).count()
            )
        })
        .collect();
    println!("PLOW {name}: {}", counts.join(", "));
    runs
}

/// How many of a sweep's runs ended `verdict`.
fn count(runs: &[(f32, Plowed)], verdict: &str) -> usize {
    runs.iter().filter(|(_, r)| r.verdict() == verdict).count()
}

/// Whether a wheel stood on a car (its chassis or a piece still on it) in a run.
fn on_a_car(r: &Plowed) -> bool {
    r.stood_on
        .iter()
        .any(|k| k.starts_with("sedan") || k.starts_with("police"))
}

/// Ticks a wheel must stand on a car for the street test to count it (D-160): a tenth of a
/// second. A wheel that grazes a car's edge for a tick at 50 km/h (risen 0.08 to 0.13 m) does or
/// does not happen with the truck started 1 mm aside; riding up onto a car lasts.
const ON_A_CAR: u32 = 6;

/// Whether a wheel stood on a car for `ON_A_CAR` ticks or more in a run (D-160).
fn rode_on_a_car(r: &Plowed) -> bool {
    r.on_car >= ON_A_CAR
}

/// Whether every car ended off to a side, not carried on the plow nor left on its line, whatever
/// else happened in the run (D-160: a barrel that rolls back under a wheel and kills the driver,
/// D-31, is not the plow's doing and no longer hides how it cleared the street).
fn cars_cleared(r: &Plowed) -> bool {
    r.cars("carried") + r.cars("under") == 0
}

#[test]
fn the_dually_plows_a_street() {
    // the owner: "a snow plow attached that can basically clear a road easily". D-53's
    // street, three sedans and a police car parked across it with their hand brakes on, three
    // crates, two barrels and three zombies, at each speed from 30 to 50 km/h by 2, as laid in
    // three towns (seeds 1987, 7 and 42), 33 runs judged together (D-137: one town's draw flipped
    // whenever any body was added anywhere, D-60, D-69). It never stops on the street as laid;
    // over the 33, every car goes off to a side at most and a wheel is on a car at a few at most,
    // each held one short of the worst of the record's three draws (as laid, 0.15 m left, 0.1 m
    // right, each over the three towns: `plow_record`, D-69's rule). A barrel the plow knocks
    // aside can still roll back under a wheel and go off (D-31).
    let mut runs = Vec::new();
    for seed in PLOW_TOWNS {
        runs.extend(plow_sweep_at(
            &format!("D-53's street, town {seed}"),
            &STREET,
            seed,
            0.0,
        ));
    }
    // (D-160: no longer known flaky. Bodies made elsewhere no longer change a run at all, and the
    // two things that turned with a hair's difference in the truck's start are not what is asked:
    // a wheel grazing a car for a tick counts only once it stands there a tenth of a second, and a
    // run counts as cleared when every car ended off to a side, whether or not a barrel killed the
    // driver after, D-31; the kills are printed. The owner, 2026-11-12: "tests should be made to
    // be as predictable and deterministic as possible")
    let stopped = count(&runs, "stopped");
    let cleared = runs.iter().filter(|(_, r)| cars_cleared(r)).count();
    let on_cars = runs.iter().filter(|(_, r)| rode_on_a_car(r)).count();
    println!(
        "PLOW the three towns: every car off to a side in {cleared} of 33, a wheel on a car {ON_A_CAR} ticks or more in {on_cars}, stopped in {stopped}, the driver killed in {}, a wheel on a car at all in {}",
        count(&runs, "killed"),
        runs.iter().filter(|(_, r)| on_a_car(r)).count()
    );
    assert_eq!(stopped, 0, "it stopped in {stopped} runs");
    assert!(
        cleared >= PLOW_CLEARS,
        "every car off to a side at {cleared} of 33 runs (at least {PLOW_CLEARS})"
    );
    assert!(
        on_cars <= PLOW_ON_CARS,
        "a wheel on a car {ON_A_CAR} ticks or more in {on_cars} runs (at most {PLOW_ON_CARS})"
    );
}

/// D-160's probe: one run of D-53's street, `PROBE_KMH` (50) in town `PROBE_SEED` (42), its
/// verdict and numbers printed; with `PLAY_PROBE_BOXES` and `PLOW_HASH` it says what bodies of
/// no account do to it.
#[test]
#[ignore = "a probe: cargo test --release -p play plow_probe -- --ignored --nocapture"]
fn plow_probe() {
    let kmh: f32 = std::env::var("PROBE_KMH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50.0);
    let seed: u32 = std::env::var("PROBE_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(42);
    let t0 = std::time::Instant::now();
    let r = plow_at(kmh, &|_| {}, &STREET, seed, 0.0);
    println!(
        "PROBE ({:.1} s) town {seed} at {kmh}: {}, rose {:.3} m, {} ticks a wheel on {:?}, least {:.2} km/h; {:?}",
        t0.elapsed().as_secs_f32(),
        r.verdict(),
        r.rose,
        r.on_top,
        r.stood_on,
        r.least,
        r.things
    );
}

/// A writer that only hashes what it is given (D-160).
struct Hashing(std::collections::hash_map::DefaultHasher);

impl std::io::Write for Hashing {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        std::hash::Hasher::write(&mut self.0, buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn bodies_made_elsewhere_change_no_scene() {
    // D-160: the plow street at 50 km/h in town 42 (where 42 bodies of no account turned a pass
    // into a fail) as laid, with 42 such bodies made last at the first step, and with 42 made
    // and taken away again (every body after them on a freed id): every scene body's position,
    // rotation and velocities bit for bit every tick, the same in all three. And with 42 made
    // awake, each put to sleep by Jolt at its own tick, so the scene's bodies are listed in another
    // order among the awake (D-160's addition, on D-168's sleep): the same again.
    let runs: Vec<(u64, String)> = std::thread::scope(|s| {
        let runs: Vec<_> = [(0usize, 0usize, 0usize), (42, 0, 0), (0, 42, 0), (0, 0, 42)]
            .into_iter()
            .map(|(extra, freed, awake)| {
                s.spawn(move || {
                    let mut g = Game::new(42, &repo_root()).expect("a game");
                    g.extra_bodies = extra;
                    g.freed_bodies = freed;
                    g.awake_bodies = awake;
                    let mut h = Hashing(Default::default());
                    let r = plow_in(g, 42, 50.0, &|_| {}, &STREET, 0.0, Some(&mut h));
                    let said = format!(
                        "{}, rose {} m, {} ticks a wheel on {:?}, {:?}",
                        r.verdict(),
                        r.rose,
                        r.on_top,
                        r.stood_on,
                        r.things
                    );
                    (std::hash::Hasher::finish(&h.0), said)
                })
            })
            .collect();
        runs.into_iter().map(|r| r.join().expect("a run")).collect()
    });
    for (what, r) in [
        "as laid",
        "42 bodies more",
        "42 ids freed",
        "42 more awake, each asleep in turn",
    ]
    .iter()
    .zip(&runs)
    {
        println!("ELSEWHERE {what}: {:016x} {}", r.0, r.1);
    }
    assert_eq!(
        runs[0], runs[1],
        "42 bodies more elsewhere changed the scene"
    );
    assert_eq!(runs[0], runs[2], "42 freed ids changed the scene");
    assert_eq!(
        runs[0], runs[3],
        "42 bodies more awake, asleep in turn, changed the scene"
    );
}

/// The towns the street test lays D-53's street in (D-137).
const PLOW_TOWNS: [u32; 3] = [1987, 7, 42];

/// The plow's record by D-69's method (D-137, the plow on its hinge): D-53's street and a sedan
/// on the point at each speed, laid as they are, 0.15 m left and 0.1 m right, in each of the three
/// towns: each draw's counts, and each shift's over the three towns together.
#[test]
#[ignore = "a measure: cargo test --release -p play plow_record -- --ignored --nocapture"]
fn plow_record() {
    for (name, street) in [("d53", STREET.to_vec()), ("point", ON_THE_POINT.to_vec())] {
        for shift in [0.0f32, 0.15, -0.1] {
            let (mut cleared, mut on_cars, mut stopped) = (0, 0, 0);
            for seed in PLOW_TOWNS {
                let runs = plow_sweep_at(&format!("{name} {seed} {shift}"), &street, seed, shift);
                let (c, o, st) = (
                    count(&runs, "cleared"),
                    runs.iter().filter(|(_, r)| on_a_car(r)).count(),
                    count(&runs, "stopped"),
                );
                println!(
                    "RECORD {name}, town {seed}, shift {shift}: cleared {c} of 11, a wheel on a car in {o}, stopped {st}"
                );
                cleared += c;
                on_cars += o;
                stopped += st;
            }
            println!(
                "RECORD {name}, shift {shift}, the three towns: cleared {cleared} of 33, a wheel on a car in {on_cars}, stopped {stopped}"
            );
        }
    }
}

#[test]
fn the_plow_takes_a_car_off_its_point() {
    // a sedan parked across the truck's line, dead ahead of the point: the plow's hardest car
    // (D-53, D-69). It turns flush against a wing and must slide off along it.
    let runs = plow_sweep("a sedan on the point", &ON_THE_POINT);
    assert!(!runs.iter().any(|(_, r)| on_a_car(r)), "never on it");
    assert_eq!(count(&runs, "stopped"), 0, "it never stopped");
    assert!(
        count(&runs, "cleared") >= POINT_CLEARS,
        "off to a side at {} of 11 speeds",
        count(&runs, "cleared")
    );
}

/// What the sweeps hold the plow to (D-69's rule, the record taken again for the plow on its
/// hinge, D-137: `plow_record`, each street as laid, 0.15 m left and 0.1 m right in each of the
/// three towns): D-53's street over the three towns cleared 32, 32 and 31 of its 33 runs, a wheel
/// on a car in none; a sedan on the point cleared 7 to 11 of its 11 in each town's draws. Each held
/// one short of the worst: the street's over the three towns together, the point's in town 1987.
const PLOW_CLEARS: usize = 30;
const PLOW_ON_CARS: usize = 1;
const POINT_CLEARS: usize = 6;

#[test]
#[ignore = "a measure: cargo test --release -p play plow_options -- --ignored --nocapture"]
fn plow_options() {
    // (D-03: the plow as built against others down the same street. PLOW_OPTIONS, comma-
    // separated, each a `changed` list such as "friction 0.6" or "upright+clutch 10";
    // PLOW_KMH the speeds, 30, 40 and 50 unless given; PLOW_STREET another street, "kind,
    // across,along;..."; PLOW_RUNOUT how far past it; PLOW_TRACE prints as it goes)
    let kmh: Vec<f32> = std::env::var("PLOW_KMH")
        .unwrap_or("30,40,50".into())
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect();
    let options = std::env::var("PLOW_OPTIONS").unwrap_or("as built".into());
    // (PLOW_STREET: a street by name, `streets`, or "kind,across,along;..." in place of it;
    // a kind "sedan@60" is a sedan turned 60 degrees from along the street)
    let street: Vec<(&'static str, f32, f32)> = match std::env::var("PLOW_STREET") {
        Ok(s) => match streets().into_iter().find(|(n, _)| *n == s.trim()) {
            Some((_, st)) => st,
            None => s
                .split(';')
                .filter_map(|t| {
                    let mut f = t.split(',');
                    let kind: &'static str =
                        Box::leak(f.next()?.trim().to_string().into_boxed_str());
                    Some((
                        kind,
                        f.next()?.trim().parse().ok()?,
                        f.next()?.trim().parse().ok()?,
                    ))
                })
                .collect(),
        },
        Err(_) => STREET.to_vec(),
    };
    for o in options.split(',') {
        let o = o.trim();
        let adjust = |f: &mut VehicleFile| changed(f, o);
        let mut tally = Vec::new();
        for &k in &kmh {
            let r = plow(k, &adjust, &street);
            println!("PLOW {o} at {k} km/h: {} {r:?}", r.verdict());
            tally.push((k, r.verdict()));
        }
        let counts: Vec<String> = VERDICTS
            .iter()
            .map(|v| format!("{v} {}", tally.iter().filter(|t| t.1 == *v).count()))
            .collect();
        println!("PLOW TALLY {o}: {} | {tally:?}", counts.join(", "));
    }
}

#[test]
#[ignore = "a measure: PLOW_OPTIONS=\"sweep 40\" cargo test --release -p play plow_panels -- --ignored --nocapture"]
fn plow_panels() {
    // (the plow's pieces as a `changed` list leaves them, to write into the file)
    let o = std::env::var("PLOW_OPTIONS").unwrap_or_default();
    let mut f = vehicle::load(&repo_root().join(vehicle::model_path("dually"))).unwrap();
    changed(&mut f, &o);
    for p in f.panels.iter().filter(|p| p.id.starts_with("plow")) {
        println!(
            "PANEL {}: at {:?} size {:?} tilt {:?} friction {:?}",
            p.id, p.at, p.size, p.tilt, p.friction
        );
    }
    // (how far each piece reaches along the truck, its corners against the frame's middle)
    let reach = |p: &vehicle::Panel| {
        let [x, y, z] = p.tilt.map(f32::to_radians);
        let q = Quat::from_euler(glam::EulerRot::XYZ, x, y, z);
        let h = Vec3::from(p.size) / 2.0;
        (0..8)
            .map(|k| {
                let c = Vec3::new(
                    if k & 1 == 0 { -h.x } else { h.x },
                    if k & 2 == 0 { -h.y } else { h.y },
                    if k & 4 == 0 { -h.z } else { h.z },
                );
                (Vec3::from(p.at) + q * c).z
            })
            .fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(z), b.max(z)))
    };
    let point = f
        .panels
        .iter()
        .filter(|p| p.id.starts_with("plow"))
        .map(|p| reach(p).1)
        .fold(f32::MIN, f32::max);
    let bumper = f
        .panels
        .iter()
        .find(|p| p.id == "front_bumper")
        .map_or(f32::NAN, |p| reach(p).1);
    let tail = f.panels.iter().map(|p| reach(p).0).fold(f32::MAX, f32::min);
    println!(
        "PLOW the point {point:.2} m ahead of the frame's middle, {:.2} m ahead of the bumper; {:.2} m from the point to the tail",
        point - bumper,
        point - tail
    );
}

/// The streets the plow is measured on, by name: D-53's (`STREET`); one sedan across the
/// middle of the truck's line; two sedans across it nose to tail, the point between them;
/// one at 60 degrees from along it and one at 120; the police car across the middle; D-53's
/// four cars 12 m apart; and a street of barrels and crates alone.
fn streets() -> Vec<(&'static str, Vec<(&'static str, f32, f32)>)> {
    vec![
        ("d53", STREET.to_vec()),
        ("middle", ON_THE_POINT.to_vec()),
        (
            "nose to tail",
            vec![("sedan", -2.3, 0.0), ("sedan", 2.3, 0.0)],
        ),
        (
            "angled",
            vec![("sedan@60", 0.4, 0.0), ("sedan@120", -0.5, 30.0)],
        ),
        ("police middle", vec![("police", 0.0, 0.0)]),
        (
            "close",
            vec![
                ("sedan", 0.0, 0.0),
                ("sedan", 0.7, 12.0),
                ("sedan", -0.7, 24.0),
                ("police", 0.3, 36.0),
            ],
        ),
        (
            "loose",
            vec![
                ("barrel", 0.0, 0.0),
                ("crate", 0.8, 15.0),
                ("barrel", -0.9, 30.0),
                ("barrel", 0.9, 45.0),
                ("crate", -0.3, 60.0),
            ],
        ),
    ]
}

#[test]
fn the_dually_drives() {
    // 0 to 100 km/h, its top speed, braking from 100, as the game drives it; and in first
    // at full gas, the engine's torque at the road under each of its six tyres (4WD)
    let n = numbers("dually");
    let (mut g, read) = in_a("dually");
    let slot = match g.players[0].mode {
        Mode::Drive { veh } => veh,
        _ => panic!("not driving"),
    };
    g.players[0].input.f = 1.0;
    let mut torque = [0.0f32; 6];
    for t in 0..30 {
        g.step();
        if t >= 20 {
            if let Ride::Car(id) = g.vehs[slot].built.vehicle {
                let r = g.vehs[slot].file.wheels.radius;
                for (i, w) in g.world.vehicle(id).unwrap().wheels().iter().enumerate() {
                    torque[i] += w.longitudinal_lambda / DT * r / 10.0;
                }
            }
        }
    }
    println!(
        "DUALLY: {n:?}; in first at full gas, {:.1} km/h after 0.5 s, N·m at the road each wheel {:?}",
        read(&g).speed * 3.6,
        torque.map(|t| t.round())
    );
    let most = torque.iter().copied().fold(0.0f32, f32::max);
    assert!(torque.iter().all(|t| *t > 0.2 * most), "every wheel driven");
    // (measured 20.4 s, 107.5 km/h and 44.2 m, D-53)
    assert!(n.to_100 < 25.0, "0 to 100 km/h in {} s", n.to_100);
    assert!(n.top > 100.0, "its top {} km/h", n.top);
    assert!(n.stop_m < 50.0, "it stops from 100 km/h in {} m", n.stop_m);
}

#[test]
fn over_rev_dually() {
    // (D-47, D-49: its red line blows it as any car's, in neutral and in first)
    over_rev("dually");
}

#[test]
fn the_dually_into_a_wall() {
    // rigid: nothing crumples; what the wall does to it at 50 km/h, and the plow stays on
    for kmh in [30.0, 50.0] {
        let w = into_a_wall(
            &repo_root().join(vehicle::model_path("dually")),
            kmh,
            0.0,
            0.0,
        );
        println!(
            "WALL dually at {kmh} km/h: {:.1} g at most, lost {:?}, let go {:?}, swung {:?}",
            w.g, w.lost, w.released, w.swung
        );
        assert!(
            !w.lost.iter().any(|id| id.starts_with("plow")),
            "the plow stays on"
        );
    }
}

/// The lowest point of the dually's plow above the road (y = 0), m.
fn plow_clearance(g: &Game, slot: usize) -> f32 {
    clearance_of(g, slot, "plow")
}

/// The lowest point of the panels whose ids begin `prefix` (m, world height).
fn clearance_of(g: &Game, slot: usize, prefix: &str) -> f32 {
    let v = &g.vehs[slot];
    let mut low = f32::MAX;
    for p in v.built.panels.iter().filter(|p| p.id.starts_with(prefix)) {
        let Some((at, rot)) = pose(&g.world, p.body) else {
            continue;
        };
        for k in 0..8 {
            let c = Vec3::new(
                if k & 1 == 0 { -1.0 } else { 1.0 },
                if k & 2 == 0 { -1.0 } else { 1.0 },
                if k & 4 == 0 { -1.0 } else { 1.0 },
            ) * p.half;
            low = low.min((at + rot * c).y);
        }
    }
    low
}

#[test]
#[ignore = "a measure: cargo test --release -p play dually_stance -- --ignored --nocapture"]
fn dually_stance() {
    // how it stands and how far its plow is off the road: at rest, at full gas, braking hard
    let com: Option<f32> = std::env::var("STANCE_COM")
        .ok()
        .and_then(|s| s.parse().ok());
    let (mut g, slot, _) = in_the_dually(&|f| {
        if let Some(z) = com {
            f.chassis.centre_of_mass[2] = z;
        }
        if let Some(up) = std::env::var("STANCE_PLOW")
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
        {
            for p in f.panels.iter_mut().filter(|p| p.id.starts_with("plow")) {
                p.at[1] += up;
            }
        }
        if let Some(hz) = std::env::var("STANCE_HZ")
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
        {
            f.wheels.front_frequency = Some(hz * 0.85);
        }
    });
    for _ in 0..60 {
        g.step();
    }
    let look = |g: &Game| {
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let pitch = (r * Vec3::Z).y.asin().to_degrees();
        let lengths: Vec<f32> = match g.vehs[slot].built.vehicle {
            Ride::Car(id) => g
                .world
                .vehicle(id)
                .unwrap()
                .wheels()
                .iter()
                .map(|w| (w.suspension_length * 1000.0).round() / 1000.0)
                .collect(),
            _ => vec![],
        };
        (p.y, pitch, plow_clearance(g, slot), lengths)
    };
    println!(
        "STANCE at rest: (frame y, pitch deg, plow off the road m, springs m) {:?}",
        look(&g)
    );
    g.players[0].input.f = 1.0;
    let mut low = f32::MAX;
    for t in 0..240 {
        g.step();
        low = low.min(plow_clearance(&g, slot));
        if t % 60 == 59 {
            println!("STANCE gas {} s: {:?}", (t + 1) / 60, look(&g));
        }
    }
    g.players[0].input.f = -1.0;
    let mut dive = 0.0f32;
    for _ in 0..180 {
        g.step();
        let l = look(&g);
        low = low.min(l.2);
        dive = dive.min(l.1);
    }
    println!(
        "STANCE braking: most nose down {dive:.2} deg; the plow at its lowest {low:.3} m off the road; then {:?}",
        look(&g)
    );
}

/// A change to the dually's file by name, for the measures: "clutch N", "torque N" (the
/// file's, which the game pulls 1.8 times), "inertia N" (each wheel's, kg·m²), "over_rev N",
/// "com N", "mass N", "first N" and "second N" (gears), "final N", "flywheel N" (the engine's
/// inertia), "curve x:y ..." (its torque curve), "friction N" (the plow's), "upright" and
/// "leaning back" (its wings), "plow_up N", "sweep S" or "wings S L H OUT CROSS", "curl A H";
/// several joined by '+', applied in order (the wings before "plow_up", "friction" last).
fn changed(f: &mut VehicleFile, options: &str) {
    for o in options.split('+').map(str::trim) {
        let num = |name: &str| {
            o.strip_prefix(name)
                .and_then(|n| n.trim().parse::<f32>().ok())
        };
        if let Some(c) = num("clutch") {
            f.gearbox.clutch = c;
        }
        if let Some(t) = num("torque") {
            f.engine.torque = t * CAR_TORQUE;
        }
        if let Some(i) = num("inertia") {
            f.wheels.inertia = i;
        }
        if let Some(r) = num("over_rev") {
            f.engine.over_rev = r;
        }
        // (its chassis's centre of mass this much higher than the file's, m, D-60)
        if let Some(y) = num("com") {
            f.chassis.centre_of_mass[1] += y;
        }
        // (its chassis's mass, kg)
        if let Some(m) = num("mass") {
            f.chassis.mass = m;
        }
        // (first gear's ratio, second's, the final drive's, the engine's turning parts, kg·m²)
        if let Some(r) = num("first") {
            f.gearbox.ratios[0] = r;
        }
        if let Some(r) = num("second") {
            f.gearbox.ratios[1] = r;
        }
        if let Some(r) = num("final") {
            f.gearbox.final_ratio = r;
        }
        if let Some(i) = num("flywheel") {
            f.engine.inertia = i;
        }
        // (its torque curve, "curve x:y x:y ...", shares of the redline and of its torque)
        if let Some(rest) = o.strip_prefix("curve") {
            f.engine.curve = rest
                .split_whitespace()
                .filter_map(|p| {
                    let (x, y) = p.split_once(':')?;
                    Some([x.parse().ok()?, y.parse().ok()?])
                })
                .collect();
        }
        // (every piece of the plow this much higher, m; its bottom edge 0.18 m off the road
        // standing as built)
        if let Some(up) = num("plow_up") {
            for p in f.panels.iter_mut().filter(|p| p.id.starts_with("plow")) {
                p.at[1] += up;
            }
        }
        // (the wings swept back `sweep` degrees from square across and leaning `lean` forward
        // at the top, `tall` m tall, their bottom edge where it was and their outer ends `out`
        // m out (1.467) at the same place, the point further out the more they are swept;
        // "sweep S" alone leans them 10, as built)
        let sweep = num("sweep").or(o
            .strip_prefix("wings")
            .and_then(|r| r.split_whitespace().next()?.parse().ok()));
        if let Some(sweep) = sweep {
            let mut words = o.split_whitespace().skip(2);
            let lean: f32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(10.0);
            let tall: f32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(1.0);
            let out: f32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(1.467);
            let cross: f32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0.059);
            set_wings(f, sweep, lean, tall, out, cross);
        }
        // (a lip along the top of each wing, `h` m tall, leaning `a` degrees further forward
        // than the wing: "curl a h")
        if let Some(rest) = o.strip_prefix("curl") {
            let mut w = rest
                .split_whitespace()
                .filter_map(|w| w.parse::<f32>().ok());
            let (a, h) = (w.next().unwrap_or(30.0), w.next().unwrap_or(0.25));
            curl(f, a, h);
        }
        for p in f
            .panels
            .iter_mut()
            .filter(|p| p.id == "plow_l" || p.id == "plow_r")
        {
            let side = if p.id == "plow_l" { 1.0 } else { -1.0 };
            match o {
                "upright" => p.tilt = [0.0, 32.0 * side, 0.0],
                "leaning back" => p.tilt = [-11.75, 31.46 * side, 6.19 * side],
                _ => {
                    if let Some(x) = num("friction") {
                        p.friction = x;
                    }
                }
            }
        }
    }
}

/// The wings' turn: swept back `sweep` degrees (the left wing's outer end back, `side` 1;
/// the right's -1), leaning `lean` forward at the top, about the wing's own length.
fn wing_turn(sweep: f32, lean: f32, side: f32) -> Quat {
    Quat::from_rotation_y((sweep * side).to_radians()) * Quat::from_rotation_x(lean.to_radians())
}

/// The plow's wings rebuilt, swept `sweep`, leaning `lean`, `tall` m tall, their bottom edges
/// where the file's run at their outer ends (`out` m out, 1.467 in the file, 3.379 m ahead of
/// the frame's middle, 0.68 m under it), each plate's middle line running `cross` m past the
/// truck's middle (0.059 in the file: each wing's tip then stands proud of the other's face;
/// at 0.025 times the sine of the sweep, half the plates' thickness, their faces meet in a
/// clean point), the ram out to the point.
fn set_wings(f: &mut VehicleFile, sweep: f32, lean: f32, tall: f32, out: f32, cross: f32) {
    let (back, low) = (3.379f32, -0.68f32);
    let reach = (out + cross) * sweep.to_radians().tan();
    let mut point = 0.0;
    for p in f.panels.iter_mut() {
        let side = match p.id.as_str() {
            "plow_l" => 1.0,
            "plow_r" => -1.0,
            _ => continue,
        };
        let q = wing_turn(sweep, lean, side);
        let mid = Vec3::new(side * (out - cross) / 2.0, low, back + reach / 2.0);
        let at = mid + q * Vec3::new(0.0, tall / 2.0, 0.0);
        let (a, b, c) = q.to_euler(glam::EulerRot::XYZ);
        p.tilt = [a.to_degrees(), b.to_degrees(), c.to_degrees()];
        p.size = [(out + cross) / sweep.to_radians().cos(), tall, p.size[2]];
        p.at = at.into();
        point = back + reach;
    }
    // (the ram's front at the point's height of it, 0.43 m over the wings' bottom edge)
    let front = point + 0.43 * lean.to_radians().tan() - 0.13;
    if let Some(r) = f.panels.iter_mut().find(|p| p.id == "plow_ram") {
        let rear = r.at[2] - r.size[2] / 2.0;
        r.at[2] = (front + rear) / 2.0;
        r.size[2] = front - rear;
    }
}

/// A lip along the top of each wing, `h` m tall, leaning `more` degrees further forward than
/// the wing, welded on as the wing is.
fn curl(f: &mut VehicleFile, more: f32, h: f32) {
    let mut lips = Vec::new();
    for p in f
        .panels
        .iter()
        .filter(|p| p.id == "plow_l" || p.id == "plow_r")
    {
        let [x, y, z] = p.tilt.map(f32::to_radians);
        let q = Quat::from_euler(glam::EulerRot::XYZ, x, y, z);
        let lip = q * Quat::from_rotation_x(more.to_radians());
        let top = Vec3::from(p.at) + q * Vec3::new(0.0, p.size[1] / 2.0, 0.0);
        let at = top + lip * Vec3::new(0.0, h / 2.0, 0.0);
        let (a, b, c) = lip.to_euler(glam::EulerRot::XYZ);
        lips.push(vehicle::Panel {
            id: format!("{}_curl", p.id),
            at: at.into(),
            size: [p.size[0], h, p.size[2]],
            mass: 100.0 * h,
            breaks: p.breaks,
            twist: None,
            seam: None,
            twist_arm: None,
            crush: None,
            crush_way: None,
            crush_held: false,
            joints: Vec::new(),
            on: None,
            tilt: [a.to_degrees(), b.to_degrees(), c.to_degrees()],
            hinge: None,
            pin: None,
            bend: None,
            slide: None,
            soak: 0.0,
            air: 0.0,
            sprung: None,
            friction: p.friction,
            colour: p.colour.clone(),
        });
    }
    f.panels.extend(lips);
}

#[test]
#[ignore = "a measure: LAUNCH=\"clutch 40\" cargo test --release -p play dually_launch -- --ignored --nocapture"]
fn dually_launch() {
    // full gas from a standstill in first: speed, revs, the force at the road and how fast
    // the wheels turn, each half second
    let o = std::env::var("LAUNCH").unwrap_or_default();
    let (mut g, slot, _) = in_the_dually(&|f| changed(f, &o));
    g.players[0].input.f = 1.0;
    for t in 1..=180 {
        g.step();
        if t % 30 == 0 {
            let v = &g.vehs[slot];
            let (speed, _) = speed_and_rpm(&g, slot);
            let (drive, spin) = match v.built.vehicle {
                Ride::Car(id) => g.world.vehicle(id).map_or((0.0, 0.0), |c| {
                    let w = c.wheels();
                    (
                        w.iter().map(|w| w.longitudinal_lambda).sum::<f32>() / DT,
                        w.iter().map(|w| w.angular_velocity).sum::<f32>() / w.len() as f32
                            * v.file.wheels.radius,
                    )
                }),
                _ => (0.0, 0.0),
            };
            println!(
                "LAUNCH {o}: {:.1} s {:.1} km/h, {:.0} rpm, {:.1} kN at the road, wheels at {:.1} km/h, brake {:.2}",
                t as f32 * DT,
                speed * 3.6,
                v.revs,
                drive / 1000.0,
                spin * 3.6,
                v.built.input.brake
            );
        }
    }
}

#[test]
#[ignore = "a measure: PULL=\"as built,torque 450\" cargo test --release -p play dually_pull -- --ignored --nocapture"]
fn dually_pull() {
    // full gas from a standstill through the gears (a paddle up at 90% of the red line, as
    // `numbers`), each `changed` list in PULL: seconds to 30, 60 and 100 km/h, km/h after 1 s,
    // the force at the road at 0.5 s, and the most in 60 s
    let options = std::env::var("PULL").unwrap_or("as built".into());
    for o in options.split(',').map(str::trim) {
        let (mut g, slot, _) = in_the_dually(&|f| changed(f, o));
        let (redline, top_gear) = (
            g.vehs[slot].file.engine.rpm[1],
            g.vehs[slot].file.gearbox.ratios.len() as i32,
        );
        g.players[0].input.f = 1.0;
        let (mut wait, mut at) = (0u32, [f32::NAN; 3]);
        let (mut one, mut push, mut top) = (f32::NAN, f32::NAN, 0.0f32);
        for t in 1..=3600 {
            g.step();
            g.players[0].input.f = 1.0;
            let v = &g.vehs[slot];
            let (speed, _) = speed_and_rpm(&g, slot);
            let kmh = speed * 3.6;
            for (k, mark) in [30.0, 60.0, 100.0].iter().enumerate() {
                if at[k].is_nan() && kmh >= *mark {
                    at[k] = t as f32 * DT;
                }
            }
            if t == 60 {
                one = kmh;
            }
            if t == 30 {
                push = match v.built.vehicle {
                    Ride::Car(id) => g.world.vehicle(id).map_or(0.0, |c| {
                        c.wheels()
                            .iter()
                            .map(|w| w.longitudinal_lambda)
                            .sum::<f32>()
                            / DT
                    }),
                    _ => 0.0,
                };
            }
            top = top.max(kmh);
            if v.burning {
                break;
            }
            let road = v.file.gearbox.ratios[(v.gear.max(1) - 1) as usize]
                * v.file.gearbox.final_ratio
                * speed
                / v.file.wheels.radius
                * 60.0
                / std::f32::consts::TAU;
            wait = wait.saturating_sub(1);
            if road > 0.9 * redline && v.gear < top_gear && wait == 0 {
                // (off the gas for the shift, D-85)
                g.players[0].input.f = 0.0;
                g.players[0].input.ups += 1;
                wait = 30;
            }
        }
        println!(
            "PULL {o}: 0-30 {:.2} s, 0-60 {:.2} s, 0-100 {:.2} s; {one:.1} km/h after 1 s; {:.1} kN at the road at 0.5 s; {top:.1} km/h at the most in 60 s",
            at[0],
            at[1],
            at[2],
            push / 1000.0
        );
    }
}

#[test]
#[ignore = "a measure: cargo test --release -p play dually_flat_out -- --ignored --nocapture"]
fn dually_flat_out() {
    // full gas through the gears, a paddle up at 90% of the redline: each second's speed,
    // gear, revs and the force at the road
    let o = std::env::var("LAUNCH").unwrap_or_default();
    let (mut g, slot, _) = in_the_dually(&|f| changed(f, &o));
    let (redline, top) = (
        g.vehs[slot].file.engine.rpm[1],
        g.vehs[slot].file.gearbox.ratios.len() as i32,
    );
    g.players[0].input.f = 1.0;
    let mut wait = 0u32;
    for t in 1..=2400 {
        g.step();
        g.players[0].input.f = 1.0;
        let v = &g.vehs[slot];
        let (speed, _) = speed_and_rpm(&g, slot);
        let road = v.file.gearbox.ratios[(v.gear.max(1) - 1) as usize]
            * v.file.gearbox.final_ratio
            * speed
            / v.file.wheels.radius
            * 60.0
            / std::f32::consts::TAU;
        wait = wait.saturating_sub(1);
        if road > 0.9 * redline && v.gear < top && wait == 0 {
            // (off the gas for the shift, D-85)
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            wait = 30;
        }
        if t % 60 == 0 {
            let drive = match v.built.vehicle {
                Ride::Car(id) => g.world.vehicle(id).map_or(0.0, |c| {
                    c.wheels()
                        .iter()
                        .map(|w| w.longitudinal_lambda)
                        .sum::<f32>()
                        / DT
                }),
                _ => 0.0,
            };
            println!(
                "FLAT {o}: {} s {:.1} km/h gear {} {:.0} rpm (road {road:.0}) {:.1} kN, strain {:.2}",
                t / 60,
                speed * 3.6,
                v.gear,
                v.revs,
                drive / 1000.0,
                v.strain
            );
        }
    }
}

/// D-137 (the owner: "maybe L key can lower and raise the plow?"): at the wheel, L lifts the plow
/// on its hinge clear of the road and L again lets it down where it was; its blade's (the wings')
/// lowest point over the floor each way, and how long the lift took.
#[test]
fn the_plow_rises_and_falls_on_l() {
    let (mut g, slot, _) = in_the_dually(&|_| {});
    let blade = |g: &Game| clearance_of(g, slot, "plow_l").min(clearance_of(g, slot, "plow_r"));
    let down = blade(&g);
    g.players[0].input.siren += 1;
    let mut up_in = f32::NAN;
    for t in 1..=300 {
        g.step();
        if up_in.is_nan()
            && g.vehs[slot]
                .built
                .powered(crate::plow::FRAME)
                .is_some_and(|p| p.there(&g.world, 0.5f32.to_radians()))
        {
            up_in = t as f32 * DT;
        }
    }
    let up = blade(&g);
    g.players[0].input.siren += 1;
    for _ in 0..300 {
        g.step();
    }
    let back = blade(&g);
    println!(
        "PLOW L: its blade's lowest point {down:.3} m over the floor down, {up:.3} m up ({up_in:.2} s to its stop), {back:.3} m down again"
    );
    assert!(up > down + 0.3, "lifted clear");
    assert!((back - down).abs() < 0.02, "down where it was");
}

/// A trace of the plow's hinge and the truck's pitch, L pressed at 1 s.
#[test]
#[ignore = "a trace: cargo test --release -p play plow_hinge_trace -- --ignored --nocapture"]
fn plow_hinge_trace() {
    let (mut g, slot, _) = in_the_dually(&|_| {});
    for t in 0..240 {
        if t == 60 {
            g.players[0].input.siren += 1;
        }
        g.step();
        if t % 12 == 0 {
            let r = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let world = &g.world;
            let a = g.vehs[slot]
                .built
                .powered(crate::plow::FRAME)
                .and_then(|p| p.angle(world))
                .map_or(f32::NAN, f32::to_degrees);
            println!(
                "HINGE {:.1}s: angle {a:.2}°, frame at {:.2} m, pitch {:.1}°, blade {:.3} m",
                t as f32 * DT,
                r.0.y,
                (r.1 * Vec3::Z).y.asin().to_degrees(),
                clearance_of(&g, slot, "plow_l")
            );
        }
    }
}
