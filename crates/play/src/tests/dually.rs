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
    for t in 1..=3600 {
        g.step();
        let d = read(&g);
        if to_100.is_nan() && d.speed * 3.6 >= 100.0 {
            to_100 = t as f32 * DT;
        }
        top = top.max(d.speed * 3.6);
        if d.blown || (d.gear == top_gear && on_red_line(&d, redline)) {
            break;
        }
        wait = wait.saturating_sub(1);
        if d.road > 0.9 * redline && d.gear < top_gear && wait == 0 {
            g.players[0].input.ups += 1;
            wait = 30;
        }
    }
    // from 100 km/h, S held
    let (mut g, read) = in_a(model);
    g.players[0].input.f = 1.0;
    let mut wait = 0u32;
    for _ in 0..3600 {
        g.step();
        let d = read(&g);
        if d.speed * 3.6 >= 100.0 {
            break;
        }
        wait = wait.saturating_sub(1);
        if d.road > 0.9 * redline && d.gear < top_gear && wait == 0 {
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
#[test]
fn the_cars_drive_as_they_did() {
    for (model, was) in [
        ("sedan", [9.783334f32, 153.9481, 38.24233, 2.7833335]),
        ("police", [7.6500006, 188.28134, 38.76123, 2.8000002]),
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
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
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
    g.spawn_vehicle(
        "dually",
        file,
        group,
        Vec3::new(1000.0, 0.0, -1450.0),
        0.0,
        false,
        None,
    )
    .unwrap();
    for _ in 0..30 {
        g.step();
    }
    g.enter_vehicle(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    (g, slot, floor)
}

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
}

impl Plowed {
    fn cars(&self, how: &str) -> usize {
        self.things
            .iter()
            .filter(|(k, _, _)| k.starts_with("sedan") || *k == "police")
            .filter(|(_, _, h)| *h == how)
            .count()
    }
}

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
    let (mut g, slot, floor) = in_the_dually(adjust);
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
        let at = Vec3::new(line + x, 0.0, z0 + z);
        let thing = match kind {
            "sedan" | "police" | "sedan along" | "sedan free" => {
                // (parked across the street, or along it, its hand brake on as every parked
                // car's is; or free, its hand brake off, as the town's were before D-53)
                let model = if kind == "police" { "police" } else { "sedan" };
                let heading = if kind == "sedan along" { 0.0 } else { 90.0 };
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
    let (mut rose, mut pitched, mut on_top) = (0.0f32, 0.0f32, 0u32);
    let mut stood_on: Vec<&'static str> = Vec::new();
    let (mut met, mut first_off) = (0.0f32, f32::NAN);
    let (mut gibbed, mut booms, mut wait) = (0, 0, 0u32);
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
        g.step();
        gibbed += g.events.iter().filter(|e| e["k"] == "gib").count();
        booms += g.events.iter().filter(|e| e["k"] == "boom").count();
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
                for b in under {
                    let what = things
                        .iter()
                        .find(|(_, t)| match t {
                            Thing::Body(x) => {
                                *x == b
                                    || g.vehs.iter().any(|v| {
                                        v.built.chassis == *x
                                            && v.built.panels.iter().any(|p| p.body == b)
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
                        .unwrap_or("something else");
                    if !stood_on.contains(&what) {
                        stood_on.push(what);
                    }
                }
            }
        }
    }
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let tip = p.z + ahead * (r * Vec3::Z).z;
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
        stood_on,
        first_off,
        things,
        gibbed,
        booms,
        driving: g.players[0].mode == Mode::Drive { veh: slot },
    }
}

#[test]
fn the_dually_plows_a_street() {
    // the owner: "a snow plow attached that can basically clear a road easily". Down a
    // street at 40 km/h through three sedans and a police car parked across it, three crates,
    // two barrels and three zombies: the cars go off to either side, the truck does not stop
    // and never climbs onto anything.
    let r = plow(40.0, &|_| {}, &STREET);
    println!(
        "PLOW at 40 km/h: {:.1} km/h meeting the first car, {:.1} at the least, {:.1} leaving; the first car off its line in {:.1} m; rose {:.3} m, pitched {:.1} deg, {} ticks a wheel on {:?}; {} zombies apart, {} blasts; {:?}",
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
        r.things
    );
    assert!(r.driving, "the driver lived");
    assert_eq!(r.cars("carried") + r.cars("under"), 0, "every car cleared");
    assert!(r.cars("left") > 0 && r.cars("right") > 0, "to both sides");
    assert!(r.least > 0.5 * r.before, "it did not stop");
    assert!(
        !r.stood_on
            .iter()
            .any(|k| k.starts_with("sedan") || *k == "police"),
        "it never climbed onto a car"
    );
}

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
    for o in options.split(',') {
        let o = o.trim();
        let adjust = |f: &mut VehicleFile| changed(f, o);
        for &k in &kmh {
            // (PLOW_STREET: "kind,across,along;..." in place of the street)
            let custom: Vec<(&'static str, f32, f32)> = std::env::var("PLOW_STREET")
                .map(|s| {
                    s.split(';')
                        .filter_map(|t| {
                            let mut f = t.split(',');
                            let kind = match f.next()?.trim() {
                                "sedan" => "sedan",
                                "sedan along" => "sedan along",
                                "sedan free" => "sedan free",
                                "police" => "police",
                                "crate" => "crate",
                                "barrel" => "barrel",
                                _ => "zombie",
                            };
                            Some((
                                kind,
                                f.next()?.trim().parse().ok()?,
                                f.next()?.trim().parse().ok()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_else(|_| STREET.to_vec());
            let r = plow(k, &adjust, &custom);
            println!("PLOW {o} at {k} km/h: {r:?}");
        }
    }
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
    let v = &g.vehs[slot];
    let mut low = f32::MAX;
    for p in v.built.panels.iter().filter(|p| p.id.starts_with("plow")) {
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
/// "friction N" (the plow's), "upright" and "leaning back" (its wings); several joined by '+'.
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
        // (the wings swept back further, their ends where they were, the point further out)
        if let Some(sweep) = num("sweep") {
            let tip = 3.45 + 1.5 * sweep.to_radians().tan();
            for p in f.panels.iter_mut() {
                let side = if p.id == "plow_l" { 1.0 } else { -1.0 };
                if p.id == "plow_l" || p.id == "plow_r" {
                    let q = Quat::from_rotation_y((sweep * side).to_radians())
                        * Quat::from_rotation_x(10f32.to_radians());
                    let (a, b, c) = q.to_euler(glam::EulerRot::XYZ);
                    p.tilt = [a.to_degrees(), b.to_degrees(), c.to_degrees()];
                    p.size[0] = 1.5 / sweep.to_radians().cos() + 0.03;
                    p.at[2] = (tip + 3.45) / 2.0;
                } else if p.id == "plow_ram" {
                    p.at[2] = (tip - 0.13 + 3.645) / 2.0;
                    p.size[2] = tip - 0.13 - 3.645;
                }
            }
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
