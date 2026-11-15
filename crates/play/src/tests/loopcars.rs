//! The loop with every car (D-145's addition, 2026-11-14). The owner, after playing it: "i did go
//! around the loop in the sedan, cyber truck didn't make it, nor the roadster with the fan, maybe i
//! was going too far out not fast enough. i don't know km/h, mph for me please!"
//!
//! `car_run` puts a car of any model at the wheel on the loop's run-up and drives it in as a player
//! would (W, the paddle up at 90% of its redline, the wheel kept to the road's middle), and says what
//! happened to it: round, or how it failed. The measures: `loop_cars` (each model over speeds),
//! `loop_reach` (how fast each gets to the foot from a standstill), `loop_gap` (how far off line a
//! car must go to strike the lane out), `loop_sign_clear` (the sign out of every car's way).

use super::*;
use crate::coaster::{RUN_UP, frame, shift, size};

/// How a car comes to the loop.
#[derive(Clone, Copy, Debug)]
pub(super) enum Come {
    /// Set going at this many km/h 50 m short of the foot, as if driven up to it from far off,
    /// then held at it as a cruise control holds a speed: the gas to keep it, never the brake on
    /// the loop (what D-145 measured the roadster by). Without fans, a car slows on the way up, so
    /// round the loop this is W held.
    Sent(f32),
    /// From a standstill this many m short of the foot, W held all the way.
    Floored(f32),
}

/// A place at the loop: m along the way in from the foot, m up from it, km/h along its floor.
type Place = (f32, f32, f32);

/// What happened to a car at the loop.
#[derive(Debug, Default)]
pub(super) struct CarRun {
    /// Its speed as it met the foot (km/h) and the highest it got (m over the foot; the loop's
    /// road is 39.2 m up at its top).
    pub entry: f32,
    pub highest: f32,
    /// Over the top upside down on three wheels or more, its speed there (km/h), and onto the
    /// lane out on its wheels.
    pub over_top: bool,
    pub top_kmh: f32,
    pub round: bool,
    /// Its driver at the wheel at the end.
    pub aboard: bool,
    /// What happened, in turn, each once (the first time): when (s after the foot), what, where.
    pub events: Vec<(f32, &'static str, Place)>,
    /// For how long one of its bodies touched the loop's road, and its springs were on their
    /// stops, on the way round (s).
    pub touch_secs: f32,
    pub bottomed_secs: f32,
    /// Its gear over the top (or at its highest).
    pub gear_top: i32,
}

/// What `CarRun::events` names.
const BOTTOMED: &str = "springs on their stops";
const TOUCHED: &str = "its body touched the road";
const LIFTED: &str = "under three wheels on the road";
const FELL: &str = "stopped climbing and came back down";
const BLEW: &str = "blew up";
const THROWN: &str = "driver thrown";
const DIED: &str = "driver died";
const STALLED: &str = "motor stopped";
const TOP: &str = "over the top";

impl CarRun {
    fn first(&self, what: &str) -> Option<&(f32, &'static str, Place)> {
        self.events.iter().find(|e| e.1 == what)
    }

    fn note(&mut self, t: f32, what: &'static str, at: Place) {
        if self.first(what).is_none() {
            self.events.push((t, what, at));
        }
    }

    /// Round with its driver and nothing blown up.
    pub fn made_it(&self) -> bool {
        self.round && self.aboard && self.first(BLEW).is_none() && self.first(DIED).is_none()
    }

    /// One line: round, or what happened in turn.
    pub fn why(&self) -> String {
        let head = if self.made_it() {
            format!(
                "ROUND, over the top at {:.0} km/h ({:.0} mph) in gear {}",
                self.top_kmh,
                self.top_kmh / 1.609_344,
                self.gear_top
            )
        } else {
            format!(
                "NOT ROUND, highest {:.1} m of {:.1}{}",
                self.highest,
                size().0,
                if self.round {
                    " (round without its driver)"
                } else {
                    ""
                }
            )
        };
        let events: Vec<String> = self
            .events
            .iter()
            .map(|(t, what, p)| {
                format!(
                    "{t:.1} s {what} {:.1} m along {:.1} m up at {:.0} km/h",
                    p.0, p.1, p.2
                )
            })
            .collect();
        format!(
            "in at {:.0} km/h ({:.0} mph): {head}; touching {:.2} s, on the stops {:.2} s; {}",
            self.entry,
            self.entry / 1.609_344,
            self.touch_secs,
            self.bottomed_secs,
            events.join(" > ")
        )
    }
}

/// The loop's body: the static compound under its top.
pub(super) fn loop_body(g: &Game) -> BodyId {
    let ([x, z], _) = crate::coaster::AT;
    let (base, turn) = frame(g.floor_at(x, z, 2.0));
    let (high, _, top_z) = size();
    let p = base + turn * Vec3::new(-shift() / 2.0, high + 6.0, top_z);
    let ray = oxijolt::RayCast::new(v3(p), oxijolt::Vec3::new(0.0, -8.0, 0.0));
    g.world
        .cast_ray(&ray, &QueryFilter::new())
        .ok()
        .flatten()
        .expect("the loop")
        .body
}

/// The rpm `gear` makes of `speed` (m/s) in a car of `file`.
fn road_rpm(file: &vehicle::VehicleFile, gear: i32, speed: f32) -> f32 {
    if gear < 1 {
        return 0.0;
    }
    let ratio = file.gearbox.ratios[(gear - 1) as usize];
    speed / file.wheels.radius * ratio * file.gearbox.final_ratio * 60.0 / std::f32::consts::TAU
}

/// A `model` at the wheel on the loop's run-up, `aim` m left of its middle, coming as `come` says,
/// its fans on or off (a roadster's; nothing for another car), 30 s or until it is round. A roadster
/// is made with its standing spec, as the one at its home is; every other car as its file comes. A
/// car with gears is put in the gear a player would be in at its speed (the lowest under 90% of its
/// redline) and shifted up as the fishtail rig shifts, at 90% of it; never down.
pub(super) fn car_run(model: &str, come: Come, aim: f32, fans: bool) -> CarRun {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let road = loop_body(&g);
    // (the town's own one of the model, or the roadster's slot for a model the town has none of)
    let own = g.vehs.iter().position(|v| v.model == model);
    let slot = own.or(g.roadster_slot()).expect("a slot");
    let model: &'static str = match own {
        Some(s) => g.vehs[s].model,
        None => Box::leak(model.to_string().into_boxed_str()),
    };
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let back = match come {
        Come::Sent(_) => RUN_UP - 10.0,
        Come::Floored(b) => b,
    };
    let (foot, turn0) = frame(0.0);
    let p = foot + turn0 * Vec3::new(aim, 0.0, -back);
    let at = p.with_y(g.floor_at(p.x, p.z, 3.0));
    let spec = if crate::roadster::is_roadster(model) {
        crate::ready::standing_spec(model)
    } else {
        None
    };
    let made = || {
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        if let Some(s) = spec {
            s.apply(&mut file);
        }
        file
    };
    let slot = g
        .spawn_vehicle(model, made(), group, at, crate::coaster::AT.1, false, None)
        .unwrap();
    g.vehs[slot].spec = spec;
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    g.vehs[slot].air.fans = fans;
    for _ in 0..40 {
        g.step();
    }
    let file = made();
    let electric = file.engine.electric;
    let top_gear = file.gearbox.ratios.len() as i32;
    let redline = file.engine.rpm[1];
    let shortest = file.wheels.suspension[0];
    let wheels_n = if file.single_front() { 3 } else { 4 };
    if let Come::Sent(kmh) = come {
        let v = turn0 * Vec3::Z * kmh / 3.6;
        if !electric {
            let gear = (1..=top_gear)
                .find(|&n| road_rpm(&file, n, kmh / 3.6) < 0.9 * redline)
                .unwrap_or(top_gear);
            g.set_gear(slot, gear);
        }
        let veh = &g.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
            .chain(veh.built.panels.iter().map(|p| p.body))
            .chain(veh.seat.as_ref().map(|s| s.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity(v.into());
            }
        }
    }
    let (base, turn) = frame(g.floor_at(p.x, p.z, 3.0));
    let (top_y, _, _) = size();
    let mut run = CarRun {
        entry: f32::NAN,
        top_kmh: f32::NAN,
        ..Default::default()
    };
    let chassis = g.vehs[slot].built.chassis;
    let lift = std::env::var_os("LOOP_LIFT").is_some();
    let trace = std::env::var_os("LOOP_TRACE").is_some();
    let mut wait = 0u32;
    let mut met: Option<usize> = None;
    for i in 0..(30.0 / DT) as usize {
        let (at, r) = pose(&g.world, chassis).unwrap();
        let vel = Vec3::from(g.world.body(chassis).unwrap().linear_velocity());
        let speed = vel.dot(r * Vec3::Z);
        let local = turn.inverse() * (at - base);
        let here = (local.z, local.y, speed * 3.6);
        let on_loop = local.z > 0.0 && local.y > 0.6;
        if met.is_none() && local.z > 0.0 {
            run.entry = speed * 3.6;
            met = Some(i);
        }
        let t = met.map_or(0.0, |m| (i - m) as f32 * DT);
        let (wheels, least) = match g.vehs[slot].built.vehicle {
            Ride::Car(id) => {
                let c = g.world.vehicle(id).unwrap();
                (
                    (0..wheels_n)
                        .filter(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                        .count(),
                    (0..wheels_n)
                        .map(|i| c.wheel(i).map_or(1.0, |w| w.suspension_length))
                        .fold(1.0f32, f32::min),
                )
            }
            _ => (0, 1.0),
        };
        // (climbing until it first comes 0.5 m down from its highest short of the top)
        if !run.over_top && local.y + 0.5 < run.highest && local.y > 0.6 {
            run.note(t, FELL, (local.z, run.highest, speed * 3.6));
        }
        if local.y > run.highest {
            run.highest = local.y;
            if !run.over_top {
                run.gear_top = g.vehs[slot].gear;
            }
        }
        if on_loop && !run.round {
            if wheels < 3 {
                run.note(t, LIFTED, here);
            }
            if least < shortest + 0.005 {
                run.bottomed_secs += DT;
                run.note(t, BOTTOMED, here);
            }
            let touching = std::iter::once(chassis)
                .chain(
                    g.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .any(|b| g.world.were_bodies_in_contact(b, road).unwrap_or(false));
            if touching {
                run.touch_secs += DT;
                run.note(t, TOUCHED, here);
            }
        }
        // (`LOOP_TRACE=1`, D-171: each tick on the loop, how fast its chassis goes as a ram and a
        // crash judged it, and how hard its driver's seat pulled them)
        if trace && met.is_some() && !run.round {
            let up = r * Vec3::Y;
            let seat = g.vehs[slot]
                .seat
                .as_ref()
                .and_then(|s| g.world.constraint(s.weld).ok())
                .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
            // (a body dead in it, D-171: where it is in the car and how fast it goes)
            let loose = match g.players[0].mode {
                Mode::Thrown { body, .. } => Some(body),
                _ => g.crash.seated.first().map(|s| s.body),
            };
            let dead = loose.and_then(|lb| {
                let b = g.world.body(lb).ok()?;
                let l = r.inverse() * (Vec3::from(b.position()) - at);
                Some(format!(
                    " body in it at ({:.2}, {:.2}, {:.2}) going {:.1} km/h",
                    l.x,
                    l.y,
                    l.z,
                    Vec3::from(b.linear_velocity()).length() * 3.6
                ))
            });
            print!("{}", dead.unwrap_or_default());
            println!(
                "LOOPTRACE {model} {t:.3} s {:.1} m along {:.1} m up: speed {:.1} flat {:.1} along its floor {:.1} crash_speed {:.1} km/h; up {:.2} {:.2} {:.2}; seat {:.1} kN; wheels {wheels}; {}",
                local.z,
                local.y,
                vel.length() * 3.6,
                vel.with_y(0.0).length() * 3.6,
                (vel - up * vel.dot(up)).length() * 3.6,
                ignition::crash_speed(vel, r) * 3.6,
                up.x,
                up.y,
                up.z,
                seat / 1000.0,
                match g.players[0].mode {
                    Mode::Drive { .. } => "driving",
                    Mode::Thrown { .. } => "thrown",
                    Mode::Dead { .. } => "dead",
                    _ => "other",
                }
            );
        }
        if g.vehs[slot].burning {
            run.note(t, BLEW, here);
        }
        if matches!(g.players[0].mode, Mode::Thrown { .. }) {
            run.note(t, THROWN, here);
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            run.note(t, DIED, here);
        }
        if !g.vehs[slot].ign.running() {
            run.note(t, STALLED, here);
        }
        if (r * Vec3::Y).y < -0.8 && local.y > top_y - 3.0 && wheels >= 3 && !run.over_top {
            run.over_top = true;
            run.top_kmh = speed * 3.6;
            run.gear_top = g.vehs[slot].gear;
            run.note(t, TOP, here);
        }
        if run.over_top
            && local.z > 12.0
            && local.x < -shift() / 2.0
            && local.y < 1.5
            && (r * Vec3::Y).y > 0.9
        {
            run.round = true;
            break;
        }
        let (_, _, steer) = crate::coaster::keep_to_middle(local, turn.inverse() * (r * Vec3::Z));
        let input = &mut g.players[0].input;
        input.s = (steer - 0.35 * aim).clamp(-1.0, 1.0);
        input.f = match come {
            // (`LOOP_LIFT=1`: off the gas from the foot on, as a driver who lets W go there)
            _ if lift && local.z > 0.0 => 0.0,
            Come::Sent(kmh) => {
                ((kmh / 3.6 - speed) * 0.5).clamp(if on_loop { 0.0 } else { -1.0 }, 1.0)
            }
            Come::Floored(_) => 1.0,
        };
        // (the paddle up at 90% of its redline, off the gas for the shift, D-85)
        wait = wait.saturating_sub(1);
        let gear = g.vehs[slot].gear;
        if !electric
            && wait == 0
            && gear > 0
            && gear < top_gear
            && road_rpm(&file, gear, speed) > 0.9 * redline
        {
            let input = &mut g.players[0].input;
            input.f = input.f.min(0.0);
            input.ups += 1;
            wait = 30;
        }
        g.step();
    }
    run.aboard = matches!(g.players[0].mode, Mode::Drive { .. });
    run
}

fn list(k: &str, or: &str) -> Vec<String> {
    std::env::var(k)
        .unwrap_or(or.into())
        .split(',')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// `cargo test -p play --release loop_cars -- --ignored --nocapture`: each model (`LOOP_CARS`) sent
/// at each speed (`LOOP_KMH`, km/h) straight up the run-up (`LOOP_AIM`, m left of its middle), fans
/// on for a roadster unless `LOOP_FANS=0`, off the gas from the foot with `LOOP_LIFT=1`: round, or
/// how it failed, one line a run.
#[test]
#[ignore = "a measure"]
fn loop_cars() {
    let fans = std::env::var("LOOP_FANS").map_or(true, |v| v != "0");
    for model in list("LOOP_CARS", "cyber,sedan,muscle") {
        for aim in list("LOOP_AIM", "0") {
            for kmh in list("LOOP_KMH", "60,70,80,90,100,110,120,130,140,150") {
                let (kmh, aim): (f32, f32) = (kmh.parse().unwrap(), aim.parse().unwrap());
                let r = car_run(&model, Come::Sent(kmh), aim, fans);
                println!(
                    "CARS {model} sent at {kmh} km/h ({:.0} mph), {aim} m left, fans {fans}: {}",
                    kmh / 1.609_344,
                    r.why()
                );
            }
        }
    }
}

/// `cargo test -p play --release loop_reach -- --ignored --nocapture`: each model (`LOOP_CARS`) from
/// a standstill `LOOP_BACK` m short of the foot (60: the run-up's start, at the street's edge; 150:
/// from across the street), W held all the way: how fast it met the foot, and what happened.
#[test]
#[ignore = "a measure"]
fn loop_reach() {
    let fans = std::env::var("LOOP_FANS").map_or(true, |v| v != "0");
    for model in list("LOOP_CARS", "cyber,sedan,muscle") {
        for back in list("LOOP_BACK", "60,150") {
            let back: f32 = back.parse().unwrap();
            let r = car_run(&model, Come::Floored(back), 0.0, fans);
            println!(
                "REACH {model} floored from {back} m short, fans {fans}: {}",
                r.why()
            );
        }
    }
}

/// A way cars go: its name, its middle line's points on the ground (in the world) and how far
/// either side of that line a car's middle may be (m).
struct Way {
    name: String,
    points: Vec<Vec3>,
    across: f32,
}

/// The ways cars go near the loop's sign: the run-up across its width and on back over the street
/// (a car driving in, or rolling back down it), leaving the run-up's start up to 15 degrees off its
/// line either way, the lane out and on past its end, the street at its start, every road a driver
/// of the game's keeps to (the whole town's, the cabs', the tow trucks' and the roadster's own; the
/// trash trucks'; the factory's deliveries'), the turns from the street onto the run-up either way
/// at every radius from 6 to 30 m, and the ramps' jumps straight and up to 10 degrees off.
fn ways_near_the_loop(g: &Game) -> Vec<Way> {
    let (base, turn) = frame(0.0);
    let local = |x: f32, z: f32| base + turn * Vec3::new(x, 0.0, z);
    let mut ways = Vec::new();
    let line = |a: Vec3, b: Vec3| -> Vec<Vec3> {
        let n = ((b - a).length() / 0.5).ceil().max(1.0) as usize;
        (0..=n)
            .map(|i| a + (b - a) * (i as f32 / n as f32))
            .collect()
    };
    let half = crate::coaster::WIDTH / 2.0;
    // the run-up, 1.5 m past its edges either side, from 60 m short of its start (over the
    // street) to its foot
    ways.push(Way {
        name: "the run-up and its line back over the street".into(),
        points: line(local(0.0, -RUN_UP - 60.0), local(0.0, 0.0)),
        across: half + 1.5,
    });
    // off its line from its start
    for x0 in [-half, 0.0, half] {
        for deg in [-15.0f32, -10.0, -5.0, 5.0, 10.0, 15.0] {
            let d = Vec3::new(deg.to_radians().sin(), 0.0, deg.to_radians().cos());
            ways.push(Way {
                name: format!("off the run-up's start {x0} m left, {deg} degrees left"),
                points: line(local(x0, -RUN_UP), local(x0, -RUN_UP) + turn * d * 110.0),
                across: 0.0,
            });
        }
    }
    let (_, _, top_z) = size();
    let end = 2.0 * top_z + crate::coaster::RUN_OUT;
    ways.push(Way {
        name: "the lane out and on past its end".into(),
        points: line(local(-shift(), 2.0 * top_z), local(-shift(), end + 60.0)),
        across: half + 1.5,
    });
    // the street at the run-up's start (z 123 and 22 m wide), its whole run out to the highway
    let street = g.city.streets[3];
    ways.push(Way {
        name: "the street at the run-up's start".into(),
        points: line(
            Vec3::new(-123.0, 0.0, street),
            Vec3::new(-282.75, 0.0, street),
        ),
        across: city::STREET / 2.0,
    });
    for (name, roads) in [
        (
            "the whole town's roads",
            crate::autodrive::Roads::whole(&g.city, crate::cab::HIGHWAY),
        ),
        ("the trash trucks' roads", crate::trash::roads(&g.city)),
        ("the factory's roads", crate::factory::roads(&g.city)),
    ] {
        for (e, [a, b]) in roads.edges.iter().enumerate() {
            ways.push(Way {
                name: format!("{name}, edge {e}"),
                points: line(roads.nodes[*a], roads.nodes[*b]),
                across: roads.half[e],
            });
        }
    }
    // the turns off the street onto the run-up: a quarter circle from the street's either half
    // (coming from the east and from the west), then straight up the run-up
    for from in [1.0f32, -1.0] {
        for r in [6.0f32, 10.0, 15.0, 20.0, 25.0, 30.0] {
            for lane in [-5.0f32, 5.0] {
                let start = Vec3::new(local(0.0, 0.0).x + from * r, 0.0, street + lane);
                let centre = start + Vec3::Z * r;
                let mut pts: Vec<Vec3> = (0..=40)
                    .map(|i| {
                        let a = std::f32::consts::FRAC_PI_2 * i as f32 / 40.0;
                        centre + Vec3::new(-from * a.sin() * r, 0.0, -a.cos() * r)
                    })
                    .collect();
                let last = *pts.last().unwrap();
                pts.extend(line(last, last.with_z(local(0.0, 0.0).z)));
                ways.push(Way {
                    name: format!("the turn onto the run-up from {from} x, radius {r} m, {lane} m off the street's middle"),
                    points: pts,
                    across: 0.0,
                });
            }
        }
    }
    // the ramps' jumps, west off their lips to the highway's inner edge
    for ramp in &g.city.ramps {
        let lip = ramp.0 + ramp.1 * (city::RAMP[0] / 2.0);
        for deg in [-10.0f32, -5.0, 0.0, 5.0, 10.0] {
            let d = Quat::from_rotation_y(deg.to_radians()) * ramp.1;
            ways.push(Way {
                name: format!("the ramp at z {:.0}'s jump, {deg} degrees off", ramp.0.z),
                points: line(lip.with_y(0.0), lip.with_y(0.0) + d * 115.0),
                across: city::RAMP_WIDE / 2.0 - 1.3,
            });
        }
    }
    ways
}

/// The owner, 2026-11-14, of a sign at the loop: "yes to defaults but make sure signs are not
/// possibly in the way of cars". The sign by the run-up is a real body; a box the size of a car
/// as tall as a truck (2.6 m across, 0.1 to 4.1 m up, 5 m long, along its way) swept every 0.5 m
/// along every way a car goes near it (`ways_near_the_loop`), across each way's width, never meets
/// it.
#[test]
fn loop_sign_is_out_of_every_cars_way() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    let (at, turn) = crate::coaster::sign_place();
    let [w, h] = crate::coaster::SIGN_BOARD;
    let sign = {
        let p = at + Vec3::Y * 8.0;
        let ray = oxijolt::RayCast::new(v3(p), oxijolt::Vec3::new(0.0, -8.0, 0.0));
        g.world
            .cast_ray(&ray, &QueryFilter::new())
            .ok()
            .flatten()
            .expect("the sign")
            .body
    };
    assert_ne!(sign, loop_body(&g), "the sign is a body of its own");
    // (its footprint's corners, for the distances printed)
    let corners: Vec<Vec3> = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|&(a, b)| at + turn * Vec3::new(a * w / 2.0, 0.0, b * 0.45))
        .collect();
    let car = Shape::new_box(oxijolt::Vec3::new(1.3, 2.0, 2.5)).unwrap();
    let (mut met, mut swept) = (Vec::new(), 0usize);
    let mut nearest: Vec<(f32, String)> = Vec::new();
    for way in ways_near_the_loop(&g) {
        // (the least room between the sign's footprint and a car's side on this way)
        let room = way
            .points
            .iter()
            .flat_map(|p| corners.iter().map(move |c| (*c - *p).with_y(0.0).length()))
            .fold(f32::MAX, f32::min)
            - way.across
            - 1.3;
        nearest.push((room, way.name.clone()));
        if room > 40.0 {
            continue;
        }
        let offsets: Vec<f32> = if way.across > 1.3 {
            let k = ((way.across - 1.3) / 1.3).ceil() as i32;
            (-k..=k)
                .map(|i| i as f32 * (way.across - 1.3) / k as f32)
                .collect()
        } else {
            vec![0.0]
        };
        for w in way.points.windows(2) {
            let d = (w[1] - w[0]).with_y(0.0);
            if d.length() < 1e-4 {
                continue;
            }
            let d = d.normalize();
            let side = Vec3::new(d.z, 0.0, -d.x);
            let rot = Quat::from_rotation_y(d.x.atan2(d.z));
            for off in &offsets {
                let p = w[0] + side * *off;
                let y = if p.y.abs() > 0.05 {
                    p.y
                } else {
                    g.floor_at(p.x, p.z, 3.0)
                };
                let q = oxijolt::CollideShape::new(&car, v3(p.with_y(y + 2.1)), rot.into());
                swept += 1;
                let hits = g.world.collide_shape(&q, &QueryFilter::new()).unwrap();
                if hits.iter().any(|h| h.body == sign) {
                    met.push(format!("{} at ({:.1}, {:.1})", way.name, p.x, p.z));
                    break;
                }
            }
        }
    }
    // (and how far its footprint stands from the edges of the lanes and roads near it)
    let (base, lturn) = frame(0.0);
    let local: Vec<Vec3> = corners
        .iter()
        .map(|c| lturn.inverse() * (*c - base))
        .collect();
    let half = crate::coaster::WIDTH / 2.0;
    let (_, _, top_z) = size();
    let lane_out = (2.0 * top_z, 2.0 * top_z + crate::coaster::RUN_OUT);
    let to_run_up = local.iter().map(|c| -half - c.x).fold(f32::MAX, f32::min);
    let to_lane_out = local
        .iter()
        .map(|c| {
            let dz = (lane_out.0 - c.z).max(c.z - lane_out.1).max(0.0);
            let dx = (c.x - (-shift() + half))
                .max(-shift() - half - c.x)
                .max(0.0);
            (dx * dx + dz * dz).sqrt()
        })
        .fold(f32::MAX, f32::min);
    let street_edge = g.city.streets[3] + city::STREET / 2.0;
    let to_street = corners
        .iter()
        .map(|c| c.z - street_edge)
        .fold(f32::MAX, f32::min);
    let h0 = g.city.half + city::HW_VERGE;
    let to_highway = corners
        .iter()
        .map(|c| -city::out_of(*c, h0))
        .fold(f32::MAX, f32::min);
    println!(
        "SIGN its footprint {to_run_up:.1} m from the run-up's right-hand edge, {to_lane_out:.1} m from the lane out, {to_street:.1} m from the street's edge, {to_highway:.1} m inside the highway's inner edge"
    );
    nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (room, name) in nearest.iter().take(12) {
        println!("SIGN room {room:.1} m to the side of a car on {name}");
    }
    println!(
        "SIGN at ({:.1}, {:.1}), {w} m by {h} m: {swept} sweeps, met by {}: {met:?}",
        at.x,
        at.z,
        met.len()
    );
    assert!(met.is_empty(), "{met:?}");
}

/// `cargo test -p play --release loop_gap -- --ignored --nocapture` (`LOOP_SHIFT` for another
/// shift): how near the lane out comes to the way up. The nearest the lane out's solid stands to the
/// run-up's painted right-hand line at a car's height (0.15 to 1.85 m over the ground), and, for a
/// car the cyber truck's size (a box 2 m across, 0.15 to 1.85 m up, 5.7 m long) leaving that line
/// at the foot (its front right corner on it) and going straight on at each heading off the line to
/// the right, whether it meets the lane out and where; the least heading that does.
#[test]
#[ignore = "a measure"]
fn loop_gap() {
    use crate::coaster::{PART_DOWN, WIDTH};
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    let road = loop_body(&g);
    let ([x, z], _) = crate::coaster::AT;
    let (base, turn) = frame(g.floor_at(x, z, 2.0));
    let line = -(WIDTH / 2.0 - 0.25);
    let down = |hits: &[oxijolt::CollideShapeHit]| {
        hits.iter()
            .filter(|h| h.body == road)
            .find(|h| h.compound_child.is_some_and(|c| c.user_data == PART_DOWN))
            .map(|h| turn.inverse() * (Vec3::from(h.point_on_body) - base))
    };
    // (a slab 5 cm thick along the way, 0.15 to 1.85 m up, from the foot to 50 m on, moved out
    // from the line 5 cm at a time)
    let slab = Shape::new_box(oxijolt::Vec3::new(0.025, 0.85, 25.0)).unwrap();
    let mut nearest = None;
    for k in 0..200 {
        let d = k as f32 * 0.05;
        let c = base + turn * Vec3::new(line - d - 0.025, 1.0, 25.0);
        let q = oxijolt::CollideShape::new(&slab, v3(c), turn.into());
        if let Some(p) = down(&g.world.collide_shape(&q, &QueryFilter::new()).unwrap()) {
            nearest = Some((d, p));
            break;
        }
    }
    let car = Shape::new_box(oxijolt::Vec3::new(1.0, 0.85, 2.85)).unwrap();
    let mut least = None;
    for deg in 0..=30 {
        let a = (deg as f32).to_radians();
        let heading = Quat::from_rotation_y(-a);
        let way = heading * Vec3::Z;
        // (its front right corner on the line at the foot)
        let start = Vec3::new(line, 1.0, 0.0) - heading * Vec3::new(-1.0, 0.0, 2.85);
        let mut met = None;
        for i in 0..240 {
            let c = start + way * (i as f32 * 0.25);
            let q = oxijolt::CollideShape::new(&car, v3(base + turn * c), (turn * heading).into());
            if let Some(p) = down(&g.world.collide_shape(&q, &QueryFilter::new()).unwrap()) {
                met = Some(p);
                break;
            }
        }
        if let Some(p) = met {
            println!(
                "GAP shift {:.1}: {deg} degrees off the line, it meets the lane out {:.1} m along, {:.1} m left, {:.2} m up",
                shift(),
                p.z,
                p.x,
                p.y
            );
            if least.is_none() {
                least = Some(deg);
            }
        } else {
            println!(
                "GAP shift {:.1}: {deg} degrees off the line, it meets nothing of the lane out",
                shift()
            );
        }
    }
    println!(
        "GAP shift {:.1}: the lane out's solid at a car's height {} from the run-up's painted line; the least heading off that line at the foot that meets it: {least:?} degrees",
        shift(),
        nearest.map_or("not within 10 m".into(), |(d, p)| format!(
            "{d:.2} m (at {:.1} m along, {:.2} m up)",
            p.z, p.y
        ))
    );
}
